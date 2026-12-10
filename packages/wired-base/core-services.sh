# Wired Linux (wired-base), sourced by runit's stage 1 before any service starts.

# /etc/os-release stays Wired's, even if a base-files update put Void's back
if [ -f /usr/lib/wired/os-release ] && ! cmp -s /usr/lib/wired/os-release /etc/os-release 2>/dev/null; then
    rm -f /etc/os-release
    cp /usr/lib/wired/os-release /etc/os-release
fi

if [ -f /usr/lib/wired/issue ] && ! cmp -s /usr/lib/wired/issue /etc/issue 2>/dev/null; then
    cp /usr/lib/wired/issue /etc/issue
fi
[ -x /usr/bin/wired-palette ] && /usr/bin/wired-palette

# greetd from Wired's service directory, which starts greetd only once elogind is up (see
# /etc/sv/wired-greetd/run). Systems installed before 0.9.0 linked Void's own.
if [ "$(readlink /etc/runit/runsvdir/default/greetd 2>/dev/null)" = /etc/sv/greetd ] &&
    [ -x /etc/sv/wired-greetd/run ] && [ -e /etc/runit/runsvdir/default/elogind ]; then
    ln -sfn /etc/sv/wired-greetd /etc/runit/runsvdir/default/greetd
fi
if [ "$(readlink /etc/runit/runsvdir/default/sddm 2>/dev/null)" = /etc/sv/sddm ] &&
    [ -x /etc/sv/wired-sddm/run ] && [ -e /etc/runit/runsvdir/default/elogind ]; then
    ln -sfn /etc/sv/wired-sddm /etc/runit/runsvdir/default/sddm
fi
