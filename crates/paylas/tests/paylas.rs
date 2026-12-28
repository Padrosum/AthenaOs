use paylas::*;

const KOD: &str = "482913";

fn coz(ilk: &str) -> Yer {
    let ham = format!("{ilk} HTTP/1.1\r\nHost: x\r\n\r\n");
    yer(&oku(ham.as_bytes()).unwrap().unwrap().0, KOD)
}

#[test]
fn istek() {
    let ham = b"POST /482913/g?ad=a.txt HTTP/1.1\r\nhost: 10.0.0.2:8080\r\nCONTENT-LENGTH: 12\r\nExpect: 100-continue\r\n\r\ngovde";
    let (i, n) = oku(ham).unwrap().unwrap();
    assert_eq!((i.gonderme, i.boy, i.bekliyor, &ham[n..]), (true, Some(12), true, &b"govde"[..]));
    // Parça parça gelen başlık: bitene kadar beklenir.
    for k in 0..n {
        assert_eq!(oku(&ham[..k]), Ok(None), "{k}");
    }
    let hata = |s: &str| oku(s.as_bytes()).unwrap_err();
    assert_eq!(hata("GET / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n"), 400);
    assert_eq!(hata("POST / HTTP/1.1\r\nContent-Length: +5\r\n\r\n"), 400);
    assert_eq!(hata("POST / HTTP/1.1\r\nContent-Length: 99999999999999999999999\r\n\r\n"), 413);
    assert_eq!(hata("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"), 411);
    assert_eq!(hata("DELETE / HTTP/1.1\r\n\r\n"), 405);
    assert_eq!(hata("GET http://a/ HTTP/1.1\r\n\r\n"), 400);
    assert_eq!(hata("\x16\x03\x01 merhaba\r\n\r\n"), 400);
    assert_eq!(oku(&vec![b'a'; EN_BUYUK_BAS]), Err(431));
}

#[test]
fn yerler() {
    assert_eq!(coz("GET /"), Yer::Giris);
    assert_eq!(coz("GET /gir?k=482913"), Yer::Gir);
    assert_eq!(coz("GET /gir?k=482+913"), Yer::Gir);
    assert_eq!(coz("GET /gir?k=111111"), Yer::YanlisKod);
    assert_eq!(coz("GET /gir"), Yer::YanlisKod);
    assert_eq!(coz("GET /482914/d/a"), Yer::YanlisKod);
    assert_eq!(coz("POST /1/g?ad=a"), Yer::YanlisKod);
    assert_eq!(coz("GET /favicon.ico"), Yer::Yok);
    assert_eq!(coz("GET /482913"), Yer::Klasor("".into()));
    assert_eq!(coz("GET /482913/k/"), Yer::Klasor("".into()));
    assert_eq!(coz("GET /482913/k/Alt%20kl/iki/"), Yer::Klasor("Alt kl/iki".into()));
    assert_eq!(coz("GET /482913/d/%C5%9Fark%C4%B1+1.txt"), Yer::Dosya("şarkı+1.txt".into()));
    assert_eq!(coz("POST /482913/g?ad=..%2F..%2FAdam.HC"), Yer::Gelen("Adam.HC".into()));
    assert_eq!(coz("POST /482913/d/a"), Yer::Yok);
}

/// Paylaşılan klasörden çıkılamaz.
#[test]
fn disari_cikilmaz() {
    for y in ["..", "../Ayarlar.txt", "a/../../b", "%2e%2e/b", "a%2F..%2Fb", "a%5C..%5Cb", "./a", "a//b", "a%00b", "%zz", "%", "%ff", "", "/"] {
        assert_eq!(coz(&format!("GET /482913/d/{y}")), Yer::Yok, "{y}");
    }
}

#[test]
fn adlar() {
    for (g, c) in [("a.txt", "a.txt"), ("C:\\x\\foto.jpg", "foto.jpg"), ("../..", "dosya"), ("", "dosya"), (" .gizli. ", "gizli"),
                   ("so<r>u?\n\"$.txt", "so_r_u____.txt"), ("Ölçü ğüş.pdf", "Ölçü ğüş.pdf")] {
        assert_eq!(temiz_ad(g), c);
    }
    let u = temiz_ad(&format!("{}.jpeg", "ğ".repeat(200)));
    assert!(u.len() <= 120 && u.ends_with("ğ.jpeg"), "{u}");
    let var = |a: &str| ["a.txt", "a (2).txt", "b"].contains(&a);
    assert_eq!(bos_ad("a.txt", var).unwrap(), "a (3).txt");
    assert_eq!(bos_ad("b", var).unwrap(), "b (2)");
    assert_eq!(bos_ad("yeni", var).unwrap(), "yeni");
    assert_eq!(bos_ad("x", |_| true), None);
}

/// Dosya adı sayfaya kod sokamaz.
#[test]
fn sayfada_kacis() {
    let kotu = "'><script>alert(1)</script>&\".txt";
    let g = [Girdi { ad: kotu.into(), klasor: false, boy: 1_572_864 }, Girdi { ad: "Alt".into(), klasor: true, boy: 0 }];
    let h = liste_sayfasi(KOD, kotu, "üst/k'l", &g, 1000);
    assert_eq!(h.matches("<script>").count(), 1); // yalnız kendi betiğimiz
    assert!(h.contains("/482913/d/%C3%BCst/k%27l/%27%3E%3Cscript%3E"));
    assert!(h.contains("1,5 MB") && h.contains("/482913/k/%C3%BCst'"));
    let bas = String::from_utf8(dosya_basi("a\r\nX: y\".txt", 5)).unwrap();
    assert!(bas.contains("filename*=UTF-8''a%0D%0AX%3A%20y%22.txt\r\n"), "{bas}");
}

#[test]
fn karekod() {
    let q = Qr::yeni("http://192.168.100.125:8080/482913/").unwrap();
    assert!((25..=33).contains(&q.en()));
    assert!(q.nokta(0, 0) && !q.nokta(1, 1) && q.nokta(3, 3) && !q.nokta(-1, 0) && !q.nokta(q.en() as i64, 0));
    assert!(Qr::yeni(&"a".repeat(4000)).is_none());
}
