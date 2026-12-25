#!/usr/bin/env bash
# Derler ve QEMU penceresinde açar. Ek seçenekler QEMU'ya geçer.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cekirdek
d=target/esp; mkdir -p $d/EFI/BOOT
cp target/x86_64-unknown-uefi/release/rusttemple.efi $d/EFI/BOOT/BOOTX64.EFI
kod=${OVMF:-/usr/share/edk2/x64/OVMF_CODE.4m.fd}
cp "${kod/_CODE/_VARS}" target/vars.fd
# Disk virtio: OVMF, QEMU 11'in ATA/SATA diskinde çekirdeğe gelmeden takılabiliyor.
# /Home diski: yoksa yaratılır, varsa olduğu gibi takılır.
ev=target/home.img
[ -e "$ev" ] || tools/disk.sh "$ev"
hiz=(); [ -w /dev/kvm ] && hiz=(-enable-kvm -cpu host)
exec qemu-system-x86_64 -M q35 -nodefaults -vga std -m 1G -rtc base=localtime "${hiz[@]}" \
  -drive if=pflash,format=raw,readonly=on,file="$kod" \
  -drive if=pflash,format=raw,file=target/vars.fd \
  -drive if=virtio,format=raw,file=fat:rw:$d \
  -drive if=virtio,format=raw,file="$ev" -net none -serial stdio \
  -audiodev pipewire,id=ses -machine pcspk-audiodev=ses "$@"
