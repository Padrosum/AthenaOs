# RustTemple

TempleOS'tan esinlenen, Rust ile sıfırdan yazılmış küçük bir işletim sistemi. UEFI'den açılır,
640x480 ve 16 renkte çalışır, kabuğu HolyC'dir. HolyC tarafını [HolyP](https://github.com/padrosum/holyp)
1.10'un derleyicisi ve sanal makinesi sağlar; çekirdeğin içinde, ring 0'da çalışır.

## Çalıştırma

```bash
rustup target add x86_64-unknown-uefi
tools/calistir.sh      # derler, QEMU'da açar
tools/iso.sh           # dist/RustTemple.iso
```

QEMU, OVMF (edk2), mtools, dosfstools ve xorriso gerekir.

## Ses

```c
Tempo(150);                 // dakikada dörtlük
Play("4qCDEFGAB5C");        // arkada çalar; TempleOS nota yazımı
Coin; Laser; Boom;          // hazır efektler, müziğin önüne geçer (/Lib/Ses.HC)
Sweep(200, 900, 150);       // kendi efektin: başlangıç hz, bitiş hz, ms
PlayWait; PlayStop; Mute(1);
```

`0`-`9` oktav, `w h q e s` süre, `.` noktalı, `t` üçleme, `#` diyez, `b` bemol, `R` es, `(` bağ.

## Sınama

```bash
cargo test                                          # RAM disk + holyp uyumluluk paketi
tools/qemu_dene.py                                  # açar, klavyeden yazar, çıktıyı denetler
GRUP=ses,komutlar tools/qemu_dene.py               # yalnız bu gruplar
tools/qemu_dene.py target/ekran-iso --iso dist/RustTemple.iso
```

## Yapı

| Yer | İş |
|---|---|
| `kernel/` | Açılış, kesmeler, klavye/fare, ekran, kabuk, HolyC'ye açılan işlevler (`api.rs`) |
| `crates/holyp/` | HolyP'nin çekirdek kopyası; farklar `DEGISIKLIKLER.md` içinde |
| `crates/hstd/` | holyp'nin gördüğü `std`: RAM disk, konsol, saat |
| `kernel/src/ses.rs` | Ses modülü: arka planda müzik ve efekt; ses kartı eklenecekse yeri burası |
| `disk/` | RAM diske gömülen dosyalar; `Adam.HC` açılışta çalışır |

Yeni holyp sürümü: `tools/holyp_yama.py ~/Projects/holyp`.

## Sınırlar

- Yalnız UEFI. Disk sürücüsü yok: dosyalar RAM'dedir, kapanınca kaybolur.
- Klavye ve fare PS/2'dir. USB klavyeli gerçek makinelerde çalışmayabilir; gerçek donanımda denenmedi.
- Ses PC hoparlörüdür: aynı anda tek nota çıkar, çoğu yeni bilgisayarda hiç yoktur.
- Tek görev, tek işlemci çekirdeği. HolyC bayt koduyla çalışır, JIT yoktur; satır içi assembly yoktur.
- Bellek koruması yoktur (TempleOS gibi), ama HolyC işaretçileri VM içinde denetlenir.
- QEMU 11 + OVMF, ATA/SATA diskte çekirdeğe gelmeden takılabiliyor; betikler bu yüzden virtio kullanır.

Sıradaki işler: [ROADMAP.md](ROADMAP.md).

## Lisans

GPL-3.0-or-later (HolyP ile aynı). Yazı tipi TempleOS'un `FontStd.HC` dosyasındandır, kamu malıdır.
