//! Realtek RTL8168g/8168h: PCI, DMA belleği ve [`rtl8168::Rtl`]nin ağ yığınına bağlanması.
use super::{Nic, rd8, rd16, rd32, wr8, wr16, wr32};
use crate::dma::{self, DmaBuf};
use crate::global::Global;
use crate::{arch, pci};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use core::hint::spin_loop;
use rtl8168::{BELLEK, Bellek, Bus, Rtl};

const REALTEK: u16 = 0x10EC;
const BAR_BOY: u64 = 0x1000;

/// Kart bulunup açılamadıysa nedeni; boş: sorun yok.
static NEDEN: Global<String> = Global::new(String::new());

pub fn neden() -> &'static str {
    NEDEN.get()
}

struct Bar(u64);

impl Bus for Bar {
    fn r8(&self, o: usize) -> u8 {
        rd8(self.0 + o as u64)
    }
    fn r16(&self, o: usize) -> u16 {
        rd16(self.0 + o as u64)
    }
    fn r32(&self, o: usize) -> u32 {
        rd32(self.0 + o as u64)
    }
    fn w8(&self, o: usize, v: u8) {
        wr8(self.0 + o as u64, v)
    }
    fn w16(&self, o: usize, v: u16) {
        wr16(self.0 + o as u64, v)
    }
    fn w32(&self, o: usize, v: u32) {
        wr32(self.0 + o as u64, v)
    }
    fn udelay(&self, us: u64) {
        let t0 = arch::tsc();
        while arch::tsc_us(arch::tsc().wrapping_sub(t0)) < us {
            spin_loop();
        }
    }
}

struct Kart {
    pci: pci::Addr,
    r: Rtl<Bar>,
    /// Kart durduğunu bildirmezse geri verilmez.
    mem: Option<DmaBuf>,
    kapali: bool,
}

pub fn tanir(d: &pci::Device) -> bool {
    d.header_type == 0 && d.vendor == REALTEK && matches!(d.device, 0x8168 | 0x8161)
}

pub fn find(devs: &[pci::Device]) -> Option<Box<dyn Nic>> {
    let d = devs.iter().find(|d| tanir(d))?;
    let kart = ac(devs, d.addr);
    pci::bildir(d.addr, kart.is_ok());
    match kart {
        Ok(k) => Some(Box::new(k)),
        Err(e) => {
            *NEDEN.get() = format!("Realtek {:04x} açılamadı: {e}", d.device);
            None
        }
    }
}

fn ac(all: &[pci::Device], a: pci::Addr) -> Result<Kart, String> {
    pci::enable_bridges_for(all, a.bus);
    a.ensure_d0();
    a.disable_msi();
    let bar = a.mem_bars().into_iter().flatten().find(|b| b.base != 0 && b.size >= BAR_BOY).ok_or("bellek alanı yok")?;
    dma::mmio_esle(bar.base, BAR_BOY).ok_or("yazmaçlar eşlenemedi")?;
    if let Some(c) = a.caps().find(|c| c.id == 0x10) {
        // L0s/L1 bu kartlarda takılmaya yol açar; en büyük okuma isteği 4096.
        a.write_u16(c.offset + 0x10, a.read_u16(c.offset + 0x10) & !3);
        a.write_u16(c.offset + 0x08, a.read_u16(c.offset + 0x08) & !0x7000 | 5 << 12);
    }
    let mem = DmaBuf::new_zeroed(BELLEK, 4096).ok_or("bellek yetmiyor")?;
    a.enable_mmio_dma();
    match unsafe { Rtl::new(Bar(bar.base), Bellek { ptr: mem.ptr, phys: mem.phys() }) } {
        Ok(r) => Ok(Kart { pci: a, r, mem: Some(mem), kapali: false }),
        Err(e) => {
            a.disable_bus_master();
            mem.leak();
            Err(format!("{e:x?}"))
        }
    }
}

impl Nic for Kart {
    fn name(&self) -> &'static str {
        "rtl8168"
    }
    fn mac(&self) -> [u8; 6] {
        self.r.mac()
    }
    fn link(&mut self) -> bool {
        self.r.link()
    }
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.r.recv(buf)
    }
    fn send(&mut self, frame: &[u8]) -> bool {
        self.r.send(frame)
    }
    fn bilgi(&self) -> String {
        let (h, cift) = self.r.hiz();
        let mut s = format!("{:?}", self.r.cip());
        if h > 0 {
            s += &format!(", {h} Mbit/s{}", if cift { "" } else { " yarım çift yön" });
        }
        if self.r.gec.get() != 0 {
            s += &format!(", yanıt gecikti: {:#x}", self.r.gec.get());
        }
        s
    }
    fn shut(&mut self) {
        if !self.kapali {
            self.kapali = true;
            let durdu = self.r.shut();
            self.pci.disable_bus_master();
            if let Some(m) = self.mem.take_if(|_| !durdu) {
                m.leak();
            }
        }
    }
}

impl Drop for Kart {
    fn drop(&mut self) {
        self.shut();
    }
}
