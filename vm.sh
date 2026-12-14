#!/usr/bin/env bash
# Wired Linux — test VM (QEMU + KVM, UEFI, virgl 3D, USB tablet mouse, PipeWire audio)
#
#   ./vm.sh          boot the installed system from disk.img
#   ./vm.sh iso      boot the newest ISO in out/ (disk.img attached, to install on)
#   ./vm.sh new      fresh 20 GB disk.img, then boot the ISO
#
# Env: RAM=4G CPUS=4 DISK=disk.img OVMF=/usr/share/ovmf/OVMF.fd GL=0 (no virgl)
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

RAM=${RAM:-4G}
CPUS=${CPUS:-4}
DISK=${DISK:-disk.img}
OVMF=${OVMF:-/usr/share/ovmf/OVMF.fd}
[ -f "$OVMF" ] || OVMF=/usr/share/edk2/x64/OVMF.4m.fd
[ -f "$OVMF" ] || { echo "missing OVMF firmware (install edk2-ovmf)"; exit 1; }

case "${1:-}" in
    new) rm -f "$DISK"; truncate -s 20G "$DISK"; set -- iso ;;
esac
[ -f "$DISK" ] || truncate -s 20G "$DISK"

# explicit bootindex: without it OVMF (no saved NVRAM with -bios) may try PXE first;
# romfile= drops the NIC's iPXE ROM so network boot never gets in the way
args=(-enable-kvm -cpu host -smp "$CPUS" -m "$RAM" -bios "$OVMF"
      -drive "file=$DISK,format=raw,if=none,id=hd0" -device virtio-blk-pci,drive=hd0,bootindex=2
      -netdev user,id=net0 -device virtio-net-pci,netdev=net0,romfile=
      -device qemu-xhci -device usb-tablet)
DISPLAY_QEMU=${DISPLAY_QEMU:-gtk}
if ! qemu-system-x86_64 -display help 2>&1 | grep -qw "$DISPLAY_QEMU"; then
    echo "QEMU has no $DISPLAY_QEMU display: using the serial console (DISPLAY_QEMU=sdl for another)"
    args+=(-display none -monitor none -serial stdio)
elif [ "${GL:-1}" = 1 ] && qemu-system-x86_64 -device help 2>/dev/null | grep -q 'virtio-vga-gl'; then
    args+=(-device virtio-vga-gl -display "$DISPLAY_QEMU",gl=on)
else
    args+=(-vga std -display "$DISPLAY_QEMU")
fi
# only an audio driver this QEMU has (PipeWire needs QEMU 8.1+, and a headless build may have none)
audio=
if qemu-system-x86_64 -audiodev help 2>/dev/null | grep -qx pipewire; then
    audio=pipewire
elif qemu-system-x86_64 -audiodev help 2>/dev/null | grep -qx pa; then
    audio=pa
fi
if [ -n "$audio" ]; then
    args+=(-audiodev "$audio,id=snd0" -device intel-hda -device hda-duplex,audiodev=snd0)
fi

if [ "${1:-}" = iso ]; then
    iso=$(ls -t out/wired-linux-*.iso 2>/dev/null | head -1)
    [ -n "$iso" ] || { echo "no ISO in out/ — run ./build.sh first"; exit 1; }
    echo "booting $iso"
    args+=(-drive "file=$iso,media=cdrom,if=none,id=cd0,readonly=on" -device ide-cd,drive=cd0,bootindex=1)
fi
exec qemu-system-x86_64 "${args[@]}"
