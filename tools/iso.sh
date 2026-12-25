#!/usr/bin/env bash
# dist/RustTemple.iso üretir (UEFI; USB belleğe de doğrudan yazılabilir).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cekirdek
efi=target/x86_64-unknown-uefi/release/rusttemple.efi
kok=target/iso; rm -rf $kok; mkdir -p $kok dist
kb=$(( $(stat -c %s $efi) / 1024 + 1024 ))
truncate -s ${kb}K $kok/efi.img
mkfs.fat -n RUSTTEMPLE $kok/efi.img >/dev/null
mmd -i $kok/efi.img ::EFI ::EFI/BOOT
mcopy -i $kok/efi.img $efi ::EFI/BOOT/BOOTX64.EFI
xorriso -as mkisofs -quiet -V RUSTTEMPLE -o dist/RustTemple.iso \
  -e efi.img -no-emul-boot -isohybrid-gpt-basdat $kok
ls -lh dist/RustTemple.iso
