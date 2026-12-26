//! Sözcüklerden ağaca. Türkçe harfsiz ya da başka dilden yazılan sözcüklere doğrusunu söyler.
use crate::agac::*;
use crate::calistir::{YIGIN_AZ, Yorumcu};
use crate::deger::{Deger, Hata};
use crate::sozcuk::{self, K, MB, Sozcuk, T};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

type R<T> = Result<T, Hata>;
/// Ağacın en çok derinliği.
const DERIN: u16 = 1000;

pub struct Program {
    pub govde: Vec<Deyim>,
    /// En dıştaki blokların parametreleri için yer.
    pub yer: u16,
    /// Son deyim bir değerse kabuk onu gösterir.
    pub son_ifade: bool,
}

#[derive(Default)]
struct Kapsam {
    islev: bool,
    adlar: Vec<(Ad, u16)>,
    sayi: u16,
    dongu: u32,
    blok: u32,
}

struct Ayristirici<'a, 'k> {
    y: &'a mut Yorumcu<'k>,
    s: Vec<Sozcuk>,
    i: usize,
    kapsam: Kapsam,
    /// İlk işlenen, parantezsiz çağrı olabilir: `yaz "a"`.
    bas: bool,
    tanimlar: BTreeSet<Ad>,
    islevler: Vec<Rc<Islev>>,
    kaynak: usize,
}

/// `kaynak`: `Yorumcu::kaynaklar`daki sıra.
pub fn program(y: &mut Yorumcu, kaynak: usize) -> R<Program> {
    let mut a = Ayristirici {
        y,
        s: Vec::new(),
        i: 0,
        kapsam: Kapsam::default(),
        bas: false,
        tanimlar: BTreeSet::new(),
        islevler: Vec::new(),
        kaynak,
    };
    let govde = a.dosya(kaynak)?;
    let yer = a.kapsam.sayi;
    for i in core::mem::take(&mut a.islevler) {
        let ad = i.ad as usize;
        a.y.islevler[ad] = Some(i);
    }
    let son_ifade = matches!(govde.last(), Some(Deyim { i: Is::Ifade(_), .. }));
    Ok(Program { govde, yer, son_ifade })
}

impl Ayristirici<'_, '_> {
    fn dosya(&mut self, kaynak: usize) -> R<Vec<Deyim>> {
        let k = &self.y.kaynaklar[kaynak];
        let (metin, taban) = (k.metin.clone(), k.taban);
        if !self.y.konak.yer(metin.len().saturating_mul(24)) {
            return Err(Hata::yeni("Betik belleğe sığmıyor"));
        }
        let yeni = sozcuk::ayir(&metin, 0, metin.len(), taban)?;
        for w in yeni.windows(2) {
            if let (T::Kelime(K::Islev), T::Ad) = (&w[0].t, &w[1].t) {
                let ad = self.y.ad_no(&metin[w[1].b..w[1].s]);
                self.tanimlar.insert(ad);
            }
        }
        let eski = (core::mem::replace(&mut self.s, yeni), core::mem::take(&mut self.i), core::mem::replace(&mut self.kaynak, kaynak));
        let mut out = Vec::new();
        loop {
            self.bosluklar();
            if matches!(self.t(), T::Bitti) {
                break;
            }
            if self.kelime(K::Kullan) {
                out.extend(self.kullan()?);
            } else if self.kelime(K::Islev) {
                self.islev()?;
            } else {
                out.push(self.deyim()?);
            }
            self.deyim_sonu()?;
        }
        (self.s, self.i, self.kaynak) = eski;
        Ok(out)
    }

    // ---- Sözcükler

    fn t(&self) -> &T {
        &self.s[self.i].t
    }
    fn sonraki(&self) -> &Sozcuk {
        &self.s[(self.i + 1).min(self.s.len() - 1)]
    }
    fn p(&self) -> u32 {
        (self.y.kaynaklar[self.kaynak].taban + self.s[self.i].b) as u32
    }
    fn yazi(&self) -> &str {
        let s = &self.s[self.i];
        &self.y.kaynaklar[self.kaynak].metin[s.b..s.s]
    }
    fn ilerle(&mut self) {
        self.i = (self.i + 1).min(self.s.len() - 1);
    }
    fn im_mi(&self, m: &str) -> bool {
        matches!(self.t(), T::Im(x) if *x == m)
    }
    fn im(&mut self, m: &str) -> bool {
        let v = self.im_mi(m);
        if v {
            self.ilerle();
        }
        v
    }
    fn kelime_mi(&self, k: K) -> bool {
        matches!(self.t(), T::Kelime(x) if *x == k)
    }
    fn kelime(&mut self, k: K) -> bool {
        let v = self.kelime_mi(k);
        if v {
            self.ilerle();
        }
        v
    }
    fn iste(&mut self, m: &str) -> R<()> {
        if self.im(m) { Ok(()) } else { self.beklenmeyen(&format!("`{m}` gerekiyordu")) }
    }
    fn hata<X>(&self, m: impl Into<String>) -> R<X> {
        Err(Hata::yerde(self.p(), m))
    }
    fn beklenmeyen<X>(&self, ne: &str) -> R<X> {
        let ek = if ne.is_empty() { String::new() } else { format!("; {ne}") };
        match self.t() {
            T::Bitti => Err(Hata { eksik: true, ..Hata::yerde(self.p(), format!("Betik yarım bitti{ek}")) }),
            T::Satir => {
                let eksik = matches!(self.sonraki().t, T::Bitti);
                Err(Hata { eksik, ..Hata::yerde(self.p(), format!("Satır yarım kaldı{ek}")) })
            }
            _ => self.hata(format!("Burada `{}` beklenmiyordu{ek}", self.yazi())),
        }
    }
    fn bosluklar(&mut self) {
        while matches!(self.t(), T::Satir | T::Im(";")) {
            self.ilerle();
        }
    }
    fn deyim_sonu(&mut self) -> R<()> {
        match self.t() {
            T::Satir | T::Im(";") | T::Bitti => Ok(()),
            T::Kelime(K::Son) => Err(Hata::yerde(self.p(), "Fazladan `son`: kapatacağı bir blok yok")),
            T::Im("=") => self.hata("Buraya değer konamaz; `=` işaretinin solunda değişken olur"),
            _ => self.beklenmeyen(""),
        }
    }
    /// Türkçe harfsiz ya da başka dilden yazılmış sözcükse hata verir.
    fn yanlis_sozcuk(&self) -> R<()> {
        let ad = self.yazi();
        let Some(d) = sozcuk::dogrusu(ad) else { return Ok(()) };
        let no = self.y.no(ad);
        if no.is_some_and(|n| self.tanimlar.contains(&n) || self.y.islevler[n as usize].is_some()) {
            return Ok(());
        }
        Err(Hata::yerde(self.p(), format!("`{ad}` Arkheos'ta yok")).ipucu(format!("`{d}` mi demek istedin?")))
    }

    fn derin(&self) -> R<()> {
        if self.y.konak.yigin() < YIGIN_AZ { self.hata("Betik çok iç içe; parçalara böl") } else { Ok(()) }
    }
    fn kur(&self, p: u32, i: Ifade) -> R<Dugum> {
        let d = Dugum::yeni(p, i);
        if d.d > DERIN { Err(Hata::yerde(p, "İfade çok uzun ya da iç içe; parçalara böl")) } else { Ok(d) }
    }

    // ---- Kapsam

    fn yerel(&self, ad: Ad) -> Option<u16> {
        self.kapsam.adlar.iter().rev().find(|(a, _)| *a == ad).map(|a| a.1)
    }
    fn degisken(&self, ad: Ad) -> bool {
        self.yerel(ad).is_some() || self.y.degiskenler.contains(&ad)
    }
    fn yeni_yer(&mut self, ad: Ad) -> u16 {
        let k = &mut self.kapsam;
        k.adlar.push((ad, k.sayi));
        k.sayi += 1;
        k.sayi - 1
    }
    /// Değer konacak değişken; işlevin içinde yeni ad oraya aittir.
    fn ata(&mut self, ad: Ad) -> Kok {
        if let Some(y) = self.yerel(ad) {
            Kok::Yerel(y)
        } else if self.kapsam.islev {
            Kok::Yerel(self.yeni_yer(ad))
        } else {
            self.y.degiskenler.insert(ad);
            Kok::Genel(ad)
        }
    }
    fn ad_iste(&mut self, ne: &str) -> R<Ad> {
        if !matches!(self.t(), T::Ad) {
            if let T::Kelime(_) = self.t() {
                return self.hata(format!("`{}` dilin sözcüğüdür, ad olamaz", self.yazi()));
            }
            return self.beklenmeyen(ne);
        }
        let ad = self.y.ad_no_yer(self.kaynak, self.s[self.i].b, self.s[self.i].s);
        self.ilerle();
        Ok(ad)
    }

    // ---- Deyimler

    fn kullan(&mut self) -> R<Vec<Deyim>> {
        let p = self.p();
        let T::Metin(m) = self.t() else { return self.beklenmeyen("dosya adı gerekiyordu: kullan \"Ortak\"") };
        let [MB::Yazi(ad)] = &m[..] else { return self.hata("`kullan` düz bir dosya adı ister") };
        let ad = ad.clone();
        self.ilerle();
        self.derin()?;
        let k = self.y.yukle(&ad, Some(self.kaynak)).map_err(|m| Hata::yerde(p, m))?;
        k.map_or(Ok(Vec::new()), |k| self.dosya(k))
    }

    fn islev(&mut self) -> R<()> {
        let ad = self.ad_iste("işlevin adı gerekiyordu")?;
        let dis = core::mem::replace(&mut self.kapsam, Kapsam { islev: true, ..Kapsam::default() });
        let mut param = Vec::new();
        if self.im("(") {
            while !self.im(")") {
                let p = self.p();
                let a = self.ad_iste("parametre adı gerekiyordu")?;
                if self.yerel(a).is_some() {
                    return Err(Hata::yerde(p, "Aynı parametre iki kez yazılmış"));
                }
                let d = if self.im("=") { Some(self.boru(false)?) } else { None };
                if d.is_none() && param.last().is_some_and(|(_, d): &(Ad, Option<Dugum>)| d.is_some()) {
                    return Err(Hata::yerde(p, "Varsayılan değeri olanlar sona yazılır"));
                }
                self.yeni_yer(a);
                param.push((a, d));
                if !self.im(",") && !self.im_mi(")") {
                    return self.beklenmeyen("`,` ya da `)` gerekiyordu");
                }
            }
        } else if matches!(self.t(), T::Ad) {
            return self.hata("Parametreler parantez içine yazılır: işlev selam(ad)");
        }
        let govde = self.blok_son("işlev")?;
        let ic = core::mem::replace(&mut self.kapsam, dis);
        self.islevler.push(Rc::new(Islev { ad, param, yer: ic.sayi, govde }));
        Ok(())
    }

    /// `son`a kadar olan deyimler; `son` yutulur.
    fn blok_son(&mut self, ne: &str) -> R<Vec<Deyim>> {
        let p = self.p();
        let g = self.govde(&[K::Son])?;
        if !self.kelime(K::Son) {
            return Err(Hata { eksik: true, ..Hata::yerde(p, format!("Bu `{ne}` bloğunun `son`u yok")) });
        }
        Ok(g)
    }
    /// Verilen sözcüklerden birine ya da betiğin sonuna kadar.
    fn govde(&mut self, bitis: &[K]) -> R<Vec<Deyim>> {
        self.derin()?;
        let mut out = Vec::new();
        loop {
            self.bosluklar();
            match self.t() {
                T::Bitti => return Ok(out),
                T::Kelime(k) if bitis.contains(k) => return Ok(out),
                T::Kelime(K::Islev) => return self.hata("İşlev başka bir bloğun içinde tanımlanamaz"),
                T::Kelime(K::Kullan) => return self.hata("`kullan` blokların dışında yazılır"),
                _ => {}
            }
            out.push(self.deyim()?);
            if !matches!(self.t(), T::Kelime(k) if bitis.contains(k)) {
                self.deyim_sonu()?;
            }
        }
    }

    fn deyim(&mut self) -> R<Deyim> {
        let p = self.p();
        let is = match *self.t() {
            T::Kelime(K::Eger) => {
                self.ilerle();
                self.eger()?
            }
            T::Kelime(K::Iken) => {
                self.ilerle();
                let k = self.boru(true)?;
                Is::Iken(k, self.dongu("iken")?)
            }
            T::Kelime(K::Her) => {
                self.ilerle();
                let mut d = Vec::new();
                loop {
                    let ad = self.ad_iste("değişken adı gerekiyordu: her x içinde liste")?;
                    d.push(self.ata(ad));
                    if !self.im(",") {
                        break;
                    }
                }
                if d.len() > 2 {
                    return Err(Hata::yerde(p, "`her` en çok iki değişken alır: her sıra, x içinde liste"));
                }
                if !self.kelime(K::Icinde) {
                    return self.beklenmeyen("`içinde` gerekiyordu: her x içinde liste");
                }
                let l = self.boru(true)?;
                Is::Her(d, l, self.dongu("her")?)
            }
            T::Kelime(K::Dene) => {
                self.ilerle();
                let a = self.govde(&[K::Kurtar, K::Son])?;
                if !self.kelime(K::Kurtar) {
                    return if self.kelime_mi(K::Son) {
                        self.hata("`dene` bloğunda `kurtar` yok: hata olunca ne yapılacağını yaz")
                    } else {
                        Err(Hata { eksik: true, ..Hata::yerde(p, "Bu `dene` bloğunun `kurtar` ve `son`u yok") })
                    };
                }
                let ad = if matches!(self.t(), T::Ad) && matches!(self.sonraki().t, T::Satir | T::Im(";")) {
                    let ad = self.ad_iste("")?;
                    Some(self.ata(ad))
                } else {
                    None
                };
                Is::Dene(a, ad, self.blok_son("dene")?)
            }
            T::Kelime(K::Dondur) => {
                if !self.kapsam.islev {
                    return self.hata("`döndür` yalnız işlev içinde olur; betiği bitirmek için `çık` yaz");
                }
                self.ilerle();
                let bos = matches!(self.t(), T::Satir | T::Bitti | T::Im(";") | T::Kelime(K::Son | K::Yoksa | K::Kurtar));
                Is::Dondur(if bos { None } else { Some(self.boru(true)?) })
            }
            T::Kelime(k @ (K::Dur | K::Gec)) => {
                if self.kapsam.dongu + self.kapsam.blok == 0 {
                    return self.hata(format!("`{}` yalnız döngü içinde olur", self.yazi()));
                }
                self.ilerle();
                if k == K::Dur { Is::Dur } else { Is::Gec }
            }
            _ => {
                let d = self.boru(true)?;
                let islec = match self.t() {
                    T::Im("=") => None,
                    T::Im("+=") => Some(Islec::Topla),
                    T::Im("-=") => Some(Islec::Cikar),
                    T::Im("*=") => Some(Islec::Carp),
                    T::Im("/=") => Some(Islec::Bol),
                    _ => return self.deyim_kur(p, Is::Ifade(d)),
                };
                let ey = self.p();
                self.ilerle();
                let deger = self.boru(true)?;
                let h = self.hedef(d, ey, islec.is_none())?;
                Is::Ata(h, islec, deger)
            }
        };
        self.deyim_kur(p, is)
    }
    fn deyim_kur(&self, p: u32, i: Is) -> R<Deyim> {
        let d = Deyim::yeni(p, i);
        if d.d > DERIN { Err(Hata::yerde(p, "Betik çok iç içe; işlevlere böl")) } else { Ok(d) }
    }

    fn dongu(&mut self, ne: &str) -> R<Vec<Deyim>> {
        self.kapsam.dongu += 1;
        let g = self.blok_son(ne)?;
        self.kapsam.dongu -= 1;
        Ok(g)
    }

    fn eger(&mut self) -> R<Is> {
        let mut kollar = Vec::new();
        loop {
            let k = self.boru(true)?;
            if self.im_mi("=") {
                return self.hata("Eşitlik `==` ile sınanır, `=` değer koyar");
            }
            // `yap` burada blok sayılmaz, ama Bash'ten alışkanlıkla yazılabilir.
            let g = self.govde(&[K::Yoksa, K::Son])?;
            kollar.push((k, g));
            if !self.kelime(K::Yoksa) {
                break;
            }
            if !self.kelime(K::Eger) {
                let y = self.blok_son("yoksa")?;
                return Ok(Is::Eger(kollar, y));
            }
        }
        let p = kollar[0].0.p;
        if !self.kelime(K::Son) {
            return Err(Hata { eksik: true, ..Hata::yerde(p, "Bu `eğer` bloğunun `son`u yok") });
        }
        Ok(Is::Eger(kollar, Vec::new()))
    }

    /// Atamanın solu. `yeni`: düz `=`, değişken burada doğabilir.
    fn hedef(&mut self, d: Dugum, esit: u32, yeni: bool) -> R<Hedef> {
        let mut yol = Vec::new();
        let mut d = d;
        let p = d.p;
        loop {
            match d.i {
                Ifade::Dizin(n, k) => {
                    yol.push(*k);
                    d = *n;
                }
                Ifade::Alan(n, ad) => {
                    yol.push(Dugum::yeni(d.p, Ifade::Sabit(Deger::Metin(self.y.adlar[ad as usize].clone()))));
                    d = *n;
                }
                Ifade::Yerel(y) => {
                    let ad = self.kapsam.adlar.iter().find(|a| a.1 == y).map_or(0, |a| a.0);
                    yol.reverse();
                    return Ok(Hedef { kok: Kok::Yerel(y), ad, yol });
                }
                Ifade::Ad(ad) => {
                    let isim = &self.y.adlar[ad as usize];
                    if matches!(&**isim, "yaz" | "sor") {
                        return Err(Hata::yerde(p, format!("`{isim}` sistemin işlevidir, değişkene başka ad ver")));
                    }
                    if self.kapsam.islev && !(yeni && yol.is_empty()) {
                        return Err(self.dis_degisken(p, ad));
                    }
                    yol.reverse();
                    return Ok(Hedef { kok: self.ata(ad), ad, yol });
                }
                _ => return Err(Hata::yerde(esit, "Buraya değer konamaz; solda değişken olur")),
            }
        }
    }
    fn dis_degisken(&self, p: u32, ad: Ad) -> Hata {
        let ad = &self.y.adlar[ad as usize];
        Hata::yerde(p, format!("İşlev, dışarıdaki `{ad}` değişkenini okur ama değiştiremez"))
            .ipucu("Yeni değeri `döndür` ile ver, dışarıda değişkene koy")
    }

    // ---- İfadeler

    /// `a | f(b)`: `f(a, b)`. `bas`: ilk işlev parantezsiz çağrılabilir.
    fn boru(&mut self, bas: bool) -> R<Dugum> {
        self.derin()?;
        self.bas = bas;
        let mut sol = self.veya()?;
        self.bas = false;
        while self.im("|") {
            let p = self.p();
            if !matches!(self.t(), T::Ad | T::Kelime(K::Son)) {
                return self.beklenmeyen("borunun sağında işlev olur: liste | sırala");
            }
            let ad = self.y.ad_no_yer(self.kaynak, self.s[self.i].b, self.s[self.i].s);
            if self.yerel(ad).is_some() || self.y.degiskenler.contains(&ad) && !self.y.islev_mi(ad) && !self.tanimlar.contains(&ad) {
                return self.hata("Borunun sağında işlev olur, bu bir değişken");
            }
            self.ilerle();
            let mut arg = Vec::from([sol]);
            if self.im_mi("(") && !self.s[self.i].bosluk {
                self.parantezli(&mut arg)?;
            } else if self.arg_basi() {
                self.virgullu(&mut arg)?;
            }
            let blok = self.yap()?;
            let d = self.kur(p, Ifade::Cagri { ad, arg, blok })?;
            sol = self.sonek(d, false, false)?;
        }
        Ok(sol)
    }

    fn ikili(&mut self, alt: fn(&mut Self) -> R<Dugum>, imler: &[(&str, Islec)]) -> R<Dugum> {
        let mut sol = alt(self)?;
        while let T::Im(m) = self.t()
            && let Some((_, i)) = imler.iter().find(|(x, _)| x == m)
        {
            let p = self.p();
            self.ilerle();
            self.bas = false;
            let sag = alt(self)?;
            sol = self.kur(p, Ifade::Ikili(*i, Box::new(sol), Box::new(sag)))?;
        }
        Ok(sol)
    }

    fn veya(&mut self) -> R<Dugum> {
        let mut sol = self.ve()?;
        while self.kelime_mi(K::Veya) {
            let p = self.p();
            self.ilerle();
            let sag = self.ve()?;
            sol = self.kur(p, Ifade::Veya(Box::new(sol), Box::new(sag)))?;
        }
        Ok(sol)
    }
    fn ve(&mut self) -> R<Dugum> {
        let mut sol = self.degil()?;
        while self.kelime_mi(K::Ve) {
            let p = self.p();
            self.ilerle();
            let sag = self.degil()?;
            sol = self.kur(p, Ifade::Ve(Box::new(sol), Box::new(sag)))?;
        }
        Ok(sol)
    }
    fn degil(&mut self) -> R<Dugum> {
        let p = self.p();
        if self.kelime(K::Degil) {
            self.derin()?;
            let d = self.degil()?;
            return self.kur(p, Ifade::Degil(Box::new(d)));
        }
        self.kiyas()
    }
    fn kiyas(&mut self) -> R<Dugum> {
        use Islec::*;
        let d = self.ikili(
            Self::aralik,
            &[("==", Esit), ("!=", Farkli), ("<=", KucukEsit), (">=", BuyukEsit), ("<", Kucuk), (">", Buyuk)],
        )?;
        if let Ifade::Ikili(Kucuk | KucukEsit | Buyuk | BuyukEsit, a, _) = &d.i
            && let Ifade::Ikili(Kucuk | KucukEsit | Buyuk | BuyukEsit, ..) = &a.i
        {
            return Err(Hata::yerde(d.p, "Karşılaştırma zincirlenmez").ipucu("0 < x ve x < 10 biçiminde yaz"));
        }
        Ok(d)
    }
    fn aralik(&mut self) -> R<Dugum> {
        self.ikili(Self::topla, &[("..", Islec::Aralik)])
    }
    fn topla(&mut self) -> R<Dugum> {
        self.ikili(Self::carp, &[("+", Islec::Topla), ("-", Islec::Cikar)])
    }
    fn carp(&mut self) -> R<Dugum> {
        use Islec::*;
        self.ikili(Self::tekli, &[("*", Carp), ("/", Bol), ("//", TamBol), ("%", Kalan)])
    }
    fn tekli(&mut self) -> R<Dugum> {
        let p = self.p();
        if self.im("-") {
            self.derin()?;
            self.bas = false;
            let d = self.tekli()?;
            return self.kur(p, Ifade::Eksi(Box::new(d)));
        }
        let t = self.temel()?;
        let p = self.p();
        if self.im("**") {
            self.derin()?;
            self.bas = false;
            let u = self.tekli()?;
            return self.kur(p, Ifade::Ikili(Islec::Us, Box::new(t), Box::new(u)));
        }
        Ok(t)
    }

    /// Şimdiki sözcük, parantezsiz çağrının ilk değeri olabilir mi?
    fn arg_basi(&self) -> bool {
        let s = &self.s[self.i];
        s.bosluk
            && match &s.t {
                T::Ad | T::Tam(_) | T::Ondalik(_) | T::Metin(_) | T::KabukIfade(_) => true,
                T::Kelime(K::Dogru | K::Yanlis | K::Bos | K::Degil) => true,
                T::Im("[" | "{" | "(") => true,
                T::Im("-") => !self.sonraki().bosluk,
                _ => false,
            }
    }
    fn virgullu(&mut self, arg: &mut Vec<Dugum>) -> R<()> {
        loop {
            self.derin()?;
            self.bas = true;
            arg.push(self.veya()?);
            self.bas = false;
            if !self.im(",") {
                return Ok(());
            }
        }
    }
    fn parantezli(&mut self, arg: &mut Vec<Dugum>) -> R<()> {
        self.iste("(")?;
        while !self.im(")") {
            arg.push(self.boru(true)?);
            if !self.im(",") && !self.im_mi(")") {
                return self.beklenmeyen("`,` ya da `)` gerekiyordu");
            }
        }
        Ok(())
    }

    fn yap(&mut self) -> R<Option<Box<Blok>>> {
        if !self.kelime(K::Yap) {
            return Ok(None);
        }
        let mut param = Vec::new();
        let ilk = self.kapsam.adlar.len();
        if self.im("|") {
            while !self.im("|") {
                let ad = self.ad_iste("blok değişkeni gerekiyordu: yap |x| ... son")?;
                param.push(self.yeni_yer(ad));
                if !self.im(",") && !self.im_mi("|") {
                    return self.beklenmeyen("`,` ya da `|` gerekiyordu");
                }
            }
        }
        let n = param.len();
        self.kapsam.blok += 1;
        let govde = self.blok_son("yap")?;
        self.kapsam.blok -= 1;
        self.kapsam.adlar.drain(ilk..ilk + n);
        Ok(Some(Box::new(Blok { param, govde })))
    }

    fn temel(&mut self) -> R<Dugum> {
        let bas = core::mem::take(&mut self.bas);
        let p = self.p();
        let i = match self.t().clone() {
            T::Tam(n) => Ifade::Sabit(Deger::Tam(n)),
            T::Ondalik(f) => Ifade::Sabit(Deger::Ondalik(f)),
            T::Kelime(K::Dogru) => Ifade::Sabit(Deger::Mantik(true)),
            T::Kelime(K::Yanlis) => Ifade::Sabit(Deger::Mantik(false)),
            T::Kelime(K::Bos) => Ifade::Sabit(Deger::Bos),
            T::Metin(m) => match &m[..] {
                [MB::Yazi(y)] => Ifade::Sabit(Deger::metin(y.as_str())),
                _ => Ifade::Metin(self.bolumler(m)?),
            },
            T::Kabuk(m) => Ifade::Kabuk(self.bolumler(m)?, false),
            T::KabukIfade(m) => Ifade::Kabuk(self.bolumler(m)?, true),
            T::Im("(") => {
                self.ilerle();
                let d = self.boru(true)?;
                if self.im_mi(",") {
                    return Err(Hata::yerde(p, "Parantezin içinde virgül var")
                        .ipucu("Çağrıda işlev adıyla `(` arasına boşluk koyma; liste için [ ] kullan"));
                }
                self.iste(")")?;
                return self.sonek(d, false, false);
            }
            T::Im("[") => {
                self.ilerle();
                let mut v = Vec::new();
                while !self.im("]") {
                    v.push(self.boru(true)?);
                    if !self.im(",") && !self.im_mi("]") {
                        return self.beklenmeyen("`,` ya da `]` gerekiyordu");
                    }
                }
                let d = self.kur(p, Ifade::Liste(v))?;
                return self.sonek(d, false, false);
            }
            T::Im("{") => {
                self.ilerle();
                let mut v = Vec::new();
                while !self.im("}") {
                    // `{ad: 5}` ile `{"ad": 5}` aynıdır.
                    let k = if matches!(self.t(), T::Ad | T::Kelime(_)) && matches!(self.sonraki().t, T::Im(":")) {
                        let k = Dugum::yeni(self.p(), Ifade::Sabit(Deger::metin(self.yazi())));
                        self.ilerle();
                        k
                    } else {
                        self.veya()?
                    };
                    self.iste(":")?;
                    v.push((k, self.boru(true)?));
                    if !self.im(",") && !self.im_mi("}") {
                        return self.beklenmeyen("`,` ya da `}` gerekiyordu");
                    }
                }
                let d = self.kur(p, Ifade::Sozluk(v))?;
                return self.sonek(d, false, false);
            }
            T::Ad => return self.ad(p, bas),
            T::Kelime(K::Son) if self.kapsam.blok + self.kapsam.dongu == 0 => {
                return self.hata("Fazladan `son`: kapatacağı bir blok yok");
            }
            _ => return self.beklenmeyen("değer gerekiyordu"),
        };
        self.ilerle();
        let d = self.kur(p, i)?;
        self.sonek(d, bas, false)
    }

    fn ad(&mut self, p: u32, bas: bool) -> R<Dugum> {
        let ad = self.y.ad_no_yer(self.kaynak, self.s[self.i].b, self.s[self.i].s);
        let var = self.degisken(ad);
        let s = self.sonraki().clone();
        let cagri = matches!(s.t, T::Im("(")) && !s.bosluk;
        if !var && !matches!(s.t, T::Im("=")) {
            self.yanlis_sozcuk()?;
        }
        self.ilerle();
        let mut arg = Vec::new();
        if cagri {
            self.parantezli(&mut arg)?;
        } else if var {
            let i = self.yerel(ad).map_or(Ifade::Ad(ad), Ifade::Yerel);
            let d = self.kur(p, i)?;
            return self.sonek(d, bas, true);
        } else if bas && self.arg_basi() {
            self.virgullu(&mut arg)?;
        } else if !self.kelime_mi(K::Yap) {
            let d = self.kur(p, Ifade::Ad(ad))?;
            return self.sonek(d, bas, false);
        }
        let blok = self.yap()?;
        let d = self.kur(p, Ifade::Cagri { ad, arg, blok })?;
        self.sonek(d, false, false)
    }

    /// `.ad`, `.ad(...)`, `[i]` ekleri.
    fn sonek(&mut self, mut d: Dugum, komut: bool, degisken: bool) -> R<Dugum> {
        loop {
            let p = self.p();
            if self.im_mi("[") && (!self.s[self.i].bosluk || degisken) {
                self.ilerle();
                let k = self.boru(false)?;
                self.iste("]")?;
                d = self.kur(p, Ifade::Dizin(Box::new(d), Box::new(k)))?;
                continue;
            }
            if !self.im(".") {
                return Ok(d);
            }
            let p = self.p();
            let ad = self.ad_iste("noktadan sonra ad gerekiyordu")?;
            let mut arg = Vec::new();
            let mut var = false;
            if self.im_mi("(") && !self.s[self.i].bosluk {
                self.parantezli(&mut arg)?;
                var = true;
            } else if komut && self.arg_basi() && !matches!(self.t(), T::Im("-" | "(")) {
                self.virgullu(&mut arg)?;
                var = true;
            }
            let blok = self.yap()?;
            let isim = self.y.adlar[ad as usize].clone();
            let ekle = &*isim == "ekle";
            if (ekle || &*isim == "çıkar") && blok.is_none() && self.degisken_mi(&d) {
                let hedef = Box::new(self.hedef(d, p, false)?);
                d = self.kur(p, Ifade::Degistir { hedef, ekle, arg })?;
            } else if var || blok.is_some() {
                arg.insert(0, d);
                d = self.kur(p, Ifade::Cagri { ad, arg, blok })?;
            } else {
                d = self.kur(p, Ifade::Alan(Box::new(d), ad))?;
            }
        }
    }
    /// Yerinde değiştirilebilir mi: değişken ya da onun bir parçası.
    fn degisken_mi(&self, d: &Dugum) -> bool {
        let mut d = d;
        loop {
            match &d.i {
                Ifade::Yerel(_) => return true,
                Ifade::Ad(a) => return self.y.degiskenler.contains(a),
                Ifade::Alan(n, _) | Ifade::Dizin(n, _) => d = n,
                _ => return false,
            }
        }
    }

    fn bolumler(&mut self, m: Vec<MB>) -> R<Vec<Bolum>> {
        self.derin()?;
        let mut out = Vec::new();
        for b in m {
            out.push(match b {
                MB::Yazi(y) => Bolum::Yazi(y.as_str().into()),
                MB::Ifade(b, s) => {
                    let k = &self.y.kaynaklar[self.kaynak];
                    let (metin, taban) = (k.metin.clone(), k.taban);
                    let yeni = sozcuk::ayir(&metin, b, s, taban)?;
                    let eski = (core::mem::replace(&mut self.s, yeni), core::mem::take(&mut self.i));
                    let d = self.boru(true).map_err(|h| Hata { eksik: false, ..h })?;
                    if !matches!(self.t(), T::Satir | T::Bitti) {
                        return self.beklenmeyen("`}` gerekiyordu");
                    }
                    (self.s, self.i) = eski;
                    Bolum::Deger(d)
                }
            });
        }
        Ok(out)
    }
}
