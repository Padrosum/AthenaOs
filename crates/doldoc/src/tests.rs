use super::*;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

fn row_str(row: &[Cell]) -> String {
    row.iter().map(|c| c.ch).collect()
}

fn layout_lines(l: &Layout) -> Vec<String> {
    l.rows().map(row_str).collect()
}

#[test]
fn renk_ve_alti_cizili() {
    let doc = Doc::parse("a$FG,4$b$BG,14$c$UL,1$d$UL,0$e$FG$$BG$f");
    let l = doc.layout(80);
    assert_eq!(l.len(), 1);
    let r = &l[0];
    assert_eq!(row_str(r), "abcdef");
    assert_eq!((r[0].fg, r[0].bg, r[0].underline), (DEFAULT_FG, DEFAULT_BG, false));
    assert_eq!((r[1].fg, r[1].bg, r[1].underline), (4, DEFAULT_BG, false));
    assert_eq!((r[2].fg, r[2].bg, r[2].underline), (4, 14, false));
    assert_eq!((r[3].fg, r[3].bg, r[3].underline), (4, 14, true));
    assert_eq!((r[4].fg, r[4].bg, r[4].underline), (4, 14, false));
    assert_eq!((r[5].fg, r[5].bg, r[5].underline), (DEFAULT_FG, DEFAULT_BG, false));

    let custom = Colors { fg: 15, bg: 0, ..Colors::DEFAULT };
    let l2 = doc.layout_with(80, &custom);
    assert_eq!((l2[0][0].fg, l2[0][0].bg), (15, 0));
    assert_eq!((l2[0][1].fg, l2[0][1].bg), (4, 0));
    assert_eq!((l2[0][5].fg, l2[0][5].bg), (15, 0));
}

#[test]
fn girinti_ve_sinirlama() {
    let doc = Doc::parse("a\n$ID,2$\nb\n$ID,4$\nc\n$ID,-10$\nd\ne$ID,2$f\ng");
    assert_eq!(layout_lines(&doc.layout(80)), vec!["a", "  b", "      c", "d", "ef", "  g"]);

    // Aşırı girinti: metne her zaman yer kalır.
    let deep = Doc::parse("$ID,500$\nmerhaba dünya");
    for w in [1, 20, 80] {
        let l = deep.layout(w);
        assert!(!l.is_empty());
        for r in l.rows() {
            assert!(r.len() <= w);
        }
        assert!(l.find("merhaba", 0).is_some());
    }
    // Genişlik 1'de girinti 0'a iner.
    let l1 = deep.layout(1);
    assert_eq!(row_str(&l1[0]), "m");
    // Genişlik 20'de en az 10 sütun metne kalır.
    let l20 = deep.layout(20);
    assert!(l20[0].iter().take_while(|c| c.ch == ' ').count() <= 10);
}

#[test]
fn holyc_renklendirme_ve_kaydirmasiz() {
    let src = "$HL,1$\nI64 x = 42; // yorum\n/* acik\nkapali */ #define A \"$$FG,4$$\"\n$HL,0$\nnormal metin";
    let doc = Doc::parse(src);
    let l = doc.layout(80);
    assert_eq!(l.len(), 4);
    assert_eq!(row_str(&l[0]), "I64 x = 42; // yorum");
    assert_eq!(l[0][0].fg, HL_TYPE); // I64
    assert_eq!(l[0][8].fg, HL_NUMBER); // 42
    assert_eq!(l[0][12].fg, HL_COMMENT); // //
    assert_eq!(l[1][0].fg, HL_COMMENT); // /* acik
    assert_eq!(l[2][0].fg, HL_COMMENT); // kapali */
    assert_eq!(l[2][10].fg, HL_DIRECTIVE); // #define
    assert_eq!(row_str(&l[2]), "kapali */ #define A \"$FG,4$\"");
    assert_eq!(l[2][20].fg, HL_TEXT); // "$FG,4$"

    // `$HL` içinde sözcük kaydırma yok: doğrudan 10'luk parçalara bölünür.
    let hl_wrap = Doc::parse("$ID,2$\n$HL,1$\nabcd efgh ijkl\n$HL,0$");
    let l10 = hl_wrap.layout(10); // avail = 8? clamp: width=10 -> min_room=5, max_indent=5 -> indent=2, avail=8
    assert_eq!(layout_lines(&l10), vec!["  abcd efg", "  h ijkl"]);
}

#[test]
fn ortalanmis_baslik() {
    let doc = Doc::parse("$FG,4$$TX+CX,\"Başlık\"$$FG$\nönce$TX+CX,\"Orta\"$sonra");
    let l = doc.layout(20);
    assert_eq!(l.len(), 4);
    // "Başlık" 6 karakter -> (20 - 6) / 2 = 7 boşluk.
    assert_eq!(row_str(&l[0]), "       Başlık");
    assert_eq!(l[0][7].fg, 4);
    assert_eq!(row_str(&l[1]), "önce");
    assert_eq!(row_str(&l[2]), "        Orta");
    assert_eq!(l[2][8].fg, DEFAULT_FG);
    assert_eq!(row_str(&l[3]), "sonra");

    // Dar pencerede taşmaz.
    let l1 = doc.layout(1);
    assert!(l1.rows().all(|r| r.len() <= 1));
}

#[test]
fn baglantilar_dugme_makro_ve_gorunum() {
    let src = concat!(
        "$LK,\"Ders\",A=\"FI:/Doc/Ders1.DD\"$ ",
        "$LK,\"Bölüm\",A=\"FI:/Doc/X.DD,giris\"$ ",
        "$LK,\"Yılan\",A=\"FA:/Demo/Yilan.HC\"$ ",
        "$BT,\"Çalıştır\",LM=\"I64 a=1;\\nPrint(\\\"hi\\\");\"$ ",
        "$MA,\"Koş\",LM=\"Beep;\"$"
    );
    let mut doc = Doc::parse(src);
    assert_eq!(doc.item_count(), 5);

    let l = doc.layout(80);
    assert_eq!(row_str(&l[0]), "Ders Bölüm Yılan [Çalıştır] Koş");

    // Fare tıklaması.
    assert_eq!(l.item_at(0, 0), Some(0));
    assert_eq!(l.item_at(0, 4), None); // boşluk
    assert_eq!(l.item_at(0, 5), Some(1));
    assert_eq!(l.item_at(0, 17), Some(3)); // '[' düğme parçası
    assert_eq!(l.item_at(0, 26), Some(3)); // ']' düğme parçası
    assert_eq!(l.item_at(0, 28), Some(4)); // makro
    assert_eq!(l.item_at(9, 9), None);

    // Düğme bağlantıdan farklı görünür; makro bağlantı gibi görünür.
    let link_cell = l[0][0];
    let btn_cell = l[0][18];
    let macro_cell = l[0][28];
    assert!(link_cell.underline);
    assert_eq!((link_cell.fg, link_cell.bg), (LINK_FG, DEFAULT_BG));
    assert!(!btn_cell.underline);
    assert_eq!((btn_cell.fg, btn_cell.bg), (BUTTON_FG, BUTTON_BG));
    assert_ne!((btn_cell.fg, btn_cell.bg, btn_cell.underline), (link_cell.fg, link_cell.bg, link_cell.underline));
    assert_eq!((macro_cell.fg, macro_cell.bg, macro_cell.underline), (link_cell.fg, link_cell.bg, link_cell.underline));

    // Etkinleştirme.
    assert_eq!(
        doc.activate(0),
        Some(Action::OpenDoc { path: "/Doc/Ders1.DD".into(), anchor: None })
    );
    assert_eq!(
        doc.activate(1),
        Some(Action::OpenDoc { path: "/Doc/X.DD".into(), anchor: Some("giris".into()) })
    );
    assert_eq!(doc.activate(2), Some(Action::EditFile("/Demo/Yilan.HC".into())));
    assert_eq!(doc.activate(3), Some(Action::Run("I64 a=1;\nPrint(\"hi\");".into())));
    assert_eq!(doc.activate(4), Some(Action::Run("Beep;".into())));
    assert_eq!(doc.activate(5), None);
}

#[test]
fn kacislar() {
    let src = "Fiyat $$5\n$BT,\"A\\\"B\\\\C$$D\",LM=\"x=\\\"$$1\\\\n\\\";\\ny=2;\"$\n$TX+CX,\"Tırnak: \\\"$$\\\"\"$";
    let mut doc = Doc::parse(src);
    assert_eq!(doc.plain_text(), "Fiyat $5\n[A\"B\\C$D]\nTırnak: \"$\"");
    assert_eq!(doc.activate(0), Some(Action::Run("x=\"$1\\n\";\ny=2;".into())));
}

#[test]
fn bozuk_kodlar_metin_kalir() {
    let cases = [
        "$FG,23$a",
        "$FG,-1$a",
        "$FG,abc$a",
        "$FG,$a",
        "$BG,99$a",
        "$UL$a",
        "$UL,2$a",
        "$HL$a",
        "$HL,9$a",
        "$ID$a",
        "$ID,abc$a",
        "$ID,999999999999999999999999$a",
        "$TX,\"eksik\"$",
        "$TX+CX,\"kapanmayan$",
        "$TX+CX,\"a\"fazla$",
        "$LK,\"\",A=\"FI:/a.DD\"$",
        "$LK,\"a\",A=\"HTTP:x\"$",
        "$LK,\"a\",A=\"FI:\"$",
        "$LK,\"a\",A=\"FA:\"$",
        "$LK,\"a\",A=\"FI:/a.DD,\"$",
        "$BT,\"a\",X=\"1\"$",
        "$BT,\"a\\q\",LM=\"1\"$",
        "$BT,\"tek$dolar\",LM=\"1\"$",
        "$MA,\"\",LM=\"1\"$",
        "$TR+XX,\"a\"$",
        "$BILINMEYEN,1$",
        "yarım $FG,4\nsonraki",
    ];
    for c in cases {
        let doc = Doc::parse(c);
        assert_eq!(doc.item_count(), 0, "bozuk kod öğe üretmemeli: {c}");
        assert_eq!(doc.plain_text(), c, "bozuk kod metin kalmalı: {c}");
    }

    // Düz `$5` ardından gelen geçerli `$FG,4$` bozulmaz.
    let doc = Doc::parse("fiyat $5 ve $FG,4$kırmızı$FG$");
    let l = doc.layout(80);
    assert_eq!(row_str(&l[0]), "fiyat $5 ve kırmızı");
    assert_eq!(l[0][12].fg, 4);
}

#[test]
fn kaydirma_genislikleri() {
    let doc = Doc::parse("bir iki üç dört\n\n$ID,2$\nçokuzunbirsözcük\n$ID,-2$\na   b");

    // Genişlik 0: panik yok, boş yerleşim.
    assert!(doc.layout(0).is_empty());

    // Genişlik 80: tek satıra sığar, boşluklar ve boş satır korunur.
    assert_eq!(
        layout_lines(&doc.layout(80)),
        vec!["bir iki üç dört", "", "  çokuzunbirsözcük", "a   b"]
    );

    // Genişlik 20: girinti korunur, uzun sözcük bölünür.
    let wrap = Doc::parse("$ID,2$\nmerhaba güzel dünya\nçokuzunbirsözcükburada");
    let l20 = wrap.layout(20);
    assert_eq!(
        layout_lines(&l20),
        vec!["  merhaba güzel", "  dünya", "  çokuzunbirsözcükbu", "  rada"]
    );
    assert!(l20.rows().all(|r| r.len() <= 20));

    // Genişlik 1: her karakter kendi satırında, ayırıcı boşluk kaydırmada gider.
    let l1 = Doc::parse("ab cd\r\ne").layout(1);
    assert_eq!(layout_lines(&l1), vec!["a", "b", "c", "d", "e"]);
}

#[test]
fn turkce_harfler_ve_arama() {
    let doc = Doc::parse("I64 ışık;\nİSTANBUL ve şemsiye\nÇığlık ĞÜÖŞÇ\nmerhaba dünya");
    assert_eq!(
        doc.plain_text(),
        "I64 ışık;\nİSTANBUL ve şemsiye\nÇığlık ĞÜÖŞÇ\nmerhaba dünya"
    );
    let l = doc.layout(80);
    assert_eq!(l.find("IŞIK", 0), Some((0, 4)));
    assert_eq!(l.find("işik", 0), Some((0, 4)));
    assert_eq!(l.find("istanbul", 0), Some((1, 0)));
    assert_eq!(l.find("ıstanbul", 1), Some((1, 0)));
    assert_eq!(l.find("ŞEMSİYE", 0), Some((1, 12)));
    assert_eq!(l.find("çığlık ğüöşç", 0), Some((2, 0)));
    assert_eq!(l.find("ışık", 1), None);
    assert_eq!(l.find("", 0), None);
    assert_eq!(l.find("yok", 0), None);

    // Kaydırılmış satırlar arasında arama.
    let narrow = doc.layout(10);
    assert_eq!(narrow.find("merhaba dünya", 0), narrow.find("merhaba", 0));
    assert!(narrow.find("dünya", 0).is_some());
}

#[test]
fn ic_ice_agaclar_ve_gezinme() {
    let src = concat!(
        "$LK,\"Üst\",A=\"FI:/a.DD\"$\n",
        "$TR,\"Dış\"$\n",
        "$ID,2$\n",
        "$LK,\"Orta\",A=\"FI:/b.DD\"$\n",
        "$TR+UC,\"İç\"$\n",
        "$ID,2$Derin $BT,\"Düğme\",LM=\"1;\"$\n",
        "$ID,-2$Dış sonu\n",
        "$ID,-2$",
        "$TR+UC,\"Açık\"$\n",
        "$ID,2$\n",
        "$MA,\"Makro\",LM=\"2;\"$\n",
        "$ID,-2$\n",
        "Bitti"
    );
    // Öğeler: 0=Üst, 1=Dış(TR kapalı), 2=Orta, 3=İç(TR+UC açık), 4=Düğme, 5=Açık(TR+UC açık), 6=Makro
    let mut doc = Doc::parse(src);
    assert_eq!(doc.item_count(), 7);
    assert_eq!(doc.plain_text(), "Üst\n[+] Dış\n[-] Açık\nMakro\nBitti");

    // Başta görünenler: 0, 1, 5, 6 (2, 3, 4 kapalı `Dış` içinde).
    let mut fwd = Vec::new();
    let mut cur = None;
    while let Some(i) = doc.next_item(cur) {
        fwd.push(i);
        cur = Some(i);
    }
    assert_eq!(fwd, vec![0, 1, 5, 6]);

    let mut bwd = Vec::new();
    let mut cur = None;
    while let Some(i) = doc.prev_item(cur) {
        bwd.push(i);
        cur = Some(i);
    }
    assert_eq!(bwd, vec![6, 5, 1, 0]);

    // Gizli öğe etkinleştirilemez ve satırı yoktur.
    assert_eq!(doc.peek(1), Some(Action::Toggled(false)));
    assert_eq!(doc.peek(2), None);
    assert_eq!(doc.activate(2), None);
    let l0 = doc.layout(80);
    assert_eq!(l0.item_row(0), Some(0));
    assert_eq!(l0.item_row(1), Some(1));
    assert_eq!(l0.item_row(2), None);
    assert_eq!(l0.item_row(4), None);
    assert_eq!(l0.item_row(5), Some(2));
    assert_eq!(l0.item_row(6), Some(3));

    // Dış ağacı aç: İç zaten `+UC` olduğu için 2, 3, 4 birden görünür olur!
    assert_eq!(doc.activate(1), Some(Action::Toggled(true)));
    assert_eq!(
        doc.plain_text(),
        "Üst\n[-] Dış\nOrta\n[-] İç\nDerin [Düğme]\nDış sonu\n[-] Açık\nMakro\nBitti"
    );
    let l1 = doc.layout(80);
    assert_eq!(l1.item_row(4), Some(4));
    assert_eq!(l1.item_row(6), Some(7));

    // İç ağacı kapat: yalnız 4 gizlenir.
    assert_eq!(doc.activate(3), Some(Action::Toggled(false)));
    assert_eq!(doc.next_item(Some(3)), Some(5));
    assert_eq!(doc.prev_item(Some(5)), Some(3));
}

#[test]
fn kapali_agacta_capa() {
    let src = concat!(
        "$AN,\"bas\"$\n",
        "$TX+CX,\"Başlık\"$\n",
        "$TR,\"Kardeş\"$\n",
        "$ID,2$\n",
        "Kardeş içi\n",
        "$ID,-2$\n",
        "$TR,\"Dış\"$\n",
        "$ID,2$\n",
        "$TR,\"İç\"$\n",
        "$ID,2$\n",
        "$AN,\"derin\"$\n",
        "Aranan yer\n",
        "$ID,-2$\n",
        "$ID,-2$\n",
        "Son satır\n",
        "$AN,\"son\"$"
    );
    let mut doc = Doc::parse(src);
    let l = doc.layout(80);
    // Çapa görünmez.
    assert!(!doc.plain_text().contains("derin"));
    assert_eq!(l.anchor_row("bas"), Some(0));
    assert_eq!(l.anchor_row("derin"), None);
    assert_eq!(l.anchor_row("son"), Some(l.len() - 1));
    assert_eq!(doc.reveal_anchor("yok"), None);

    // Kapalı üst ağaçları açar, ilgisiz kardeş ağaca dokunmaz.
    assert_eq!(doc.reveal_anchor("derin"), Some(true));
    assert_eq!(doc.reveal_anchor("derin"), Some(false));
    assert!(!doc.plain_text().contains("Kardeş içi"));

    let l2 = doc.layout(80);
    let r = l2.anchor_row("derin").expect("çapa görünür olmalı");
    assert_eq!(row_str(&l2[r]), "    Aranan yer");
}

#[test]
fn saldirgan_girdi_ve_200kb() {
    // Binlerce kod, derin girinti, dev sayılar, kapatılmamış tırnak/dolar.
    let mut hostile = String::new();
    for _ in 0..3_000 {
        hostile.push_str("$ID,2$");
    }
    hostile.push_str("\n$ID,2147483647$$ID,999999999999999999999$\n");
    hostile.push_str(&"$\"a".repeat(2_000));
    hostile.push('\n');
    hostile.push_str(&"$FG,4$x".repeat(2_000));
    let doc = Doc::parse(&hostile);
    let l = doc.layout(80);
    assert!(!l.is_empty());
    assert!(l.rows().all(|r| r.len() <= 80));

    // ~200 KB karma belge: ayrıştırma + yerleşim hızlı ve hatasız.
    let block = concat!(
        "$FG,4$Başlık$FG$ ve $LK,\"bağlantı\",A=\"FI:/Doc/A.DD,x\"$ ",
        "ile $BT,\"Çalıştır\",LM=\"I64 x = 1;\"$ normal Türkçe metin çğıöşü.\n",
        "$HL,1$\n",
        "I64 Toplam(I64 n) { return n * (n + 1) / 2; } // yorum\n",
        "$HL,0$\n"
    );
    let mut big = String::with_capacity(210_000);
    while big.len() < 200_000 {
        big.push_str(block);
    }
    let doc = Doc::parse(&big);
    let l80 = doc.layout(80);
    let l20 = doc.layout(20);
    assert!(l80.len() > 1000);
    assert!(l20.len() > l80.len());
    assert!(l80.rows().all(|r| r.len() <= 80));
    assert!(l20.rows().all(|r| r.len() <= 20));
}

#[test]
fn rastgele_fuzz_paniksiz() {
    let mut seed = 0x517C_C1B7_2722_0A95u64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 16) as usize % n
    };
    let pieces = [
        "$",
        "$$",
        "\"",
        "\\",
        "\\\"",
        "\\\\",
        "\\n",
        "\n",
        "\r\n",
        " ",
        "\t",
        "a",
        "ş",
        "İ",
        "ı",
        "ğ",
        "$FG,4$",
        "$FG$",
        "$BG,14$",
        "$BG$",
        "$UL,1$",
        "$UL,0$",
        "$ID,2$",
        "$ID,-2$",
        "$ID,999999$",
        "$ID,-999999$",
        "$HL,1$",
        "$HL,0$",
        "$TX+CX,\"Başlık\"$",
        "$AN,\"a\"$",
        "$AN,\"b\"$",
        "$LK,\"t\",A=\"FI:/x.DD,a\"$",
        "$LK,\"t\",A=\"FA:/x.HC\"$",
        "$BT,\"b\",LM=\"1;\"$",
        "$MA,\"m\",LM=\"2;\"$",
        "$TR,\"t\"$",
        "$TR+UC,\"u\"$",
        "I64 x=1;//c",
        "/*",
        "*/",
    ];
    for _ in 0..300 {
        let len = rnd(60);
        let mut s = String::new();
        for _ in 0..len {
            s.push_str(pieces[rnd(pieces.len())]);
        }
        let mut doc = Doc::parse(&s);
        let _ = doc.plain_text();
        for w in [0, 1, 5, 20, 80] {
            let l = doc.layout(w);
            for (r, row) in l.rows().enumerate() {
                assert!(row.len() <= w);
                for (c, cell) in row.iter().enumerate() {
                    assert_eq!(l.item_at(r, c), cell.item);
                    if let Some(id) = cell.item {
                        assert!(id < doc.item_count());
                    }
                }
            }
            let mut cur = None;
            let mut seen = 0;
            while let Some(id) = doc.next_item(cur) {
                if w > 0 {
                    let r = l.item_row(id).expect("görünen öğenin satırı olmalı");
                    assert!(r < l.len());
                }
                seen += 1;
                assert!(seen <= doc.item_count());
                cur = Some(id);
            }
            let _ = doc.prev_item(None);
            let _ = l.find("iş", 0);
        }
        if doc.item_count() > 0 {
            let id = rnd(doc.item_count());
            let _ = doc.activate(id);
        }
        if doc.reveal_anchor("a").is_some() {
            let l = doc.layout(20);
            if let Some(r) = l.anchor_row("a") {
                assert!(r < l.len());
            }
        }
        let _ = format!("{:?}", doc.layout(10).len());
    }
}
