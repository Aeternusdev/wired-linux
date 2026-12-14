# Installing Wired Linux by hand

`wired-install` does all of this for you. This guide is for doing it yourself from the live
shell, the way Arch or Gentoo are installed: you decide the partitions, the filesystems and
what goes in. The live system has the tools: `cfdisk`/`fdisk`/`sfdisk`, `mkfs.ext4`,
`mkfs.btrfs`, `mkdosfs`, `cryptsetup`, `lsblk`, `blkid`, `pacman` and Wired's own
`wired-strap`, `wired-fstab`, `wired-chroot` and `wired-boot` (each one has `--help`).

The examples use `/dev/sda`; NVMe disks are `/dev/nvme0n1` with partitions `/dev/nvme0n1p1`...
Check with `lsblk` first: everything on the disk you partition is lost.

## 0. Network

A cable works on its own. For Wi-Fi:

```sh
wifi                     # networks in range
wifi connect "Home"      # asks for the password
ping -c 3 archlinux.org
```

## 1. Partitions

A GPT disk with an EFI partition (it holds Limine and the kernels: 512 MiB is plenty) and a root
partition. For BIOS boot on GPT, add a 1 MiB "BIOS boot" partition first.

```sh
cfdisk /dev/sda          # or, in one go:
sfdisk /dev/sda <<'END'
label: gpt
size=1MiB,   type=21686148-6449-6E6F-744E-656564454649, name="BIOS boot"
size=512MiB, type=uefi, name="EFI system"
type=linux, name="Wired Linux"
END
```

(Drop the BIOS boot line for UEFI only; the partitions are then 1 and 2 instead of 2 and 3.)

## 2. Filesystems

The EFI partition is FAT32:

```sh
mkdosfs -F 32 -n WIRED_ESP /dev/sda2
```

Then pick one of these for the root.

**ext4**

```sh
mkfs.ext4 -L wired /dev/sda3
mount /dev/sda3 /mnt
```

**Btrfs** with Wired's layout (what `wired-snapshot` and `w -Syu`'s automatic snapshots expect):

```sh
mkfs.btrfs -L wired /dev/sda3
mount /dev/sda3 /mnt
btrfs subvolume create /mnt/@
btrfs subvolume create /mnt/@home
btrfs subvolume create /mnt/@snapshots
umount /mnt
mount -o subvol=@,compress=zstd:1,noatime /dev/sda3 /mnt
mkdir -p /mnt/home /mnt/.snapshots
mount -o subvol=@home,compress=zstd:1,noatime /dev/sda3 /mnt/home
mount -o subvol=@snapshots,compress=zstd:1,noatime /dev/sda3 /mnt/.snapshots
```

**Encrypted (LUKS2)**: format the partition with LUKS first, then use `/dev/mapper/wired-root`
instead of `/dev/sda3` in either recipe above.

```sh
modprobe dm_crypt
cryptsetup luksFormat --type luks2 /dev/sda3
cryptsetup open /dev/sda3 wired-root
mkfs.ext4 -L wired /dev/mapper/wired-root
mount /dev/mapper/wired-root /mnt
```

Finally the EFI partition, at `/boot` of the new system:

```sh
mkdir -p /mnt/boot
mount /dev/sda2 /mnt/boot
```

Swap is optional: zram needs nothing now (step 5). A swap file on ext4:
`fallocate -l 4G /mnt/swapfile && chmod 600 /mnt/swapfile && mkswap /mnt/swapfile && swapon /mnt/swapfile`
(on Btrfs, in a subvolume of its own: `btrfs subvolume create` it as `@swap`, mount it at
`/mnt/swap`, then `btrfs filesystem mkswapfile --size 4g /mnt/swap/swapfile`).

## 3. The base system

```sh
wired-strap /mnt                 # Arch's base, linux-wired, wired-base, dracut, keyrings, firmware
wired-strap /mnt nvim git htop   # ...or with more packages
```

It installs Arch's `base` from the mirror (`MIRROR=https://...` picks another), the firmware this
machine needs, `btrfs-progs` or `cryptsetup` when the root needs them, Wired's kernel and tools
from the live system's repository, and initializes the new system's pacman keyring. Desktops
come later, with `w`.

## 4. fstab

```sh
wired-fstab /mnt >> /mnt/etc/fstab
cat /mnt/etc/fstab               # check it: one line per mount, swap, /tmp
```

## 5. Inside the new system

```sh
wired-chroot /mnt
```

Then, in the chroot:

```sh
passwd                                        # root's password
useradd -m -G wheel,audio,video,input lain && passwd lain
echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/wheel
echo wired > /etc/hostname
ln -sf /usr/share/zoneinfo/America/Sao_Paulo /etc/localtime
hwclock --systohc
echo 'en_US.UTF-8 UTF-8' >> /etc/locale.gen && locale-gen
echo 'LANG=en_US.UTF-8' > /etc/locale.conf
echo 'KEYMAP=br-abnt2' > /etc/vconsole.conf  # console layout (us by default)

# services: network (cable + Wi-Fi), consoles, zram (zram-generator reads its config)
systemctl enable systemd-networkd systemd-resolved wired-setup
ln -sf /run/systemd/resolve/stub-resolv.conf /etc/resolv.conf
systemctl enable wpa_supplicant@wlan0         # Wi-Fi, with your interface name
exit
```

For GNOME, KDE or Xfce, enable `NetworkManager` instead of `systemd-networkd`/`systemd-resolved`
(and skip the `resolv.conf` link).

Wi-Fi networks saved with `wifi` in the live system are in
`/etc/wpa_supplicant/wpa_supplicant.conf`; copy that file to `/mnt/etc/wpa_supplicant/` and link
it to the interface's file to keep them:

```sh
mkdir -p /mnt/etc/wpa_supplicant
cp /etc/wpa_supplicant/wpa_supplicant.conf /mnt/etc/wpa_supplicant/
ln -s wpa_supplicant.conf /mnt/etc/wpa_supplicant/wpa_supplicant-wlan0.conf
```

## 6. Boot

```sh
wired-boot /mnt                           # UEFI
wired-boot /mnt --bios /dev/sda 1         # + BIOS (1 = the BIOS boot partition's number)
wired-boot /mnt --params "quiet loglevel=3 mitigations=auto"
```

`wired-boot` copies Limine to the EFI partition (UEFI's fallback path `EFI/BOOT/BOOTX64.EFI`, so
no firmware entry is needed), finds out what the root is (partition, Btrfs subvolume, LUKS) and
writes `/etc/wired-boot.conf`, then runs `wired-kernel` in the new system: kernel and initramfs on
the EFI partition and Limine's menu. From then on, kernel updates (`w -Syu`) keep it current.

## 7. Done

```sh
umount -R /mnt 2>/dev/null || { umount /mnt/boot /mnt/.snapshots /mnt/home /mnt 2>/dev/null; }
cryptsetup close wired-root               # if encrypted
reboot
```

A desktop, once booted: `w -S gnome gdm` (or `plasma sddm`, `xfce4 lightdm`) and
`systemctl enable gdm NetworkManager`. `wired-install`'s package lists in the README are a good
starting point.
