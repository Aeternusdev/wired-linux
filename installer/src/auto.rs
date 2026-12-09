//! Unattended install: `wired-install --config FILE`.
//!
//! FILE is a small `key = value` file (a flat subset of TOML), e.g.
//!
//! ```text
//! disk = "/dev/vda"          # required — the whole disk is erased
//! root_password = "secret"   # required
//! desktop = "gnome"          # gnome | plasma | xfce | sway | labwc | none
//! user = "lain"
//! user_password = "secret"
//! ```
//!
//! Other keys: boot (both | uefi | bios), filesystem (ext4 | btrfs), encrypt (true | false,
//! with encrypt_password), swap (zram | file | partition | none) with swap_mib for a file or
//! partition, steam (true | false), hostname, timezone, locale, keymap, mirror, esp_mib,
//! packages, kernel_params, selftest (true | false). Only the "erase" mode is available here:
//! picking partitions is left to the interactive installer.
//! Progress goes to stdout; the exit code is 0 on success.

use std::collections::BTreeMap;
use std::fs;
use std::sync::mpsc;

use crate::install::{self, BootMode, Config, Desktop, Fs, Mode, Msg, Swap, User};
use crate::system;

const KEYS: &[&str] = &[
    "disk", "mode", "boot", "desktop", "hostname", "timezone", "locale", "keymap", "mirror", "esp_mib",
    "swap_mib", "packages", "kernel_params", "root_password", "user", "user_password", "selftest", "filesystem",
    "encrypt", "encrypt_password", "swap", "steam",
];

pub fn main(path: &str) -> i32 {
    let cfg = match fs::read_to_string(path).map_err(|e| format!("{path}: {e}")).and_then(|t| parse(&t)).and_then(config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("wired-install: {e}");
            return 2;
        }
    };
    let problems = cfg.problems();
    if !problems.is_empty() {
        for p in problems {
            eprintln!("wired-install: {p}");
        }
        return 2;
    }
    if let Err(e) = install::check_mirror(&cfg.mirror) {
        eprintln!("wired-install: {e}");
        eprintln!("wired-install: the installer downloads packages: connect a cable or use `wifi`, or pick another mirror");
        println!("WIRED-INSTALL: FAIL (no network: {e})");
        return 2;
    }

    let (tx, rx) = mpsc::channel();
    install::spawn(cfg, tx);
    for m in rx {
        match m {
            Msg::Step(_) | Msg::Progress(..) => {}
            Msg::Log(l) => println!("{l}"),
            Msg::Done(Ok(())) => {
                println!("WIRED-INSTALL: OK");
                return 0;
            }
            Msg::Done(Err(e)) => {
                println!("ERROR: {e}");
                println!("WIRED-INSTALL: FAIL (log: {})", install::LOG_FILE);
                return 1;
            }
        }
    }
    1
}

/// `key = value` lines; values are "strings", numbers or true/false. `#` starts a comment
/// (outside quotes).
fn parse(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(format!("line {}: expected key = value", n + 1))?;
        let k = k.trim();
        if !KEYS.contains(&k) {
            return Err(format!("line {}: unknown key '{k}'", n + 1));
        }
        let v = v.trim();
        let v = if let Some(rest) = v.strip_prefix('"') {
            let end = rest.find('"').ok_or(format!("line {}: unterminated string", n + 1))?;
            rest[..end].to_string()
        } else {
            v.split('#').next().unwrap_or("").trim().to_string()
        };
        out.insert(k.to_string(), v);
    }
    Ok(out)
}

fn config(kv: BTreeMap<String, String>) -> Result<Config, String> {
    let mut cfg = Config::default();
    let get = |k: &str| kv.get(k).map(String::as_str);
    let num = |k: &str| -> Result<Option<u64>, String> {
        get(k).map(|v| v.parse::<u64>().map_err(|_| format!("{k}: not a number: {v}"))).transpose()
    };

    let disk = get("disk").ok_or("disk is required (the whole disk is erased)")?;
    cfg.disk = Some(
        system::disks()
            .into_iter()
            .find(|d| d.path == disk)
            .ok_or_else(|| match disk.strip_prefix("/dev/") {
                Some(n) if system::is_live_medium(n) => format!("disk {disk} is the installer's own USB stick"),
                _ => format!("disk {disk} not found (see: lsblk)"),
            })?,
    );
    match get("mode").unwrap_or("erase") {
        "erase" => cfg.mode = Mode::Erase,
        m => return Err(format!("mode {m}: only \"erase\" works unattended")),
    }
    if let Some(b) = get("boot") {
        cfg.boot = match b {
            "both" => BootMode::Both,
            "uefi" => BootMode::Uefi,
            "bios" => BootMode::Bios,
            _ => return Err(format!("boot {b}: use both, uefi or bios")),
        };
    }
    if let Some(d) = get("desktop") {
        cfg.desktop = Desktop::ALL
            .into_iter()
            .find(|x| x.label().to_lowercase().replace("kde ", "") == d.to_lowercase() || (d == "kde" && *x == Desktop::Plasma))
            .ok_or(format!("desktop {d}: use gnome, plasma, xfce, sway, labwc or none"))?;
    }
    for (k, field) in [
        ("hostname", &mut cfg.hostname),
        ("timezone", &mut cfg.timezone),
        ("locale", &mut cfg.locale),
        ("keymap", &mut cfg.keymap),
        ("mirror", &mut cfg.mirror),
        ("packages", &mut cfg.packages),
        ("kernel_params", &mut cfg.kernel_params),
    ] {
        if let Some(v) = kv.get(k) {
            *field = v.clone();
        }
    }
    if let Some(n) = num("esp_mib")? {
        cfg.esp_mib = n;
    }
    if let Some(n) = num("swap_mib")? {
        cfg.swap_mib = n;
    }
    if let Some(f) = get("filesystem") {
        cfg.fs = Fs::ALL.into_iter().find(|x| x.label() == f).ok_or(format!("filesystem {f}: use ext4 or btrfs"))?;
    }
    cfg.swap = match get("swap") {
        Some(w) => Swap::ALL.into_iter().find(|x| x.key() == w).ok_or(format!("swap {w}: use zram, file, partition or none"))?,
        // before 0.9.1, swap_mib alone meant a swap partition
        None if num("swap_mib")?.is_some_and(|n| n > 0) => Swap::Partition,
        None => Swap::Zram,
    };
    cfg.encrypt = match (flag(get("encrypt"), "encrypt")?, get("encrypt_password")) {
        (true, Some(pw)) => Some(pw.to_string()),
        (true, None) => return Err("encrypt = true needs encrypt_password".into()),
        (false, Some(_)) => return Err("encrypt_password without encrypt = true".into()),
        (false, None) => None,
    };
    if cfg.encrypt.as_ref().is_some_and(|p| p.chars().count() < 8) {
        return Err("encrypt_password: at least 8 characters".into());
    }
    cfg.steam = flag(get("steam"), "steam")?;
    cfg.root_password = get("root_password").map(String::from);
    match (get("user"), get("user_password")) {
        (Some(name), Some(pw)) => cfg.user = Some(User { name: name.into(), password: pw.into() }),
        (None, None) => {}
        _ => return Err("user and user_password go together".into()),
    }
    cfg.selftest = flag(get("selftest"), "selftest")?;
    Ok(cfg)
}

fn flag(v: Option<&str>, key: &str) -> Result<bool, String> {
    match v.unwrap_or("false") {
        "true" => Ok(true),
        "false" => Ok(false),
        v => Err(format!("{key} {v}: use true or false")),
    }
}
