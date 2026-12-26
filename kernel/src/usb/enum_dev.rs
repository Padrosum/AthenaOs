//! USB aygıt tanıma (enumeration), hub yönetimi, HID kurulumu, sıcak takma/çıkarma ve kurtarma.

use super::ctrl::*;
use super::ctx::*;
use super::proto::*;
use super::regs::*;
use super::ring::*;
use crate::arch;
use crate::xhci::{Buf, EpDir, EpType, UsbError, with_ctrl};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering, fence};
use hid::{KbdState, ReportMap, parse_report_descriptor};

const CMD_TIMEOUT_MS: u64 = 250;
const CTRL_TIMEOUT_MS: u64 = 300;
const MAX_HUB_DEPTH: u8 = 5;
const MAX_BULK_CHUNK: usize = 65536;

fn cap_ms(default_ms: u64, deadline: Option<u64>) -> u64 {
    match deadline {
        Some(dl) => dl.saturating_sub(arch::ticks()).clamp(1, default_ms),
        None => default_ms,
    }
}

// ------------------------------------------------------------ Komut ve aktarım yardımcıları

/// xHCI komutunu gönderip sonucu bekler (bekleme sırasında `IN_MAIN` bırakılır, `on_tick` çalışır).
pub fn run_cmd(ctrl_id: usize, param: u64, status: u32, ctrl: u32, timeout_ms: u64) -> Result<CmdResult, UsbError> {
    let submitted = with_ctrl(ctrl_id, |c| {
        if c.dead {
            return false;
        }
        c.push_cmd(param, status, ctrl);
        true
    })
    .unwrap_or(false);
    if !submitted {
        return Err(UsbError::Halted);
    }

    let mut to = Timeout::new(timeout_ms);
    loop {
        let done = with_ctrl(ctrl_id, |c| {
            c.poll_events(false);
            if c.dead {
                return Some(Err(UsbError::Halted));
            }
            c.cmd_result.take().map(Ok)
        });
        match done {
            Some(Some(res)) => return res,
            None => return Err(UsbError::NoDevice),
            Some(None) => {}
        }
        if to.expired() {
            with_ctrl(ctrl_id, |c| {
                c.cmd_wait_trb = 0;
                // Komut halkasında takılı komutu iptal etmeyi dene (CRCR.CA = bit 2).
                mmio_w64(c.op_base + OP_CRCR, 1 << 2);
            });
            return Err(UsbError::Timeout);
        }
        core::hint::spin_loop();
    }
}

/// Senkron kontrol aktarımı (EP0). STALL olursa EP0'ı otomatik sıfırlar.
pub fn ctrl_xfer(
    ctrl_id: usize,
    slot_id: u8,
    setup: [u8; 8],
    mut data: Option<&mut [u8]>,
    timeout_ms: u64,
) -> Result<usize, UsbError> {
    let is_in = (setup[0] & 0x80) != 0;
    let w_len = u16::from_le_bytes([setup[6], setup[7]]) as usize;
    if w_len > 4096 {
        return Err(UsbError::BadArg);
    }
    if w_len > 0 {
        let Some(ref buf) = data else { return Err(UsbError::BadArg) };
        if buf.len() < w_len {
            return Err(UsbError::BadArg);
        }
    }

    // Setup + (Data) + Status TRB'lerini EP0 halkasına yaz ve zili çal.
    let ok = with_ctrl(ctrl_id, |c| {
        if c.dead {
            return Err(UsbError::Halted);
        }
        let data_phys = c.ctrl_buf.phys();
        if w_len > 0 && !is_in {
            if let Some(ref src) = data {
                unsafe { core::ptr::copy_nonoverlapping(src.as_ptr(), c.ctrl_buf.ptr, w_len) };
                fence(Ordering::Release);
            }
        }
        let Some(slot) = c.slot_mut(slot_id) else {
            return Err(UsbError::NoDevice);
        };

        let trt: u32 = if w_len == 0 {
            0
        } else if is_in {
            3
        } else {
            2
        };
        slot.ep0_ring.push(
            u64::from_le_bytes(setup),
            8,
            (TRB_SETUP << 10) | TRB_IDT | (trt << 16),
        );
        if w_len > 0 {
            let dir = if is_in { TRB_DIR_IN | TRB_ISP } else { 0 };
            slot.ep0_ring.push(data_phys, w_len as u32, (TRB_DATA << 10) | dir);
        }
        let status_dir = if w_len == 0 || !is_in { TRB_DIR_IN } else { 0 };
        let status_trb = slot.ep0_ring.push(0, 0, (TRB_STATUS << 10) | TRB_IOC | status_dir);

        c.xfer_wait = Some((slot_id, 1));
        c.xfer_status_trb = status_trb;
        c.xfer_result = None;
        c.xfer_short_residual = None;
        c.ring_db(slot_id, 1);
        Ok(())
    });
    match ok {
        Some(Ok(())) => {}
        Some(Err(e)) => return Err(e),
        None => return Err(UsbError::NoDevice),
    }

    // Tamamlanma bekle.
    let mut to = Timeout::new(timeout_ms);
    let res = loop {
        let polled = with_ctrl(ctrl_id, |c| {
            c.poll_events(false);
            if c.dead {
                return Some(Err(UsbError::Halted));
            }
            if let Some(r) = c.xfer_result.take() {
                let short_res = c.xfer_short_residual.take();
                c.xfer_wait = None;
                return Some(Ok((r, short_res)));
            }
            None
        });
        match polled {
            Some(Some(Ok(v))) => break Ok(v),
            Some(Some(Err(e))) => break Err(e),
            None => break Err(UsbError::NoDevice),
            Some(None) => {}
        }
        if to.expired() {
            with_ctrl(ctrl_id, |c| {
                c.xfer_wait = None;
                c.xfer_short_residual = None;
            });
            let _ = recover_ep0(ctrl_id, slot_id);
            break Err(UsbError::Timeout);
        }
        core::hint::spin_loop();
    };

    let (xr, short_res) = res?;
    if xr.cc != CC_SUCCESS && xr.cc != CC_SHORT_PACKET {
        // STALL dışındaki aktarım hataları da uç noktayı durdurur.
        let _ = recover_ep0(ctrl_id, slot_id);
        return Err(cc_to_err(xr.cc));
    }

    let residual = short_res.unwrap_or(0);
    let actual = w_len.saturating_sub(residual);
    if w_len > 0 && is_in {
        if let Some(ref mut dst) = data {
            with_ctrl(ctrl_id, |c| {
                fence(Ordering::Acquire);
                unsafe { core::ptr::copy_nonoverlapping(c.ctrl_buf.ptr, dst.as_mut_ptr(), actual) };
            });
        }
    }
    Ok(actual)
}

/// EP0 STALL/zaman aşımı sonrası xHCI uç noktasını sıfırlar ve halka işaretçisini günceller.
fn recover_ep0(ctrl_id: usize, slot_id: u8) -> Result<(), UsbError> {
    let ep_state = with_ctrl(ctrl_id, |c| {
        c.slot(slot_id).map(|s| c.ctx.read_ep_state(&s.dev_ctx, 1))
    })
    .flatten()
    .ok_or(UsbError::NoDevice)?;

    if ep_state == 2 {
        // Halted -> Reset Endpoint
        let r = run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_RESET_EP << 10) | (1 << 16) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        )?;
        if r.cc != CC_SUCCESS {
            return Err(cc_to_err(r.cc));
        }
    } else if ep_state == 1 {
        // Running -> Stop Endpoint
        let _ = run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_STOP_EP << 10) | (1 << 16) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        );
    }

    let deq = with_ctrl(ctrl_id, |c| c.slot(slot_id).map(|s| s.ep0_ring.deq_ptr_with_cycle()))
        .flatten()
        .ok_or(UsbError::NoDevice)?;
    let r = run_cmd(
        ctrl_id,
        deq,
        0,
        (TRB_CMD_SET_TR_DEQ << 10) | (1 << 16) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    )?;
    if r.cc != CC_SUCCESS {
        return Err(cc_to_err(r.cc));
    }
    Ok(())
}

/// Senkron toplu (Bulk) aktarım; uç nokta henüz yapılandırılmamışsa ilk kullanımda yapılandırılır.
pub fn bulk_xfer(
    ctrl_id: usize,
    slot_id: u8,
    ep_addr: u8,
    mut data: Buf,
    timeout_ms: u64,
) -> Result<usize, UsbError> {
    let dci = ep_dci(ep_addr);
    if !(2..=31).contains(&dci) {
        return Err(UsbError::BadArg);
    }

    // Uç nokta henüz yapılandırılmadıysa şimdi yapılandır.
    let (is_in, max_packet) = ensure_bulk_ep(ctrl_id, slot_id, ep_addr)?;
    let total_len = match &data {
        Buf::In(b) if is_in => b.len(),
        Buf::Out(b) if !is_in => b.len(),
        _ => return Err(UsbError::BadArg),
    };

    // 64 KiB hizalı DMA aktarım tamponunu tembelce ayır (64 KB sınırını asla aşmaz).
    let has_buf = with_ctrl(ctrl_id, |c| {
        if c.bulk_buf.is_none() {
            c.bulk_buf = alloc_dma(MAX_BULK_CHUNK, MAX_BULK_CHUNK, c.ac64);
        }
        c.bulk_buf.is_some()
    })
    .unwrap_or(false);
    if !has_buf {
        return Err(UsbError::NoMem);
    }

    let mut total = 0usize;
    let deadline = arch::ticks().wrapping_add(timeout_ms);

    loop {
        let chunk_len = (total_len - total).min(MAX_BULK_CHUNK);
        let rem_ms = deadline.saturating_sub(arch::ticks());
        if rem_ms == 0 && total > 0 {
            return Err(UsbError::Timeout);
        }

        let submitted = with_ctrl(ctrl_id, |c| {
            if c.dead {
                return Err(UsbError::Halted);
            }
            let bbuf = c.bulk_buf.as_ref().ok_or(UsbError::NoMem)?;
            let bphys = bbuf.phys();
            if let Buf::Out(src) = &data {
                let src = &src[total..total + chunk_len];
                unsafe { core::ptr::copy_nonoverlapping(src.as_ptr(), bbuf.ptr, chunk_len) };
                fence(Ordering::Release);
            }
            let slot = c.slot_mut(slot_id).ok_or(UsbError::NoDevice)?;
            let bep = slot
                .bulk_eps
                .iter_mut()
                .find(|e| e.dci == dci)
                .ok_or(UsbError::NoDevice)?;
            bep.ring.push_normal_chain(bphys, chunk_len, max_packet, is_in);
            c.xfer_wait = Some((slot_id, dci));
            c.xfer_result = None;
            c.ring_db(slot_id, u32::from(dci));
            Ok(())
        });
        match submitted {
            Some(Ok(())) => {}
            Some(Err(e)) => return Err(e),
            None => return Err(UsbError::NoDevice),
        }

        let mut to = Timeout::new(rem_ms.max(1));
        let xr = loop {
            let polled = with_ctrl(ctrl_id, |c| {
                c.poll_events(false);
                if c.dead {
                    return Some(Err(UsbError::Halted));
                }
                if let Some(r) = c.xfer_result.take() {
                    c.xfer_wait = None;
                    return Some(Ok(r));
                }
                None
            });
            match polled {
                Some(Some(res)) => break res,
                None => break Err(UsbError::NoDevice),
                Some(None) => {}
            }
            if to.expired() {
                with_ctrl(ctrl_id, |c| c.xfer_wait = None);
                let _ = stop_and_reset_bulk_ep(ctrl_id, slot_id, dci);
                break Err(UsbError::Timeout);
            }
            core::hint::spin_loop();
        }?;

        if xr.cc != CC_SUCCESS && xr.cc != CC_SHORT_PACKET {
            return Err(cc_to_err(xr.cc));
        }
        let actual = chunk_len.saturating_sub(xr.residual);
        if let Buf::In(dst) = &mut data {
            let dst = &mut dst[total..total + actual];
            with_ctrl(ctrl_id, |c| {
                if let Some(bbuf) = c.bulk_buf.as_ref() {
                    fence(Ordering::Acquire);
                    unsafe { core::ptr::copy_nonoverlapping(bbuf.ptr, dst.as_mut_ptr(), actual) };
                }
            });
        }
        total += actual;
        if total >= total_len || (is_in && actual < chunk_len) || total_len == 0 {
            return Ok(total);
        }
    }
}

fn stop_and_reset_bulk_ep(ctrl_id: usize, slot_id: u8, dci: u8) -> Result<(), UsbError> {
    let stopped = run_cmd(
        ctrl_id,
        0,
        0,
        (TRB_CMD_STOP_EP << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    );
    if stopped.is_err() {
        // Bekleyen yazma sonra yürüyüp ortak tampondaki başka veriyi diske yazabilir: DMA kesilir.
        with_ctrl(ctrl_id, |c| {
            c.dead = true;
            c.pci.disable_bus_master();
            c.release_all_keys(false);
        });
        arch::serial("xhci: aktarim durdurulamadi, denetleyici kapatildi\n");
        return Err(UsbError::Halted);
    }
    let deq = with_ctrl(ctrl_id, |c| {
        c.slot(slot_id)
            .and_then(|s| s.bulk_eps.iter().find(|e| e.dci == dci))
            .map(|e| e.ring.deq_ptr_with_cycle())
    })
    .flatten()
    .ok_or(UsbError::NoDevice)?;
    let _ = run_cmd(
        ctrl_id,
        deq,
        0,
        (TRB_CMD_SET_TR_DEQ << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    );
    Ok(())
}

/// Toplu (Bulk) uç nokta için STALL temizleme (`Reset Endpoint` + `CLEAR_FEATURE` + `Set TR Dequeue`).
pub fn clear_bulk_halt(ctrl_id: usize, slot_id: u8, ep_addr: u8, timeout_ms: u64) -> Result<(), UsbError> {
    let dci = ep_dci(ep_addr);
    if !(2..=31).contains(&dci) {
        return Err(UsbError::BadArg);
    }
    let state = with_ctrl(ctrl_id, |c| {
        c.slot(slot_id).map(|s| c.ctx.read_ep_state(&s.dev_ctx, dci))
    })
    .flatten()
    .ok_or(UsbError::NoDevice)?;
    if state == 2 {
        let r = run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_RESET_EP << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
            timeout_ms.min(CMD_TIMEOUT_MS),
        )?;
        if r.cc != CC_SUCCESS {
            return Err(cc_to_err(r.cc));
        }
    }
    let _ = ctrl_xfer(ctrl_id, slot_id, setup_clear_ep_halt(ep_addr), None, timeout_ms);
    let deq = with_ctrl(ctrl_id, |c| {
        c.slot(slot_id)
            .and_then(|s| s.bulk_eps.iter().find(|e| e.dci == dci))
            .map(|e| e.ring.deq_ptr_with_cycle())
    })
    .flatten()
    .ok_or(UsbError::NoDevice)?;
    let r = run_cmd(
        ctrl_id,
        deq,
        0,
        (TRB_CMD_SET_TR_DEQ << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
        timeout_ms.min(CMD_TIMEOUT_MS),
    )?;
    if r.cc != CC_SUCCESS {
        return Err(cc_to_err(r.cc));
    }
    Ok(())
}

fn ensure_bulk_ep(ctrl_id: usize, slot_id: u8, ep_addr: u8) -> Result<(bool, u16), UsbError> {
    let dci = ep_dci(ep_addr);
    let existing = with_ctrl(ctrl_id, |c| {
        let slot = c.slot(slot_id)?;
        slot.bulk_eps
            .iter()
            .find(|e| e.dci == dci)
            .map(|e| (e.dir == EpDir::In, e.max_packet))
    })
    .flatten();
    if let Some(info) = existing {
        return Ok(info);
    }

    let prepared = with_ctrl(ctrl_id, |c| {
        let ac64 = c.ac64;
        let ctx = c.ctx;
        let slot = c.slot(slot_id).ok_or(UsbError::NoDevice)?;
        let ep = find_ep_info(slot, ep_addr).ok_or(UsbError::NoDevice)?;
        if ep.ty != EpType::Bulk {
            return Err(UsbError::BadArg);
        }
        let ring = TxRing::new(ac64).ok_or(UsbError::NoMem)?;
        let ring_phys = ring.phys();

        ctx.clear_input(&c.input_ctx);
        ctx.set_input_ctrl(&c.input_ctx, 0, (1 << 0) | (1 << ep.dci));
        ctx.copy_slot_to_input(&slot.dev_ctx, &c.input_ctx, ep.dci);
        ctx.write_ep_ctx(
            &c.input_ctx,
            ep.dci,
            ep_ctx_type(ep),
            ep.max_packet,
            ep.max_burst,
            0,
            ring_phys,
            ep.max_packet.clamp(512, 3072),
            0,
        );
        fence(Ordering::Release);
        let in_phys = c.input_ctx.phys();
        Ok((in_phys, ep, ring))
    });
    let (in_phys, ep, ring) = match prepared {
        Some(Ok(v)) => v,
        Some(Err(e)) => return Err(e),
        None => return Err(UsbError::NoDevice),
    };

    let r = run_cmd(
        ctrl_id,
        in_phys,
        0,
        (TRB_CMD_CONFIG_EP << 10) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    )?;
    if r.cc != CC_SUCCESS {
        return Err(cc_to_err(r.cc));
    }

    with_ctrl(ctrl_id, |c| {
        if let Some(slot) = c.slot_mut(slot_id) {
            slot.bulk_eps.push(BulkEp {
                dci: ep.dci,
                dir: ep.dir,
                max_packet: ep.max_packet,
                ring,
            });
        }
    });
    Ok((ep.dir == EpDir::In, ep.max_packet))
}

// ------------------------------------------------------------ Başlangıç kök port taraması

/// `init()` sırasında bağlı tüm kök portları paralel sıfırlayıp tanır (`deadline` aşmadan).
pub fn init_root_ports(ctrl_id: usize, deadline: u64) {
    let Some((max_ports, ppc)) = with_ctrl(ctrl_id, |c| (c.max_ports, c.ppc)) else {
        return;
    };

    // 1. Gerekirse port gücünü aç.
    let mut powered_any = false;
    if ppc {
        with_ctrl(ctrl_id, |c| {
            for p in 1..=max_ports {
                let v = c.read_portsc(p);
                if (v & PORTSC_PP) == 0 {
                    c.write_portsc(p, (v & PORTSC_PRESERVE) | PORTSC_PP);
                    powered_any = true;
                }
            }
        });
        if powered_any {
            wait_ms(deadline.saturating_sub(arch::ticks()).min(25));
        }
    }

    // Sıfırlamadan sonra gerçek portların aygıtı görmesi ~100 ms sürer. Liste 100 ms değişmeyince
    // yeter; geç kalanı tick() tanır ama USB'deki /Home yalnız açılışta aranır.
    let connected = || {
        with_ctrl(ctrl_id, |c| (1..=max_ports).fold(0u64, |m, p| m << 1 | u64::from(c.read_portsc(p) & PORTSC_CCS)))
    };
    let (mut seen, mut since) = (connected(), arch::ticks());
    let end = deadline.min(since + 400);
    while arch::ticks() < end && arch::ticks() < since + 100 {
        wait_ms(5);
        let now = connected();
        if now != seen {
            (seen, since) = (now, arch::ticks());
        }
    }

    // 2. Bağlı USB2 portlarını paralel sıfırla, USB3 portlarını incele.
    let mut resetting_usb2 = [false; MAX_ROOT_PORTS];
    let mut resetting_usb3 = [false; MAX_ROOT_PORTS];
    let mut any_usb2_reset = false;
    let mut any_usb3_wait = false;

    with_ctrl(ctrl_id, |c| {
        for p in 1..=max_ports {
            let v = c.read_portsc(p);
            if (v & PORTSC_CHANGE_BITS) != 0 {
                c.write_portsc(p, (v & PORTSC_PRESERVE) | (v & PORTSC_CHANGE_BITS));
            }
            if (v & PORTSC_CCS) == 0 {
                continue;
            }
            if c.is_usb3_port[usize::from(p - 1)] {
                let pls = (v & PORTSC_PLS_MASK) >> PORTSC_PLS_SHIFT;
                if (v & PORTSC_PED) == 0 {
                    if pls == PLS_INACTIVE || pls == PLS_COMPLIANCE {
                        c.write_portsc(p, (v & PORTSC_PRESERVE) | PORTSC_WPR);
                    }
                    resetting_usb3[usize::from(p - 1)] = true;
                    any_usb3_wait = true;
                }
            } else {
                c.write_portsc(p, (v & PORTSC_PRESERVE) | PORTSC_PR);
                resetting_usb2[usize::from(p - 1)] = true;
                any_usb2_reset = true;
            }
        }
    });

    if any_usb2_reset || any_usb3_wait {
        let wait_cap = deadline.saturating_sub(arch::ticks()).min(120);
        let mut to = Timeout::new(wait_cap);
        while !to.expired() {
            let all_done = with_ctrl(ctrl_id, |c| {
                for p in 1..=max_ports {
                    let i = usize::from(p - 1);
                    if resetting_usb2[i] {
                        let v = c.read_portsc(p);
                        if (v & PORTSC_PR) != 0 {
                            return false;
                        }
                    }
                    if resetting_usb3[i] {
                        let v = c.read_portsc(p);
                        if (v & PORTSC_PED) == 0 && (v & PORTSC_CCS) != 0 {
                            return false;
                        }
                    }
                }
                true
            })
            .unwrap_or(true);
            if all_done {
                break;
            }
            core::hint::spin_loop();
        }
        // Reset sonrası durum bitlerini temizle ve USB 2.0 TRSTRCY (10 ms) bekle.
        with_ctrl(ctrl_id, |c| {
            for p in 1..=max_ports {
                let v = c.read_portsc(p);
                if (v & PORTSC_CHANGE_BITS) != 0 {
                    c.write_portsc(p, (v & PORTSC_PRESERVE) | (v & PORTSC_CHANGE_BITS));
                }
            }
        });
        if any_usb2_reset {
            wait_ms(deadline.saturating_sub(arch::ticks()).min(10));
        }
    }

    // 3. Etkinleşmiş her kök porttaki aygıtı tanı.
    for p in 1..=max_ports {
        if arch::ticks() >= deadline {
            break;
        }
        let port_speed = with_ctrl(ctrl_id, |c| {
            let v = c.read_portsc(p);
            if (v & PORTSC_CCS) != 0 && (v & PORTSC_PED) != 0 {
                let spd = ((v & PORTSC_SPEED_MASK) >> PORTSC_SPEED_SHIFT) as u8;
                (spd != 0).then_some(spd)
            } else {
                None
            }
        })
        .flatten();

        if let Some(speed) = port_speed {
            let route = SlotRoute::root(p, speed);
            if let Some(slot_id) = enumerate_device(ctrl_id, route, Some(deadline)) {
                with_ctrl(ctrl_id, |c| {
                    c.root_slots[usize::from(p - 1)] = slot_id;
                });
            }
        }
    }
}

// ------------------------------------------------------------ Aygıt tanıma (Enumeration)

/// Verilen rota üzerindeki aygıtı tanır; başarılıysa `slot_id` döner.
pub fn enumerate_device(
    ctrl_id: usize,
    route: SlotRoute,
    deadline: Option<u64>,
) -> Option<u8> {
    if let Some(dl) = deadline
        && arch::ticks() >= dl
    {
        return None;
    }

    let cmd_to = cap_ms(CMD_TIMEOUT_MS, deadline);
    let ctrl_to = cap_ms(CTRL_TIMEOUT_MS, deadline);

    // 1. Enable Slot
    let en = run_cmd(ctrl_id, 0, 0, TRB_CMD_ENABLE_SLOT << 10, cmd_to).ok()?;
    if en.cc != CC_SUCCESS || en.slot_id == 0 {
        return None;
    }
    let slot_id = en.slot_id;

    // 2. Aygıt bağlamı ve EP0 halkasını ayır, DCBAA'ya yaz.
    let setup_ok = with_ctrl(ctrl_id, |c| {
        if usize::from(slot_id) >= c.slots.len() {
            return false;
        }
        let Some(dev_ctx) = c.ctx.alloc_device_ctx(c.ac64) else {
            return false;
        };
        let Some(ep0_ring) = TxRing::new(c.ac64) else {
            return false;
        };
        c.set_dcbaa(slot_id, dev_ctx.phys());
        static SERIAL: AtomicU32 = AtomicU32::new(0);
        c.slots[usize::from(slot_id)] = Some(SlotEntry {
            slot_id,
            serial: SERIAL.fetch_add(1, Ordering::Relaxed),
            dev_ctx,
            ep0_ring,
            vendor: 0,
            product: 0,
            class: 0,
            subclass: 0,
            protocol: 0,
            interfaces: Vec::new(),
            bulk_eps: Vec::new(),
        });
        true
    })
    .unwrap_or(false);
    if !setup_ok {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }

    // 3. Address Device (BSR = 0); seçici eski LS/FS aygıtlar için BSR=1 yedeği.
    if !address_device(ctrl_id, slot_id, route, false, cmd_to) {
        let rescued = address_device(ctrl_id, slot_id, route, true, cmd_to)
            && {
                let mut d8 = [0u8; 8];
                let ok = ctrl_xfer(ctrl_id, slot_id, setup_get_desc(DESC_DEVICE, 0, 0, 8), Some(&mut d8), ctrl_to).is_ok();
                if ok && route.speed == SPEED_FULL && matches!(d8[7], 8 | 16 | 32 | 64) && d8[7] != 8 {
                    let _ = eval_ep0_mps(ctrl_id, slot_id, u16::from(d8[7]), cmd_to);
                }
                ok
            }
            && address_device(ctrl_id, slot_id, route, false, cmd_to);
        if !rescued {
            teardown_slot(ctrl_id, slot_id);
            return None;
        }
    }
    wait_ms(2); // SetAddress toparlanma süresi (USB 2.0 §9.2.6.3)

    // 4. Full-Speed aygıtta EP0 gerçek paket boyutunu oku ve Evaluate Context ile güncelle.
    let mut d8 = [0u8; 8];
    if ctrl_xfer(ctrl_id, slot_id, setup_get_desc(DESC_DEVICE, 0, 0, 8), Some(&mut d8), cap_ms(CTRL_TIMEOUT_MS, deadline)).is_err() {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }
    if route.speed == SPEED_FULL && matches!(d8[7], 8 | 16 | 32 | 64) && d8[7] != 8 {
        let _ = eval_ep0_mps(ctrl_id, slot_id, u16::from(d8[7]), cap_ms(CMD_TIMEOUT_MS, deadline));
    }

    // 5. Tam 18 baytlık Aygıt Tanımlayıcısı.
    let mut d18 = [0u8; 18];
    if ctrl_xfer(ctrl_id, slot_id, setup_get_desc(DESC_DEVICE, 0, 0, 18), Some(&mut d18), cap_ms(CTRL_TIMEOUT_MS, deadline)).is_err() {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }
    let Some(dev_desc) = DeviceDesc::parse(&d18) else {
        teardown_slot(ctrl_id, slot_id);
        return None;
    };

    // 6. Yapılandırma Tanımlayıcısı (önce 9 bayt, sonra wTotalLength kadar).
    let mut cfg9 = [0u8; 9];
    if ctrl_xfer(ctrl_id, slot_id, setup_get_desc(DESC_CONFIG, 0, 0, 9), Some(&mut cfg9), cap_ms(CTRL_TIMEOUT_MS, deadline)).is_err() {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }
    let total_len = usize::from(u16::from_le_bytes([cfg9[2], cfg9[3]]));
    if !(9..=4096).contains(&total_len) {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }
    let mut cfg_buf = vec![0u8; total_len];
    let got = ctrl_xfer(
        ctrl_id,
        slot_id,
        setup_get_desc(DESC_CONFIG, 0, 0, total_len as u16),
        Some(&mut cfg_buf),
        cap_ms(CTRL_TIMEOUT_MS, deadline),
    )
    .unwrap_or(0);
    let Some(parsed) = parse_config(&cfg_buf[..got]) else {
        teardown_slot(ctrl_id, slot_id);
        return None;
    };

    // 7. SET_CONFIGURATION
    if ctrl_xfer(ctrl_id, slot_id, setup_set_config(parsed.config_value), None, cap_ms(CTRL_TIMEOUT_MS, deadline)).is_err() {
        teardown_slot(ctrl_id, slot_id);
        return None;
    }

    // Aygıt bilgilerini kaydet (listeleme ve toplu aktarım için).
    with_ctrl(ctrl_id, |c| {
        if let Some(slot) = c.slot_mut(slot_id) {
            slot.vendor = dev_desc.vendor;
            slot.product = dev_desc.product;
            slot.class = dev_desc.class;
            slot.subclass = dev_desc.subclass;
            slot.protocol = dev_desc.protocol;
            slot.interfaces = parsed.interfaces.clone();
        }
    });

    arch::serial(&format!(
        "xhci: #{ctrl_id} yuva={slot_id} hiz={} vid={:04x} pid={:04x} sinif={:02x}\n",
        route.speed, dev_desc.vendor, dev_desc.product, dev_desc.class
    ));

    // 8. Hub mı?
    let is_hub = dev_desc.class == CLASS_HUB
        || parsed.interfaces.iter().any(|i| i.class == CLASS_HUB);
    if is_hub {
        setup_hub(ctrl_id, slot_id, route, &parsed, deadline);
        return Some(slot_id);
    }

    // 9. HID arayüzlerini kur (bileşik aygıtlarda birden çok arayüz olabilir).
    for (idx, iface) in parsed.interfaces.iter().enumerate() {
        if iface.class != CLASS_HID {
            continue;
        }
        let report_len = parsed.hid_report_lens.get(idx).copied().unwrap_or(0);
        setup_hid_iface(ctrl_id, slot_id, route.speed, iface, report_len, &parsed.ss_esit_bytes);
    }

    Some(slot_id)
}

fn address_device(ctrl_id: usize, slot_id: u8, route: SlotRoute, bsr: bool, timeout_ms: u64) -> bool {
    let in_phys = with_ctrl(ctrl_id, |c| {
        let slot = c.slot(slot_id)?;
        let ep0_phys = slot.ep0_ring.phys();
        c.ctx.clear_input(&c.input_ctx);
        c.ctx.set_input_ctrl(&c.input_ctx, 0, (1 << 0) | (1 << 1));
        c.ctx.write_slot_ctx(&c.input_ctx, route, 1);
        c.ctx.write_ep_ctx(
            &c.input_ctx,
            1,
            EP_TYPE_CTRL,
            initial_ep0_mps(route.speed),
            0,
            0,
            ep0_phys,
            8,
            0,
        );
        fence(Ordering::Release);
        Some(c.input_ctx.phys())
    })
    .flatten();
    let Some(in_phys) = in_phys else {
        return false;
    };
    let flags = (TRB_CMD_ADDRESS_DEV << 10)
        | (u32::from(slot_id) << 24)
        | if bsr { TRB_BSR } else { 0 };
    matches!(run_cmd(ctrl_id, in_phys, 0, flags, timeout_ms), Ok(r) if r.cc == CC_SUCCESS)
}

fn eval_ep0_mps(ctrl_id: usize, slot_id: u8, mps: u16, timeout_ms: u64) -> Result<(), UsbError> {
    let in_phys = with_ctrl(ctrl_id, |c| {
        let slot = c.slot(slot_id)?;
        c.ctx.clear_input(&c.input_ctx);
        c.ctx.set_input_ctrl(&c.input_ctx, 0, 1 << 1); // A1 = EP0
        c.ctx.copy_ep0_for_eval(&slot.dev_ctx, &c.input_ctx, mps);
        fence(Ordering::Release);
        Some(c.input_ctx.phys())
    })
    .flatten()
    .ok_or(UsbError::NoDevice)?;
    let r = run_cmd(
        ctrl_id,
        in_phys,
        0,
        (TRB_CMD_EVAL_CTX << 10) | (u32::from(slot_id) << 24),
        timeout_ms,
    )?;
    if r.cc == CC_SUCCESS { Ok(()) } else { Err(cc_to_err(r.cc)) }
}

// ------------------------------------------------------------ HID kurulumu

fn setup_hid_iface(
    ctrl_id: usize,
    slot_id: u8,
    speed: u8,
    iface: &crate::xhci::IfaceInfo,
    report_desc_len: u16,
    ss_esit: &[(u8, u16)],
) {
    let Some(ep) = iface
        .endpoints
        .iter()
        .find(|e| e.ty == EpType::Interrupt && e.dir == EpDir::In)
        .copied()
    else {
        return;
    };

    // Rapor tanımlayıcısını oku (varsa, üst sınır 2048 bayt).
    let parsed_map = if (1..=2048).contains(&report_desc_len) {
        let mut rbuf = vec![0u8; usize::from(report_desc_len)];
        match ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hid_get_report_desc(iface.number, report_desc_len),
            Some(&mut rbuf),
            CTRL_TIMEOUT_MS,
        ) {
            Ok(n) if n > 0 => Some(parse_report_descriptor(&rbuf[..n])),
            _ => None,
        }
    } else {
        None
    };

    let is_boot_kbd = iface.subclass == 1 && iface.protocol == 1;
    // Boot kipinde tekerlek bildirilmez; tanımı okunabilen fare Rapor kipinde sürülür.
    let is_boot_mouse = iface.subclass == 1
        && iface.protocol == 2
        && !parsed_map.as_ref().is_some_and(|m| m.has_mouse());
    let is_combo = parsed_map
        .as_ref()
        .is_some_and(|m| m.has_keyboard() && m.has_mouse());

    // Tek işlevli önyükleme (boot) klavyelerde Boot Protocol yeğlenir;
    // bileşik (klavye+fare tek arayüzde) veya boot alt sınıfı olmayan aygıtlarda Rapor kipi kullanılır.
    let map = if (is_boot_kbd || is_boot_mouse) && !is_combo {
        let boot_ok = ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hid_set_protocol(iface.number, true),
            None,
            CTRL_TIMEOUT_MS,
        )
        .is_ok();
        let _ = ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hid_set_idle(iface.number, 0, 0),
            None,
            CTRL_TIMEOUT_MS,
        );
        if boot_ok {
            if is_boot_kbd { ReportMap::boot_keyboard() } else { ReportMap::boot_mouse() }
        } else if let Some(m) = parsed_map.filter(|m| m.has_any()) {
            m
        } else if is_boot_kbd {
            ReportMap::boot_keyboard()
        } else {
            ReportMap::boot_mouse()
        }
    } else {
        if iface.subclass == 1 {
            let _ = ctrl_xfer(
                ctrl_id,
                slot_id,
                setup_hid_set_protocol(iface.number, false),
                None,
                CTRL_TIMEOUT_MS,
            );
        }
        let _ = ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hid_set_idle(iface.number, 0, 0),
            None,
            CTRL_TIMEOUT_MS,
        );
        match parsed_map.filter(|m| m.has_any()) {
            Some(m) => m,
            None => return,
        }
    };

    // Kesme uç noktasını xHCI'de yapılandır (TRB uzunluğu tam wMaxPacketSize olmalı, yoksa 4 baytlık fare iki paket bekler).
    let buf_len = usize::from(ep.max_packet).clamp(1, 1024);
    let interval = xhci_interrupt_interval(speed, ep.interval);
    let max_esit = ss_esit
        .iter()
        .find(|&&(d, _)| d == ep.dci)
        .map(|&(_, b)| b)
        .unwrap_or_else(|| ep.max_packet.saturating_mul(u16::from(ep.max_burst) + 1));

    let prepared = with_ctrl(ctrl_id, |c| {
        let ac64 = c.ac64;
        let ctx = c.ctx;
        let slot = c.slot(slot_id)?;
        let ring = TxRing::new(ac64)?;
        let buf = alloc_dma(buf_len.max(64), 64, ac64)?;
        let ring_phys = ring.phys();

        ctx.clear_input(&c.input_ctx);
        ctx.set_input_ctrl(&c.input_ctx, 0, (1 << 0) | (1 << ep.dci));
        ctx.copy_slot_to_input(&slot.dev_ctx, &c.input_ctx, ep.dci);
        ctx.write_ep_ctx(
            &c.input_ctx,
            ep.dci,
            EP_TYPE_INTR_IN,
            ep.max_packet,
            ep.max_burst,
            interval,
            ring_phys,
            ep.max_packet.clamp(8, 64),
            max_esit,
        );
        fence(Ordering::Release);
        Some((c.input_ctx.phys(), ring, buf))
    })
    .flatten();

    let Some((in_phys, ring, buf)) = prepared else {
        return;
    };

    let Ok(r) = run_cmd(
        ctrl_id,
        in_phys,
        0,
        (TRB_CMD_CONFIG_EP << 10) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    ) else {
        return;
    };
    if r.cc != CC_SUCCESS {
        return;
    }

    let caps_on = CAPS_LED_ON.load(Ordering::Relaxed);
    let has_caps = map.has_keyboard() && map.caps_led.is_some();

    with_ctrl(ctrl_id, |c| {
        let idx = c.hid_eps.len();
        c.hid_eps.push(HidEp {
            slot_id,
            iface: iface.number,
            ep_addr: ep.addr,
            dci: ep.dci,
            ring,
            buf,
            buf_len,
            map,
            kbd_state: KbdState::new(),
            in_flight: false,
            needs_recovery: false,
            recovery_after: 0,
            err_count: 0,
        });
        c.arm_hid(idx);
    });

    if has_caps && caps_on {
        let mut led_buf = [0u8; 8];
        if let Some((rid, len)) = map.build_caps_led(true, &mut led_buf) {
            let _ = ctrl_xfer(
                ctrl_id,
                slot_id,
                setup_hid_set_report(iface.number, 2, rid, len as u16),
                Some(&mut led_buf[..len]),
                80,
            );
        }
    }

    arch::serial(&format!(
        "xhci: #{ctrl_id} yuva={slot_id} HID arayuz={} dci={} klavye={} fare={}\n",
        iface.number,
        ep.dci,
        u8::from(map.has_keyboard()),
        u8::from(map.has_mouse())
    ));
}

// ------------------------------------------------------------ Hub kurulumu ve alt portlar

fn setup_hub(
    ctrl_id: usize,
    slot_id: u8,
    route: SlotRoute,
    parsed: &ParsedConfig,
    deadline: Option<u64>,
) {
    let is_usb3 = route.speed >= SPEED_SUPER;
    if is_usb3 {
        let _ = ctrl_xfer(ctrl_id, slot_id, setup_hub_set_depth(route.depth), None, CTRL_TIMEOUT_MS);
    }

    let mut hdesc = [0u8; 16];
    let got = match ctrl_xfer(
        ctrl_id,
        slot_id,
        setup_hub_get_desc(is_usb3, hdesc.len() as u16),
        Some(&mut hdesc),
        CTRL_TIMEOUT_MS,
    ) {
        Ok(n) if n >= 7 => n,
        _ => return,
    };
    let _ = got;
    let num_ports = hdesc[2].min(MAX_HUB_PORTS as u8);
    if num_ports == 0 {
        return;
    }
    let hub_chars = u16::from_le_bytes([hdesc[3], hdesc[4]]);
    let ttt = if route.speed == SPEED_HIGH { ((hub_chars >> 5) & 3) as u8 } else { 0 };
    let pwr_delay_ms = (u64::from(hdesc[5]) * 2).clamp(20, 100);

    // Hub durum değişikliği kesme uç noktasını bul (varsa).
    let hub_ep = parsed
        .interfaces
        .iter()
        .find(|i| i.class == CLASS_HUB)
        .or_else(|| parsed.interfaces.first())
        .and_then(|i| {
            i.endpoints
                .iter()
                .find(|e| e.ty == EpType::Interrupt && e.dir == EpDir::In)
                .copied()
        });

    // xHCI 1.2 §4.6.6: Hub / Number of Ports / TTT alanları Configure Endpoint ile güncellenir.
    let prepared = with_ctrl(ctrl_id, |c| {
        let ac64 = c.ac64;
        let ctx = c.ctx;
        let slot = c.slot(slot_id)?;
        let (add_flags, max_dci, ring, buf, intr_len) = if let Some(ep) = hub_ep {
            let ring = TxRing::new(ac64)?;
            let ilen = usize::from(ep.max_packet).clamp(1, 16);
            let buf = alloc_dma(64, 64, ac64)?;
            ((1u32 << 0) | (1u32 << ep.dci), ep.dci, Some(ring), Some(buf), ilen)
        } else {
            (1u32 << 0, 1u8, None, None, 0usize)
        };

        ctx.clear_input(&c.input_ctx);
        ctx.set_input_ctrl(&c.input_ctx, 0, add_flags);
        ctx.copy_slot_to_input(&slot.dev_ctx, &c.input_ctx, max_dci);
        ctx.mark_slot_hub(&c.input_ctx, num_ports, false, ttt);
        if let (Some(ep), Some(r)) = (hub_ep, ring.as_ref()) {
            let interval = xhci_interrupt_interval(route.speed, ep.interval);
            let max_esit = parsed
                .ss_esit_bytes
                .iter()
                .find(|&&(d, _)| d == ep.dci)
                .map(|&(_, b)| b)
                .unwrap_or_else(|| ep.max_packet.saturating_mul(u16::from(ep.max_burst) + 1));
            ctx.write_ep_ctx(
                &c.input_ctx,
                ep.dci,
                EP_TYPE_INTR_IN,
                ep.max_packet,
                ep.max_burst,
                interval,
                r.phys(),
                ep.max_packet.clamp(1, 16),
                max_esit,
            );
        }
        fence(Ordering::Release);
        Some((c.input_ctx.phys(), ring, buf, intr_len))
    })
    .flatten();

    let Some((in_phys, ring, buf, intr_len)) = prepared else {
        return;
    };
    let Ok(r) = run_cmd(
        ctrl_id,
        in_phys,
        0,
        (TRB_CMD_CONFIG_EP << 10) | (u32::from(slot_id) << 24),
        CMD_TIMEOUT_MS,
    ) else {
        return;
    };
    if r.cc != CC_SUCCESS {
        return;
    }

    // Tüm hub portlarına güç ver.
    for p in 1..=num_ports {
        let _ = ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hub_set_port_feature(p, HUB_FEAT_PORT_POWER),
            None,
            CTRL_TIMEOUT_MS,
        );
    }

    let now = arch::ticks();
    let mut port_phase = [PortPhase::Idle; MAX_HUB_PORTS];
    if deadline.is_none() && route.depth < MAX_HUB_DEPTH {
        // Çalışma zamanında sıcak takılan hub: ekranı dondurmadan asenkron güç beklemesi.
        for ph in port_phase.iter_mut().take(usize::from(num_ports)) {
            *ph = PortPhase::PowerWait { until: now.wrapping_add(pwr_delay_ms) };
        }
    }

    let (ep_addr, dci) = hub_ep.map(|e| (e.addr, e.dci)).unwrap_or((0, 0));
    with_ctrl(ctrl_id, |c| {
        let idx = c.hubs.len();
        c.hubs.push(HubState {
            slot_id,
            route,
            is_usb3,
            num_ports,
            ep_addr,
            dci,
            intr_ring: ring,
            intr_buf: buf,
            intr_len,
            in_flight: false,
            status_changed: false,
            needs_recovery: false,
            recovery_after: 0,
            err_count: 0,
            next_poll_at: now.wrapping_add(500),
            port_slots: [0; MAX_HUB_PORTS],
            port_phase,
            port_fails: [0; MAX_HUB_PORTS],
        });
        c.arm_hub(idx);
    });

    arch::serial(&format!(
        "xhci: #{ctrl_id} yuva={slot_id} HUB usb{} port={} derinlik={}\n",
        if is_usb3 { 3 } else { 2 },
        num_ports,
        route.depth
    ));

    // Açılış sırasında (`init()`) alt portları hemen tara (derinlik < 5).
    if let Some(dl) = deadline
        && route.depth < MAX_HUB_DEPTH
    {
        wait_ms(dl.saturating_sub(arch::ticks()).min(pwr_delay_ms));
        init_hub_ports(ctrl_id, slot_id, route, is_usb3, num_ports, dl);
    }
}

fn init_hub_ports(
    ctrl_id: usize,
    hub_slot: u8,
    hub_route: SlotRoute,
    is_usb3: bool,
    num_ports: u8,
    deadline: u64,
) {
    let mut connected = [false; MAX_HUB_PORTS];
    let mut need_reset = [false; MAX_HUB_PORTS];
    let mut any_reset = false;

    for p in 1..=num_ports {
        if arch::ticks() >= deadline {
            return;
        }
        let Some((st, chg)) = hub_get_port_status(ctrl_id, hub_slot, p) else {
            continue;
        };
        hub_clear_changes(ctrl_id, hub_slot, p, chg, is_usb3);
        if (st & HUB_PORT_CONNECTION) == 0 {
            continue;
        }
        connected[usize::from(p - 1)] = true;
        if !(is_usb3 && (st & HUB_PORT_ENABLE) != 0) {
            if ctrl_xfer(
                ctrl_id,
                hub_slot,
                setup_hub_set_port_feature(p, HUB_FEAT_PORT_RESET),
                None,
                CTRL_TIMEOUT_MS,
            )
            .is_ok()
            {
                need_reset[usize::from(p - 1)] = true;
                any_reset = true;
            }
        }
    }

    if any_reset {
        wait_ms(deadline.saturating_sub(arch::ticks()).min(50));
    }

    for p in 1..=num_ports {
        if arch::ticks() >= deadline {
            break;
        }
        if !connected[usize::from(p - 1)] {
            continue;
        }
        let mut st_chg = hub_get_port_status(ctrl_id, hub_slot, p);
        if need_reset[usize::from(p - 1)] {
            let mut to = Timeout::new(deadline.saturating_sub(arch::ticks()).min(50));
            while let Some((st, _)) = st_chg
                && (st & HUB_PORT_RESET) != 0
                && !to.expired()
            {
                wait_ms(5);
                st_chg = hub_get_port_status(ctrl_id, hub_slot, p);
            }
        }
        let Some((st, chg)) = st_chg else {
            continue;
        };
        hub_clear_changes(ctrl_id, hub_slot, p, chg, is_usb3);
        if (st & HUB_PORT_CONNECTION) == 0 || (st & HUB_PORT_ENABLE) == 0 {
            continue;
        }
        if need_reset[usize::from(p - 1)] {
            wait_ms(deadline.saturating_sub(arch::ticks()).min(10));
        }
        let child_speed = hub_port_speed(st, is_usb3);
        let child_route = hub_route.child(hub_slot, p, child_speed);
        if let Some(child_slot) = enumerate_device(ctrl_id, child_route, Some(deadline))
        {
            with_ctrl(ctrl_id, |c| {
                if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                    h.port_slots[usize::from(p - 1)] = child_slot;
                }
            });
        }
    }
}

fn hub_get_port_status(ctrl_id: usize, hub_slot: u8, port: u8) -> Option<(u16, u16)> {
    let mut b = [0u8; 4];
    ctrl_xfer(ctrl_id, hub_slot, setup_hub_port_status(port), Some(&mut b), 150).ok()?;
    Some((u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]])))
}

fn hub_clear_changes(ctrl_id: usize, hub_slot: u8, port: u8, chg: u16, is_usb3: bool) {
    let flags: &[(u16, u16)] = if is_usb3 {
        &[
            (HUB_CHG_CONNECTION, HUB_FEAT_C_PORT_CONNECTION),
            (HUB_CHG_OVER_CURRENT, HUB_FEAT_C_PORT_OVER_CURRENT),
            (HUB_CHG_RESET, HUB_FEAT_C_PORT_RESET),
            (HUB_CHG_BH_RESET, HUB_FEAT_C_BH_PORT_RESET),
            (HUB_CHG_LINK_STATE, HUB_FEAT_C_PORT_LINK_STATE),
            (HUB_CHG_CONFIG_ERROR, HUB_FEAT_C_PORT_CONFIG_ERROR),
        ]
    } else {
        &[
            (HUB_CHG_CONNECTION, HUB_FEAT_C_PORT_CONNECTION),
            (HUB_CHG_ENABLE, HUB_FEAT_C_PORT_ENABLE),
            (HUB_CHG_OVER_CURRENT, HUB_FEAT_C_PORT_OVER_CURRENT),
            (HUB_CHG_RESET, HUB_FEAT_C_PORT_RESET),
        ]
    };
    for &(mask, feat) in flags {
        if (chg & mask) != 0 {
            let _ = ctrl_xfer(
                ctrl_id,
                hub_slot,
                setup_hub_clear_port_feature(port, feat),
                None,
                100,
            );
        }
    }
}

fn hub_port_speed(port_status: u16, is_usb3: bool) -> u8 {
    if is_usb3 {
        SPEED_SUPER
    } else if (port_status & HUB_PORT_LOW_SPEED) != 0 {
        SPEED_LOW
    } else if (port_status & HUB_PORT_HIGH_SPEED) != 0 {
        SPEED_HIGH
    } else {
        SPEED_FULL
    }
}

// ------------------------------------------------------------ Aygıt sökme (Unplug)

/// Bir yuvayı (hub ise alt aygıtlarıyla birlikte) temizler; basılı klavye tuşlarını bıraktırır.
pub fn teardown_slot(ctrl_id: usize, slot_id: u8) {
    if slot_id == 0 {
        return;
    }

    // 1. Önce alt hub aygıtlarını topla ve özyinelemeli olarak sök.
    let children: Vec<u8> = with_ctrl(ctrl_id, |c| {
        let mut out = Vec::new();
        if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == slot_id) {
            for s in &mut h.port_slots {
                if *s != 0 {
                    out.push(*s);
                    *s = 0;
                }
            }
        }
        out
    })
    .unwrap_or_default();
    for child in children {
        teardown_slot(ctrl_id, child);
    }

    // 2. Bu yuvanın HID ve Hub kayıtlarını çıkar, basılı tuşları `on_tick` için bırakma maskesine ekle.
    let removed_hid = with_ctrl(ctrl_id, |c| {
        let mut hid_out = Vec::new();
        let mut i = 0;
        while i < c.hid_eps.len() {
            if c.hid_eps[i].slot_id == slot_id {
                let mut ep = c.hid_eps.swap_remove(i);
                let mask = ep.kbd_state.take_down_mask();
                or_mask(&mut c.pending_key_releases, mask);
                hid_out.push(ep);
            } else {
                i += 1;
            }
        }
        let hub_out = c
            .hubs
            .iter()
            .position(|h| h.slot_id == slot_id)
            .map(|p| c.hubs.swap_remove(p));
        (hid_out, hub_out)
    });

    // 3. Donanımda yuvayı kapat (Disable Slot tüm uç noktaları durdurur).
    let disabled = matches!(
        run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_DISABLE_SLOT << 10) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        ),
        Ok(r) if r.cc == CC_SUCCESS
    );

    // 4. DCBAA girdisini sıfırla ve DMA tamponlarını bırak (Disable başarısızsa sızdır).
    let slot_entry = with_ctrl(ctrl_id, |c| {
        c.set_dcbaa(slot_id, 0);
        for s in &mut c.root_slots {
            if *s == slot_id {
                *s = 0;
            }
        }
        c.slots.get_mut(usize::from(slot_id)).and_then(Option::take)
    })
    .flatten();

    if !disabled {
        if let Some((hids, hub)) = removed_hid {
            for ep in hids {
                ep.ring.leak();
                ep.buf.leak();
            }
            if let Some(h) = hub {
                if let Some(r) = h.intr_ring {
                    r.leak();
                }
                if let Some(b) = h.intr_buf {
                    b.leak();
                }
            }
        }
        if let Some(s) = slot_entry {
            s.dev_ctx.leak();
            s.ep0_ring.leak();
            for bep in s.bulk_eps {
                bep.ring.leak();
            }
        }
    }

    arch::serial(&format!("xhci: #{ctrl_id} yuva={slot_id} cikarildi\n"));
}

// ------------------------------------------------------------ Ana görev tick(): hot-plug, LED, kurtarma

/// Ana görevden sık çağrılır: her çağrıda kısa, ekranı dondurmayan adımlar atar.
pub fn service_controller(ctrl_id: usize) {
    let now = arch::ticks();

    // 1. Ölü denetleyici kontrolü.
    let dead = with_ctrl(ctrl_id, |c| c.dead).unwrap_or(true);
    if dead {
        return;
    }

    // 2. Kök port sıcak takma / çıkarma.
    service_root_ports(ctrl_id, now);

    // 3. Hub port sıcak takma / çıkarma.
    service_hubs(ctrl_id, now);

    // 4. HID ve Hub kesme uç noktalarında STALL / hata kurtarma.
    service_recoveries(ctrl_id, now);
}

fn service_root_ports(ctrl_id: usize, now: u64) {
    let scan_needed = with_ctrl(ctrl_id, |c| {
        if c.port_change_pending {
            c.port_change_pending = false;
            c.next_root_scan = now.wrapping_add(250);
            true
        } else if now.wrapping_sub(c.next_root_scan) < (u64::MAX / 2) {
            c.next_root_scan = now.wrapping_add(250);
            true
        } else {
            false
        }
    })
    .unwrap_or(false);

    let Some(max_ports) = with_ctrl(ctrl_id, |c| c.max_ports) else {
        return;
    };

    // Değişiklikleri tara (çıkarılanları sök, yeni takılanları Debounce'a al).
    if scan_needed {
        let mut to_unplug: Vec<u8> = Vec::new();
        with_ctrl(ctrl_id, |c| {
            for p in 1..=max_ports {
                let i = usize::from(p - 1);
                let v = c.read_portsc(p);
                let ccs = (v & PORTSC_CCS) != 0;
                let ped = (v & PORTSC_PED) != 0;
                let chg = v & PORTSC_CHANGE_BITS;

                if chg != 0 && c.root_phase[i] == PortPhase::Idle {
                    c.write_portsc(p, (v & PORTSC_PRESERVE) | chg);
                }

                if !ccs {
                    if c.root_slots[i] != 0 {
                        to_unplug.push(c.root_slots[i]);
                        c.root_slots[i] = 0;
                    }
                    c.root_phase[i] = PortPhase::Idle;
                    c.root_fails[i] = 0;
                } else if c.root_slots[i] == 0
                    && c.root_phase[i] == PortPhase::Idle
                    && c.root_fails[i] < MAX_PORT_FAILS
                {
                    if c.is_usb3_port[i] && ped {
                        c.root_phase[i] = PortPhase::Recovery { until: now.wrapping_add(10) };
                    } else {
                        c.root_phase[i] = PortPhase::Debounce { until: now.wrapping_add(100) };
                    }
                } else if c.root_slots[i] != 0 && (chg & PORTSC_CSC) != 0 {
                    // Kısa süreli çıkar-tak olduysa eski yuvayı sök, yeniden tanı.
                    to_unplug.push(c.root_slots[i]);
                    c.root_slots[i] = 0;
                    c.root_phase[i] = PortPhase::Debounce { until: now.wrapping_add(100) };
                }
            }
        });
        for s in to_unplug {
            teardown_slot(ctrl_id, s);
        }
    }

    // Süresi dolan en çok BİR kök port adımını ilerlet (ekranı dondurmamak için).
    let action = with_ctrl(ctrl_id, |c| {
        for p in 1..=max_ports {
            let i = usize::from(p - 1);
            match c.root_phase[i] {
                PortPhase::Idle | PortPhase::PowerWait { .. } => {}
                PortPhase::Debounce { until } if now.wrapping_sub(until) < (u64::MAX / 2) => {
                    let v = c.read_portsc(p);
                    if (v & PORTSC_CCS) == 0 {
                        c.root_phase[i] = PortPhase::Idle;
                        return None;
                    }
                    let is_usb3 = c.is_usb3_port[i];
                    if is_usb3 && (v & PORTSC_PED) != 0 {
                        c.root_phase[i] = PortPhase::Recovery { until: now.wrapping_add(10) };
                    } else if is_usb3 {
                        let pls = (v & PORTSC_PLS_MASK) >> PORTSC_PLS_SHIFT;
                        if pls == PLS_INACTIVE || pls == PLS_COMPLIANCE {
                            c.write_portsc(p, (v & PORTSC_PRESERVE) | PORTSC_WPR);
                        }
                        c.root_phase[i] = PortPhase::Resetting {
                            until: now.wrapping_add(120),
                            is_usb3: true,
                            retries: 0,
                        };
                    } else {
                        c.write_portsc(p, (v & PORTSC_PRESERVE) | PORTSC_PR);
                        c.root_phase[i] = PortPhase::Resetting {
                            until: now.wrapping_add(55),
                            is_usb3: false,
                            retries: 0,
                        };
                    }
                    return None;
                }
                PortPhase::Resetting { until, is_usb3, retries }
                    if now.wrapping_sub(until) < (u64::MAX / 2) =>
                {
                    let v = c.read_portsc(p);
                    if !is_usb3 && (v & PORTSC_PR) != 0 {
                        if retries < 5 {
                            c.root_phase[i] = PortPhase::Resetting {
                                until: now.wrapping_add(20),
                                is_usb3: false,
                                retries: retries + 1,
                            };
                        } else {
                            c.root_phase[i] = PortPhase::Idle;
                        }
                        return None;
                    }
                    let chg = v & PORTSC_CHANGE_BITS;
                    if chg != 0 {
                        c.write_portsc(p, (v & PORTSC_PRESERVE) | chg);
                    }
                    if (v & PORTSC_CCS) != 0 && (v & PORTSC_PED) != 0 {
                        c.root_phase[i] = PortPhase::Recovery { until: now.wrapping_add(10) };
                    } else {
                        c.root_phase[i] = PortPhase::Idle;
                    }
                    return None;
                }
                PortPhase::Recovery { until } if now.wrapping_sub(until) < (u64::MAX / 2) => {
                    c.root_phase[i] = PortPhase::Idle;
                    let v = c.read_portsc(p);
                    if (v & PORTSC_CCS) != 0 && (v & PORTSC_PED) != 0 {
                        let spd = ((v & PORTSC_SPEED_MASK) >> PORTSC_SPEED_SHIFT) as u8;
                        if spd != 0 {
                            return Some((p, spd));
                        }
                    }
                    return None;
                }
                _ => {}
            }
        }
        None
    })
    .flatten();

    if let Some((port, speed)) = action {
        let route = SlotRoute::root(port, speed);
        if let Some(slot_id) = enumerate_device(ctrl_id, route, None) {
            with_ctrl(ctrl_id, |c| {
                c.root_slots[usize::from(port - 1)] = slot_id;
            });
        } else {
            with_ctrl(ctrl_id, |c| c.root_fails[usize::from(port - 1)] += 1);
        }
    }
}

fn service_hubs(ctrl_id: usize, now: u64) {
    // 1. Durum değişikliği bildiren ya da periyodik yoklama zamanı gelen ilk hub'ı işle.
    let hub_check = with_ctrl(ctrl_id, |c| {
        for (idx, h) in c.hubs.iter_mut().enumerate() {
            if h.route.depth >= MAX_HUB_DEPTH {
                continue;
            }
            let due = h.status_changed || now.wrapping_sub(h.next_poll_at) < (u64::MAX / 2);
            if due {
                let from_irq = h.status_changed;
                h.status_changed = false;
                h.next_poll_at = now.wrapping_add(500);
                let mut bitmap = 0u32;
                if from_irq && let Some(buf) = h.intr_buf.as_ref() {
                    fence(Ordering::Acquire);
                    let len = h.intr_len.min(4);
                    for i in 0..len {
                        bitmap |= u32::from(unsafe { buf.ptr.add(i).read_volatile() }) << (i * 8);
                    }
                }
                let info = (idx, h.slot_id, h.num_ports, h.is_usb3, bitmap);
                c.arm_hub(idx);
                return Some(info);
            }
        }
        None
    })
    .flatten();

    if let Some((_, hub_slot, num_ports, is_usb3, bitmap)) = hub_check {
        for p in 1..=num_ports {
            // Kesmeden bitmap geldiyse yalnız değişen portları sor; periyodik taramada hepsini sor.
            if bitmap != 0 && (bitmap & (1u32 << p)) == 0 {
                continue;
            }
            let Some((st, chg)) = hub_get_port_status(ctrl_id, hub_slot, p) else {
                continue;
            };
            if chg != 0 {
                hub_clear_changes(ctrl_id, hub_slot, p, chg, is_usb3);
            }
            let mut unplug_slot = 0u8;
            with_ctrl(ctrl_id, |c| {
                let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) else {
                    return;
                };
                let i = usize::from(p - 1);
                if (st & HUB_PORT_CONNECTION) == 0 {
                    if h.port_slots[i] != 0 {
                        unplug_slot = h.port_slots[i];
                        h.port_slots[i] = 0;
                    }
                    h.port_phase[i] = PortPhase::Idle;
                    h.port_fails[i] = 0;
                } else if h.port_slots[i] == 0
                    && h.port_phase[i] == PortPhase::Idle
                    && h.port_fails[i] < MAX_PORT_FAILS
                {
                    if is_usb3 && (st & HUB_PORT_ENABLE) != 0 {
                        h.port_phase[i] = PortPhase::Recovery { until: now.wrapping_add(10) };
                    } else {
                        h.port_phase[i] = PortPhase::Debounce { until: now.wrapping_add(100) };
                    }
                } else if h.port_slots[i] != 0 && (chg & HUB_CHG_CONNECTION) != 0 {
                    unplug_slot = h.port_slots[i];
                    h.port_slots[i] = 0;
                    h.port_phase[i] = PortPhase::Debounce { until: now.wrapping_add(100) };
                }
            });
            if unplug_slot != 0 {
                teardown_slot(ctrl_id, unplug_slot);
            }
        }
    }

    // 2. Süresi dolan en çok BİR hub port adımını ilerlet.
    enum HubStep {
        CheckPower(u8, u8, bool),
        IssueReset(u8, u8),
        FinishReset(u8, u8, bool, u8),
        Enumerate(u8, SlotRoute, u8, bool),
    }

    let step = with_ctrl(ctrl_id, |c| {
        for h in &mut c.hubs {
            if h.route.depth >= MAX_HUB_DEPTH {
                continue;
            }
            for p in 1..=h.num_ports {
                let i = usize::from(p - 1);
                match h.port_phase[i] {
                    PortPhase::Idle => {}
                    PortPhase::PowerWait { until } if now.wrapping_sub(until) < (u64::MAX / 2) => {
                        h.port_phase[i] = PortPhase::Idle;
                        return Some(HubStep::CheckPower(h.slot_id, p, h.is_usb3));
                    }
                    PortPhase::Debounce { until } if now.wrapping_sub(until) < (u64::MAX / 2) => {
                        h.port_phase[i] = PortPhase::Resetting {
                            until: now.wrapping_add(50),
                            is_usb3: h.is_usb3,
                            retries: 0,
                        };
                        return Some(HubStep::IssueReset(h.slot_id, p));
                    }
                    PortPhase::Resetting { until, is_usb3, retries }
                        if now.wrapping_sub(until) < (u64::MAX / 2) =>
                    {
                        h.port_phase[i] = PortPhase::Idle;
                        return Some(HubStep::FinishReset(h.slot_id, p, is_usb3, retries));
                    }
                    PortPhase::Recovery { until } if now.wrapping_sub(until) < (u64::MAX / 2) => {
                        h.port_phase[i] = PortPhase::Idle;
                        return Some(HubStep::Enumerate(h.slot_id, h.route, p, h.is_usb3));
                    }
                    _ => {}
                }
            }
        }
        None
    })
    .flatten();

    match step {
        Some(HubStep::CheckPower(hub_slot, p, is_usb3)) => {
            if let Some((st, chg)) = hub_get_port_status(ctrl_id, hub_slot, p) {
                if chg != 0 {
                    hub_clear_changes(ctrl_id, hub_slot, p, chg, is_usb3);
                }
                if (st & HUB_PORT_CONNECTION) != 0 {
                    with_ctrl(ctrl_id, |c| {
                        if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                            h.port_phase[usize::from(p - 1)] = if is_usb3 && (st & HUB_PORT_ENABLE) != 0
                            {
                                PortPhase::Recovery { until: now.wrapping_add(10) }
                            } else {
                                PortPhase::Debounce { until: now.wrapping_add(20) }
                            };
                        }
                    });
                }
            }
        }
        Some(HubStep::IssueReset(hub_slot, p)) => {
            let ok = hub_get_port_status(ctrl_id, hub_slot, p)
                .is_some_and(|(st, _)| (st & HUB_PORT_CONNECTION) != 0)
                && ctrl_xfer(
                    ctrl_id,
                    hub_slot,
                    setup_hub_set_port_feature(p, HUB_FEAT_PORT_RESET),
                    None,
                    150,
                )
                .is_ok();
            if !ok {
                with_ctrl(ctrl_id, |c| {
                    if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                        h.port_phase[usize::from(p - 1)] = PortPhase::Idle;
                    }
                });
            }
        }
        Some(HubStep::FinishReset(hub_slot, p, is_usb3, retries)) => {
            if let Some((st, chg)) = hub_get_port_status(ctrl_id, hub_slot, p) {
                if (st & HUB_PORT_RESET) != 0 && retries < 5 {
                    with_ctrl(ctrl_id, |c| {
                        if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                            h.port_phase[usize::from(p - 1)] = PortPhase::Resetting {
                                until: now.wrapping_add(20),
                                is_usb3,
                                retries: retries + 1,
                            };
                        }
                    });
                    return;
                }
                if chg != 0 {
                    hub_clear_changes(ctrl_id, hub_slot, p, chg, is_usb3);
                }
                if (st & HUB_PORT_CONNECTION) != 0 && (st & HUB_PORT_ENABLE) != 0 {
                    with_ctrl(ctrl_id, |c| {
                        if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                            h.port_phase[usize::from(p - 1)] =
                                PortPhase::Recovery { until: now.wrapping_add(10) };
                        }
                    });
                }
            }
        }
        Some(HubStep::Enumerate(hub_slot, hub_route, p, is_usb3)) => {
            if let Some((st, _)) = hub_get_port_status(ctrl_id, hub_slot, p)
                && (st & HUB_PORT_CONNECTION) != 0
                && (st & HUB_PORT_ENABLE) != 0
            {
                let spd = hub_port_speed(st, is_usb3);
                let child_route = hub_route.child(hub_slot, p, spd);
                let child_slot = enumerate_device(ctrl_id, child_route, None);
                with_ctrl(ctrl_id, |c| {
                    if let Some(h) = c.hubs.iter_mut().find(|h| h.slot_id == hub_slot) {
                        match child_slot {
                            Some(s) => h.port_slots[usize::from(p - 1)] = s,
                            None => h.port_fails[usize::from(p - 1)] += 1,
                        }
                    }
                });
            }
        }
        None => {}
    }
}

fn service_recoveries(ctrl_id: usize, now: u64) {
    // 1. HID uç noktası STALL / hata kurtarma (en çok bir tane / çağrı).
    let hid_target = with_ctrl(ctrl_id, |c| {
        for ep in &mut c.hid_eps {
            if ep.needs_recovery && now.wrapping_sub(ep.recovery_after) < (u64::MAX / 2) {
                if ep.err_count >= 5 {
                    continue;
                }
                ep.err_count += 1;
                return Some((ep.slot_id, ep.dci, ep.ep_addr));
            }
        }
        None
    })
    .flatten();

    if let Some((slot_id, dci, ep_addr)) = hid_target {
        recover_intr_ep(ctrl_id, slot_id, dci, ep_addr, true);
    }

    // 2. Hub kesme uç noktası kurtarma.
    let hub_target = with_ctrl(ctrl_id, |c| {
        for h in &mut c.hubs {
            if h.needs_recovery
                && h.dci != 0
                && now.wrapping_sub(h.recovery_after) < (u64::MAX / 2)
            {
                if h.err_count >= 5 {
                    continue;
                }
                h.err_count += 1;
                return Some((h.slot_id, h.dci, h.ep_addr));
            }
        }
        None
    })
    .flatten();

    if let Some((slot_id, dci, ep_addr)) = hub_target {
        recover_intr_ep(ctrl_id, slot_id, dci, ep_addr, false);
    }
}

fn recover_intr_ep(ctrl_id: usize, slot_id: u8, dci: u8, ep_addr: u8, is_hid: bool) {
    let ep_state = with_ctrl(ctrl_id, |c| {
        c.slot(slot_id).map(|s| c.ctx.read_ep_state(&s.dev_ctx, dci))
    })
    .flatten();
    let Some(state) = ep_state else {
        return;
    };

    if state == 2 {
        let _ = run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_RESET_EP << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        );
    } else if state == 1 {
        let _ = run_cmd(
            ctrl_id,
            0,
            0,
            (TRB_CMD_STOP_EP << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        );
    }
    let _ = ctrl_xfer(ctrl_id, slot_id, setup_clear_ep_halt(ep_addr), None, 150);

    let deq = with_ctrl(ctrl_id, |c| {
        if is_hid {
            c.hid_eps
                .iter()
                .find(|e| e.slot_id == slot_id && e.dci == dci)
                .map(|e| e.ring.deq_ptr_with_cycle())
        } else {
            c.hubs
                .iter()
                .find(|h| h.slot_id == slot_id && h.dci == dci)
                .and_then(|h| h.intr_ring.as_ref())
                .map(|r| r.deq_ptr_with_cycle())
        }
    })
    .flatten();
    if let Some(deq) = deq {
        let _ = run_cmd(
            ctrl_id,
            deq,
            0,
            (TRB_CMD_SET_TR_DEQ << 10) | (u32::from(dci) << 16) | (u32::from(slot_id) << 24),
            CMD_TIMEOUT_MS,
        );
    }

    with_ctrl(ctrl_id, |c| {
        if is_hid {
            if let Some(idx) = c.hid_eps.iter().position(|e| e.slot_id == slot_id && e.dci == dci) {
                c.hid_eps[idx].needs_recovery = false;
                c.arm_hid(idx);
            }
        } else if let Some(idx) = c.hubs.iter().position(|h| h.slot_id == slot_id && h.dci == dci) {
            c.hubs[idx].needs_recovery = false;
            c.arm_hub(idx);
        }
    });
}

/// Tüm bağlı USB klavyelerin Caps Lock LED'ini günceller.
pub fn sync_caps_leds(ctrl_id: usize, on: bool) {
    let targets: Vec<(u8, u8, u8, [u8; 8], usize)> = with_ctrl(ctrl_id, |c| {
        let mut out = Vec::new();
        for ep in &c.hid_eps {
            if ep.map.has_keyboard() {
                let mut buf = [0u8; 8];
                if let Some((rid, len)) = ep.map.build_caps_led(on, &mut buf) {
                    out.push((ep.slot_id, ep.iface, rid, buf, len));
                }
            }
        }
        out
    })
    .unwrap_or_default();

    for (slot_id, iface, rid, mut buf, len) in targets {
        let _ = ctrl_xfer(
            ctrl_id,
            slot_id,
            setup_hid_set_report(iface, 2, rid, len as u16),
            Some(&mut buf[..len]),
            50,
        );
    }
}
