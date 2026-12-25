use super::*;
extern crate std;
use std::collections::BTreeMap;
use std::vec::Vec;

#[derive(Default)]
struct Fake {
    /// (düğüm, fiil) -> yanıt; olmayan okuma 0 döner.
    regs: BTreeMap<(u8, u32), u32>,
    sent: Vec<(u8, u32)>,
    calls: u32,
    /// Bu çağrıdan sonra yanıt yok.
    dies_after: Option<u32>,
    /// Her okumaya verilen çöp.
    garbage: Option<u32>,
}

impl Codec for Fake {
    fn cmd(&mut self, nid: u8, verb: u32) -> Option<u32> {
        self.calls += 1;
        assert!(self.calls < 100_000, "komutlar bitmiyor");
        assert!(verb < 1 << 20);
        if self.dies_after.is_some_and(|n| self.calls > n) {
            return None;
        }
        // Okuma fiilleri 0xF..; gerisi yazma.
        if verb >> 16 != 0xF {
            self.sent.push((nid, verb));
            return Some(0);
        }
        Some(self.garbage.unwrap_or_else(|| *self.regs.get(&(nid, verb)).unwrap_or(&0)))
    }
    fn wait_ms(&mut self, _ms: u32) {}
}

impl Fake {
    fn set(&mut self, nid: u8, id: u32, v: u32) {
        self.regs.insert((nid, 0xF0000 | id), v);
    }
    /// Kök 0, ses işlev grubu 1, `first..first+count` parçaları.
    fn new(first: u32, count: u32) -> Self {
        let mut f = Self::default();
        f.set(0, SUB_NODES, 1 << 16 | 1);
        f.set(1, FUNCTION_TYPE, 1);
        f.set(1, SUB_NODES, first << 16 | count);
        f.set(1, OUT_AMP, 0x8003_5757);
        f.set(1, IN_AMP, 0x8003_4F17);
        // Tanımlanmayan parça "üreticiye özel".
        for n in first..first + count {
            f.set(n as u8, WIDGET_CAPS, 0xF << 20);
        }
        f
    }
    fn widget(&mut self, nid: u8, kind: u32, caps: u32, conns: &[u8]) {
        let has = if conns.is_empty() { 0 } else { HAS_CONNS };
        self.set(nid, WIDGET_CAPS, kind << 20 | caps | has);
        self.set(nid, CONN_LEN, conns.len() as u32);
        for (i, four) in conns.chunks(4).enumerate() {
            let w = four.iter().rev().fold(0, |w, &c| w << 8 | c as u32);
            self.regs.insert((nid, 0xF0200 | i as u32 * 4), w);
        }
    }
    fn pin(&mut self, nid: u8, device: u32, caps: u32, conns: &[u8]) {
        self.widget(nid, PIN, HAS_OUT_AMP, conns);
        self.set(nid, PIN_CAPS, caps);
        self.regs.insert((nid, 0xF1C00), device << 20 | 0x0101_0000);
    }
    fn has(&self, nid: u8, verb: u32) -> bool {
        self.sent.contains(&(nid, verb))
    }
}

const OUT: u32 = 1 << 4;
const HP: u32 = 1 << 3;
const EAPD: u32 = 1 << 16;

/// QEMU'nun hda-duplex codec'i: DAC 2 -> hat çıkışı 3.
#[test]
fn qemu_duplex() {
    let mut f = Fake::new(2, 4);
    f.widget(2, DAC, HAS_OUT_AMP | AMP_OVERRIDE | 1, &[]);
    f.set(2, OUT_AMP, 0x8003_4A4A);
    f.pin(3, 0, OUT, &[2]);
    f.widget(4, 1, 1, &[5]);
    f.pin(5, 8, 1 << 5, &[]);
    assert_eq!(setup(&mut f, 1), Some(1));
    assert!(f.has(2, 0x20011) && f.has(2, 0x70610));
    assert!(f.has(2, 0x3B04A), "kendi yükselteç bilgisi: {:x?}", f.sent);
    assert!(f.has(3, 0x70740));
    assert!(!f.sent.iter().any(|&(n, _)| n > 3));
}

/// Realtek biçimi: karıştırıcılar, seçici, EAPD, kulaklık sürücüsü, dijital çıkış.
fn realtek() -> Fake {
    let mut f = Fake::new(0x02, 0x23);
    let amps = HAS_OUT_AMP | AMP_OVERRIDE | 1;
    for dac in [0x02, 0x03] {
        f.widget(dac, DAC, amps, &[]);
        f.set(dac, OUT_AMP, 0x0005_5757);
    }
    f.widget(0x06, DAC, DIGITAL, &[]);
    // Mikrofon dönüş karıştırıcısı: DAC'a çıkmaz.
    f.widget(0x0B, MIXER, HAS_IN_AMP, &[0x18, 0x19]);
    f.widget(0x0C, MIXER, HAS_IN_AMP, &[0x02, 0x0B]);
    f.widget(0x0D, MIXER, HAS_IN_AMP, &[0x03, 0x0B]);
    f.pin(0x14, 1, OUT | EAPD, &[0x0C, 0x0D]);
    f.pin(0x15, 2, OUT | HP | EAPD, &[0x0C, 0x0D]);
    f.pin(0x18, 0xA, OUT, &[0x0C]);
    f.pin(0x1B, 0, OUT, &[0x0B, 0x0D]);
    f.pin(0x1E, 4, OUT, &[0x06]);
    f.widget(0x1E, PIN, DIGITAL, &[0x06]);
    f
}

#[test]
fn realtek_all_outputs() {
    let mut f = realtek();
    assert_eq!(setup(&mut f, 1), Some(3));
    // Hoparlör ve kulaklık 0x0C -> DAC 2'yi paylaşır; hat çıkışı 0x0D -> DAC 3.
    assert!(f.has(0x14, 0x70100) && f.has(0x15, 0x70100) && f.has(0x1B, 0x70101), "{:x?}", f.sent);
    assert!(f.has(0x14, 0x70740) && f.has(0x14, 0x70C02));
    assert!(f.has(0x15, 0x707C0) && f.has(0x15, 0x70C02));
    assert!(f.has(0x02, 0x70610) && f.has(0x03, 0x70610));
    assert!(f.has(0x02, 0x3B057));
    // Karıştırıcının yalnız DAC girişi açılır.
    assert!(f.has(0x0C, 0x37017) && !f.sent.contains(&(0x0C, 0x37117)), "{:x?}", f.sent);
    assert!(!f.sent.iter().any(|&(n, _)| [0x06, 0x0B, 0x18, 0x1E].contains(&n)));
}

/// Seçicinin giriş yükselteci, seçilen giriş kaçıncı olursa olsun 0 numaradadır.
#[test]
fn selector_amp() {
    let mut f = Fake::new(2, 3);
    f.widget(2, DAC, 0, &[]);
    f.widget(3, SELECTOR, HAS_IN_AMP, &[4, 2]);
    f.pin(4, 1, OUT, &[3]);
    assert_eq!(setup(&mut f, 1), Some(1));
    assert!(f.has(3, 0x70101) && f.has(3, 0x37017), "{:x?}", f.sent);
}

/// Aralıklı ve uzun biçimli bağlantı listesi; seçilen giriş açılmış listedeki sıradır.
#[test]
fn ranges_and_long_form() {
    let mut f = Fake::new(2, 10);
    f.widget(9, DAC, 0, &[]);
    for n in 5..9 {
        f.widget(n, 1, 0, &[]);
    }
    f.pin(10, 1, OUT, &[0]);
    f.set(10, CONN_LEN, 2);
    f.regs.insert((10, 0xF0200), 0x8905); // 5, sonra 9'a kadar
    assert_eq!(setup(&mut f, 1), Some(1));
    assert!(f.has(10, 0x70104), "{:x?}", f.sent);

    let mut f = Fake::new(2, 10);
    f.widget(9, DAC, 0, &[]);
    f.pin(10, 1, OUT, &[0]);
    f.set(10, CONN_LEN, 0x80 | 3);
    f.regs.insert((10, 0xF0200), 0x0100_0003); // 3, 256 (geçersiz)
    f.regs.insert((10, 0xF0202), 9);
    assert_eq!(setup(&mut f, 1), Some(1));
    assert!(f.has(10, 0x70102), "{:x?}", f.sent);
}

#[test]
fn loops_and_depth() {
    // Seçici ile karıştırıcı birbirini gösterir; DAC yok.
    let mut f = Fake::new(2, 4);
    f.widget(2, SELECTOR, 0, &[3, 2]);
    f.widget(3, MIXER, 0, &[2, 3, 5]);
    f.pin(4, 1, OUT, &[2, 4]);
    f.pin(5, 1, OUT, &[5]);
    assert_eq!(setup(&mut f, 1), Some(0));
    assert_eq!(f.sent, [(1, 0x70500)]);

    // Sınırdan uzun zincir bulunmaz.
    let mut f = Fake::new(2, 20);
    f.widget(2, DAC, 0, &[]);
    for n in 3..14 {
        f.widget(n, SELECTOR, 0, &[n - 1]);
    }
    f.pin(14, 1, OUT, &[13]);
    assert_eq!(setup(&mut f, 1), Some(0));
}

/// HDMI codec'i: yalnız dijital parçalar.
#[test]
fn hdmi_has_no_output() {
    let mut f = Fake::new(2, 2);
    f.widget(2, DAC, DIGITAL, &[]);
    f.pin(3, 5, OUT, &[2]);
    f.widget(3, PIN, DIGITAL, &[2]);
    assert_eq!(setup(&mut f, 1), Some(0));
}

#[test]
fn garbage_and_silence() {
    for v in [0, u32::MAX, 0x8080_8080, 0x00FF_00FF, 0x0001_00FF, 0x0040_0101, 0x1234_5678] {
        let mut f = Fake { garbage: Some(v), ..Fake::default() };
        setup(&mut f, 1);
    }
    let mut f = realtek();
    setup(&mut f, 1);
    let all = f.calls;
    for n in 0..all {
        let mut f = realtek();
        f.dies_after = Some(n);
        assert_eq!(setup(&mut f, 1), None, "{n}. komuttan sonra");
    }
}

#[test]
fn square_wave() {
    let mut s = Square::default();
    assert!((0..100).all(|_| s.next(0) == 0));
    let a: Vec<i16> = (0..RATE).map(|_| s.next(1000)).collect();
    let rising = a.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count();
    assert!((999..=1001).contains(&rising), "{rising}");
    assert!(a[96..].iter().all(|&x| x.unsigned_abs() as i32 >= AMPLITUDE - RAMP));
    assert!(a.iter().all(|&x| (x as i32).abs() <= AMPLITUDE));
    assert!(a[0].unsigned_abs() as i32 <= RAMP, "rampasız açılış");

    // Ton değişince evre kaldığı yerden sürer.
    let phase = s.phase;
    s.next(2000);
    assert_eq!(s.phase.wrapping_sub(phase), s.step);

    // Susma da rampalıdır ve 2 ms içinde biter.
    let b: Vec<i16> = (0..200).map(|_| s.next(0)).collect();
    assert!(b[0].unsigned_abs() > 0 && b[100..].iter().all(|&x| x == 0));
    for hz in [19, 24_000, u32::MAX] {
        assert!((0..200).map(|_| s.next(hz)).last() == Some(0));
    }
}
