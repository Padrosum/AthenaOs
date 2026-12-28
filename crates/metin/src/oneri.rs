//! Kabukta yanlış yazılan satır için öneri: başka sistemlerin komutları, yakın adlar, işlev kullanımı.
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Harf boyuna bakmadan kaç harflik yanlış var; yer değiştiren iki komşu harf tek yanlıştır.
fn uzaklik(a: &str, b: &str) -> usize {
    let al = |s: &str| -> Vec<char> { s.chars().map(|c| c.to_ascii_lowercase()).collect() };
    let (a, b) = (al(a), al(b));
    let mut once: Vec<usize> = Vec::new();
    let mut son: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut yeni = Vec::from([i]);
        for j in 1..=b.len() {
            let mut n = (son[j] + 1).min(yeni[j - 1] + 1).min(son[j - 1] + (a[i - 1] != b[j - 1]) as usize);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                n = n.min(once[j - 2] + 1);
            }
            yeni.push(n);
        }
        once = core::mem::replace(&mut son, yeni);
    }
    son[b.len()]
}

/// `ad`a en yakın aday. Kısa adlarda yalnız harf boyu, 3-5 harfte bir, uzunlarda iki yanlış bağışlanır.
pub fn yakin<'a>(ad: &str, adaylar: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let n = ad.chars().count();
    let sinir = if n < 3 { 0 } else if n < 6 { 1 } else { 2 };
    let bas = |s: &str| s.chars().next().map(|c| c.to_ascii_lowercase());
    adaylar
        .filter(|a| *a != ad && a.chars().count().abs_diff(n) <= sinir)
        .map(|a| (uzaklik(ad, a), bas(a) != bas(ad), a))
        .filter(|(u, ..)| *u <= sinir)
        .min()
        .map(|(.., a)| a)
}

/// Başka sistemlerden kalan alışkanlığın buradaki karşılığı; `satir`ın ilk sözcüğü komuttur.
pub fn komut(satir: &str) -> Option<String> {
    let satir = satir.trim().trim_end_matches(';').trim_end();
    if satir == "cd.." {
        return Some("cd ..".into());
    }
    let (ad, kalan) = satir.split_once(char::is_whitespace).unwrap_or((satir, ""));
    // İşleç ya da birden çok satır: HolyP yazılıyor.
    if kalan.contains('\n') || kalan.trim_start().starts_with(['=', '(', '+', '*', '<', '>', '&', '|', '[']) {
        return None;
    }
    // `-r` gibi seçenekler burada yoktur.
    let args: Vec<&str> = kalan.split_whitespace().filter(|a| !a.starts_with('-')).map(|a| a.trim_matches('"')).collect();
    let ilk = args.first().copied();
    let ile = |k: &str| Some(ilk.map_or_else(|| k.into(), |a| format!("{k} {a}")));
    let iki = |k: &str, a: &str, b: &str| {
        let al = |i: usize, yok| args.get(i).copied().unwrap_or(yok);
        Some(format!("{k}(\"{}\", \"{}\");", al(0, a), al(1, b)))
    };
    match ad.to_ascii_lowercase().as_str() {
        "open" | "nano" | "edit" | "emacs" | "notepad" | "touch" => ile("ed"),
        "vi" | "vim" | "nvim" => ile("pvim"),
        "dir" | "ll" => ile("ls"),
        "type" | "less" | "more" | "head" | "tail" => ile("cat"),
        "del" | "erase" => ile("rm"),
        "md" => ile("mkdir"),
        "browser" | "firefox" | "chrome" | "tarayici" => ile("web"),
        "apt" | "pacman" | "dnf" | "brew" => Some("pkg".into()),
        "cls" => Some("clear".into()),
        "man" | "yardim" | "yardım" => Some("help".into()),
        "quit" | "logout" => Some("exit".into()),
        "poweroff" | "halt" => Some("shutdown".into()),
        "settings" | "ayar" => Some("ayarlar".into()),
        "restart" => Some("Reboot;".into()),
        "ps" | "top" => Some("TaskRep;".into()),
        "ip" | "ifconfig" | "ipconfig" => Some("NetRep;".into()),
        "uname" | "version" => Some("Ver;".into()),
        "free" => Some("Mem;".into()),
        "cp" | "copy" => iki("Cp", "dosya", "yeni"),
        "mv" | "move" | "ren" | "rename" => iki("Mv", "eski", "yeni"),
        "wget" | "curl" => iki("Wget", "adres", "/Home/dosya"),
        "find" => Some(format!("Find(\"{}\");", ilk.unwrap_or("*.HC"))),
        "kill" => Some(format!("Kill({});", ilk.unwrap_or("no"))),
        "echo" => Some(format!("\"{}\\n\";", kalan.trim().trim_matches('"'))),
        "run" | "sh" | "holyp" => Some(format!("#include \"{}\"", ilk.unwrap_or("dosya.HC"))),
        _ => None,
    }
}

/// Belgedeki `Ad(x, y)` imzası: `sayi` parametresi olan ve örnek değil tarif olan ilk yer.
pub fn kullanim(belge: &str, ad: &str, sayi: usize) -> Option<String> {
    let duz = kodsuz(belge);
    let harf = |c: char| c.is_alphanumeric() || c == '_';
    for (i, _) in duz.match_indices(ad) {
        let Some(k) = duz[i + ad.len()..].strip_prefix('(') else { continue };
        if duz[..i].chars().next_back().is_some_and(harf) {
            continue;
        }
        let Some(p) = k.find([')', '\n']).filter(|n| k.as_bytes()[*n] == b')').map(|n| &k[..n]) else { continue };
        let iyi = |a: &str| a.starts_with(char::is_alphabetic) && a.chars().all(|c| harf(c) || c == ' ');
        if p.split(',').count() == sayi && p.split(',').all(|a| iyi(a.trim())) {
            return Some(format!("{ad}({p})"));
        }
    }
    None
}

/// DolDoc kodlarını (`$FG,19$`) atar; `$$` tek `$` olur.
fn kodsuz(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut kalan = s;
    while let Some(i) = kalan.find('$') {
        o.push_str(&kalan[..i]);
        kalan = &kalan[i + 1..];
        match kalan.find(['$', '\n']) {
            Some(0) if kalan.starts_with('$') => {
                o.push('$');
                kalan = &kalan[1..];
            }
            Some(j) if kalan.as_bytes()[j] == b'$' => kalan = &kalan[j + 1..],
            _ => o.push('$'),
        }
    }
    o + kalan
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADLAR: [&str; 9] = ["Clear", "Cls", "Color", "Ver", "ShutDown", "GrPlot", "GrPrint", "Type", "Tree"];

    fn y(s: &str) -> Option<&'static str> {
        yakin(s, ADLAR.into_iter())
    }

    #[test]
    fn yakin_adlar() {
        assert_eq!(y("clera"), Some("Clear"));
        assert_eq!(y("ver"), Some("Ver"));
        assert_eq!(y("Shutdown"), Some("ShutDown"));
        assert_eq!(y("GrPolt"), Some("GrPlot"));
        assert_eq!(y("Tyep"), Some("Type"));
        assert_eq!(yakin("kalan", ["kuran"].into_iter()), None);
        assert_eq!((y("x"), y("ab"), y("Merhaba"), y("")), (None, None, None, None));
        // Sıra sonucu değiştirmez.
        assert_eq!(yakin("Clr", ADLAR.into_iter().rev()), yakin("Clr", ADLAR.into_iter()));
        assert_eq!((uzaklik("", "ab"), uzaklik("abc", "acb"), uzaklik("ğü", "gu")), (2, 1, 2));
    }

    #[test]
    fn baska_sistemlerin_komutlari() {
        let k = |s| komut(s).unwrap_or_default();
        assert_eq!(k("open Ayarlar.HC\n"), "ed Ayarlar.HC");
        assert_eq!(k("vim"), "pvim");
        assert_eq!(k("dir /Demo;"), "ls /Demo");
        assert_eq!(k("cd.."), "cd ..");
        assert_eq!(k("cp -r a.txt /Home/b.txt"), "Cp(\"a.txt\", \"/Home/b.txt\");");
        assert_eq!(k("mv a"), "Mv(\"a\", \"yeni\");");
        assert_eq!(k("cat /Home/a"), "", "zaten var");
        assert_eq!(k("echo Merhaba dünya"), "\"Merhaba dünya\\n\";");
        assert_eq!(k("run Yilan.HC"), "#include \"Yilan.HC\"");
        assert_eq!((k("top = 5"), k("open(3)"), k("free += 2"), k("")), ("".into(), "".into(), "".into(), "".into()));
    }

    #[test]
    fn belgeden_kullanim() {
        let d = "GrPlot(10, 20, 4);\nMyGrPlot(a, b, c)\n$FG,19$GrPlot(x, y, renk)$FG$  nokta\nWifiConn($FG,2$ad$FG$, parola)\nSnd(hz\n Para(5$$)";
        assert_eq!(kullanim(d, "GrPlot", 3).as_deref(), Some("GrPlot(x, y, renk)"));
        assert_eq!(kullanim(d, "WifiConn", 2).as_deref(), Some("WifiConn(ad, parola)"));
        assert_eq!((kullanim(d, "GrPlot", 2), kullanim(d, "Snd", 1), kullanim(d, "Yok", 1)), (None, None, None));
    }
}
