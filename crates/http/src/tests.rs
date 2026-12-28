use crate::*;
use alloc::format;
use alloc::string::{String, ToString};

use alloc::vec::Vec;

fn bir(a: &str, b: &str) -> String {
    Adres::coz(a).unwrap().birlestir(b).map_or(String::new(), |a| a.to_string())
}

#[test]
fn adres_coz() {
    let coz = |s: &str| Adres::coz(s).map(|a| a.to_string());
    for (a, b) in [
        ("http://Ornek.COM", "http://ornek.com/"),
        ("  https://a.b:443/x\n", "https://a.b/x"),
        ("http://a:443", "http://a:443/"),
        ("http://a?q=1 2#ç", "http://a/?q=1%202#%C3%A7"),
        ("https://tr.wikipedia.org/wiki/İzmir", "https://tr.wikipedia.org/wiki/%C4%B0zmir"),
        ("http://kisi:gizli@a/x", "http://a/x"),
        ("http://a/%C4%B0/../b/./", "http://a/b/"),
        ("http:\\\\a\\b?c\\d", "http://a/b?c%5Cd"),
        ("http://a/\r\nHost: b", "http://a/Host:%20b"),
    ] {
        assert_eq!(coz(a).as_deref(), Ok(b), "{a}");
    }
    let uzun = format!("http://a/{}", "x".repeat(1 << 20));
    for a in [
        "", ":", "a", "http:", "http:/a", "http://", "http:///x", "ftp://a", "javascript:1", "http://a:0", "http://a:65536",
        "http://a:-1", "http://a:1x", "http://[::1]/", "http://a b/", "http://a..b/", "http://örnek.com", "http://a%00b/",
        "http://@/", &uzun,
    ] {
        assert!(coz(a).is_err(), "{a}");
    }
}

/// RFC 3986, 5.4 (katı yorum).
#[test]
fn adres_birlestir() {
    for (r, w) in [
        ("g", "http://a/b/c/g"), ("./g", "http://a/b/c/g"), ("g/", "http://a/b/c/g/"), ("/g", "http://a/g"),
        ("//g", "http://g/"), ("?y", "http://a/b/c/d;p?y"), ("g?y", "http://a/b/c/g?y"), ("#s", "http://a/b/c/d;p?q#s"),
        ("g#s", "http://a/b/c/g#s"), ("g?y#s", "http://a/b/c/g?y#s"), (";x", "http://a/b/c/;x"),
        ("", "http://a/b/c/d;p?q"), (".", "http://a/b/c/"), ("./", "http://a/b/c/"), ("..", "http://a/b/"),
        ("../g", "http://a/b/g"), ("../..", "http://a/"), ("../../g", "http://a/g"), ("../../../g", "http://a/g"),
        ("/./g", "http://a/g"), ("/../g", "http://a/g"), ("g.", "http://a/b/c/g."), ("..g", "http://a/b/c/..g"),
        ("./../g", "http://a/b/g"), ("g/./h", "http://a/b/c/g/h"), ("g/../h", "http://a/b/c/h"),
        ("g?y/../x", "http://a/b/c/g?y/../x"), ("https://x/y", "https://x/y"), ("mailto:a@b", ""), ("javascript:x()", ""),
        ("/wiki/Özel:Ara?a=b", "http://a/wiki/%C3%96zel:Ara?a=b"),
    ] {
        assert_eq!(bir("http://a/b/c/d;p?q", r), w, "{r}");
    }
    assert_eq!(bir("https://a", "//b/c"), "https://b/c");
    assert_eq!(form_kodla("a b&ç=1*~"), "a+b%26%C3%A7%3D1*%7E");
}

fn bas(s: &str) -> Sonuc<Bas> {
    Bas::oku(s.as_bytes()).map(|b| b.expect("yarım").0)
}

#[test]
fn baslik() {
    let s = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nX-A: 1\r\nx-a:  2 \r\n katlı\r\nbozuk\r\n\r\ngövde";
    let (b, n) = Bas::oku(s.as_bytes()).unwrap().unwrap();
    assert_eq!((b.durum, &s[n..]), (200, "gövde"));
    assert_eq!(b.alan("X-a"), "1, 2 katlı");
    assert_eq!(b.alan("yok"), "");
    for i in 0..n {
        assert!(Bas::oku(&s.as_bytes()[..i]).unwrap().is_none(), "{i}");
    }
    assert_eq!(bas("HTTP/1.0 404\n\n").unwrap().durum, 404);
    for s in ["SSH-2.0", "HTTP/2 200\r\n\r\n", "HTTP/1.1\r\n\r\n", "HTTP/1.1 20\r\n\r\n", "HTTP/1.1 +20\r\n\r\n", "HTTP/1.é 200\r\n\r\n"] {
        assert!(bas(s).is_err(), "{s}");
    }
    let mut dev = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
    dev.resize(ileti::EN_BUYUK_BAS, b'a');
    assert!(Bas::oku(&dev).is_err());
    assert!(bas(&format!("HTTP/1.1 200 OK\r\n{}\r\n", "a: b\r\n".repeat(1000))).is_err());
}

/// Gövdeyi `boy` baytlık parçalarla okur.
fn oku(mut g: Govde, ham: &[u8], boy: usize) -> Sonuc<Vec<u8>> {
    let mut o = Vec::new();
    for p in ham.chunks(boy) {
        let mut p = p;
        while !p.is_empty() && !g.bitti() {
            let (n, v) = g.adim(p)?;
            assert!(n > 0);
            o.extend_from_slice(v);
            p = &p[n..];
        }
    }
    g.kapandi().map(|_| o)
}

#[test]
fn govde() {
    let g = |alan: &str| bas(&format!("HTTP/1.1 200 OK\r\n{alan}\r\n\r\n")).unwrap().govde();
    let p = "5;x=y\r\nselam\r\n00a\r\n0123456789\r\n0\r\nSon: 1\r\n\r\nartık";
    for n in 1..p.len() {
        assert_eq!(oku(g("Transfer-Encoding: Chunked\r\nContent-Length: 3").unwrap(), p.as_bytes(), n).unwrap(), b"selam0123456789");
        assert_eq!(oku(g("Content-Length: 5, 5").unwrap(), b"selamx", n).unwrap(), b"selam");
        assert_eq!(oku(g("X: 1").unwrap(), b"selam", n).unwrap(), b"selam");
    }
    assert!(oku(g("Content-Length: 9").unwrap(), b"selam", 9).is_err());
    for s in ["Content-Length: 5\r\nContent-Length: 6", "Content-Length: -1", "Content-Length: +5", "Content-Length: 99999999999999999999", "Content-Length: ,", "Transfer-Encoding: gzip, chunked"] {
        assert!(g(s).is_err(), "{s}");
    }
    let sonsuz = format!("1;{}", "a".repeat(1 << 20));
    let satir = format!("1\r\na{}", "\r".repeat(1 << 20));
    let kuyruk = format!("0\r\n{}", "a:b\r\n".repeat(1 << 18));
    for s in ["\r\n", "g\r\n", "-1\r\n", "ffffffffffffffff\r\n", "3\r\nabcd\r\n", "5\r\nab", "0\r\n", &sonsuz, &satir, &kuyruk] {
        assert!(oku(Govde::parcali(), s.as_bytes(), 1000).is_err(), "{:.20}", s);
    }
    let cok = "1\r\na\r\n".repeat(50_000) + "0\r\n\r\n";
    assert_eq!(oku(Govde::parcali(), cok.as_bytes(), 1460).unwrap().len(), 50_000);
    for k in ["204 X", "304 X", "100 X"] {
        assert!(bas(&format!("HTTP/1.1 {k}\r\nContent-Length: 5\r\n\r\n")).unwrap().govde().unwrap().bitti());
    }
}

#[test]
fn istek_ve_yonlendirme() {
    let a = Adres::coz("http://a:8080/x?y#z").unwrap();
    let s = String::from_utf8(istek(&a, "KatharsisOS/0.6", None)).unwrap();
    assert!(s.starts_with("GET /x?y HTTP/1.1\r\nHost: a:8080\r\nUser-Agent: KatharsisOS/0.6\r\n") && s.ends_with("\r\n\r\n"));
    let s = String::from_utf8(istek(&a, "R", Some((b"q=1", "text/x\r\nKotu: 1")))).unwrap();
    assert!(s.starts_with("POST ") && s.ends_with("Content-Type: text/xKotu: 1\r\nContent-Length: 3\r\n\r\nq=1"));
    let y = |d: u16, yer: &str| yonlendirme(&a, &bas(&format!("HTTP/1.1 {d} X\r\nLocation: {yer}\r\n\r\n")).unwrap());
    let (b, koru) = y(302, "/b").unwrap().unwrap();
    assert_eq!((b.to_string().as_str(), koru), ("http://a:8080/b#z", false));
    assert!(y(307, "https://c/#k").unwrap().unwrap().1);
    assert!(y(200, "/b").unwrap().is_none() && y(301, "").unwrap().is_none());
    assert!(y(301, "file:///x").is_err());
}

const GZ: &[u8] = &[31,139,8,0,0,0,0,0,2,255,243,77,45,202,72,76,74,84,72,57,188,39,175,50,81,81,193,151,68,62,0,74,123,245,131,64,0,0,0];

fn ac(ham: &[u8], boy: usize) -> Sonuc<Vec<u8>> {
    let (mut g, mut o, mut c) = (Gzip::default(), Vec::new(), [0; 7]);
    for p in ham.chunks(boy) {
        let mut p = p;
        loop {
            let (n, y) = g.adim(p, &mut c)?;
            o.extend_from_slice(&c[..y]);
            p = &p[n..];
            if g.bitti() || n == 0 && y == 0 || p.is_empty() && y < c.len() {
                break;
            }
        }
    }
    if g.bitti() { Ok(o) } else { Err("yarım") }
}

#[test]
fn gzip_ac() {
    let metin = "Merhaba dünya! ".repeat(4);
    let mut adli = GZ[..10].to_vec();
    adli[3] = 4 | 8 | 16 | 2;
    adli.extend_from_slice(b"\x02\0xyad\0yorum\0\0\0");
    adli.extend_from_slice(&GZ[10..]);
    for n in 1..adli.len() {
        assert_eq!(ac(GZ, n).unwrap(), metin.as_bytes(), "{n}");
        assert_eq!(ac(&adli, n).unwrap(), metin.as_bytes(), "{n}");
        assert!(ac(&adli[..n], 5).is_err(), "{n}");
    }
    for i in [0, 1, 2, GZ.len() - 1, GZ.len() - 5] {
        let mut k = GZ.to_vec();
        k[i] ^= 1;
        assert!(ac(&k, 9).is_err(), "{i}");
    }
}

fn cevir(k: Kod, s: &[u8], boy: usize) -> String {
    let (mut c, mut o) = (Cevirici::new(k), Vec::new());
    s.chunks(boy).for_each(|p| c.ekle(p, &mut o));
    c.bitir(&mut o);
    String::from_utf8(o).unwrap()
}

#[test]
fn harfler() {
    let latin5 = b"\xDE\xFE\xDD\xFD\xD0\xF0 \x80\0";
    assert_eq!(cevir(Kod::W1254, latin5, 3), "ŞşİıĞğ € ");
    assert_eq!(cevir(Kod::W1252, b"\xDE\xE9\x9E", 1), "Þéž");
    let s = "İğne €𐍈";
    for n in 1..12 {
        assert_eq!(cevir(Kod::Utf8, s.as_bytes(), n), s);
        assert_eq!(cevir(Kod::Utf8, b"a\xFFb\xC4", n), "a\u{FFFD}b\u{FFFD}");
    }
    assert_eq!(cevir(Kod::Utf8, b"\xEF\xBB\xBFa", 9), "a");
    let html = b"<html><META http-equiv=x content='text/html; charset=ISO-8859-9'>";
    assert_eq!(Kod::bul("text/html", html), Kod::W1254);
    assert_eq!(Kod::bul("text/html; Charset=\"windows-1252\"", html), Kod::W1252);
    assert_eq!(Kod::bul("text/html", b"<meta charset = utf-8><meta charset=latin1>"), Kod::Utf8);
    assert_eq!(Kod::bul("", b"charset=latin1"), Kod::Utf8);
    assert!(harf::metin_mi("Text/HTML;x", b"") && harf::metin_mi("", b"a") && !harf::metin_mi("", b"\0") && !harf::metin_mi("image/png", b"a"));
}

/// Rastgele bozulmuş girdi: sonuç önemsiz, panik ve sonsuz döngü olmamalı.
#[test]
fn bozuk_girdi() {
    let mut t = 0x9E37_79B9_7F4A_7C15u64;
    let mut r = move |n: usize| {
        t ^= t << 13;
        t ^= t >> 7;
        t ^= t << 17;
        (t % n as u64) as usize
    };
    let ornek: [&[u8]; 6] = [
        b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nTransfer-Encoding: chunked\r\nLocation: ../a?b#c\r\n\r\n",
        b"5;x\r\nselam\r\nff\r\n0\r\n\r\n",
        GZ,
        b"https://kisi@a.b:80/../x/./\\?y#z",
        "<meta charset=iso-8859-9>\u{feff}ğ".as_bytes(),
        &[0xC4; 40],
    ];
    let a = Adres::coz("http://a/b/c").unwrap();
    for _ in 0..200_000 {
        let mut s = ornek[r(ornek.len())].to_vec();
        for _ in 0..r(6) {
            let i = r(s.len());
            match r(4) {
                0 => s[i] = r(256) as u8,
                1 => s.insert(i, b"\r\n:; /\\#%\0"[r(10)]),
                2 => s.truncate(i + 1),
                _ => s.extend_from_within(i..),
            }
        }
        let boy = 1 + r(20);
        if let Ok(Some((b, _))) = Bas::oku(&s) {
            let _ = (b.govde(), b.gzip(), yonlendirme(&a, &b));
        }
        let _ = oku(Govde::parcali(), &s, boy);
        let _ = ac(&s, boy);
        let m = String::from_utf8_lossy(&s);
        if let Some(u) = a.birlestir(&m) {
            let u = u.to_string();
            assert!(u.bytes().all(|b| b.is_ascii_graphic()), "{u}");
            assert_eq!(Adres::coz(&u).unwrap().to_string(), u);
        }
        for k in [Kod::bul("", &s), Kod::W1252, Kod::W1254] {
            assert!(!cevir(k, &s, boy).contains('\0'));
        }
        let _ = harf::metin_mi(&m, &s);
    }

}
