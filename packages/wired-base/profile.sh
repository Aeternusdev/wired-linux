# Wired Linux (wired-base): system info once per login, only on a real terminal
if [ -t 1 ] && [ -z "$WIRED_WELCOMED" ] && [ -x /usr/local/bin/fetch ]; then
    export WIRED_WELCOMED=1
    /usr/local/bin/fetch
fi
