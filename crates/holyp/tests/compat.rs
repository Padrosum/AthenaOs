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
