#[allow(unused_imports)]
use std::prelude::*;
use crate::error::{Error, Result};
use crate::value::{NativeId, Value};
use crate::vm::Vm;

pub fn register_natives(vm: &mut Vm) {
    use NativeId::*;
    for (name, id) in [
        ("Print", Print),
        ("PutChars", PutChars),
        ("PutS", PutS),
        ("ToI64", ToI64),
        ("ToF64", ToF64),
        ("ToBool", ToBool),
        ("MAlloc", MAlloc),
        ("CAlloc", CAlloc),
        ("Free", Free),
        ("MSize", MSize),
        ("StrLen", StrLen),
        ("StrCmp", StrCmp),
        ("StrCpy", StrCpy),
        ("StrNew", StrNew),
        ("Abs", Abs),
        ("Sqrt", Sqrt),
        ("Sin", Sin),
        ("Cos", Cos),
        ("Tan", Tan),
        ("Floor", Floor),
        ("Ceil", Ceil),
        ("Round", Round),
        ("Rand", Rand),
        ("Seed", Seed),
        ("Sleep", Sleep),
        ("Exit", Exit),
        ("MemSet", MemSet),
        ("MemCpy", MemCpy),
        ("SysOpen", SysOpen),
        ("SysClose", SysClose),
        ("SysRead", SysRead),
        ("SysWrite", SysWrite),
        ("FileRead", FileRead),
        ("FileWrite", FileWrite),
        ("FileExists", FileExists),
        ("Now", Now),
        ("GetEnv", GetEnv),
        ("StrPrint", StrPrint),
        ("StreamPrint", StreamPrint),
        ("GetChar", GetChar),
        ("GetS", GetS),
        ("Dir", Dir),
        ("IsDir", IsDir),
        ("MkDir", MkDir),
        ("Del", Del),
        ("Copy", Copy),
        ("Move", Move),
        ("RmDir", RmDir),
        ("FileSize", FileSize),
    ] {
        vm.globals.insert(name.to_string(), Value::Native(id));
    }
    for (i, h) in crate::host::all().iter().enumerate() {
        vm.globals.insert(h.name.to_string(), Value::Native(Host(i as u16)));
    }
    vm.globals.insert("TRUE".into(), Value::Bool(true));
    vm.globals.insert("FALSE".into(), Value::Bool(false));
    vm.globals.insert("NULL".into(), Value::Nil);
    vm.globals.insert("ON".into(), Value::Bool(true));
    vm.globals.insert("OFF".into(), Value::Bool(false));
}

fn arg(args: &[Value], i: usize) -> Result<&Value> {
    args.get(i)
        .ok_or_else(|| Error::msg(format!("missing argument {i}")))
}

pub fn dispatch(vm: &mut Vm, id: NativeId, args: &[Value]) -> Result<Value> {
    match id {
        NativeId::Host(i) => (crate::host::all()[i as usize].run)(vm, args),
        NativeId::Print => {
            let fmt = match args.first() {
                Some(v) => vm.stringify(v),
                None => String::new(),
            };
            let rest = if args.is_empty() { &[] } else { &args[1..] };
            let rest: Vec<_> = rest
                .iter()
                .map(|a| match a {
                    Value::Ptr(_) => Value::Str(vm.stringify(a).into()),
                    _ => a.clone(),
                })
                .collect();
            let s = format_print(&fmt, &rest)?;
            vm.write_str(&s);
            Ok(Value::Nil)
        }
        NativeId::PutChars => {
            let n = arg(args, 0)?.as_i64();
            let mut bytes = Vec::new();
            let mut x = n as u64;
            if x == 0 {
                bytes.push(0);
            }
            while x != 0 {
                bytes.push((x & 0xFF) as u8);
                x >>= 8;
            }
            vm.write_str(&String::from_utf8_lossy(&bytes).replace('\0', ""));
            Ok(Value::Nil)
        }
        NativeId::PutS => {
            vm.write_str(&vm.stringify(arg(args, 0)?));
            Ok(Value::Nil)
        }
        NativeId::ToI64 => Ok(Value::I64(arg(args, 0)?.as_i64())),
        NativeId::ToF64 => Ok(Value::F64(arg(args, 0)?.as_f64())),
        NativeId::ToBool => Ok(Value::Bool(arg(args, 0)?.is_truthy())),
        NativeId::MAlloc => {
            let n = arg(args, 0)?.as_i64().max(0) as usize;
            Ok(vm.malloc(n))
        }
        NativeId::CAlloc => {
            let n = arg(args, 0)?.as_i64().max(0) as usize;
            Ok(vm.malloc(n))
        }
        NativeId::Free => vm.free_ptr(arg(args, 0)?),
        NativeId::MSize => Ok(Value::I64(vm.msize(arg(args, 0)?))),
        NativeId::StrLen => Ok(Value::I64(vm.stringify(arg(args, 0)?).len() as i64)),
        NativeId::StrCmp => {
            let a = vm.stringify(arg(args, 0)?);
            let b = vm.stringify(arg(args, 1)?);
            Ok(Value::I64(match a.cmp(&b) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            }))
        }
        NativeId::StrNew => {
            let s = vm.stringify(arg(args, 0)?);
            Ok(vm.intern_str(&s))
        }
        NativeId::StrCpy => {
            let dst = arg(args, 0)?.clone();
            let src = vm.stringify(arg(args, 1)?);
            let n = src.len() + 1;
            let tmp = vm.intern_str(&src);
            vm.memcpy(&dst, &tmp, n)
        }
        NativeId::Abs => {
            let v = arg(args, 0)?;
            if v.is_float() {
                Ok(Value::F64(v.as_f64().abs()))
            } else {
                Ok(Value::I64(v.as_i64().saturating_abs()))
            }
        }
        NativeId::Sqrt => Ok(Value::F64(arg(args, 0)?.as_f64().sqrt())),
        NativeId::Sin => Ok(Value::F64(arg(args, 0)?.as_f64().sin())),
        NativeId::Cos => Ok(Value::F64(arg(args, 0)?.as_f64().cos())),
        NativeId::Tan => Ok(Value::F64(arg(args, 0)?.as_f64().tan())),
        NativeId::Floor => Ok(Value::F64(arg(args, 0)?.as_f64().floor())),
        NativeId::Ceil => Ok(Value::F64(arg(args, 0)?.as_f64().ceil())),
        NativeId::Round => Ok(Value::F64(arg(args, 0)?.as_f64().round())),
        NativeId::Rand => Ok(Value::I64((vm.rng_next() >> 1) as i64)),
        NativeId::Seed => {
            vm.seed(arg(args, 0)?.as_u64());
            Ok(Value::Nil)
        }
        NativeId::Sleep => {
            vm.sleep_ms(arg(args, 0)?.as_u64());
            Ok(Value::Nil)
        }
        NativeId::Exit => {
            Err(Error::msg(crate::EXIT_MSG))
        }
        NativeId::MemSet => {
            let dst = arg(args, 0)?;
            let val = arg(args, 1)?.as_i64() as u8;
            let n = arg(args, 2)?.as_i64().max(0) as usize;
            vm.memset(dst, val, n)
        }
        NativeId::MemCpy => {
            let dst = arg(args, 0)?.clone();
            let src = arg(args, 1)?.clone();
            let n = arg(args, 2)?.as_i64().max(0) as usize;
            vm.memcpy(&dst, &src, n)
        }
        NativeId::SysOpen => {
            let path = vm.stringify(arg(args, 0)?);
            let mode = arg(args, 1)?.as_i64();
            vm.sys_open(&path, mode)
        }
        NativeId::SysClose => Ok(vm.sys_close(arg(args, 0)?.as_i64())),
        NativeId::SysRead => {
            let fd = arg(args, 0)?.as_i64();
            let dst = arg(args, 1)?.clone();
            let n = arg(args, 2)?.as_i64().max(0) as usize;
            vm.sys_read(fd, &dst, n)
        }
        NativeId::SysWrite => {
            let fd = arg(args, 0)?.as_i64();
            let src = arg(args, 1)?.clone();
            let n = arg(args, 2)?.as_i64().max(0) as usize;
            vm.sys_write(fd, &src, n)
        }
        NativeId::FileRead => {
            let path = vm.stringify(arg(args, 0)?);
            match std::fs::read(&path) {
                Ok(bytes) => Ok(vm.alloc_bytes(&bytes)),
                Err(_) => Ok(Value::Nil),
            }
        }
        NativeId::FileWrite => {
            let path = vm.stringify(arg(args, 0)?);
            let n = arg(args, 2)?.as_i64().max(0) as usize;
            let buf = vm.copy_from(arg(args, 1)?, n)?;
            match std::fs::write(&path, buf) {
                Ok(()) => Ok(Value::I64(n as i64)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::FileExists => {
            let path = vm.stringify(arg(args, 0)?);
            Ok(Value::Bool(std::fs::is_file(&path)))
        }
        NativeId::Now => Ok(Value::I64((std::hal::get().now_ms)())),
        // Çekirdekte ortam değişkeni yok.
        NativeId::GetEnv => Ok(Value::Nil),
        NativeId::StrPrint => {
            let fmt = match args.first() {
                Some(v) => vm.stringify(v),
                None => String::new(),
            };
            let rest = if args.is_empty() { &[] } else { &args[1..] };
            let rest: Vec<_> = rest
                .iter()
                .map(|a| match a {
                    Value::Ptr(_) => Value::Str(vm.stringify(a).into()),
                    _ => a.clone(),
                })
                .collect();
            let s = format_print(&fmt, &rest)?;
            Ok(vm.intern_str(&s))
        }
        NativeId::StreamPrint => {
            if !vm.exe_mode {
                return Err(Error::msg(
                    "StreamPrint is only valid inside #exe {} (compile-time)",
                ));
            }
            let fmt = match args.first() {
                Some(v) => vm.stringify(v),
                None => String::new(),
            };
            let rest = if args.is_empty() { &[] } else { &args[1..] };
            let rest: Vec<_> = rest
                .iter()
                .map(|a| match a {
                    Value::Ptr(_) => Value::Str(vm.stringify(a).into()),
                    _ => a.clone(),
                })
                .collect();
            let s = format_print(&fmt, &rest)?;
            vm.stream_buf.push_str(&s);
            Ok(Value::Nil)
        }
        NativeId::GetChar => {
            let buf = vm.read_stdin(1)?;
            if buf.is_empty() {
                Ok(Value::I64(-1))
            } else {
                Ok(Value::I64(buf[0] as i64))
            }
        }
        NativeId::GetS => match vm.read_stdin_line()? {
            Some(s) => Ok(vm.intern_str(&s)),
            None => Ok(Value::Nil),
        },
        NativeId::Dir => {
            let path = vm.stringify(arg(args, 0)?);
            let recurse = args.get(1).is_some_and(|v| v.is_truthy());
            match dir_listing(&path, recurse) {
                Some(s) => Ok(vm.intern_str(&s)),
                None => Ok(Value::Nil),
            }
        }
        NativeId::IsDir => {
            let path = vm.stringify(arg(args, 0)?);
            Ok(Value::Bool(std::fs::is_dir(&path)))
        }
        NativeId::MkDir => {
            let path = vm.stringify(arg(args, 0)?);
            match std::fs::create_dir(&path) {
                Ok(()) => Ok(Value::I64(0)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::Del => {
            let path = vm.stringify(arg(args, 0)?);
            match std::fs::remove_file(&path) {
                Ok(()) => Ok(Value::I64(0)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::Copy => {
            let src = vm.stringify(arg(args, 0)?);
            let dst = vm.stringify(arg(args, 1)?);
            match std::fs::copy(&src, &dst) {
                Ok(n) => Ok(Value::I64(n as i64)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::Move => {
            let src = vm.stringify(arg(args, 0)?);
            let dst = vm.stringify(arg(args, 1)?);
            match std::fs::rename(&src, &dst) {
                Ok(()) => Ok(Value::I64(0)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::RmDir => {
            let path = vm.stringify(arg(args, 0)?);
            match std::fs::remove_dir(&path) {
                Ok(()) => Ok(Value::I64(0)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
        NativeId::FileSize => {
            let path = vm.stringify(arg(args, 0)?);
            match std::fs::file_size(&path) {
                Ok(n) => Ok(Value::I64(n as i64)),
                Err(_) => Ok(Value::I64(-1)),
            }
        }
    }
}

pub fn format_print(fmt: &str, args: &[Value]) -> Result<String> {
    let mut out = String::new();
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    let mut ai = 0;
    while i < chars.len() {
        if chars[i] != '%' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i < chars.len() && chars[i] == '%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        while i < chars.len() && matches!(chars[i], '-' | '+' | ' ' | '0' | '#') {
            match chars[i] {
                '-' => left = true,
                '0' => zero = true,
                _ => {}
            }
            i += 1;
        }
        let mut width = 0usize;
        while i < chars.len() && chars[i].is_ascii_digit() {
            width = width * 10 + (chars[i] as usize - '0' as usize);
            i += 1;
        }
        let mut prec: Option<usize> = None;
        if i < chars.len() && chars[i] == '.' {
            i += 1;
            let mut p = 0usize;
            while i < chars.len() && chars[i].is_ascii_digit() {
                p = p * 10 + (chars[i] as usize - '0' as usize);
                i += 1;
            }
            prec = Some(p);
        }
        if i >= chars.len() {
            out.push('%');
            break;
        }
        let spec = chars[i];
        i += 1;
        let arg = args.get(ai);
        if spec != '%' {
            ai += 1;
        }
        let piece = match spec {
            'd' | 'n' | 'i' => arg.map(|v| v.as_i64().to_string()).unwrap_or_default(),
            'u' => arg.map(|v| v.as_u64().to_string()).unwrap_or_default(),
            'x' => arg.map(|v| format!("{:x}", v.as_u64())).unwrap_or_default(),
            'X' => arg.map(|v| format!("{:X}", v.as_u64())).unwrap_or_default(),
            'c' => arg
                .map(|v| {
                    let n = v.as_i64();
                    char::from_u32((n as u8) as u32).unwrap_or('?').to_string()
                })
                .unwrap_or_default(),
            's' => arg.map(|v| v.to_string()).unwrap_or_default(),
            'f' | 'g' => {
                let n = arg.map(|v| v.as_f64()).unwrap_or(0.0);
                let p = prec.unwrap_or(6);
                format!("{n:.p$}")
            }
            'e' => {
                let n = arg.map(|v| v.as_f64()).unwrap_or(0.0);
                format!("{n:e}")
            }
            'p' => arg.map(|v| format!("{v}")).unwrap_or_default(),
            other => format!("%{other}"),
        };
        out.push_str(&pad(&piece, width, left, zero));
    }
    Ok(out)
}

fn pad(s: &str, width: usize, left: bool, zero: bool) -> String {
    if width <= s.len() {
        return s.to_string();
    }
    let fill = if zero && !left { '0' } else { ' ' };
    let padn = width - s.len();
    let extra: String = std::iter::repeat_n(fill, padn).collect();
    if left {
        format!("{s}{extra}")
    } else {
        format!("{extra}{s}")
    }
}

fn has_glob(s: &str) -> bool {
    s.contains('*') || s.contains('?')
}

fn glob_match(pat: &str, name: &str) -> bool {
    glob_match_bytes(pat.as_bytes(), name.as_bytes())
}

fn glob_match_bytes(pat: &[u8], name: &[u8]) -> bool {
    match (pat.first(), name.first()) {
        (Some(b'*'), _) => {
            glob_match_bytes(&pat[1..], name)
                || (!name.is_empty() && glob_match_bytes(pat, &name[1..]))
        }
        (Some(b'?'), Some(_)) => glob_match_bytes(&pat[1..], &name[1..]),
        (Some(a), Some(b)) if a == b => glob_match_bytes(&pat[1..], &name[1..]),
        (None, None) => true,
        _ => false,
    }
}

fn dir_listing(path: &str, recurse: bool) -> Option<String> {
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
    Some(names.join("\n"))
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
