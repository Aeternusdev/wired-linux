#!/usr/bin/env bash
# Wired Linux — automated install tests in QEMU: nobody at the keyboard, no screen.
#
#   test/run.sh                       UEFI, no desktop (the quick one, a few minutes)
#   test/run.sh bios sway             firmware: uefi | bios · desktop: none gnome plasma xfce sway labwc
#   test/run.sh uefi none btrfs,luks  + options: btrfs luks zram file partition noswap steam
#   test/run.sh disks                 the disk options without a desktop (btrfs, LUKS, swap kinds)
#   test/run.sh all                   everything: every desktop, both firmwares, the disk options
#   test/run.sh nonet                 no network: the installer must stop before touching the disk
#
# For each case:
#   1. boots the newest ISO in out/ with an install.conf handed over through QEMU's fw_cfg: the
#      live system checks its own tools, installs on a blank 20 GB virtio disk and powers off
#   2. boots the installed disk (typing the LUKS passphrase on the serial console when asked):
#      its one-shot self-test (selftest = true) checks the services, the network, the root
#      filesystem, swap, snapshots, Steam..., reports on the serial port and powers off
# Logs and disks: test/logs/<case>/. Exit code 0 = every case passed.
#
# The serial console of each VM is shown live (│ lines); SHOW=1 also opens the VM's screen.
# Env: OVMF=/usr/share/edk2/x64/OVMF.4m.fd INSTALL_TIMEOUT=3600 BOOT_TIMEOUT=600 (seconds)
#      MIRROR=<url>: unset, the VMs use https://geo.mirror.pkgbuild.com through a local cache
#      (test/pacman-cache.py, in cache/pacman/): a package is downloaded once, again only when it
#      changes, and its old versions are deleted; NOCACHE=1 goes to the mirror directly
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

OVMF=${OVMF:-/usr/share/edk2/x64/OVMF.4m.fd}
[ -f "$OVMF" ] || [ ! -f /usr/share/ovmf/OVMF.fd ] || OVMF=/usr/share/ovmf/OVMF.fd
INSTALL_TIMEOUT=${INSTALL_TIMEOUT:-3600}
BOOT_TIMEOUT=${BOOT_TIMEOUT:-600}
UPSTREAM=https://geo.mirror.pkgbuild.com
MIRROR=${MIRROR:-}
[ -n "$MIRROR" ] || [ -z "${NOCACHE:-}" ] || MIRROR=$UPSTREAM
PASSPHRASE=wired-test-luks

log() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }
die() { printf 'test/run.sh: %s\n' "$*" >&2; exit 2; }

case "${1:-}" in -h|--help) sed -n '2,/^set -euo/{/^set -euo/d; s/^# \{0,1\}//; p}' "$0"; exit 0 ;; esac

# QEMU in the background, its serial port through a pair of pipes: everything it prints goes
# to SERIAL (shown live), and ANSWER is typed in when a passphrase prompt shows up.
qpid= cpid= xpid=
trap '[ -n "$qpid" ] && kill "$qpid" 2>/dev/null; [ -n "$cpid" ] && kill "$cpid" 2>/dev/null; [ -n "$xpid" ] && kill "$xpid" 2>/dev/null; true' EXIT
trap 'exit 130' INT TERM
vm() { # vm TIMEOUT SERIAL ANSWER QEMU-ARGS...
    local timeout=$1 serial=$2 answer=$3; shift 3
    local pipe="${serial%.log}.serial"
    rm -f "$pipe.in" "$pipe.out"
    mkfifo "$pipe.in" "$pipe.out"
    : > "$serial"
    rm -f "${serial%.log}.no-poweroff"
    timeout "$timeout" "$@" -chardev "pipe,id=ser0,path=$pipe" -serial chardev:ser0 &
    qpid=$!
    # read-write open: never blocks, never sees EOF; stopped once QEMU is gone
    cat <>"$pipe.out" >"$serial" &
    cpid=$!
    # the VM reported and should power off by itself; if it doesn't within 2 minutes, it's stopped
    # (and the case fails: the system doesn't shut down)
    (
        set +o pipefail
        tail --pid="$qpid" -n +1 -F "$serial" 2>/dev/null |
            grep -q -m 1 -E 'WIRED-(SELFTEST: (PASS|FAIL)|INSTALL: (OK|FAIL))' || exit 0
        for _ in $(seq "${POWEROFF_WAIT:-120}"); do
            kill -0 "$qpid" 2>/dev/null || exit 0
            sleep 1
        done
        touch "${serial%.log}.no-poweroff"
        kill "$qpid"
    ) &
    if [ -n "$answer" ]; then
        (
            set +o pipefail    # tail ends on SIGPIPE once grep has seen the prompt
            tail --pid="$qpid" -n +1 -F "$serial" 2>/dev/null | grep -q -m 1 -i 'passphrase' &&
                sleep 2 && printf '%s\n' "$answer" > "$pipe.in"
        ) &
    fi
    tail --pid="$qpid" -n +1 -F "$serial" 2>/dev/null |
        sed -u 's/\x1b\[[0-9;=?]*[A-Za-z]//g; s/\r//g; /^[[:space:]]*$/d; s/^/    │ /'
    wait "$qpid" || true
    qpid=
    sleep 1
    kill "$cpid" 2>/dev/null || true
    wait "$cpid" 2>/dev/null || true
    cpid=
    rm -f "$pipe.in" "$pipe.out"
}

command -v qemu-system-x86_64 >/dev/null || die "qemu-system-x86_64 not found (sudo apt install qemu-system-x86)"
[ -w /dev/kvm ] || die "no access to /dev/kvm (are you in the kvm group?)"
ISO=$(ls -t out/wired-linux-*.iso 2>/dev/null | head -n 1)
[ -n "$ISO" ] || die "no ISO in out/ — run ./build.sh first"

# one case: FIRMWARE DESKTOP [OPTIONS] -> 0 if it passed
one() {
    local fw=$1 desktop=$2 opts=${3:-}
    local name="$fw-$desktop${opts:+-${opts//,/+}}"
    local dir="test/logs/$name"
    rm -rf "$dir"
    mkdir -p "$dir"
    truncate -s 20G "$dir/disk.img"
    local extra="" answer=""
    for o in ${opts//,/ }; do
        case "$o" in
            btrfs) extra+=$'filesystem = "btrfs"\n' ;;
            luks)  extra+=$'encrypt = true\n'"encrypt_password = \"$PASSPHRASE\""$'\n'
                   # the passphrase prompt (and everything else) on the serial port
                   extra+=$'kernel_params = "console=tty0 console=ttyS0,115200"\n'
                   answer=$PASSPHRASE ;;
            zram)  extra+=$'swap = "zram"\n' ;;
            file)  extra+=$'swap = "file"\nswap_mib = 1024\n' ;;
            partition) extra+=$'swap = "partition"\nswap_mib = 1024\n' ;;
            noswap) extra+=$'swap = "none"\n' ;;
            steam) extra+=$'steam = true\n' ;;
            *) die "unknown option $o (btrfs luks zram file partition noswap steam)" ;;
        esac
    done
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
${extra}
EOC
    local q=(qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 4G -no-reboot
        -drive "file=$dir/disk.img,format=raw,if=none,id=hd0" -device virtio-blk-pci,drive=hd0,bootindex=2
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0,romfile=)
    [ -n "${SHOW:-}" ] || q+=(-display none)
    if [ "$fw" = uefi ]; then
        [ -f "$OVMF" ] || die "missing $OVMF (pacman -S edk2-ovmf)"
        q+=(-bios "$OVMF")
    fi

    log "[$name] installing from ${ISO##*/} (log: $dir/install.log)"
    local t0=$SECONDS
    vm "$INSTALL_TIMEOUT" "$dir/install.log" "" "${q[@]}" \
        -drive "file=$ISO,media=cdrom,if=none,id=cd0,readonly=on" -device ide-cd,drive=cd0,bootindex=1 \
        -fw_cfg "name=opt/wired/install.conf,file=$dir/install.conf"
    if [ -e "$dir/install.no-poweroff" ]; then
        log "[$name] FAIL: the install finished, but the live system didn't power off"
        return 1
    fi
    if grep -q 'WIRED-LIVE: FAIL' "$dir/install.log"; then
        log "[$name] FAIL: the live system's tools: $(grep -a 'WIRED-LIVE: FAIL' "$dir/install.log" | tr -d '\r')"
        return 1
    fi
    if ! grep -q 'WIRED-INSTALL: OK' "$dir/install.log"; then
        log "[$name] FAIL: install ($((SECONDS - t0)) s) — last lines:"
        tail -n 15 "$dir/install.log" | tr -d '\r' | sed 's/^/    /'
        return 1
    fi
    log "[$name] installed in $((SECONDS - t0)) s; booting it (log: $dir/boot.log)"

    t0=$SECONDS
    vm "$BOOT_TIMEOUT" "$dir/boot.log" "$answer" "${q[@]}"
    if [ -e "$dir/boot.no-poweroff" ]; then
        log "[$name] FAIL: the self-test passed, but the system didn't power off"
        return 1
    fi
    if grep -q 'WIRED-SELFTEST: PASS' "$dir/boot.log"; then
        log "[$name] PASS (first boot: $((SECONDS - t0)) s)"
        return 0
    fi
    grep -q 'WIRED-SELFTEST' "$dir/boot.log" || log "[$name] no self-test report: the installed system didn't come up"
    log "[$name] FAIL: first boot — $(grep -a 'WIRED-SELFTEST: FAIL' "$dir/boot.log" | tr -d '\r')"
    return 1
}

nonet() {
    local dir=test/logs/nonet
    rm -rf "$dir"
    mkdir -p "$dir"
    truncate -s 20G "$dir/disk.img"
    printf '# test/run.sh — no network\ndisk = "/dev/vda"\nroot_password = "wired"\ndesktop = "none"\nmirror = "%s"\n' \
        "$MIRROR" > "$dir/install.conf"
    local q=(qemu-system-x86_64 -enable-kvm -cpu host -smp 2 -m 2G -no-reboot -nic none
        -drive "file=$dir/disk.img,format=raw,if=none,id=hd0" -device virtio-blk-pci,drive=hd0,bootindex=2
        -drive "file=$ISO,media=cdrom,if=none,id=cd0,readonly=on" -device ide-cd,drive=cd0,bootindex=1
        -fw_cfg "name=opt/wired/install.conf,file=$dir/install.conf")
    [ -n "${SHOW:-}" ] || q+=(-display none)
    log "[nonet] installing with no network card (log: $dir/install.log)"
    vm 600 "$dir/install.log" "" "${q[@]}"
    if ! grep -q 'WIRED-INSTALL: FAIL (no network' "$dir/install.log"; then
        log "[nonet] FAIL: the installer didn't stop for the missing network"
        return 1
    fi
    if [ "$(du -k "$dir/disk.img" | cut -f1)" != 0 ] ||
        ! cmp -s -n 1048576 "$dir/disk.img" /dev/zero; then
        log "[nonet] FAIL: the disk was written to"
        return 1
    fi
    log "[nonet] PASS (stopped before touching the disk)"
}

DISKS=("uefi none btrfs,luks,file" "bios none btrfs,partition" "uefi none luks" "uefi none noswap")
cases=()
case "${1:-uefi}" in
    all) cases=("nonet" "uefi none" "bios none" "${DISKS[@]}" "uefi gnome" "uefi plasma" "uefi xfce"
                "uefi sway steam" "uefi labwc btrfs,luks") ;;
    nonet) cases=("nonet") ;;
    disks) cases=("${DISKS[@]}") ;;
    uefi|bios) cases=("${1:-uefi} ${2:-none} ${3:-}") ;;
    *) die "usage: test/run.sh [uefi|bios] [desktop] [options] | disks | nonet | all  (see --help)" ;;
esac

if [ -z "$MIRROR" ]; then
    mkdir -p test/logs
    rm -f test/logs/pacman-cache.port
    python3 test/pacman-cache.py "$UPSTREAM" cache/pacman > test/logs/pacman-cache.port 2> test/logs/pacman-cache.log &
    xpid=$!
    for _ in $(seq 50); do
        [ -s test/logs/pacman-cache.port ] && break
        sleep 0.1
    done
    [ -s test/logs/pacman-cache.port ] || die "the package cache didn't start (test/logs/pacman-cache.log)"
    MIRROR="http://10.0.2.2:$(cat test/logs/pacman-cache.port)"
    log "packages through the local cache in cache/pacman/ ($MIRROR for the VMs)"
fi

passed=0 failed=()
for c in "${cases[@]}"; do
    if [ "$c" = nonet ]; then
        if nonet; then passed=$((passed + 1)); else failed+=("$c"); fi
        continue
    fi
    # shellcheck disable=SC2086
    if one $c; then passed=$((passed + 1)); else failed+=("$c"); fi
done
echo
if [ -n "$xpid" ]; then
    kill "$xpid" 2>/dev/null
    wait "$xpid" 2>/dev/null || true
    xpid=
    log "package cache: $(tail -n 1 test/logs/pacman-cache.log)"
fi
log "$passed/${#cases[@]} passed${failed:+ — failed: ${failed[*]}}"
[ ${#failed[@]} -eq 0 ]
