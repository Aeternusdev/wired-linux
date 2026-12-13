---
title = "Wired is moving to Arch"
date = 2026-12-12
author = "Aeternus"
---
Yeah, so. Wired is leaving Void. 2.0 (*Girls*) will be built on Arch Linux, which means systemd
instead of runit and pacman instead of xbps.

The bad part first: you'll have to reinstall. `w -Syu` can't turn a Void system into an Arch one,
so when 2.0 is out, the way there is the new ISO. I know SUPPORT.md said a major version would
never need a reinstall. "Never" turned out to be a strong word, sorry.

Why? Honestly, I don't know Void that well. Wired was my first time on it, and every time
something broke I was learning the base while trying to fix it. Arch is the one I actually know
how to run and debug, so that's where Wired goes.

What stays the same:

- the kernel, `linux-wired`, same config
- both installers
- Limine, LUKS and Btrfs snapshots
- `w`, now on top of pacman
- the look, `fetch` and `wifi`

Nothing happens to your install today. The work is on the `arch-base` branch, and the
[migration plan](https://github.com/Aeternusdev/wired-linux/blob/arch-base/docs/arch-migration.md)
has the details, phase by phase. I'll post here again before 2.0 ships.
