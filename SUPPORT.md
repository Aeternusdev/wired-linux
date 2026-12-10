# Support policy

Wired Linux is made by one person. This page says what you can count on, and what you can't.

## Which versions get updates

Wired is a rolling release, like Void, the base it is built on. There is one repository, and
`w -Syu` always brings an installed system to the newest `wired-base` and `linux-wired`. Older
revisions are removed from the repository when a new one is published.

So there is one supported version: the newest. An install is supported as long as it is kept up to
date. The version number (1.0, 1.1...) says what an ISO was built from and what changed, not a
branch that keeps its own updates.

## The kernel

`linux-wired` follows the newest stable series of Linux, from Greg Kroah-Hartman's stable tree,
with Wired's configuration.

- Point releases of the current series (7.3.4, 7.3.5...) are published as they come out.
- A new series (7.4) replaces the current one once it has reached its third point release (7.4.3)
  and the full test matrix passes on it. The first releases of a series are where most
  regressions are found and fixed.
- If the current series reaches its end of life upstream first, Wired moves to the new one anyway.
- Every update keeps the previous kernel bootable from the boot menu.

## The rest of the system

Everything except `linux-wired` and `wired-base` comes from Void Linux's repositories, at Void's
pace, without changes. A bug in one of those packages is Void's: report it to
[Void](https://github.com/void-linux/void-packages/issues). If you're not sure where a problem
comes from, open an issue here and it will be sorted out.

## Security

The goal is a new `linux-wired` within 7 days of an upstream stable release that fixes a security
problem. This is a goal, not a guarantee: one person can be away or ill. Security fixes in
other packages arrive through Void.

To report a security problem in Wired itself (`w`, the installers, `wired-base`, the build or the
repository signing), use **Report a vulnerability** on the repository's Security tab rather than a
public issue.

## Major versions

A new major version (2.0) arrives through `w -Syu`, like any other update. There is no separate
1.x branch afterwards: 1.x ends the day 2.0 is published.

That makes one promise binding: **a new major version never requires a reinstall.** Anything that
has to change on an installed system is done by the update itself. When something needs a manual
step, the release notes ([CHANGELOG.md](CHANGELOG.md)) say so first.

## What is supported

- x86_64, with glibc; UEFI and BIOS
- the desktops the installer offers: GNOME, KDE Plasma, Xfce, Sway, labwc, or none
- installs made with Wired's installers, or by hand following the README

Every Sunday, the full test matrix installs and boots each desktop, both firmwares and the disk
options in a virtual machine. Real hardware tested so far is listed in the README, under
Hardware support.

## What is not supported

- systems that hold back or ignore `wired-base` or `linux-wired`
- other kernels in place of `linux-wired`
- the 32-bit and musl variants of Void

They may well work; problems on them just aren't treated as Wired's bugs.
