#!/usr/bin/env bash
# Derler ve QEMU penceresinde açar. Ek seçenekler QEMU'ya geçer.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cekirdek
d=target/esp; mkdir -p $d/EFI/BOOT
cp target/x86_64-unknown-uefi/release/katharsisos.efi $d/EFI/BOOT/BOOTX64.EFI
kod=${OVMF:-/usr/share/edk2/x64/OVMF_CODE.4m.fd}
cp "${kod/_CODE/_VARS}" target/vars.fd
# Disk virtio: OVMF, QEMU 11'in ATA/SATA diskinde çekirdeğe gelmeden takılabiliyor.
# /Home diski: yoksa yaratılır, varsa olduğu gibi takılır. `cargo clean` silmesin diye target
# dışındadır; eskiden target/home.img idi, varsa bir kez kopyalanır.
ev=${EV_DISKI:-kalici/home.img}
if [ ! -e "$ev" ]; then
  mkdir -p "$(dirname "$ev")"
  if [ "$(realpath -m "$ev")" = "$(realpath -m kalici/home.img)" ] && [ -e target/home.img ]; then
    cp --sparse=always target/home.img "$ev"
  fi
  [ -e "$ev" ] || tools/disk.sh "$ev"
fi
case ${EV_TURU:-virtio} in
  virtio) aygit=(-device virtio-blk-pci,drive=ev) ;;
  sata) aygit=(-device ide-hd,drive=ev,bus=ide.0) ;;
  nvme) aygit=(-device nvme,drive=ev,serial=ev) ;;
  usb) aygit=(-device qemu-xhci,id=evusb -device usb-storage,drive=ev,bus=evusb.0) ;;
  *) echo "EV_TURU virtio, sata, nvme ya da usb olmalı" >&2; exit 1 ;;
esac
# İnternet QEMU'nun kendi ağından gelir, yönetici izni gerekmez. AG_KARTI=yok kartsız açar.
case ${AG_KARTI:-virtio-net-pci} in
  yok) ag=(-net none) ;;
  *) ag=(-nic "user,model=${AG_KARTI:-virtio-net-pci}") ;;
esac
# USB tablet: imleç pencereye girince izlenir. PS/2 fare yakalama ister, Wayland'da takılabiliyor.
fare=(-device qemu-xhci,id=fare -device usb-tablet,bus=fare.0)
hiz=(); [ -w /dev/kvm ] && hiz=(-enable-kvm -cpu host)
exec qemu-system-x86_64 -M q35 -nodefaults -vga std -m 1G -rtc base=localtime "${hiz[@]}" \
  -drive if=pflash,format=raw,readonly=on,file="$kod" \
  -drive if=pflash,format=raw,file=target/vars.fd \
  -drive if=none,id=acilis,format=raw,file=fat:rw:$d -device virtio-blk-pci,drive=acilis,bootindex=0 \
  -drive if=none,id=ev,format=raw,file="$ev" "${aygit[@]}" "${fare[@]}" "${ag[@]}" -serial stdio \
  -audiodev pipewire,id=ses -machine pcspk-audiodev=ses "$@"
