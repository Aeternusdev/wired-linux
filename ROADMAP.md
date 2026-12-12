# Wired Linux roadmap

The way to 1.0 is less about new features and more about Wired keeping itself alive:
updating, recovering from a bad update, and being tested without anyone at the keyboard.

## Done

- [x] 0.4 — Void Linux (glibc) base installed by `wired-install`, `w` (pacman-style xbps)
- [x] 0.5 — dual boot: install into free space or an existing partition, shared ESP, firmware boot entry
- [x] 0.6 — amdgpu, desktop choice (GNOME, KDE Plasma, Xfce, Sway, labwc), signed Wired repository, `vm.sh`
- [x] 0.7 — modular kernel + dracut initramfs, `linux-firmware-amd`, module autoload in the live system

## 0.8 — updates and recovery

Without these, Wired can't be called stable.

- [x] Kernel as a package (`linux-wired`) in the Wired repository, following the stable 7.x.y series
- [x] Kernel package hooks: build the initramfs, copy kernel + initramfs to the ESP, rewrite `limine.conf` (`wired-kernel`)
- [x] Keep the previous kernel as a Limine menu entry (rollback when an update breaks boot)
- [x] Wired's own files as packages, so 1.0 → 1.1 is a `w -Syu`, not a reinstall: `wired-base` has
      `w`, `fetch`, `wired-kernel`, the version, the xbps settings and the repository key (0.8.1).
      The installer stays on the ISO; artwork comes with the visual identity (1.0)
- [x] Close the intermittent "mouse missing until replugged" bug (0.6): not seen again on the
      developer's PC since the modular kernel + udev in the initramfs (0.7); reopen if it comes back
- [x] Broad kernel config: Wi-Fi, Bluetooth, Intel/NVIDIA GPUs, laptops, KVM, containers (~290 modules)

## 0.9 — hardware and a trustworthy installer

- [x] Wi-Fi in the **live ISO**: drivers, the firmware they declare, `wpa_supplicant` and `wifi`;
      saved networks carried over to the installed system *(0.9.1)*
- [x] Bluetooth, webcams (UVC), game controllers (xpad), USB serial *(0.8)*
- [x] Intel (i915/xe) and NVIDIA (nouveau) GPUs *(0.8)*
- [ ] Laptops: suspend/hibernate, backlight, battery, touchpads — drivers in since 0.8; still
      Intel SOF audio, and testing on real laptops
- [x] KVM, overlayfs and the netfilter bits Docker/Podman need *(0.8)*
- [x] Save the full install log to `/var/log/wired-install.log` *(0.9.0)*
- [x] Encrypted root (LUKS2), passphrase at boot from dracut's initramfs *(0.9.1)*
- [x] Btrfs with snapshots as an option: `wired-snapshot`, automatic before `w -Syu`, rollback *(0.9.1)*
- [x] zram (default) or a swap file instead of only a swap partition *(0.9.1)*
- [x] Steam option in the installer (Void's nonfree + multilib repositories) *(0.9.1)*
- [x] Manual install from the live shell: `wired-strap`, `wired-fstab`, `wired-chroot`,
      `wired-boot`, util-linux's disk tools, `docs/manual-install.md` *(0.9.1)*
- [x] `wired-base` revisions (`packages/wired-base/revisions`): fixes without a new Wired version *(0.9.1)*
- [x] elogind only as a runit service, greetd waits for it (found by the automated tests) *(0.9.0)*
- [x] Unattended mode: `wired-install --config install.conf` *(0.9.0)*

## 0.9 — automated testing

- [x] Script: unattended install of the ISO in QEMU, BIOS and UEFI, any desktop, reboot, check the
      system came up (`test/run.sh`) *(0.9.0)*
- [x] The disk options and Steam in the tests too: Btrfs, LUKS (passphrase typed over the serial
      port), swap kinds; the live system's tools checked before installing *(0.9.1)*
- [x] Run it in GitHub Actions: every push (quick cases), everything on Sundays (`.github/workflows/test.yml`)
- [ ] Real hardware list: the developer's PC (Xeon E3-1230 V2, Radeon RX 550, SATA SSD: text
      installer + Sway, 0.9.2 with the installer fixes), at least one laptop and one NVIDIA
      machine (waiting for hardware; also covers Wi-Fi and the laptop items above)
- [x] Hardware reports from users: an issue template asking for `fetch`, `lspci` and `dmesg`
      (`.github/ISSUE_TEMPLATE/hardware.yml`, linked from the website's hardware page)
- [ ] The full matrix green again: the Sunday run of 2026-12-06 failed on Plasma (a second
      elogind outside runit, fixed in 1.0rc2); the run of 2026-12-09 lost its runner midway

## 0.9.2 — graphical installer

- [x] `wired-install-gui`: Slint on DRM/KMS, the ISO boots into it, text installer as fallback *(0.9.2)*
- [x] Guided mode in `wired-install`, network check before touching the disk, retry after a failure *(0.9.2)*
- [x] KDE Plasma's SDDM on its Wayland greeter *(0.9.2)*
- [x] `test/run.sh nonet`: no network, no writes to the disk *(0.9.2)*
- [x] Partition race: `mkdosfs` sometimes couldn't open the ESP right after partitioning; the
      installer now waits for udev and retries once (root cause not pinned down: the log says
      what was in `/dev` if it happens again)
- [x] The installer's own USB stick is never offered as a target
- [x] Dead keys (´ + a) in the graphical installer's text fields *(1.0rc2)*

## 0.10 — recovery without the ISO

The last piece of "recovering from a bad update": a broken userspace has to be fixable from the
boot menu, the way a broken kernel already is.

- [ ] Snapshots in Limine's boot menu (boot a snapshot without the live ISO)

## 1.0 — release

No new features: what's left is the page, the look and the promises.

- [x] ISO with checksum and signature, published on R2 with a changelog (`./build.sh release`)
- [ ] Wired page at `lainiwakura.cc/wired` (already the `HOME_URL` in `/etc/os-release`):
      install guide and `w` are up and follow each release *(1.0rc1)*; known issues still missing
- [x] Visual identity: Limine and GRUB themes, console palette and font, wallpaper on every
      desktop, GNOME login screen, new mark *(1.0rc1)*
- [ ] Support policy: how 1.x systems keep getting `wired-base` and `linux-wired` updates, and
      until when

### Ready for 1.0 when

- the full test matrix has been green for four Sundays in a row;
- no known bug in either installer;
- Wired has been installed and used on at least one laptop and one non-AMD machine;
- a bad update can be undone from the boot menu (kernel or snapshot), without the ISO.

## 1.1 — `w` on its own

`w` stops being a pacman-style wrapper around the `xbps-*` commands and becomes Wired's package
manager, built on libxbps (the library behind those commands). Same packages, repositories and
package database as Void, so nothing changes for installed systems; the `xbps-*` commands stay
installed as the way out if `w` itself breaks. Still *Weird*: nothing about compatibility changes.

- [ ] `xbps-sys`: Rust bindings to the static libxbps that `build.sh` already builds
- [ ] Read-only commands first (`-Q`, `-Ss`, `-Si`), then `-S`, `-R` and `-Syu`; commands not
      ported yet keep running the `xbps-*` commands
- [ ] Wired's own transaction screen: what changes, download and unpack progress, errors that say
      what went wrong and how to fix it
- [ ] A snapshot before every transaction on Btrfs, named after it and bootable from Limine
      (builds on 0.10)
- [ ] Transaction hooks: `wired-kernel update` once at the end when `linux-wired` changes, notices
      shown before confirming
- [ ] Tests: update a system installed from the previous ISO with the new `w`; break an update on
      purpose and boot the snapshot taken before it
- [ ] Later: the installer moves from `xbps-install` to the same code

## After 1.0
- [ ] Hibernation (resume from a swap file or partition; not with zram, the default)
