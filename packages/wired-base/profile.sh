# Wired Linux (wired-base), sourced by every login shell; the whole session inherits it.

# Wired's `w` comes before procps-ng's /usr/bin/w (use `who` for that one)
case ":$PATH:" in
    *:/usr/lib/wired/bin:*) ;;
    *) PATH=/usr/lib/wired/bin:$PATH; export PATH ;;
esac

# system info once per login, only on a real terminal
if [ -t 1 ] && [ -z "$WIRED_WELCOMED" ] && command -v fetch >/dev/null; then
    export WIRED_WELCOMED=1
    fetch
fi
