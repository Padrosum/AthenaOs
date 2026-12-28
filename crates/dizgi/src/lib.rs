//! Yumuşak kenarlı yazı. Metni şekillendirir (Arap harflerinin bitişmesi, harekelerin yeri), satırlara
//! böler ve nokta nokta koyuluk verir. Ekranı ve renkleri bilmez.
//!
//! Bir metin tek yazıyla dizilir: içinde Arap harfi varsa sağdan sola Amiri Quran, yoksa soldan sağa
//! Amiri. İki yazı aynı metinde karışmaz.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use ab_glyph_rasterizer::{Point, Rasterizer, point};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use rustybuzz::{Direction, Face, UnicodeBuffer};

static ARAP: &[u8] = include_bytes!("../font/AmiriQuran.ttf");
static LATIN: &[u8] = include_bytes!("../font/AmiriLatin.ttf");

/// Koyuluk basamağı: 0 boş, `DOLU` bütünüyle yazı.
pub const DOLU: u8 = 15;
/// Harf boyu sınırları, nokta.
pub const BOYLAR: core::ops::RangeInclusive<usize> = 8..=96;
/// Ayet sonu gülü; önündeki sözcükten ayrılıp satır başına düşmez.
pub const AYET_SONU: char = '\u{6DD}';
/// Saklanan harf noktalarının üst sınırı, bayt.
const SAKLA: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hiza {
    /// Latin sola, Arapça sağa; Arapçada son satır dışındakiler iki yana yaslanır.
    Dogal,
    Orta,
}

/// Dizilmiş metin: `en * boy` nokta, her biri 0..=`DOLU`.
pub struct Blok {
    pub en: usize,
    pub boy: usize,
    pub px: Vec<u8>,
}

/// Bir harfin noktaları; `x`, `y` kalemin yerine göre sol üst köşesi.
struct Harf {
    x: i32,
    y: i32,
    en: usize,
    px: Vec<u8>,
}

struct Yuz {
    face: Face<'static>,
    arap: bool,
    /// Satırın üstünden taban çizgisine ve satırdan satıra uzaklık, harf boyunun binde biri.
    ust: usize,
    ara: usize,
    /// Son satırın altına, sarkan harekeler için eklenen pay.
    kuyruk: usize,
}

pub struct Dizgi {
    yuz: [Yuz; 2],
    harf: BTreeMap<(bool, u16, usize, i32), Harf>,
    dolu: usize,
}

/// Bir parça metnin şekillenmiş hâli; uzunluklar yazı tipinin biriminde.
struct Dizi {
    /// harf, x, y (yukarı artar), ilerleme, genişleyebilen boşluk mu
    harfler: Vec<(u16, i32, i32, i32, bool)>,
    en: i32,
}

pub fn arap_mi(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{600}'..='\u{6FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}'))
}

/// Kendi başına satır başına düşmemesi gereken işaret: hareke, durak imi, ayet sonu.
fn yapisik(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6ED}') && c != '\u{6E9}' && c != '\u{6DE}'
}

/// Satırın bölünebileceği parçalar: boşluktan sonra yapışık im geliyorsa bölünmez.
fn parcalar(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut bas = 0;
    for (i, _) in s.match_indices(' ') {
        if s[i + 1..].chars().next().is_none_or(yapisik) {
            continue;
        }
        if i > bas {
            out.push(&s[bas..i]);
        }
        bas = i + 1;
    }
    let son = s[bas..].trim_end();
    if !son.is_empty() {
        out.push(son);
    }
    out
}

/// Baştaki Arap rakamlarının boyu, bayt.
fn rakam(s: &str) -> usize {
    s.find(|c| !matches!(c, '٠'..='٩')).unwrap_or(s.len())
}

impl Yuz {
    fn new(veri: &'static [u8], arap: bool, [ust, ara, kuyruk]: [usize; 3]) -> Self {
        Self { face: Face::from_slice(veri, 0).expect("gömülü yazı tipi"), arap, ust, ara, kuyruk }
    }

    fn sekillendir(&self, s: &str) -> Dizi {
        // Ayet sonu gülü rakamlarını ancak soldan sağa dizilince içine alır. Hep satırın sonundadır.
        let Some((once, no)) = s.split_once(AYET_SONU) else {
            return self.yonlu(s, if self.arap { Direction::RightToLeft } else { Direction::LeftToRight });
        };
        let mut d = self.yonlu(&s[once.len()..s.len() - no.len() + rakam(no)], Direction::LeftToRight);
        let gerisi = self.yonlu(once, Direction::RightToLeft);
        d.en += gerisi.en;
        d.harfler.extend(gerisi.harfler);
        d
    }

    fn yonlu(&self, s: &str, yon: Direction) -> Dizi {
        let mut b = UnicodeBuffer::new();
        b.push_str(s);
        b.set_direction(yon);
        b.guess_segment_properties();
        let g = rustybuzz::shape(&self.face, &[], b);
        let bosluk = |k: u32| {
            let mut c = s[k as usize..].chars();
            c.next() == Some(' ') && !c.next().is_some_and(yapisik)
        };
        let harfler: Vec<_> = g.glyph_infos().iter().zip(g.glyph_positions())
            .map(|(i, p)| (i.glyph_id as u16, p.x_offset, p.y_offset, p.x_advance, bosluk(i.cluster)))
            .collect();
        let en = harfler.iter().map(|h| h.3).sum();
        Dizi { harfler, en }
    }
}

/// Harfin çizgilerini noktalara çevirir; `None`: boş harf (boşluk).
fn noktala(face: &Face, id: u16, boy: usize, kayma: i32) -> Option<Harf> {
    struct Kalem {
        r: Rasterizer,
        olcek: f32,
        x: f32,
        y: f32,
        bas: Point,
        yer: Point,
    }
    impl Kalem {
        fn p(&self, x: f32, y: f32) -> Point {
            point(x * self.olcek + self.x, self.y - y * self.olcek)
        }
    }
    impl OutlineBuilder for Kalem {
        fn move_to(&mut self, x: f32, y: f32) {
            self.yer = self.p(x, y);
            self.bas = self.yer;
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let p = self.p(x, y);
            self.r.draw_line(self.yer, p);
            self.yer = p;
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let (a, p) = (self.p(x1, y1), self.p(x, y));
            self.r.draw_quad(self.yer, a, p);
            self.yer = p;
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (a, b, p) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
            self.r.draw_cubic(self.yer, a, b, p);
            self.yer = p;
        }
        fn close(&mut self) {
            self.r.draw_line(self.yer, self.bas);
            self.yer = self.bas;
        }
    }
    let k = face.glyph_bounding_box(GlyphId(id))?;
    let (boy, birim) = (boy as i32, face.units_per_em());
    let sol = (k.x_min as i32 * boy).div_euclid(birim) - 1;
    let ust = (-(k.y_max as i32) * boy).div_euclid(birim) - 1;
    let en = ((k.x_max as i32 * boy).div_euclid(birim) + 3 - sol) as usize;
    let yuk = ((-(k.y_min as i32) * boy).div_euclid(birim) + 2 - ust) as usize;
    let sifir = point(0.0, 0.0);
    let mut c = Kalem {
        r: Rasterizer::new(en, yuk),
        olcek: boy as f32 / birim as f32,
        x: -sol as f32 + kayma as f32 / 4.0,
        y: -ust as f32,
        bas: sifir,
        yer: sifir,
    };
    face.outline_glyph(GlyphId(id), &mut c)?;
    let mut px = vec![0; en * yuk];
    c.r.for_each_pixel(|i, v| px[i] = (v * 255.0 + 0.5) as u8);
    Some(Harf { x: sol, y: ust, en, px })
}

impl Default for Dizgi {
    fn default() -> Self {
        Self::new()
    }
}

impl Dizgi {
    pub fn new() -> Self {
        Self {
            yuz: [Yuz::new(LATIN, false, [1000, 1350, 0]), Yuz::new(ARAP, true, [1980, 2380, 280])],
            harf: BTreeMap::new(),
            dolu: 0,
        }
    }

    /// `s`yi `en` noktaya sığan satırlara dizer. Satıra sığmayan tek sözcük kenardan kesilir.
    pub fn diz(&mut self, s: &str, en: usize, boy: usize, hiza: Hiza) -> Blok {
        let en = en.max(1);
        let boy = boy.clamp(*BOYLAR.start(), *BOYLAR.end());
        let arap = arap_mi(s);
        let y = &self.yuz[arap as usize];
        let birim = y.face.units_per_em();
        let sigan = (en as i64 * birim as i64 / boy as i64) as i32;
        // Satırlar
        let bosluk = y.sekillendir(" ").en;
        let mut satirlar: Vec<(Dizi, bool)> = Vec::new();
        for paragraf in s.split('\n') {
            let (mut satir, mut uzun) = (String::new(), 0);
            for p in parcalar(paragraf) {
                let n = y.sekillendir(p).en;
                if !satir.is_empty() && uzun + bosluk + n > sigan {
                    satirlar.push((y.sekillendir(&satir), false));
                    satir.clear();
                    uzun = 0;
                }
                if !satir.is_empty() {
                    satir.push(' ');
                    uzun += bosluk;
                }
                satir.push_str(p);
                uzun += n;
            }
            satirlar.push((y.sekillendir(&satir), true));
        }
        let ara = y.ara * boy / 1000;
        let ust = y.ust * boy / 1000;
        let yuk = ara * satirlar.len() + y.kuyruk * boy / 1000;
        let mut px = vec![0u8; en * yuk];
        // Çeyrek noktalık yer: harfler tam noktaya yuvarlanırsa Arapça bağlar kopar.
        let ceyrek = |v: i64| (v * boy as i64 * 4).div_euclid(birim as i64) as i32;
        for (n, (d, son)) in satirlar.iter().enumerate() {
            let bos = (sigan - d.en).max(0) as i64;
            let yer = d.harfler.iter().filter(|h| h.4).count() as i64;
            let yasla = arap && hiza == Hiza::Dogal && !son && yer > 0;
            let mut x = match hiza {
                Hiza::Orta => bos / 2,
                Hiza::Dogal if arap && !yasla => (sigan - d.en) as i64,
                Hiza::Dogal => 0,
            };
            let mut gecen = 0;
            for &(id, dx, dy, ilerle, genis) in &d.harfler {
                let q = ceyrek(x + dx as i64);
                let taban = (n * ara + ust) as i32 - (dy * boy as i32 + birim / 2).div_euclid(birim);
                self.koy(arap, id, boy, q, taban, &mut px, en);
                x += ilerle as i64;
                if yasla && genis {
                    gecen += 1;
                    x += bos * gecen / yer - bos * (gecen - 1) / yer;
                }
            }
        }
        for p in &mut px {
            *p = ((*p as u32 * DOLU as u32 + 127) / 255) as u8;
        }
        Blok { en, boy: yuk, px }
    }

    /// Harfi satır noktalarına ekler; `q` kalemin yatay yeri, çeyrek nokta.
    #[allow(clippy::too_many_arguments)]
    fn koy(&mut self, arap: bool, id: u16, boy: usize, q: i32, taban: i32, px: &mut [u8], en: usize) {
        let (kx, kayma) = (q.div_euclid(4), q.rem_euclid(4));
        let ad = (arap, id, boy, kayma);
        if !self.harf.contains_key(&ad) {
            let h = noktala(&self.yuz[arap as usize].face, id, boy, kayma)
                .unwrap_or(Harf { x: 0, y: 0, en: 1, px: Vec::new() });
            if self.dolu + h.px.len() > SAKLA {
                self.harf.clear();
                self.dolu = 0;
            }
            self.dolu += h.px.len();
            self.harf.insert(ad, h);
        }
        let h = &self.harf[&ad];
        for (j, satir) in h.px.chunks_exact(h.en).enumerate() {
            let Some(hedef) = usize::try_from(taban + h.y + j as i32).ok()
                .and_then(|y| px.chunks_exact_mut(en).nth(y)) else { continue };
            for (i, v) in satir.iter().enumerate().filter(|v| *v.1 != 0) {
                if let Some(p) = usize::try_from(kx + h.x + i as i32).ok().and_then(|x| hedef.get_mut(x)) {
                    *p = p.saturating_add(*v);
                }
            }
        }
    }
}
