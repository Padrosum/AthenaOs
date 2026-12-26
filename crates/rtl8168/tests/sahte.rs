//! Sürücü sahte karta karşı: açılış sırası, halkalar, taşma, kablo, takılma ve ölü kart.
//! Sahte kart yazmaçların belgelenmiş davranışını taklit eder; gerçek kartın yerini tutmaz.
use rtl8168::{BELLEK, Bellek, Bus, Cip, Hata, MAX_FRAME, N, Rtl, cip};
use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const MAC: [u8; 6] = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
const BUSY: u32 = 1 << 31;

struct Kart {
    y: Vec<u8>,
    xid: u32,
    eri: HashMap<u32, u32>,
    ocp: HashMap<u32, u32>,
    phy: HashMap<u32, u32>,
    ephy: HashMap<u32, u32>,
    rx: usize,
    tx: usize,
    hat: Vec<Vec<u8>>,
    kablo: bool,
    /// Gönderim durur: zil duyulmaz.
    sagir: bool,
    olu: bool,
    /// Sıfırlama biti hiç inmez.
    inatci: bool,
    reset: usize,
    dusen: usize,
    hata: Vec<String>,
}

#[derive(Clone)]
struct Sim(Rc<RefCell<Kart>>);

impl Kart {
    fn g(&self, o: usize) -> u32 {
        u32::from_le_bytes(self.y[o..o + 4].try_into().unwrap())
    }
    fn p(&mut self, o: usize, v: u32) {
        self.y[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn halka(&self, o: usize, i: usize) -> *mut u32 {
        let a = (self.g(o) as u64 | (self.g(o + 4) as u64) << 32) as usize;
        assert_eq!(a % 256, 0, "halka hizasız");
        (a as *mut u32).wrapping_add(i * 4)
    }
    fn kapali(&self) -> bool {
        self.g(0xF0) & 1 << 19 != 0
    }
    fn gonder(&mut self) {
        if self.sagir || self.y[0x37] & 4 == 0 {
            return;
        }
        loop {
            let d = self.halka(0x20, self.tx);
            unsafe {
                let s = d.read_volatile();
                if s & BUSY == 0 {
                    return;
                }
                assert_eq!(s >> 28 & 3, 3, "ilk ve son biti yok");
                let a = (d.add(2) as *const u64).read_volatile() as *const u8;
                self.hat.push(std::slice::from_raw_parts(a, (s & 0x3FFF) as usize).to_vec());
                d.write_volatile(s & !BUSY);
                self.tx = if s & 1 << 30 != 0 { 0 } else { self.tx + 1 };
            }
        }
    }
    fn gelen(&mut self, f: &[u8], ek: u32) {
        if self.y[0x37] & 8 == 0 || self.kapali() || self.g(0x44) & 0x0A != 0x0A {
            self.dusen += 1;
            return;
        }
        let d = self.halka(0xE4, self.rx);
        unsafe {
            let s = d.read_volatile();
            if s & BUSY == 0 {
                self.y[0x3E] |= 0x10;
                self.dusen += 1;
                return;
            }
            assert_eq!(s & 0x3FFF, 2048);
            let a = (d.add(2) as *const u64).read_volatile() as *mut u8;
            let n = f.len().min(2044);
            std::ptr::copy_nonoverlapping(f.as_ptr(), a, n);
            d.write_volatile(s & 1 << 30 | 3 << 28 | ek | (n + 4) as u32);
            self.rx = if s & 1 << 30 != 0 { 0 } else { self.rx + 1 };
            self.y[0x3E] |= 1;
        }
    }
}

impl Bus for Sim {
    fn r8(&self, o: usize) -> u8 {
        let k = self.0.borrow();
        match o {
            _ if k.olu => 0xFF,
            0x6C => if k.kablo { 0x13 } else { 0 },
            0xD3 => k.y[o] | 2 | if k.kapali() { 0x30 } else { 0 },
            _ => k.y[o],
        }
    }
    fn r16(&self, o: usize) -> u16 {
        u16::from_le_bytes([self.r8(o), self.r8(o + 1)])
    }
    fn r32(&self, o: usize) -> u32 {
        assert_eq!(o % 4, 0);
        let k = self.0.borrow();
        match o {
            _ if k.olu => !0,
            0x40 => k.xid << 20 | k.g(o) & 0x030F_FFFF & !(0xFCF << 20) | 1 << 11,
            _ => k.g(o),
        }
    }
    fn w8(&self, o: usize, v: u8) {
        let k = &mut *self.0.borrow_mut();
        if (0x51..=0x56).contains(&o) && k.y[0x50] != 0xC0 {
            k.hata.push(format!("kilitliyken {o:#x} yazıldı"));
        }
        k.y[o] = v;
        if o == 0x37 && v & 0x10 != 0 && !k.inatci {
            k.y[o] = 0;
            (k.rx, k.tx) = (0, 0);
            k.reset += 1;
            k.p(0x44, 0);
        }
        if o == 0x38 && v & 0x40 != 0 {
            k.gonder();
        }
    }
    fn w16(&self, o: usize, v: u16) {
        let k = &mut *self.0.borrow_mut();
        if o == 0x3E {
            // 1 yazmak siler.
            k.y[o] &= !(v as u8);
            k.y[o + 1] &= !((v >> 8) as u8);
        } else {
            k.y[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
    }
    fn w32(&self, o: usize, v: u32) {
        assert_eq!(o % 4, 0);
        let k = &mut *self.0.borrow_mut();
        let adres = v >> 15 & 0xFFFF;
        k.p(o, v);
        match (o, v & BUSY != 0) {
            (0x00 | 0x04, _) if k.y[0x50] != 0xC0 => k.hata.push("kilitliyken MAC yazıldı".into()),
            (0x74, true) => {
                let maske = (0..4).filter(|i| v >> (12 + i) & 1 != 0).fold(0u32, |m, i| m | 0xFF << (8 * i));
                let e = k.eri.entry(v & 0xFFF).or_default();
                *e = *e & !maske | u32::from_le_bytes(k.y[0x70..0x74].try_into().unwrap()) & maske;
                k.p(o, v & !BUSY);
            }
            (0x74, false) => {
                let e = k.eri.get(&(v & 0xFFF)).copied().unwrap_or(0);
                k.p(0x70, e);
                k.p(o, v | BUSY);
            }
            (0xB0, true) => _ = k.ocp.insert(adres, v & 0xFFFF),
            (0xB0, false) => {
                let e = k.ocp.get(&adres).copied().unwrap_or(0);
                k.p(o, e);
            }
            (0xB8, true) => {
                // PHY sıfırlaması kendiliğinden biter.
                k.phy.insert(adres, v & if adres == 0xA400 { 0x7FFF } else { 0xFFFF });
                k.p(o, v & !BUSY);
            }
            (0xB8, false) => {
                let e = k.phy.get(&adres).copied().unwrap_or(0);
                k.p(o, BUSY | e);
            }
            (0x80, true) => {
                k.ephy.insert(v >> 16 & 0x1F, v & 0xFFFF);
                k.p(o, v & !BUSY);
            }
            (0x80, false) => {
                let e = k.ephy.get(&(v >> 16 & 0x1F)).copied().unwrap_or(0);
                k.p(o, BUSY | e);
            }
            (0x68, _) => k.p(o, v ^ BUSY),
            _ => {}
        }
    }
    fn udelay(&self, _: u64) {}
}

struct Deney {
    s: Sim,
    r: Rtl<Sim>,
    p: *mut u8,
}

const YER: Layout = match Layout::from_size_align(BELLEK, 4096) {
    Ok(l) => l,
    Err(_) => panic!(),
};

fn sim(xid: u32) -> Sim {
    let mut k = Kart {
        y: vec![0; 256], xid, eri: HashMap::new(), ocp: HashMap::new(), phy: HashMap::new(), ephy: HashMap::new(),
        rx: 0, tx: 0, hat: vec![], kablo: true, sagir: false, olu: false, inatci: false, reset: 0, dusen: 0, hata: vec![],
    };
    k.eri.insert(0xE0, u32::from_le_bytes(MAC[..4].try_into().unwrap()));
    k.eri.insert(0xE4, u32::from_le_bytes([MAC[4], MAC[5], 0, 0]));
    k.phy.insert(0xA400, 0x1800); // uyuyan PHY
    Sim(Rc::new(RefCell::new(k)))
}

fn ac(s: Sim) -> Result<Deney, Hata> {
    let p = unsafe { alloc_zeroed(YER) };
    match unsafe { Rtl::new(s.clone(), Bellek { ptr: p, phys: p as u64 }) } {
        Ok(r) => Ok(Deney { s, r, p }),
        Err(e) => {
            unsafe { dealloc(p, YER) };
            Err(e)
        }
    }
}

impl Drop for Deney {
    fn drop(&mut self) {
        unsafe { dealloc(self.p, YER) };
    }
}

fn kare(n: usize, tohum: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + tohum) as u8).collect()
}

#[test]
fn acilis() {
    for (xid, c) in [(0x541, Cip::H), (0x4C0, Cip::G), (0x509, Cip::Gu)] {
        let mut d = ac(sim(xid)).unwrap();
        assert_eq!((d.r.cip(), d.r.mac(), d.r.gec.get()), (c, MAC, 0));
        assert!(d.r.link());
        assert_eq!(d.r.hiz(), (1000, true));
        let k = d.s.0.borrow();
        assert_eq!(k.hata, Vec::<String>::new());
        assert_eq!(k.y[..6], MAC);
        let phy = |a: u32| k.phy[&a];
        assert_eq!(phy(0xA400) & 0x1800, 0x1000, "PHY uyandı, görüşme açık");
        assert_eq!((phy(0xA408), phy(0xA412), phy(0xA5D0)), (0x0DE1, 0x0200, 0), "10/100/1000, EEE yok");
        assert_eq!(k.y[0x50], 0, "yazmaçlar kilitli bırakıldı");
        assert_eq!(k.y[0x3C..0x3E], [0, 0], "kesme kapalı");
    }
}

#[test]
fn taninmayan_ve_yanitsiz() {
    assert_eq!(cip(!0), Err(Hata::Yok));
    assert_eq!(ac(sim(0x2C1)).err(), Some(Hata::Taninmadi(0x2C1)));
    let s = sim(0x541);
    s.0.borrow_mut().inatci = true;
    assert_eq!(ac(s).err(), Some(Hata::Reset));
    let s = sim(0x541);
    s.0.borrow_mut().eri.clear();
    assert_eq!(ac(s).err(), Some(Hata::Mac));
}

#[test]
fn gidip_gelme() {
    let mut d = ac(sim(0x541)).unwrap();
    let mut b = [0; MAX_FRAME];
    // Halka birkaç kez döner.
    for i in 0..3 * N + 5 {
        let f = kare(14 + i * 13 % 1501, i);
        assert!(d.r.send(&f));
        let g = d.s.0.borrow_mut().hat.pop().unwrap();
        assert_eq!(g.len(), f.len().max(60));
        assert_eq!(g[..f.len()], f);
        assert!(g[f.len()..].iter().all(|x| *x == 0), "dolgu sızdırmaz");
        d.s.0.borrow_mut().gelen(&g, 0);
        assert_eq!(d.r.recv(&mut b), Some(g.len()));
        assert_eq!(b[..g.len()], g);
        assert_eq!(d.r.recv(&mut b), None);
    }
    assert!(!d.r.send(&[0; 13]) && !d.r.send(&[0; MAX_FRAME + 1]));
    assert_eq!(d.s.0.borrow().dusen, 0);
}

#[test]
fn bozuk_ve_buyuk_atlanir() {
    let mut d = ac(sim(0x541)).unwrap();
    let mut b = [0; MAX_FRAME];
    {
        let mut k = d.s.0.borrow_mut();
        k.gelen(&kare(100, 1), 1 << 21);
        k.gelen(&kare(1600, 2), 0);
        k.gelen(&kare(5, 3), 0);
        k.gelen(&kare(200, 4), 0);
    }
    assert_eq!(d.r.recv(&mut b), Some(200));
    assert_eq!(b[..200], kare(200, 4));
    assert_eq!(d.r.recv(&mut b), None);
}

#[test]
fn tasan_halka_toparlanir() {
    let mut d = ac(sim(0x541)).unwrap();
    let mut b = [0; MAX_FRAME];
    for i in 0..N + 20 {
        d.s.0.borrow_mut().gelen(&kare(60, i), 0);
    }
    assert_eq!(d.s.0.borrow().dusen, 20);
    for i in 0..N {
        assert_eq!(d.r.recv(&mut b), Some(60));
        assert_eq!(b[..60], kare(60, i));
    }
    assert_eq!(d.r.recv(&mut b), None);
    assert_eq!(d.s.0.borrow().y[0x3E], 0, "taşma olayı silindi");
    d.s.0.borrow_mut().gelen(&kare(70, 9), 0);
    assert_eq!(d.r.recv(&mut b), Some(70));
}

#[test]
fn duran_gonderim() {
    let mut d = ac(sim(0x541)).unwrap();
    let f = kare(60, 0);
    d.s.0.borrow_mut().sagir = true;
    let n = (0..2 * N).take_while(|_| d.r.send(&f)).count();
    assert_eq!(n, N - 1, "dolan halka reddeder");
    let once = d.s.0.borrow().reset;
    // Kablo yokken beklemek takılma sayılmaz.
    d.s.0.borrow_mut().kablo = false;
    assert!((0..50).all(|_| !d.r.link()));
    assert_eq!(d.s.0.borrow().reset, once);
    {
        let mut k = d.s.0.borrow_mut();
        (k.kablo, k.sagir) = (true, false);
    }
    // Kaçan zil boş yoklamada yinelenir.
    assert_eq!(d.r.recv(&mut [0; MAX_FRAME]), None);
    assert_eq!(d.s.0.borrow().hat.len(), N - 1);
    d.s.0.borrow_mut().sagir = true;
    assert!(d.r.send(&f));
    (0..15).for_each(|_| _ = d.r.link());
    assert_eq!(d.s.0.borrow().reset, once + 1, "bir kez baştan kurulur");
    d.s.0.borrow_mut().sagir = false;
    assert!(d.r.link() && d.r.send(&kare(90, 5)));
    assert_eq!(d.s.0.borrow().hat.last(), Some(&kare(90, 5)));
    assert_eq!(d.s.0.borrow().hata, Vec::<String>::new());
}

#[test]
fn sokulen_ve_kapanan() {
    let mut d = ac(sim(0x541)).unwrap();
    assert!(d.r.shut());
    d.s.0.borrow_mut().gelen(&kare(60, 0), 0);
    assert_eq!(d.s.0.borrow().dusen, 1, "kapanınca DMA yok");
    let mut d = ac(sim(0x541)).unwrap();
    d.s.0.borrow_mut().olu = true;
    assert_eq!(d.r.recv(&mut [0; MAX_FRAME]), None);
    assert!(!d.r.link() && !d.r.send(&kare(60, 0)) && !d.r.shut());
}
