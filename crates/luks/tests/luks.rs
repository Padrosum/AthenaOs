//! Karşı taraf gerçek `cryptsetup`tır; kurulu değilse sınama atlanır.
use blok::{BlockDev, MemDisk, SECTOR};
use std::io::Write;
use std::process::{Command, Stdio};

fn cryptsetup(args: &[&str], pass: &str) -> bool {
    let c = Command::new("cryptsetup").args(args).stdin(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut c) = c else { return false };
    c.stdin.take().unwrap().write_all(pass.as_bytes()).unwrap();
    c.wait().unwrap().success()
}

fn image(name: &str, pass: &str, kdf: &[&str]) -> Option<Vec<u8>> {
    let p = std::env::temp_dir().join(format!("katharsis-luks-{}-{name}", std::process::id()));
    std::fs::write(&p, []).unwrap();
    std::fs::File::options().write(true).open(&p).unwrap().set_len(20 << 20).unwrap();
    let path = p.to_str().unwrap();
    let fixed = "luksFormat --batch-mode --type luks2 --label ATHENAOS --cipher aes-xts-plain64 --key-size 512 \
                 --hash sha256 --sector-size 512 --key-file -";
    let args: Vec<_> = fixed.split_whitespace().chain(kdf.iter().copied()).chain([path]).collect();
    let made = cryptsetup(&args, pass);
    let data = std::fs::read(&p).unwrap();
    std::fs::remove_file(&p).unwrap();
    if !made {
        eprintln!("ATLANDI: cryptsetup yok");
    }
    made.then_some(data)
}

const ARGON: &[&str] =
    &["--pbkdf", "argon2id", "--pbkdf-memory", "8192", "--pbkdf-parallel", "1", "--pbkdf-force-iterations", "4"];

#[test]
fn opens_reads_and_writes() {
    let pass = "parola ığüşöç İ";
    for (name, kdf) in [("a", ARGON), ("p", &["--pbkdf", "pbkdf2", "--pbkdf-force-iterations", "2000"][..])] {
        let Some(img) = image(name, pass, kdf) else { return };
        let mut dev = MemDisk(img.clone());
        let head = luks::probe(&mut dev).expect("başlık");
        assert_eq!(head.label, "ATHENAOS");
        let (dev, e) = head.unlock(dev, b"parola").err().expect("yanlış parola açtı");
        assert_eq!(e, luks::Error::WrongPassword);
        let mut c = head.unlock(dev, pass.as_bytes()).ok().expect("doğru parola");
        assert_eq!(c.sectors(), (4 << 20) / SECTOR as u64);
        let data: Vec<u8> = (0..SECTOR * 5).map(|i| (i * 7 + i / 512) as u8).collect();
        c.write(3, &data).unwrap();
        let mut back = vec![0; SECTOR * 3];
        c.read(4, &mut back).unwrap();
        assert_eq!(back, data[SECTOR..SECTOR * 4]);
        assert!(c.read(c.sectors(), &mut back).is_err());
    }
}

#[test]
fn damaged_headers() {
    let Some(img) = image("b", "x", ARGON) else { return };
    let mut first = img.clone();
    first[5000] ^= 1;
    let mut dev = MemDisk(first);
    let head = luks::probe(&mut dev).expect("yedek başlık");
    assert!(head.unlock(dev, b"x").is_ok());
    let mut both = img;
    both[5000] ^= 1;
    both[16384 + 5000] ^= 1;
    assert!(luks::probe(&mut MemDisk(both)).is_none());
    assert!(luks::probe(&mut MemDisk(vec![0; 1 << 20])).is_none());
    assert!(luks::probe(&mut MemDisk(vec![])).is_none());
}
