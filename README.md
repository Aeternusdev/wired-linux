<div align="center">

# Wired Linux

**A small, independent Linux distribution on a Void Linux (glibc) base.**

[![test](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml/badge.svg)](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml)
![version](https://img.shields.io/badge/version-1.0rc2-blue)
![arch](https://img.shields.io/badge/arch-x86__64-lightgrey)
![license](https://img.shields.io/badge/license-MIT-green)

[Download](#download) · [Install](#installation) · [Release notes](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Manual install guide](docs/manual-install.md)

</div>

---

Wired Linux pairs a **Linux stable kernel**, built from source with its own config and shipped as
the `linux-wired` package, with **Void Linux's** `base-system`, runit and xbps. It ships as a
hybrid ISO that boots on BIOS and UEFI from a CD or a USB stick. On a live system you get a
graphical installer, a text installer and a set of tools to install by hand.

> [!WARNING]
> Wired is a young distro maintained by one person. Keep backups, and keep another system around
> for a while. See [ROADMAP.md](ROADMAP.md) for status and plans.

## Screenshots

![The graphical installer's welcome screen](docs/screenshots/installer-welcome.png)

| | |
|---|---|
| ![Choosing the disk](docs/screenshots/installer-disk.png) | ![Choosing the desktop](docs/screenshots/installer-desktop.png) |
| Disk: a picture of the partitions before anything is written | Desktop: five to pick from, plus Steam |
| ![Encryption and snapshots](docs/screenshots/installer-security.png) | ![Install finished](docs/screenshots/installer-done.png) |
| Security: LUKS2 encryption and Btrfs snapshots | Done in about five minutes |

![GNOME on Wired Linux, with fetch in a terminal](docs/screenshots/gnome-fetch.png)

<sub>Wired Linux 1.0rc2 in QEMU, installed with the graphical installer.</sub>

## Highlights

- **Graphical and text installers.** `wired-install-gui` runs directly on the GPU's display with
  mouse, keyboard and Wi-Fi support. `wired-install` is a TUI, and it can also run unattended
  from a config file.
- **Five desktops to pick from:** GNOME, KDE Plasma, Xfce, Sway and labwc, or a console-only
  system. Every desktop comes with PipeWire, Mesa, elogind and polkit already set up.
- **Btrfs with automatic snapshots.** Every upgrade is snapshotted first, and rollback takes one
  command.
- **Full-disk encryption** with LUKS2 (argon2id).
- **`w`, a short-flag package manager** (`w -Syu`) that runs on xbps, with access to all of Void's
  repositories.
- **Kernel updates as packages.** The previous kernel stays bootable from the boot menu every time.
- **Limine bootloader**, which also chainloads any other systems it finds on the ESP.
- **AMD GPUs work from first boot.** The full `amdgpu` firmware set is on the live ISO.
- **Wi-Fi on the live system** through a simple `wifi` command.
- **Signed packages and ISOs.** Wired keeps its own xbps repository next to Void's.

## Download

| Version | Architecture | Size | Notes |
|---|---|---|---|
| **[1.0rc2](https://repo.lainiwakura.cc/iso/1.0rc2/wired-linux-1.0rc2.iso)** | x86_64 | 225 MB | Release candidate for 1.0, [release notes](CHANGELOG.md) |
| [0.9.2](https://repo.lainiwakura.cc/iso/0.9.2/wired-linux-0.9.2.iso) | x86_64 | 240 MB | [Release notes](CHANGELOG.md) |

[`latest.json`](https://repo.lainiwakura.cc/iso/latest.json) always describes the newest release.

### Versions and codenames

Every major version has a codename, taken in order from the 13 layers of *Serial Experiments
Lain*. Minor versions and release candidates keep their major's name: 1.0rc2, 1.0 and 1.1 are all
*Weird*. It shows as `Wired Linux 1.0 (Weird)` and in `/etc/os-release` as `VERSION_CODENAME=weird`.

| Major | Codename | Major | Codename | Major | Codename |
|---|---|---|---|---|---|
| 1 | Weird | 6 | Kids | 11 | Infornography |
| 2 | Girls | 7 | Society | 12 | Landscape |
| 3 | Psyche | 8 | Rumors | 13 | Ego |
| 4 | Religion | 9 | Protocol | | |
| 5 | Distortion | 10 | Love | | |

After *Ego* the names come from the Wired itself: Cyberia, Accela, Navi, Knights, Copland,
Schumann, Tachibana, in that order.
### Verify the download

`SHA256SUMS` is signed with the repository key. The public key is
[in this repository](repo/wired-repo.pub.pem), and the release server has a copy too:

```sh
V=1.0rc2  # the version you downloaded
curl -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS \
     -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS.sig \
     -O https://repo.lainiwakura.cc/iso/wired.pub.pem
openssl dgst -sha256 -verify wired.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
```

If you cloned the repository, you can use `repo/wired-repo.pub.pem` instead of `wired.pub.pem`.

## Installation

### 1. Write the ISO to a USB stick

```sh
sudo dd if=wired-linux-<version>.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Copying the `.iso` onto a Ventoy stick also works.

### 2. Boot it

The graphical installer opens on its own. If it can't start on your machine, the text installer
(`wired-install`) opens instead. The installer needs internet access to download Void packages,
either over a cable or over Wi-Fi with `wifi`.

### 3. Pick an install method

| Method | Command | Use it when |
|---|---|---|
| Graphical | `wired-install-gui` | You want to point and click (it's the default) |
| Text | `wired-install` | There's no supported display driver, or you prefer a TUI |
| Unattended | `wired-install --config FILE` | You're automating installs or tests |
| Manual | `wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | You want full control: [docs/manual-install.md](docs/manual-install.md) |

### System requirements

| Setup | RAM | Disk |
|---|---|---|
| Console only | 1 GB | 8 GB |
| GNOME / KDE Plasma | 4 GB | 20 GB |

See [Desktops](#desktops) for the minimum root size of each desktop.

## Using Wired

### Package management: `w`

`w` uses short, combinable flags and runs [xbps](https://github.com/void-linux/xbps) underneath,
so it installs packages from the Void Linux repositories and the Wired repository. Run `w -h` to
see every option.

```sh
w -S nvim git        # install           w -Ss editor   # search repos
w -Syu               # full upgrade      w -Qi nvim     # package info
w -Rns nvim          # remove + deps     w -Qo /usr/bin/nvim
w -Qdtq | w -Rns -   # drop orphans      w --print -Syu # show the xbps commands
```

`w` is installed to `/usr/local/bin/w`, because Void's `procps-ng` already owns `/usr/bin/w`
(the "who is logged in" tool). `who` still does that job.

### Wi-Fi

The live system has the Wi-Fi drivers and the firmware they ask for (Intel, Qualcomm/Atheros,
MediaTek, Realtek, Broadcom), with `wpa_supplicant`:

```sh
wifi                          # networks in range
wifi connect "Home"           # asks for the password (WPA2/WPA3); the network is saved
wifi status                   # wifi forget "Home"
```

The installer carries saved networks over to the new system. On GNOME, KDE and Xfce they go into
NetworkManager. On Sway, labwc and console systems they go into
`/etc/wpa_supplicant/wpa_supplicant.conf` for the `wired-wifi` service, and the same `wifi`
command works there afterwards (`sudo wifi connect ...`).

### Snapshots (Btrfs)

On Btrfs, `w -Syu` takes a read-only snapshot of `/` before upgrading. It only does this when
there's something to upgrade, and it keeps the newest 5 automatic snapshots. `/home` is a separate
subvolume, so snapshots and rollbacks never touch your files.

```sh
wired-snapshot                      # list
sudo wired-snapshot create "before trying X"
sudo wired-snapshot rollback 2026-12-05_21-30-00   # that snapshot boots from the next reboot
sudo wired-snapshot delete 2026-12-05_21-30-00
```

A rollback saves the running system as a snapshot too (`...-before-rollback`), so the rollback
itself can be undone. It also rewrites the boot menu for the kernels inside the snapshot.

If the system doesn't boot at all, try the *previous kernel* entry first. To roll back from the
live ISO, rename the subvolumes by hand: mount the Btrfs top level (`mount -o subvolid=5`), move
`@` out of the way and run `btrfs subvolume snapshot @snapshots/<name> @`.

### Kernel updates

The kernel is a regular package, `linux-wired`, so `w -Syu` updates it like anything else. Its
hooks run **`wired-kernel`**, which does three things:

- copies the newest and previous kernels to the ESP (plus the running one, if it's older) and
  builds their initramfs with dracut;
- writes `limine.conf`, where *Wired Linux* boots the newest kernel and *Wired Linux (previous
  kernel …)* boots the one before it (pick that entry if an update breaks booting);
- removes older kernels from both the ESP and `/usr/lib/modules`. The package is marked
  "preserve", so xbps leaves those files for `wired-kernel` to manage.

| File / command | Purpose |
|---|---|
| `/etc/wired-boot.conf` | kernel command line, menu timeout, ESP and kernel locations |
| `/etc/wired-boot/extra.conf` | boot entries for other systems |
| `wired-kernel` | apply changes to the files above |
| `wired-kernel rebuild` | rebuild every initramfs (for example, after changing dracut's config) |
| `wired-kernel list` | show which kernel boots by default |

Limine's menu also has a *safe graphics (nomodeset)* entry. It falls back to the firmware
framebuffer in case the GPU driver misbehaves.

## Installer reference

### Graphical installer

`wired-install-gui` is written in Rust with [Slint](https://slint.dev). It draws straight on the
display through DRM/KMS with software rendering, with no X or Wayland involved, and reads the mouse
and keyboard through libinput. It runs the same steps and the same install code as the text
installer: welcome, language and keyboard (with a box to test the layout), network (a Wi-Fi list),
disk (a picture of the partitions, with erase / alongside / replace), desktop, account, security,
review, then a progress screen and a restart button.

- It needs a display driver: `amdgpu` on AMD, a virtual GPU in a VM, or the firmware framebuffer
  (`simpledrm`) on anything else, which includes Intel and NVIDIA on the live system. If there's no driver or it fails, the live system
  falls back to the text installer. The boot menu's "text installer" entry skips the graphical
  one.
- "Try it: open a terminal" drops you into the live shell, and `wired-install-gui` brings the
  installer back.
- Dead keys (´ + a) don't compose yet. Type accented letters with the layout's own keys.
- `wired-install-gui --screenshot DIR` renders every page to PNG with sample data and no display.

### Text installer

`wired-install` is a Rust TUI built on ratatui. It starts in a guided mode with one step at a time
(language, network, disk, desktop, account, security, review). **"All settings on one screen"**
(advanced) puts everything on a single page:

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

Every install logs to `/tmp/wired-install.log` on the live system (check it after a failure) and
leaves a copy at `/var/log/wired-install.log` on the installed system.

### Desktops

| Choice | Session | Login screen | Network | Min. root |
|---|---|---|---|---|
| **GNOME** (default) | Wayland | GDM | NetworkManager | 12 GiB |
| KDE Plasma | Wayland | SDDM | NetworkManager | 12 GiB |
| Xfce | X11 | LightDM | NetworkManager + applet | 8 GiB |
| Sway | Wayland (tiling) | greetd + tuigreet | dhcpcd | 6 GiB |
| labwc | Wayland (stacking) | greetd + tuigreet | dhcpcd | 6 GiB |
| None | console | agetty | dhcpcd | 4 GiB |

Every desktop also gets dbus, elogind and polkit, Mesa (radeonsi/RADV, llvmpipe, virgl), and
PipeWire as the sound server (WirePlumber, plus PulseAudio and ALSA compatibility). PipeWire is
started through XDG autostart, `/etc/sway/config.d/50-wired.conf` or `/etc/xdg/labwc/autostart`.
The desktop is installed in a second xbps run after the base system, so a failure there is easy to
tell apart from a base-system failure.

### Install modes

- **Erase the whole disk** (the default): a fresh GPT, Wired's own ESP, and UEFI + BIOS boot.
- **Use free space**: adds one ext4 partition in unallocated space and touches nothing else.
- **Use an existing partition**: formats the partition you pick. The picker shows each partition's
  filesystem, label and "last mounted at", and flags anything that looks like another system's
  `/`.

The two sharing modes need UEFI and a GPT disk. They **reuse the existing EFI partition without
formatting it**. Wired only adds `EFI/wired/` (Limine, `limine.conf`, `vmlinuz-wired`), creates a
"Wired Linux" firmware boot entry and, by default, puts it first in `BootOrder`. Limine's menu
lists the other bootloaders it finds on the ESP (`EFI/ubuntu/shimx64.efi`, Windows Boot
Manager...) and chainloads them. The firmware's own boot menu keeps the old entries, so you can
always get back.

> [!NOTE]
> `wired-install` never shrinks partitions. Free up space first, for example with GParted from any
> live USB.

### Filesystem, encryption, swap

- **ext4** or **Btrfs**. Btrfs gets the subvolumes `@` (`/`), `@home` (`/home`) and `@snapshots`
  (`/.snapshots`), zstd compression and `noatime`. See [Snapshots](#snapshots-btrfs).
- **Encryption**: the root partition becomes LUKS2 (argon2id) with the filesystem inside it. The
  initramfs asks for the passphrase at every boot before anything else, using your keyboard
  layout. The EFI partition (Limine and the kernels) stays readable, as it has to. **Without the
  passphrase there is no way back in.**
- **Swap**:
  - *zram* (the default) is a compressed swap device in RAM, half the size of the RAM. It puts
    nothing on disk and is fast. It runs as the `wired-zram` service, with settings in
    `/etc/sv/wired-zram/conf`.
  - A *swap file* lives on the root filesystem, so it gets encrypted along with it. It's at
    `/swapfile`, or at `/swap/swapfile` in its own Btrfs subvolume outside the snapshots.
  - A *partition* is only offered when erasing the disk, and not with encryption (it wouldn't be
    encrypted).
- **Steam** enables Void's `nonfree` and `multilib` repositories from the chosen mirror (in
  `/etc/xbps.d/`) and installs `steam` with the 32-bit libraries and Mesa drivers games need.

<details>
<summary><b>What the installer does, step by step (erase mode)</b></summary>

1. Creates a GPT with a 1 MiB BIOS boot partition, a FAT32 ESP (`/boot`), an optional swap
   partition and the root (ext4 or Btrfs, optionally inside LUKS2), plus a swap file if you chose
   one.
2. Runs `xbps-install -S -r /mnt base-system dracut fastfetch <extras>` from the chosen Void mirror, along
   with the firmware this machine needs: `linux-firmware-network` always (wired NICs, Wi-Fi,
   Bluetooth), and `-amd`, `-intel`, `-nvidia` or `-broadcom` when that GPU, CPU or Wi-Fi card is
   present. Void's own kernel and the firmware meta-packages are blocked with `ignorepkg` in
   `/usr/share/xbps.d/10-wired-ignore.conf`, which is written before the first xbps run and then
   owned by `wired-base`.
3. Installs the desktop's packages in a separate `xbps-install` run.
4. Installs **Limine** (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages).
5. Writes the system config: `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, `KEYMAP` in
   `/etc/rc.conf`, the locale in `/etc/locale.conf` and `/etc/default/libc-locales`, runit
   services (`dhcpcd`, gettys) and `%wheel` in sudoers. It also enables the desktop's services
   (display manager, dbus, elogind, NetworkManager).
6. Creates users (SHA-512 passwords), then runs `xbps-reconfigure -fa` inside the new system.
7. Installs `linux-wired` and `wired-base` from the ISO's local repository and writes
   `/etc/wired-boot.conf`. Then it runs `wired-kernel`, which puts the kernel and a host-only
   initramfs (dracut, with `crypt`/`btrfs` when the root needs them) on the ESP and writes
   `limine.conf`. Finally it enables wired-base's services (`wired-zram`, `wired-wifi`, greetd).
8. Writes `/etc/wired-release` with this machine's desktop. The Wired version itself comes from
   `wired-base`.

</details>

### Unattended install

`wired-install --config FILE` installs with no interface and prints its log to stdout. It exits
with code 0 on success. FILE is a few `key = value` lines (a flat subset of TOML):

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

Everything every boot needs is built into the kernel: disks (AHCI, NVMe, virtio), filesystems, the
console and wired NICs. Drivers that need firmware or that create input devices are **modules**:
`amdgpu`, `usbhid`/`hid-generic`, `psmouse` and touchpads.

- **Installed system**: dracut's initramfs starts udev, which loads the drivers the hardware asks
  for and mounts `root=`. After that, runit's udev loads the rest. `amdgpu` is left out of the
  initramfs on purpose to keep the image small. It loads from the root filesystem, with its
  firmware from `linux-firmware-amd`.
- **Live ISO**: `rcS` starts `mdev` and uses BusyBox `modprobe` to load the module named by each
  device's `modalias`. Then it starts udev (eudev), which the graphical installer needs for libinput's
  mouse and keyboard. The whole
  `amdgpu/` firmware set (zstd-compressed, about 30 MB) is on the live system, as is the firmware
  the Wi-Fi drivers declare (`modinfo -F firmware`).

### What `wired-base` owns

Everything Wired adds on top of Void that should follow updates lives in the `wired-base` package,
so `w -Syu` brings it to installed systems. It contains:

- `w`, `fetch` and the login `fetch` (`/etc/profile.d/wired.sh`)
- `wired-kernel` and dracut's settings, `wired-snapshot`, `wifi`
- the Wired version (`/usr/lib/wired-release`) and `/etc/os-release` (Wired Linux,
  `ID_LIKE=void`)
- the `ignorepkg` list, and the Wired repository with its signing key (`/usr/share/xbps.d/`,
  `/var/db/xbps/keys/`)
- the runit services `wired-zram`, `wired-wifi`, `wired-greetd` and `wired-sddm`, which the
  installer enables when they apply
- a [fastfetch](https://github.com/fastfetch-cli/fastfetch) setup with the Wired mark
  (`/etc/xdg/fastfetch/config.jsonc`); new installs get fastfetch itself, older ones with
  `w -S fastfetch`

To change one of the xbps files, copy it to `/etc/xbps.d/` under the same name, and the copy takes
precedence. `/etc/xdg/fastfetch/config.jsonc` and `/etc/sv/wired-zram/conf` can be edited in place:
an update keeps your version and puts its own next to it as `.new-<version>`. A
`~/.config/fastfetch/config.jsonc` overrides the system one. The installer itself only lives on the
ISO.

### elogind and greetd

elogind runs only as its runit service. Void's elogind can also be started by whatever asks for it
first: by D-Bus activation (wired-base's
`/etc/dbus-1/system-services/org.freedesktop.login1.service` asks runit instead), or by a PAM
session that opens before elogind is up. greetd starts without waiting, and Void's SDDM service asks
D-Bus for elogind before starting, so for Sway and labwc the service is wired-base's
`/etc/sv/wired-greetd` (still named `greetd` for `sv`) and for KDE Plasma `/etc/sv/wired-sddm`
(still named `sddm`). Both only start once elogind is on the bus.

<details>
<summary><b>Upgrading from older Wired versions</b></summary>

- **Before 0.9.0 (Sway/labwc):** these systems switch to `wired-greetd` at their next boot
  (`/etc/runit/core-services/90-wired.sh`).
- **Before 1.0rc2 (KDE Plasma):** these systems switch to `wired-sddm` at their next boot, the same
  way.
- **Before 0.8.2:** these installs had generated copies of the xbps files in `/etc/xbps.d/`.
  `wired-base` removes them so its own files take effect.
- **Before 0.8:** switch with `w -Sy linux-wired`. If `/etc/xbps.d/20-wired-repo.conf` has the
  Wired repository commented out, enable it first. `wired-kernel` reads the old settings back from
  `limine.conf`, keeps the other systems' entries, and keeps the old kernel bootable:
  - a 0.7 kernel becomes the *previous kernel*;
  - a 0.6 kernel (everything built in, with `wired-fw.cpio`) is moved to `old/` on the ESP with its
    own *Wired Linux (pre-0.8 kernel)* entry in `/etc/wired-boot/extra.conf`. Delete that block and
    the folder once you no longer need them.
- **0.6:** these systems had `dracut` and the firmware packages on their `ignorepkg` list, so also
  run `w -S dracut linux-firmware-amd` (or `-intel`/`-nvidia` for that GPU). `wired-kernel` won't
  touch the boot menu without dracut, and it warns about any GPU whose firmware package is missing.

</details>

## Hardware support

> [!IMPORTANT]
> The drivers below are in Wired's kernel, but so far only an AMD desktop has been tested on real
> hardware. Laptops, Intel and NVIDIA GPUs and most Wi-Fi cards have only been tested in VMs or
> not at all. Reports are welcome.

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

**Live system tools:** about 300 BusyBox tools (vi, top, ip, ping, wget, mount, tar, httpd,
telnet...) plus, from Void, wpa_supplicant, iw, cryptsetup, btrfs-progs, eudev, libinput and
util-linux's sfdisk/fdisk/cfdisk/lsblk/blkid.

**Installed system:** Void's base (runit, glibc, bash, eudev, dhcpcd, sudo...), your desktop of
choice, and anything else from Void's repositories through `w`.

**Not supported yet:** Intel SOF audio on recent laptops, NVIDIA's proprietary driver (Wired's
kernel has no headers package for DKMS), hibernation.

## Building from source

### Dependencies (Debian/Ubuntu host)

```sh
sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
                 xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
                 busybox-static cpio fakeroot kbd console-data tzdata \
                 cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev ca-certificates zstd
```

You also need Rust: <https://rustup.rs>.

### Build

```sh
./build.sh            # -> out/wired-linux-<version>.iso
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
KERNEL=7.4 ./build.sh # a series (its newest stable release, 7.3 by default) or exact: KERNEL=7.3.5
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
```

The first build does all of the following:

- clones and compiles the kernel (about 20–40 min, depending on your CPU), Limine, e2fsprogs and a
  static xbps (with a minimal libarchive);
- fetches the firmware the live system needs from linux-firmware, as a sparse clone of `amdgpu/`
  and the Wi-Fi folders;
- downloads a few Void packages for the live system (`wpa_supplicant`, `iw`, `cryptsetup`,
  `btrfs-progs` and `util-linux`). Only their programs and libraries are added, next to BusyBox.

Everything is cached, so later builds only redo what changed.

### Customizing

- **Kernel drivers:** add a `CONFIG_...=m` line (or `=y` if boot needs it) to
  `kernel/wired.config` and rebuild. For a menu, run `make -C kernel-src/linux-7.3 menuconfig`.
- **Root filesystem:** anything in `overlay/` is copied as-is on top of it.
- **Name and version:** edit `overlay/etc/os-release`.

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
| `-device virtio-vga-gl -display gtk,gl=on` | 3D acceleration in the VM (virgl) |
| `-device qemu-xhci -device usb-tablet` | a mouse that follows the host pointer (the default PS/2 mouse only moves after Ctrl+Alt+G grabs it) |

For GNOME or KDE, use a 20 GB disk (`truncate -s 20G disk.img`). `./vm.sh new` (a fresh disk plus
the ISO) and `./vm.sh` (boot the install) are shortcuts for the same thing.

### Automated tests

**`test/run.sh`** tests a whole install in QEMU with nobody at the keyboard:

1. It boots the newest ISO in `out/`, handing it an `install.conf` through QEMU's `fw_cfg`. The
   live system's `rcS` finds the file, checks that its Void programs run (`WIRED-LIVE`), installs
   onto a blank virtio disk and powers off.
2. It boots the installed disk, typing the LUKS passphrase on the serial console when asked.
   Because of `selftest = true`, the installer added a one-shot runit service. That service waits
   for the network; checks every enabled service, the root filesystem, swap, a Btrfs snapshot,
   Steam and so on; prints `WIRED-SELFTEST: PASS` (or `FAIL` with what failed) on the serial port;
   and powers off.

```sh
test/run.sh                         # UEFI, no desktop: the quick one
test/run.sh bios gnome              # firmware uefi | bios, any desktop
test/run.sh uefi none btrfs,luks    # options: btrfs luks zram file partition noswap steam
test/run.sh disks                   # the disk options without a desktop
test/run.sh all                     # every desktop, both firmwares, the disk options, Steam
```

The tests need KVM and QEMU (plus OVMF for UEFI). Logs and disks go to `test/logs/<case>/`
(`install.log`, `boot.log`), and the exit code tells you whether everything passed. Each case
downloads its packages from the Void mirror, so a desktop case takes a while. The serial console
is shown live, and `SHOW=1` also opens the VM's screen. GitHub Actions builds the ISO and runs
`test/run.sh` on every push, and runs the full matrix on Sundays.

## Maintainers

<details>
<summary><b>Wired repository and signing key</b></summary>

Wired has its own signed xbps repository next to Void's, for Wired's packages. It's configured in
`repo/`:

| File | What it is |
|---|---|
| `repo/wired.conf` | the repository URL (the folder holding `x86_64-repodata`) and who signed it |
| `repo/wired-repo.pub.pem` | the **public** half of the signing key (safe to commit) |

Export the public key from the private key you sign with (`xbps-rindex --sign --privkey ...`):

```sh
openssl rsa -in /path/to/your-private-key.pem -pubout -out repo/wired-repo.pub.pem
```

When both files are present, `build.sh` puts the key in the ISO's `/var/db/xbps/keys/` in xbps'
own format. The key is named after its fingerprint, so xbps never asks "import this key?".
`wired-base` ships the key and `/usr/share/xbps.d/20-wired-repo.conf`, so installed systems keep up
if either one changes. The Wired repository is listed after Void's mirror, so it adds packages
without shadowing Void's. If it's empty or unreachable, you only get a warning. Without the `.pem`,
the ISO is built with the repository disabled. `.gitignore` keeps every other `.pem` (your private
key) out of git.

</details>

<details>
<summary><b>Publishing packages</b></summary>

`build.sh` leaves the packages (`linux-wired-<version>_<rev>` and
`wired-base-<Wired version>_<rev>`) in `out/repo/x86_64/` and also ships them in the ISO.

`./build.sh publish` copies them to `~/wired/repo/x86_64/` and runs `~/wired/publish-repo.sh`,
which indexes them, signs them with the private key (kept outside this tree) and uploads them to
R2. `REPO_DIR` and `PUBLISH_SCRIPT` override those paths. The static `xbps-rindex` from the build
goes first in `PATH`, so the host doesn't need xbps installed.

- When only the kernel config changed, bump that kernel version's revision in `kernel/revisions`
  (e.g. `7.3.7=2`) so installed systems see an update.
- For a `wired-base` fix without a new Wired version, bump `packages/wired-base/revisions`
  (e.g. `0.9.1=2`).

</details>

<details>
<summary><b>Releasing an ISO</b></summary>

`./build.sh release` publishes the ISO from the last build:

- the ISO goes to `r2:wired-repo/iso/<version>/` (served at
  `https://repo.lainiwakura.cc/iso/<version>/`), together with a `SHA256SUMS` signed by the
  repository's private key and that version's notes from `CHANGELOG.md`;
- it updates `iso/latest.json` (version, URL, size and checksum, which is what the Wired page
  reads);
- it tags the commit `v<version>`.

A release is tied to a commit, so the command refuses to run with a dirty tree, an ISO built
before the last commit, a version that's already tagged, or a version with no `## <version>`
section in `CHANGELOG.md`. `RELEASE_REMOTE`, `RELEASE_URL` and `PRIVKEY` override the defaults.

**Steps for a new version:**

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
| `build.sh` | compiles the kernel, modules and tools, builds the rootfs, packs the live initramfs, makes the ISO |
| `kernel/wired.config` | kernel options on top of `x86_64_defconfig` (boot essentials built in, the rest as modules) |
| `kernel/revisions` | `linux-wired` package revision per kernel version (bump on config-only changes) |
| `installer/` | `wired-install` source (Rust) |
| `installer/src/auto.rs` | `wired-install --config`: the unattended install |
| `installer/src/gui/`, `installer/ui/` | `wired-install-gui`: Rust side and Slint interface (built with `--features gui`) |
| `installer/vendor/i-slint-backend-linuxkms/` | Slint's KMS backend, patched so the software renderer draws in RAM and copies each frame to the screen (drawing straight into the framebuffer's uncached memory was 2–3x slower) |
| `w/` | `w`, the package manager front-end for xbps (Rust) |
| `packages/linux-wired/` | the kernel package's hooks (run `wired-kernel` after install/removal) |
| `packages/wired-base/` | `wired-kernel`, `wired-snapshot`, runit services, dracut/xbps/D-Bus settings, login fetch; packaged with `w`, `fetch` and `wifi` |
| `packages/wired-base/revisions` | `wired-base` revision per Wired version (bump for a fix without a new version) |
| `repo/` | Wired's package repository: URL + public signing key |
| `overlay/` | copied as-is on top of the root filesystem (edit this to customize) |
| `overlay/etc/init.d/rcS` | live boot script: mounts, keymap, hotplug (mdev), driver modules, DHCP |
| `overlay/etc/inittab` | live system: auto-login shells on tty1, tty2 and ttyS0 |
| `overlay/etc/os-release` | name and version |
| `overlay/usr/bin/wired-session` | the live system's first screen: the graphical installer, else the text one |
| `overlay/usr/bin/fetch` | system info screen |
| `overlay/usr/bin/wifi` | Wi-Fi without NetworkManager (live system, and in `wired-base`) |
| `overlay/usr/bin/wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | manual install tools (live system) |
| `docs/manual-install.md` | the manual install guide |
| `site/` | the website: `site/build.py` builds it from this repository ([site/README.md](site/README.md)) |
| `test/run.sh` | automated install + first-boot test in QEMU |
| `vm.sh` | test VM helper |
| `.github/workflows/test.yml` | CI: builds the ISO and runs the tests |
| `.github/workflows/site.yml` | CI: builds the website and publishes it to Cloudflare Pages |
| `CHANGELOG.md` | release notes per version |

## License

Wired Linux's own code is under the [MIT license](LICENSE). The packages it builds and installs
keep their own licenses: Linux is GPL-2.0, and Void's packages keep theirs. `installer/vendor/`
is Slint's code under Slint's license, not MIT. Third-party software, fonts and their licenses
are listed in [CREDITS.md](CREDITS.md).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
