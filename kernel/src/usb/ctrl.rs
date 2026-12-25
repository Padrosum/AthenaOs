//! xHCI denetleyici yaşam döngüsü, komut/aktarım motoru ve olay halkası dağıtıcısı.

use super::ctx::*;
use super::regs::*;
use super::ring::*;
use crate::dma::{self, DmaBuf};
use crate::xhci::{DeviceInfo, EpDir, EpInfo, EpType, IfaceInfo, UsbError};
use crate::{arch, kbd, pci};
use alloc::format;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering, fence};
use hid::{KbdState, MouseReport, ReportMap};

pub const MAX_SLOTS: usize = 64;
pub const MAX_ROOT_PORTS: usize = 64;
pub const MAX_HUB_PORTS: usize = 15;
pub const MAX_PENDING_HID: usize = 16;
/// Tanınamayan aygıt, çıkarılana dek bu kadar denenir; her deneme ekranı kısa süre bekletir.
pub const MAX_PORT_FAILS: u8 = 3;

/// Caps Lock LED durumu: `on_tick()` değiştirir, `tick()` tüm USB klavyelere yazar.
pub static CAPS_LED_ON: AtomicBool = AtomicBool::new(false);
pub static CAPS_LED_DIRTY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub struct CmdResult {
    pub cc: u8,
    pub slot_id: u8,
}

#[derive(Clone, Copy)]
pub struct XferResult {
    pub cc: u8,
    pub residual: usize,
}

/// Ana görev yoklama sırasında gelen ve `on_tick()` kesmesine devredilecek ham HID raporu.
#[derive(Clone, Copy)]
pub struct PendingHid {
    pub slot_id: u8,
    pub dci: u8,
    pub len: u8,
    pub data: [u8; 64],
}

impl PendingHid {
    const fn empty() -> Self {
        Self { slot_id: 0, dci: 0, len: 0, data: [0; 64] }
    }
}

/// Tek bir HID kesme (Interrupt IN) uç noktasının durumu.
pub struct HidEp {
    pub slot_id: u8,
    pub iface: u8,
    pub ep_addr: u8,
    pub dci: u8,
    pub ring: TxRing,
    pub buf: DmaBuf,
    pub buf_len: usize,
    pub map: ReportMap,
    pub kbd_state: KbdState,
    pub in_flight: bool,
    pub needs_recovery: bool,
    pub recovery_after: u64,
    pub err_count: u8,
}

/// Yapılandırılmış toplu (Bulk) uç nokta halkası (USB bellekler için).
pub struct BulkEp {
    pub dci: u8,
    pub dir: EpDir,
    pub max_packet: u16,
    pub ring: TxRing,
}

/// Port sıcak takma/çıkarma durum makinesi (kök ve hub portları için ortak).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortPhase {
    Idle,
    PowerWait { until: u64 },
    Debounce { until: u64 },
    Resetting { until: u64, is_usb3: bool, retries: u8 },
    Recovery { until: u64 },
}

/// Bağlı bir USB 2/3 hub'ının durumu.
pub struct HubState {
    pub slot_id: u8,
    pub route: SlotRoute,
    pub is_usb3: bool,
    pub num_ports: u8,
    pub ep_addr: u8,
    pub dci: u8,
    pub intr_ring: Option<TxRing>,
    pub intr_buf: Option<DmaBuf>,
    pub intr_len: usize,
    pub in_flight: bool,
    pub status_changed: bool,
    pub needs_recovery: bool,
    pub recovery_after: u64,
    pub err_count: u8,
    pub next_poll_at: u64,
    pub port_slots: [u8; MAX_HUB_PORTS],
    pub port_phase: [PortPhase; MAX_HUB_PORTS],
    pub port_fails: [u8; MAX_HUB_PORTS],
}

/// Tek bir xHCI aygıt yuvasının (Slot) kaynakları.
pub struct SlotEntry {
    pub slot_id: u8,
    pub route: SlotRoute,
    pub dev_ctx: DmaBuf,
    pub ep0_ring: TxRing,
    pub vendor: u16,
    pub product: u16,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    pub interfaces: Vec<IfaceInfo>,
    pub bulk_eps: Vec<BulkEp>,
}

/// Tek bir xHCI denetleyicisi.
pub struct Controller {
    pub id: usize,
    pub pci: pci::Addr,
    pub op_base: u64,
    pub db_base: u64,
    pub ac64: bool,
    pub ctx: CtxLayout,
    pub max_ports: u8,
    pub ppc: bool,
    pub dead: bool,

    pub dcbaa: DmaBuf,
    pub _sp_array: Option<DmaBuf>,
    pub _sp_bufs: Vec<DmaBuf>,
    pub input_ctx: DmaBuf,
    pub ctrl_buf: DmaBuf,
    pub bulk_buf: Option<DmaBuf>,

    pub cmd_ring: TxRing,
    pub evt_ring: EvtRing,

    pub is_usb3_port: [bool; MAX_ROOT_PORTS],
    pub root_slots: [u8; MAX_ROOT_PORTS],
    pub root_phase: [PortPhase; MAX_ROOT_PORTS],
    pub root_fails: [u8; MAX_ROOT_PORTS],
    pub port_change_pending: bool,
    pub next_root_scan: u64,

    pub slots: Vec<Option<SlotEntry>>,
    pub hid_eps: Vec<HidEp>,
    pub hubs: Vec<HubState>,

    // Senkron komut / aktarım bekleme alanları (yalnız tek işlem bekler)
    pub cmd_wait_trb: u64,
    pub cmd_result: Option<CmdResult>,
    pub xfer_wait: Option<(u8, u8)>,
    pub xfer_status_trb: u64,
    pub xfer_result: Option<XferResult>,
    pub xfer_short_residual: Option<usize>,

    // Ana görev -> on_tick() devir kuyrukları (ayırmasız)
    pub pending_hid: [PendingHid; MAX_PENDING_HID],
    pub pending_hid_head: u8,
    pub pending_hid_tail: u8,
    pub pending_key_releases: [u64; 4],
}

impl Controller {
    /// PCI aygıtını denetleyip xHCI denetleyicisini başlatır (başarısızsa atlanır).
    pub fn probe(
        id: usize,
        all_pci: &[pci::Device],
        dev: pci::Device,
        deadline: u64,
    ) -> Option<Self> {
        if arch::ticks() >= deadline {
            return None;
        }
        pci::enable_bridges_for(all_pci, dev.addr.bus);
        if dev.addr.ensure_d0() {
            wait_ms(10);
        }
        dev.addr.disable_msi();

        let bars = dev.addr.mem_bars();
        let bar0 = bars[0]?;
        if bar0.size < 0x1000 {
            return None;
        }
        dev.addr.enable_mmio_dma();

        let Some(mmio_ptr) = dma::mmio(bar0.base, bar0.size) else {
            arch::serial(&format!(
                "xhci: {:02x}:{:02x}.{} BAR0 eslenmemis, atlandi\n",
                dev.addr.bus, dev.addr.dev, dev.addr.func
            ));
            dev.addr.disable_bus_master();
            return None;
        };
        let base = mmio_ptr as u64;

        let caplength = u64::from(mmio_r8(base + CAP_CAPLENGTH));
        let hcsparams1 = mmio_r32(base + CAP_HCSPARAMS1);
        let hcsparams2 = mmio_r32(base + CAP_HCSPARAMS2);
        let hccparams1 = mmio_r32(base + CAP_HCCPARAMS1);
        let dboff = u64::from(mmio_r32(base + CAP_DBOFF) & !0x3);
        let rtsoff = u64::from(mmio_r32(base + CAP_RTSOFF) & !0x1F);

        if hcsparams1 == u32::MAX || caplength < 0x20 || caplength + OP_PORTSC_BASE > bar0.size {
            dev.addr.disable_bus_master();
            return None;
        }

        let hw_slots = (hcsparams1 & 0xFF) as usize;
        let hw_ports = ((hcsparams1 >> 24) & 0xFF) as usize;
        if hw_slots == 0 || hw_ports == 0 {
            dev.addr.disable_bus_master();
            return None;
        }
        let max_slots = hw_slots.min(MAX_SLOTS) as u8;
        let max_ports = hw_ports.min(MAX_ROOT_PORTS) as u8;

        let op_end = caplength.checked_add(OP_PORTSC_BASE)?.checked_add(u64::from(max_ports) * OP_PORT_STRIDE)?;
        let db_end = dboff.checked_add((u64::from(max_slots) + 1) * 4)?;
        let rts_end = rtsoff.checked_add(IR0_OFFSET + 0x20)?;
        if op_end > bar0.size || db_end > bar0.size || rts_end > bar0.size {
            dev.addr.disable_bus_master();
            return None;
        }

        let op_base = base + caplength;
        let db_base = base + dboff;
        let ir0 = base + rtsoff + IR0_OFFSET;
        let ac64 = (hccparams1 & 1) != 0;
        let csz = (hccparams1 & (1 << 2)) != 0;
        let ppc = (hccparams1 & (1 << 3)) != 0;
        let xecp = u64::from((hccparams1 >> 16) & 0xFFFF) * 4;
        let max_scratchpads =
            ((((hcsparams2 >> 21) & 0x1F) << 5) | ((hcsparams2 >> 27) & 0x1F)) as usize;

        // 1. Genişletilmiş yetenekler: BIOS/OS devri + USB2/USB3 port eşlemesi.
        let mut is_usb3_port = [false; MAX_ROOT_PORTS];
        if xecp != 0 {
            let mut off = xecp;
            for _ in 0..64 {
                if off + 8 > bar0.size || !off.is_multiple_of(4) {
                    break;
                }
                let hdr = mmio_r32(base + off);
                if hdr == u32::MAX {
                    break;
                }
                let cap_id = (hdr & 0xFF) as u8;
                let next_dw = u64::from((hdr >> 8) & 0xFF);
                match cap_id {
                    XECP_ID_LEGACY => {
                        if hdr & LEG_BIOS_OWNED != 0 {
                            mmio_w32(base + off, hdr | LEG_OS_OWNED);
                            let budget = deadline.saturating_sub(arch::ticks()).min(500);
                            let mut to = Timeout::new(budget);
                            while (mmio_r32(base + off) & LEG_BIOS_OWNED) != 0 && !to.expired() {
                                core::hint::spin_loop();
                            }
                            if (mmio_r32(base + off) & LEG_BIOS_OWNED) != 0 {
                                arch::serial("xhci: BIOS devir zaman asimi, zorla alindi\n");
                                let cur = mmio_r32(base + off);
                                mmio_w32(base + off, (cur & !LEG_BIOS_OWNED) | LEG_OS_OWNED);
                            }
                        }
                        // Tüm SMI üretimini kapat ve bekleyen durum bitlerini temizle.
                        let ctl = mmio_r32(base + off + 4);
                        mmio_w32(base + off + 4, (ctl & LEG_CTLSTS_PRESERVE) | LEG_CTLSTS_RW1C);
                    }
                    XECP_ID_PROTOCOL if off + 12 <= bar0.size => {
                        let rev_major = ((hdr >> 24) & 0xFF) as u8;
                        let dw2 = mmio_r32(base + off + 8);
                        let p_off = (dw2 & 0xFF) as usize;
                        let p_cnt = ((dw2 >> 8) & 0xFF) as usize;
                        if rev_major >= 3 && p_off >= 1 {
                            for p in p_off..p_off.saturating_add(p_cnt) {
                                if p <= MAX_ROOT_PORTS {
                                    is_usb3_port[p - 1] = true;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if next_dw == 0 {
                    break;
                }
                let Some(next_off) = off.checked_add(next_dw * 4) else {
                    break;
                };
                off = next_off;
            }
        }

        // 2. Eski Intel yonga setlerinde (7/8/9 serisi vb.) portları EHCI'den xHCI'ye yönlendir.
        intel_route_ports(dev);

        // 3. Denetleyiciyi durdur ve sıfırla, CNR bitinin inmesini bekle.
        let cmd = mmio_r32(op_base + OP_USBCMD);
        mmio_w32(op_base + OP_USBCMD, cmd & !(CMD_RS | CMD_INTE | CMD_HSEE));
        let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(50));
        while (mmio_r32(op_base + OP_USBSTS) & STS_HCH) == 0 {
            if to.expired() {
                arch::serial("xhci: durdurma zaman asimi\n");
                dev.addr.disable_bus_master();
                return None;
            }
            core::hint::spin_loop();
        }

        mmio_w32(op_base + OP_USBCMD, CMD_HCRST);
        wait_ms(1);
        let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(250));
        while (mmio_r32(op_base + OP_USBCMD) & CMD_HCRST) != 0 {
            if to.expired() {
                arch::serial("xhci: HCRST zaman asimi\n");
                dev.addr.disable_bus_master();
                return None;
            }
            core::hint::spin_loop();
        }

        let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(250));
        while (mmio_r32(op_base + OP_USBSTS) & STS_CNR) != 0 {
            if to.expired() {
                arch::serial("xhci: CNR zaman asimi\n");
                dev.addr.disable_bus_master();
                return None;
            }
            core::hint::spin_loop();
        }

        // 4. Sayfa boyutu, DCBAA, scratchpad arabellekleri, komut ve olay halkaları.
        let pg_bits = mmio_r32(op_base + OP_PAGESIZE) & 0xFFFF;
        if pg_bits == 0 {
            dev.addr.disable_bus_master();
            return None;
        }
        let page_size = 1usize << (12 + pg_bits.trailing_zeros());
        if page_size > 1024 * 1024 {
            dev.addr.disable_bus_master();
            return None;
        }

        mmio_w32(op_base + OP_CONFIG, u32::from(max_slots));
        mmio_w32(op_base + OP_DNCTRL, 0);

        let dcbaa = alloc_dma(((usize::from(max_slots) + 1) * 8).max(64), 4096, ac64)?;
        let mut sp_array = None;
        let mut sp_bufs = Vec::new();
        if max_scratchpads > 0 {
            let arr = alloc_dma((max_scratchpads * 8).max(64), 4096, ac64)?;
            let arr_ptr = arr.ptr as *mut u64;
            for i in 0..max_scratchpads {
                let Some(sb) = alloc_dma(page_size, page_size, ac64) else {
                    dev.addr.disable_bus_master();
                    return None;
                };
                unsafe { arr_ptr.add(i).write_volatile(sb.phys()) };
                sp_bufs.push(sb);
            }
            unsafe { (dcbaa.ptr as *mut u64).write_volatile(arr.phys()) };
            sp_array = Some(arr);
        }

        let ctx = CtxLayout { csz };
        let input_ctx = ctx.alloc_input_ctx(ac64)?;
        let ctrl_buf = alloc_dma(4096, 4096, ac64)?;
        let cmd_ring = TxRing::new(ac64)?;
        let evt_ring = EvtRing::new(ir0, ac64)?;

        fence(Ordering::Release);
        mmio_w64(op_base + OP_DCBAAP, dcbaa.phys());
        mmio_w64(op_base + OP_CRCR, cmd_ring.phys() | 1); // RCS = 1
        mmio_w32(op_base + OP_USBSTS, STS_HSE | STS_EINT | STS_PCD);

        // Denetleyiciyi başlat (kesme sinyali kapalı, olay halkasını yokluyoruz).
        fence(Ordering::SeqCst);
        mmio_w32(op_base + OP_USBCMD, CMD_RS);
        let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(50));
        while (mmio_r32(op_base + OP_USBSTS) & STS_HCH) != 0 {
            if to.expired() {
                arch::serial("xhci: baslatma zaman asimi\n");
                mmio_w32(op_base + OP_USBCMD, 0);
                dev.addr.disable_bus_master();
                return None;
            }
            core::hint::spin_loop();
        }

        let mut slots = Vec::with_capacity(usize::from(max_slots) + 1);
        for _ in 0..=usize::from(max_slots) {
            slots.push(None);
        }

        let mut c = Self {
            id,
            pci: dev.addr,
            op_base,
            db_base,
            ac64,
            ctx,
            max_ports,
            ppc,
            dead: false,
            dcbaa,
            _sp_array: sp_array,
            _sp_bufs: sp_bufs,
            input_ctx,
            ctrl_buf,
            bulk_buf: None,
            cmd_ring,
            evt_ring,
            is_usb3_port,
            root_slots: [0; MAX_ROOT_PORTS],
            root_phase: [PortPhase::Idle; MAX_ROOT_PORTS],
            root_fails: [0; MAX_ROOT_PORTS],
            port_change_pending: false,
            next_root_scan: 0,
            slots,
            hid_eps: Vec::new(),
            hubs: Vec::new(),
            cmd_wait_trb: 0,
            cmd_result: None,
            xfer_wait: None,
            xfer_status_trb: 0,
            xfer_result: None,
            xfer_short_residual: None,
            pending_hid: [PendingHid::empty(); MAX_PENDING_HID],
            pending_hid_head: 0,
            pending_hid_tail: 0,
            pending_key_releases: [0; 4],
        };

        // Komut ve olay halkası canlı mı diye hızlı NOOP denemesi.
        let noop_trb = c.push_cmd(0, 0, TRB_CMD_NOOP << 10);
        let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(100));
        let mut ok = false;
        while !to.expired() {
            c.poll_events(false);
            if let Some(res) = c.cmd_result.take() {
                ok = res.cc == CC_SUCCESS;
                break;
            }
            core::hint::spin_loop();
        }
        if !ok {
            let _ = noop_trb;
            arch::serial("xhci: NOOP yanitsiz, denetleyici atlandi\n");
            c.stop_and_leak();
            return None;
        }

        arch::serial(&format!(
            "xhci: #{id} {:02x}:{:02x}.{} v{:x} port={} yuva={} csz={}\n",
            dev.addr.bus,
            dev.addr.dev,
            dev.addr.func,
            mmio_r16(base + CAP_HCIVERSION),
            max_ports,
            max_slots,
            if csz { 64 } else { 32 },
        ));
        Some(c)
    }

    fn stop_and_leak(mut self) {
        self.pci.disable_bus_master();
        mmio_w32(self.op_base + OP_USBCMD, 0);
        let mut to = Timeout::new(20);
        while (mmio_r32(self.op_base + OP_USBSTS) & STS_HCH) == 0 && !to.expired() {
            core::hint::spin_loop();
        }
        if (mmio_r32(self.op_base + OP_USBSTS) & STS_HCH) == 0 {
            self.dcbaa.leak();
            if let Some(a) = self._sp_array.take() {
                a.leak();
            }
            for b in self._sp_bufs.drain(..) {
                b.leak();
            }
            self.input_ctx.leak();
            self.ctrl_buf.leak();
            self.cmd_ring.leak();
            self.evt_ring.leak();
        }
    }

    #[inline]
    pub fn portsc_addr(&self, port: u8) -> u64 {
        self.op_base + OP_PORTSC_BASE + u64::from(port - 1) * OP_PORT_STRIDE
    }

    #[inline]
    pub fn read_portsc(&self, port: u8) -> u32 {
        mmio_r32(self.portsc_addr(port))
    }

    #[inline]
    pub fn write_portsc(&self, port: u8, val: u32) {
        mmio_w32(self.portsc_addr(port), val);
    }

    #[inline]
    pub fn ring_db(&self, slot_id: u8, target: u32) {
        fence(Ordering::SeqCst);
        mmio_w32(self.db_base + u64::from(slot_id) * 4, target);
    }

    pub fn set_dcbaa(&self, slot_id: u8, phys: u64) {
        unsafe { (self.dcbaa.ptr as *mut u64).add(usize::from(slot_id)).write_volatile(phys) };
        fence(Ordering::Release);
    }

    /// Komut halkasına bir komut yazar, beklenen TRB adresini kaydeder ve kapı zilini çalar.
    pub fn push_cmd(&mut self, param: u64, status: u32, ctrl: u32) -> u64 {
        self.cmd_result = None;
        let phys = self.cmd_ring.push(param, status, ctrl);
        self.cmd_wait_trb = phys;
        self.ring_db(0, 0);
        phys
    }

    /// Tek bir HID kesme aktarımını sıraya koyar ve kapı zilini çalar.
    pub fn arm_hid(&mut self, idx: usize) {
        let Some(ep) = self.hid_eps.get_mut(idx) else { return };
        if ep.in_flight || ep.needs_recovery {
            return;
        }
        let len = ep.buf_len as u32;
        ep.ring.push(ep.buf.phys(), len, (TRB_NORMAL << 10) | TRB_IOC | TRB_ISP);
        ep.in_flight = true;
        let (slot, dci) = (ep.slot_id, ep.dci);
        self.ring_db(slot, u32::from(dci));
    }

    /// Tek bir Hub durum değişikliği kesme aktarımını sıraya koyar.
    pub fn arm_hub(&mut self, idx: usize) {
        let Some(h) = self.hubs.get_mut(idx) else { return };
        if h.in_flight || h.needs_recovery {
            return;
        }
        let (Some(ring), Some(buf)) = (h.intr_ring.as_mut(), h.intr_buf.as_ref()) else {
            return;
        };
        ring.push(buf.phys(), h.intr_len as u32, (TRB_NORMAL << 10) | TRB_IOC | TRB_ISP);
        h.in_flight = true;
        let (slot, dci) = (h.slot_id, h.dci);
        self.ring_db(slot, u32::from(dci));
    }

    /// Olay halkasını boşaltır. `in_irq` doğruysa (`on_tick()`) HID raporları doğrudan
    /// `kbd`'ye verilir; yanlışsa (ana görev) sabit `pending_hid` kuyruğuna atılır.
    pub fn poll_events(&mut self, in_irq: bool) {
        if self.dead {
            return;
        }
        if (mmio_r32(self.op_base + OP_USBSTS) & (STS_HSE | STS_HCH)) != 0 {
            self.dead = true;
            self.release_all_keys(in_irq);
            return;
        }

        // Kesmedeysek önce bekleyen bırakmaları ve ertelenmiş HID raporlarını işle.
        if in_irq {
            self.drain_irq_queues();
        }

        let mut popped = 0usize;
        while popped < EVT_RING_LEN {
            let Some(ev) = self.evt_ring.pop() else {
                break;
            };
            popped += 1;
            self.dispatch_event(ev, in_irq);
        }
        if popped > 0 {
            self.evt_ring.advance_erdp();
        }

        // Kesmede tüm klavyelerin yazılımsal tuş yinelemesini ilerlet.
        if in_irq {
            for ep in &mut self.hid_eps {
                ep.kbd_state.tick(|ix, press| kbd::usb_key(ix, press));
            }
        }
    }

    fn drain_irq_queues(&mut self) {
        // 1. Çıkarma / hata sırasında bırakılması gereken tuşlar
        if self.pending_key_releases != [0; 4] {
            let mask = self.pending_key_releases;
            self.pending_key_releases = [0; 4];
            emit_release_mask(mask);
        }

        // 2. Ana görev yoklaması sırasında gelen HID raporları
        while self.pending_hid_tail != self.pending_hid_head {
            let idx = usize::from(self.pending_hid_tail) % MAX_PENDING_HID;
            let p = self.pending_hid[idx];
            self.pending_hid_tail = self.pending_hid_tail.wrapping_add(1);
            if let Some(ep) = self
                .hid_eps
                .iter_mut()
                .find(|e| e.slot_id == p.slot_id && e.dci == p.dci)
            {
                apply_hid_report_irq(ep, &p.data[..usize::from(p.len)]);
            }
        }
    }

    fn dispatch_event(&mut self, ev: Trb, in_irq: bool) {
        let trb_type = (ev.ctrl >> 10) & 0x3F;
        match trb_type {
            TRB_EVT_CMD_COMPLETE => {
                let cc = (ev.status >> 24) as u8;
                let slot_id = ((ev.ctrl >> 24) & 0xFF) as u8;
                if self.cmd_wait_trb != 0 && ev.param == self.cmd_wait_trb {
                    self.cmd_wait_trb = 0;
                    self.cmd_result = Some(CmdResult { cc, slot_id });
                }
            }
            TRB_EVT_PORT_CHANGE => {
                self.port_change_pending = true;
            }
            TRB_EVT_TRANSFER => {
                let cc = (ev.status >> 24) as u8;
                let residual = (ev.status & 0x00FF_FFFF) as usize;
                let dci = ((ev.ctrl >> 16) & 0x1F) as u8;
                let slot_id = ((ev.ctrl >> 24) & 0xFF) as u8;

                // 1. Ana görevin beklediği senkron kontrol veya toplu aktarım
                if self.xfer_wait == Some((slot_id, dci)) {
                    if dci == 1 && cc == CC_SHORT_PACKET && ev.param != self.xfer_status_trb {
                        // Kontrol aktarımının Data aşamasından kısa paket; Status aşaması peşinden gelir.
                        self.xfer_short_residual = Some(residual);
                    } else {
                        self.xfer_result = Some(XferResult { cc, residual });
                    }
                    return;
                }

                // 2. HID kesme uç noktası
                if let Some(hi) = self
                    .hid_eps
                    .iter()
                    .position(|e| e.slot_id == slot_id && e.dci == dci)
                {
                    self.handle_hid_event(hi, cc, residual, in_irq);
                    return;
                }

                // 3. Hub durum değişikliği kesme uç noktası
                if let Some(hub_i) = self
                    .hubs
                    .iter()
                    .position(|h| h.slot_id == slot_id && h.dci == dci)
                {
                    let h = &mut self.hubs[hub_i];
                    h.in_flight = false;
                    if cc == CC_SUCCESS || cc == CC_SHORT_PACKET {
                        h.err_count = 0;
                        h.status_changed = true;
                    } else if !matches!(cc, CC_STOPPED | CC_STOPPED_LEN_INVALID | CC_STOPPED_SHORT)
                    {
                        h.needs_recovery = true;
                        h.recovery_after = arch::ticks().wrapping_add(50);
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_hid_event(&mut self, idx: usize, cc: u8, residual: usize, in_irq: bool) {
        let ep = &mut self.hid_eps[idx];
        ep.in_flight = false;

        if cc == CC_SUCCESS || cc == CC_SHORT_PACKET {
            ep.err_count = 0;
            fence(Ordering::Acquire);
            let actual = ep.buf_len.saturating_sub(residual).min(ep.buf_len);
            if actual > 0 {
                if in_irq {
                    let slice = unsafe { core::slice::from_raw_parts(ep.buf.ptr, actual) };
                    apply_hid_report_irq(ep, slice);
                } else {
                    let count = self.pending_hid_head.wrapping_sub(self.pending_hid_tail);
                    if usize::from(count) < MAX_PENDING_HID {
                        let copy_len = actual.min(64);
                        let slot = usize::from(self.pending_hid_head) % MAX_PENDING_HID;
                        let dst = &mut self.pending_hid[slot];
                        dst.slot_id = ep.slot_id;
                        dst.dci = ep.dci;
                        dst.len = copy_len as u8;
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                ep.buf.ptr,
                                dst.data.as_mut_ptr(),
                                copy_len,
                            );
                        }
                        self.pending_hid_head = self.pending_hid_head.wrapping_add(1);
                    }
                }
            }
            // Yeni raporu hemen sıraya koy.
            self.arm_hid(idx);
        } else if !matches!(cc, CC_STOPPED | CC_STOPPED_LEN_INVALID | CC_STOPPED_SHORT) {
            // Hata veya STALL: basılı tuşlar asılı kalmasın, kurtarmayı ana göreve bırak.
            if in_irq {
                ep.kbd_state.release_all(|ix, press| kbd::usb_key(ix, press));
            } else {
                let mask = ep.kbd_state.take_down_mask();
                or_mask(&mut self.pending_key_releases, mask);
            }
            ep.needs_recovery = true;
            ep.recovery_after = arch::ticks().wrapping_add(50);
        }
    }

    pub fn release_all_keys(&mut self, in_irq: bool) {
        for ep in &mut self.hid_eps {
            if in_irq {
                ep.kbd_state.release_all(|ix, press| kbd::usb_key(ix, press));
            } else {
                let mask = ep.kbd_state.take_down_mask();
                or_mask(&mut self.pending_key_releases, mask);
            }
        }
    }

    pub fn slot(&self, slot_id: u8) -> Option<&SlotEntry> {
        self.slots.get(usize::from(slot_id)).and_then(Option::as_ref)
    }

    pub fn slot_mut(&mut self, slot_id: u8) -> Option<&mut SlotEntry> {
        self.slots.get_mut(usize::from(slot_id)).and_then(Option::as_mut)
    }

    /// Aygıt listesi (gelecekteki USB bellek sürücüsü için).
    pub fn collect_devices(&self, out: &mut Vec<DeviceInfo>) {
        for s in self.slots.iter().flatten() {
            out.push(DeviceInfo {
                ctrl_id: self.id,
                slot_id: s.slot_id,
                speed: s.route.speed,
                vendor: s.vendor,
                product: s.product,
                class: s.class,
                subclass: s.subclass,
                protocol: s.protocol,
                interfaces: s.interfaces.clone(),
            });
        }
    }
}

/// Yalnız kesme bağlamından (`on_tick`) çağrılır: HID raporunu çözüp `kbd`'ye verir.
fn apply_hid_report_irq(ep: &mut HidEp, raw: &[u8]) {
    let Some(decoded) = ep.map.decode(raw) else {
        return;
    };
    if let Some(k) = decoded.kbd {
        ep.kbd_state.apply(&k, |ix, press| {
            if ix == 0x3A && press {
                CAPS_LED_ON.fetch_xor(true, Ordering::Relaxed);
                CAPS_LED_DIRTY.store(true, Ordering::Release);
            }
            kbd::usb_key(ix, press);
        });
    }
    if let Some(m) = decoded.mouse {
        match m {
            MouseReport::Relative { dx, dy, buttons } => {
                kbd::usb_mouse(dx, dy, buttons);
            }
            MouseReport::Absolute { x, y, min_x, max_x, min_y, max_y, buttons } => {
                let span_x = i64::from(max_x).saturating_sub(i64::from(min_x));
                let span_y = i64::from(max_y).saturating_sub(i64::from(min_y));
                let tx = if span_x > 0 {
                    ((i64::from(x) - i64::from(min_x)).clamp(0, span_x) * 639 / span_x) as i32
                } else {
                    kbd::MOUSE_X.load(Ordering::Relaxed)
                };
                let ty = if span_y > 0 {
                    ((i64::from(y) - i64::from(min_y)).clamp(0, span_y) * 479 / span_y) as i32
                } else {
                    kbd::MOUSE_Y.load(Ordering::Relaxed)
                };
                let dx = tx - kbd::MOUSE_X.load(Ordering::Relaxed);
                let dy = ty - kbd::MOUSE_Y.load(Ordering::Relaxed);
                kbd::usb_mouse(dx, dy, buttons);
            }
        }
    }
}

fn emit_release_mask(mask: [u64; 4]) {
    for (w, &bits_orig) in mask.iter().enumerate() {
        let mut bits = bits_orig;
        while bits != 0 {
            let b = bits.trailing_zeros() as u8;
            bits &= bits - 1;
            let ix = ((w as u8) << 6) | b;
            kbd::usb_key(ix, false);
        }
    }
}

pub fn or_mask(dst: &mut [u64; 4], src: [u64; 4]) {
    for i in 0..4 {
        dst[i] |= src[i];
    }
}

/// Eski Intel PCH xHCI denetleyicilerinde USB2/USB3 portlarını xHCI'ye yönlendirir.
fn intel_route_ports(dev: pci::Device) {
    if dev.vendor != 0x8086 {
        return;
    }
    let needs_routing = matches!(
        dev.device,
        0x1E31 | 0x8C31 | 0x8CB1 | 0x9C31 | 0x9CB1 | 0x8D31 | 0x0F35 | 0x22B5
    );
    if !needs_routing {
        return;
    }
    let usb3_mask = dev.addr.read_u32(0xDC); // USB3PRM
    if usb3_mask != 0 && usb3_mask != u32::MAX {
        dev.addr.write_u32(0xD8, usb3_mask); // USB3_PSSEN
    }
    let usb2_mask = dev.addr.read_u32(0xD4); // XUSB2PRM
    if usb2_mask != 0 && usb2_mask != u32::MAX {
        dev.addr.write_u32(0xD0, usb2_mask); // XUSB2PR
    }
}

pub fn alloc_dma(size: usize, align: usize, ac64: bool) -> Option<DmaBuf> {
    let buf = DmaBuf::new_zeroed(size, align)?;
    if !ac64 {
        let end = buf.phys().checked_add(size as u64)?;
        if end > (1u64 << 32) {
            return None;
        }
    }
    Some(buf)
}

/// Yapılandırılmamış bir toplu (Bulk) uç noktayı xHCI'de etkinleştirir.
pub fn find_ep_info(slot: &SlotEntry, ep_addr: u8) -> Option<EpInfo> {
    for iface in &slot.interfaces {
        for ep in &iface.endpoints {
            if ep.addr == ep_addr {
                return Some(*ep);
            }
        }
    }
    None
}

/// Kontrol / toplu aktarım hata kodunu `UsbError`'a çevirir.
pub fn cc_to_err(cc: u8) -> UsbError {
    match cc {
        CC_STALL => UsbError::Stall,
        _ => UsbError::Transfer(cc),
    }
}

/// Yapılandırma için EP tipi hesaplar.
pub fn ep_ctx_type(ep: EpInfo) -> u8 {
    match (ep.ty, ep.dir) {
        (EpType::Control, _) => EP_TYPE_CTRL,
        (EpType::Bulk, EpDir::Out) => EP_TYPE_BULK_OUT,
        (EpType::Bulk, EpDir::In) => EP_TYPE_BULK_IN,
        (EpType::Interrupt, EpDir::Out) => EP_TYPE_INTR_OUT,
        (EpType::Interrupt, EpDir::In) => EP_TYPE_INTR_IN,
        (EpType::Isoch, EpDir::Out) => 1,
        (EpType::Isoch, EpDir::In) => 5,
    }
}
