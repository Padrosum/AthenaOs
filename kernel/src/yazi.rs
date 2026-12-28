//! `GrText`: yumuşak kenarlı yazıyı pencereye çizer. Dizilen metinler saklanır; kaydırırken yalnız
//! yerleri değişir.
use crate::gfx::{self, Layer, TRANSPARENT};
use crate::global::Global;
use alloc::string::String;
use alloc::vec::Vec;
use dizgi::{Blok, Dizgi, Hiza};

/// Saklanan metinlerin üst sınırı, nokta. Ekranı birkaç kez doldurur.
const SAKLA: usize = 8 << 20;

struct Dizilmis {
    metin: String,
    en: usize,
    boy: usize,
    orta: bool,
    blok: Blok,
}

static DIZGI: Global<Option<Dizgi>> = Global::new(None);
/// En son kullanılan sonda.
static HAZIR: Global<Vec<Dizilmis>> = Global::new(Vec::new());

/// `yer`: x, y, en, harf boyu. Dönen: metnin yüksekliği. Renk saydamsa yalnız ölçer.
pub fn ciz(l: &mut Layer, yer: [i64; 4], s: &str, renk: u8, orta: bool) -> usize {
    let [x, y, en, boy] = yer;
    let en = en.clamp(1, gfx::w() as i64) as usize;
    let boy = boy.clamp(*dizgi::BOYLAR.start() as i64, *dizgi::BOYLAR.end() as i64) as usize;
    let hazir = HAZIR.get();
    let d = match hazir.iter().position(|d| (d.en, d.boy, d.orta) == (en, boy, orta) && d.metin == s) {
        Some(i) => hazir.remove(i),
        None => {
            let hiza = if orta { Hiza::Orta } else { Hiza::Dogal };
            let blok = DIZGI.get().get_or_insert_with(Dizgi::new).diz(s, en, boy, hiza);
            let mut dolu = blok.px.len() + hazir.iter().map(|d| d.blok.px.len()).sum::<usize>();
            while dolu > SAKLA && !hazir.is_empty() {
                dolu -= hazir.remove(0).blok.px.len();
            }
            Dizilmis { metin: s.into(), en, boy, orta, blok }
        }
    };
    let yuk = d.blok.boy;
    bas(l, x, y, &d.blok, renk);
    hazir.push(d);
    yuk
}

/// `ciz` gibi, ama metin saklanmaz.
pub fn gizli(l: &mut Layer, yer: [i64; 4], s: &str, renk: u8, orta: bool) -> usize {
    let [x, y, en, boy] = yer;
    let en = en.clamp(1, gfx::w() as i64) as usize;
    let hiza = if orta { Hiza::Orta } else { Hiza::Dogal };
    let b = DIZGI.get().get_or_insert_with(Dizgi::new).diz(s, en, boy as usize, hiza);
    bas(l, x, y, &b, renk);
    b.boy
}

fn bas(l: &mut Layer, x: i64, y: i64, b: &Blok, renk: u8) {
    if renk == TRANSPARENT {
        return;
    }
    for (j, satir) in b.px.chunks_exact(b.en).enumerate() {
        let y = y.saturating_add(j as i64);
        if !(0..gfx::h() as i64).contains(&y) {
            continue;
        }
        for (i, p) in satir.iter().enumerate().filter(|p| *p.1 != 0) {
            // Gölgeli zeminde harfin soluk kenarı zeminden açık kalmasın.
            let (x, t) = (x.saturating_add(i as i64), gfx::ton(renk, *p));
            if !gfx::ton_koyu(l.peek(x, y), t) {
                l.plot(x, y, t);
            }
        }
    }
}
