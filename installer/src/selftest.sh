#!/bin/sh
# Wired Linux self-test (installed by `wired-install --config` with selftest = true, for
# automated tests): reports this boot on the serial port, then powers off. Runs once.
exec > /dev/ttyS0 2>&1
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
echo "WIRED-SELFTEST: begin"
fail=

# network: up to 90 s for a default route (DHCP), then a little time for the rest
i=0
while [ "$i" -lt 90 ] && ! ip -4 route | grep -q '^default'; do
    sleep 1
    i=$((i + 1))
done
sleep 10

echo "kernel: $(uname -r)"
[ -f /usr/lib/wired-release ] && . /usr/lib/wired-release && echo "wired: $VERSION_ID"
echo "modules loaded: $(wc -l < /proc/modules)"
# every service must stay up: one that just (re)started gets up to 15 s to reach 5 s of uptime
bad=
for s in /var/service/*; do
    n=${s##*/}
    [ "$n" = wired-selftest ] && continue
    j=0
    while :; do
        st=$(sv status "$s" 2>&1)
        up=$(printf '%s\n' "$st" | sed -n 's/^run: [^:]*: (pid [0-9]*) \([0-9]*\)s.*/\1/p')
        [ -n "$up" ] && [ "$up" -ge 5 ] && break
        [ "$j" -ge 15 ] && break
        sleep 1
        j=$((j + 1))
    done
    echo "service: $st"
    if [ -z "$up" ] || [ "$up" -lt 5 ]; then
        fail="$fail service:$n"
        bad="$bad $n"
    fi
done
# a failing service's own output usually goes to a syslog the system doesn't have:
# stop it and run it by hand for a few seconds, with debug logging where it understands it
for n in $bad; do
    echo "--- $n: processes (pid ppid seconds command) and their parents"
    ps -eo pid=,ppid=,etimes=,args= | grep -i -- "$n" | grep -v -e grep -e "runsv $n" -e vlogger |
        while read -r pid ppid t args; do
            echo "$n| $pid $ppid ${t}s $args"
            echo "$n|   parent: $(ps -o pid=,args= -p "$ppid")"
        done
    echo "--- $n: /etc/sv/$n/run by hand (10 s)"
    sv down "/var/service/$n" >/dev/null 2>&1
    sleep 1
    (cd "/var/service/$n" && SYSTEMD_LOG_LEVEL=debug SYSTEMD_LOG_TARGET=console timeout 10 ./run) 2>&1 |
        tail -n 40 | sed "s/^/$n| /"
done
[ -d /etc/dbus-1/system-services ] && for f in /etc/dbus-1/system-services/*; do
    [ -f "$f" ] && echo "dbus override: ${f##*/}: $(grep '^Exec=' "$f")"
done
# what this install should have (written by wired-install next to this script)
FS= LUKS=0 SWAP=none STEAM=0 DESKTOP=
[ -r /etc/sv/wired-selftest/expect ] && . /etc/sv/wired-selftest/expect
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

ip -4 route | grep -q '^default' || fail="$fail network"
echo "ip: $(ip -4 -o addr show scope global | awk '{print $2, $4}' | tr '\n' ' ')"
wired-kernel list 2>&1 | sed 's/^/kernel: /'
[ -f /var/log/wired-install.log ] || fail="$fail install-log"

if [ -z "$fail" ]; then
    echo "WIRED-SELFTEST: PASS"
else
    echo "WIRED-SELFTEST: FAIL$fail"
fi
# one-shot: out of the service list, so it never runs again. runsvdir notices within seconds and
# stops this script (TERM): ignore it, or a slow sync (Btrfs, LUKS) would beat the poweroff
trap '' TERM HUP
rm -f /var/service/wired-selftest
sync
echo "WIRED-SELFTEST: powering off"
poweroff
exec sleep 3600
