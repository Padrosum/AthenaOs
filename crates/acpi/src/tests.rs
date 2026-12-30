extern crate std;
use super::*;
use std::{vec, vec::Vec};

const BASE: u64 = 0x1000;
// Sahte belleğin yerleşimi.
const RSDP: usize = 0;
const XSDT: usize = 0x100;
const RSDT: usize = 0x200;
const FADT: usize = 0x300;
const DSDT: usize = 0x500;
const SSDT: usize = 0x700;
const SIZE: usize = 0x900;

fn mem(m: &[u8]) -> impl Mem<'_> {
    move |addr, len| {
        let at = usize::try_from(addr.checked_sub(BASE)?).ok()?;
        m.get(at..at.checked_add(len)?)
    }
}
fn put(m: &mut [u8], at: usize, b: &[u8]) {
    m[at..at + b.len()].copy_from_slice(b);
}
fn addr(at: usize) -> [u8; 8] {
    (BASE + at as u64).to_le_bytes()
}
fn fix(m: &mut [u8], at: usize, len: usize, sum_at: usize) {
    m[at + sum_at] = 0;
    let s = m[at..at + len].iter().fold(0u8, |a, x| a.wrapping_add(*x));
    m[at + sum_at] = s.wrapping_neg();
}
fn sdt(m: &mut [u8], at: usize, sig: &[u8], len: usize) {
    put(m, at, sig);
    put(m, at + 4, &(len as u32).to_le_bytes());
    fix(m, at, len, 9);
}
fn gas_bytes(space: u8, a: u64) -> Vec<u8> {
    let mut g = vec![space, 16, 0, 2];
    g.extend(a.to_le_bytes());
    g
}
fn aml(m: &mut [u8], at: usize, sig: &[u8], code: &[u8]) {
    put(m, at + HEADER, code);
    sdt(m, at, sig, HEADER + code.len());
}

/// `\_S5_ = {5, 5, 0, 0}`, QEMU'nunki gibi bayt ön ekli.
const S5: &[u8] = &[0x08, b'_', b'S', b'5', b'_', 0x12, 0x08, 0x04, 0x0A, 5, 0x0A, 5, 0, 0];

fn fake(edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut m = vec![0; SIZE];
    put(&mut m, RSDP, b"RSD PTR ");
    m[RSDP + 15] = 2;
    put(&mut m, RSDP + 16, &(BASE as u32 + RSDT as u32).to_le_bytes());
    put(&mut m, RSDP + 20, &36u32.to_le_bytes());
    put(&mut m, RSDP + 24, &addr(XSDT));
    put(&mut m, XSDT + 36, &addr(SSDT));
    put(&mut m, XSDT + 44, &addr(FADT));
    put(&mut m, RSDT + 36, &(BASE as u32 + FADT as u32).to_le_bytes());
    let f = FADT;
    put(&mut m, f + 40, &(BASE as u32 + DSDT as u32).to_le_bytes());
    put(&mut m, f + 48, &0xB2u32.to_le_bytes());
    m[f + 52] = 0xF1;
    put(&mut m, f + 64, &0x604u32.to_le_bytes());
    put(&mut m, f + 112, &(1u32 << 10).to_le_bytes());
    put(&mut m, f + 116, &gas_bytes(1, 0xCF9));
    m[f + 128] = 0x0F;
    edit(&mut m);
    fix(&mut m, RSDP, 20, 8);
    fix(&mut m, RSDP, 36, 32);
    sdt(&mut m, XSDT, b"XSDT", 52);
    sdt(&mut m, RSDT, b"RSDT", 40);
    sdt(&mut m, FADT, b"FACP", 276);
    if m[DSDT] == 0 {
        aml(&mut m, DSDT, b"DSDT", S5);
    }
    if m[SSDT] == 0 {
        aml(&mut m, SSDT, b"SSDT", &[]);
    }
    m
}
fn get(m: &[u8]) -> Option<Power> {
    parse(&mem(m), BASE)
}

#[test]
fn pm_sayaci_bulunur() {
    let bul = |f: fn(&mut Vec<u8>)| pm_sayaci(&mem(&fake(f)), BASE);
    assert_eq!(bul(|_| {}), None);
    let eski = |m: &mut Vec<u8>| put(m, FADT + 76, &0x608u32.to_le_bytes());
    assert_eq!(bul(eski), Some((Reg::Port(0x608), false)));
    let yeni = |m: &mut Vec<u8>| {
        put(m, FADT + 76, &0x608u32.to_le_bytes());
        put(m, FADT + 112, &(1u32 << 8).to_le_bytes());
        put(m, FADT + 208, &gas_bytes(1, 0x1808));
    };
    assert_eq!(bul(yeni), Some((Reg::Port(0x1808), true)));
}

#[test]
fn plain_tables() {
    let p = get(&fake(|_| {})).unwrap();
    assert_eq!(
        p,
        Power {
            smi_cmd: 0xB2,
            acpi_enable: 0xF1,
            pm1a: Some(Reg::Port(0x604)),
            pm1b: None,
            reduced: false,
            sleep_control: None,
            reset: Some((Reg::Port(0xCF9), 0x0F)),
            s5: Some((5, 5)),
        }
    );
}

#[test]
fn x_fields_and_fallbacks() {
    let p = get(&fake(|m| {
        put(m, FADT + 172, &gas_bytes(0, 0xFED0_0000));
        put(m, FADT + 184, &gas_bytes(1, 0x1234));
        put(m, FADT + 140, &addr(0x10_0000)); // bozuk X_DSDT: DSDT'ye düşülür
    }))
    .unwrap();
    assert_eq!((p.pm1a, p.pm1b), (Some(Reg::Mem(0xFED0_0000)), Some(Reg::Port(0x1234))));
    assert_eq!(p.s5, Some((5, 5)));
    // XSDT bozuksa RSDT.
    let mut m = fake(|_| {});
    m[XSDT + 9] ^= 1;
    assert_eq!(get(&m).unwrap().s5, Some((5, 5)));
    // ACPI 1.0 RSDP'si.
    let m = fake(|m| m[RSDP + 15] = 0);
    assert!(get(&m).is_some());
}

#[test]
fn bad_checksums_and_lengths() {
    for at in [RSDP + 8, FADT + 9] {
        let mut m = fake(|_| {});
        m[at] ^= 1;
        assert_eq!(get(&m), None, "{at:#x}");
    }
    let mut m = fake(|_| {});
    m[DSDT + 9] ^= 1;
    assert_eq!(get(&m).unwrap().s5, None);
    for len in [0u32, 35, u32::MAX] {
        let mut m = fake(|_| {});
        put(&mut m, FADT + 4, &len.to_le_bytes());
        assert_eq!(get(&m), None);
    }
}

#[test]
fn s5_forms() {
    let name = |root: bool, pkg: &[u8]| {
        let mut a = vec![0x08];
        if root {
            a.push(b'\\');
        }
        a.extend(b"_S5_");
        a.extend(pkg);
        a
    };
    let ok = |a: Vec<u8>| find_s5(&a);
    // ZeroOp, OneOp; kök önekli.
    assert_eq!(ok(name(true, &[0x12, 4, 2, 0, 1])), Some((0, 1)));
    // Word ve DWord ön ekleri, iki baytlık PkgLength.
    assert_eq!(ok(name(false, &[0x12, 0x4B, 0, 2, 0x0B, 7, 0, 0x0C, 6, 0, 0, 0])), Some((7, 6)));
    // Sığmayan değer, kısa paket, tek öğe, NameOp'suz ad.
    assert_eq!(ok(name(false, &[0x12, 6, 2, 0x0A, 8, 0x0A, 5])), None);
    assert_eq!(ok(name(false, &[0x12, 3, 2, 0x0A, 5, 0x0A, 5])), None);
    assert_eq!(ok(name(false, &[0x12, 3, 1, 0])), None);
    assert_eq!(find_s5(b"_S5_\x12\x04\x02\x00\x00"), None);
    // İlk eşleşme yalnız bir anma, ikincisi tanım.
    let mut a = b"_S5_".to_vec();
    a.extend(S5);
    assert_eq!(find_s5(&a), Some((5, 5)));
    // SSDT'de de aranır.
    let m = fake(|m| {
        aml(m, DSDT, b"DSDT", b"bos");
        aml(m, SSDT, b"SSDT", S5);
    });
    assert_eq!(get(&m).unwrap().s5, Some((5, 5)));
}

struct Fake {
    regs: Vec<(Reg, u16)>,
    log: Vec<(Reg, u8, u16)>,
    t: u64,
    /// SMI yazılınca SCI_EN açılsın mı.
    smi_works: bool,
}
impl Fake {
    fn new(smi_works: bool) -> Self {
        Fake { regs: Vec::new(), log: Vec::new(), t: 0, smi_works }
    }
}
impl Io for Fake {
    fn read(&mut self, r: Reg, _: u8) -> u16 {
        self.regs.iter().find(|x| x.0 == r).map_or(0, |x| x.1)
    }
    fn write(&mut self, r: Reg, bytes: u8, v: u16) {
        self.log.push((r, bytes, v));
        if self.smi_works && r == Reg::Port(0xB2) {
            self.regs.push((Reg::Port(0x604), 1));
        }
    }
    fn us(&mut self) -> u64 {
        self.t += 1000;
        self.t
    }
}

#[test]
fn sequences() {
    let (a, b) = (Reg::Port(0x604), Reg::Mem(0x8000));
    let p = Power {
        smi_cmd: 0xB2,
        acpi_enable: 0xF1,
        pm1a: Some(a),
        pm1b: Some(b),
        s5: Some((5, 2)),
        ..Power::default()
    };
    for works in [true, false] {
        // SMI yanıtsızsa süre dolar ve yine yazılır.
        let mut io = Fake::new(works);
        assert!(p.power_off(&mut io));
        let sci = u16::from(works);
        assert_eq!(
            io.log,
            [
                (Reg::Port(0xB2), 1, 0xF1),
                (a, 2, 5 << 10 | sci),
                (b, 2, 2 << 10),
                (a, 2, 1 << 13 | 5 << 10 | sci),
                (b, 2, 1 << 13 | 2 << 10),
            ]
        );
    }
    let p = Power { reduced: true, sleep_control: Some(b), ..p };
    let mut io = Fake::new(false);
    assert!(p.power_off(&mut io));
    assert_eq!(io.log, [(b, 1, 5 << 2 | 1 << 5)]);
    assert!(!Power::default().power_off(&mut io) && !Power::default().reboot(&mut io));
}

/// Rastgele bozulma: panik olmamalı, sonsuz döngü olmamalı.
#[test]
fn random_corruption() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let good = fake(|_| {});
    let tables = [XSDT, RSDT, FADT, DSDT, SSDT];
    for i in 0..300_000 {
        let mut m = good.clone();
        for _ in 0..1 + rnd(8) {
            let base = [RSDP, XSDT, RSDT, FADT, DSDT, SSDT][rnd(6)];
            let at = base + rnd(if base == FADT { 276 } else { 60 });
            m[at] = [0, 1, 0x12, 0xFF, rnd(256) as u8][rnd(5)];
        }
        // Yarısında sağlamalar düzeltilir ki derindeki kod da çalışsın.
        if i % 2 == 0 {
            fix(&mut m, RSDP, 20, 8);
            fix(&mut m, RSDP, 36, 32);
            for at in tables {
                let len = u32_at(&m, at + 4) as usize;
                if (HEADER..=SIZE - at).contains(&len) {
                    fix(&mut m, at, len, 9);
                }
            }
        }
        m.truncate(SIZE - rnd(2) * rnd(SIZE));
        if let Some(p) = get(&m) {
            p.power_off(&mut Fake::new(false));
        }
    }
    for _ in 0..300_000 {
        let mut a = S5.to_vec();
        for _ in 0..rnd(5) {
            let at = 5 + rnd(a.len() - 5);
            a[at] = rnd(256) as u8;
        }
        a.truncate(rnd(a.len() + 1));
        if let Some((a, b)) = find_s5(&a) {
            assert!(a <= 7 && b <= 7);
        }
    }
}
