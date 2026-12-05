# Wired Linux

A small Linux distro: mainline Linux (straight from Linus Torvalds' tree, compiled from source)
on top of a **Void Linux (glibc)** base. The ISO boots into a BusyBox live root shell, Arch-style;
`wired-install` installs Void's `base-system` with xbps, Wired's kernel and the Limine bootloader,
and `w` gives you pacman-style package management (`w -Syu`).

Boots on BIOS and UEFI, from a CD or a USB stick (hybrid ISO).

## Build

```sh
sudo apt install build-essential flex bison bc libelf-dev libssl-dev git \
                 xorriso grub-pc-bin grub-efi-amd64-bin grub-common mtools \
                 busybox-static cpio fakeroot kbd console-data tzdata \
                 cmake pkg-config zlib1g-dev libbz2-dev liblzma-dev libzstd-dev ca-certificates
# plus Rust: https://rustup.rs

./build.sh            # -> out/wired-linux-0.5.0.iso
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
KERNEL=7.4 ./build.sh # any tag from github.com/torvalds/linux
```

The first build clones and compiles the kernel (~20–40 min depending on your CPU), Limine,
e2fsprogs and a static xbps (with a minimal libarchive). Everything is cached, so later builds
only redo what changed. The installer needs internet access (it downloads Void packages).

## Try it in QEMU (with a disk to install to)

```sh
truncate -s 8G disk.img
# UEFI (needs the ovmf package); drop -bios ... for BIOS
qemu-system-x86_64 -enable-kvm -m 1G -bios /usr/share/ovmf/OVMF.fd \
    -cdrom out/wired-linux-0.5.0.iso -drive file=disk.img,format=raw
# in the live shell:  wired-install
# then boot the installed system without the ISO:
qemu-system-x86_64 -enable-kvm -m 1G -bios /usr/share/ovmf/OVMF.fd -drive file=disk.img,format=raw
```

## Flash to a USB stick

```sh
sudo dd if=out/wired-linux-0.5.0.iso of=/dev/sdX bs=4M status=progress oflag=sync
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
| Extra packages | none (e.g. `nvim git htop`) |
| Hostname | `wired` |
| Timezone | UTC |
| Locale | `en_US.UTF-8` |
| Root password | required |
| User account | optional, joins `wheel` (sudo), `audio`, `video`, `input`... |
| Kernel parameters | `quiet loglevel=3` |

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
2. `xbps-install -S -r /mnt base-system <extras>` from the chosen Void mirror. Void's own kernel,
   dracut and most firmware are blocked with `ignorepkg` in `/etc/xbps.d/10-wired-ignore.conf`
3. **Limine** (UEFI fallback path `EFI/BOOT/BOOTX64.EFI` + BIOS stages) booting `vmlinuz-wired`
4. Void-style config: `/etc/fstab` (UUIDs), hostname, `/etc/localtime`, `KEYMAP` in `/etc/rc.conf`,
   locale in `/etc/locale.conf` + `/etc/default/libc-locales`, runit services (`dhcpcd`, gettys),
   `%wheel` in sudoers
5. Users (SHA-512 passwords), then `xbps-reconfigure -fa` inside the new system
6. Wired bits: `w` and `fetch` in `/usr/local/bin`, `/etc/wired-release`

The installed system has **no initramfs**: every driver is built into the kernel, which mounts
the root partition itself via `root=PARTUUID=...`.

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

## Layout

| Path | What it does |
|---|---|
| `build.sh` | compiles the kernel and tools, builds the rootfs, packs the initramfs, makes the ISO |
| `kernel/wired.config` | kernel options on top of `x86_64_defconfig` (everything built in) |
| `installer/` | `wired-install` source (Rust) |
| `w/` | `w`, the pacman-style package manager front-end for xbps (Rust) |
| `overlay/` | copied as-is on top of the root filesystem — edit this to customize |
| `overlay/etc/init.d/rcS` | boot script: mounts, fstab, keymap, hotplug (mdev), DHCP |
| `overlay/etc/inittab` | live system: auto-login shells on tty1, tty2 and ttyS0 |
| `overlay/etc/os-release` | name and version — rename the distro here |
| `overlay/usr/bin/fetch` | system info screen |

Need another driver? Add its `CONFIG_...=y` line to `kernel/wired.config` and rebuild.
For a menu: `make -C kernel-src/linux-7.3 menuconfig`.

## What's in it

- Networking: DHCP on every wired NIC (e1000/e1000e, r8169, 8139too, virtio)
- Storage: SATA (AHCI), NVMe, USB sticks; ext4, btrfs, vfat, exFAT, NTFS (ntfs3), ISO9660
- ~300 BusyBox tools: vi, top, ip, ping, wget, fdisk, mount, tar, httpd, telnet...
- Installed system: Void's base (runit, glibc, bash, eudev, dhcpcd, sudo...) + anything from
  Void's repositories through `w`
- No Wi-Fi yet (Wired's kernel has no Wi-Fi drivers and firmware is ignored), no GUI by default
