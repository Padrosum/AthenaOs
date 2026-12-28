#!/usr/bin/env bash
# dist/ içine yayımlanacak dosyaları üretir: ISO, USB imajı, lisanslar, SHA-256 özetleri.
set -euo pipefail
cd "$(dirname "$0")/.."
surum=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
grep -q "KatharsisOS $surum\\$" disk/Adam.HC || { echo "disk/Adam.HC sürümü $surum değil" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Kaydedilmemiş değişiklik var; sürüm commit'ten çıkar" >&2; exit 1; }
hedef=dist/$surum
[ ! -e "$hedef" ] || { echo "$hedef zaten var" >&2; exit 1; }
gecici=target/surum/dosyalar; rm -rf $gecici; mkdir -p $gecici dist
# Çekirdekte bu bilgisayarın klasör yolları kalmasın.
cargo --config "target.x86_64-unknown-uefi.rustflags=[\"--remap-path-prefix=$HOME=/kaynak\"]" \
  cekirdek --locked --target-dir target/surum
efi=target/surum/x86_64-unknown-uefi/release/katharsisos.efi
! grep -aqF "$HOME" $efi || { echo "çekirdekte $HOME yolu kalmış" >&2; exit 1; }
tools/lisanslar.py > $gecici/LISANSLAR.txt
EFI=$efi EK=$gecici/LISANSLAR.txt tools/iso.sh $gecici/KatharsisOS-$surum.iso
ruby tools/kurulum.rb imaj --sifresiz --efi $efi $gecici/KatharsisOS-$surum-usb.img
mcopy -i $gecici/KatharsisOS-$surum-usb.img@@$((512 * $(sfdisk -J $gecici/KatharsisOS-$surum-usb.img | python3 -c '
import json, sys
print(json.load(sys.stdin)["partitiontable"]["partitions"][-1]["start"])'))) $gecici/LISANSLAR.txt ::/LISANSLAR.txt
xz -T0 -k $gecici/KatharsisOS-$surum-usb.img
mv $gecici/KatharsisOS-$surum-usb.img target/surum/KatharsisOS-$surum-usb.img  # sınamak için
(cd $gecici && sha256sum -- * > SHA256SUMS)
mv $gecici "$hedef"
ls -lh "$hedef"
