//! USB: xHCI denetleyicisi, hub, klavye ve fare.
//!
//! Paylaşım kuralı: `STATE` (denetleyiciler, halkalar ve HID durumları) tek çekirdekli sistemde
//! `IN_MAIN` atomiği ile korunur; ana görev her kısa kritik bölgede `IN_MAIN`'i `SeqCst` derleyici
//! çitiyle açıp kapatır (beklemelerde bırakır), `on_tick()` kesmesi ise `READY` açık ve `IN_MAIN`
//! kapalıyken `STATE`'e erişir, `IN_MAIN` açıksa o milisaniyeyi atlar. `kbd::usb_key` ve
//! `kbd::usb_mouse` yalnız `on_tick()` kesmesinden çağrılır.

#[path = "usb/ctrl.rs"]
mod ctrl;
#[path = "usb/ctx.rs"]
mod ctx;
#[path = "usb/enum_dev.rs"]
mod enum_dev;
#[path = "usb/proto.rs"]
mod proto;
#[path = "usb/regs.rs"]
mod regs;
#[path = "usb/ring.rs"]
mod ring;

use crate::global::Global;
use crate::{arch, pci};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering, compiler_fence};
use ctrl::{CAPS_LED_DIRTY, CAPS_LED_ON, Controller};

pub const CLASS_XHCI: u32 = 0x0C0330;
const MAX_CONTROLLERS: usize = 8;
/// `init()` için toplam en kötü durum zaman bütçesi (ms; ~3 sn sınırı altında).
const INIT_BUDGET_MS: u64 = 2800;

/// Uç nokta yönü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpDir {
    In,
    Out,
}

/// Uç nokta aktarım türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpType {
    Control,
    Isoch,
    Bulk,
    Interrupt,
}

/// Bir USB uç noktasının özeti (gelecekteki toplu aktarım sürücüleri için).
#[derive(Debug, Clone, Copy)]
pub struct EpInfo {
    pub addr: u8,
    pub dci: u8,
    pub dir: EpDir,
    pub ty: EpType,
    pub max_packet: u16,
    pub interval: u8,
    pub max_burst: u8,
}

/// Bir USB arayüzünün özeti.
#[derive(Debug, Clone)]
pub struct IfaceInfo {
    pub number: u8,
    pub alt: u8,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    pub endpoints: Vec<EpInfo>,
}

/// Bağlı bir USB aygıtının özeti.
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    /// Her takılışta yeni numara; yuva numarası başka aygıta geçebilir.
    pub serial: u32,
    pub ctrl_id: usize,
    pub slot_id: u8,
    pub vendor: u16,
    pub product: u16,
    pub interfaces: Vec<IfaceInfo>,
}

/// Senkron USB aktarım hataları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbError {
    NoDevice,
    BadArg,
    Timeout,
    Stall,
    Transfer(u8),
    NoMem,
    Halted,
}

struct State {
    ctrls: Vec<Controller>,
}

static STATE: Global<State> = Global::new(State { ctrls: Vec::new() });
static READY: AtomicBool = AtomicBool::new(false);
static IN_MAIN: AtomicBool = AtomicBool::new(false);

struct MainGuard;

impl MainGuard {
    #[inline]
    fn acquire() -> Self {
        IN_MAIN.store(true, Ordering::Release);
        compiler_fence(Ordering::SeqCst);
        Self
    }
}

impl Drop for MainGuard {
    #[inline]
    fn drop(&mut self) {
        compiler_fence(Ordering::SeqCst);
        IN_MAIN.store(false, Ordering::Release);
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let _g = MainGuard::acquire();
    f(STATE.get())
}

pub(crate) fn with_ctrl<R>(ctrl_id: usize, f: impl FnOnce(&mut Controller) -> R) -> Option<R> {
    with_state(|st| st.ctrls.get_mut(ctrl_id).map(f))
}

/// Denetleyicileri açar ve takılı aygıtları tanır; kabuktan önce, kesmeler açıkken çağrılır.
pub fn init() {
    let devs = pci::scan();
    let xhci_devs: Vec<pci::Device> = devs
        .iter()
        .copied()
        .filter(|d| d.header_type == 0 && d.addr.class() == CLASS_XHCI)
        .take(MAX_CONTROLLERS)
        .collect();

    if xhci_devs.is_empty() {
        return;
    }

    let deadline = arch::ticks().saturating_add(INIT_BUDGET_MS);

    for d in xhci_devs {
        if arch::ticks() >= deadline {
            break;
        }
        let id = with_state(|st| st.ctrls.len());
        let ctrl = Controller::probe(id, &devs, d, deadline);
        pci::bildir(d.addr, ctrl.is_some());
        if let Some(ctrl) = ctrl {
            with_state(|st| st.ctrls.push(ctrl));
            enum_dev::init_root_ports(id, deadline);
        }
    }

    let count = with_state(|st| st.ctrls.len());
    if count > 0 {
        READY.store(true, Ordering::Release);
    }
}

/// Saat kesmesinden saniyede 1000 kez çağrılır: olay halkasını okur, HID raporlarını `kbd`'ye
/// iletir ve kesme aktarımını yeniden sıraya koyar. Bellek ayırmaz, beklemez.
pub fn on_tick() {
    if !READY.load(Ordering::Acquire) || IN_MAIN.load(Ordering::Acquire) {
        return;
    }
    compiler_fence(Ordering::SeqCst);
    let st = STATE.get();
    for c in &mut st.ctrls {
        c.poll_events(true);
    }
    compiler_fence(Ordering::SeqCst);
}

/// Ana görevden sık çağrılır: sıcak takma/çıkarma, STALL kurtarma ve Caps Lock LED güncellemesi.
pub fn tick() {
    if !READY.load(Ordering::Acquire) {
        return;
    }
    let n = with_state(|st| st.ctrls.len());
    for id in 0..n {
        enum_dev::service_controller(id);
    }
    if CAPS_LED_DIRTY.swap(false, Ordering::AcqRel) {
        let on = CAPS_LED_ON.load(Ordering::Relaxed);
        for id in 0..n {
            enum_dev::sync_caps_leds(id, on);
        }
    }
}

/// Bağlı tüm USB aygıtlarını arayüzleri ve uç noktalarıyla birlikte listeler (ana görevden).
pub fn devices() -> Vec<DeviceInfo> {
    if !READY.load(Ordering::Acquire) {
        return Vec::new();
    }
    with_state(|st| {
        let mut out = Vec::new();
        for c in &st.ctrls {
            c.collect_devices(&mut out);
        }
        out
    })
}

/// Ana görevden zaman aşımlı senkron kontrol aktarımı (EP0).
pub fn control_transfer(
    ctrl_id: usize,
    slot_id: u8,
    setup: [u8; 8],
    data: Option<&mut [u8]>,
    timeout_ms: u64,
) -> Result<usize, UsbError> {
    if !READY.load(Ordering::Acquire) {
        return Err(UsbError::NoDevice);
    }
    enum_dev::ctrl_xfer(ctrl_id, slot_id, setup, data, timeout_ms)
}

/// Yuvada hâlâ o aygıt mı var; aktarımdan önce sorulur.
pub fn is_same(ctrl_id: usize, slot_id: u8, serial: u32) -> bool {
    with_ctrl(ctrl_id, |c| !c.dead && c.slot(slot_id).is_some_and(|s| s.serial == serial)) == Some(true)
}

/// Toplu aktarımın verisi; yönü uç noktayla aynı olmalı.
pub enum Buf<'a> {
    In(&'a mut [u8]),
    Out(&'a [u8]),
}

/// Ana görevden zaman aşımlı senkron toplu (Bulk) aktarım (USB bellekler için).
pub fn bulk_transfer(
    ctrl_id: usize,
    slot_id: u8,
    ep_addr: u8,
    data: Buf,
    timeout_ms: u64,
) -> Result<usize, UsbError> {
    if !READY.load(Ordering::Acquire) {
        return Err(UsbError::NoDevice);
    }
    enum_dev::bulk_xfer(ctrl_id, slot_id, ep_addr, data, timeout_ms)
}

/// Ana görevden toplu (Bulk) uç noktadaki STALL durumunu temizler.
pub fn clear_halt(
    ctrl_id: usize,
    slot_id: u8,
    ep_addr: u8,
    timeout_ms: u64,
) -> Result<(), UsbError> {
    if !READY.load(Ordering::Acquire) {
        return Err(UsbError::NoDevice);
    }
    enum_dev::clear_bulk_halt(ctrl_id, slot_id, ep_addr, timeout_ms)
}
