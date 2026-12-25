#!/usr/bin/env bash
# Kalıcı disk imajı üretir: MBR ve tek FAT32 bölümü, etiketi RUSTTEMPLE (çekirdek /Home yapar).
# Kullanım: tools/disk.sh [dosya] [MB]    (varsayılan: kalici/home.img, 256)
# Kök yetkisi istemez; var olan bir yola ve /dev altına dokunmaz.
set -euo pipefail
dur() { echo "disk.sh: $*" >&2; exit 1; }

[ $# -le 2 ] || dur "kullanım: tools/disk.sh [dosya] [MB]"
img=${1:-$(cd "$(dirname "$0")/.." && pwd)/kalici/home.img}
mb=${2:-256}
[[ $mb =~ ^[1-9][0-9]{0,6}$ ]] && [ "$mb" -le 2097151 ] || dur "boyut 1-2097151 arası MB olmalı: $mb"
[ "$mb" -ge 34 ] || dur "$mb MB ile FAT32 olmaz (en az 65525 küme); en az 34 MB ver"
[ ! -e "$img" ] && [ ! -L "$img" ] || dur "zaten var, dokunulmadı: $img"
case $(realpath -m -- "$img") in /dev | /dev/*) dur "/dev altına yazılmaz: $img" ;; esac

# İmaj geçici adla kurulur, ancak tamamlanınca asıl adını alır: yarım dosya kalmaz.
dizin=$(dirname -- "$img")
mkdir -p -- "$dizin"
gecici=$(mktemp -- "$dizin/.disk.XXXXXX")
trap 'rm -f -- "$gecici"' EXIT
truncate -s "${mb}M" -- "$gecici"
echo "start=2048, size=$((mb * 2048 - 2048)), type=c" | sfdisk -q --label dos -- "$gecici"
mkfs.fat -F 32 -n RUSTTEMPLE -h 2048 --offset 2048 -- "$gecici" >/dev/null

# Küme sayısı 65525'in altındaysa Linux ve çekirdek bunu FAT32 saymaz; BPB'den doğrula.
oku() { od -An -t "u$2" -j $((2048 * 512 + $1)) -N "$2" -- "$gecici" | tr -d ' '; }
kume=$((($(oku 32 4) - $(oku 14 2) - $(oku 16 1) * $(oku 36 4)) / $(oku 13 1)))
[ "$kume" -ge 65525 ] || dur "$mb MB ile FAT32 olmaz: $kume küme (en az 65525)"

chmod "$(printf %o $((0666 & ~$(umask))))" -- "$gecici"
mv -n -T -- "$gecici" "$img"
[ ! -e "$gecici" ] || dur "bu arada oluşmuş, dokunulmadı: $img"
echo "disk hazır: $img ($mb MB, FAT32, RUSTTEMPLE)"
