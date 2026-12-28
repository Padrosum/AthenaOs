#!/usr/bin/env bash
# KatharsisOS'u kalıcı diskle açar: sistemdeki değişiklikler kapanınca silinmez.
# Disk imajı kalici/home.img'dir (FAT32, ATHENAOS); yoksa yaratılır, varsa olduğu gibi kullanılır.
#
#   tools/kalici.sh [virtio|sata|nvme|usb]   aç (varsayılan virtio); ek seçenekler QEMU'ya geçer
#   tools/kalici.sh liste                    /Home'daki dosyalar
#   tools/kalici.sh koy <dosya>...           Linux'tan /Home'a kopyala
#   tools/kalici.sh al <ad> [klasör]         /Home'dan Linux'a kopyala (var olanın üstüne yazmaz)
#
# Başka imaj: EV_DISKI=yol/disk.img tools/kalici.sh
set -euo pipefail
dur() { echo "kalici.sh: $*" >&2; exit 1; }
kok=$(cd "$(dirname "$0")/.." && pwd)
img=$(realpath -m -- "${EV_DISKI:-$kok/kalici/home.img}")
bolum=$img@@1048576 # disk.sh bölümü 1 MB'tan başlatır

hazir() { # sistem açıkken imaja dışarıdan dokunmak dosyaları bozar
  [ -e "$img" ] || dur "disk henüz yok, önce bir kez aç: tools/kalici.sh"
  qemu-io -f raw -c quit "$img" >/dev/null 2>&1 || dur "KatharsisOS açık (ya da imaj okunamıyor); önce ShutDown; ile kapat"
}

is=${1:-virtio}
case $is in
  virtio | sata | nvme | usb)
    EV_DISKI=$img EV_TURU=$is exec "$kok/tools/calistir.sh" "${@:2}" ;;
  liste)
    hazir
    mdir -/ -i "$bolum" ::/ ;;
  koy)
    [ $# -ge 2 ] || dur "kullanım: tools/kalici.sh koy <dosya>..."
    hazir
    # mtools kısa Türkçe adları bozuyor (ş.txt -> s.txt); kurulum aracı doğru yazar.
    gecici=$(mktemp -d)
    trap 'rm -rf -- "$gecici"' EXIT
    cp -r -- "${@:2}" "$gecici/"
    ruby "$kok/tools/kurulum.rb" geri-yukle "$img" "$gecici" ;;
  al)
    { [ $# -ge 2 ] && [ $# -le 3 ]; } || dur "kullanım: tools/kalici.sh al <ad> [klasör]"
    hazir
    hedef=${3:-.}
    [ -d "$hedef" ] || dur "klasör yok: $hedef"
    ad=$(basename -- "$2")
    [ ! -e "$hedef/$ad" ] || dur "zaten var, dokunulmadı: $hedef/$ad"
    mcopy -s -i "$bolum" -- "::/${2#/}" "$hedef/" ;;
  *) sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "$0"; exit 1 ;;
esac
