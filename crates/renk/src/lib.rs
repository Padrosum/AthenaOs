//! HolyC sözdizimi renklendirmesi; editör satır satır çağırır.
#![no_std]
extern crate alloc;

use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Keyword,
    Type,
    Number,
    Text,
    Comment,
    Directive,
}

/// Satırlar arasında taşınan durum (açık blok yorumu gibi).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    pub block_comment: bool,
}

/// `out`u temizler ve satırdaki her `char` için bir tür yazar.
pub fn line(state: &mut State, text: &[char], out: &mut Vec<Kind>) {
    let _ = state;
    out.clear();
    out.resize(text.len(), Kind::Plain);
}
