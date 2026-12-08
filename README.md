# Wired Linux

[![test](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml/badge.svg)](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml)

A small Linux distro: Linux stable (Greg Kroah-Hartman's tree, compiled from source with Wired's
config and shipped as the `linux-wired` package) on top of a **Void Linux (glibc)** base. The ISO
boots into a BusyBox live root shell, Arch-style;
`wired-install` installs Void's `base-system` with xbps, Wired's kernel, the Limine bootloader and,
if you want one, a desktop (GNOME, KDE Plasma, Xfce, Sway or labwc), and `w` gives you
pacman-style package management (`w -Syu`). AMD GPUs get the full `amdgpu` driver from boot.
The installer can put the root on Btrfs (with snapshots before every upgrade) and inside LUKS
encryption; the live system has Wi-Fi (`wifi`), and everything can also be installed by hand
(`wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot`).

Boots on BIOS and UEFI, from a CD or a USB stick (hybrid ISO).

## Download

**[Wired Linux 0.9.1](https://repo.lainiwakura.cc/iso/0.9.1/wired-linux-0.9.1.iso)** (215 MB, x86_64,
[release notes](CHANGELOG.md)). The newest version is always described in
[`latest.json`](https://repo.lainiwakura.cc/iso/latest.json). Check the download (the key is
also [in this repository](repo/wired-repo.pub.pem)):

```sh
curl -O https://repo.lainiwakura.cc/iso/0.9.1/SHA256SUMS -O https://repo.lainiwakura.cc/iso/0.9.1/SHA256SUMS.sig
openssl dgst -sha256 -verify repo/wired-repo.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
```

Write it to a USB stick (`dd`, see below, or Ventoy) and boot it: the graphical installer opens
by itself (mouse and keyboard, Wi-Fi included). On machines where it can't start, the text
installer (`wired-install`) opens instead. It's a young distro made by one person: keep backups, and keep
another system around for a while. Status and plans: [ROADMAP.md](ROADMAP.md).

The code is under the [MIT license](LICENSE); the packages it builds and installs keep their own
licenses (Linux: GPL-2.0, Void's packages: theirs).

## Build

```sh
sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
                 xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
                 busybox-static cpio fakeroot kbd console-data tzdata \
                 cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev ca-certificates zstd
# plus Rust: https://rustup.rs

./build.sh            # -> out/wired-linux-0.9.1.iso
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
KERNEL=7.4 ./build.sh # a series (its newest stable release, 7.3 by default) or exact: KERNEL=7.3.5
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
```

The first build clones and compiles the kernel (~20–40 min depending on your CPU), Limine,
e2fsprogs and a static xbps (with a minimal libarchive), fetches the firmware the live system
needs from linux-firmware (a sparse clone: `amdgpu/` and the Wi-Fi folders), and downloads a few
Void packages for the live system: `wpa_supplicant`, `iw`, `cryptsetup`, `btrfs-progs` and
`util-linux` (only their programs and libraries go in, next to BusyBox). Everything is cached, so
later builds only redo what changed. The installer needs internet access (it downloads Void
packages): a cable, or Wi-Fi with `wifi`.

## Try it in QEMU (with a disk to install to)

```sh
truncate -s 8G disk.img
# UEFI (needs the ovmf package); drop -bios ... for BIOS
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd \
    -cdrom out/wired-linux-0.9.1.iso -drive file=disk.img,format=raw
# the graphical installer opens; from the live shell: wired-install-gui or wired-install
# then boot the installed system without the ISO:
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd -drive file=disk.img,format=raw
```

Console-only installs are happy with `-m 1G` and an 8 GB disk; for GNOME or KDE give it 4G of RAM
and a 20 GB disk (`truncate -s 20G disk.img`). Add `-device virtio-vga-gl -display gtk,gl=on` for
3D acceleration in the VM (virgl), and `-device qemu-xhci -device usb-tablet` for a mouse that
follows your host pointer (the default PS/2 mouse only moves after Ctrl+Alt+G grabs it).

## Flash to a USB stick

```sh
sudo dd if=out/wired-linux-0.9.1.iso of=/dev/sdX bs=4M status=progress oflag=sync
```
(or just drop the .iso on a Ventoy stick)

## wired-install-gui

The graphical installer the live system opens on its first screen: Rust + [Slint](https://slint.dev),
drawn straight on the GPU's display (DRM/KMS, software rendering, no X or Wayland), with the mouse
and keyboard through libinput. Same steps and the same install code as the text installer: welcome,
language and keyboard (with a box to try the layout), network (Wi-Fi list), disk (a picture of the
partitions, erase / alongside / replace), desktop, account, security, review, then the progress
and a restart button.

- It needs a display driver: Intel, AMD, NVIDIA (nouveau), virtual GPUs, or the firmware's
  framebuffer (`simpledrm`) on anything else. Without one, or if it fails, the live system
  falls back to the text installer; the boot menu's "text installer" entry skips it.
- "Try it: open a terminal" leaves to the live shell; `wired-install-gui` brings it back.
- Dead keys (´ + a) don't compose yet: type accented letters with the layout's own keys.
- `wired-install-gui --screenshot DIR` renders every page to PNG without a display, with sample
  data (how the screenshots for development are made).

## wired-install

A Rust TUI (ratatui). It starts in a guided mode, one step at a time (language, network, disk,
desktop, account, security, review); "All settings on one screen" (advanced) has everything:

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

### Desktops

| Choice | Session | Login screen | Network | Min. root |
|---|---|---|---|---|
| **GNOME** (default) | Wayland | GDM | NetworkManager | 12 GiB |
| KDE Plasma | Wayland | SDDM | NetworkManager | 12 GiB |
| Xfce | X11 | LightDM | NetworkManager + applet | 8 GiB |
| Sway | Wayland (tiling) | greetd + tuigreet | dhcpcd | 6 GiB |
| labwc | Wayland (stacking) | greetd + tuigreet | dhcpcd | 6 GiB |
| None | console | agetty | dhcpcd | 4 GiB |

Every desktop also gets dbus + elogind + polkit, Mesa (radeonsi/RADV, llvmpipe, virgl), and
PipeWire as the sound server (WirePlumber, PulseAudio and ALSA compatibility), started through
XDG autostart, `/etc/sway/config.d/50-wired.conf` or `/etc/xdg/labwc/autostart`. It's installed
in a second xbps run after the base system, so a failure there is easy to tell apart.

elogind runs only as its runit service. Void's elogind can also be started by whoever asks for
it first: by D-Bus activation (wired-base's `/etc/dbus-1/system-services/org.freedesktop.login1.service`
asks runit instead) or by a PAM session that opens before elogind is up. greetd starts with no
wait, so for Sway and labwc its service is wired-base's `/etc/sv/wired-greetd` (still named
`greetd` for `sv`), which starts greetd only once elogind is on the bus. Sway/labwc systems
installed before 0.9.0 switch to it at their next boot (`/etc/runit/core-services/90-wired.sh`).

### Install modes

- **Erase the whole disk**: fresh GPT, Wired's own ESP, UEFI + BIOS boot. The default.
- **Use free space**: adds one ext4 partition in unallocated space. Nothing else is touched.
- **Use an existing partition**: formats the partition you pick (the picker shows filesystem,
  label and "last mounted at", and flags anything that looks like another system's `/`).

The two sharing modes need UEFI and a GPT disk. They **reuse the existing EFI partition without
formatting it**: Wired only adds `EFI/wired/` (Limine, `limine.conf`, `vmlinuz-wired`), creates a
"Wired Linux" firmware boot entry (efivarfs, like efibootmgr) and, by default, puts it first in
`BootOrder`. Limine's menu lists the other bootloaders it finds on the ESP (`EFI/ubuntu/shimx64.efi`,
Windows Boot Manager...) and chainloads them. The firmware's own boot menu still has the old
entries, so you can always get back.

`wired-install` never shrinks partitions: free up space first (GParted from any live USB).

### Filesystem, encryption, swap

- **ext4** or **Btrfs**. Btrfs gets subvolumes `@` (`/`), `@home` (`/home`) and `@snapshots`
  (`/.snapshots`), zstd compression and `noatime`; see [Snapshots](#snapshots-btrfs).
- **Encryption**: the root partition becomes LUKS2 (argon2id) with the filesystem inside. The
  passphrase is asked at every boot by the initramfs, before anything else (with your keyboard
  layout). The EFI partition (Limine, kernels) stays readable, as it must. There's no way back
  in without the passphrase.
- **Swap**: *zram* (default) is a compressed swap device in RAM, half the RAM's size: nothing on
  disk, and fast (the `wired-zram` service; settings in `/etc/sv/wired-zram/conf`). A *swap
  file* lives on the root filesystem, so it's encrypted along with it (`/swapfile`, or
  `/swap/swapfile` in its own Btrfs subvolume, outside the snapshots). A *partition* is only
  offered when erasing the disk, and not with encryption (it wouldn't be encrypted).
- **Steam** enables Void's `nonfree` and `multilib` repositories (from the chosen mirror, in
  `/etc/xbps.d/`) and installs `steam` with the 32-bit libraries and Mesa drivers games need.

What it does (erase mode):

1. GPT: BIOS boot 1 MiB + ESP FAT32 (`/boot`) + optional swap + root (ext4 or Btrfs, optionally
   inside LUKS2); a swap file if chosen
2. `xbps-install -S -r /mnt base-system dracut <extras>` from the chosen Void mirror, plus the
   firmware this machine needs: `linux-firmware-network` always (wired NICs, Wi-Fi, Bluetooth),
   `-amd`, `-intel`, `-nvidia`, `-broadcom` when such a GPU/CPU/Wi-Fi card is there. Void's own
   kernel and the firmware meta-packages are blocked with `ignorepkg` in
   `/usr/share/xbps.d/10-wired-ignore.conf` (written before the first xbps run, then owned by
   `wired-base`)
3. The desktop's packages, in their own `xbps-install` run
4. **Limine** (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages)
5. Void-style config: `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, `KEYMAP` in `/etc/rc.conf`,
   locale in `/etc/locale.conf` + `/etc/default/libc-locales`, runit services (`dhcpcd`, gettys),
   `%wheel` in sudoers; the desktop's services (display manager, dbus, elogind, NetworkManager)
6. Users (SHA-512 passwords), then `xbps-reconfigure -fa` inside the new system
7. The `linux-wired` and `wired-base` packages from the ISO's local repository, `/etc/wired-boot.conf`,
   then `wired-kernel`: kernel + host-only initramfs (dracut, with `crypt`/`btrfs` when the root
   needs them) on the ESP and `limine.conf`; then wired-base's services (`wired-zram`,
   `wired-wifi`, greetd)
8. `/etc/wired-release`: this machine's desktop (the Wired version itself comes from `wired-base`)

### What wired-base owns

Everything Wired adds on top of Void that should follow updates is in the `wired-base` package,
so `w -Syu` brings it to installed systems: `w`, `fetch` and the login `fetch`
(`/etc/profile.d/wired.sh`), `wired-kernel` and dracut's settings, `wired-snapshot`, `wifi`, the
Wired version (`/usr/lib/wired-release`), the `ignorepkg` list and the Wired repository with its
signing key (`/usr/share/xbps.d/`, `/var/db/xbps/keys/`), `/etc/os-release` (Wired Linux,
`ID_LIKE=void`: what fastfetch and other tools read; Void's `base-files` doesn't extract its
own), and runit services: `wired-zram`,
`wired-wifi` and `wired-greetd` (enabled by the installer when they apply). To change one of the xbps files, copy it to
`/etc/xbps.d/` under the same name: that copy wins. (Installs from before 0.8.2 had generated
copies there; `wired-base` removes them so its own take effect.) The installer itself only lives
on the ISO.

Limine's menu also has a *safe graphics (nomodeset)* entry, which falls back to the firmware
framebuffer if the GPU driver ever misbehaves.

### Kernel, modules and initramfs

Since 0.7 Wired boots the way Void (and most distros) do. What every boot needs is built into the
kernel: disks (AHCI, NVMe, virtio), filesystems, console, wired NICs. Drivers that need firmware or
that create input devices are **modules**: `amdgpu`, `usbhid`/`hid-generic`, `psmouse`, touchpads.

- **Installed system**: dracut's initramfs starts udev, which loads the drivers the hardware asks for
  and mounts `root=`; then runit's udev loads the rest. `amdgpu` is left out of the initramfs on
  purpose (smaller image) and loads from the root fs with its firmware from `linux-firmware-amd`.
  Mice, keyboards and GPUs now appear while udev is already running, as on stock Void. (0.6 built
  everything in, and a mouse sometimes went unnoticed by GNOME until it was replugged.)
- **Live ISO**: no udev, so `rcS` loads the module named by every device's `modalias` with BusyBox
  `modprobe`, and `mdev` does the same for anything plugged in later. The whole `amdgpu/` firmware
  set (zstd-compressed, ~30 MB) is in the live system, so any AMD card works right away, and so
  is the firmware the Wi-Fi drivers declare (`modinfo -F firmware`), picked from linux-firmware
  at build time.

### Kernel updates

The kernel is a package, `linux-wired`, so `w -Syu` updates it like anything else once a newer one
is in the Wired repository. Its hooks run **`wired-kernel`** (from `wired-base`), which:

- copies the newest kernel and the previous one to the ESP (plus the running one, if it's older)
  and builds their initramfs with dracut;
- writes `limine.conf`: *Wired Linux* boots the newest, *Wired Linux (previous kernel …)* the one
  before. If an update breaks booting, pick that entry;
- removes older kernels, both from the ESP and from `/usr/lib/modules` (the package is marked
  "preserve", so xbps leaves the previous version's files for wired-kernel to manage).

Settings live in `/etc/wired-boot.conf` (kernel command line, menu timeout, where the ESP and the
kernels are); entries for other systems in `/etc/wired-boot/extra.conf`. Edit them and run
`wired-kernel`. `wired-kernel rebuild` rebuilds every initramfs (after changing dracut's config),
`wired-kernel list` shows which kernel boots by default.

Systems installed before 0.8 switch with `w -Sy linux-wired` (enable the Wired repository first
if their `/etc/xbps.d/20-wired-repo.conf` has it commented out). wired-kernel reads their settings
back from `limine.conf`, keeps the other systems' entries, and keeps their old kernel bootable: a
0.7 kernel becomes the *previous kernel*; a 0.6 one (everything built in, with `wired-fw.cpio`) is
moved to `old/` on the ESP with its own *Wired Linux (pre-0.8 kernel)* entry in
`/etc/wired-boot/extra.conf` (delete that block and the folder once you don't need it).

0.6 had `dracut` and the firmware packages on its `ignorepkg` list, so on those systems also run
`w -S dracut linux-firmware-amd` (or `-intel`/`-nvidia` for that GPU). wired-kernel refuses to
touch the boot menu without dracut, and warns about a GPU whose firmware package is missing.

### Publishing packages

`build.sh` leaves the packages in `out/repo/x86_64/` (`linux-wired-<version>_<rev>`,
`wired-base-<Wired version>_<rev>`) and also ships them in the ISO. `./build.sh publish` copies them
to `~/wired/repo/x86_64/` and runs `~/wired/publish-repo.sh`, which indexes, signs (with the
private key, kept out of this tree) and uploads them to R2; `REPO_DIR` and `PUBLISH_SCRIPT`
override those paths. The static `xbps-rindex` from the build goes first in `PATH`, so the host
doesn't need xbps. When only the kernel config changed, bump that kernel version's revision in
`kernel/revisions` (e.g. `7.3.7=2`), so installed systems see an update; for a `wired-base` fix
without a new Wired version, bump `packages/wired-base/revisions` (e.g. `0.9.1=2`).

### Releasing an ISO

`./build.sh release` publishes the ISO of the last build for download: it goes to
`r2:wired-repo/iso/<version>/` (served at `https://repo.lainiwakura.cc/iso/<version>/`) with a
`SHA256SUMS` signed by the repository's private key, the version's notes from `CHANGELOG.md`, and
`iso/latest.json` (version, URL, size, checksum: what the Wired page reads). Then it tags the
commit `v<version>`. A release is a commit, so it refuses a dirty tree, an ISO built before the
last commit, a version already tagged, and a version with no `## <version>` section in
`CHANGELOG.md`. `RELEASE_REMOTE`, `RELEASE_URL` and `PRIVKEY` override the defaults.

The steps for a new version: bump `VERSION_ID` in `overlay/etc/os-release`, write its section in
`CHANGELOG.md`, commit, `./build.sh`, `test/run.sh`, `./build.sh publish`, `./build.sh release`.

Anyone can check a download:

```sh
curl -O https://repo.lainiwakura.cc/iso/0.9.1/SHA256SUMS -O https://repo.lainiwakura.cc/iso/0.9.1/SHA256SUMS.sig \
     -O https://repo.lainiwakura.cc/iso/wired.pub.pem
openssl dgst -sha256 -verify wired.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
```

## Unattended install and automated tests

`wired-install --config FILE` installs without the interface, printing its log to stdout (exit
code 0 on success). FILE is a few `key = value` lines (a flat subset of TOML):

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

Every install, interactive or not, logs to `/tmp/wired-install.log` in the live system (read it
there after a failure) and leaves a copy in the installed system's `/var/log/wired-install.log`.

**`test/run.sh`** tests a whole install in QEMU with nobody at the keyboard:

1. boots the newest ISO in `out/` with an `install.conf` handed over through QEMU's `fw_cfg`; the
   live system's `rcS` finds it, checks that its Void programs run (`WIRED-LIVE`), installs on a
   blank virtio disk and powers off;
2. boots the installed disk, typing the LUKS passphrase on the serial console when it's asked;
   `selftest = true` made the installer add a one-shot runit service that waits for the network,
   checks every enabled service, the root filesystem, swap, a Btrfs snapshot, Steam..., prints
   `WIRED-SELFTEST: PASS` (or `FAIL` with what failed) on the serial port and powers off.

```sh
test/run.sh                         # UEFI, no desktop: the quick one
test/run.sh bios gnome              # firmware uefi | bios, any desktop
test/run.sh uefi none btrfs,luks    # options: btrfs luks zram file partition noswap steam
test/run.sh disks                   # the disk options without a desktop
test/run.sh all                     # every desktop, both firmwares, the disk options, Steam
```

Needs KVM and QEMU (+ OVMF for UEFI). Logs and disks go to `test/logs/<case>/` (`install.log`,
`boot.log`); the exit code says whether everything passed. Each case downloads its packages from
the Void mirror, so a desktop case takes a while. The serial console is shown live; `SHOW=1`
opens the VM's screen too.

## Wi-Fi

The live system has the Wi-Fi drivers and the firmware they ask for (Intel, Qualcomm/Atheros,
MediaTek, Realtek, Broadcom), with `wpa_supplicant`:

```sh
wifi                          # networks in range
wifi connect "Home"           # asks for the password (WPA2/WPA3); the network is saved
wifi status                   # wifi forget "Home"
```

`wired-install` carries the saved networks over: into NetworkManager's connections (GNOME, KDE,
Xfce) or into `/etc/wpa_supplicant/wpa_supplicant.conf` for the `wired-wifi` service (Sway,
labwc, console), where the same `wifi` command works afterwards (`sudo wifi connect ...`).

## Snapshots (Btrfs)

With Btrfs, `w -Syu` takes a read-only snapshot of `/` before upgrading (only when there's
something to upgrade; the newest 5 automatic ones are kept). `/home` is a subvolume of its own,
so snapshots and rollbacks never touch your files.

```sh
wired-snapshot                      # list
sudo wired-snapshot create "before trying X"
sudo wired-snapshot rollback 2026-12-05_21-30-00   # that snapshot boots from the next reboot
sudo wired-snapshot delete 2026-12-05_21-30-00
```

A rollback keeps the running system as a snapshot too (`...-before-rollback`), so it can be
undone, and rewrites the boot menu for the kernels in the snapshot. If the system doesn't boot at
all, the *previous kernel* entry is the first thing to try; from the live ISO, a rollback is
renaming subvolumes by hand: mount the Btrfs top level (`mount -o subvolid=5`), move `@` away and
`btrfs subvolume snapshot @snapshots/<name> @`.

## Manual install (CLI)

Everything `wired-install` does can be done by hand from the live shell, Arch/Gentoo-style:
partition with `cfdisk`/`fdisk`/`sfdisk`, format, mount, then `wired-strap` (base system +
Wired's kernel and tools), `wired-fstab`, `wired-chroot`, `wired-boot` (Limine + kernel +
initramfs). The step-by-step guide, with Btrfs and LUKS variants: [docs/manual-install.md](docs/manual-install.md).

## w (package manager)

`w` speaks pacman and runs [xbps](https://github.com/void-linux/xbps) underneath, so packages come
from the Void Linux repositories (plus a future Wired repo). `w -h` lists everything.

```sh
w -S nvim git        # install           w -Ss editor   # search repos
w -Syu               # full upgrade      w -Qi nvim     # package info
w -Rns nvim          # remove + deps     w -Qo /usr/bin/nvim
w -Qdtq | w -Rns -   # drop orphans      w --print -Syu # show the xbps commands
```

It's in the live ISO and installed to `/usr/local/bin/w` (Void's `procps-ng` already owns
`/usr/bin/w`, the "who is logged in" tool; `who` still does that job).

## Wired repository

Wired has its own signed xbps repository next to Void's, for Wired's packages (kernel,
`wired-install`, `w`, artwork...). It's set up in `repo/`:

| File | What it is |
|---|---|
| `repo/wired.conf` | the repository URL (the folder holding `x86_64-repodata`) and who signed it |
| `repo/wired-repo.pub.pem` | the **public** half of the signing key (safe to commit) |

Export the public key from the private one you sign with (`xbps-rindex --sign --privkey ...`):

```sh
openssl rsa -in /path/to/your-private-key.pem -pubout -out repo/wired-repo.pub.pem
```

With both files present, `build.sh` puts the key in the ISO's `/var/db/xbps/keys/` in xbps' own
format (named after its fingerprint, so xbps never asks "import this key?"), and `wired-base` ships
the key and `/usr/share/xbps.d/20-wired-repo.conf`, so installed systems keep up if either
changes. It's listed after Void's mirror, so it
adds packages without shadowing Void's. An empty or unreachable repository only prints a warning.
Without the `.pem`, the ISO is built with the repository disabled. `.gitignore` keeps every other
`.pem` (your private key) out of git.

## Layout

| Path | What it does |
|---|---|
| `build.sh` | compiles the kernel, modules and tools, builds the rootfs, packs the live initramfs, makes the ISO |
| `kernel/wired.config` | kernel options on top of `x86_64_defconfig` (boot essentials built in, the rest as modules) |
| `.github/workflows/test.yml` | GitHub Actions: builds the ISO and runs `test/run.sh` on every push, everything on Sundays |
| `CHANGELOG.md` | release notes per version (`./build.sh release` publishes them with the ISO) |
| `kernel/revisions` | `linux-wired` package revision per kernel version (bump on config-only changes) |
| `installer/` | `wired-install` source (Rust) |
| `installer/src/gui/`, `installer/ui/` | `wired-install-gui`: Rust side and Slint interface (built with `--features gui`) |
| `installer/vendor/i-slint-backend-linuxkms/` | Slint's KMS backend, patched: the software renderer draws in RAM and copies the frame to the screen (drawing straight into the framebuffer's uncached memory made it 2-3x slower) |
| `overlay/usr/bin/wired-session` | live system's first screen: the graphical installer, else the text one |
| `repo/` | Wired's package repository: URL + public signing key |
| `packages/linux-wired/` | the kernel package's hooks (run `wired-kernel` after install/removal) |
| `packages/wired-base/` | `wired-kernel`, `wired-snapshot`, runit services, dracut/xbps/D-Bus settings, login fetch; packaged with `w`, `fetch` and `wifi` |
| `packages/wired-base/revisions` | `wired-base` revision per Wired version (bump for a fix without a new version) |
| `vm.sh` | test VM: `./vm.sh new` (fresh disk + ISO), `./vm.sh` (boot the install) |
| `test/run.sh` | automated install + first-boot test in QEMU (unattended, serial-port reports) |
| `installer/src/auto.rs` | `wired-install --config`: the unattended install |
| `w/` | `w`, the pacman-style package manager front-end for xbps (Rust) |
| `overlay/` | copied as-is on top of the root filesystem — edit this to customize |
| `overlay/etc/init.d/rcS` | live boot script: mounts, keymap, hotplug (mdev), driver modules, DHCP |
| `overlay/etc/inittab` | live system: auto-login shells on tty1, tty2 and ttyS0 |
| `overlay/etc/os-release` | name and version — rename the distro here |
| `overlay/usr/bin/fetch` | system info screen |
| `overlay/usr/bin/wifi` | Wi-Fi without NetworkManager (live system, and in `wired-base`) |
| `overlay/usr/bin/wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | manual install tools (live system) |
| `docs/manual-install.md` | the manual install guide |

Need another driver? Add its `CONFIG_...=m` line (or `=y` if boot needs it) to
`kernel/wired.config` and rebuild.
For a menu: `make -C kernel-src/linux-7.3 menuconfig`.

## What's in it

- Graphics: amdgpu (AMD), i915/xe (Intel), nouveau (NVIDIA), bochs/virtio-gpu (QEMU), simpledrm
  (any GPU, firmware framebuffer). The live system keeps Intel/NVIDIA on simpledrm
  (`/etc/modprobe.d/wired-live.conf`), since their firmware isn't on the ISO
- Sound: HD-audio (Realtek and other onboard codecs, HDMI/DP audio), USB audio
- Networking: wired NICs (Intel e1000e/igb/igc/ixgbe, Realtek r8169, Atheros, Broadcom tg3,
  Aquantia, virtio), USB Ethernet and phone tethering; Wi-Fi (Intel iwlwifi, Atheros/Qualcomm
  ath9k–ath12k, MediaTek mt76, Realtek rtw88/rtw89/rtl8xxxu, Broadcom brcmfmac); Bluetooth (btusb)
- Input/USB: game controllers (xpad, PlayStation, Nintendo, Steam), Logitech receivers, webcams
  (UVC), USB serial (FTDI, CH341, CP210x, PL2303), card readers, printers
- Laptops: backlight, battery, hotkeys (ThinkPad, IdeaPad, ASUS, HP, Dell, Acer), I2C touchpads,
  AMD s2idle, temperature sensors
- Storage: SATA (AHCI), NVMe, USB sticks (+UAS); ext4, btrfs, vfat, exFAT, NTFS (ntfs3), XFS,
  UDF, SquashFS, ISO9660; dm-crypt (LUKS), zram
- Virtualization and containers: KVM (Intel/AMD), vhost, VFIO, bridges/veth, overlayfs, nftables
  NAT; NTSYNC for Wine/Proton
- ~300 BusyBox tools: vi, top, ip, ping, wget, mount, tar, httpd, telnet... + from Void:
  wpa_supplicant, iw, cryptsetup, btrfs-progs, util-linux's sfdisk/fdisk/cfdisk/lsblk/blkid
- Installed system: Void's base (runit, glibc, bash, eudev, dhcpcd, sudo...), your desktop of
  choice + anything from Void's repositories through `w`
- Not yet: Intel SOF audio on recent laptops, NVIDIA's proprietary driver (Wired's kernel has no
  headers package for DKMS), hibernation
