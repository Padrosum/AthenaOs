//! RAM disk. Yollar `/Klasör/Dosya` biçimindedir; göreli yollar köke göre çözülür.
//! Değişiklikler yeniden başlatınca kaybolur.
use crate::io::{Error, Read, Result, Write};
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::UnsafeCell;

#[derive(Clone)]
enum Node {
    Dir,
    File(Vec<u8>),
}

struct Disk(UnsafeCell<BTreeMap<String, Node>>);
// Tek çekirdek ve tek görev var; kesme işleyicileri diske dokunmaz.
unsafe impl Sync for Disk {}
static DISK: Disk = Disk(UnsafeCell::new(BTreeMap::new()));

fn with<R>(f: impl FnOnce(&mut BTreeMap<String, Node>) -> R) -> R {
    // Kapanışların hiçbiri `with`'i yeniden çağırmaz.
    f(unsafe { &mut *DISK.0.get() })
}

/// `.` ve `..` çözülmüş mutlak yol; kök boş dizgidir.
fn norm(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in path.trim_start_matches("::").split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(p),
        }
    }
    parts.iter().flat_map(|p| ["/", p]).collect()
}

fn check_parent(d: &BTreeMap<String, Node>, p: &str) -> Result<()> {
    match p.rfind('/') {
        None => Err(Error::IsDir),
        Some(0) => Ok(()),
        Some(i) => match d.get(&p[..i]) {
            Some(Node::Dir) => Ok(()),
            Some(_) => Err(Error::NotDir),
            None => Err(Error::NotFound),
        },
    }
}

fn put(d: &mut BTreeMap<String, Node>, p: String, data: Vec<u8>) -> Result<()> {
    check_parent(d, &p)?;
    if matches!(d.get(&p), Some(Node::Dir)) {
        return Err(Error::IsDir);
    }
    d.insert(p, Node::File(data));
    Ok(())
}

fn has_children(d: &BTreeMap<String, Node>, p: &str) -> bool {
    let pre = alloc::format!("{p}/");
    d.range(pre.clone()..).next().is_some_and(|(k, _)| k.starts_with(&pre))
}

pub fn is_dir(path: &str) -> bool {
    let p = norm(path);
    p.is_empty() || with(|d| matches!(d.get(&p), Some(Node::Dir)))
}

pub fn is_file(path: &str) -> bool {
    with(|d| matches!(d.get(&norm(path)), Some(Node::File(_))))
}

pub fn canonical(path: &str) -> String {
    norm(path)
}

pub fn read(path: &str) -> Result<Vec<u8>> {
    with(|d| match d.get(&norm(path)) {
        Some(Node::File(b)) => Ok(b.clone()),
        Some(Node::Dir) => Err(Error::IsDir),
        None => Err(Error::NotFound),
    })
}

pub fn read_to_string(path: &str) -> Result<String> {
    Ok(String::from_utf8_lossy(&read(path)?).into_owned())
}

pub fn write(path: &str, data: Vec<u8>) -> Result<()> {
    with(|d| put(d, norm(path), data))
}

pub fn create_dir(path: &str) -> Result<()> {
    let p = norm(path);
    with(|d| {
        check_parent(d, &p)?;
        if d.contains_key(&p) {
            return Err(Error::Exists);
        }
        d.insert(p, Node::Dir);
        Ok(())
    })
}

pub fn remove_file(path: &str) -> Result<()> {
    let p = norm(path);
    with(|d| match d.get(&p) {
        Some(Node::File(_)) => {
            d.remove(&p);
            Ok(())
        }
        Some(Node::Dir) => Err(Error::IsDir),
        None => Err(Error::NotFound),
    })
}

pub fn remove_dir(path: &str) -> Result<()> {
    let p = norm(path);
    with(|d| match d.get(&p) {
        Some(Node::Dir) if has_children(d, &p) => Err(Error::NotEmpty),
        Some(Node::Dir) => {
            d.remove(&p);
            Ok(())
        }
        Some(_) => Err(Error::NotDir),
        None => Err(Error::NotFound),
    })
}

pub fn copy(src: &str, dst: &str) -> Result<u64> {
    let data = read(src)?;
    let n = data.len() as u64;
    write(dst, data)?;
    Ok(n)
}

pub fn rename(src: &str, dst: &str) -> Result<()> {
    let (s, t) = (norm(src), norm(dst));
    if s.is_empty() || t.starts_with(&alloc::format!("{s}/")) {
        return Err(Error::Invalid);
    }
    with(|d| {
        if !d.contains_key(&s) {
            return Err(Error::NotFound);
        }
        if s == t {
            return Ok(());
        }
        check_parent(d, &t)?;
        if matches!(d.get(&t), Some(Node::Dir)) {
            return Err(Error::Exists);
        }
        let pre = alloc::format!("{s}/");
        let keys: Vec<String> =
            d.keys().filter(|k| **k == s || k.starts_with(&pre)).cloned().collect();
        for k in keys {
            let node = d.remove(&k).unwrap();
            d.insert(alloc::format!("{t}{}", &k[s.len()..]), node);
        }
        Ok(())
    })
}

pub fn file_size(path: &str) -> Result<u64> {
    with(|d| match d.get(&norm(path)) {
        Some(Node::File(b)) => Ok(b.len() as u64),
        Some(Node::Dir) => Ok(0),
        None => Err(Error::NotFound),
    })
}

/// Klasörün doğrudan içindekiler: (ad, klasör mü).
pub fn read_dir(path: &str) -> Result<Vec<(String, bool)>> {
    if !is_dir(path) {
        return Err(Error::NotFound);
    }
    let pre = alloc::format!("{}/", norm(path));
    Ok(with(|d| {
        d.range(pre.clone()..)
            .take_while(|(k, _)| k.starts_with(&pre))
            .filter(|(k, _)| !k[pre.len()..].contains('/'))
            .map(|(k, n)| (k[pre.len()..].to_string(), matches!(n, Node::Dir)))
            .collect()
    }))
}

/// Diskteki toplam dosya baytı.
pub fn used() -> usize {
    with(|d| {
        d.values().map(|n| if let Node::File(b) = n { b.len() } else { 0 }).sum()
    })
}

#[derive(Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    create: bool,
    truncate: bool,
    append: bool,
}

impl OpenOptions {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn read(&mut self, v: bool) -> &mut Self {
        self.read = v;
        self
    }
    pub fn write(&mut self, v: bool) -> &mut Self {
        self.write = v;
        self
    }
    pub fn create(&mut self, v: bool) -> &mut Self {
        self.create = v;
        self
    }
    pub fn truncate(&mut self, v: bool) -> &mut Self {
        self.truncate = v;
        self
    }
    pub fn append(&mut self, v: bool) -> &mut Self {
        self.append = v;
        self
    }
    pub fn open(&self, path: &str) -> Result<File> {
        let p = norm(path);
        with(|d| {
            match d.get(&p) {
                Some(Node::Dir) => return Err(Error::IsDir),
                Some(Node::File(_)) if !self.truncate => {}
                None if !self.create => return Err(Error::NotFound),
                _ => put(d, p.clone(), Vec::new())?,
            }
            Ok(File { path: p, pos: 0, read: self.read, write: self.write, append: self.append })
        })
    }
}

pub struct File {
    path: String,
    pos: usize,
    read: bool,
    write: bool,
    append: bool,
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if !self.read {
            return Err(Error::Invalid);
        }
        with(|d| {
            let Some(Node::File(b)) = d.get(&self.path) else {
                return Err(Error::NotFound);
            };
            let from = self.pos.min(b.len());
            let n = buf.len().min(b.len() - from);
            buf[..n].copy_from_slice(&b[from..from + n]);
            self.pos = from + n;
            Ok(n)
        })
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        if !self.write {
            return Err(Error::Invalid);
        }
        with(|d| {
            let Some(Node::File(b)) = d.get_mut(&self.path) else {
                return Err(Error::NotFound);
            };
            if self.append {
                self.pos = b.len();
            }
            let end = self.pos + buf.len();
            if b.len() < end {
                b.resize(end, 0);
            }
            b[self.pos..end].copy_from_slice(buf);
            self.pos = end;
            Ok(buf.len())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Disk tek ve paylaşımlı olduğu için tek sınamada toplandı.
    #[test]
    fn disk() {
        assert_eq!(write("/yok/a", Vec::new()), Err(Error::NotFound));
        create_dir("/A").unwrap();
        write("A/x.txt", b"abc".to_vec()).unwrap();
        create_dir("/A/B").unwrap();
        write("/A/B/y", b"1".to_vec()).unwrap();
        write("/A!", Vec::new()).unwrap();
        assert_eq!(read_dir("/A").unwrap(), [("B".to_string(), true), ("x.txt".to_string(), false)]);
        assert_eq!(read_dir("/").unwrap().len(), 2);
        assert_eq!(remove_dir("/A"), Err(Error::NotEmpty));
        assert_eq!(rename("/A", "/A/B/C"), Err(Error::Invalid));
        rename("/A", "/Z").unwrap();
        assert_eq!(read("/Z/B/../x.txt").unwrap(), b"abc");
        assert!(!is_dir("/A") && is_file("/A!"));
        let mut f = OpenOptions::new().write(true).create(true).append(true).open("/Z/x.txt").unwrap();
        f.write(b"de").unwrap();
        assert_eq!(read_to_string("/Z/x.txt").unwrap(), "abcde");
        assert!(OpenOptions::new().read(true).open("/hic").is_err());
        assert_eq!(copy("/Z/x.txt", "/k").unwrap(), 5);
        remove_file("/k").unwrap();
        assert_eq!(file_size("/k"), Err(Error::NotFound));
    }
}
