# Donanım

Aşağıdaki sürücüler QEMU'da sınandı. Gerçek donanımda yalnız bir bilgisayarda, ThinkPad E16 Gen 1'de denendi.
Başka bir bilgisayarda denersen sonucu [bildir](https://github.com/Padrosum/KatharsisOS/issues).

| Parça | Durum |
|---|---|
| Ekran (UEFI GOP), en az 640x480 | Var; çalışma alanı Ayarlar > Ekran'dan seçilir |
| PS/2 klavye ve fare, ThinkPad TrackPoint | Var |
| USB klavye, fare ve bellek (xHCI) | Var |
| SATA (AHCI), NVMe, virtio disk | Var; USB'den açılınca hiç kullanılmaz |
| Ağ: virtio-net, e1000, e1000e | Var |
| Ses: PC hoparlörü, HD Audio | Var; düzey yalnız ses kartında değişir |
| Pil göstergesi (ACPI) | Var; yalnız QEMU'da sahte tabloyla denendi |
| I2C dokunmatik yüzey | Yok |
| Wi-Fi: MediaTek MT7921 | Var (WPA2/WPA3); gerçek kartta internete bağlandı |
| Ağ: Realtek RTL8168g/8168h | Var; ThinkPad E16 Gen 1'de denendi |
| Öteki Realtek ağ ve Wi-Fi kartları | Yok |

## ThinkPad E16 Gen 1 (AMD, 21JT)

Sistem bu bilgisayarda USB'den açıldı ve özellikleri denendi (26 Aralık 2026).

| Parça | Durum |
|---|---|
| Klavye, TrackPoint | Çalışıyor (PS/2) |
| USB bellek, USB alıcılı klavye ve fare | Çalışıyor (AMD xHCI) |
| 1920x1200 ekran | 2 kat büyütme, kenarlarda siyah boşluk |
| Micron NVMe SSD | Dokunulmaz |
| Touchpad (Synaptics, I2C) | Çalışmaz; TrackPoint ya da USB fare kullan |
| Wi-Fi (MediaTek 7921) | Çalışıyor: 26 Aralık 2026'da internete bağlandı |
| Kablolu ağ (Realtek 8168h) | Denendi |
| Ses (AMD HD Audio) | Denendi |
| Pil göstergesi, klavyenin ses tuşları | Denenmedi |

Açılış: F12 ile önyükleme menüsü, USB belleği seç. Secure Boot kapalı olmalı.
