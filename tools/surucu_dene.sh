#!/usr/bin/env bash
# Çekirdeği `disk-dene` özelliğiyle derler; boş 64 MB'lık diski sırayla virtio, AHCI, NVMe ve 4K bloklu
# NVMe olarak bağlayıp açar (her biri en çok 30 sn), sonra yazılanları imajdan denetler.
# Kullanım: tools/surucu_dene.sh [virtio|ahci|nvme|nvme4k]...
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cekirdek --features disk-dene
d=target/dene; mkdir -p $d/esp/EFI/BOOT
cp target/x86_64-unknown-uefi/release/katharsisos.efi $d/esp/EFI/BOOT/BOOTX64.EFI
kod=${OVMF:-/usr/share/edk2/x64/OVMF_CODE.4m.fd}
hiz=(); [ -w /dev/kvm ] && hiz=(-enable-kvm -cpu host)
[ $# -gt 0 ] || set -- virtio ahci nvme nvme4k
# Her tür kendi klasöründe ve aynı anda; çıktılar sırayla yazılır.
dene() {
  local tur=$1 d=$d/$1 adim aygit sonuc l
  mkdir -p $d
  adim=1
  case $tur in
    virtio) aygit=(-device virtio-blk-pci,drive=sinama) ;;
    # q35'in yerleşik AHCI denetleyicisi.
    ahci) aygit=(-device ide-hd,drive=sinama,bus=ide.0) ;;
    nvme) aygit=(-device nvme,serial=s1,drive=sinama) ;;
    nvme4k) adim=8; aygit=(-device nvme,serial=s1,drive=sinama,logical_block_size=4096,physical_block_size=4096) ;;
    *) echo "bilinmeyen tür: $tur" >&2; exit 2 ;;
  esac
  echo "== $tur"
  cp "${kod/_CODE/_VARS}" $d/vars.fd
  rm -f $d/bos.img; truncate -s 64M $d/bos.img
  sonuc=
  # Açılış diski bootindex=0: ürün yazılımı sınama diskinden açmaya uğraşmasın.
  while IFS= read -r l; do
    echo "$l"; [[ $l == DISK-DENE* ]] && { sonuc=$l; break; }
  done < <(exec timeout 30 qemu-system-x86_64 -M q35 -nodefaults -vga std -m 512M "${hiz[@]}" \
    -drive if=pflash,format=raw,readonly=on,file="$kod" -drive if=pflash,format=raw,file=$d/vars.fd \
    -drive if=none,id=acilis,format=raw,readonly=on,file=fat:$d/../esp -device virtio-blk-pci,drive=acilis,bootindex=0 \
    -drive if=none,id=sinama,format=raw,file=$d/bos.img "${aygit[@]}" \
    -net none -display none -serial stdio)
  if [ -n "${!:-}" ]; then
    kill "$!" 2>/dev/null || true
    wait "$!" 2>/dev/null || true
  fi
  [[ $sonuc == "DISK-DENE TAMAM"* ]] || return 1
  # İmaj, yazılan bloklar dışında sıfır kalmalı.
  python3 - $d/bos.img $adim <<'PY'
import sys
S, n = 512, int(sys.argv[2])
desen = lambda uz, carp, xor: bytes(((i * carp) ^ (i >> 8) ^ (i >> 16) ^ xor) & 255 for i in range(uz))
ham = desen(2 * n * S + 2, 53, 17)
got = open(sys.argv[1], "rb").read()
ok = len(got) == 64 << 20
# Çekirdek hizasız tamponun başını adrese göre seçer: ham verinin 0. ya da 1. baytı.
adaylar = []
for kay in (0, 1):
    want = bytearray(64 << 20)
    for lba, veri in ((n, desen(n * S, 37, 0xA5)), (16, desen(1 << 20, 131, 0)),
                      (131072 - n, desen(n * S, 71, 0x5C)), (4096, ham[kay:kay + 2 * n * S])):
        want[lba * S:lba * S + len(veri)] = veri
    adaylar.append(want)
ok = ok and got in adaylar
print("imaj:", "TAMAM" if ok else "HATA")
sys.exit(not ok)
PY
}
pid=() hata=0
for tur; do
  dene "$tur" > "$d/$tur.txt" 2>&1 & pid+=($!)
done
for tur; do
  wait "${pid[0]}" || { hata=1; echo "HATA: $tur"; }
  pid=("${pid[@]:1}")
  cat "$d/$tur.txt"
done
exit $hata
