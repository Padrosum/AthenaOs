#!/usr/bin/env bash
# ISO üretir (UEFI): tools/iso.sh [dosya], olağanı dist/KatharsisOS.iso. Değişiklikler kapanınca silinir.
# EFI=dosya derlemek yerine onu kullanır; EK=dosya ISO köküne eklenir.
set -euo pipefail
cd "$(dirname "$0")/.."
cikti=${1:-dist/KatharsisOS.iso}
efi=${EFI:-target/x86_64-unknown-uefi/release/katharsisos.efi}
[ -n "${EFI:-}" ] || cargo cekirdek
kok=target/iso; rm -rf $kok; mkdir -p $kok "$(dirname "$cikti")"
[ -z "${EK:-}" ] || cp "$EK" $kok/
kb=$(( $(stat -c %s $efi) / 1024 + 1024 ))
truncate -s ${kb}K $kok/efi.img
mkfs.fat -n ATHENAOS $kok/efi.img >/dev/null
mmd -i $kok/efi.img ::EFI ::EFI/BOOT
mcopy -i $kok/efi.img $efi ::EFI/BOOT/BOOTX64.EFI
xorriso -as mkisofs -quiet -V ATHENAOS -o "$cikti" \
  -e efi.img -no-emul-boot -isohybrid-gpt-basdat $kok
ls -lh "$cikti"
