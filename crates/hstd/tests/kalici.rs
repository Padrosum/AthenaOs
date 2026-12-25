//! `/Home`'un diske yansıması, mkfs.fat ile üretilen bellekteki bir birimde.
mod ortak;
use fat::Fat;
use hstd::io::{Error, Write};
use hstd::{fs, kalici};
use ortak::*;

// RAM disk tek ve paylaşımlı olduğu için tek sınamada toplandı.
#[test]
fn kalici_home() {
    if !format() {
        return;
    }
    fs::create_dir("/Home").unwrap();

    // Disk yokken: eski davranış, harf boyu ayrı, hiçbir şey yazılmaz.
    fs::write("/Home/x", vec![1]).unwrap();
    fs::write("/Home/X", vec![2]).unwrap();
    assert_eq!(
        (kalici::sync(true), fs::read("/Home/x").unwrap()),
        (0, vec![1])
    );
    fs::remove_file("/Home/x").unwrap();
    fs::remove_file("/Home/X").unwrap();

    {
        let mut f = Fat::mount(Dev).unwrap();
        f.mkdir("/Eski").unwrap();
        f.write("/Eski/ğ.HC", b"eski").unwrap();
        f.flush().unwrap();
    }
    assert_eq!(mount(100), Err(fat::Error::TooBig));
    assert!(!kalici::mounted() && !fs::is_dir("/Home/Eski"));
    // Bağlamak diske hiç dokunmaz.
    S.with_borrow_mut(|s| s.writes = 0);
    mount(1 << 20).unwrap();
    assert_eq!(S.with_borrow(|s| s.writes), 0);
    assert_eq!(fs::read("/Home/Eski/ğ.HC").unwrap(), b"eski");

    // Yazma komut sonunda, klasör hemen iner.
    fs::create_dir("/Home/Yeni").unwrap();
    fs::write("/Home/Yeni/a.txt", b"bir".to_vec()).unwrap();
    assert_eq!(on_disk("/Yeni/a.txt"), None);
    assert_eq!(kalici::sync(false), 0);
    assert_eq!(on_disk("/Yeni/a.txt").unwrap(), b"bir");

    // Harf boyu: aynı dosya. FAT'e uymayan ad baştan reddedilir.
    fs::write("/Home/yeni/A.TXT", b"iki".to_vec()).unwrap();
    assert_eq!(fs::read_dir("/Home/YENI").unwrap().len(), 1);
    assert_eq!(fs::write("/Home/a:b", vec![]), Err(Error::Invalid));

    // Bayt bayt ekleme diski yormaz; tick bir saniyede bir yazar.
    kalici::sync(false);
    S.with_borrow_mut(|s| s.writes = 0);
    let mut o = fs::OpenOptions::new();
    let mut f = o
        .write(true)
        .create(true)
        .append(true)
        .open("/Home/gunluk")
        .unwrap();
    for i in 0..10_000u64 {
        f.write(b"x").unwrap();
        kalici::tick(1 + i / 5); // 2 saniye
    }
    let n = S.with_borrow(|s| s.writes);
    assert!(n > 0 && n < 40, "{n}");
    assert!(on_disk("/gunluk").unwrap().len() >= 5000);
    kalici::sync(false);
    assert_eq!(on_disk("/gunluk").unwrap().len(), 10_000);

    // Taşıma ve silme hemen iner, bekleyen yazma onlardan önce gider.
    fs::write("/Home/kopya", b"k".to_vec()).unwrap();
    fs::rename("/Home/Yeni", "/Home/Eski/Tasindi").unwrap();
    assert_eq!(on_disk("/kopya").unwrap(), b"k");
    assert_eq!(on_disk("/Eski/Tasindi/a.txt").unwrap(), b"iki");
    assert_eq!(on_disk("/Yeni/a.txt"), None);
    fs::remove_file("/Home/kopya").unwrap();
    assert_eq!(on_disk("/kopya"), None);
    fs::rename("/Home/Eski/ğ.HC", "/g.HC").unwrap(); // dışarı
    assert_eq!(on_disk("/Eski/ğ.HC"), None);
    fs::rename("/g.HC", "/Home/g.HC").unwrap(); // içeri
    assert_eq!(on_disk("/g.HC").unwrap(), b"eski");
    assert_eq!(fs::remove_dir("/Home"), Err(Error::NotEmpty));
    assert_eq!(fs::rename("/Home", "/Ev"), Err(Error::Invalid));
    assert_eq!(kalici::sync(false), 0);
    fsck();

    // Dolu disk: eski dosya diskte kalır, hata bir kez görünür, yer açılınca kendiliğinden iner.
    let free = kalici::info().unwrap().free.unwrap() as usize;
    fs::write("/Home/dolgu", vec![7; free - 4096]).unwrap();
    assert_eq!(kalici::sync(false), 0);
    fs::write("/Home/g.HC", vec![8; 20_000]).unwrap();
    // Aynı komutta silme, kaydedilemeyen yeni kopyanın önüne geçemez.
    assert_eq!(
        fs::remove_file("/Home/Eski/Tasindi/a.txt"),
        Err(Error::Disk)
    );
    assert_eq!(said(), ["Diske yazılamadı: /Home/g.HC: disk dolu"]);
    assert_eq!((kalici::sync(false), said().len()), (1, 0));
    assert_eq!(on_disk("/g.HC").unwrap(), b"eski");
    assert_eq!((kalici::sync(true), said().len()), (1, 1)); // `Sync;` hatayı yineler
    fs::remove_file("/Home/dolgu").unwrap();
    assert_eq!(kalici::sync(false), 0);
    assert_eq!(on_disk("/g.HC").unwrap().len(), 20_000);
    fsck();

    // Bozulan aygıt: RAM'deki kopya durur, silme reddedilir, aygıt dönünce yazılır.
    S.with_borrow_mut(|s| s.broken = true);
    fs::write("/Home/b1", vec![1]).unwrap();
    fs::write("/Home/b2", vec![2]).unwrap();
    assert_eq!(kalici::sync(false), 2);
    assert!(said().len() >= 2);
    assert_eq!(fs::remove_file("/Home/g.HC"), Err(Error::Disk));
    assert!(fs::is_file("/Home/g.HC") && fs::is_file("/Home/b1"));
    S.with_borrow_mut(|s| s.broken = false);
    assert_eq!(kalici::sync(true), 0);
    assert_eq!(on_disk("/b2").unwrap(), [2]);
    fsck();
}
