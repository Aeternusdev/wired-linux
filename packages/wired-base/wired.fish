# Wired Linux (wired-base): fish doesn't read /etc/profile.d, so the same PATH as profile.sh.
# Wired's `w` comes before procps-ng's /usr/bin/w (use `who` for that one).
fish_add_path --global --move --path /usr/lib/wired/bin
