//! `/Home` dışının diske yansıması: ayrılmış klasör, silinenler listesi, geri alma.
mod ortak;
use blok::MemDisk;
use fat::Fat;
use hstd::io::Error;
use hstd::{fs, kalici};
use ortak::*;
use std::collections::BTreeMap;

const ADAM: &[u8] = b"adam";
const FIB: &[u8] = b"fib";
type Tree = BTreeMap<String, Option<Vec<u8>>>;

/// Yeni açılışta görülecek ağaç, kalici.rs'ten bağımsız hesaplanır.
fn boot(img: Vec<u8>) -> Tree {
    let mut out: Tree = BTreeMap::new();
    for (p, d) in [("/Adam.HC", Some(ADAM)), ("/Demo", None), ("/Demo/Fib.HC", Some(FIB)), ("/Demo/Ders", None), ("/Demo/Ders/D1", Some(b"d1"))] {
        out.insert(p.into(), d.map(<[u8]>::to_vec));
    }
    let mut f = Fat::mount(MemDisk(img)).unwrap();
    let Ok(list) = f.read("/Sistem/.athenaos") else { return out };
    for l in String::from_utf8(list).unwrap().lines().filter(|l| l.starts_with('/')) {
        out.remove(l);
    }
    let mut todo = vec![String::new()];
    while let Some(d) = todo.pop() {
        for e in f.list(&format!("/Sistem{d}")).unwrap() {
            let p = format!("{d}/{}", e.name);
            if p == "/.athenaos" {
                continue;
            }
            if e.is_dir {
                todo.push(p.clone());
                out.insert(p, None);
            } else {
                out.insert(p.clone(), Some(f.read(&format!("/Sistem{p}")).unwrap()));
            }
        }
    }
    out
}
fn now() -> Tree {
    boot(S.with_borrow(|s| s.img.clone()))
}
fn file<'a>(t: &'a Tree, p: &str) -> Option<&'a [u8]> {
    t.get(p).and_then(|d| d.as_deref())
}

/// İşlemi yapar; elektrik her yazmadan sonra kesilseydi çıkacak ağaçların hepsini denetler.
fn cut(op: impl FnOnce(), ok: impl Fn(&Tree) -> bool) {
    kalici::sync(false);
    let mut img = S.with_borrow_mut(|s| {
        s.log.clear();
        s.img.clone()
    });
    op();
    assert_eq!(kalici::sync(false), 0);
    let log = S.with_borrow(|s| s.log.clone());
    assert!(!log.is_empty() && ok(&boot(img.clone())));
    for (i, (at, data)) in log.iter().enumerate() {
        img[*at..at + data.len()].copy_from_slice(data);
        let t = boot(img.clone());
        assert!(ok(&t), "{i}. yazmada kesildi: {:?}", t.keys());
    }
    fsck();
}

#[test]
fn sistem_dosyalari() {
    if !format() {
        return;
    }
    fs::install(&[
        ("/Adam.HC", Some(ADAM)),
        ("/Demo", None),
        ("/Demo/Ders", None),
        ("/Demo/Ders/D1", Some(b"d1")),
        ("/Demo/Fib.HC", Some(FIB)),
        ("/Home", None),
    ]);
    // Disksiz: FileReset yine çalışır.
    fs::write("/Adam.HC", b"x".to_vec()).unwrap();
    assert_eq!(fs::changed(), 1);
    fs::reset("/Adam.HC").unwrap();
    assert_eq!((fs::read("/Adam.HC").unwrap(), fs::changed()), (ADAM.to_vec(), 0));

    // Kullanıcının kendi Sistem klasörü: görünür kalır, bizimki öteki adı alır.
    {
        let mut f = Fat::mount(Dev).unwrap();
        f.mkdir("/Sistem").unwrap();
        f.write("/Sistem/benim", b"b").unwrap();
        f.flush().unwrap();
        let img = S.with_borrow(|s| s.img.clone());
        mount(1 << 20).unwrap();
        assert_eq!(fs::read("/Home/Sistem/benim").unwrap(), b"b");
        fs::write("/yeni", vec![1]).unwrap();
        assert_eq!(kalici::sync(false), 0);
        assert_eq!(on_disk("/AthenaOs-Sistem/yeni").unwrap(), [1]);
        assert_eq!(on_disk("/Sistem/yeni"), None);
        fs::remove_file("/yeni").unwrap();
        fs::remove_file("/Home/Sistem/benim").unwrap();
        fs::remove_dir("/Home/Sistem").unwrap();
        S.with_borrow_mut(|s| s.img = img);
        let mut f = Fat::mount(Dev).unwrap();
        f.remove("/Sistem/benim").unwrap();
        f.remove("/Sistem").unwrap();
        f.flush().unwrap();
    }
    S.with_borrow_mut(|s| s.writes = 0);
    mount(1 << 20).unwrap();

    // Değişmeyen ve aynı içerikle yazılan dosya diske gitmez.
    fs::write("/Adam.HC", ADAM.to_vec()).unwrap();
    assert_eq!((kalici::sync(true), S.with_borrow(|s| s.writes)), (0, 0));
    for p in ["/Home/Sistem", "/Home/sistem", "/.athenaos"] {
        assert_eq!(fs::create_dir(p), Err(Error::Invalid), "{p}");
        assert_eq!(fs::write(p, vec![]), Err(Error::Invalid), "{p}");
    }
    assert_eq!(fs::write("/a:b", vec![]), Err(Error::Invalid));

    // İlk değişiklik klasörü kurar. Harf boyu önemsiz.
    let either = |t: &Tree, p: &str, a: &[u8], b: &[u8]| [Some(a), Some(b)].contains(&file(t, p));
    cut(|| fs::write("/adam.hc", b"benim".to_vec()).unwrap(), |t| either(t, "/Adam.HC", ADAM, b"benim"));
    assert_eq!(on_disk("/Sistem/Adam.HC").unwrap(), b"benim");
    cut(|| fs::write("/Adam.HC", b"iki".to_vec()).unwrap(), |t| either(t, "/Adam.HC", b"benim", b"iki"));
    // Değiştirilmiş dosyayı silerken sistemle gelen hali hiçbir anda geri çıkmaz.
    cut(|| fs::remove_file("/Adam.HC").unwrap(), |t| matches!(file(t, "/Adam.HC"), None | Some(b"iki")));
    assert_eq!((file(&now(), "/Adam.HC"), on_disk("/Sistem/Adam.HC")), (None, None));
    cut(|| fs::write("/Adam.HC", b"yine".to_vec()).unwrap(), |t| matches!(file(t, "/Adam.HC"), None | Some(b"yine")));
    cut(|| fs::reset("/adam.HC").unwrap(), |t| either(t, "/Adam.HC", b"yine", ADAM));
    assert_eq!((on_disk("/Sistem/Adam.HC"), fs::changed()), (None, 0));

    // Taşıma: içerik her an eski ya da yeni yerinde.
    cut(
        || fs::rename("/Demo", "/Gosteri").unwrap(),
        |t| ["/Demo", "/Gosteri"].iter().any(|d| file(t, &format!("{d}/Fib.HC")) == Some(FIB)),
    );
    let t = now();
    assert!(!t.contains_key("/Demo") && file(&t, "/Gosteri/Ders/D1") == Some(b"d1"));
    // Silinmiş klasörün içinden tek dosya geri alınır, üst klasörü de gelir.
    fs::reset("/Demo/Ders/D1").unwrap();
    assert!(!fs::is_file("/Demo/Fib.HC"));
    assert_eq!(kalici::sync(false), 0);
    assert!(now().contains_key("/Demo/Ders/D1") && !now().contains_key("/Demo/Fib.HC"));
    fs::remove_file("/Demo/Ders/D1").unwrap();
    fs::remove_dir("/Demo/Ders").unwrap();
    fs::remove_dir("/Demo").unwrap();
    // Geri taşınınca kopya kalmaz.
    fs::rename("/Gosteri", "/Demo").unwrap();
    assert_eq!((kalici::sync(false), fs::changed()), (0, 0));
    assert_eq!(Fat::mount(Dev).unwrap().list("/Sistem").unwrap().len(), 1);
    // Home ile sistem arasında.
    cut(
        || fs::rename("/Demo/Fib.HC", "/Home/Fib.HC").unwrap(),
        |_| true,
    );
    assert_eq!((on_disk("/Fib.HC").unwrap(), file(&now(), "/Demo/Fib.HC")), (FIB.to_vec(), None));
    // Klasörü geri alırken kullanıcının dosyası durur; türü değişen yola dokunulmaz.
    fs::write("/Demo/benim", vec![7]).unwrap();
    fs::reset("/Demo").unwrap();
    assert_eq!((fs::read("/Demo/Fib.HC").unwrap(), fs::read("/Demo/benim").unwrap()), (FIB.to_vec(), vec![7]));
    assert_eq!(fs::reset("/Demo/benim"), Err(Error::NotFound));
    fs::remove_file("/Adam.HC").unwrap();
    fs::create_dir("/Adam.HC").unwrap();
    assert_eq!(fs::reset("/Adam.HC"), Err(Error::IsDir));
    fs::remove_dir("/Adam.HC").unwrap();
    fs::write("/adam.hc", vec![9]).unwrap(); // aynı ad, başka harf boyu
    kalici::sync(false);
    fs::reset("/Adam.HC").unwrap();
    kalici::sync(false);
    let top: Vec<_> = fs::read_dir("/").unwrap().into_iter().map(|e| e.0).collect();
    assert_eq!(top, ["Adam.HC", "Demo", "Home"]);
    assert_eq!((file(&now(), "/Adam.HC"), on_disk("/Sistem/adam.hc")), (Some(ADAM), None));

    // Bozuk aygıtta silme reddedilir, sonra liste kendini düzeltir.
    S.with_borrow_mut(|s| s.broken = true);
    assert_eq!(fs::remove_file("/Demo/Fib.HC"), Err(Error::Disk));
    assert_eq!(fs::rename("/Demo", "/D2"), Err(Error::Disk));
    assert!(fs::is_file("/Demo/Fib.HC") && !said().is_empty());
    S.with_borrow_mut(|s| s.broken = false);
    assert_eq!(kalici::sync(true), 0);
    assert_eq!(file(&now(), "/Demo/Fib.HC"), Some(FIB));

    // Yeniden açılış: silinen yok, değişen ve yeni duruyor; bağlamak yazmaz.
    fs::remove_file("/Demo/Fib.HC").unwrap();
    fs::write("/Demo/Ders/D1", b"degisti".to_vec()).unwrap();
    fs::create_dir("/Bos").unwrap();
    assert_eq!(kalici::sync(false), 0);
    fs::install(&[]);
    S.with_borrow_mut(|s| s.writes = 0);
    mount(1 << 20).unwrap();
    assert_eq!(S.with_borrow(|s| s.writes), 0);
    assert!(!fs::is_file("/Demo/Fib.HC") && fs::is_dir("/Bos") && !fs::is_dir("/Home/Sistem"));
    assert_eq!(fs::read("/Demo/Ders/D1").unwrap(), b"degisti");
    assert_eq!(fs::changed(), 3); // Fib.HC, D1, benim
    fsck();
}
