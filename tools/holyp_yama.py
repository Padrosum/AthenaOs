#!/usr/bin/env python3
"""holyp kaynaklarını crates/holyp içine alır ve çekirdek yamalarını uygular.

Kullanım: tools/holyp_yama.py ~/Projects/holyp
lib.rs, include.rs ve host.rs bize aittir, bunlara dokunmaz.
Yukarı akışta yamalanan bir yer değişmişse sessizce geçmez, durur.
"""
import pathlib, re, shutil, sys

if len(sys.argv) != 2:
    sys.exit(__doc__)
up = pathlib.Path(sys.argv[1])
here = pathlib.Path(__file__).resolve().parent.parent / "crates/holyp"
FILES = "ast compiler error layout lexer memory parser repl runtime token value vm".split()
src = {f: (up / f"src/{f}.rs").read_text() for f in FILES}


def sub(f, old, new, count=1):
    if src[f].count(old) != count:
        sys.exit(f"{f}.rs: {src[f].count(old)} eşleşme, beklenen {count}:\n{old}")
    src[f] = src[f].replace(old, new)


def cut(f, start, end, new):
    """start'tan (dahil) end'e (hariç) kadar olan bölümü değiştirir."""
    a = src[f].index(start)
    b = src[f].index(end, a)
    src[f] = src[f][:a] + new + src[f][b:]


# --- Çekirdek işlevleri
sub("value", "pub enum NativeId {\n", "pub enum NativeId {\n    Host(u16),\n")
sub("compiler", "pub fn native_sigs() -> Vec<(&'static str, u8, bool)> {\n    vec![",
    "pub fn native_sigs() -> Vec<(&'static str, u8, bool)> {\n    let mut v = vec![")
a = src["compiler"].index("let mut v = vec![")
b = src["compiler"].index("\n    ]\n}", a)
src["compiler"] = (src["compiler"][:b]
    + "\n    ];\n    v.extend(crate::host::all().iter().map(|h| (h.name, h.arity, false)));\n    v\n}"
    + src["compiler"][b + len("\n    ]\n}"):])
sub("runtime", '    vm.globals.insert("TRUE".into()',
    '    for (i, h) in crate::host::all().iter().enumerate() {\n'
    '        vm.globals.insert(h.name.to_string(), Value::Native(Host(i as u16)));\n'
    '    }\n    vm.globals.insert("TRUE".into()')
sub("runtime", "    match id {\n        NativeId::Print =>",
    "    match id {\n        NativeId::Host(i) => (crate::host::all()[i as usize].run)(vm, args),\n"
    "        NativeId::Print =>")

# --- std karşılıkları
sub("runtime", "std::process::exit(arg(args, 0)?.as_i64() as i32);", "Err(Error::msg(crate::EXIT_MSG))")
sub("runtime", "std::path::Path::new(&path).is_file()", "std::fs::is_file(&path)")
sub("runtime", "std::path::Path::new(&path).is_dir()", "std::fs::is_dir(&path)")
sub("runtime", "std::fs::metadata(&path)", "std::fs::file_size(&path)")
sub("runtime", "Ok(m) => Ok(Value::I64(m.len() as i64))", "Ok(n) => Ok(Value::I64(n as i64))")
cut("runtime", "        NativeId::Now => {", "        NativeId::StrPrint =>",
    "        NativeId::Now => Ok(Value::I64((std::hal::get().now_ms)())),\n"
    "        // Çekirdekte ortam değişkeni yok.\n"
    "        NativeId::GetEnv => Ok(Value::Nil),\n")
i = src["runtime"].index("fn dir_listing(")
src["runtime"] = src["runtime"][:i] + '''fn dir_listing(path: &str, recurse: bool) -> Option<String> {
    let (root, pat) = if has_glob(path) {
        let (d, p) = path.rsplit_once('/').unwrap_or(("", path));
        (d, Some(p))
    } else {
        (path, None)
    };
    if !std::fs::is_dir(root) {
        return None;
    }
    let mut names = Vec::new();
    collect_dir(root, recurse, pat, "", &mut names);
    names.sort();
    Some(names.join("\\n"))
}

fn collect_dir(dir: &str, recurse: bool, pat: Option<&str>, prefix: &str, out: &mut Vec<String>) {
    for (name, is_dir) in std::fs::read_dir(dir).unwrap_or_default() {
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if is_dir && recurse {
            collect_dir(&format!("{dir}/{name}"), true, pat, &rel, out);
        } else if pat.is_none_or(|p| glob_match(p, &name)) {
            out.push(rel);
        }
    }
}
'''

# --- Ctrl+Alt+C ve sınırsız özyineleme
sub("vm", '''        loop {
            if let Some(v) = self.exec_current_op()? {
                return Ok(v);
            }
        }''', '''        let mut n = 0u32;
        loop {
            n = n.wrapping_add(1);
            if n & 0x3FF == 0 {
                if (std::hal::get().interrupted)() {
                    return Err(self.err("interrupted (Ctrl+Alt+C)"));
                }
                if self.frames.len() > 20_000 {
                    return Err(self.err("stack overflow"));
                }
            }
            if let Some(v) = self.exec_current_op()? {
                return Ok(v);
            }
        }''')

# --- REPL: #include ayrıştırıcıda çözülüyor, döngü çekirdekte
cut("repl", "                    let Some(src) =\n", "                    for it in inc.items {",
    '''                    let Some(inc) = crate::include::resolve_include("", &path) else {
                        return Err(Error::at(span, format!("cannot #include \\"{path}\\"")));
                    };
                    let inc = parse_source(&inc.src, &inc.key)?;
''')
cut("repl", "pub fn run_repl(", "fn balanced(", "")
sub("repl", "fn balanced(", "pub fn balanced(")
sub("repl", "use std::io::{BufRead, Write};\n", "")

for f in FILES:
    (here / f"src/{f}.rs").write_text(
        "#[allow(unused_imports)]\nuse std::prelude::*;\n" + src[f])
shutil.copytree(up / "prelude", here / "prelude", dirs_exist_ok=True)
shutil.copy(up / "LICENSE", here / "LICENSE")
ver = re.search(r'version = "(.+?)"', (up / "Cargo.toml").read_text())[1]
print(f"holyp {ver} alındı")
