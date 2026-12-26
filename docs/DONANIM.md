# Donanım

Aşağıdaki sürücüler QEMU'da sınandı, gerçek bilgisayar denemesi sürüyor.

| Parça | Durum |
|---|---|
| Ekran (UEFI GOP), en az 640x480 | Var; çalışma alanı Ayarlar > Ekran'dan seçilir |
| PS/2 klavye ve fare, ThinkPad TrackPoint | Var |
| USB klavye, fare ve bellek (xHCI) | Var |
| SATA (AHCI), NVMe, virtio disk | Var; USB'den açılınca hiç kullanılmaz |
| Ağ: virtio-net, e1000, e1000e | Var |
| Ses: PC hoparlörü, HD Audio | Var |
| I2C dokunmatik yüzey | Yok |
| Wi-Fi: MediaTek MT7921 | WPA2/WPA3 ile bağlanma; sahte kartla sınandı. Gerçek kartta yalnız el sıkışma (`WifiTest(1)`) görüldü |
| Realtek ağ, öteki Wi-Fi kartları | Yok |

## ThinkPad E16 Gen 1 (AMD, 21JT)

Linux'tan okunan donanım listesine göre beklenen; henüz üzerinde açılmadı.

| Parça | Beklenen |
|---|---|
| Klavye, TrackPoint | Çalışmalı (PS/2) |
| USB bellek, USB alıcılı klavye ve fare | Çalışmalı (AMD xHCI) |
| 1920x1200 ekran | 2 kat büyütme, kenarlarda siyah boşluk |
| Micron NVMe SSD | Dokunulmaz |
| Touchpad (Synaptics, I2C) | Çalışmaz; TrackPoint ya da USB fare kullan |
| Kablolu ağ (Realtek 8168), Wi-Fi (MediaTek 7921) | Çalışmaz: bu bilgisayarda internet yok |
| Ses (AMD HD Audio) | Belirsiz |

Açılış: F12 ile önyükleme menüsü, USB belleği seç. Secure Boot kapalı olmalı.
