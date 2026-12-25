use crate::*;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, SupportedProtocolVersion};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};

static KOK: &[u8] = include_bytes!("../tests/sertifika/kok.der");
const YIL_2030: i64 = 1_893_456_000_000;

static ARA: AtomicUsize = AtomicUsize::new(0);
fn ara() {
    ARA.fetch_add(1, Ordering::Relaxed);
}

/// Bellekteki sunucu: istemcinin yazdığını hemen işler, `yanit`ı yollayıp kapatır.
struct Sunucu {
    s: ServerConnection,
    yanit: Vec<u8>,
    gordu: Vec<u8>,
    /// (kaçıncı bayt, xor) gönderilenin bozulacağı yer.
    boz: Option<(usize, u8)>,
    giden: usize,
    /// Kurallı kapatsın mı?
    kapat: bool,
    boy: usize,
}

impl Akis for &mut Sunucu {
    fn oku(&mut self, buf: &mut [u8]) -> Sonuc<usize> {
        let n = buf.len().min(self.boy);
        let n = self.s.write_tls(&mut &mut buf[..n]).unwrap_or(0);
        if let Some((i, x)) = self.boz
            && (self.giden..self.giden + n).contains(&i)
        {
            buf[i - self.giden] ^= x;
        }
        self.giden += n;
        Ok(n)
    }
    fn yaz(&mut self, mut veri: &[u8]) -> Sonuc<()> {
        while !veri.is_empty() {
            self.s.read_tls(&mut veri).unwrap();
            let _ = self.s.process_new_packets();
        }
        let mut b = [0; 4096];
        while let Ok(n @ 1..) = self.s.reader().read(&mut b) {
            self.gordu.extend_from_slice(&b[..n]);
            if self.gordu.ends_with(b"\n\n") {
                self.s.writer().write_all(&self.yanit).unwrap();
                if self.kapat {
                    self.s.send_close_notify();
                }
            }
        }
        Ok(())
    }
}

fn sunucu(tur: &str, surum: &'static SupportedProtocolVersion) -> Sunucu {
    let (c, k): (&[u8], &[u8]) = match tur {
        "ec" => (include_bytes!("../tests/sertifika/ec.der"), include_bytes!("../tests/sertifika/ec.key.der")),
        _ => (include_bytes!("../tests/sertifika/rsa.der"), include_bytes!("../tests/sertifika/rsa.key.der")),
    };
    let c = ServerConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_protocol_versions(&[surum])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(c)], PrivatePkcs8KeyDer::from(k).into())
        .unwrap();
    let mut s = ServerConnection::new(Arc::new(c)).unwrap();
    s.set_buffer_limit(None);
    let yanit = (0..100_000u32).map(|i| (i * 7 >> 3) as u8).collect();
    Sunucu { s, yanit, gordu: vec![], boz: None, giden: 0, kapat: true, boy: 1460 }
}

fn istemci(kok: &'static [u8], saat: fn() -> i64) -> Arc<ClientConfig> {
    let kok = CertificateDer::from(kok);
    kokle_ayar(vec![webpki::anchor_from_trusted_cert(&kok).unwrap().to_owned()], ara, saat).unwrap()
}

fn al(c: &Arc<ClientConfig>, ad: &str, s: &mut Sunucu) -> Sonuc<Vec<u8>> {
    let mut t = Tls::baglan(c.clone(), ad, s)?;
    t.yaz(&[b'x'; 40_000])?;
    t.yaz(b"\n\n")?;
    let (mut o, mut b) = (Vec::new(), [0; 5000]);
    loop {
        match t.oku(&mut b)? {
            0 => return Ok(o),
            n => o.extend_from_slice(&b[..n]),
        }
    }
}

const SURUMLER: [&SupportedProtocolVersion; 2] = [&rustls::version::TLS13, &rustls::version::TLS12];

#[test]
fn iki_surum_iki_anahtar() {
    let c = istemci(KOK, || YIL_2030);
    for v in SURUMLER {
        for tur in ["ec", "rsa"] {
            for ad in ["iyi.test", "x.alt.test", "10.0.2.2"] {
                let mut s = sunucu(tur, v);
                let o = al(&c, ad, &mut s).unwrap();
                assert!(o == s.yanit && s.gordu.len() == 40_002, "{tur} {ad}");
            }
        }
    }
    assert!(ARA.load(Ordering::Relaxed) > 0);
}

#[test]
fn gecersiz_sertifika_reddedilir() {
    let dene = |c: Arc<ClientConfig>, ad: &str, want: &str| {
        for v in SURUMLER {
            let mut s = sunucu("ec", v);
            let e = al(&c, ad, &mut s).unwrap_err();
            assert!(e.contains(want), "{e}");
            assert!(s.gordu.is_empty(), "doğrulanmadan veri gitti");
        }
    };
    dene(istemci(KOK, || YIL_2030), "kotu.test", "başka bir sunucunun");
    dene(istemci(KOK, || YIL_2030), "10.0.2.3", "başka bir sunucunun");
    dene(istemci(KOK, || 2 * YIL_2030), "iyi.test", "süresi dolmuş");
    dene(istemci(KOK, || YIL_2030 / 2), "iyi.test", "daha geçerli değil");
    dene(istemci(KOK, || -1), "iyi.test", "");
    dene(ayar(ara, || YIL_2030).unwrap(), "iyi.test", "tanınan bir kurum");
}

#[test]
fn yarida_kesilen_hatadir() {
    let c = istemci(KOK, || YIL_2030);
    for v in SURUMLER {
        let mut s = sunucu("ec", v);
        s.kapat = false;
        assert_eq!(al(&c, "iyi.test", &mut s).unwrap_err(), YARIDA);
    }
}

/// Sunucudan gelen tek bir bozuk bit ya bağlantıyı bozar ya hiçbir şeyi değiştirmez; panik olmaz.
#[test]
fn bozuk_bayt() {
    let c = istemci(KOK, || YIL_2030);
    for v in SURUMLER {
        let mut s = sunucu("ec", v);
        s.yanit.truncate(300);
        al(&c, "iyi.test", &mut s).unwrap();
        for i in (0..s.giden).step_by(3) {
            let mut s = sunucu("ec", v);
            s.yanit.truncate(300);
            s.boy = 1 + i % 700;
            s.boz = Some((i, 1 << (i % 8)));
            if let Ok(o) = al(&c, "iyi.test", &mut s) {
                assert_eq!(o, s.yanit);
            }
        }
    }
}
