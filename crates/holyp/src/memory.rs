#[allow(unused_imports)]
use std::prelude::*;
use crate::error::{Error, Result};
use crate::value::Value;
use std::collections::VecDeque;

/// Keep recently freed block IDs out of immediate circulation so a stale
/// pointer dereferenced shortly after `Free` still fails with use-after-free,
/// while long alloc/free loops recycle IDs in constant memory.
const FREE_QUARANTINE: usize = 64;

/// `Error::message`; `Vm::run` bunu tanır, HolyC'de `OutMem` olarak fırlatır.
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

/// Decode a `width`-byte little-endian load (`bits` is zero-extended).
#[inline]
pub fn value_from_bits(bits: u64, width: u8, signed: bool) -> Value {
    match (width, signed) {
        (1, true) => Value::I64(bits as i8 as i64),
        (2, true) => Value::I64(bits as i16 as i64),
        (4, true) => Value::I64(bits as i32 as i64),
        (8, false) => Value::U64(bits),
        _ => Value::I64(bits as i64),
    }
}

/// Bits to store for `val`; the caller writes the low `width` bytes.
#[inline]
pub fn bits_from_value(val: &Value, width: u8) -> Result<u64> {
    match (width, val) {
        (8, Value::F64(f)) => Ok(f.to_bits()),
        (1 | 2 | 4 | 8, _) => Ok(val.as_i64() as u64),
        _ => Err(Error::msg("invalid store width")),
    }
}

#[derive(Debug)]
pub struct Heap {
    pub blocks: Vec<Option<Vec<u8>>>,
    gens: Vec<u64>,
    free_ids: VecDeque<u32>,
    /// Son verilen kuşak. Hep arttığı için blokların yaşını da söyler.
    clock: u64,
}

impl Heap {
    pub fn new() -> Self {
        Self {
            blocks: Vec::new(),
            gens: Vec::new(),
            free_ids: VecDeque::new(),
            clock: 0,
        }
    }

    /// `n` baytlık yeni bloğa ve onun kaydına yer var mı?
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
        if self.free_ids.len() >= FREE_QUARANTINE
            && let Some(id) = self.free_ids.pop_front()
        {
            let idx = id as usize;
            self.blocks[idx] = Some(bytes);
            self.gens[idx] = self.clock;
            return id;
        }
        let id = self.blocks.len() as u32;
        self.blocks.push(Some(bytes));
        self.gens.push(self.clock);
        id
    }

    pub fn alloc_zero(&mut self, n: usize) -> Result<u32> {
        self.room(n)?;
        Ok(self.alloc(vec![0u8; n]))
    }

    pub fn free(&mut self, id: u32) {
        if let Some(slot) = self.blocks.get_mut(id as usize)
            && slot.take().is_some()
        {
            self.free_ids.push_back(id);
        }
    }

    #[inline]
    pub fn gen_of(&self, id: u32) -> u64 {
        self.gens.get(id as usize).copied().unwrap_or(0)
    }

    #[inline]
    pub fn is_live_gen(&self, id: u32, generation: u64) -> bool {
        let idx = id as usize;
        self.blocks.get(idx).is_some_and(Option::is_some)
            && self.gens.get(idx).copied() == Some(generation)
    }

    pub fn live_blocks(&self) -> usize {
        self.blocks.iter().filter(|b| b.is_some()).count()
    }

    pub fn live_bytes(&self) -> usize {
        self.blocks
            .iter()
            .filter_map(|b| b.as_ref())
            .map(Vec::len)
            .sum()
    }

    pub fn total_slots(&self) -> usize {
        self.blocks.len()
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

    #[test]
    fn heap_recycles_after_quarantine_and_bumps_gen() {
        let mut h = Heap::new();
        let a = h.alloc(vec![1, 2, 3]);
        let g = h.gen_of(a);
        assert!(h.is_live_gen(a, g));
        h.free(a);
        h.free(a); // double free must be harmless
        assert!(!h.is_live_gen(a, g));
        assert!(h.get(a).is_err());

        // Allocate and free enough blocks to flush the quarantine.
        for _ in 0..(FREE_QUARANTINE * 2) {
            let id = h.alloc(vec![0; 8]);
            h.free(id);
        }
        assert_eq!(h.live_blocks(), 0);
        assert_eq!(h.live_bytes(), 0);
        assert!(h.total_slots() <= FREE_QUARANTINE + 2);
        // Old generation must never validate a recycled slot.
        assert!(!h.is_live_gen(a, g));
    }
}
