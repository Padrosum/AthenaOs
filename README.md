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

## USB belleğe kurulum

`tools/kurulum.rb` (Ruby 3, gem gerektirmez) bir USB belleği herhangi bir UEFI PC'de AthenaOs açan,
`/Home`'a yazılanları saklayan bir belleğe çevirir. `sudo` ile çalıştırmayın: yalnız aygıta yazarken
kendisi ister.

```bash
ruby tools/kurulum.rb                       # adım adım: denetler, derler, belleği sorar, onay ister
ruby tools/kurulum.rb kur --kuru            # hiçbir şeyi değiştirmeden yapılacakları yazar
ruby tools/kurulum.rb liste                 # hangi disklere yazılabilir, hangilerine neden yazılmaz
ruby tools/kurulum.rb kur --aygit /dev/sdb --veri kalici/home.img   # eski /Home dosyalarını da taşır
```

**Seçilen bellekteki her şey silinir**: bölümler ve bütün dosyalar. Yazmadan önce ne silineceği
gösterilir ve aygıtın adını (ör. `sdb`) yazmanız istenir. Yalnız bütün, çıkarılabilir ya da USB, sistemin
kullanmadığı, 2 TB'tan küçük diskler kabul edilir; bunu kapatan bir seçenek yoktur.

Bellekte iki bölüm olur: `ATHENAOS` (FAT32, `/Home`; Windows ve Linux'ta da okunur) ve `ATHENA_EFI`
(64 MB, sistem). Veri bölümü en çok 4 GB'tır, çünkü AthenaOs onu açılışta belleğe yükler; `--tumu` diskin
kalanını kullanır. İçindekiler bilgisayarın boş belleğine sığmazsa bağlanmaz.

Açmak için: bellek takılıyken bilgisayarı başlatın, önyükleme menüsünden (çoğunda F12, F11, F9, F8 ya da
Esc) UEFI USB belleği seçin. Secure Boot kapalı olmalı. Bilgisayarda
`ATHENAOS` etiketli başka bir disk de varsa sistemin açıldığı bellektekini kullanır.

```bash
ruby tools/kurulum.rb guncelle                     # yalnız sistemi yeniler, dosyalar kalır
ruby tools/kurulum.rb yedekle /dev/sdb yedek/      # /Home dosyaları yedek/ klasörüne (boş olmalı)
ruby tools/kurulum.rb geri-yukle /dev/sdb yedek/   # geri; aynı adlıların üstüne yazar
ruby tools/kurulum.rb denetle /dev/sdb             # bölüm tablosu, fsck.fat -n, EFI özeti
ruby tools/kurulum.rb dene /dev/sdb                # QEMU'da açar; belleğe hiçbir şey yazılmaz
ruby tools/kurulum.rb imaj athena.img --boyut 1024 # belleksiz: aynı yerleşimle imaj (kök istemez)
ruby tools/kurulum_test.rb                         # aracın sınamaları (gerçek aygıta dokunmaz)
GRUP=kurulum tools/qemu_dene.py                    # imajı QEMU'da USB bellek olarak açar (önce cargo cekirdek)
```

Gerekenler: util-linux (Debian'da ayrıca `fdisk`), dosfstools, mtools; derlemek için rustup; `dene` için
QEMU, OVMF ve `acl`. Eksik olanı araç paket adıyla söyler. `yedekle`, `geri-yukle`, `denetle` ve
`guncelle` aygıt yerine imaj dosyası da alır.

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

## pvim

Kabukta `pvim dosya`: HolyP ile yazılmış, vim benzeri editör (`disk/Pvim.HC`). NORMAL, INSERT ve VISUAL
kipleri, sayaçlar, `d c y` ile metin nesneleri, `.`, `u`/`Ctrl+R`, `/` arama, `:s` ve `:w :q :e`.
Kaydedilmemiş metin 20 saniyede bir kurtarma dosyasına yazılır. Tuşların tamamı `/Doc/Pvim.DD`'de.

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

## Ağ

virtio-net, e1000 ve e1000e kartları tanınır; bunlar QEMU'nun ve virt-manager'ın kartlarıdır.
`tools/calistir.sh` kartı kendi takar (`AG_KARTI=e1000e` başkasını, `AG_KARTI=yok` hiçbirini);
virt-manager'ın öntanımlı ağı da yeter. Adres DHCP ile arkada alınır, açılış beklemez.

```c
NetRep;                                            // kart, adres, DNS
Wget("https://example.com/", "/Home/ornek.html");  // Ctrl+Alt+C keser
```

Programlar `HttpOpen` ile istek açar, hiçbir işlev beklemez. İşlevlerin tamamı sistemin içindeki
`Doc/Ag.DD` sayfasındadır.

- Her isteğin kendi görevi vardır. Bir dilimi 1 ms'dir ama ortasında durulamayan bir şifreleme işlemi
  onu uzatabilir: QEMU'da en uzun dilim 2-4 ms, el sıkışırken öteki pencerenin en uzun durağı 1-3 ms
  ölçüldü (ana makine yüklüyken bir kez 14,6 ms). `NetRep` açılıştan beri en uzun dilimi yazar.
- QEMU kullanıcı ağında 5 MB dosya 21-32 MB/sn ile iner. Boştayken tur başına maliyet yaklaşık 0,1 µs'dir.
- HTTPS: TLS 1.2 ve 1.3. Sertifika zinciri (Mozilla kökleri), sunucu adı ve tarih hep denetlenir,
  atlatılamaz.

| Dış crate | İş | Lisans |
|---|---|---|
| `smoltcp` 0.14.0 | Ethernet, ARP, IPv4, DHCP, DNS, TCP | 0BSD |
| `rustls` 0.23.49, `rustls-webpki` | TLS ve sertifika denetimi | Apache-2.0/ISC/MIT, ISC |
| `rustls-rustcrypto` 0.1.0-pre.0 ve RustCrypto, dalek | Şifreler, saf Rust | Apache-2.0/MIT, BSD-3-Clause |
| `webpki-roots` 1.0.12 | Mozilla kök sertifikaları | CDLA-Permissive-2.0 |
| `miniz_oxide` 0.9.1 | gzip açma | MIT/Zlib/Apache-2.0 |

### Tarayıcı

Kabukta `web tr.wikipedia.org` ya da yalnız `web`. HolyP ile yazıldı (`disk/Demo/Tarayici/`): bağlantılar,
formlar, geçmiş, sayfada arama, yer imleri. JavaScript ve resim yok. Tuşlar `/Doc/Web.DD`'de.

## Sınama

```bash
cargo test                                          # RAM disk + holyp uyumluluk paketi
tools/qemu_dene.py                                  # açar, klavyeden yazar, çıktıyı denetler
GRUP=ses,komutlar tools/qemu_dene.py               # yalnız bu gruplar
GRUP=ag tools/qemu_dene.py                         # ağ; internet varsa example.com ve tr.wikipedia.org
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
| `kernel/src/net/{virtio,e1000}.rs` | Ağ kartı sürücüleri |
| `kernel/src/net/yigin.rs` | smoltcp'nin karta ve zamanlayıcıya bağlanması, DHCP, DNS, TCP |
| `kernel/src/net/istemci.rs` | HTTP istekleri: görevler, yönlendirme, sınırlar |
| `kernel/src/net/rastgele.rs` | Şifreleme için rastgele sayılar |
| `crates/http/` | Adres, HTTP/1.1, gzip, harf kodlaması; donanımsız sınanır |
| `crates/tls/` | rustls istemcisi; sertifika reddi burada özel bir kökle sınanır |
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
- HTTPS'e para ya da parola emanet etme. rustls 2020'de bağımsız denetimden geçti, RustCrypto'nun yalnız
  bir bölümü geçti; ikisini bağlayan `rustls-rustcrypto` ise ön sürümdür ve denetlenmedi. Bu çekirdekteki
  bağlantı kodu ve rastgele sayı üreteci de denetlenmedi.
- Sertifika iptali (CRL, OCSP) sorulmaz. Kök listesi derleme anındakidir, yenilemek için `webpki-roots`
  yükseltilir.
- Sertifika tarihi bilgisayarın saatine göre denetlenir ve saat UTC sayılır; yerel saatli makinede saat
  farkı kadar kayar. İşlemcide RDRAND yoksa HTTPS açılmaz.
- Ağ kartları yalnız QEMU'da denendi. IPv6, HTTP/2, çerez, vekil sunucu ve Türkçe harfli alan adı yoktur.
- Tek işlemci çekirdeği; görevler iş birliklidir, büyük bir dosya derlenirken ötekiler bekler. HolyP bayt koduyla çalışır, JIT yoktur; satır içi assembly yoktur.
- Bellek koruması yoktur (TempleOS gibi), ama HolyP işaretçileri VM içinde denetlenir.
- QEMU 11 + OVMF, ATA/SATA diskte çekirdeğe gelmeden takılabiliyor; betikler bu yüzden virtio kullanır.

Sıradaki işler: [ROADMAP.md](ROADMAP.md).

## Lisans

GPL-3.0-or-later (HolyP ile aynı). Yazı tipi TempleOS'un `FontStd.HC` dosyasındandır, kamu malıdır.
