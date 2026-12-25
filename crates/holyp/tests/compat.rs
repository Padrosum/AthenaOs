//! holyp'nin kendi uyumluluk paketi, çekirdeğe giren kopya üzerinde.
extern crate std;
use std::{format, fs, println, string::String, vec::Vec};

fn tag(src: &str, t: &str) -> Option<String> {
    src.lines().find_map(|l| l.strip_prefix(&format!("// {t}:"))).map(|s| s.trim().replace("\\n", "\n"))
}

#[test]
fn compat() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat");
    for d in ["/compat", "/tmp"] {
        hstd::fs::create_dir(d).unwrap();
    }
    let mut files: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for f in &files {
        let name = f.file_name().unwrap().to_str().unwrap();
        hstd::fs::write(&format!("/compat/{name}"), fs::read(f).unwrap()).unwrap();
    }
    let mut bad = 0;
    let mut ran = 0;
    for f in &files {
        let name = f.file_name().unwrap().to_str().unwrap();
        let src = fs::read_to_string(f).unwrap();
        let Some(want) = tag(&src, "expect") else { continue };
        let args: Vec<String> =
            tag(&src, "args").unwrap_or_default().split_whitespace().map(String::from).collect();
        let stdin = tag(&src, "stdin").unwrap_or_default();
        ran += 1;
        match holyp::exec_source(&src, &format!("/compat/{name}"), &args, stdin.as_bytes()) {
            Ok(out) if out.trim_end() == want.trim_end() => {}
            other => {
                bad += 1;
                println!("{name}: beklenen {want:?}, gelen {other:?}");
            }
        }
    }
    assert!(ran >= 20, "yalnız {ran} dosya çalıştı");
    assert_eq!(bad, 0);
}

#[test]
fn repl_state_and_limits() {
    let mut s = holyp::ReplSession::new_capture();
    s.eval("I64 Sq(I64 x) { return x*x; }").unwrap();
    s.eval("I64 a = 6;").unwrap();
    assert_eq!(s.eval("Sq(a)").unwrap().ans, "36");
    assert_eq!(s.eval("\"ş %d\\n\", a;").unwrap().stdout, "ş 6\n");
    s.eval("I64 R(I64 x) { return R(x+1); }").unwrap();
    assert!(s.eval("R(0)").err().unwrap().message.contains("stack overflow"));
    assert_eq!(s.eval("Exit(0);").err().unwrap().message, holyp::EXIT_MSG);
    assert_eq!(s.eval("Sq(a)+1").unwrap().ans, "37");
}

/// Konakta `hal::Mem` 1 GB der. Boyunu programın seçtiği her istek hata olmalı, oturum sürmeli.
#[test]
fn memory_limit() {
    let mut s = holyp::ReplSession::new_capture();
    s.eval("U8 b[16]; class Big { I64 a[4000000000]; };").unwrap();
    s.eval("U0 Frame() { U8 a[900000000]; a[0] = 1; }").unwrap();
    for src in [
        "MAlloc(1<<40);",
        "CAlloc(0x7FFFFFFFFFFFFFFF);",
        "MAlloc(sizeof(Big));",
        "MemSet(b, 0, 1<<40);",
        "SysRead(0, b, 1<<40);",
        "\"%1000000000d\\n\", 1;",
        "StrPrint(\"%99999999999999999999999d\", 1);",
        "Frame();",
        "while (1) MAlloc(1<<29);",
    ] {
        let Err(e) = s.eval(src) else { panic!("{src}: hata bekleniyordu") };
        assert!(e.message.contains("OutMem") && e.span.is_some(), "{src}: {e:?}");
    }
    assert!(s.eval("MemCpy(b, \"abc\", 1<<40);").is_err());
    assert_eq!(s.eval("StrLen(StrPrint(\"%.99999999999f\", 1.5));").unwrap().ans, "65537");
    for src in ["U8 a[1<<40];", "U8 a[5000000000];", "I64 a[4294967297];", "Big g;", "{ I64 a[2000000000]; }"] {
        assert!(s.eval(src).is_err(), "{src}");
    }
    // Yakalanabilir ve arkasından program sürer.
    let out = s.eval("try { MAlloc(1<<40); } catch { \"%d\\n\", Fs->except_ch == 'OutMem'; } \"son\\n\";");
    assert_eq!(out.unwrap().stdout, "1\nson\n");
    // try'dan return ile çıkmak geride yakalayıcı bırakmaz.
    s.eval("U0 Ret() { try { return; } catch \"eski\\n\"; }").unwrap();
    let e = s.eval("Ret; MAlloc(1<<40);").err().unwrap();
    assert!(e.message.contains("OutMem"), "{e:?}");
    // Hata bu satırda ayrılanları bırakır, öncekilere dokunmaz.
    s.eval("U8 *p = MAlloc(100); p[5] = 7; U8 *q;").unwrap();
    assert!(s.eval("q = MAlloc(1000); MAlloc(1<<40);").is_err());
    assert_eq!(s.eval("p[5];").unwrap().ans, "7");
    assert!(s.eval("q[0];").err().unwrap().message.contains("use after free"));
    s.eval("q = MAlloc(8); q[0] = 3; p[5] = q[0];").unwrap();
    assert_eq!(s.eval("p[5];").unwrap().ans, "3");
}
