//! Wi-Fi bağlantısı: radyonun görevi, istekler, kayıtlı ağlar ve ağ yığınının gördüğü kart.
//!
//! Kartı yalnız radyo görevi kullanır; ötekiler [`emret`] ile istek bırakıp görevi uyandırır.
//! [`super::mt7921::radyo`] kartı açıp [`calis`]ı çağırır, kart geri bırakılınca görev biter.
//! Durum ve hatalar `/Home/WifiGunluk.txt`ye yazılır; ağ adı ve parola oraya yazılmaz.
use super::{MAX_FRAME, Nic, mt7921, rastgele, yigin};
use crate::global::Global;
use crate::gorev::{self, Task};
use crate::{arch, heap};
use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use mt76::bus::{DmaPool, Mmio};
use mt76::dma::Dev;
use mt76::op;
use mt76::sta::{Env, Station};
use wifi80211::wifi_crypto as wc;
use wifi80211::wifi_frame::Bss;
use wifi80211::wifi_sta::{self as ws, FailKind, Phase, Session, StaCfg, StaFail};

const KAYIT: &str = "/Home/WifiAglar.txt";
const GUNLUK: &str = "/Home/WifiGunluk.txt";
const GUNLUK_BOY: usize = 32 << 10;
const KUYRUK: usize = 512;
/// Kayıtlı bir ağ bulunamazsa ya da bağlantı kurulamazsa yeniden denemeden önce.
const ARA_MS: u64 = 20_000;
/// Firmware art arda bu kadar kez durursa radyo kapanır.
const EN_COK_HATA: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Durum {
    Kapali = 0,
    Aciliyor = 1,
    Hazir = 2,
    Tariyor = 3,
    Baglaniyor = 4,
    Bagli = 5,
}

/// Ağın güvenliği; değerleri HolyP görür.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tur {
    Acik = 0,
    Wpa2 = 1,
    Wpa3 = 2,
    /// WEP, eski WPA ve kurumsal ağlar.
    Olmaz = 3,
}

pub struct Ag {
    pub ad: String,
    pub sinyal: i8,
    pub tur: Tur,
}

enum Emir {
    Tara,
    Baglan { ad: String, parola: String },
    Birak,
    Kapat,
}

struct Wifi {
    gorev: Option<Task>,
    durum: Durum,
    mesaj: String,
    emir: Option<Emir>,
    aglar: Vec<Ag>,
    /// Bağlı olunan ağ.
    ad: String,
    sinyal: i8,
    mac: [u8; 6],
    kayitli: Vec<(String, String)>,
    gelen: VecDeque<Vec<u8>>,
    giden: VecDeque<Vec<u8>>,
    gunluk: String,
}

static W: Global<Wifi> = Global::new(Wifi {
    gorev: None,
    durum: Durum::Kapali,
    mesaj: String::new(),
    emir: None,
    aglar: Vec::new(),
    ad: String::new(),
    sinyal: 0,
    mac: [0; 6],
    kayitli: Vec::new(),
    gelen: VecDeque::new(),
    giden: VecDeque::new(),
    gunluk: String::new(),
});

// ------------------------------------------------------------------- Dışarıya

pub fn durum() -> Durum {
    W.get().durum
}

/// Ekrana yazılacak son durum ya da hata.
pub fn mesaj() -> &'static str {
    &W.get().mesaj
}

pub fn mesaj_ya_da(yok: &'static str) -> &'static str {
    if mesaj().is_empty() { yok } else { mesaj() }
}

pub fn aglar() -> &'static [Ag] {
    &W.get().aglar
}

pub fn bagli_ad() -> &'static str {
    &W.get().ad
}

pub fn sinyal() -> i8 {
    W.get().sinyal
}

pub fn acik() -> bool {
    W.get().gorev.is_some()
}

pub fn kayitli(ad: &str) -> bool {
    W.get().kayitli.iter().any(|k| k.0 == ad)
}

/// `Wifi;` komutunun yazdığı durum ve liste. Ağ adları dışarıdan gelir: denetim karakterleri atılır.
pub fn rapor() -> String {
    let temiz = |s: &str| -> String { s.chars().filter(|c| !c.is_control()).collect() };
    let mut s = format!("Wi-Fi: {}", mesaj_ya_da("Kapalı"));
    if durum() == Durum::Bagli {
        s += &format!(" - {} ({} dBm)", temiz(bagli_ad()), sinyal());
    }
    s.push('\n');
    for a in aglar() {
        let tur = ["açık", "WPA2", "WPA3", "desteklenmiyor"][a.tur as usize];
        let k = if kayitli(&a.ad) { ", kayıtlı" } else { "" };
        s += &format!("  {:4} dBm  {}  ({tur}{k})\n", a.sinyal, temiz(&a.ad));
    }
    s
}

/// Kayıtlı ağ varsa radyoyu açar; kablolu kart bulunmayınca bir kez çağrılır.
pub fn acilis() {
    kayit_oku();
    if !W.get().kayitli.is_empty() && mt7921::var() {
        let _ = ac();
    }
}

/// Radyoyu açar; açıksa bir şey yapmaz. Beklemez.
pub fn ac() -> Result<(), String> {
    if acik() {
        return Ok(());
    }
    if yigin::kablolu() {
        return Err("Kablolu ağ kartı kullanılıyor; Wi-Fi onunla birlikte açılmaz".into());
    }
    if mt7921::denemede() {
        return Err("WifiTest sürüyor".into());
    }
    if !rastgele::hazir() {
        return Err("İşlemcide rastgele sayı üreteci (RDRAND) yok; Wi-Fi güvenle açılamaz".into());
    }
    if !mt7921::var() {
        return Err("MT7921 kartı bulunamadı".into());
    }
    if heap::HEAP.free() < gorev::STACK + (24 << 20) {
        return Err("Bellek yetmiyor".into());
    }
    kayit_oku();
    let t = Task::new(Box::new(|| {
        let r = mt7921::radyo();
        let w = W.get();
        w.durum = Durum::Kapali;
        w.ad.clear();
        w.sinyal = 0;
        w.aglar.clear();
        w.gelen.clear();
        w.giden.clear();
        let m = r.map_or_else(|e| e, |_| "Kapalı".into());
        soyle(m);
        gunluk_kaydet();
    }));
    let w = W.get();
    w.gorev = Some(t.ok_or("Bellek yetmiyor")?);
    w.emir = None;
    w.durum = Durum::Aciliyor;
    w.gunluk.clear();
    soyle("Açılıyor");
    Ok(())
}

fn emret(e: Emir) {
    let w = W.get();
    // Kapatma isteğinin yerine başkası geçmez.
    if !matches!(w.emir, Some(Emir::Kapat)) {
        w.emir = Some(e);
    }
    uyandir();
}

pub fn tara() -> Result<(), String> {
    ac()?;
    if durum() == Durum::Bagli {
        return Err("Bağlıyken tarama yapılmaz; önce bağlantıyı kes".into());
    }
    emret(Emir::Tara);
    Ok(())
}

/// Parola boşsa kayıtlı olan kullanılır. Bağlanınca ağ kaydedilir.
pub fn baglan(ad: &str, parola: &str) -> Result<(), String> {
    ac()?;
    if ad.is_empty() || ad.len() > 32 {
        return Err("Ağ adı 1-32 bayt olmalı".into());
    }
    let kayit = W.get().kayitli.iter().find(|k| k.0 == ad).map(|k| k.1.clone());
    let parola = if parola.is_empty() { kayit.unwrap_or_default() } else { parola.into() };
    emret(Emir::Baglan { ad: ad.into(), parola });
    Ok(())
}

pub fn birak() {
    if acik() {
        emret(Emir::Birak);
    }
}

pub fn kapat() {
    if acik() {
        emret(Emir::Kapat);
    }
}

/// Makine kapanmadan önce kart düzgün bırakılır; bir görevden çağrılır, en çok `ms` bekler.
pub fn kapat_bekle(ms: u64) {
    kapat();
    let son = arch::ticks() + ms;
    while acik() && arch::ticks() < son {
        gorev::sleep_until(arch::ticks() + 5);
    }
}

pub fn unut(ad: &str) -> Result<(), String> {
    kayit_oku();
    W.get().kayitli.retain(|k| k.0 != ad);
    kayit_yaz()
}

fn uyandir() {
    if let Some(t) = W.get().gorev.as_mut().filter(|t| t.wake != 0) {
        t.wake = 1;
    }
}

/// Zamanlayıcıdan: sırası geldiyse radyoya bir dilim verir.
pub fn tur(now: u64, next: u64) {
    let Some(t) = W.get().gorev.as_mut().filter(|t| t.wake <= now).map(|t| &raw mut *t) else { return };
    gorev::resume(t, next);
    let w = W.get();
    if w.gorev.as_ref().is_some_and(|t| t.done) {
        w.gorev = None;
    }
}

// ------------------------------------------------------------------- Kayıtlar

/// Her satır `ad<sekme>parola`; parola dosyada açık durur.
fn kayit_oku() {
    let Ok(d) = hstd::fs::read_gizli(KAYIT) else {
        W.get().kayitli.clear();
        return;
    };
    let s = String::from_utf8_lossy(&d);
    let l = s.lines().filter_map(|l| l.split_once('\t')).filter(|(ad, _)| !ad.is_empty());
    W.get().kayitli = l.map(|(ad, p)| (ad.into(), p.into())).collect();
}

fn kayit_yaz() -> Result<(), String> {
    let s: String = W.get().kayitli.iter().map(|(ad, p)| format!("{ad}\t{p}\n")).collect();
    hstd::fs::write_gizli(KAYIT, s.into_bytes()).map_err(|e| format!("{KAYIT}: {e}"))
}

/// Son bağlanılan başa geçer.
fn kaydet(ad: &str, parola: &str) {
    let bozar = |s: &str| s.contains(['\t', '\n', '\r', '\u{FFFD}']);
    if bozar(ad) || bozar(parola) {
        return yaz("ağ kaydedilmedi: adında ya da parolasında saklanamayan karakter var");
    }
    let k = &mut W.get().kayitli;
    if k.first().is_some_and(|k| k.0 == ad && k.1 == parola) {
        return;
    }
    k.retain(|k| k.0 != ad);
    k.insert(0, (ad.into(), parola.into()));
    if let Err(e) = kayit_yaz() {
        yaz(&e);
    }
}

/// Günlüğe bir satır. Ağ adı ve parola verilmez: dosya başkasına gösterilebilir.
pub fn yaz(s: &str) {
    let g = &mut W.get().gunluk;
    if g.len() + s.len() > GUNLUK_BOY {
        let mut yari = g.len() / 2;
        while !g.is_char_boundary(yari) {
            yari += 1;
        }
        g.drain(..yari);
    }
    *g += &format!("{:9} {s}\n", arch::ticks());
}

fn gunluk_kaydet() {
    let _ = hstd::fs::write(GUNLUK, W.get().gunluk.clone().into_bytes());
}

/// Olmayan isteğin nedenini `WifiMsg`ye bırakır.
pub fn soyleyen(r: Result<(), String>) -> bool {
    r.map_err(soyle).is_ok()
}

fn soyle(s: impl Into<String>) {
    let s = s.into();
    yaz(&s);
    W.get().mesaj = s;
}

// ------------------------------------------------------------------- Ağ yığınının kartı

struct WifiNic([u8; 6]);

impl Nic for WifiNic {
    fn name(&self) -> &'static str {
        yigin::WIFI
    }
    fn mac(&self) -> [u8; 6] {
        self.0
    }
    fn link(&mut self) -> bool {
        durum() == Durum::Bagli
    }
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        let q = &mut W.get().gelen;
        loop {
            let v = q.pop_front()?;
            // Sığmayan çerçeve kesilmez, atılır.
            if let Some(b) = buf.get_mut(..v.len()) {
                b.copy_from_slice(&v);
                return Some(v.len());
            }
        }
    }
    fn send(&mut self, frame: &[u8]) -> bool {
        let w = W.get();
        if w.durum != Durum::Bagli {
            // Bağlantı yokken elde tutulan çerçeve sonraki ağa gitmesin.
            return true;
        }
        if w.giden.len() >= KUYRUK || frame.len() > MAX_FRAME {
            return false;
        }
        w.giden.push_back(frame.into());
        uyandir();
        true
    }
    /// DMA'yı `mt7921::kapat` keser.
    fn shut(&mut self) {}
}

struct Ortam;

impl Env for Ortam {
    fn now_ms(&self) -> u64 {
        arch::ticks()
    }
    fn random(&self, out: &mut [u8]) {
        // `ac` üreteci denetledi; bir kez hazır olduktan sonra başarısız olmaz.
        assert!(rastgele::doldur(out), "rastgele sayı yok");
    }
    fn log(&self, msg: &str) {
        yaz(msg);
    }
    fn rx(&self, eth: Vec<u8>) {
        let q = &mut W.get().gelen;
        if q.len() < 2 * KUYRUK {
            q.push_back(eth);
        }
    }
    fn tx(&self) -> Option<Vec<u8>> {
        W.get().giden.pop_front()
    }
    fn sleep(&self, ms: u64) {
        gorev::sleep_until(arch::ticks() + ms);
    }
}

// ------------------------------------------------------------------- Radyo

fn emir_var() -> bool {
    W.get().emir.is_some()
}

fn ad_of(b: &Bss) -> String {
    String::from_utf8_lossy(&b.ssid).into_owned()
}

fn tur_of(b: &Bss) -> Tur {
    match &b.rsn {
        Some(r) if r.akm.contains(&ws::AKM_SAE) => Tur::Wpa3,
        Some(r) if r.akm.contains(&ws::AKM_PSK) => Tur::Wpa2,
        None if !b.wpa1 && b.capability & 0x10 == 0 => Tur::Acik,
        _ => Tur::Olmaz,
    }
}

/// 5 GHz yeterince güçlüyse öne geçer.
fn puan(b: &Bss, rssi: i8) -> i32 {
    i32::from(rssi) + if b.channel > 14 && rssi >= -70 { 20 } else { 0 }
}

fn neden(f: &StaFail) -> String {
    let kod = match (f.ieee_status, f.ieee_reason) {
        (0, 0) => String::new(),
        (s, 0) => format!(" (durum {s})"),
        (_, r) => format!(" (neden {r})"),
    };
    let s = match f.kind {
        FailKind::UnsupportedSecurity => "Ağın güvenlik türü desteklenmiyor",
        FailKind::AuthRejected => "Erişim noktası kimlik doğrulamayı reddetti",
        FailKind::AssocRejected => "Erişim noktası bağlantıyı reddetti",
        FailKind::Timeout => "Erişim noktası yanıt vermedi",
        FailKind::WrongKey => "Parola yanlış",
        FailKind::Handshake if f.msg2_sent => "Parola yanlış olabilir: el sıkışma tamamlanmadı",
        FailKind::Handshake => "El sıkışma başlamadı",
        FailKind::Superseded => "Vazgeçildi",
        FailKind::DeauthByAp => "Erişim noktası bağlantıyı kesti",
        FailKind::BeaconLoss => "Ağın sinyali kayboldu",
        FailKind::FwError => "Kartın yazılımı hata verdi",
        FailKind::Other => "Bağlantı kurulamadı",
    };
    format!("{s}{kod}")
}

fn pmk(parola: &str, ssid: &[u8]) -> [u8; 32] {
    let p = parola.as_bytes();
    if p.len() == 64 && p.iter().all(u8::is_ascii_hexdigit) {
        let h = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
        return core::array::from_fn(|i| h(p[2 * i]) << 4 | h(p[2 * i + 1]));
    }
    wc::wpa_psk(p, ssid)
}

/// WPA2 parolası 8-63 bayt ya da 64 onaltılık basamaktır; WPA3'te alt sınır yoktur.
fn parola_uygun(tur: Tur, p: &str) -> Result<(), String> {
    match tur {
        Tur::Olmaz => Err("Ağın güvenlik türü desteklenmiyor (yalnız WPA2 ve WPA3 kişisel, ya da açık ağ)".into()),
        Tur::Acik => Ok(()),
        _ if p.is_empty() => Err("Bu ağ parola istiyor".into()),
        Tur::Wpa2 if !(8..=63).contains(&p.len()) && !(p.len() == 64 && p.bytes().all(|c| c.is_ascii_hexdigit())) => {
            Err("Parola en az 8, en çok 63 karakter olmalı".into())
        }
        _ => Ok(()),
    }
}

struct Radyo<'a, B: Mmio, P: DmaPool> {
    st: Station<B, P, Ortam>,
    ot: Session,
    fw: [&'a [u8]; 2],
    bss: Vec<(Bss, i8)>,
    hata: u32,
}

/// Kartın bütün ömrü: firmware, istekler, bağlantı. Dönüşte firmware durmuştur; DMA'yı kesip
/// belleği bırakmak `Dev`i geri alan çağıranın işidir.
pub fn calis<B: Mmio, P: DmaPool>(mut dev: Dev<B, P>, fw: [&[u8]; 2]) -> (Dev<B, P>, Result<(), String>) {
    let info = match op::bring_up(&mut dev, fw[0], fw[1]) {
        Ok(i) => i,
        Err(e) => {
            mt7921::dokum(&mut dev, &mut |s| yaz(s));
            let _ = op::shutdown(&mut dev);
            return (dev, Err(format!("Firmware başlatılamadı: {e:?}")));
        }
    };
    yaz(&format!("firmware çalışıyor: çip {:04x}, sürüm {:04x}, {} anten", info.chip, info.rev, info.nss));
    W.get().mac = info.mac;
    if !yigin::kur(Box::new(WifiNic(info.mac))) {
        let _ = op::shutdown(&mut dev);
        return (dev, Err("Ağ yığını başka bir kart kullanıyor".into()));
    }
    let mut r = Radyo { st: Station::new(dev, Ortam, &info), ot: Session::new(info.mac), fw, bss: Vec::new(), hata: 0 };
    W.get().durum = Durum::Hazir;
    soyle("Hazır");
    gunluk_kaydet();
    let s = r.dongu();
    let kapanis = op::shutdown(&mut r.st.dev);
    yaz(&format!("kart geri bırakıldı: {kapanis:?}"));
    (r.st.dev, s)
}

impl<B: Mmio, P: DmaPool> Radyo<'_, B, P> {
    fn dongu(&mut self) -> Result<(), String> {
        // Kayıtlı ağa kendiliğinden bağlanma; kullanıcı bağlantıyı kesince durur.
        let mut oto = true;
        let mut sonra = 0;
        loop {
            // `take` ödüncü bu satırda biter; aşağıdakiler sırayı bırakır.
            let emir = W.get().emir.take();
            let koptu = match emir {
                Some(Emir::Kapat) => return Ok(()),
                Some(Emir::Birak) => {
                    oto = false;
                    soyle("Bağlı değil");
                    false
                }
                Some(Emir::Tara) => {
                    self.tara(&[]);
                    sonra = arch::ticks() + ARA_MS;
                    false
                }
                Some(Emir::Baglan { ad, parola }) => {
                    oto = true;
                    sonra = arch::ticks() + ARA_MS;
                    self.baglan(&ad, &parola)
                }
                None if oto && arch::ticks() >= sonra && !W.get().kayitli.is_empty() => {
                    let k = self.kendiliginden();
                    sonra = arch::ticks() + ARA_MS;
                    k
                }
                None => {
                    if self.st.idle().is_err() {
                        yaz("firmware boştayken durdu");
                    }
                    gorev::sleep_until(arch::ticks() + 10);
                    false
                }
            };
            if koptu {
                sonra = arch::ticks() + 1000;
            }
            if self.st.broken {
                self.yeniden()?;
            }
        }
    }

    /// Duran firmware'i baştan yükler.
    fn yeniden(&mut self) -> Result<(), String> {
        self.hata += 1;
        mt7921::dokum(&mut self.st.dev, &mut |s| yaz(s));
        if self.hata >= EN_COK_HATA {
            return Err("Kartın yazılımı üç kez durdu; Wi-Fi kapatıldı".into());
        }
        W.get().durum = Durum::Aciliyor;
        soyle("Kartın yazılımı durdu, yeniden başlatılıyor");
        self.ot = Session::new(self.st.mac);
        let _ = op::shutdown(&mut self.st.dev);
        op::bring_up(&mut self.st.dev, self.fw[0], self.fw[1]).map_err(|e| format!("Firmware yeniden başlatılamadı: {e:?}"))?;
        self.st.restarted();
        W.get().durum = Durum::Hazir;
        gunluk_kaydet();
        Ok(())
    }

    /// `gizli`: adını yayınlamayan ağlar, adlarıyla sorulur. Kesildiyse ya da olmadıysa `false`.
    fn tara(&mut self, gizli: &[Vec<u8>]) -> bool {
        W.get().durum = Durum::Tariyor;
        soyle("Ağlar aranıyor");
        let r = self.st.scan(gizli, &emir_var);
        W.get().durum = Durum::Hazir;
        match r {
            Ok(Some(mut l)) => {
                l.sort_by_key(|(b, s)| -puan(b, *s));
                let mut aglar: Vec<Ag> = Vec::new();
                for (b, s) in &l {
                    let ad = ad_of(b);
                    if b.ssid.iter().all(|c| *c == 0) || aglar.iter().any(|a| a.ad == ad) {
                        continue;
                    }
                    aglar.push(Ag { ad, sinyal: *s, tur: tur_of(b) });
                }
                soyle(format!("{} ağ bulundu", aglar.len()));
                W.get().aglar = aglar;
                self.bss = l;
                true
            }
            Ok(None) => {
                soyle("Arama kesildi");
                false
            }
            Err(f) => {
                yaz(&format!("tarama: {f:?}"));
                soyle(neden(&f));
                false
            }
        }
    }

    /// En iyisi başta. Parola verilmişse şifresiz olanlar alınmaz: aynı adla açılmış sahte bir ağ
    /// kayıtlı ağın yerine geçmesin.
    fn adaylar(&self, ad: &str, parola: &str) -> Vec<(Bss, i8)> {
        let uyar = |b: &Bss| ad_of(b) == ad && (parola.is_empty() || tur_of(b) != Tur::Acik);
        self.bss.iter().filter(|(b, _)| uyar(b)).take(3).cloned().collect()
    }

    fn kendiliginden(&mut self) -> bool {
        if !self.tara(&[]) {
            return false;
        }
        let kayitli = W.get().kayitli.clone();
        let gorunen = kayitli.iter().find(|k| self.bss.iter().any(|(b, _)| ad_of(b) == k.0));
        // Hiçbiri görünmüyorsa gizli olabilir; istek en çok üç ad taşır.
        let bulunan = match gorunen {
            Some(k) => Some(k),
            None => {
                let adlar: Vec<Vec<u8>> = kayitli.iter().take(3).map(|k| k.0.clone().into_bytes()).collect();
                if !self.tara(&adlar) {
                    return false;
                }
                kayitli.iter().find(|k| self.bss.iter().any(|(b, _)| ad_of(b) == k.0))
            }
        };
        match bulunan {
            Some((ad, parola)) => self.baglan(ad, parola),
            None => {
                soyle("Kayıtlı ağlardan hiçbiri görünmüyor");
                false
            }
        }
    }

    /// Bağlanır ve bağlantı sürdükçe döner. `true`: kurulmuş bağlantı kendiliğinden koptu.
    fn baglan(&mut self, ad: &str, parola: &str) -> bool {
        let mut adaylar = self.adaylar(ad, parola);
        if adaylar.is_empty() {
            if !self.tara(&[ad.as_bytes().to_vec()]) {
                return false;
            }
            adaylar = self.adaylar(ad, parola);
        }
        let Some(tur) = adaylar.first().map(|(b, _)| tur_of(b)) else {
            let acik = self.bss.iter().any(|(b, _)| ad_of(b) == ad);
            soyle(if acik { "Bu ağ şifresiz; parola yazmadan bağlan" } else { "Ağ bulunamadı" });
            return false;
        };
        if let Err(e) = parola_uygun(tur, parola) {
            soyle(e);
            return false;
        }
        W.get().durum = Durum::Baglaniyor;
        for (b, rssi) in &adaylar {
            // Aynı adla daha zayıf korunan bir ağa parola verilmez.
            if tur_of(b) != tur {
                continue;
            }
            yaz(&format!("aday: kanal {}, {rssi} dBm, tür {}", b.channel, tur as u8));
            match self.birine(b, tur, parola) {
                Ok(()) => {
                    self.hata = 0;
                    W.get().ad = ad.into();
                    W.get().sinyal = *rssi;
                    W.get().durum = Durum::Bagli;
                    soyle("Bağlandı");
                    kaydet(ad, parola);
                    gunluk_kaydet();
                    return self.surdur();
                }
                Err(f) => {
                    yaz(&format!("olmadı: {f:?}"));
                    self.st.leave(&mut self.ot, true);
                    soyle(neden(&f));
                    if self.st.broken || emir_var() || f.kind != FailKind::Timeout {
                        break;
                    }
                }
            }
        }
        W.get().durum = Durum::Hazir;
        gunluk_kaydet();
        false
    }

    fn birine(&mut self, b: &Bss, tur: Tur, parola: &str) -> Result<(), StaFail> {
        let (rates, extra_ies) = self.st.assoc_cfg(b);
        let mut cfg = StaCfg { pmf_capable: true, rates, extra_ies, ..Default::default() };
        match tur {
            Tur::Wpa3 => cfg.sae_pw = Some(parola.as_bytes().to_vec()),
            Tur::Wpa2 => cfg.pmk = Some(pmk(parola, &b.ssid)),
            _ => {}
        }
        let r = self.dene(b, &cfg);
        let Err(f) = &r else { return r };
        // WPA2'yi de kabul eden ağ WPA3 denemesine hiç yanıt vermediyse.
        let psk = b.rsn.as_ref().is_some_and(|r| r.akm.contains(&ws::AKM_PSK));
        if tur == Tur::Wpa3 && psk && ws::psk_fallback_ok(f, self.ot.td_bits) && parola_uygun(Tur::Wpa2, parola).is_ok() {
            yaz("WPA3'e yanıt yok, WPA2 deneniyor");
            self.st.leave(&mut self.ot, true);
            cfg.sae_pw = None;
            cfg.pmk = Some(pmk(parola, &b.ssid));
            return self.dene(b, &cfg);
        }
        r
    }

    fn dene(&mut self, b: &Bss, cfg: &StaCfg) -> Result<(), StaFail> {
        soyle("Kimlik doğrulanıyor");
        let mut adim = |p| match p {
            Phase::Associating => soyle("Erişim noktasına bağlanılıyor"),
            Phase::Handshake => soyle("Parola doğrulanıyor"),
        };
        self.st.connect(b, cfg, &mut self.ot, &mut adim, &emir_var)
    }

    fn surdur(&mut self) -> bool {
        let kopan = loop {
            if let Some(f) = self.st.run(&mut self.ot, 500, &emir_var) {
                break Some(f);
            }
            if let Some(s) = self.st.signal() {
                W.get().sinyal = s;
            }
            match W.get().emir {
                // Bağlıyken tarama yok; liste eski hâliyle kalır.
                Some(Emir::Tara) => W.get().emir = None,
                Some(_) => break None,
                None => {}
            }
        };
        let w = W.get();
        w.durum = Durum::Hazir;
        w.ad.clear();
        w.sinyal = 0;
        w.gelen.clear();
        w.giden.clear();
        yaz(&format!("{:?}", self.st.count));
        if let Some(f) = &kopan {
            yaz(&format!("koptu: {f:?}"));
        }
        self.st.leave(&mut self.ot, true);
        soyle(kopan.as_ref().map_or("Bağlantı kesildi".into(), neden));
        gunluk_kaydet();
        kopan.is_some()
    }
}
