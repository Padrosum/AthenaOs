#!/usr/bin/env bash
# Çekirdeği `disk-dene` özelliğiyle derler, boş 64 MB'lık virtio diskle açar (en çok 15 sn), seri çıktıyı basar.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cekirdek --features disk-dene
d=target/dene; mkdir -p $d/esp/EFI/BOOT
cp target/x86_64-unknown-uefi/release/rusttemple.efi $d/esp/EFI/BOOT/BOOTX64.EFI
kod=${OVMF:-/usr/share/edk2/x64/OVMF_CODE.4m.fd}
cp "${kod/_CODE/_VARS}" $d/vars.fd
rm -f $d/bos.img; truncate -s 64M $d/bos.img
hiz=(); [ -w /dev/kvm ] && hiz=(-enable-kvm -cpu host)
while IFS= read -r l; do
  echo "$l"; [[ $l == DISK-DENE* ]] && break
done < <(exec timeout 15 qemu-system-x86_64 -M q35 -nodefaults -vga std -m 512M "${hiz[@]}" \
  -drive if=pflash,format=raw,readonly=on,file="$kod" -drive if=pflash,format=raw,file=$d/vars.fd \
  -drive if=virtio,format=raw,file=fat:rw:$d/esp -drive if=virtio,format=raw,file=$d/bos.img \
  -net none -display none -serial stdio)
kill $! 2>/dev/null || true
