# Wired Linux

A small Linux distro: Linux stable (Greg Kroah-Hartman's tree, compiled from source with Wired's
config and shipped as the `linux-wired` package) on top of a **Void Linux (glibc)** base. The ISO
boots into a BusyBox live root shell, Arch-style;
`wired-install` installs Void's `base-system` with xbps, Wired's kernel, the Limine bootloader and,
if you want one, a desktop (GNOME, KDE Plasma, Xfce, Sway or labwc), and `w` gives you
pacman-style package management (`w -Syu`). AMD GPUs get the full `amdgpu` driver from boot.

Boots on BIOS and UEFI, from a CD or a USB stick (hybrid ISO).

## Build

```sh
sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
                 xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
                 busybox-static cpio fakeroot kbd console-data tzdata \
                 cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev ca-certificates zstd
# plus Rust: https://rustup.rs

./build.sh            # -> out/wired-linux-0.9.0.iso
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
KERNEL=7.4 ./build.sh # a series (its newest stable release, 7.3 by default) or exact: KERNEL=7.3.5
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
```

The first build clones and compiles the kernel (~20–40 min depending on your CPU), Limine,
e2fsprogs and a static xbps (with a minimal libarchive), and fetches the `amdgpu/` firmware from
linux-firmware (a sparse clone of just that folder). Everything is cached, so later builds
only redo what changed. The installer needs internet access (it downloads Void packages).

## Try it in QEMU (with a disk to install to)

```sh
truncate -s 8G disk.img
# UEFI (needs the ovmf package); drop -bios ... for BIOS
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd \
    -cdrom out/wired-linux-0.9.0.iso -drive file=disk.img,format=raw
# in the live shell:  wired-install
# then boot the installed system without the ISO:
qemu-system-x86_64 -enable-kvm -m 4G -smp 4 -bios /usr/share/ovmf/OVMF.fd -drive file=disk.img,format=raw
```

Console-only installs are happy with `-m 1G` and an 8 GB disk; for GNOME or KDE give it 4G of RAM
and a 20 GB disk (`truncate -s 20G disk.img`). Add `-device virtio-vga-gl -display gtk,gl=on` for
3D acceleration in the VM (virgl), and `-device qemu-xhci -device usb-tablet` for a mouse that
follows your host pointer (the default PS/2 mouse only moves after Ctrl+Alt+G grabs it).

## Flash to a USB stick

```sh
sudo dd if=out/wired-linux-0.9.0.iso of=/dev/sdX bs=4M status=progress oflag=sync
```
(or just drop the .iso on a Ventoy stick)

## wired-install

A Rust TUI (ratatui). Everything is editable from one settings screen:

| Setting | Default |
|---|---|
| Keyboard layout | `us` (applied live, so passwords are typed with it) |
| Disk | the only disk, if there's just one |
| Install mode | erase the disk / use free space / use an existing partition |
| Boot mode | UEFI + BIOS |
| EFI partition size | 512 MiB |
| Swap size | none |
| Mirror | `repo-fastly.voidlinux.org` (+ other tier-1 mirrors, or a custom URL) |
| Desktop | GNOME (or KDE Plasma, Xfce, Sway, labwc, none) |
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
it first: by D-Bus activation (`/etc/dbus-1/system-services/org.freedesktop.login1.service`
now asks runit instead) or by a PAM session that opens before elogind is up. greetd starts
with no wait, so for Sway and labwc its service lives in `/etc/sv/wired-greetd` (still named
`greetd` for `sv`) and starts greetd only once elogind is on the bus.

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

What it does (erase mode):

1. GPT: BIOS boot 1 MiB + ESP FAT32 (`/boot`) + optional swap + ext4 root
2. `xbps-install -S -r /mnt base-system dracut <extras>` from the chosen Void mirror, plus the
   firmware this machine needs: `linux-firmware-network` always (wired NICs, Wi-Fi, Bluetooth),
   `-amd`, `-intel`, `-nvidia`, `-broadcom` when such a GPU/CPU/Wi-Fi card is there. Void's own
   kernel and the firmware meta-packages are blocked with `ignorepkg` in
   `/usr/share/xbps.d/10-wired-ignore.conf` (written before the first xbps run, then owned by
   `wired-base`)
3. The desktop's packages, in their own `xbps-install` run
4. **Limine** (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages) booting `vmlinuz-wired`
   with `initramfs-wired.img`
5. Void-style config: `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, `KEYMAP` in `/etc/rc.conf`,
   locale in `/etc/locale.conf` + `/etc/default/libc-locales`, runit services (`dhcpcd`, gettys),
   `%wheel` in sudoers; the desktop's services (display manager, dbus, elogind, NetworkManager)
6. Users (SHA-512 passwords), then `xbps-reconfigure -fa` inside the new system
7. The `linux-wired` and `wired-base` packages from the ISO's local repository, `/etc/wired-boot.conf`,
   then `wired-kernel`: kernel + host-only initramfs (dracut) on the ESP and `limine.conf`
8. `/etc/wired-release`: this machine's desktop (the Wired version itself comes from `wired-base`)

### What wired-base owns

Everything Wired adds on top of Void that should follow updates is in the `wired-base` package,
so `w -Syu` brings it to installed systems: `w`, `fetch` and the login `fetch`
(`/etc/profile.d/wired.sh`), `wired-kernel` and dracut's settings, the Wired version
(`/usr/lib/wired-release`), the `ignorepkg` list and the Wired repository with its signing key
(`/usr/share/xbps.d/`, `/var/db/xbps/keys/`). To change one of the xbps files, copy it to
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
  set (zstd-compressed, ~30 MB) is in the live system, so any AMD card works right away.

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
`wired-base-<Wired version>_1`) and also ships them in the ISO. `./build.sh publish` copies them
to `~/wired/repo/x86_64/` and runs `~/wired/publish-repo.sh`, which indexes, signs (with the
private key, kept out of this tree) and uploads them to R2; `REPO_DIR` and `PUBLISH_SCRIPT`
override those paths. The static `xbps-rindex` from the build goes first in `PATH`, so the host
doesn't need xbps. When only the kernel config changed, bump that kernel version's revision in
`kernel/revisions` (e.g. `7.3.7=2`), so installed systems see an update.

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
# also: mirror, esp_mib, swap_mib, packages, kernel_params, selftest
```

Every install, interactive or not, logs to `/tmp/wired-install.log` in the live system (read it
there after a failure) and leaves a copy in the installed system's `/var/log/wired-install.log`.

**`test/run.sh`** tests a whole install in QEMU with nobody at the keyboard:

1. boots the newest ISO in `out/` with an `install.conf` handed over through QEMU's `fw_cfg`; the
   live system's `rcS` finds it, installs on a blank virtio disk and powers off;
2. boots the installed disk; `selftest = true` made the installer add a one-shot runit service
   that waits for the network, checks every enabled service is running, prints
   `WIRED-SELFTEST: PASS` (or `FAIL` with what failed) on the serial port and powers off.

```sh
test/run.sh              # UEFI, no desktop: the quick one
test/run.sh bios gnome   # firmware uefi | bios, any desktop
test/run.sh all          # uefi/none, bios/none, uefi/gnome, uefi/sway
```

Needs KVM and QEMU (+ OVMF for UEFI). Logs and disks go to `test/logs/<firmware>-<desktop>/`
(`install.log`, `boot.log`); the exit code says whether everything passed. Each case downloads
its packages from the Void mirror, so a desktop case takes a while.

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
| `kernel/revisions` | `linux-wired` package revision per kernel version (bump on config-only changes) |
| `installer/` | `wired-install` source (Rust) |
| `repo/` | Wired's package repository: URL + public signing key |
| `packages/linux-wired/` | the kernel package's hooks (run `wired-kernel` after install/removal) |
| `packages/wired-base/` | `wired-kernel`, dracut and xbps settings, login fetch; packaged with `w` and `fetch` |
| `vm.sh` | test VM: `./vm.sh new` (fresh disk + ISO), `./vm.sh` (boot the install) |
| `test/run.sh` | automated install + first-boot test in QEMU (unattended, serial-port reports) |
| `installer/src/auto.rs` | `wired-install --config`: the unattended install |
| `w/` | `w`, the pacman-style package manager front-end for xbps (Rust) |
| `overlay/` | copied as-is on top of the root filesystem — edit this to customize |
| `overlay/etc/init.d/rcS` | live boot script: mounts, keymap, hotplug (mdev), driver modules, DHCP |
| `overlay/etc/inittab` | live system: auto-login shells on tty1, tty2 and ttyS0 |
| `overlay/etc/os-release` | name and version — rename the distro here |
| `overlay/usr/bin/fetch` | system info screen |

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
- ~300 BusyBox tools: vi, top, ip, ping, wget, fdisk, mount, tar, httpd, telnet...
- Installed system: Void's base (runit, glibc, bash, eudev, dhcpcd, sudo...), your desktop of
  choice + anything from Void's repositories through `w`
- Not yet: Wi-Fi in the live ISO (install over a cable), Intel SOF audio on recent laptops,
  NVIDIA's proprietary driver (Wired's kernel has no headers package for DKMS)
