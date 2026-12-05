#!/bin/sh
# Wired Linux self-test (installed by `wired-install --config` with selftest = true, for
# automated tests): reports this boot on the serial port, then powers off. Runs once.
exec > /dev/ttyS0 2>&1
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
for s in /var/service/*; do
    n=${s##*/}
    [ "$n" = wired-selftest ] && continue
    st=$(sv status "$s" 2>&1)
    echo "service: $st"
    case "$st" in run:*) ;; *) fail="$fail service:$n" ;; esac
done
ip -4 route | grep -q '^default' || fail="$fail network"
echo "ip: $(ip -4 -o addr show scope global | awk '{print $2, $4}' | tr '\n' ' ')"
wired-kernel list 2>&1 | sed 's/^/kernel: /'
[ -f /var/log/wired-install.log ] || fail="$fail install-log"

if [ -z "$fail" ]; then
    echo "WIRED-SELFTEST: PASS"
else
    echo "WIRED-SELFTEST: FAIL$fail"
fi
rm -f /var/service/wired-selftest
sync
poweroff
exec sleep 3600
