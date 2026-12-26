//! HID 1.11 rapor tanımlayıcı çözümleyicisi (ayırmasız, sabit kapasiteli).
//!
//! Önyükleme (boot) ve genel rapor kiplerini, rapor kimliklerini (Report ID),
//! 8/12/16 bitlik (ve keyfî bit genişlikli) göreli/mutlak fare eksenlerini,
//! düğmeleri, dizi ve bit eşlemli (NKRO) klavye alanlarını ve Caps Lock LED
//! çıkış raporunu destekler.

use crate::keymap::usage_to_scancode;

pub const MAX_REPORTS: usize = 16;
const MAX_KEY_VARS: usize = 16;
const MAX_KEY_ARRAYS: usize = 4;
const MAX_BUTTON_FIELDS: usize = 8;
const MAX_LOCAL_USAGES: usize = 64;
const MAX_GLOBAL_STACK: usize = 8;
const MAX_COLL_STACK: usize = 16;

const PAGE_GENERIC_DESKTOP: u16 = 0x01;
const PAGE_KEYBOARD: u16 = 0x07;
const PAGE_LEDS: u16 = 0x08;
const PAGE_BUTTON: u16 = 0x09;

const USAGE_POINTER: u16 = 0x01;
const USAGE_MOUSE: u16 = 0x02;
const USAGE_KEYBOARD: u16 = 0x06;
const USAGE_KEYPAD: u16 = 0x07;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_WHEEL: u16 = 0x38;
const USAGE_CAPS_LOCK_LED: u16 = 0x02;

#[derive(Debug, Clone, Copy, Default)]
struct KeyVarField {
    bit_offset: u16,
    usage_first: u16,
    count: u16,
}

#[derive(Debug, Clone, Copy, Default)]
struct KeyArrayField {
    bit_offset: u16,
    bit_size: u8,
    count: u8,
    usage_min: u16,
    logical_min: i32,
}

#[derive(Debug, Clone, Copy, Default)]
struct ButtonField {
    bit_offset: u16,
    /// 0-tabanlı düğme bit numarası (HID Button 1 -> 0).
    first_btn: u8,
    count: u8,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AxisField {
    pub bit_offset: u16,
    pub bit_size: u8,
    pub is_relative: bool,
    pub is_signed: bool,
    pub logical_min: i32,
    pub logical_max: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct ReportSpec {
    pub id: u8,
    pub has_kbd: bool,
    pub has_mouse: bool,
    key_vars: [KeyVarField; MAX_KEY_VARS],
    key_var_len: u8,
    key_arrays: [KeyArrayField; MAX_KEY_ARRAYS],
    key_array_len: u8,
    buttons: [ButtonField; MAX_BUTTON_FIELDS],
    button_len: u8,
    x: Option<AxisField>,
    y: Option<AxisField>,
    wheel: Option<AxisField>,
}

impl ReportSpec {
    const fn empty(id: u8) -> Self {
        Self {
            id,
            has_kbd: false,
            has_mouse: false,
            key_vars: [KeyVarField { bit_offset: 0, usage_first: 0, count: 0 }; MAX_KEY_VARS],
            key_var_len: 0,
            key_arrays: [KeyArrayField {
                bit_offset: 0,
                bit_size: 0,
                count: 0,
                usage_min: 0,
                logical_min: 0,
            }; MAX_KEY_ARRAYS],
            key_array_len: 0,
            buttons: [ButtonField { bit_offset: 0, first_btn: 0, count: 0 }; MAX_BUTTON_FIELDS],
            button_len: 0,
            x: None,
            y: None,
            wheel: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CapsLedSpec {
    pub report_id: u8,
    pub has_report_id: bool,
    pub bit_offset: u16,
    pub byte_len: u8,
}

/// Bir HID arayüzünün bütün rapor tanımları.
#[derive(Debug, Clone, Copy)]
pub struct ReportMap {
    pub has_report_id: bool,
    reports: [ReportSpec; MAX_REPORTS],
    report_len: u8,
    pub caps_led: Option<CapsLedSpec>,
}

/// Çözümlenmiş fare olayı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseReport {
    Relative { dx: i32, dy: i32, buttons: u8 },
    Absolute { x: i32, y: i32, min_x: i32, max_x: i32, min_y: i32, max_y: i32, buttons: u8 },
}

/// Çözümlenmiş tek bir HID girdi raporu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedReport {
    pub kbd: Option<DecodedKbd>,
    pub mouse: Option<MouseReport>,
    /// Tekerlek adımı; ileri (yukarı) artı.
    pub wheel: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedKbd {
    /// Basılı tarama kodlarının 256 bitlik kümesi.
    pub down: [u64; 4],
    /// Taşma/hata raporu (ErrorRollOver vb.) ise true; yoksayılmalı.
    pub rollover: bool,
}

impl ReportMap {
    const fn empty() -> Self {
        Self {
            has_report_id: false,
            reports: [ReportSpec::empty(0); MAX_REPORTS],
            report_len: 0,
            caps_led: None,
        }
    }

    /// Standart 8 baytlık önyükleme kipi (Boot Protocol) klavye haritası.
    pub const fn boot_keyboard() -> Self {
        let mut map = Self::empty();
        let mut r = ReportSpec::empty(0);
        r.has_kbd = true;
        r.key_vars[0] = KeyVarField { bit_offset: 0, usage_first: 0xE0, count: 8 };
        r.key_var_len = 1;
        r.key_arrays[0] = KeyArrayField {
            bit_offset: 16,
            bit_size: 8,
            count: 6,
            usage_min: 0,
            logical_min: 0,
        };
        r.key_array_len = 1;
        map.reports[0] = r;
        map.report_len = 1;
        map.caps_led = Some(CapsLedSpec {
            report_id: 0,
            has_report_id: false,
            bit_offset: 1, // bit 0: Num, bit 1: Caps, bit 2: Scroll
            byte_len: 1,
        });
        map
    }

    /// Standart önyükleme kipi (Boot Protocol) fare haritası.
    pub const fn boot_mouse() -> Self {
        let mut map = Self::empty();
        let mut r = ReportSpec::empty(0);
        r.has_mouse = true;
        r.buttons[0] = ButtonField { bit_offset: 0, first_btn: 0, count: 3 };
        r.button_len = 1;
        r.x = Some(AxisField {
            bit_offset: 8,
            bit_size: 8,
            is_relative: true,
            is_signed: true,
            logical_min: -127,
            logical_max: 127,
        });
        r.y = Some(AxisField {
            bit_offset: 16,
            bit_size: 8,
            is_relative: true,
            is_signed: true,
            logical_min: -127,
            logical_max: 127,
        });
        map.reports[0] = r;
        map.report_len = 1;
        map
    }

    pub fn has_keyboard(&self) -> bool {
        self.reports[..self.report_len as usize].iter().any(|r| r.has_kbd)
    }

    pub fn has_mouse(&self) -> bool {
        self.reports[..self.report_len as usize].iter().any(|r| r.has_mouse)
    }

    pub fn has_any(&self) -> bool {
        self.has_keyboard() || self.has_mouse()
    }

    /// Caps Lock LED için `SET_REPORT` veri yükünü hazırlar; `(report_id, bayt_sayısı)` döner.
    pub fn build_caps_led(&self, caps_on: bool, out: &mut [u8; 8]) -> Option<(u8, usize)> {
        let led = self.caps_led?;
        out.fill(0);
        let payload_len = (led.byte_len as usize).clamp(1, 7);
        let offset = if led.has_report_id {
            out[0] = led.report_id;
            1
        } else {
            0
        };
        let byte_i = (led.bit_offset / 8) as usize;
        let bit_i = (led.bit_offset % 8) as u8;
        if offset + byte_i >= out.len() {
            return None;
        }
        if caps_on {
            out[offset + byte_i] |= 1 << bit_i;
        }
        Some((led.report_id, offset + payload_len))
    }

    /// Gelen ham HID girdi raporunu çözümler.
    pub fn decode(&self, raw: &[u8]) -> Option<DecodedReport> {
        let (id, payload) = if self.has_report_id {
            let (&first, rest) = raw.split_first()?;
            (first, rest)
        } else {
            (0, raw)
        };
        let spec = self.reports[..self.report_len as usize].iter().find(|r| r.id == id)?;
        let kbd = if spec.has_kbd { decode_kbd(spec, payload) } else { None };
        let mouse = if spec.has_mouse { decode_mouse(spec, payload) } else { None };
        if kbd.is_none() && mouse.is_none() {
            return None;
        }
        let wheel = spec.wheel.filter(|_| mouse.is_some());
        let wheel = wheel.and_then(|a| extract_bits(payload, a.bit_offset, a.bit_size, a.is_signed));
        Some(DecodedReport { kbd, mouse, wheel: wheel.unwrap_or(0) })
    }

    fn find_or_add_report(&mut self, id: u8) -> Option<usize> {
        for i in 0..self.report_len as usize {
            if self.reports[i].id == id {
                return Some(i);
            }
        }
        if (self.report_len as usize) >= MAX_REPORTS {
            return None;
        }
        let idx = self.report_len as usize;
        self.reports[idx] = ReportSpec::empty(id);
        self.report_len += 1;
        Some(idx)
    }
}

fn decode_kbd(spec: &ReportSpec, payload: &[u8]) -> Option<DecodedKbd> {
    if payload.is_empty() {
        return None;
    }
    let mut down = [0u64; 4];
    let mut rollover = false;
    let mut read_any = false;

    for v in &spec.key_vars[..spec.key_var_len as usize] {
        for i in 0..v.count {
            let bit = v.bit_offset.saturating_add(i);
            let Some(val) = extract_bits(payload, bit, 1, false) else {
                break;
            };
            read_any = true;
            if val == 1 {
                let usage = v.usage_first.saturating_add(i);
                if let Some(sc) = usage_to_scancode(usage) {
                    set_bit(&mut down, sc);
                }
            }
        }
    }

    for a in &spec.key_arrays[..spec.key_array_len as usize] {
        for i in 0..a.count {
            let bit = a.bit_offset.saturating_add(u16::from(i).saturating_mul(u16::from(a.bit_size)));
            let Some(raw_val) = extract_bits(payload, bit, a.bit_size, a.logical_min < 0) else {
                break;
            };
            read_any = true;
            if raw_val == 0 && a.logical_min == 0 {
                continue;
            }
            if raw_val < a.logical_min {
                continue;
            }
            let delta = (raw_val - a.logical_min) as u32;
            let usage = u32::from(a.usage_min).saturating_add(delta);
            if matches!(usage, 1..=3) {
                rollover = true;
                continue;
            }
            if let Ok(u16_usage) = u16::try_from(usage)
                && let Some(sc) = usage_to_scancode(u16_usage)
            {
                set_bit(&mut down, sc);
            }
        }
    }

    if !read_any {
        return None;
    }
    Some(DecodedKbd { down, rollover })
}

fn decode_mouse(spec: &ReportSpec, payload: &[u8]) -> Option<MouseReport> {
    let mut buttons: u8 = 0;
    for b in &spec.buttons[..spec.button_len as usize] {
        for i in 0..b.count {
            let btn_idx = b.first_btn.saturating_add(i);
            if btn_idx >= 8 {
                continue;
            }
            let bit = b.bit_offset.saturating_add(u16::from(i));
            if extract_bits(payload, bit, 1, false) == Some(1) {
                buttons |= 1 << btn_idx;
            }
        }
    }

    let x_val = match spec.x {
        Some(ax) => extract_bits(payload, ax.bit_offset, ax.bit_size, ax.is_signed)?,
        None => 0,
    };
    let y_val = match spec.y {
        Some(ax) => extract_bits(payload, ax.bit_offset, ax.bit_size, ax.is_signed)?,
        None => 0,
    };

    let is_abs = spec.x.is_some_and(|a| !a.is_relative) || spec.y.is_some_and(|a| !a.is_relative);
    if is_abs {
        let (min_x, max_x) = spec.x.map(|a| (a.logical_min, a.logical_max)).unwrap_or((0, 0));
        let (min_y, max_y) = spec.y.map(|a| (a.logical_min, a.logical_max)).unwrap_or((0, 0));
        Some(MouseReport::Absolute { x: x_val, y: y_val, min_x, max_x, min_y, max_y, buttons })
    } else {
        Some(MouseReport::Relative { dx: x_val, dy: y_val, buttons })
    }
}

/// Küçük endianlı bit akışından `bit_size` (1..=32) bit okur; sınır aşımında `None`.
pub fn extract_bits(data: &[u8], bit_offset: u16, bit_size: u8, signed: bool) -> Option<i32> {
    if bit_size == 0 || bit_size > 32 {
        return None;
    }
    let start = usize::from(bit_offset);
    let len = usize::from(bit_size);
    if start.checked_add(len)? > data.len().saturating_mul(8) {
        return None;
    }
    let mut val: u32 = 0;
    for i in 0..len {
        let pos = start + i;
        if (data[pos / 8] >> (pos % 8)) & 1 != 0 {
            val |= 1u32 << i;
        }
    }
    if signed && bit_size < 32 && (val & (1u32 << (bit_size - 1))) != 0 {
        val |= !((1u32 << bit_size) - 1);
    }
    Some(val as i32)
}

#[inline]
pub fn set_bit(mask: &mut [u64; 4], idx: u8) {
    mask[(idx >> 6) as usize] |= 1u64 << (idx & 63);
}

#[derive(Clone, Copy, Default)]
struct GlobalState {
    usage_page: u16,
    logical_min: i32,
    logical_max: i32,
    logical_max_raw: u32,
    logical_max_size: u8,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

#[derive(Clone, Copy)]
struct LocalState {
    usages: [u32; MAX_LOCAL_USAGES],
    usage_len: u8,
    usage_min: Option<u32>,
    usage_max: Option<u32>,
}

impl LocalState {
    const fn empty() -> Self {
        Self { usages: [0; MAX_LOCAL_USAGES], usage_len: 0, usage_min: None, usage_max: None }
    }

    fn clear(&mut self) {
        self.usage_len = 0;
        self.usage_min = None;
        self.usage_max = None;
    }

    fn usage_for(&self, idx: u32) -> Option<u32> {
        if let (Some(umin), Some(umax)) = (self.usage_min, self.usage_max) {
            if umin <= umax {
                return Some(umin.saturating_add(idx).min(umax));
            }
        }
        if self.usage_len > 0 {
            let i = (idx as usize).min(self.usage_len as usize - 1);
            return Some(self.usages[i]);
        }
        None
    }
}

/// Her rapor kimliği (0..=255) için ayrı girdi/çıktı bit imleci; üretici raporları dolup
/// klavye/fare rapor kimliklerini düşüremez.
struct BitCursors {
    in_bits: [u32; 256],
    out_bits: [u32; 256],
}

impl BitCursors {
    fn new() -> Self {
        Self { in_bits: [0; 256], out_bits: [0; 256] }
    }
}

fn read_u32_le(slice: &[u8]) -> u32 {
    let mut v = 0u32;
    for (i, &b) in slice.iter().take(4).enumerate() {
        v |= u32::from(b) << (i * 8);
    }
    v
}

fn sign_extend(val: u32, size: u8) -> i32 {
    match size {
        1 => (val as i8) as i32,
        2 => (val as i16) as i32,
        4 => val as i32,
        _ => 0,
    }
}

/// HID rapor tanımlayıcı bayt dizisini çözümler. Bozuk/eksik tanımlayıcılarda paniklemez,
/// geçerli parçaları döndürür.
pub fn parse_report_descriptor(desc: &[u8]) -> ReportMap {
    let mut map = ReportMap::empty();
    let mut global = GlobalState::default();
    let mut gstack = [GlobalState::default(); MAX_GLOBAL_STACK];
    let mut gsp = 0usize;
    let mut local = LocalState::empty();
    let mut coll_stack = [(0u16, 0u16); MAX_COLL_STACK];
    let mut csp = 0usize;
    let mut cursors = BitCursors::new();

    let mut pos = 0usize;
    // Sonsuz döngüye karşı üst sınır (her öğe en az 1 bayt ilerler).
    while pos < desc.len() {
        let prefix = desc[pos];
        if prefix == 0xFE {
            // Uzun öğe: [0xFE, bDataSize, bLongItemTag, data...]
            if pos + 2 >= desc.len() {
                break;
            }
            let dsize = usize::from(desc[pos + 1]);
            let Some(next) = pos.checked_add(3).and_then(|p| p.checked_add(dsize)) else {
                break;
            };
            if next > desc.len() {
                break;
            }
            pos = next;
            continue;
        }

        let size_code = prefix & 0x03;
        let size: usize = match size_code {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        let item_type = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0F;

        let Some(end) = pos.checked_add(1).and_then(|p| p.checked_add(size)) else {
            break;
        };
        if end > desc.len() {
            break;
        }
        let data = &desc[pos + 1..end];
        let uval = read_u32_le(data);
        pos = end;

        match item_type {
            // Global öğeler
            1 => match tag {
                0x0 => global.usage_page = uval as u16,
                0x1 => global.logical_min = sign_extend(uval, size as u8),
                0x2 => {
                    global.logical_max = sign_extend(uval, size as u8);
                    global.logical_max_raw = uval;
                    global.logical_max_size = size as u8;
                }
                0x7 => global.report_size = uval,
                0x8 => {
                    if uval > 0 && uval <= 255 {
                        global.report_id = uval as u8;
                        map.has_report_id = true;
                    }
                }
                0x9 => global.report_count = uval,
                0xA => {
                    if gsp < MAX_GLOBAL_STACK {
                        gstack[gsp] = global;
                        gsp += 1;
                    }
                }
                0xB => {
                    if gsp > 0 {
                        gsp -= 1;
                        global = gstack[gsp];
                    }
                }
                _ => {}
            },

            // Yerel öğeler
            2 => {
                let full_usage = if size == 4 {
                    uval
                } else {
                    (u32::from(global.usage_page) << 16) | (uval & 0xFFFF)
                };
                match tag {
                    0x0 => {
                        if (local.usage_len as usize) < MAX_LOCAL_USAGES {
                            local.usages[local.usage_len as usize] = full_usage;
                            local.usage_len += 1;
                        }
                    }
                    0x1 => local.usage_min = Some(full_usage),
                    0x2 => local.usage_max = Some(full_usage),
                    _ => {}
                }
            }

            // Ana öğeler
            0 => {
                match tag {
                    // Collection
                    0xA => {
                        let u = local.usage_for(0).unwrap_or(0);
                        let pair = ((u >> 16) as u16, (u & 0xFFFF) as u16);
                        if csp < MAX_COLL_STACK {
                            coll_stack[csp] = pair;
                            csp += 1;
                        }
                    }
                    // End Collection
                    0xC => {
                        csp = csp.saturating_sub(1);
                    }
                    // Input
                    0x8 => {
                        handle_input(&mut map, &mut cursors, &global, &local, &coll_stack[..csp], uval);
                    }
                    // Output
                    0x9 => {
                        handle_output(&mut map, &mut cursors, &global, &local, uval);
                    }
                    // Feature (bit akışını etkilemez)
                    0xB => {}
                    _ => {}
                }
                local.clear();
            }

            _ => {}
        }
    }

    // Caps Lock LED çıkış raporunun toplam bayt uzunluğunu kesinleştir.
    if let Some(led) = &mut map.caps_led {
        let bits = cursors.out_bits[usize::from(led.report_id)];
        let bytes = bits.div_ceil(8).clamp(1, 7) as u8;
        led.byte_len = bytes;
    }

    map
}

fn effective_logical_max(g: &GlobalState) -> i32 {
    // Bozuk tanımlayıcı düzeltmesi: logical_min >= 0 iken tek baytlık 0xFF gibi
    // değerler işaretsiz amaçlanmış olabilir (Linux hid-core davranışı).
    if g.logical_min >= 0 && g.logical_max < 0 && g.logical_max_size < 4 {
        g.logical_max_raw as i32
    } else {
        g.logical_max
    }
}

fn collection_is(stack: &[(u16, u16)], targets: &[(u16, u16)]) -> bool {
    stack.iter().any(|p| targets.contains(p))
}

fn handle_input(
    map: &mut ReportMap,
    cursors: &mut BitCursors,
    g: &GlobalState,
    local: &LocalState,
    colls: &[(u16, u16)],
    flags: u32,
) {
    if g.report_size == 0 || g.report_count == 0 || g.report_size > 256 || g.report_count > 1024 {
        return;
    }
    let total_bits = match g.report_size.checked_mul(g.report_count) {
        Some(t) if t <= 16_384 => t,
        _ => return,
    };
    let ci = usize::from(g.report_id);
    let base_bit = cursors.in_bits[ci];
    cursors.in_bits[ci] = base_bit.saturating_add(total_bits);

    // Sabit (dolgu) alanlar yalnızca bit imlecini ilerletir.
    let is_const = (flags & 1) != 0;
    if is_const || base_bit > u32::from(u16::MAX) {
        return;
    }
    let is_var = (flags & 2) != 0;
    let is_rel = (flags & 4) != 0;

    let in_kbd_app =
        collection_is(colls, &[(PAGE_GENERIC_DESKTOP, USAGE_KEYBOARD), (PAGE_GENERIC_DESKTOP, USAGE_KEYPAD)]);
    let in_mouse_app =
        collection_is(colls, &[(PAGE_GENERIC_DESKTOP, USAGE_MOUSE), (PAGE_GENERIC_DESKTOP, USAGE_POINTER)]);

    // Klavye alanları (sayfa 0x07)
    if (in_kbd_app || g.usage_page == PAGE_KEYBOARD) && !in_mouse_app {
        if !is_var && (8..=16).contains(&g.report_size) {
            let u0 = local.usage_for(0).unwrap_or(u32::from(g.usage_page) << 16);
            if (u0 >> 16) as u16 == PAGE_KEYBOARD {
                if let Some(ri) = map.find_or_add_report(g.report_id) {
                    let r = &mut map.reports[ri];
                    if (r.key_array_len as usize) < MAX_KEY_ARRAYS {
                        r.key_arrays[r.key_array_len as usize] = KeyArrayField {
                            bit_offset: base_bit as u16,
                            bit_size: g.report_size as u8,
                            count: g.report_count.min(32) as u8,
                            usage_min: (u0 & 0xFFFF) as u16,
                            logical_min: g.logical_min,
                        };
                        r.key_array_len += 1;
                        r.has_kbd = true;
                    }
                }
            }
            return;
        }
        if is_var && g.report_size == 1 {
            // Bit eşlemli tuş alanları (değiştiriciler veya NKRO)
            if let (Some(umin), Some(umax)) = (local.usage_min, local.usage_max) {
                if (umin >> 16) as u16 == PAGE_KEYBOARD && umin <= umax {
                    if let Some(ri) = map.find_or_add_report(g.report_id) {
                        let r = &mut map.reports[ri];
                        let span = (umax - umin + 1).min(g.report_count).min(256) as u16;
                        if (r.key_var_len as usize) < MAX_KEY_VARS {
                            r.key_vars[r.key_var_len as usize] = KeyVarField {
                                bit_offset: base_bit as u16,
                                usage_first: (umin & 0xFFFF) as u16,
                                count: span,
                            };
                            r.key_var_len += 1;
                            r.has_kbd = true;
                        }
                    }
                }
            } else {
                for i in 0..g.report_count {
                    let Some(u) = local.usage_for(i) else { continue };
                    if (u >> 16) as u16 != PAGE_KEYBOARD {
                        continue;
                    }
                    let Some(ri) = map.find_or_add_report(g.report_id) else { break };
                    let r = &mut map.reports[ri];
                    let bit = base_bit.saturating_add(i);
                    if bit > u32::from(u16::MAX) {
                        break;
                    }
                    // Bitişik kullanım alanlarını tek kayıtta birleştir.
                    let uid = (u & 0xFFFF) as u16;
                    if r.key_var_len > 0 {
                        let last = &mut r.key_vars[r.key_var_len as usize - 1];
                        if u32::from(last.bit_offset) + u32::from(last.count) == bit
                            && last.usage_first.wrapping_add(last.count) == uid
                        {
                            last.count = last.count.saturating_add(1);
                            r.has_kbd = true;
                            continue;
                        }
                    }
                    if (r.key_var_len as usize) < MAX_KEY_VARS {
                        r.key_vars[r.key_var_len as usize] =
                            KeyVarField { bit_offset: bit as u16, usage_first: uid, count: 1 };
                        r.key_var_len += 1;
                        r.has_kbd = true;
                    }
                }
            }
            return;
        }
    }

    // Fare / işaretçi alanları
    if in_mouse_app && is_var {
        let lmax = effective_logical_max(g);
        let is_signed = g.logical_min < 0;

        // Düğmeler (sayfa 0x09, 1 bit)
        if g.report_size == 1 {
            if let (Some(umin), Some(umax)) = (local.usage_min, local.usage_max) {
                if (umin >> 16) as u16 == PAGE_BUTTON && umin <= umax {
                    let first_u = (umin & 0xFFFF) as u16;
                    if first_u >= 1 && first_u <= 8 {
                        if let Some(ri) = map.find_or_add_report(g.report_id) {
                            let r = &mut map.reports[ri];
                            let cnt = (umax - umin + 1).min(g.report_count).min(8) as u8;
                            if (r.button_len as usize) < MAX_BUTTON_FIELDS {
                                r.buttons[r.button_len as usize] = ButtonField {
                                    bit_offset: base_bit as u16,
                                    first_btn: (first_u - 1) as u8,
                                    count: cnt,
                                };
                                r.button_len += 1;
                                r.has_mouse = true;
                            }
                        }
                    }
                    return;
                }
            }
        }

        // Tek tek kullanım listesi (X, Y veya ayrı düğmeler)
        for i in 0..g.report_count {
            let Some(u) = local.usage_for(i) else { continue };
            let page = (u >> 16) as u16;
            let uid = (u & 0xFFFF) as u16;
            let bit = base_bit.saturating_add(i.saturating_mul(g.report_size));
            if bit > u32::from(u16::MAX) {
                break;
            }
            if page == PAGE_BUTTON && g.report_size == 1 && (1..=8).contains(&uid) {
                if let Some(ri) = map.find_or_add_report(g.report_id) {
                    let r = &mut map.reports[ri];
                    if (r.button_len as usize) < MAX_BUTTON_FIELDS {
                        r.buttons[r.button_len as usize] = ButtonField {
                            bit_offset: bit as u16,
                            first_btn: (uid - 1) as u8,
                            count: 1,
                        };
                        r.button_len += 1;
                        r.has_mouse = true;
                    }
                }
            } else if page == PAGE_GENERIC_DESKTOP
                && matches!(uid, USAGE_X | USAGE_Y | USAGE_WHEEL)
                && (1..=32).contains(&g.report_size)
            {
                if let Some(ri) = map.find_or_add_report(g.report_id) {
                    let r = &mut map.reports[ri];
                    let axis = AxisField {
                        bit_offset: bit as u16,
                        bit_size: g.report_size as u8,
                        is_relative: is_rel,
                        is_signed,
                        logical_min: g.logical_min,
                        logical_max: lmax,
                    };
                    if uid == USAGE_X && r.x.is_none() {
                        r.x = Some(axis);
                        r.has_mouse = true;
                    } else if uid == USAGE_Y && r.y.is_none() {
                        r.y = Some(axis);
                        r.has_mouse = true;
                    } else if uid == USAGE_WHEEL && is_rel && r.wheel.is_none() {
                        r.wheel = Some(axis);
                    }
                }
            }
        }
    }
}

fn handle_output(
    map: &mut ReportMap,
    cursors: &mut BitCursors,
    g: &GlobalState,
    local: &LocalState,
    flags: u32,
) {
    if g.report_size == 0 || g.report_count == 0 || g.report_size > 256 || g.report_count > 1024 {
        return;
    }
    let Some(total_bits) = g.report_size.checked_mul(g.report_count) else {
        return;
    };
    let ci = usize::from(g.report_id);
    let base_bit = cursors.out_bits[ci];
    cursors.out_bits[ci] = base_bit.saturating_add(total_bits);

    let is_const = (flags & 1) != 0;
    let is_var = (flags & 2) != 0;
    if is_const || !is_var || g.report_size != 1 || map.caps_led.is_some() {
        return;
    }

    for i in 0..g.report_count {
        let Some(u) = local.usage_for(i) else { continue };
        let page = (u >> 16) as u16;
        let uid = (u & 0xFFFF) as u16;
        if page == PAGE_LEDS && uid == USAGE_CAPS_LOCK_LED {
            let bit = base_bit.saturating_add(i);
            if bit < 56 {
                map.caps_led = Some(CapsLedSpec {
                    report_id: g.report_id,
                    has_report_id: g.report_id != 0,
                    bit_offset: bit as u16,
                    byte_len: 1,
                });
            }
            return;
        }
    }
}
