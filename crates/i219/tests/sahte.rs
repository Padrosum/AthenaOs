//! Açılış ve bağlantı adımları sahte karta karşı. Sahte kart, sürücünün dayandığı davranışları taklit
//! eder (kilit, PHY sayfaları, ULP, takılan halka); gerçek kartın yerini tutmaz.
use i219::{Hata, I219, Io, Nesil, nesil};
use std::cell::RefCell;
use std::collections::HashMap;

const CTRL: u32 = 0;
const STATUS: u32 = 8;
const CTRL_EXT: u32 = 0x18;
const MDIC: u32 = 0x20;
const TIPG: u32 = 0x410;
const EXTCNF: u32 = 0xF00;
const H2ME: u32 = 0x5B50;
const FWSM: u32 = 0x5B54;
const ME: u32 = 1 << 15;
const SERBEST: u32 = 1 << 6;

#[derive(Default)]
struct Kart {
    y: HashMap<u32, u32>,
    phy: HashMap<(u32, u32), u16>,
    sayfa: u32,
    us: u64,
    /// PHY uykuda: gücü kesilip verilmeden yanıt vermez.
    uykuda: bool,
    guc_kesildi: bool,
    /// Halkada iş kaldı: boşaltılmadan sıfırlanırsa kart ölür.
    dolu: bool,
    olu: bool,
    /// ME kilidi hiç bırakmaz.
    kilitli: bool,
    inatci: bool,
    dma: bool,
    yazilan: Vec<(u64, [u32; 4])>,
    sifirlama: u32,
    phy_sifirlama: u32,
    kilitsiz: u32,
}

struct Sahte(RefCell<Kart>);

impl Kart {
    fn al(&self, r: u32) -> u32 {
        self.y.get(&r).copied().unwrap_or(0)
    }
    fn mdic(&mut self, v: u32) {
        let (no, adres) = (v >> 16 & 31, v >> 21 & 31);
        let smbus = self.al(CTRL_EXT) & 1 << 11 != 0;
        if self.al(EXTCNF) & 1 << 5 == 0 {
            self.kilitsiz += 1;
        }
        if self.uykuda || smbus {
            self.y.insert(MDIC, v | 1 << 28 | 1 << 30);
            return;
        }
        let mut veri = v & 0xFFFF;
        if adres == 1 && no == 31 {
            self.sayfa = veri >> 5;
        } else {
            let s = if no > 15 { self.sayfa } else { 0 };
            assert!(s < 768 || adres == 1, "sayfa {s} yanlış adresten");
            if v & 1 << 26 != 0 {
                self.phy.insert((s, no), veri as u16);
            } else {
                veri = self.phy.get(&(s, no)).copied().unwrap_or(0).into();
            }
        }
        self.y.insert(MDIC, v & 0xFFFF_0000 | veri | 1 << 28);
    }
}

impl Io for Sahte {
    fn oku(&self, r: u32) -> u32 {
        let k = self.0.borrow();
        if k.olu { u32::MAX } else { k.al(r) }
    }
    fn yaz(&self, r: u32, v: u32) {
        let mut k = self.0.borrow_mut();
        let eski = k.al(r);
        match r {
            MDIC => return k.mdic(v),
            CTRL => {
                if v & 1 << 26 != 0 {
                    k.sifirlama += 1;
                    k.olu |= k.dolu;
                    let (fwsm, h2me) = (k.al(FWSM), k.al(H2ME));
                    k.y.clear();
                    k.y.extend([(FWSM, fwsm), (H2ME, h2me), (STATUS, 1 << 9)]);
                    if k.inatci {
                        k.y.insert(CTRL, 1 << 26);
                    }
                    return;
                }
                if v >> 31 != 0 {
                    k.phy_sifirlama += 1;
                    *k.y.entry(STATUS).or_default() |= 1 << 9;
                }
                if eski & 1 << 16 != 0 && v & 1 << 16 == 0 {
                    k.guc_kesildi = true;
                    k.uykuda = false;
                    *k.y.entry(CTRL_EXT).or_default() |= 1 << 2;
                }
            }
            EXTCNF if k.kilitli => return,
            H2ME if v & 1 << 12 != 0 && v & 1 << 11 == 0 => {
                k.uykuda = false;
                *k.y.entry(FWSM).or_default() &= !(1 << 10);
            }
            0x3818 if k.dma => k.dolu = false,
            _ => {}
        }
        k.y.insert(r, v);
    }
    fn ayar(&self, r: u8) -> u16 {
        if r == 0xE4 { u16::from(self.0.borrow().dolu) << 8 } else { 0x8086 }
    }
    fn dma(&self, acik: bool) {
        self.0.borrow_mut().dma = acik;
    }
    fn bellek_yaz(&self, a: u64, v: [u32; 4]) -> bool {
        self.0.borrow_mut().yazilan.push((a, v));
        true
    }
    fn us(&self, us: u64) {
        self.0.borrow_mut().us += us;
    }
}

fn kart(n: Nesil, f: impl FnOnce(&mut Kart)) -> I219<Sahte> {
    let mut k = Kart::default();
    k.y.insert(FWSM, SERBEST);
    k.phy.extend([((0, 2), 0x0154), ((0, 3), 0x00A0)]);
    f(&mut k);
    I219::new(Sahte(RefCell::new(k)), n)
}
fn phy(k: &I219<Sahte>, s: u32, no: u32) -> u16 {
    k.io.0.borrow().phy.get(&(s, no)).copied().unwrap_or(0)
}

#[test]
fn kimlikler() {
    assert_eq!(nesil(0x156F), Some(Nesil::Spt));
    assert_eq!(nesil(0x15BB), Some(Nesil::Cnp));
    assert_eq!(nesil(0x15FB), Some(Nesil::Tgp));
    assert_eq!(nesil(0x1A1E), Some(Nesil::Adp));
    assert_eq!(nesil(0x550A), Some(Nesil::Mtp));
    // 82574, I217, I218, I225
    for d in [0x10D3, 0x153A, 0x155A, 0x15A3, 0x15F2, 0x15F3] {
        assert_eq!(nesil(d), None, "{d:x}");
    }
}

#[test]
fn olagan_acilis_phy_sifirlamaz() {
    let k = kart(Nesil::Cnp, |_| {});
    assert_eq!(k.ac(), Ok(()));
    let s = k.io.0.borrow();
    assert_eq!((s.sifirlama, s.phy_sifirlama, s.guc_kesildi), (1, 0, false));
    assert_eq!(s.kilitsiz, 0, "PHY'ye kilitsiz erişildi");
    assert_eq!(s.al(EXTCNF) & 1 << 5, 0, "kilit bırakılmadı");
    assert_eq!(s.al(CTRL) & (1 << 6 | 1 << 11 | 1 << 12 | 1 << 26), 1 << 6);
    assert!(!s.dma);
    assert!(s.us < 1_000_000, "{} µs", s.us);
    drop(s);
    assert_eq!(phy(&k, 0, 0) & 0x1E00, 0x1200);
    assert_eq!((phy(&k, 0, 4), phy(&k, 0, 9)), (0x01E1, 0x0200));
}

#[test]
fn uyuyan_phy_uyanir() {
    let k = kart(Nesil::Tgp, |k| k.uykuda = true);
    assert_eq!(k.ac(), Ok(()));
    let s = k.io.0.borrow();
    assert!(s.guc_kesildi);
    assert_eq!((s.phy_sifirlama, s.al(CTRL_EXT) & 1 << 11), (1, 0));
}

#[test]
fn ulp_bitleri_temizlenir() {
    let k = kart(Nesil::Spt, |k| k.phy.extend([((779, 16), 0x0114)]));
    assert_eq!(k.ac(), Ok(()));
    assert_eq!(phy(&k, 779, 16), 1);
    assert_eq!(k.io.0.borrow().phy_sifirlama, 1);
}

#[test]
fn me_ulpden_cikarir() {
    let k = kart(Nesil::Cnp, |k| {
        k.uykuda = true;
        k.y.insert(FWSM, ME | SERBEST | 1 << 10);
    });
    assert_eq!(k.ac(), Ok(()));
    let s = k.io.0.borrow();
    assert!(!s.guc_kesildi);
    assert_eq!(s.al(H2ME) & 1 << 12, 0);
}

#[test]
fn me_engellerse_phy_hatasi() {
    let k = kart(Nesil::Cnp, |k| {
        k.uykuda = true;
        k.y.insert(FWSM, ME);
    });
    assert_eq!(k.ac(), Err(Hata::Phy));
    assert!(!k.io.0.borrow().guc_kesildi);
}

#[test]
fn dolu_halka_sifirlamadan_once_bosalir() {
    let k = kart(Nesil::Cnp, |k| {
        k.dolu = true;
        k.y.extend([(0x3800, 0x1000), (0x3804, 1), (0x3808, 64 * 16), (0x3818, 63)]);
    });
    assert_eq!(k.ac(), Ok(()));
    let s = k.io.0.borrow();
    assert_eq!(s.yazilan, [(0x1_0000_1000 + 63 * 16, [0x1000, 1, 1 << 25 | 512, 0])]);
    assert!(!s.olu);
}

#[test]
fn bozuk_kartlar() {
    assert_eq!(kart(Nesil::Cnp, |k| k.olu = true).ac(), Err(Hata::Yok));
    assert_eq!(kart(Nesil::Cnp, |k| k.kilitli = true).ac(), Err(Hata::Kilit));
    let k = kart(Nesil::Cnp, |k| k.inatci = true);
    assert_eq!(k.ac(), Err(Hata::Sifirlama));
    assert!(!k.kapat());
}

#[test]
fn hiza_gore_ayar() {
    for (durum, hat, bosluk, pll, gosterge) in [
        (0x83, (1000, true), 0x08, 0x0FA, 0x18 << 2),
        (0x43, (100, true), 0x0C, 0x3E8, 0xC023),
        (0x02, (10, false), 0xFF, 0x3E8, 0xC023),
    ] {
        let k = kart(Nesil::Cnp, |_| {});
        k.ac().unwrap();
        assert_eq!(k.hat(), None);
        k.io.yaz(TIPG, 0x0060_2008);
        k.io.yaz(STATUS, durum);
        assert_eq!(k.hat(), Some(hat));
        assert_eq!(k.baglandi(hat), Ok(()));
        assert_eq!(k.io.oku(TIPG), 0x0060_2000 | bosluk);
        assert_eq!((phy(&k, 772, 28), phy(&k, 776, 20)), (pll, gosterge));
        assert_eq!(k.io.0.borrow().kilitsiz, 0);
    }
}

#[test]
fn baglanti_kilit_doluyken_beklemez() {
    let k = kart(Nesil::Cnp, |k| {
        k.y.insert(EXTCNF, 1 << 5);
        k.kilitli = true;
    });
    assert_eq!(k.baglandi((1000, true)), Err(Hata::Kilit));
    assert!(k.io.0.borrow().us <= 2000);
}
