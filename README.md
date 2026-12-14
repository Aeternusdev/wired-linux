<div align="center">

# Wired Linux

**A small Linux distribution on a Void Linux (glibc) base.**

[![test](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml/badge.svg)](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml)
![version](https://img.shields.io/badge/version-1.0rc2-blue)
![arch](https://img.shields.io/badge/arch-x86__64-lightgrey)
![license](https://img.shields.io/badge/license-MIT-green)

[Download](#download) · [Install](#installation) · [Release notes](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Manual install guide](docs/manual-install.md)

</div>

---

> [!CAUTION]
> **This is the `1.x` branch: legacy, on Void Linux.** It keeps 1.x (*Weird*) as it was when
> Wired moved to Arch Linux with 2.0 (*Girls*). It gets few updates, maybe none: no new
> features, and fixes only if something serious comes up. 1.x can't upgrade to 2.0 with
> `w -Syu`; the way there is reinstalling from a 2.0 ISO. Current Wired is on
> [`main`](https://github.com/Aeternusdev/wired-linux/tree/main).

Wired is Void Linux's `base-system`, runit and xbps with its own kernel (`linux-wired`, built
from the stable tree with a custom config) and its own installers. It ships as a hybrid ISO
for BIOS and UEFI.

> [!WARNING]
> One person maintains this and it's still young. Keep backups. See [ROADMAP.md](ROADMAP.md).

## Screenshots

![The graphical installer's welcome screen](docs/screenshots/installer-welcome.png)

| | |
|---|---|
| ![Choosing the disk](docs/screenshots/installer-disk.png) | ![Choosing the desktop](docs/screenshots/installer-desktop.png) |
| Disk | Desktop |
| ![Encryption and snapshots](docs/screenshots/installer-security.png) | ![Install finished](docs/screenshots/installer-done.png) |
| Encryption and snapshots | Done |

![GNOME on Wired Linux, with fetch in a terminal](docs/screenshots/gnome-fetch.png)

<sub>1.0rc2 in QEMU.</sub>

## Highlights

- Graphical installer (`wired-install-gui`, draws straight on the GPU, mouse/keyboard/Wi-Fi)
  and a TUI one (`wired-install`) that can also run unattended
- GNOME, KDE Plasma, Xfce, Sway, labwc or console only, with PipeWire, Mesa, elogind and polkit
  set up
- Btrfs with a snapshot before every upgrade, and a rollback command
- LUKS2 full-disk encryption
- `w`, a pacman-style front-end for xbps (`w -Syu`), with all of Void's repos
- The kernel is a package; the previous one stays in the boot menu
- Limine, which also chainloads other systems on the ESP
- amdgpu firmware on the live ISO, so AMD GPUs work right away
- Wi-Fi on the live system (`wifi`)
- Signed packages and ISOs, from Wired's own xbps repo alongside Void's

## Download

| Version | Architecture | Size | Notes |
|---|---|---|---|
| **[1.0rc2](https://repo.lainiwakura.cc/iso/1.0rc2/wired-linux-1.0rc2.iso)** | x86_64 | 225 MB | 1.0 release candidate, [release notes](CHANGELOG.md) |
| [0.9.2](https://repo.lainiwakura.cc/iso/0.9.2/wired-linux-0.9.2.iso) | x86_64 | 240 MB | [Release notes](CHANGELOG.md) |

[`latest.json`](https://repo.lainiwakura.cc/iso/latest.json) points at the newest release.

### Versions and codenames

Major versions are named after the layers of *Serial Experiments Lain*, in order. 1.x is
*Weird* (`VERSION_CODENAME=weird`).

| Major | Codename | Major | Codename | Major | Codename |
|---|---|---|---|---|---|
| 1 | Weird | 6 | Kids | 11 | Infornography |
| 2 | Girls | 7 | Society | 12 | Landscape |
| 3 | Psyche | 8 | Rumors | 13 | Ego |
| 4 | Religion | 9 | Protocol | | |
| 5 | Distortion | 10 | Love | | |

### Verify the download

`SHA256SUMS` is signed with the repo key ([repo/wired-repo.pub.pem](repo/wired-repo.pub.pem),
also on the release server):

```sh
V=1.0rc2  # the version you downloaded
curl -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS \
     -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS.sig \
     -O https://repo.lainiwakura.cc/iso/wired.pub.pem
openssl dgst -sha256 -verify wired.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
```

## Installation

### 1. Write the ISO to a USB stick

```sh
sudo dd if=wired-linux-<version>.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Ventoy works too.

### 2. Boot it

The graphical installer starts by itself, or the text one if it can't. You need internet
(cable, or Wi-Fi with `wifi`) since packages come from Void's mirrors.

### 3. Pick an install method

| Method | Command | When |
|---|---|---|
| Graphical | `wired-install-gui` | default |
| Text | `wired-install` | no supported display driver, or you prefer a TUI |
| Unattended | `wired-install --config FILE` | automation, tests |
| Manual | `wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | see [docs/manual-install.md](docs/manual-install.md) |

### System requirements

| Setup | RAM | Disk |
|---|---|---|
| Console only | 1 GB | 8 GB |
| GNOME / KDE Plasma | 4 GB | 20 GB |

Per-desktop minimum root sizes are under [Desktops](#desktops).

## Using Wired

### Package management: `w`

`w` wraps [xbps](https://github.com/void-linux/xbps) with pacman-style flags. `w -h` lists them.

```sh
w -S nvim git        # install           w -Ss editor   # search repos
w -Syu               # full upgrade      w -Qi nvim     # package info
w -Rns nvim          # remove + deps     w -Qo /usr/bin/nvim
w -Qdtq | w -Rns -   # drop orphans      w --print -Syu # show the xbps commands
```

It lives in `/usr/local/bin/w` because `procps-ng` already has `/usr/bin/w`. Use `who` for that.

### Wi-Fi

The live system has drivers and firmware for Intel, Qualcomm/Atheros, MediaTek, Realtek and
Broadcom cards, plus `wpa_supplicant`:

```sh
wifi                          # networks in range
wifi connect "Home"           # asks for the password (WPA2/WPA3); the network is saved
wifi status                   # wifi forget "Home"
```

Saved networks are copied to the installed system: into NetworkManager on GNOME, KDE and Xfce,
or into `/etc/wpa_supplicant/wpa_supplicant.conf` (`wired-wifi` service) on Sway, labwc and
console installs, where `sudo wifi connect ...` keeps working.

### Snapshots (Btrfs)

`w -Syu` snapshots `/` (read-only) before upgrading, if there's anything to upgrade. The last 5
automatic snapshots are kept. `/home` is its own subvolume and isn't affected.

```sh
wired-snapshot                      # list
sudo wired-snapshot create "before trying X"
sudo wired-snapshot rollback 2026-12-05_21-30-00   # that snapshot boots from the next reboot
sudo wired-snapshot delete 2026-12-05_21-30-00
```

Rollback first saves the current system as `...-before-rollback`, so you can undo it, and
regenerates the boot menu for the snapshot's kernels.

If nothing boots, try the *previous kernel* entry. From the live ISO you can roll back by hand:
mount the top level (`mount -o subvolid=5`), move `@` aside, then
`btrfs subvolume snapshot @snapshots/<name> @`.

### Kernel updates

`linux-wired` is a normal package. Its hooks run `wired-kernel`, which:

- copies the newest and previous kernels (and the running one, if older) to the ESP and builds
  their initramfs with dracut
- writes `limine.conf` with *Wired Linux* (newest) and *Wired Linux (previous kernel …)*
- removes older kernels from the ESP and `/usr/lib/modules` (the package is marked "preserve" so
  xbps leaves this to `wired-kernel`)

| File / command | Purpose |
|---|---|
| `/etc/wired-boot.conf` | kernel command line, menu timeout, ESP and kernel locations |
| `/etc/wired-boot/extra.conf` | boot entries for other systems |
| `wired-kernel` | apply changes to the files above |
| `wired-kernel rebuild` | rebuild every initramfs (e.g. after changing dracut's config) |
| `wired-kernel list` | show which kernel boots by default |

There's also a *safe graphics (nomodeset)* entry for when the GPU driver misbehaves.

## Installer reference

### Graphical installer

Rust + [Slint](https://slint.dev), drawing through DRM/KMS with software rendering (no X or
Wayland), input via libinput. Same steps and install code as the text installer.

- Needs a display driver: `amdgpu`, a virtual GPU, or `simpledrm` (which is what Intel and NVIDIA
  use on the live system). Without one it falls back to the text installer. The boot menu's
  "text installer" entry skips it.
- "Try it: open a terminal" drops to the live shell; run `wired-install-gui` to come back.
- `wired-install-gui --screenshot DIR` renders every page to PNG with sample data.

### Text installer

ratatui TUI. Guided mode by default; "All settings on one screen" shows everything at once:

| Setting | Default |
|---|---|
| Keyboard layout | `us` (applied live, so passwords are typed with it) |
| Disk | the only disk, if there's just one |
| Install mode | erase the disk / use free space / use an existing partition |
| Boot mode | UEFI + BIOS |
| EFI partition size | 512 MiB |
| Filesystem | ext4 (or Btrfs: subvolumes + snapshots) |
| Encryption | off (or LUKS2 with a passphrase) |
| Swap | zram (or a swap file, a partition, none) |
| Mirror | `repo-fastly.voidlinux.org` (+ other tier-1 mirrors, or a custom URL) |
| Desktop | GNOME (or KDE Plasma, Xfce, Sway, labwc, none) |
| Steam | no (yes: Void's nonfree + multilib repositories, Steam, 32-bit Mesa) |
| Extra packages | none (e.g. `nvim git htop`) |
| Hostname | `wired` |
| Timezone | UTC |
| Locale | `en_US.UTF-8` |
| Root password | required |
| User account | optional, joins `wheel` (sudo), `audio`, `video`, `input`... |
| Kernel parameters | `quiet loglevel=3` |

The log is at `/tmp/wired-install.log` on the live system and gets copied to
`/var/log/wired-install.log`.

### Desktops

| Choice | Session | Login screen | Network | Min. root |
|---|---|---|---|---|
| **GNOME** (default) | Wayland | GDM | NetworkManager | 12 GiB |
| KDE Plasma | Wayland | SDDM | NetworkManager | 12 GiB |
| Xfce | X11 | LightDM | NetworkManager + applet | 8 GiB |
| Sway | Wayland (tiling) | greetd + tuigreet | dhcpcd | 6 GiB |
| labwc | Wayland (stacking) | greetd + tuigreet | dhcpcd | 6 GiB |
| None | console | agetty | dhcpcd | 4 GiB |

All of them get dbus, elogind, polkit, Mesa (radeonsi/RADV, llvmpipe, virgl) and PipeWire with
WirePlumber and Pulse/ALSA compat. PipeWire starts from XDG autostart,
`/etc/sway/config.d/50-wired.conf` or `/etc/xdg/labwc/autostart`. The desktop is installed in a
separate xbps run after the base system.

### Install modes

- **Erase the whole disk** (default): new GPT, own ESP, UEFI + BIOS.
- **Use free space**: one new ext4 partition in unallocated space.
- **Use an existing partition**: formats the one you pick. The list shows filesystem, label and
  last mount point, and warns about anything that looks like another system's `/`.

The last two need UEFI and GPT, and reuse the existing ESP without formatting it. Wired adds
`EFI/wired/` (Limine, `limine.conf`, `vmlinuz-wired`) and a "Wired Linux" firmware entry, first
in `BootOrder` by default. Limine lists the other bootloaders on the ESP (`EFI/ubuntu/shimx64.efi`,
Windows Boot Manager...) and the old firmware entries stay.

> [!NOTE]
> `wired-install` doesn't shrink partitions. Use GParted beforehand.

### Filesystem, encryption, swap

- **ext4** or **Btrfs**. Btrfs uses subvolumes `@` (`/`), `@home` and `@snapshots`
  (`/.snapshots`), zstd and `noatime`. See [Snapshots](#snapshots-btrfs).
- **Encryption**: LUKS2 (argon2id) on root. The initramfs asks for the passphrase at boot, with
  your keymap. The ESP stays unencrypted. Lose the passphrase and the data is gone.
- **Swap**:
  - *zram* (default): compressed, half the RAM, nothing on disk. `wired-zram` service, configured
    in `/etc/sv/wired-zram/conf`.
  - *swap file*: `/swapfile`, or `/swap/swapfile` in its own Btrfs subvolume. Encrypted along with
    root.
  - *partition*: only when erasing the disk and not encrypting.
- **Steam** turns on Void's `nonfree` and `multilib` repos (`/etc/xbps.d/`) and installs `steam`
  with the 32-bit libs and Mesa.

<details>
<summary><b>What the installer does, step by step (erase mode)</b></summary>

1. GPT with a 1 MiB BIOS boot partition, a FAT32 ESP (`/boot`), optional swap partition and root
   (ext4 or Btrfs, optionally in LUKS2), plus a swap file if chosen.
2. `xbps-install -S -r /mnt base-system dracut fastfetch <extras>` from the chosen mirror, with
   `linux-firmware-network` and `-amd`/`-intel`/`-nvidia`/`-broadcom` depending on the hardware.
   Void's kernel and the firmware meta-packages are blocked by `ignorepkg` in
   `/usr/share/xbps.d/10-wired-ignore.conf`, written before the first xbps run and later owned by
   `wired-base`.
3. The desktop's packages, in a second `xbps-install` run.
4. Limine (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages).
5. `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, `KEYMAP` in `/etc/rc.conf`, locale in
   `/etc/locale.conf` and `/etc/default/libc-locales`, runit services (`dhcpcd`, gettys, the
   desktop's), `%wheel` in sudoers.
6. Users (SHA-512), then `xbps-reconfigure -fa` in the chroot.
7. `linux-wired` and `wired-base` from the ISO's local repo, `/etc/wired-boot.conf`, then
   `wired-kernel` (host-only initramfs with `crypt`/`btrfs` as needed, `limine.conf`), then
   wired-base's services (`wired-zram`, `wired-wifi`, greetd).
8. `/etc/wired-release` with the chosen desktop.

</details>

### Unattended install

`wired-install --config FILE` runs without a UI, logs to stdout and exits 0 on success. FILE is
flat `key = value` lines (a TOML subset):

```toml
disk = "/dev/sda"           # required — the whole disk is erased (only this mode works here)
root_password = "..."       # required
user = "lain"               # optional, with user_password
user_password = "..."
desktop = "gnome"           # gnome | plasma | xfce | sway | labwc | none
boot = "both"               # both | uefi | bios
hostname = "wired"
timezone = "America/Sao_Paulo"
locale = "en_US.UTF-8"
keymap = "us"
filesystem = "btrfs"        # ext4 | btrfs
encrypt = true              # LUKS2, with encrypt_password = "..."
swap = "zram"               # zram | file | partition | none (file/partition: swap_mib = 4096)
steam = false
# also: mirror, esp_mib, packages, kernel_params, selftest
```

## System overview

### Kernel, modules and initramfs

Disk controllers (AHCI, NVMe, virtio), filesystems, console and wired NICs are built in. Drivers
that need firmware or create input devices are modules (`amdgpu`, `usbhid`/`hid-generic`,
`psmouse`, touchpads).

- **Installed**: dracut's initramfs runs udev to load what's needed and mount `root=`; runit's
  udev loads the rest. `amdgpu` isn't in the initramfs (size); it loads from root with firmware
  from `linux-firmware-amd`.
- **Live ISO**: `rcS` starts `mdev` and loads modules by `modalias` with BusyBox `modprobe`, then
  starts eudev for libinput. The full `amdgpu/` firmware (~30 MB, zstd) and whatever the Wi-Fi
  drivers declare (`modinfo -F firmware`) are included.

### What `wired-base` owns

Everything Wired adds on top of Void is in `wired-base`, so it updates with `w -Syu`:

- `w`, `fetch` and the login `fetch` (`/etc/profile.d/wired.sh`)
- `wired-kernel` and dracut's settings, `wired-snapshot`, `wifi`
- `/usr/lib/wired-release` and `/etc/os-release` (`ID_LIKE=void`)
- the `ignorepkg` list, the Wired repo and its key (`/usr/share/xbps.d/`, `/var/db/xbps/keys/`)
- runit services `wired-zram`, `wired-wifi`, `wired-greetd`, `wired-sddm`
- a [fastfetch](https://github.com/fastfetch-cli/fastfetch) config (`/etc/xdg/fastfetch/config.jsonc`);
  older installs need `w -S fastfetch`

To override an xbps file, copy it to `/etc/xbps.d/` with the same name.
`/etc/xdg/fastfetch/config.jsonc` and `/etc/sv/wired-zram/conf` can be edited in place; updates
leave yours alone and drop theirs as `.new-<version>`. The installer is only on the ISO.

### elogind and greetd

elogind must only run as its runit service, but on Void it can also get started by D-Bus
activation or by a PAM session opened before it's up, and then the service fails. wired-base
replaces `/etc/dbus-1/system-services/org.freedesktop.login1.service` so D-Bus asks runit
instead. greetd and Void's SDDM service don't wait for elogind, so Wired ships
`/etc/sv/wired-greetd` (Sway, labwc) and `/etc/sv/wired-sddm` (Plasma), still named `greetd` and
`sddm` for `sv`, which wait until elogind is on the bus.

<details>
<summary><b>Upgrading from older Wired versions</b></summary>

- **Before 0.9.0 (Sway/labwc):** switched to `wired-greetd` on next boot
  (`/etc/runit/core-services/90-wired.sh`).
- **Before 1.0rc2 (KDE Plasma):** switched to `wired-sddm` on next boot, same mechanism.
- **Before 0.8.2:** `wired-base` deletes the old generated copies in `/etc/xbps.d/`.
- **Before 0.8:** run `w -Sy linux-wired` (uncomment the Wired repo in
  `/etc/xbps.d/20-wired-repo.conf` first if needed). `wired-kernel` reads the old settings from
  `limine.conf` and keeps the other entries:
  - a 0.7 kernel becomes the *previous kernel*;
  - a 0.6 kernel (all built in, with `wired-fw.cpio`) goes to `old/` on the ESP with a
    *Wired Linux (pre-0.8 kernel)* entry in `/etc/wired-boot/extra.conf`. Delete both when done.
- **0.6:** also `w -S dracut linux-firmware-amd` (or `-intel`/`-nvidia`), since those were on the
  old `ignorepkg` list. `wired-kernel` won't touch the menu without dracut.

</details>

## Hardware support

> [!IMPORTANT]
> Only an AMD desktop has been tested on real hardware. Laptops, Intel/NVIDIA GPUs and most
> Wi-Fi cards have been tested in VMs or not at all. Reports welcome.

| Area | Driver included |
|---|---|
| **Graphics** | amdgpu (AMD), i915/xe (Intel), nouveau (NVIDIA), bochs/virtio-gpu (QEMU), simpledrm (any GPU, firmware framebuffer). On the live system, Intel and NVIDIA stay on simpledrm (`/etc/modprobe.d/wired-live.conf`) because their firmware isn't on the ISO |
| **Sound** | HD-audio (Realtek and other onboard codecs, HDMI/DP audio), USB audio |
| **Wired networking** | Intel e1000e/igb/igc/ixgbe, Realtek r8169, Atheros, Broadcom tg3, Aquantia, virtio; USB Ethernet and phone tethering |
| **Wi-Fi / Bluetooth** | Intel iwlwifi, Atheros/Qualcomm ath9k–ath12k, MediaTek mt76, Realtek rtw88/rtw89/rtl8xxxu, Broadcom brcmfmac; Bluetooth (btusb) |
| **Input / USB** | game controllers (xpad, PlayStation, Nintendo, Steam), Logitech receivers, webcams (UVC), USB serial (FTDI, CH341, CP210x, PL2303), card readers, printers |
| **Laptops** | backlight, battery, hotkeys (ThinkPad, IdeaPad, ASUS, HP, Dell, Acer), I2C touchpads, AMD s2idle, temperature sensors |
| **Storage** | SATA (AHCI), NVMe, USB sticks (+UAS); ext4, btrfs, vfat, exFAT, NTFS (ntfs3), XFS, UDF, SquashFS, ISO9660; dm-crypt (LUKS), zram |
| **Virtualization** | KVM (Intel/AMD), vhost, VFIO, bridges/veth, overlayfs, nftables NAT; NTSYNC for Wine/Proton |

Live system: ~300 BusyBox applets plus wpa_supplicant, iw, cryptsetup, btrfs-progs, eudev,
libinput and util-linux's disk tools from Void.

Installed system: Void's base, your desktop, and whatever else you install with `w`.

Not supported yet: Intel SOF audio, NVIDIA's proprietary driver (no kernel headers package for
DKMS), hibernation.

## Building from source

### Dependencies (Debian/Ubuntu host)

```sh
sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
                 xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
                 busybox-static cpio fakeroot kbd console-data tzdata \
                 cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev ca-certificates zstd
```

Plus Rust (<https://rustup.rs>).

### Build

```sh
./build.sh            # -> out/wired-linux-<version>.iso
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
KERNEL=7.4 ./build.sh # a series (its newest stable release, 7.3 by default) or exact: KERNEL=7.3.5
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
```

The first build compiles the kernel (20–40 min), Limine, e2fsprogs and a static xbps, does a
sparse clone of linux-firmware, and pulls a few Void packages for the live system. Everything is
cached after that.

### Customizing

- Kernel drivers: add `CONFIG_...=m` (or `=y`) to `kernel/wired.config`, or run
  `make -C kernel-src/linux-7.3 menuconfig`.
- `overlay/` is copied over the root filesystem as-is.
- Name and version: `overlay/etc/os-release`.

### Try it in QEMU

```sh
truncate -s 8G disk.img
# UEFI (needs the ovmf package); drop -bios ... for BIOS
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd \
    -cdrom out/wired-linux-<version>.iso -drive file=disk.img,format=raw
# the graphical installer opens; from the live shell: wired-install-gui or wired-install
# then boot the installed system without the ISO:
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd -drive file=disk.img,format=raw
```

| Flag | Effect |
|---|---|
| `-device virtio-vga-gl -display gtk,gl=on` | 3D acceleration (virgl) |
| `-device qemu-xhci -device usb-tablet` | mouse follows the host pointer without grabbing |

Use 20 GB for GNOME or KDE. `./vm.sh new` and `./vm.sh` do all this for you.

### Automated tests

`test/run.sh` does a full install in QEMU unattended:

1. Boots the newest ISO in `out/` with an `install.conf` passed via `fw_cfg`. `rcS` picks it up,
   checks the live tools (`WIRED-LIVE`), installs to a blank virtio disk and powers off.
2. Boots the installed disk (typing the LUKS passphrase over serial if needed). With
   `selftest = true` a one-shot service checks services, root, swap, snapshots, Steam etc., prints
   `WIRED-SELFTEST: PASS` or `FAIL` on serial, and powers off.

```sh
test/run.sh                         # UEFI, no desktop: the quick one
test/run.sh bios gnome              # firmware uefi | bios, any desktop
test/run.sh uefi none btrfs,luks    # options: btrfs luks zram file partition noswap steam
test/run.sh disks                   # the disk options without a desktop
test/run.sh all                     # every desktop, both firmwares, the disk options, Steam
```

Needs KVM, QEMU and OVMF. Logs go to `test/logs/<case>/`. `SHOW=1` opens the VM window. CI runs
the quick cases on every push and everything on Sundays.

## Maintainers

<details>
<summary><b>Wired repository and signing key</b></summary>

| File | What it is |
|---|---|
| `repo/wired.conf` | repo URL (the folder with `x86_64-repodata`) and signer |
| `repo/wired-repo.pub.pem` | public signing key |

Get the public key from the private one:

```sh
openssl rsa -in /path/to/your-private-key.pem -pubout -out repo/wired-repo.pub.pem
```

`build.sh` installs it into the ISO's `/var/db/xbps/keys/` under its fingerprint, so xbps doesn't
prompt. `wired-base` ships the key and `/usr/share/xbps.d/20-wired-repo.conf`. The Wired repo
comes after Void's, so it can't shadow Void packages; if it's unreachable xbps just warns. Without
the `.pem` the repo is disabled in the ISO. Other `.pem` files are gitignored.

</details>

<details>
<summary><b>Publishing packages</b></summary>

`build.sh` puts `linux-wired-<version>_<rev>` and `wired-base-<version>_<rev>` in
`out/repo/x86_64/` (and in the ISO). `./build.sh publish` copies them to `~/wired/repo/x86_64/`
and runs `~/wired/publish-repo.sh` (index, sign, upload to R2). Override with `REPO_DIR` and
`PUBLISH_SCRIPT`. The static `xbps-rindex` from the build is used, so the host doesn't need xbps.

- Config-only kernel change: bump the revision in `kernel/revisions` (e.g. `7.3.7=2`).
- `wired-base` fix without a new version: bump `packages/wired-base/revisions` (e.g. `0.9.1=2`).

</details>

<details>
<summary><b>Releasing an ISO</b></summary>

`./build.sh release` uploads the last built ISO to `r2:wired-repo/iso/<version>/`
(`https://repo.lainiwakura.cc/iso/<version>/`) with a signed `SHA256SUMS` and the version's
CHANGELOG section, updates `iso/latest.json` and tags `v<version>`. It refuses on a dirty tree, an
ISO older than HEAD, an existing tag, or a missing `## <version>` in `CHANGELOG.md`.
`RELEASE_REMOTE`, `RELEASE_URL` and `PRIVKEY` override the defaults.

1. Bump `VERSION_ID` in `overlay/etc/os-release`.
2. Write the version's section in `CHANGELOG.md`.
3. Commit.
4. `./build.sh`
5. `test/run.sh`
6. `./build.sh publish`
7. `./build.sh release`

</details>

## Repository layout

| Path | Description |
|---|---|
| `build.sh` | kernel, tools, rootfs, live initramfs, ISO |
| `kernel/wired.config` | options on top of `x86_64_defconfig` |
| `kernel/revisions` | `linux-wired` revision per kernel version |
| `installer/` | `wired-install` (Rust) |
| `installer/src/auto.rs` | unattended install |
| `installer/src/gui/`, `installer/ui/` | `wired-install-gui` (`--features gui`) |
| `installer/vendor/i-slint-backend-linuxkms/` | Slint's KMS backend, patched to render in RAM and copy each frame (2–3x faster than drawing into uncached framebuffer memory) |
| `w/` | `w` (Rust) |
| `packages/linux-wired/` | kernel package hooks |
| `packages/wired-base/` | `wired-kernel`, `wired-snapshot`, runit services, dracut/xbps/D-Bus config, login fetch |
| `packages/wired-base/revisions` | `wired-base` revision per Wired version |
| `repo/` | repo URL + public key |
| `overlay/` | copied over the root filesystem |
| `overlay/etc/init.d/rcS` | live boot script |
| `overlay/etc/inittab` | live autologin on tty1, tty2, ttyS0 |
| `overlay/etc/os-release` | name and version |
| `overlay/usr/bin/wired-session` | live first screen (GUI installer, else TUI) |
| `overlay/usr/bin/fetch` | system info |
| `overlay/usr/bin/wifi` | Wi-Fi without NetworkManager |
| `overlay/usr/bin/wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | manual install tools |
| `docs/manual-install.md` | manual install guide |
| `site/` | website ([site/README.md](site/README.md)) |
| `test/run.sh` | QEMU install + first boot test |
| `vm.sh` | test VM helper |
| `.github/workflows/test.yml` | CI: ISO build + tests |
| `.github/workflows/site.yml` | CI: website → Cloudflare Pages |
| `CHANGELOG.md` | release notes |

## License

MIT for Wired's own code ([LICENSE](LICENSE)). Everything else keeps its license: Linux is
GPL-2.0, Void packages keep theirs, and `installer/vendor/` is under Slint's license. See
[CREDITS.md](CREDITS.md).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
