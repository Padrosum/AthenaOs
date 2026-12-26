//! USB HID rapor çözümleyici, tarama kodu eşleyici ve yazılımsal tuş yineleyici.
#![no_std]

pub mod desc;
pub mod kbd;
pub mod keymap;

pub use desc::{
    AxisField, CapsLedSpec, DecodedKbd, DecodedReport, MouseReport, ReportMap, ReportSpec,
    extract_bits, parse_report_descriptor,
};
pub use kbd::{KbdState, REPEAT_DELAY_MS, REPEAT_PERIOD_MS};
pub use keymap::{is_lock_scancode, is_modifier_scancode, usage_to_scancode};

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    /// Standart USB HID klavye rapor tanımlayıcısı (HID 1.11 Ek E.6).
    const STD_KBD_DESC: &[u8] = &[
        0x05, 0x01, // Usage Page (Generic Desktop)
        0x09, 0x06, // Usage (Keyboard)
        0xA1, 0x01, // Collection (Application)
        0x05, 0x07, //   Usage Page (Keyboard/Keypad)
        0x19, 0xE0, //   Usage Minimum (224)
        0x29, 0xE7, //   Usage Maximum (231)
        0x15, 0x00, //   Logical Minimum (0)
        0x25, 0x01, //   Logical Maximum (1)
        0x75, 0x01, //   Report Size (1)
        0x95, 0x08, //   Report Count (8)
        0x81, 0x02, //   Input (Data, Var, Abs)
        0x95, 0x01, //   Report Count (1)
        0x75, 0x08, //   Report Size (8)
        0x81, 0x01, //   Input (Const)
        0x95, 0x05, //   Report Count (5)
        0x75, 0x01, //   Report Size (1)
        0x05, 0x08, //   Usage Page (LEDs)
        0x19, 0x01, //   Usage Minimum (1)
        0x29, 0x05, //   Usage Maximum (5)
        0x91, 0x02, //   Output (Data, Var, Abs)
        0x95, 0x01, //   Report Count (1)
        0x75, 0x03, //   Report Size (3)
        0x91, 0x01, //   Output (Const)
        0x95, 0x06, //   Report Count (6)
        0x75, 0x08, //   Report Size (8)
        0x15, 0x00, //   Logical Minimum (0)
        0x25, 0x65, //   Logical Maximum (101)
        0x05, 0x07, //   Usage Page (Keyboard/Keypad)
        0x19, 0x00, //   Usage Minimum (0)
        0x29, 0x65, //   Usage Maximum (101)
        0x81, 0x00, //   Input (Data, Array)
        0xC0, // End Collection
    ];

    /// 12 bitlik göreli X/Y ve Report ID 2 kullanan kablosuz fare + Report ID 1 klavye bileşik tanımlayıcı.
    const WIRELESS_COMBO_DESC: &[u8] = &[
        // Rapor 1: Klavye
        0x05, 0x01, 0x09, 0x06, 0xA1, 0x01,
        0x85, 0x01, // Report ID (1)
        0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01,
        0x75, 0x01, 0x95, 0x08, 0x81, 0x02,
        0x75, 0x08, 0x95, 0x06, 0x15, 0x00, 0x26, 0xFF, 0x00,
        0x19, 0x00, 0x29, 0xFF, 0x81, 0x00,
        0xC0,
        // Rapor 2: 12 bitlik X/Y fare
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01,
        0x85, 0x02, // Report ID (2)
        0x09, 0x01, 0xA1, 0x00, // Collection (Physical)
        0x05, 0x09, 0x19, 0x01, 0x29, 0x05, 0x15, 0x00, 0x25, 0x01,
        0x75, 0x01, 0x95, 0x05, 0x81, 0x02, // 5 düğme
        0x75, 0x03, 0x95, 0x01, 0x81, 0x01, // 3 bit dolgu -> 8. bit
        0x05, 0x01, 0x09, 0x30, 0x09, 0x31, // X, Y
        0x16, 0x01, 0xF8, // Logical Min (-2047)
        0x26, 0xFF, 0x07, // Logical Max (2047)
        0x75, 0x0C, // Report Size (12)
        0x95, 0x02, // Report Count (2)
        0x81, 0x06, // Input (Data, Var, Rel)
        0x09, 0x38, // Wheel
        0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x01, 0x81, 0x06,
        0xC0,
        0xC0,
    ];

    /// 16 bitlik göreli X/Y oyuncu faresi (Push/Pop içerir).
    const GAMING_16BIT_MOUSE_DESC: &[u8] = &[
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01,
        0x09, 0x01, 0xA1, 0x00,
        0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00, 0x25, 0x01,
        0x75, 0x01, 0x95, 0x08, 0x81, 0x02, // 8 düğme (bayt 0)
        0xA4, // Push
        0x05, 0x01, 0x09, 0x30, 0x09, 0x31,
        0x16, 0x00, 0x80, // Logical Min (-32768)
        0x26, 0xFF, 0x7F, // Logical Max (32767)
        0x75, 0x10, 0x95, 0x02, 0x81, 0x06, // 16 bit X, Y (bayt 1..5)
        0xB4, // Pop
        0xC0, 0xC0,
    ];

    /// QEMU usb-tablet benzeri 16 bitlik mutlak işaretçi.
    const TABLET_ABS_DESC: &[u8] = &[
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01,
        0x09, 0x01, 0xA1, 0x00,
        0x05, 0x09, 0x19, 0x01, 0x29, 0x03, 0x15, 0x00, 0x25, 0x01,
        0x75, 0x01, 0x95, 0x03, 0x81, 0x02,
        0x75, 0x05, 0x95, 0x01, 0x81, 0x01,
        0x05, 0x01, 0x09, 0x30, 0x09, 0x31,
        0x15, 0x00, 0x26, 0xFF, 0x7F, // 0..32767
        0x75, 0x10, 0x95, 0x02, 0x81, 0x02, // Abs
        0xC0, 0xC0,
    ];

    #[test]
    fn parse_standard_keyboard_and_caps_led() {
        let map = parse_report_descriptor(STD_KBD_DESC);
        assert!(map.has_keyboard());
        assert!(!map.has_mouse());
        assert!(!map.has_report_id);

        // Sol Shift (bit 1) + 'a' (0x04) + ISO tuşu (0x64)
        let rep = map.decode(&[0x02, 0x00, 0x04, 0x64, 0, 0, 0, 0]).unwrap();
        let kbd = rep.kbd.unwrap();
        assert!(!kbd.rollover);
        let mut st = KbdState::new();
        let mut evs = Vec::new();
        st.apply(&kbd, |sc, p| evs.push((sc, p)));
        // Değiştirici (Sol Shift 0x2A) harflerden önce gelmeli.
        assert_eq!(evs, std::vec![(0x2A, true), (0x1E, true), (0x56, true)]);

        let mut led_buf = [0u8; 8];
        let (rid, len) = map.build_caps_led(true, &mut led_buf).unwrap();
        assert_eq!((rid, len, led_buf[0]), (0, 1, 0x02));
    }

    #[test]
    fn parse_wireless_combo_12bit_xy() {
        let map = parse_report_descriptor(WIRELESS_COMBO_DESC);
        assert!(map.has_report_id);
        assert!(map.has_keyboard());
        assert!(map.has_mouse());

        // Rapor 1: Sağ Alt (bit 6 = 0x40) + ISO #/~ (0x32 -> 0x2B) + KP Enter (0x58 -> 0x9C)
        let r1 = map.decode(&[0x01, 0x40, 0x32, 0x58, 0, 0, 0, 0]).unwrap();
        let mut st = KbdState::new();
        let mut evs = Vec::new();
        st.apply(&r1.kbd.unwrap(), |sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x38 | 0x80, true), (0x2B, true), (0x1C | 0x80, true)]);

        // Rapor 2: Düğme 1+2 (0x03), dx = -5 (0xFFB), dy = +300 (0x12C)
        // 12 bit paketleme: dx = 0xFFB -> byte1=0xFB, byte2_lo=0xF; dy = 0x12C -> byte2_hi=0xC, byte3=0x12
        let r2 = map.decode(&[0x02, 0x03, 0xFB, 0xCF, 0x12, 0x00]).unwrap();
        assert_eq!(r2.mouse, Some(MouseReport::Relative { dx: -5, dy: 300, buttons: 0x03 }));
        assert_eq!(r2.wheel, 0);
        let geri = map.decode(&[0x02, 0x00, 0, 0, 0, 0xFE]).unwrap();
        assert_eq!(geri.wheel, -2);
        // Tekerlek baytı gelmeyen kısa rapor fareyi durdurmaz.
        assert_eq!(map.decode(&[0x02, 0x00, 0, 0, 0]).unwrap().wheel, 0);
    }

    #[test]
    fn parse_16bit_gaming_mouse_and_tablet() {
        let m16 = parse_report_descriptor(GAMING_16BIT_MOUSE_DESC);
        assert!(m16.has_mouse());
        let dx: i16 = -1024;
        let dy: i16 = 2048;
        let pkt = [0x05, dx as u8, (dx >> 8) as u8, dy as u8, (dy >> 8) as u8];
        let d = m16.decode(&pkt).unwrap();
        assert_eq!(d.mouse, Some(MouseReport::Relative { dx: -1024, dy: 2048, buttons: 0x05 }));

        let tab = parse_report_descriptor(TABLET_ABS_DESC);
        let d2 = tab.decode(&[0x01, 0x00, 0x40, 0xFF, 0x7F]).unwrap();
        assert_eq!(
            d2.mouse,
            Some(MouseReport::Absolute {
                x: 16384,
                y: 32767,
                min_x: 0,
                max_x: 32767,
                min_y: 0,
                max_y: 32767,
                buttons: 1,
            })
        );
    }

    #[test]
    fn malformed_descriptors_never_panic() {
        let cases: &[&[u8]] = &[
            &[],
            &[0xFE],
            &[0xFE, 0xFF, 0x01, 0x00],
            &[0x05],                                     // eksik veri baytı
            &[0x75, 0xFF, 0x95, 0xFF, 0x81, 0x02],       // taşan bit sayısı
            &[0xC0, 0xC0, 0xB4, 0xB4],                   // boş yığından pop/end
            &[0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4], // yığın taşması
            &[0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x75, 0x00, 0x95, 0x02, 0x81, 0x06], // size=0
        ];
        for c in cases {
            let map = parse_report_descriptor(c);
            let _ = map.decode(&[0u8; 8]);
        }
        // Kısa rapor verisi güvenle None döner.
        let m = ReportMap::boot_mouse();
        assert!(m.decode(&[0x01]).is_none());
    }

    #[test]
    fn key_diffing_rollover_and_release_all() {
        let map = ReportMap::boot_keyboard();
        let mut st = KbdState::new();
        let mut evs = Vec::new();

        // 'a' (0x04) ve 'b' (0x05) basılır
        let r1 = map.decode(&[0, 0, 0x04, 0x05, 0, 0, 0, 0]).unwrap().kbd.unwrap();
        st.apply(&r1, |sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x1E, true), (0x30, true)]);
        evs.clear();

        // Rollover hatası (0x01) yoksayılır, basılı tuşlar korunur
        let r_err = map.decode(&[0, 0, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01]).unwrap().kbd.unwrap();
        assert!(r_err.rollover);
        st.apply(&r_err, |sc, p| evs.push((sc, p)));
        assert!(evs.is_empty());
        assert!(st.any_down());

        // 'a' bırakılır, 'c' (0x06 -> 0x2E) basılır
        let r2 = map.decode(&[0, 0, 0x05, 0x06, 0, 0, 0, 0]).unwrap().kbd.unwrap();
        st.apply(&r2, |sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x1E, false), (0x2E, true)]);
        evs.clear();

        // Çıkarma / hata: kalan her tuş bırakılır
        st.release_all(|sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x2E, false), (0x30, false)]);
        assert!(!st.any_down());
    }

    #[test]
    fn auto_repeat_timing_and_modifiers() {
        let map = ReportMap::boot_keyboard();
        let mut st = KbdState::new();
        let mut evs = Vec::new();

        // Yalnız değiştirici (Sol Ctrl 0x01) yineleme yapmamalı
        let r_mod = map.decode(&[0x01, 0, 0, 0, 0, 0, 0, 0]).unwrap().kbd.unwrap();
        st.apply(&r_mod, |_, _| {});
        for _ in 0..600 {
            st.tick(|sc, p| evs.push((sc, p)));
        }
        assert!(evs.is_empty());

        // 'a' (0x04 -> 0x1E) basılır: 399 ms sonra henüz yineleme yok, 400. ms'de ilk yineleme
        let r_a = map.decode(&[0x01, 0, 0x04, 0, 0, 0, 0, 0]).unwrap().kbd.unwrap();
        st.apply(&r_a, |_, _| {});
        for _ in 0..(REPEAT_DELAY_MS - 1) {
            st.tick(|sc, p| evs.push((sc, p)));
        }
        assert!(evs.is_empty());
        st.tick(|sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x1E, true)]);
        evs.clear();

        // Sonraki 330 ms'de tam 10 yineleme (~30/sn)
        for _ in 0..(REPEAT_PERIOD_MS as usize * 10) {
            st.tick(|sc, p| evs.push((sc, p)));
        }
        assert_eq!(evs.len(), 10);
        assert!(evs.iter().all(|&e| e == (0x1E, true)));
        evs.clear();

        // İkinci tuş 'b' (0x05 -> 0x30) basılınca yalnız 'b' yinelenir
        let r_ab = map.decode(&[0x01, 0, 0x04, 0x05, 0, 0, 0, 0]).unwrap().kbd.unwrap();
        st.apply(&r_ab, |_, _| {});
        for _ in 0..REPEAT_DELAY_MS {
            st.tick(|sc, p| evs.push((sc, p)));
        }
        assert_eq!(evs, std::vec![(0x30, true)]);
        evs.clear();

        // 'b' bırakılınca ('a' hâlâ basılı olsa da) yineleme durur
        st.apply(&r_a, |_, _| {});
        for _ in 0..600 {
            st.tick(|sc, p| evs.push((sc, p)));
        }
        assert!(evs.is_empty());
    }

    #[test]
    fn nkro_bitmap_keyboard_and_many_vendor_reports() {
        // 20 üretici raporundan sonra gelen NKRO bit eşlemli klavye ve fare raporları.
        let mut desc = Vec::new();
        for rid in 0x10u8..0x24 {
            desc.extend_from_slice(&[
                0x06, 0x00, 0xFF, // Usage Page (Vendor)
                0x09, 0x01, 0xA1, 0x01,
                0x85, rid,
                0x75, 0x08, 0x95, 0x04, 0x81, 0x02,
                0xC0,
            ]);
        }
        // Rapor 0x30: NKRO klavye (8 değiştirici + 0x04..0x1D harfleri bit eşlemli)
        desc.extend_from_slice(&[
            0x05, 0x01, 0x09, 0x06, 0xA1, 0x01,
            0x85, 0x30,
            0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01,
            0x75, 0x01, 0x95, 0x08, 0x81, 0x02,
            0x19, 0x04, 0x29, 0x1D, 0x75, 0x01, 0x95, 0x1A, 0x81, 0x02,
            0x75, 0x06, 0x95, 0x01, 0x81, 0x01,
            0xC0,
        ]);
        let map = parse_report_descriptor(&desc);
        assert!(map.has_keyboard());
        // Rapor 0x30: Sol Ctrl (0x01) + 'a' (bit 0) + 'c' (bit 2)
        let rep = map.decode(&[0x30, 0x01, 0x05, 0, 0, 0]).unwrap().kbd.unwrap();
        let mut st = KbdState::new();
        let mut evs = Vec::new();
        st.apply(&rep, |sc, p| evs.push((sc, p)));
        assert_eq!(evs, std::vec![(0x1D, true), (0x1E, true), (0x2E, true)]);
        // Boş rapor verisi None dönmeli (tuşları yanlışlıkla bırakmamalı)
        assert!(ReportMap::boot_keyboard().decode(&[]).is_none());
    }

    #[test]
    fn special_keys_mapping() {
        assert_eq!(usage_to_scancode(0x64), Some(0x56)); // ISO
        assert_eq!(usage_to_scancode(0x32), Some(0x2B)); // ISO # ~
        assert_eq!(usage_to_scancode(0x58), Some(0x1C | 0x80)); // KP Enter
        assert_eq!(usage_to_scancode(0x54), Some(0x35 | 0x80)); // KP /
        assert_eq!(usage_to_scancode(0xE4), Some(0x1D | 0x80)); // Sağ Ctrl
        assert_eq!(usage_to_scancode(0xE6), Some(0x38 | 0x80)); // Sağ Alt
        assert_eq!(usage_to_scancode(0x52), Some(0x48 | 0x80)); // Yukarı ok
        assert_eq!(usage_to_scancode(0x51), Some(0x50 | 0x80)); // Aşağı ok
        assert_eq!(usage_to_scancode(0x50), Some(0x4B | 0x80)); // Sol ok
        assert_eq!(usage_to_scancode(0x4F), Some(0x4D | 0x80)); // Sağ ok
    }
}
