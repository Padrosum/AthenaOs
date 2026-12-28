# Yol haritası

KatharsisOS, TempleOS'un fikrini taşır: açılınca doğrudan programlama ortamına düşen, tek kişinin
baştan sona anlayabileceği, dili HolyP olan bir sistem. Kodunu çevirmeyi amaçlamaz.

Her aşama tek başına kullanılabilir bir sistem bırakır. "Bitti" satırı sağlanmadan ve
`tools/qemu_dene.py` onu denetlemeden aşama kapanmaz.

## Bitenler

### 0.1 Açılan sistem (25 Aralık 2026)
UEFI açılışı, 640x480 16 renk ekran, TempleOS yazı tipi ve Türkçe harfler, Türkçe Q klavye, PS/2 fare,
RAM disk, holyp kabuğu, çizim ve ses işlevleri, ISO.

### Hızlı VM
holyp'ye sık işlemler için dar bir döngü eklendi; değişiklik holyp'nin kendi deposunda yapıldı.
QEMU sınamasındaki 3 milyon turluk döngü 5296 ms'den 280 ms'ye indi.

### 0.1.1 Ses ve komutlar
- Ses modülü: arkada çalan müzik (`Play`), öne geçen efektler, susturma. 0.4'ten öne alındı.
- Kabuk komutları: `Clear Color History Ver Date Uptime Mem Tree Find Write Append Cp Mv Rm Hex`.
- holyp'de gösterici, dizi ve sınıf alanlarında işaret ve `F64` düzeltmesi.

### 0.2 Kalıcı dosyalar
- PCI taraması ve virtio-blk sürücüsü.
- FAT32: `ATHENAOS` etiketli birim `/Home` olur, Linux da aynı bölümü okur. Öteki birimlere yazılmaz.
- `DskInfo` ve `Sync` komutları; `tools/disk.sh` ile disk imajı.

### 0.3 Editör
- `Ed("/Home/Oyun.HC");`: tam ekran düzenleme, arama, geri alma, HolyP renklendirmesi.
- F5 kaydedip çalıştırır; hata olursa imleç o yere gider.

### 0.4 Oyun yapılabilir
- `GrSprite GrFill GrScroll GrPeek KeyEvent`; ekran yalnız değişen yerleri çizer.
- `/Demo/Yilan.HC`: 60 kare/sn yılan. `/Demo/Sprite.HC`: aynalanan sprite'lar.
- holyp: yazı sabitleri ve yinelenen tanımlar bellekte birikmez, sınıflar kabukta satırlar arası tanınır.
- ACPI ile kapatma ve yeniden başlatma yedeği (0.7'den öne alındı).
- `RedSea;` TempleOS diskindeki dosyaları okur, diske yazmaz (0.7'den öne alındı).

### 0.5 Görevler ve pencereler
- İş birlikli görevler: her pencere kendi HolyP oturumu. Bir program takılınca ötekiler çalışır.
- Pencere taşıma, boyutlandırma, fareyle seçme.
- **Bitti:** Bir pencerede oyun, ötekinde editör aynı anda kullanılabiliyor.

### 0.6 DolDoc
- Renk, bağlantı, düğme, ağaç kodları; editör ve kabuk aynı belgeyi gösterir.
- Yardım sayfaları bağlantılı belgelere dönüşür.
- Yazıldı: `Help;`, belge penceresi ve kılavuz; editörde `.DD` dosyasında F5 belgeyi gösterir.
- **Bitti:** `Help;` tıklanabilir bir belge açıyor.

### 0.7 Gerçek bilgisayar
- USB klavye ve fare (xHCI + HID) yazıldı, QEMU'da hub ve tak-çıkar ile sınandı.
- HD Audio yazıldı, QEMU'da sınandı; ThinkPad E16 Gen 1'de denendi.
- Farklı ekran kipleri yazıldı, QEMU'da 1366x768'den 3840x2160'a kadar sınandı.
- Çözünürlük seçimi (Ayarlar > Ekran): klasik 640x480 ya da ekranı dolduran alanlar; QEMU'da sınandı.
- Fare tekerleği (PS/2 ve USB): kabuk, editör, belgeler, `pvim`, tarayıcı; QEMU'da sınandı.
- Gerçek diskler: AHCI, NVMe ve USB bellek yazıldı, QEMU'da sınandı.
- **Bitti:** ISO USB bellekten en az iki farklı bilgisayarda açılıyor, yazılıyor ve kapanıyor. (İkinci bilgisayar için kullanıcı bildirimi bekleniyor.)

### 0.8 Ağ ve tarayıcı
- Ağ kartları: virtio-net, e1000 ve e1000e (QEMU ve virt-manager). TCP/IP, DHCP, DNS, HTTP, HTTPS.
- Wi-Fi (MT7921): WPA2/WPA3 ile bağlanma ve Ayarlar > Wi-Fi yazıldı; ThinkPad E16 Gen 1'de internete bağlandı.
- Kablolu Realtek RTL8168g/8168h yazıldı; ThinkPad E16 Gen 1'de denendi.
- Kablo ile Wi-Fi arasında kendiliğinden geçiş; QEMU'da sınandı.
- Yazıldı: kart sürücüleri, TCP/IP, HTTP ve HTTPS, `Wget`; QEMU'da sınandı.
- Yazıldı: HolyP tarayıcısı (bağlantı, geri, form, arama; JavaScript yok). QEMU'da Vikipedi ve DuckDuckGo ile sınandı.
- HolyPKG: `pkg` ile paket arama, kurma, güncelleme, silme; QEMU'da sınandı. Program yetkileri ve paket imzası yok.
- **Bitti:** virt-manager'daki makinede Vikipedi'de bir sayfa açılıp bağlantısına tıklanabiliyor.

### 0.9 USB'den çalışan sistem
Yazıldı, QEMU'da sınandı, ThinkPad E16 Gen 1'de denendi. İlk indirilebilir sürüm: 0.9.0 (ISO ve USB imajı, `tools/surum.sh`).
- `tools/kurulum.rb` USB belleğe kurar, günceller, yedekler.
- Bellekteki dosyalar istenirse LUKS2 ile şifrelenir; açılışta parola sorulur.
- USB'den açılınca dahili disklere dokunulmaz.
- Sistemdeki bütün değişiklikler (yalnız `/Home` değil) USB'de kalır; yeni sürüm onları silmez, `FileReset` ilk hâline döndürür.
- `pvim`: vim benzeri editör, HolyP ile.
- **Bitti:** Gerçek bir bilgisayarda USB'den açılıp değiştirilen bir dosya yeniden açılışta duruyor.

### Düzenleme turu
- Yanlış yazılan komutta doğrusu, eksik parametrede işlevin kullanımı gösterilir (`Kullanım: GrPlot(x, y, renk)`).

### Arkheos
- Bash gibi küçük araçlar için, yazımı Ruby'ye benzeyen Türkçe betik dili (`.motorice`). HolyP'nin yerini almaz.
- Yazıldı: dil, `arkheos` kabuğu, `$` komutları, F5, sekiz ders, HolyPKG desteği; QEMU'da sınandı. Ayrıntı ve
  aşamalar `docs/ARKHEOS.md`.
- **Bitti:** Hiç betik yazmamış biri dersleri bitirince kendi aracını yazabiliyor.

### Ekran görüntüsü ve WAV
- Print Screen ya da Ctrl+Alt+S ekranı `/Home/ScreenShot` içine PNG olarak kaydeder (`ScrShot`).
- `wav dosya` ve `WavPlay`: 8 kayda kadar aynı anda, notalarla karışarak çalar.
- **Bitti:** Kaydedilen PNG Linux'ta açılıyor ve ekranla aynı; WAV'ın perdesi ses kartı kaydında doğru.

### 0.9.1
- Ekran görüntüsü, WAV ve Ayarlar > Saat: saat dilimi, tarih ve saati elle ayarlama (`TimeGet`, `TimeSet`). Donanım saatine yazılmaz; yaz saati kendiliğinden değişmez.
- **Bitti:** Ayarlanan saat yeniden açılışta duruyor, dosya tarihleri yerel saatle yazılıyor.

### 1.0
0.9.5 ayrıca çıkmadı; hazır olanlar 1.0.0 oldu. İçeriden güncelleme ve ilk açılış rehberi sonraya kaldı.
- **Sistem Ayarları ve kullanıcı** (QEMU'da sınandı, gerçek bilgisayarda denenecek)
  - Ayarlar tek ana sayfada, "Sistem Ayarları" başlığı altında toplanır: profil kartı ve her bölümün o anki değeri.
  - Kalıcı diskle ilk açılışta kullanıcı adı sorulur; Ayarlar > Kullanıcı'dan değişir.
  - Profil resmi sistemdeki çizim aracı Ressam ile çizilir (`ressam` komutu, `/Ressam.HC`).
  - **Bitti:** Ad ve çizilen resim yeniden açılışta duruyor, Ayarlar'da görünüyor.
- **`rapor` komutu** (`/Lib/Rapor.HC`; QEMU'da sınandı, gerçek bilgisayarda denenecek)
  - Bilgisayar modeli, işlemci, bellek, ekran, diskler, ağ ve ses kartları, USB aygıtları ve sürücülerin durumu.
  - Ekrana ve `/Home` içinde tek bir metin dosyasına yazar. Parola, Wi-Fi adı, MAC adresi ve seri numarası yazmaz.
  - **Bitti:** QEMU'daki aygıtlar raporda doğru görünüyor; ThinkPad E16'da alınan dosya Linux'ta okunuyor.
- Türkçe kullanım kılavuzu ve HolyP dersleri sistemin içinde.

### 1.1
Adı KatharsisOS olan ilk sürüm.
- **Pil göstergesi, ses düzeyi, not defteri** (QEMU'da sınandı, gerçek bilgisayarda denenecek)
  - Pil ACPI'den okunur: üst çubuk, Ayarlar > Sistem, `rapor`, %10 uyarısı.
  - Ses düzeyi Ayarlar > Ses'te ve klavyenin ses tuşlarında; not defteri `not` ya da `Ctrl+Alt+N`.
  - **Bitti:** ThinkPad E16'da pilin yüzdesi Linux'un gösterdiğiyle aynı; ses tuşları çalışıyor.
- **Ağdan dosya paylaşımı** (QEMU'da sınandı, gerçek bilgisayarda denenecek)
  - `paylas dosya`: telefon karekodu okutur, tarayıcıdan indirir ya da dosya gönderir.
  - **Bitti:** ThinkPad E16'da Wi-Fi üzerinden bir telefonla iki yönde de dosya aktarılıyor.

### 1.2
Gizlilik ve okuma. QEMU'da sınandı, gerçek bilgisayarda denenecek.
- **Parola kasası, 1. adım** (QEMU'da sınandı): `kasa`, KeePass 4 dosyasını açar; arama, gösterme, kopyalama, kendiliğinden kilit.
  - Dosyaya yazmaz. KDBX 3, Twofish ve anahtar dosyası desteklenmez. Bağımsız denetimden geçmedi.
- **Kur'an okuma** (QEMU'da sınandı): `kuran`, Arapça metin ve Elmalılı'nın özgün meali, arama, kaldığın yer.
  - Yumuşak kenarlı yazı (`GrText`) bütün programlara açık.

## Sıradakiler

### 1.3
1. **Parola kasası, 2. adım**
   - Yeni kasa, kayıt ekleme, değiştirme, silme. Kayıt yeni dosyaya yazılır, doğrulanır, eskisi yedek kalır.
   - **Bitti:** burada değiştirilen kasa KeePassXC'de, orada değiştirilen burada kayıpsız açılıyor.
2. **Sistemin içinden güncelleme**
   - Yeni sürümü GitHub'dan indirir, SHA-256 özetini denetler, eski sürümü yedekte tutar.
   - **Bitti:** Güncellemeden sonra kullanıcının dosyaları duruyor; yarıda kesilen ya da bozuk inen güncellemede eski sürüm açılıyor.
3. **İlk açılış rehberi** (ad sorma 1.0'da)
   - Klavye, saat dilimi ve Wi-Fi sorulur, ardından Giriş belgesi önerilir. Her adım atlanabilir, sonra yeniden açılabilir.
   - **Bitti:** Rehber yeni kurulumda bir kez açılıyor; seçilenler yeniden açılışta duruyor.
4. **İkinci bilgisayar:** sistem ThinkPad E16 dışında bir bilgisayarda denenir.
5. **I2C dokunmatik yüzey:** yetişirse girer, sürümü bekletmez.

### Sonrası
Sırası belli değil.
- **Programlama:** adım adım hata ayıklayıcı, alıştırmalı dersler, sprite ve müzik editörü, dosya geçmişi, Arkheos'ta Sekme ile tamamlama.
- **Günlük kullanım:** oyun kolu, belge içinde çizim, hesap tablosu.
- **Paketler:** imza ve program yetkileri.
- **Tanıtım:** İngilizce sistem, siteden deneme, iki kişilik ağ oyunu, oyun yarışması.

## Karar bekleyenler

- **JIT:** holyp'nin yol haritası 1.x'in yorumlayıcı kalacağını söylüyor. Gerekirse JIT burada,
  aynı bayt kodunun üstünde ayrı bir crate olur. Önce 0.4'teki oyunun gerçekten yavaş kalıp
  kalmadığı ölçülür.

## Kapsam dışı

Çok kullanıcı, izinler, BIOS açılışı, TempleOS programlarıyla tam uyum (özellikle
satır içi assembly).
