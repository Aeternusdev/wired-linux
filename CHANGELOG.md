# Changelog

Release notes for every Wired Linux version, newest first. `./build.sh release` publishes the
section of the version being released next to its ISO, so write it before releasing.

## 1.0rc2 (Weird)

Fixes for what 1.0rc1 got wrong, and the first release with a codename. Systems on 1.0rc1 update with `w -Syu`; installs with KDE
Plasma pick up the fix on the next boot.

- **KDE Plasma**: SDDM now starts once elogind is up. Before, it asked D-Bus for elogind at boot,
  which started a second elogind outside runit, and the elogind service then failed forever
  ("already running"). The Sunday tests caught it on 2026-12-06.
- **Graphical installer**: dead keys work in text fields: ´ then a types á, ~ then a types ã, on
  every layout that has them (br-abnt2, us-intl, pt-latin1...). The live system ships the
  compose table for it.
- **Graphical installer**: the install log follows the newest line on its own, stops following
  while you scroll up to read, wraps long lines, and fits the space left on the screen.
- **fastfetch**: installed by default, with Wired's setup: a larger Wired mark in ASCII and the
  palette's colors. On older installs, add it with `w -S fastfetch`. Your edits to
  `/etc/xdg/fastfetch/config.jsonc` survive updates.
- **Codenames**: every major version gets one, in order from the layers of *Serial Experiments
  Lain*. 1.x is *Weird*: `fetch`, both installers, the login banner and `/etc/os-release`
  (`VERSION`, `VERSION_CODENAME`) show it. The list is in the README.
## 1.0rc1
The release candidate for 1.0: Wired gets its own look, from the boot menu to the desktop. 1.0
follows once the exit criteria in the roadmap are met; systems on 1.0rc1 update to it with `w -Syu`.

- **New look**, the same everywhere: a warm black and paper palette with one red accent, the
  Overpass and Terminus fonts, and a new W mark. Design tokens in `design/` generate the colours
  for the installers, the console, the boot menus and the wallpapers.
- **Graphical installer** redrawn on the new palette: a step list instead of the wire, no
  animations besides a short fade, a plain progress bar, and erasing a disk asks you to type its
  name.
- **Text installer** matches it: numbered steps, the new mark on the welcome screen, partition
  colours from the palette, and the same typed confirmation before erasing.
- **Boot menus**: the ISO's GRUB has a theme and short labels; Limine on installed systems uses
  the palette, the Terminus font and labels like `current`, `previous` and `rescue`.
- **Console**: the live system and installed systems load Terminus and the palette on every tty;
  the login banner, the shell prompt and `fetch` were redrawn.
- **Wallpapers**: `wired-wall` draws the mark on a light or dark field. Every desktop starts on it
  (GNOME follows its light or dark style), and the GNOME login screen shows the mark.
- The live system ships Overpass and Terminus instead of M+ 1p.
- `CREDITS.md` lists the software and fonts Wired builds on, with their licenses.
- The installer waits for udev to finish with the new partitions before formatting them, and
  retries once if one disappears: the first install could stop with `mkdosfs: can't open
  '/dev/vda2'`.
- The USB stick the installer runs from (a Wired ISO or a Ventoy stick) is no longer offered as
  a disk to install to; the unattended mode refuses it too.

## 0.9.2

- **Graphical installer** (`wired-install-gui`): the ISO boots straight into a full-screen
  installer with mouse, animations and a Wi-Fi list, in the style of the Windows and macOS
  setups. Same steps as the text one: language and keyboard, network, disk with a picture of
  the partitions, desktop, account, security, review, progress and restart. Falls back to the
  text installer without a display driver; "text installer" in the boot menu skips it.
  Its look is Wired's own: power lines across a dusk sky, the steps as nodes on a wire that
  lights up as you go and carries the install's progress. Large screens get it scaled up.
- The live system runs udev (eudev) for the graphical installer's input devices, and ships
  the M+ 1p font and the xkb keyboard layouts.
- **KDE Plasma** starts after the install: SDDM ran an X server that isn't installed; it now
  uses its Wayland greeter.
- **Guided installer**: `wired-install` now opens on a step-by-step mode (language, network,
  disk, desktop, account, security, review) with a picture of the disk, a password strength
  meter and animated transitions. The one-screen settings are still there ("advanced", `g` to
  come back).
- The install screen has a spinner, a smoother progress bar, the elapsed time and tips.
- If an install into free space fails, the partition it created is removed again.
- The installed system's console font follows the screen: Terminus 16x32 on high-resolution
  screens instead of a tiny 8x16.
- `test/run.sh nonet`: with no network card the installer must stop before writing to the disk
  (part of the quick tests in CI).
- `wired-install` checks that the mirror can be reached before touching the disk (the
  unattended mode too): without a network it used to erase the disk and then fail.
- After a failed install, `b` goes back to the settings, with every choice kept.
- The progress bar moves while xbps downloads and unpacks (packages done out of the total),
  and the failing step is the one marked `[!!]`.
- The install log can be scrolled (Up/Down, PgUp/PgDn, Home/End).
- Choosing a keyboard layout suggests the matching locale and timezone (`br-abnt2`:
  `pt_BR.UTF-8`, `America/Sao_Paulo`), unless they were picked by hand.
- The settings screen shows whether the network is up.
- `wifi` in a terminal lists the networks with numbers and connects to the one you pick.
- Bigger console font (Terminus 16x32) on high-resolution screens (`linux-wired 7.3.8_1`).

## 0.9.1

- **Wi-Fi in the live system**: the drivers, the firmware they ask for (Intel, Qualcomm/Atheros,
  MediaTek, Realtek, Broadcom) and the `wifi` command (`wifi connect "NAME"`). Saved networks
  are carried over to the installed system.
- **Btrfs** as an installer option, with subvolumes `@`, `@home` and `@snapshots`, zstd
  compression and `wired-snapshot`: a snapshot of `/` before every `w -Syu` that has updates,
  and `wired-snapshot rollback` to boot an earlier one.
- **Encrypted root** (LUKS2): the passphrase is asked at boot.
- **Swap**: zram by default (compressed, in RAM), or a swap file, a partition, or none.
- **Steam** as an installer option (Void's nonfree and multilib repositories, 32-bit Mesa).
- **Manual install** from the live shell, Arch/Gentoo-style: `wired-strap`, `wired-fstab`,
  `wired-chroot`, `wired-boot`, plus `cfdisk`, `fdisk`, `sfdisk`, `lsblk`, `blkid`. Guide:
  `docs/manual-install.md`.
- `wifi`, `wired-snapshot` and the new services (`wired-zram`, `wired-wifi`) come with
  `wired-base`, so existing systems get them with `w -Syu`.
- Kernel 7.3.7 (`linux-wired 7.3.7_4`): zram with zstd/lz4, what cryptsetup needs, AES-NI.
- The ISO is about 215 MB (the Wi-Fi firmware).

## 0.9.0

- `wired-install` logs every install (`/var/log/wired-install.log` in the installed system).
- Unattended install: `wired-install --config FILE`.
- Automated tests: `test/run.sh` installs the ISO in QEMU by itself and checks the first boot.
- Fixed: on Sway and labwc, elogind could end up running outside runit, restarting forever.
  Systems installed earlier get the fix with `w -Syu`.

## 0.8.2

- `wired-kernel` checks for dracut before touching anything, and moves 0.6 installs over to
  the kernel package on its own (the old kernel stays in the boot menu).

## 0.8.1

- Wired's own files (`w`, `fetch`, `wired-kernel`, the version, the xbps settings, the
  repository key) are a package, `wired-base`: updates arrive with `w -Syu`.
- A broad kernel config: Wi-Fi, Bluetooth, Intel and NVIDIA (nouveau) GPUs, laptops, KVM,
  containers.

## 0.8.0

- The kernel is a package, `linux-wired`, updated with `w -Syu` from the Wired repository.
- `wired-kernel` builds the initramfs and the boot menu; the previous kernel stays in the menu,
  to go back to when an update breaks booting.

## 0.7

- Modular kernel with a dracut initramfs, firmware from `linux-firmware-amd`, drivers loaded
  automatically in the live system.

## 0.6

- AMD GPUs (amdgpu), a desktop choice in the installer (GNOME, KDE Plasma, Xfce, Sway, labwc),
  the signed Wired repository.

## 0.5

- Dual boot: install into free space or onto an existing partition, sharing the EFI partition.

## 0.4

- A Void Linux (glibc) base, installed by `wired-install`; `w`, pacman-style package management.
