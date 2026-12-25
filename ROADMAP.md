# Yol haritası

RustTemple, TempleOS'un fikrini taşır: açılınca doğrudan programlama ortamına düşen, tek kişinin
baştan sona anlayabileceği, dili HolyC olan bir sistem. Kodunu çevirmeyi amaçlamaz.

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

## Sıradakiler

### 0.2 Kalıcı dosyalar
Şu an her şey kapanınca siliniyor; en büyük eksik bu.
- PCI taraması, önce virtio-blk (QEMU'da en güvenilir yol), sonra AHCI/NVMe.
- Diskte FAT32: aynı USB belleği Linux da okur. RedSea sonraya kalır.
- Yazma yalnız RustTemple'ın kendi oluşturduğu ya da kullanıcının açıkça seçtiği bölüme yapılır.
- **Bitti:** `/Home`'a yazılan dosya yeniden başlatınca duruyor; Linux aynı bölümü hatasız okuyor.

### 0.3 Editör
- `Ed("/Home/Oyun.HC");`: tam ekran düzenleme, kaydetme, arama, geri alma.
- F5 ile çalıştırma; hata olursa imleç o satıra gider.
- HolyC renklendirmesi.
- **Bitti:** Sistemden hiç çıkmadan bir program yazılıp kaydediliyor ve çalışıyor.

### 0.4 Oyun yapılabilir
- Sprite, doldurma, kaydırma; tuş basılı/bırakıldı bilgisi.
- `/Demo` içinde bir oyun (yılan), HolyC ile yazılmış.
- Uzun süre çalışan programda dizgi sabitlerinin belleği biriktirmesi giderilir (holyp tarafı).
- **Bitti:** Oyun 60 kare/sn ile 10 dakika çalışıyor, bellek kullanımı artmıyor.

### 0.5 Görevler ve pencereler
- İş birlikli görevler: her pencere kendi HolyC oturumu. Bir program takılınca ötekiler çalışır.
- Pencere taşıma, boyutlandırma, fareyle seçme.
- **Bitti:** Bir pencerede oyun, ötekinde editör aynı anda kullanılabiliyor.

### 0.6 DolDoc
- Renk, bağlantı, düğme, ağaç kodları; editör ve kabuk aynı belgeyi gösterir.
- Yardım sayfaları bağlantılı belgelere dönüşür.
- **Bitti:** `Help;` tıklanabilir bir belge açıyor.

### 0.7 Gerçek bilgisayar
- USB klavye ve fare (xHCI + HID). Yeni makinelerde bunsuz yazı yazılamaz.
- HD Audio: yeni bilgisayarlarda PC hoparlörü yok; `ses.rs` arkasına takılır.
- ACPI ile kapatma, farklı ekran kipleri.
- **Bitti:** ISO USB bellekten en az iki farklı bilgisayarda açılıyor, yazılıyor ve kapanıyor.

### 1.0
Yukarıdakiler sınanmış, Türkçe kullanım kılavuzu ve HolyC başlangıç dersi sistemin içinde.

## Karar bekleyenler

- **Kur'an okuyucu:** MescidOs'taki gibi istenirse 0.6'nın üstüne kurulur. MescidOs kaynağı bu
  bilgisayarda yok; metin yeniden alınıp doğrulanmalı.
- **JIT:** holyp'nin yol haritası 1.x'in yorumlayıcı kalacağını söylüyor. Gerekirse JIT burada,
  aynı bayt kodunun üstünde ayrı bir crate olur. Önce 0.4'teki oyunun gerçekten yavaş kalıp
  kalmadığı ölçülür.
- **Depo herkese açılsın mı:** Şimdilik gizli.

## Kapsam dışı

Ağ, çok kullanıcı, izinler, tarayıcı, BIOS açılışı, TempleOS programlarıyla tam uyum (özellikle
satır içi assembly).
