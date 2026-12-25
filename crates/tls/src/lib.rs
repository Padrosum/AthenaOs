//! TLS 1.2/1.3 istemcisi: rustls'in tamponsuz arayüzü, RustCrypto şifreleri, Mozilla kökleri.
//!
//! Doğrulama rustls'indir ve kapatılamaz: zincir, sunucu adı, tarih. Uzun hesapların arasında
//! `ara` çağrılır; çekirdek orada sırayı bırakır.
#![no_std]
extern crate alloc;
#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests;

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::time::Duration;
use rustls::client::{ClientConnectionData, Resumption, UnbufferedClientConnection, WebPkiServerVerifier};
use rustls::crypto::{ActiveKeyExchange, SharedSecret, SupportedKxGroup, WebPkiSupportedAlgorithms};
use rustls::pki_types::{
    AlgorithmIdentifier, InvalidSignature, ServerName, SignatureVerificationAlgorithm, TrustAnchor, UnixTime,
};
use rustls::time_provider::TimeProvider;
use rustls::unbuffered::{ConnectionState, EncodeError, EncryptError, UnbufferedStatus, WriteTraffic};
use rustls::{CertificateError, CipherSuite, Error, NamedGroup, RootCertStore};

pub use rustls::ClientConfig;

pub type Sonuc<T> = Result<T, String>;

/// Altındaki TCP bağlantısı; ikisi de iş bitene kadar bekler.
pub trait Akis {
    /// 0: karşı taraf kapattı.
    fn oku(&mut self, buf: &mut [u8]) -> Sonuc<usize>;
    fn yaz(&mut self, veri: &[u8]) -> Sonuc<()>;
}

const YARIDA: &str = "Bağlantı yarıda kesildi";
/// İki tam kayıt sığar; büyük sertifika zinciri için [`EN_BUYUK`]e dek büyür.
const TAMPON: usize = 40 << 10;
const EN_BUYUK: usize = 256 << 10;

// ------------------------------------------------- Hesapların arasında durma

struct Ara<T: ?Sized + 'static>(&'static T, fn());

impl<T: ?Sized> core::fmt::Debug for Ara<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Ara")
    }
}

impl SignatureVerificationAlgorithm for Ara<dyn SignatureVerificationAlgorithm> {
    fn verify_signature(&self, key: &[u8], msg: &[u8], sig: &[u8]) -> Result<(), InvalidSignature> {
        (self.1)();
        let r = self.0.verify_signature(key, msg, sig);
        (self.1)();
        r
    }
    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        self.0.public_key_alg_id()
    }
    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.0.signature_alg_id()
    }
}

impl SupportedKxGroup for Ara<dyn SupportedKxGroup> {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        (self.1)();
        let k = self.0.start()?;
        (self.1)();
        Ok(Box::new(AraKx(k, self.1)))
    }
    fn name(&self) -> NamedGroup {
        self.0.name()
    }
}

struct AraKx(Box<dyn ActiveKeyExchange>, fn());

impl ActiveKeyExchange for AraKx {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        (self.1)();
        let r = self.0.complete(peer);
        (self.1)();
        r
    }
    fn pub_key(&self) -> &[u8] {
        self.0.pub_key()
    }
    fn group(&self) -> NamedGroup {
        self.0.group()
    }
}

#[derive(Debug)]
struct Saat(fn() -> i64);

impl TimeProvider for Saat {
    fn current_time(&self) -> Option<UnixTime> {
        u64::try_from((self.0)()).ok().map(|ms| UnixTime::since_unix_epoch(Duration::from_millis(ms)))
    }
}

/// Bir kez çağrılıp saklanır: sarmalanan algoritma tabloları geri verilmez.
pub fn ayar(ara: fn(), unix_ms: fn() -> i64) -> Sonuc<Arc<ClientConfig>> {
    kokle_ayar(webpki_roots::TLS_SERVER_ROOTS.to_vec(), ara, unix_ms)
}

fn kokle_ayar(kokler: Vec<TrustAnchor<'static>>, ara: fn(), unix_ms: fn() -> i64) -> Sonuc<Arc<ClientConfig>> {
    type Alg = &'static dyn SignatureVerificationAlgorithm;
    let sar = |a: &[Alg]| -> &'static [Alg] {
        a.iter().map(|a| &*Box::leak(Box::new(Ara(*a, ara))) as Alg).collect::<Vec<_>>().leak()
    };
    let mut p = rustls_rustcrypto::provider();
    let algs = p.signature_verification_algorithms;
    p.signature_verification_algorithms = WebPkiSupportedAlgorithms {
        all: sar(algs.all),
        mapping: algs.mapping.iter().map(|(s, a)| (*s, sar(a))).collect::<Vec<_>>().leak(),
    };
    for g in &mut p.kx_groups {
        *g = Box::leak(Box::new(Ara(*g, ara)));
    }
    // AES komutları kullanılmadığından ChaCha20 daha hızlıdır; önce o istenir.
    p.cipher_suites.sort_by_key(|s| {
        let chacha = matches!(
            s.suite(),
            CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
                | CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
                | CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
        );
        (s.tls13().is_none(), !chacha)
    });
    let p = Arc::new(p);
    let dogrulayici = WebPkiServerVerifier::builder_with_provider(Arc::new(RootCertStore { roots: kokler }), p.clone())
        .build()
        .map_err(|e| e.to_string())?;
    let mut c = ClientConfig::builder_with_details(p, Arc::new(Saat(unix_ms)))
        .with_safe_default_protocol_versions()
        .map_err(hata)?
        .with_webpki_verifier(dogrulayici)
        .with_no_client_auth();
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    c.resumption = Resumption::disabled();
    Ok(Arc::new(c))
}

fn hata(e: Error) -> String {
    use CertificateError::*;
    let s = match &e {
        Error::InvalidCertificate(c) => match c {
            Expired | ExpiredContext { .. } => "sertifikanın süresi dolmuş (saat doğru mu? Date;)",
            NotValidYet | NotValidYetContext { .. } => "sertifika daha geçerli değil (saat doğru mu? Date;)",
            UnknownIssuer => "sertifikayı tanınan bir kurum imzalamamış",
            NotValidForName | NotValidForNameContext { .. } => "sertifika başka bir sunucunun",
            BadSignature => "sertifikanın imzası yanlış",
            _ => return format!("Güvenli bağlantı reddedildi: sertifika geçersiz ({c:?})"),
        },
        Error::AlertReceived(a) => return format!("Sunucu güvenli bağlantıyı reddetti ({a:?})"),
        Error::PeerIncompatible(_) => "sunucuyla ortak bir şifreleme yok",
        Error::InvalidMessage(_) => "sunucu TLS konuşmuyor ya da yanıtı bozuk",
        _ => return format!("Güvenli bağlantı kurulamadı ({e:?})"),
    };
    format!("Güvenli bağlantı reddedildi: {s}")
}

// ------------------------------------------------------------------- Bağlantı

enum Hal {
    Hazir,
    Veri,
    Bitti,
}

pub struct Tls<A> {
    bag: UnbufferedClientConnection,
    akis: A,
    /// Çözülmemiş kayıtlar; ilk `dolu` baytı geçerli.
    gelen: Vec<u8>,
    dolu: usize,
    giden: Vec<u8>,
    /// Çözülmüş, henüz okunmamış veri ve okunan kısmı.
    duz: Vec<u8>,
    okunan: usize,
    bitti: bool,
}

impl<A: Akis> Tls<A> {
    /// El sıkışır; sertifika doğrulanmadan dönmez.
    pub fn baglan(ayar: Arc<ClientConfig>, ad: &str, akis: A) -> Sonuc<Self> {
        let ad = ServerName::try_from(ad.trim_end_matches('.').to_string());
        let ad = ad.map_err(|_| "Sunucu adı geçersiz".to_string())?;
        let bag = UnbufferedClientConnection::new(ayar, ad).map_err(hata)?;
        let (gelen, giden, duz) = (vec![0; TAMPON], Vec::new(), Vec::new());
        let mut t = Self { bag, akis, gelen, dolu: 0, giden, duz, okunan: 0, bitti: false };
        match t.adim()? {
            Hal::Hazir => Ok(t),
            _ => Err(YARIDA.into()),
        }
    }

    /// Ağdan en az bir bayt okur.
    fn doldur(&mut self) -> Sonuc<()> {
        if self.dolu == self.gelen.len() {
            if self.dolu >= EN_BUYUK {
                return Err("Sunucunun TLS iletisi çok büyük".into());
            }
            self.gelen.resize(self.dolu * 2, 0);
        }
        let n = self.akis.oku(&mut self.gelen[self.dolu..])?;
        self.dolu += n;
        if n == 0 { Err(YARIDA.into()) } else { Ok(()) }
    }

    fn at(&mut self, n: usize) {
        self.gelen.copy_within(n..self.dolu, 0);
        self.dolu -= n;
    }

    /// Eldeki kayıtları işler; el sıkışma sürüyorsa bitene kadar okuyup yazar.
    fn adim(&mut self) -> Sonuc<Hal> {
        loop {
            let UnbufferedStatus { mut discard, state } = self.bag.process_tls_records(&mut self.gelen[..self.dolu]);
            let mut bekle = false;
            let mut son = None;
            match state.map_err(hata)? {
                ConnectionState::ReadTraffic(mut t) => {
                    while let Some(k) = t.next_record() {
                        let k = k.map_err(hata)?;
                        discard += k.discard;
                        self.duz.extend_from_slice(k.payload);
                    }
                    son = Some(Hal::Veri);
                }
                ConnectionState::EncodeTlsData(mut e) => {
                    let bas = self.giden.len();
                    let n = loop {
                        match e.encode(&mut self.giden[bas..]) {
                            Ok(n) => break n,
                            Err(EncodeError::InsufficientSize(i)) => self.giden.resize(bas + i.required_size, 0),
                            Err(e) => return Err(e.to_string()),
                        }
                    };
                    self.giden.truncate(bas + n);
                }
                ConnectionState::TransmitTlsData(t) => {
                    self.akis.yaz(&self.giden)?;
                    self.giden.clear();
                    t.done();
                }
                ConnectionState::BlockedHandshake => bekle = true,
                ConnectionState::WriteTraffic(_) => son = Some(Hal::Hazir),
                ConnectionState::PeerClosed | ConnectionState::Closed => son = Some(Hal::Bitti),
                _ => return Err("Beklenmeyen TLS durumu".into()),
            }
            self.at(discard);
            if bekle {
                self.doldur()?;
            }
            if let Some(s) = son {
                return Ok(s);
            }
        }
    }

    /// 0: karşı taraf bağlantıyı kurallı biçimde (close_notify) kapattı. Kuralsız kapanış hatadır.
    pub fn oku(&mut self, buf: &mut [u8]) -> Sonuc<usize> {
        while self.okunan == self.duz.len() && !self.bitti {
            self.duz.clear();
            self.okunan = 0;
            match self.adim()? {
                Hal::Hazir => self.doldur()?,
                Hal::Veri => {}
                Hal::Bitti => self.bitti = true,
            }
        }
        let d = &self.duz[self.okunan..];
        let n = d.len().min(buf.len());
        buf[..n].copy_from_slice(&d[..n]);
        self.okunan += n;
        Ok(n)
    }

    pub fn yaz(&mut self, veri: &[u8]) -> Sonuc<()> {
        for p in veri.chunks(16 << 10) {
            loop {
                let UnbufferedStatus { discard, state } = self.bag.process_tls_records(&mut self.gelen[..self.dolu]);
                if let Ok(ConnectionState::WriteTraffic(w)) = state {
                    sifrele(w, p, &mut self.giden)?;
                    self.at(discard);
                    break;
                }
                self.at(discard);
                if let Hal::Bitti = self.adim()? {
                    return Err(YARIDA.into());
                }
            }
            self.akis.yaz(&self.giden)?;
            self.giden.clear();
        }
        Ok(())
    }
}

fn sifrele(mut w: WriteTraffic<'_, ClientConnectionData>, veri: &[u8], o: &mut Vec<u8>) -> Sonuc<()> {
    o.resize(veri.len() + 64, 0);
    let n = match w.encrypt(veri, o) {
        Err(EncryptError::InsufficientSize(i)) => {
            o.resize(i.required_size, 0);
            w.encrypt(veri, o)
        }
        r => r,
    };
    n.map(|n| o.truncate(n)).map_err(|e| e.to_string())
}
