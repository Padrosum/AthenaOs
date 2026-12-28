//! HTTP istekleri. Her isteğin kendi görevi (yığını) vardır, düz yazılmış kod beklerken sırayı
//! bırakır. Görevler pencerelerinkinden ayrıdır, `pencere::cur()` kullanamazlar.
//!
//! İstek kaydı, görevi bitmeden silinmez: `HttpClose` yalnız işaretler ve uyandırır.
use super::yigin::{self, Tcp};
use super::rastgele;
use crate::global::Global;
use crate::gorev::{self, Task};
use crate::{arch, heap};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};
use http::{Adres, Bas, Cevirici, Gzip, Kod, harf};
use tls::{Akis, ClientConfig, Sonuc, Tls};

const EN_COK: usize = 8;
const YONLENDIRME: usize = 10;
const EN_BUYUK: usize = 16 << 20;
const AJAN: &str = "KatharsisOS/0.6";
/// Bir kerede çözülen ya da çevrilen veri; aralarda sıra bırakılır.
const PARCA: usize = 32 << 10;

pub struct Istek {
    id: i64,
    pencere: u32,
    /// Kapatıldı; görevi bitince silinir.
    kapandi: bool,
    /// 0 sürüyor, 1 bitti, -1 olmadı.
    pub durum: i64,
    pub alinan: usize,
    pub url: String,
    pub bas: Bas,
    /// Sonunda NUL var; bitmeden boş.
    pub govde: Vec<u8>,
    pub hata: String,
    gorev: Option<Task>,
}

#[allow(clippy::vec_box)]
static ISTEKLER: Global<Vec<Box<Istek>>> = Global::new(Vec::new());
static SONRAKI: AtomicI64 = AtomicI64::new(1);
/// Bir isteğin sırayı bırakmadan en uzun çalıştığı süre, µs.
static EN_UZUN: AtomicU64 = AtomicU64::new(0);

/// Açık istek; başvuru sırayı bırakabilen bir çağrının öte yanına taşınmaz.
pub fn bul(id: i64) -> Option<&'static mut Istek> {
    ISTEKLER.get().iter_mut().find(|i| i.id == id && !i.kapandi).map(|i| &mut **i)
}

/// Görevin kendi kaydı; görev sürerken hep vardır.
fn ben(id: i64) -> &'static mut Istek {
    ISTEKLER.get().iter_mut().find(|i| i.id == id).expect("istek kaydı yok")
}

/// Ağda bir şey değişene ya da `son`a kadar uyur; süre dolduysa `false`. Kapatıldıysa hata.
pub fn bekle(id: i64, son: u64) -> Sonuc<bool> {
    let iptal = || if ben(id).kapandi { Err("İptal edildi".into()) } else { Ok(()) };
    iptal()?;
    if arch::ticks() >= son {
        return Ok(false);
    }
    gorev::sleep_until(son);
    iptal().map(|_| true)
}

/// Uzun hesapların arasında: dilim dolduysa sırayı bırakır.
fn ara(id: i64) -> Sonuc<()> {
    gorev::check();
    if ben(id).kapandi { Err("İptal edildi".into()) } else { Ok(()) }
}

/// Yeni istek; boş yer yoksa -1. `govde` boş değilse POST.
pub fn ac(pencere: u32, url: &str, govde: String, tur: String) -> i64 {
    let hepsi = ISTEKLER.get();
    // İptal edilip daha dağılmamış olanlar da yığın tutar.
    if hepsi.iter().filter(|i| !i.kapandi).count() >= EN_COK || hepsi.len() >= 2 * EN_COK {
        return -1;
    }
    yigin::baslat();
    let id = SONRAKI.fetch_add(1, Relaxed);
    let mut i = Istek {
        id,
        pencere,
        kapandi: false,
        durum: 0,
        alinan: 0,
        url: url.into(),
        bas: Bas::default(),
        govde: Vec::new(),
        hata: String::new(),
        gorev: None,
    };
    let post = (!govde.is_empty()).then_some((govde, tur));
    let r = Adres::coz(url).map_err(String::from).and_then(|a| {
        if !yigin::var() {
            return Err(yigin::kartsiz());
        }
        let yer = heap::HEAP.free() > gorev::STACK + (8 << 20);
        let is = Box::new(move || {
            let r = getir(id, a, post);
            let i = ben(id);
            (i.durum, i.hata) = r.map_or_else(|e| (-1, e), |_| (1, String::new()));
        });
        yer.then(|| Task::new(is)).flatten().ok_or("Bellek yetmiyor".into())
    });
    match r {
        Ok(t) => i.gorev = Some(t),
        Err(e) => (i.durum, i.hata) = (-1, e),
    }
    ISTEKLER.get().push(Box::new(i));
    id
}

fn kapat_eger(f: impl Fn(&Istek) -> bool) {
    ISTEKLER.get().retain_mut(|i| {
        if f(i) {
            i.kapandi = true;
            i.govde = Vec::new();
        }
        if let Some(t) = i.gorev.as_mut().filter(|t| i.kapandi && t.wake != 0) {
            t.wake = 1;
        }
        !i.kapandi || i.gorev.is_some()
    });
}

pub fn kapat(id: i64) {
    kapat_eger(|i| i.id == id);
}

/// Pencerenin `isaret`ten sonra açtıklarını kapatır; 0 hepsi.
pub fn kapat_pencerenin(pencere: u32, isaret: i64) {
    kapat_eger(|i| i.pencere == pencere && i.id >= isaret);
    super::paylas::kapat_pencerenin(pencere);
}

pub fn isaret() -> i64 {
    SONRAKI.load(Relaxed)
}

/// Zamanlayıcıdan: ağa bakar, sıradaki isteğe en çok `next`e kadar süren bir dilim verir.
/// Hemen yeniden çağrılması gerekiyorsa `true`.
pub fn tur(now: u64, next: u64) -> bool {
    static HAREKET: AtomicU64 = AtomicU64::new(0);
    let (degisti, daha) = yigin::yokla(now);
    let hepsi = ISTEKLER.get();
    if degisti {
        super::paylas::uyandir();
        HAREKET.store(now, Relaxed);
    }
    // Veri akarken saat vuruşu beklenmez: sonraki paketler birazdan gelir.
    let daha = daha || now <= HAREKET.load(Relaxed) + 1 && (super::paylas::sayi(0) > 0 || hepsi.iter().any(|i| i.gorev.is_some()));
    if degisti {
        hepsi.iter_mut().filter_map(|i| i.gorev.as_mut()).filter(|t| t.wake != 0).for_each(|t| t.wake = 1);
    }
    static SON: AtomicI64 = AtomicI64::new(0);
    let son = SON.load(Relaxed);
    let hazir = hepsi.iter_mut().filter(|i| i.gorev.as_ref().is_some_and(|t| t.wake <= now));
    let Some(i) = hazir.min_by_key(|i| (i.id <= son, i.id)) else { return daha };
    SON.store(i.id, Relaxed);
    let (id, t) = (i.id, i.gorev.as_mut().map(|t| &raw mut *t));
    let Some(t) = t else { return daha };
    let t0 = arch::tsc();
    gorev::resume(t, next);
    EN_UZUN.fetch_max(arch::tsc_us(arch::tsc() - t0), Relaxed);
    if ben(id).gorev.as_ref().is_some_and(|t| t.done) {
        ben(id).gorev = None;
        kapat_eger(|_| false);
    }
    yigin::dokunuldu();
    true
}

pub fn bilgi() -> String {
    let acik = ISTEKLER.get().iter().filter(|i| !i.kapandi).count();
    let us = EN_UZUN.load(Relaxed);
    let sure = if us == 0 { String::new() } else { format!(", en uzun dilim {}.{} ms", us / 1000, us / 100 % 10) };
    format!("İstek   {acik}/{EN_COK} açık{sure}\n")
}

// ---------------------------------------------------------- İsteğin görevi

enum Bag {
    Duz(Tcp),
    Tls(Box<Tls<Tcp>>),
}

impl Akis for Bag {
    fn oku(&mut self, buf: &mut [u8]) -> Sonuc<usize> {
        match self {
            Self::Duz(t) => t.oku(buf),
            Self::Tls(t) => t.oku(buf),
        }
    }
    fn yaz(&mut self, veri: &[u8]) -> Sonuc<()> {
        match self {
            Self::Duz(t) => t.yaz(veri),
            Self::Tls(t) => t.yaz(veri),
        }
    }
}

fn tls_ayari() -> Sonuc<Arc<ClientConfig>> {
    static AYAR: Global<Option<Arc<ClientConfig>>> = Global::new(None);
    if !rastgele::hazir() {
        return Err(format!("HTTPS {}", yigin::RASTGELE_YOK));
    }
    if AYAR.get().is_none() {
        *AYAR.get() = Some(tls::ayar(gorev::check, arch::unix_ms)?);
    }
    AYAR.get().clone().ok_or(String::new())
}

fn getir(id: i64, mut a: Adres, mut post: Option<(String, String)>) -> Sonuc<()> {
    yigin::adres_bekle(id)?;
    for _ in 0..=YONLENDIRME {
        ben(id).url = a.to_string();
        let Some((yeni, koru)) = bir_istek(id, &a, post.as_ref())? else { return Ok(()) };
        a = yeni;
        if !koru {
            post = None;
        }
    }
    Err(format!("Çok fazla yönlendirme (en çok {YONLENDIRME})"))
}

/// Yanıt yönlendirmeyse gidilecek yeri, değilse gövdeyi kaydedip `None` döndürür.
fn bir_istek(id: i64, a: &Adres, post: Option<&(String, String)>) -> Sonuc<Option<(Adres, bool)>> {
    let ipler = yigin::coz(id, &a.ad)?;
    let ayar = if a.tls { Some(tls_ayari()?) } else { None };
    let tcp = Tcp::baglan(id, &ipler, a.kapi)?;
    let mut bag = match ayar {
        Some(c) => Bag::Tls(Box::new(Tls::baglan(c, &a.ad, tcp)?)),
        None => Bag::Duz(tcp),
    };
    bag.yaz(&http::istek(a, AJAN, post.map(|(g, t)| (g.as_bytes(), t.as_str()))))?;

    let mut buf = vec![0; http::ileti::EN_BUYUK_BAS + PARCA];
    let (mut dolu, mut ara_yanit) = (0, 0);
    let (bas, n) = loop {
        match Bas::oku(&buf[..dolu])? {
            // 100 Continue, 103 Early Hints: asıl yanıt arkadan gelir.
            Some((b, n)) if matches!(b.durum, 100 | 102..=199) && ara_yanit < 10 => {
                buf.copy_within(n..dolu, 0);
                dolu -= n;
                ara_yanit += 1;
            }
            Some(r) => break r,
            None => match bag.oku(&mut buf[dolu..])? {
                0 => return Err("Sunucu yanıt vermeden kapattı".into()),
                k => dolu += k,
            },
        }
        ara(id)?;
    };
    if let Some(y) = http::yonlendirme(a, &bas)? {
        return Ok(Some(y));
    }
    let mut g = bas.govde()?;
    let mut gz = if bas.gzip()? { Some(Gzip::default()) } else { None };
    let tur = bas.alan("Content-Type");
    ben(id).bas = bas;

    let mut o = Toplayici { id, v: Vec::new(), sinir: EN_BUYUK.min(heap::HEAP.free() / 4) };
    if let Some(boy) = g.boy() {
        o.ayir(usize::try_from(boy).unwrap_or(usize::MAX))?;
    }
    let mut bas = n;
    loop {
        while bas < dolu && !g.bitti() {
            let (n, v) = g.adim(&buf[bas..dolu])?;
            match &mut gz {
                Some(z) => o.ac(z, v)?,
                None => o.ekle(v)?,
            }
            bas += n;
            ara(id)?;
        }
        if g.bitti() {
            break;
        }
        dolu = bag.oku(&mut buf)?;
        bas = 0;
        if dolu == 0 {
            g.kapandi()?;
            break;
        }
    }
    drop((bag, buf));
    if gz.is_some_and(|z| !z.bitti()) && !o.v.is_empty() {
        return Err("Sıkıştırılmış yanıt yarım".into());
    }
    if harf::metin_mi(&tur, &o.v) {
        let ham = core::mem::take(&mut o.v);
        o.ayir(ham.len())?;
        let mut c = Cevirici::new(Kod::bul(&tur, &ham));
        for p in ham.chunks(PARCA) {
            o.ayir(3 * p.len() + 4)?;
            c.ekle(p, &mut o.v);
            ara(id)?;
        }
        c.bitir(&mut o.v);
    }
    o.ayir(1)?;
    o.v.push(0);
    let i = ben(id);
    i.alinan = o.v.len() - 1;
    i.govde = o.v;
    Ok(None)
}

/// Sınırı aşmadan büyüyen gövde.
struct Toplayici {
    id: i64,
    v: Vec<u8>,
    sinir: usize,
}

impl Toplayici {
    fn ayir(&mut self, n: usize) -> Sonuc<()> {
        if n > (self.sinir + 4 * PARCA).saturating_sub(self.v.len()) {
            return Err(format!("Yanıt çok büyük (en çok {} KB)", self.sinir >> 10));
        }
        self.v.try_reserve(n).map_err(|_| "Bellek yetmiyor".into())
    }

    fn ekle(&mut self, p: &[u8]) -> Sonuc<()> {
        self.ayir(p.len())?;
        self.v.extend_from_slice(p);
        ben(self.id).alinan = self.v.len();
        Ok(())
    }

    fn ac(&mut self, z: &mut Gzip, mut p: &[u8]) -> Sonuc<()> {
        let mut c = vec![0; PARCA];
        loop {
            let (n, y) = z.adim(p, &mut c)?;
            self.ekle(&c[..y])?;
            p = &p[n..];
            if z.bitti() || n == 0 && y == 0 || p.is_empty() && y < c.len() {
                return Ok(());
            }
            ara(self.id)?;
        }
    }
}
