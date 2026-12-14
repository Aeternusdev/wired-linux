<div align="center">

# Wired Linux

**A small Linux distribution on an Arch Linux base.**

[![test](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml/badge.svg)](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml)
![version](https://img.shields.io/badge/version-2.0rc1-blue)
![arch](https://img.shields.io/badge/arch-x86__64-lightgrey)
![license](https://img.shields.io/badge/license-MIT-green)

[Download](#download) · [Install](#installation) · [Release notes](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Manual install guide](docs/manual-install.md)

</div>

---

> [!CAUTION]
> 2.0rc1 (*Girls*) is the first release on Arch Linux, and a release candidate. Still
> unconfirmed:
>
> - **Tested on 2.0:** in QEMU, console installs (UEFI and BIOS, ext4 and Btrfs, LUKS, every swap
>   kind, no network) and the graphical installer with GNOME. KDE Plasma, Xfce, Sway, labwc, Steam
>   and real hardware haven't been tried on 2.0 yet.
> - **The kernel's update policy:** `linux-wired` now builds Linux 7.3 from Linus' release. Whether
>   it follows point releases or only new mainline versions isn't settled.
> - **ISO signing:** the release still signs `SHA256SUMS` with 1.x's RSA key. It may move to the
>   GPG key that signs the packages.
> - **The screenshots and minimum sizes** are from 1.x.
>
> The migration plan is in [docs/arch-migration.md](docs/arch-migration.md).

Wired is Arch Linux's `base`, systemd and pacman with its own kernel (`linux-wired`, built from
Linus' tree with a custom config), its own installers and a package manager front-end, `w`. It
ships as a hybrid ISO for BIOS and UEFI.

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

<sub>1.0rc2 (Void base) in QEMU.</sub>

## Highlights

- Graphical installer (`wired-install-gui`, draws straight on the GPU, mouse/keyboard/Wi-Fi)
  and a TUI one (`wired-install`) that can also run unattended
- GNOME, KDE Plasma, Xfce, Sway, labwc or console only, with PipeWire, Mesa and polkit set up
- Btrfs with a snapshot before every pacman transaction, and a rollback command
- LUKS2 full-disk encryption
- `w`: pacman with safety checks (no partial upgrades, keyrings first, news before upgrading),
  snapshots and upkeep commands. All of Arch's repositories
- The kernel is a package; the previous one stays in the boot menu
- Limine, which also chainloads other systems on the ESP
- amdgpu firmware on the live ISO, so AMD GPUs work right away
- Wi-Fi on the live system (`wifi`)
- Signed packages from Wired's own pacman repository, listed after Arch's

## Download

| Version | Base | Architecture | Size | Notes |
|---|---|---|---|---|
| **[2.0rc1](https://repo.lainiwakura.cc/iso/2.0rc1/wired-linux-2.0rc1.iso)** | Arch Linux | x86_64 | 270 MB | 2.0 release candidate, [release notes](CHANGELOG.md) |
| [1.0rc2](https://repo.lainiwakura.cc/iso/1.0rc2/wired-linux-1.0rc2.iso) | Void Linux | x86_64 | 225 MB | [Release notes](CHANGELOG.md) |
| [0.9.2](https://repo.lainiwakura.cc/iso/0.9.2/wired-linux-0.9.2.iso) | Void Linux | x86_64 | 240 MB | [Release notes](CHANGELOG.md) |

[`latest.json`](https://repo.lainiwakura.cc/iso/latest.json) points at the newest release. 1.x
systems can't upgrade to 2.0 with `w -Syu`; see [SUPPORT.md](SUPPORT.md#major-versions).

### Versions and codenames

Major versions are named after the layers of *Serial Experiments Lain*, in order. 1.x is
*Weird*, 2.x is *Girls* (`VERSION_CODENAME=girls`).

| Major | Codename | Major | Codename | Major | Codename |
|---|---|---|---|---|---|
| 1 | Weird | 6 | Kids | 11 | Infornography |
| 2 | Girls | 7 | Society | 12 | Landscape |
| 3 | Psyche | 8 | Rumors | 13 | Ego |
| 4 | Religion | 9 | Protocol | | |
| 5 | Distortion | 10 | Love | | |

### Verify the download

`SHA256SUMS` is signed with the release key ([repo/wired-repo.pub.pem](repo/wired-repo.pub.pem),
also on the release server):

```sh
V=2.0rc1  # the version you downloaded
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
(cable, or Wi-Fi with `wifi`) since packages come from Arch's mirrors.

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

`w` is pacman: its flags pass straight through (`w -h` lists Wired's additions). On top of
pacman it:

- refuses partial upgrades (`-Sy pkg` without `u`) and says what to run instead
  (`--force-partial` overrides)
- updates `archlinux-keyring` and `wired-keyring` first on `-Syu`
- shows Arch's and Wired's news newer than your last full upgrade, and asks before upgrading
- prints the snapshot it took and, if pacman fails, the rollback command
- tells you to reboot after a kernel, systemd, glibc or GPU stack upgrade
- lists new `.pacnew` files after each transaction
- keeps the last 2 versions on `-Sc` (`paccache -rk2`)
- runs as your user and asks `sudo` only when root is needed

```sh
w -S nvim git        # install           w -Ss editor   # search repos
w -Syu               # full upgrade      w -Qi nvim     # package info
w -Rns nvim          # remove + deps     w -Qo /usr/bin/nvim
w -Qdtq | w -Rns -   # drop orphans      w --print -Syu # show the pacman commands
w news               # the news feeds    w pacnew       # merge .pacnew files (pacdiff)
w kernel             # installed kernels w rollback     # wired-snapshot rollback
w doctor             # failed units, .pacnew, orphans, ESP and cache space, keyring age, repo
```

The binary is `/usr/bin/wired-pkg`; `w` is `/usr/lib/wired/bin/w`, first in `PATH` (and in
sudo's `secure_path`), because `procps-ng` already has `/usr/bin/w`. Use `who` for that one.

### Wi-Fi

The live system has drivers and firmware for Intel, Qualcomm/Atheros, MediaTek, Realtek and
Broadcom cards, plus `wpa_supplicant`:

```sh
wifi                          # networks in range
wifi connect "Home"           # asks for the password (WPA2/WPA3); the network is saved
wifi status                   # wifi forget "Home"
```

Saved networks are copied to the installed system: into NetworkManager on GNOME, KDE and Xfce,
or into `/etc/wpa_supplicant/wpa_supplicant.conf` on Sway, labwc and console installs. There a
udev rule starts `wired-wifi@<interface>.service` for every Wi-Fi card once that file exists,
systemd-networkd does DHCP, and `sudo wifi connect ...` keeps working.

### Snapshots (Btrfs)

On Btrfs, a pacman hook snapshots `/` (read-only) before every transaction that installs,
upgrades or removes something, with `w` or plain `pacman`. The last 5 automatic snapshots are
kept (`WIRED_SNAPSHOT_KEEP`). `/home` is its own subvolume and isn't affected.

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

`linux-wired` is a normal package. pacman deletes an old version's files on upgrade, so two hooks
from `wired-base` keep the previous kernel: before the upgrade, `40-wired-kernel-save.hook`
copies the running and newest `/usr/lib/modules/<version>` aside; after it,
`90-wired-kernel.hook` puts them back and runs `wired-kernel`, which:

- copies the newest and previous kernels (and the running one, if older) to the ESP and builds
  their initramfs with dracut
- writes `limine.conf` with *Wired Linux* (newest) and *Wired Linux (previous kernel …)*
- removes older kernels from the ESP and `/usr/lib/modules`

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
| Mirror | `geo.mirror.pkgbuild.com` (+ other Arch mirrors, a custom URL or a local directory) |
| Desktop | GNOME (or KDE Plasma, Xfce, Sway, labwc, none) |
| Steam | no (yes: Arch's `multilib` repository, Steam, 32-bit Mesa and Vulkan) |
| Extra packages | none (e.g. `nvim git htop`) |
| Hostname | `wired` |
| Timezone | UTC |
| Locale | `en_US.UTF-8` |
| Root password | required |
| User account | optional, joins `wheel` (sudo); systemd-logind gives the session its devices |
| Kernel parameters | `quiet loglevel=3` |

The log is at `/tmp/wired-install.log` on the live system and gets copied to
`/var/log/wired-install.log`.

### Desktops

| Choice | Session | Login screen | Network | Min. root |
|---|---|---|---|---|
| **GNOME** (default) | Wayland | GDM | NetworkManager | 12 GiB |
| KDE Plasma | Wayland | SDDM | NetworkManager | 12 GiB |
| Xfce | X11 | LightDM | NetworkManager + applet | 8 GiB |
| Sway | Wayland (tiling) | greetd + tuigreet | systemd-networkd | 6 GiB |
| labwc | Wayland (stacking) | greetd + tuigreet | systemd-networkd | 6 GiB |
| None | console | getty | systemd-networkd | 4 GiB |

All of them get polkit, Mesa (radeonsi/RADV, plus Intel's or nouveau's Vulkan driver when that
GPU is there), Bluetooth and PipeWire with WirePlumber and Pulse/ALSA/JACK compat, started as
systemd user services. The desktop is installed in a separate pacman run after the base system.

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
  - *zram* (default): compressed, half the RAM, nothing on disk, through `zram-generator`.
    Wired's settings are in `/usr/lib/systemd/zram-generator.conf.d/10-wired.conf`; override
    them in `/etc/systemd/zram-generator.conf.d/`.
  - *swap file*: `/swapfile`, or `/swap/swapfile` in its own Btrfs subvolume. Encrypted along with
    root.
  - *partition*: only when erasing the disk and not encrypting.
- **Steam** turns on Arch's `multilib` repository in `/etc/pacman.conf` and installs `steam` with
  the 32-bit Mesa and Vulkan drivers.

<details>
<summary><b>What the installer does, step by step (erase mode)</b></summary>

1. GPT with a 1 MiB BIOS boot partition, a FAT32 ESP (`/boot`), optional swap partition and root
   (ext4 or Btrfs, optionally in LUKS2), plus a swap file if chosen.
2. `pacman --root /mnt -Sy base dracut sudo wired-keyring terminus-font fastfetch wireless-regdb
   <firmware> <extras>`, like pacstrap, from the chosen mirror. The packages are checked with the
   live system's keyring and cached on the new disk. Firmware follows the hardware:
   `linux-firmware-realtek` always, `-amdgpu`/`-intel`/`-nvidia`/`-broadcom`/`-atheros`/`-mediatek`
   for the GPU and Wi-Fi found, and `amd-ucode` or `intel-ucode` for the CPU. Then
   `pacman-key --init` and `--populate archlinux wired` in the new system.
3. The desktop's packages, in a second pacman run (and Steam's in a third).
4. Limine (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages).
5. `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, keymap and font in `/etc/vconsole.conf`,
   `/etc/locale.conf` and `locale-gen`, systemd-networkd and systemd-resolved (without
   NetworkManager), systemd-timesyncd, `%wheel` in sudoers.
6. Users with `useradd` (SHA-512 passwords).
7. `linux-wired` and `wired-base` from the ISO's local repo, `/etc/pacman.conf` with Wired's
   repository, `/etc/wired-boot.conf`, then `wired-kernel` (host-only initramfs with
   `crypt`/`btrfs` as needed, `limine.conf`), then `wired-setup.service` and the login screen.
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

- **Installed**: dracut's initramfs runs systemd and udev to load what's needed and mount
  `root=`, with the CPU's microcode in front; systemd-udevd loads the rest. `amdgpu` isn't in the
  initramfs (size); it loads from root with firmware from `linux-firmware-amdgpu`.
- **Live ISO**: BusyBox init. `rcS` starts `mdev`, loads modules by `modalias` with BusyBox
  `modprobe`, then starts systemd-udevd (taken from Arch's `systemd` package, without systemd as
  PID 1) for libinput. The full `amdgpu/` firmware (~30 MB, zstd) and whatever the Wi-Fi drivers
  declare (`modinfo -F firmware`) are included.

### What `wired-base` owns

Everything Wired adds on top of Arch is in `wired-base`, so it updates with `w -Syu`:

- `w` (`/usr/bin/wired-pkg`), `fetch` and the login greeting (`/etc/profile.d/wired.sh`)
- `wired-kernel` and dracut's settings, `wired-snapshot`, `wifi`
- the pacman hooks: snapshot, the two kernel hooks, and one that keeps Wired's `/etc/os-release`
  when `filesystem` is upgraded
- `/usr/lib/wired-release` and `/etc/os-release` (`ID_LIKE=arch`)
- `/etc/pacman.d/wired-mirrorlist`
- systemd units `wired-setup.service` (console palette and login banner) and
  `wired-wifi@.service`, its udev rule, and systemd-networkd's DHCP settings for cable and Wi-Fi
- zram-generator's settings
- a [fastfetch](https://github.com/fastfetch-cli/fastfetch) config (`/etc/xdg/fastfetch/config.jsonc`)
- wallpapers, the GDM logo and the desktops' default backgrounds

The signing key is in its own package, `wired-keyring`. Files in `/etc` that you edit are kept on
upgrade, and pacman writes the new version next to them as `.pacnew`: `w pacnew` walks you
through them. The installer is only on the ISO.

### Upgrading from 1.x

1.x runs on Void, with runit and xbps; `w -Syu` can't turn that into Arch, systemd and pacman.
Back up `/home` and reinstall from a 2.0 ISO. See [SUPPORT.md](SUPPORT.md#major-versions).

## Hardware support

> [!IMPORTANT]
> Only an AMD desktop has been tested on real hardware, and only on 1.x. Laptops, Intel/NVIDIA
> GPUs and most Wi-Fi cards have been tested in VMs or not at all. Reports welcome.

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

Live system: ~300 BusyBox applets plus pacman, gnupg, wpa_supplicant, iw, cryptsetup,
btrfs-progs, systemd-udevd, libinput and util-linux's disk tools, all from Arch's packages.

Installed system: Arch's `base`, your desktop, and whatever else you install with `w`.

Not supported yet: Intel SOF audio, NVIDIA's proprietary driver (no kernel headers package for
DKMS), hibernation.

## Building from source

### Dependencies (Arch Linux host)

```sh
sudo pacman -S --needed base-devel git bc xorriso grub mtools busybox cpio rust kbd cmake \
                        zstd kmod libarchive gnupg libelf openssl tzdata
```

The build signs the packages, so Wired's private key (or your own, with its fingerprint in
`packages/wired-keyring/wired-trusted`) has to be in your GPG keyring.

### Build

```sh
./build.sh            # -> out/wired-linux-<version>.iso, packages in out/arch/
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
MIRROR=https://... ./build.sh        # the Arch mirror for the live system's packages
```

The first build compiles the kernel with makepkg (20–40 min), Limine and e2fsprogs, does a
sparse clone of linux-firmware, and downloads the live system's Arch packages with `pacman -Sw`.
Everything is cached after that.

### Customizing

- Kernel drivers: add `CONFIG_...=m` (or `=y`) to `kernel/wired.config`. The version is `pkgver`
  in `packages/linux-wired/PKGBUILD`.
- `overlay/` is copied over the live root filesystem as-is.
- Name and version: `overlay/etc/os-release`.

### Try it in QEMU

```sh
truncate -s 8G disk.img
# UEFI (needs edk2-ovmf); drop -bios ... for BIOS
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/edk2/x64/OVMF.4m.fd \
    -cdrom out/wired-linux-<version>.iso -drive file=disk.img,format=raw
# the graphical installer opens; from the live shell: wired-install-gui or wired-install
# then boot the installed system without the ISO:
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/edk2/x64/OVMF.4m.fd -drive file=disk.img,format=raw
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
   `selftest = true` a one-shot systemd unit checks units, root, swap, snapshots, Steam etc.,
   prints `WIRED-SELFTEST: PASS` or `FAIL` on serial, and powers off.

```sh
test/run.sh                         # UEFI, no desktop: the quick one
test/run.sh bios gnome              # firmware uefi | bios, any desktop
test/run.sh uefi none btrfs,luks    # options: btrfs luks zram file partition noswap steam
test/run.sh disks                   # the disk options without a desktop
test/run.sh all                     # every desktop, both firmwares, the disk options, Steam
```

Needs KVM, QEMU and OVMF. Packages go through a local cache of an Arch mirror
(`test/pacman-cache.py`, in `cache/pacman/`); `MIRROR=` skips it. Logs go to
`test/logs/<case>/`. `SHOW=1` opens the VM window. The tests run by hand for now; the CI
workflow isn't ported to 2.0.

## Maintainers

<details>
<summary><b>Wired repository and signing keys</b></summary>

| File | What it is |
|---|---|
| `packages/wired-keyring/` | the packages' and repository's GPG key (ed25519, `Wired Linux <repo@lainiwakura.cc>`), as a pacman keyring |
| `packages/wired-base/mirrorlist` | where `[wired]` is served (`/etc/pacman.d/wired-mirrorlist`) |
| `repo/publish.sh` | signs, indexes and uploads the packages |
| `repo/wired-repo.pub.pem` | the RSA key that signs the ISOs' `SHA256SUMS` |

The private keys stay out of git, in `~/wired/keys/`. `build.sh` signs the packages with the GPG
key and puts Arch's and Wired's keys in the ISO's pacman keyring. Installed systems get the key
from `wired-keyring`. `[wired]` comes after `core` and `extra` in `/etc/pacman.conf`, so it can't
shadow Arch's packages.

</details>

<details>
<summary><b>Publishing packages</b></summary>

`build.sh` puts `linux-wired-<version>-<rev>`, `wired-base-<version>-<rev>` and `wired-keyring`
in `out/arch/` (and in the ISO). `./build.sh publish` runs `repo/publish.sh`: it adds the new packages
with their signatures, runs `repo-add` with a signed database in `out/arch/x86_64/`, and uploads
it with rclone to `r2:wired-repo/arch/x86_64/` (`https://repo.lainiwakura.cc/arch/x86_64/`).
`RCLONE_REMOTE`, `RCLONE_PATH` and `DRY_RUN=1` change that.

A published file never changes. The CDN caches packages for hours and pacman keeps them for
good, so a new build under an old name would reach people as a checksum error. Every build
remakes all three packages, so `publish.sh` skips a version that's already up: bump its revision
to ship it.

- Config-only kernel change: bump the revision in `kernel/revisions` (e.g. `7.3=2`).
- `wired-base` fix without a new version: bump `packages/wired-base/revisions` (e.g. `2.0rc1=2`).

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
| `build.sh` | packages (makepkg), tools, live rootfs, live initramfs, ISO |
| `kernel/wired.config` | options on top of `x86_64_defconfig` |
| `kernel/revisions` | `linux-wired` revision per kernel version |
| `installer/` | `wired-install` (Rust) |
| `installer/src/auto.rs` | unattended install |
| `installer/src/gui/`, `installer/ui/` | `wired-install-gui` (`--features gui`) |
| `installer/pacman.conf` | the installed system's `/etc/pacman.conf` |
| `installer/vendor/i-slint-backend-linuxkms/` | Slint's KMS backend, patched to render in RAM and copy each frame (2–3x faster than drawing into uncached framebuffer memory) |
| `w/` | `w` (Rust) |
| `packages/linux-wired/` | the kernel's PKGBUILD |
| `packages/wired-base/` | PKGBUILD, `wired-kernel`, `wired-snapshot`, pacman hooks, systemd units, dracut config, login fetch |
| `packages/wired-base/revisions` | `wired-base` revision per Wired version |
| `packages/wired-keyring/` | the repository's signing key, for pacman |
| `repo/` | `publish.sh` and the ISO signing key |
| `overlay/` | copied over the live root filesystem |
| `overlay/etc/init.d/rcS` | live boot script |
| `overlay/etc/inittab` | live autologin on tty1, tty2, ttyS0 |
| `overlay/etc/os-release` | name and version |
| `overlay/usr/bin/wired-session` | live first screen (GUI installer, else TUI) |
| `overlay/usr/bin/fetch` | system info |
| `overlay/usr/bin/wifi` | Wi-Fi without NetworkManager |
| `overlay/usr/bin/wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | manual install tools |
| `docs/manual-install.md` | manual install guide |
| `docs/arch-migration.md` | the plan for moving 2.0 to Arch |
| `site/` | website ([site/README.md](site/README.md)) |
| `test/run.sh`, `test/pacman-cache.py` | QEMU install + first boot test, and its package cache |
| `vm.sh` | test VM helper |
| `.github/workflows/test.yml` | CI: ISO build + tests (not ported to 2.0, runs by hand) |
| `.github/workflows/site.yml` | CI: website → Cloudflare Pages |
| `CHANGELOG.md` | release notes |

## License

MIT for Wired's own code ([LICENSE](LICENSE)). Everything else keeps its license: Linux is
GPL-2.0, Arch's packages keep theirs, and `installer/vendor/` is under Slint's license. See
[CREDITS.md](CREDITS.md).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
