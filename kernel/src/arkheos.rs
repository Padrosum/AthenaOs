//! Arkheos betikleri: `arkheos` komutu, F5 ve dilin sistemden istedikleri ([`Konak`]).
use crate::net::{istemci, rastgele};
use crate::{ALONE, WITH_ARG, arch, con, gorev, heap, ipucu, pencere, quote};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arkheos::{Girdi, Is, Konak, Parca, Sonuc, Yorumcu};
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use hstd::fs;
use hstd::io::Error;

pub const UZANTI: &str = ".motorice";
const KESIK: &str = "interrupted (Ctrl+Alt+C)";
/// `$` komutu HolyP derler; bundan az yığın kaldıysa çalıştırılmaz.
const KABUK_YIGIN: usize = 420 << 10;
/// Son betiğin çıkış kodu; `$ arkheos ...` bununla başarısızlığı anlar.
static KOD: AtomicI64 = AtomicI64::new(0);

pub fn betik_mi(yol: &str) -> bool {
    let n = yol.len().saturating_sub(UZANTI.len());
    yol.get(n..).is_some_and(|u| n > 0 && u.eq_ignore_ascii_case(UZANTI))
}

struct Sistem {
    /// `$` komutlarının oturumu; ilk komutta açılır.
    oturum: Option<holyp::ReplSession>,
    kesik: bool,
}

fn yol_hatasi(yol: &str, e: Error) -> String {
    let ne = match e {
        Error::NotFound => "Dosya ya da klasör yok",
        Error::Exists => "Bu ad zaten var",
        Error::NotDir => "Yolun bir bölümü klasör değil",
        Error::IsDir => "Bu bir klasör",
        Error::NotEmpty => "Klasör boş değil",
        Error::Invalid => "Bu yolda yapılamaz",
        Error::Disk => "Diske yazılamadı",
        Error::NoMem => "Bellek yetmiyor",
        Error::Gizli => "Bu dosya programlara kapalı",
    };
    format!("{ne}: {yol}")
}

impl Konak for Sistem {
    fn yaz(&mut self, mut s: &str) {
        while !s.is_empty() && !pencere::cur().break_pending() {
            let max = s.floor_char_boundary(4096);
            con::print_raw(&s[..max]);
            s = &s[max..];
            gorev::check();
        }
    }
    fn satir(&mut self) -> Option<String> {
        con::read_line(false)
    }
    fn bekle(&mut self, ms: u64) {
        hstd::thread::sleep(core::time::Duration::from_millis(ms));
    }
    fn simdi(&self) -> i64 {
        arch::yerel_ms()
    }
    fn kesildi(&mut self) -> bool {
        gorev::check();
        self.kesik |= pencere::cur().take_break() || pencere::cur().closing();
        self.kesik
    }
    fn surdur(&mut self) {
        self.kesik = false;
    }
    fn yer(&self, n: usize) -> bool {
        heap::HEAP.mem().fits(n)
    }
    fn yigin(&self) -> usize {
        gorev::kalan()
    }
    fn rastgele(&mut self) -> u64 {
        rastgele::sayi()
    }

    fn klasor(&self) -> String {
        let c = &pencere::cur().cwd;
        if c.is_empty() { "/".into() } else { c.clone() }
    }
    fn gir(&mut self, yol: &str) -> Is<()> {
        if !fs::is_dir(yol) {
            return Err(format!("Klasör yok: {yol}"));
        }
        pencere::cur().cwd = fs::canonical(yol);
        Ok(())
    }
    fn tam_yol(&self, yol: &str) -> String {
        let t = fs::canonical(yol);
        if t.is_empty() { "/".into() } else { t }
    }
    fn tur(&self, yol: &str) -> Option<bool> {
        if fs::is_dir(yol) { Some(true) } else { fs::is_file(yol).then_some(false) }
    }
    fn listele(&self, yol: &str) -> Is<Vec<Girdi>> {
        let v = fs::read_dir(yol).map_err(|_| format!("Klasör yok: {yol}"))?;
        let on = fs::canonical(yol);
        let girdi = |(ad, klasor): (String, bool)| {
            let boy = fs::file_size(&format!("{on}/{ad}")).unwrap_or(0);
            Girdi { ad, klasor, boy }
        };
        Ok(v.into_iter().map(girdi).collect())
    }
    fn oku(&self, yol: &str) -> Is<Vec<u8>> {
        fs::read(yol).map_err(|e| yol_hatasi(yol, e))
    }
    fn kaydet(&mut self, yol: &str, veri: &[u8]) -> Is<()> {
        if !self.yer(veri.len()) {
            return Err(yol_hatasi(yol, Error::NoMem));
        }
        fs::write(yol, veri.to_vec()).map_err(|e| yol_hatasi(yol, e))
    }
    fn klasor_ac(&mut self, yol: &str) -> Is<()> {
        fs::create_dir(yol).map_err(|e| yol_hatasi(yol, e))
    }
    fn sil(&mut self, yol: &str) -> Is<()> {
        let r = if fs::is_dir(yol) { fs::remove_dir(yol) } else { fs::remove_file(yol) };
        r.map_err(|e| yol_hatasi(yol, e))
    }
    fn tasi(&mut self, eski: &str, yeni: &str) -> Is<()> {
        fs::rename(eski, yeni).map_err(|e| yol_hatasi(eski, e))
    }

    fn indir(&mut self, adres: &str) -> Is<Vec<u8>> {
        let h = istemci::ac(pencere::cur().id, adres, String::new(), String::new());
        if h < 0 {
            return Err("En çok 8 istek açık olabilir; birinin bitmesini bekle".into());
        }
        while istemci::bul(h).is_some_and(|i| i.durum == 0) && !pencere::cur().break_pending() {
            gorev::sleep_until(arch::ticks() + 10);
        }
        let r = match istemci::bul(h) {
            Some(i) if i.durum < 0 => Err(format!("İndirilemedi: {}", i.hata)),
            Some(i) if i.durum == 0 => Err("İndirme kesildi".into()),
            Some(i) if i.bas.durum != 200 => Err(format!("Sunucu {} yanıtını verdi: {adres}", i.bas.durum)),
            Some(i) => {
                let mut v = core::mem::take(&mut i.govde);
                v.pop(); // sondaki NUL
                Ok(v)
            }
            None => Err("İndirilemedi".into()),
        };
        istemci::kapat(h);
        r
    }

    fn kabuk(&mut self, komut: &[Parca], yakala: bool) -> Is<String> {
        if gorev::kalan() < KABUK_YIGIN {
            return Err("`$` komutu bu kadar iç içe çağrıda çalışmaz".into());
        }
        let src = kaynak(komut)?;
        let w = pencere::cur();
        let eski = if yakala { w.con.yakala.replace(String::new()) } else { None };
        let r = self.calistir(&src);
        let mut s = String::new();
        if yakala {
            s = core::mem::replace(&mut pencere::cur().con.yakala, eski).unwrap_or_default();
        }
        let ans = r?;
        // `;` ile biten satırın sonucu istenmemiştir.
        if !ans.is_empty() && ans != "NULL" && !src.trim_end().ends_with(';') {
            if yakala { s += &ans } else { con::print_raw(&format!("{ans}\n")) }
        }
        Ok(s)
    }
}

impl Sistem {
    fn calistir(&mut self, src: &str) -> Is<String> {
        let s = match &mut self.oturum {
            Some(s) => s,
            yok => {
                let mut s = holyp::ReplSession::new_stdout();
                pencere::cur().con.muted = true;
                let r = crate::eval(&mut s, "#include \"/Adam.HC\"");
                pencere::cur().con.muted = false;
                r.map_err(|e| format!("/Adam.HC yüklenemedi: {}", e.message))?;
                yok.insert(s)
            }
        };
        KOD.store(0, Relaxed);
        match crate::eval(s, src) {
            Ok(_) if KOD.load(Relaxed) != 0 => Err(format!("`arkheos` {} koduyla bitti", KOD.load(Relaxed))),
            Ok(a) => Ok(a),
            Err(e) if e.message.starts_with("interrupted") => {
                self.kesik = true;
                Err(KESIK.into())
            }
            Err(e) => Err(match ipucu::bul(s, src, &e) {
                Some(ipucu::Ipucu::Komut(m)) => format!("Kabuk: {m}"),
                Some(ipucu::Ipucu::Ek(m)) => format!("Kabuk: {} ({m})", e.message),
                None => format!("Kabuk: {}", e.message),
            }),
        }
    }
}

/// `$` satırından HolyP kaynağı. Kısa komutta (`ls`, `cd`) değerler olduğu gibi girer: satırın kalanı
/// zaten tek addır. HolyP satırında metin değer yalnız tırnak içinde olur ve kaçışlanır; böylece
/// dosya adındaki bir yazı komut olarak çalışamaz.
fn kaynak(komut: &[Parca]) -> Is<String> {
    let ham: String = komut.iter().map(|p| &*p.metin).collect();
    let bas = komut.first().filter(|p| !p.deger).map_or("", |p| p.metin.trim_start());
    let ilk = bas.split([' ', ';']).next().unwrap_or("");
    let kisa = ALONE.iter().chain(&WITH_ARG).any(|k| k.0 == ilk) || betik_mi(ilk) || crate::arac(ilk).is_some();
    if ilk == "exit" {
        return Err("`$ exit` betikte olmaz; bitirmek için `çık` yaz".into());
    }
    if kisa && let Some(s) = crate::shell_word(&ham) {
        return Ok(s);
    }
    let (mut out, mut tirnak, mut kacis) = (String::new(), false, false);
    for p in komut {
        if !p.deger {
            for c in p.metin.chars() {
                match c {
                    _ if kacis => kacis = false,
                    '\\' => kacis = true,
                    '"' => tirnak = !tirnak,
                    _ => {}
                }
            }
            out += &p.metin;
        } else if tirnak {
            let q = quote(&p.metin);
            out += &q[1..q.len() - 1];
        } else if !p.metin.is_empty() && p.metin.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.')) {
            out += &p.metin;
        } else {
            return Err("HolyP satırında metin değer tırnak içine konur: $ Cp(\"#{a}\", \"#{b}\");".into());
        }
    }
    Ok(out)
}

/// `Yedekle.motorice /Home/Yedek "iki kelime"`: boşlukla ayrılır, tırnak içi bütündür.
fn bolumle(s: &str) -> Vec<String> {
    let (mut out, mut y, mut tirnak, mut var) = (Vec::new(), String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => (tirnak, var) = (!tirnak, true),
            c if c.is_whitespace() && !tirnak => {
                if core::mem::take(&mut var) {
                    out.push(core::mem::take(&mut y));
                }
            }
            c => {
                y.push(c);
                var = true;
            }
        }
    }
    if var {
        out.push(y);
    }
    out
}

fn sistem() -> Sistem {
    Sistem { oturum: None, kesik: false }
}

/// Hatayı yazar; HolyP tarafına ve editöre giden biçimini döndürür.
fn hata(y: &Yorumcu, h: &arkheos::Hata) -> holyp::Error {
    KOD.store(1, Relaxed);
    con::fresh_line();
    con::set_fg(4);
    con::print_raw(&y.hata_yazisi(h));
    con::reset_color();
    let mut e = holyp::Error::msg(if h.kesildi { KESIK } else { &*h.mesaj });
    e.span = y.yeri(h).map(|(d, satir, sutun, _)| holyp::Span::new(d, satir as u32, sutun as u32));
    e
}

/// Betiği çalıştırır. Klasör, betik bitince eski yerine döner.
pub fn dosya(yol: &str, arg: &[String]) -> holyp::Result<()> {
    let cwd = pencere::cur().cwd.clone();
    let mut s = sistem();
    let mut y = Yorumcu::yeni(&mut s, arg);
    let r = match y.dosya(yol) {
        Sonuc::Bitti(_) => {
            KOD.store(0, Relaxed);
            Ok(())
        }
        Sonuc::Cik(n) => {
            KOD.store(n, Relaxed);
            Ok(())
        }
        Sonuc::Hata(h) => Err(hata(&y, &h)),
    };
    pencere::cur().cwd = cwd;
    r
}

/// HolyP'deki `Arkheos(komut)`: boşsa kabuk, değilse betik ve değerleri. Betiğin hatası burada
/// yazıldığı için HolyP'ye yalnız kesme geçer.
pub fn komut(satir: &str) -> holyp::Result<()> {
    let v = bolumle(satir);
    let r = match v.split_first() {
        Some((yol, arg)) => dosya(yol, arg),
        None => kabuk(),
    };
    match r {
        Err(e) if e.message == KESIK => Err(holyp::Error::msg(KESIK)),
        _ => Ok(()),
    }
}

fn kabuk() -> holyp::Result<()> {
    if pencere::cur().con.yakala.is_some() {
        return Ok(());
    }
    con::print("$FG,18$Arkheos$FG$  örnek: yaz 6 * 7   işlevler   çıkmak için: çık\n");
    let mut s = sistem();
    let mut y = Yorumcu::yeni(&mut s, &[]);
    let mut buf = String::new();
    while !pencere::cur().closing() {
        con::fresh_line();
        con::print(if buf.is_empty() { "$FG,18$ark>$FG$ " } else { "$FG,18$...$FG$ " });
        let Some(l) = con::read_line(true) else {
            pencere::cur().take_break();
            buf.clear();
            continue;
        };
        let bos = l.trim().is_empty();
        // Kabukta `ls`, `cd Demo` gibi komutlar `$` istemez.
        let ilk = l.trim().split([' ', ';']).next().unwrap_or("");
        let kisa = ALONE.iter().chain(&WITH_ARG).any(|k| k.0 == ilk) || crate::arac(ilk).is_some();
        if buf.is_empty() && kisa && ilk != "exit" && ilk != "arkheos" && crate::shell_word(&l).is_some() {
            buf.push_str("$ ");
        }
        buf.push_str(if buf.is_empty() && ilk == "exit" { "çık" } else { &l });
        buf.push('\n');
        match y.satir(&buf) {
            // Boş satır yarım bloğu bitirir, hatayı gösterir.
            Sonuc::Hata(h) if h.eksik && !bos => continue,
            Sonuc::Hata(h) => {
                hata(&y, &h);
                y.kesme_bitti();
            }
            Sonuc::Bitti(Some(d)) => con::print_raw(&format!("{d}\n")),
            Sonuc::Bitti(None) => {}
            Sonuc::Cik(_) => break,
        }
        hstd::kalici::sync(false);
        buf.clear();
    }
    KOD.store(0, Relaxed);
    Ok(())
}
