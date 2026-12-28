//! `veri/kpxc.kdbx` KeePassXC 2.8 ile, ötekiler `keepass` kitaplığıyla (0.18.9) üretildi.
use kdbx::*;

const SOZ: &str = "gizli söz ğüşİ";

fn oku(ad: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/veri/{ad}.kdbx", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn keepassxc_kasasi() {
    let k = ac(&oku("kpxc"), SOZ).unwrap();
    let ozet: Vec<_> = k.kayitlar.iter().map(|k| (k.grup.as_str(), k.baslik.as_str(), k.kullanici.as_str(), k.parola.as_str())).collect();
    // Silinen kayıt ve "Maaş kartı"nın eski parolası görünmez.
    assert_eq!(ozet, [("", "E-posta", "padros@örnek", "şifre<&>\"1"), ("Banka/Kartlar", "Maaş kartı", "kart", "yeni 🔑")]);
    assert_eq!(k.kayitlar[0].adres, "https://ornek.com");
    assert_eq!(k.kayitlar[0].not.as_str(), "satır 1\nsatır 2");
    assert_eq!(ac(&oku("kpxc"), "gizli soz").err(), Some(Hata::Parola));
}

#[test]
fn butun_sifre_turleri() {
    for ad in ["chacha-argon2d", "argon2d-v10", "argon2id"] {
        let k = ac(&oku(ad), "p").unwrap_or_else(|e| panic!("{ad}: {e}"));
        assert_eq!(k.kayitlar.len(), 3, "{ad}");
        for (i, k) in k.kayitlar.iter().enumerate() {
            assert_eq!((k.baslik.as_str(), k.parola.as_str()), (format!("k{i:03}").as_str(), format!("p{i}-ğ").as_str()), "{ad}");
            let mut d: Vec<_> = k.diger.iter().map(|a| (a.ad.as_str(), a.deger.as_str(), a.gizli)).collect();
            d.sort();
            assert_eq!(d, [("Müşteri <No>", "a & b", false), ("PIN", "4321", true)], "{ad}");
        }
        assert_eq!(ac(&oku(ad), "P").err(), Some(Hata::Parola), "{ad}");
    }
    assert_eq!(ac(&oku("twofish"), "p").err(), Some(Hata::Desteksiz));
}

#[test]
fn yabanci_dosya() {
    assert_eq!(yokla(b""), Err(Hata::Yabanci));
    assert_eq!(yokla(b"\x89PNG\r\n\x1a\n0000"), Err(Hata::Yabanci));
    assert_eq!(yokla(&oku("eski-kdbx3")), Err(Hata::Eski));
    let mut d = oku("aes-hizli");
    assert_eq!(yokla(&d), Ok(()));
    d[10] = 3;
    assert_eq!(yokla(&d), Err(Hata::Eski));
}

fn rastgele(t: &mut u64) -> usize {
    *t ^= *t << 13;
    *t ^= *t >> 7;
    *t ^= *t << 17;
    (*t >> 8) as usize
}

/// Bozuk ya da kesik dosya hata verir: çökmez, takılmaz, açılmaz.
#[test]
fn bozuk_dosyalar() {
    let iyi = oku("aes-hizli");
    assert_eq!(ac(&iyi, "p").unwrap().kayitlar.len(), 300);
    let mut t = 0x9E37_79B9_7F4A_7C15;
    for n in 0..4000 {
        let mut d = iyi.clone();
        match n % 4 {
            0 => d.truncate(rastgele(&mut t) % iyi.len()),
            // Başlık asıl çözülen yerdir; değişikliklerin çoğu oraya.
            1 | 2 => {
                let i = rastgele(&mut t) % 260;
                d[i] ^= 1 << (rastgele(&mut t) % 8);
            }
            _ => {
                let i = rastgele(&mut t) % iyi.len();
                d[i] ^= 1 << (rastgele(&mut t) % 8);
            }
        }
        if d == iyi {
            continue;
        }
        assert!(ac(&d, "p").is_err(), "{n}");
    }
}

/// HMAC'tan geçmiş gibi doğrudan XML katmanı: değişen XML ne çökertir ne takar.
#[test]
fn bozuk_xml() {
    let iyi = r#"<?xml version="1.0"?><!-- a --><KeePassFile><Meta><DatabaseName>Ad &amp; soyad &#x131;</DatabaseName><RecycleBinUUID>Cop=</RecycleBinUUID></Meta><Root><Group><UUID>K=</UUID><Name>Kök</Name>
<Group><UUID>Cop=</UUID><Name>Çöp</Name><Entry><String><Key>Title</Key><Value>silik</Value></String></Entry></Group>
<Group><Name>İç</Name><Entry><String><Key>Title</Key><Value><![CDATA[<b>]]></Value></String><String><Key>Password</Key><Value Protected="True"/></String><Binary><Key>x</Key><Value Ref="0"/></Binary><History><Entry><String><Key>Title</Key><Value>eski</Value></String></Entry></History></Entry></Group></Group></Root></KeePassFile>"#;
    let k = xml_dene(iyi).unwrap();
    assert_eq!((k.ad.as_str(), k.kayitlar.len()), ("Ad & soyad ı", 1));
    assert_eq!((k.kayitlar[0].grup.as_str(), k.kayitlar[0].baslik.as_str(), k.kayitlar[0].diger.len()), ("İç", "<b>", 0));
    let mut t = 7;
    let harf: Vec<char> = iyi.chars().collect();
    let ek = ['<', '>', '/', '&', ';', '"', ' ', 'A', '#', '!', '\u{0}', 'ğ'];
    for _ in 0..30_000 {
        let mut s = harf.clone();
        for _ in 0..1 + rastgele(&mut t) % 3 {
            let i = rastgele(&mut t) % s.len();
            match rastgele(&mut t) % 4 {
                0 => _ = s.remove(i),
                1 => s.insert(i, ek[rastgele(&mut t) % ek.len()]),
                2 => s[i] = ek[rastgele(&mut t) % ek.len()],
                _ => {
                    let j = (i + rastgele(&mut t) % 80).min(s.len());
                    let p = s[i..j].to_vec();
                    if rastgele(&mut t) % 2 == 0 { s.splice(i..j, []); } else { s.splice(i..i, p); }
                }
            }
        }
        _ = xml_dene(&s.iter().collect::<String>());
    }
    for s in ["", " ", "<", "<KeePassFile>", "</KeePassFile>", "<a/>", "<KeePassFile/><KeePassFile/>", "<!DOCTYPE x><KeePassFile/>", "<KeePassFile>&bom;</KeePassFile>", &"<KeePassFile>".repeat(100_000)] {
        assert!(xml_dene(s).is_err(), "{}", &s[..s.len().min(40)]);
    }
}

/// Sıfırlarla şişirilmiş küçük dosya ve abartılı bellek isteği. Sayılar elle bozulur; HMAC'tan önce reddedilir.
#[test]
fn abartili_bellek_istegi() {
    let mut d = oku("argon2id");
    let i = d.windows(5).position(|w| w == b"\x01\0\0\0M").unwrap() + 5 + 4;
    d[i..i + 8].copy_from_slice(&(8u64 << 30).to_le_bytes());
    assert_eq!(yokla(&d), Err(Hata::Bellek));
    let mut d = oku("aes-hizli");
    let i = d.windows(5).position(|w| w == b"\x01\0\0\0R").unwrap() + 5 + 4;
    d[i + 5] = 1;
    assert_eq!(yokla(&d), Err(Hata::Desteksiz));
}
