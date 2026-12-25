//! mkfs.fat ile üretilen birimlerde sınanır, sonuç fsck.fat ve mtools ile denetlenir.
use blok::{BlockDev, MemDisk, SECTOR, check};
use fat::{Error, Fat, valid_name};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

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

type Sector = [u8; SECTOR];

#[derive(Clone)]
enum Op {
    Write(u64, Sector),
    Flush,
}

/// Ana görüntünün üstüne yazılanları ayrı tutar ve sırasıyla kaydeder.
struct Rec<'a> {
    base: &'a [u8],
    over: BTreeMap<u64, Sector>,
    log: Vec<Op>,
    /// Bu kadar sektör yazıldıktan sonra her istek hata verir.
    die: usize,
}

impl<'a> Rec<'a> {
    fn new(base: &'a [u8]) -> Self {
        Rec {
            base,
            over: BTreeMap::new(),
            log: Vec::new(),
            die: usize::MAX,
        }
    }
    fn image(&self) -> Vec<u8> {
        let mut v = self.base.to_vec();
        for (lba, s) in &self.over {
            v[*lba as usize * SECTOR..][..SECTOR].copy_from_slice(s);
        }
        v
    }
}

impl BlockDev for &mut Rec<'_> {
    fn sectors(&self) -> u64 {
        (self.base.len() / SECTOR) as u64
    }
    fn read(&mut self, lba: u64, buf: &mut [u8]) -> blok::Result<()> {
        check(self.sectors(), lba, buf.len())?;
        for (i, b) in buf.chunks_exact_mut(SECTOR).enumerate() {
            let at = lba + i as u64;
            let base = &self.base[at as usize * SECTOR..][..SECTOR];
            b.copy_from_slice(self.over.get(&at).map_or(base, |s| s));
        }
        Ok(())
    }
    fn write(&mut self, lba: u64, buf: &[u8]) -> blok::Result<()> {
        check(self.sectors(), lba, buf.len()).expect("birim dışına yazma");
        for (i, b) in buf.chunks_exact(SECTOR).enumerate() {
            if self.log.len() >= self.die {
                return Err(blok::Error::Io);
            }
            let s: Sector = b.try_into().unwrap();
            self.over.insert(lba + i as u64, s);
            self.log.push(Op::Write(lba + i as u64, s));
        }
        Ok(())
    }
    fn flush(&mut self) -> blok::Result<()> {
        if self.log.len() >= self.die {
            return Err(blok::Error::Io);
        }
        self.log.push(Op::Flush);
        Ok(())
    }
}

fn tmp(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn run(cmd: &str, args: &[&str]) -> Option<(bool, String)> {
    let mut c = Command::new(cmd);
    c.args(args)
        .env("LC_ALL", "C.UTF-8")
        .env("MTOOLS_SKIP_CHECK", "1");
    match c.output() {
        Ok(o) => {
            let text = [o.stdout, o.stderr].concat();
            Some((
                o.status.success(),
                String::from_utf8_lossy(&text).into_owned(),
            ))
        }
        Err(_) => {
            eprintln!("ATLANDI: {cmd} yok");
            None
        }
    }
}

/// 512 baytlık kümelerle boş bir birim; mkfs.fat yoksa `None`.
fn image(name: &str, mb: usize, extra: &[&str]) -> Option<Vec<u8>> {
    let p = tmp(name);
    std::fs::write(&p, vec![0; mb << 20]).unwrap();
    let path = p.to_str().unwrap();
    let args = [&["-F", "32", "-s", "1", "-n", "RUSTTEMPLE"], extra, &[path]].concat();
    let (ok, out) = run("mkfs.fat", &args)?;
    assert!(ok, "{out}");
    let v = std::fs::read(&p).unwrap();
    std::fs::remove_file(p).unwrap();
    Some(v)
}

/// fsck.fat'in söyledikleri; temizse boş.
fn fsck(name: &str, img: &[u8]) -> String {
    let p = tmp(name);
    std::fs::write(&p, img).unwrap();
    let r = run("fsck.fat", &["-n", p.to_str().unwrap()]);
    std::fs::remove_file(p).unwrap();
    match r {
        Some((false, out)) => out,
        _ => String::new(),
    }
}

fn data(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + i / 251) as u8 ^ seed).collect()
}

fn names<D: BlockDev>(f: &mut Fat<D>, path: &str) -> Vec<String> {
    f.list(path).unwrap().into_iter().map(|e| e.name).collect()
}

#[test]
fn gunluk_kullanim() {
    let Some(img) = image("gunluk", 40, &[]) else {
        return;
    };
    let mut dev = Rec::new(&img);
    let mut f = Fat::mount(&mut dev).unwrap();
    assert_eq!(f.label(), "RUSTTEMPLE");
    f.set_clock(1_798_226_712_000); // 25.12.2026 19:25:12
    let free = f.free_bytes().unwrap();
    assert!(names(&mut f, "/").is_empty());

    let (small, big) = (b"selam".to_vec(), data(300_001, 1));
    let long = "uzun ad ".repeat(31) + "son.txt"; // 255 harf
    assert_eq!(long.len(), 255);
    f.mkdir("/Şiir Defteri").unwrap();
    f.write("/a.txt", &small).unwrap();
    f.write("/BUYUK.BIN", &big).unwrap();
    f.write("/Şiir Defteri/ığüşöçİĞÜŞÖÇ 😀.HC", &small).unwrap();
    f.write(&format!("Şiir Defteri/{long}"), &big).unwrap();
    f.write("/bos", b"").unwrap();
    assert_eq!(f.read("/BUYUK.BIN").unwrap(), big);
    assert_eq!(
        f.read("/şiir defteri/IĞÜŞÖÇİĞÜŞÖÇ 😀.hc"),
        Err(Error::NotFound)
    ); // I, ı değildir
    assert_eq!(f.read("/şiir defteri/ıĞÜŞÖÇİğüşöç 😀.hc").unwrap(), small);

    // Üstüne yazma: büyürken, küçülürken, boşalırken. Ad ilk yazıldığı gibi kalır.
    f.write("/A.TXT", &big).unwrap();
    f.write("/buyuk.bin", &small).unwrap();
    f.write("/a.txt", b"").unwrap();
    f.write("/a.txt", &data(512, 9)).unwrap();
    assert_eq!(
        names(&mut f, "/"),
        ["Şiir Defteri", "a.txt", "BUYUK.BIN", "bos"]
    );

    // Hatalar
    assert_eq!(f.read("/yok"), Err(Error::NotFound));
    assert_eq!(f.write("/yok/a", b"1"), Err(Error::NotFound));
    assert_eq!(f.write("/a.txt/b", b"1"), Err(Error::NotDir));
    assert_eq!(f.write("/Şiir Defteri", b"1"), Err(Error::IsDir));
    assert_eq!(f.read("/Şiir Defteri"), Err(Error::IsDir));
    assert_eq!(f.mkdir("/şiir defteri"), Err(Error::Exists));
    assert_eq!(f.remove("/Şiir Defteri"), Err(Error::NotEmpty));
    assert_eq!(f.write("/a:b", b"1"), Err(Error::BadName));
    assert_eq!(f.write("/son.", b"1"), Err(Error::BadName));
    assert_eq!(f.remove("/"), Err(Error::IsDir));
    assert!(!valid_name("") && !valid_name("a/b") && !valid_name(&"ş".repeat(256)));

    f.flush().unwrap();
    let img2 = dev.image();
    assert_eq!(fsck("gunluk", &img2), "");
    // mtools aynı şeyleri görmeli.
    let p = tmp("gunluk-m");
    std::fs::write(&p, &img2).unwrap();
    let path = p.to_str().unwrap();
    if let Some((ok, out)) = run("mdir", &["-i", path, "-/", "::/"]) {
        assert!(
            ok && out.contains(&long) && out.contains("Şiir Defteri"),
            "{out}"
        );
        assert!(out.contains("2026-12-25  19:25"), "{out}");
        let to = tmp("gunluk-c");
        for (name, want) in [
            (format!("::/Şiir Defteri/{long}"), &big),
            ("::/BUYUK.BIN".into(), &small),
        ] {
            let (ok, out) = run(
                "mcopy",
                &["-n", "-o", "-i", path, &name, to.to_str().unwrap()],
            )
            .unwrap();
            assert!(ok, "{out}");
            assert_eq!(&std::fs::read(&to).unwrap(), want);
        }
        // mtools'un yazdığını biz okuruz.
        std::fs::write(&to, &big).unwrap();
        for name in ["::/Şiir Defteri/Türkçe ğ dosyası.txt", "::/kucuk.txt"] {
            let (ok, out) = run("mcopy", &["-o", "-i", path, to.to_str().unwrap(), name]).unwrap();
            assert!(ok, "{out}");
        }
        let mut f = Fat::mount(MemDisk(std::fs::read(&p).unwrap())).unwrap();
        assert_eq!(f.read("/Şiir Defteri/Türkçe ğ dosyası.txt").unwrap(), big);
        assert!(names(&mut f, "/").contains(&"kucuk.txt".to_string()));
        std::fs::remove_file(to).unwrap();
    }
    std::fs::remove_file(p).unwrap();

    // Her şey silinince yer geri gelir.
    let mut dev = Rec::new(&img2);
    let mut f = Fat::mount(&mut dev).unwrap();
    for e in f.list("/Şiir Defteri").unwrap() {
        f.remove(&format!("/Şiir Defteri/{}", e.name)).unwrap();
    }
    for e in f.list("/").unwrap() {
        f.remove(&e.name).unwrap();
    }
    f.flush().unwrap();
    assert_eq!(f.free_bytes().unwrap(), free);
    assert_eq!(fsck("gunluk", &dev.image()), "");
}

/// Kümeyi aşan klasörler, çakışan kısa adlar, silinen yerlerin yeniden kullanımı.
#[test]
fn buyuyen_klasor() {
    for (tag, extra) in [
        ("kls1", &["-f", "2"][..]),
        ("kls2", &["-f", "1", "-s", "2"]),
    ] {
        let Some(img) = image(tag, 80, extra) else {
            return;
        };
        let mut dev = Rec::new(&img);
        let mut f = Fat::mount(&mut dev).unwrap();
        f.mkdir("/k").unwrap();
        let name = |i: usize| match i % 4 {
            0 => format!("K{i}.TXT"),
            1 => format!("uzunca bir dosya adı {i}.txt"),
            2 => format!("{}{i}", "ğ".repeat(200)), // 16 girdiden çok, sektör aşar
            _ => format!(".gizli{i}"),
        };
        for i in 0..200 {
            f.write(&format!("/k/{}", name(i)), format!("{i}").as_bytes())
                .unwrap();
        }
        for i in (0..200).step_by(3) {
            f.remove(&format!("/k/{}", name(i))).unwrap();
        }
        for i in 200..260 {
            f.write(&format!("/k/{}", name(i)), format!("{i}").as_bytes())
                .unwrap();
        }
        f.flush().unwrap();
        assert_eq!(names(&mut f, "/k").len(), 200 - 67 + 60);
        let img2 = dev.image();
        assert_eq!(fsck(tag, &img2), "", "{tag}");
        let mut f = Fat::mount(MemDisk(img2)).unwrap();
        for i in 0..260 {
            let r = f.read(&format!("/k/{}", name(i)));
            if i < 200 && i % 3 == 0 {
                assert_eq!(r, Err(Error::NotFound));
            } else {
                assert_eq!(r.unwrap(), format!("{i}").as_bytes());
            }
        }
    }
}

#[test]
fn dolu_disk() {
    let Some(img) = image("dolu", 34, &[]) else {
        return;
    };
    let mut dev = Rec::new(&img);
    let mut f = Fat::mount(&mut dev).unwrap();
    let old = data(5000, 3);
    f.write("/eski.txt", &old).unwrap();
    f.mkdir("/K").unwrap();
    let free = f.free_bytes().unwrap() as usize;
    // Uzun adın girdisi köke sığıyor; tam dolduran dosya yazılabilmeli.
    f.write("/DOLGU", &data(free, 4)).unwrap();
    assert_eq!(f.free_bytes().unwrap(), 0);
    assert_eq!(f.write("/eski.txt", &data(5000, 5)), Err(Error::NoSpace));
    assert_eq!(f.write("/yeni.txt", b"1"), Err(Error::NoSpace));
    assert_eq!(f.mkdir("/Y"), Err(Error::NoSpace));
    // Boş dosya yer istemez, ta ki klasörün büyümesi gerekene kadar.
    let full = (0..100).find_map(|i| f.write(&format!("/K/B{i}"), b"").err());
    assert_eq!(full, Some(Error::NoSpace));
    assert_eq!(f.read("/eski.txt").unwrap(), old);
    f.remove("/DOLGU").unwrap();
    f.write("/eski.txt", b"yeni").unwrap();
    f.flush().unwrap();
    assert_eq!(f.read("/eski.txt").unwrap(), b"yeni");
    assert_eq!(fsck("dolu", &dev.image()), "");
}

#[test]
fn taninmayan_bicimler() {
    let Some(good) = image("bicim", 40, &[]) else {
        return;
    };
    let mount = |v: &[u8]| Fat::mount(MemDisk(v.to_vec())).err();
    assert_eq!(mount(&good), None);
    for (mb, bits) in [(2, "12"), (20, "16")] {
        let p = tmp(&format!("bicim{bits}"));
        std::fs::write(&p, vec![0; mb << 20]).unwrap();
        run(
            "mkfs.fat",
            &["-F", bits, "-n", "RUSTTEMPLE", p.to_str().unwrap()],
        )
        .unwrap();
        assert_eq!(mount(&std::fs::read(&p).unwrap()), Some(Error::NotFat32));
        std::fs::remove_file(p).unwrap();
    }
    assert_eq!(mount(&vec![0; 1 << 20]), Some(Error::NotFat32));
    assert_eq!(mount(&good[..20 << 20]), Some(Error::NotFat32)); // kesik görüntü
    assert_eq!(mount(&[]), Some(Error::Dev(blok::Error::Range)));
    // Yalnız önyükleme sektöründeki etikete güvenilmez.
    let p = tmp("etiket");
    std::fs::write(&p, vec![0; 40 << 20]).unwrap();
    run("mkfs.fat", &["-F", "32", p.to_str().unwrap()]).unwrap();
    let mut v = std::fs::read(&p).unwrap();
    std::fs::remove_file(p).unwrap();
    v[71..82].copy_from_slice(b"RUSTTEMPLE ");
    assert_eq!(Fat::mount(MemDisk(v)).unwrap().label(), "");
}

/// Kökte birkaç dosyası olan birim ve üst verinin başladığı yerler.
fn sample(name: &str) -> Option<Vec<u8>> {
    let img = image(name, 34, &[])?;
    let mut dev = Rec::new(&img);
    let mut f = Fat::mount(&mut dev).unwrap();
    f.mkdir("/Klasör").unwrap();
    f.mkdir("/Klasör/iç").unwrap();
    f.write("/a.txt", &data(3000, 1)).unwrap();
    f.write("/Klasör/b.txt", &data(2000, 2)).unwrap();
    f.write("/Klasör/iç/c.txt", &data(700, 3)).unwrap();
    f.flush().unwrap();
    Some(dev.image())
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn u32_at(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}

#[test]
fn bozuk_goruntuler() {
    let Some(img) = sample("bozuk") else { return };
    let fat = u16::from_le_bytes([img[14], img[15]]) as usize * SECTOR;
    let data_at = fat + 2 * u32_at(&img, 36) * SECTOR;
    let set = |cluster: usize, v: u32| {
        let mut b = img.clone();
        for copy in [fat, fat + u32_at(&img, 36) * SECTOR] {
            b[copy + cluster * 4..][..4].copy_from_slice(&v.to_le_bytes());
        }
        Fat::mount(MemDisk(b)).and_then(|mut f| f.check())
    };
    assert_eq!(set(2, 2), Err(Error::Corrupt)); // kök kendine dönüyor
    // Kümeler sırayla verilir: 3 Klasör, 4 iç, 5-10 a.txt.
    assert_eq!(set(7, 5), Err(Error::Corrupt)); // döngü
    assert_eq!(set(7, 0), Err(Error::Corrupt)); // boş kümeye giden zincir
    assert_eq!(set(7, 0x0FFF_FFFF), Err(Error::Corrupt)); // boydan kısa
    assert_eq!(set(7, 0x0FFF_FFF7), Err(Error::Corrupt)); // bozuk küme
    assert_eq!(set(10, 11), Err(Error::Corrupt)); // iki dosyanın ortak kümesi
    assert_eq!(set(3, 0x0ABC_DEF0), Err(Error::Corrupt)); // birimin dışı

    // Rastgele bozulmalar: hata serbest; çökme, takılma, dışarı yazma yasak.
    let mut r = Rng(0x5EED);
    let (mut ok, mut err) = (0, 0);
    for _ in 0..6000 {
        let mut dev = Rec::new(&img);
        for _ in 0..1 + r.next(4) {
            let at = match r.next(4) {
                0 => r.next(90),
                1 => fat + r.next(80),
                2 => data_at + r.next(3 * SECTOR),
                _ => SECTOR + r.next(SECTOR),
            };
            let lba = (at / SECTOR) as u64;
            let s = dev
                .over
                .entry(lba)
                .or_insert(img[at / SECTOR * SECTOR..][..SECTOR].try_into().unwrap());
            s[at % SECTOR] = match r.next(3) {
                0 => 0xFF,
                1 => r.next(16) as u8,
                _ => r.next(256) as u8,
            };
        }
        let res = Fat::mount(&mut dev).and_then(|mut f| {
            let mut todo = vec![String::new()];
            while let Some(d) = todo.pop() {
                for e in f.list(&d)? {
                    let p = format!("{d}/{}", e.name);
                    if e.is_dir {
                        todo.push(p)
                    } else {
                        drop(f.read(&p)?)
                    }
                }
            }
            f.write("/yeni dosya.txt", &data(1500, 8))?;
            let _ = f.write("/a.txt", &data(4000, 9));
            let _ = f.remove("/Klasör/b.txt");
            let _ = f.mkdir("/Klasör/yeni");
            f.flush()
        });
        // Yazılabilen birim yazdıktan sonra da tutarlıdır.
        match res {
            Ok(()) => {
                ok += 1;
                let mut f = Fat::mount(&mut dev).unwrap();
                f.check().unwrap();
                assert_eq!(f.read("/yeni dosya.txt").unwrap(), data(1500, 8));
            }
            Err(_) => err += 1,
        }
    }
    assert!(ok > 300 && err > 300, "sınama tek yanlı: {ok} {err}");
}

/// Ağacın tamamı: yol -> içerik (klasörde `None`).
fn tree<D: BlockDev>(f: &mut Fat<D>) -> BTreeMap<String, Option<Vec<u8>>> {
    let (mut out, mut todo) = (BTreeMap::new(), vec![String::new()]);
    while let Some(d) = todo.pop() {
        for e in f.list(&d).unwrap() {
            let p = format!("{d}/{}", e.name);
            out.insert(
                p.clone(),
                if e.is_dir {
                    None
                } else {
                    Some(f.read(&p).unwrap())
                },
            );
            if e.is_dir {
                todo.push(p);
            }
        }
    }
    out
}

type Step = Box<dyn Fn(&mut Fat<&mut Rec>) -> fat::Result<()>>;

fn steps() -> Vec<Step> {
    let mut v: Vec<Step> = vec![
        Box::new(|f| f.write("/a.txt", &data(5000, 7))),
        Box::new(|f| f.write("/a.txt", b"kisa")),
        Box::new(|f| f.mkdir("/Yeni Klasör")),
        Box::new(|f| f.write("/Yeni Klasör/dosya.txt", &data(1200, 8))),
        Box::new(|f| f.remove("/Klasör/b.txt")),
        Box::new(|f| f.write("/Klasör/b2.txt", &data(2500, 9))),
        Box::new(|f| f.write("/a.txt", b"")),
        Box::new(|f| f.remove("/Klasör/iç/c.txt")),
        Box::new(|f| f.remove("/Klasör/iç")),
    ];
    // 9. adımdan sonrası: klasörü küme sınırından taşıran ve sektör aşan adlar, sonra silinmeleri.
    for i in 0..5 {
        let p = format!("/Klasör/{}{i}", "ş".repeat(190 + i * 12));
        let q = p.clone();
        v.push(Box::new(move |f| f.write(&p, &data(600, 10))));
        if i % 2 == 0 {
            v.push(Box::new(move |f| f.remove(&q)));
        }
    }
    v
}

/// Elektrik kesintisi: kaydedilen yazmaların her öneki, ayrıca son boşaltmadan sonrakilerin
/// rastgele altkümeleri (disk önbelleği sıra değiştirebilir) eski ya da yeni ağacı vermeli.
#[test]
fn elektrik_kesintisi() {
    let Some(img) = sample("kesinti") else { return };
    let mut dev = Rec::new(&img);
    let mut f = Fat::mount(&mut dev).unwrap();
    let mut states = vec![tree(&mut f)];
    let mut ends = vec![0];
    for (i, s) in steps().iter().enumerate() {
        let mut f = Fat::mount(&mut dev).unwrap();
        s(&mut f).unwrap_or_else(|e| panic!("adım {i}: {e:?}"));
        if i % 2 == 0 {
            f.flush().unwrap();
        }
        states.push(tree(&mut f));
        ends.push(dev.log.len());
    }
    let log = std::mem::take(&mut dev.log);

    let verify = |over: &BTreeMap<u64, Sector>, cut: usize, deep: bool| {
        // Kesinti kaçıncı işlemin içinde?
        let step = ends.iter().rposition(|e| *e <= cut).unwrap();
        let mut dev = Rec::new(&img);
        dev.over = over.clone();
        let mut f = Fat::mount(&mut dev).unwrap();
        f.check()
            .unwrap_or_else(|e| panic!("{cut}. yazmada, adım {step}: {e:?}"));
        let got = tree(&mut f);
        let next = states.get(step + 1).unwrap_or(&states[step]);
        assert!(
            got == states[step] || got == *next,
            "{cut}. yazma, adım {step}: ne eski ne yeni"
        );
        // Kalan birim kullanılabilir olmalı.
        f.write("/sonra.txt", &data(900, 1)).unwrap();
        f.check().unwrap();
        if deep {
            // fsck yalnız zararsız artıkları bildirebilir: sahipsiz küme, geride kalan FAT kopyası;
            // sektör aşan adlarda parçalar (fsck.fat bitiş işaretinin ardına da bakar).
            let long_names = step >= 9;
            dev.over = over.clone();
            let out = fsck("kesinti", &dev.image());
            for l in out.lines() {
                let fine = [
                    "fsck.fat",
                    "Reclaimed",
                    "FATs differ",
                    "Using first FAT",
                    "summary uninitialized",
                    "Leaving",
                ];
                let name = ["Orphaned long file name", "Long filename fragment", "Auto-"];
                let info = l.contains("files,") || l.trim().is_empty() || l.starts_with("  ");
                let ok = info
                    || fine.iter().any(|w| l.contains(w))
                    || long_names && name.iter().any(|w| l.contains(w));
                assert!(ok, "{cut}. yazma, adım {step}:\n{out}");
            }
        }
    };

    let mut r = Rng(77);
    let mut durable = BTreeMap::new();
    let mut fresh: Vec<(u64, Sector)> = Vec::new();
    verify(&durable, 0, true);
    for (i, op) in log.iter().enumerate() {
        match op {
            Op::Flush => durable.extend(fresh.drain(..)),
            Op::Write(lba, s) => fresh.push((*lba, *s)),
        }
        let mut all = durable.clone();
        all.extend(fresh.iter().copied());
        verify(&all, i + 1, true);
        for _ in 0..if fresh.len() > 1 { 4 } else { 0 } {
            let mut some = durable.clone();
            some.extend(fresh.iter().filter(|_| r.next(2) == 0).copied());
            verify(&some, i + 1, false);
        }
    }
    println!("{} yazma ve boşaltma denendi", log.len());
}

/// Yarıda hata veren aygıt: hata döner, birim eski ya da yeni halinde kalır.
#[test]
fn aygit_hatasi() {
    let Some(img) = sample("aygit") else { return };
    for die in 0..40 {
        let mut dev = Rec::new(&img);
        dev.die = die;
        let mut f = Fat::mount(&mut dev).unwrap();
        let r = f.write("/a.txt", &data(5000, 7)).and_then(|_| f.flush());
        let last = r.is_ok();
        assert!(last || r == Err(Error::Dev(blok::Error::Io)));
        dev.die = usize::MAX;
        let mut f = Fat::mount(&mut dev).unwrap();
        let got = f.read("/a.txt").unwrap();
        assert!(got == data(5000, 7) || !last && got == data(3000, 1));
        if last {
            assert!(die > 10);
            return;
        }
    }
    panic!("hiç bitmedi");
}
