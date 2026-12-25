//! Bellekteki diskte sınanır; dışarıdan dosya ya da araç istemez.
use blok::{BlockDev, MemDisk, SECTOR, check};
use redsea::{Error, RedSea, expand, find, format, format_at, is_redsea, valid_name};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;

/// Bozuk birim dev bir ayırmaya yol açarsa sınama düşsün.
struct Limit;
unsafe impl GlobalAlloc for Limit {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() > 100 << 20 {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(l) }
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static LIMIT: Limit = Limit;

/// `left` sektör yazıldıktan sonra her yazma hata verir. Birim dışına yazma sınamayı düşürür.
struct Dies<'a> {
    disk: &'a mut MemDisk,
    left: usize,
}

impl BlockDev for Dies<'_> {
    fn sectors(&self) -> u64 {
        self.disk.sectors()
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> blok::Result<()> {
        self.disk.read(lba, buf)
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> blok::Result<()> {
        check(self.sectors(), lba, buf.len()).expect("birim dışına yazma");
        for (i, s) in buf.chunks(SECTOR).enumerate() {
            if self.left == 0 {
                return Err(blok::Error::Io);
            }
            self.left -= 1;
            self.disk.write(lba + i as u64, s)?;
        }
        Ok(())
    }
    fn flush(&mut self) -> blok::Result<()> {
        Ok(())
    }
}

fn blank(sectors: usize) -> MemDisk {
    let mut d = MemDisk(vec![0xA5; sectors * SECTOR]);
    format(&mut d).unwrap();
    d
}

fn mount(d: &mut MemDisk) -> RedSea<Dies<'_>> {
    RedSea::mount(Dies {
        disk: d,
        left: usize::MAX,
    })
    .unwrap()
}

fn data(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + i / 251) as u8 ^ seed).collect()
}

fn rand(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 8) as usize
}

fn names(f: &mut RedSea<Dies>, path: &str) -> Vec<String> {
    f.list(path).unwrap().into_iter().map(|e| e.name).collect()
}

#[test]
fn gunluk_kullanim() {
    let mut d = blank(4000);
    let mut f = mount(&mut d);
    f.set_clock(1_798_226_712_000); // 25.12.2026 19:25:12
    let free = f.free_bytes().unwrap();
    assert_eq!(free, f.total_bytes() - 512);
    assert!(names(&mut f, "/").is_empty());

    let (small, big) = (b"selam".to_vec(), data(300_001, 1));
    f.mkdir("/Home").unwrap();
    f.mkdir("/Home/Alt").unwrap();
    f.mkdir("/Home/Alt/En Alt").unwrap();
    f.write("/a.txt", &small).unwrap();
    f.write("/Home/Alt/En Alt/Büyük.BIN", &big).unwrap();
    f.write("/bos", b"").unwrap();
    assert_eq!(f.read("/Home/Alt/En Alt/Büyük.BIN").unwrap(), big);
    assert_eq!(f.read("bos").unwrap(), b"");
    let e = f.stat("/a.txt").unwrap();
    assert_eq!((e.size, e.is_dir), (5, false));
    assert!((e.unix_ms - 1_798_226_712_000).abs() <= 1);

    f.write("/a.txt", &big).unwrap();
    assert_eq!(f.read("/a.txt").unwrap(), big);
    f.write("/a.txt", b"").unwrap();
    f.write("/a.txt", &data(512, 9)).unwrap();
    assert_eq!(names(&mut f, "/"), ["Home", "a.txt", "bos"]);

    assert_eq!(f.read("/A.TXT"), Err(Error::NotFound)); // harf boyuna duyarlı
    assert_eq!(f.write("/yok/a", b"1"), Err(Error::NotFound));
    assert_eq!(f.write("/a.txt/b", b"1"), Err(Error::NotDir));
    assert_eq!(f.write("/Home", b"1"), Err(Error::IsDir));
    assert_eq!(f.read("/Home"), Err(Error::IsDir));
    assert_eq!(f.mkdir("/Home"), Err(Error::Exists));
    assert_eq!(f.remove("/Home"), Err(Error::NotEmpty));
    assert_eq!(f.remove("/"), Err(Error::IsDir));
    assert_eq!(f.read("/Home/.."), Err(Error::NotFound));

    // Yeniden bağlayınca aynı.
    let mut f = mount(&mut d);
    assert_eq!(f.read("/Home/Alt/En Alt/Büyük.BIN").unwrap(), big);
    for p in [
        "/Home/Alt/En Alt/Büyük.BIN",
        "/Home/Alt/En Alt",
        "/Home/Alt",
        "/Home",
        "/a.txt",
        "/bos",
    ] {
        f.remove(p).unwrap();
    }
    // Kök büyümediyse her sektör geri gelir.
    assert_eq!(f.free_bytes().unwrap(), free);
}

#[test]
fn adlar() {
    let mut d = blank(200);
    let mut f = mount(&mut d);
    let long = "a".repeat(37);
    f.write(&long, b"1").unwrap();
    assert_eq!(f.read(&long).unwrap(), b"1");
    let too_long = "a".repeat(38);
    for bad in [
        &too_long[..],
        "ığüşöçİĞÜŞÖÇığüşöçİ", // 19 harf, 38 bayt
        "a:b",
        "a*",
        "a?",
        "a\"",
        "a<",
        "a|",
        "a\\b",
        "a\n",
        ".",
        "..",
    ] {
        assert!(!valid_name(bad), "{bad}");
        assert_eq!(f.write(bad, b"1"), Err(Error::BadName), "{bad}");
        assert_eq!(f.mkdir(bad), Err(Error::BadName), "{bad}");
    }
    for good in ["İş ~{1}!.HC.Z", "Kök.DD", ".gizli"] {
        f.write(good, b"x").unwrap();
        assert_eq!(f.read(good).unwrap(), b"x");
    }
}

#[test]
fn utf8_olmayan_ad() {
    let mut d = blank(100);
    mount(&mut d).write("x", b"1").unwrap();
    let at = d.0.windows(4).position(|w| w == b"\x00\x08x\0").unwrap();
    d.0[at + 2] = 0xE7;
    let mut f = mount(&mut d);
    assert_eq!(names(&mut f, "/"), ["ç"]); // Latin-1
    f.write("ç", b"2").unwrap();
    assert_eq!(f.read("ç").unwrap(), b"2");
    assert_eq!(names(&mut f, "/").len(), 1);
}

#[test]
fn dolu_birim() {
    let mut d = blank(64);
    let mut f = mount(&mut d);
    let free = f.free_bytes().unwrap() as usize;
    f.write("a", &data(1000, 1)).unwrap();
    let rest = data(free - 1024, 2);
    f.write("b", &rest).unwrap();
    assert_eq!(f.free_bytes().unwrap(), 0);
    assert_eq!(f.write("c", b"1"), Err(Error::NoSpace));
    assert_eq!(f.mkdir("k"), Err(Error::NoSpace));
    // Değiştirmek de yeni yer ister: eski dosya durur.
    assert_eq!(f.write("a", &data(1000, 3)), Err(Error::NoSpace));
    assert_eq!(f.read("a").unwrap(), data(1000, 1));
    assert_eq!(f.read("b").unwrap(), rest);
    f.write("bos", b"").unwrap();
    f.remove("b").unwrap();
    f.write("c", b"1").unwrap();
}

#[test]
fn rastgele_islemler() {
    let mut d = blank(1500);
    let mut f = mount(&mut d);
    // Yol -> içerik; klasörde `None`.
    let mut model: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
    let mut seed = 0x1234_5678_9ABC_DEF1u64;
    for round in 0..6000 {
        let dirs: Vec<String> = [String::new()]
            .into_iter()
            .chain(model.iter().filter(|e| e.1.is_none()).map(|e| e.0.clone()))
            .collect();
        let path = format!(
            "{}/n{}",
            dirs[rand(&mut seed) % dirs.len()],
            rand(&mut seed) % 30
        );
        let old = model.get(&path).cloned();
        match rand(&mut seed) % 8 {
            0 => match f.mkdir(&path) {
                Ok(()) => assert!(model.insert(path, None).is_none()),
                Err(Error::Exists) => assert!(old.is_some()),
                Err(e) => assert_eq!(e, Error::NoSpace),
            },
            1 | 2 => {
                let kids = model.keys().any(|k| k.starts_with(&format!("{path}/")));
                match f.remove(&path) {
                    Ok(()) => assert!(!kids && model.remove(&path).is_some()),
                    Err(Error::NotEmpty) => assert!(kids),
                    Err(e) => assert_eq!((e, old), (Error::NotFound, None)),
                }
            }
            _ => {
                let new = data(rand(&mut seed) % 4000, round as u8);
                match f.write(&path, &new) {
                    Ok(()) => drop(model.insert(path, Some(new))),
                    Err(Error::IsDir) => assert_eq!(old, Some(None)),
                    Err(e) => assert_eq!(e, Error::NoSpace),
                }
            }
        }
        if round % 500 == 499 {
            f = mount(&mut d);
            compare(&mut f, &model);
        }
    }
}

fn compare(f: &mut RedSea<Dies>, model: &BTreeMap<String, Option<Vec<u8>>>) {
    let mut seen = 0;
    let mut todo = vec![String::new()];
    while let Some(dir) = todo.pop() {
        for e in f.list(&dir).unwrap() {
            let path = format!("{dir}/{}", e.name);
            seen += 1;
            match &model[&path] {
                None => todo.push(path),
                Some(want) => assert_eq!(&f.read(&path).unwrap(), want),
            }
        }
    }
    assert_eq!(seen, model.len());
    f.free_bytes().unwrap(); // tarama temiz
}

#[test]
fn klasor_buyur() {
    let mut d = blank(1000);
    let mut f = mount(&mut d);
    f.mkdir("k").unwrap();
    for i in 0..40 {
        f.write(&format!("k/{i}"), &[i]).unwrap();
        f.write(&format!("{i}"), &[i]).unwrap();
    }
    let mut f = mount(&mut d);
    for i in 0..40 {
        assert_eq!(f.read(&format!("k/{i}")).unwrap(), [i]);
        assert_eq!(f.read(&format!("{i}")).unwrap(), [i]);
    }
    assert_eq!(names(&mut f, "/").len(), 41);
    f.free_bytes().unwrap();
}

/// Her sektör yazmasında kesilir: her dosya ya eski ya yeni hâlindedir.
#[test]
fn yarida_kesilme() {
    let mut start = blank(200);
    {
        let mut f = mount(&mut start);
        f.mkdir("k").unwrap();
        // Kök ve `k` tam dolu: sıradaki ekleme klasörü taşır.
        for i in 0..4 {
            f.write(&format!("k/{i}"), &data(700, i)).unwrap();
        }
        for i in 0..5 {
            f.write(&format!("{i}"), b"eski").unwrap();
        }
    }
    let new = data(1500, 7);
    for (path, old) in [
        ("0", Some(b"eski".to_vec())),
        ("yeni", None),
        ("k/yeni", None),
    ] {
        for left in 0.. {
            let mut d = MemDisk(start.0.clone());
            let mut f = RedSea::mount(Dies { disk: &mut d, left }).unwrap();
            let done = f.write(path, &new).is_ok();
            let mut f = mount(&mut d);
            let now = f.read(path).ok();
            assert!(now == old || now.as_ref() == Some(&new), "{path} {left}");
            for i in 0..4 {
                assert_eq!(f.read(&format!("k/{i}")).unwrap(), data(700, i));
            }
            f.write("sonra", b"1").unwrap(); // birim hâlâ yazılabilir
            if done {
                assert_eq!(now.as_ref(), Some(&new));
                break;
            }
        }
    }
}

#[test]
fn salt_okunur_aygit() {
    let mut d = blank(100);
    mount(&mut d).write("a", b"1").unwrap();
    let before = d.0.clone();
    let mut f = RedSea::mount(Dies {
        disk: &mut d,
        left: 0,
    })
    .unwrap();
    assert_eq!(f.read("a").unwrap(), b"1");
    assert_eq!(names(&mut f, "/"), ["a"]);
    f.free_bytes().unwrap();
    assert_eq!(f.write("b", b"1"), Err(Error::Dev(blok::Error::Io)));
    assert_eq!(f.read("a").unwrap(), b"1");
    assert_eq!(d.0, before);
}

/// Bölüm ve ISO: küme numaraları mutlaktır.
#[test]
fn bolum_ve_iso() {
    let mut part = MemDisk(vec![0; 100 * SECTOR]);
    format_at(&mut part, 88).unwrap();
    mount(&mut part).write("a", b"1").unwrap();
    assert_eq!(mount(&mut part).read("a").unwrap(), b"1");

    let mut iso = MemDisk(vec![0; 88 * SECTOR]);
    iso.0[64 * SECTOR + 1..][..5].copy_from_slice(b"CD001");
    iso.0.extend_from_slice(&part.0);
    let r = find(&mut iso).unwrap().unwrap();
    assert_eq!((r.start, r.len), (88, 100));
    assert!(is_redsea(&iso.0[88 * SECTOR..]));

    let mut mbr = MemDisk(vec![0; 88 * SECTOR]);
    mbr.0.extend_from_slice(&part.0);
    mbr.0[450] = 0x88;
    mbr.0[454..458].copy_from_slice(&88u32.to_le_bytes());
    mbr.0[458..462].copy_from_slice(&100u32.to_le_bytes());
    mbr.0[510..512].copy_from_slice(&[0x55, 0xAA]);
    assert_eq!(find(&mut mbr).unwrap().unwrap().start, 88);
    assert_eq!(find(&mut MemDisk(vec![0; 100 * SECTOR])), Ok(None));
}

#[test]
fn bozuk_birimler() {
    let mut start = blank(64);
    {
        let mut f = mount(&mut start);
        f.mkdir("k").unwrap();
        f.write("k/a", &data(900, 1)).unwrap();
        f.write("b", &data(100, 2)).unwrap();
    }
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..20_000 {
        let mut d = MemDisk(start.0.clone());
        for _ in 0..1 + rand(&mut seed) % 4 {
            // Önyükleme sektörü, harita ve klasörler baştadır; bozulma oralarda yoğunlaşır.
            let sector = rand(&mut seed) % 8;
            let at = sector * SECTOR + rand(&mut seed) % if sector == 0 { 48 } else { 256 };
            d.0[at] = [0, 1, 0xFF, rand(&mut seed) as u8][rand(&mut seed) % 4];
        }
        let Ok(mut f) = RedSea::mount(Dies {
            disk: &mut d,
            left: 1000,
        }) else {
            continue;
        };
        for p in ["/", "k"] {
            for e in f.list(p).unwrap_or_default() {
                let _ = f.read(&format!("{p}/{}", e.name));
            }
        }
        let _ = f.free_bytes();
        let _ = f.write("k/a", &data(2000, 3));
        let _ = f.mkdir("y");
        for i in 0..6 {
            let _ = f.write(&format!("y/{i}"), b"1");
        }
        let _ = f.remove("b");
    }
}

#[test]
fn cakisan_dosyaya_yazilmaz() {
    let mut d = blank(64);
    {
        let mut f = mount(&mut d);
        f.write("a", &data(900, 1)).unwrap();
        f.write("b", &data(100, 2)).unwrap();
    }
    // `b` de `a`'nın kümesini göstersin.
    let entry = |d: &MemDisk, n: u8| d.0.windows(4).position(|w| w == [0, 8, n, 0]).unwrap();
    let (a, b) = (entry(&d, b'a'), entry(&d, b'b'));
    d.0.copy_within(a + 40..a + 48, b + 40);
    let before = d.0.clone();
    let mut f = mount(&mut d);
    assert_eq!(f.read("a").unwrap(), data(900, 1));
    assert_eq!(f.write("c", b"1"), Err(Error::Corrupt));
    assert_eq!(f.remove("b"), Err(Error::Corrupt));
    assert_eq!(d.0, before);
}

/// `ArcCompressBuf`'un sınama için karşılığı: aynı tablo sırası.
fn compress(src: &[u8], min_bits: u32) -> Vec<u8> {
    let min = 1usize << min_bits;
    let mut entry = vec![(0usize, 0u8, false); 4096];
    let (mut cur, mut next, mut free, mut bits) = (0, 0, min, min_bits + 1);
    let mut map: BTreeMap<(usize, u8), usize> = BTreeMap::new();
    let mut children = vec![0; 4096];
    let mut out = vec![0u8; 17];
    let mut pos = 17 * 8;
    let mut put = |out: &mut Vec<u8>, code: usize, width: u32| {
        for k in 0..width as usize {
            if pos / 8 == out.len() {
                out.push(0);
            }
            out[pos / 8] |= ((code >> k & 1) as u8) << (pos % 8);
            pos += 1;
        }
    };
    let mut base = src[0] as usize;
    let mut used = true;
    let mut cur_bits = bits;
    let mut i = 1;
    let mut step = true;
    loop {
        if step && used {
            used = false;
            (cur, cur_bits) = (next, bits);
            if bits < 12 {
                next = free;
                free += 1;
                if free == 1 << bits {
                    bits += 1;
                }
            } else {
                loop {
                    free += 1;
                    if free == 4096 {
                        free = min;
                    }
                    if children[free] == 0 {
                        break;
                    }
                }
                next = free;
                let (p, c, linked) = entry[next];
                if linked {
                    map.remove(&(p, c));
                    children[p] -= 1;
                    entry[next].2 = false;
                }
            }
        }
        // İlk çağrı yalnız tabloyu kurar.
        if cur == 0 {
            used = true;
            continue;
        }
        if i == src.len() {
            break;
        }
        let c = src[i];
        i += 1;
        step = false;
        if let Some(&found) = map.get(&(base, c)) {
            base = found;
            continue;
        }
        put(&mut out, base, cur_bits);
        (used, step) = (true, true);
        entry[cur] = (base, c, true);
        map.insert((base, c), cur);
        children[base] += 1;
        base = c as usize;
    }
    put(&mut out, base, cur_bits);
    let len = out.len() as u64;
    out[..8].copy_from_slice(&len.to_le_bytes());
    out[8..16].copy_from_slice(&(src.len() as u64).to_le_bytes());
    out[16] = if min_bits == 7 { 2 } else { 3 };
    out
}

#[test]
fn z_acma() {
    let mut seed = 42;
    for (len, bits, spread) in [
        (1, 7, 100),
        (2, 8, 200),
        (5000, 7, 3),
        (60_000, 8, 9),
        (200_000, 7, 100),
        (200_000, 8, 256),
    ] {
        let src: Vec<u8> = (0..len).map(|_| (rand(&mut seed) % spread) as u8).collect();
        let z = compress(&src, bits);
        assert_eq!(expand(&z).unwrap(), src, "{len} {bits} {spread}");
    }
    assert_eq!(
        expand(&compress(&[b'a'; 10_000], 7)).unwrap(),
        [b'a'; 10_000]
    );

    let mut raw = vec![0u8; 17];
    (raw[0], raw[8], raw[16]) = (20, 3, 1);
    raw.extend_from_slice(b"abc");
    assert_eq!(expand(&raw).unwrap(), b"abc");

    // Bozuk veri: hata ya da yanlış içerik, panik yok.
    let good = compress(&data(20_000, 5), 8);
    for _ in 0..3000 {
        let mut z = good.clone();
        for _ in 0..1 + rand(&mut seed) % 5 {
            let at = rand(&mut seed) % z.len();
            z[at] = rand(&mut seed) as u8;
        }
        z.truncate(z.len() - rand(&mut seed) % 2 * (rand(&mut seed) % z.len()));
        let _ = expand(&z);
    }
    let mut huge = good.clone();
    huge[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(expand(&huge), Err(Error::Corrupt));
}
