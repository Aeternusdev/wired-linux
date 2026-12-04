//! Hardware/system detection and small helpers shared by the UI and the installer.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

pub const KEYMAP_DIR: &str = "/usr/share/keymaps";
pub const ZONEINFO_DIR: &str = "/usr/share/zoneinfo";
pub const WIRED_LIB: &str = "/usr/lib/wired";

#[derive(Clone, Debug)]
pub struct Disk {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub sector: u64,
    pub model: String,
    pub removable: bool,
}

impl Disk {
    pub fn describe(&self) -> String {
        let rm = if self.removable { "  (removable)" } else { "" };
        format!("{}  {}  {}{}", self.path, human(self.size), self.model, rm)
    }

    /// /dev/sda + 2 -> /dev/sda2, /dev/nvme0n1 + 2 -> /dev/nvme0n1p2
    pub fn part(&self, n: u32) -> String {
        if self.path.ends_with(|c: char| c.is_ascii_digit()) {
            format!("{}p{}", self.path, n)
        } else {
            format!("{}{}", self.path, n)
        }
    }
}

fn read_trim(p: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

pub fn disks() -> Vec<Disk> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else { return out };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if ["loop", "ram", "sr", "zram", "fd", "dm-", "md"].iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let base = e.path();
        let sectors: u64 = read_trim(base.join("size")).and_then(|s| s.parse().ok()).unwrap_or(0);
        if sectors == 0 {
            continue;
        }
        let sector = read_trim(base.join("queue/logical_block_size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(512);
        let vendor = read_trim(base.join("device/vendor")).unwrap_or_default();
        let model = read_trim(base.join("device/model")).unwrap_or_default();
        let model = match (vendor.is_empty(), model.is_empty()) {
            (_, true) if name.starts_with("vd") => "Virtual disk".to_string(),
            (_, true) => "Unknown disk".to_string(),
            (true, false) => model,
            (false, false) if vendor == "ATA" => model,
            (false, false) => format!("{vendor} {model}"),
        };
        out.push(Disk {
            path: format!("/dev/{name}"),
            size: sectors * 512, // /sys/block/*/size is always in 512-byte units
            sector,
            model,
            removable: read_trim(base.join("removable")).as_deref() == Some("1"),
            name,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn is_uefi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

pub fn keymaps() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(KEYMAP_DIR)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".bmap").map(String::from))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub fn apply_keymap(name: &str) {
    if let Ok(f) = fs::File::open(format!("{KEYMAP_DIR}/{name}.bmap")) {
        let _ = Command::new("loadkmap")
            .stdin(f)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn tz_regions() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(ZONEINFO_DIR)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.insert(0, "UTC".into());
    v
}

pub fn tz_cities(region: &str) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let rel = if prefix.is_empty() { n.clone() } else { format!("{prefix}/{n}") };
                if e.path().is_dir() {
                    walk(&e.path(), &rel, out);
                } else {
                    out.push(rel);
                }
            }
        }
    }
    let mut v = Vec::new();
    walk(&Path::new(ZONEINFO_DIR).join(region), "", &mut v);
    v.sort();
    v
}

pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[i]) }
}

/// "512", "512M", "2G", "1.5G" -> MiB
pub fn parse_mib(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_uppercase();
    let s = s.trim_end_matches("IB").trim_end_matches('B');
    let (num, mul) = match s.chars().last()? {
        'G' => (&s[..s.len() - 1], 1024.0),
        'M' => (&s[..s.len() - 1], 1.0),
        'T' => (&s[..s.len() - 1], 1024.0 * 1024.0),
        _ => (s, 1.0),
    };
    let n: f64 = num.trim().parse().ok()?;
    if n < 0.0 { None } else { Some((n * mul).round() as u64) }
}

pub fn fmt_mib(mib: u64) -> String {
    if mib == 0 {
        "none".into()
    } else if mib % 1024 == 0 {
        format!("{} GiB", mib / 1024)
    } else {
        format!("{mib} MiB")
    }
}

pub fn valid_hostname(h: &str) -> Result<(), String> {
    if h.is_empty() || h.len() > 63 {
        return Err("must be 1-63 characters".into());
    }
    if !h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("use only a-z, 0-9 and -".into());
    }
    if h.starts_with('-') || h.ends_with('-') {
        return Err("can't start or end with -".into());
    }
    Ok(())
}

pub fn valid_username(u: &str) -> Result<(), String> {
    let mut chars = u.chars();
    match chars.next() {
        None => return Err("can't be empty".into()),
        Some(c) if !(c.is_ascii_lowercase() || c == '_') => {
            return Err("must start with a-z or _".into());
        }
        _ => {}
    }
    if u.len() > 32 {
        return Err("max 32 characters".into());
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err("use only a-z, 0-9, _ and -".into());
    }
    if ["root", "nobody", "wheel"].contains(&u) {
        return Err("that name is reserved".into());
    }
    Ok(())
}
