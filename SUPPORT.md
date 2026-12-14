# Support policy

> [!CAUTION]
> Draft for 2.0. Three things here aren't decided yet:
>
> - **When 1.x stops getting updates.** There's no end-of-life date for the Void-based 1.x.
> - **How `linux-wired` follows Linux.** 2.0 builds Linux 7.3 from Linus' release. Whether point
>   releases (7.3.y) go out too, and when a new mainline version replaces the current one, isn't
>   settled. The section below says what the package does today.
> - **What's promised for 3.0 and later**, now that "never reinstall" is gone.

Wired is maintained by one person, so keep expectations modest.

## Which versions get updates

Wired is rolling, like Arch. There's one repo, and `w -Syu` always gets you the newest
`wired-base` and `linux-wired`; old revisions are removed when new ones go up. Only the newest
version is supported. Version numbers mark ISOs and changes, not separate branches.

## The kernel

`linux-wired` is built from Linus' tree, today Linux 7.3, with Wired's config.

- The previous kernel always stays in the boot menu.
- A config-only fix goes out as a new package revision of the same version.

## The rest of the system

Everything except `linux-wired`, `wired-base` and `wired-keyring` comes unchanged from Arch, so
bugs there go to [Arch's packaging](https://gitlab.archlinux.org/archlinux/packaging/packages)
(each package has its own issue tracker there). If you can't tell whose bug it is, open an issue
here.

## Security

I try to ship a new `linux-wired` within a week of a kernel release with security fixes, but no
promises. Other packages get their fixes through Arch.

For security problems in Wired itself (`w`, the installers, `wired-base`, the build, repo
signing), use **Report a vulnerability** in the Security tab instead of a public issue.

## Major versions

~~Major versions arrive through `w -Syu` like anything else, and the previous major stops getting
updates. Upgrading should never require a reinstall; if a manual step is ever needed,
[CHANGELOG.md](CHANGELOG.md) will say so.~~

That rule lasted exactly one major version. 2.0 swaps Void for Arch, and `w -Syu` can't turn
runit and xbps into systemd and pacman, so getting there means reinstalling: back up `/home` and
install from a 2.0 ISO. "Never" turned out to be a strong word.

## What is supported

- x86_64, glibc, UEFI and BIOS
- GNOME, KDE Plasma, Xfce, Sway, labwc, or no desktop
- installs done with Wired's installers or by following the docs

Tested real hardware is listed in the README under Hardware support. The install tests in a VM
(`test/run.sh`) run by hand for now.

## What is not supported

- systems holding back `wired-base` or `linux-wired`
- partial upgrades (`pacman -Sy pkg` without `-u`; `w` refuses them)
- other kernels

These might work, but I won't treat problems there as Wired bugs.
