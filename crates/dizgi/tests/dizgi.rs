use dizgi::*;

const BESMELE: &str = "بِسْمِ ٱللَّهِ ٱلرَّحْمَـٰنِ ٱلرَّحِيمِ";

fn murekkep(b: &Blok, x: std::ops::Range<usize>) -> usize {
    b.px.chunks_exact(b.en).map(|s| s[x.clone()].iter().filter(|p| **p > 7).count()).sum()
}

#[test]
fn arapca_saga_latin_sola_yaslanir() {
    let mut d = Dizgi::new();
    let a = d.diz(BESMELE, 600, 24, Hiza::Dogal);
    assert_eq!((murekkep(&a, 0..200), a.px.len()), (0, a.en * a.boy));
    assert!(murekkep(&a, 400..600) > 200);
    let l = d.diz("Hidayet eyle bizi doğru yola", 600, 18, Hiza::Dogal);
    assert!(murekkep(&l, 0..200) > 200);
    assert_eq!(murekkep(&l, 400..600), 0);
    let o = d.diz(BESMELE, 600, 24, Hiza::Orta);
    let (sol, sag) = (murekkep(&o, 0..300), murekkep(&o, 300..600));
    assert!(sol > 100 && sag > 100 && murekkep(&o, 0..100) == 0);
}

#[test]
fn uzun_metin_satirlara_bolunur() {
    let mut d = Dizgi::new();
    let s = "Sade sana ederiz kulluğu, ibadeti ve sade senden dileriz avni, inayeti yarab!";
    let bir = d.diz(s, 2000, 18, Hiza::Dogal);
    let cok = d.diz(s, 200, 18, Hiza::Dogal);
    assert!(cok.boy >= 3 * bir.boy);
    // Son satır dışında Arapça satır iki kenara da değer.
    let a = d.diz(&[BESMELE; 6].join(" "), 400, 24, Hiza::Dogal);
    let satir = d.diz(BESMELE, 2000, 24, Hiza::Dogal).boy;
    let ilk = Blok { en: a.en, boy: satir, px: a.px[..satir * a.en].to_vec() };
    assert!(murekkep(&ilk, 0..12) > 0 && murekkep(&ilk, 388..400) > 0);
}

#[test]
fn bos_ve_asiri_girdi_cokmez() {
    let mut d = Dizgi::new();
    for (s, en, boy) in [("", 100, 16), (" ", 1, 16), ("\n\n", 0, 0), ("a", 0, 500), ("uzunbirsözcük", 3, 96), (BESMELE, 5, 96), ("\u{6DD}", 40, 30), ("漢字 ☃", 80, 20)] {
        let b = d.diz(s, en, boy, Hiza::Dogal);
        assert_eq!(b.px.len(), b.en * b.boy);
        assert!(b.px.iter().all(|p| *p <= DOLU));
    }
}

/// `RESIM=dosya.pgm cargo test -p dizgi --test dizgi resim -- --ignored`: gözle bakmak için.
#[test]
#[ignore]
fn resim() {
    let mut d = Dizgi::new();
    let en = 600;
    let metin = std::fs::read_to_string(std::env::var("METIN").unwrap()).unwrap();
    let mut px = Vec::new();
    let t = std::time::Instant::now();
    for s in metin.lines() {
        px.extend(d.diz(s, en, if arap_mi(s) { 30 } else { 18 }, Hiza::Dogal).px);
    }
    eprintln!("{:?}", t.elapsed());
    let mut f = format!("P5\n{en} {}\n255\n", px.len() / en).into_bytes();
    f.extend(px.iter().map(|p| 255 - p * 17));
    std::fs::write(std::env::var("RESIM").unwrap(), f).unwrap();
}

/// Üstteki durak imi ve alttaki hareke bloğun kenarında kesilmez.
#[test]
fn hareke_ve_duraklar_kirpilmaz() {
    let mut d = Dizgi::new();
    for s in ["بِٱلْقِسْطِ ۚ لَآ إِلَـٰهَ", "مِن شَرِّ ٱلنَّاسِ ۝٢٥٥", "ٱلْغَىِّ ۚ فَمَن", "بِهِۦٓ ۗ"] {
        for boy in [20, 30, 60] {
            let b = d.diz(s, 900, boy, Hiza::Dogal);
            let bos = |y: usize| b.px[y * b.en..][..b.en].iter().all(|p| *p == 0);
            assert!(bos(0) && bos(b.boy - 1), "{s} {boy}");
        }
    }
}
