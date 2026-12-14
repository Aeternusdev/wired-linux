# Credits

Wired Linux's own code is MIT (see [LICENSE](LICENSE)). It is built on other people's work,
listed here with the license each one ships under. Nothing below is relicensed by Wired Linux.

## System

| Project | Used for | License |
|---|---|---|
| [Linux](https://kernel.org) | the `linux-wired` kernel | GPL-2.0 |
| [Arch Linux](https://archlinux.org) | the base system, pacman, systemd and the packages installed on top of it | each package keeps its own |
| [pacman](https://gitlab.archlinux.org/pacman/pacman) | package management, and what `w` runs | GPL-2.0-or-later |
| [systemd](https://systemd.io) | init and services of installed systems; its udev runs on the live system | LGPL-2.1-or-later / GPL-2.0-or-later |
| [linux-firmware](https://gitlab.com/kernel-firmware/linux-firmware) | GPU and Wi-Fi firmware on the ISO and installed systems | per file, see `LICENSE.*` next to the blobs; some are not free software |
| [Limine](https://github.com/limine-bootloader/limine) | bootloader of installed systems | BSD-2-Clause |
| [GRUB](https://www.gnu.org/software/grub/) | bootloader of the live ISO | GPL-3.0-or-later |
| [BusyBox](https://busybox.net) | userland of the live system | GPL-2.0 |
| [libinput](https://gitlab.freedesktop.org/libinput/libinput), [libxkbcommon](https://xkbcommon.org), [fontconfig](https://www.freedesktop.org/wiki/Software/fontconfig/) | input and fonts for the graphical installer | MIT |
| [wpa_supplicant](https://w1.fi/wpa_supplicant/), [iw](https://wireless.wiki.kernel.org/en/users/documentation/iw) | Wi-Fi in the live system | BSD-3-Clause / ISC |
| [cryptsetup](https://gitlab.com/cryptsetup/cryptsetup), [btrfs-progs](https://github.com/kdave/btrfs-progs), [util-linux](https://github.com/util-linux/util-linux) | disks and encryption in the installer | GPL-2.0 |

## Installer

| Project | Used for | License |
|---|---|---|
| [Slint](https://slint.dev) | interface of `wired-install-gui`; `installer/vendor/i-slint-backend-linuxkms` is a patched copy of its KMS backend | [Slint Royalty-free License 2.0](https://slint.dev/terms-and-conditions#royalty-free) |
| [ratatui](https://ratatui.rs) | interface of `wired-install` | MIT |
| [gpt](https://crates.io/crates/gpt), [uuid](https://crates.io/crates/uuid), [libc](https://crates.io/crates/libc) | partitioning and system calls | MIT / Apache-2.0 |

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## Fonts

| Font | Used for | License |
|---|---|---|
| [Overpass](https://overpassfont.org) by Delve Withrington, Red Hat | graphical installer and the website | SIL OFL 1.1 / LGPL-2.1, text in `/usr/share/fonts/overpass/LICENSE.md` |
| [Terminus](https://terminus-font.sourceforge.net) by Dimitar Toshkov Zhekov | console font and the Limine menu font (`terminus-8x16.bin` is converted from it) | SIL OFL 1.1, text in [`packages/wired-base/terminus-OFL.txt`](packages/wired-base/terminus-OFL.txt) |
| [DejaVu Sans Mono](https://dejavu-fonts.github.io) | fallback in the graphical installer | Bitstream Vera / public domain |
| [Iosevka](https://typeof.net/Iosevka/) by Belleve Invis | base of the planned Iosevka Wired build (`design/iosevka/`) | SIL OFL 1.1 |

## Thanks

To the Arch Linux maintainers, whose packages and tooling Wired Linux stands on since 2.0; to the
Void Linux maintainers, whose base carried 1.x; and to everyone who tested the ISO on real
hardware.
