# Support policy

> [!CAUTION]
> **This is the `1.x` branch: legacy, on Void Linux.** It keeps 1.x (*Weird*) as it was when
> Wired moved to Arch Linux with 2.0 (*Girls*). It gets few updates, maybe none: no new
> features, and fixes only if something serious comes up. 1.x can't upgrade to 2.0 with
> `w -Syu`; the way there is reinstalling from a 2.0 ISO. Current Wired is on
> [`main`](https://github.com/Aeternusdev/wired-linux/tree/main).

Wired is maintained by one person, so keep expectations modest.

## Which versions get updates

Wired is rolling, like Void. There's one repo, and `w -Syu` always gets you the newest
`wired-base` and `linux-wired`; old revisions are removed when new ones go up. Only the newest
version is supported. Version numbers mark ISOs and changes, not separate branches.

## The kernel

`linux-wired` tracks the newest stable series from Greg Kroah-Hartman's tree.

- Point releases go out as they come.
- A new series replaces the current one at its .3 release, if the tests pass, or earlier if the
  current one goes EOL.
- The previous kernel always stays in the boot menu.

## The rest of the system

Everything except `linux-wired` and `wired-base` comes unchanged from Void, so bugs there go to
[Void](https://github.com/void-linux/void-packages/issues). If you can't tell whose bug it is,
open an issue here.

## Security

I try to ship a new `linux-wired` within a week of a stable release with security fixes, but no
promises. Other packages get their fixes through Void.

For security problems in Wired itself (`w`, the installers, `wired-base`, the build, repo
signing), use **Report a vulnerability** in the Security tab instead of a public issue.

## Major versions

~~Major versions arrive through `w -Syu` like anything else, and the previous major stops getting
updates. Upgrading should never require a reinstall; if a manual step is ever needed,
[CHANGELOG.md](CHANGELOG.md) will say so.~~

That rule lasted exactly one major version. 2.0 swaps Void for Arch, and `w -Syu` can't turn
runit and xbps into systemd and pacman, so getting there means reinstalling. "Never" turned out
to be a strong word. This section gets rewritten once the
[migration](https://github.com/Aeternusdev/wired-linux/blob/arch-base/docs/arch-migration.md) is done, hopefully with a promise I can
actually keep.

## What is supported

- x86_64, glibc, UEFI and BIOS
- GNOME, KDE Plasma, Xfce, Sway, labwc, or no desktop
- installs done with Wired's installers or by following the docs

The full test matrix runs in a VM every Sunday. Tested real hardware is listed in the README
under Hardware support.

## What is not supported

- systems holding back `wired-base` or `linux-wired`
- other kernels
- Void's 32-bit and musl variants

These might work, but I won't treat problems there as Wired bugs.
