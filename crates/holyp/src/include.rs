use std::prelude::*;

const EMBEDDED: &[(&str, &str)] = &[
    ("Prelude.HC", include_str!("../prelude/Prelude.HC")),
    ("String.HC", include_str!("../prelude/String.HC")),
    ("List.HC", include_str!("../prelude/List.HC")),
    ("Hash.HC", include_str!("../prelude/Hash.HC")),
    ("Files.HC", include_str!("../prelude/Files.HC")),
];

/// Bulunan `#include`: tekilleştirme anahtarı, dosyanın klasörü ve kaynağı.
pub struct IncludeSrc {
    pub key: String,
    pub dir: String,
    pub src: String,
}

/// Sıra: içeren dosyanın klasörü, kök, /Home, /Demo, gömülü prelude.
pub fn resolve_include(from_dir: &str, inc: &str) -> Option<IncludeSrc> {
    let tries = if inc.starts_with('/') || inc.starts_with("::") {
        vec![inc.to_string()]
    } else {
        [from_dir, "", "/Home", "/Demo"].iter().map(|d| format!("{d}/{inc}")).collect()
    };
    for t in tries {
        if let Ok(src) = std::fs::read_to_string(&t) {
            let key = std::fs::canonical(&t);
            let dir = key.rsplit_once('/').map_or("", |(d, _)| d).to_string();
            return Some(IncludeSrc { key, dir, src });
        }
    }
    let base = inc.rsplit('/').next().unwrap_or(inc);
    EMBEDDED.iter().find(|(n, _)| *n == base).map(|(n, src)| IncludeSrc {
        key: format!("<prelude/{n}>"),
        dir: String::new(),
        src: src.to_string(),
    })
}
