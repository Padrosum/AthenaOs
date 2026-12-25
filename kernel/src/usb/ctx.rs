//! xHCI aygıt ve girdi bağlamları (CSZ: 32/64 bayt bağlam boyutu, TT alanları, aralık hesabı).

use super::regs::*;
use crate::dma::DmaBuf;

/// Uç nokta adresinden (bEndpointAddress) xHCI DCI (1..=31) hesaplar.
#[inline]
pub fn ep_dci(ep_addr: u8) -> u8 {
    let num = ep_addr & 0x0F;
    if num == 0 {
        1
    } else {
        num * 2 + u8::from((ep_addr & 0x80) != 0)
    }
}

/// Hıza göre başlangıç EP0 en büyük paket boyutu.
#[inline]
pub fn initial_ep0_mps(speed: u8) -> u16 {
    match speed {
        SPEED_LOW | SPEED_FULL => 8,
        SPEED_HIGH => 64,
        SPEED_SUPER | SPEED_SUPER_PLUS => 512,
        _ => 8,
    }
}

/// USB uç nokta tanımlayıcısındaki `bInterval` değerini xHCI Endpoint Context `Interval`
/// alanına çevirir (xHCI 1.2 Tablo 6-12).
pub fn xhci_interrupt_interval(speed: u8, b_interval: u8) -> u8 {
    match speed {
        SPEED_HIGH | SPEED_SUPER | SPEED_SUPER_PLUS => b_interval.clamp(1, 16) - 1,
        _ => {
            // LS/FS: bInterval ms cinsinden (1..=255); 2^n * 125 us <= bInterval * 1000 us.
            let val = u32::from(b_interval.max(1)) * 8;
            (31 - val.leading_zeros()).clamp(3, 10) as u8
        }
    }
}

/// Aygıtın USB ağacındaki konumu ve hub TT bilgileri.
#[derive(Debug, Clone, Copy, Default)]
pub struct SlotRoute {
    pub root_port: u8,
    pub route_string: u32,
    pub speed: u8,
    pub tt_hub_slot: u8,
    pub tt_port: u8,
    pub depth: u8,
}

impl SlotRoute {
    pub fn root(root_port: u8, speed: u8) -> Self {
        Self { root_port, route_string: 0, speed, tt_hub_slot: 0, tt_port: 0, depth: 0 }
    }

    /// Bu hub'ın `port` (1-tabanlı) çıkışına bağlı alt aygıt için rota hesaplar.
    pub fn child(self, hub_slot: u8, port: u8, child_speed: u8) -> Self {
        let p = u32::from(port.clamp(1, 15));
        let route_string = self.route_string | (p << (4 * u32::from(self.depth)));
        let (tt_hub_slot, tt_port) = if self.speed == SPEED_HIGH
            && (child_speed == SPEED_LOW || child_speed == SPEED_FULL)
        {
            (hub_slot, port)
        } else if self.tt_hub_slot != 0 {
            (self.tt_hub_slot, self.tt_port)
        } else {
            (0, 0)
        };
        Self {
            root_port: self.root_port,
            route_string,
            speed: child_speed,
            tt_hub_slot,
            tt_port,
            depth: self.depth + 1,
        }
    }
}

/// 32 veya 64 baytlık bağlam boyutu düzeni.
#[derive(Debug, Clone, Copy)]
pub struct CtxLayout {
    pub csz: bool,
}

impl CtxLayout {
    #[inline]
    pub fn entry_size(self) -> usize {
        if self.csz { 64 } else { 32 }
    }

    /// DCBAA'nın gösterdiği 32 girdilik Aygıt Bağlamını ayırır.
    pub fn alloc_device_ctx(self, ac64: bool) -> Option<DmaBuf> {
        let buf = DmaBuf::new_zeroed(32 * self.entry_size(), 4096)?;
        if !ac64 && buf.phys() >= (1u64 << 32) {
            return None;
        }
        Some(buf)
    }

    /// Komutlarda kullanılan 33 girdilik Girdi Bağlamını ayırır.
    pub fn alloc_input_ctx(self, ac64: bool) -> Option<DmaBuf> {
        let buf = DmaBuf::new_zeroed(33 * self.entry_size(), 4096)?;
        if !ac64 && buf.phys() >= (1u64 << 32) {
            return None;
        }
        Some(buf)
    }

    #[inline]
    fn entry_ptr(self, buf: &DmaBuf, idx: usize) -> *mut u32 {
        unsafe { buf.ptr.add(idx * self.entry_size()) as *mut u32 }
    }

    pub fn clear_input(self, input: &DmaBuf) {
        unsafe {
            core::ptr::write_bytes(input.ptr, 0, 33 * self.entry_size());
        }
    }

    pub fn set_input_ctrl(self, input: &DmaBuf, drop_flags: u32, add_flags: u32) {
        let p = self.entry_ptr(input, 0);
        unsafe {
            p.add(0).write_volatile(drop_flags);
            p.add(1).write_volatile(add_flags);
        }
    }

    /// Aygıt bağlamındaki Slot Context'i girdi bağlamına kopyalar (`Context Entries` güncellenebilir).
    pub fn copy_slot_to_input(self, dev_ctx: &DmaBuf, input: &DmaBuf, max_dci: u8) {
        let src = self.entry_ptr(dev_ctx, 0);
        let dst = self.entry_ptr(input, 1);
        unsafe {
            let mut dw0 = src.add(0).read_volatile();
            let old_entries = ((dw0 >> 27) & 0x1F) as u8;
            let entries = old_entries.max(max_dci).max(1);
            dw0 = (dw0 & !(0x1F << 27)) | (u32::from(entries) << 27);
            dst.add(0).write_volatile(dw0);
            dst.add(1).write_volatile(src.add(1).read_volatile());
            dst.add(2).write_volatile(src.add(2).read_volatile());
            dst.add(3).write_volatile(0);
        }
    }

    /// Yeni aygıt (Address Device) için Slot Context alanlarını doldurur.
    pub fn write_slot_ctx(self, input: &DmaBuf, route: SlotRoute, context_entries: u8) {
        let p = self.entry_ptr(input, 1);
        let dw0 = (route.route_string & 0x000F_FFFF)
            | (u32::from(route.speed & 0xF) << 20)
            | (u32::from(context_entries & 0x1F) << 27);
        let dw1 = u32::from(route.root_port) << 16;
        let dw2 = u32::from(route.tt_hub_slot) | (u32::from(route.tt_port) << 8);
        unsafe {
            p.add(0).write_volatile(dw0);
            p.add(1).write_volatile(dw1);
            p.add(2).write_volatile(dw2);
            p.add(3).write_volatile(0);
        }
    }

    /// Girdi bağlamındaki Slot Context'i hub olarak işaretler.
    pub fn mark_slot_hub(self, input: &DmaBuf, num_ports: u8, mtt: bool, ttt: u8) {
        let p = self.entry_ptr(input, 1);
        unsafe {
            let mut dw0 = p.add(0).read_volatile();
            dw0 |= 1 << 26; // Hub = 1
            if mtt {
                dw0 |= 1 << 25;
            }
            p.add(0).write_volatile(dw0);

            let mut dw1 = p.add(1).read_volatile();
            dw1 = (dw1 & 0x00FF_FFFF) | (u32::from(num_ports) << 24);
            p.add(1).write_volatile(dw1);

            let mut dw2 = p.add(2).read_volatile();
            dw2 = (dw2 & !(3 << 16)) | (u32::from(ttt & 3) << 16);
            p.add(2).write_volatile(dw2);
        }
    }

    /// Girdi bağlamına uç nokta bağlamı yazar (`dci`: 1..=31).
    #[allow(clippy::too_many_arguments)]
    pub fn write_ep_ctx(
        self,
        input: &DmaBuf,
        dci: u8,
        ep_type: u8,
        max_packet: u16,
        max_burst: u8,
        interval: u8,
        tr_deq_phys: u64,
        avg_trb_len: u16,
        max_esit: u16,
    ) {
        if dci == 0 || dci > 31 {
            return;
        }
        let p = self.entry_ptr(input, 1 + usize::from(dci));
        let dw0 = u32::from(interval) << 16;
        let dw1 = (3u32 << 1) // CErr = 3
            | (u32::from(ep_type & 7) << 3)
            | (u32::from(max_burst) << 8)
            | (u32::from(max_packet) << 16);
        let deq = (tr_deq_phys & !0xF) | 1; // DCS = 1
        let dw4 = u32::from(avg_trb_len) | (u32::from(max_esit) << 16);
        unsafe {
            p.add(0).write_volatile(dw0);
            p.add(1).write_volatile(dw1);
            p.add(2).write_volatile(deq as u32);
            p.add(3).write_volatile((deq >> 32) as u32);
            p.add(4).write_volatile(dw4);
        }
    }

    /// Evaluate Context için EP0 bağlamını aygıt bağlamından kopyalayıp yalnız `max_packet`'i günceller.
    pub fn copy_ep0_for_eval(self, dev_ctx: &DmaBuf, input: &DmaBuf, max_packet: u16) {
        let src = self.entry_ptr(dev_ctx, 1);
        let dst = self.entry_ptr(input, 2);
        unsafe {
            let dw0 = src.add(0).read_volatile() & !7; // EP State = 0
            let mut dw1 = src.add(1).read_volatile();
            dw1 = (dw1 & 0x0000_FFFF) | (u32::from(max_packet) << 16);
            dst.add(0).write_volatile(dw0);
            dst.add(1).write_volatile(dw1);
            dst.add(2).write_volatile(src.add(2).read_volatile());
            dst.add(3).write_volatile(src.add(3).read_volatile());
            dst.add(4).write_volatile(src.add(4).read_volatile());
        }
    }

    /// Aygıt bağlamındaki bir uç noktanın güncel durumunu okur (0=Disabled, 1=Running, 2=Halted, 3=Stopped).
    pub fn read_ep_state(self, dev_ctx: &DmaBuf, dci: u8) -> u8 {
        if dci == 0 || dci > 31 {
            return 0;
        }
        let p = self.entry_ptr(dev_ctx, usize::from(dci));
        unsafe { (p.add(0).read_volatile() & 7) as u8 }
    }
}
