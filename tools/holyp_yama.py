#!/usr/bin/env python3
"""holyp kaynaklarını crates/holyp içine alır ve çekirdek yamalarını uygular.

Kullanım: tools/holyp_yama.py ~/Projects/holyp
lib.rs, include.rs, host.rs ve yardim.rs bize aittir, bunlara dokunmaz.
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
        let (d, p) = path.rsplit_once('/').unwrap_or((".", path));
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

# --- Ctrl+Alt+C. run_fast her turda en çok 1024 işlem yapar.
sub("vm", """        loop {
            self.run_fast();
""", """        let mut n = 0u32;
        loop {
            n = n.wrapping_add(1);
            if n & 0x1F == 0 && (std::hal::get().interrupted)() {
                return Err(self.err("interrupted (Ctrl+Alt+C)"));
            }
            self.run_fast();
""")

# --- Bellek sınırı: boyunu programın belirlediği her ayırma önce `memory::room`a sorar
sub("memory", "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub struct Ptr {", """/// `Error::message`; `Vm::run` bunu tanır, HolyC'de `OutMem` olarak fırlatır.
pub const NO_MEM: &str = "Bellek yetmiyor (OutMem)";

/// `n` bayt, sisteme ayrılan paya dokunmadan verilebilir mi?
pub fn room(n: usize) -> Result<()> {
    if (std::hal::get().mem)().fits(n) {
        return Ok(());
    }
    Err(Error::msg(NO_MEM))
}

/// Tek blok değil, toplamı `n` eden parçalar için.
pub fn room_parts(n: usize) -> Result<()> {
    if (std::hal::get().mem)().fits_parts(n) {
        return Ok(());
    }
    Err(Error::msg(NO_MEM))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ptr {""")
sub("memory", "    free_ids: VecDeque<u32>,\n}", "    free_ids: VecDeque<u32>,\n"
    "    /// Son verilen kuşak. Hep arttığı için blokların yaşını da söyler.\n    clock: u64,\n}")
sub("memory", "            free_ids: VecDeque::new(),\n", "            free_ids: VecDeque::new(),\n            clock: 0,\n")
sub("memory", "    pub fn alloc(&mut self, bytes: Vec<u8>) -> u32 {\n", """    /// `n` baytlık yeni bloğa ve onun kaydına yer var mı?
    fn room(&mut self, n: usize) -> Result<()> {
        let len = self.blocks.len();
        if self.free_ids.len() >= FREE_QUARANTINE || len < self.blocks.capacity() {
            return room(n);
        }
        // `Ptr::pack` blok numarasına 23 bit ayırır.
        let cap = (len * 2).clamp(256, 1 << 23);
        if len >= cap {
            return Err(Error::msg(NO_MEM));
        }
        room(n.saturating_add(cap * 48))?;
        self.blocks.reserve_exact(cap - len);
        self.gens.reserve_exact(cap - len);
        // `free` bellek istemesin.
        self.free_ids.reserve_exact(cap - self.free_ids.len());
        Ok(())
    }

    pub fn now(&self) -> u64 {
        self.clock
    }

    /// `now()` alındıktan sonra ayrılan bütün blokları bırakır.
    pub fn free_since(&mut self, then: u64) {
        for (b, g) in self.blocks.iter_mut().zip(&self.gens) {
            if *g > then {
                *b = None;
            }
        }
        let n = self.blocks.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        self.blocks.truncate(n);
        self.gens.truncate(n);
        self.free_ids = VecDeque::new();
        self.blocks.shrink_to_fit();
        self.gens.shrink_to_fit();
        self.free_ids.reserve_exact(self.blocks.capacity());
        let blocks = &self.blocks;
        self.free_ids.extend((0..n as u32).filter(|i| blocks[*i as usize].is_none()));
    }

    /// `data` ile `end`in ardışık kopyası.
    pub fn alloc_copy(&mut self, data: &[u8], end: &[u8]) -> Result<u32> {
        self.room(data.len() + end.len())?;
        Ok(self.alloc([data, end].concat()))
    }

    fn alloc(&mut self, bytes: Vec<u8>) -> u32 {
        self.clock += 1;
""")
sub("memory", "self.gens[idx] = self.gens[idx].wrapping_add(1);", "self.gens[idx] = self.clock;")
sub("memory", "self.gens.push(1);", "self.gens.push(self.clock);")
sub("memory", "    pub fn alloc_zero(&mut self, n: usize) -> u32 {\n        self.alloc(vec![0u8; n])\n",
    "    pub fn alloc_zero(&mut self, n: usize) -> Result<u32> {\n        self.room(n)?;\n        Ok(self.alloc(vec![0u8; n]))\n")

# Vm'de ayıranlar artık hata döndürebilir.
def result(name, args, ret="Value"):
    """İşlevin dönüşünü `Result` yapar; gövdesi tek `Value::Ptr(Ptr { .. })` ile biter."""
    a = src["vm"].index(f"    pub fn {name}(&mut self, {args}) -> {ret} {{\n")
    b = src["vm"].index("\n    }\n", a)
    body = src["vm"][a:b].replace(f"-> {ret} {{", f"-> Result<{ret}> {{")
    i = body.rindex("        Value::Ptr(Ptr {")
    src["vm"] = src["vm"][:a] + body[:i] + "        Ok(" + body[i:].lstrip() + ")" + src["vm"][b:]


result("malloc", "size: usize")
result("intern_str", "s: &str")
result("alloc_bytes", "data: &[u8]")
sub("vm", "self.heap.alloc_zero(size);", "self.heap.alloc_zero(size)?;")
sub("vm", "        let mut bytes = s.as_bytes().to_vec();\n        bytes.push(0);\n        let id = self.heap.alloc(bytes);\n",
    "        let id = self.heap.alloc_copy(s.as_bytes(), &[0])?;\n")
sub("vm", "        let mut bytes = data.to_vec();\n        if bytes.last() != Some(&0) {\n            bytes.push(0);\n        }\n        let id = self.heap.alloc(bytes);\n",
    "        let end: &[u8] = if data.last() == Some(&0) { &[] } else { &[0] };\n        let id = self.heap.alloc_copy(data, end)?;\n")
sub("vm", "self.heap.alloc(buf)", "self.heap.alloc_copy(&buf, &[])?")
sub("vm", "self.intern_str(&s);", "self.intern_str(&s)?;", 2)
sub("vm", "ptrs.push(self.intern_str(a));", "ptrs.push(self.intern_str(a)?);")
sub("vm", "= self.intern_str(s) else", "= self.intern_str(s)? else", 2)
src["runtime"] = re.sub(r"Ok\((vm\.(?:malloc|intern_str|alloc_bytes)\(&?\w+\))\)", r"\1", src["runtime"])

# Geçici kopyalar
sub("vm", "        let mut buf = vec![0u8; n];\n", "        memory::room(n)?;\n        let mut buf = vec![0u8; n];\n", 2)
sub("vm", "        let bytes = vec![val; n];\n", "        memory::room(n)?;\n        let bytes = vec![val; n];\n")
sub("vm", "        Ok(slice[start..end].to_vec())\n",
    "        if n > 4096 {\n            memory::room(n)?;\n        }\n        Ok(slice[start..end].to_vec())\n")

sub("vm", "        let mut o = OpenOptions::new();\n",
    "        if self.files.len() == self.files.capacity() {\n            memory::room((self.files.len() + 1) * 128)?;\n        }\n"
    "        let mut o = OpenOptions::new();\n")

# Genel değişkenler ve çerçeveler. Küçük çerçeveler sınanmaz: en çok 1024 kat, çağrı hızlı kalsın.
sub("vm", "    pub fn load_compiled(&mut self, compiled: &Compiled) {\n        self.reload_compiled(compiled, false);\n",
    "    pub fn load_compiled(&mut self, compiled: &Compiled) -> Result<()> {\n        self.reload_compiled(compiled, false)\n")
sub("vm", "    pub fn reload_compiled(&mut self, compiled: &Compiled, keep_globals: bool) {\n",
    "    pub fn reload_compiled(&mut self, compiled: &Compiled, keep_globals: bool) -> Result<()> {\n"
    "        memory::room(compiled.global_size as usize)?;\n")
sub("vm", "                .insert(name.clone(), Value::Fun(Rc::clone(fun)));\n        }\n    }\n",
    "                .insert(name.clone(), Value::Fun(Rc::clone(fun)));\n        }\n        Ok(())\n    }\n")
sub("vm", "        self.prepare_function(func);\n        self.run()\n", """        self.stack.clear();
        self.frames.clear();
        self.handlers.clear();
        memory::room(func.frame_size as usize)?;
        self.prepare_function(func);
        let start = self.heap.now();
        let r = self.run();
        // Belleği tüketen program bıraktığı yerde durursa öbür pencereler de çalışamaz.
        if r.as_ref().is_err_and(|e| e.message == memory::NO_MEM) {
            self.frames.clear();
            self.spare_mem.clear();
            self.heap.free_since(start);
        }
        r
""")
sub("vm", "                let mut mem = self.spare_mem.pop().unwrap_or_default();\n",
    "                if func.frame_size > 4096 {\n                    memory::room(func.frame_size as usize)?;\n                }\n"
    "                let mut mem = self.spare_mem.pop().unwrap_or_default();\n")
sub("vm", "if self.spare_mem.len() < 64 {", "if self.spare_mem.len() < 64 && frame.mem.capacity() <= 1 << 16 {")
sub("vm", """            self.run_fast();
            if let Some(v) = self.exec_current_op()? {
                return Ok(v);
            }
""", """            // `room`a sormayan küçük sızıntılar (açık dosyalar vb.) da burada durur.
            if n & 0x1F == 0 && (std::hal::get().mem)().low() {
                return Err(self.err(memory::NO_MEM));
            }
            self.run_fast();
            match self.exec_current_op() {
                Ok(None) => {}
                Ok(Some(v)) => return Ok(v),
                Err(e) if e.message == memory::NO_MEM => {
                    let e = self.err(memory::NO_MEM);
                    self.do_throw(i64::from_le_bytes(*b"OutMem\\0\\0")).map_err(|_| e)?;
                }
                Err(e) => return Err(e),
            }
""")

# try'dan return ya da break ile çıkılınca yakalayıcı listede kalıp birikiyordu
sub("vm", "                let frame = self.frames.pop().unwrap();\n                self.stack.truncate(frame.base);\n                if ",
    "                let frame = self.frames.pop().unwrap();\n                self.stack.truncate(frame.base);\n"
    "                while self.handlers.last().is_some_and(|h| h.frame_i >= self.frames.len()) {\n"
    "                    self.handlers.pop();\n                }\n                if ")
sub("vm", "                self.handlers.push(TryHandler {\n                    catch_ip: ip as usize,\n                    frame_i: self.frames.len() - 1,\n",
    "                let (catch_ip, frame_i) = (ip as usize, self.frames.len() - 1);\n"
    "                let same = |h: &TryHandler| h.frame_i == frame_i && h.catch_ip == catch_ip;\n"
    "                if let Some(i) = self.handlers.iter().rposition(same) {\n"
    "                    self.handlers.truncate(i);\n                }\n"
    "                self.handlers.push(TryHandler {\n                    catch_ip,\n                    frame_i,\n")

# Metin: yazılan argümanlar, genişlik ve basamak sayısı, #exe'de biriken çıktı
sub("vm", "    pub fn write_str(&mut self, s: &str) {\n        if self.capture {\n            self.captured.push_str(s);\n        }\n",
    "    pub fn write_str(&mut self, s: &str) -> Result<()> {\n        if self.capture {\n"
    "            memory::room((self.captured.len() + s.len()) * 2)?;\n            self.captured.push_str(s);\n        }\n")
sub("vm", "        let _ = self.out.flush();\n", "        let _ = self.out.flush();\n        Ok(())\n")
sub("vm", "self.write_str(&s);", "self.write_str(&s)?;")
sub("vm", "self.write_str(&put_chars(v.as_i64()));", "self.write_str(&put_chars(v.as_i64()))?;")
sub("vm", "self.write_str(&String::from_utf8_lossy(&buf));", "self.write_str(&String::from_utf8_lossy(&buf))?;")
src["runtime"] = re.sub(r"(            vm\.write_str\(.*\));\n", r"\1?;\n", src["runtime"])
sub("runtime", "            vm.stream_buf.push_str(&s);\n",
    "            memory::room((vm.stream_buf.len() + s.len()) * 2)?;\n            vm.stream_buf.push_str(&s);\n")
sub("runtime", """            let rest: Vec<_> = rest
                .iter()
                .map(|a| match a {
                    Value::Ptr(_) => Value::Str(vm.stringify(a).into()),
                    _ => a.clone(),
                })
                .collect();
""", "            let rest = vm.str_args(rest)?;\n", 3)
sub("vm", """                let args: Vec<Value> = args
                    .into_iter()
                    .map(|a| match &a {
                        Value::Ptr(_) => Value::Str(self.stringify(&a).into()),
                        _ => a,
                    })
                    .collect();
""", "                let args = self.str_args(&args)?;\n")
sub("vm", "    pub fn read_cstr(&self", """    /// `%s` için işaretçilerin gösterdiği metinler; her biri en çok 1 MB (`read_cstr`).
    pub fn str_args(&self, args: &[Value]) -> Result<Vec<Value>> {
        let text = |a: &Value| match a {
            Value::Ptr(_) => {
                memory::room(1 << 16)?;
                Ok(Value::Str(self.stringify(a).into()))
            }
            _ => Ok(a.clone()),
        };
        args.iter().map(text).collect()
    }

    pub fn read_cstr(&self""")
sub("runtime", "            width = width * 10 + (chars[i] as usize - '0' as usize);",
    "            width = width.saturating_mul(10).saturating_add(chars[i] as usize - '0' as usize);")
sub("runtime", "                p = p * 10 + (chars[i] as usize - '0' as usize);",
    "                p = p.saturating_mul(10).saturating_add(chars[i] as usize - '0' as usize);")
sub("runtime", "            prec = Some(p);\n",
    "            // Rust'ın biçimleyicisi fazlasında panikler.\n            prec = Some(p.min(u16::MAX as usize));\n")
sub("runtime", "        let piece = match spec {\n", """        let text = if let Some(Value::Str(s)) = arg { s.len() } else { 0 };
        let len = out.len() + text + prec.unwrap_or(0);
        memory::room(width.saturating_add(len).saturating_mul(4))?;
        let piece = match spec {
""")
sub("runtime", "    let chars: Vec<char> = fmt.chars().collect();\n",
    "    memory::room(fmt.len() * 8)?;\n    let chars: Vec<char> = fmt.chars().collect();\n")
sub("runtime", "use crate::error::{Error, Result};\n", "use crate::error::{Error, Result};\nuse crate::memory;\n")

# Kaynak: sözcük başına ayrılan yer kaynaktan çok büyüktür
sub("lexer", "        let mut tokens = Vec::new();\n        loop {\n",
    "        crate::memory::room(self.src.len() * 16)?;\n        let mut tokens = Vec::new();\n        loop {\n"
    "            if tokens.len() == tokens.capacity() {\n"
    "                crate::memory::room(tokens.len() * 4 * size_of::<Token>())?;\n            }\n")

# Dizi boyları: u32'ye sığmayan boy küçülmesin, 1 GB'ı aşan dizi yerinde geri çevrilsin
sub("layout", "    (n + align - 1) & !(align - 1)", "    n.saturating_add(align - 1) & !(align - 1)")
sub("layout", "saturating_mul(*n as u32)", "saturating_mul(u32::try_from(*n).unwrap_or(u32::MAX))")
sub("layout", "            off += fsize;\n", "            off = off.saturating_add(fsize);\n")
sub("compiler", "self.frame_top += size.max(1);", "self.frame_top = self.frame_top.saturating_add(size.max(1));")
sub("compiler", "self.global_size += size.max(1);", "self.global_size = self.global_size.saturating_add(size.max(1));")
sub("compiler", "                ty = Ty::Array(Box::new(elem), Some(n));\n            }\n",
    """                ty = Ty::Array(Box::new(elem), Some(n));
                if layout::ty_size(&ty, &self.layouts) > 1 << 30 {
                    return Err(Error::at(at.clone(), format!("`{}` dizisi çok büyük", v.name)));
                }
            }
""")
sub("compiler", "                let n = match len {\n                    Expr::Int(n, _) => *n,\n",
    "                let (n, at) = match len {\n                    Expr::Int(n, at) => (*n, at),\n")
sub("repl", "    capture: bool,\n}", "    capture: bool,\n    /// Son derlemenin tuttuğu bellek; saklanan tanımlar her satırda yeniden derlenir.\n    cost: usize,\n}")
sub("repl", "            capture: false,\n", "            capture: false,\n            cost: 0,\n")
sub("repl", "            capture: true,\n", "            capture: true,\n            cost: 0,\n")
sub("repl", "        let program = parse_repl(src, &self.sticky)?;\n",
    "        crate::memory::room_parts(self.cost * 2)?;\n        let before = (std::hal::get().mem)().free;\n"
    "        let program = parse_repl(src, &self.sticky)?;\n")
sub("repl", "        self.vm.reload_compiled(", "        self.cost = before.saturating_sub((std::hal::get().mem)().free);\n        self.vm.reload_compiled(")
sub("repl", "self.vm.reload_compiled(&compiled, true);", "self.vm.reload_compiled(&compiled, true)?;")
sub("repl", "self.vm.write_str(&compiled.exe_stdout);", "self.vm.write_str(&compiled.exe_stdout)?;")

# --- REPL: #include ayrıştırıcıda çözülüyor, döngü çekirdekte
cut("repl", "                    let Some(src) =\n", "                    for it in inc.items {",
    '''                    let Some(inc) = crate::include::resolve_include("", &path) else {
                        return Err(Error::at(span, format!("cannot #include \\"{path}\\"")));
                    };
                    let inc = crate::parse_source(&inc.src, &inc.key)?;
''')
sub("repl", "    sticky: Vec<Item>,\n", "    pub(crate) sticky: Vec<Item>,\n")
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
