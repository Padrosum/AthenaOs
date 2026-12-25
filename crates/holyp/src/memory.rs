#[allow(unused_imports)]
use std::prelude::*;
use crate::error::{Error, Result};
use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ptr {
    pub loc: Loc,
    pub width: u8,
    pub signed: bool,
    /// Load/store 8 packed pointer bits; `width` is the pointee stride.
    pub packed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loc {
    Null,
    Heap { block: u32, offset: u32 },
    Frame { frame_id: u32, offset: u32 },
    Global { offset: u32 },
}

impl Ptr {
    pub fn null() -> Self {
        Self {
            loc: Loc::Null,
            width: 1,
            signed: false,
            packed: false,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self.loc, Loc::Null)
    }

    pub fn with_meta(mut self, width: u8, signed: bool, packed: bool) -> Self {
        self.width = width.max(1);
        self.signed = signed;
        self.packed = packed;
        self
    }

    pub fn add_index(self, n: i64) -> Self {
        let stride = self.width.max(1) as i64;
        self.add_bytes(n.wrapping_mul(stride))
    }

    pub fn add_bytes(mut self, n: i64) -> Self {
        let delta = n as i32 as u32;
        match &mut self.loc {
            Loc::Null => {}
            Loc::Heap { offset, .. } | Loc::Frame { offset, .. } | Loc::Global { offset } => {
                *offset = offset.wrapping_add(delta);
            }
        }
        self
    }

    /// bit layout: [kind:2][signed:1][width:6][id:23][offset:32]
    pub fn pack(self) -> u64 {
        match self.loc {
            Loc::Null => 0,
            loc => {
                let (kind, id, off) = match loc {
                    Loc::Null => unreachable!(),
                    Loc::Heap { block, offset } => (1u64, block as u64, offset as u64),
                    Loc::Frame { frame_id, offset } => (2u64, frame_id as u64, offset as u64),
                    Loc::Global { offset } => (3u64, 0, offset as u64),
                };
                let s = if self.signed { 1 } else { 0 };
                let w = (self.width.max(1) as u64) & 0x3F;
                kind | (s << 2) | (w << 3) | ((id & 0x7F_FFFF) << 9) | (off << 32)
            }
        }
    }

    pub fn unpack(v: u64) -> Self {
        if v == 0 {
            return Self::null();
        }
        let kind = v & 3;
        let signed = ((v >> 2) & 1) == 1;
        let width = ((v >> 3) & 0x3F) as u8;
        let id = ((v >> 9) & 0x7F_FFFF) as u32;
        let offset = (v >> 32) as u32;
        let loc = match kind {
            1 => Loc::Heap { block: id, offset },
            2 => Loc::Frame {
                frame_id: id,
                offset,
            },
            3 => Loc::Global { offset },
            _ => Loc::Null,
        };
        Self {
            loc,
            width: width.max(1),
            signed,
            packed: false,
        }
    }
}

pub fn load_from_bytes(buf: &[u8], width: u8, signed: bool) -> Result<Value> {
    let w = width.max(1) as usize;
    if buf.len() < w {
        return Err(Error::msg("pointer load out of bounds"));
    }
    let mut tmp = [0u8; 8];
    tmp[..w].copy_from_slice(&buf[..w]);
    let bits = u64::from_le_bytes(tmp);
    Ok(match (w, signed) {
        (1, true) => Value::I64(buf[0] as i8 as i64),
        (1, false) => Value::I64(buf[0] as i64),
        (2, true) => Value::I64(i16::from_le_bytes([buf[0], buf[1]]) as i64),
        (2, false) => Value::I64(u16::from_le_bytes([buf[0], buf[1]]) as i64),
        (4, true) => Value::I64(i32::from_le_bytes(buf[..4].try_into().unwrap()) as i64),
        (4, false) => Value::I64(u32::from_le_bytes(buf[..4].try_into().unwrap()) as i64),
        (8, false) => Value::U64(bits),
        _ => Value::I64(bits as i64),
    })
}

pub fn store_to_bytes(buf: &mut [u8], width: u8, val: &Value) -> Result<()> {
    let w = width.max(1) as usize;
    if buf.len() < w {
        return Err(Error::msg("pointer store out of bounds"));
    }
    match w {
        1 => buf[0] = val.as_i64() as u8,
        2 => buf[..2].copy_from_slice(&(val.as_i64() as u16).to_le_bytes()),
        4 => buf[..4].copy_from_slice(&(val.as_i64() as u32).to_le_bytes()),
        8 => {
            if val.is_float() {
                buf[..8].copy_from_slice(&val.as_f64().to_le_bytes());
            } else if let Value::Ptr(p) = val {
                buf[..8].copy_from_slice(&p.pack().to_le_bytes());
            } else {
                buf[..8].copy_from_slice(&val.as_i64().to_le_bytes());
            }
        }
        _ => return Err(Error::msg("invalid store width")),
    }
    Ok(())
}

#[derive(Debug)]
pub struct Heap {
    pub blocks: Vec<Option<Vec<u8>>>,
}

impl Heap {
    pub fn new() -> Self {
        Self { blocks: Vec::new() }
    }

    pub fn alloc(&mut self, bytes: Vec<u8>) -> u32 {
        let id = self.blocks.len() as u32;
        self.blocks.push(Some(bytes));
        id
    }

    pub fn alloc_zero(&mut self, n: usize) -> u32 {
        self.alloc(vec![0u8; n])
    }

    pub fn free(&mut self, id: u32) {
        if let Some(slot) = self.blocks.get_mut(id as usize) {
            *slot = None;
        }
    }

    pub fn size(&self, id: u32) -> usize {
        self.blocks
            .get(id as usize)
            .and_then(|b| b.as_ref())
            .map(|b| b.len())
            .unwrap_or(0)
    }

    pub fn get(&self, id: u32) -> Result<&[u8]> {
        self.blocks
            .get(id as usize)
            .and_then(|b| b.as_deref())
            .ok_or_else(|| Error::msg("use after free"))
    }

    pub fn get_mut(&mut self, id: u32) -> Result<&mut Vec<u8>> {
        self.blocks
            .get_mut(id as usize)
            .and_then(|b| b.as_mut())
            .ok_or_else(|| Error::msg("use after free"))
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_roundtrip() {
        let p = Ptr {
            loc: Loc::Heap {
                block: 3,
                offset: 16,
            },
            width: 8,
            signed: true,
            packed: false,
        };
        let q = Ptr::unpack(p.pack());
        assert_eq!(p, q);
        assert_eq!(Ptr::unpack(0), Ptr::null());
    }
}
