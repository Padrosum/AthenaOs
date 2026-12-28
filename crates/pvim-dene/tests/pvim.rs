use pvim_dene::*;
use std::time::Instant;

fn keys(s: &str) -> Vec<Event> {
    let mut ev = Vec::new();
    push_str(&mut ev, s);
    ev
}

fn edit_file(path: &str, initial: &str, script: Vec<Event>) -> (String, RunResult) {
    init_env();
    write_file(path, initial.as_bytes());
    let mut ev = script;
    push_str(&mut ev, ":wq\n");
    let r = run_pvim(path, ev);
    assert!(r.res.is_ok(), "VM hatası: {:?}", r.res);
    (read_str(path), r)
}

#[test]
fn test_adam_pvim_escaping_and_self_close() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    let tricky = "a\"b\\c$d$$e f.txt";
    let esc = tricky.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "$$");
    let src = format!("#include \"/Adam.HC\"; Pvim(\"{esc}\");");
    let prog = holyp::parse_source(&src, "<adam-test>").unwrap();
    let comp = holyp::compile_program(&prog).unwrap();
    let mut vm = holyp::Vm::new_capture();
    vm.load_compiled(&comp).unwrap();
    vm.set_script_args(&[]).unwrap();
    vm.run_function(std::rc::Rc::clone(&comp.script)).unwrap();

    let (win_src, title) = with_mock_state(|st| {
        assert_eq!(st.wins_opened.len(), 1);
        st.wins_opened[0].clone()
    });
    assert_eq!(title, "pvim");
    // Üretilen kaynak geçerli HolyP olmalı ve pencereyi açıp kapatmalı
    with_mock_state(|st| {
        let mut ev = Vec::new();
        push_str(&mut ev, ":q!\n");
        st.events = ev.into();
    });
    let prog2 = holyp::parse_source(&win_src, "<win-test>").expect("WinOpen kaynağı ayrıştırılamadı");
    let comp2 = holyp::compile_program(&prog2).unwrap();
    let mut vm2 = holyp::Vm::new_capture();
    vm2.load_compiled(&comp2).unwrap();
    vm2.set_script_args(&[]).unwrap();
    vm2.run_function(std::rc::Rc::clone(&comp2.script)).unwrap();
    let (got_title, killed, win_max) = with_mock_state(|st| (st.title.clone(), st.killed.clone(), st.win_max));
    assert!(got_title.contains(tricky), "başlık dosya adını korumadı: {got_title:?}");
    assert_eq!(killed, vec![0], "kendi penceresini WinClose ile kapatmadı");
    assert!(win_max, "kendi penceresinde WinMax(1) çağrılmadı");
}

#[test]
fn test_basic_new_file_save_quit_e37_zz_zq() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    // 1. Yeni dosya: [Yeni] görünür, değişiklik sonrası :q E37 ile reddeder, :wq ad ile oluşturur
    let mut ev = Vec::new();
    push_str(&mut ev, "iMerhaba\x1b:q\n");
    ev.push(Event::Abort);
    let r = run_pvim("", ev);
    let status = r.screen.row_text(58);
    let bottom = r.screen.row_text(59);
    assert!(status.contains("NORMAL") && status.contains("[Yeni]") && status.contains("[+]"), "status: {status:?}");
    assert!(bottom.contains("E37"), "E37 bekleniyordu, gelen: {bottom:?}");

    // 2. :w ad ile yeni dosya oluşur, :q çıkar
    let _ = hstd::fs::remove_file("/Home/yeni1.txt");
    let r = run_pvim("", keys("iSelam\x1b:w /Home/yeni1.txt\n:q\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/yeni1.txt"), "Selam\n");

    // 3. ZZ kaydedip çıkar, ZQ kaydetmeden çıkar
    write_file("/Home/zz.txt", b"ilk\n");
    let r = run_pvim("/Home/zz.txt", keys("A son\x1bZZ"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/zz.txt"), "ilk son\n");

    let r = run_pvim("/Home/zz.txt", keys("ddZQ"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/zz.txt"), "ilk son\n");

    // 4. :x kaydedip çıkar, :q! kaydetmeden çıkar, :w! yazar
    let r = run_pvim("/Home/zz.txt", keys("A!\x1b:w!\n:x\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/zz.txt"), "ilk son!\n");

    let r = run_pvim("/Home/zz.txt", keys("dd:q!\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/zz.txt"), "ilk son!\n");
}

#[test]
fn test_normal_motions_and_counts() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // w b e W B E 0 ^ $ f F t T ; , % { } gg G {n}G H M L zz zt zb Ctrl+D/U/F/B PgUp/PgDn Home/End oklar
    let txt = "  bir iki-uc dort\n(ic (derin) son)\n\nparagraf iki\nsatir 5\nsatir 6\n";
    let (out, _) = edit_file(
        "/Home/mot.txt",
        txt,
        keys("w rX e rY b rZ W r1 E r2 B r3 ^ r4 $ r5 0 r6"),
    );
    // Tüm hareketlerin hedeflediği konumlardaki r değişiklikleri tutarlı olmalı
    assert_eq!(out.lines().next().unwrap(), "6 4iY 3ki-u2 dor5");

    // f F t T ; ,
    let (out, _) = edit_file(
        "/Home/ft.txt",
        "ab_cd_ef_gh\n",
        keys("f_r1;r2,r3tgr4Th r5Fe r6"),
    );
    // Boşluk olmadan kesin test: f_ -> 1, ; -> 2, , -> 1'e dönmez çünkü _ değişti; yeni test:
    let _ = out;
    let (out, _) = edit_file(
        "/Home/ft2.txt",
        "axbxcxdxe\n",
        keys("fx;r1,r2th r0"),
    );
    assert_eq!(out, "a0b1cxdxe\n");
    // Doğru doğrulama: f/F/t/T ; , ayrı ayrı net test
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("farX"));
    assert_eq!(out, "0123X567a9\n");
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("fa;rX"));
    assert_eq!(out, "0123a567X9\n");
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("2fa,rX"));
    assert_eq!(out, "0123X567a9\n");
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("tarX"));
    assert_eq!(out, "012Xa567a9\n");
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("$FarX"));
    assert_eq!(out, "0123a567X9\n");
    let (out, _) = edit_file("/Home/ft3.txt", "0123a567a9\n", keys("$TarX"));
    assert_eq!(out, "0123a567aX\n");

    // % parantez eşleştirme (çok satırlı)
    let (out, _) = edit_file("/Home/par.txt", "fn(a,\n  [b, {c}])\n", keys("%rX"));
    assert_eq!(out, "fn(a,\n  [b, {c}]X\n");

    // gg, G, {n}G, { }, H M L, zz zt zb, Ctrl+D/U/F/B, PgUp/PgDn, Home/End, oklar
    let mut big = String::new();
    for i in 1..=100 {
        if i % 20 == 0 {
            big.push('\n');
        } else {
            big.push_str(&format!("satir_{i:03}\n"));
        }
    }
    let mut ev = Vec::new();
    push_str(&mut ev, "50GzzztzbHMLggG10G}rX{rY");
    for k in [ctrl('d'), ctrl('u'), ctrl('f'), ctrl('b'), PGDN, PGUP, DOWN, UP, RIGHT, LEFT, END, HOME] {
        ev.push(Event::Key(k));
    }
    push_str(&mut ev, "gg5jrZ");
    let (out, _) = edit_file("/Home/bigmot.txt", &big, ev);
    assert!(out.lines().nth(5).unwrap().starts_with('Z'));
}

#[test]
fn test_operators_edits_and_text_objects() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // dd, 3dd, p, P, yy, 2yy
    let (out, _) = edit_file("/Home/op1.txt", "1\n2\n3\n4\n5\n", keys("j3ddp"));
    assert_eq!(out, "1\n5\n2\n3\n4\n");

    let (out, _) = edit_file("/Home/op2.txt", "a\nb\nc\n", keys("2yyGP"));
    assert_eq!(out, "a\nb\na\nb\nc\n");

    // d2w, cw, x, X, s, S, C, D, J, ~, >>, <<, r, R, i a I A o O
    let (out, _) = edit_file("/Home/op3.txt", "bir iki uc dort\n", keys("d2w"));
    assert_eq!(out, "uc dort\n");

    let (out, _) = edit_file("/Home/op3.txt", "bir iki uc\n", keys("cwYENI\x1b"));
    assert_eq!(out, "YENI iki uc\n");

    let (out, _) = edit_file("/Home/op3.txt", "abcdef\n", keys("2l2xXpP"));
    assert_eq!(out, "aebbf\n"); // 'c','d' silinir -> abef (imleç e), X -> 'b' silinir aef (imleç e), p -> aebf (imleç b), P -> aebbf

    let (out, _) = edit_file("/Home/op3.txt", "  merhaba dunya\n", keys("I[ \x1bA ]\x1b"));
    assert_eq!(out, "  [ merhaba dunya ]\n");

    let (out, _) = edit_file("/Home/op3.txt", "  satir1\n", keys("osatir2\x1bOsatir0\x1b"));
    assert_eq!(out, "  satir1\n  satir0\n  satir2\n");

    let (out, _) = edit_file("/Home/op3.txt", "abcde\n", keys("2lCXYZ\x1b"));
    assert_eq!(out, "abXYZ\n");

    let (out, _) = edit_file("/Home/op3.txt", "abcde\n", keys("2lD"));
    assert_eq!(out, "ab\n");

    let (out, _) = edit_file("/Home/op3.txt", "abc\n", keys("lsXY\x1b"));
    assert_eq!(out, "aXYc\n");

    let (out, _) = edit_file("/Home/op3.txt", "  eski\n", keys("Syeni\x1b"));
    assert_eq!(out, "  yeni\n");

    let (out, _) = edit_file("/Home/op3.txt", "bir\n  iki\n  uc\n", keys("3J"));
    assert_eq!(out, "bir iki uc\n");

    let (out, _) = edit_file("/Home/op3.txt", "a\nb\nc\n", keys("2>>j>>gg3<<"));
    assert_eq!(out, "a\n  b\nc\n");

    let (out, _) = edit_file("/Home/op3.txt", "12345\n", keys("RABC\x1b"));
    assert_eq!(out, "ABC45\n");

    // Metin nesneleri: iw aw i" a" i' a' i( a( i{ a{ i[ a[
    let (out, _) = edit_file("/Home/to.txt", "merhaba dunya guzel\n", keys("wdiw"));
    assert_eq!(out, "merhaba  guzel\n");

    let (out, _) = edit_file("/Home/to.txt", "merhaba dunya guzel\n", keys("wdaw"));
    assert_eq!(out, "merhaba guzel\n");

    let (out, _) = edit_file("/Home/to.txt", "x = \"eski metin\";\n", keys("ci\"yeni\x1b"));
    assert_eq!(out, "x = \"yeni\";\n");

    let (out, _) = edit_file("/Home/to.txt", "x = \"sil\";\n", keys("da\""));
    assert_eq!(out, "x = ;\n");

    let (out, _) = edit_file("/Home/to.txt", "x = 'abc';\n", keys("ci'z\x1b"));
    assert_eq!(out, "x = 'z';\n");

    let (out, _) = edit_file("/Home/to.txt", "f(a, b) + g(c)\n", keys("lci(1\x1b"));
    assert_eq!(out, "f(1) + g(c)\n");

    let (out, _) = edit_file("/Home/to.txt", "f(a, b) + 1\n", keys("lda("));
    assert_eq!(out, "f + 1\n");

    let (out, _) = edit_file("/Home/to.txt", "if (1) {\n  x = 1;\n}\n", keys("jci{y=2;\x1b"));
    assert_eq!(out, "if (1) {y=2;}\n");

    let (out, _) = edit_file("/Home/to.txt", "arr[1 + 2] = 0\n", keys("f1da["));
    assert_eq!(out, "arr = 0\n");

    let (out, _) = edit_file("/Home/to.txt", "arr[1 + 2] = 0\n", keys("f1ci[9\x1b"));
    assert_eq!(out, "arr[9] = 0\n");
}

#[test]
fn test_visual_and_visual_line() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // v + hareket + d / x / c / y / o / ~ / u / U
    let (out, _) = edit_file("/Home/vis.txt", "abcdef\n", keys("lv2ld"));
    assert_eq!(out, "aef\n");

    let (out, _) = edit_file("/Home/vis.txt", "abcdef\n", keys("2lv2lohd"));
    // 2l->c, v, 2l->e (seçim c..e), o->imleç c, h->b (seçim b..e), d -> af
    assert_eq!(out, "af\n");

    let (out, _) = edit_file("/Home/vis.txt", "abcdef\n", keys("lv2lcXY\x1b"));
    assert_eq!(out, "aXYef\n");

    let (out, _) = edit_file("/Home/vis.txt", "abcdef\n", keys("v2ly$p"));
    assert_eq!(out, "abcdefabc\n");

    // V (VISUAL LINE): >, <, J, d, U, u, ~
    let (out, _) = edit_file("/Home/vl.txt", "aa\nbb\ncc\n", keys("Vj>"));
    assert_eq!(out, "  aa\n  bb\ncc\n");

    let (out, _) = edit_file("/Home/vl.txt", "  aa\n  bb\ncc\n", keys("Vj<"));
    assert_eq!(out, "aa\nbb\ncc\n");

    let (out, _) = edit_file("/Home/vl.txt", "aa\nbb\ncc\n", keys("V2jJ"));
    assert_eq!(out, "aa bb cc\n");

    let (out, _) = edit_file("/Home/vl.txt", "ışık İZMİR\n", keys("VUVu"));
    assert_eq!(out, "ışık izmir\n");

    let (out, _) = edit_file("/Home/vl.txt", "iIıİ\n", keys("V~"));
    assert_eq!(out, "İıIi\n");
}

#[test]
fn test_insert_mode() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut ev = Vec::new();
    push_str(&mut ev, "i");
    ev.push(Event::Key(TAB)); // 2 boşluk
    push_str(&mut ev, "ab");
    ev.push(Event::Key(ENTER)); // otomatik 2 boşluk girinti
    push_str(&mut ev, "cd ef");
    ev.push(Event::Key(ctrl('w'))); // "ef" silinir
    ev.push(Event::Key(BS)); // boşluk silinir -> "  cd"
    ev.push(Event::Key(HOME));
    ev.push(Event::Key(DEL)); // ilk boşluk silinir -> " cd"
    ev.push(Event::Key(BS)); // satır başı -> üst satırla birleşir: "  ab cd"
    ev.push(Event::Key(ESC));
    let (out, _) = edit_file("/Home/ins.txt", "", ev);
    assert_eq!(out, "  ab cd\n");

    // :set ts=4 ile Tab 4 boşluğa tamamlar
    let mut ev = Vec::new();
    push_str(&mut ev, ":set ts=4\niX");
    ev.push(Event::Key(TAB));
    push_str(&mut ev, "Y\x1b");
    let (out, _) = edit_file("/Home/ins2.txt", "", ev);
    assert_eq!(out, "X   Y\n");
}

#[test]
fn test_search_marks_and_commands() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // / ? n N * # :noh
    let txt = "elma armut\nelma kiraz\narmut elma\n";
    let (out, _) = edit_file(
        "/Home/ara.txt",
        txt,
        keys("/armut\nrA n rB ?elma\nrE N rF :noh\n"),
    );
    // ilk /armut -> sat0 col5 ('A'), n -> sat2 col0 ('B'), ?elma -> sat1 col0 ('E'), N -> sat2 col6 ('F')
    assert_eq!(out, "elma Armut\nElma kiraz\nBrmut Flma\n");

    // * ve # tam sözcük
    let (out, _) = edit_file(
        "/Home/ara2.txt",
        "at atla at\n",
        keys("*rXbb#rY"),
    );
    assert_eq!(out, "Yt atla Xt\n");

    // İşaretler m{a-z}, '{a-z}, `{a-z}, d'a
    let (out, _) = edit_file(
        "/Home/mk.txt",
        "s1\n  s2\ns3\ns4\n",
        keys("jma G 'a rX"),
    );
    assert_eq!(out, "s1\n  X2\ns3\ns4\n");

    let (out, _) = edit_file(
        "/Home/mk2.txt",
        "s1\ns2\ns3\ns4\n",
        keys("jma G d'a"),
    );
    assert_eq!(out, "s1\n");

    // :{sayı}, :s/a/b/, :s/a/b/g, :%s/a/b/g, :2,3s/a/b/g, :set nu/nonu, :help, :r, :e, :e!, bilinmeyen komut
    let (out, _) = edit_file(
        "/Home/sub.txt",
        "a b a\na b a\na b a\na b a\n",
        keys(":s/a/X/\n:2,3s/a/Y/g\n:4\n:s/a/Z/g\n"),
    );
    assert_eq!(out, "X b a\nY b Y\nY b Y\nZ b Z\n");

    let (out, _) = edit_file(
        "/Home/sub2.txt",
        "bir iki\nbir uc\n",
        keys(":%s/bir/dort/g\n"),
    );
    assert_eq!(out, "dort iki\ndort uc\n");

    // :r dosya
    write_file("/Home/ek.txt", b"eklenen1\neklenen2\n");
    let (out, _) = edit_file("/Home/ana.txt", "bas\nson\n", keys(":r /Home/ek.txt\n"));
    assert_eq!(out, "bas\neklenen1\neklenen2\nson\n");

    // :help -> DocOpen("/Doc/Pvim.DD"), :set nonu, bilinmeyen komut Türkçe ileti
    write_file("/Home/kom.txt", b"abc\n");
    let mut ev = keys(":help\n:set nonu\n:olmayan\n");
    ev.push(Event::Abort);
    let r = run_pvim("/Home/kom.txt", ev);
    assert_eq!(r.docs_opened, vec!["/Doc/Pvim.DD".to_string()]);
    assert!(r.screen.row_text(59).contains("Bilinmeyen komut"), "ileti: {:?}", r.screen.row_text(59));
    // nonu aktifken ilk satır doğrudan "abc" ile başlar (numara yok)
    assert!(r.screen.row_text(0).starts_with("abc"), "satır 0: {:?}", r.screen.row_text(0));

    // :e ve :e!
    write_file("/Home/e1.txt", b"dosya1\n");
    write_file("/Home/e2.txt", b"dosya2\n");
    let r = run_pvim("/Home/e1.txt", keys("x:e /Home/e2.txt\n:e! /Home/e2.txt\nA!\x1b:wq\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/e1.txt"), "dosya1\n");
    assert_eq!(read_str("/Home/e2.txt"), "dosya2!\n");
}

#[test]
fn test_clickable_notes() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let script = ":bag Diğer.DD Öteki \"not\" 5$\n:bak\n";
    let (got, r) = edit_file("/Home/N.DD", "Bak:\n", keys(&format!("${script}")));
    assert_eq!(got, "Bak:$LK,\"Öteki \\\"not\\\" 5$$\",A=\"FI:Diğer.DD\"$\n");
    assert_eq!(r.docs_opened, ["/Home/N.DD"]);
    // Tek adımda geri alınır; belge olmayan dosya editörde açılan bağlantı olur.
    let (got, _) = edit_file("/Home/N.DD", "", keys(":bag A.HC\n:bag B.DD\nu"));
    assert_eq!(got, "$LK,\"A.HC\",A=\"FA:A.HC\"$\n");
    // gf notun klasöründen açar, olmayan dosyayı oluşturur; imleçteki bağlantıyı seçer.
    let two = "$LK,\"a\",A=\"FI:Bir.DD,x\"$ $LK,\"b\",A=\"FI:İki.DD\"$\n";
    for (go, file) in [("gf", "/Home/Bir.DD"), ("$gf", "/Home/İki.DD")] {
        init_env();
        write_file("/Home/N.DD", two.as_bytes());
        assert!(run_pvim("/Home/N.DD", keys(&format!("{go}iyeni\x1b:wq\n"))).res.is_ok());
        assert_eq!(read_str(file).trim_end(), "yeni");
        assert_eq!(read_str("/Home/N.DD"), two);
    }
}

#[test]
fn test_undo_redo_and_dot_repeat() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Bir INSERT oturumu = tek geri alma adımı; geri alınınca [+] kalkar
    let orig = "satir 1\nsatir 2\nsatir 3\n";
    let mut ev = keys("iABC\nDEF\x1b");
    ev.push(Event::Key('u' as i64)); // bütün ekleme oturumu tek adımda geri alınır
    let (out, _) = edit_file("/Home/ur1.txt", orig, ev);
    assert_eq!(out, orig);

    // Ctrl+R yinele
    let mut ev = keys("dd");
    ev.push(Event::Key('u' as i64));
    ev.push(Event::Key(ctrl('r')));
    let (out, _) = edit_file("/Home/ur2.txt", orig, ev);
    assert_eq!(out, "satir 2\nsatir 3\n");

    // Her işlemin geri alınması + yinelenmesi
    let mut ev = keys("x rZ ~ >> << J p :%s/satir/SAT/g\n");
    for _ in 0..20 {
        ev.push(Event::Key('u' as i64));
    }
    let (out, _) = edit_file("/Home/ur3.txt", orig, ev);
    assert_eq!(out, orig);

    // Nokta (.) yineleme: dd, 3dd, 2., d2w, i...<Esc>, ci"...<Esc>, rX, >>, ~
    let (out, _) = edit_file("/Home/dot1.txt", "1\n2\n3\n4\n5\n", keys("dd."));
    assert_eq!(out, "3\n4\n5\n");

    let (out, _) = edit_file("/Home/dot2.txt", "1\n2\n3\n4\n5\n6\n", keys("2dd3."));
    assert_eq!(out, "6\n");

    let (out, _) = edit_file("/Home/dot3.txt", "a b c d e\n", keys("d2w."));
    assert_eq!(out, "e\n");

    let (out, _) = edit_file("/Home/dot4.txt", "foo\nbar\n", keys("i> \x1bj0."));
    assert_eq!(out, "> foo\n> bar\n");

    let (out, _) = edit_file("/Home/dot5.txt", "\"a\" \"b\"\n", keys("ci\"X\x1bf\"l."));
    assert_eq!(out, "\"X\" \"X\"\n");

    let (out, _) = edit_file("/Home/dot6.txt", "abcd\n", keys("rXl."));
    assert_eq!(out, "XXcd\n");
}

#[test]
fn test_utf8_turkish_and_special_display() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Türkçe harfler 1 sütun, 1 karakter: hareketler, x, r, ~ (ı/I, i/İ), arama
    let (out, _) = edit_file("/Home/tr.txt", "çğıİöşü\n", keys("llx"));
    assert_eq!(out, "çğİöşü\n");

    let (out, _) = edit_file("/Home/tr2.txt", "aİıIb\n", keys("l4~"));
    assert_eq!(out, "aiIıB\n"); // İ->i, ı->I, I->ı, b->B

    let (out, _) = edit_file("/Home/tr3.txt", "şeker ışık\n", keys("rĞw rİ"));
    assert_eq!(out, "Ğeker İşık\n");

    let (out, _) = edit_file("/Home/tr4.txt", "güneş ışığı şemsiye\n", keys("/şem\nrŞ"));
    assert_eq!(out, "güneş ışığı Şemsiye\n");

    // Sekme (») ve denetim baytı (^A) görünürlüğü + yatay kaydırma
    init_env();
    let long = format!("\t\x01{}\n", "a".repeat(120));
    write_file("/Home/ozel.txt", long.as_bytes());
    let ev = vec![Event::Abort];
    let r = run_pvim("/Home/ozel.txt", ev);
    let row0 = r.screen.row_text(0);
    assert!(row0.contains('»'), "sekme » görünmedi: {row0:?}");
    assert!(row0.contains("^A"), "denetim ^A görünmedi: {row0:?}");

    // Uzun satırda $ ile sona gidince yatay kaydırma çalışmalı
    let mut ev = keys("$");
    ev.push(Event::Abort);
    let r = run_pvim("/Home/ozel.txt", ev);
    assert!(r.screen.row_text(58).contains("1,125") || r.screen.row_text(58).contains("1,124"),
        "durum çubuğu: {:?}", r.screen.row_text(58));
}

#[test]
fn test_crlf_no_final_nl_empty_and_binary() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // CRLF korunur
    init_env();
    write_file("/Home/crlf.txt", b"bir\r\niki\r\n");
    let r = run_pvim("/Home/crlf.txt", keys("rB:wq\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_file("/Home/crlf.txt"), b"Bir\r\niki\r\n");

    // Karışık CRLF / LF satır başına korunur
    write_file("/Home/mix.txt", b"a\r\nb\nc\r\n");
    let r = run_pvim("/Home/mix.txt", keys("rA:wq\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_file("/Home/mix.txt"), b"A\r\nb\nc\r\n");

    // Son satır sonu olmayan dosya korunur
    write_file("/Home/nonl.txt", b"bir\niki");
    let r = run_pvim("/Home/nonl.txt", keys("jA!\x1b:wq\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_file("/Home/nonl.txt"), b"bir\niki!");

    // Boş dosya (0 bayt)
    write_file("/Home/bos.txt", b"");
    let r = run_pvim("/Home/bos.txt", keys(":wq\n"));
    assert!(r.res.is_ok());
    assert_eq!(read_file("/Home/bos.txt"), b"");

    // İkili dosya (NUL) reddedilir
    write_file("/Home/bin.dat", b"abc\x00def");
    let ev = vec![Event::Abort];
    let r = run_pvim("/Home/bin.dat", ev);
    assert!(r.screen.row_text(59).contains("İkili"), "ikili uyarısı yok: {:?}", r.screen.row_text(59));
}

#[test]
fn test_failed_write_stays_modified() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    write_file("/Home/fw.txt", b"veri\n");
    // Olmayan klasöre :wq yazamaz, çıkmaz ve [+] kalır
    let mut ev = keys("A!\x1b:wq /olmayan_klasor/x.txt\n");
    ev.push(Event::Abort);
    let r = run_pvim("/Home/fw.txt", ev);
    let status = r.screen.row_text(58);
    let bottom = r.screen.row_text(59);
    assert!(status.contains("[+]"), "başarısız kayıtta [+] gitmemeli: {status:?}");
    assert!(bottom.contains("Yazılamadı"), "hata iletisi yok: {bottom:?}");
    assert_eq!(read_str("/Home/fw.txt"), "veri\n");
}

#[test]
fn test_recovery_file() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    write_file("/Home/rec.txt", b"orijinal\n");
    // 1. Değiştir, 21 sn geçir -> /Home/.pvim-kurtarma oluşsun, sonra ani kapanma (Abort)
    let mut ev = keys("iKURTAR \x1b");
    ev.push(Event::AdvanceMs(21_000));
    ev.push(Event::AdvanceMs(100));
    ev.push(Event::Abort);
    let _ = run_pvim("/Home/rec.txt", ev);
    assert!(hstd::fs::is_file("/Home/.pvim-kurtarma"), "kurtarma dosyası yazılmadı");

    // 2. Yeniden açılışta soru görünür; E ile açılıp kaydedilir, sonra kurtarma dosyası silinir
    let ev = keys("E:wq\n");
    let r = run_pvim("/Home/rec.txt", ev);
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/rec.txt"), "KURTAR orijinal\n");
    assert!(!hstd::fs::is_file("/Home/.pvim-kurtarma"), "kayıttan sonra kurtarma dosyası silinmedi");

    // 3. Kurtarma dosyası varken S ile silme
    write_file("/Home/.pvim-kurtarma", b"#PVIM1 /Home/rec.txt\neski_kurtarma\n");
    let ev = vec![Event::Abort];
    let r = run_pvim("/Home/rec.txt", ev);
    assert!(r.screen.row_text(59).contains("Kurtarma dosyası var: E aç, S sil"),
        "kurtarma sorusu yok: {:?}", r.screen.row_text(59));

    let r = run_pvim("/Home/rec.txt", keys("S:q\n"));
    assert!(r.res.is_ok());
    assert!(!hstd::fs::is_file("/Home/.pvim-kurtarma"), "S sonrası kurtarma dosyası silinmedi");
}

#[test]
fn test_mouse_resize_and_hc_syntax() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    write_file("/Home/m.txt", b"abcdef\n123456\n");
    // Kenar genişliği 4 (3 rakam + 1 boşluk) -> metin x = 4*8 = 32 px
    // Satır 0, sütun 1 ('b') = x=40, y=0'dan sürükleyip sütun 3 ('d') = x=56, y=0 -> VISUAL, sonra d
    let mut ev = vec![
        Event::Mouse { x: 40, y: 0, btn: 1 },
        Event::Mouse { x: 56, y: 0, btn: 1 },
        Event::Mouse { x: 56, y: 0, btn: 0 },
    ];
    push_str(&mut ev, "d:wq\n");
    let r = run_pvim("/Home/m.txt", ev);
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/m.txt"), "aef\n123456\n");

    // Pencere boyutlandırma
    write_file("/Home/rs.txt", b"bir\niki\nuc\n");
    let mut ev = vec![
        Event::Resize { w: 320, h: 240 },
        Event::Key('j' as i64),
        Event::Resize { w: 128, h: 64 },
        Event::Key('j' as i64),
        Event::Resize { w: 640, h: 480 },
    ];
    push_str(&mut ev, "rU:wq\n");
    let r = run_pvim("/Home/rs.txt", ev);
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/rs.txt"), "bir\niki\nUc\n");

    // .HC sözdizimi renklendirmesi (anahtar 18, tür 20, dizgi/sayı 19, yorum 8)
    write_file("/Home/kod.HC", b"I64 x = 42; // yorum\nif (x) \"hi\";\n");
    let r = run_pvim("/Home/kod.HC", vec![Event::Abort]);
    let fgs: Vec<u8> = (0..80).map(|c| r.screen.cells[c].fg)
        .chain((0..80).map(|c| r.screen.cells[80 + c].fg))
        .collect();
    assert!(fgs.contains(&20), "I64 tür rengi (20) yok");
    assert!(fgs.contains(&18), "if anahtar rengi (18) yok");
    assert!(fgs.contains(&19), "sayı/dizgi rengi (19) yok");
    assert!(fgs.contains(&8), "yorum rengi (8) yok");
}

#[test]
fn test_5000_lines_speed_and_memory() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    let mut big = String::with_capacity(200_000);
    for i in 1..=5000 {
        big.push_str(&format!("Satir {i:04}: KatharsisOS pvim hiz sinamasi metni.\n"));
    }
    write_file("/Home/besbin.txt", big.as_bytes());
    let t0 = Instant::now();
    let r = run_pvim("/Home/besbin.txt", keys("Gggjdd u :wq\n"));
    let dt = t0.elapsed();
    assert!(r.res.is_ok(), "5000 satır hatası: {:?}", r.res);
    assert!(dt.as_secs_f64() < 1.5, "5000 satır çok yavaş: {:.3}s", dt.as_secs_f64());
    assert_eq!(read_str("/Home/besbin.txt"), big);
    // Çıkışta tampon/undo belleği bırakılmış olmalı (yalnız sabit dizgi blokları kalır)
    assert!(r.live_bytes < 64 * 1024, "çıkışta bellek sızıntısı: {} bayt", r.live_bytes);
}

#[test]
fn test_outmem_leaves_buffer_consistent() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    write_file("/Home/oom.txt", b"guvenli metin\nikinci satir\n");
    // Açılışta normal bellek, sonra daraltıp çok büyük yapıştırma dene -> OutMem yakalanmalı, metin bozulmamalı
    let mut ev = keys("yy");
    ev.push(Event::SetMem(32 << 20)); // 512MB'ın 1/16'sı=32MB yedek -> ayırma OutMem fırlatır
    push_str(&mut ev, "9999p");
    ev.push(Event::SetMem(512 << 20));
    push_str(&mut ev, ":wq\n");
    let r = run_pvim("/Home/oom.txt", ev);
    assert!(r.res.is_ok(), "OutMem yakalanmadı: {:?}", r.res);
    assert_eq!(read_str("/Home/oom.txt"), "guvenli metin\nikinci satir\n");
}

#[test]
fn test_random_keys_fuzz_and_full_undo() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();
    let orig = "merhaba dünya (bir, iki)\n  I64 değer = 42; // türkçe ğüşıöç\n\"tırnak içi\" [a, b]\n\nson satır\n";
    write_file("/Home/fuzz.txt", orig.as_bytes());

    // Sabit tohumlu xorshift64
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut next = || -> u64 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };

    // Rastgele 2500 tuş (NORMAL, INSERT, VISUAL, V-LINE, hareket, işleç, nesne, undo/redo, nokta, boyut değişimi)
    // Not: dosya açma/çıkma komutları hariç tüm düzenleme tuşları üretilir
    let pool: &[i64] = &[
        'h' as i64, 'j' as i64, 'k' as i64, 'l' as i64,
        'w' as i64, 'b' as i64, 'e' as i64, 'W' as i64, 'B' as i64, 'E' as i64,
        '0' as i64, '^' as i64, '$' as i64, 'G' as i64, 'g' as i64,
        'H' as i64, 'M' as i64, 'L' as i64, '{' as i64, '}' as i64, '%' as i64,
        'i' as i64, 'a' as i64, 'I' as i64, 'A' as i64, 'o' as i64, 'O' as i64,
        'x' as i64, 'X' as i64, 'r' as i64, 's' as i64, 'S' as i64, 'C' as i64, 'D' as i64,
        'J' as i64, '~' as i64, 'd' as i64, 'c' as i64, 'y' as i64, '>' as i64, '<' as i64,
        'p' as i64, 'P' as i64, 'u' as i64, ctrl('r'), '.' as i64,
        'v' as i64, 'V' as i64, '1' as i64, '2' as i64, '3' as i64,
        'm' as i64, '\'' as i64, 'f' as i64, 't' as i64, ';' as i64, ',' as i64,
        '(' as i64, '"' as i64, '[' as i64, 'ş' as i64, 'İ' as i64, 'ı' as i64,
        ESC, BS, DEL, ENTER, TAB, UP, DOWN, LEFT, RIGHT, HOME, END,
        ctrl('d'), ctrl('u'), ctrl('w'),
    ];

    // VM içinde her adımda imleç geçerliliğini denetleyen küçük sarmalayıcıyla çalıştır
    let mut ev = Vec::with_capacity(3000);
    for step in 0..2500 {
        if step % 250 == 125 {
            let w = [320, 480, 640][(next() % 3) as usize];
            let h = [160, 320, 480][(next() % 3) as usize];
            ev.push(Event::Resize { w, h });
        } else if step % 30 == 0 {
            ev.push(Event::Key(ESC));
        } else {
            let k = pool[(next() as usize) % pool.len()];
            ev.push(Event::Key(k));
        }
    }
    // NORMAL moda dön
    ev.push(Event::Key(ESC));
    ev.push(Event::Key(ESC));

    // Pvim.HC'yi adım adım imleç denetimiyle çalıştıran özel HolyP test betiği
    let runner = r#"
#include "/Pvim.HC";

U0 PvFuzzTest()
{
  PvBaslat_Hazir:
  pv_sat = NULL; pv_len = NULL; pv_cap = NULL; pv_crlf = NULL;
  pv_nsat = 0; pv_sat_cap = 0;
  pv_reg_s = NULL; pv_reg_l = NULL; pv_reg_n = 0; pv_reg_cap = 0; pv_reg_sat = 0;
  pv_u_grp = NULL; pv_u_sat = NULL; pv_u_on = NULL; pv_u_nn = NULL;
  pv_u_cs = NULL; pv_u_cb = NULL; pv_u_as = NULL; pv_u_ab = NULL;
  pv_u_osnl = NULL; pv_u_nsnl = NULL; pv_u_veri = NULL; pv_u_n = 0; pv_u_cap = 0;
  pv_r_grp = NULL; pv_r_sat = NULL; pv_r_on = NULL; pv_r_nn = NULL;
  pv_r_cs = NULL; pv_r_cb = NULL; pv_r_as = NULL; pv_r_ab = NULL;
  pv_r_osnl = NULL; pv_r_nsnl = NULL; pv_r_veri = NULL; pv_r_n = 0; pv_r_cap = 0;
  pv_dot_buf = NULL; pv_dot_n = 0; pv_dot_cap = 0;
  pv_kay_buf = NULL; pv_kay_n = 0; pv_kay_cap = 0; pv_kay_acik = 0; pv_dot_calis = 0;
  pv_grp_sayac = 0; pv_etkin_grp = 0; pv_kayit_u = 0; pv_u_kapali = 0;
  pv_numara = 1; pv_ts = 2; pv_mod = pv_MOD_NORM; pv_bitti = 0; pv_kirli = 1;
  pv_ekr_w = WinW; pv_ekr_h = WinH; pv_sut = pv_ekr_w / 8; pv_sat_ekr = pv_ekr_h / 8;
  PvDurumSifirla;
  PvBosTamponKur;
  PvDosyaAc("/Home/fuzz.txt");

  I64 t, adim = 0;
  while ((t = KeyScan) != 0) {
    PvTusIsle(t);
    adim++;
    if (pv_nsat < 1) throw('NSAT');
    if (pv_csat < 0 || pv_csat >= pv_nsat) throw('CSAT');
    I64 lim = pv_len[pv_csat];
    if (pv_mod == pv_MOD_EKLE || pv_mod == pv_MOD_DEG) {
      if (pv_cb < 0 || pv_cb > lim) throw('CBI');
    } else {
      if (lim == 0 && pv_cb != 0) throw('CB0');
      if (lim > 0 && (pv_cb < 0 || pv_cb >= lim)) throw('CBN');
    }
    if (pv_cb > 0 && pv_cb < lim && (pv_sat[pv_csat][pv_cb] & 0xC0) == 0x80) throw('UTF8');
  }
  // Hepsini geri al
  pv_mod = pv_MOD_NORM;
  PvDurumSifirla;
  while (pv_u_n > 0) PvGeriAl(1);
  PvDosyaYaz("/Home/fuzz_out.txt");
  PvTemizle;
}

PvFuzzTest;
"#;

    // Resize olaylarını aradan ayıkla (basit KeyScan döngüsünde yalnızca tuşlar var)
    let only_keys: Vec<Event> = ev.into_iter().filter(|e| matches!(e, Event::Key(_))).collect();
    with_mock_state(|st| st.events = only_keys.into());
    let prog = holyp::parse_source(runner, "<fuzz>").unwrap();
    let comp = holyp::compile_program(&prog).unwrap();
    let mut vm = holyp::Vm::new_capture();
    vm.load_compiled(&comp).unwrap();
    vm.set_script_args(&[]).unwrap();
    let r = vm.run_function(std::rc::Rc::clone(&comp.script));
    assert!(r.is_ok(), "rastgele tuş sınaması hatası: {:?}\nstack: {:?}", r, vm.call_stack());
    assert_eq!(read_str("/Home/fuzz_out.txt"), orig, "tüm geri almalar özgün metni vermedi!");
}

#[test]
fn test_extra_edge_cases_and_memory_stability() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_env();

    // 1. Göreli dosya adı DirSet/DirGet ile çözülür
    let _ = hstd::fs::create_dir("/Home/alt");
    write_file("/Home/alt/rel.txt", b"goreli\n");
    let r = run_pvim_with("rel.txt", keys("A!\x1b:wq\n"), |st| {
        st.cwd = "/Home/alt".into();
    });
    assert!(r.res.is_ok());
    assert_eq!(read_str("/Home/alt/rel.txt"), "goreli!\n");

    // 2. UTF-8 Türkçe f/F/t/T ve visual metin nesneleri (vi", vi(, viw)
    let (out, _) = edit_file("/Home/trf.txt", "ağbşcğd\n", keys("fşrŞ;rX,rĞ"));
    // fş -> 'ş' -> 'Ş', ; -> bulunamaz, , -> bulunamaz (başka ş yok); yeni net test:
    let _ = out;
    let (out, _) = edit_file("/Home/trf2.txt", "ağbğcğd\n", keys("fğ;rĞ,rX"));
    assert_eq!(out, "aXbĞcğd\n");

    let (out, _) = edit_file("/Home/vto.txt", "x = \"merhaba\";\n", keys("vi\"U"));
    assert_eq!(out, "x = \"MERHABA\";\n");

    let (out, _) = edit_file("/Home/vto2.txt", "fn(a, b) + 1\n", keys("lvi(d"));
    assert_eq!(out, "fn() + 1\n");

    // 3. Geri alınca [+] işareti kaybolur ve :q sorunsuz çıkar
    write_file("/Home/mod.txt", b"abc\n");
    let r = run_pvim("/Home/mod.txt", keys("xu:q\n"));
    assert!(r.res.is_ok(), "geri alınca :q çıkabilmeliydi");

    // 4. Uzun düzenleme döngüsünde bellek artışı olmamalı (değiştirilenler Free ile bırakılır)
    write_file("/Home/mem.txt", b"satir bir\nsatir iki\n");
    let mut ev = Vec::new();
    for _ in 0..100 {
        push_str(&mut ev, "A_ek\x1bu");
    }
    push_str(&mut ev, ":q!\n");
    let r = run_pvim("/Home/mem.txt", ev);
    assert!(r.res.is_ok());
    assert!(r.live_bytes < 64 * 1024, "bellek sızıntısı: {} bayt", r.live_bytes);

    // 5. :noh arama vurgusunu ekrandan kaldırır
    write_file("/Home/noh.txt", b"elma armut\n");
    let mut ev = keys("/elma\n");
    ev.push(Event::Abort);
    let r1 = run_pvim("/Home/noh.txt", ev);
    let has_hl1 = (0..20).any(|c| r1.screen.cells[c].bg == 19);
    assert!(has_hl1, "arama vurgusu (bg=19) görünmedi");

    let mut ev = keys("/elma\n:noh\n");
    ev.push(Event::Abort);
    let r2 = run_pvim("/Home/noh.txt", ev);
    let has_hl2 = (0..20).any(|c| r2.screen.cells[c].bg == 19);
    assert!(!has_hl2, ":noh sonrası arama vurgusu kalkmadı");
}
