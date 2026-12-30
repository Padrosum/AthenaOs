# KatharsisOS

**TempleOs-Like İşletim Sistemi.** USB bellekten açılan, içinde programlama ortamı, internet, oyunlar ve
Türkçe dersler olan küçük bir işletim sistemi. Alihan (Padros) Rust ile sıfırdan yazıyor.

![Kabuk ve Ayarlar yan yana](docs/ekran/kabuk.png)

**Site:** [padrosum.uk/KatharsisOS](https://padrosum.uk/KatharsisOS/) · [English](https://padrosum.uk/KatharsisOS/en/)

Eski ev bilgisayarları gibi: açarsın ve hemen program yazmaya başlarsın. Kabuğa yazdığın her satır
[HolyP](https://github.com/padrosum/holyp) ile derlenip o anda çalışır. HolyP, TempleOS'un dili HolyC'yi
sürdürür. Sistemin tarayıcısı, `pvim` editörü ve oyunları da bu dille yazıldı; kodları sistemin içinde durur,
açıp okuyabilir ve değiştirebilirsin.

Linux ya da Windows'un yerini tutmaz, onların programlarını çalıştırmaz. Programlama öğrenmek, oyun yazmak
ve bir bilgisayarın içini kurcalamak içindir.

| | |
|---|---|
| ![Satranç paketi](docs/ekran/satranc.png) | ![İstila paketi](docs/ekran/istila.png) |
| ![Tarayıcıda Vikipedi](docs/ekran/tarayici.png) | ![pvim editörü](docs/ekran/pvim.png) |
| ![Sistemin ezgisi Arınma](docs/ekran/arinma.png) | ![Kısayollar penceresi](docs/ekran/kisayollar.png) |

**Bu sayfada:** [Neler yapabilirsin](#neler-yapabilirsin) · [İndir](#indir) · [QEMU'da dene](#qemuda-dene) ·
[USB belleğe kur](#usb-belleğe-kur) · [Açınca ne yapmalı](#açınca-ne-yapmalı) · [Arkheos](#arkheos-küçük-araçlar) · [Paketler](#paketler) ·
[Güncelle ve yedekle](#güncelle-ve-yedekle) · [Sık sorulanlar](#sık-sorulanlar) ·
[Geliştirme](#geliştirme)

## Neler yapabilirsin

- **Programlama öğren:** Hiç kod yazmamış biri için on kısa Türkçe ders var. Sonunda kendi oyununu yazmış
  olursun.
- **Oyun ve müzik yap:** Çizim, sprite, klavye, fare ve ses işlevleri hazır. Müzik nota harfleriyle yazılır.
- **İnternete gir:** desteklenen bir ağ kartıyla bağlan, Vikipedi gibi sade sayfaları tarayıcıda oku.
- **Paket kur:** Satranç, resim programı, oyunlar ve başkaları tek komutla iner.
- **Parolalarına bak:** KeePass kasanı (`.kdbx`) açar, ararsın, kopyalarsın. Şimdilik yalnız okur.
- **Kur'an oku:** Arapça metin ve Elmalılı'nın özgün meali birlikte, aramasıyla.
- **Not tut:** `pvim` ile birbirine bağlı, tıklanabilir sayfalar yaz.
- **Aynı anda birkaç iş yap:** Sekiz programa kadar pencere açılır; biri takılsa da ötekiler çalışır.
- **Cebinde taşı:** Sistem ve dosyaların bir USB bellekte durur, istersen dosyaların parolayla şifrelenir.

## İndir

Derlemene gerek yok: [son sürüm](https://github.com/Padrosum/KatharsisOS/releases/latest).
KatharsisOS'un eski adı AthenaOs'tu; 1.0.0 ve öncesinin dosyaları ile USB belleğin etiketi hâlâ o adı taşır.

| Dosya | Ne için |
|---|---|
| `KatharsisOS-1.2.0-usb.img.xz` | USB bellek. Dosyaların ve ayarların bellekte kalır, Wi-Fi firmware'i içindedir |
| `KatharsisOS-1.2.0.iso` | Sanal makine ya da kısa deneme. Yaptıkların kapatınca silinir |

**USB belleğe yazmak** (512 MB ya da büyük; **bellekteki her şey silinir**):

- Windows, macOS, Linux: [balenaEtcher](https://etcher.balena.io) ile `.img.xz` dosyasını seç, belleğe yaz. Rufus da olur.
- Linux'ta komutla: belleğin adını `lsblk` ile bul, `sdX` yerine onu yaz. Yanlış ad yanlış diski siler:
  `xz -dc KatharsisOS-1.2.0-usb.img.xz | sudo dd of=/dev/sdX bs=4M conv=fsync`

Sonra [açmak için](#usb-belleğe-kur) adımlarını izle. Hazır imaj şifresizdir ve dosyaların için yaklaşık 445 MB yer
ayırır. Şifreli ya da daha büyük alan için aşağıdaki kurulum aracını kullan.

**1.2.0'dan sonra eklenenler:** Aşağıdakiler hazır dosyalarda henüz yok. Denemek için [kaynaktan derle](#qemuda-dene);
bir sonraki sürümle gelecekler.

- Eski saat devresi (PIT) kapalı olan bilgisayarlarda açılış; 1.2.0 bunlarda açılmıyor
- Intel I219 kablolu ağ ve DSP'li Intel dizüstülerde HD Audio sesi; ikisi de gerçek bilgisayarda denenmedi
- `muzik` komutu ve isteğe bağlı açılış ezgisi (`ayarlar` > Ses)

**Sanal makinede:** makineyi UEFI (OVMF) ile kur, Secure Boot'u kapat, en az 512 MB bellek ver, ISO'yu tak. QEMU ile:

```bash
qemu-system-x86_64 -M q35 -enable-kvm -cpu host -m 1G -vga std -nic user,model=virtio-net-pci \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd -cdrom KatharsisOS-1.2.0.iso
```

## QEMU'da dene

Bilgisayarına bir şey kurmadan, Linux'ta bir pencerede açmak için
[Rust](https://rustup.rs), QEMU, OVMF (edk2), mtools, dosfstools ve ses için PipeWire gerekir. Sistem
kaynaktan derlenir:

```bash
git clone https://github.com/Padrosum/KatharsisOS.git
cd KatharsisOS
rustup target add x86_64-unknown-uefi
tools/kalici.sh
```

Son komut sistemi derler ve açar. Yaptığın değişiklikler `kalici/home.img` dosyasında saklanır. OVMF başka
yerdeyse yolunu `OVMF=/yol/OVMF_CODE.fd tools/kalici.sh` ile ver.

`tools/virt-manager.sh` makineyi virt-manager'a ekler, `tools/iso.sh` ISO dosyası üretir. Yayımlanan dosyaları `tools/surum.sh` hazırlar.

## USB belleğe kur

**Gerekenler:** UEFI ile açılan 64 bit (x86-64) bir bilgisayar, boşaltabileceğin bir USB bellek ve kurulumu
yapacağın bir Linux. Yukarıdaki araçlara ek olarak Ruby, şifreli kurulum için cryptsetup gerekir. Donanımının
desteklenip desteklenmediğine [docs/DONANIM.md](docs/DONANIM.md) sayfasından bak.

> **Seçtiğin bellekteki her şey silinir.** Araç yalnız USB ya da çıkarılabilir diskleri kabul eder;
> bilgisayarın kendi diski listede "dokunulmayacak" diye görünür ve bunu aşan bir seçenek yoktur.

**Pencereyle (derlemek gerekmez):** [Sürümler](https://github.com/Padrosum/KatharsisOS/releases) sayfasındaki en yeni
"USB aracı" başlığından `KatharsisOS-USB-x86_64.AppImage` dosyasını indir, sonra:

```bash
chmod +x KatharsisOS-USB-x86_64.AppImage
./KatharsisOS-USB-x86_64.AppImage
```

Kurar, günceller, yedekler, geri yükler ve denetler. Son KatharsisOS sürümünü GitHub'dan kendisi indirir, kendi yeni
sürümü çıkınca haber verir. 2024 ortası ya da sonrası bir Linux (Ubuntu 24.04, Fedora 40, Debian 13, Arch) ile sudo,
mtools, dosfstools, util-linux ve şifreli kurulum için cryptsetup ister. Kaynak koddan açmak için:
`gem install --user-install adwaita`, sonra `ruby tools/pencere.rb`.

**Uçbirimle:**

```bash
ruby tools/kurulum.rb kur --kuru       # önizleme, hiçbir şeyi değiştirmez
ruby tools/kurulum.rb kur --sifreli    # kurar: belleği sorar, onay ister, parola belirletir
```

Şifre istemiyorsan `--sifreli` yerine `--sifresiz` yaz. Aracı `sudo` ile başlatma, yönetici iznini gerektiğinde
kendisi ister. QEMU'daki dosyalarını da taşımak için KatharsisOS'u kapatıp `--veri kalici/home.img` ekle.

**Açmak için:**

1. BIOS ayarlarından Secure Boot'u kapat.
2. Belleği takılı bırakıp bilgisayarı yeniden başlat.
3. Önyükleme menüsünü aç (ThinkPad'de F12) ve USB belleği seç.
4. Şifreli kurduysan parolanı yaz.

KatharsisOS USB'den açıldığında bilgisayarın kendi disklerine hiç dokunmaz. Belleği çıkarıp yeniden başlatınca
eski sistemin olduğu gibi gelir. Windows'ta BitLocker açıksa, Secure Boot'u kapatmadan önce kurtarma anahtarını
yanına al: Windows sonraki açılışta onu sorabilir.

## Açınca ne yapmalı

| Yaz | Ne olur |
|---|---|
| `help` | Kılavuz ve dersler açılır |
| `"Merhaba %d\n", 6 * 7;` | İlk programın: satır hemen çalışır |
| `ls`, `cd Demo`, `cat Fib.HC` | Dosyalarda gezersin |
| `#include "/Demo/Yilan.HC"` | Yılan oyunu açılır |
| `ed Oyun.HC` | Editör; F5 kaydedip çalıştırır |
| `pvim not.txt` | vim benzeri editör |
| `ayarlar` | Sistem Ayarları: adın ve profil resmin, tema, ekran, klavye, ses, Wi-Fi, saat |
| `not` | Not defteri: birden çok not, kendisi kaydeder (`Ctrl+Alt+N`) |
| `kasa` | Parola kasası: KeePass dosyanı (`.kdbx`) açar, arar, kopyalar; dosyaya yazmaz |
| `muzik` | Sistemin kendi ezgisi "Arınma"; notaları `/Demo/Arinma.HC` içinde (1.2.0'dan sonra eklendi) |
| `kuran`, `kuran 2:255` | Kur'an'ın Arapçası ve Elmalılı meali; arama yapar, kaldığın yeri hatırlar |
| `paylas resim.png` | Aynı ağdaki telefon karekodu okutup dosyayı indirir, dosya da gönderir |
| `ressam` | Fareyle resim çiz; profil resmi de bununla çizilir |
| `web tr.wikipedia.org` | Tarayıcı |
| `shutdown` | Kaydeder ve kapatır |

| Tuş | İş |
|---|---|
| Ctrl+Alt+K | Bütün kısayollar |
| Ctrl+Alt+T | Yeni pencere |
| Alt+Tab | Pencere değiştir |
| Ctrl+Alt+F | Tam ekran, geri al |
| Ctrl+Alt+C | Takılan programı kes |
| Ctrl+Alt+X | Pencereyi kapat |
| Print Screen, Ctrl+Alt+S | Ekran görüntüsü al, `/Home/ScreenShot` |

**Wi-Fi:** `ayarlar` yazıp Wi-Fi bölümünden ağını seç. Bağlandığın ağ hatırlanır. Şimdilik yalnız MediaTek
MT7921 kartı desteklenir; kartın firmware'ini kurulum aracı Linux'undan belleğe kopyalar.

## Arkheos: küçük araçlar

Arkheos, KatharsisOS'un Türkçe betik dilidir; Bash gibi dosya, metin ve internet işleri için kullanılır:

```ruby
# Buyukler.motorice
her d içinde dosyalar("/Home/*.txt")
  eğer d.boy > 1000
    yaz "#{d.ad}: #{d.boy} bayt"
  son
son
```

`arkheos Buyukler` ile çalışır, `arkheos` tek başına kabuğunu açar. Sekiz derslik öğretici sistemin içinde:
`help` > Arkheos. Hazır araçlar: `gorev` (yapılacaklar listesi) ve `yedek` (`/Home` yedeği). Tasarımı: [docs/ARKHEOS.md](docs/ARKHEOS.md).

## Paketler

[HolyPKG](https://github.com/Padrosum/HolyPKG), KatharsisOS'un paket deposudur. İnternete bağlıyken kabukta:

```
pkg ara            paketleri listeler
pkg kur satranc    kurar
pkg ac satranc     açar
pkg guncelle       kurulu paketleri yeniler
pkg sil satranc    kaldırır
```

| Paket | Ne yapar |
|---|---|
| `satranc` | Bilgisayara karşı satranç, üç zorluk |
| `istila` | Uzaylı gemilerini vur |
| `bloklar` | Düşen blokları yerleştir |
| `mayin` | Mayın tarlası |
| `yasam` | Conway'in Yaşam Oyunu |
| `piyano` | Klavyeyle çalınan piyano |
| `viki` | Vikipedi'de ara, özetini oku |
| `hava` | Şehrin hava durumu ve altı günlük tahmini |
| `takvim` | Ay görünümlü takvim, günlere not eklenir |
| `saat` | Akrepli yelkovanlı saat |
| `zar` | Zar atar |
| `gunluk` | Tarihli günlük tutar |
| `sayac` | Metindeki satır ve sözcükleri sayar |
| `kart` | Soru cevap kartlarıyla ezber |
| `kiyas` | Aristoteles kıyaslarının geçerliliğini sınar |

Paketleri Alihan inceleyip ekler. Yine de bir paket, açtığında dosyalarını okuyabilir ve internete
bağlanabilir. Kendi programını eklemek için HolyPKG sayfasına bak.

## Güncelle ve yedekle

Belleği Linux'a tak. [USB aracının](#usb-belleğe-kur) penceresinde **Güncelle** düğmesi son sürümü indirip yazar. Uçbirimde ise KatharsisOS
klasöründe çalıştır:

```bash
git pull
ruby tools/kurulum.rb guncelle                     # koddan derler; dosyaların kalır
ruby tools/kurulum.rb guncelle --github            # derlemeden, GitHub'daki son sürüm
```

`guncelle` sözcüğünü unutma: komutsuz çalıştırırsan yeni kurulum başlar. Paketler için buna gerek yok, onları
KatharsisOS'un içinde `pkg guncelle` yeniler.

`/dev/sdX` yerine kendi belleğini yaz; adını `ruby tools/kurulum.rb liste` gösterir:

```bash
ruby tools/kurulum.rb yedekle /dev/sdX yedek/      # dosyaları boş bir klasöre kopyalar
ruby tools/kurulum.rb geri-yukle /dev/sdX yedek/   # geri koyar
ruby tools/kurulum.rb denetle /dev/sdX             # belleği ve sistemi denetler
ruby tools/kurulum.rb dene /dev/sdX                # QEMU'da açar, belleğe yazmaz
```

## Sık sorulanlar

**Bilgisayarımdaki Windows ya da Linux'a zarar verir mi?**
USB'den açıldığında dahili disklerin denetleyicilerini bile kurmaz, onlara yazamaz.

**Hangi bilgisayarlarda çalışıyor?**
Şimdiye dek tek bir gerçek bilgisayarda, ThinkPad E16 Gen 1'de (AMD) açıldı ve Wi-Fi ile internete bağlandı.
Intel işlemcili bir bilgisayarda henüz denenmedi; denersen sonucu `rapor` çıktısıyla [bildir](https://github.com/Padrosum/KatharsisOS/issues).
Klavye ve fare için PS/2 ve USB sürücüleri var; dizüstülerin I2C dokunmatik yüzeyi çalışmaz, USB fare
gerekebilir. Ayrıntı: [docs/DONANIM.md](docs/DONANIM.md).

**Benim bilgisayarımda bir şey çalışmıyor, nasıl bildiririm?**
Kabukta `rapor` yaz. Donanımın ve çalışan sürücülerin listesi `/Home/Rapor.txt` dosyasına kaydedilir; dosyayı
[bildirimine](https://github.com/Padrosum/KatharsisOS/issues) ekle. İçinde parola, Wi-Fi adı, MAC ve IP adresi, seri
numarası yoktur.

**Bir sistem dosyasını bozdum, ne yapayım?**
`FileReset("/Adam.HC");` o dosyayı ilk hâline döndürür. Kendi dosyaların durur.

**YouTube açılır mı?**
Hayır. Tarayıcı JavaScript çalıştırmaz, resim ve video göstermez.

**Parolalarım güvende mi?**
Bankacılık ya da önemli parolalar için kullanma. HTTPS sertifikaları denetlenir, ama şifreleme
kitaplıklarının bir bölümü bağımsız denetimden geçmedi. Programlar da birbirinden yalıtılmaz.

**Şifreli bellek neyi korur?**
Dosyalarını. Bölüm standart LUKS2'dir (AES-256-XTS, Argon2id), Linux da aynı parolayla açar:

```bash
sudo cryptsetup open /dev/sdX1 katharsis && sudo mount /dev/mapper/katharsis /mnt
```

- Parolayı unutursan dosyalar geri gelmez, kurtarma yolu yoktur.
- Sistemin kendisi (EFI bölümü) şifresizdir, belleği eline geçiren biri onu değiştirebilir. Bellek bir süre
  başkasında kaldıysa `guncelle` ile sistemi yeniden yaz.
- Kurulum belleğin tamamını silerek doldurmaz; boş alanda eski dosyaların izi kalabilir.

## Geliştirme

```bash
cargo cekirdek                         # çekirdeği derler
cargo test                             # birim sınamaları
tools/qemu_dene.py                     # QEMU'da açar, klavyeden yazar, çıktıyı denetler
GRUP=kurulum,web tools/qemu_dene.py    # yalnız bu gruplar
ruby tools/kurulum_test.rb             # kurulum aracı; gerçek aygıta dokunmaz
```

- [docs/TEKNIK.md](docs/TEKNIK.md): sistemin yapısı ve sınırların tamamı
- [docs/DONANIM.md](docs/DONANIM.md): desteklenen donanım
- [ROADMAP.md](ROADMAP.md): bitenler ve sıradakiler

Hata bulursan [bildir](https://github.com/Padrosum/KatharsisOS/issues): ne yazdığını, ne olduğunu ve
bilgisayarının modelini ekle.

## Lisans

GPL-3.0-or-later (HolyP ile aynı). Yazı tipi TempleOS'un `FontStd.HC` dosyasındandır, kamu malıdır. Dış
kitaplıkların lisansları GPL-3.0 ile uyumludur; metinleri her sürümün `LISANSLAR.txt` dosyasındadır. USB imajındaki MediaTek
Wi-Fi firmware'i ayrı bir yazılımdır, kendi lisansıyla gelir. Tarayıcı görüntüsündeki yazı
[Vikipedi](https://tr.wikipedia.org/wiki/TempleOS)'dendir (CC BY-SA 4.0).
