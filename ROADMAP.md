# Wired Linux roadmap

> [!CAUTION]
> Everything down to 1.1 is 1.x's history, on Void: names like xbps, runit and elogind are what
> 1.x used. 2.0 moves to Arch; its section is near the end, and its detailed plan is in
> [docs/arch-migration.md](docs/arch-migration.md). What comes after 2.0 isn't planned yet.


1.0 is mostly about updates, recovery and unattended testing, not new features.

## Done

- [x] 0.4: Void (glibc) base installed by `wired-install`, `w` (pacman-style xbps)
- [x] 0.5: dual boot into free space or an existing partition, shared ESP, firmware boot entry
- [x] 0.6: amdgpu, desktop choice (GNOME, KDE Plasma, Xfce, Sway, labwc), signed Wired repo, `vm.sh`
- [x] 0.7: modular kernel + dracut initramfs, `linux-firmware-amd`, module autoload on the live system

## 0.8 — updates and recovery

- [x] Kernel as a package (`linux-wired`), following stable 7.x.y
- [x] Package hooks: initramfs, kernel + initramfs to the ESP, `limine.conf` (`wired-kernel`)
- [x] Previous kernel kept as a Limine entry
- [x] Wired's files in a package (`wired-base`: `w`, `fetch`, `wired-kernel`, version, xbps
      config, repo key) so upgrades are `w -Syu` *(0.8.1)*. Installer stays on the ISO
- [x] "Mouse missing until replugged" (0.6): gone since 0.7's modular kernel + udev in the
      initramfs; reopen if it shows up again
- [x] Broad kernel config: Wi-Fi, Bluetooth, Intel/NVIDIA GPUs, laptops, KVM, containers (~290 modules)

## 0.9 — hardware and a trustworthy installer

- [x] Wi-Fi on the live ISO (drivers, firmware, `wpa_supplicant`, `wifi`), saved networks copied
      to the install *(0.9.1)*
- [x] Bluetooth, UVC webcams, xpad, USB serial *(0.8)*
- [x] Intel (i915/xe) and NVIDIA (nouveau) *(0.8)*
- [ ] Laptops: suspend/hibernate, backlight, battery, touchpads. Drivers are in since 0.8; still
      missing Intel SOF audio and testing on real laptops
- [x] KVM, overlayfs, netfilter for Docker/Podman *(0.8)*
- [x] Install log saved to `/var/log/wired-install.log` *(0.9.0)*
- [x] LUKS2 root, passphrase from dracut *(0.9.1)*
- [x] Btrfs + `wired-snapshot`, automatic before `w -Syu`, rollback *(0.9.1)*
- [x] zram (default) or swap file *(0.9.1)*
- [x] Steam option (nonfree + multilib) *(0.9.1)*
- [x] Manual install tools and `docs/manual-install.md` *(0.9.1)*
- [x] `wired-base` revisions for fixes between versions *(0.9.1)*
- [x] elogind only via runit, greetd waits for it *(0.9.0)*
- [x] Unattended mode: `wired-install --config install.conf` *(0.9.0)*

## 0.9 — automated testing

- [x] `test/run.sh`: unattended install in QEMU, BIOS and UEFI, any desktop, reboot and check *(0.9.0)*
- [x] Btrfs, LUKS (passphrase over serial), swap types and Steam in the tests; live tools checked
      before installing *(0.9.1)*
- [x] GitHub Actions: quick cases on push, everything on Sundays
- [ ] Real hardware: so far only my PC (Xeon E3-1230 V2, RX 550, SATA SSD; text installer + Sway,
      0.9.2). Still need a laptop and an NVIDIA machine
- [x] Hardware report issue template (`fetch`, `lspci`, `dmesg`)
- [ ] Full matrix green again. 2026-12-06 failed on Plasma (second elogind, fixed in 1.0rc2);
      2026-12-09 lost its runner

## 0.9.2 — graphical installer

- [x] `wired-install-gui` (Slint on DRM/KMS), text installer as fallback *(0.9.2)*
- [x] Guided `wired-install`, network check before touching the disk, retry after failure *(0.9.2)*
- [x] SDDM on Wayland *(0.9.2)*
- [x] `test/run.sh nonet` *(0.9.2)*
- [x] `mkdosfs` sometimes couldn't open the ESP right after partitioning. Now waits for udev and
      retries once. Root cause unknown; the log dumps `/dev` if it happens again
- [x] The installer's own USB stick is never a target
- [x] Dead keys in the GUI installer *(1.0rc2)*

## 0.10 — recovery without the ISO

- [ ] Snapshots in Limine's menu, so a broken userspace can be fixed from the boot menu like a
      broken kernel already can

## 1.0 — release

- [x] Signed ISO with checksum and changelog on R2 (`./build.sh release`)
- [x] Website built from the repo: install guide, `w`, package search, known issues *(1.0rc2)*
- [x] Visual identity: Limine/GRUB themes, console palette and font, wallpapers, GDM, new mark *(1.0rc1)*
- [x] Support policy ([SUPPORT.md](SUPPORT.md))

### Ready for 1.0 when

- the full test matrix is green four Sundays in a row
- no known bugs in either installer
- installed and used on at least one laptop and one non-AMD machine
- a bad update can be undone from the boot menu (kernel or snapshot) without the ISO

## ~~1.1 — `w` on its own~~

~~Rewrite `w` on top of libxbps instead of wrapping the `xbps-*` commands. Same packages, repos and
database, so nothing changes on installed systems, and the `xbps-*` tools stay around in case `w`
breaks.~~

- [ ] ~~`xbps-sys`: Rust bindings to the static libxbps `build.sh` already builds~~
- [ ] ~~Port read-only commands first (`-Q`, `-Ss`, `-Si`), then `-S`, `-R`, `-Syu`; unported ones
      keep calling `xbps-*`~~
- [ ] ~~Own transaction screen: what changes, progress, useful errors~~
- [ ] ~~Btrfs snapshot before every transaction, bootable from Limine (needs 0.10)~~
- [ ] ~~Hooks: run `wired-kernel update` once when `linux-wired` changes, show notices before confirming~~
- [ ] ~~Tests: upgrade an install from the previous ISO with the new `w`; break an update and boot
      the snapshot~~
- [ ] ~~Later: installer uses the same code instead of `xbps-install`~~

Yeah so, I lied about it. I'm sorry.

## 2.0 — Arch Linux base

*Girls* moves from Void, runit and xbps to Arch, systemd and pacman. Kernel, installers, Limine,
snapshots and `w` stay. Getting there from 1.x means reinstalling. The
[plan](docs/arch-migration.md) has every phase in detail.

- [x] Build: the live ISO from Arch's packages, with pacman, its keyring and systemd's udev
- [x] Packages: `linux-wired`, `wired-base` and `wired-keyring` as PKGBUILDs, in a signed pacman
      repository on R2
- [x] Installers: `wired-install` installs Arch's base with pacman; console installs pass in QEMU
      (BIOS and UEFI, ext4, Btrfs, LUKS, every swap kind)
- [x] `w` on pacman: no partial upgrades, keyrings first, news, snapshots, `.pacnew`, `w doctor`
- [x] Manual install tools (`wired-strap` and the guide)
- [x] Docs and the website describe the Arch base; version 2.0rc1
- [x] The graphical installer with GNOME, tried on 2.0
- [ ] KDE Plasma, Xfce, Sway, labwc, Steam and real hardware, tried on 2.0
- [x] 2.0rc1 released
- [ ] ISO signing key for 2.0
- [ ] Test runs and CI on Arch (deferred: one user, who tests by hand)

## After 2.0
I don't even know anymore dude
