<!-- ─────────────────────────────────────────────────────────────────────────── -->
<!--                               W I R E D   L I N U X                        -->
<!-- ─────────────────────────────────────────────────────────────────────────── -->

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:0a0a0f,60:1a1426,100:2b1d3a&height=220&section=header&text=Wired%20Linux&fontColor=e8e6f0&fontSize=64&fontAlignY=38&desc=a%20small%20Linux%20distribution%20on%20an%20Arch%20Linux%20base&descSize=18&descAlignY=58&animation=fadeIn" alt="Wired Linux" width="100%"/>

<a href="#-download">
  <img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&weight=500&size=18&duration=2800&pause=900&color=B8A9E0&center=true&vCenter=true&width=640&lines=Present+day.+Present+time.;Arch+base+%2F+its+own+kernel+%2F+its+own+installers;pacman%2C+with+safety+checks%3A+meet+%60w%60;Btrfs+snapshots+before+every+transaction;2.0rc1+%E2%80%94+Layer+02%3A+Girls" alt="Typing intro"/>
</a>

<br/><br/>

<!-- status -->
[![test](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml/badge.svg)](https://github.com/Aeternusdev/wired-linux/actions/workflows/test.yml)
![version](https://img.shields.io/badge/version-2.0rc1-blue)
![codename](https://img.shields.io/badge/codename-Girls-8a6fd1)
![arch](https://img.shields.io/badge/arch-x86__64-lightgrey)
![license](https://img.shields.io/badge/license-MIT-green)

<!-- stack -->
![Arch Linux](https://img.shields.io/badge/base-Arch_Linux-1793D1?style=for-the-badge&logo=archlinux&logoColor=white)
![Linux 7.3](https://img.shields.io/badge/kernel-linux--wired_7.3-FCC624?style=for-the-badge&logo=linux&logoColor=black)
![systemd](https://img.shields.io/badge/init-systemd-30D475?style=for-the-badge)
![Limine](https://img.shields.io/badge/boot-Limine-c0392b?style=for-the-badge)
![Rust](https://img.shields.io/badge/installers-Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Slint](https://img.shields.io/badge/GUI-Slint-2379F4?style=for-the-badge)

<!-- repo -->
![stars](https://img.shields.io/github/stars/Aeternusdev/wired-linux?style=flat-square&color=b8a9e0)
![last commit](https://img.shields.io/github/last-commit/Aeternusdev/wired-linux?style=flat-square)
![repo size](https://img.shields.io/github/repo-size/Aeternusdev/wired-linux?style=flat-square)
![issues](https://img.shields.io/github/issues/Aeternusdev/wired-linux?style=flat-square)

<br/>

**[⬇ Download](#-download)** &nbsp;·&nbsp;
**[🛠 Install](#-installation)** &nbsp;·&nbsp;
**[📦 `w`](#-package-management-w)** &nbsp;·&nbsp;
**[📝 Release notes](CHANGELOG.md)** &nbsp;·&nbsp;
**[🗺 Roadmap](ROADMAP.md)** &nbsp;·&nbsp;
**[📖 Manual install](docs/manual-install.md)** &nbsp;·&nbsp;
**[❓ FAQ](#-faq)**

</div>

---

> [!CAUTION]
> **2.0rc1 (*Girls*) is the first release on Arch Linux, and a release candidate.** Still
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

> [!WARNING]
> One person maintains this and it's still young. **Keep backups.** See [ROADMAP.md](ROADMAP.md).

---

## 🌐 What is Wired?

Wired is Arch Linux's `base`, systemd and pacman with its own kernel (`linux-wired`, built from
Linus' tree with a custom config), its own installers and a package manager front-end, `w`. It
ships as a hybrid ISO for BIOS and UEFI.

<table>
<tr>
<td width="50%" valign="top">

### At a glance

| | |
|---|---|
| **Base** | Arch Linux (`base`, systemd, pacman) |
| **Kernel** | `linux-wired` 7.3, mainline + custom config |
| **Initramfs** | dracut, host-only |
| **Bootloader** | Limine (UEFI + BIOS) |
| **Package tool** | `w` → pacman with guard rails |
| **Installers** | GUI (Slint on KMS), TUI (ratatui), unattended, manual |
| **Filesystems** | ext4 or Btrfs (+ snapshots) |
| **Encryption** | LUKS2 (argon2id) |
| **Swap** | zram by default |
| **ISO** | hybrid, ~270 MB |

</td>
<td width="50%" valign="top">

### Who it's for

- 🧭 You like Arch but want a **ready-made install** in a few clicks
- 🛟 You want **snapshots and a rollback command** wired into pacman
- 🧱 You want the **previous kernel** always in the boot menu
- 🖥 You want to pick your **desktop** (or none) at install time
- 🔐 You want **LUKS2** without hand-writing an initramfs config
- 🤖 You want **unattended installs** for VMs and tests

</td>
</tr>
</table>

<details>
<summary><b>📑 Table of contents</b></summary>

- [What is Wired?](#-what-is-wired)
- [Screenshots](#-screenshots)
- [Highlights](#-highlights)
- [Wired vs. plain Arch](#-wired-vs-plain-arch)
- [Architecture](#-architecture)
- [Download](#-download)
  - [Versions and codenames](#-versions-and-codenames)
  - [Verify the download](#-verify-the-download)
- [Installation](#-installation)
- [Using Wired](#-using-wired)
  - [Package management: `w`](#-package-management-w)
  - [Wi-Fi](#-wi-fi)
  - [Snapshots (Btrfs)](#-snapshots-btrfs)
  - [Kernel updates](#-kernel-updates)
- [Installer reference](#-installer-reference)
- [System overview](#-system-overview)
- [Hardware support](#-hardware-support)
- [Building from source](#-building-from-source)
- [Automated tests](#-automated-tests)
- [Maintainers](#-maintainers)
- [Repository layout](#-repository-layout)
- [FAQ](#-faq)
- [Contributing](#-contributing)
- [Acknowledgements](#-acknowledgements)
- [License](#-license)

</details>

---

## 📸 Screenshots

<div align="center">

![The graphical installer's welcome screen](docs/screenshots/installer-welcome.png)

| | |
|:---:|:---:|
| ![Choosing the disk](docs/screenshots/installer-disk.png) | ![Choosing the desktop](docs/screenshots/installer-desktop.png) |
| **Disk** | **Desktop** |
| ![Encryption and snapshots](docs/screenshots/installer-security.png) | ![Install finished](docs/screenshots/installer-done.png) |
| **Encryption and snapshots** | **Done** |

![GNOME on Wired Linux, with fetch in a terminal](docs/screenshots/gnome-fetch.png)

<sub>1.0rc2 (Void base) in QEMU. 2.0 screenshots are coming.</sub>

</div>

---

## ✨ Highlights

<table>
<tr>
<td width="33%" valign="top">

#### 🖱 Two installers
A **graphical** one (`wired-install-gui`) that draws straight on the GPU, with mouse, keyboard and
Wi-Fi, and a **TUI** one (`wired-install`) that can also run **unattended**.

</td>
<td width="33%" valign="top">

#### 🪟 Six desktop choices
**GNOME**, **KDE Plasma**, **Xfce**, **Sway**, **labwc** or **console only**, with PipeWire, Mesa
and polkit set up.

</td>
<td width="33%" valign="top">

#### 📸 Snapshots + rollback
On Btrfs, a **snapshot before every pacman transaction**, and a rollback command that boots it.

</td>
</tr>
<tr>
<td valign="top">

#### 🔐 Full-disk encryption
**LUKS2** (argon2id) on root, passphrase asked by the initramfs with your keymap.

</td>
<td valign="top">

#### 📦 `w`
pacman with safety checks: **no partial upgrades**, **keyrings first**, **news before
upgrading**, snapshots and upkeep commands. All of Arch's repositories.

</td>
<td valign="top">

#### 🧬 Kernel as a package
`linux-wired` upgrades like anything else; **the previous one stays in the boot menu**.

</td>
</tr>
<tr>
<td valign="top">

#### 🥾 Limine
Boots UEFI and BIOS, and **chainloads other systems** on the ESP.

</td>
<td valign="top">

#### 🎮 AMD out of the box
**amdgpu firmware on the live ISO**, so AMD GPUs work right away. Optional **Steam** with
`multilib`.

</td>
<td valign="top">

#### 📡 Wi-Fi on the live system
`wifi` connects with WPA2/WPA3 and **carries saved networks** into the installed system.

</td>
</tr>
<tr>
<td colspan="3" align="center">

#### ✍ Signed packages
From Wired's own pacman repository, **listed after Arch's** so it can never shadow them.

</td>
</tr>
</table>

---

## ⚖ Wired vs. plain Arch

Wired *is* Arch underneath. This is what it adds or decides for you:

| | Plain Arch | Wired |
|---|---|---|
| **Install** | by hand, or `archinstall` | `wired-install-gui`, `wired-install`, unattended config, or manual tools |
| **Kernel** | `linux` (and others) | `linux-wired`: mainline 7.3, custom config |
| **Old kernel on upgrade** | replaced | kept, as *previous kernel* in the boot menu |
| **Initramfs** | mkinitcpio by default | dracut, host-only, built by `wired-kernel` |
| **Bootloader** | your choice | Limine, config generated for you |
| **Snapshots** | up to you | pacman hook on Btrfs + `wired-snapshot rollback` |
| **Package tool** | `pacman` | `w`: pacman + partial-upgrade guard, keyrings first, news, snapshots, reboot hints, `.pacnew` list |
| **Desktop** | whatever you install | chosen in the installer, preconfigured (login manager, network, audio) |
| **Wi-Fi on the ISO** | `iwctl` | `wifi`, and networks carry over to the install |
| **Extra repo** | — | `[wired]`, signed, after `core` and `extra` |

> [!TIP]
> Everything Wired adds is in [`wired-base`](#-what-wired-base-owns). The rest of the system is
> stock Arch, so the [Arch Wiki](https://wiki.archlinux.org) applies.

---

## 🧩 Architecture

```mermaid
flowchart TB
    subgraph ISO["💿 Live ISO (BusyBox init)"]
        gui["wired-install-gui<br/>Rust + Slint on DRM/KMS"]
        tui["wired-install<br/>ratatui TUI · --config"]
        man["wired-strap · wired-fstab<br/>wired-chroot · wired-boot"]
    end

    subgraph SYS["🖥 Installed system"]
        direction TB
        subgraph WIRED["Wired packages · [wired] repo"]
            kernel["linux-wired<br/>Linux 7.3"]
            wbase["wired-base<br/>w · wired-kernel · wired-snapshot<br/>wifi · pacman hooks · units"]
            keyring["wired-keyring<br/>ed25519 key"]
        end
        subgraph ARCH["Arch Linux · core / extra / multilib"]
            base["base · systemd · pacman"]
            desk["desktop · PipeWire · Mesa · polkit"]
        end
    end

    gui --> SYS
    tui --> SYS
    man --> SYS
    wbase -. "w wraps" .-> base
```

### Boot flow

```mermaid
flowchart LR
    fw["UEFI / BIOS"] --> limine["Limine"]
    limine --> e1["Wired Linux<br/>(newest kernel)"]
    limine --> e2["Wired Linux<br/>(previous kernel …)"]
    limine --> e3["safe graphics<br/>(nomodeset)"]
    limine --> e4["other systems<br/>on the ESP"]
    e1 --> ird["dracut initramfs<br/>microcode · systemd + udev<br/>LUKS prompt · btrfs"]
    e2 --> ird
    e3 --> ird
    ird --> root["mount root="] --> sd["systemd"] --> setup["wired-setup.service"] --> login["GDM · SDDM · LightDM<br/>greetd · getty"]
```

---

## ⬇ Download

| Version | Base | Architecture | Size | Notes |
|---|---|---|---|---|
| **[2.0rc1](https://repo.lainiwakura.cc/iso/2.0rc1/wired-linux-2.0rc1.iso)** | Arch Linux | x86_64 | 270 MB | 🧪 2.0 release candidate, [release notes](CHANGELOG.md) |
| [1.0rc2](https://repo.lainiwakura.cc/iso/1.0rc2/wired-linux-1.0rc2.iso) | Void Linux | x86_64 | 225 MB | [Release notes](CHANGELOG.md) |
| [0.9.2](https://repo.lainiwakura.cc/iso/0.9.2/wired-linux-0.9.2.iso) | Void Linux | x86_64 | 240 MB | [Release notes](CHANGELOG.md) |

[`latest.json`](https://repo.lainiwakura.cc/iso/latest.json) points at the newest release.

> [!IMPORTANT]
> 1.x systems can't upgrade to 2.0 with `w -Syu`; see [Upgrading from 1.x](#-upgrading-from-1x)
> and [SUPPORT.md](SUPPORT.md#major-versions).

### 🏷 Versions and codenames

Major versions are named after the layers of *Serial Experiments Lain*, in order. 1.x is
*Weird*, 2.x is *Girls* (`VERSION_CODENAME=girls`).

| Layer | Codename | | Layer | Codename | | Layer | Codename |
|:---:|---|---|:---:|---|---|:---:|---|
| 01 | Weird ✔ | | 06 | Kids | | 11 | Infornography |
| **02** | **Girls ◀ you are here** | | 07 | Society | | 12 | Landscape |
| 03 | Psyche | | 08 | Rumors | | 13 | Ego |
| 04 | Religion | | 09 | Protocol | | | |
| 05 | Distortion | | 10 | Love | | | |

### 🔏 Verify the download

`SHA256SUMS` is signed with the release key ([repo/wired-repo.pub.pem](repo/wired-repo.pub.pem),
also on the release server):

```sh
V=2.0rc1  # the version you downloaded
curl -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS \
     -O https://repo.lainiwakura.cc/iso/$V/SHA256SUMS.sig \
     -O https://repo.lainiwakura.cc/iso/wired.pub.pem
openssl dgst -sha256 -verify wired.pub.pem -signature SHA256SUMS.sig SHA256SUMS && sha256sum -c SHA256SUMS
```

You should see `Verified OK` and then `wired-linux-<version>.iso: OK`.

---

## 🛠 Installation

```mermaid
flowchart LR
    a["1 · Write the ISO<br/>to a USB stick"] --> b["2 · Boot it"] --> c{"display<br/>driver?"}
    c -- yes --> g["wired-install-gui"]
    c -- no --> t["wired-install"]
    g --> d["3 · Reboot into Wired"]
    t --> d
```

### 1. Write the ISO to a USB stick

```sh
sudo dd if=wired-linux-<version>.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

> [!WARNING]
> `dd` overwrites `/dev/sdX` without asking. Check it with `lsblk` first.

[Ventoy](https://www.ventoy.net) works too.

### 2. Boot it

The graphical installer starts by itself, or the text one if it can't. You need internet
(cable, or Wi-Fi with `wifi`) since packages come from Arch's mirrors.

### 3. Pick an install method

| Method | Command | When |
|---|---|---|
| 🖱 **Graphical** | `wired-install-gui` | default |
| ⌨ **Text** | `wired-install` | no supported display driver, or you prefer a TUI |
| 🤖 **Unattended** | `wired-install --config FILE` | automation, tests |
| 🔧 **Manual** | `wired-strap`, `wired-fstab`, `wired-chroot`, `wired-boot` | see [docs/manual-install.md](docs/manual-install.md) |

### 📏 System requirements

| Setup | RAM | Disk |
|---|---|---|
| Console only | 1 GB | 8 GB |
| GNOME / KDE Plasma | 4 GB | 20 GB |

Per-desktop minimum root sizes are under [Desktops](#-desktops).

---

## 🧭 Using Wired

### 📦 Package management: `w`

`w` is pacman: its flags pass straight through (`w -h` lists Wired's additions). On top of
pacman it:

| | What `w` does |
|:---:|---|
| 🚫 | refuses partial upgrades (`-Sy pkg` without `u`) and says what to run instead (`--force-partial` overrides) |
| 🔑 | updates `archlinux-keyring` and `wired-keyring` first on `-Syu` |
| 📰 | shows Arch's and Wired's news newer than your last full upgrade, and asks before upgrading |
| 📸 | prints the snapshot it took and, if pacman fails, the rollback command |
| 🔁 | tells you to reboot after a kernel, systemd, glibc or GPU stack upgrade |
| 📄 | lists new `.pacnew` files after each transaction |
| 🧹 | keeps the last 2 versions on `-Sc` (`paccache -rk2`) |
| 👤 | runs as your user and asks `sudo` only when root is needed |

<details open>
<summary><b>Cheat sheet</b></summary>

| Command | Does |
|---|---|
| `w -S nvim git` | install |
| `w -Ss editor` | search repos |
| `w -Syu` | full upgrade |
| `w -Qi nvim` | package info |
| `w -Rns nvim` | remove + deps |
| `w -Qo /usr/bin/nvim` | which package owns a file |
| `w -Qdtq \| w -Rns -` | drop orphans |
| `w --print -Syu` | show the pacman commands |
| `w news` | the news feeds |
| `w pacnew` | merge `.pacnew` files (pacdiff) |
| `w kernel` | installed kernels |
| `w rollback` | `wired-snapshot rollback` |
| `w doctor` | failed units, `.pacnew`, orphans, ESP and cache space, keyring age, repo |

</details>

> [!NOTE]
> The binary is `/usr/bin/wired-pkg`; `w` is `/usr/lib/wired/bin/w`, first in `PATH` (and in
> sudo's `secure_path`), because `procps-ng` already has `/usr/bin/w`. Use `who` for that one.

### 📡 Wi-Fi

The live system has drivers and firmware for Intel, Qualcomm/Atheros, MediaTek, Realtek and
Broadcom cards, plus `wpa_supplicant`:

```sh
wifi                          # networks in range
wifi connect "Home"           # asks for the password (WPA2/WPA3); the network is saved
wifi status                   # wifi forget "Home"
```

Saved networks are copied to the installed system:

| Desktop | Where the network goes |
|---|---|
| GNOME, KDE Plasma, Xfce | NetworkManager |
| Sway, labwc, console | `/etc/wpa_supplicant/wpa_supplicant.conf` |

On the second group, a udev rule starts `wired-wifi@<interface>.service` for every Wi-Fi card
once that file exists, systemd-networkd does DHCP, and `sudo wifi connect ...` keeps working.

### 📸 Snapshots (Btrfs)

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

<details>
<summary><b>🚑 Nothing boots?</b></summary>

1. Try the *previous kernel* entry in the boot menu.
2. Try *safe graphics (nomodeset)* if the GPU driver misbehaves.
3. From the live ISO you can roll back by hand: mount the top level (`mount -o subvolid=5`),
   move `@` aside, then `btrfs subvolume snapshot @snapshots/<name> @`.

</details>

### 🧬 Kernel updates

`linux-wired` is a normal package. pacman deletes an old version's files on upgrade, so two hooks
from `wired-base` keep the previous kernel:

```mermaid
sequenceDiagram
    actor You
    participant w
    participant pacman
    participant pre as 40-wired-kernel-save.hook
    participant post as 90-wired-kernel.hook
    participant wk as wired-kernel
    You->>w: w -Syu
    w->>w: keyrings first, news, confirm
    w->>pacman: -Syu
    Note over pacman: pre-transaction hooks<br/>(snapshot on Btrfs, kernel save)
    pacman->>pre: run
    pre->>pre: copy running + newest<br/>/usr/lib/modules/<version> aside
    pacman->>pacman: upgrade linux-wired
    pacman->>post: run
    post->>post: put saved modules back
    post->>wk: run
    wk->>wk: kernels to ESP · dracut initramfs<br/>limine.conf · prune older kernels
    w-->>You: snapshot name · reboot hint
```

`wired-kernel`:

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

---

## 📋 Installer reference

### 🖱 Graphical installer

Rust + [Slint](https://slint.dev), drawing through DRM/KMS with software rendering (no X or
Wayland), input via libinput. Same steps and install code as the text installer.

- Needs a display driver: `amdgpu`, a virtual GPU, or `simpledrm` (which is what Intel and NVIDIA
  use on the live system). Without one it falls back to the text installer. The boot menu's
  "text installer" entry skips it.
- "Try it: open a terminal" drops to the live shell; run `wired-install-gui` to come back.
- `wired-install-gui --screenshot DIR` renders every page to PNG with sample data.

### ⌨ Text installer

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

### 🪟 Desktops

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

### 💽 Install modes

| Mode | What happens | Needs |
|---|---|---|
| **Erase the whole disk** (default) | new GPT, own ESP, UEFI + BIOS | — |
| **Use free space** | one new ext4 partition in unallocated space | UEFI + GPT |
| **Use an existing partition** | formats the one you pick; the list shows filesystem, label and last mount point, and warns about anything that looks like another system's `/` | UEFI + GPT |

The last two reuse the existing ESP without formatting it. Wired adds `EFI/wired/` (Limine,
`limine.conf`, `vmlinuz-wired`) and a "Wired Linux" firmware entry, first in `BootOrder` by
default. Limine lists the other bootloaders on the ESP (`EFI/ubuntu/shimx64.efi`, Windows Boot
Manager...) and the old firmware entries stay.

> [!NOTE]
> `wired-install` doesn't shrink partitions. Use GParted beforehand.

### 🗄 Filesystem, encryption, swap

- **ext4** or **Btrfs**. Btrfs uses subvolumes `@` (`/`), `@home` and `@snapshots`
  (`/.snapshots`), zstd and `noatime`. See [Snapshots](#-snapshots-btrfs).
- **Encryption**: LUKS2 (argon2id) on root. The initramfs asks for the passphrase at boot, with
  your keymap. The ESP stays unencrypted. ⚠ **Lose the passphrase and the data is gone.**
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
<summary><b>🔬 What the installer does, step by step (erase mode)</b></summary>

```mermaid
flowchart TD
    p1["1 · Partition<br/>GPT · BIOS boot · ESP · swap? · root (LUKS2?)"] --> p2["2 · pacstrap-like base<br/>pacman --root /mnt -Sy base dracut …"]
    p2 --> p3["3 · Desktop<br/>(second pacman run, Steam in a third)"]
    p3 --> p4["4 · Limine<br/>UEFI fallback + BIOS stages"]
    p4 --> p5["5 · fstab · hostname · time · keymap<br/>locale · networkd · resolved · sudoers"]
    p5 --> p6["6 · Users"]
    p6 --> p7["7 · linux-wired + wired-base<br/>wired-kernel · units · login screen"]
    p7 --> p8["8 · /etc/wired-release"]
```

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

### 🤖 Unattended install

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

<details>
<summary><b>All keys</b></summary>

| Key | Values | Required |
|---|---|:---:|
| `disk` | block device, erased whole | ✔ |
| `root_password` | string | ✔ |
| `user`, `user_password` | string | |
| `desktop` | `gnome` · `plasma` · `xfce` · `sway` · `labwc` · `none` | |
| `boot` | `both` · `uefi` · `bios` | |
| `hostname`, `timezone`, `locale`, `keymap` | string | |
| `filesystem` | `ext4` · `btrfs` | |
| `encrypt`, `encrypt_password` | bool, string | |
| `swap`, `swap_mib` | `zram` · `file` · `partition` · `none`, MiB | |
| `steam` | bool | |
| `mirror`, `esp_mib`, `packages`, `kernel_params`, `selftest` | — | |

</details>

---

## 🏗 System overview

### Kernel, modules and initramfs

Disk controllers (AHCI, NVMe, virtio), filesystems, console and wired NICs are built in. Drivers
that need firmware or create input devices are modules (`amdgpu`, `usbhid`/`hid-generic`,
`psmouse`, touchpads).

| | Installed | Live ISO |
|---|---|---|
| **PID 1** | systemd | BusyBox init |
| **Early userspace** | dracut initramfs: systemd + udev, CPU microcode in front | `rcS` starts `mdev`, loads modules by `modalias` with BusyBox `modprobe` |
| **Device manager** | systemd-udevd loads the rest | systemd-udevd (from Arch's `systemd`, without systemd as PID 1) for libinput |
| **amdgpu** | not in the initramfs (size); loads from root with `linux-firmware-amdgpu` | full `amdgpu/` firmware on the ISO (~30 MB, zstd) |
| **Wi-Fi firmware** | per detected card | whatever the drivers declare (`modinfo -F firmware`) |

### 📦 What `wired-base` owns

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

### ⬆ Upgrading from 1.x

1.x runs on Void, with runit and xbps; `w -Syu` can't turn that into Arch, systemd and pacman.

| | 1.x *Weird* | 2.x *Girls* |
|---|---|---|
| Base | Void Linux | Arch Linux |
| Init | runit | systemd |
| Packages | xbps | pacman |
| Upgrade path | — | back up `/home`, reinstall from a 2.0 ISO |

See [SUPPORT.md](SUPPORT.md#major-versions).

---

## 🔌 Hardware support

> [!IMPORTANT]
> Only an AMD desktop has been tested on real hardware, and only on 1.x. Laptops, Intel/NVIDIA
> GPUs and most Wi-Fi cards have been tested in VMs or not at all. **Reports welcome.**

| Area | Driver included |
|---|---|
| 🎨 **Graphics** | amdgpu (AMD), i915/xe (Intel), nouveau (NVIDIA), bochs/virtio-gpu (QEMU), simpledrm (any GPU, firmware framebuffer). On the live system, Intel and NVIDIA stay on simpledrm (`/etc/modprobe.d/wired-live.conf`) because their firmware isn't on the ISO |
| 🔊 **Sound** | HD-audio (Realtek and other onboard codecs, HDMI/DP audio), USB audio |
| 🔗 **Wired networking** | Intel e1000e/igb/igc/ixgbe, Realtek r8169, Atheros, Broadcom tg3, Aquantia, virtio; USB Ethernet and phone tethering |
| 📶 **Wi-Fi / Bluetooth** | Intel iwlwifi, Atheros/Qualcomm ath9k–ath12k, MediaTek mt76, Realtek rtw88/rtw89/rtl8xxxu, Broadcom brcmfmac; Bluetooth (btusb) |
| 🎮 **Input / USB** | game controllers (xpad, PlayStation, Nintendo, Steam), Logitech receivers, webcams (UVC), USB serial (FTDI, CH341, CP210x, PL2303), card readers, printers |
| 💻 **Laptops** | backlight, battery, hotkeys (ThinkPad, IdeaPad, ASUS, HP, Dell, Acer), I2C touchpads, AMD s2idle, temperature sensors |
| 💾 **Storage** | SATA (AHCI), NVMe, USB sticks (+UAS); ext4, btrfs, vfat, exFAT, NTFS (ntfs3), XFS, UDF, SquashFS, ISO9660; dm-crypt (LUKS), zram |
| 🧪 **Virtualization** | KVM (Intel/AMD), vhost, VFIO, bridges/veth, overlayfs, nftables NAT; NTSYNC for Wine/Proton |

**Live system:** ~300 BusyBox applets plus pacman, gnupg, wpa_supplicant, iw, cryptsetup,
btrfs-progs, systemd-udevd, libinput and util-linux's disk tools, all from Arch's packages.

**Installed system:** Arch's `base`, your desktop, and whatever else you install with `w`.

**Not supported yet:**

- ❌ Intel SOF audio
- ❌ NVIDIA's proprietary driver (no kernel headers package for DKMS)
- ❌ Hibernation

---

## 🔨 Building from source

### Dependencies (Arch Linux host)

```sh
sudo pacman -S --needed base-devel git bc xorriso grub mtools busybox cpio rust kbd cmake \
                        zstd kmod libarchive gnupg libelf openssl tzdata
```

> [!NOTE]
> The build signs the packages, so Wired's private key (or your own, with its fingerprint in
> `packages/wired-keyring/wired-trusted`) has to be in your GPG keyring.

### Build

```sh
./build.sh            # -> out/wired-linux-<version>.iso, packages in out/arch/
./build.sh run        # build + boot in QEMU (KVM=1 ./build.sh run for speed)
LINUX_FIRMWARE=20261110 ./build.sh   # pin a linux-firmware tag (default: latest)
MIRROR=https://... ./build.sh        # the Arch mirror for the live system's packages
```

| `build.sh` target | Does |
|---|---|
| *(none)* | build the ISO and packages |
| `run` | build + boot in QEMU |
| `publish` | sign, index and upload packages ([details](#-maintainers)) |
| `release` | upload the ISO, sign `SHA256SUMS`, tag ([details](#-maintainers)) |

The first build compiles the kernel with makepkg (20–40 min), Limine and e2fsprogs, does a
sparse clone of linux-firmware, and downloads the live system's Arch packages with `pacman -Sw`.
Everything is cached after that.

### Customizing

- **Kernel drivers:** add `CONFIG_...=m` (or `=y`) to `kernel/wired.config`. The version is
  `pkgver` in `packages/linux-wired/PKGBUILD`.
- **Live root filesystem:** `overlay/` is copied over it as-is.
- **Name and version:** `overlay/etc/os-release`.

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

> [!TIP]
> Use 20 GB for GNOME or KDE. `./vm.sh new` and `./vm.sh` do all this for you.

---

## 🧪 Automated tests

`test/run.sh` does a full install in QEMU unattended:

```mermaid
flowchart LR
    iso["newest ISO in out/"] -->|"install.conf via fw_cfg"| live["rcS picks it up<br/>WIRED-LIVE checks"]
    live --> inst["install to a blank<br/>virtio disk"] --> off1["power off"]
    off1 --> boot["boot the installed disk<br/>(LUKS passphrase over serial)"]
    boot --> st{"selftest unit"}
    st -->|ok| pass["WIRED-SELFTEST: PASS"]
    st -->|not ok| fail["WIRED-SELFTEST: FAIL"]
```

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

| Variable | Effect |
|---|---|
| `MIRROR=` | skip the local package cache (`test/pacman-cache.py`, in `cache/pacman/`) |
| `SHOW=1` | open the VM window |

Needs KVM, QEMU and OVMF. Logs go to `test/logs/<case>/`.

> [!NOTE]
> The tests run by hand for now; the CI workflow isn't ported to 2.0.

---

## 🔑 Maintainers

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

> [!IMPORTANT]
> A published file never changes. The CDN caches packages for hours and pacman keeps them for
> good, so a new build under an old name would reach people as a checksum error. Every build
> remakes all three packages, so `publish.sh` skips a version that's already up: bump its
> revision to ship it.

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

```mermaid
flowchart LR
    a["Bump VERSION_ID<br/>overlay/etc/os-release"] --> b["CHANGELOG.md<br/>## &lt;version&gt;"] --> c["commit"]
    c --> d["./build.sh"] --> e["test/run.sh"] --> f["./build.sh publish"] --> g["./build.sh release"]
```

1. Bump `VERSION_ID` in `overlay/etc/os-release`.
2. Write the version's section in `CHANGELOG.md`.
3. Commit.
4. `./build.sh`
5. `test/run.sh`
6. `./build.sh publish`
7. `./build.sh release`

</details>

---

## 🗂 Repository layout

```text
wired-linux/
├── build.sh                    # packages (makepkg), tools, live rootfs, live initramfs, ISO
├── vm.sh                       # test VM helper
├── CHANGELOG.md                # release notes
├── kernel/
│   ├── wired.config            # options on top of x86_64_defconfig
│   └── revisions               # linux-wired revision per kernel version
├── installer/                  # wired-install (Rust)
│   ├── src/auto.rs             # unattended install
│   ├── src/gui/  ui/           # wired-install-gui (--features gui)
│   ├── pacman.conf             # the installed system's /etc/pacman.conf
│   └── vendor/i-slint-backend-linuxkms/   # Slint's KMS backend, patched (see below)
├── w/                          # w (Rust)
├── packages/
│   ├── linux-wired/            # the kernel's PKGBUILD
│   ├── wired-base/             # PKGBUILD, wired-kernel, wired-snapshot, hooks, units, dracut, fetch
│   │   └── revisions           # wired-base revision per Wired version
│   └── wired-keyring/          # the repository's signing key, for pacman
├── repo/                       # publish.sh and the ISO signing key
├── overlay/                    # copied over the live root filesystem
│   ├── etc/init.d/rcS          # live boot script
│   ├── etc/inittab             # live autologin on tty1, tty2, ttyS0
│   ├── etc/os-release          # name and version
│   └── usr/bin/
│       ├── wired-session       # live first screen (GUI installer, else TUI)
│       ├── fetch               # system info
│       ├── wifi                # Wi-Fi without NetworkManager
│       └── wired-strap  wired-fstab  wired-chroot  wired-boot   # manual install tools
├── docs/
│   ├── manual-install.md       # manual install guide
│   └── arch-migration.md       # the plan for moving 2.0 to Arch
├── site/                       # website (site/README.md)
├── test/
│   ├── run.sh                  # QEMU install + first boot test
│   └── pacman-cache.py         # its package cache
└── .github/workflows/
    ├── test.yml                # CI: ISO build + tests (not ported to 2.0, runs by hand)
    └── site.yml                # CI: website → Cloudflare Pages
```

> [!NOTE]
> `installer/vendor/i-slint-backend-linuxkms/` is Slint's KMS backend, patched to render in RAM
> and copy each frame: 2–3x faster than drawing into uncached framebuffer memory.

---

## ❓ FAQ

<details>
<summary><b>Is Wired just Arch?</b></summary>

Underneath, yes: Arch's `base`, systemd, pacman and all of Arch's repositories. Wired adds its own
kernel (`linux-wired`), installers, `w`, and the hooks and settings in `wired-base`. The
[Arch Wiki](https://wiki.archlinux.org) applies to almost everything.

</details>

<details>
<summary><b>Can I use plain <code>pacman</code> instead of <code>w</code>?</b></summary>

Yes. The snapshot and kernel hooks are pacman hooks, so they run either way. You only lose
`w`'s extras: the partial-upgrade guard, keyrings first, news, reboot hints and the `.pacnew`
list.

</details>

<details>
<summary><b>Why does <code>w</code> live in <code>/usr/lib/wired/bin</code>?</b></summary>

`procps-ng` already ships `/usr/bin/w`. Wired's binary is `/usr/bin/wired-pkg`, and `w` is put
first in `PATH` (and sudo's `secure_path`). Use `who` for the other one.

</details>

<details>
<summary><b>Can 1.x upgrade to 2.0?</b></summary>

No. 1.x is Void with runit and xbps; 2.0 is Arch with systemd and pacman. Back up `/home` and
reinstall. See [SUPPORT.md](SUPPORT.md#major-versions).

</details>

<details>
<summary><b>Can I dual boot?</b></summary>

Yes, on UEFI + GPT: pick *use free space* or *use an existing partition*. Wired reuses the ESP
without formatting it, and Limine lists the other bootloaders it finds there. It doesn't shrink
partitions, so make room with GParted first.

</details>

<details>
<summary><b>NVIDIA?</b></summary>

nouveau is included. NVIDIA's proprietary driver isn't supported yet: there's no kernel headers
package for DKMS.

</details>

<details>
<summary><b>The graphical installer didn't start.</b></summary>

It needs a display driver (`amdgpu`, a virtual GPU, or `simpledrm`); without one you get the text
installer, which installs the same way. You can also pick the "text installer" entry in the boot
menu.

</details>

<details>
<summary><b>Where are the install logs?</b></summary>

`/tmp/wired-install.log` on the live system, copied to `/var/log/wired-install.log` on the
installed one.

</details>

<details>
<summary><b>What's with the name?</b></summary>

*The Wired* is the network in *Serial Experiments Lain*, and each major version takes the title
of one of its layers: 1.x *Weird*, 2.x *Girls*. See
[Versions and codenames](#-versions-and-codenames).

</details>

---

## 🤝 Contributing

Wired has one maintainer, so the most useful help right now is **testing and reporting**:

- 🖥 **Real hardware:** laptops, Intel and NVIDIA GPUs, Wi-Fi cards. Say what worked and what
  didn't, and attach `/var/log/wired-install.log`.
- 🪟 **Desktops on 2.0:** KDE Plasma, Xfce, Sway, labwc and Steam haven't been tried yet.
- 🐛 **Bugs:** [open an issue](https://github.com/Aeternusdev/wired-linux/issues) with the
  version (`/etc/wired-release`), how you installed, and what you expected.

---

## ⭐ Star history

<div align="center">

<a href="https://star-history.com/#Aeternusdev/wired-linux&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=Aeternusdev/wired-linux&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=Aeternusdev/wired-linux&type=Date" />
    <img alt="Star history chart" src="https://api.star-history.com/svg?repos=Aeternusdev/wired-linux&type=Date" width="600" />
  </picture>
</a>

</div>

---

## 💜 Acknowledgements

Wired stands on a lot of other people's work. Full list in [CREDITS.md](CREDITS.md).

| | |
|---|---|
| [Arch Linux](https://archlinux.org) | the base, the packages, the mirrors and the wiki |
| [Linux](https://kernel.org) | the kernel `linux-wired` builds from |
| [Limine](https://github.com/limine-bootloader/limine) | the bootloader |
| [Slint](https://slint.dev) | the graphical installer's UI toolkit |
| [ratatui](https://ratatui.rs) | the text installer's UI |
| [dracut](https://github.com/dracut-ng/dracut-ng) | the initramfs |
| [BusyBox](https://busybox.net) | the live system's init and applets |
| [fastfetch](https://github.com/fastfetch-cli/fastfetch) | `fetch` |
| [Void Linux](https://voidlinux.org) | the base for 0.x and 1.x |

---

## 📜 License

MIT for Wired's own code ([LICENSE](LICENSE)). Everything else keeps its license: Linux is
GPL-2.0, Arch's packages keep theirs, and `installer/vendor/` is under Slint's license. See
[CREDITS.md](CREDITS.md).

<div align="center">

<br/>

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

<br/><br/>

<sub>Wired Linux isn't affiliated with Arch Linux or with <i>Serial Experiments Lain</i>.</sub>

<br/>

<b><i>Let's all love Lain.</i></b>

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:2b1d3a,40:1a1426,100:0a0a0f&height=120&section=footer" alt="" width="100%"/>

</div>
