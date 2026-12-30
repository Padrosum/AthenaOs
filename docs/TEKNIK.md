# KatharsisOS: teknik ayrıntılar

Genel bakış ve kurulum [README](../README.md)'dedir.

## Kalıcı dosyalar

virtio, SATA (AHCI), NVMe diskteki ya da USB bellekteki, etiketi tam olarak `ATHENAOS` olan FAT32 birimi
kullanılır; birden çoksa sistemin açıldığı diskteki, o bulunamazsa ilki. Sistem USB bellekten açıldıysa
yalnız USB'ye bakılır, dahili disklerin denetleyicileri kurulmaz. FAT32 birimi, başlık etiketi de `ATHENAOS`
olan bir LUKS2 bölümünün içinde olabilir; o zaman açılışta parola sorulur. Sistemdeki her değişiklik orada kalır ve komut kabuğa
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

KatharsisOS kapalıyken Linux aynı bölümü okuyup yazabilir. Bölüm 2048. sektörde, yani 1048576.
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
| Print Screen, Ctrl+Alt+S | Ekran görüntüsü: `/Home/ScreenShot` içine PNG |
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

`Gr*` katmanı her pencerede çalışma alanı kadardır (ilk açılışta 640x480, Ayarlar > Ekran'dan büyür) ve
sol üstü 0,0'dır; `MsX`, `MsY` aynı noktadan ölçülür. Tam pencerede bu, ekranın tamamıdır. Küçük pencere
katmanın sol üstünden sığanı gösterir. 640x480'e göre yazılmış oyun `WinArea(640, 480);` derse büyük
ekranda ortalanır; tamamını görmek için pencereyi tam yapın. Tuşlar ve fare düğmeleri yalnız odaktaki
pencereye gider.

Ses ortaktır: Ctrl+Alt+C ve pencere kapatma yalnız o pencerenin başlattığı sesi keser, `PlayStop`
hepsini.

## Ses

```c
Tempo(150);                 // dakikada dörtlük
Play("4qCDEFGAB5C");        // arkada çalar; TempleOS nota yazımı
Coin; Laser; Boom;          // hazır efektler, müziğin önüne geçer (/Lib/Ses.HC)
Sweep(200, 900, 150);       // kendi efektin: başlangıç hz, bitiş hz, ms
PlayWait; PlayStop; Mute(1);
I64 k = WavPlay("/Home/a.wav");  // arkada çalar; WavOn(k), WavStop(k), -1 hepsi
```

`0`-`9` oktav, `w h q e s` süre, `.` noktalı, `t` üçleme, `#` diyez, `b` bemol, `R` es, `(` bağ.

## Pil
Pilin durumunu yalnız ürün yazılımı bilir: ACPI tablolarındaki `_BST`, `_BIX`/`_BIF` ve `_PSR` yöntemleri, çoğu dizüstünde gömülü denetleyiciyi (EC) okur. `crates/pil` bu kodu (AML) yorumlar. Tabloda pil kimliği (`PNP0C0A`) geçmiyorsa hiçbir şey yorumlanmaz.

- Yorumlayıcı panik etmez; tanımadığı işlemde hata döner. Adım, derinlik, boy ve bekleme süresi sınırlıdır. `_INI` yöntemleri çalıştırılmaz.
- Donanıma çekirdek karar verir (`kernel/src/pil.rs`): çekirdeğin belleğine, sayfa tablosunda olmayan adrese, kesme, saat, klavye, CMOS ve PCI ayar kapılarına erişim reddedilir.
- EC'ye 0x62/0x66'dan ya da `_CRS`'nin verdiği kapılardan erişilir; ondan önce `_REG` çağrılır. Yanıt vermeyen EC'den üç denemede vazgeçilir.
- ACPI olayları (SCI) dinlenmez: fişi takmak en geç on saniyede görünür.
- Sınama: `crates/pil/tests` ThinkPad'inkine benzeyen bir tabloyla, QEMU'da `GRUP=pil` sahte bir SSDT ile.

## Ağ

### Wi-Fi (MT7921)

Kullanım `disk/Doc/Ag.DD`'de. Katmanlar:

| Yer | İş |
|---|---|
| `crates/mt76` | Kart: firmware, MCU komutları, tarama, istasyon (`sta.rs`) |
| `crates/wifi80211` | 802.11: çerçeveler, WPA2/WPA3 el sıkışması, bağlanma sırası |
| `kernel/src/net/mt7921.rs` | PCI, DMA belleği, `WifiTest` |
| `kernel/src/net/wifi.rs` | Radyonun görevi, kayıtlı ağlar, ağ yığınının gördüğü kart |

İlk ikisi [LeandrOS](https://github.com/forain/leandros)'tan alındı (`aadc1e7`). `crates/mt76` Linux'un mt76 sürücüsünden
çevrilmiştir (BSD-3-Clause-Clear, `crates/mt76/LICENSE.mt76`); `crates/wifi80211`, sınamalar ve `mt7921.rs`in
uyarlandığı dosya GPL-3.0'dır. Firmware kapalıdır, depoda ve çekirdekte durmaz: `tools/kurulum.rb` onu
Linux'taki linux-firmware paketinden belleğin EFI bölümüne kopyalar.

Radyo yalnız istenince ya da kayıtlı bir ağ varsa açılır. Kart tek görevindir; ötekiler istek bırakır.
Yok: Wi-Fi 6 hızları, 6 GHz, 160 MHz, bağlıyken tarama, güç tasarrufu.

QEMU bu kartı taklit etmez. `wifi-sim` çekirdeğinde sahte kart, sahte bir erişim noktası üzerinden QEMU'nun
virtio ağ kartına köprülenir (`wifi_sahte.rs`); şifreleme kartın işi olduğu için orada yapılmış sayılır:

```bash
CARGO_TARGET_DIR=target/wifi-sim cargo cekirdek --features wifi-sim
GRUP=wifi tools/qemu_dene.py
```

### HolyPKG

`disk/Lib/Pkg.HC`, kabukta `pkg`; bellek tutmasın diye ilk kullanımda yüklenir. Paketler `Padrosum/HolyPKG` deposundadır; adres `PkAdres` değişkenidir.
`liste.txt` sekmeyle ayrılmış satırlardır:

```
HolyPKG 1            (ayraç sekme)
P  ad  sürüm  yazar  lisans  açıklama  açılacak dosya  gerekler (virgülle)
D  dosya  boy  sha256
```

Dosyalar `paketler/<ad>/<sürüm>/` altındadır: yayımlanan sürüm değişmediği için önbellekteki eski liste de
tutarlı kalır. Hepsi inip özeti tutmadan hiçbiri yazılmaz. Kurulu paketin kendi satırları
`/Home/Paket/<ad>/paket.txt` dosyasında durur. Özet bozuk indirmeyi yakalar; deponun kendisi ele geçirilirse
korumaz (imza yok). Paketlerde yetki sınırı da yoktur: yalnız `WifiAglar.txt` kapalıdır (`hstd::fs`, `GIZLI`).

### Kablolu kartlar

virtio-net, e1000 ve e1000e kartları tanınır; bunlar QEMU'nun ve virt-manager'ın kartlarıdır. Gerçek
bilgisayarlar için Realtek RTL8168g/8168h vardır: `crates/rtl8168` LeandrOS'un `r8169` sürücüsünden uyarlandı
(GPL-3.0), `kernel/src/net/rtl8168.rs` onu PCI'a ve yığına bağlar. QEMU bu kartı taklit etmez; sınamaları
(`cargo test -p rtl8168`) sahte karta karşıdır. `NetRep` çipi, hızı ve geciken yazmacı yazar.

Intel I219 da `e1000.rs`'tedir: halkaları e1000e ile aynıdır, farkı PHY'yi uyandırmak ve takılmadan
sıfırlamaktır. O adımlar `crates/i219`'dadır, Intel'in FreeBSD sürücüsünden uyarlandı (BSD-3-Clause). QEMU bu
kartı da taklit etmez; `cargo test -p i219` sahte karta karşıdır, gerçek kartta denenmedi.

### Saat

1 kHz saat PIT'ten gelir. Yeni Intel yonga setlerinde PIT kapalı olabilir; açılışta vurmazsa yerel APIC
zamanlayıcısına geçilir, hızı ACPI sayacıyla ölçülür (`arch::apic_saat`). PIT'siz makinede PC hoparlörü de
susar. Sınaması `GRUP=pitsiz tools/qemu_dene.py`.

Yığın bir tanedir, altında en çok iki kart durur (`yigin::Kart::sec`): kablo takılıysa kablolu kart, değilse
bağlı Wi-Fi. Geçişte MAC değişir, adres baştan istenir; açık bağlantılar kopar. Açılışta 3,5 saniye içinde hat
gelmezse kayıtlı Wi-Fi ağları aranır.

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

## Yapı

| Yer | İş |
|---|---|
| `kernel/` | Açılış, kesmeler, klavye/fare, ekran, kabuk, HolyP'ye açılan işlevler (`api.rs`) |
| `crates/holyp/` | HolyP'nin çekirdek kopyası; farklar `DEGISIKLIKLER.md` içinde |
| `crates/hstd/` | holyp'nin gördüğü `std`: RAM disk, konsol, saat |
| `crates/arkheos/` | Arkheos betik dili; çekirdek tarafı `kernel/src/arkheos.rs`, anlatımı `ARKHEOS.md` |
| `kernel/src/ayar.rs` | Kalıcı ayarlar |
| `kernel/src/ekran.rs` | Açılışta ekran ve kip seçimi (UEFI GOP) |
| `crates/ayirici/` | Bellek ayırıcısı: eş bloklar, küçük nesne sayfaları |
| `crates/pil/`, `kernel/src/pil.rs` | Pil: ACPI kodunu (AML) yorumlar, EC ile konuşur; kendi görevinde on saniyede bir okur |
| `crates/paylas/`, `kernel/src/net/paylas.rs`, `disk/Paylas.HC` | `paylas`: yerel ağa dosya veren ve alan HTTP sunucusu; istek çözme ve yol denetimi crate'te, QEMU'da `GRUP=paylas` |
| `disk/Notlar.HC` | Not defteri; `/Home/Notlar` içinde her not bir `.txt` |
| `crates/wav/`, `kernel/src/wav.rs` | WAV çözme ve hız dönüştürme; 8 kanal, ses kartında notalarla karışır |
| `kernel/src/goruntu.rs` | Ekran görüntüsü, PNG |
| `crates/metin/` | Editörün metin arabelleği: seçim, geri alma, arama |
| `kernel/src/ed.rs` | Editörün tuşları ve çizimi |
| `kernel/src/gorev.rs` | Görev yığınları ve geçiş; sıranın nerede değişebileceği `global.rs`'te yazılı |
| `kernel/src/pencere.rs` | Pencere yöneticisi, girdinin dağıtımı, zamanlayıcı döngüsü |
| `crates/blok/` | Blok aygıtı arayüzü, MBR ve GPT bölüm tabloları |
| `crates/luks/` | LUKS2 şifreli bölüm: Argon2id, AES-XTS; gerçek `cryptsetup` ile sınanır |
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
| `kernel/src/ses.rs` | Ses modülü: arka planda müzik ve efekt |
| `disk/` | RAM diske gömülen dosyalar; `Adam.HC` açılışta çalışır |

Yeni holyp sürümü: `tools/holyp_yama.py ~/Projects/holyp`.

## Sınırlar

- Yalnız UEFI. Ekran en az 640x480 ve 32 bit doğrusal olmalı; görüntü büyütülüp ortalanır. Panelin
  kipi açılışta seçilir, sonra değişmez; Ayarlar'daki çözünürlük, o kipin içindeki çalışma alanıdır. Farklı çözünürlükler yalnız QEMU'da denendi.
- Belleğin sekizde biri sisteme ayrılır. Bundan fazlasını isteyen program `OutMem` hatası alır.
- SATA ve NVMe sürücüleri yalnız QEMU'da denendi; USB bellek ThinkPad E16'da da çalışıyor. 4096 bayt sektörlü SATA diskler atlanır,
  4096 bayt bloklu NVMe ve USB'de hizasız yazma reddedilir. USB bellek yalnız açılışta aranır; açıkken
  çıkarılırsa dosyalar yazılamaz, yeniden başlatmak gerekir.
- Dosya sistemi yalnız FAT32'dir.
- Şifreli bölümde yalnız `aes-xts-plain64` (512 bit anahtar, 512 bayt sektör) açılır. XTS içeriği gizler ama
  değiştirildiğini fark ettirmez. EFI bölümü şifresizdir. Anahtar, sistem açıkken bellekte durur.
- Klavye ve fare PS/2 ya da USB'dir (xHCI, hub arkası dahil). Yalnız EHCI/OHCI/UHCI
  denetleyicisi olan eski bilgisayarlarda USB klavye çalışmaz.
- Aynı anda tek nota çıkar. Ses HD Audio kartından, o yoksa PC hoparlöründen gelir.
- HTTPS'e para ya da parola emanet etme. rustls 2020'de bağımsız denetimden geçti, RustCrypto'nun yalnız
  bir bölümü geçti; ikisini bağlayan `rustls-rustcrypto` ise ön sürümdür ve denetlenmedi. Bu çekirdekteki
  bağlantı kodu ve rastgele sayı üreteci de denetlenmedi.
- Sertifika iptali (CRL, OCSP) sorulmaz. Kök listesi derleme anındakidir, yenilemek için `webpki-roots`
  yükseltilir.
- Sertifika tarihi bilgisayarın saatine göre denetlenir ve saat UTC sayılır; yerel saatli makinede saat
  farkı kadar kayar. İşlemcide RDRAND yoksa HTTPS açılmaz.
- Gerçek donanımda yalnız ThinkPad E16'nın kartları (RTL8168h, MT7921) denendi. IPv6, HTTP/2, çerez, vekil sunucu ve Türkçe harfli alan adı yoktur.
- Tek işlemci çekirdeği; görevler iş birliklidir, büyük bir dosya derlenirken ötekiler bekler. HolyP bayt koduyla çalışır, JIT yoktur; satır içi assembly yoktur.
- Bellek koruması yoktur (TempleOS gibi), ama HolyP işaretçileri VM içinde denetlenir.
- QEMU 11 + OVMF, ATA/SATA diskte çekirdeğe gelmeden takılabiliyor; betikler bu yüzden virtio kullanır.

