//! Donanım bilgisi: bilgisayarın modeli, PCI ve USB aygıtları, hangi sürücünün çalıştığı.
//! Raporu bunlardan `/Lib/Rapor.HC` yazar. Seri numarası, UUID ve MAC adresi buradan verilmez.
use crate::global::Global;
use crate::net::{self, wifi};
use crate::pci::{self, Device};
use crate::{acpi, ahci, hda, nvme, virtio, xhci};
use alloc::string::String;
use alloc::vec::Vec;
use core::arch::x86_64::__cpuid;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use smbios::Bilgi;
use uefi::table::cfg::{SMBIOS_GUID, SMBIOS3_GUID};

static GIRIS: AtomicU64 = AtomicU64::new(0);

/// SMBIOS giriş noktasını saklar; `exit_boot_services` öncesi çağrılır.
pub fn init() {
    GIRIS.store(acpi::tablo_adresi(&[SMBIOS3_GUID, SMBIOS_GUID]), Relaxed);
}

fn smbios() -> &'static Bilgi {
    static B: Global<Option<Bilgi>> = Global::new(None);
    B.get().get_or_insert_with(|| smbios::coz(&acpi::phys, GIRIS.load(Relaxed)).unwrap_or_default())
}

fn islemci() -> String {
    if __cpuid(0x8000_0000).eax < 0x8000_0004 {
        return String::new();
    }
    let b: Vec<u8> = (0x8000_0002..=0x8000_0004)
        .map(|n| __cpuid(n))
        .flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx])
        .flat_map(u32::to_le_bytes)
        .take_while(|b| *b != 0)
        .collect();
    String::from_utf8_lossy(&b).trim().into()
}

/// `SysInfo`: 0-2 üretici, ürün, sürüm; 3-4 anakart; 5-7 BIOS; 8 işlemci; 9 KatharsisOS sürümü; 10 saat kaynağı.
pub fn bilgi(no: i64) -> String {
    let b = smbios();
    match no {
        0 => b.uretici.clone(),
        1 => b.urun.clone(),
        2 => b.surum.clone(),
        3 => b.anakart_uretici.clone(),
        4 => b.anakart.clone(),
        5 => b.bios_uretici.clone(),
        6 => b.bios.clone(),
        7 => b.bios_tarih.clone(),
        8 => islemci(),
        9 => env!("CARGO_PKG_VERSION").into(),
        10 => crate::arch::saat_kaynagi().into(),
        _ => String::new(),
    }
}

/// Takılı bellek, MB; ürün yazılımı bildirmediyse 0.
pub fn bellek_mb() -> u64 {
    smbios().bellek_mb
}

static AYGITLAR: Global<Vec<Device>> = Global::new(Vec::new());

/// Veri yolunu yeniden tarar, aygıt sayısını verir.
pub fn pci_say() -> usize {
    let v = pci::scan();
    let n = v.len();
    *AYGITLAR.get() = v;
    n
}

fn aygit(i: i64) -> Option<Device> {
    usize::try_from(i).ok().and_then(|i| AYGITLAR.get().get(i).copied())
}

/// Bu aygıt için sistemde sürücü varsa adı.
fn surucu_adi(d: &Device) -> Option<&'static str> {
    if d.header_type != 0 {
        return None;
    }
    match d.addr.class() {
        ahci::CLASS_AHCI => Some("ahci"),
        nvme::CLASS_NVME => Some("nvme"),
        xhci::CLASS_XHCI => Some("xhci"),
        _ if hda::tanir(d) => Some("hda"),
        _ => virtio::tanir(d).then_some("virtio-blk").or_else(|| net::surucu_adi(d)),
    }
}

/// Aygıtın sürücüsü; yoksa "".
pub fn surucu(i: i64) -> &'static str {
    aygit(i).and_then(|d| surucu_adi(&d)).unwrap_or("")
}

/// 0 sürücü yok, 1 çalışıyor, 2 başlatılamadı, 3 sürücü var ama kullanılmıyor.
fn durum(d: &Device) -> i64 {
    match surucu_adi(d) {
        None => 0,
        // Radyo kendi görevinde çalışır; kapalıyken kart kullanılmaz.
        Some(net::mt7921::AD) => if wifi::acik() { 1 } else { 3 },
        Some(_) => match pci::denendi(d.addr) {
            Some(true) => 1,
            Some(false) => 2,
            None => 3,
        },
    }
}

/// `PciGet`: 0 üretici, 1 aygıt, 2 sınıf (24 bit), 3 sürücünün durumu. Olmayan sıra -1.
pub fn pci_al(i: i64, no: i64) -> i64 {
    let Some(d) = aygit(i) else { return -1 };
    match no {
        0 => d.vendor.into(),
        1 => d.device.into(),
        2 => d.addr.class().into(),
        3 => durum(&d),
        _ => -1,
    }
}

/// `UsbGet`: 0 üretici, 1 ürün, 2 ve sonrası arayüzlerin sınıfı (24 bit). Olmayan sıra -1.
pub fn usb_al(i: i64, no: i64) -> i64 {
    let all = xhci::devices();
    let Some(d) = usize::try_from(i).ok().and_then(|i| all.get(i)) else { return -1 };
    match no {
        0 => d.vendor.into(),
        1 => d.product.into(),
        _ => usize::try_from(no - 2)
            .ok()
            .and_then(|n| d.interfaces.iter().filter(|f| f.alt == 0).nth(n))
            .map_or(-1, |f| i64::from(f.class) << 16 | i64::from(f.subclass) << 8 | i64::from(f.protocol)),
    }
}
