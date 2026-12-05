#!/usr/bin/env bash
# Wired Linux — automated install test in QEMU: nobody at the keyboard, no screen.
#
#   test/run.sh                  UEFI, no desktop (the quick one, a few minutes)
#   test/run.sh bios sway        firmware: uefi | bios · desktop: none gnome plasma xfce sway labwc
#   test/run.sh all              uefi/none, bios/none, uefi/gnome, uefi/sway
#
# For each case:
#   1. boots the newest ISO in out/ with an install.conf handed over through QEMU's fw_cfg:
#      the live system installs on a blank 20 GB virtio disk by itself and powers off
#   2. boots the installed disk: its one-shot self-test (selftest = true) checks that every
#      enabled service runs and the network is up, reports on the serial port, powers off
# Logs and disks: test/logs/<firmware>-<desktop>/. Exit code 0 = every case passed.
#
# The serial console of each VM is shown live (│ lines); SHOW=1 also opens the VM's screen.
# Env: OVMF=/usr/share/ovmf/OVMF.fd INSTALL_TIMEOUT=3600 BOOT_TIMEOUT=600 (seconds)
#      MIRROR=https://repo-fastly.voidlinux.org/current
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

OVMF=${OVMF:-/usr/share/ovmf/OVMF.fd}
INSTALL_TIMEOUT=${INSTALL_TIMEOUT:-3600}
BOOT_TIMEOUT=${BOOT_TIMEOUT:-600}
MIRROR=${MIRROR:-https://repo-fastly.voidlinux.org/current}

log() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }
die() { printf 'test/run.sh: %s\n' "$*" >&2; exit 2; }

# run QEMU in the background and show its serial log live until it exits
qpid=
trap '[ -n "$qpid" ] && kill "$qpid" 2>/dev/null' EXIT
trap 'exit 130' INT TERM
vm() {
    local timeout=$1 serial=$2; shift 2
    : > "$serial"
    timeout "$timeout" "$@" -serial "file:$serial" &
    qpid=$!
    tail --pid="$qpid" -n +1 -F "$serial" 2>/dev/null |
        sed -u 's/\x1b\[[0-9;=?]*[A-Za-z]//g; s/\r//g; /^[[:space:]]*$/d; s/^/    │ /'
    wait "$qpid" || true
    qpid=
}

case "${1:-}" in -h|--help) sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;; esac

command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found (sudo apt install qemu-system-x86)"
[ -w /dev/kvm ] || die "no access to /dev/kvm (are you in the kvm group?)"
ISO=$(ls -t out/wired-linux-*.iso 2>/dev/null | head -n 1)
[ -n "$ISO" ] || die "no ISO in out/ — run ./build.sh first"

# one CASE: firmware desktop -> 0 if it passed
one() {
    local fw=$1 desktop=$2
    local dir="test/logs/$fw-$desktop"
    rm -rf "$dir"
    mkdir -p "$dir"
    truncate -s 20G "$dir/disk.img"
    cat > "$dir/install.conf" <<EOC
# test/run.sh — throwaway VM, throwaway passwords
disk = "/dev/vda"
root_password = "wired"
user = "test"
user_password = "wired"
desktop = "$desktop"
hostname = "wired-test"
timezone = "UTC"
mirror = "$MIRROR"
selftest = true
EOC
    local q=(qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 4G -no-reboot
        -drive "file=$dir/disk.img,format=raw,if=none,id=hd0" -device virtio-blk-pci,drive=hd0,bootindex=2
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0,romfile=)
    [ -n "${SHOW:-}" ] || q+=(-display none)
    if [ "$fw" = uefi ]; then
        [ -f "$OVMF" ] || die "missing $OVMF (sudo apt install ovmf)"
        q+=(-bios "$OVMF")
    fi

    log "[$fw/$desktop] installing from ${ISO##*/} (log: $dir/install.log)"
    local t0=$SECONDS
    vm "$INSTALL_TIMEOUT" "$dir/install.log" "${q[@]}" \
        -drive "file=$ISO,media=cdrom,if=none,id=cd0,readonly=on" -device ide-cd,drive=cd0,bootindex=1 \
        -fw_cfg "name=opt/wired/install.conf,file=$dir/install.conf"
    if ! grep -q 'WIRED-INSTALL: OK' "$dir/install.log"; then
        log "[$fw/$desktop] FAIL: install ($((SECONDS - t0)) s) — last lines:"
        tail -n 15 "$dir/install.log" | tr -d '\r' | sed 's/^/    /'
        return 1
    fi
    log "[$fw/$desktop] installed in $((SECONDS - t0)) s; booting it (log: $dir/boot.log)"

    t0=$SECONDS
    vm "$BOOT_TIMEOUT" "$dir/boot.log" "${q[@]}"
    tr -d '\r' < "$dir/boot.log" | sed -n '/WIRED-SELFTEST: begin/,/WIRED-SELFTEST: \(PASS\|FAIL\)/p' | sed 's/^/    /'
    if grep -q 'WIRED-SELFTEST: PASS' "$dir/boot.log"; then
        log "[$fw/$desktop] PASS (first boot: $((SECONDS - t0)) s)"
        return 0
    fi
    grep -q 'WIRED-SELFTEST' "$dir/boot.log" || log "[$fw/$desktop] no self-test report: the installed system didn't come up"
    log "[$fw/$desktop] FAIL: first boot"
    return 1
}

cases=()
case "${1:-uefi}" in
    all) cases=("uefi none" "bios none" "uefi gnome" "uefi sway") ;;
    uefi|bios) cases=("${1:-uefi} ${2:-none}") ;;
    *) die "usage: test/run.sh [uefi|bios] [desktop] | all" ;;
esac

passed=0 failed=()
for c in "${cases[@]}"; do
    if one $c; then passed=$((passed + 1)); else failed+=("$c"); fi
done
echo
log "$passed/${#cases[@]} passed${failed:+ — failed: ${failed[*]}}"
[ ${#failed[@]} -eq 0 ]
