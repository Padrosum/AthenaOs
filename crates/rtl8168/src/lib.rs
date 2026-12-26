//! Realtek RTL8168g/8168h (PCI 10ec:8168) kablolu ağ kartı; yoklamalı, kesmesiz.
//!
//! LeandrOS'un `drivers/src/r8169.rs` ve `r8169_hw.rs` dosyalarından uyarlandı (`aadc1e7`, GPL-3.0).
//! Oradaki öteki kuşaklar, kesmeler ve PHY yaması (`rtl_nic/*.fw`, isteğe bağlı) alınmadı.
//!
//! Donanıma yalnız [`Bus`] ile dokunur; sınamalar onun arkasına sahte bir kart koyar.
#![no_std]

use core::ptr::{copy_nonoverlapping, write_bytes};
use core::sync::atomic::{Ordering, fence};

pub trait Bus {
    fn r8(&self, o: usize) -> u8;
    fn r16(&self, o: usize) -> u16;
    fn r32(&self, o: usize) -> u32;
    fn w8(&self, o: usize, v: u8);
    fn w16(&self, o: usize, v: u16);
    fn w32(&self, o: usize, v: u32);
    fn udelay(&self, us: u64);
}

// ------------------------------------------------------------------- Yazmaçlar

const MAC0: usize = 0x00;
const MAC4: usize = 0x04;
const MAR0: usize = 0x08;
const TX_DESC: usize = 0x20;
const CHIP_CMD: usize = 0x37;
const TX_POLL: usize = 0x38;
const INTR_MASK: usize = 0x3C;
const INTR_STATUS: usize = 0x3E;
const TX_CONFIG: usize = 0x40;
const RX_CONFIG: usize = 0x44;
const CFG9346: usize = 0x50;
const CONFIG2: usize = 0x53;
const CONFIG3: usize = 0x54;
const CONFIG5: usize = 0x56;
const CSIDR: usize = 0x64;
const CSIAR: usize = 0x68;
const PHY_STATUS: usize = 0x6C;
const PMCH: usize = 0x6F;
const ERIDR: usize = 0x70;
const ERIAR: usize = 0x74;
const EPHYAR: usize = 0x80;
const OCPDR: usize = 0xB0;
const GPHY_OCP: usize = 0xB8;
const DLLPR: usize = 0xD0;
const MCU: usize = 0xD3;
const RX_MAX_SIZE: usize = 0xDA;
const CPLUS_CMD: usize = 0xE0;
const INTR_MITIGATE: usize = 0xE2;
const RX_DESC: usize = 0xE4;
const MAX_TX_PACKET: usize = 0xEC;
const MISC: usize = 0xF0;
const MISC_1: usize = 0xF2;
const EEE_LED: usize = 0x1B;

const CMD_RESET: u8 = 0x10;
const CMD_RX: u8 = 0x08;
const CMD_TX: u8 = 0x04;
const ACCEPT_MASK: u32 = 0x3F;
/// Kendi adresimiz, genel yayın, çoklu yayın.
const ACCEPT: u32 = 0x02 | 0x08 | 0x04;
/// 128 baytlık okuma, çoklu tanımlayıcı, sınırsız DMA, erken alma kapalı.
const RXCFG: u32 = 1 << 15 | 1 << 14 | 7 << 8 | 1 << 11;
/// Sınırsız DMA, olağan çerçeve arası, kendiliğinden FIFO.
const TXCFG: u32 = 7 << 8 | 3 << 24 | 1 << 7;
const TXCFG_EMPTY: u32 = 1 << 11;
const MCU_OOB: u8 = 1 << 7;
const MCU_EMPTY: u8 = 1 << 5 | 1 << 4;
const MCU_LIST_RDY: u8 = 1 << 1;
const RXDV_GATED: u32 = 1 << 19;
const BUSY: u32 = 1 << 31;
const ERI_0001: u32 = 0x1 << 12;
const ERI_0011: u32 = 0x3 << 12;
const ERI_1111: u32 = 0xF << 12;
/// PHY'nin 0. sayfası.
const PHY_STD: u32 = 0xA400;

const BMCR: u32 = 0;
const ADVERTISE: u32 = 4;
const CTRL1000: u32 = 9;
const BMCR_RESET: u32 = 0x8000;
const BMCR_ANENABLE: u32 = 0x1000;
const BMCR_PDOWN: u32 = 0x0800;
const BMCR_ISOLATE: u32 = 0x0400;
const BMCR_ANRESTART: u32 = 0x0200;

// ------------------------------------------------------------------- Halkalar

const OWN: u32 = 1 << 31;
const RING_END: u32 = 1 << 30;
const TEK: u32 = 1 << 29 | 1 << 28;
const RX_ERR: u32 = 1 << 21;
const LEN: u32 = 0x3FFF;

/// Her halkadaki tanımlayıcı sayısı.
pub const N: usize = 256;
const BUF: usize = 2048;
const RX_BUF: usize = 8192;
const TX_BUF: usize = RX_BUF + N * BUF;
/// Sürücünün istediği bitişik bellek; 4096'ya hizalı ve sıfırlanmış.
pub const BELLEK: usize = TX_BUF + N * BUF;
pub const MAX_FRAME: usize = 1514;
const MIN_WIRE: usize = 60;
/// [`Rtl::link`] bu kadar kez üst üste gönderimi durmuş bulursa kart baştan kurulur.
const TAKILMA: u32 = 10;

/// `BELLEK` baytlık DMA belleği: işlemcinin ve kartın gördüğü adres.
#[derive(Clone, Copy)]
pub struct Bellek {
    pub ptr: *mut u8,
    pub phys: u64,
}

#[repr(C)]
struct Desc {
    opts1: u32,
    opts2: u32,
    addr: u64,
}

impl Bellek {
    fn desc(&self, tx: bool, i: usize) -> *mut Desc {
        unsafe { (self.ptr.add(tx as usize * 4096) as *mut Desc).add(i) }
    }
    fn opts1(&self, tx: bool, i: usize) -> u32 {
        let v = unsafe { (&raw const (*self.desc(tx, i)).opts1).read_volatile() };
        // Tanımlayıcı bizimse kartın ondan önce yazdıkları da görünür.
        fence(Ordering::Acquire);
        v
    }
    fn ver(&self, tx: bool, i: usize, opts1: u32) {
        let end = if i == N - 1 { RING_END } else { 0 };
        unsafe {
            (&raw mut (*self.desc(tx, i)).opts2).write_volatile(0);
            fence(Ordering::Release);
            (&raw mut (*self.desc(tx, i)).opts1).write_volatile(opts1 | end);
        }
        fence(Ordering::Release);
    }
    fn buf(&self, tx: bool, i: usize) -> *mut u8 {
        unsafe { self.ptr.add(if tx { TX_BUF } else { RX_BUF } + i * BUF) }
    }
    fn kur(&self) {
        for tx in [false, true] {
            for i in 0..N {
                let a = self.phys + (if tx { TX_BUF } else { RX_BUF } + i * BUF) as u64;
                unsafe { (&raw mut (*self.desc(tx, i)).addr).write_volatile(a) };
                self.ver(tx, i, if tx { 0 } else { OWN | BUF as u32 });
            }
        }
    }
}

// ------------------------------------------------------------------- Kart

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cip {
    G,
    Gu,
    H,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hata {
    /// Yazmaçlar yanıt vermiyor.
    Yok,
    /// Bu kuşağın ayarları yok; içindeki, çipin XID'i.
    Taninmadi(u16),
    /// Sıfırlama bitmedi.
    Reset,
    /// Ne ERI'de ne yazmaçlarda geçerli adres var.
    Mac,
}

/// TxConfig'deki çip kimliği.
pub fn cip(txconfig: u32) -> Result<Cip, Hata> {
    match (txconfig >> 20 & 0xFCF) as u16 {
        _ if txconfig == u32::MAX => Err(Hata::Yok),
        x if x & 0x7CF == 0x4C0 => Ok(Cip::G),
        x if x & 0x7CF == 0x509 => Ok(Cip::Gu),
        x if matches!(x & 0x7CF, 0x541 | 0x6C0) => Ok(Cip::H),
        x => Err(Hata::Taninmadi(x)),
    }
}

pub struct Rtl<B: Bus> {
    pub bus: B,
    cip: Cip,
    mac: [u8; 6],
    cp_cmd: u16,
    /// Seçili PHY sayfasının OCP adresi.
    ocp: u32,
    mem: Bellek,
    rx: usize,
    /// Hiç sarmayan sayaçlar: `bitti..tx` karttadır.
    tx: usize,
    bitti: usize,
    takili: (usize, u32),
    olu: bool,
    /// Süresinde olmayan son beklemenin yazmacı; 0 yok.
    pub gec: core::cell::Cell<usize>,
}

impl<B: Bus> Rtl<B> {
    /// Kartı sıfırlar, PHY'yi ayarlar, alıp vermeyi açar ve hız görüşmesini başlatır; hat birkaç
    /// saniye sonra gelir. Kartın DMA izni çağrıdan önce verilmiş olmalı.
    ///
    /// # Safety
    /// `mem` sıfırlanmış, 4096'ya hizalı `BELLEK` bayttır ve [`Rtl::shut`]a kadar yaşar.
    pub unsafe fn new(bus: B, mem: Bellek) -> Result<Self, Hata> {
        let cip = cip(bus.r32(TX_CONFIG))?;
        let cp_cmd = bus.r16(CPLUS_CMD) & (1 << 13 | 3);
        let mut k = Self {
            bus,
            cip,
            mac: [0; 6],
            cp_cmd,
            ocp: PHY_STD,
            mem,
            rx: 0,
            tx: 0,
            bitti: 0,
            takili: (0, 0),
            olu: false,
            gec: core::cell::Cell::new(0),
        };
        k.bus.w32(RX_CONFIG, RXCFG);
        k.kesme_yok();
        k.devral();
        if !k.sifirla() {
            return Err(Hata::Reset);
        }
        k.bus.w8(PMCH, (k.bus.r8(PMCH) | 0x40) & !0x80);
        k.mac = k.mac_oku().ok_or(Hata::Mac)?;
        k.mac_yaz();
        k.phy();
        if !k.kur() {
            return Err(Hata::Reset);
        }
        k.gorus();
        Ok(k)
    }

    pub fn mac(&self) -> [u8; 6] {
        self.mac
    }

    pub fn cip(&self) -> Cip {
        self.cip
    }

    /// Kablo takılı ve karşı uçla anlaşıldı mı? Düzenli çağrılır: durmuş gönderimi de buradan görür.
    pub fn link(&mut self) -> bool {
        if self.olu || !self.canli() {
            return false;
        }
        let var = self.bus.r8(PHY_STATUS) & 0x02 != 0;
        self.topla();
        if !var || self.tx == self.bitti || self.takili.0 != self.bitti {
            self.takili = (self.bitti, 0);
        } else {
            self.takili.1 += 1;
            if self.takili.1 >= TAKILMA {
                self.takili.1 = 0;
                self.olu = !self.kur();
            }
        }
        var && !self.olu
    }

    /// Mbit/s ve çift yön; hat yoksa 0.
    pub fn hiz(&self) -> (u32, bool) {
        let s = self.bus.r8(PHY_STATUS);
        let h = match s {
            0xFF => 0,
            _ if s & 0x02 == 0 => 0,
            _ if s & 0x10 != 0 => 1000,
            _ if s & 0x08 != 0 => 100,
            _ => 10,
        };
        (h, s & 1 != 0)
    }

    pub fn recv(&mut self, out: &mut [u8]) -> Option<usize> {
        if self.olu {
            return None;
        }
        for _ in 0..N {
            let i = self.rx;
            let s = self.mem.opts1(false, i);
            if s & OWN != 0 {
                break;
            }
            // Boy 4 baytlık FCS'yi de sayar.
            let n = ((s & LEN) as usize).saturating_sub(4);
            let iyi = s & RX_ERR == 0 && s & TEK == TEK && (14..=MAX_FRAME).contains(&n) && n <= out.len();
            if iyi {
                unsafe { copy_nonoverlapping(self.mem.buf(false, i), out.as_mut_ptr(), n) };
            }
            self.mem.ver(false, i, OWN | BUF as u32);
            self.rx = (i + 1) % N;
            if iyi {
                return Some(n);
            }
        }
        // Kesme kapalı olsa da olaylar birikir; "halka doldu" silinmezse kart almayı sürdürmeyebilir.
        let st = self.bus.r16(INTR_STATUS);
        if st == 0xFFFF {
            self.canli();
        } else if st != 0 {
            self.bus.w16(INTR_STATUS, st);
        }
        // Kart meşgulken yazılan zil kaçabilir.
        self.topla();
        if self.tx != self.bitti {
            self.bus.w8(TX_POLL, 0x40);
        }
        None
    }

    pub fn send(&mut self, f: &[u8]) -> bool {
        if self.olu || !(14..=MAX_FRAME).contains(&f.len()) {
            return false;
        }
        self.topla();
        if self.tx - self.bitti >= N - 1 {
            return false;
        }
        let i = self.tx % N;
        let n = f.len().max(MIN_WIRE);
        unsafe {
            let b = self.mem.buf(true, i);
            copy_nonoverlapping(f.as_ptr(), b, f.len());
            write_bytes(b.add(f.len()), 0, n - f.len());
        }
        self.mem.ver(true, i, OWN | TEK | n as u32);
        self.tx += 1;
        self.bus.w8(TX_POLL, 0x40);
        true
    }

    /// DMA'yı durdurur. `false`: kart durduğunu bildirmedi, bellek geri verilmemeli.
    pub fn shut(&mut self) -> bool {
        self.olu = true;
        self.birak()
    }

    fn canli(&mut self) -> bool {
        self.olu |= self.bus.r32(TX_CONFIG) == u32::MAX;
        !self.olu
    }

    fn topla(&mut self) {
        while self.bitti != self.tx && self.mem.opts1(true, self.bitti % N) & OWN == 0 {
            self.bitti += 1;
        }
    }

    // --------------------------------------------------------------- Dolaylı yazmaçlar

    fn set8(&self, o: usize, set: u8, sil: u8) {
        self.bus.w8(o, self.bus.r8(o) & !sil | set);
    }

    /// Önceki yazmaları karta iter.
    fn it(&self) {
        self.bus.r8(CHIP_CMD);
    }

    fn bekle(&self, o: usize, us: u64, n: u32, olur: impl Fn(&B) -> bool) -> bool {
        for _ in 0..n {
            if olur(&self.bus) {
                return true;
            }
            self.bus.udelay(us);
        }
        let r = olur(&self.bus);
        if !r {
            self.gec.set(o);
        }
        r
    }

    /// `BUSY` biti `var` olana dek.
    fn mesgul(&self, o: usize, var: bool, us: u64, n: u32) -> bool {
        self.bekle(o, us, n, |b| (b.r32(o) & BUSY != 0) == var)
    }

    fn eri_yaz(&self, a: u32, maske: u32, v: u32) {
        self.bus.w32(ERIDR, v);
        self.bus.w32(ERIAR, BUSY | maske | a);
        self.mesgul(ERIAR, false, 100, 100);
    }
    fn eri_oku(&self, a: u32) -> u32 {
        self.bus.w32(ERIAR, ERI_1111 | a);
        if self.mesgul(ERIAR, true, 100, 100) { self.bus.r32(ERIDR) } else { !0 }
    }
    fn eri(&self, a: u32, set: u32, sil: u32) {
        let v = self.eri_oku(a);
        self.eri_yaz(a, ERI_1111, v & !sil | set);
    }

    fn mac_ocp_yaz(&self, r: u32, v: u32) {
        self.bus.w32(OCPDR, BUSY | r << 15 | v & 0xFFFF);
    }
    fn mac_ocp_oku(&self, r: u32) -> u32 {
        self.bus.w32(OCPDR, r << 15);
        self.bus.r32(OCPDR) & 0xFFFF
    }
    fn mac_ocp(&self, r: u32, sil: u32, set: u32) {
        let v = self.mac_ocp_oku(r);
        self.mac_ocp_yaz(r, v & !sil | set);
    }

    fn phy_yaz(&mut self, r: u32, v: u32) {
        let a = self.phy_adres(r);
        if self.cip == Cip::G && a == PHY_STD {
            // PHY kapanırken iç işlemcisinin kesmeleri kapalı olmalı.
            let acik = v & BMCR_RESET != 0 || v & BMCR_PDOWN == 0;
            let b = 0xFC00_0000;
            self.eri(0x1A8, if acik { b } else { 0 }, if acik { 0 } else { b });
        }
        self.bus.w32(GPHY_OCP, BUSY | a << 15 | v & 0xFFFF);
        self.mesgul(GPHY_OCP, false, 25, 10);
    }
    fn phy_oku(&self, r: u32) -> u32 {
        self.bus.w32(GPHY_OCP, self.phy_adres(r) << 15);
        if self.mesgul(GPHY_OCP, true, 25, 10) { self.bus.r32(GPHY_OCP) & 0xFFFF } else { 0xFFFF }
    }
    /// 0'dan başka sayfalarda yazmaçlar 0x10'dan başlar.
    fn phy_adres(&self, r: u32) -> u32 {
        self.ocp + 2 * if self.ocp == PHY_STD { r } else { r - 0x10 }
    }
    fn sayfa<R>(&mut self, s: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let eski = core::mem::replace(&mut self.ocp, if s != 0 { s << 4 } else { PHY_STD });
        let r = f(self);
        self.ocp = eski;
        r
    }
    fn phy_ayar(&mut self, s: u32, r: u32, sil: u32, set: u32) {
        self.sayfa(s, |k| {
            let v = k.phy_oku(r);
            k.phy_yaz(r, v & !sil | set);
        });
    }
    /// PHY'nin parametre belleği.
    fn phy_param(&mut self, p: u32, sil: u32, set: u32) {
        self.sayfa(0xA43, |k| {
            k.phy_yaz(0x13, p);
            let v = k.phy_oku(0x14);
            k.phy_yaz(0x14, v & !sil | set);
        });
    }

    /// PCIe tarafının PHY'si: (yazmaç, silinen, konan).
    fn ephy(&self, t: &[(u32, u32, u32)]) {
        for &(r, sil, set) in t {
            self.bus.w32(EPHYAR, r << 16);
            let v = if self.mesgul(EPHYAR, true, 10, 100) { self.bus.r32(EPHYAR) & 0xFFFF } else { 0xFFFF };
            self.bus.w32(EPHYAR, BUSY | v & !sil | set | r << 16);
            self.mesgul(EPHYAR, false, 10, 100);
            self.bus.udelay(10);
        }
    }

    // --------------------------------------------------------------- Açılış

    fn kesme_yok(&self) {
        self.bus.w16(INTR_MASK, 0);
        self.bus.w16(INTR_STATUS, 0xFFFF);
        self.it();
    }

    fn sifirla(&self) -> bool {
        self.bus.w8(CHIP_CMD, CMD_RESET);
        self.bekle(CHIP_CMD, 100, 100, |b| b.r8(CHIP_CMD) & CMD_RESET == 0)
    }

    /// Alıcıyı kapatıp içerideki kuyrukların boşalmasını bekler.
    fn kapi_kapat(&self) {
        self.bus.w32(MISC, self.bus.r32(MISC) | RXDV_GATED);
        self.bus.udelay(2000);
        self.bekle(TX_CONFIG, 100, 42, |b| b.r32(TX_CONFIG) & TXCFG_EMPTY != 0);
        self.bekle(MCU, 100, 42, |b| b.r8(MCU) & MCU_EMPTY == MCU_EMPTY);
    }

    /// Kartı, makine kapalıyken onu kullanan iç yazılımdan alır.
    fn devral(&self) {
        self.kapi_kapat();
        self.set8(CHIP_CMD, 0, CMD_TX | CMD_RX);
        self.bus.udelay(1000);
        self.set8(MCU, 0, MCU_OOB);
        let hazir = |b: &B| b.r8(MCU) & MCU_LIST_RDY != 0;
        self.mac_ocp(0xE8DE, 1 << 14, 0);
        self.bekle(MCU, 100, 42, hazir);
        self.mac_ocp(0xE8DE, 0, 1 << 15);
        self.bekle(MCU, 100, 42, hazir);
    }

    fn mac_oku(&self) -> Option<[u8; 6]> {
        let gecerli = |m: &[u8; 6]| *m != [0; 6] && m[0] & 1 == 0;
        let (a, b) = (self.eri_oku(0xE0).to_le_bytes(), self.eri_oku(0xE4).to_le_bytes());
        let m = [a[0], a[1], a[2], a[3], b[0], b[1]];
        Some(m).filter(gecerli).or_else(|| Some(core::array::from_fn(|i| self.bus.r8(MAC0 + i))).filter(gecerli))
    }

    fn mac_yaz(&self) {
        let m = self.mac;
        self.kilit(false);
        self.bus.w32(MAC4, u32::from_le_bytes([m[4], m[5], 0, 0]));
        self.it();
        self.bus.w32(MAC0, u32::from_le_bytes([m[0], m[1], m[2], m[3]]));
        self.it();
        self.kilit(true);
    }

    fn kilit(&self, kapali: bool) {
        self.bus.w8(CFG9346, if kapali { 0 } else { 0xC0 });
    }

    fn phy(&mut self) {
        // Linux kapanırken PHY'yi uyutur; yeniden başlatınca öyle kalabilir.
        let b = self.phy_oku(BMCR);
        if b & BMCR_PDOWN != 0 {
            self.phy_yaz(BMCR, b & !BMCR_PDOWN);
            self.bus.udelay(20_000);
        }
        match self.cip {
            Cip::G => {
                let r = self.sayfa(0xA46, |k| k.phy_oku(0x10)) & 1 << 8 != 0;
                self.phy_ayar(0xBCC, 0x12, if r { 1 << 15 } else { 0 }, if r { 0 } else { 1 << 15 });
                let r = self.sayfa(0xA46, |k| k.phy_oku(0x13)) & 1 << 8 != 0;
                self.phy_ayar(0xC41, 0x15, if r { 0 } else { 1 << 1 }, if r { 1 << 1 } else { 0 });
                self.phy_ayar(0xA44, 0x11, 0, 1 << 3 | 1 << 2);
                self.phy_ayar(0xBCC, 0x14, 1 << 8, 0);
                self.phy_ayar(0xA44, 0x11, 0, 1 << 7 | 1 << 6);
                self.phy_param(0x8084, 0x6000, 0);
                self.phy_ayar(0xA43, 0x10, 0, 0x1003);
                self.phy_ayar(0xA4B, 0x11, 0, 1 << 2);
                self.phy_param(0x8012, 0, 0x8000);
                self.phy_ayar(0xC42, 0x11, 1 << 13, 1 << 14);
                // Anahtarlamalı regülatörün verimi
                for (s, r, v) in [
                    (0xBCD, 0x14, 0x5065), (0xBCD, 0x14, 0xD065), (0xBC8, 0x11, 0x5655), (0xBCD, 0x14, 0x1065),
                    (0xBCD, 0x14, 0x9065), (0xBCD, 0x14, 0x1065),
                ] {
                    self.sayfa(s, |k| k.phy_yaz(r, v));
                }
                self.phy_ayar(0xA43, 0x10, 1 << 2, 0);
            }
            Cip::Gu => {}
            Cip::H => {
                self.phy_param(0x808A, 0x3F, 0x0A);
                self.phy_param(0x0811, 0, 0x0800);
                self.phy_ayar(0xA42, 0x16, 0, 0x0002);
                self.phy_ayar(0xA44, 0x11, 0, 1 << 11);
                // Kartın fabrikada yakılmış ADC düzeltmesi
                self.mac_ocp_yaz(0xDD02, 0x807D);
                let (a, b) = (self.mac_ocp_oku(0xDD02), self.mac_ocp_oku(0xDD00));
                let d = b >> 1 & 0x7FF8 | b & 7 | if a & 1 << 7 != 0 { 1 << 15 } else { 0 };
                if d != 0xFFFF {
                    self.sayfa(0xBCF, |k| k.phy_yaz(0x16, d));
                }
                let n = (self.sayfa(0xBCD, |k| k.phy_oku(0x16)) & 0xF).saturating_sub(3);
                self.sayfa(0xBCD, |k| k.phy_yaz(0x17, n * 0x1111));
                self.phy_ayar(0xA44, 0x11, 1 << 7, 0);
                self.phy_ayar(0xA43, 0x10, 1 << 0, 0);
                self.phy_ayar(0xA43, 0x10, 1 << 2, 0);
            }
        }
        self.phy_ayar(0xA43, 0x11, 0, 1 << 4);
        let b = self.phy_oku(BMCR);
        self.phy_yaz(BMCR, b | BMCR_RESET | if b & BMCR_ANENABLE != 0 { BMCR_ANRESTART } else { 0 });
        for _ in 0..600 {
            self.bus.udelay(1000);
            if self.phy_oku(BMCR) & BMCR_RESET == 0 {
                return;
            }
        }
        self.gec.set(GPHY_OCP);
    }

    /// 10/100/1000 ve akış denetimi önerir. Güç tasarrufu (EEE) önerilmez: hattı düşürebiliyor.
    fn gorus(&mut self) {
        let v = self.phy_oku(ADVERTISE);
        self.phy_yaz(ADVERTISE, v & !0x0FE0 | 0x0DE1);
        let v = self.phy_oku(CTRL1000);
        self.phy_yaz(CTRL1000, v & !0x0300 | 0x0200);
        self.sayfa(0xA5D, |k| k.phy_yaz(0x10, 0));
        let v = self.phy_oku(BMCR);
        self.phy_yaz(BMCR, v & !(BMCR_ISOLATE | BMCR_PDOWN) | BMCR_ANENABLE | BMCR_ANRESTART);
    }

    fn birak(&self) -> bool {
        self.kesme_yok();
        self.bus.w32(RX_CONFIG, self.bus.r32(RX_CONFIG) & !ACCEPT_MASK);
        self.kapi_kapat();
        self.bus.udelay(2000);
        self.sifirla()
    }

    /// Sıfırlar, halkaları baştan kurar ve alıp vermeyi açar.
    fn kur(&mut self) -> bool {
        if !self.birak() {
            return false;
        }
        self.mem.kur();
        (self.rx, self.tx, self.bitti, self.takili) = (0, 0, 0, (0, 0));
        let h = self.cip == Cip::H;
        self.kilit(false);
        if h {
            self.mac_ocp(0xE092, 0xFF, 0);
        }
        self.set8(CONFIG2, 0, 1 << 7);
        self.set8(CONFIG5, 0, 1 << 0);
        self.bus.w16(CPLUS_CMD, self.cp_cmd);
        if h {
            self.mac_ocp_yaz(0xE048, 1500 + 14 + 0x20);
        }
        self.bus.w8(MAX_TX_PACKET, 0x27);
        if h {
            self.ephy(&[
                (0x1E, 0x0800, 0x0001), (0x1D, 0x0000, 0x0800), (0x05, 0xFFFF, 0x2089),
                (0x06, 0xFFFF, 0x5881), (0x04, 0xFFFF, 0x854A), (0x01, 0xFFFF, 0x068B),
            ]);
        }
        // FIFO boyları, durdurma eşikleri, uyanma gecikmesi
        self.eri_yaz(0xC8, ERI_1111, 0x08_0002);
        self.eri_yaz(0xE8, ERI_1111, 0x10_0006);
        self.eri_yaz(0xCC, ERI_0001, 0x38);
        self.eri_yaz(0xD0, ERI_0001, 0x48);
        self.gecikme();
        self.eri(0xDC, 0, 1);
        self.eri(0xDC, 1, 0);
        if h {
            self.eri(0xDC, 0x1C, 0);
            self.eri_yaz(0x5F0, ERI_0011, 0x4F87);
        } else {
            self.eri_yaz(0x2F8, ERI_0011, 0x1D8F);
        }
        self.bus.w32(MISC, self.bus.r32(MISC) & !RXDV_GATED);
        self.eri_yaz(0xC0, ERI_0011, 0);
        self.eri_yaz(0xB8, ERI_0011, 0);
        if h {
            self.set8(DLLPR, 0, 1 << 6);
            self.set8(MISC_1, 0, 1 << 6);
            self.set8(DLLPR, 0, 1 << 7);
        } else {
            self.eri(0x2FC, 0x01, 0x06);
        }
        self.eri(0x1B0, 0, 1 << 12);
        self.set8(CONFIG3, 0, 1 << 1);
        match self.cip {
            Cip::G => self.ephy(&[
                (0x00, 0x0008, 0x0000), (0x0C, 0x3FF0, 0x0820), (0x1E, 0x0000, 0x0001), (0x19, 0x8000, 0x0000),
            ]),
            Cip::Gu => self.ephy(&[
                (0x00, 0x0008, 0x0000), (0x0C, 0x3FF0, 0x0820), (0x19, 0xFFFF, 0x7C00), (0x1E, 0xFFFF, 0x20EB),
                (0x0D, 0xFFFF, 0x1666), (0x00, 0xFFFF, 0x10A3), (0x06, 0xFFFF, 0xF050), (0x04, 0x0000, 0x0010),
                (0x1D, 0x4000, 0x0000),
            ]),
            Cip::H => {
                let saat = self.sayfa(0xC42, |k| k.phy_oku(0x13)) & 0x3FFF;
                if saat > 0 {
                    self.mac_ocp(0xD412, 0x0FFF, 16_000_000 / saat & 0x0FFF);
                }
                self.mac_ocp(0xE056, 0x00F0, 0);
                self.mac_ocp(0xE052, 0x6000, 0x8008);
                self.mac_ocp(0xE0D6, 0x01FF, 0x017F);
                self.mac_ocp(0xD420, 0x0FFF, 0x047F);
                self.mac_ocp_yaz(0xE63E, 1);
                self.mac_ocp_yaz(0xE63E, 0);
                self.mac_ocp_yaz(0xC094, 0);
                self.mac_ocp_yaz(0xC09E, 0);
            }
        }
        self.bus.w16(INTR_MITIGATE, 0);
        self.mac_ocp(0xC0AC, 0, 0x1F80);
        self.bus.w16(RX_MAX_SIZE, 0x4000);
        for (o, a) in [(TX_DESC, self.mem.phys + 4096), (RX_DESC, self.mem.phys)] {
            self.bus.w32(o + 4, (a >> 32) as u32);
            self.bus.w32(o, a as u32);
        }
        self.kilit(true);
        self.it();
        self.bus.w8(CHIP_CMD, CMD_TX | CMD_RX);
        self.bus.w32(RX_CONFIG, RXCFG);
        self.bus.w32(TX_CONFIG, TXCFG);
        self.it();
        self.bus.w32(MAR0 + 4, !0);
        self.bus.w32(MAR0, !0);
        self.bus.w32(RX_CONFIG, RXCFG | ACCEPT);
        self.set8(EEE_LED, 0, 0x07);
        self.eri(0x1B0, 0, 0x03);
        true
    }

    /// Kartın kendi PCI ayar alanı üzerinden L0s/L1'e giriş gecikmesi.
    fn gecikme(&self) {
        self.bus.w32(CSIAR, 0x70C | 0xF000);
        if self.mesgul(CSIAR, true, 10, 100) {
            let v = self.bus.r32(CSIDR);
            self.bus.w32(CSIDR, v & 0x00FF_FFFF | 0x27 << 24);
            self.bus.w32(CSIAR, BUSY | 0x70C | 0xF000);
            self.mesgul(CSIAR, false, 10, 100);
        }
    }
}
