use pil::aml::{Aml, BELLEK, Deger, Donanim, EC, Hata, KAPI};
use pil::ec::{Ec, Kapilar};
use pil::{Akim, Pil, olabilir};

const DIZUSTU: &[u8] = include_bytes!("tablo/dizustu.aml");
const QEMU: &[u8] = include_bytes!("tablo/qemu.aml");

/// ThinkPad'inki gibi: 0x81'e yazılan sayfa 0xA0'dan görünür.
struct Sahte {
    ram: [u8; 256],
    uyku: u64,
    kapali: bool,
}

impl Sahte {
    fn yeni() -> Self {
        let mut ram = [0; 256];
        ram[0x38] = 0x80 | 0x40 | 5; // takılı, boşalıyor
        Self { ram, uyku: 0, kapali: false }
    }
    fn sayfa(&self) -> [u16; 6] {
        match self.ram[0x81] {
            0 => [4369, 5257, 0, 0, 0u16.wrapping_sub(1000), 12_000],
            1 => [0x8000, 0, 0, 0, 0, 0],
            2 => [5700, 11_520, 0, 0, 0, 1234],
            _ => [0x4241; 6],
        }
    }
}

impl Donanim for Sahte {
    fn oku(&mut self, uzay: u8, adres: u64, bayt: u8) -> Option<u64> {
        assert_eq!((uzay, bayt), (EC, 1));
        if self.kapali {
            return None;
        }
        let a = adres as usize;
        Some(match a {
            0xA0..0xAC => self.sayfa()[(a - 0xA0) / 2].to_le_bytes()[a % 2].into(),
            _ => self.ram[a].into(),
        })
    }
    fn yaz(&mut self, uzay: u8, adres: u64, bayt: u8, v: u64) -> Option<()> {
        assert_eq!((uzay, bayt), (EC, 1));
        assert_eq!(adres, 0x81, "yalnız sayfa seçilir");
        self.ram[0x81] = v as u8;
        Some(())
    }
    fn bekle(&mut self, us: u64) {
        self.uyku += us;
    }
}

#[test]
fn thinkpad_gibi() {
    assert!(olabilir(&[DIZUSTU]));
    let mut p = Pil::yeni(Sahte::yeni(), &[DIZUSTU]).unwrap();
    // _REG çağrılmadan ürün yazılımı pili göstermez.
    assert_eq!(p.oku(), Ok(None));
    assert_eq!(p.ec_ac(), Ec { veri: 0x162, komut: 0x166 });
    let d = p.oku().unwrap().unwrap();
    assert_eq!((d.yuzde, d.akim, d.kalan, d.dolu, d.tasarim), (83, Akim::Bosaliyor, 43_690, 52_570, 57_000));
    assert_eq!((d.guc, d.fis, d.dakika()), (12_000, 0, 218));

    // Fişe takıldı, doluyor.
    p.donanim().ram[0x38] = 0x80 | 0x20 | 5;
    p.donanim().ram[0x46] = 0x10;
    let d = p.oku().unwrap().unwrap();
    assert_eq!((d.akim, d.fis), (Akim::Doluyor, 1));

    // Çıkarıldı; denetleyici sustu; yeniden konuştu.
    p.donanim().ram[0x38] = 0;
    assert_eq!(p.oku(), Ok(None));
    p.donanim().kapali = true;
    assert_eq!(p.oku(), Err(Hata::Erisim(EC)));
    p.donanim().kapali = false;
    p.donanim().ram[0x38] = 0x80 | 5;
    assert_eq!(p.oku().unwrap().unwrap().akim, Akim::Duruyor);
}

#[test]
fn hazir_olmayan_pil_beklenir() {
    let mut s = Sahte::yeni();
    s.ram[0x38] = 0x8F; // EC daha ölçmedi
    let mut p = Pil::yeni(s, &[DIZUSTU]).unwrap();
    p.ec_ac();
    let d = p.oku().unwrap().unwrap();
    assert_eq!((d.dolu, d.yuzde, p.donanim().uyku), (-1, -1, 10_000_000));
}

#[test]
fn dil() {
    let mut a = Aml::yeni(Sahte::yeni(), 2);
    a.yukle(&DIZUSTU[36..]).unwrap();
    assert_eq!(a.cagir(&[*b"WNTF"], &[]), Ok(Deger::Sayi(1)));
    assert_eq!(a.cagir(&[*b"CESI"], &[]), Ok(Deger::Sayi(0x60_BEEF)));
    // Bitmeyen döngü ve sonsuz özyineleme yorumlayıcıyı kilitlemez.
    assert_eq!(a.cagir(&[*b"KOTU"], &[]), Err(Hata::Sinir));
    assert_eq!(a.cagir(&[*b"OZYI"], &[0]), Err(Hata::Sinir));
    assert_eq!(a.cagir(&[*b"CESI"], &[]), Ok(Deger::Sayi(0x60_BEEF)));
    assert_eq!(a.cagir(&[*b"HICC"], &[]), Err(Hata::Yok(*b"HICC")));
}

#[test]
fn paketli_pil() {
    let mut p = Pil::yeni(Sahte::yeni(), &[QEMU]).unwrap();
    // mAh bildiren pil gerilimle Wh'ye çevrilir.
    let d = p.oku().unwrap().unwrap();
    assert_eq!((d.yuzde, d.akim, d.fis, d.dolu, d.tasarim), (83, Akim::Doluyor, 1, 42_000, 48_000));
    let d = p.oku().unwrap().unwrap();
    assert_eq!((d.yuzde, d.akim, d.fis, d.dakika()), (9, Akim::Bosaliyor, 0, 38));
}

#[test]
fn pilsiz() {
    assert!(!olabilir(&[b"DSDT bos"]));
    assert!(Pil::yeni(Sahte::yeni(), &[]).is_none());
    assert!(Pil::yeni(Sahte::yeni(), &[&[0; 36]]).is_none());
}

/// Bozulmuş kod: panik, kilitlenme ya da bellek patlaması olmamalı.
#[test]
fn bozuk_kod() {
    struct Bos;
    impl Donanim for Bos {
        fn oku(&mut self, uzay: u8, adres: u64, _: u8) -> Option<u64> {
            matches!(uzay, BELLEK | KAPI | EC).then_some(adres & 0xFF)
        }
        fn yaz(&mut self, _: u8, _: u64, _: u8, _: u64) -> Option<()> {
            Some(())
        }
        fn bekle(&mut self, _: u64) {}
    }
    let mut r = 0x9E37_79B9_7F4A_7C15u64;
    let mut rast = |n: usize| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (r % n as u64) as usize
    };
    let bas = std::time::Instant::now();
    let mut okunan = 0;
    for tur in 0..20_000 {
        if bas.elapsed().as_secs() >= 10 {
            break;
        }
        let mut t = if tur % 3 == 0 { QEMU } else { DIZUSTU }.to_vec();
        for _ in 0..1 + rast(6) {
            let i = 36 + rast(t.len() - 36);
            t[i] = if rast(2) == 0 { rast(256) as u8 } else { t[36 + rast(t.len() - 36)] };
        }
        if rast(8) == 0 {
            t.truncate(36 + rast(t.len() - 36));
        }
        if let Some(mut p) = Pil::yeni(Bos, &[&t]) {
            p.ec_ac();
            okunan += usize::from(p.oku().is_ok());
        }
    }
    assert!(okunan > 100, "{okunan}");
}

struct Denetleyici {
    ram: [u8; 256],
    bekleyen: Vec<u8>,
    cikan: Option<u8>,
    mesgul: u32,
    sabir: u32,
}

impl Kapilar for Denetleyici {
    fn oku(&mut self, kapi: u16) -> u8 {
        if kapi == 0x62 {
            return self.cikan.take().unwrap_or(0xFF);
        }
        assert_eq!(kapi, 0x66);
        self.mesgul = self.mesgul.saturating_sub(1);
        u8::from(self.mesgul > 0) << 1 | u8::from(self.cikan.is_some() && self.mesgul == 0)
    }
    fn yaz(&mut self, kapi: u16, v: u8) {
        assert_eq!(self.mesgul, 0, "meşgulken yazıldı");
        assert_eq!(kapi == 0x66, self.bekleyen.is_empty());
        self.bekleyen.push(v);
        self.mesgul = 4;
        match self.bekleyen[..] {
            [0x80, a] => self.cikan = Some(self.ram[a as usize]),
            [0x81, a, v] => self.ram[a as usize] = v,
            _ => return,
        }
        self.bekleyen.clear();
    }
    fn bekle(&mut self) -> bool {
        self.sabir = self.sabir.saturating_sub(1);
        self.sabir > 0
    }
}

#[test]
fn ec_protokolu() {
    let mut d = Denetleyici { ram: [7; 256], bekleyen: vec![], cikan: Some(99), mesgul: 0, sabir: 1000 };
    let e = Ec::default();
    d.ram[0x38] = 0xC5;
    assert_eq!(e.oku(&mut d, 0x38), Some(0xC5)); // eski yanıt atılır
    assert_eq!(e.yaz(&mut d, 0x81, 2), Some(()));
    assert_eq!((d.ram[0x81], e.oku(&mut d, 0x81)), (2, Some(2)));
    // Aygıtsız kapı hep 0xFF okunur; süre dolunca vazgeçilir.
    struct Olu(u32);
    impl Kapilar for Olu {
        fn oku(&mut self, _: u16) -> u8 { 0xFF }
        fn yaz(&mut self, _: u16, _: u8) { panic!("ölü denetleyiciye yazıldı") }
        fn bekle(&mut self) -> bool { self.0 -= 1; self.0 > 0 }
    }
    assert_eq!(e.oku(&mut Olu(50), 1), None);
}
