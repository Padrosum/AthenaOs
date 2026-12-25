# AthenaOs

**TempleOs-Like İşletim Sistemi.** Rust ile sıfırdan yazıldı. Açılınca karşına bir programlama ortamı
çıkar: yazdığın her satır [HolyP](https://github.com/padrosum/holyp) ile derlenir ve hemen çalışır. Alihan
(Padros) yazıyor.

| | |
|---|---|
| ![Kısayollar sayfası](docs/ekran/kisayollar.png) | ![Tarayıcıda Vikipedi](docs/ekran/tarayici.png) |
| ![pvim editörü](docs/ekran/pvim.png) | ![Şifreli bellekte parola ekranı](docs/ekran/parola.png) |

## Neler var

- **HolyP kabuğu:** TempleOS'un HolyC'sini sürdüren dil, çekirdeğin içinde.
- **USB'den çalışır:** bilgisayarın diskine kurulmaz. Yaptığın her değişiklik bellekte kalır, istersen
  hepsi parolayla şifrelenir.
- **Pencereler:** aynı anda sekiz program; biri takılsa da ötekiler çalışır.
- **İki editör:** F5 ile çalıştıran `ed` ve vim benzeri `pvim`.
- **Bağlantılı notlar:** `pvim` ile yazdığın `.DD` sayfaları fareyle tıklanarak gezilir (`:bag`, `:bak`, `gf`).
- **İnternet:** HTTPS ve HolyP ile yazılmış bir tarayıcı (JavaScript ve resim yok).
- **Müzik ve oyun:** nota yazımıyla müzik, 640x480 çizim, örnek oyunlar.
- **Türkçe:** Q klavye, kılavuz ve on HolyP dersi sistemin içinde.

## QEMU'da dene

```bash
rustup target add x86_64-unknown-uefi
tools/kalici.sh        # derler ve açar; değişiklikler kalici/home.img dosyasında kalır
```

QEMU, OVMF (edk2), mtools, dosfstools ve Ruby gerekir. Öteki yollar: `tools/virt-manager.sh` makineyi
virt-manager'a ekler, `tools/iso.sh` ISO üretir.

## USB belleğe kur

```bash
ruby tools/kurulum.rb kur --kuru       # önizleme, hiçbir şeyi değiştirmez
ruby tools/kurulum.rb kur --sifreli    # kurar: belleği sorar, onay ister, parola belirletir
```

> **Seçtiğin bellekteki her şey silinir.** Araç yalnız USB ya da çıkarılabilir diskleri kabul eder;
> bilgisayarın kendi diski listede "dokunulmayacak" diye görünür ve bunu aşan bir seçenek yoktur.

Aracı `sudo` ile başlatma, yazacağı zaman kendisi sorar. QEMU'daki dosyalarını da taşımak için AthenaOs'u
kapatıp `--veri kalici/home.img` ekle.

**Açmak için:** belleği takılı bırak, bilgisayarı yeniden başlat, önyükleme menüsünden (ThinkPad'de F12)
USB belleği seç. Secure Boot kapalı olmalı.

**Bilgisayarın diski:** AthenaOs USB'den açıldığında dahili diskleri hiç aramaz, denetleyicilerini bile
kurmaz.

### Şifreleme

Dosyaların durduğu bölüm standart LUKS2'dir (AES-256-XTS, anahtar Argon2id ile). Parola her açılışta
sorulur. Linux da aynı parolayla açar:

```bash
sudo cryptsetup open /dev/sdX1 athena && sudo mount /dev/mapper/athena /mnt
```

- Parolayı unutursan dosyalar geri gelmez, kurtarma yolu yoktur.
- Şifrelenen dosyalarındır. Sistemin kendisi (EFI bölümü) açıktır: belleği eline geçiren biri onu
  değiştirebilir. Bellek bir süre başkasında kaldıysa `guncelle` ile sistemi yeniden yaz.
- Kurulum belleğin tamamını silerek doldurmaz; boş alanda, önceden orada duran dosyaların izi kalabilir.

### Sonrası

```bash
ruby tools/kurulum.rb guncelle                     # yeni sürüm; dosyaların kalır, parola istemez
ruby tools/kurulum.rb yedekle /dev/sdX yedek/      # dosyaları boş bir klasöre kopyalar
ruby tools/kurulum.rb geri-yukle /dev/sdX yedek/   # geri koyar
ruby tools/kurulum.rb denetle /dev/sdX             # belleği ve sistemi denetler
ruby tools/kurulum.rb dene /dev/sdX                # QEMU'da açar, belleğe yazmaz
```

Bütün seçenekler: `ruby tools/kurulum.rb yardim`. Hangi donanımın çalıştığı:
[docs/DONANIM.md](docs/DONANIM.md).

## İlk adımlar

| Yaz | Ne olur |
|---|---|
| `help` | Kılavuz ve dersler açılır |
| `ls`, `cd Demo`, `cat Fib.HC` | Dosyalarda gezersin |
| `pvim not.txt` | vim benzeri editör |
| `web tr.wikipedia.org` | Tarayıcı |
| `"Merhaba %d\n", 6 * 7;` | HolyP: her satır hemen çalışır |
| `ayarlar` | Tema, klavye, ses |
| `shutdown` | Kaydeder ve kapatır |

Bütün tuşlar üst çubuktaki **Kısayollar**'da ya da **Ctrl+Alt+K**'da. Bozduğun bir sistem dosyasını
`FileReset("/Adam.HC");` ilk hâline döndürür.

## Bilmen gerekenler

- Yalnız UEFI bilgisayarlarda açılır.
- Sistem ve sürücüler şimdiye dek yalnız QEMU'da denendi.
- Bellek koruması yoktur (TempleOS gibi).
- HTTPS sertifikaları denetlenir ama şifreleme kitaplıklarının bir bölümü bağımsız denetimden geçmedi;
  bankacılık ya da önemli parolalar için kullanma.

Ayrıntılar, sınırların tamamı ve kodun yapısı: [docs/TEKNIK.md](docs/TEKNIK.md). Sıradaki işler:
[ROADMAP.md](ROADMAP.md).

## Geliştirme

```bash
cargo cekirdek                         # çekirdeği derler
cargo test                             # kasaların sınamaları
tools/qemu_dene.py                     # QEMU'da açar, klavyeden yazar, çıktıyı denetler
GRUP=kurulum,web tools/qemu_dene.py    # yalnız bu gruplar
ruby tools/kurulum_test.rb             # kurulum aracı; gerçek aygıta dokunmaz
```

## Lisans

GPL-3.0-or-later (HolyP ile aynı). Yazı tipi TempleOS'un `FontStd.HC` dosyasındandır, kamu malıdır. Dış
kitaplıkların lisansları GPL-3.0 ile uyumludur. Tarayıcı görüntüsündeki yazı
[Vikipedi](https://tr.wikipedia.org/wiki/TempleOS)'dendir (CC BY-SA 4.0).
