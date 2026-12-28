//! Ağ: kart sürücüleri, TCP/IP ve HTTP.
mod e1000;
pub mod istemci;
pub mod paylas;
pub mod mt7921;
pub mod rastgele;
mod rtl8168;
mod virtio;
pub mod wifi;
#[cfg(feature = "wifi-sim")]
mod wifi_sahte;
pub mod yigin;

use crate::arch;
use crate::pci;
use alloc::boxed::Box;
use alloc::string::String;
use core::arch::asm;
use core::hint::spin_loop;

pub(crate) const MAX_FRAME: usize = 1514;
pub(crate) const MIN_FRAME: usize = 14;
pub(crate) const MIN_WIRE_FRAME: usize = 60;

/// Ethernet kartı; yoklamalıdır, hiçbir işlevi beklemez.
pub trait Nic {
    fn name(&self) -> &'static str;
    fn mac(&self) -> [u8; 6];
    /// Kablo takılı mı?
    fn link(&mut self) -> bool;
    /// Gelen bir çerçeveyi (FCS'siz, en çok 1514 bayt) `buf`a yazar.
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize>;
    /// Çerçeveyi kuyruğa koyar; yer yoksa ya da kart bozulduysa `false`.
    fn send(&mut self, frame: &[u8]) -> bool;
    /// `NetRep`te kart adının yanına yazılır.
    fn bilgi(&self) -> String {
        String::new()
    }
    /// Kapanış ve panik: DMA durur.
    fn shut(&mut self);
}

/// Desteklenen ilk kablolu ağ kartını bulur ve başlatır; virtio önceliklidir.
pub fn find() -> Option<Box<dyn Nic>> {
    let devs = pci::scan();
    // Sahte Wi-Fi kartı virtio kartını kendisi kullanır.
    let v = if cfg!(feature = "wifi-sim") { None } else { virtio::find(&devs) };
    v.or_else(|| e1000::find(&devs)).or_else(|| rtl8168::find(&devs))
}

/// Bu ağ kartını tanıyan sürücünün adı.
pub fn surucu_adi(d: &pci::Device) -> Option<&'static str> {
    if virtio::tanir(d) {
        Some("virtio-net")
    } else if rtl8168::tanir(d) {
        Some("rtl8168")
    } else if mt7921::tanir(d) {
        Some(mt7921::AD)
    } else {
        e1000::tanir(d).map(|e| e.1)
    }
}

fn interrupts_enabled() -> bool {
    let rflags: u64;
    unsafe { asm!("pushfq; pop {}", out(reg) rflags, options(nomem, preserves_flags)) };
    rflags & (1 << 9) != 0
}

/// `done` doğru olana dek en çok `ms` bekler; `arch::ticks` ve `arch::idle` kullanır.
/// Kesmeler kapalıysa (ör. panik) donmamak için `tsc` ile döner.
pub(crate) fn wait_ms(ms: u64, mut done: impl FnMut() -> bool) -> bool {
    let (t0, c0) = (arch::ticks(), arch::tsc());
    let mut iters = 0u64;
    loop {
        if done() {
            return true;
        }
        iters = iters.wrapping_add(1);
        let dc = arch::tsc().wrapping_sub(c0);
        if arch::ticks().wrapping_sub(t0) >= ms
            || arch::tsc_us(dc) >= ms.saturating_mul(1000)
            || (dc == 0 && iters >= 50_000_000)
        {
            return done();
        }
        if iters < 1024 || !interrupts_enabled() {
            spin_loop();
        } else {
            arch::idle();
        }
    }
}

pub(crate) fn is_valid_mac(mac: [u8; 6]) -> bool {
    mac != [0; 6] && mac != [0xFF; 6] && mac[0] & 1 == 0
}

pub(crate) fn rd8(addr: u64) -> u8 {
    unsafe { (addr as *const u8).read_volatile() }
}
pub(crate) fn wr8(addr: u64, v: u8) {
    unsafe { (addr as *mut u8).write_volatile(v) }
}
pub(crate) fn rd16(addr: u64) -> u16 {
    unsafe { (addr as *const u16).read_volatile() }
}
pub(crate) fn wr16(addr: u64, v: u16) {
    unsafe { (addr as *mut u16).write_volatile(v) }
}
pub(crate) fn rd32(addr: u64) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}
pub(crate) fn wr32(addr: u64, v: u32) {
    unsafe { (addr as *mut u32).write_volatile(v) }
}
/// Bazı PCI köprüleri 64 bit MMIO yazmayı desteklemez; düşük sonra yüksek 32 bit yazılır.
pub(crate) fn wr64_split(addr: u64, v: u64) {
    wr32(addr, v as u32);
    wr32(addr + 4, (v >> 32) as u32);
}

#[cfg(feature = "ag-dene")]
fn arp_request(mac: [u8; 6], src_ip: [u8; 4], dst_ip: [u8; 4]) -> [u8; 42] {
    let mut f = [0u8; 42];
    f[0..6].fill(0xFF);
    f[6..12].copy_from_slice(&mac);
    f[12..14].copy_from_slice(&[0x08, 0x06]); // ARP
    f[14..16].copy_from_slice(&[0x00, 0x01]); // Ethernet
    f[16..18].copy_from_slice(&[0x08, 0x00]); // IPv4
    f[18] = 6;
    f[19] = 4;
    f[20..22].copy_from_slice(&[0x00, 0x01]); // istek
    f[22..28].copy_from_slice(&mac);
    f[28..32].copy_from_slice(&src_ip);
    f[38..42].copy_from_slice(&dst_ip);
    f
}

#[cfg(feature = "ag-dene")]
fn is_arp_reply(f: &[u8], my_mac: [u8; 6], src_ip: [u8; 4], dst_ip: [u8; 4]) -> bool {
    f.len() >= 42
        && f[0..6] == my_mac
        && f[12..14] == [0x08, 0x06]
        && f[14..16] == [0x00, 0x01]
        && f[16..18] == [0x08, 0x00]
        && f[18] == 6
        && f[19] == 4
        && f[20..22] == [0x00, 0x02] // yanıt
        && f[28..32] == dst_ip
        && f[38..42] == src_ip
}

#[cfg(feature = "ag-dene")]
fn ag_dene_bir() {
    use alloc::format;

    const SRC_IP: [u8; 4] = [10, 0, 2, 15];
    const DST_IP: [u8; 4] = [10, 0, 2, 2];
    const TOTAL: usize = 2000;
    const BURST: usize = 32;

    let Some(mut nic) = find() else {
        arch::serial("ag-dene: HATA kart bulunamadi\n");
        return;
    };
    let name = nic.name();
    let mac = nic.mac();
    let mac_s = format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    );
    let req = arp_request(mac, SRC_IP, DST_IP);
    let mut rx = [0u8; MAX_FRAME];

    if !nic.send(&req) {
        arch::serial(&format!("ag-dene: HATA {name} {mac_s} ilk ARP gonderilemedi\n"));
        nic.shut();
        return;
    }

    let got_first = wait_ms(3000, || {
        while let Some(n) = nic.recv(&mut rx) {
            if is_arp_reply(&rx[..n], mac, SRC_IP, DST_IP) {
                return true;
            }
        }
        false
    });
    if !got_first {
        arch::serial(&format!("ag-dene: HATA {name} {mac_s} ARP yaniti yok (3 s)\n"));
        nic.shut();
        return;
    }

    // Artık kalan çerçeveleri boşalt.
    while nic.recv(&mut rx).is_some() {}

    let mut sent = 0usize;
    let mut replies = 0usize;
    while sent < TOTAL {
        let batch = (TOTAL - sent).min(BURST);
        for _ in 0..batch {
            let ok = wait_ms(200, || {
                while let Some(n) = nic.recv(&mut rx) {
                    if is_arp_reply(&rx[..n], mac, SRC_IP, DST_IP) {
                        replies += 1;
                    }
                }
                nic.send(&req)
            });
            if !ok {
                arch::serial(&format!(
                    "ag-dene: HATA {name} {mac_s} gonderim durdu ({sent}/{TOTAL}, yanit={replies})\n"
                ));
                nic.shut();
                return;
            }
            sent += 1;
        }
        wait_ms(100, || {
            while let Some(n) = nic.recv(&mut rx) {
                if is_arp_reply(&rx[..n], mac, SRC_IP, DST_IP) {
                    replies += 1;
                }
            }
            replies >= sent
        });
    }

    // Geciken yanıtları kısa süre daha topla.
    wait_ms(300, || {
        while let Some(n) = nic.recv(&mut rx) {
            if is_arp_reply(&rx[..n], mac, SRC_IP, DST_IP) {
                replies += 1;
            }
        }
        replies >= TOTAL
    });

    if replies == 0 {
        arch::serial(&format!("ag-dene: HATA {name} {mac_s} toplu ARP yaniti yok (0/{TOTAL})\n"));
    } else {
        arch::serial(&format!("ag-dene: {name} {mac_s} ARP TAMAM, {replies}/{TOTAL}\n"));
    }
    nic.shut();
}

/// Açılışta ağ kartı öz sınaması: ARP sınamasını kapatıp yeniden bularak iki kez çalıştırır.
#[cfg(feature = "ag-dene")]
pub fn ag_dene() {
    ag_dene_bir();
    ag_dene_bir();
}
