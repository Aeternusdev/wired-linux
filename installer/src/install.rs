//! The install itself. Runs on a worker thread and sends progress to the UI over a channel.
//!
//! The live system's pacman installs Arch's `base` into /mnt (the way pacstrap does), then
//! linux-wired, Limine and wired-base.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpt::disk::LogicalBlockSize;
use gpt::mbr::ProtectiveMBR;
use gpt::partition_types;

use crate::efi;
use crate::hw;
use crate::system::{self as sys, Disk, FreeRegion, PartInfo, WIRED_LIB, WIRED_REPO, ZONEINFO_DIR};

const TARGET: &str = "/mnt";
const MIB: u64 = 1024 * 1024;
/// The install log while installing (live system); copied to /var/log/wired-install.log.
pub const LOG_FILE: &str = "/tmp/wired-install.log";
const SELFTEST_RUN: &str = include_str!("selftest.sh");

/// The new system's /etc/pacman.conf (Steam adds [multilib] before [wired]).
const PACMAN_CONF: &str = include_str!("../pacman.conf");
/// The live system's pacman keyring: Arch's keys and Wired's (build.sh makes it).
const LIVE_GPGDIR: &str = "/etc/pacman.d/gnupg";
/// pacman's settings while installing: the chosen mirror, then the ISO's own [wired] repo.
const INSTALL_CONF: &str = "/tmp/wired-install-pacman.conf";

/// Arch mirrors: the base URL, without `/$repo/os/$arch`.
pub const MIRRORS: &[(&str, &str)] = &[
    ("https://geo.mirror.pkgbuild.com", "Arch · nearest by GeoDNS (default)"),
    ("https://fastly.mirror.pkgbuild.com", "Arch · Fastly CDN"),
    ("https://mirror.rackspace.com/archlinux", "Rackspace · worldwide"),
    ("https://mirror.ufscar.br/archlinux", "Brazil · UFSCar"),
    ("https://mirror.osbeck.com/archlinux", "Sweden · osbeck"),
];

/// A mirror's `Server =` value: the base URL plus `/$repo/os/$arch`, unless it has `$repo`
/// already (a line copied from a mirrorlist). A local directory becomes a file:// URL.
pub fn mirror_server(mirror: &str) -> String {
    let m = mirror.trim().trim_end_matches('/');
    let m = if m.starts_with('/') { format!("file://{m}") } else { m.to_string() };
    if m.contains("$repo") { m } else { format!("{m}/$repo/os/$arch") }
}

pub const LOCALES: &[&str] = &[
    "en_US.UTF-8",
    "pt_BR.UTF-8",
    "pt_PT.UTF-8",
    "en_GB.UTF-8",
    "es_ES.UTF-8",
    "de_DE.UTF-8",
    "fr_FR.UTF-8",
    "it_IT.UTF-8",
    "ja_JP.UTF-8",
    "C.UTF-8",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BootMode {
    Both,
    Uefi,
    Bios,
}

impl BootMode {
    pub const ALL: [BootMode; 3] = [BootMode::Both, BootMode::Uefi, BootMode::Bios];
    pub fn label(self) -> &'static str {
        match self {
            BootMode::Both => "UEFI + BIOS",
            BootMode::Uefi => "UEFI only",
            BootMode::Bios => "BIOS only",
        }
    }
    pub fn long_label(self) -> &'static str {
        match self {
            BootMode::Both => "UEFI + BIOS (boots on any PC)",
            BootMode::Uefi => "UEFI only",
            BootMode::Bios => "BIOS / legacy only",
        }
    }
    pub fn uefi(self) -> bool {
        self != BootMode::Bios
    }
    pub fn bios(self) -> bool {
        self != BootMode::Uefi
    }
}

/// How the disk is used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Wipe the disk, create a fresh GPT.
    Erase,
    /// Create a new partition in unallocated space; keep everything else.
    FreeSpace,
    /// Format one existing partition; keep everything else.
    Existing,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Erase, Mode::FreeSpace, Mode::Existing];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Erase => "Erase disk",
            Mode::FreeSpace => "Free space",
            Mode::Existing => "Existing partition",
        }
    }
    pub fn long_label(self) -> &'static str {
        match self {
            Mode::Erase => "Erase the whole disk",
            Mode::FreeSpace => "Use free space (keep other partitions)",
            Mode::Existing => "Use an existing partition (format it, keep the rest)",
        }
    }
    pub fn shared(self) -> bool {
        self != Mode::Erase
    }
}

/// Graphical environment installed on top of base-system.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desktop {
    Gnome,
    Plasma,
    Xfce,
    Sway,
    Labwc,
    None,
}

/// What every graphical choice gets: polkit, Mesa (radeonsi, llvmpipe, virgl + RADV),
/// PipeWire audio (also as JACK, so nothing pulls in jack2), fonts, XDG basics, Bluetooth.
/// systemd brings dbus and logind.
const DESKTOP_COMMON: &[&str] = &[
    "polkit",
    "mesa",
    "vulkan-radeon",
    "vulkan-icd-loader",
    "pipewire",
    "wireplumber",
    "pipewire-alsa",
    "pipewire-pulse",
    "pipewire-jack",
    "xdg-user-dirs",
    "xdg-utils",
    "ttf-dejavu",
    "bluez",
    "bluez-utils",
];

impl Desktop {
    pub const ALL: [Desktop; 6] = [Desktop::Gnome, Desktop::Plasma, Desktop::Xfce, Desktop::Sway, Desktop::Labwc, Desktop::None];

    pub fn label(self) -> &'static str {
        match self {
            Desktop::Gnome => "GNOME",
            Desktop::Plasma => "KDE Plasma",
            Desktop::Xfce => "Xfce",
            Desktop::Sway => "Sway",
            Desktop::Labwc => "labwc",
            Desktop::None => "None",
        }
    }

    pub fn long_label(self) -> &'static str {
        match self {
            Desktop::Gnome => "GNOME          Wayland, GDM login (default)",
            Desktop::Plasma => "KDE Plasma     Wayland, SDDM login",
            Desktop::Xfce => "Xfce           X11, LightDM login, light",
            Desktop::Sway => "Sway           tiling Wayland, greetd login",
            Desktop::Labwc => "labwc          stacking Wayland, greetd login",
            Desktop::None => "None           console only",
        }
    }

    pub fn graphical(self) -> bool {
        self != Desktop::None
    }

    /// Full desktops manage the network with NetworkManager; the rest use systemd-networkd
    /// (and wpa_supplicant through `wifi`).
    pub fn network_manager(self) -> bool {
        matches!(self, Desktop::Gnome | Desktop::Plasma | Desktop::Xfce)
    }

    /// Arch packages for this desktop (on top of DESKTOP_COMMON).
    pub fn packages(self) -> Vec<&'static str> {
        let own: &[&str] = match self {
            Desktop::Gnome => &[
                "gnome-shell",
                "gdm",
                "gnome-control-center",
                "gnome-keyring",
                "xdg-desktop-portal-gnome",
                "nautilus",
                "gnome-console",
                "gnome-text-editor",
                "networkmanager",
            ],
            Desktop::Plasma => &[
                "plasma-desktop",
                "sddm",
                "konsole",
                "dolphin",
                "plasma-nm",
                "plasma-pa",
                "kscreen",
                "powerdevil",
                "bluedevil",
                "networkmanager",
            ],
            // xfce4 is a group: pacman installs all of it
            Desktop::Xfce => &[
                "xfce4",
                "xfce4-notifyd",
                "xorg-server",
                "lightdm",
                "lightdm-gtk-greeter",
                "networkmanager",
                "network-manager-applet",
                "xfce4-pulseaudio-plugin",
                "xfce4-whiskermenu-plugin",
                "pavucontrol",
            ],
            Desktop::Sway => &[
                "sway",
                "foot",
                "wmenu",
                "swaylock",
                "swayidle",
                "mako",
                "grim",
                "slurp",
                "xdg-desktop-portal-wlr",
                "greetd",
                "greetd-tuigreet",
            ],
            Desktop::Labwc => &[
                "labwc",
                "labwc-menu-generator",
                "foot",
                "fuzzel",
                "swaybg",
                "mako",
                "xdg-desktop-portal-wlr",
                "xdg-desktop-portal-gtk",
                "greetd",
                "greetd-tuigreet",
            ],
            Desktop::None => return Vec::new(),
        };
        DESKTOP_COMMON.iter().chain(own).copied().collect()
    }

    /// systemd unit of the login screen.
    pub fn display_manager(self) -> Option<&'static str> {
        match self {
            Desktop::Gnome => Some("gdm"),
            Desktop::Plasma => Some("sddm"),
            Desktop::Xfce => Some("lightdm"),
            Desktop::Sway | Desktop::Labwc => Some("greetd"),
            Desktop::None => None,
        }
    }

    /// Smallest root partition that leaves room to work after installing (GiB).
    pub fn min_root_gib(self) -> u64 {
        match self {
            Desktop::Gnome | Desktop::Plasma => 12,
            Desktop::Xfce => 8,
            Desktop::Sway | Desktop::Labwc => 6,
            Desktop::None => 4,
        }
    }
}

/// Root filesystem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fs {
    Ext4,
    /// subvolumes @ (/), @home, @snapshots (+ @swap for a swap file); wired-snapshot
    Btrfs,
}

impl Fs {
    pub const ALL: [Fs; 2] = [Fs::Ext4, Fs::Btrfs];
    pub fn label(self) -> &'static str {
        match self {
            Fs::Ext4 => "ext4",
            Fs::Btrfs => "btrfs",
        }
    }
    pub fn long_label(self) -> &'static str {
        match self {
            Fs::Ext4 => "ext4      simple and proven (default)",
            Fs::Btrfs => "Btrfs     snapshots of / (before every w -Syu), zstd compression",
        }
    }
}

/// Where swap lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Swap {
    /// compressed swap in RAM (zram-generator, set up by wired-base): nothing on disk
    Zram,
    /// /swapfile (ext4) or /swap/swapfile (Btrfs, its own subvolume)
    File,
    /// its own partition (erase mode only; never encrypted)
    Partition,
    None,
}

impl Swap {
    pub const ALL: [Swap; 4] = [Swap::Zram, Swap::File, Swap::Partition, Swap::None];
    pub fn long_label(self) -> &'static str {
        match self {
            Swap::Zram => "zram          compressed, in RAM (default)",
            Swap::File => "Swap file     on the root filesystem",
            Swap::Partition => "Partition     its own partition (erase mode only)",
            Swap::None => "None",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Swap::Zram => "zram",
            Swap::File => "file",
            Swap::Partition => "partition",
            Swap::None => "none",
        }
    }
}

/// The LUKS mapping the root filesystem lives in while installing.
const LUKS_NAME: &str = "wired-root";

#[derive(Clone, Debug)]
pub struct User {
    pub name: String,
    pub password: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub keymap: String,
    pub disk: Option<Disk>,
    pub mode: Mode,
    /// FreeSpace: where the new root partition goes
    pub free: Option<FreeRegion>,
    /// Existing: the partition to format as /
    pub root_part: Option<PartInfo>,
    /// Shared modes: the existing EFI system partition (never formatted)
    pub esp_part: Option<PartInfo>,
    /// Shared modes: put Wired first in the firmware's BootOrder
    pub default_boot: bool,
    pub boot: BootMode,
    pub esp_mib: u64,
    pub fs: Fs,
    pub swap: Swap,
    /// size of the swap file or partition
    pub swap_mib: u64,
    /// LUKS2 passphrase: the root partition is encrypted
    pub encrypt: Option<String>,
    /// Steam + 32-bit graphics libraries (Arch's [multilib] repository)
    pub steam: bool,
    pub mirror: String,
    pub desktop: Desktop,
    pub packages: String,
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub root_password: Option<String>,
    pub user: Option<User>,
    pub kernel_params: String,
    /// Automated tests: the installed system reports its first boot on the serial port and
    /// powers off (a one-shot systemd unit, see selftest())
    pub selftest: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            keymap: "us".into(),
            disk: None,
            mode: Mode::Erase,
            free: None,
            root_part: None,
            esp_part: None,
            default_boot: true,
            boot: BootMode::Both,
            esp_mib: 512,
            fs: Fs::Ext4,
            swap: Swap::Zram,
            swap_mib: 4096,
            encrypt: None,
            steam: false,
            mirror: MIRRORS[0].0.into(),
            desktop: Desktop::Gnome,
            packages: String::new(),
            hostname: "wired".into(),
            timezone: "UTC".into(),
            locale: "en_US.UTF-8".into(),
            root_password: None,
            user: None,
            kernel_params: "quiet loglevel=3".into(),
            selftest: false,
        }
    }
}

/// One planned partition (sizes in MiB; root takes the rest of the disk).
pub struct PlannedPart {
    pub label: &'static str,
    pub fs: &'static str,
    pub mount: &'static str,
    pub mib: u64,
}

impl Config {
    pub fn plan(&self) -> Vec<PlannedPart> {
        let mut v = Vec::new();
        if self.boot.bios() {
            v.push(PlannedPart { label: "BIOS boot", fs: "-", mount: "", mib: 1 });
        }
        v.push(PlannedPart { label: "EFI system", fs: "FAT32", mount: "/boot", mib: self.esp_mib });
        if self.swap == Swap::Partition {
            v.push(PlannedPart { label: "Swap", fs: "swap", mount: "[SWAP]", mib: self.swap_mib });
        }
        let used: u64 = v.iter().map(|p| p.mib).sum::<u64>() + 2; // 1 MiB lead-in + GPT backup
        let total = self.disk.as_ref().map(|d| d.size / MIB).unwrap_or(0);
        v.push(PlannedPart { label: "Root", fs: self.root_fs_label(), mount: "/", mib: total.saturating_sub(used) });
        v
    }

    /// "ext4", "LUKS+btrfs"...
    pub fn root_fs_label(&self) -> &'static str {
        match (self.encrypt.is_some(), self.fs) {
            (false, Fs::Ext4) => "ext4",
            (false, Fs::Btrfs) => "btrfs",
            (true, Fs::Ext4) => "LUKS+ext4",
            (true, Fs::Btrfs) => "LUKS+btrfs",
        }
    }

    /// Everything that must be fixed before installing.
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        let file = if self.swap == Swap::File { self.swap_mib.div_ceil(1024) } else { 0 };
        let gib = self.desktop.min_root_gib() + file;
        let min_root = gib * 1024 * MIB;
        let need = if self.desktop.graphical() { format!(" with {}", self.desktop.label()) } else { String::new() };
        match (&self.disk, self.mode) {
            (None, _) => p.push("choose a disk".into()),
            (Some(_), Mode::Erase) => {
                let root = self.plan().last().map(|r| r.mib).unwrap_or(0);
                if root * MIB < min_root {
                    p.push(format!("not enough space: root needs at least {gib} GiB{need}"));
                }
            }
            (Some(_), mode) => {
                if !sys::is_uefi() {
                    p.push("sharing a disk needs UEFI: boot this live system in UEFI mode".into());
                }
                match mode {
                    Mode::FreeSpace => match &self.free {
                        None => p.push("choose a free space region".into()),
                        Some(f) if f.size() < min_root => p.push(format!("the free region needs at least {gib} GiB{need}")),
                        _ => {}
                    },
                    _ => match &self.root_part {
                        None => p.push("choose the partition to install on".into()),
                        Some(r) if r.size() < min_root => p.push(format!("that partition is smaller than {gib} GiB{need}")),
                        Some(r) if r.is_esp() => p.push("can't install on the EFI partition".into()),
                        _ => {}
                    },
                }
                match &self.esp_part {
                    None => p.push("choose the EFI system partition to share".into()),
                    Some(e) if e.fs != "vfat" => p.push("the EFI partition isn't FAT formatted".into()),
                    Some(e) if self.root_part.as_ref().is_some_and(|r| r.index == e.index) => {
                        p.push("root and EFI can't be the same partition".into())
                    }
                    _ => {}
                }
            }
        }
        if self.root_password.is_none() {
            p.push("set a root password".into());
        }
        if self.swap == Swap::Partition && self.mode.shared() {
            p.push("a swap partition needs 'Erase disk': use zram or a swap file".into());
        }
        if self.swap == Swap::Partition && self.encrypt.is_some() {
            p.push("a swap partition wouldn't be encrypted: use zram or a swap file".into());
        }
        if matches!(self.swap, Swap::File | Swap::Partition) && self.swap_mib < 64 {
            p.push("swap size: at least 64M".into());
        }
        if self.steam && !self.desktop.graphical() {
            p.push("Steam needs a desktop".into());
        }
        p
    }

    pub fn extra_packages(&self) -> Vec<String> {
        self.packages.split_whitespace().map(String::from).collect()
    }
}

pub fn regional_defaults(keymap: &str) -> Option<(&'static str, &'static str)> {
    let lang = keymap.split(['-', '_']).next().unwrap_or(keymap);
    Some(match lang {
        "br" => ("pt_BR.UTF-8", "America/Sao_Paulo"),
        "pt" => ("pt_PT.UTF-8", "Europe/Lisbon"),
        "de" => ("de_DE.UTF-8", "Europe/Berlin"),
        "fr" => ("fr_FR.UTF-8", "Europe/Paris"),
        "es" => ("es_ES.UTF-8", "Europe/Madrid"),
        "it" => ("it_IT.UTF-8", "Europe/Rome"),
        "uk" | "gb" => ("en_GB.UTF-8", "Europe/London"),
        "jp" => ("ja_JP.UTF-8", "Asia/Tokyo"),
        "us" => ("en_US.UTF-8", "UTC"),
        _ => return None,
    })
}

/// The live system's keymap name as kbd knows it (/etc/vconsole.conf KEYMAP=).
fn kbd_keymap(name: &str) -> &str {
    match name {
        "us-intl" => "us-acentos",
        "br-latin1" => "br-latin1-us",
        "de" => "de-latin1",
        "de-nodeadkeys" => "de-latin1-nodeadkeys",
        "fr" => "fr-latin9",
        other => other,
    }
}

pub const STEPS: &[&str] = &[
    "Preparing disk",
    "Partitioning",
    "Formatting",
    "Mounting",
    "Installing base system (pacman)",
    "Installing desktop (pacman)",
    "Installing bootloader (Limine)",
    "Configuring system",
    "Creating users",
    "Installing kernel (linux-wired)",
    "Finishing",
];

pub enum Msg {
    Step(usize),
    Log(String),
    Progress(f64, String),
    Done(Result<(), String>),
}

pub fn spawn(cfg: Config, tx: Sender<Msg>) {
    thread::spawn(move || {
        let inst = Installer { cfg: &cfg, tx: &tx, created: Default::default() };
        let r = inst.run();
        if r.is_err() {
            if let Err(e) = &r {
                inst.log(format!("ERROR: {e}"));
            }
            inst.log(format!("The full log is in {LOG_FILE}"));
            inst.cleanup();
        }
        let _ = tx.send(Msg::Done(r));
    });
}

type R<T = ()> = Result<T, String>;

struct Installer<'a> {
    cfg: &'a Config,
    tx: &'a Sender<Msg>,
    created: std::cell::RefCell<Option<(Disk, String)>>,
}

impl Installer<'_> {
    fn log(&self, s: impl Into<String>) {
        let s = s.into();
        // everything also goes to a file: /tmp in the live system (readable after a failure),
        // copied to the installed system's /var/log at the end
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(LOG_FILE) {
            let _ = writeln!(f, "{s}");
        }
        let _ = self.tx.send(Msg::Log(s));
    }

    /// Starts the log file with what's being installed (no passwords).
    fn log_header(&self) {
        let _ = fs::write(LOG_FILE, "");
        let cfg = self.cfg;
        let version = fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
            .unwrap_or_else(|| "Wired Linux".into());
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.log(format!("wired-install log — {version}, started at {secs} (Unix time)"));
        self.log(format!(
            "  disk {} · mode {:?} · boot {} · root {} · swap {}{} · desktop {}{}",
            cfg.disk.as_ref().map(|d| d.path.as_str()).unwrap_or("?"),
            cfg.mode,
            cfg.boot.label(),
            cfg.root_fs_label(),
            cfg.swap.key(),
            if matches!(cfg.swap, Swap::File | Swap::Partition) { format!(" {} MiB", cfg.swap_mib) } else { String::new() },
            cfg.desktop.label(),
            if cfg.steam { " + Steam" } else { "" }
        ));
        self.log(format!(
            "  host {} · {} · {} · keymap {} · user {}",
            cfg.hostname,
            cfg.timezone,
            cfg.locale,
            cfg.keymap,
            cfg.user.as_ref().map(|u| u.name.as_str()).unwrap_or("-")
        ));
        self.log(format!("  mirror {} · extra packages: {}", cfg.mirror, if cfg.packages.is_empty() { "-" } else { &cfg.packages }));
    }

    fn step(&self, i: usize) {
        let _ = self.tx.send(Msg::Step(i));
        self.log(format!(":: {}", STEPS[i]));
    }

    /// Runs a command, streaming its output into the log line by line
    /// (progress output that redraws with \r splits lines too).
    fn run_cmd(&self, cmd: &str, args: &[&str], input: Option<&str>, env: &[(&str, &str)]) -> R<String> {
        self.run_full(cmd, args, input, env, input.is_some())
    }

    /// `secret`: the input is sensitive, so neither it nor the command's stdout goes to the log.
    fn run_full(&self, cmd: &str, args: &[&str], input: Option<&str>, env: &[(&str, &str)], secret: bool) -> R<String> {
        self.run_inner(cmd, args, input, env, secret, false)
    }

    fn run_inner(
        &self,
        cmd: &str,
        args: &[&str],
        input: Option<&str>,
        env: &[(&str, &str)],
        secret: bool,
        track: bool,
    ) -> R<String> {
        let shown = format!("$ {} {}", cmd, args.join(" "));
        self.log(if secret { format!("{shown}  < (hidden)") } else { shown });
        let mut child = Command::new(cmd)
            .args(args)
            .envs(env.iter().copied())
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("can't run {cmd}: {e}"))?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            let _ = stdin.write_all(text.as_bytes());
        }
        let stderr = child.stderr.take().unwrap();
        let tx = self.tx.clone();
        let err_thread = thread::spawn(move || stream_lines(stderr, &tx, true, false));
        // output of commands fed a secret (mkpasswd) stays out of the log
        let stdout_text = stream_lines(child.stdout.take().unwrap(), self.tx, !secret, track);
        let err_text = err_thread.join().unwrap_or_default();
        let status = child.wait().map_err(|e| format!("{cmd}: {e}"))?;
        if status.success() {
            return Ok(stdout_text);
        }
        // a long package list says nothing; the command's own last error says what went wrong
        let line = format!("{cmd} {}", args.join(" "));
        let shown = if line.len() > 100 { cmd } else { line.as_str() };
        Err(match last_error(&err_text) {
            Some(why) => format!("{shown} failed ({status}): {why}"),
            None => format!("{shown} failed ({status})"),
        })
    }

    fn sh(&self, cmd: &str, args: &[&str]) -> R {
        self.run_cmd(cmd, args, None, &[]).map(|_| ())
    }

    fn chroot(&self, args: &[&str]) -> R {
        let mut a = vec![TARGET];
        a.extend_from_slice(args);
        self.sh("chroot", &a)
    }

    fn write(&self, path: &str, content: &str) -> R {
        let full = format!("{TARGET}{path}");
        self.log(format!("  write {path}"));
        if let Some(parent) = Path::new(&full).parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        fs::write(&full, content).map_err(|e| format!("write {full}: {e}"))
    }

    fn copy(&self, from: &str, to: &str, mode: u32) -> R {
        if let Some(parent) = Path::new(to).parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        self.log(format!("  copy {from} -> {to}"));
        fs::copy(from, to).map_err(|e| format!("copy {from} -> {to}: {e}"))?;
        fs::set_permissions(to, fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())
    }

    fn exists(&self, path: &str) -> bool {
        Path::new(&format!("{TARGET}{path}")).exists()
    }

    fn run(&self) -> R {
        let cfg = self.cfg;
        let disk = cfg.disk.clone().ok_or("no disk selected")?;
        self.log_header();

        self.step(0);
        self.release_disk(&disk);
        let parts = if cfg.mode == Mode::Erase {
            self.wipe(&disk)?;
            self.step(1);
            self.partition(&disk)?
        } else {
            self.step(1);
            self.shared_parts(&disk)?
        };

        self.step(2);
        if cfg.mode == Mode::Erase {
            self.format(&parts.esp, "mkdosfs", &["-n", "WIRED_ESP", &parts.esp])?;
        } else {
            self.log(format!("  keeping the EFI partition {} as it is (not formatted)", parts.esp));
        }
        let esp_uuid = vfat_serial(&parts.esp)?;
        let swap_uuid = match &parts.swap {
            Some(swap) => {
                self.format(swap, "mkswap", &["-L", "wired-swap", swap])?;
                Some(swap_uuid(swap)?)
            }
            None => None,
        };
        // the root filesystem goes on the partition, or inside LUKS on it
        let (root_dev, luks_uuid) = match &cfg.encrypt {
            Some(pass) => {
                let uuid = self.luks(&parts.root, pass)?;
                (format!("/dev/mapper/{LUKS_NAME}"), Some(uuid))
            }
            None => (parts.root.clone(), None),
        };
        let root_uuid = uuid::Uuid::new_v4().to_string();
        match cfg.fs {
            Fs::Ext4 => self.format(&root_dev, "/usr/sbin/mke2fs", &["-q", "-F", "-t", "ext4", "-L", "wired", "-U", &root_uuid, &root_dev])?,
            Fs::Btrfs => self.format(&root_dev, "mkfs.btrfs", &["-q", "-f", "-L", "wired", "-U", &root_uuid, &root_dev])?,
        }

        self.step(3);
        self.mount_root(&root_dev)?;
        fs::create_dir_all(format!("{TARGET}/boot")).map_err(|e| e.to_string())?;
        self.sh("mount", &["-t", "vfat", "-o", "umask=0077", &parts.esp, &format!("{TARGET}/boot")])?;
        let free = free_bytes(&format!("{TARGET}/boot"));
        // two kernels (default + previous) with their host-only initramfs, plus Limine
        let need = 128 * MIB;
        if free < need {
            return Err(format!(
                "the EFI partition only has {} free; Wired needs ~{}",
                sys::human(free),
                sys::human(need)
            ));
        }
        if cfg.swap == Swap::File {
            self.swap_file()?;
        }

        self.step(4);
        // what pacstrap mounts: package scripts and hooks run chrooted into /mnt
        self.mount_pseudo()?;
        self.bootstrap()?;

        self.step(5);
        self.install_desktop()?;
        if cfg.steam {
            self.install_steam()?;
        }

        self.step(6);
        // Limine itself; its menu is written by wired-kernel once the kernel package is in
        if cfg.mode == Mode::Erase {
            self.bootloader(&disk, &parts)?;
        } else {
            self.bootloader_shared(&parts)?;
        }

        self.step(7);
        self.configure(&root_uuid, &esp_uuid, swap_uuid.as_deref())?;
        self.desktop_setup()?;
        self.wifi_networks()?;
        if cfg.selftest {
            self.selftest()?;
        }

        self.step(8);
        self.users()?;

        self.step(9);
        self.install_kernel(&parts, &root_uuid, luks_uuid.as_deref())?;
        // what comes with wired-base, now that it's in
        self.wired_services()?;

        self.step(10);
        self.log("Installation complete.");
        // the log so far, kept in the new system (root-only: it names the disk layout and users)
        let dest = format!("{TARGET}/var/log/wired-install.log");
        if fs::copy(LOG_FILE, &dest).is_ok() {
            let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o600));
        }
        self.umount_pseudo();
        self.sh("sync", &[])?;
        for m in self.mounts() {
            self.sh("umount", &[&m])?;
        }
        if cfg.encrypt.is_some() {
            self.sh_env("cryptsetup", &["close", LUKS_NAME], &[("DM_DISABLE_UDEV", "1")])?;
        }
        Ok(())
    }

    /// Mount points of the new system, innermost first (for unmounting).
    fn mounts(&self) -> Vec<String> {
        let mut v = vec![format!("{TARGET}/boot")];
        if self.cfg.fs == Fs::Btrfs {
            if self.cfg.swap == Swap::File {
                v.push(format!("{TARGET}/swap"));
            }
            v.push(format!("{TARGET}/.snapshots"));
            v.push(format!("{TARGET}/home"));
        }
        v.push(TARGET.to_string());
        v
    }

    /// Best effort after a failure: leave nothing mounted (or open).
    fn cleanup(&self) {
        self.umount_pseudo();
        for m in self.mounts() {
            let _ = Command::new("umount").arg(&m).stderr(Stdio::null()).status();
        }
        if Path::new(&format!("/dev/mapper/{LUKS_NAME}")).exists() {
            let _ = Command::new("cryptsetup")
                .args(["close", LUKS_NAME])
                .env("DM_DISABLE_UDEV", "1")
                .stderr(Stdio::null())
                .status();
        }
        if let Some((disk, guid)) = self.created.borrow_mut().take() {
            match self.remove_created(&disk, &guid) {
                Ok(()) => self.log(format!("  removed the partition this install created on {}", disk.path)),
                Err(e) => self.log(format!("  !! couldn't remove the partition this install created ({e}): delete it with cfdisk")),
            }
        }
    }

    fn remove_created(&self, disk: &Disk, guid: &str) -> R {
        let guid = uuid::Uuid::parse_str(guid).map_err(|e| e.to_string())?;
        let lbs = if disk.sector == 4096 { LogicalBlockSize::Lb4096 } else { LogicalBlockSize::Lb512 };
        let mut g = gpt::GptConfig::new()
            .writable(true)
            .logical_block_size(lbs)
            .open(&disk.path)
            .map_err(|e| format!("reading GPT: {e}"))?;
        g.remove_partition_by_guid(guid).ok_or("it isn't in the partition table any more")?;
        g.write().map_err(|e| format!("writing GPT: {e}"))?;
        let _ = Command::new("blockdev").args(["--rereadpt", &disk.path]).stderr(Stdio::null()).status();
        udev_settle();
        Ok(())
    }

    fn sh_env(&self, cmd: &str, args: &[&str], env: &[(&str, &str)]) -> R {
        self.run_cmd(cmd, args, None, env).map(|_| ())
    }

    /// LUKS2 on `part` with the passphrase, opened as /dev/mapper/wired-root. Returns its UUID.
    fn luks(&self, part: &str, pass: &str) -> R<String> {
        // dm-crypt; without udev in the live system, libdevmapper makes the /dev/mapper nodes itself
        let _ = self.sh("modprobe", &["dm_crypt"]);
        let env = [("DM_DISABLE_UDEV", "1")];
        self.log(format!("  encrypting {part} (LUKS2): the passphrase is asked at every boot"));
        // the key is the passphrase exactly as typed at boot: no newline
        self.run_full(
            "cryptsetup",
            &["luksFormat", "--type", "luks2", "--batch-mode", "--label", "wired-luks", "--key-file=-", part],
            Some(pass),
            &env,
            true,
        )?;
        self.run_full("cryptsetup", &["open", "--key-file=-", part, LUKS_NAME], Some(pass), &env, true)?;
        let uuid = self.run_cmd("cryptsetup", &["luksUUID", part], None, &env)?.trim().to_string();
        if uuid.is_empty() {
            return Err(format!("cryptsetup luksUUID {part} gave nothing"));
        }
        Ok(uuid)
    }

    /// The new root at /mnt. Btrfs: subvolumes @ (/), @home, @snapshots, + @swap for a swap file.
    fn mount_root(&self, dev: &str) -> R {
        fs::create_dir_all(TARGET).ok();
        match self.cfg.fs {
            Fs::Ext4 => self.sh("mount", &["-t", "ext4", dev, TARGET]),
            Fs::Btrfs => {
                self.sh("mount", &["-t", "btrfs", dev, TARGET])?;
                let mut subvols = vec!["@", "@home", "@snapshots"];
                if self.cfg.swap == Swap::File {
                    subvols.push("@swap");
                }
                for sv in &subvols {
                    self.sh("btrfs", &["subvolume", "create", &format!("{TARGET}/{sv}")])?;
                }
                self.sh("umount", &[TARGET])?;
                for (sv, dir) in [("@", ""), ("@home", "/home"), ("@snapshots", "/.snapshots"), ("@swap", "/swap")] {
                    if !subvols.contains(&sv) {
                        continue;
                    }
                    let at = format!("{TARGET}{dir}");
                    fs::create_dir_all(&at).map_err(|e| format!("mkdir {at}: {e}"))?;
                    self.sh("mount", &["-t", "btrfs", "-o", &btrfs_opts(sv), dev, &at])?;
                }
                Ok(())
            }
        }
    }

    /// The swap file: /swapfile on ext4; on Btrfs /swap/swapfile, in its own subvolume (no
    /// copy-on-write, never in a snapshot).
    fn swap_file(&self) -> R {
        let mib = self.cfg.swap_mib;
        match self.cfg.fs {
            Fs::Btrfs => self.sh(
                "btrfs",
                &["filesystem", "mkswapfile", "--size", &format!("{mib}m"), &format!("{TARGET}/swap/swapfile")],
            ),
            Fs::Ext4 => {
                let path = format!("{TARGET}/swapfile");
                self.log(format!("  swap file /swapfile ({})", sys::fmt_mib(mib)));
                let f = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|e| format!("{path}: {e}"))?;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
                use std::os::fd::AsRawFd;
                let len = (mib * MIB) as libc::off_t;
                if unsafe { libc::fallocate(f.as_raw_fd(), 0, 0, len) } != 0 {
                    return Err(format!("fallocate {path}: {}", std::io::Error::last_os_error()));
                }
                drop(f);
                self.sh("mkswap", &["-L", "wired-swapfile", &path])
            }
        }
    }

    fn release_disk(&self, disk: &Disk) {
        self.cleanup();
        if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
            for dev in mounts.lines().filter_map(|l| l.split_whitespace().next()) {
                if dev.starts_with(&disk.path) {
                    let _ = self.sh("umount", &["-l", dev]);
                }
            }
        }
        if let Ok(swaps) = fs::read_to_string("/proc/swaps") {
            for dev in swaps.lines().skip(1).filter_map(|l| l.split_whitespace().next()) {
                if dev.starts_with(&disk.path) {
                    let _ = self.sh("swapoff", &[dev]);
                }
            }
        }
    }

    /// Zero the first and last MiB: kills old partition tables (incl. backup GPT).
    fn wipe(&self, disk: &Disk) -> R {
        self.log(format!("  wiping partition tables on {}", disk.path));
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&disk.path)
            .map_err(|e| format!("open {}: {e}", disk.path))?;
        let zeros = vec![0u8; MIB as usize];
        f.write_all(&zeros).map_err(|e| e.to_string())?;
        if disk.size > 2 * MIB {
            f.seek(SeekFrom::Start(disk.size - MIB)).map_err(|e| e.to_string())?;
            f.write_all(&zeros).map_err(|e| e.to_string())?;
        }
        f.sync_all().map_err(|e| e.to_string())
    }

    fn partition(&self, disk: &Disk) -> R<Parts> {
        let cfg = self.cfg;
        let lb = disk.sector;
        let lbs = if lb == 4096 { LogicalBlockSize::Lb4096 } else { LogicalBlockSize::Lb512 };
        let total_lb = disk.size / lb;
        let align = MIB / lb;

        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&disk.path)
            .map_err(|e| format!("open {}: {e}", disk.path))?;
        let mbr = ProtectiveMBR::with_lb_size(u32::try_from(total_lb - 1).unwrap_or(u32::MAX));
        mbr.overwrite_lba0(&mut f).map_err(|e| format!("protective MBR: {e}"))?;

        let mut gpt = gpt::GptConfig::new()
            .writable(true)
            .logical_block_size(lbs)
            .change_partition_count(true)
            .create_from_device(f, None)
            .map_err(|e| format!("GPT: {e}"))?;

        let last_usable = gpt.header().last_usable;
        let mut next = align; // first partition at 1 MiB
        let mut id = 0u32;
        let mut add = |gpt: &mut gpt::GptDisk<std::fs::File>,
                       name: &str,
                       mib: Option<u64>,
                       ty: partition_types::Type,
                       log: &dyn Fn(String)|
         -> R<(u32, String)> {
            id += 1;
            let len = match mib {
                Some(m) => m * MIB / lb,
                None => (last_usable + 1 - next) / align * align,
            };
            if next + len > last_usable + 1 || len == 0 {
                return Err(format!("partition '{name}' doesn't fit on the disk"));
            }
            gpt.add_partition_at(name, id, next, len, ty, 0)
                .map_err(|e| format!("add partition {name}: {e}"))?;
            let guid = gpt.partitions()[&id].part_guid.to_string();
            log(format!("  #{id} {name:<12} {:>10}  start {}", crate::system::human(len * lb), next));
            next += len.div_ceil(align) * align;
            Ok((id, guid))
        };
        let log = |s: String| self.log(s);

        let bios_id = if cfg.boot.bios() {
            Some(add(&mut gpt, "BIOS boot", Some(1), partition_types::BIOS, &log)?.0)
        } else {
            None
        };
        let (esp_id, _) = add(&mut gpt, "EFI system", Some(cfg.esp_mib), partition_types::EFI, &log)?;
        let swap_id = if cfg.swap == Swap::Partition {
            Some(add(&mut gpt, "Linux swap", Some(cfg.swap_mib), partition_types::LINUX_SWAP, &log)?.0)
        } else {
            None
        };
        let (root_id, root_partuuid) = add(&mut gpt, "Wired Linux", None, partition_types::LINUX_FS, &log)?;

        gpt.write().map_err(|e| format!("writing GPT: {e}"))?;

        self.sh("blockdev", &["--rereadpt", &disk.path])?;
        let parts = Parts {
            bios_index: bios_id,
            esp: disk.part(esp_id),
            esp_part: None,
            swap: swap_id.map(|i| disk.part(i)),
            root: disk.part(root_id),
            root_partuuid,
        };
        let mut nodes = vec![parts.esp.as_str(), parts.root.as_str()];
        nodes.extend(parts.swap.as_deref());
        self.wait_nodes(&nodes)?;
        Ok(parts)
    }

    fn wait_nodes(&self, nodes: &[&str]) -> R {
        udev_settle();
        let mut stable = 0;
        for _ in 0..150 {
            if nodes.iter().all(|n| Path::new(n).exists()) {
                stable += 1;
                if stable >= 5 {
                    udev_settle();
                    if nodes.iter().all(|n| Path::new(n).exists()) {
                        return Ok(());
                    }
                    stable = 0;
                }
            } else {
                stable = 0;
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!("{} never showed up after partitioning", nodes.join(", ")))
    }

    fn format(&self, dev: &str, cmd: &str, args: &[&str]) -> R {
        match self.sh(cmd, args) {
            Err(_) if !Path::new(dev).exists() => {
                let parent = Path::new(dev).file_name().map(|n| n.to_string_lossy().trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('p').to_string()).unwrap_or_default();
                let seen: Vec<String> = fs::read_dir("/dev")
                    .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !parent.is_empty() && n.starts_with(&parent)).collect())
                    .unwrap_or_default();
                self.log(format!("  {dev} disappeared (in /dev: {}), waiting for it and trying again", seen.join(" ")));
                self.wait_nodes(&[dev])?;
                self.sh(cmd, args)
            }
            r => r,
        }
    }

    /// Shared modes: resolve the root and ESP partitions, re-checking the disk first.
    fn shared_parts(&self, disk: &Disk) -> R<Parts> {
        let cfg = self.cfg;
        let esp = cfg.esp_part.clone().ok_or("no EFI partition chosen")?;
        // never act on a stale view of the disk
        let now = sys::scan(disk);
        if !now.gpt {
            return Err(format!("{} has no GPT partition table", disk.path));
        }
        let same = |p: &PartInfo| now.parts.iter().any(|q| q.index == p.index && q.part_guid == p.part_guid);
        if !same(&esp) {
            return Err("the EFI partition changed since it was selected; restart wired-install".into());
        }
        self.log(format!("  EFI partition: {}", esp.describe()));
        let (root, root_partuuid) = match cfg.mode {
            Mode::FreeSpace => {
                let r = cfg.free.clone().ok_or("no free space region chosen")?;
                let still_free = now
                    .free
                    .iter()
                    .any(|f| f.start_lba <= r.start_lba && r.start_lba + r.size_lba <= f.start_lba + f.size_lba);
                if !still_free {
                    return Err("that free space region is no longer free; restart wired-install".into());
                }
                self.create_partition(disk, &r)?
            }
            _ => {
                let p = cfg.root_part.clone().ok_or("no partition chosen")?;
                if !same(&p) {
                    return Err("the chosen partition changed; restart wired-install".into());
                }
                self.log(format!("  installing on {} (it will be formatted)", p.describe()));
                (p.path.clone(), p.part_guid.to_string())
            }
        };
        Ok(Parts { bios_index: None, esp: esp.path.clone(), esp_part: Some(esp), swap: None, root, root_partuuid })
    }

    /// Adds one partition in unallocated space. Every existing entry is kept as is.
    fn create_partition(&self, disk: &Disk, region: &FreeRegion) -> R<(String, String)> {
        let lb = disk.sector;
        let lbs = if lb == 4096 { LogicalBlockSize::Lb4096 } else { LogicalBlockSize::Lb512 };
        let align = MIB / lb;
        let mut g = gpt::GptConfig::new()
            .writable(true)
            .logical_block_size(lbs)
            .open(&disk.path)
            .map_err(|e| format!("reading GPT: {e}"))?;
        let before = g.partitions().values().filter(|p| p.is_used()).count();
        let id = g.find_next_partition_id().ok_or("the partition table is full")?;
        let start = region.start_lba.div_ceil(align) * align;
        let len = (region.start_lba + region.size_lba - start) / align * align;
        g.add_partition_at("Wired Linux", id, start, len, partition_types::LINUX_FS, 0)
            .map_err(|e| format!("adding partition: {e}"))?;
        let guid = g.partitions()[&id].part_guid.to_string();
        let after = g.partitions().values().filter(|p| p.is_used()).count();
        if after != before + 1 {
            return Err("partition table sanity check failed, nothing was written".into());
        }
        self.log(format!("  new partition #{id} \"Wired Linux\": {} at LBA {start}", sys::human(len * lb)));
        g.write().map_err(|e| format!("writing GPT: {e}"))?;
        *self.created.borrow_mut() = Some((disk.clone(), guid.clone()));
        self.sh("blockdev", &["--rereadpt", &disk.path])?;
        let path = disk.part(id);
        self.wait_nodes(&[&path])?;
        Ok((path, guid))
    }

    /// Shared ESP: everything of Wired's lives in EFI/wired; the firmware gets a boot entry.
    fn bootloader_shared(&self, parts: &Parts) -> R {
        let cfg = self.cfg;
        let esp = parts.esp_part.as_ref().ok_or("no EFI partition")?;
        let dir = format!("{TARGET}/boot/EFI/wired");
        // what an older Wired left in EFI/wired; limine.conf too, so the kernel package's hook
        // can't mistake it for this system's settings (wired-kernel writes a new one)
        for old in ["wired-fw.cpio", "vmlinuz-wired", "initramfs-wired.img", "limine.conf"] {
            let _ = fs::remove_file(format!("{dir}/{old}"));
        }
        self.copy(&format!("{WIRED_LIB}/limine/BOOTX64.EFI"), &format!("{dir}/BOOTX64.EFI"), 0o644)?;

        // the other systems on this ESP, chainloaded from Limine's menu (wired-kernel appends them)
        let mut extra = String::from("# Extra Limine entries, appended to limine.conf by wired-kernel.\n");
        for (label, path) in self.other_systems() {
            self.log(format!("  found {label}: {path}"));
            let short = path.split('/').nth(2).unwrap_or("other").to_lowercase();
            let short = if short == "microsoft" { "windows".to_string() } else { short };
            extra += &format!("\n/{short:<8} {:<18} chainload\n    protocol: efi\n    path: boot():{path}\n", "");
        }
        self.write("/etc/wired-boot/extra.conf", &extra)?;

        let loc = efi::EspLocation {
            part_number: esp.index,
            start_lba: esp.start_lba,
            size_lba: esp.size_lba,
            part_guid: esp.part_guid,
        };
        let num = efi::add_boot_entry("Wired Linux", &loc, "\\EFI\\wired\\BOOTX64.EFI", cfg.default_boot)?;
        self.log(format!(
            "  firmware boot entry Boot{num:04X} \"Wired Linux\"{}",
            if cfg.default_boot { ", first in BootOrder" } else { ", last in BootOrder" }
        ));
        Ok(())
    }

    /// Other bootloaders on the ESP, to chainload from Limine's menu: (menu label, path).
    fn other_systems(&self) -> Vec<(String, String)> {
        let efi = format!("{TARGET}/boot/EFI");
        let list = |p: &str| -> Vec<String> {
            fs::read_dir(p)
                .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
                .unwrap_or_default()
        };
        let mut dirs: Vec<String> =
            list(&efi).into_iter().filter(|d| Path::new(&format!("{efi}/{d}")).is_dir()).collect();
        dirs.sort();
        let mut out = Vec::new();
        for d in dirs {
            let low = d.to_lowercase();
            if low == "boot" || low == "wired" {
                continue;
            }
            // (path relative to the vendor dir, lowercase file name)
            let mut files: Vec<(String, String)> = Vec::new();
            for sub in ["", "Boot", "boot"] {
                let p = if sub.is_empty() { format!("{efi}/{d}") } else { format!("{efi}/{d}/{sub}") };
                for f in list(&p) {
                    if f.to_lowercase().ends_with(".efi") {
                        let rel = if sub.is_empty() { f.clone() } else { format!("{sub}/{f}") };
                        files.push((rel, f.to_lowercase()));
                    }
                }
            }
            let preferred = ["shimx64.efi", "grubx64.efi", "bootmgfw.efi", "systemd-bootx64.efi", "bootx64.efi"];
            let helpers = ["mmx64.efi", "fbx64.efi", "mmia32.efi", "bootmgr.efi", "memtest.efi"];
            let pick = preferred
                .iter()
                .find_map(|want| files.iter().find(|(_, n)| n == want))
                .or_else(|| files.iter().find(|(_, n)| !helpers.contains(&n.as_str())));
            let Some((rel, _)) = pick else { continue };
            let label = match low.as_str() {
                "ubuntu" => "Ubuntu-based system (EFI/ubuntu)".to_string(),
                "zorin" => "Zorin OS".to_string(),
                "microsoft" => "Windows Boot Manager".to_string(),
                _ => format!("Other system (EFI/{d})"),
            };
            out.push((label, format!("/EFI/{d}/{rel}")));
        }
        out
    }

    /// Arch's base and what this machine needs, into /mnt with the live system's pacman (like
    /// pacstrap), then the new system's own keyring.
    fn bootstrap(&self) -> R {
        let cfg = self.cfg;
        for dir in ["/var/lib/pacman", "/var/cache/pacman/pkg", "/var/log", "/etc/pacman.d"] {
            fs::create_dir_all(format!("{TARGET}{dir}")).map_err(|e| format!("mkdir {dir}: {e}"))?;
        }
        self.log(format!("  mirror: {}", mirror_server(&cfg.mirror)));
        fs::write(INSTALL_CONF, install_conf(&cfg.mirror, cfg.steam)).map_err(|e| format!("{INSTALL_CONF}: {e}"))?;

        let mut pkgs: Vec<String> = ["base", "dracut", "sudo", "wired-keyring"].map(String::from).to_vec();
        // crisper console font (same 8x16 cell size as the default), and the login greeting
        pkgs.extend(["terminus-font".into(), "fastfetch".into()]);
        // Wi-Fi's regulatory database: cfg80211 loads it, with or without NetworkManager
        pkgs.push("wireless-regdb".into());
        // firmware for this machine's GPU, Wi-Fi and network chips, plus CPU microcode
        for p in hw::firmware_packages() {
            self.log(format!("  firmware: {p}"));
            pkgs.push(p.into());
        }
        // what the root filesystem needs in the initramfs and for snapshots
        if cfg.encrypt.is_some() {
            pkgs.push("cryptsetup".into());
        }
        if cfg.fs == Fs::Btrfs {
            pkgs.push("btrfs-progs".into());
        }
        // Wi-Fi without NetworkManager: the `wifi` command and wired-wifi@ (both in wired-base)
        if !cfg.desktop.network_manager() {
            pkgs.push("wpa_supplicant".into());
        }
        pkgs.extend(cfg.extra_packages());
        self.pacman("-Sy", &pkgs)?;

        // pacman-key is a bash script, so it runs in the new system, not in the live one
        self.log("  the new system's pacman keyring: Arch's keys and Wired's");
        self.chroot(&["pacman-key", "--init"])?;
        self.chroot(&["pacman-key", "--populate", "archlinux", "wired"])?;
        // the key generation started a gpg-agent inside /mnt: it would keep /mnt from unmounting
        self.stop_gpg_agent();
        self.write("/etc/pacman.d/mirrorlist", &target_mirrorlist(&cfg.mirror))
    }

    /// Best effort: gpg's daemons for the new system's keyring, if any are running.
    fn stop_gpg_agent(&self) {
        if self.exists("/usr/bin/gpgconf") && self.exists("/proc/self") {
            let _ = Command::new("chroot")
                .args([TARGET, "gpgconf", "--homedir", "/etc/pacman.d/gnupg", "--kill", "all"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    /// pacman on the new system: the install's settings and the live keyring, the packages
    /// cached in /mnt (not in the live system's RAM). `op`: -Sy for the first run, then -S.
    fn pacman(&self, op: &str, pkgs: &[String]) -> R {
        let cache = format!("{TARGET}/var/cache/pacman/pkg");
        let mut args = vec![
            "--root", TARGET, "--config", INSTALL_CONF, "--gpgdir", LIVE_GPGDIR, "--cachedir", &cache,
            "--noconfirm", "--noprogressbar", "--needed", op,
        ];
        args.extend(pkgs.iter().map(String::as_str));
        // untranslated, for the progress parser
        self.run_inner("pacman", &args, None, &[("LC_ALL", "C")], false, true).map(|_| ()).map_err(|e| {
            if e.contains("PGP signature") || e.contains("unknown trust") || e.contains("invalid or corrupted package") {
                format!("{e}. This ISO's keyring may be older than a package's signing key: try a newer Wired ISO")
            } else {
                e
            }
        })
    }

    /// The graphical environment: one more pacman run, so a failure here is easy to tell apart.
    fn install_desktop(&self) -> R {
        let d = self.cfg.desktop;
        if !d.graphical() {
            self.log("  no desktop chosen: console-only system");
            return Ok(());
        }
        let mut pkgs: Vec<String> = d.packages().into_iter().map(String::from).collect();
        // Vulkan for the other GPUs (RADV is always in)
        if hw::intel_gpu() {
            pkgs.push("vulkan-intel".into());
        }
        if hw::nvidia_gpu() {
            pkgs.push("vulkan-nouveau".into());
        }
        self.log(format!("  {} ({} packages + dependencies, this is the big download)", d.label(), pkgs.len()));
        self.pacman("-S", &pkgs)
    }

    /// Steam from [multilib], with the 32-bit graphics drivers in the same run: steam needs a
    /// lib32-vulkan-driver, and this way it's the one for this GPU.
    fn install_steam(&self) -> R {
        self.log("  Steam: from Arch's [multilib] repository, with 32-bit graphics drivers");
        let mut pkgs: Vec<String> = ["steam", "lib32-mesa", "lib32-vulkan-radeon"].map(String::from).to_vec();
        if hw::intel_gpu() {
            pkgs.push("lib32-vulkan-intel".into());
        }
        if hw::nvidia_gpu() {
            pkgs.push("lib32-vulkan-nouveau".into());
        }
        self.pacman("-S", &pkgs)
    }

    /// linux-wired + wired-base from the ISO's [wired] repo, the new system's pacman.conf, boot
    /// settings, then a first wired-kernel run.
    fn install_kernel(&self, parts: &Parts, root_uuid: &str, luks_uuid: Option<&str>) -> R {
        let cfg = self.cfg;
        // what the root filesystem needs: dracut modules, and the kernel command line (root= stays
        // PARTUUID unless the filesystem is inside LUKS)
        let mut modules = Vec::new();
        let mut root_opts = Vec::new();
        if let Some(u) = luks_uuid {
            modules.push("crypt");
            // the passphrase prompt in the initramfs uses /etc/vconsole.conf's keymap (configure())
            root_opts.push(format!("rd.luks.uuid={u}"));
        }
        if cfg.fs == Fs::Btrfs {
            modules.push("btrfs");
            root_opts.push("rootflags=subvol=@".into());
        }
        if !modules.is_empty() {
            self.write(
                "/etc/dracut.conf.d/20-wired-root.conf",
                &format!(
                    "# written by wired-install: what the root filesystem needs in the initramfs\nadd_dracutmodules+=\" {} \"\n",
                    modules.join(" ")
                ),
            )?;
        }
        let root = if luks_uuid.is_some() { format!("ROOT=UUID={root_uuid}\n") } else { String::new() };
        // installed first: the package hook finds no settings yet and leaves the boot menu alone
        self.pacman("-S", &["linux-wired".to_string(), "wired-base".to_string()])?;
        // Arch's pacman.conf, replaced now that wired-base's wired-mirrorlist (its [wired]) is in
        self.write("/etc/pacman.conf", &target_pacman_conf(cfg.steam))?;

        let (dir, conf, timeout) = if cfg.mode == Mode::Erase {
            ("/boot", "/boot/limine/limine.conf", 3)
        } else {
            ("/boot/EFI/wired", "/boot/EFI/wired/limine.conf", 5)
        };
        self.write(
            "/etc/wired-boot.conf",
            &format!(
                "# Wired Linux boot settings, read by wired-kernel (run it after editing this file)\n\
                 ESP=/boot\n\
                 KERNEL_DIR={dir}\n\
                 LIMINE_CONF={conf}\n\
                 ROOT_PARTUUID={}\n\
                 {root}\
                 ROOT_OPTS=\"{}\"\n\
                 CMDLINE=\"{}\"\n\
                 TIMEOUT={timeout}\n",
                parts.root_partuuid,
                root_opts.join(" "),
                cfg.kernel_params.trim().replace('"', "")
            ),
        )?;
        self.chroot(&["wired-kernel", "update"])
    }

    fn bootloader(&self, disk: &Disk, parts: &Parts) -> R {
        let cfg = self.cfg;
        let boot = format!("{TARGET}/boot");
        if cfg.boot.uefi() {
            self.copy(&format!("{WIRED_LIB}/limine/BOOTX64.EFI"), &format!("{boot}/EFI/BOOT/BOOTX64.EFI"), 0o644)?;
        }
        if cfg.boot.bios() {
            self.copy(
                &format!("{WIRED_LIB}/limine/limine-bios.sys"),
                &format!("{boot}/limine/limine-bios.sys"),
                0o644,
            )?;
        }
        if let (true, Some(idx)) = (cfg.boot.bios(), parts.bios_index) {
            self.sh("sync", &[])?;
            self.sh("/usr/sbin/limine", &["bios-install", &disk.path, &idx.to_string()])?;
        }
        Ok(())
    }

    fn configure(&self, root_uuid: &str, esp_uuid: &str, swap_uuid: Option<&str>) -> R {
        let cfg = self.cfg;
        let host = &cfg.hostname;
        self.write("/etc/hostname", &format!("{host}\n"))?;
        self.write("/etc/hosts", &format!("127.0.0.1 localhost\n127.0.1.1 {host}\n::1 localhost\n"))?;
        // the login banner (/etc/issue) comes from wired-setup.service at every boot

        // fstab
        let mut fstab = String::from(
            "# /etc/fstab — written by wired-install\n\
             # <device>                                  <mount>  <type>  <options>              <dump> <pass>\n",
        );
        match cfg.fs {
            Fs::Ext4 => fstab += &format!("UUID={root_uuid:<40}  /        ext4    defaults               0      1\n"),
            Fs::Btrfs => {
                for (sv, dir) in [("@", "/"), ("@home", "/home"), ("@snapshots", "/.snapshots"), ("@swap", "/swap")] {
                    if sv == "@swap" && cfg.swap != Swap::File {
                        continue;
                    }
                    fstab += &format!("UUID={root_uuid:<40}  {dir:<8} btrfs   {:<22} 0      0\n", btrfs_opts(sv));
                }
            }
        }
        fstab += &format!("UUID={esp_uuid:<40}  /boot    vfat    defaults,umask=0077    0      2\n");
        if let Some(s) = swap_uuid {
            fstab += &format!("UUID={s:<40}  none     swap    sw                     0      0\n");
        }
        match (cfg.swap, cfg.fs) {
            (Swap::File, Fs::Ext4) => fstab += &format!("{:<45}  none     swap    sw                     0      0\n", "/swapfile"),
            (Swap::File, Fs::Btrfs) => fstab += &format!("{:<45}  none     swap    sw                     0      0\n", "/swap/swapfile"),
            _ => {}
        }
        fstab += "tmpfs                                       /tmp     tmpfs   defaults,nosuid,nodev  0      0\n";
        self.write("/etc/fstab", &fstab)?;

        // timezone: symlink into the new system's tzdata, or copy ours if it has none
        let lt = format!("{TARGET}/etc/localtime");
        let _ = fs::remove_file(&lt);
        if self.exists(&format!("/usr/share/zoneinfo/{}", cfg.timezone)) {
            self.log(format!("  link /etc/localtime -> /usr/share/zoneinfo/{}", cfg.timezone));
            symlink(format!("/usr/share/zoneinfo/{}", cfg.timezone), &lt).map_err(|e| e.to_string())?;
        } else {
            self.copy(&format!("{ZONEINFO_DIR}/{}", cfg.timezone), &lt, 0o644)?;
        }

        // console keymap and font (also what the LUKS passphrase prompt in the initramfs uses)
        self.write("/etc/vconsole.conf", &format!("KEYMAP={}\nFONT={}\n", kbd_keymap(&cfg.keymap), hw::console_font()))?;

        // locale: enabled in /etc/locale.gen, then generated
        self.write("/etc/locale.conf", &format!("LANG={}\nLC_COLLATE=C\n", cfg.locale))?;
        let gen_path = format!("{TARGET}/etc/locale.gen");
        let text = fs::read_to_string(&gen_path).map_err(|e| format!("/etc/locale.gen: {e}"))?;
        match enable_locale(&text, &cfg.locale) {
            Some(new) => {
                self.log(format!("  enable {} in /etc/locale.gen", cfg.locale));
                fs::write(&gen_path, new).map_err(|e| format!("/etc/locale.gen: {e}"))?;
                self.chroot(&["locale-gen"])?;
            }
            None if cfg.locale == "C.UTF-8" => self.log("  C.UTF-8 is built into glibc, nothing to generate"),
            None => return Err(format!("{} isn't in the new system's /etc/locale.gen", cfg.locale)),
        }

        // the network: full desktops bring NetworkManager (enabled in desktop_setup); the rest get
        // systemd-networkd (DHCP on every cable and Wi-Fi interface, from wired-base) and resolved
        if !cfg.desktop.network_manager() {
            self.enable(&["systemd-networkd.service", "systemd-resolved.service"])?;
            self.log("  link /etc/resolv.conf -> /run/systemd/resolve/stub-resolv.conf");
            let rc = format!("{TARGET}/etc/resolv.conf");
            let _ = fs::remove_file(&rc);
            symlink("/run/systemd/resolve/stub-resolv.conf", &rc).map_err(|e| format!("/etc/resolv.conf: {e}"))?;
        }
        // the clock (pacman checks signature dates; TLS checks certificates)
        self.enable(&["systemd-timesyncd.service"])?;

        // sudo for the wheel group
        if self.exists("/usr/bin/sudo") {
            self.write("/etc/sudoers.d/wheel", "%wheel ALL=(ALL:ALL) ALL\n")?;
            fs::set_permissions(format!("{TARGET}/etc/sudoers.d/wheel"), fs::Permissions::from_mode(0o440)).ok();
        }

        // everything else comes from wired-base; this file is per-machine
        self.write(
            "/etc/wired-release",
            &format!(
                "# This machine's Wired settings (the version is in /usr/lib/wired-release)\nDESKTOP=\"{}\"\n",
                if cfg.desktop.graphical() { cfg.desktop.label() } else { "" }
            ),
        )?;
        Ok(())
    }

    /// systemd units, enabled in the new system (systemctl works offline in a chroot). A unit
    /// that doesn't exist fails the install: every one named here comes from a package it has.
    fn enable(&self, units: &[&str]) -> R {
        let mut args = vec!["systemctl", "enable"];
        args.extend_from_slice(units);
        self.chroot(&args)
    }

    /// Services and config for the chosen desktop (the packages are already in).
    fn desktop_setup(&self) -> R {
        let d = self.cfg.desktop;
        if !d.graphical() {
            return Ok(());
        }
        self.log(format!("  setting up {}", d.label()));
        // PipeWire's user units are enabled by its own packages; logind and dbus are systemd's
        if d.network_manager() {
            self.enable(&["NetworkManager.service"])?;
        }
        // the desktops' Bluetooth panels talk to bluetoothd (it doesn't start without an adapter)
        self.enable(&["bluetooth.service"])?;

        match d {
            Desktop::Sway | Desktop::Labwc => {
                let (session, name) = if d == Desktop::Sway { ("sway", "Sway") } else { ("labwc", "labwc") };
                // greetd's own user is `greeter`, and it takes tty1 over from getty
                self.write(
                    "/etc/greetd/config.toml",
                    &format!(
                        "# greetd — written by wired-install. tuigreet asks for user + password,\n\
                         # then starts {name}.\n\
                         [terminal]\n\
                         vt = 1\n\
                         \n\
                         [default_session]\n\
                         command = \"tuigreet --time --asterisks --greeting 'Wired Linux' --cmd {session}\"\n\
                         user = \"greeter\"\n"
                    ),
                )?;
                if d == Desktop::Sway {
                    // /etc/sway/config ends with: include /etc/sway/config.d/*
                    self.write(
                        "/etc/sway/config.d/60-wired.conf",
                        "# Wired Linux: notifications, wallpaper\n\
                         exec mako\n\
                         output * bg /usr/share/backgrounds/wired/field.svg fill #141210\n",
                    )?;
                } else {
                    // system-wide fallback; a ~/.config/labwc/autostart replaces it
                    self.write(
                        "/etc/xdg/labwc/autostart",
                        "# Wired Linux: notifications, wallpaper\n\
                         mako >/dev/null 2>&1 &\n\
                         swaybg -i /usr/share/backgrounds/wired/field.svg -m fill -c '#141210' >/dev/null 2>&1 &\n",
                    )?;
                }
            }
            Desktop::Plasma => {
                self.write(
                    "/etc/sddm.conf.d/10-wired.conf",
                    "[General]\n\
                     DisplayServer=wayland\n\
                     GreeterEnvironment=QT_WAYLAND_SHELL_INTEGRATION=layer-shell\n\
                     \n\
                     [Wayland]\n\
                     CompositorCommand=kwin_wayland --drm --no-lockscreen --no-global-shortcuts --locale1\n\
                     \n\
                     [Theme]\n\
                     Current=breeze\n",
                )?;
            }
            // GNOME's schemas and dconf are compiled by glib2's and dconf's pacman hooks
            _ => {}
        }
        if let Some(dm) = d.display_manager() {
            self.enable(&[&format!("{dm}.service")])?;
        }
        Ok(())
    }

    /// What comes with wired-base: the console palette and banner, and zram swap, which
    /// wired-base turns on everywhere unless the install asked for other swap.
    fn wired_services(&self) -> R {
        self.enable(&["wired-setup.service"])?;
        if self.cfg.swap != Swap::Zram {
            // zram-generator's documented way to switch off a vendor config file
            let off = "/etc/systemd/zram-generator.conf.d/10-wired.conf";
            self.log(format!("  zram off ({} swap): link {off} -> /dev/null", self.cfg.swap.key()));
            fs::create_dir_all(format!("{TARGET}/etc/systemd/zram-generator.conf.d")).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(format!("{TARGET}{off}"));
            symlink("/dev/null", format!("{TARGET}{off}")).map_err(|e| format!("{off}: {e}"))?;
        }
        Ok(())
    }

    /// Wi-Fi networks saved in the live system (the `wifi` command) go to the new system:
    /// wpa_supplicant's file without NetworkManager (wired-base's udev rule starts wired-wifi@
    /// on every Wi-Fi interface when the file exists), NetworkManager connections with it.
    fn wifi_networks(&self) -> R {
        let live = "/etc/wpa_supplicant/wpa_supplicant.conf";
        let Ok(text) = fs::read_to_string(live) else { return Ok(()) };
        let nets = parse_wpa_networks(&text);
        if nets.is_empty() {
            return Ok(());
        }
        if !self.cfg.desktop.network_manager() {
            self.log(format!("  Wi-Fi: {} saved network(s) -> /etc/wpa_supplicant/wpa_supplicant.conf", nets.len()));
            self.write("/etc/wpa_supplicant/wpa_supplicant.conf", &text)?;
            return fs::set_permissions(format!("{TARGET}/etc/wpa_supplicant/wpa_supplicant.conf"), fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string());
        }
        for n in &nets {
            let file: String = n.ssid.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
            let path = format!("/etc/NetworkManager/system-connections/{file}.nmconnection");
            let mut kf = format!(
                "[connection]\nid={0}\nuuid={1}\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={0}\n\n",
                n.ssid,
                uuid::Uuid::new_v4()
            );
            if let Some(psk) = &n.psk {
                kf += &format!("[wifi-security]\nkey-mgmt=wpa-psk\npsk={psk}\n\n");
            }
            kf += "[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n";
            self.log(format!("  Wi-Fi: \"{}\" -> NetworkManager", n.ssid));
            self.write(&path, &kf)?;
            fs::set_permissions(format!("{TARGET}{path}"), fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// A one-shot systemd unit for automated tests: on the first boot it waits for the boot to
    /// finish and for the network, checks no unit failed and the expected ones run, prints the
    /// result to the serial port ("WIRED-SELFTEST: PASS" or "FAIL <what>"), disables itself and
    /// powers off.
    fn selftest(&self) -> R {
        let cfg = self.cfg;
        self.log("  selftest: the first boot reports on the serial port and powers off");
        self.write("/etc/wired-selftest/run", SELFTEST_RUN)?;
        fs::set_permissions(format!("{TARGET}/etc/wired-selftest/run"), fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        // Type=exec: the boot doesn't wait for it, so `systemctl is-system-running --wait` in it
        // can (no After=multi-user.target: the target already orders itself after its wants)
        self.write(
            "/etc/systemd/system/wired-selftest.service",
            "[Unit]\n\
             Description=Wired Linux self-test (automated tests: reports on ttyS0, then powers off)\n\
             \n\
             [Service]\n\
             Type=exec\n\
             ExecStart=/etc/wired-selftest/run\n\
             \n\
             [Install]\n\
             WantedBy=multi-user.target\n",
        )?;
        // what this install should have: the self-test checks it
        let mut units = vec!["wired-setup.service", "systemd-timesyncd.service"];
        if cfg.desktop.network_manager() {
            units.push("NetworkManager.service");
        } else {
            units.extend(["systemd-networkd.service", "systemd-resolved.service"]);
        }
        if cfg.desktop.graphical() {
            units.push("display-manager.service");
        }
        self.write(
            "/etc/wired-selftest/expect",
            &format!(
                "FS={}\nLUKS={}\nSWAP={}\nSTEAM={}\nDESKTOP=\"{}\"\nUNITS=\"{}\"\n",
                cfg.fs.label(),
                u8::from(cfg.encrypt.is_some()),
                cfg.swap.key(),
                u8::from(cfg.steam),
                if cfg.desktop.graphical() { cfg.desktop.label() } else { "" },
                units.join(" ")
            ),
        )?;
        self.enable(&["wired-selftest.service"])
    }

    fn users(&self) -> R {
        let cfg = self.cfg;
        let root_pw = cfg.root_password.as_deref().ok_or("no root password")?;
        let days = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0);

        let root_hash = self.hash(root_pw)?;
        self.set_shadow("root", &root_hash, days)?;

        let Some(u) = &cfg.user else { return Ok(()) };

        let passwd = fs::read_to_string(format!("{TARGET}/etc/passwd")).map_err(|e| format!("/etc/passwd: {e}"))?;
        if passwd.lines().any(|l| l.split(':').next() == Some(u.name.as_str())) {
            return Err(format!("user '{}' already exists in the new system", u.name));
        }
        // its own group, home from /etc/skel, and sudo through wheel; logind gives the seat's
        // user the audio, video and input devices, so no other groups
        self.chroot(&["useradd", "--create-home", "--user-group", "--groups", "wheel", "--shell", "/bin/bash", &u.name])?;
        let hash = self.hash(&u.password)?;
        self.set_shadow(&u.name, &hash, days)
    }

    /// SHA-512 crypt hash, made by the live system's BusyBox (password via stdin).
    fn hash(&self, pw: &str) -> R<String> {
        let out = self.run_cmd("mkpasswd", &["-m", "sha512"], Some(&format!("{pw}\n")), &[])?;
        // BusyBox may print a "Password:" prompt before the hash
        out.split_whitespace()
            .find(|t| t.starts_with("$6$"))
            .map(String::from)
            .ok_or_else(|| "mkpasswd didn't produce a SHA-512 hash".into())
    }

    fn set_shadow(&self, user: &str, hash: &str, days: u64) -> R {
        let path = format!("{TARGET}/etc/shadow");
        let text = fs::read_to_string(&path).unwrap_or_default();
        let mut found = false;
        let mut lines: Vec<String> = text
            .lines()
            .map(|l| {
                let mut f: Vec<&str> = l.split(':').collect();
                if f.first() == Some(&user) && f.len() >= 2 {
                    found = true;
                    f[1] = hash;
                    if f.len() > 2 {
                        let d = days.to_string();
                        return f.iter().enumerate().map(|(i, v)| if i == 2 { d.as_str() } else { v }).collect::<Vec<_>>().join(":");
                    }
                    f.join(":")
                } else {
                    l.to_string()
                }
            })
            .collect();
        if !found {
            lines.push(format!("{user}:{hash}:{days}:0:99999:7:::"));
        }
        self.log(format!("  set password for {user}"));
        fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())
    }

    /// /proc, /sys, /dev and /run in the new system, as pacstrap mounts them.
    fn mount_pseudo(&self) -> R {
        for (fs_type, dir, opts) in [
            ("proc", "proc", ""),
            ("sysfs", "sys", ""),
            ("devtmpfs", "dev", ""),
            ("devpts", "dev/pts", "gid=5,mode=620"),
            ("tmpfs", "dev/shm", "mode=1777"),
            ("tmpfs", "run", "mode=0755"),
        ] {
            let target = format!("{TARGET}/{dir}");
            fs::create_dir_all(&target).ok();
            if opts.is_empty() {
                self.sh("mount", &["-t", fs_type, fs_type, &target])?;
            } else {
                self.sh("mount", &["-t", fs_type, "-o", opts, fs_type, &target])?;
            }
            if dir == "dev" {
                // what systemd makes in /dev, and bash's <(...) needs: pacman-key and dracut
                // use it. A devtmpfs isn't born with them
                for (link, to) in [("fd", "/proc/self/fd"), ("stdin", "/proc/self/fd/0"), ("stdout", "/proc/self/fd/1"), ("stderr", "/proc/self/fd/2")] {
                    let at = format!("{target}/{link}");
                    if fs::symlink_metadata(&at).is_err() {
                        symlink(to, &at).map_err(|e| format!("{at}: {e}"))?;
                    }
                }
            }
        }
        Ok(())
    }

    fn umount_pseudo(&self) {
        self.stop_gpg_agent();
        for dir in ["run", "dev/shm", "dev/pts", "dev", "sys", "proc"] {
            let _ = Command::new("umount").arg(format!("{TARGET}/{dir}")).stderr(Stdio::null()).status();
        }
    }
}

/// Reads a pipe and sends every line (split on \n and \r) to the log; returns all of it.
fn stream_lines(pipe: impl Read, tx: &Sender<Msg>, log: bool, track: bool) -> String {
    let mut all = String::new();
    let mut progress = PacmanProgress::default();
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        // read until \n, then also split on \r
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let chunk = String::from_utf8_lossy(&buf).to_string();
                all.push_str(&chunk);
                if !log {
                    continue;
                }
                for part in chunk.split(['\r', '\n']) {
                    if track && progress.feed(part) {
                        let _ = tx.send(Msg::Progress(progress.ratio(), progress.label()));
                    }
                    if !part.trim().is_empty() {
                        let _ = tx.send(Msg::Log(format!("  {}", part.trim_end())));
                    }
                }
            }
        }
    }
    all
}

/// How far one pacman run is, from its output without a progress bar (stdout isn't a terminal):
/// "Packages (N) ...", then " name-ver-arch downloading..." as each download starts, "checking
/// keyring..." once they're all in, "installing name..." per package, and "(i/n) hook" lines
/// after ":: Running post-transaction hooks...".
#[derive(Default)]
struct PacmanProgress {
    total: usize,
    downloading: usize,
    /// every package is downloaded (or was cached)
    fetched: bool,
    installed: usize,
    post_hooks: bool,
    hook: (usize, usize),
}

impl PacmanProgress {
    fn feed(&mut self, line: &str) -> bool {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Packages (") {
            return match rest.split(')').next().and_then(|n| n.parse().ok()) {
                Some(n) => {
                    self.total = n;
                    true
                }
                None => false,
            };
        }
        // the database downloads come before the package list: not counted
        if self.total == 0 {
            return false;
        }
        if line.ends_with(" downloading...") {
            self.downloading += 1;
        } else if line == "checking keyring..." {
            self.fetched = true;
        } else if ["installing ", "upgrading ", "reinstalling ", "downgrading "].iter().any(|p| line.starts_with(p))
            && line.ends_with("...")
        {
            self.fetched = true;
            self.installed += 1;
        } else if line == ":: Running post-transaction hooks..." {
            self.post_hooks = true;
        } else if let Some(h) = hook_counter(line).filter(|_| self.post_hooks) {
            self.hook = h;
        } else {
            return false;
        }
        true
    }

    fn ratio(&self) -> f64 {
        let part = |done: usize, of: usize| if of == 0 { 1.0 } else { (done as f64 / of as f64).min(1.0) };
        // a download is counted when it starts (up to 5 run at once): it isn't done until the
        // keyring check
        let dl = if self.fetched { 1.0 } else { part(self.downloading, self.total) * 0.95 };
        let hooks = if self.post_hooks { part(self.hook.0, self.hook.1) } else { 0.0 };
        0.6 * dl + 0.3 * part(self.installed, self.total) + 0.1 * hooks
    }

    fn label(&self) -> String {
        if !self.fetched {
            format!("downloading {}/{} packages", self.downloading.min(self.total), self.total)
        } else if !self.post_hooks {
            format!("installing {}/{} packages", self.installed, self.total)
        } else {
            format!("finishing ({}/{})", self.hook.0, self.hook.1)
        }
    }
}

/// "( 3/12) Creating system user accounts..." -> (3, 12)
fn hook_counter(line: &str) -> Option<(usize, usize)> {
    let (count, _) = line.strip_prefix('(')?.split_once(')')?;
    let (i, n) = count.split_once('/')?;
    Some((i.trim().parse().ok()?, n.trim().parse().ok()?))
}

/// The last "error: ..." line of a command's stderr (pacman's, cryptsetup's...).
fn last_error(stderr: &str) -> Option<String> {
    stderr.lines().rev().find_map(|l| l.trim().strip_prefix("error: ").map(|e| e.trim().to_string())).filter(|e| !e.is_empty())
}

/// pacman's settings while installing: Arch's repositories from the chosen mirror ([multilib]
/// for Steam), then the ISO's own [wired] repository. Microcode goes in the initramfs (dracut),
/// so its /boot images, which would land on the EFI partition, are left out.
fn install_conf(mirror: &str, multilib: bool) -> String {
    let server = mirror_server(mirror);
    let mut c = String::from(
        "# wired-install: pacman's settings for the install (the new system has its own)\n\
         [options]\n\
         Architecture = auto\n\
         CheckSpace\n\
         ParallelDownloads = 5\n\
         SigLevel = Required DatabaseOptional\n\
         LocalFileSigLevel = Optional\n\
         NoExtract = boot/amd-ucode.img boot/intel-ucode.img\n\n",
    );
    let mut repos = vec!["core", "extra"];
    if multilib {
        repos.push("multilib");
    }
    for repo in repos {
        c += &format!("[{repo}]\nServer = {server}\n\n");
    }
    c += &format!("[wired]\nServer = file://{WIRED_REPO}\n");
    c
}

/// The new system's /etc/pacman.d/mirrorlist: the mirror picked, then Arch's GeoDNS one as the
/// fallback (pacman tries them in order).
fn target_mirrorlist(mirror: &str) -> String {
    let mut m = String::from("# Arch Linux mirrors, picked in wired-install (tried in order). More: https://archlinux.org/mirrorlist/\n");
    let picked = mirror_server(mirror);
    let fallback = mirror_server(MIRRORS[0].0);
    m += &format!("Server = {picked}\n");
    if picked != fallback {
        m += &format!("Server = {fallback}\n");
    }
    m
}

/// The new system's /etc/pacman.conf: Wired's template, with [multilib] for Steam.
fn target_pacman_conf(multilib: bool) -> String {
    if multilib {
        PACMAN_CONF.replacen("[wired]", "[multilib]\nInclude = /etc/pacman.d/mirrorlist\n\n[wired]", 1)
    } else {
        PACMAN_CONF.to_string()
    }
}

/// /etc/locale.gen with `locale` uncommented, or None if it isn't listed.
fn enable_locale(text: &str, locale: &str) -> Option<String> {
    let want = format!("#{locale} ");
    let mut found = false;
    let lines: Vec<&str> = text
        .lines()
        .map(|l| {
            if !found && l.starts_with(&want) {
                found = true;
                &l[1..]
            } else {
                l
            }
        })
        .collect();
    found.then(|| lines.join("\n") + "\n")
}

/// Can pacman sync `core` from this mirror? A throwaway database in /tmp, 30 s at most.
pub fn check_mirror(mirror: &str) -> Result<(), String> {
    let server = mirror_server(mirror);
    let host = server.split("://").nth(1).unwrap_or(&server).split('/').next().unwrap_or(&server).to_string();
    let dir = "/tmp/wired-netcheck";
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(format!("{dir}/db")).map_err(|e| format!("{dir}: {e}"))?;
    let conf = format!("{dir}/pacman.conf");
    fs::write(&conf, format!("[options]\nArchitecture = auto\nSigLevel = Never\n\n[core]\nServer = {server}\n"))
        .map_err(|e| format!("{conf}: {e}"))?;
    let mut child = Command::new("pacman")
        .args(["--config", &conf, "--dbpath", &format!("{dir}/db"), "--logfile", &format!("{dir}/pacman.log")])
        .args(["--noprogressbar", "-Sy"])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't run pacman: {e}"))?;
    let mut stderr = child.stderr.take().unwrap();
    let reader = thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let mut waited = Duration::ZERO;
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break Some(st);
        }
        if waited >= Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(200));
        waited += Duration::from_millis(200);
    };
    let err = reader.join().unwrap_or_default();
    match status {
        None => Err(format!("{host} didn't answer in 30 seconds")),
        Some(st) if st.success() => Ok(()),
        Some(_) => Err(mirror_error(&host, &err)),
    }
}

/// What a failed `pacman -Sy` against a mirror means, from its stderr:
/// "error: failed retrieving file 'core.db' from HOST : WHY".
fn mirror_error(host: &str, stderr: &str) -> String {
    let why = stderr.lines().find_map(|l| l.split_once("failed retrieving file").and_then(|(_, r)| r.split_once(" : ")).map(|(_, w)| w.trim()));
    match why {
        Some(w) if w.contains("returned error: 404") => {
            format!("{host} answered, but it has no core.db: is it an Arch Linux mirror?")
        }
        Some(w) => format!("can't reach {host}: {w}"),
        None => match last_error(stderr) {
            Some(e) => format!("can't reach {host}: {e}"),
            None => format!("can't reach {host}"),
        },
    }
}

pub fn has_default_route() -> bool {
    fs::read_to_string("/proc/net/route")
        .map(|t| t.lines().skip(1).any(|l| l.split_whitespace().nth(1) == Some("00000000")))
        .unwrap_or(false)
        || fs::read_to_string("/proc/net/ipv6_route")
            .map(|t| t.lines().any(|l| l.starts_with("00000000000000000000000000000000 00") && !l.trim_end().ends_with(" lo")))
            .unwrap_or(false)
}

/// Btrfs mount options of a subvolume (the swap file's gets no compression).
fn btrfs_opts(subvol: &str) -> String {
    if subvol == "@swap" { "subvol=@swap,noatime".into() } else { format!("subvol={subvol},compress=zstd:1,noatime") }
}

/// A network from wpa_supplicant.conf: its name and WPA passphrase (or 64-hex key).
#[derive(Debug, PartialEq)]
pub struct WifiNet {
    pub ssid: String,
    pub psk: Option<String>,
}

/// The `network={...}` blocks of a wpa_supplicant.conf with a quoted ssid (what `wifi` writes).
pub fn parse_wpa_networks(text: &str) -> Vec<WifiNet> {
    let mut out = Vec::new();
    let mut cur: Option<(Option<String>, Option<String>)> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("network=") {
            cur = Some((None, None));
        } else if line == "}" {
            if let Some((Some(ssid), psk)) = cur.take() {
                out.push(WifiNet { ssid, psk });
            }
            cur = None;
        } else if let Some((ssid, psk)) = cur.as_mut() {
            if let Some(v) = line.strip_prefix("ssid=") {
                *ssid = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).map(String::from);
            } else if let Some(v) = line.strip_prefix("psk=") {
                *psk = Some(v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v).to_string());
            }
        }
    }
    out
}

struct Parts {
    bios_index: Option<u32>,
    esp: String,
    /// shared modes: the existing ESP (for the firmware boot entry)
    esp_part: Option<PartInfo>,
    swap: Option<String>,
    root: String,
    root_partuuid: String,
}

fn read_at(dev: &str, off: u64, len: usize) -> R<Vec<u8>> {
    let mut f = fs::File::open(dev).map_err(|e| format!("{dev}: {e}"))?;
    f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; len];
    f.read_exact(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

fn free_bytes(path: &str) -> u64 {
    let Ok(c) = std::ffi::CString::new(path) else { return 0 };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return 0;
    }
    st.f_bavail as u64 * st.f_frsize as u64
}

fn udev_settle() {
    let _ = Command::new("udevadm")
        .args(["settle", "--timeout=30"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// FAT32 volume serial (offset 0x43) as shown by blkid: "ABCD-1234"
fn vfat_serial(dev: &str) -> R<String> {
    let b = read_at(dev, 0x43, 4)?;
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(format!("{:04X}-{:04X}", n >> 16, n & 0xffff))
}

/// Swap UUID lives at offset 1036 of the swap header.
fn swap_uuid(dev: &str) -> R<String> {
    let b = read_at(dev, 1036, 16)?;
    if b.iter().all(|&x| x == 0) {
        return Err("mkswap didn't write a UUID".into());
    }
    Ok(uuid::Uuid::from_slice(&b).map_err(|e| e.to_string())?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpa_networks() {
        let text = "ctrl_interface=/run/wpa_supplicant\nupdate_config=1\n\nnetwork={\n\tssid=\"Home Net\"\n\tpsk=\"pa ss#word\"\n\tkey_mgmt=WPA-PSK WPA-PSK-SHA256 SAE\n}\nnetwork={\n\tssid=\"cafe\"\n\tkey_mgmt=NONE\n}\nnetwork={\n\tssid=\"hex\"\n\tpsk=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n}\n";
        let n = parse_wpa_networks(text);
        assert_eq!(n.len(), 3);
        assert_eq!(n[0], WifiNet { ssid: "Home Net".into(), psk: Some("pa ss#word".into()) });
        assert_eq!(n[1], WifiNet { ssid: "cafe".into(), psk: None });
        assert_eq!(n[2].psk.as_deref().map(str::len), Some(64));
    }

    #[test]
    fn plan_and_problems() {
        let mut c = Config { root_password: Some("x".into()), ..Config::default() };
        c.encrypt = Some("12345678".into());
        c.swap = Swap::Partition;
        assert!(c.problems().iter().any(|p| p.contains("wouldn't be encrypted")));
        c.swap = Swap::Zram;
        c.fs = Fs::Btrfs;
        assert_eq!(c.root_fs_label(), "LUKS+btrfs");
        assert!(!c.plan().iter().any(|p| p.label == "Swap"));
        c.steam = true;
        c.desktop = Desktop::None;
        assert!(c.problems().iter().any(|p| p.contains("Steam")));
        assert_eq!(btrfs_opts("@home"), "subvol=@home,compress=zstd:1,noatime");
    }

    /// A real `pacman -r ROOT -Sy --noconfirm --noprogressbar iana-etc tzdata` (pacman 7.1, its
    /// stdout not a terminal), then a hook run like the ones in a real install.
    #[test]
    fn pacman_progress() {
        let out = ":: Synchronizing package databases...\n core downloading...\n extra downloading...\nresolving dependencies...\nlooking for conflicting packages...\n\nPackages (2) iana-etc-20260617-1  tzdata-2026f-1\n\nTotal Download Size:   0.69 MiB\nTotal Installed Size:  5.68 MiB\n\n:: Proceed with installation? [Y/n] \n:: Retrieving packages...\n iana-etc-20260617-1-any downloading...\n";
        let mut p = PacmanProgress::default();
        for l in out.lines() {
            p.feed(l);
        }
        assert_eq!((p.total, p.downloading, p.fetched), (2, 1, false));
        assert_eq!(p.label(), "downloading 1/2 packages");
        assert!((p.ratio() - 0.6 * 0.5 * 0.95).abs() < 1e-9);
        for l in [" tzdata-2026f-1-x86_64 downloading...", "checking keyring...", "checking package integrity..."] {
            p.feed(l);
        }
        assert_eq!(p.label(), "installing 0/2 packages");
        assert!((p.ratio() - 0.6).abs() < 1e-9);
        for l in ["loading package files...", "checking for file conflicts...", ":: Processing package changes...", "installing iana-etc..."] {
            p.feed(l);
        }
        assert_eq!(p.label(), "installing 1/2 packages");
        for l in ["installing tzdata...", "Optional dependencies for tzdata", "    bash: for tzselect", ":: Running post-transaction hooks...", "( 1/10) Arming ConditionNeedsUpdate..."] {
            p.feed(l);
        }
        assert_eq!(p.label(), "finishing (1/10)");
        p.feed("(10/10) Updating the info directory file...");
        assert!((p.ratio() - 1.0).abs() < 1e-9);
        assert!(!p.feed("error: command failed to execute correctly"));
    }

    /// Nothing to download (a reinstall): "checking keyring..." is the first sign of progress.
    #[test]
    fn pacman_progress_cached() {
        let out = "warning: iana-etc-20260617-1 is up to date -- reinstalling\nresolving dependencies...\nlooking for conflicting packages...\n\nPackages (1) iana-etc-20260617-1\n\nTotal Installed Size:  4.02 MiB\nNet Upgrade Size:      0.00 MiB\n\n:: Proceed with installation? [Y/n] \nchecking keyring...\nchecking package integrity...\nloading package files...\nchecking for file conflicts...\n:: Processing package changes...\nreinstalling iana-etc...\n:: Running post-transaction hooks...\n( 1/10) Testing a hook...\n";
        let mut p = PacmanProgress::default();
        for l in out.lines() {
            p.feed(l);
        }
        assert_eq!((p.total, p.installed, p.hook), (1, 1, (1, 10)));
        assert!((p.ratio() - 0.91).abs() < 1e-9);
        // a pre-transaction hook's counter isn't the end of the run
        let mut q = PacmanProgress::default();
        for l in ["Packages (1) x-1-1", ":: Running pre-transaction hooks...", "(1/1) Taking a snapshot..."] {
            q.feed(l);
        }
        assert_eq!(q.hook, (0, 0));
    }

    #[test]
    fn mirrors_and_pacman_conf() {
        assert_eq!(mirror_server("https://geo.mirror.pkgbuild.com/"), "https://geo.mirror.pkgbuild.com/$repo/os/$arch");
        assert_eq!(mirror_server("https://m.example/arch/$repo/os/$arch"), "https://m.example/arch/$repo/os/$arch");
        assert_eq!(mirror_server("/srv/arch"), "file:///srv/arch/$repo/os/$arch");
        let c = install_conf(MIRRORS[0].0, false);
        assert!(c.contains("[core]\nServer = https://geo.mirror.pkgbuild.com/$repo/os/$arch\n"));
        assert!(!c.contains("[multilib]"));
        assert!(c.ends_with("[wired]\nServer = file:///usr/lib/wired/repo\n"));
        assert!(install_conf(MIRRORS[0].0, true).contains("[multilib]\nServer = "));
        let t = target_pacman_conf(true);
        let (ml, wired) = (t.find("[multilib]").unwrap(), t.find("[wired]").unwrap());
        assert!(t.find("[extra]").unwrap() < ml && ml < wired);
        assert!(!target_pacman_conf(false).contains("[multilib]"));
        assert!(PACMAN_CONF.contains("Include = /etc/pacman.d/wired-mirrorlist"));
        assert_eq!(target_mirrorlist(MIRRORS[0].0).matches("Server = ").count(), 1);
        assert!(target_mirrorlist(MIRRORS[3].0).ends_with("Server = https://mirror.ufscar.br/archlinux/$repo/os/$arch\nServer = https://geo.mirror.pkgbuild.com/$repo/os/$arch\n"));
    }

    #[test]
    fn errors() {
        let e = "error: failed retrieving file 'core.db' from geo.mirror.pkgbuild.com : The requested URL returned error: 404\nerror: failed to synchronize all databases (failed to retrieve some files)\n";
        assert_eq!(mirror_error("geo.mirror.pkgbuild.com", e), "geo.mirror.pkgbuild.com answered, but it has no core.db: is it an Arch Linux mirror?");
        let e = "error: failed retrieving file 'core.db' from no-such-host.invalid : Could not resolve host: no-such-host.invalid\nwarning: fatal error from no-such-host.invalid, skipping for the remainder of this transaction\nerror: failed to synchronize all databases (invalid url for server)\n";
        assert_eq!(mirror_error("no-such-host.invalid", e), "can't reach no-such-host.invalid: Could not resolve host: no-such-host.invalid");
        assert_eq!(last_error("warning: x\nerror: target not found: nvimm\n"), Some("target not found: nvimm".into()));
        assert_eq!(last_error("all good\n"), None);
    }

    #[test]
    fn locale_gen() {
        let text = "# Configuration file for locale-gen\n#\n#en_GB.UTF-8 UTF-8  \n#en_US ISO-8859-1  \n#en_US.UTF-8 UTF-8  \n#pt_BR.UTF-8 UTF-8  \n";
        let new = enable_locale(text, "en_US.UTF-8").unwrap();
        assert!(new.contains("\nen_US.UTF-8 UTF-8  \n"));
        assert!(new.contains("\n#en_US ISO-8859-1  \n") && new.contains("\n#pt_BR.UTF-8 UTF-8  \n"));
        assert_eq!(enable_locale(text, "xx_XX.UTF-8"), None);
    }
}
