# AthenaOs

TempleOS'tan esinlenen, Rust ile sıfırdan yazılmış küçük bir işletim sistemi. UEFI'den açılır,
640x480 ve 16 renkte çalışır, kabuğunun dili [HolyP](https://github.com/padrosum/holyp)'dir: HolyC'yi
sürdüren, Rust ile yazılmış bir dil. 1.10 sürümünün derleyicisi ve sanal makinesi çekirdeğin içinde,
ring 0'da çalışır.

## Çalıştırma

```bash
rustup target add x86_64-unknown-uefi
tools/calistir.sh      # derler, QEMU'da açar; disk imajı yoksa oluşturup bağlar
tools/kalici.sh usb    # aynısı, kalıcı disk USB bellek olarak (virtio, sata, nvme de olur)
tools/iso.sh           # dist/AthenaOs.iso
tools/virt-manager.sh  # virt-manager'a makine olarak ekler ve açar (kök yetkisi istemez)
```

QEMU, OVMF (edk2), mtools, dosfstools ve xorriso gerekir.

## Kalıcı dosyalar

virtio, SATA (AHCI), NVMe diskteki ya da USB bellekteki, etiketi tam olarak `ATHENAOS` olan FAT32 birimi kullanılır; birden çoksa
sistemin açıldığı diskteki, o bulunamazsa ilki. Sistemdeki her değişiklik orada kalır ve komut kabuğa
döndüğünde diske yazılmıştır. Öteki birimlere hiç yazılmaz. Böyle bir disk yoksa her şey RAM'dedir.

Birimin kökü `/Home`'dur. `/Home` dışında yalnız sistemle gelenden farklı olanlar, birimdeki `Sistem/`
klasöründe durur (`/Demo/Fib.HC` → `Sistem/Demo/Fib.HC`); silinen sistem dosyalarının listesi
`Sistem/.athenaos` dosyasıdır. Yeni sürüm değişmemiş dosyaları yeniler, değiştirdiklerinize dokunmaz.
Birimde sizin `Sistem` adlı bir klasörünüz zaten varsa ona dokunulmaz, `AthenaOs-Sistem` kullanılır.

Diskteki dosyalar açılışta belleğe yüklenir; belleğe sığmazlarsa disk bağlanmaz ve kırmızı uyarı
çıkar, dosyalara dokunulmaz. Elektrik yazma sırasında kesilirse dosyanın ya eski ya yeni hâli kalır;
`fsck.fat` sahipsiz kalan yeri geri kazanır.

```c
DskInfo;               // birim etiketi, boyut, boş alan; disk yoksa dosyalar RAM'de der
Sync;
FileReset("/Adam.HC"); // sistemle gelen dosyayı ya da klasörü ilk hâline döndürür
SysDiff;               // /Home dışında ilk hâlinden farklı dosya sayısı
```

```bash
tools/disk.sh                      # kalici/home.img, 256 MB; var olan dosyanın üstüne yazmaz
tools/disk.sh yedek.img 512        # dosya ve MB cinsinden boyut
```

AthenaOs kapalıyken Linux aynı bölümü okuyup yazabilir. Bölüm 2048. sektörde, yani 1048576.
baytta başlar:

```bash
tools/kalici.sh al Ad.HC       # /Home/Ad.HC dosyasını Linux'a al
tools/kalici.sh koy Ad.HC      # Linux'tan /Home'a koy
```

## Editör

`Ed("/Home/Oyun.HC");` editörü kendi penceresinde açar; `Ed;` `/Home/Adsiz.HC` ile başlar, klasörsüz
ad `/Home`'da aranır. Açık bir dosyayı yeniden açmak onun penceresini öne getirir.

| Tuş | İş |
|---|---|
| F5 | Kaydeder ve çalıştırır; hata olursa imleç o yere gider |
| Ctrl+S, Esc | Kaydet, çık |
| Ctrl+F, F3 | Ara (harf boyu önemsiz), sonrakini bul |
| Ctrl+G | Satıra git |
| Ctrl+Z, Ctrl+Y | Geri al, yinele |
| Shift+oklar, Ctrl+A C X V | Seçim ve pano |

F5 her seferinde yalnız kabuk komutları yüklü yeni bir oturum açar: program kabukta tanımlananları
görmez, tanımladıkları da kabuğa geçmez. Program ayrı pencerede çalışır, editör o sırada da
kullanılır; yeni F5 aynı pencereyi kullanır ve süren programı keser.

## Pencereler

Her pencerenin kendi HolyP oturumu, metni, geçmişi ve çizim katmanı vardır; biri takılsa da ötekiler
çalışır. En çok 8 pencere açılır. İlk uçbirim bütün ekranı kaplar, yanına açılan pencere ekranı ikiye
böler.

| Tuş | İş |
|---|---|
| Ctrl+Alt+T | Yeni uçbirim |
| Alt+Tab, Ctrl+Alt+Tab | Sonraki pencere |
| Ctrl+Alt+F | Tam pencere ve geri |
| Ctrl+Alt+X | Pencereyi kapat; kaydedilmemiş editör sorar |
| Ctrl+Alt+C | Yalnız odaktaki pencerenin programını kes |

Fareyle: başlıktan taşınır, yan ve alt kenarlardan boyutlanır, tıklanan pencere öne gelir, `[X]`
kapatır. Uçbirimde sol düğmeyle sürükleyerek metin seçilir; `Ctrl+Shift+C` (ya da seçim varken
`Ctrl+C`) kopyalar, `Ctrl+V` / `Ctrl+Shift+V` / orta düğme yapıştırır. Pano editörle ortaktır.

```c
Spawn("#include \"Yilan.HC\"", "Yılan");   // yeni pencerede çalıştırır, numarasını döndürür
WinTitle("Oyunum");  WinMax(1);             // başlık; tam pencere aç/kapa
"%d x %d\n", WinW, WinH;                    // çizilebilen görünür alan, piksel
TaskRep;  Kill(3);                          // pencere listesi; 3 numarayı kapat
```

`Gr*` katmanı her pencerede 640x480'dir ve sol üstü 0,0'dır; `MsX`, `MsY` aynı noktadan ölçülür. Tam
pencerede bu, ekranın tamamıdır. Küçük pencere katmanın sol üstünden sığanı gösterir; 640x480'e göre
yazılmış oyunun tamamını görmek için pencereyi tam yapın. Tuşlar ve fare düğmeleri yalnız odaktaki
pencereye gider.

Ses ortaktır: Ctrl+Alt+C ve pencere kapatma yalnız o pencerenin başlattığı sesi keser, `PlayStop`
hepsini.

## Ayarlar ve tema

`Ayarlar;` ya da üst çubuktaki **Ayarlar** düğmesi tema (bordo, gece bordosu, TempleOS mavisi), klavye ve
ses seçeneklerini açar. Seçimler `/Home/Ayarlar.txt` dosyasında saklanır. Pencere HolyP ile yazılmıştır
(`disk/Ayarlar.HC`). Temanın yedi rengi 16-22 numaralarıdır; sabit 16 renk (0-15) hiçbir temada değişmez.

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
tools/qemu_dene.py target/ekran-iso --iso dist/AthenaOs.iso
```

## Yapı

| Yer | İş |
|---|---|
| `kernel/` | Açılış, kesmeler, klavye/fare, ekran, kabuk, HolyP'ye açılan işlevler (`api.rs`) |
| `crates/holyp/` | HolyP'nin çekirdek kopyası; farklar `DEGISIKLIKLER.md` içinde |
| `crates/hstd/` | holyp'nin gördüğü `std`: RAM disk, konsol, saat |
| `kernel/src/ayar.rs` | Kalıcı ayarlar |
| `kernel/src/ekran.rs` | Açılışta ekran ve kip seçimi (UEFI GOP) |
| `crates/ayirici/` | Bellek ayırıcısı: eş bloklar, küçük nesne sayfaları |
| `crates/metin/` | Editörün metin arabelleği: seçim, geri alma, arama |
| `kernel/src/ed.rs` | Editörün tuşları ve çizimi |
| `kernel/src/gorev.rs` | Görev yığınları ve geçiş; sıranın nerede değişebileceği `global.rs`'te yazılı |
| `kernel/src/pencere.rs` | Pencere yöneticisi, girdinin dağıtımı, zamanlayıcı döngüsü |
| `crates/blok/` | Blok aygıtı arayüzü, MBR ve GPT bölüm tabloları |
| `crates/fat/` | FAT32, uzun adlar dahil |
| `crates/redsea/` | TempleOS'un RedSea dosya sistemi ve `.Z` açma; çekirdek yalnız okur |
| `kernel/src/{pci,virtio,ahci,nvme,disk}.rs` | PCI taraması, disk sürücüleri, kalıcı diski bağlayan kod |
| `kernel/src/xhci.rs`, `kernel/src/usb/`, `crates/hid/` | USB: xHCI denetleyicisi, hub, klavye, fare |
| `kernel/src/usbdisk.rs`, `crates/usbbellek/` | USB bellek (Bulk-Only, SCSI) |
| `kernel/src/ses.rs` | Ses modülü: arka planda müzik ve efekt; ses kartı eklenecekse yeri burası |
| `disk/` | RAM diske gömülen dosyalar; `Adam.HC` açılışta çalışır |

Yeni holyp sürümü: `tools/holyp_yama.py ~/Projects/holyp`.

## Sınırlar

- Yalnız UEFI. Ekran en az 640x480 ve 32 bit doğrusal olmalı; görüntü tam katla büyütülüp ortalanır. Kip
  açılışta seçilir, sonra değişmez. Farklı çözünürlükler yalnız QEMU'da denendi.
- Belleğin sekizde biri sisteme ayrılır. Bundan fazlasını isteyen program `OutMem` hatası alır.
- SATA, NVMe ve USB bellek sürücüleri yalnız QEMU'da denendi. 4096 bayt sektörlü SATA diskler atlanır,
  4096 bayt bloklu NVMe ve USB'de hizasız yazma reddedilir. USB bellek yalnız açılışta aranır; açıkken
  çıkarılırsa dosyalar yazılamaz, yeniden başlatmak gerekir.
- Dosya sistemi yalnız FAT32'dir.
- Klavye ve fare PS/2 ya da USB'dir (xHCI, hub arkası dahil). USB yalnız QEMU'da denendi; yalnız EHCI/OHCI/UHCI
  denetleyicisi olan eski bilgisayarlarda USB klavye çalışmaz.
- Ses PC hoparlörüdür: aynı anda tek nota çıkar, çoğu yeni bilgisayarda hiç yoktur.
- Tek işlemci çekirdeği; görevler iş birliklidir, büyük bir dosya derlenirken ötekiler bekler. HolyP bayt koduyla çalışır, JIT yoktur; satır içi assembly yoktur.
- Bellek koruması yoktur (TempleOS gibi), ama HolyP işaretçileri VM içinde denetlenir.
- QEMU 11 + OVMF, ATA/SATA diskte çekirdeğe gelmeden takılabiliyor; betikler bu yüzden virtio kullanır.

Sıradaki işler: [ROADMAP.md](ROADMAP.md).

## Lisans

GPL-3.0-or-later (HolyP ile aynı). Yazı tipi TempleOS'un `FontStd.HC` dosyasındandır, kamu malıdır.
