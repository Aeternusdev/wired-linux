# Changelog

Newest first. `./build.sh release` ships the section for the version being released, so write
it before releasing.

> [!CAUTION]
> 2.0rc1 isn't released yet, and its notes may still change. So far it has only been tested with
> console installs in QEMU: the desktops, Steam, the graphical installer and real hardware haven't
> been tried on it. Remove this notice when it ships.

## 2.0rc1 (Girls)

Wired moves from Void Linux to Arch Linux: systemd instead of runit, pacman instead of xbps,
and all of Arch's packages. The kernel, both installers, Limine, Btrfs snapshots and `w` stay.
**1.x can't upgrade to this with `w -Syu`:** back up `/home` and reinstall.

- Base: Arch's `base`, `core`/`extra` (and `multilib` with Steam) from Arch's mirrors, plus
  Wired's own signed pacman repository, `[wired]`, with `linux-wired`, `wired-base` and
  `wired-keyring`.
- Kernel: `linux-wired` is Linux 7.3, built from Linus' tree with Wired's config, as a PKGBUILD.
  Two pacman hooks keep the previous kernel bootable across upgrades.
- `w` runs pacman. pacman's flags pass straight through, and `w` adds: no partial upgrades,
  keyrings updated first, Arch's and Wired's news before an upgrade, the snapshot and rollback
  command after it, a reboot notice, `.pacnew` files (`w pacnew`), `w -Sc` keeping 2 versions,
  `w news`, `w kernel`, `w rollback` and `w doctor`. It now lives in `/usr/lib/wired/bin/w`.
- Snapshots: a pacman hook snapshots `/` before every transaction on Btrfs, so a plain
  `pacman -Syu` is covered too.
- Installer: installs Arch's base with pacman, like pacstrap. Firmware follows the hardware
  (Realtek's network firmware always, the rest by GPU and Wi-Fi card) and the CPU's microcode
  goes in the initramfs. Services are systemd units, the user only joins `wheel`, and Arch's
  mirrors replace Void's in the mirror list (`geo.mirror.pkgbuild.com` by default).
- Network without NetworkManager (Sway, labwc, console): systemd-networkd and systemd-resolved.
  Wi-Fi starts from a udev rule as `wired-wifi@<interface>.service`.
- Swap: zram through `zram-generator`.
- Desktops: PipeWire runs as systemd user services; Sway and labwc log in through greetd with
  tuigreet, as before. Bluetooth is enabled.
- Manual install: `wired-strap` bootstraps Arch's base with pacman and picks firmware and
  microcode like the installer.
- Live system: still BusyBox, now with Arch's pacman, gnupg and systemd's udev, and the Arch
  and Wired keyrings.
- Website: the package search covers Arch's `core`, `extra` and `multilib` and Wired's repository.
- Building needs an Arch Linux host now (pacman, makepkg, repo-add).

## 1.0rc2 (Weird)

Fixes for 1.0rc1, plus codenames. Update with `w -Syu`; Plasma installs pick up the SDDM fix on
the next boot.

- KDE Plasma: SDDM now waits for elogind. It used to trigger a second elogind via D-Bus, which
  made the runit service fail ("already running"). Caught by the Sunday tests on 2026-12-06.
- Graphical installer: dead keys work in text fields (´ a → á, ~ a → ã) on br-abnt2, us-intl,
  pt-latin1 etc.
- Graphical installer: the install log follows new lines unless you scroll up, wraps long lines
  and fits the screen.
- fastfetch is installed by default with a Wired config. Older installs: `w -S fastfetch`. Local
  edits to `/etc/xdg/fastfetch/config.jsonc` are kept.
- Major versions get codenames from *Serial Experiments Lain*; 1.x is *Weird*. Shown by `fetch`,
  the installers, the login banner and `/etc/os-release`.

## 1.0rc1

First 1.0 release candidate, mostly a new look. 1.0 comes once the roadmap's exit criteria are
met; `w -Syu` will get you there.

- New look everywhere: warm black/paper palette with a red accent, Overpass and Terminus, a new
  W mark. The colors come from design tokens in `design/`.
- Graphical installer redone on the new palette: step list instead of the wire, only a short
  fade, plain progress bar, and you type the disk's name to confirm erasing it.
- Text installer matches: numbered steps, the new mark, palette colors for partitions, same typed
  confirmation.
- Boot menus: GRUB theme on the ISO; Limine on installed systems uses the palette, Terminus and
  labels like `current`, `previous`, `rescue`.
- Console: Terminus and the palette on every tty; new login banner, prompt and `fetch`.
- Wallpapers: `wired-wall` draws the mark on light or dark. Default on every desktop, GNOME
  follows light/dark, and GDM shows the mark.
- Overpass and Terminus replace M+ 1p on the live system.
- Added `CREDITS.md`.
- Fixed: the first install could fail with `mkdosfs: can't open '/dev/vda2'`. The installer now
  waits for udev and retries once.
- The installer's own USB stick (Wired ISO or Ventoy) is no longer listed as a target, in
  unattended mode too.

## 0.9.2

- New graphical installer, `wired-install-gui`: full screen, mouse, Wi-Fi list, same steps as
  the text one. Falls back to the text installer without a display driver; "text installer" in
  the boot menu skips it. Power lines on a dusk sky, steps as nodes on a wire that fills as you
  go. Scaled up on large screens.
- The live system runs eudev for input and ships M+ 1p and the xkb layouts.
- KDE Plasma: SDDM uses its Wayland greeter (it was trying to start an X server that isn't
  installed).
- `wired-install` opens in a guided mode with a disk picture, password strength meter and
  transitions. The one-screen settings are under "advanced" (`g` to come back).
- Install screen: spinner, smoother progress bar, elapsed time, tips.
- A failed install into free space removes the partition it created.
- `test/run.sh nonet`: without a network the installer must stop before touching the disk (in
  the quick CI tests).
- `wired-install` checks the mirror before touching the disk, in unattended mode too. Before,
  no network meant an erased disk and then a failure.
- `b` after a failed install goes back to the settings with everything kept.
- Progress follows xbps downloads/unpacks; the failing step is marked `[!!]`.
- The install log scrolls (arrows, PgUp/PgDn, Home/End).
- Picking a keymap suggests locale and timezone (`br-abnt2` → `pt_BR.UTF-8`,
  `America/Sao_Paulo`) unless you've set them.
- The settings screen shows network status.
- `wifi` in a terminal numbers the networks and connects to the one you pick.
- Terminus 16x32 console font on high-res screens (`linux-wired 7.3.8_1`).

## 0.9.1

- Wi-Fi in the live system: the drivers, the firmware they ask for (Intel, Qualcomm/Atheros,
  MediaTek, Realtek, Broadcom) and the `wifi` command (`wifi connect "NAME"`). Saved networks
  are carried over to the installed system.
- Btrfs as an installer option, with subvolumes `@`, `@home` and `@snapshots`, zstd
  compression and `wired-snapshot`: a snapshot of `/` before every `w -Syu` that has updates,
  and `wired-snapshot rollback` to boot an earlier one.
- Encrypted root (LUKS2): the passphrase is asked at boot.
- Swap: zram by default (compressed, in RAM), or a swap file, a partition, or none.
- Steam as an installer option (Void's nonfree and multilib repositories, 32-bit Mesa).
- Manual install from the live shell, Arch/Gentoo-style: `wired-strap`, `wired-fstab`,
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
