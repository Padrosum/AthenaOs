//! USB 2.0 / 3.x standart, HID ve Hub tanımlayıcı çözümleme ve SETUP paketleri.

use super::ctx::ep_dci;
use crate::xhci::{EpDir, EpInfo, EpType, IfaceInfo};
use alloc::vec::Vec;

pub const DESC_DEVICE: u8 = 1;
pub const DESC_CONFIG: u8 = 2;
pub const DESC_INTERFACE: u8 = 4;
pub const DESC_ENDPOINT: u8 = 5;
pub const DESC_HID: u8 = 0x21;
pub const DESC_HID_REPORT: u8 = 0x22;
pub const DESC_HUB2: u8 = 0x29;
pub const DESC_HUB3: u8 = 0x2A;
pub const DESC_SS_EP_COMP: u8 = 0x30;

pub const CLASS_HID: u8 = 0x03;
pub const CLASS_HUB: u8 = 0x09;

// Hub port özellikleri
pub const HUB_FEAT_PORT_RESET: u16 = 4;
pub const HUB_FEAT_PORT_POWER: u16 = 8;
pub const HUB_FEAT_C_PORT_CONNECTION: u16 = 16;
pub const HUB_FEAT_C_PORT_ENABLE: u16 = 17;
pub const HUB_FEAT_C_PORT_OVER_CURRENT: u16 = 19;
pub const HUB_FEAT_C_PORT_RESET: u16 = 20;
pub const HUB_FEAT_C_PORT_LINK_STATE: u16 = 25;
pub const HUB_FEAT_C_PORT_CONFIG_ERROR: u16 = 26;
pub const HUB_FEAT_C_BH_PORT_RESET: u16 = 29;

pub const HUB_PORT_CONNECTION: u16 = 1 << 0;
pub const HUB_PORT_ENABLE: u16 = 1 << 1;
pub const HUB_PORT_RESET: u16 = 1 << 4;
pub const HUB_PORT_LOW_SPEED: u16 = 1 << 9;
pub const HUB_PORT_HIGH_SPEED: u16 = 1 << 10;

pub const HUB_CHG_CONNECTION: u16 = 1 << 0;
pub const HUB_CHG_ENABLE: u16 = 1 << 1;
pub const HUB_CHG_OVER_CURRENT: u16 = 1 << 3;
pub const HUB_CHG_RESET: u16 = 1 << 4;
pub const HUB_CHG_BH_RESET: u16 = 1 << 5;
pub const HUB_CHG_LINK_STATE: u16 = 1 << 6;
pub const HUB_CHG_CONFIG_ERROR: u16 = 1 << 7;

#[inline]
pub const fn setup_pkt(bm_req: u8, b_req: u8, w_val: u16, w_idx: u16, w_len: u16) -> [u8; 8] {
    let v = w_val.to_le_bytes();
    let i = w_idx.to_le_bytes();
    let l = w_len.to_le_bytes();
    [bm_req, b_req, v[0], v[1], i[0], i[1], l[0], l[1]]
}

pub const fn setup_get_desc(desc_type: u8, desc_idx: u8, lang_or_iface: u16, len: u16) -> [u8; 8] {
    setup_pkt(0x80, 0x06, ((desc_type as u16) << 8) | (desc_idx as u16), lang_or_iface, len)
}

pub const fn setup_set_config(cfg_val: u8) -> [u8; 8] {
    setup_pkt(0x00, 0x09, cfg_val as u16, 0, 0)
}

pub const fn setup_clear_ep_halt(ep_addr: u8) -> [u8; 8] {
    setup_pkt(0x02, 0x01, 0, ep_addr as u16, 0)
}

pub const fn setup_hid_get_report_desc(iface: u8, len: u16) -> [u8; 8] {
    setup_pkt(0x81, 0x06, (DESC_HID_REPORT as u16) << 8, iface as u16, len)
}

pub const fn setup_hid_set_protocol(iface: u8, boot: bool) -> [u8; 8] {
    setup_pkt(0x21, 0x0B, if boot { 0 } else { 1 }, iface as u16, 0)
}

pub const fn setup_hid_set_idle(iface: u8, duration: u8, report_id: u8) -> [u8; 8] {
    setup_pkt(0x21, 0x0A, ((duration as u16) << 8) | (report_id as u16), iface as u16, 0)
}

pub const fn setup_hid_set_report(iface: u8, report_type: u8, report_id: u8, len: u16) -> [u8; 8] {
    setup_pkt(0x21, 0x09, ((report_type as u16) << 8) | (report_id as u16), iface as u16, len)
}

pub const fn setup_hub_get_desc(usb3: bool, len: u16) -> [u8; 8] {
    let dt = if usb3 { DESC_HUB3 } else { DESC_HUB2 };
    setup_pkt(0xA0, 0x06, (dt as u16) << 8, 0, len)
}

pub const fn setup_hub_set_depth(depth: u8) -> [u8; 8] {
    setup_pkt(0x20, 0x0C, depth as u16, 0, 0)
}

pub const fn setup_hub_port_status(port: u8) -> [u8; 8] {
    setup_pkt(0xA3, 0x00, 0, port as u16, 4)
}

pub const fn setup_hub_set_port_feature(port: u8, feat: u16) -> [u8; 8] {
    setup_pkt(0x23, 0x03, feat, port as u16, 0)
}

pub const fn setup_hub_clear_port_feature(port: u8, feat: u16) -> [u8; 8] {
    setup_pkt(0x23, 0x01, feat, port as u16, 0)
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceDesc {
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    pub vendor: u16,
    pub product: u16,
}

impl DeviceDesc {
    pub fn parse(buf: &[u8]) -> Option<Self> {
        if buf.len() < 18 || buf[0] < 18 || buf[1] != DESC_DEVICE {
            return None;
        }
        Some(Self {
            class: buf[4],
            subclass: buf[5],
            protocol: buf[6],
            vendor: u16::from_le_bytes([buf[8], buf[9]]),
            product: u16::from_le_bytes([buf[10], buf[11]]),
        })
    }
}

pub struct ParsedConfig {
    pub config_value: u8,
    pub interfaces: Vec<IfaceInfo>,
    /// Her arayüz (index = interfaces içindeki sıra) için HID rapor tanımlayıcısı uzunluğu.
    pub hid_report_lens: Vec<u16>,
    /// SuperSpeed uç noktaları için `wBytesPerInterval` (aynı sırada eşleşir).
    pub ss_esit_bytes: Vec<(u8, u16)>,
}

/// Yapılandırma tanımlayıcısını güvenli sınır denetimiyle çözümler (yalnız alt=0 arayüzler).
pub fn parse_config(buf: &[u8]) -> Option<ParsedConfig> {
    if buf.len() < 9 || buf[0] < 9 || buf[1] != DESC_CONFIG {
        return None;
    }
    let config_value = buf[5];
    let total = usize::from(u16::from_le_bytes([buf[2], buf[3]])).min(buf.len());
    let mut interfaces: Vec<IfaceInfo> = Vec::new();
    let mut hid_report_lens: Vec<u16> = Vec::new();
    let mut ss_esit_bytes: Vec<(u8, u16)> = Vec::new();

    let mut pos = usize::from(buf[0]);
    let mut active_alt0 = false;
    let mut steps = 0usize;

    while pos + 2 <= total && steps < 512 {
        steps += 1;
        let len = usize::from(buf[pos]);
        let dtype = buf[pos + 1];
        if len < 2 || pos + len > total {
            break;
        }
        let d = &buf[pos..pos + len];
        pos += len;

        match dtype {
            DESC_INTERFACE if len >= 9 => {
                let alt = d[3];
                active_alt0 = alt == 0;
                if active_alt0 && interfaces.len() < 32 {
                    interfaces.push(IfaceInfo {
                        number: d[2],
                        alt,
                        class: d[5],
                        subclass: d[6],
                        protocol: d[7],
                        endpoints: Vec::new(),
                    });
                    hid_report_lens.push(0);
                }
            }
            DESC_HID if active_alt0 && len >= 9 => {
                if let Some(slot) = hid_report_lens.last_mut() {
                    let num_desc = usize::from(d[5]);
                    for i in 0..num_desc.min(8) {
                        let off = 6 + i * 3;
                        if off + 3 <= len && d[off] == DESC_HID_REPORT {
                            *slot = u16::from_le_bytes([d[off + 1], d[off + 2]]);
                            break;
                        }
                    }
                }
            }
            DESC_ENDPOINT if active_alt0 && len >= 7 => {
                if let Some(iface) = interfaces.last_mut() {
                    let addr = d[2];
                    let attr = d[3];
                    let raw_mps = u16::from_le_bytes([d[4], d[5]]);
                    let max_packet = raw_mps & 0x07FF;
                    let hs_mult = ((raw_mps >> 11) & 3) as u8;
                    let interval = d[6];
                    let dir = if addr & 0x80 != 0 { EpDir::In } else { EpDir::Out };
                    let ty = match attr & 3 {
                        0 => EpType::Control,
                        1 => EpType::Isoch,
                        2 => EpType::Bulk,
                        _ => EpType::Interrupt,
                    };
                    let max_burst = if ty == EpType::Interrupt || ty == EpType::Isoch {
                        hs_mult
                    } else {
                        0
                    };
                    let dci = ep_dci(addr);
                    if (2..=31).contains(&dci) && max_packet > 0 && iface.endpoints.len() < 16 {
                        iface.endpoints.push(EpInfo {
                            addr,
                            dci,
                            dir,
                            ty,
                            max_packet,
                            interval,
                            max_burst,
                        });
                    }
                }
            }
            DESC_SS_EP_COMP if active_alt0 && len >= 6 => {
                if let Some(iface) = interfaces.last_mut()
                    && let Some(ep) = iface.endpoints.last_mut()
                {
                    ep.max_burst = d[2];
                    let esit = u16::from_le_bytes([d[4], d[5]]);
                    if esit > 0 {
                        ss_esit_bytes.push((ep.dci, esit));
                    }
                }
            }
            _ => {}
        }
    }

    Some(ParsedConfig { config_value, interfaces, hid_report_lens, ss_esit_bytes })
}
