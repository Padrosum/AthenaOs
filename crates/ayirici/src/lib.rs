//! Bellek ayırıcı. Her istek ikinin kuvvetine yuvarlanır. Sayfa ve üstü eş bloklardan (buddy)
//! gelir, boşalan blok eşiyle birleşir. Küçük nesneler tek boylu sayfalara bölünür, tamamen
//! boşalan sayfa geri verilir. Böylece bir programın bıraktığı bellek her boyda yeniden kullanılır.
#![no_std]

#[cfg(test)]
extern crate std;

use core::alloc::Layout;
use core::ptr::null_mut;

const PAGE: usize = 4096;
const SHIFT: usize = 12;
const MIN: usize = 4;
const ORDERS: usize = 24;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Bir bloğun ilk sayfası değil ya da blok kullanımda.
    Used,
    Free,
    Small,
}

/// Sayfa başına kayıt; bölgenin başında durur.
#[derive(Clone, Copy)]
struct Page {
    kind: Kind,
    /// Boş bloğun derecesi ya da küçük nesnenin boyu (ikinin üssü).
    size: u8,
    /// Küçük nesne sayfasında: kullanılan nesne sayısı ve ilk boş nesne (sıra + 1).
    n: u16,
    head: u16,
    prev: u32,
    next: u32,
}

pub struct Ayirici {
    pages: *mut Page,
    /// İlk sayfanın numarası (adres / 4096) ve sayfa sayısı.
    first: usize,
    count: usize,
    free: [u32; ORDERS],
    /// Boş nesnesi olan küçük nesne sayfaları, boya göre.
    small: [u32; SHIFT],
    free_pages: usize,
    used: usize,
}

fn class(l: &Layout) -> usize {
    l.size().max(l.align()).max(1 << MIN).next_power_of_two().trailing_zeros() as usize
}

impl Ayirici {
    pub const fn new() -> Self {
        Self {
            pages: null_mut(),
            first: 0,
            count: 0,
            free: [NONE; ORDERS],
            small: [NONE; SHIFT],
            free_pages: 0,
            used: 0,
        }
    }

    /// # Safety
    /// Aralık başka hiçbir şeyce kullanılmamalı.
    pub unsafe fn init(&mut self, start: usize, size: usize) {
        let from = start.next_multiple_of(PAGE);
        let total = (start + size).saturating_sub(from) / PAGE;
        let table = (total * size_of::<Page>()).div_ceil(PAGE);
        self.pages = from as *mut Page;
        self.first = (from >> SHIFT) + table;
        self.count = total.saturating_sub(table);
        let blank = Page { kind: Kind::Used, size: 0, n: 0, head: 0, prev: NONE, next: NONE };
        for i in 0..self.count {
            unsafe { self.pages.add(i).write(blank) };
        }
        // Doğal hizalı en büyük bloklar.
        let mut i = 0;
        while i < self.count {
            let align = (self.first + i).trailing_zeros() as usize;
            let o = align.min((self.count - i).ilog2() as usize).min(ORDERS - 1);
            self.put(i, o);
            self.free_pages += 1 << o;
            i += 1 << o;
        }
    }

    pub fn total(&self) -> usize {
        self.count * PAGE
    }
    /// Verilen blokların toplam boyu.
    pub fn used(&self) -> usize {
        self.used
    }
    /// Boş sayfalar, bayt.
    pub fn free(&self) -> usize {
        self.free_pages * PAGE
    }
    /// Şu an verilebilecek en büyük blok.
    pub fn largest(&self) -> usize {
        self.free.iter().rposition(|h| *h != NONE).map_or(0, |o| PAGE << o)
    }

    fn page(&mut self, i: usize) -> &mut Page {
        unsafe { &mut *self.pages.add(i) }
    }

    fn link(&mut self, head: u32, i: usize) -> u32 {
        (self.page(i).prev, self.page(i).next) = (NONE, head);
        if head != NONE {
            self.page(head as usize).prev = i as u32;
        }
        i as u32
    }
    /// `i`yi listesinden çıkarır, listenin yeni başını döndürür.
    fn unlink(&mut self, head: u32, i: usize) -> u32 {
        let Page { prev, next, .. } = *self.page(i);
        if next != NONE {
            self.page(next as usize).prev = prev;
        }
        if prev != NONE {
            self.page(prev as usize).next = next;
            return head;
        }
        next
    }

    fn put(&mut self, i: usize, o: usize) {
        (self.page(i).kind, self.page(i).size) = (Kind::Free, o as u8);
        self.free[o] = self.link(self.free[o], i);
    }
    fn take(&mut self, i: usize, o: usize) {
        self.page(i).kind = Kind::Used;
        self.free[o] = self.unlink(self.free[o], i);
    }

    fn alloc_pages(&mut self, o: usize) -> Option<usize> {
        let mut from = (o..ORDERS).find(|o| self.free[*o] != NONE)?;
        let i = self.free[from] as usize;
        self.take(i, from);
        while from > o {
            from -= 1;
            self.put(i + (1 << from), from);
        }
        self.free_pages -= 1 << o;
        Some(i)
    }

    fn free_pages(&mut self, mut i: usize, mut o: usize) {
        self.free_pages += 1 << o;
        self.page(i).kind = Kind::Used;
        while o + 1 < ORDERS {
            let Some(b) = ((self.first + i) ^ 1 << o).checked_sub(self.first) else { break };
            if b >= self.count || self.page(b).kind != Kind::Free || self.page(b).size != o as u8 {
                break;
            }
            self.take(b, o);
            i = i.min(b);
            o += 1;
        }
        self.put(i, o);
    }

    fn addr(&self, i: usize) -> *mut u8 {
        ((self.first + i) << SHIFT) as *mut u8
    }

    pub fn alloc(&mut self, l: Layout) -> *mut u8 {
        if l.size() > self.total() || l.align() > self.total() {
            return null_mut();
        }
        let c = class(&l);
        let p = if c >= SHIFT {
            if c - SHIFT >= ORDERS {
                return null_mut();
            }
            self.alloc_pages(c - SHIFT).map(|i| self.addr(i))
        } else {
            self.alloc_small(c)
        };
        let Some(p) = p else { return null_mut() };
        self.used += 1 << c;
        p
    }

    fn alloc_small(&mut self, c: usize) -> Option<*mut u8> {
        if self.small[c] == NONE {
            let i = self.alloc_pages(0)?;
            let base = self.addr(i);
            let n = PAGE >> c;
            for k in 0..n {
                let next = if k + 1 < n { k as u16 + 2 } else { 0 };
                unsafe { (base.add(k << c) as *mut u16).write(next) };
            }
            let p = self.page(i);
            (p.kind, p.size, p.n, p.head) = (Kind::Small, c as u8, 0, 1);
            self.small[c] = self.link(NONE, i);
        }
        let i = self.small[c] as usize;
        let at = unsafe { self.addr(i).add((self.page(i).head as usize - 1) << c) };
        let p = self.page(i);
        p.head = unsafe { *(at as *const u16) };
        p.n += 1;
        if p.head == 0 {
            self.small[c] = self.unlink(self.small[c], i);
        }
        Some(at)
    }

    /// # Safety
    /// `p`, aynı `l` ile [`Self::alloc`]tan alınmış ve daha önce bırakılmamış olmalı.
    pub unsafe fn dealloc(&mut self, p: *mut u8, l: Layout) {
        let c = class(&l);
        self.used -= 1 << c;
        let i = (p as usize >> SHIFT) - self.first;
        if c >= SHIFT {
            self.free_pages(i, c - SHIFT);
            return;
        }
        let slot = (p as usize & (PAGE - 1)) >> c;
        let page = self.page(i);
        let was_full = page.head == 0;
        unsafe { (p as *mut u16).write(page.head) };
        page.head = slot as u16 + 1;
        page.n -= 1;
        let empty = page.n == 0;
        if was_full {
            self.small[c] = self.link(self.small[c], i);
        }
        // Boyun tek sayfası elde kalır: bir nesneyi alıp bırakan döngü sayfa bölmekle uğraşmasın.
        let alone = self.small[c] == i as u32 && self.page(i).next == NONE;
        if empty && !alone {
            self.small[c] = self.unlink(self.small[c], i);
            self.free_pages(i, 0);
        }
    }
}

impl Default for Ayirici {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{vec, vec::Vec};

    fn kur(mem: &mut Vec<u8>) -> Ayirici {
        let mut a = Ayirici::new();
        unsafe { a.init(mem.as_mut_ptr() as usize, mem.len()) };
        a
    }

    #[test]
    fn rastgele_islemler() {
        let mut mem = vec![0u8; 9 << 20];
        let mut a = kur(&mut mem);
        let total = a.free();
        assert!(total > 8 << 20 && a.largest() >= 2 << 20);
        let mut live: Vec<(*mut u8, Layout, u8)> = Vec::new();
        let mut x = 88172645463325252u64;
        let mut rnd = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 8) as usize % n
        };
        for step in 0..200_000 {
            // Dönem dönem dolar ve boşalır.
            let fill = step / 5000 % 2 == 0;
            if rnd(10) < if fill { 7 } else { 3 } {
                let max = [40, 600, 5000, 300_000][rnd(4)];
                let l = Layout::from_size_align(rnd(max), 1 << rnd(15)).unwrap();
                let p = a.alloc(l);
                if p.is_null() {
                    assert!(class(&l) >= SHIFT || a.free() == 0);
                    continue;
                }
                assert_eq!(p as usize % l.align(), 0);
                let mark = step as u8;
                unsafe { p.write_bytes(mark, l.size()) };
                live.push((p, l, mark));
            } else if !live.is_empty() {
                let (p, l, mark) = live.swap_remove(rnd(live.len()));
                let s = unsafe { core::slice::from_raw_parts(p, l.size()) };
                assert!(s.iter().all(|b| *b == mark));
                unsafe { a.dealloc(p, l) };
            }
            let sum: usize = live.iter().map(|(_, l, _)| 1 << class(l)).sum();
            assert_eq!(a.used(), sum);
        }
        for (p, l, _) in live {
            unsafe { a.dealloc(p, l) };
        }
        // Boy başına en çok bir sayfa elde kalır.
        assert!(a.free() + SHIFT * PAGE >= total);
        assert_eq!(a.used(), 0);
        // Boş iki eş yan yana kalmamalı; hepsi birleşmiş olmalı.
        for i in 0..a.count {
            let Page { kind, size, .. } = *a.page(i);
            let b = ((a.first + i) ^ 1 << size).wrapping_sub(a.first);
            if kind == Kind::Free && b < a.count && (size as usize) < ORDERS - 1 {
                let b = *a.page(b);
                assert!(b.kind != Kind::Free || b.size != size);
            }
        }
    }

    #[test]
    fn sinirlar() {
        let mut mem = vec![0u8; 3 << 20];
        let mut a = kur(&mut mem);
        let l = |n| Layout::from_size_align(n, 1).unwrap();
        assert!(a.alloc(l(isize::MAX as usize)).is_null());
        assert!(a.alloc(l(4 << 20)).is_null());
        // Küçüklerle doldurulup boşaltılan bellek büyük bloğa da yeter.
        let mut v = Vec::new();
        loop {
            let p = a.alloc(l(100));
            if p.is_null() {
                break;
            }
            v.push(p);
        }
        assert!(v.len() * 128 > 2 << 20 && a.largest() == 0);
        v.into_iter().for_each(|p| unsafe { a.dealloc(p, l(100)) });
        assert!(!a.alloc(l(1 << 20)).is_null());
    }
}
