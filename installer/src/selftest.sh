#!/bin/sh
# Wired Linux self-test (installed by `wired-install --config` with selftest = true, for
# automated tests): reports this boot on the serial port, then powers off. Runs once, as
# wired-selftest.service.
export PATH=/usr/lib/wired/bin:/usr/local/sbin:/usr/local/bin:/usr/bin
echo "WIRED-SELFTEST: begin" > /dev/ttyS0
# everything goes to a file first and to the serial port at the end: with console=ttyS0 a getty
# starts there during the boot and hangs the port up, and whatever had it open can't write to
# it any more (opening it again works)
LOG=/var/log/wired-selftest.log
exec > "$LOG" 2>&1
fail=

# the rest of the boot first: "running", or "degraded" when a unit failed (checked below)
echo "system: $(timeout 300 systemctl is-system-running --wait 2>&1)"

# network: up to 90 s for a default route (DHCP), then a little time for the rest
i=0
while [ "$i" -lt 90 ] && ! ip -4 route | grep -q '^default'; do
    sleep 1
    i=$((i + 1))
done
sleep 10

echo "kernel: $(uname -r)"
# shellcheck disable=SC1091
[ -f /usr/lib/wired-release ] && . /usr/lib/wired-release && echo "wired: $VERSION_ID"
echo "modules loaded: $(wc -l < /proc/modules)"

# what this install should have (written by wired-install next to this script)
FS='' LUKS=0 SWAP=none STEAM=0 DESKTOP='' UNITS=''
# shellcheck disable=SC1091
[ -r /etc/wired-selftest/expect ] && . /etc/wired-selftest/expect
echo "desktop: ${DESKTOP:-none}"

# no unit may fail; a failed one's journal says why
for u in $(systemctl --failed --no-legend --plain | awk '{print $1}'); do
    fail="$fail failed:$u"
    echo "--- $u failed, its journal:"
    journalctl -b -u "$u" -n 40 --no-pager -o short-monotonic 2>&1 | sed "s/^/$u| /"
done
# and the ones this install needs must be running
for u in $UNITS; do
    st=$(systemctl is-active "$u" 2>&1)
    echo "unit: $u $st"
    [ "$st" = active ] || fail="$fail inactive:$u"
done

root_fs=$(findmnt -no FSTYPE / 2>/dev/null)
echo "root: $root_fs$( [ "$LUKS" = 1 ] && echo ', in LUKS'), swap: $SWAP"
[ -z "$FS" ] || [ "$root_fs" = "$FS" ] || fail="$fail fs:$root_fs"
if [ "$LUKS" = 1 ]; then
    lsblk -rno TYPE | grep -qx crypt || fail="$fail luks"
fi
# exactly the swap that was asked for (nothing else: a stray partition wouldn't be encrypted)
sed 1d /proc/swaps | sed 's/^/swap: /'
kinds=$(sed 1d /proc/swaps | awk '{ if ($1 ~ /^\/dev\/zram/) print "zram"; else print $2 }' | sort -u | tr '\n' ' ')
case "$SWAP" in
    none) want= ;;
    *) want="$SWAP " ;;
esac
[ "$kinds" = "$want" ] || fail="$fail swap:want[${want% }]got[${kinds% }]"
if [ "$FS" = btrfs ]; then
    if wired-snapshot create selftest >/dev/null 2>&1 && wired-snapshot list | grep -q selftest; then
        s=$(wired-snapshot list | awk '/selftest/ {print $1; exit}')
        echo "snapshot: $s created"
        wired-snapshot delete "$s" >/dev/null 2>&1 || fail="$fail snapshot-delete"
    else
        fail="$fail snapshot"
    fi
fi
if [ "$STEAM" = 1 ]; then
    command -v steam >/dev/null && echo "steam: $(command -v steam)" || fail="$fail steam"
fi
command -v wifi >/dev/null || fail="$fail wifi-command"
w --version >/dev/null 2>&1 || fail="$fail w"
pacman-key --list-keys repo@lainiwakura.cc >/dev/null 2>&1 || fail="$fail wired-key"

ip -4 route | grep -q '^default' || fail="$fail network"
echo "ip: $(ip -4 -o addr show scope global | awk '{print $2, $4}' | tr '\n' ' ')"
wired-kernel list 2>&1 | sed 's/^/kernel: /'
[ -f /var/log/wired-install.log ] || fail="$fail install-log"

if [ -z "$fail" ]; then
    echo "WIRED-SELFTEST: PASS"
else
    echo "WIRED-SELFTEST: FAIL$fail"
fi
cat "$LOG" > /dev/ttyS0 2>&1
# one-shot: it never runs again
systemctl disable wired-selftest.service >/dev/null 2>&1
sync
echo "WIRED-SELFTEST: powering off" > /dev/ttyS0
systemctl poweroff
