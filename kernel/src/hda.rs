//! HD Audio: PC hoparlörünün yerine geçen kare dalga ve WAV kayıtları ([`crate::wav`]).
//!
//! [`init`] ses denetleyicilerinde çıkışı olan bir codec arar (yol bulma `hda-kodek`te), sonra
//! döngüsel bir akış başlatır. Akış hiç durmaz; susarken sıfır çalar. Örnekleri saat kesmesi
//! ([`on_tick`]) yazar ve çalınan yerin hep [`LEAD`] kare önünde kalır.
//! Kesmeyle paylaşılan her şey atomiktir: [`init`] adresleri yazdıktan sonra `BUF`ı `Release` ile
//! yayımlar, kalanı yalnız kesme okur ve yazar.
use crate::dma::{self, DmaBuf};
use crate::{arch, pci};
use alloc::format;
use core::hint::spin_loop;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::*, fence};
use hda_kodek::{Codec, FORMAT, Square};
pub use hda_kodek::RATE as HIZ;

// Denetleyici yazmaçları
const GCAP: usize = 0x00;
const GCTL: usize = 0x08;
const LLCH: usize = 0x14;
const STATESTS: usize = 0x0E;
const INTCTL: usize = 0x20;
const CORBLBASE: usize = 0x40;
const CORBWP: usize = 0x48;
const CORBRP: usize = 0x4A;
const CORBCTL: usize = 0x4C;
const CORBSIZE: usize = 0x4E;
const RIRBLBASE: usize = 0x50;
const RIRBWP: usize = 0x58;
const RINTCNT: usize = 0x5A;
const RIRBCTL: usize = 0x5C;
const RIRBSTS: usize = 0x5D;
const RIRBSIZE: usize = 0x5E;
const ICOI: usize = 0x60;
const ICII: usize = 0x64;
const ICIS: usize = 0x68;
// Akış tanımlayıcısı; ilk çıkış akışı giriş akışlarından sonradır.
const SD0: usize = 0x80;
const SD_SIZE: usize = 0x20;
const SD_CTL: usize = 0x00;
const SD_TAG: usize = 0x02;
const SD_STS: usize = 0x03;
const SD_LPIB: usize = 0x04;
const SD_CBL: usize = 0x08;
const SD_LVI: usize = 0x0C;
const SD_FMT: usize = 0x12;
const SD_BDPL: usize = 0x18;

/// Codec'te kullanılan akış numarası.
const STREAM: u8 = 1;
/// Döngüsel tampon, kare (iki kanal, 4 bayt): yaklaşık 170 ms.
const RING: usize = 8192;
/// Çalınan yerin önünde hazır tutulan kare: 15 ms. tone()'dan sese gecikme de budur.
const LEAD: usize = 720;
/// Konum bu kadar ms değişmezse akış ölü sayılır ve tampon susturulur.
const STALL: u32 = 50;
/// Yanıt vermeyen kartlar için init() süresinin üst sınırı, ms.
const BUDGET: u64 = 500;

/// Sınıf ve alt sınıf: HD Audio.
const CLASS_HDA: u32 = 0x0403;
/// Ses işlemcisi (DSP) açık Intel yonga setleri HD Audio denetleyicisini bu sınıfla gösterir.
/// Yazmaçları aynıdır; DSP'ye dokunulmaz. Aynı sınıftaki eski AC'97 kartlarının ilk BAR'ı G/Ç'dir.
const CLASS_SES: u32 = 0x0401;
const INTEL: u16 = 0x8086;

/// Bu sürücünün denetleyicisi mi?
pub fn tanir(d: &pci::Device) -> bool {
    let c = d.addr.class() >> 8;
    d.header_type == 0 && (c == CLASS_HDA || d.vendor == INTEL && c == CLASS_SES && d.addr.read_u32(0x10) & 1 == 0)
}

static HZ: AtomicU32 = AtomicU32::new(0);
/// Akış tamponu; boşsa ses kartı yoktur.
static BUF: AtomicPtr<u32> = AtomicPtr::new(null_mut());
/// Çalınan yeri gösteren yazmaç.
static LPIB: AtomicPtr<u32> = AtomicPtr::new(null_mut());
/// Akışın denetim yazmacı.
static AKIS: AtomicPtr<u8> = AtomicPtr::new(null_mut());

#[derive(Clone, Copy)]
struct Regs(*mut u8);

impl Regs {
    fn r8(self, o: usize) -> u8 {
        unsafe { self.0.add(o).read_volatile() }
    }
    fn r16(self, o: usize) -> u16 {
        unsafe { self.0.add(o).cast::<u16>().read_volatile() }
    }
    fn r32(self, o: usize) -> u32 {
        unsafe { self.0.add(o).cast::<u32>().read_volatile() }
    }
    fn w8(self, o: usize, v: u8) {
        unsafe { self.0.add(o).write_volatile(v) }
    }
    fn w16(self, o: usize, v: u16) {
        unsafe { self.0.add(o).cast::<u16>().write_volatile(v) }
    }
    fn w32(self, o: usize, v: u32) {
        unsafe { self.0.add(o).cast::<u32>().write_volatile(v) }
    }
}

/// `done` doğru olana dek en çok `ms` bekler; `end` bütün init()'in son anıdır.
fn wait(ms: u64, end: u64, mut done: impl FnMut() -> bool) -> bool {
    let until = (arch::ticks() + ms + 1).min(end);
    loop {
        if done() {
            return true;
        }
        if arch::ticks() >= until {
            return false;
        }
        spin_loop();
    }
}

fn delay(ms: u64) {
    wait(ms, u64::MAX, || false);
}

/// CORB ve RIRB halkaları.
struct Rings {
    corb: *mut u32,
    rirb: *const u32,
    corb_mask: u16,
    rirb_mask: u16,
    /// Okunan son yanıtın yeri.
    rp: u16,
}

/// Halkanın boyunu seçer; dönen değer girdi sayısıdır.
fn ring_size(r: Regs, reg: usize) -> u16 {
    let cap = r.r8(reg);
    let (code, n) = match cap {
        _ if cap & 0x40 != 0 => (2, 256),
        _ if cap & 0x20 != 0 => (1, 16),
        _ if cap & 0x10 != 0 => (0, 2),
        _ => return 256,
    };
    r.w8(reg, code);
    n
}

fn stop_rings(r: Regs, end: u64) -> bool {
    r.w8(CORBCTL, 0);
    r.w8(RIRBCTL, 0);
    wait(5, end, || r.r8(CORBCTL) & 2 == 0 && r.r8(RIRBCTL) & 2 == 0)
}

impl Rings {
    /// `mem`: 1 KiB CORB, ardında 2 KiB RIRB.
    fn start(r: Regs, mem: u64, end: u64) -> Option<Self> {
        if !stop_rings(r, end) {
            return None;
        }
        let (corb, rirb) = (mem, mem + 1024);
        r.w32(CORBLBASE, corb as u32);
        r.w32(CORBLBASE + 4, (corb >> 32) as u32);
        r.w32(RIRBLBASE, rirb as u32);
        r.w32(RIRBLBASE + 4, (rirb >> 32) as u32);
        let corb_mask = ring_size(r, CORBSIZE) - 1;
        let rirb_mask = ring_size(r, RIRBSIZE) - 1;
        // Okuma göstergesini sıfırlama; bazı denetleyiciler biti geri okutmaz.
        r.w16(CORBRP, 0x8000);
        wait(1, end, || r.r16(CORBRP) & 0x8000 != 0);
        r.w16(CORBRP, 0);
        wait(1, end, || r.r16(CORBRP) & 0x8000 == 0);
        r.w16(CORBWP, 0);
        r.w16(RIRBWP, 0x8000);
        r.w16(RINTCNT, 1);
        r.w8(RIRBSTS, 5);
        r.w8(CORBCTL, 2);
        // Yanıt sayacı biti; INTCTL kapalı olduğundan işlemciye kesme gelmez.
        r.w8(RIRBCTL, 3);
        Some(Self { corb: corb as *mut u32, rirb: rirb as *const u32, corb_mask, rirb_mask, rp: 0 })
    }

    fn send(&mut self, r: Regs, word: u32, end: u64) -> Option<u32> {
        let wp = (r.r16(CORBWP) + 1) & self.corb_mask;
        unsafe { self.corb.add(wp as usize).write_volatile(word) };
        fence(SeqCst);
        r.w16(CORBWP, wp);
        let mut out = None;
        wait(20, end, || {
            while out.is_none() && r.r16(RIRBWP) & self.rirb_mask != self.rp {
                self.rp = (self.rp + 1) & self.rirb_mask;
                fence(SeqCst);
                let entry = unsafe { self.rirb.add(self.rp as usize * 2) };
                let (resp, ex) = unsafe { (entry.read_volatile(), entry.add(1).read_volatile()) };
                // Kendiliğinden gelen olaylar yanıt değildir.
                if ex & 0x10 == 0 {
                    out = Some(resp);
                }
                r.w8(RIRBSTS, 5);
            }
            out.is_some()
        });
        out
    }
}

/// Halkalar çalışmazsa kullanılan doğrudan komut arayüzü.
fn immediate(r: Regs, word: u32, end: u64) -> Option<u32> {
    if !wait(20, end, || r.r16(ICIS) & 1 == 0) {
        return None;
    }
    r.w16(ICIS, 2);
    r.w32(ICOI, word);
    r.w16(ICIS, 1);
    wait(20, end, || r.r16(ICIS) & 3 == 2).then(|| r.r32(ICII))
}

/// Bir codec'e giden yol.
struct Link {
    r: Regs,
    rings: Option<Rings>,
    codec: u32,
    /// Yanıt vermeyen codec'e başka komut gönderilmez.
    dead: bool,
    end: u64,
}

impl Codec for Link {
    fn cmd(&mut self, nid: u8, verb: u32) -> Option<u32> {
        if self.dead || arch::ticks() >= self.end {
            return None;
        }
        let word = self.codec << 28 | (nid as u32) << 20 | (verb & 0xF_FFFF);
        if let Some(rings) = &mut self.rings {
            if let Some(v) = rings.send(self.r, word, self.end) {
                return Some(v);
            }
            stop_rings(self.r, self.end);
            self.rings = None;
        }
        let v = immediate(self.r, word, self.end);
        self.dead = v.is_none();
        v
    }

    fn wait_ms(&mut self, ms: u32) {
        delay(ms as u64);
    }
}

/// PCIe "snoop yok" iznini kapatır: aygıt belleği önbellekle tutarlı okusun. Intel'de ayrıca
/// trafik sınıfı TC0 yapılır (TCSEL).
fn tune(dev: &pci::Device) {
    let a = dev.addr;
    for cap in a.caps() {
        if cap.id == 0x10 && cap.offset <= 0xF4 {
            let control = a.read_u16(cap.offset + 8);
            a.write_u16(cap.offset + 8, control & !(1 << 11));
        }
    }
    if dev.vendor == INTEL {
        let v = a.read_u32(0x44);
        a.write_u32(0x44, v & !7);
    }
}

/// Denetleyiciyi sıfırlar ve codec'leri gösteren bitleri döner.
fn reset(r: Regs, end: u64) -> Option<u16> {
    stop_rings(r, end);
    r.w16(STATESTS, 0x7FFF);
    r.w32(GCTL, r.r32(GCTL) & !1);
    if !wait(50, end, || r.r32(GCTL) & 1 == 0) {
        return None;
    }
    delay(1);
    r.w32(GCTL, r.r32(GCTL) | 1);
    if !wait(50, end, || r.r32(GCTL) & 1 != 0) {
        return None;
    }
    wait(50, end, || r.r16(STATESTS) & 0x7FFF != 0);
    // Geç kalan codec'ler için.
    delay(1);
    r.w32(INTCTL, 0);
    Some(r.r16(STATESTS) & 0x7FFF).filter(|&s| s != 0)
}

/// Çıkış akışını sessiz bir döngü olarak başlatır. `wide`: 64 bit adres desteği.
fn start_stream(r: Regs, sd: usize, dpib: Option<usize>, wide: bool, end: u64) -> Option<()> {
    const BYTES: usize = RING * 4;
    // Tamponun ardında iki girdilik tanımlayıcı listesi durur.
    let mem = DmaBuf::new_zeroed(BYTES + 32, 128)?;
    if !wide && mem.phys() + (BYTES + 32) as u64 > 1 << 32 {
        return None;
    }
    // Akışı durdur ve sıfırla.
    r.w8(sd + SD_CTL, 0);
    r.w8(sd + SD_CTL, 1);
    if !wait(5, end, || r.r8(sd + SD_CTL) & 1 != 0) {
        return None;
    }
    r.w8(sd + SD_CTL, 0);
    if !wait(5, end, || r.r8(sd + SD_CTL) & 1 == 0) {
        return None;
    }
    let bdl = unsafe { mem.ptr.add(BYTES).cast::<u64>() };
    for i in 0..2 {
        unsafe {
            bdl.add(i * 2).write_volatile(mem.phys() + (i * BYTES / 2) as u64);
            bdl.add(i * 2 + 1).write_volatile((BYTES / 2) as u64);
        }
    }
    let list = mem.phys() + BYTES as u64;
    r.w32(sd + SD_BDPL, list as u32);
    r.w32(sd + SD_BDPL + 4, (list >> 32) as u32);
    r.w32(sd + SD_CBL, BYTES as u32);
    r.w16(sd + SD_LVI, 1);
    r.w16(sd + SD_FMT, FORMAT);
    r.w8(sd + SD_STS, 0x1C);
    r.w8(sd + SD_TAG, STREAM << 4);
    fence(SeqCst);
    r.w8(sd + SD_CTL, 2);
    let buf = mem.ptr.cast::<u32>();
    mem.leak();
    // Skylake ve sonrasında LPIB, kartın bellekten okuduğu yerin gerisinde kalır; DPIB doğrusunu
    // verir. İlerlemiyorsa LPIB'ye dönülür.
    let yer = dpib.filter(|&d| wait(20, end, || r.r32(d) != 0)).unwrap_or(sd + SD_LPIB);
    LPIB.store(unsafe { r.0.add(yer) }.cast(), Relaxed);
    AKIS.store(unsafe { r.0.add(sd + SD_CTL) }, Relaxed);
    BUF.store(buf, Release);
    Some(())
}

#[derive(Default)]
struct Ekler {
    /// Skylake ve sonrası: DSP (PP) yeteneği var.
    yeni: bool,
}

/// Denetleyicinin genişletilmiş yetenek listesini gezer.
fn yetenekler(r: Regs, size: u64) -> Ekler {
    let mut e = Ekler::default();
    let mut o = usize::from(r.r16(LLCH));
    for _ in 0..10 {
        if o < 0x80 || o % 4 != 0 || o as u64 + 4 > size {
            break;
        }
        let v = r.r32(o);
        if v == u32::MAX {
            break;
        }
        e.yeni |= v >> 16 & 0xFFF == 3;
        o = (v & 0xFFFF) as usize;
    }
    e
}

/// Bir denetleyiciyi dener; açılan çıkış pini sayısını döner.
fn open(dev: &pci::Device, all: &[pci::Device], r: Regs, size: u64, end: u64) -> Option<u32> {
    let addr = dev.addr;
    pci::enable_bridges_for(all, addr.bus);
    addr.disable_msi();
    addr.enable_mmio_dma();
    tune(dev);
    let gcap = r.r16(GCAP);
    let sd = SD0 + (gcap >> 8 & 0xF) as usize * SD_SIZE;
    // Çıkış akışı olmalı ve yazmaçları BAR'a sığmalı.
    if gcap == 0xFFFF || gcap >> 12 == 0 || size < (sd + SD_SIZE) as u64 {
        return None;
    }
    // Skylake ve sonrası: sıfırlanırken denetleyicinin saati kısılmasın (CGCTL.MISCBDCGE).
    let ek = if dev.vendor == INTEL { yetenekler(r, size) } else { Ekler::default() };
    let cgctl = addr.read_u32(0x48);
    if ek.yeni {
        addr.write_u32(0x48, cgctl & !(1 << 6));
    }
    let codecs = reset(r, end);
    if ek.yeni {
        addr.write_u32(0x48, cgctl);
    }
    let codecs = codecs?;
    let wide = gcap & 1 != 0;
    let dpib = Some(0x1084 + (sd - SD0)).filter(|&d| ek.yeni && size >= d as u64 + 4);
    let mem = DmaBuf::new_zeroed(1024 + 2048, 1024)?;
    if !wide && mem.phys() + 3072 > 1 << 32 {
        return None;
    }
    // Aygıta verilen halka belleği geri alınmaz.
    let phys = mem.phys();
    mem.leak();
    let mut pins = None;
    for codec in (0..15).filter(|c| codecs & 1 << c != 0) {
        let rings = Rings::start(r, phys, end);
        let mut link = Link { r, rings, codec, dead: false, end };
        pins = hda_kodek::setup(&mut link, STREAM).filter(|&n| n > 0);
        if pins.is_some() {
            break;
        }
    }
    // Kurulumdan sonra komut gönderilmez.
    stop_rings(r, end);
    pins.filter(|_| start_stream(r, sd, dpib, wide, end).is_some())
}

/// İlk çalışan denetleyiciyi ve hoparlör/kulaklık çıkışını hazırlar.
pub fn init() {
    let all = pci::scan();
    let mut end = None;
    for dev in &all {
        let a = dev.addr;
        if !tanir(dev) {
            continue;
        }
        pci::bildir(a, false);
        let end = *end.get_or_insert_with(|| arch::ticks() + BUDGET);
        let name = format!("{:02x}:{:02x}.{} {:04x}:{:04x}", a.bus, a.dev, a.func, dev.vendor, dev.device);
        let Some((r, size)) = a.mem_bars()[0].and_then(|b| Some((Regs(dma::mmio(b.base, b.size)?), b.size)))
        else {
            arch::serial(&format!("hda: {name} yazmaçlara erişilemiyor\n"));
            continue;
        };
        if let Some(n) = open(dev, &all, r, size, end) {
            arch::serial(&format!("hda: {name} hazır, {n} çıkış\n"));
            pci::bildir(a, true);
            return;
        }
        // Kullanılmayan denetleyici sıfırlamada bırakılır ve belleğe erişemez.
        r.w32(GCTL, 0);
        a.disable_bus_master();
        arch::serial(&format!("hda: {name} kullanılabilir çıkış yok\n"));
    }
}

/// Çalışan bir ses kartı var mı?
pub fn var() -> bool {
    !BUF.load(Acquire).is_null()
}

/// Ton değişince ve saat kesmesinden çağrılır; 0 susturur. Ses kartı yoksa bir şey yapmaz.
pub fn tone(hz: u32) {
    HZ.store(hz, Relaxed);
}

/// Akışı hemen durdurur: panik ve kapanış gibi saat kesmesinin bir daha gelmeyeceği yerler için. Yoksa
/// döngüdeki son ses çalmayı sürdürür.
pub fn shut() {
    if !BUF.load(Acquire).is_null() {
        unsafe { AKIS.load(Relaxed).write_volatile(0) };
    }
}

/// Saat kesmesinden saniyede 1000 kez çağrılır: örnekleri tampona yazar. Bellek ayırmamalı.
pub fn on_tick() {
    // Yalnız bu işlevin dokunduğu durum: yazma yeri, son konum, bekleme ve üreteç.
    static WR: AtomicU32 = AtomicU32::new(0);
    static LAST: AtomicU32 = AtomicU32::new(0);
    static STILL: AtomicU32 = AtomicU32::new(0);
    static PHASE: AtomicU32 = AtomicU32::new(0);
    static STEP: AtomicU32 = AtomicU32::new(0);
    static LEVEL: AtomicI32 = AtomicI32::new(0);

    let buf = BUF.load(Acquire);
    if buf.is_null() {
        return;
    }
    let pos = unsafe { LPIB.load(Relaxed).read_volatile() } as usize / 4 % RING;
    if LAST.swap(pos as u32, Relaxed) == pos as u32 {
        let still = STILL.load(Relaxed);
        if still >= STALL {
            // Kart durdu; çalan kayıtlar yine de ilerleyip bitsin.
            for _ in 0..HIZ / 1000 {
                crate::wav::kare();
            }
            return;
        }
        STILL.store(still + 1, Relaxed);
        if still + 1 == STALL {
            // Konum okunamıyor ama akış çalıyor olabilir: eski ses dönüp durmasın.
            for i in 0..RING {
                unsafe { buf.add(i).write_volatile(0) };
            }
            flush(buf, 0, RING);
            return;
        }
    } else {
        STILL.store(0, Relaxed);
    }

    let mut wr = WR.load(Relaxed) as usize;
    let mut ahead = (wr + RING - pos) % RING;
    if ahead > LEAD + 64 {
        // Kesme gecikti, çalma yazmayı geçti.
        (wr, ahead) = (pos, 0);
    }
    let count = LEAD.saturating_sub(ahead);
    let mut wave = Square {
        phase: PHASE.load(Relaxed),
        step: STEP.load(Relaxed),
        level: LEVEL.load(Relaxed),
    };
    let hz = HZ.load(Relaxed);
    let (muted, carpan) = (crate::ses::muted(), i64::from(crate::ses::carpan()));
    for i in 0..count {
        let tone = wave.next(hz) as i32;
        // Susturulmuşken de ilerler, ses açılınca yerindedir.
        let wav = crate::wav::kare();
        let (left, right) = if muted { (0, 0) } else { wav };
        let mix = |s: i32| {
            let s = (tone + s).clamp(i16::MIN.into(), i16::MAX.into());
            (i64::from(s) * carpan >> 16) as i16 as u16 as u32
        };
        unsafe { buf.add((wr + i) % RING).write_volatile(mix(left) | mix(right) << 16) };
    }
    flush(buf, wr, count);
    WR.store(((wr + count) % RING) as u32, Relaxed);
    PHASE.store(wave.phase, Relaxed);
    STEP.store(wave.step, Relaxed);
    LEVEL.store(wave.level, Relaxed);
}

/// Yazılan kareleri önbellekten belleğe iter: snoop etmeyen denetleyiciler de doğrusunu okur.
fn flush(buf: *mut u32, from: usize, count: usize) {
    if count == 0 {
        return;
    }
    // Satır 64 bayt, 16 kare.
    for line in from / 16..=(from + count - 1) / 16 {
        unsafe { core::arch::x86_64::_mm_clflush(buf.add(line * 16 % RING).cast()) };
    }
}
