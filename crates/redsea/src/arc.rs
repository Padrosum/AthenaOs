//! `.Z` dosyaları: TempleOS'un `CArcCompress` sıkıştırmasının açılması (Compress.HC).
//!
//! Başlık 17 bayttır: i64 sıkıştırılmış boy (başlık dahil), i64 açık boy, u8 tür
//! (1 sıkıştırılmamış, 2 yedi bit, 3 sekiz bit). Gövde, düşük bitten başlayan 8/9–12 bitlik
//! kodlardır. LZW'den farkı: tablo dolunca yaprak girdiler sırayla yeniden kullanılır ve yeni
//! girdinin yeri bir adım önceden seçilir; açan taraf bu sırayı birebir izlemek zorundadır.
use crate::{Error, Result, zeros};
use alloc::vec::Vec;

const HEADER: usize = 17;
const MAX_BITS: u32 = 12;
const TABLE: usize = 1 << MAX_BITS;

struct Table {
    min: usize,
    prefix: [u16; TABLE],
    ch: [u8; TABLE],
    /// Girdiye bağlı çocuk sayısı; 0 ise yeniden kullanılabilir.
    children: [u16; TABLE],
    linked: [bool; TABLE],
    /// Sıradaki kodun gireceği yer ve ondan sonraki.
    cur: usize,
    next: usize,
    free: usize,
    bits: u32,
}

impl Table {
    fn unlink(&mut self, i: usize) {
        if core::mem::take(&mut self.linked[i]) {
            self.children[self.prefix[i] as usize] -= 1;
        }
    }

    /// `ArcEntryGet`.
    fn advance(&mut self) {
        let mut i = self.free;
        self.cur = self.next;
        if self.bits < MAX_BITS {
            self.next = i;
            i += 1;
            if i == 1 << self.bits {
                self.bits += 1;
            }
        } else {
            // En çok TABLE girdi birbirinin öneki olabilir; bozuk veride bile tur sayısı sınırlı.
            for _ in self.min..TABLE {
                i += 1;
                if i >= TABLE {
                    i = self.min;
                }
                if self.children[i] == 0 {
                    break;
                }
            }
            self.next = i;
            self.unlink(i);
        }
        self.free = i;
    }
}

/// `.Z` dosyasının içeriğini açar.
pub fn expand(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < HEADER {
        return Err(Error::Corrupt);
    }
    let le = |i: usize| u64::from_le_bytes(core::array::from_fn(|k| data[i + k]));
    let (packed, size, kind) = (le(0), le(8), data[16]);
    if packed < HEADER as u64 || packed > data.len() as u64 {
        return Err(Error::Corrupt);
    }
    let data = &data[..packed as usize];
    if kind == 1 {
        let body = usize::try_from(size)
            .ok()
            .and_then(|n| data[HEADER..].get(..n));
        return body.map(<[u8]>::to_vec).ok_or(Error::Corrupt);
    }
    let min_bits = match kind {
        2 => 7,
        3 => 8,
        _ => return Err(Error::Corrupt),
    };
    // Bir kod en az 8 bittir ve en çok TABLE bayt açar; fazlasını isteyen boy yalandır.
    if size > (data.len() as u64).saturating_mul(TABLE as u64) {
        return Err(Error::Corrupt);
    }
    let size = usize::try_from(size).map_err(|_| Error::TooBig)?;
    let mut out = Vec::new();
    out.try_reserve_exact(size).map_err(|_| Error::TooBig)?;
    if size == 0 {
        return Ok(out);
    }

    let min = 1 << min_bits;
    let mut t = Table {
        min,
        prefix: [0; TABLE],
        ch: [0; TABLE],
        children: [0; TABLE],
        linked: [false; TABLE],
        cur: 0,
        next: 0,
        free: min,
        bits: min_bits + 1,
    };
    t.advance();
    let mut pos = HEADER * 8;
    let mut code = |bits: u32| {
        if pos + bits as usize > data.len() * 8 {
            return None;
        }
        let at = pos / 8;
        let word = (0..3).fold(0u32, |w, k| {
            w | u32::from(data.get(at + k).copied().unwrap_or(0)) << (8 * k)
        });
        let v = (word >> (pos % 8)) as usize & ((1 << bits) - 1);
        pos += bits as usize;
        Some(v)
    };

    let mut last = code(t.bits).ok_or(Error::Corrupt)?;
    let mut last_ch = last as u8;
    out.push(last_ch);
    t.advance();
    let mut stack = zeros(TABLE)?;
    while out.len() < size {
        let got = code(t.bits).ok_or(Error::Corrupt)?;
        let (mut c, mut n) = (got, 0);
        // Henüz yazılmamış girdi: önceki dizi ve onun ilk harfi.
        if got == t.cur {
            stack[0] = last_ch;
            (c, n) = (last, 1);
        }
        while c >= min {
            if n >= TABLE - 1 {
                return Err(Error::Corrupt); // döngü
            }
            stack[n] = t.ch[c];
            c = t.prefix[c] as usize;
            n += 1;
        }
        stack[n] = c as u8;
        last_ch = c as u8;
        out.extend(stack[..=n].iter().rev().take(size - out.len()));

        let at = t.cur;
        t.unlink(at);
        t.prefix[at] = last as u16;
        t.ch[at] = last_ch;
        t.linked[at] = true;
        t.children[last] += 1;
        t.advance();
        last = got;
    }
    Ok(out)
}
