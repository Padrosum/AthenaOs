//! RAM disk. Yollar `/Klasör/Dosya` biçimindedir; göreli yollar pencerenin
//! klasörüne göre çözülür (`cd`), boş yol köktür.
//! Açılışta sistemle gelen dosyalarla dolar ([`install`]); disk bağlıysa değişiklikler kalıcıdır
//! ([`kalici`]).
use crate::io::{Error, Read, Result, Write};
use crate::kalici;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::UnsafeCell;

#[derive(Clone)]
enum Node {
    Dir,
    File(Vec<u8>),
}

struct Disk(UnsafeCell<BTreeMap<String, Node>>);
// Tek çekirdek var, görevler iş birlikli; buradaki hiçbir işlev sırayı bırakmaz ve kesme
// işleyicileri diske dokunmaz.
unsafe impl Sync for Disk {}
static DISK: Disk = Disk(UnsafeCell::new(BTreeMap::new()));

/// Sistemle gelen girdiler; `None` klasör.
pub type Builtin = Option<&'static [u8]>;
struct Table(UnsafeCell<BTreeMap<&'static str, Builtin>>);
// Yalnız açılışta, `install` ile dolar.
unsafe impl Sync for Table {}
static BUILTIN: Table = Table(UnsafeCell::new(BTreeMap::new()));

fn builtins() -> &'static BTreeMap<&'static str, Builtin> {
    unsafe { &*BUILTIN.0.get() }
}
pub(crate) fn builtin(p: &str) -> Option<Builtin> {
    builtins().get(p).copied()
}

/// Sistemle gelen dosyaları RAM diske koyar. Açılışta, disk bağlanmadan bir kez çağrılır.
pub fn install(items: &[(&'static str, Builtin)]) {
    unsafe { &mut *BUILTIN.0.get() }.extend(items.iter().copied());
    with(|d| d.extend(items.iter().map(|(p, b)| (p.to_string(), node(*b)))));
}

fn node(b: Builtin) -> Node {
    b.map_or(Node::Dir, |b| Node::File(b.to_vec()))
}

/// `there` "var" demediği, sistemle gelen yollar.
pub(crate) fn missing(there: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let gone = builtins().keys().filter(|p| !there(p));
    gone.map(|p| p.to_string()).collect()
}

/// `kalici` için: çözülmüş yol var mı?
pub(crate) fn exists(p: &str) -> bool {
    with(|d| d.contains_key(p))
}

/// `/Home` dışında, sistemle gelenden farklı (değişen, yeni, silinen) dosya sayısı.
pub fn changed() -> usize {
    let old = |p: &str| matches!(builtin(p), Some(Some(_)));
    let gone = missing(exists).iter().filter(|p| old(p)).count();
    let new = |(p, n): &(&String, &Node)| match n {
        Node::File(b) => !kalici::home(p) && builtin(p) != Some(Some(b)),
        Node::Dir => false,
    };
    gone + with(|d| d.iter().filter(new).count())
}

/// Dosyayı ya da klasörü sistemle gelen haline döndürür. Klasördeki kullanıcı dosyalarına dokunmaz.
pub fn reset(path: &str) -> Result<()> {
    let p = resolve(path);
    let same = |b: &str| *b == p || kalici::mounted() && fat::same_name(b, &p);
    let p = builtins().keys().copied().find(|b| same(b)).unwrap_or(&p);
    // Üst klasörler de silinmiş olabilir. Sıralı tablo üst klasörü önce verir.
    let part = |b: &str| kalici::below(b, p) || kalici::below(p, b);
    let list: Vec<_> = builtins().iter().filter(|(b, _)| part(b)).collect();
    if !list.iter().any(|(b, _)| kalici::below(b, p)) {
        return Err(Error::NotFound);
    }
    let mut size = 0;
    for (b, data) in &list {
        size += data.map_or(0, <[u8]>::len);
        // Yerine aynı adla başka türden bir şey konmuşsa kullanıcınındır; silinmesi ona kalır.
        let r = resolve(b);
        match (with(|d| d.get(&r).map(|n| matches!(n, Node::Dir))), data) {
            (Some(true), Some(_)) => return Err(Error::IsDir),
            (Some(false), None) => return Err(Error::NotDir),
            (Some(true), None) if r != **b => return Err(Error::Exists),
            _ => {}
        }
    }
    room(size)?;
    for (b, data) in list {
        let r = resolve(b);
        if r != **b && exists(&r) {
            drop_node(r)?; // yalnız harf boyu farklı dosya
        }
        if data.is_some() || !exists(b) {
            with(|d| d.insert(b.to_string(), node(*data)));
            touch(b);
        }
    }
    Ok(())
}

fn with<R>(f: impl FnOnce(&mut BTreeMap<String, Node>) -> R) -> R {
    // Kapanışların hiçbiri `with`'i (ve onu kullanan `resolve`'u) yeniden çağırmaz.
    f(unsafe { &mut *DISK.0.get() })
}

/// `.` ve `..` çözülmüş mutlak yol; kök boş dizgidir.
fn norm(path: &str) -> String {
    let base = match path.is_empty() || path.starts_with('/') || path.starts_with("::") {
        true => String::new(),
        false => (crate::hal::get().cwd)(),
    };
    let mut parts: Vec<&str> = Vec::new();
    for p in base.split('/').chain(path.trim_start_matches("::").split('/')) {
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

/// `norm`, ayrıca diske bağlı alanda harf boyuna bakmadan var olan ada döner: FAT'te
/// `/Home/A` ile `/Home/a` aynı dosyadır.
fn resolve(path: &str) -> String {
    let p = norm(path);
    if kalici::covers(&p) { with(|d| near(d, p)) } else { p }
}

fn near(d: &BTreeMap<String, Node>, p: String) -> String {
    if d.contains_key(&p) {
        return p;
    }
    let mut out = String::new();
    for name in p.split('/').skip(1) {
        let pre = alloc::format!("{out}/");
        let exact = alloc::format!("{pre}{name}");
        let near = |k: &&String| {
            let n = &k[pre.len()..];
            !n.contains('/') && fat::same_name(n, name)
        };
        out = if d.contains_key(&exact) {
            exact
        } else {
            let kids = d.range(pre.clone()..).map(|(k, _)| k);
            kids.take_while(|k| k.starts_with(&pre))
                .find(near)
                .cloned()
                .unwrap_or(exact)
        };
    }
    out
}

/// En uzun yol, bayt. Klasörleri özyinelemeyle gezen kod görev yığınını taşırmasın.
const PATH_MAX: usize = 1024;

fn room(n: usize) -> Result<()> {
    if (crate::hal::get().mem)().fits_file(n) { Ok(()) } else { Err(Error::NoMem) }
}

/// Yeni girdi için: yol çok uzun mu, üst klasör var mı, ad diske uyar mı?
fn check_new(d: &BTreeMap<String, Node>, p: &str) -> Result<()> {
    if p.len() > PATH_MAX {
        return Err(Error::Invalid);
    }
    room(0)?;
    check_parent(d, p)?;
    let name = p.rsplit('/').next().unwrap_or("");
    let bad = || !fat::valid_name(name) || kalici::reserved(p);
    if kalici::covers(p) && !d.contains_key(p) && bad() {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn touch(p: &str) {
    if let Some(s) = kalici::store(p) {
        s.touch(p);
    }
}

/// `kalici` için: çözülmüş yoldaki dosyanın içeriği, kopyalamadan.
pub(crate) fn peek<R>(p: &str, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
    with(|d| match d.get(p) {
        Some(Node::File(b)) => Some(f(b)),
        _ => None,
    })
}

/// `kalici` için: `p` ve altındakiler, üst klasör önce. (yol, klasör mü)
pub(crate) fn tree(p: &str) -> Vec<(String, bool)> {
    let pre = alloc::format!("{p}/");
    with(|d| {
        d.iter()
            .filter(|(k, _)| **k == p || k.starts_with(&pre))
            .map(|(k, n)| (k.clone(), matches!(n, Node::Dir)))
            .collect()
    })
}

/// `kalici` için: sistemle gelenlerden `gone`dakileri siler, diskten okunanları (`None` klasör, üst
/// klasör önce) ekler. Eklenenlerin yollarını RAM'deki harf boyuyla döndürür.
pub(crate) fn load(
    gone: &BTreeSet<String>,
    items: Vec<(String, Option<Vec<u8>>)>,
) -> Vec<(String, bool)> {
    with(|d| {
        // Tersten: klasör içindekilerden sonra gelir. Yeni sürümün içine dosya koyduğu klasör kalır.
        for p in gone.iter().rev() {
            if builtin(p).is_some() && p != kalici::ROOT && !has_children(d, p) {
                d.remove(p);
            }
        }
        d.insert(kalici::ROOT.into(), Node::Dir);
        let add = |(p, data): (String, Option<Vec<u8>>)| {
            let p = near(d, p);
            let is_dir = data.is_none();
            if !is_dir && has_children(d, &p) {
                // Yeni sürümde klasör olan yolda kullanıcının dosyası var.
                let pre = alloc::format!("{p}/");
                d.retain(|k, _| !k.starts_with(&pre));
            }
            d.insert(p.clone(), data.map_or(Node::Dir, Node::File));
            (p, is_dir)
        };
        items.into_iter().map(add).collect()
    })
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
    check_new(d, &p)?;
    if matches!(d.get(&p), Some(Node::Dir)) {
        return Err(Error::IsDir);
    }
    d.insert(p, Node::File(data));
    Ok(())
}

fn has_children(d: &BTreeMap<String, Node>, p: &str) -> bool {
    let pre = alloc::format!("{p}/");
    d.range(pre.clone()..)
        .next()
        .is_some_and(|(k, _)| k.starts_with(&pre))
}

pub fn is_dir(path: &str) -> bool {
    let p = resolve(path);
    p.is_empty() || with(|d| matches!(d.get(&p), Some(Node::Dir)))
}

pub fn is_file(path: &str) -> bool {
    let p = resolve(path);
    with(|d| matches!(d.get(&p), Some(Node::File(_))))
}

pub fn canonical(path: &str) -> String {
    resolve(path)
}

/// Wi-Fi parolaları. Programlar ve editör bu adı hiçbir klasörde okuyamaz, yazamaz; yalnız
/// çekirdek [`read_gizli`] ve [`write_gizli`] ile açar. Ad taşınınca da değişmediği için klasörü
/// taşımak korumayı aşmaz. Silmek serbesttir.
const GIZLI: &str = "WifiAglar.txt";

pub fn gizli(p: &str) -> bool {
    let ad = p.rsplit('/').next().unwrap_or(p);
    ad.eq_ignore_ascii_case(GIZLI) || fat::same_name(ad, GIZLI)
}

fn acik(p: &str) -> Result<()> {
    if gizli(p) { Err(Error::Gizli) } else { Ok(()) }
}

pub fn read(path: &str) -> Result<Vec<u8>> {
    acik(&resolve(path))?;
    read_gizli(path)
}

pub fn read_gizli(path: &str) -> Result<Vec<u8>> {
    let p = resolve(path);
    with(|d| match d.get(&p) {
        Some(Node::File(b)) if !(crate::hal::get().mem)().fits(b.len()) => Err(Error::NoMem),
        Some(Node::File(b)) => Ok(b.clone()),
        Some(Node::Dir) => Err(Error::IsDir),
        None => Err(Error::NotFound),
    })
}

pub fn read_to_string(path: &str) -> Result<String> {
    String::from_utf8(read(path)?).or_else(|e| {
        room(e.as_bytes().len().saturating_mul(4))?;
        Ok(String::from_utf8_lossy(e.as_bytes()).into_owned())
    })
}

pub fn write(path: &str, data: Vec<u8>) -> Result<()> {
    acik(&resolve(path))?;
    write_gizli(path, data)
}

pub fn write_gizli(path: &str, data: Vec<u8>) -> Result<()> {
    let p = resolve(path);
    with(|d| put(d, p.clone(), data))?;
    touch(&p);
    Ok(())
}

pub fn create_dir(path: &str) -> Result<()> {
    let p = resolve(path);
    with(|d| {
        check_new(d, &p)?;
        if d.contains_key(&p) {
            Err(Error::Exists)
        } else {
            Ok(())
        }
    })?;
    kalici::store(&p).map_or(Ok(()), |s| s.mkdir(&p))?;
    with(|d| d.insert(p, Node::Dir));
    Ok(())
}

pub fn remove_file(path: &str) -> Result<()> {
    let p = resolve(path);
    with(|d| match d.get(&p) {
        Some(Node::File(_)) => Ok(()),
        Some(Node::Dir) => Err(Error::IsDir),
        None => Err(Error::NotFound),
    })?;
    drop_node(p)
}

/// Denetlenmiş girdiyi önce diskten, sonra RAM'den siler.
fn drop_node(p: String) -> Result<()> {
    kalici::store(&p).map_or(Ok(()), |s| s.remove(&p))?;
    with(|d| d.remove(&p));
    Ok(())
}

/// Diske bağlı kök silinemez, taşınamaz.
fn fixed(p: &str) -> bool {
    kalici::mounted() && p == kalici::ROOT
}

pub fn remove_dir(path: &str) -> Result<()> {
    let p = resolve(path);
    with(|d| match d.get(&p) {
        Some(Node::Dir) if has_children(d, &p) => Err(Error::NotEmpty),
        Some(Node::Dir) if fixed(&p) => Err(Error::Invalid),
        Some(Node::Dir) => Ok(()),
        Some(_) => Err(Error::NotDir),
        None => Err(Error::NotFound),
    })?;
    drop_node(p)
}

pub fn copy(src: &str, dst: &str) -> Result<u64> {
    let data = read(src)?;
    let n = data.len() as u64;
    write(dst, data)?;
    Ok(n)
}

pub fn rename(src: &str, dst: &str) -> Result<()> {
    let (s, t) = (resolve(src), resolve(dst));
    acik(&s)?;
    acik(&t)?;
    if s.is_empty() || fixed(&s) || t.starts_with(&alloc::format!("{s}/")) {
        return Err(Error::Invalid);
    }
    with(|d| {
        if !d.contains_key(&s) {
            return Err(Error::NotFound);
        }
        if s == t {
            return Ok(());
        }
        check_new(d, &t)?;
        if matches!(d.get(&t), Some(Node::Dir)) {
            return Err(Error::Exists);
        }
        let pre = alloc::format!("{s}/");
        let inside = d.keys().filter(|k| k.starts_with(&pre)).map(|k| k.len());
        match inside.max() {
            Some(n) if n - s.len() + t.len() > PATH_MAX => Err(Error::Invalid),
            _ => Ok(()),
        }
    })?;
    if s == t {
        return Ok(());
    }
    kalici::store(&s)
        .or(kalici::store(&t))
        .map_or(Ok(()), |k| k.rename(&s, &t))?;
    with(|d| {
        let pre = alloc::format!("{s}/");
        let keys: Vec<String> = d
            .keys()
            .filter(|k| **k == s || k.starts_with(&pre))
            .cloned()
            .collect();
        for k in keys {
            let node = d.remove(&k).unwrap();
            d.insert(alloc::format!("{t}{}", &k[s.len()..]), node);
        }
        Ok(())
    })
}

pub fn file_size(path: &str) -> Result<u64> {
    let p = resolve(path);
    with(|d| match d.get(&p) {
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
    let pre = alloc::format!("{}/", resolve(path));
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
        d.values()
            .map(|n| if let Node::File(b) = n { b.len() } else { 0 })
            .sum()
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
        let p = resolve(path);
        acik(&p)?;
        let fresh = with(|d| {
            match d.get(&p) {
                Some(Node::Dir) => return Err(Error::IsDir),
                Some(Node::File(_)) if !self.truncate => return Ok(false),
                None if !self.create => return Err(Error::NotFound),
                _ => put(d, p.clone(), Vec::new())?,
            }
            Ok(true)
        })?;
        if fresh {
            touch(&p);
        }
        Ok(File {
            path: p,
            pos: 0,
            read: self.read,
            write: self.write,
            append: self.append,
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
                if end > b.capacity() {
                    room(end.max(b.len() * 2))?;
                }
                b.resize(end, 0);
            }
            b[self.pos..end].copy_from_slice(buf);
            self.pos = end;
            Ok(buf.len())
        })?;
        touch(&self.path);
        Ok(buf.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Disk tek ve paylaşımlı olduğu için tek sınamada toplandı.
    #[test]
    fn disk() {
        assert_eq!(write("/yok/a", Vec::new()), Err(Error::NotFound));
        // Parola dosyası: hangi yoldan olursa olsun kapalı, klasörüyle taşınsa da.
        create_dir("/G").unwrap();
        write_gizli("/G/WifiAglar.txt", b"ev\tparola".to_vec()).unwrap();
        write("/G/n", Vec::new()).unwrap();
        for y in ["/G/WifiAglar.txt", "/G/./WifiAglar.txt", "/G/x/../WifiAglar.txt", "::/G/WifiAglar.txt"] {
            assert_eq!(read(y), Err(Error::Gizli));
            assert_eq!(read_to_string(y), Err(Error::Gizli));
            assert_eq!(write(y, Vec::new()), Err(Error::Gizli));
            assert_eq!(copy(y, "/G/k"), Err(Error::Gizli));
            assert_eq!(rename(y, "/G/k"), Err(Error::Gizli));
            assert!(OpenOptions::new().read(true).open(y).is_err());
        }
        assert_eq!(rename("/G/n", "/G/wifiaglar.TXT"), Err(Error::Gizli));
        rename("/G", "/H").unwrap();
        assert_eq!(read("/H/WifiAglar.txt"), Err(Error::Gizli));
        assert_eq!(read_gizli("/H/WifiAglar.txt").unwrap(), b"ev\tparola");
        remove_file("/H/WifiAglar.txt").unwrap();
        remove_file("/H/n").unwrap();
        remove_dir("/H").unwrap();
        create_dir("/A").unwrap();
        write("A/x.txt", b"abc".to_vec()).unwrap();
        create_dir("/A/B").unwrap();
        write("/A/B/y", b"1".to_vec()).unwrap();
        write("/A!", Vec::new()).unwrap();
        assert_eq!(
            read_dir("/A").unwrap(),
            [("B".to_string(), true), ("x.txt".to_string(), false)]
        );
        assert_eq!(read_dir("/").unwrap().len(), 2);
        assert_eq!(remove_dir("/A"), Err(Error::NotEmpty));
        assert_eq!(rename("/A", "/A/B/C"), Err(Error::Invalid));
        rename("/A", "/Z").unwrap();
        assert_eq!(read("/Z/B/../x.txt").unwrap(), b"abc");
        assert!(!is_dir("/A") && is_file("/A!"));
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .append(true)
            .open("/Z/x.txt")
            .unwrap();
        f.write(b"de").unwrap();
        assert_eq!(read_to_string("/Z/x.txt").unwrap(), "abcde");
        assert!(OpenOptions::new().read(true).open("/hic").is_err());
        assert_eq!(copy("/Z/x.txt", "/k").unwrap(), 5);
        remove_file("/k").unwrap();
        assert_eq!(file_size("/k"), Err(Error::NotFound));
    }
}
