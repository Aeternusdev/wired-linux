//! The actual installation, run on a worker thread. Progress goes back to the UI
//! through a channel so the TUI stays responsive.
//!
//! Since 0.4.0 the installed system is Void Linux (glibc) underneath: the live
//! system's static xbps bootstraps `base-system` into /mnt, then Wired adds its
//! own kernel, Limine, `w` and `fetch` on top.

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
const CA_BUNDLE: &str = "/etc/ssl/certs/ca-certificates.crt";

/// Void packages we never want (Void's kernel, the firmware meta-packages). The same file
/// ships in wired-base, which takes it over in /usr/share/xbps.d once installed, so updates
/// to the list reach installed systems; it has to be in place before the first xbps run.
const IGNORE_CONF: &str = include_str!("../../packages/wired-base/10-wired-ignore.conf");

pub const MIRRORS: &[(&str, &str)] = &[
    ("https://repo-fastly.voidlinux.org/current", "Tier 1 · Fastly CDN"),
    ("https://repo-default.voidlinux.org/current", "Tier 1 · default (auto)"),
    ("https://repo-de.voidlinux.org/current", "Tier 1 · Germany"),
    ("https://repo-fi.voidlinux.org/current", "Tier 1 · Finland"),
];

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

/// What every graphical choice gets: session/seat management, Mesa (radeonsi,
/// llvmpipe, virgl + RADV), PipeWire audio, fonts, XDG basics.
const DESKTOP_COMMON: &[&str] = &[
    "dbus",
    "elogind",
    "polkit",
    "mesa-dri",
    "mesa-vulkan-radeon",
    "vulkan-loader",
    "pipewire",
    "wireplumber",
    "alsa-pipewire",
    "xdg-user-dirs",
    "xdg-utils",
    "dejavu-fonts-ttf",
    "bluez",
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

    /// Full desktops manage the network with NetworkManager; the rest keep dhcpcd.
    pub fn network_manager(self) -> bool {
        matches!(self, Desktop::Gnome | Desktop::Plasma | Desktop::Xfce)
    }

    /// Void packages for this desktop (on top of DESKTOP_COMMON).
    pub fn packages(self) -> Vec<&'static str> {
        let own: &[&str] = match self {
            Desktop::Gnome => &["gnome-core", "gdm", "gnome-console", "gnome-text-editor", "NetworkManager"],
            Desktop::Plasma => &["kde-plasma", "kde-baseapps", "sddm", "NetworkManager"],
            Desktop::Xfce => &[
                "xfce4",
                "xorg-minimal",
                "xorg-fonts",
                "lightdm",
                "lightdm-gtk-greeter",
                "NetworkManager",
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
                "tuigreet",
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
                "tuigreet",
            ],
            Desktop::None => return Vec::new(),
        };
        DESKTOP_COMMON.iter().chain(own).copied().collect()
    }

    /// runit service of the login screen.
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
    pub swap_mib: u64,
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
    /// powers off (a one-shot runit service, see selftest())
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
            swap_mib: 0,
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
        if self.swap_mib > 0 {
            v.push(PlannedPart { label: "Swap", fs: "swap", mount: "[SWAP]", mib: self.swap_mib });
        }
        let used: u64 = v.iter().map(|p| p.mib).sum::<u64>() + 2; // 1 MiB lead-in + GPT backup
        let total = self.disk.as_ref().map(|d| d.size / MIB).unwrap_or(0);
        v.push(PlannedPart { label: "Root", fs: "ext4", mount: "/", mib: total.saturating_sub(used) });
        v
    }

    /// Everything that must be fixed before installing.
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        let gib = self.desktop.min_root_gib();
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
        p
    }

    pub fn extra_packages(&self) -> Vec<String> {
        self.packages.split_whitespace().map(String::from).collect()
    }
}

/// Console keymap name as Void's kbd knows it (/etc/rc.conf KEYMAP=).
fn void_keymap(name: &str) -> &str {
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
    "Installing base system (xbps)",
    "Installing desktop (xbps)",
    "Installing bootloader (Limine)",
    "Configuring system",
    "Creating users",
    "Installing kernel (linux-wired)",
    "Finishing",
];

pub enum Msg {
    Step(usize),
    Log(String),
    Done(Result<(), String>),
}

pub fn spawn(cfg: Config, tx: Sender<Msg>) {
    thread::spawn(move || {
        let inst = Installer { cfg: &cfg, tx: &tx };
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
            "  disk {} · mode {:?} · boot {} · desktop {} · swap {} MiB",
            cfg.disk.as_ref().map(|d| d.path.as_str()).unwrap_or("?"),
            cfg.mode,
            cfg.boot.label(),
            cfg.desktop.label(),
            cfg.swap_mib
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
    /// (xbps download progress uses \r, so that splits lines too).
    fn run_cmd(&self, cmd: &str, args: &[&str], input: Option<&str>, env: &[(&str, &str)]) -> R<String> {
        self.run_full(cmd, args, input, env, input.is_some())
    }

    /// `secret`: the input is sensitive, so neither it nor the command's stdout goes to the log.
    fn run_full(&self, cmd: &str, args: &[&str], input: Option<&str>, env: &[(&str, &str)], secret: bool) -> R<String> {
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
        let err_thread = thread::spawn(move || stream_lines(stderr, &tx, true));
        // output of commands fed a secret (mkpasswd) stays out of the log
        let stdout_text = stream_lines(child.stdout.take().unwrap(), self.tx, !secret);
        let _ = err_thread.join();
        let status = child.wait().map_err(|e| format!("{cmd}: {e}"))?;
        if status.success() {
            Ok(stdout_text)
        } else {
            Err(format!("{cmd} {} failed ({status})", args.join(" ")))
        }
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

    fn append(&self, path: &str, content: &str) -> R {
        let full = format!("{TARGET}{path}");
        self.log(format!("  append {path}"));
        if let Some(parent) = Path::new(&full).parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&full).map_err(|e| format!("{path}: {e}"))?;
        f.write_all(content.as_bytes()).map_err(|e| e.to_string())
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
            self.sh("mkdosfs", &["-n", "WIRED_ESP", &parts.esp])?;
        } else {
            self.log(format!("  keeping the EFI partition {} as it is (not formatted)", parts.esp));
        }
        let esp_uuid = vfat_serial(&parts.esp)?;
        let swap_uuid = match &parts.swap {
            Some(swap) => {
                self.sh("mkswap", &["-L", "wired-swap", swap])?;
                Some(swap_uuid(swap)?)
            }
            None => None,
        };
        let root_uuid = uuid::Uuid::new_v4().to_string();
        self.sh("/usr/sbin/mke2fs", &["-q", "-F", "-t", "ext4", "-L", "wired", "-U", &root_uuid, &parts.root])?;

        self.step(3);
        fs::create_dir_all(TARGET).ok();
        self.sh("mount", &["-t", "ext4", &parts.root, TARGET])?;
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

        self.step(4);
        self.bootstrap()?;

        self.step(5);
        self.install_desktop()?;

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
        if cfg.selftest {
            self.selftest()?;
        }

        self.step(8);
        self.users()?;

        self.step(9);
        self.mount_pseudo()?;
        if self.exists("/usr/bin/xbps-reconfigure") {
            // runs every package's configure script inside the new system (locales, ca-certs, shells...)
            self.chroot(&["xbps-reconfigure", "-fa"])?;
        } else {
            self.log("  xbps-reconfigure not found in the new system, skipping");
        }
        self.install_kernel(&parts)?;

        self.step(10);
        self.log("Installation complete.");
        // the log so far, kept in the new system (root-only: it names the disk layout and users)
        let dest = format!("{TARGET}/var/log/wired-install.log");
        if fs::copy(LOG_FILE, &dest).is_ok() {
            let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o600));
        }
        self.umount_pseudo();
        self.sh("sync", &[])?;
        self.sh("umount", &[&format!("{TARGET}/boot")])?;
        self.sh("umount", &[TARGET])?;
        Ok(())
    }

    /// Best effort after a failure: leave nothing mounted.
    fn cleanup(&self) {
        self.umount_pseudo();
        for m in [format!("{TARGET}/boot"), TARGET.to_string()] {
            let _ = Command::new("umount").arg(&m).stderr(Stdio::null()).status();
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
        let swap_id = if cfg.swap_mib > 0 {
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
        for _ in 0..50 {
            if Path::new(&parts.root).exists() && Path::new(&parts.esp).exists() {
                return Ok(parts);
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!("{} never showed up after partitioning", parts.root))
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
        self.sh("blockdev", &["--rereadpt", &disk.path])?;
        let path = disk.part(id);
        for _ in 0..50 {
            if Path::new(&path).exists() {
                return Ok((path, guid));
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(format!("{path} never showed up after partitioning"))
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
            extra += &format!("\n/{label}\n    protocol: efi\n    path: boot():{path}\n");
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

    /// Install Void's base-system (+ extra packages) into /mnt with the live system's static xbps.
    fn bootstrap(&self) -> R {
        let cfg = self.cfg;
        let mirror = cfg.mirror.trim_end_matches('/');
        self.write("/etc/xbps.d/00-repository-main.conf", &format!("repository={mirror}\n"))?;
        self.write("/usr/share/xbps.d/10-wired-ignore.conf", IGNORE_CONF)?;
        // Wired's own repository, if this ISO was built with its key (repo/ in the source tree).
        // Listed after Void's, so it adds packages but never shadows Void's own. wired-base
        // ships the same file and takes it over.
        let wired_repo = fs::read_to_string("/etc/wired-repo.conf")
            .ok()
            .and_then(|s| s.lines().find_map(|l| l.strip_prefix("URL=").map(|u| u.trim().trim_matches('"').to_string())))
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
        match &wired_repo {
            Some(url) => {
                self.log(format!("  Wired repository: {url}"));
                self.write(
                    "/usr/share/xbps.d/20-wired-repo.conf",
                    &format!("# The Wired Linux repository (signed; key in /var/db/xbps/keys)\nrepository={url}\n"),
                )?;
            }
            None => self.log("  this ISO was built without the Wired repository"),
        }

        // Trusted signing keys: Void's official ones ship with the live ISO. xbps never
        // auto-accepts an unknown key (not even with -y), so an official mirror serving
        // anything else fails here instead of being trusted.
        let keys = format!("{TARGET}/var/db/xbps/keys");
        fs::create_dir_all(&keys).map_err(|e| e.to_string())?;
        for k in fs::read_dir("/var/db/xbps/keys").map_err(|e| format!("/var/db/xbps/keys: {e}"))?.flatten() {
            let name = k.file_name().to_string_lossy().to_string();
            self.copy(&k.path().to_string_lossy(), &format!("{keys}/{name}"), 0o644)?;
        }
        if !MIRRORS.iter().any(|(u, _)| *u == mirror) {
            self.log("  custom mirror: its signing key will be accepted on first use");
        }

        let mut pkgs = vec!["base-system".to_string()];
        // r8169 & co. load NIC firmware at link-up, so it can live on the root fs
        pkgs.push("linux-firmware-network".into());
        // crisper console font (same 8x16 cell size as the default)
        pkgs.push("terminus-font".into());
        // initramfs generator (Wired's kernel loads its GPU/input drivers as modules)
        pkgs.push("dracut".into());
        // firmware for this machine's GPU / Wi-Fi (plus AMD CPU microcode)
        for p in hw::firmware_packages() {
            self.log(format!("  firmware: {p}"));
            pkgs.push(p.into());
        }
        pkgs.extend(cfg.extra_packages());
        self.xbps_install(&pkgs)
    }

    /// xbps-install into /mnt, using the repository config written to /mnt/etc/xbps.d.
    fn xbps_install(&self, pkgs: &[String]) -> R {
        self.xbps_install_from(pkgs, None)
    }

    /// `repo`: an extra repository (a local directory) searched before the configured ones.
    fn xbps_install_from(&self, pkgs: &[String], repo: Option<&str>) -> R {
        let mirror = self.cfg.mirror.trim_end_matches('/');
        // an unofficial mirror's key has to be accepted interactively (official keys ship with the ISO)
        let answer = if MIRRORS.iter().any(|(u, _)| *u == mirror) { None } else { Some("y\n") };
        let mut args: Vec<&str> = vec!["-S", "-y", "-r", TARGET];
        if let Some(r) = repo {
            args.extend(["-R", r]);
        }
        args.extend(pkgs.iter().map(String::as_str));
        self.run_full(
            "xbps-install",
            &args,
            answer,
            &[("XBPS_ARCH", "x86_64"), ("SSL_CA_CERT_FILE", CA_BUNDLE)],
            false,
        )
        .map(|_| ())
    }

    /// The graphical environment: one more xbps run, so a failure here is easy to tell apart.
    fn install_desktop(&self) -> R {
        let d = self.cfg.desktop;
        if !d.graphical() {
            self.log("  no desktop chosen: console-only system");
            return Ok(());
        }
        self.log(format!("  {} ({} packages + dependencies, this is the big download)", d.label(), d.packages().len()));
        let pkgs: Vec<String> = d.packages().into_iter().map(String::from).collect();
        self.xbps_install(&pkgs)
    }

    /// The kernel as a package (linux-wired, with wired-base) from the ISO's local repository,
    /// then the boot settings and a first wired-kernel run: kernel + initramfs on the ESP and
    /// limine.conf. From here on, every linux-wired update does the same through its hooks.
    fn install_kernel(&self, parts: &Parts) -> R {
        let cfg = self.cfg;
        // installed first: the package hook finds no settings yet and leaves the boot menu alone
        let pkgs = vec!["linux-wired".to_string(), "wired-base".to_string()];
        self.xbps_install_from(&pkgs, Some(WIRED_REPO))?;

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
                 CMDLINE=\"{}\"\n\
                 TIMEOUT={timeout}\n",
                parts.root_partuuid,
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
        // login banner: agetty expands \r (kernel), \n (hostname), \l (tty)
        self.write("/etc/issue", "Wired Linux \\r (\\n) (\\l)\n\n")?;

        // fstab
        let mut fstab = String::from(
            "# /etc/fstab — written by wired-install\n\
             # <device>                                  <mount>  <type>  <options>              <dump> <pass>\n",
        );
        fstab += &format!("UUID={root_uuid:<40}  /        ext4    defaults               0      1\n");
        fstab += &format!("UUID={esp_uuid:<40}  /boot    vfat    defaults,umask=0077    0      2\n");
        if let Some(s) = swap_uuid {
            fstab += &format!("UUID={s:<40}  none     swap    sw                     0      0\n");
        }
        fstab += "tmpfs                                       /tmp     tmpfs   defaults,nosuid,nodev  0      0\n";
        self.write("/etc/fstab", &fstab)?;
        fs::create_dir_all(format!("{TARGET}/tmp")).map_err(|e| e.to_string())?;
        fs::set_permissions(format!("{TARGET}/tmp"), fs::Permissions::from_mode(0o1777)).ok();

        // timezone: symlink into the new system's tzdata, or copy ours if it has none
        let lt = format!("{TARGET}/etc/localtime");
        let _ = fs::remove_file(&lt);
        if self.exists(&format!("/usr/share/zoneinfo/{}", cfg.timezone)) {
            self.log(format!("  link /etc/localtime -> /usr/share/zoneinfo/{}", cfg.timezone));
            symlink(format!("/usr/share/zoneinfo/{}", cfg.timezone), &lt).map_err(|e| e.to_string())?;
        } else {
            self.copy(&format!("{ZONEINFO_DIR}/{}", cfg.timezone), &lt, 0o644)?;
        }

        // keyboard + hardware clock (runit reads /etc/rc.conf)
        self.append(
            "/etc/rc.conf",
            &format!(
                "\n# --- set by wired-install ---\nKEYMAP=\"{}\"\nFONT=\"ter-v16n\"\nHARDWARECLOCK=\"UTC\"\n",
                void_keymap(&cfg.keymap)
            ),
        )?;

        // locale: enable it in glibc-locales (generated by xbps-reconfigure later)
        self.write("/etc/locale.conf", &format!("LANG={}\nLC_COLLATE=C\n", cfg.locale))?;
        let libc_locales = format!("{TARGET}/etc/default/libc-locales");
        if let Ok(text) = fs::read_to_string(&libc_locales) {
            let want = format!("#{} ", cfg.locale);
            let new: String = text
                .lines()
                .map(|l| if l.starts_with(&want) { l[1..].to_string() } else { l.to_string() })
                .collect::<Vec<_>>()
                .join("\n");
            self.log(format!("  enable {} in /etc/default/libc-locales", cfg.locale));
            fs::write(&libc_locales, new + "\n").map_err(|e| e.to_string())?;
        }

        // runit services
        if self.exists("/etc/sv") {
            // full desktops bring NetworkManager (enabled in desktop_setup); two DHCP clients would fight
            let net = if cfg.desktop.network_manager() { None } else { Some("dhcpcd".to_string()) };
            let mut services: Vec<String> = net.into_iter().collect();
            services.extend(["agetty-tty1".into(), "agetty-tty2".into(), "agetty-tty3".into()]);
            if cfg.kernel_params.contains("console=ttyS0") {
                services.push("agetty-ttyS0".into());
            }
            for s in services {
                self.enable_service(&s)?;
            }
        }

        // sudo for the wheel group
        if self.exists("/usr/bin/sudo") {
            self.write("/etc/sudoers.d/wheel", "%wheel ALL=(ALL:ALL) ALL\n")?;
            fs::set_permissions(format!("{TARGET}/etc/sudoers.d/wheel"), fs::Permissions::from_mode(0o440)).ok();
        }

        // Wired's own bits on top of Void: w, fetch, wired-kernel, the login fetch and the Wired
        // version (/usr/lib/wired-release) come with wired-base and follow its updates; only
        // what belongs to this machine is written here
        self.write(
            "/etc/wired-release",
            &format!(
                "# This machine's Wired settings (the version is in /usr/lib/wired-release)\nDESKTOP=\"{}\"\n",
                if cfg.desktop.graphical() { cfg.desktop.label() } else { "" }
            ),
        )?;
        Ok(())
    }

    /// runit: link /etc/sv/<name> into the default runlevel.
    fn enable_service(&self, s: &str) -> R {
        if !self.exists(&format!("/etc/sv/{s}")) {
            self.log(format!("  service {s} not available, skipping"));
            return Ok(());
        }
        let link = format!("{TARGET}/etc/runit/runsvdir/default/{s}");
        if Path::new(&link).symlink_metadata().is_err() {
            fs::create_dir_all(format!("{TARGET}/etc/runit/runsvdir/default")).ok();
            self.log(format!("  enable service {s}"));
            symlink(format!("/etc/sv/{s}"), &link).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// `link` (inside the new system) -> `target` (absolute path in the new system).
    fn link(&self, target: &str, link: &str) -> R {
        if !self.exists(target) {
            self.log(format!("  {target} not found, skipping {link}"));
            return Ok(());
        }
        let full = format!("{TARGET}{link}");
        if let Some(parent) = Path::new(&full).parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let _ = fs::remove_file(&full);
        self.log(format!("  link {link} -> {target}"));
        symlink(target, &full).map_err(|e| format!("{link}: {e}"))
    }

    /// Services and config for the chosen desktop (the packages are already in).
    fn desktop_setup(&self) -> R {
        let d = self.cfg.desktop;
        if !d.graphical() {
            return Ok(());
        }
        self.log(format!("  setting up {}", d.label()));
        // seat/session management: elogind (started next to dbus, polkit is dbus-activated)
        self.enable_service("dbus")?;
        self.enable_service("elogind")?;
        // elogind's package also lets D-Bus start it (`elogind --daemon`) for whoever asks
        // logind first. When the greeter or NetworkManager asks before the runit service is
        // up, that copy runs outside runit and the service fails forever ("already running").
        // /etc/dbus-1/system-services wins over /usr/share: D-Bus asks runit instead.
        self.write(
            "/etc/dbus-1/system-services/org.freedesktop.login1.service",
            "# Wired Linux (wired-install): elogind is a runit service; D-Bus asks runit to start it\n\
             # rather than starting a second, unsupervised elogind\n\
             [D-BUS Service]\n\
             Name=org.freedesktop.login1\n\
             Exec=/usr/bin/sv start elogind\n\
             User=root\n",
        )?;
        if d.network_manager() {
            self.enable_service("NetworkManager")?;
        }
        // the desktops' Bluetooth panels talk to bluetoothd (idle without an adapter)
        self.enable_service("bluetoothd")?;

        // PipeWire as the sound server: session manager + PulseAudio replacement + ALSA plugin
        self.link("/usr/share/examples/wireplumber/10-wireplumber.conf", "/etc/pipewire/pipewire.conf.d/10-wireplumber.conf")?;
        self.link("/usr/share/examples/pipewire/20-pipewire-pulse.conf", "/etc/pipewire/pipewire.conf.d/20-pipewire-pulse.conf")?;
        self.link("/usr/share/alsa/alsa.conf.d/50-pipewire.conf", "/etc/alsa/conf.d/50-pipewire.conf")?;
        self.link("/usr/share/alsa/alsa.conf.d/99-pipewire-default.conf", "/etc/alsa/conf.d/99-pipewire-default.conf")?;
        // GNOME, Plasma and Xfce run XDG autostart entries; Sway and labwc get their own line
        self.link("/usr/share/applications/pipewire.desktop", "/etc/xdg/autostart/pipewire.desktop")?;

        match d {
            Desktop::Sway | Desktop::Labwc => {
                let (session, name) = if d == Desktop::Sway { ("sway", "Sway") } else { ("labwc", "labwc") };
                self.write(
                    "/etc/greetd/config.toml",
                    &format!(
                        "# greetd — written by wired-install. tuigreet asks for user + password,\n\
                         # then starts {name} in its own D-Bus session.\n\
                         [terminal]\n\
                         vt = 7\n\
                         \n\
                         [default_session]\n\
                         command = \"tuigreet --time --asterisks --greeting 'Wired Linux' --cmd 'dbus-run-session {session}'\"\n\
                         user = \"_greeter\"\n"
                    ),
                )?;
                if d == Desktop::Sway {
                    // Void's /etc/sway/config ends with: include /etc/sway/config.d/*
                    self.write(
                        "/etc/sway/config.d/50-wired.conf",
                        "# Wired Linux: audio + notifications\n\
                         exec pipewire\n\
                         exec mako\n",
                    )?;
                } else {
                    // system-wide fallback; a ~/.config/labwc/autostart replaces it
                    self.write(
                        "/etc/xdg/labwc/autostart",
                        "# Wired Linux: audio, notifications, wallpaper colour\n\
                         pipewire >/dev/null 2>&1 &\n\
                         mako >/dev/null 2>&1 &\n\
                         swaybg -c '#1a1024' >/dev/null 2>&1 &\n",
                    )?;
                }
            }
            _ => {}
        }
        match d.display_manager() {
            Some("greetd") => self.greetd_service()?,
            Some(dm) => self.enable_service(dm)?,
            None => {}
        }
        Ok(())
    }

    /// greetd, started only once elogind is on the bus. Void's own greetd service starts right
    /// away: the greeter's PAM session (pam_elogind) then launches an elogind of its own,
    /// before D-Bus is up and outside runit, and Void's elogind service fails forever
    /// ("already running"). gdm, sddm and lightdm wait for D-Bus, which is enough for them.
    /// The service keeps its name (`sv restart greetd`); only its directory is Wired's.
    fn greetd_service(&self) -> R {
        if !self.exists("/etc/sv/greetd") {
            self.log("  service greetd not available, skipping");
            return Ok(());
        }
        const DIR: &str = "/etc/sv/wired-greetd";
        self.write(
            &format!("{DIR}/run"),
            "#!/bin/sh\n\
             # Wired Linux (wired-install): Void's greetd service, started once elogind is up.\n\
             # Started earlier, the greeter's PAM session would launch its own elogind outside\n\
             # runit (before D-Bus is up), and the elogind service would fail forever.\n\
             exec 2>&1\n\
             sv check dbus >/dev/null || exit 1\n\
             dbus-send --system --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus \\\n\
             \x20   org.freedesktop.DBus.NameHasOwner string:org.freedesktop.login1 2>/dev/null |\n\
             \x20   grep -q 'boolean true' || exit 1\n\
             exec greetd\n",
        )?;
        self.write(&format!("{DIR}/log/run"), "#!/bin/sh\nexec vlogger -t greetd -p daemon\n")?;
        for f in ["run", "log/run"] {
            let full = format!("{TARGET}{DIR}/{f}");
            fs::set_permissions(&full, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        // runit's state in /run, under the same names as Void's greetd service
        let _ = symlink("/run/runit/supervise.greetd", format!("{TARGET}{DIR}/supervise"));
        let _ = symlink("/run/runit/supervise.greetd-log", format!("{TARGET}{DIR}/log/supervise"));
        let link = format!("{TARGET}/etc/runit/runsvdir/default/greetd");
        fs::create_dir_all(format!("{TARGET}/etc/runit/runsvdir/default")).ok();
        let _ = fs::remove_file(&link);
        self.log(format!("  enable service greetd ({DIR})"));
        symlink(DIR, &link).map_err(|e| e.to_string())
    }

    /// One-shot runit service for automated tests: on the first boot it waits for the network,
    /// checks every enabled service is running, prints the result to the serial port
    /// ("WIRED-SELFTEST: PASS" or "FAIL <what>"), removes itself and powers off.
    fn selftest(&self) -> R {
        self.log("  selftest: the first boot reports on the serial port and powers off");
        self.write("/etc/sv/wired-selftest/run", SELFTEST_RUN)?;
        let run = format!("{TARGET}/etc/sv/wired-selftest/run");
        fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        // like Void's own services: runit's state lives in /run (/ may still be read-only)
        let _ = symlink("/run/runit/supervise.wired-selftest", format!("{TARGET}/etc/sv/wired-selftest/supervise"));
        self.enable_service("wired-selftest")
    }

    fn users(&self) -> R {
        let cfg = self.cfg;
        let root_pw = cfg.root_password.as_deref().ok_or("no root password")?;
        let days = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0);

        let root_hash = self.hash(root_pw)?;
        self.set_shadow("root", &root_hash, days)?;

        let Some(u) = &cfg.user else { return Ok(()) };

        let passwd_path = format!("{TARGET}/etc/passwd");
        let passwd = fs::read_to_string(&passwd_path).map_err(|e| format!("/etc/passwd: {e}"))?;
        if passwd.lines().any(|l| l.split(':').next() == Some(u.name.as_str())) {
            return Err(format!("user '{}' already exists in the new system", u.name));
        }
        let uid = (1000..60000)
            .find(|id| !passwd.lines().any(|l| l.split(':').nth(2) == Some(&id.to_string())))
            .unwrap_or(1000);
        let shell = if self.exists("/bin/bash") { "/bin/bash" } else { "/bin/sh" };
        self.append("/etc/passwd", &format!("{0}:x:{uid}:{uid}:{0}:/home/{0}:{shell}\n", u.name))?;
        self.append("/etc/group", &format!("{}:x:{uid}:\n", u.name))?;
        let groups = ["wheel", "audio", "video", "input", "storage", "cdrom", "optical", "plugdev", "kvm", "users"];
        self.add_to_groups(&u.name, &groups)?;
        let hash = self.hash(&u.password)?;
        self.set_shadow(&u.name, &hash, days)?;

        let home = format!("{TARGET}/home/{}", u.name);
        fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        if self.exists("/etc/skel") {
            self.sh("cp", &["-a", &format!("{TARGET}/etc/skel/."), &home])?;
        }
        self.sh("chown", &["-R", &format!("{uid}:{uid}"), &home])?;
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).ok();
        Ok(())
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

    fn add_to_groups(&self, user: &str, groups: &[&str]) -> R {
        let path = format!("{TARGET}/etc/group");
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut added = Vec::new();
        let new: Vec<String> = text
            .lines()
            .map(|l| {
                let f: Vec<&str> = l.splitn(4, ':').collect();
                if f.len() == 4 && groups.contains(&f[0]) {
                    added.push(f[0].to_string());
                    let members = if f[3].is_empty() { user.to_string() } else { format!("{},{user}", f[3]) };
                    format!("{}:{}:{}:{members}", f[0], f[1], f[2])
                } else {
                    l.to_string()
                }
            })
            .collect();
        self.log(format!("  add {user} to groups: {}", added.join(", ")));
        fs::write(&path, new.join("\n") + "\n").map_err(|e| e.to_string())
    }

    fn mount_pseudo(&self) -> R {
        for (fs_type, dir) in [("proc", "proc"), ("sysfs", "sys"), ("devtmpfs", "dev"), ("tmpfs", "run")] {
            let target = format!("{TARGET}/{dir}");
            fs::create_dir_all(&target).ok();
            self.sh("mount", &["-t", fs_type, fs_type, &target])?;
        }
        Ok(())
    }

    fn umount_pseudo(&self) {
        for dir in ["run", "dev", "sys", "proc"] {
            let _ = Command::new("umount").arg(format!("{TARGET}/{dir}")).stderr(Stdio::null()).status();
        }
    }
}

/// Reads a pipe and sends every line (split on \n and \r) to the log; returns all of it.
fn stream_lines(pipe: impl Read, tx: &Sender<Msg>, log: bool) -> String {
    let mut all = String::new();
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
                    if !part.trim().is_empty() {
                        let _ = tx.send(Msg::Log(format!("  {}", part.trim_end())));
                    }
                }
            }
        }
    }
    all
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
