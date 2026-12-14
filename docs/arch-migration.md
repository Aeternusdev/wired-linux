# Moving Wired to Arch Linux

For **2.0 (*Girls*)**. The work happened on the `arch-base` branch, merged into `main` with 2.0rc1.
1.x stays on the `1.x` branch, as legacy.

Wired 1.x is Void (glibc), runit and xbps. 2.0 moves to Arch: glibc, systemd, pacman, rolling.
Wired's own pieces stay (the kernel, the installers, Limine, snapshots, the look, later
Copland). What changes is everything that talks to the package manager or the init system.

## Why

Arch is the base I actually know how to run and debug. Void was new to me, and Wired was my
first time on it.

## What stays

- Kernel config and build
- Limine and `efi.rs`: shared ESP, firmware entry, chainloading
- Disk setup: partitioning, LUKS2, Btrfs subvolumes, swap file
- Both installers' UI and flow, and `hw.rs` detection
- The BusyBox live boot
- `design/`, `wifi`, `fetch`, `wired-snapshot`, `wired-wall`, `wired-palette`
- The QEMU test harness and the site generator's structure

## Decisions

- **Version:** 2.0 *Girls*. 1.x can't get there with `w -Syu`, and a major bump says so.
- **Base:** Arch's `base` meta-package, from `core`, `extra` and `multilib`. Rolling.
- **Kernel:** still `linux-wired` (Linus Torvalds' tree, tag 7.3, `kernel/wired.config`), now as
  a PKGBUILD.
  Arch's `base` doesn't pull in a kernel, so there's nothing to block and
  `10-wired-ignore.conf` goes away.
- **Initramfs:** dracut, which is in `extra`, so `wired-kernel` barely changes.
- **Init:** systemd. elogind and every runit service go away.
- **`w` stays** as Wired's layer over pacman. See [phase 4](#phase-4--w-on-arch).
- **`w` in 2.0:** the safety layer, snapshot and kernel integration, `w doctor`. AUR and
  Flatpak come later.
- **Repo:** a GPG-signed pacman repo, `[wired]`, on R2.
- **Live system:** the BusyBox live stays for 2.0, fewer moving parts. archiso can come later.
- **Network** on Sway, labwc and console: systemd-networkd and systemd-resolved, with
  `wpa_supplicant` for Wi-Fi, so `wifi` keeps working. dhcpcd goes away. The live system keeps
  BusyBox's `udhcpc`. Full desktops keep NetworkManager.
- **`linux-wired-headers`:** not in 2.0. It comes with AUR and DKMS support.

## From Void to Arch

### Packages

| Void (1.x) | Arch (2.0) |
| --- | --- |
| `xbps-install -S -r /mnt base-system` | `pacman --root /mnt -Sy base`, pacstrap-style with the API filesystems mounted |
| static xbps built in `build.sh` | Arch's `pacman` and the libraries it needs, copied into the live system |
| Void keys in `/var/db/xbps/keys` | `archlinux-keyring` + `wired-keyring`, `pacman-key --init/--populate` |
| `.xbps` + `xbps-create` | PKGBUILD + `makepkg` in an Arch container |
| `xbps-rindex` + RSA key | `repo-add -s` + GPG key |
| `INSTALL`/`REMOVE` scripts | `.install` scripts + alpm hooks in `/usr/share/libalpm/hooks` |
| `preserve` (keeps old kernel files) | save/restore hooks around `linux-wired` ([phase 2](#the-previous-kernel)) |
| `/usr/share/xbps.d/20-wired-repo.conf` | `[wired]` in `pacman.conf`, `Include = /etc/pacman.d/wired-mirrorlist` (owned by `wired-base`) |
| `xbps-reconfigure -fa` | nothing, pacman runs scriptlets at install |
| `/usr/local/bin/{w,fetch,wifi}` | `/usr/bin/{wired-pkg,fetch,wifi}` + a `w` link (check names with `pkgfile`) |

### Services

| Void (1.x) | Arch (2.0) |
| --- | --- |
| `/etc/sv/*` + `/var/service` links | systemd units, `systemctl --root=/mnt enable` |
| elogind + the `login1.service` trick | systemd-logind |
| `wired-greetd`, `wired-sddm` wrappers | gone, the greetd and sddm units already order after logind |
| `wired-zram` service | `zram-generator` (`zram-size = ram / 2`) |
| `core-services.sh` (os-release, issue, palette at boot) | `wired-setup.service` oneshot + an alpm hook on `filesystem` for os-release |

### System config

| Void (1.x) | Arch (2.0) |
| --- | --- |
| `/etc/default/libc-locales` | `/etc/locale.gen` + `locale-gen` |
| `KEYMAP` in `/etc/rc.conf` | `/etc/vconsole.conf` (`KEYMAP=`, `FONT=`) |
| `ID_LIKE=void` | `ID_LIKE=arch` |

### Hardware and extras

| Void (1.x) | Arch (2.0) |
| --- | --- |
| `linux-firmware-amd/-intel/-nvidia/-broadcom` | Arch's split `linux-firmware-*` packages (check current names) |
| Steam: `void-repo-nonfree`, `-multilib` | `[multilib]` enabled, `steam` + `lib32-*` |

## Phase 0 — prep

- [x] Branch `arch-base` off `main`, after `v1.0rc2` (the last Void build), so it starts with
      the site and the support policy
- [x] Settle the open decisions (version, live system, network, headers)
- [x] New GPG key for packages and the repo, since pacman can't use the xbps RSA key. The
      private key goes next to the current one in `~/wired/keys`
- [x] Repo layout: `…/arch/x86_64/` for 2.0. The xbps repo in `…/x86_64/` stays, read-only,
      for 1.x
- [x] `wired-mirrorlist`: R2 only. pacman tries `Server` lines in order, so another mirror can
      go in front of it later
- [x] ~~Build environment: Arch packages can't be built on Zorin directly, so `build.sh` uses an
      `archlinux:base-devel` container (podman or docker). CI does the same~~ Not needed: the
      build host runs Arch now. CI would still need the container (Phase 7)

## Phase 1 — build and live ISO

All in `build.sh`.

- [x] Replace the static xbps step with Arch's own `pacman` and the libraries it needs (no
      static binary), copied into the live system with the other Arch programs
- [x] Ship the pacman keyring on the ISO: `archlinux-keyring` plus Wired's key. The live has
      `gnupg`
- [x] `LIVE_VOID_PKGS` becomes `LIVE_ARCH_PKGS`, fetched with `pacman -Sw` from an Arch
      mirror: `wpa_supplicant iw cryptsetup btrfs-progs util-linux ncurses libinput
      libxkbcommon xkeyboard-config fontconfig ttf-dejavu terminus-font libx11 gnupg pacman
      systemd`
- [x] `/usr/lib/wired/repo` on the ISO becomes a signed pacman repo (`wired.db`) with
      `linux-wired`, `wired-base` and `wired-keyring`

### udev on the live system

Void had `eudev`. Arch only has udev inside `systemd`.

- [x] Extract `systemd-udevd`, `udevadm`, `libudev` and `libsystemd-shared` from the `systemd`
      package and start udevd from `rcS`. It works without systemd as PID 1

If this gets ugly, that's the argument for archiso.

## Phase 2 — packages and repo

### `linux-wired`

- [x] `packages/linux-wired/PKGBUILD`, built from `kernel/wired.config`. Modules and `vmlinuz`
      go in `/usr/lib/modules/$KVER/` as now, plus `pkgbase`
- [x] `pkgrel` comes from `kernel/revisions`

### The previous kernel

pacman deletes the old version's files on upgrade; xbps' `preserve` didn't. Two hooks fix that:

- [x] `40-wired-kernel-save.hook` (PreTransaction, Upgrade of `linux-wired`): copy the running
      and the newest `/usr/lib/modules/<ver>` to `/usr/lib/modules/.wired-save/<ver>`
- [x] `90-wired-kernel.hook` (PostTransaction): move the saved dirs back (now unowned), then run
      `wired-kernel update`, which already prunes anything older than current + previous
- [ ] Test upgrade, downgrade, reinstall and removal

This is the trickiest part of the move.

### `wired-base`

- [x] `packages/wired-base/PKGBUILD` with what `build.sh` installs today, minus the runit and
      xbps files
- [x] ~~`wired-base.install` replaces `INSTALL` (glib schemas, dconf)~~ Not needed: Arch's
      `glib2` and `dconf` ship pacman hooks that compile the schemas and update dconf

New files (written in `packages/wired-base/`, waiting for the PKGBUILD):

- [x] `/usr/bin/wired-pkg`, and `/usr/lib/wired/bin/w` pointing at it
- [x] `/etc/profile.d/wired.sh`: `PATH=/usr/lib/wired/bin:$PATH`, plus the `fetch` greeting
- [x] `/etc/sudoers.d/wired`: `secure_path` with `/usr/lib/wired/bin` first, so `sudo w` is ours
- [x] `/usr/share/fish/vendor_conf.d/wired.fish`: the same `PATH` for fish
- [x] `/usr/lib/systemd/zram-generator.conf.d/10-wired.conf` (depends on `zram-generator`).
      zram-generator leaves `/etc` to the admin; an install without zram masks it with a link
      to `/dev/null` in `/etc/systemd/zram-generator.conf.d/`
- [x] `/etc/pacman.d/wired-mirrorlist`
- [x] `/usr/lib/systemd/network/80-wired-ether.network` and `80-wired-wlan.network`: DHCP on
      any cable or wireless interface, for systemd-networkd. NetworkManager ignores them

Hooks (in `packages/wired-base/hooks/`):

- [x] `50-wired-snapshot.hook` (PreTransaction, any Install/Upgrade/Remove): snapshot `/` on
      Btrfs, so a plain `pacman -Syu` is covered too
- [x] The two kernel hooks above (`wired-kernel-hook` saves the running and newest kernels
      before an upgrade and puts them back after it)
- [x] `95-wired-os-release.hook` (PostTransaction on `filesystem`): put Wired's os-release back

Units:

- [x] `wired-setup.service` (palette, issue)
- [x] Wi-Fi: `wired-wifi@.service` (wpa_supplicant with the shared
      `/etc/wpa_supplicant/wpa_supplicant.conf`), started by `81-wired-wifi.rules` on every Wi-Fi
      interface once that file exists. Not Arch's `wpa_supplicant@`: the live system names the
      adapter `wlan0` and the installed one `wlp…`, so the installer can't enable it by name
- [x] The self-test

### `wired-keyring`

- [x] `packages/wired-keyring/`: `wired.gpg`, `wired-trusted` and `wired-revoked` in
      `/usr/share/pacman/keyrings/`
- [x] Its `.install` runs `pacman-key --populate wired`

### Publishing

- [x] Move the publish script from `~/wired` into the repo as `repo/publish.sh`: `makepkg
      --sign`, `repo-add -s -v`, upload with rclone to R2

## Phase 3 — installer

Most of the work, nearly all in `installer/src/install.rs`.

### Mirrors

- [x] `MIRRORS`: `geo.mirror.pkgbuild.com` by default, plus Fastly, Rackspace, UFSCar and
      osbeck. The base URL only; `/$repo/os/$arch` is added (a custom URL may carry its own).
      The installed `mirrorlist` gets the one picked, then the GeoDNS one as a fallback
- [x] The mirror check is a `pacman -Sy` of `core` into a throwaway database in `/tmp` (the live
      system has no curl), 30 s at most. A 404 means "not an Arch Linux mirror"

### Base install

`bootstrap` is now:

1. Mount `proc`, `sys`, `dev` (+ `pts`, `shm`) and `run` under `/mnt`, as pacstrap does
2. Install with pacman settings of its own, `/tmp/wired-install-pacman.conf`: `core`, `extra`
   (and `multilib` for Steam) from the mirror, then the ISO's `[wired]` as `file://`
3. `pacman --root /mnt --config … --gpgdir /etc/pacman.d/gnupg --cachedir /mnt/var/cache/…
   --needed -Sy base dracut sudo wired-keyring terminus-font fastfetch wireless-regdb <firmware>
   <extras>`.
   The cache is on the new disk, not in the live system's RAM
4. `pacman-key --init` and `--populate archlinux wired` inside the chroot (it's bash, the live
   system has none), then `gpgconf --kill all`: the key generation leaves a gpg-agent that would
   keep `/mnt` busy
5. The new system's `pacman.conf` (`installer/pacman.conf`, plus `[multilib]` for Steam) is
   written once `wired-base` is in: its `[wired]` includes `wired-mirrorlist`, which
   `wired-base` owns

- [x] `bootstrap` as above
- [x] `XbpsProgress` is `PacmanProgress`: `Packages (N)`, ` … downloading...` when each download
      starts, `checking keyring...` once they're in, `installing …...`, then the post-transaction
      hooks' `( i/n)`. Unit tests with real pacman 7.1 transcripts
- [x] A failed command reports its last `error:` line; a long package list isn't repeated. A
      signature error suggests a newer ISO (its keyring is older than the packager's key)
- [x] Firmware: `linux-firmware-realtek` always (small, and Realtek network chips are
      everywhere), `-amdgpu`, `-intel`, `-nvidia` by GPU, `-intel`, `-broadcom`, `-atheros`,
      `-mediatek` by Wi-Fi (PCI and USB), `amd-ucode` or `intel-ucode` by CPU. `wired-strap`
      makes the same choices. `NoExtract` keeps the microcode's `/boot` images off the ESP:
      dracut puts the microcode in the initramfs

### Desktops

- [x] `DESKTOP_COMMON`: `polkit mesa vulkan-radeon vulkan-icd-loader pipewire wireplumber
      pipewire-alsa pipewire-pulse pipewire-jack xdg-user-dirs xdg-utils ttf-dejavu bluez
      bluez-utils`. `pipewire-jack` so nothing pulls in jack2. `vulkan-intel` or `vulkan-nouveau`
      for those GPUs. No dbus or elogind, systemd brings them
- [x] Per desktop, checked against `extra`:

| Desktop | Packages |
| --- | --- |
| GNOME | `gnome-shell gdm gnome-control-center gnome-keyring xdg-desktop-portal-gnome nautilus gnome-console gnome-text-editor networkmanager` |
| KDE Plasma | `plasma-desktop sddm konsole dolphin plasma-nm plasma-pa kscreen powerdevil bluedevil networkmanager` |
| Xfce | `xfce4 xfce4-notifyd xorg-server lightdm lightdm-gtk-greeter networkmanager network-manager-applet xfce4-pulseaudio-plugin xfce4-whiskermenu-plugin pavucontrol` |
| Sway | `sway foot wmenu swaylock swayidle mako grim slurp xdg-desktop-portal-wlr greetd greetd-tuigreet` |
| labwc | `labwc labwc-menu-generator foot fuzzel swaybg mako xdg-desktop-portal-wlr xdg-desktop-portal-gtk greetd greetd-tuigreet` |
| None | (`wpa_supplicant` comes with the base when there's no NetworkManager) |

- [x] PipeWire's user units are enabled by its own packages' scriptlets; the Void-era links into
      `/usr/share/examples` are gone, and so is `exec pipewire` in Sway and labwc
- [x] greetd: Arch's `greeter` user on tty1 (its unit takes tty1 over from getty), and
      `tuigreet --cmd sway` without `dbus-run-session`: the user's systemd and D-Bus come from
      logind now

### Services

- [x] Enabled with `systemctl enable` inside the chroot (the live system has no systemctl): the
      display manager, `NetworkManager` or `systemd-networkd` + `systemd-resolved`, `bluetooth`,
      `systemd-timesyncd`, `wired-setup`
- [x] Without NetworkManager, `/etc/resolv.conf` links to
      `/run/systemd/resolve/stub-resolv.conf`
- [x] Saved Wi-Fi needs nothing enabled: `wired-wifi@` starts from `wired-base`'s udev rule
- [x] Swap other than zram: zram-generator's `10-wired.conf` masked with a link to `/dev/null`
- [x] `enable_service`'s runit links, the elogind code and the greetd/sddm wrappers are gone
- [x] Self-test as `wired-selftest.service` (`Type=exec`, so `systemctl is-system-running --wait`
      in it doesn't wait for itself): no failed units (with their journal), the expected units
      active, then the same disk, swap, snapshot, Steam and network checks. It also checks
      Wired's key is in the new keyring

### Locale, keymap and users

- [x] Locale through `locale.gen` + `locale-gen` (`C.UTF-8` is built into glibc)
- [x] Keymap and font through `vconsole.conf`, always (the LUKS prompt reads it too).
      `void_keymap` is `kbd_keymap`: same kbd names
- [x] `xbps-reconfigure` is gone: pacman ran the scriptlets
- [x] The user comes from `useradd -m -U -G wheel` in the chroot (gshadow, skel). Only `wheel`:
      logind gives the seat's user the audio, video and input devices

### Steam

- [x] `[multilib]`, then `steam lib32-mesa lib32-vulkan-radeon`, plus `lib32-vulkan-intel` or
      `lib32-vulkan-nouveau` by GPU, in one transaction: steam needs a `lib32-vulkan-driver`,
      and `--noconfirm` would otherwise pick any. Not `lib32-nvidia-utils`: 2.0 has no NVIDIA
      driver

### The rest

- [x] `install.conf` keys stay the same; only `mirror`'s default changes (a local directory
      still works, as `file://`)
- [x] Error messages, the review screen ("systemd-networkd + wifi"), tips, help texts, the GUI
- [x] Unattended installs in QEMU pass, install and first boot: `test/run.sh uefi none`,
      `disks` (UEFI Btrfs + LUKS + swap file, BIOS Btrfs + swap partition, UEFI LUKS, UEFI no
      swap) and `nonet`. Run with `MIRROR=https://geo.mirror.pkgbuild.com
      OVMF=/usr/share/edk2/x64/OVMF.4m.fd`, until Phase 7 changes the defaults. They found: no
      `/etc/mtab` in the live system (pacman's CheckSpace), no `/dev/fd` in its devtmpfs (bash's
      `<(...)` in pacman-key and dracut), `cmp` missing from `base` (`wired-base` needs
      `diffutils`), `wired-base` packaging `/etc/sudoers.d` as 755, no `wireless-regdb`, and the
      self-test losing the serial port to a getty's vhangup
- [ ] The desktop cases (`gnome`, `plasma`, `xfce`, `sway steam`, `labwc btrfs,luks`): 1–2 GB
      of packages each. Deferred with Phase 7
- [x] The graphical installer, by hand in `vm.sh`: GNOME installs and logs in. It found the
      live system missing its xkb data (only the `X11/xkb` link was copied)
- [ ] An old ISO's keyring: refresh `archlinux-keyring` before installing (the live system has
      gpg but no `pacman-key`)

## Phase 4 — `w` on Arch

### Where it lives

The binary is `/usr/bin/wired-pkg`. `w` is `/usr/lib/wired/bin/w`, which comes first in `PATH`
through `/etc/profile.d/wired.sh` (the whole session inherits it, so non-login terminals get it
too) and in sudo's `secure_path`. procps-ng's `/usr/bin/w` is left alone; use `who` for that,
as before.

pacman's own flags pass straight through: `w -S`, `-Rns`, `-Qo` and so on are pacman's. Wired's
subcommands are bare words (`news`, `pacnew`, `rollback`, `kernel`, `doctor`), so they never
clash with pacman's flags.

### Safety

- [x] Runs as the user and elevates itself with `sudo` only when root is needed
- [x] Keyring first: before `-Syu`, update `archlinux-keyring` and `wired-keyring` if there's a
      newer one (same idea as `update_xbps_first`)
- [x] No partial upgrades: `-Sy pkg` without `u` is refused, with an explanation and the right
      command (`w -Syu pkg`). `--force-partial` for people who know
- [x] News: before `-Syu`, read Arch's news feed and Wired's, show what's newer than the last
      full upgrade in `/var/log/pacman.log`, and ask to continue. `w news` shows them anytime
- [x] Reboot notice when `linux-wired`, `systemd`, `glibc` or the GPU stack were upgraded

### Snapshots and kernels

- [x] Print the snapshot the hook took. If pacman fails, print the exact rollback command
- [x] `w rollback [name]` runs `wired-snapshot rollback`
- [x] `w kernel` lists the current, previous and running kernels (`wired-kernel list`)

### Upkeep

- [x] `.pacnew` files listed after every transaction; `w pacnew` walks through them with
      `pacdiff` (from `pacman-contrib`)
- [x] `w -Sc` keeps the last 2 versions (`paccache -rk2`) instead of pacman's default
- [x] `w doctor`: failed units, `.pacnew` files, orphans, ESP and cache space, keyring age,
      whether the Wired repo is reachable. Output can be pasted into the hardware issue template
- [x] `--print` keeps working and shows the pacman commands

### Later

- AUR (`w -Sa`), which needs `linux-wired-headers` for DKMS
- Flatpak results in `w -Ss`

## Phase 5 — manual install tools

- [x] `wired-strap`: pacman instead of xbps (pacstrap-style), same arguments, same firmware logic
- [x] `wired-chroot`, `wired-fstab`, `wired-boot`: check them, mostly unchanged
- [x] `docs/manual-install.md`: rewrite the package and service steps

## Phase 6 — site

- [x] `build.py` `REPOS`: `wired` (pacman `wired.db`), and `core`, `extra`, `multilib` from an
      Arch mirror
- [x] A parser for pacman `.db` files (a tar of `desc` files) instead of xbps plists
- [x] `packages.js`: labels, links to `archlinux.org/packages/<repo>/x86_64/<name>/` and the
      GitLab packaging repo, and "comes unchanged from Arch Linux, report it there"
- [x] Texts: "on a Void Linux base" becomes Arch, Void Handbook links become ArchWiki, "not
      affiliated with Arch Linux" and a trademark line for Arch
- [ ] A news post announcing 2.0 and the end of the Void base

## Phase 7 — tests and CI

Deferred (2026-12-14). Wired has one user, me, and I test it by hand. A test runs only when a
change really needs one. If Wired ever gets more users, this comes back.

- [x] `test/xbps-cache.py` becomes a pacman cache. Same idea: packages cached by name, `.db`
      always fetched fresh. Default upstream is an Arch mirror
- [x] `test/run.sh`: same cases; the Steam case enables `[multilib]`. Defaults to change: `OVMF`
      (Arch's is `/usr/share/edk2/x64/OVMF.4m.fd`) and `MIRROR` (still Void's, through
      `xbps-cache.py`)
- [ ] New case, `upgrade`: install from the ISO, publish a bumped `linux-wired` and `wired-base`
      to a local repo, `w -Syu`, boot into the current and previous kernels, roll back a
      snapshot
- [ ] Workflows build packages in the Arch container. The daily site build already follows the
      upstream repos

## Phase 8 — docs and release

- [ ] README, ROADMAP (a 2.0 section linking here), CHANGELOG, SUPPORT.md (1.x end-of-life
      date), CREDITS (Arch Linux, pacman, pacman-static), the issue template. All rewritten for
      2.0rc1, with notices on top for what isn't settled: SUPPORT.md still has no 1.x
      end-of-life date, no kernel update policy and no promise for later majors
- [x] `os-release`: `ID=wired`, `ID_LIKE=arch`, `VERSION_CODENAME=girls`; `wired-release`:
      `BASE="Arch Linux"`
- [x] `fetch`: package count from `pacman -Qq`, drop the xbps branch
- [x] `./build.sh release` publishes to R2


## Ready for 2.0 when

- the full test matrix is green four Sundays in a row, `upgrade` included (same rule as 1.0).
  Only if Phase 7 comes back
- nyx has been my daily driver on 2.0 for two weeks, with at least one `linux-wired` upgrade and
  one rollback
- no known bugs in either installer

Or when I just feel like it. It's my distro.

## Risks

| Risk | What covers it |
| --- | --- |
| The previous-kernel hooks lose or leak module dirs | the `upgrade` test case; `wired-kernel` prunes |
| udev pulled out of systemd misbehaves on the BusyBox live | fall back to archiso for the live system |
| Arch renames or splits packages and the installer's lists break | the installer's error names the package. While Phase 7 is deferred, nothing catches it sooner |
| An old ISO ships an old `archlinux-keyring` | the installer and `w` update the keyring first |
| Building Arch packages from Zorin | gone: the build host runs Arch now. CI would use the `archlinux:base-devel` container |
