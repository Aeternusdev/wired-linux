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
