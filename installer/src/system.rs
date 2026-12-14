//! Hardware/system detection and small helpers shared by the UI and the installer.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

pub const KEYMAP_DIR: &str = "/usr/share/keymaps";
pub const ZONEINFO_DIR: &str = "/usr/share/zoneinfo";
pub const WIRED_LIB: &str = "/usr/lib/wired";
/// Wired's own packages (linux-wired, wired-base, wired-keyring) shipped in the ISO, a local,
/// signed pacman repository ([wired] while installing)
pub const WIRED_REPO: &str = "/usr/lib/wired/repo";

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
        if is_live_medium(&name) {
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

pub fn is_live_medium(name: &str) -> bool {
    let mut b = [0u8; 51];
    let iso = fs::File::open(format!("/dev/{name}"))
        .and_then(|mut f| {
            use std::io::{Read, Seek, SeekFrom};
            f.seek(SeekFrom::Start(32769))?;
            f.read_exact(&mut b)
        })
        .is_ok();
    if iso && &b[..5] == b"CD001" && b[39..].starts_with(b"WIRED_LINUX") {
        return true;
    }
    let Ok(rd) = fs::read_dir(format!("/sys/block/{name}")) else { return false };
    rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|p| p.starts_with(name)).any(|p| {
        Command::new("blkid")
            .args(["-o", "value", "-s", "LABEL", &format!("/dev/{p}")])
            .stderr(Stdio::null())
            .output()
            .map(|o| matches!(String::from_utf8_lossy(&o.stdout).trim(), "Ventoy" | "VTOYEFI"))
            .unwrap_or(false)
    })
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

// ------------------------------------------------------------ partitions ---

/// An existing GPT partition, with what we could learn about its contents.
#[derive(Clone, Debug, PartialEq)]
pub struct PartInfo {
    pub index: u32,
    pub path: String,
    pub start_lba: u64,
    pub size_lba: u64,
    pub lb: u64,
    pub kind: &'static str,
    pub part_guid: uuid::Uuid,
    pub name: String,
    pub fs: String,
    pub label: String,
    pub last_mounted: String,
}

impl PartInfo {
    pub fn size(&self) -> u64 {
        self.size_lba * self.lb
    }
    pub fn is_esp(&self) -> bool {
        self.kind == "EFI system"
    }
    /// Looks like the root filesystem of another installed Linux.
    pub fn looks_like_os_root(&self) -> bool {
        self.last_mounted == "/"
    }
    pub fn describe(&self) -> String {
        let mut s = format!("{}  {:>9}  {}", self.path, human(self.size()), self.fs);
        if !self.label.is_empty() {
            s += &format!(" '{}'", self.label);
        }
        if !self.last_mounted.is_empty() {
            s += &format!(" (last mounted at {})", self.last_mounted);
        }
        s += &format!("  [{}]", self.kind);
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FreeRegion {
    pub start_lba: u64,
    pub size_lba: u64,
    pub lb: u64,
}

impl FreeRegion {
    pub fn size(&self) -> u64 {
        self.size_lba * self.lb
    }
    pub fn describe(&self) -> String {
        format!("{} free, starting at {}", human(self.size()), human(self.start_lba * self.lb))
    }
}

#[derive(Clone, Debug, Default)]
pub struct DiskLayout {
    pub gpt: bool,
    pub parts: Vec<PartInfo>,
    pub free: Vec<FreeRegion>,
}

impl DiskLayout {
    pub fn esps(&self) -> Vec<&PartInfo> {
        self.parts.iter().filter(|p| p.is_esp()).collect()
    }
}

fn kind_of(t: &gpt::partition_types::Type) -> &'static str {
    use gpt::partition_types as pt;
    if *t == pt::EFI {
        "EFI system"
    } else if *t == pt::BIOS {
        "BIOS boot"
    } else if *t == pt::LINUX_FS {
        "Linux"
    } else if *t == pt::LINUX_SWAP {
        "Linux swap"
    } else if *t == pt::BASIC {
        "Windows data"
    } else if *t == pt::MICROSOFT_RESERVED {
        "Microsoft reserved"
    } else if t.guid.to_string().eq_ignore_ascii_case("de94bba4-06d1-4d40-a16a-bfd50179d6ac") {
        "Windows recovery"
    } else {
        "other"
    }
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// (filesystem, label, last mounted on) from on-disk signatures.
pub fn probe_fs(dev: &str) -> (String, String, String) {
    use std::io::Read;
    let mut buf = vec![0u8; 0x11000];
    let n = fs::File::open(dev).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    buf.truncate(n);
    let at = |off: usize, len: usize| buf.get(off..off + len).unwrap_or(&[]);

    if at(0x438, 2) == [0x53, 0xEF] {
        let incompat = u32::from_le_bytes(at(0x460, 4).try_into().unwrap_or([0; 4]));
        let fs = if incompat & 0x40 != 0 { "ext4" } else { "ext2/3" };
        return (fs.into(), cstr(at(0x478, 16)), cstr(at(0x488, 64)));
    }
    if at(0x10040, 8) == b"_BHRfS_M" {
        return ("btrfs".into(), cstr(at(0x1012b, 256)), String::new());
    }
    if at(4086, 10) == b"SWAPSPACE2" {
        return ("swap".into(), cstr(at(1052, 16)), String::new());
    }
    if at(3, 8) == b"NTFS    " {
        return ("ntfs".into(), String::new(), String::new());
    }
    if at(3, 8) == b"EXFAT   " {
        return ("exfat".into(), String::new(), String::new());
    }
    if at(0x52, 5) == b"FAT32" {
        return ("vfat".into(), cstr(at(0x47, 11)).replace("NO NAME", ""), String::new());
    }
    if at(0x36, 3) == b"FAT" {
        return ("vfat".into(), cstr(at(0x2b, 11)).replace("NO NAME", ""), String::new());
    }
    if buf.iter().all(|&b| b == 0) {
        return ("empty".into(), String::new(), String::new());
    }
    ("unknown".into(), String::new(), String::new())
}

/// Reads the GPT of `disk`. A disk without GPT (blank or MBR) gives gpt=false.
pub fn scan(disk: &Disk) -> DiskLayout {
    let lb = disk.sector;
    let lbs = if lb == 4096 { gpt::disk::LogicalBlockSize::Lb4096 } else { gpt::disk::LogicalBlockSize::Lb512 };
    let Ok(g) = gpt::GptConfig::new().writable(false).logical_block_size(lbs).open(&disk.path) else {
        return DiskLayout::default();
    };
    let parts = g
        .partitions()
        .iter()
        .filter(|(_, p)| p.is_used())
        .map(|(&i, p)| {
            let path = disk.part(i);
            let (fs, label, last) = probe_fs(&path);
            PartInfo {
                index: i,
                path,
                start_lba: p.first_lba,
                size_lba: p.last_lba - p.first_lba + 1,
                lb,
                kind: kind_of(&p.part_type_guid),
                part_guid: p.part_guid,
                name: p.name.clone(),
                fs,
                label,
                last_mounted: last,
            }
        })
        .collect();
    let align = (1024 * 1024 / lb).max(1);
    let free = g
        .find_free_sectors()
        .into_iter()
        .filter_map(|(start, len)| {
            let s = start.div_ceil(align) * align;
            let l = (start + len).saturating_sub(s) / align * align;
            (l * lb >= 1024 * 1024 * 1024).then_some(FreeRegion { start_lba: s, size_lba: l, lb })
        })
        .collect();
    DiskLayout { gpt: true, parts, free }
}
