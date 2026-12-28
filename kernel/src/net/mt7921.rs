//! MediaTek MT7921 Wi-Fi: PCI, bellek ve deneme komutu. Kartın kendi mantığı `crates/mt76`dadır.
//!
//! [`radyo`] kartı `wifi`nin görevine verir. `WifiTest(1..3)` ise bağlanmadan tek tek dener; her
//! aşama kartı geri bırakır.
//! LeandrOS'un `modules/mt7921/src/pci.rs` dosyasından uyarlandı (GPL-3.0).
use super::{rd32, wait_ms, wifi, wr32};
use crate::dma::{self, DmaBuf};
use crate::global::Global;
use crate::{arch, con, ekran, gorev, pci};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed, Ordering::SeqCst, fence};
use mt76::bus::{DmaPool, Mmio, PagePool, Pages};
use mt76::dma::{Dev, Layout};
use mt76::{fw, mcu, op, regs};
use uefi::proto::media::file::{File, FileAttribute, FileMode};
use uefi::{CStr16, boot, cstr16};

const IDS: &[(u16, u16)] = &[
    (0x14C3, 0x7961),
    (0x14C3, 0x0608),
    // QEMU'nun `edu` aygıtı: BAR0'ı 1 MB, yani yanıt vermeyen bir kart gibi sınanır.
    #[cfg(feature = "wifi-sim")]
    (0x1234, 0x11E8),
];
/// Sürücünün kullandığı bütün yazmaçlar BAR0'ın ilk 1 MB'ındadır.
const BAR: u64 = 0x10_0000;
const GUNLUK: &str = "/Home/Wifi.txt";
const TARAMA_MS: u32 = 15_000;

// ------------------------------------------------------------------- Firmware

/// Kapalı dosyalar; lisansları çekirdeğe gömülmelerine izin vermez. `tools/kurulum.rb` onları
/// EFI bölümüne koyar: veri bölümü şifreli olsa da oradan okunurlar.
static FIRMWARE: Global<[&'static [u8]; 2]> = Global::new([&[], &[]]);
const DOSYALAR: [&CStr16; 2] = [
    cstr16!("\\EFI\\mediatek\\WIFI_MT7961_patch_mcu_1_2_hdr.bin"),
    cstr16!("\\EFI\\mediatek\\WIFI_RAM_CODE_MT7961_1.bin"),
];

/// ExitBootServices'ten önce çağrılır; yığın bellek henüz yoktur. Dosya yoksa sessizce geçer.
pub fn firmware_oku() {
    let oku = |ad: &CStr16| -> Option<&'static [u8]> {
        let from = ekran::open::<uefi::proto::loaded_image::LoadedImage>(boot::image_handle())?.device()?;
        let mut fs = ekran::open::<uefi::proto::media::fs::SimpleFileSystem>(from)?;
        let mut kok = fs.open_volume().ok()?;
        let mut f = kok.open(ad, FileMode::Read, FileAttribute::empty()).ok()?.into_regular_file()?;
        f.set_position(uefi::proto::media::file::RegularFile::END_OF_FILE).ok()?;
        let boy = usize::try_from(f.get_position().ok()?).ok().filter(|n| (1..=8 << 20).contains(n))?;
        f.set_position(0).ok()?;
        let p = boot::allocate_pool(boot::MemoryType::LOADER_DATA, boy).ok()?;
        let buf = unsafe {
            p.write_bytes(0, boy);
            core::slice::from_raw_parts_mut(p.as_ptr(), boy)
        };
        let mut n = 0;
        while n < boy {
            match f.read(&mut buf[n..]) {
                Ok(k) if k > 0 => n += k,
                _ => return None,
            }
        }
        Some(buf)
    };
    *FIRMWARE.get() = DOSYALAR.map(|d| oku(d).unwrap_or(&[]));
}

// ------------------------------------------------------------------- Kart

struct Bar(u64);

impl Mmio for Bar {
    fn rr(&mut self, addr: u32) -> u32 {
        if u64::from(addr) > BAR - 4 { u32::MAX } else { rd32(self.0 + u64::from(addr)) }
    }
    fn wr(&mut self, addr: u32, val: u32) {
        if u64::from(addr) <= BAR - 4 {
            // Tanımlayıcılar ve tamponlar, kartı uyandıran yazmadan önce bellekte olmalı.
            fence(SeqCst);
            wr32(self.0 + u64::from(addr), val);
        }
    }
    /// Sürücünün sınırları 1 ms'lik adım sayar. Süren vuruş kısa olabilir, o yüzden iki vuruş.
    fn pause(&mut self) {
        gorev::sleep_until(arch::ticks() + 2);
    }
}

/// Kart 32 bit adresle DMA yapar.
struct AltBellek(BTreeMap<u32, DmaBuf>);

impl Pages for AltBellek {
    fn alloc(&mut self, order: usize) -> Option<u32> {
        let boy = 4096usize << order;
        let b = DmaBuf::new_zeroed(boy, boy)?;
        let adres = u32::try_from(b.phys() + boy as u64 - 1).ok()? - (boy - 1) as u32;
        self.0.insert(adres, b);
        Some(adres)
    }
    fn free(&mut self, phys: u32, _: usize) {
        self.0.remove(&phys);
    }
    fn ptr(&self, phys: u32) -> *mut u8 {
        phys as usize as *mut u8
    }
}

/// Deneme sürerken kart; kapanış ve panikte DMA'sı buradan kesilir.
static KART: Global<Option<pci::Addr>> = Global::new(None);

pub fn kapat() {
    if let Some(a) = KART.get().take() {
        a.disable_bus_master();
    }
}

pub const AD: &str = "mt7921";

pub fn tanir(d: &pci::Device) -> bool {
    IDS.contains(&(d.vendor, d.device))
}

fn bul() -> Option<(Vec<pci::Device>, pci::Device)> {
    let devs = pci::scan();
    let d = *devs.iter().find(|d| tanir(d))?;
    Some((devs, d))
}

/// Kartı uyandırır, kesmelerini kapatır, BAR0'ı eşler. DMA kapalı kalır.
fn ac(devs: &[pci::Device], a: pci::Addr) -> Result<Bar, String> {
    pci::enable_bridges_for(devs, a.bus);
    a.disable_bus_master();
    if a.ensure_d0() {
        wait_ms(10, || false);
    }
    a.disable_msi();
    let bar = a.mem_bars()[0].ok_or("BAR0 yok: ürün yazılımı karta adres vermemiş")?;
    if bar.size < BAR {
        return Err(format!("BAR0 yalnız {:#x} bayt", bar.size));
    }
    let p = dma::mmio_esle(bar.base, BAR).ok_or_else(|| format!("BAR0 ({:#x}) eşlenemedi", bar.base))?;
    a.enable_mmio();
    Ok(Bar(p as u64))
}

// ------------------------------------------------------------------- Deneme

/// Ekrana yazar, aynısını günlüğe ekler. Radyo görevinin penceresi yoktur, o `wifi`nin günlüğüne yazar.
enum Rapor {
    Ekran(String),
    Radyo,
}

impl Rapor {
    fn yaz(&mut self, s: &str) {
        let Self::Ekran(g) = self else { return wifi::yaz(s) };
        con::print_raw(s);
        con::print_raw("\n");
        *g += s;
        g.push('\n');
    }
}

static SURUYOR: AtomicBool = AtomicBool::new(false);

/// `WifiTest` sürüyor mu?
pub fn denemede() -> bool {
    SURUYOR.load(Relaxed)
}

/// 1: el sıkışma ve kart kimliği. 2: firmware yükleme ve MAC adresi. 3: yalnız dinleyen tarama.
pub fn dene(asama: i64) -> Result<(), String> {
    if !(1..=3).contains(&asama) {
        return Err("WifiTest: aşama 1, 2 ya da 3 olmalı".into());
    }
    if wifi::acik() {
        return Err("WifiTest: Wi-Fi açık; önce WifiOff; yaz".into());
    }
    if SURUYOR.swap(true, Relaxed) {
        return Err("WifiTest: başka bir deneme sürüyor".into());
    }
    let mut r = Rapor::Ekran(String::new());
    r.yaz(&format!("WifiTest({asama}), KatharsisOS {}", env!("CARGO_PKG_VERSION")));
    let sonuc = kartla(&mut r, asama);
    r.yaz(&match &sonuc {
        Ok(()) => format!("SONUÇ: aşama {asama} TAMAM"),
        Err(e) => format!("SONUÇ: aşama {asama} OLMADI: {e}"),
    });
    SURUYOR.store(false, Relaxed);
    let Rapor::Ekran(gunluk) = r else { return Ok(()) };
    match hstd::fs::write(GUNLUK, gunluk.into_bytes()) {
        Ok(()) => con::print_raw(&format!("Günlük: {GUNLUK}\n")),
        Err(e) => con::print_raw(&format!("Günlük yazılamadı: {e}\n")),
    }
    Ok(())
}

pub fn var() -> bool {
    cfg!(feature = "wifi-sim") || bul().is_some()
}

fn kartla(r: &mut Rapor, asama: i64) -> Result<(), String> {
    let Some((devs, d)) = bul() else {
        #[cfg(feature = "wifi-sim")]
        return sahte(r, asama);
        #[cfg(not(feature = "wifi-sim"))]
        return Err("MT7921 kartı bulunamadı".into());
    };
    let (mut dev, firmware) = kart_ac(r, &devs, d, asama)?;
    let sonuc = asamalar(r, &mut dev, asama, firmware);
    // Önce DMA kesilir, tampon belleği sonra geri verilir.
    kapat();
    d.addr.disable_bus_master();
    drop(dev);
    sonuc
}

/// Radyo görevinin gövdesi: kart geri bırakılana kadar dönmez.
pub fn radyo() -> Result<(), String> {
    let r = &mut Rapor::Radyo;
    let Some((devs, d)) = bul() else {
        #[cfg(feature = "wifi-sim")]
        {
            let fw = firmware(r, 2)?;
            let mem = mt76::bus::SharedMem::new(0x1000_0000, 4 << 20);
            let bus = super::wifi_sahte::kopru(fw, mem.clone())?;
            return wifi::calis(Dev::new(bus, mem, Layout::small()), fw).1;
        }
        #[cfg(not(feature = "wifi-sim"))]
        return Err("MT7921 kartı bulunamadı".into());
    };
    let (dev, fw) = kart_ac(r, &devs, d, 2)?;
    let (dev, sonuc) = wifi::calis(dev, fw);
    kapat();
    d.addr.disable_bus_master();
    drop(dev);
    sonuc
}

type Kart = Dev<Bar, PagePool<AltBellek>>;

/// Kartı ve istenen aşamanın dosyalarını hazırlar; 1. aşamada DMA kapalı kalır.
fn kart_ac(r: &mut Rapor, devs: &[pci::Device], d: pci::Device, asama: i64) -> Result<(Kart, [&'static [u8]; 2]), String> {
    let a = d.addr;
    r.yaz(&format!("Kart {:04x}:{:04x}, {:02x}:{:02x}.{}", d.vendor, d.device, a.bus, a.dev, a.func));
    let firmware = firmware(r, asama)?;
    let bar = ac(devs, a)?;
    r.yaz(&format!("BAR0 {:#x}", bar.0));
    let mut bellek = PagePool::new(AltBellek(BTreeMap::new()));
    if asama > 1 {
        let p = bellek.alloc(4096, 64).ok_or("4 GB'ın altında DMA belleği yok")?;
        bellek.free(p, 4096);
        r.yaz(&format!("DMA belleği {p:#x}"));
        *KART.get() = Some(a);
        a.enable_mmio_dma();
    }
    Ok((Dev::new(bar, bellek, Layout::default()), firmware))
}

/// Yazmaçların o anki durumu: nerede takıldığını uzaktan anlamak için.
pub fn dokum<B: Mmio, P: DmaPool>(d: &mut Dev<B, P>, yaz: &mut dyn FnMut(&str)) {
    for (ad, y) in [("LPCTL", regs::CONN_ON_LPCTL), ("CHIPID", regs::HW_CHIPID), ("MISC", regs::CONN_ON_MISC),
        ("WFSYS", regs::WFSYS_SW_RST_B_REG), ("INT_STA", regs::WFDMA0_HOST_INT_STA), ("MCU_CMD", regs::MCU_CMD)] {
        let v = d.r.rr(y);
        yaz(&format!("  {ad:8} {v:08x}"));
    }
    yaz(&format!("  {:?}, bilinmeyen adres {}, assert {}", d.stats, d.r.unsupported, d.fw_assert));
}

/// Sahte kart: aynı aşamalar, `crates/mt76/src/sim.rs`e karşı.
#[cfg(feature = "wifi-sim")]
fn sahte(r: &mut Rapor, asama: i64) -> Result<(), String> {
    use mt76::bus::SharedMem;
    use mt76::sim::{Sec, Sim, SimAp, SimConfig, StaticAir};
    r.yaz("Kart SAHTE (wifi-sim)");
    // Ürün yazılımının eşlemediği bir yer de kullanılabilmeli. QEMU'nunki her yeri eşliyor,
    // o yüzden kimsenin kullanmadığı bir adresin eşlemesi önce silinir.
    let yuksek = 1 << 45;
    dma::esleme_sil(yuksek);
    let once = dma::mmio(yuksek, BAR).is_some();
    let p = dma::mmio_esle(yuksek, BAR).ok_or("yüksek adres eşlenemedi")? as u64;
    r.yaz(&format!("Yüksek adres: önceden eşli {once}, şimdi {:08x}", rd32(p + BAR - 4)));
    // Sahte kart dosyaları baştan ister.
    let firmware = firmware(r, 2)?;
    let mem = SharedMem::new(0x1000_0000, 4 << 20);
    let mut sim = Sim::new(SimConfig::default(), firmware[0], firmware[1], mem.clone())
        .map_err(|e| format!("sahte kart: {e:?}"))?;
    let ap = |ad: &str, son, band, chan, sec| SimAp {
        ssid: ad.as_bytes().to_vec(), bssid: [2, 0x57, 0x53, 0, 0, son], band, chan, rssi: -50, sec, hidden: false,
    };
    let aglar = alloc::vec![ap("Sahte $FG,4$ şğı", 1, 1, 6, Sec::Wpa2Psk), ap("sahte-5", 2, 2, 149, Sec::Sae)];
    sim.set_air(alloc::boxed::Box::new(StaticAir::new(aglar)));
    let mut dev = Dev::new(sim, mem, Layout::small());
    asamalar(r, &mut dev, asama, firmware)?;
    match dev.r.bus.take_errors() {
        e if e.is_empty() => Ok(()),
        e => Err(format!("sahte kart yanlış kullanıldı: {e:?}")),
    }
}

/// Aşamanın istediği dosyalar; karta dokunulmadan önce denetlenir.
fn firmware(r: &mut Rapor, asama: i64) -> Result<[&'static [u8]; 2], String> {
    let f = *FIRMWARE.get();
    if asama < 2 {
        return Ok(f);
    }
    if f.iter().any(|d| d.is_empty()) {
        return Err("firmware dosyaları bellekte yok; Linux'ta `ruby tools/kurulum.rb guncelle` koyar".into());
    }
    let p = fw::parse_patch(f[0]).map_err(|e| format!("yama dosyası bozuk: {e:?}"))?;
    let k = fw::parse_ram(f[1]).map_err(|e| format!("firmware dosyası bozuk: {e:?}"))?;
    r.yaz(&format!("Dosyalar: yama {} ({} bayt), firmware {} ({} bayt)",
        temiz(p.build_date.as_bytes()), f[0].len(), temiz(k.build_date.as_bytes()), f[1].len()));
    Ok(f)
}

/// Aşamayı yürütür; sonuç ne olursa olsun kart sıfırlanıp geri bırakılır.
fn asamalar<B: Mmio, P: DmaPool>(r: &mut Rapor, d: &mut Dev<B, P>, asama: i64, fw: [&[u8]; 2]) -> Result<(), String> {
    let t0 = arch::ticks();
    let sonuc = yurut(r, d, asama, fw).map_err(|e| {
        dokum(d, &mut |s| r.yaz(s));
        format!("{e:?}")
    });
    // Birinci aşama yalnız sahibi değiştirdi; ötekilerde kart sıfırlanır ki Linux yeniden kurabilsin.
    let son = if asama == 1 { d.fw_pmctrl().map_err(op::OpErr::Dma) } else { op::shutdown(d) };
    r.yaz(&format!("Kart geri bırakıldı: {}, {} ms", son.as_ref().map_or_else(|e| format!("{e:?}"), |_| "evet".into()),
        arch::ticks() - t0));
    sonuc.and(son.map_err(|e| format!("kart geri bırakılamadı: {e:?}")))
}

fn yurut<B: Mmio, P: DmaPool>(r: &mut Rapor, d: &mut Dev<B, P>, asama: i64, [yama, ram]: [&[u8]; 2]) -> Result<(), op::OpErr> {
    if asama == 1 {
        let (chip, rev) = op::probe_chip(d)?;
        r.yaz(&format!("El sıkışma tamam: çip {chip:04x}, sürüm {rev:04x}"));
        return Ok(());
    }
    r.yaz("Firmware yükleniyor...");
    let info = if asama == 2 { op::run_firmware(d, yama, ram)?.0 } else { op::bring_up(d, yama, ram)? };
    let m = info.mac;
    r.yaz(&format!("Firmware çalışıyor: çip {:04x}, sürüm {:04x}, {}, {} anten", info.chip, info.rev,
        temiz(info.fw_ver.as_bytes()), info.nss));
    // Adresin son yarısı kartı tanıtır; günlük paylaşılabileceği için yazılmaz.
    r.yaz(&format!("MAC {:02x}:{:02x}:{:02x}:**:**:**", m[0], m[1], m[2]));
    if asama == 2 {
        return Ok(());
    }
    r.yaz("Ağlar dinleniyor...");
    let req = mcu::ScanReq { chans: op::world_channels(), ..Default::default() };
    let mut l = op::hw_scan(d, &mut 0, &req, TARAMA_MS)?;
    l.sort_by_key(|b| -i32::from(b.rssi));
    let say = |a, b| l.iter().filter(|x| (a..=b).contains(&x.chan)).count();
    r.yaz(&format!("{} ağ: 2,4 GHz'de {}, 5 GHz'de {}", l.len(), say(1, 14), say(32, 177)));
    // Adlar yalnız ekrana.
    for b in l.iter().take(16) {
        let ad = if b.ssid().iter().all(|c| *c == 0) { "(gizli)".into() } else { temiz(b.ssid()) };
        con::print_raw(&format!("  {:4} dBm  kanal {:3}  {ad}\n", b.rssi, b.chan));
    }
    Ok(())
}

/// Dışarıdan gelen yazı: denetim karakterleri ve bozuk UTF-8 ekrana gitmez.
fn temiz(b: &[u8]) -> String {
    String::from_utf8_lossy(b).chars().filter(|c| !c.is_control()).take(40).collect()
}
