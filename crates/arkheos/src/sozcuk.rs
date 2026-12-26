//! Kaynağı sözcüklere ayırır. Satır sonu anlamlıdır; parantez içinde ve işleçten sonra sayılmaz.
use crate::deger::Hata;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum K {
    Eger,
    Yoksa,
    Iken,
    Her,
    Icinde,
    Islev,
    Yap,
    Son,
    Ve,
    Veya,
    Degil,
    Dogru,
    Yanlis,
    Bos,
    Dondur,
    Dur,
    Gec,
    Dene,
    Kurtar,
    Kullan,
}

const SOZCUK: [(&str, K); 20] = [
    ("eğer", K::Eger),
    ("yoksa", K::Yoksa),
    ("iken", K::Iken),
    ("her", K::Her),
    ("içinde", K::Icinde),
    ("işlev", K::Islev),
    ("yap", K::Yap),
    ("son", K::Son),
    ("ve", K::Ve),
    ("veya", K::Veya),
    ("değil", K::Degil),
    ("doğru", K::Dogru),
    ("yanlış", K::Yanlis),
    ("boş", K::Bos),
    ("döndür", K::Dondur),
    ("dur", K::Dur),
    ("geç", K::Gec),
    ("dene", K::Dene),
    ("kurtar", K::Kurtar),
    ("kullan", K::Kullan),
];

/// Dilin sözcükleri; editör renklendirmede kullanır.
pub const ANAHTAR: [&str; 20] = {
    let mut a = [""; 20];
    let mut i = 0;
    while i < 20 {
        a[i] = SOZCUK[i].0;
        i += 1;
    }
    a
};

/// Türkçe harfleri ASCII karşılığına indirir.
pub fn sade(s: &str) -> String {
    let c = |c| match c {
        'ç' | 'Ç' => 'c',
        'ğ' | 'Ğ' => 'g',
        'ı' | 'İ' | 'I' => 'i',
        'ö' | 'Ö' => 'o',
        'ş' | 'Ş' => 's',
        'ü' | 'Ü' => 'u',
        c => c.to_ascii_lowercase(),
    };
    s.chars().map(c).collect()
}

/// Türkçe harfsiz ya da başka dilden yazılmış anahtar sözcüğün doğrusu.
pub fn dogrusu(ad: &str) -> Option<&'static str> {
    let s = sade(ad);
    if let Some((k, _)) = SOZCUK.iter().find(|(k, _)| *k != ad && sade(k) == s) {
        return Some(k);
    }
    Some(match ad {
        "if" => "eğer",
        "else" => "yoksa",
        "elif" | "elsif" => "yoksa eğer",
        "end" | "fi" | "done" | "bitti" => "son",
        "while" => "iken",
        "for" | "foreach" => "her",
        "def" | "function" | "fonksiyon" => "işlev",
        "do" => "yap",
        "return" => "döndür",
        "break" => "dur",
        "continue" | "next" => "geç",
        "and" => "ve",
        "or" => "veya",
        "not" => "değil",
        "true" => "doğru",
        "false" => "yanlış",
        "nil" | "null" => "boş",
        "echo" | "print" | "puts" => "yaz",
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub enum MB {
    Yazi(String),
    /// `#{...}` içinin kaynaktaki aralığı.
    Ifade(usize, usize),
}

#[derive(Clone, Debug)]
pub enum T {
    Ad,
    Kelime(K),
    Tam(i64),
    Ondalik(f64),
    Metin(Vec<MB>),
    /// `$ komut` satırı ve `$(komut)`.
    Kabuk(Vec<MB>),
    KabukIfade(Vec<MB>),
    Im(&'static str),
    Satir,
    Bitti,
}

#[derive(Clone, Debug)]
pub struct Sozcuk {
    pub t: T,
    pub b: usize,
    pub s: usize,
    /// Önünde boşluk var.
    pub bosluk: bool,
}

/// Uzun olan önce.
const IMLER: [&str; 33] = [
    "&&", "||", "**", "//", "==", "!=", "<=", ">=", "..", "+=", "-=", "*=", "/=", "+", "-", "*", "/", "%", "<", ">", "=", "(", ")",
    "[", "]", "{", "}", ",", ":", ".", "|", ";", "!",
];

fn hata<T>(yer: usize, m: impl Into<String>) -> Result<T, Hata> {
    Err(Hata::yerde(yer as u32, m))
}

fn ad_basi(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}
fn ad_ici(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

struct Tarayici<'a> {
    s: &'a str,
    i: usize,
    taban: usize,
    out: Vec<Sozcuk>,
}

/// `kaynak[bas..son]` aralığını ayırır; yerler `taban` eklenmiş olarak döner.
pub fn ayir(kaynak: &str, bas: usize, son: usize, taban: usize) -> Result<Vec<Sozcuk>, Hata> {
    let mut t = Tarayici { s: &kaynak[..son], i: bas, taban, out: Vec::new() };
    t.hepsi()?;
    Ok(t.out)
}

impl Tarayici<'_> {
    fn bak(&self) -> Option<char> {
        self.s[self.i..].chars().next()
    }
    fn hata<T>(&self, yer: usize, m: impl Into<String>) -> Result<T, Hata> {
        hata(self.taban + yer, m)
    }

    fn hepsi(&mut self) -> Result<(), Hata> {
        // Açık parantezler (false) ve onların içindeki bloklar (true: satır sonu yine anlamlı).
        let mut acik: Vec<bool> = Vec::new();
        loop {
            let once = self.i;
            while matches!(self.bak(), Some(' ' | '\t' | '\r' | '\u{feff}')) {
                self.i += self.bak().map_or(0, char::len_utf8);
            }
            if self.bak() == Some('#') {
                self.i += self.s[self.i..].find('\n').unwrap_or(self.s.len() - self.i);
            }
            let (bosluk, b) = (self.i != once || b_basi(self.s, once), self.i);
            let onceki = self.out.last().map(|s| s.t.clone());
            let Some(c) = self.bak() else {
                self.ekle(T::Satir, b, bosluk);
                self.ekle(T::Bitti, b, bosluk);
                return Ok(());
            };
            if c == '\n' {
                self.i += 1;
                let surer = match &onceki {
                    None | Some(T::Satir) => true,
                    Some(T::Im(m)) => !matches!(*m, ")" | "]" | "}" | ";"),
                    Some(T::Kelime(K::Ve | K::Veya | K::Degil)) => true,
                    _ => false,
                };
                if !surer && acik.last() != Some(&false) && !self.sonraki_surer() {
                    self.ekle(T::Satir, b, bosluk);
                }
                continue;
            }
            let t = if ad_basi(c) {
                self.i += self.s[b..].find(|c| !ad_ici(c)).unwrap_or(self.s.len() - b);
                let nokta = matches!(onceki, Some(T::Im(".")));
                match SOZCUK.iter().find(|(k, _)| *k == &self.s[b..self.i]) {
                    Some((_, k)) if !nokta => {
                        if !acik.is_empty() {
                            let yeni = match k {
                                K::Eger => !matches!(onceki, Some(T::Kelime(K::Yoksa))),
                                K::Yap | K::Iken | K::Her | K::Dene => true,
                                _ => false,
                            };
                            if yeni {
                                acik.push(true);
                            } else if *k == K::Son && acik.last() == Some(&true) && !matches!(onceki, Some(T::Im("|"))) {
                                acik.pop();
                            }
                        }
                        T::Kelime(*k)
                    }
                    _ => T::Ad,
                }
            } else if c.is_ascii_digit() {
                self.sayi()?
            } else if c == '"' {
                self.i += 1;
                T::Metin(self.metin(b)?)
            } else if c == '\'' {
                let ic = &self.s[b + 1..];
                match ic.find(['\'', '\n']) {
                    Some(n) if ic.as_bytes()[n] == b'\'' => {
                        self.i += n + 2;
                        T::Metin(Vec::from([MB::Yazi(ic[..n].into())]))
                    }
                    _ => return self.hata(b, "Kapanmayan tırnak: '"),
                }
            } else if c == '$' {
                if self.s[b + 1..].starts_with('(') {
                    self.i += 2;
                    T::KabukIfade(self.komut(b, true)?)
                } else if matches!(onceki, None | Some(T::Satir | T::Kelime(_) | T::Im(";" | "|"))) {
                    self.i += 1;
                    T::Kabuk(self.komut(b, false)?)
                } else {
                    return self.hata(b, "`$` komutu satırın başında olur; değer almak için $(komut) yaz");
                }
            } else if let Some(m) = IMLER.iter().find(|m| self.s[b..].starts_with(**m)) {
                self.i += m.len();
                match *m {
                    "(" | "[" | "{" => acik.push(false),
                    ")" | "]" | "}" => _ = acik.pop(),
                    "&&" => return self.hata(b, "`&&` yerine `ve` yaz"),
                    "||" => return self.hata(b, "`||` yerine `veya` yaz"),
                    "!" => return self.hata(b, "`!` yerine `değil` yaz"),
                    _ => {}
                }
                T::Im(m)
            } else {
                return self.hata(b, format!("Anlaşılmayan karakter: {c}"));
            };
            self.ekle(t, b, bosluk);
        }
    }

    fn ekle(&mut self, t: T, b: usize, bosluk: bool) {
        self.out.push(Sozcuk { t, b, s: self.i, bosluk });
    }

    /// Sonraki dolu satır `|` ya da `.ad` ile başlıyorsa bu satır sürüyordur.
    fn sonraki_surer(&self) -> bool {
        for l in self.s[self.i..].split('\n') {
            let l = l.trim_start();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            return l.starts_with('|') || l.starts_with('.') && !l.starts_with("..");
        }
        false
    }

    fn sayi(&mut self) -> Result<T, Hata> {
        let b = self.i;
        let rakam = |s: &str| s.find(|c: char| !c.is_ascii_digit() && c != '_').unwrap_or(s.len());
        self.i += rakam(&self.s[b..]);
        let kalan = &self.s[self.i..];
        let ondalik = kalan.starts_with('.') && kalan[1..].starts_with(|c: char| c.is_ascii_digit());
        if ondalik {
            self.i += 1 + rakam(&kalan[1..]);
        }
        if let Some(c) = self.bak().filter(|c| ad_basi(*c)) {
            return self.hata(b, format!("Sayıya yapışık harf: {}{c}", &self.s[b..self.i]));
        }
        let y: String = self.s[b..self.i].chars().filter(|c| *c != '_').collect();
        if ondalik {
            return match y.parse::<f64>() {
                Ok(f) if f.is_finite() => Ok(T::Ondalik(f)),
                _ => self.hata(b, "Sayı anlaşılmadı"),
            };
        }
        y.parse().map(T::Tam).or_else(|_| self.hata(b, "Sayı çok büyük"))
    }

    /// `#{` görüldü, `i` onun içinde; kapanan `}`den sonrasına geçer.
    fn ic_ifade(&mut self, tirnak: usize) -> Result<MB, Hata> {
        let b = self.i;
        let mut derin = 0usize;
        let mut dizgi: Option<char> = None;
        while let Some(c) = self.bak() {
            self.i += c.len_utf8();
            match (dizgi, c) {
                (_, '\n') => break,
                (Some(_), '\\') => self.i += self.bak().filter(|c| *c != '\n').map_or(0, char::len_utf8),
                (Some(q), c) if q == c => dizgi = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => dizgi = Some(c),
                (None, '{') => derin += 1,
                (None, '}') if derin == 0 => return Ok(MB::Ifade(b, self.i - 1)),
                (None, '}') => derin -= 1,
                _ => {}
            }
        }
        self.hata(tirnak, "`#{` kapanmamış, `}` eksik")
    }

    fn metin(&mut self, b: usize) -> Result<Vec<MB>, Hata> {
        let (mut out, mut y) = (Vec::new(), String::new());
        loop {
            let Some(c) = self.bak().filter(|c| *c != '\n') else {
                return self.hata(b, "Kapanmayan tırnak: \"");
            };
            self.i += c.len_utf8();
            match c {
                '"' => break,
                '\\' => {
                    let k = self.bak().unwrap_or('\n');
                    y.push(match k {
                        'n' => '\n',
                        't' => '\t',
                        '"' | '\\' | '#' => k,
                        _ => return self.hata(self.i - 1, "Tanınmayan kaçış; \\n \\t \\\" \\\\ \\# vardır"),
                    });
                    self.i += 1;
                }
                '#' if self.bak() == Some('{') => {
                    self.i += 1;
                    if !y.is_empty() {
                        out.push(MB::Yazi(core::mem::take(&mut y)));
                    }
                    out.push(self.ic_ifade(b)?);
                }
                c => y.push(c),
            }
        }
        if !y.is_empty() || out.is_empty() {
            out.push(MB::Yazi(y));
        }
        Ok(out)
    }

    fn komut(&mut self, b: usize, parantez: bool) -> Result<Vec<MB>, Hata> {
        let (mut out, mut y) = (Vec::new(), String::new());
        let (mut derin, mut tirnak) = (0usize, false);
        loop {
            match self.bak() {
                None | Some('\n') if parantez => return self.hata(b, "`$(` kapanmamış, `)` eksik"),
                None | Some('\n') => break,
                Some(c) => {
                    self.i += c.len_utf8();
                    match c {
                        '#' if self.bak() == Some('{') => {
                            self.i += 1;
                            if !y.is_empty() {
                                out.push(MB::Yazi(core::mem::take(&mut y)));
                            }
                            out.push(self.ic_ifade(b)?);
                            continue;
                        }
                        '#' if !parantez && !tirnak && y.ends_with([' ', '\t']) => {
                            self.i += self.s[self.i..].find('\n').unwrap_or(self.s.len() - self.i);
                            y.truncate(y.trim_end().len());
                            break;
                        }
                        '"' => tirnak = !tirnak,
                        '(' if parantez && !tirnak => derin += 1,
                        ')' if parantez && !tirnak && derin == 0 => break,
                        ')' if parantez && !tirnak => derin -= 1,
                        _ => {}
                    }
                    y.push(c);
                }
            }
        }
        if !y.is_empty() {
            out.push(MB::Yazi(y));
        }
        if out.iter().all(|p| matches!(p, MB::Yazi(y) if y.trim().is_empty())) {
            return self.hata(b, "`$` işaretinden sonra kabuk komutu gerekir: $ ls /Home");
        }
        Ok(out)
    }
}

fn b_basi(s: &str, i: usize) -> bool {
    i == 0 || s.as_bytes().get(i - 1) == Some(&b'\n')
}
