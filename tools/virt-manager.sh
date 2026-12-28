#!/usr/bin/env bash
# KatharsisOS'u virt-manager'a makine olarak ekler: internet, kalıcı /Home diski ve ses hazır gelir.
# Kök yetkisi istemez; makine kullanıcı oturumundadır (virt-manager'da "QEMU/KVM Kullanıcı oturumu").
#
#   tools/virt-manager.sh           ISO'yu üretir, makine yoksa ekler, penceresini açar
#   tools/virt-manager.sh kaldir    makineyi listeden siler; /Home diski ve ISO kalır
#
# Makinenin adı KatharsisOS'tur; başka ad: AD=Deneme tools/virt-manager.sh
set -euo pipefail
dur() { echo "virt-manager.sh: $*" >&2; exit 1; }
cd "$(dirname "$0")/.."
ad=${AD:-KatharsisOS}
v=(virsh -q -c qemu:///session)
command -v virsh virt-install >/dev/null || dur "libvirt ve virt-install gerekir"
durum=$("${v[@]}" domstate "$ad" 2>/dev/null || true)

case ${1:-} in
  kaldir)
    [ -n "$durum" ] || dur "$ad adında makine yok"
    [ -z "$("${v[@]}" list --name | grep -Fx -- "$ad" || true)" ] || dur "$ad açık, önce ShutDown; ile kapat"
    "${v[@]}" undefine "$ad" --nvram
    exit ;;
  "") ;;
  *) sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "$0"; exit 1 ;;
esac

if ! "${v[@]}" list --name | grep -qFx -- "$ad"; then
  tools/iso.sh
  if [ -z "$durum" ]; then
    ev=$(realpath -m -- "${EV_DISKI:-kalici/home.img}")
    [ -e "$ev" ] || tools/disk.sh "$ev"
    # ISO virtio diskten açılır: OVMF, QEMU 11'in SATA aygıtlarında çekirdeğe gelmeden takılabiliyor.
    virt-install --connect qemu:///session --name "$ad" --osinfo generic --memory 1024 --vcpus 1 \
      --machine q35 --cpu host-passthrough --import --noautoconsole --noreboot \
      --boot uefi,firmware.feature0.name=secure-boot,firmware.feature0.enabled=no \
      --disk "path=$PWD/dist/KatharsisOS.iso,device=disk,bus=virtio,format=raw,readonly=on,boot.order=1" \
      --disk "path=$ev,bus=virtio,format=raw" \
      --network user,model=virtio --video vga --graphics spice --sound ich9 --clock offset=localtime
  fi
  "${v[@]}" list --name | grep -qFx -- "$ad" || "${v[@]}" start "$ad"
fi
[ -n "${PENCERESIZ:-}" ] || exec virt-manager --connect qemu:///session --show-domain-console "$ad"
