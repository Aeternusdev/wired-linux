# Moving Wired to Arch Linux

Planned for **2.0 (*Girls*)**, on the `arch-base` branch. Only the branch exists so far.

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
- **Repo:** a GPG-signed pacman repo, `[wired]`. R2 only for now (the friend's server later).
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
- [ ] Repo layout: `…/arch/x86_64/` for 2.0. The xbps repo in `…/x86_64/` stays, read-only,
      for 1.x
- [ ] `wired-mirrorlist`: friend's server first, R2 second. pacman tries `Server` lines in
      order, so the fallback to R2 comes for free
- [ ] Build environment: Arch packages can't be built on Zorin directly, so `build.sh` uses an
      `archlinux:base-devel` container (podman or docker). CI does the same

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

- [ ] `packages/linux-wired/PKGBUILD`, built from `kernel/wired.config`. Modules and `vmlinuz`
      go in `/usr/lib/modules/$KVER/` as now, plus `pkgbase`
- [ ] `pkgrel` comes from `kernel/revisions`

### The previous kernel

pacman deletes the old version's files on upgrade; xbps' `preserve` didn't. Two hooks fix that:

- [ ] `40-wired-kernel-save.hook` (PreTransaction, Upgrade of `linux-wired`): copy the running
      and the newest `/usr/lib/modules/<ver>` to `/usr/lib/modules/.wired-save/<ver>`
- [ ] `90-wired-kernel.hook` (PostTransaction): move the saved dirs back (now unowned), then run
      `wired-kernel update`, which already prunes anything older than current + previous
- [ ] Test upgrade, downgrade, reinstall and removal

This is the trickiest part of the move.

### `wired-base`

- [ ] `packages/wired-base/PKGBUILD` with what `build.sh` installs today, minus the runit and
      xbps files
- [ ] `wired-base.install` replaces `INSTALL` (glib schemas, dconf)

New files (written in `packages/wired-base/`, waiting for the PKGBUILD):

- [ ] `/usr/bin/wired-pkg`, and `/usr/lib/wired/bin/w` pointing at it
- [x] `/etc/profile.d/wired.sh`: `PATH=/usr/lib/wired/bin:$PATH`, plus the `fetch` greeting
- [x] `/etc/sudoers.d/wired`: `secure_path` with `/usr/lib/wired/bin` first, so `sudo w` is ours
- [x] `/usr/share/fish/vendor_conf.d/wired.fish`: the same `PATH` for fish
- [x] `/etc/systemd/zram-generator.conf.d/wired.conf` (depends on `zram-generator`)
- [ ] `/etc/pacman.d/wired-mirrorlist`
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
- [x] Wi-Fi: `wpa_supplicant@.service` from Arch, enabled per interface (`wifi` links
      `/etc/wpa_supplicant/wpa_supplicant-<iface>.conf` to the shared config). The installer
      still has to enable it
- [ ] The self-test

### `wired-keyring`

- [x] `packages/wired-keyring/`: `wired.gpg`, `wired-trusted` and `wired-revoked` in
      `/usr/share/pacman/keyrings/`
- [x] Its `.install` runs `pacman-key --populate wired`

### Publishing

- [ ] Move the publish script from `~/wired` into the repo as `repo/publish.sh`: `makepkg
      --sign`, `repo-add -s -v`, upload with rclone to both remotes

## Phase 3 — installer

Most of the work, nearly all in `installer/src/install.rs`.

### Mirrors

- [ ] `MIRRORS`: `geo.mirror.pkgbuild.com` by default, plus a few others; writes `mirrorlist`
- [ ] The mirror check requests `core/os/x86_64/core.db` instead of running `xbps-query`

### Base install

`install_base` becomes:

1. Mount `proc`, `sys`, `dev` and `run` under `/mnt`. pacstrap does this, and scriptlets need it
2. Write `/mnt/etc/pacman.conf` from a template: `core`, `extra`, the `[wired]` Include, and
   `[multilib]` if Steam is picked
3. `pacman --root /mnt --config … --gpgdir <live keyring> -Sy --noconfirm base dracut sudo
   terminus-font fastfetch <firmware> <extras>`
4. `pacman-key --init` and `--populate` inside the chroot

- [ ] `install_base` as above
- [ ] `XbpsProgress` becomes `PacmanProgress`: `--noprogressbar`, parse `(n/m) installing …` and
      the download lines. Port the unit test with a real pacman transcript

### Desktops

- [ ] `DESKTOP_COMMON`: `polkit mesa vulkan-radeon vulkan-icd-loader pipewire wireplumber
      pipewire-alsa pipewire-pulse xdg-user-dirs xdg-utils ttf-dejavu bluez bluez-utils`. No
      dbus or elogind, systemd brings them
- [ ] Per desktop, checked against `extra`:

| Desktop | Packages |
| --- | --- |
| GNOME | `gnome-shell gdm gnome-control-center nautilus gnome-console gnome-text-editor networkmanager` |
| KDE Plasma | `plasma-desktop sddm konsole dolphin plasma-nm networkmanager` |
| Xfce | `xfce4 xorg-server lightdm lightdm-gtk-greeter networkmanager network-manager-applet xfce4-pulseaudio-plugin xfce4-whiskermenu-plugin pavucontrol` |
| Sway | `sway foot wmenu greetd greetd-tuigreet wpa_supplicant` |
| labwc | `labwc foot greetd greetd-tuigreet wpa_supplicant` |
| None | `wpa_supplicant` |

### Services

- [ ] Enable with `systemctl --root=/mnt enable`: the display manager, `NetworkManager` or
      `systemd-networkd` + `systemd-resolved`, `bluetooth`, `wired-wifi` when needed,
      `wired-setup`
- [ ] Without NetworkManager, link `/etc/resolv.conf` to
      `/run/systemd/resolve/stub-resolv.conf`
- [ ] Delete `enable_service`'s runit links, the elogind code and the greetd/sddm wrapper logic
- [ ] Self-test as a oneshot unit; `sv status` checks become `systemctl is-active`

### Locale and keymap

- [ ] Locale through `locale.gen` + `locale-gen`
- [ ] Keymap through `vconsole.conf`. `void_keymap` becomes a plain kbd name map (most names are
      the same)
- [ ] Drop `xbps-reconfigure`

### Steam

- [ ] Enable `[multilib]`, install `steam lib32-mesa lib32-vulkan-radeon`, plus
      `lib32-vulkan-intel` or `lib32-nvidia-utils` depending on the GPU

### The rest

- [ ] `install.conf` keys stay the same; only `mirror`'s default changes
- [ ] Error messages ("is it a Void Linux (glibc) repository?" and so on)
- [ ] The review screen in `guided.rs` says "dhcpcd + wifi"; make it "systemd-networkd + wifi"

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

- [ ] Runs as the user and elevates itself with `sudo` only when root is needed
- [x] Keyring first: before `-Syu`, update `archlinux-keyring` and `wired-keyring` if there's a
      newer one (same idea as `update_xbps_first`)
- [ ] No partial upgrades: `-Sy pkg` without `u` is refused, with an explanation and the right
      command (`w -Syu pkg`). `--force-partial` for people who know
- [x] News: before `-Syu`, read Arch's news feed and Wired's, show what's newer than the last
      full upgrade in `/var/log/pacman.log`, and ask to continue. `w news` shows them anytime
- [x] Reboot notice when `linux-wired`, `systemd`, `glibc` or the GPU stack were upgraded

### Snapshots and kernels

- [x] Print the snapshot the hook took. If pacman fails, print the exact rollback command
- [ ] `w rollback [name]` runs `wired-snapshot rollback`
- [ ] `w kernel` lists the current, previous and running kernels (`wired-kernel list`)

### Upkeep

- [x] `.pacnew` files listed after every transaction; `w pacnew` walks through them with
      `pacdiff` (from `pacman-contrib`)
- [x] `w -Sc` keeps the last 2 versions (`paccache -rk2`) instead of pacman's default
- [x] `w doctor`: failed units, `.pacnew` files, orphans, ESP and cache space, keyring age,
      whether the Wired repo is reachable. Output can be pasted into the hardware issue template
- [ ] `--print` keeps working and shows the pacman commands

### Later

- AUR (`w -Sa`), which needs `linux-wired-headers` for DKMS
- Flatpak results in `w -Ss`

## Phase 5 — manual install tools

- [x] `wired-strap`: pacman instead of xbps (pacstrap-style), same arguments, same firmware logic
- [x] `wired-chroot`, `wired-fstab`, `wired-boot`: check them, mostly unchanged
- [x] `docs/manual-install.md`: rewrite the package and service steps

## Phase 6 — site

- [ ] `build.py` `REPOS`: `wired` (pacman `wired.db`), and `core`, `extra`, `multilib` from an
      Arch mirror
- [ ] A parser for pacman `.db` files (a tar of `desc` files) instead of xbps plists
- [ ] `packages.js`: labels, links to `archlinux.org/packages/<repo>/x86_64/<name>/` and the
      GitLab packaging repo, and "comes unchanged from Arch Linux, report it there"
- [ ] Texts: "on a Void Linux base" becomes Arch, Void Handbook links become ArchWiki, "not
      affiliated with Arch Linux" and a trademark line for Arch
- [ ] A news post announcing 2.0 and the end of the Void base

## Phase 7 — tests and CI

- [ ] `test/xbps-cache.py` becomes a pacman cache. Same idea: packages cached by name, `.db`
      always fetched fresh. Default upstream is an Arch mirror
- [ ] `test/run.sh`: same cases; the Steam case enables `[multilib]`
- [ ] New case, `upgrade`: install from the ISO, publish a bumped `linux-wired` and `wired-base`
      to a local repo, `w -Syu`, boot into the current and previous kernels, roll back a
      snapshot
- [ ] Workflows build packages in the Arch container. The daily site build already follows the
      upstream repos

## Phase 8 — docs and release

- [ ] README, ROADMAP (a 2.0 section linking here), CHANGELOG, SUPPORT.md (1.x end-of-life
      date), CREDITS (Arch Linux, pacman, pacman-static), the issue template
- [ ] `os-release`: `ID=wired`, `ID_LIKE=arch`, `VERSION_CODENAME=girls`; `wired-release`:
      `BASE="Arch Linux"`
- [ ] `fetch`: package count from `pacman -Qq`, drop the xbps branch
- [ ] `./build.sh release` publishes to both remotes


## Ready for 2.0 when

- the full test matrix is green four Sundays in a row, `upgrade` included (same rule as 1.0)
- nyx has been my daily driver on 2.0 for two weeks, with at least one `linux-wired` upgrade and
  one rollback
- no known bugs in either installer

Or when I just feel like it. It's my distro.

## Risks

| Risk | What covers it |
| --- | --- |
| The previous-kernel hooks lose or leak module dirs | the `upgrade` test case; `wired-kernel` prunes |
| udev pulled out of systemd misbehaves on the BusyBox live | fall back to archiso for the live system |
| Arch renames or splits packages and the installer's lists break | the daily CI build and the weekly full matrix catch it fast |
| An old ISO ships an old `archlinux-keyring` | the installer and `w` update the keyring first |
| Building Arch packages from Zorin | everything happens in the `archlinux:base-devel` container |
