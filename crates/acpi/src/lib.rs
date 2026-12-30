//! ACPI tabloları: yalnız kapatma ve yeniden başlatma için gereken kadarı.
//!
//! Ürün yazılımının tabloları yanlış olabilir: her uzunluk sınırlanır, her tablonun sağlaması
//! denetlenir, bozuk girdide panik yerine `None` döner. Donanıma [`Io`] üzerinden dokunulur.
#![no_std]

#[cfg(test)]
mod tests;

/// Bir tablo için kabul edilen en büyük boy.
const MAX_TABLE: usize = 16 << 20;
/// XSDT/RSDT'de bakılan en çok girdi.
const MAX_ENTRIES: usize = 512;
const HEADER: usize = 36;

const SCI_EN: u32 = 1;
const SLP_TYP: u32 = 7 << 10;
const SLP_EN: u32 = 1 << 13;

/// `addr` fiziksel adresinden `len` bayt; okunamıyorsa `None`.
pub trait Mem<'a>: Fn(u64, usize) -> Option<&'a [u8]> {}
impl<'a, F: Fn(u64, usize) -> Option<&'a [u8]>> Mem<'a> for F {}

/// Yazmaç adresi: G/Ç portu ya da bellek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    Port(u16),
    Mem(u64),
}

pub trait Io {
    /// `bytes`: 1 ya da 2.
    fn read(&mut self, r: Reg, bytes: u8) -> u16;
    fn write(&mut self, r: Reg, bytes: u8, v: u16);
    /// Geriye gitmeyen mikrosaniye sayacı.
    fn us(&mut self) -> u64;
}

/// FADT ve `\_S5`'ten çıkanlar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    pub smi_cmd: u16,
    pub acpi_enable: u8,
    pub pm1a: Option<Reg>,
    pub pm1b: Option<Reg>,
    /// Donanımı azaltılmış ACPI: PM1 yazmaçları yok.
    pub reduced: bool,
    pub sleep_control: Option<Reg>,
    pub reset: Option<(Reg, u8)>,
    /// `(SLP_TYPa, SLP_TYPb)`
    pub s5: Option<(u8, u8)>,
}

fn bytes<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}
fn u8_at(b: &[u8], at: usize) -> u8 {
    b.get(at).copied().unwrap_or(0)
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    bytes(b, at).map_or(0, u32::from_le_bytes)
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    bytes(b, at).map_or(0, u64::from_le_bytes)
}
fn sum_ok(b: &[u8]) -> bool {
    b.iter().fold(0u8, |a, x| a.wrapping_add(*x)) == 0
}

fn read<'a>(mem: &impl Mem<'a>, addr: u64, len: usize) -> Option<&'a [u8]> {
    if addr == 0 {
        return None;
    }
    mem(addr, len).filter(|b| b.len() == len)
}

/// Boyu ve sağlaması tutan tablo.
fn table<'a>(mem: &impl Mem<'a>, addr: u64) -> Option<&'a [u8]> {
    let len = u32_at(read(mem, addr, HEADER)?, 4) as usize;
    if !(HEADER..=MAX_TABLE).contains(&len) {
        return None;
    }
    read(mem, addr, len).filter(|t| sum_ok(t))
}

/// RSDP'den `(XSDT, RSDT)` adresleri.
fn roots<'a>(mem: &impl Mem<'a>, rsdp: u64) -> Option<(u64, u64)> {
    let old = read(mem, rsdp, 20)?;
    if !old.starts_with(b"RSD PTR ") || !sum_ok(old) {
        return None;
    }
    let mut xsdt = 0;
    if old[15] >= 2
        && let Some(head) = read(mem, rsdp, 36)
    {
        let len = u32_at(head, 20) as usize;
        if (36..=4096).contains(&len) && read(mem, rsdp, len).is_some_and(sum_ok) {
            xsdt = u64_at(head, 24);
        }
    }
    Some((xsdt, u64::from(u32_at(old, 16))))
}

/// Kök tablonun gösterdiği adresler; `width` XSDT'de 8, RSDT'de 4.
fn entries(root: &[u8], width: usize) -> impl Iterator<Item = u64> + '_ {
    root.get(HEADER..).unwrap_or_default().chunks_exact(width).take(MAX_ENTRIES).map(|c| {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        u64::from_le_bytes(b)
    })
}

fn port(addr: u64) -> Option<Reg> {
    u16::try_from(addr).ok().filter(|p| *p != 0).map(Reg::Port)
}

/// 12 baytlık Generic Address Structure; yalnız bellek (0) ve G/Ç (1) uzayı.
fn gas(t: &[u8], at: usize) -> Option<Reg> {
    let g: [u8; 12] = bytes(t, at)?;
    let addr = u64_at(&g, 4);
    match g[0] {
        0 if addr != 0 => Some(Reg::Mem(addr)),
        1 => port(addr),
        _ => None,
    }
}

/// Kök tablo, girdi boyu ve FADT.
fn kok<'a>(mem: &impl Mem<'a>, rsdp: u64) -> Option<(&'a [u8], usize, &'a [u8])> {
    let (xsdt, rsdt) = roots(mem, rsdp)?;
    [(xsdt, b"XSDT", 8), (rsdt, b"RSDT", 4)].into_iter().find_map(|(at, sig, width)| {
        let root = table(mem, at).filter(|t| t.starts_with(sig))?;
        let fadt = entries(root, width)
            .find_map(|a| table(mem, a).filter(|t| t.starts_with(b"FACP") && t.len() >= 116))?;
        Some((root, width, fadt))
    })
}

fn dsdt<'a>(mem: &impl Mem<'a>, fadt: &[u8]) -> Option<&'a [u8]> {
    [u64_at(fadt, 140), u32_at(fadt, 40).into()]
        .into_iter()
        .find_map(|a| table(mem, a).filter(|t| t.starts_with(b"DSDT")))
}

/// AML taşıyan tabloları sırayla verir: DSDT, sonra SSDT'ler. DSDT yoksa hiçbirini.
pub fn aml_tablolari<'a>(mem: &impl Mem<'a>, rsdp: u64, mut ver: impl FnMut(&'a [u8])) {
    let Some((root, width, fadt)) = kok(mem, rsdp) else { return };
    let Some(d) = dsdt(mem, fadt) else { return };
    ver(d);
    entries(root, width).filter_map(|a| table(mem, a).filter(|t| t.starts_with(b"SSDT"))).for_each(ver);
}

/// Tabloları gezer. Geçerli bir FADT yoksa `None`.
pub fn parse<'a>(mem: &impl Mem<'a>, rsdp: u64) -> Option<Power> {
    let (root, width, fadt) = kok(mem, rsdp)?;

    let flags = u32_at(fadt, 112);
    // X_ alanı doluysa o, değilse eski port alanı.
    let pm1 = |x: usize, old: usize| gas(fadt, x).or_else(|| port(u32_at(fadt, old).into()));
    let mut p = Power {
        smi_cmd: u16::try_from(u32_at(fadt, 48)).unwrap_or(0),
        acpi_enable: u8_at(fadt, 52),
        pm1a: pm1(172, 64),
        pm1b: pm1(184, 68),
        reduced: flags & (1 << 20) != 0,
        sleep_control: gas(fadt, 244),
        reset: if flags & (1 << 10) != 0 {
            gas(fadt, 116).zip(fadt.get(128).copied())
        } else {
            None
        },
        s5: None,
    };

    p.s5 = dsdt(mem, fadt)
        .and_then(|t| find_s5(&t[HEADER..]))
        .or_else(|| {
            entries(root, width)
                .filter_map(|a| table(mem, a).filter(|t| t.starts_with(b"SSDT")))
                .find_map(|t| find_s5(&t[HEADER..]))
        });
    Some(p)
}

/// ACPI'nin 3,579545 MHz sayacı ve 32 bitlik olup olmadığı (değilse 24 bit). Yoksa `None`.
pub fn pm_sayaci<'a>(mem: &impl Mem<'a>, rsdp: u64) -> Option<(Reg, bool)> {
    let (_, _, fadt) = kok(mem, rsdp)?;
    let r = gas(fadt, 208).or_else(|| port(u32_at(fadt, 76).into()))?;
    Some((r, u32_at(fadt, 112) & 1 << 8 != 0))
}

/// AML yorumlamadan `Name(\_S5_, Package(){a, b, ..})` arar.
fn find_s5(aml: &[u8]) -> Option<(u8, u8)> {
    const NAME_OP: u8 = 0x08;
    aml.windows(4).enumerate().filter(|(_, w)| *w == b"_S5_").find_map(|(i, _)| {
        let named = matches!(aml[..i], [.., NAME_OP] | [.., NAME_OP, b'\\']);
        if named { s5_package(&aml[i + 4..]) } else { None }
    })
}

fn s5_package(p: &[u8]) -> Option<(u8, u8)> {
    let [0x12, lead, ..] = *p else { return None };
    // PkgLength: üst iki bit ek bayt sayısı; boy kendi baytlarını da sayar.
    let extra = usize::from(lead >> 6);
    let mut len = usize::from(lead & if extra == 0 { 0x3F } else { 0x0F });
    for k in 0..extra {
        len |= usize::from(*p.get(2 + k)?) << (4 + 8 * k);
    }
    let body = p.get(1..1usize.checked_add(len)?)?.get(1 + extra..)?;
    let (&count, mut rest) = body.split_first()?;
    if count < 2 {
        return None;
    }
    let mut next = || {
        let (&op, tail) = rest.split_first()?;
        let size = match op {
            0x00 | 0x01 => 0,
            0x0A => 1, // BytePrefix
            0x0B => 2, // WordPrefix
            0x0C => 4, // DWordPrefix
            _ => return None,
        };
        let data = tail.get(..size)?;
        rest = &tail[size..];
        let v = if size == 0 {
            u32::from(op)
        } else {
            data.iter().rev().fold(0, |a, b| a << 8 | u32::from(*b))
        };
        // SLP_TYP üç bittir.
        u8::try_from(v).ok().filter(|v| *v <= 7)
    };
    Some((next()?, next()?))
}

impl Power {
    /// S5'e geçmeyi dener. Makine kapanmadıysa geri döner; `false`: gereken bilgi yok.
    pub fn power_off(&self, io: &mut impl Io) -> bool {
        let Some((a, b)) = self.s5 else { return false };
        if self.reduced {
            let Some(r) = self.sleep_control else { return false };
            io.write(r, 1, u16::from(a) << 2 | 1 << 5);
            return true;
        }
        let Some(pm1a) = self.pm1a else { return false };
        self.enable(io, pm1a);
        let regs = [(Some(pm1a), a), (self.pm1b, b)];
        // Önce yalnız SLP_TYP, ardından SLP_EN ile.
        let values = regs.map(|(r, typ)| {
            r.map(|r| {
                let v = u32::from(io.read(r, 2)) & !(SLP_TYP | SLP_EN) | u32::from(typ) << 10;
                io.write(r, 2, v as u16);
                (r, v)
            })
        });
        for (r, v) in values.into_iter().flatten() {
            io.write(r, 2, (v | SLP_EN) as u16);
        }
        true
    }

    /// SCI_EN kapalıysa SMI ile ACPI kipine geçer; en çok 3 sn bekler.
    fn enable(&self, io: &mut impl Io, pm1a: Reg) {
        let on = |io: &mut dyn Io| u32::from(io.read(pm1a, 2)) & SCI_EN != 0;
        if on(io) || self.smi_cmd == 0 || self.acpi_enable == 0 {
            return;
        }
        io.write(Reg::Port(self.smi_cmd), 1, self.acpi_enable.into());
        let start = io.us();
        while !on(io) && io.us().saturating_sub(start) < 3_000_000 {}
    }

    /// FADT'nin sıfırlama yazmacı; yoksa `false`.
    pub fn reboot(&self, io: &mut impl Io) -> bool {
        let Some((r, v)) = self.reset else { return false };
        io.write(r, 1, v.into());
        true
    }
}
