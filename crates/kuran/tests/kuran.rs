use kuran::*;
use sha2::{Digest, Sha256};

/// Tanzil'in koşulu: metin değiştirilemez.
#[test]
fn arapca_metin_indirildigi_gibi() {
    let d = Sha256::digest(include_bytes!("../veri/arapca.txt"));
    let h: String = d.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(h, "7f30c647331a61100ebf24a80507dc0fcdd9f2df97f1312b5b2dfcb982a7f326");
}

/// İki metnin satırları da sureler.txt'nin dediği sırada ve sayıda.
#[test]
fn ayetler_eksiksiz_ve_sirali() {
    let k = Kuran::ac().unwrap();
    let beklenen: Vec<_> = k.sureler.iter().enumerate().flat_map(|(s, v)| (1..=v.ayet).map(move |a| format!("{}|{a}", s + 1))).collect();
    assert_eq!(beklenen.len(), AYET);
    for m in [include_str!("../veri/arapca.txt"), include_str!("../veri/meal.txt")] {
        let var: Vec<_> = m.lines().filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.match_indices('|').nth(1).map_or("", |i| &l[..i.0])).collect();
        assert_eq!(var, beklenen);
    }
    for s in 1..=SURE {
        for a in 1..=k.sureler[s - 1].ayet {
            assert!(!k.ayet(s, a).is_empty() && k.meal(s, a).len() > 2, "{s}:{a}");
        }
    }
    assert_eq!((k.ayet(0, 1), k.ayet(115, 1), k.ayet(1, 8), k.meal(1, 0), k.besmele(115)), ("", "", "", "", ""));
}

#[test]
fn besmele_ilk_ayetten_ayrilir() {
    let k = Kuran::ac().unwrap();
    let b = k.ayet(1, 1);
    assert_eq!(k.ayet(2, 1), "الٓمٓ");
    assert_eq!((k.besmele(1), k.besmele(9)), ("", ""));
    for s in (2..=SURE).filter(|s| *s != 9) {
        // 95 ve 97'de baştaki harf şeddelidir.
        let sedde = if s == 95 || s == 97 { 1 } else { 0 };
        assert_eq!(k.besmele(s).replacen('\u{651}', "", sedde), b, "{s}");
    }
}

/// Vikikaynak'ta kaymış olan yerler yerinde mi.
#[test]
fn meal_dogru_ayette() {
    let k = Kuran::ac().unwrap();
    for (s, a, soz) in [(1, 5, "Sade sana ederiz"), (4, 20, "zevceyi"), (4, 24, "harb esiri"), (4, 170, "Ey insanlar"), (5, 7, "misakını"), (5, 8, "adâlet"), (17, 47, "sihirli"), (17, 50, "taş olun"), (57, 13, "münafık"), (16, 72, "torunlar"), (6, 100, "(100-101)"), (112, 1, "Allah")] {
        assert!(k.meal(s, a).contains(soz), "{s}:{a} {}", k.meal(s, a));
    }
}

#[test]
fn yer_bulur() {
    let k = Kuran::ac().unwrap();
    for (s, y) in [("2", (2, 1)), ("2:255", (2, 255)), (" bakara  255 ", (2, 255)), ("Yasin", (36, 1)), ("YÂSÎN SURESİ", (36, 1)), ("ali imran 7", (3, 7)), ("Âl-i İmrân", (3, 1)), ("mumin", (40, 1)), ("nas", (114, 1)), ("nâs", (114, 1)), ("felak/3", (113, 3))] {
        assert_eq!(k.yer(s), Some(y), "{s}");
    }
    for s in ["", " ", ":", "0", "115", "2:0", "2:287", "xyz", "99999999999999999999999", "1:99999999999999999999999"] {
        assert_eq!(k.yer(s), None, "{s}");
    }
}

#[test]
fn her_sure_adiyla_bulunur() {
    let k = Kuran::ac().unwrap();
    for (i, s) in k.sureler.iter().enumerate() {
        assert_eq!(k.yer(s.ad), Some((i + 1, 1)), "{}", s.ad);
    }
}

#[test]
fn arama_sirayla_ve_yazimdan_bagimsiz() {
    let k = Kuran::ac().unwrap();
    let hepsi = |s: &str| {
        let (mut v, mut y) = (vec![], (0, 0));
        while let Some(n) = k.ara(s, y) {
            assert!(n > y);
            v.push(n);
            y = n;
        }
        v
    };
    assert!(hepsi("sabır").len() > 10);
    assert_eq!(hepsi("SABIR"), hepsi("sabir"));
    assert_eq!(hepsi("ne gaflet basar"), [(2, 255)]);
    assert!(hepsi("  ").is_empty() && hepsi("’").is_empty());
}
