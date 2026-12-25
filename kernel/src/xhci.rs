//! USB: xHCI denetleyicisi, hub, klavye ve fare.

/// Denetleyicileri açar ve takılı aygıtları tanır; kabuktan önce, kesmeler açıkken çağrılır.
pub fn init() {}

/// Saat kesmesinden saniyede 1000 kez çağrılır: gelen girdi raporlarını işler. Kısa sürmeli,
/// bellek ayırmamalı. Girdi `kbd::usb_key` ve `kbd::usb_mouse` ile iletilir.
pub fn on_tick() {}

/// Ana görevden sık çağrılır: takılan ve çıkarılan aygıtlar burada ele alınır.
pub fn tick() {}
