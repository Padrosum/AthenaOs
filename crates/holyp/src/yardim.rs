//! Kabuğun hata iletisinin yanına koyduğu ipuçları için: tanımlı adlar ve işlev imzaları. Bize aittir.
#[allow(unused_imports)]
use std::prelude::*;
use crate::ast::{Item, Param, Ty};
use crate::host;
use crate::repl::ReplSession;

impl ReplSession {
    /// Oturumda çağrılabilen ya da okunabilen adlar; `_` ile başlayanlar içeride kullanılır.
    pub fn adlar(&self) -> impl Iterator<Item = &str> {
        self.vm().globals.keys().map(|k| k.as_str()).filter(|k| !k.starts_with('_') && !k.contains('.'))
    }

    /// HolyP ile yazılmış işlevin parametreleri; yazılmayabilenler köşeli ayraçtadır.
    pub fn imza(&self, ad: &str) -> Option<String> {
        let f = self.sticky.iter().rev().find_map(|i| match i {
            Item::Function(f) if f.name == ad => Some(f),
            _ => None,
        })?;
        let p: Vec<String> = f.params.iter().map(yaz).collect();
        Some(if p.is_empty() { format!("{ad};") } else { format!("{ad}({})", p.join(", ")) })
    }
}

/// Çekirdek işlevinin istediği değer sayısı.
pub fn yerlesik(ad: &str) -> Option<u8> {
    host::all().iter().find(|h| h.name == ad).map(|h| h.arity)
}

fn yaz(p: &Param) -> String {
    let (mut ty, mut yildiz) = (&p.ty, String::new());
    while let Ty::Ptr(t) = ty {
        ty = t;
        yildiz.push('*');
    }
    let s = format!("{ty} {yildiz}{}", p.name);
    if p.default.is_some() { format!("[{s}]") } else { s }
}
