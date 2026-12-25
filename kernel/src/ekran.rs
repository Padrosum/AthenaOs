//! Açılışta ekranın ve kipinin seçimi (UEFI GOP). ExitBootServices'ten sonra kip değişmez.
use crate::dma;
use crate::gfx::{Fb, H, W};
use core::mem::ManuallyDrop;
use uefi::Handle;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol, SearchType};
use uefi::proto::console::gop::{GraphicsOutput, Mode, ModeInfo, PixelFormat};
use uefi::proto::{ProtocolPointer, unsafe_protocol};

/// Monitörün kendini tanıttığı veri (EFI_EDID_ACTIVE_PROTOCOL).
#[repr(C)]
#[unsafe_protocol("bd8c1056-9f36-44ec-92a8-a6337f817986")]
struct EdidActive {
    size: u32,
    data: *const u8,
}

/// Yalnız bakmak için açar: tekeline alsaydık ürün yazılımının konsolu kapanır, "ekran yok" iletisi
/// görünmezdi. Geri kapatılmaz: `uefi` bunu yaparken ürün yazılımının cevabına göre panikler.
pub fn open<P: ProtocolPointer + ?Sized>(handle: Handle) -> Option<ManuallyDrop<ScopedProtocol<P>>> {
    let params = OpenProtocolParams { handle, agent: boot::image_handle(), controller: None };
    let p = unsafe { boot::open_protocol(params, OpenProtocolAttributes::GetProtocol) };
    p.ok().map(ManuallyDrop::new)
}

/// 32 bitlik pikselde kırmızı, yeşil ve mavinin yeri; başka düzende `None`.
const fn shifts(r: u32, g: u32, b: u32, rest: u32) -> Option<[u32; 3]> {
    // Hiçbir maske üst bayta değmiyorsa piksel 32 bitten kısadır.
    if (r | g | b | rest) >> 24 == 0 {
        return None;
    }
    let at = [r.trailing_zeros(), g.trailing_zeros(), b.trailing_zeros()];
    if r == 0 || g == 0 || b == 0 || r >> at[0] != 0xFF || g >> at[1] != 0xFF || b >> at[2] != 0xFF {
        return None;
    }
    Some(at)
}

const _: () = {
    assert!(matches!(shifts(0xFF00_0000, 0xFF_0000, 0xFF00, 0xFF), Some([24, 16, 8])));
    assert!(shifts(0xFF_0000, 0xFF00, 0xFF, 0).is_none()); // 24 bit
    assert!(shifts(0xF800, 0x7E0, 0x1F, 0).is_none()); // 16 bit
    assert!(shifts(0x3FF0_0000, 0xF_FC00, 0x3FF, 0xC000_0000).is_none()); // 10 bitlik kanal
};

fn layout(i: &ModeInfo) -> Option<[u32; 3]> {
    match i.pixel_format() {
        PixelFormat::Rgb => Some([0, 8, 16]),
        PixelFormat::Bgr => Some([16, 8, 0]),
        PixelFormat::Bitmask => {
            i.pixel_bitmask().and_then(|m| shifts(m.red, m.green, m.blue, m.reserved))
        }
        PixelFormat::BltOnly => None,
    }
}

/// 640x480 kaç kat sığar? Kullanılamayan kipte 0.
fn scale(i: &ModeInfo) -> usize {
    let (w, h) = i.resolution();
    if layout(i).is_none() || i.stride() < w { 0 } else { (w / W).min(h / H) }
}

/// Panelin kendi çözünürlüğü: EDID'in ilk ayrıntılı zamanlaması.
fn native(handle: Handle) -> Option<(usize, usize)> {
    let e = open::<EdidActive>(handle)?;
    if e.data.is_null() || e.size < 128 {
        return None;
    }
    let b = |i: usize| unsafe { *e.data.add(i) } as usize;
    // Saat hızı 0 ise burada zamanlama değil, metin vardır.
    if b(54) | b(55) == 0 {
        return None;
    }
    Some((b(56) | (b(58) & 0xF0) << 4, b(59) | (b(61) & 0xF0) << 4))
}

/// Ekranın en okunaklı kipi ve ölçeği; `None` kip açık olandır.
///
/// Panel kendi çözünürlüğünde en keskindir, oranı da bozulmaz. Bu yüzden 640x480 en az iki kat
/// sığıyorsa önce panelin kipi, sonra ürün yazılımının açtığı kip seçilir. Bunlarda yazı ufak
/// kalıyorsa 1920x1440'a kadar en büyük katı veren, eşitlikte en az kenar bırakan kip seçilir.
fn plan(handle: Handle) -> Option<(usize, Option<Mode>)> {
    let gop = open::<GraphicsOutput>(handle)?;
    let modes = || gop.modes().map(|m| (scale(m.info()), m));
    let own = native(handle).and_then(|n| modes().find(|(s, m)| *s >= 2 && m.info().resolution() == n));
    let now = scale(&gop.current_mode_info());
    let best = || {
        modes()
            .filter(|(s, m)| {
                let (w, h) = m.info().resolution();
                *s > 0 && w <= 1920 && h <= 1440
            })
            .max_by_key(|(s, m)| {
                let (w, h) = m.info().resolution();
                (*s, usize::MAX - (w * h - s * s * W * H))
            })
    };
    let (s, m) = match own {
        Some((s, m)) => (s, Some(m)),
        None if now >= 2 => (now, None),
        None => best().map_or((now, None), |(s, m)| (s, Some(m))),
    };
    (s > 0).then_some((s, m))
}

/// Kipe geçer. Geçilemezse açık kip kullanılabiliyorsa onunla kalınır.
fn enter(handle: Handle) -> Option<Fb> {
    let (_, mode) = plan(handle)?;
    let mut gop = open::<GraphicsOutput>(handle)?;
    if let Some(m) = mode.filter(|m| *m.info() != gop.current_mode_info()) {
        let _ = gop.set_mode(&m);
    }
    let i = gop.current_mode_info();
    if scale(&i) == 0 {
        return None;
    }
    let ((w, h), stride) = (i.resolution(), i.stride());
    let base = gop.frame_buffer().as_mut_ptr() as u64;
    // Adres 4 GB'ın üstünde de olabilir; çekirdek ürün yazılımının sayfa tablolarıyla sürdüğü
    // için orada eşlenmiş olması yeter.
    let base = dma::mmio(base, (stride * h * 4) as u64).filter(|p| !p.is_null())?;
    Some(Fb { base: base.cast(), w, h, stride, shifts: layout(&i)? })
}

/// Bağlı ekranlardan 640x480'i en çok büyüteni açar; doğrusal arabelleği olan ekran yoksa `None`.
pub fn pick() -> Option<Fb> {
    let all = boot::locate_handle_buffer(SearchType::from_proto::<GraphicsOutput>()).ok()?;
    let size = |h: &Handle| plan(*h).map_or(0, |p| p.0);
    let best = *all.iter().rev().max_by_key(|h| size(h))?;
    enter(best).or_else(|| all.iter().filter(|h| **h != best).find_map(|h| enter(*h)))
}
