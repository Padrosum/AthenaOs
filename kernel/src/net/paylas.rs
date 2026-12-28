//! `paylas`: yerel ağdaki tarayıcılara dosya veren ve onlardan alan küçük HTTP sunucusu.
//!
//! Aynı anda tek paylaşım olur. [`KISI`] görev aynı kapıyı dinler; her biri bir bağlantıya bakıp
//! kapatır, sonra yeniden dinler. Görevler `istemci`ninkiler gibi pencerelerden ayrıdır.
use super::rastgele;
use super::yigin::{self, Tcp};
use crate::global::Global;
use crate::gorev::{self, Task};
use crate::{arch, heap};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use paylas::{Girdi, Qr, Yer};
use tls::{Akis, Sonuc};

const KAPI: u16 = 8080;
const KISI: usize = 6;
/// Bu kadar yanlış koddan sonra paylaşım kapanır.
const YANLIS: u32 = 20;
const GELEN: &str = "/Home/Gelen";
const PARCA: usize = 32 << 10;
const EN_COK_GIRDI: usize = 2000;
/// İstek başlığının tamamı bu sürede gelmeli.
const BAS_MS: u64 = 10_000;
/// Tarayıcılar önceden boş bağlantı açar; dinleyenleri tutmasınlar.
const ILK_MS: u64 = 4_000;

struct Pay {
    id: i64,
    pencere: u32,
    /// Paylaşılan dosya ya da klasörün tam yolu.
    kok: String,
    kod: String,
    kapandi: bool,
    /// Kapanma nedeni; kullanıcı kapattıysa boş.
    hata: String,
    olay: String,
    inen: i64,
    gelen: i64,
    yanlis: u32,
    gorevler: Vec<Task>,
    qr: Option<(String, Qr)>,
}

static P: Global<Option<Box<Pay>>> = Global::new(None);
static SONRAKI: AtomicI64 = AtomicI64::new(1);

fn acik() -> Option<&'static mut Pay> {
    P.get().as_deref_mut().filter(|p| !p.kapandi)
}

/// Görevin paylaşımı; kapatıldıysa hata, görev de biter.
fn ben(id: i64) -> Sonuc<&'static mut Pay> {
    acik().filter(|p| p.id == id).ok_or_else(|| "Paylaşım kapandı".into())
}

fn bekle(id: i64, son: u64) -> Sonuc<bool> {
    ben(id)?;
    if arch::ticks() >= son {
        return Ok(false);
    }
    gorev::sleep_until(son);
    ben(id).map(|_| true)
}

// ------------------------------------------------------------------- Dışarıya

/// Boş yol: yalnız gelen kutusu.
pub fn ac(pencere: u32, yol: &str) -> Result<(), String> {
    if P.get().as_ref().is_some_and(|p| !p.kapandi || !p.gorevler.is_empty()) {
        return Err("Başka bir pencerede paylaşım açık; önce onu kapat".into());
    }
    if yol.is_empty() && !hstd::fs::is_dir(GELEN) {
        hstd::fs::create_dir(GELEN).map_err(|e| format!("{GELEN}: {e}"))?;
    }
    let kok = hstd::fs::canonical(if yol.is_empty() { GELEN } else { yol });
    if !hstd::fs::is_dir(&kok) && !hstd::fs::is_file(&kok) {
        return Err(format!("Dosya ya da klasör yok: {yol}"));
    }
    yigin::baslat();
    if !yigin::var() {
        return Err(yigin::kartsiz());
    }
    let mut r = [0u8; 8];
    if !rastgele::doldur(&mut r) {
        return Err("Kod üretilemedi: işlemcide rastgele sayı üreteci (RDRAND) yok".into());
    }
    if heap::HEAP.free() < KISI * (gorev::STACK + (1 << 20)) + (8 << 20) {
        return Err("Bellek yetmiyor".into());
    }
    let id = SONRAKI.fetch_add(1, Relaxed);
    let gorevler: Option<Vec<_>> = (0..KISI).map(|_| Task::new(Box::new(move || hizmet(id)))).collect();
    *P.get() = Some(Box::new(Pay {
        id,
        pencere,
        kok,
        kod: format!("{:06}", u64::from_le_bytes(r) % 1_000_000),
        kapandi: false,
        hata: String::new(),
        olay: String::new(),
        inen: 0,
        gelen: 0,
        yanlis: 0,
        gorevler: gorevler.ok_or("Bellek yetmiyor")?,
        qr: None,
    }));
    Ok(())
}

pub fn kapat() {
    if let Some(p) = P.get() {
        p.kapandi = true;
        p.gorevler.iter_mut().filter(|t| t.wake != 0).for_each(|t| t.wake = 1);
    }
}

pub fn kapat_pencerenin(pencere: u32) {
    if P.get().as_ref().is_some_and(|p| p.pencere == pencere) {
        unut();
    }
}

fn adres() -> String {
    acik().and_then(|_| yigin::adres()).map_or(String::new(), |a| format!("http://{a}:{KAPI}"))
}

/// `ShareGet`: 0 durum (0 kapalı, 1 ağ bekleniyor, 2 açık), 1 inen, 2 gelen dosya sayısı, 3 yanlış kod.
pub fn sayi(no: i64) -> i64 {
    let Some(p) = acik() else { return if no == 0 { 0 } else { -1 } };
    match no {
        0 => 1 + i64::from(yigin::adres().is_some()),
        1 => p.inen,
        2 => p.gelen,
        3 => p.yanlis.into(),
        _ => -1,
    }
}

/// `ShareStr`: 0 adres, 1 kod, 2 son olay ya da kapanma nedeni, 3 paylaşılan yol.
pub fn yazi(no: i64) -> String {
    let Some(p) = P.get() else { return String::new() };
    match no {
        0 => adres(),
        1 => p.kod.clone(),
        2 if p.kapandi => p.hata.clone(),
        2 => p.olay.clone(),
        3 if p.kok.is_empty() => "/".into(),
        3 => p.kok.clone(),
        _ => String::new(),
    }
}

/// `ShareQr`: karekodun noktası, 1 koyu. x -1 ise karekodun eni; adres yoksa 0.
pub fn qr(x: i64, y: i64) -> i64 {
    let a = adres();
    let Some(p) = acik().filter(|_| !a.is_empty()) else { return 0 };
    let tam = format!("{a}/{}/", p.kod);
    if p.qr.as_ref().is_none_or(|q| q.0 != tam) {
        p.qr = Qr::yeni(&tam).map(|q| (tam, q));
    }
    p.qr.as_ref().map_or(0, |(_, q)| if x == -1 { q.en() as i64 } else { q.nokta(x, y).into() })
}

// --------------------------------------------------------------- Zamanlayıcı

/// Ağda bir şey değişti.
pub fn uyandir() {
    if let Some(p) = P.get() {
        p.gorevler.iter_mut().filter(|t| t.wake != 0).for_each(|t| t.wake = 1);
    }
}

/// Sıradaki göreve bir dilim; `true`: hemen yeniden çağrılmalı.
pub fn tur(now: u64, next: u64) -> bool {
    static SON: Global<usize> = Global::new(0);
    let Some(p) = P.get() else { return false };
    p.gorevler.retain(|t| !t.done);
    if p.gorevler.is_empty() {
        // Kapanma nedenini penceresi okuyacak; penceresi yoksa kayıt durmaz.
        if p.kapandi && p.hata.is_empty() {
            *P.get() = None;
        }
        return false;
    }
    let (n, son) = (p.gorevler.len(), SON.get());
    let Some(i) = (1..=n).map(|k| (*son + k) % n).find(|i| p.gorevler[*i].wake <= now) else { return false };
    *son = i;
    let t = &raw mut p.gorevler[i];
    gorev::resume(t, next);
    yigin::dokunuldu();
    true
}

/// Pencere kapanma nedenini gördü.
pub fn unut() {
    kapat();
    if let Some(p) = P.get() {
        p.hata.clear();
    }
}

// ------------------------------------------------------------------- Bağlantı

fn hizmet(id: i64) {
    while ben(id).is_ok() {
        match Tcp::dinle(id, KAPI, bekle) {
            Ok(mut t) => {
                if let Err(e) = baglanti(id, &mut t)
                    && let Ok(p) = ben(id)
                    && !e.is_empty()
                {
                    p.olay = e;
                }
                _ = t.bitir();
            }
            Err(_) => _ = bekle(id, arch::ticks() + 100),
        }
    }
}

/// Boş hata: karşı taraf istek yollamadan gitti, kullanıcıya söylenmez.
fn baglanti(id: i64, t: &mut Tcp) -> Sonuc<()> {
    let sessiz = |_| String::new();
    let mut buf = vec![0u8; paylas::EN_BUYUK_BAS];
    let (mut dolu, son) = (0, arch::ticks() + BAS_MS);
    t.bos = ILK_MS;
    let (istek, n) = loop {
        match paylas::oku(&buf[..dolu]) {
            Ok(Some(r)) => break r,
            Ok(None) => {}
            Err(d) => return t.yaz(&paylas::sayfa(d, &paylas::bildiri("Bu istek anlaşılmadı."))).map_err(sessiz),
        }
        if arch::ticks() >= son {
            return Err(String::new());
        }
        match t.oku(&mut buf[dolu..]).map_err(sessiz)? {
            0 => return Err(String::new()),
            k => dolu += k,
        }
    };
    t.bos = yigin::BOS_MS;
    let p = ben(id)?;
    let yer = paylas::yer(&istek, &p.kod);
    let yanit = match yer {
        Yer::Giris => paylas::sayfa(200, &paylas::giris_sayfasi(false)),
        Yer::Gir => paylas::yonlendir(&p.kod),
        Yer::YanlisKod => {
            p.yanlis += 1;
            let kapan = p.yanlis >= YANLIS;
            p.olay = format!("Yanlış kod denendi ({}. kez)", p.yanlis);
            t.yaz(&paylas::sayfa(403, &paylas::giris_sayfasi(true))).map_err(sessiz)?;
            if !kapan {
                return Ok(());
            }
            // Kapanınca bağlantılar kesilir; önce yanıt karşıya ulaşsın.
            _ = t.bitir();
            if let Ok(p) = ben(id) {
                p.hata = format!("{YANLIS} kez yanlış kod denendi, paylaşım güvenlik için kapandı");
                kapat();
            }
            return Ok(());
        }
        Yer::Klasor(yol) => match liste(p, &yol) {
            Some(h) => paylas::sayfa(200, &h),
            None => yok(),
        },
        Yer::Dosya(yol) => return ver(id, t, &yol),
        Yer::Gelen(ad) => return al(id, t, &ad, istek.boy, istek.bekliyor, &buf[n..dolu]),
        Yer::Yok => yok(),
    };
    t.yaz(&yanit).map_err(sessiz)
}

fn yok() -> Vec<u8> {
    paylas::sayfa(404, &paylas::bildiri("Böyle bir dosya yok ya da artık paylaşılmıyor."))
}

fn son_ad(yol: &str) -> &str {
    yol.rsplit('/').next().unwrap_or(yol)
}

/// Gönderilebilecek en büyük dosya: dosyalar bellekte de durur.
fn sinir() -> usize {
    let m = heap::HEAP.mem();
    (m.largest.min(m.free / 2)).saturating_sub(4 << 20) & !0xFFFFF
}

fn liste(p: &Pay, yol: &str) -> Option<String> {
    let dosya = hstd::fs::is_file(&p.kok);
    let (baslik, klasor) = if dosya {
        (yol.is_empty().then_some("Paylaşılan dosya")?, String::new())
    } else {
        (if p.kok.is_empty() { "/" } else { son_ad(&p.kok) }, format!("{}/{yol}", p.kok))
    };
    let mut g: Vec<Girdi> = if dosya {
        vec![Girdi { ad: son_ad(&p.kok).into(), klasor: false, boy: hstd::fs::file_size(&p.kok).ok()? }]
    } else {
        let l = hstd::fs::read_dir(&klasor).ok()?;
        l.into_iter()
            .filter(|(ad, _)| !hstd::fs::gizli(ad))
            .take(EN_COK_GIRDI)
            .map(|(ad, k)| Girdi { boy: hstd::fs::file_size(&format!("{klasor}/{ad}")).unwrap_or(0), ad, klasor: k })
            .collect()
    };
    g.sort_by_key(|g| !g.klasor);
    Some(paylas::liste_sayfasi(&p.kod, baslik, yol, &g, sinir() as u64))
}

fn ver(id: i64, t: &mut Tcp, yol: &str) -> Sonuc<()> {
    let p = ben(id)?;
    let tam = if hstd::fs::is_file(&p.kok) {
        if yol == son_ad(&p.kok) { p.kok.clone() } else { String::new() }
    } else {
        format!("{}/{yol}", p.kok)
    };
    let ad = son_ad(yol);
    let veri = match hstd::fs::read(&tam) {
        Ok(v) if !tam.is_empty() => v,
        Err(hstd::io::Error::NoMem) => {
            return t.yaz(&paylas::sayfa(507, &paylas::bildiri("Bilgisayarın belleği bu dosyaya yetmiyor.")));
        }
        _ => return t.yaz(&yok()),
    };
    p.olay = format!("İniyor: {ad}");
    let r = t.yaz(&paylas::dosya_basi(ad, veri.len() as u64)).and_then(|_| {
        veri.chunks(PARCA).try_for_each(|c| {
            gorev::check();
            t.yaz(c)
        })
    });
    // Son baytlar karşıya ulaşmadan "indi" denmez.
    let r = r.and_then(|_| t.bitir());
    let p = ben(id)?;
    r.map_err(|_| format!("Yarım kaldı: {ad}"))?;
    p.inen += 1;
    p.olay = format!("İndirildi: {ad}");
    Ok(())
}

fn al(id: i64, t: &mut Tcp, ad: &str, boy: Option<u64>, bekliyor: bool, ilk: &[u8]) -> Sonuc<()> {
    let sinir = sinir();
    let boy = match boy {
        None => return t.yaz(&paylas::yazi(411, "dosyanın boyu bildirilmedi")),
        Some(b) => usize::try_from(b).unwrap_or(usize::MAX),
    };
    let mut veri = Vec::new();
    if boy > sinir || veri.try_reserve_exact(boy).is_err() {
        ben(id)?.olay = format!("Gelen dosya çok büyük: {ad}");
        t.yaz(&paylas::yazi(413, &format!("çok büyük, en çok {}", paylas::boy_yaz(sinir as u64))))?;
        // Yollamayı sürdüren istemci yanıtı okuyabilsin.
        let (son, mut cop) = (arch::ticks() + 2000, vec![0; 4096]);
        t.bos = 500;
        while arch::ticks() < son && matches!(t.oku(&mut cop), Ok(1..)) {}
        return Ok(());
    }
    if bekliyor && ilk.is_empty() {
        t.yaz(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    let yarim = |_| format!("Yarım kaldı, atıldı: {ad}");
    veri.extend_from_slice(&ilk[..ilk.len().min(boy)]);
    let mut buf = vec![0u8; PARCA];
    let mut soylenen = usize::MAX;
    while veri.len() < boy {
        let n = t.oku(&mut buf[..PARCA.min(boy - veri.len())]).map_err(yarim)?;
        if n == 0 {
            return Err(yarim(String::new()));
        }
        veri.extend_from_slice(&buf[..n]);
        let yuzde = veri.len() * 100 / boy;
        if yuzde != soylenen {
            soylenen = yuzde;
            ben(id)?.olay = format!("Geliyor: {ad} %{yuzde}");
        }
        gorev::check();
    }
    let p = ben(id)?;
    let yazildi = (|| {
        if !hstd::fs::is_dir(GELEN) {
            hstd::fs::create_dir(GELEN).map_err(|e| e.to_string())?;
        }
        let var = |a: &str| {
            let y = format!("{GELEN}/{a}");
            hstd::fs::is_file(&y) || hstd::fs::is_dir(&y)
        };
        let ad = paylas::bos_ad(ad, var).ok_or("bu adla çok dosya var")?;
        hstd::fs::write(&format!("{GELEN}/{ad}"), veri).map_err(|e| e.to_string())?;
        Ok::<_, String>(ad)
    })();
    match yazildi {
        Ok(ad) => {
            p.gelen += 1;
            p.olay = format!("Geldi: {GELEN}/{ad}");
            t.yaz(&paylas::yazi(200, "gönderildi"))
        }
        Err(e) => {
            p.olay = format!("Kaydedilemedi: {ad}: {e}");
            t.yaz(&paylas::yazi(507, &format!("kaydedilemedi: {e}")))
        }
    }
}
