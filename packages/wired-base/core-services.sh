# Wired Linux (wired-base), sourced by runit's stage 1 before any service starts.

# greetd from Wired's service directory, which starts greetd only once elogind is up (see
# /etc/sv/wired-greetd/run). Systems installed before 0.9.0 linked Void's own.
if [ "$(readlink /etc/runit/runsvdir/default/greetd 2>/dev/null)" = /etc/sv/greetd ] &&
    [ -x /etc/sv/wired-greetd/run ] && [ -e /etc/runit/runsvdir/default/elogind ]; then
    ln -sfn /etc/sv/wired-greetd /etc/runit/runsvdir/default/greetd
fi
