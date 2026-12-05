//! UEFI boot entries through efivarfs — the same thing efibootmgr does.
//!
//! A boot entry is a variable `BootXXXX` holding an EFI_LOAD_OPTION: a description
//! plus a device path (which GPT partition, which file). `BootOrder` lists them.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::Path;

const EFIVARS: &str = "/sys/firmware/efi/efivars";
const GLOBAL_GUID: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
/// NON_VOLATILE | BOOTSERVICE_ACCESS | RUNTIME_ACCESS
const ATTRS: u32 = 0x7;
const LOAD_OPTION_ACTIVE: u32 = 0x1;
const FS_IMMUTABLE_FL: libc::c_int = 0x10;

/// Where the ESP is on disk, for the HD() device path node.
pub struct EspLocation {
    pub part_number: u32,
    pub start_lba: u64,
    pub size_lba: u64,
    pub part_guid: uuid::Uuid,
}

pub fn available() -> bool {
    Path::new(EFIVARS).join(format!("BootOrder-{GLOBAL_GUID}")).exists()
        || fs::read_dir(EFIVARS).map(|mut d| d.next().is_some()).unwrap_or(false)
}

fn var_path(name: &str) -> String {
    format!("{EFIVARS}/{name}-{GLOBAL_GUID}")
}

/// efivarfs marks most variables immutable; efibootmgr clears the flag the same way.
fn clear_immutable(path: &str) -> std::io::Result<()> {
    let f = fs::File::open(path)?;
    let fd = f.as_raw_fd();
    let mut flags: libc::c_int = 0;
    unsafe {
        if libc::ioctl(fd, libc::FS_IOC_GETFLAGS as _, &mut flags) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        if flags & FS_IMMUTABLE_FL != 0 {
            flags &= !FS_IMMUTABLE_FL;
            if libc::ioctl(fd, libc::FS_IOC_SETFLAGS as _, &flags) != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

fn read_var(name: &str) -> Option<Vec<u8>> {
    let data = fs::read(var_path(name)).ok()?;
    (data.len() >= 4).then(|| data[4..].to_vec())
}

fn write_var(name: &str, data: &[u8]) -> Result<(), String> {
    let path = var_path(name);
    if Path::new(&path).exists() {
        clear_immutable(&path).map_err(|e| format!("{name}: can't clear immutable flag: {e}"))?;
    }
    let mut buf = ATTRS.to_le_bytes().to_vec();
    buf.extend_from_slice(data);
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .open(&path)
        .map_err(|e| format!("{name}: {e}"))?;
    // efivarfs needs attributes + data in a single write()
    let n = f.write(&buf).map_err(|e| format!("writing {name}: {e}"))?;
    if n != buf.len() {
        return Err(format!("short write to {name}"));
    }
    Ok(())
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
}

/// EFI_LOAD_OPTION for `\EFI\...\X.EFI` on the given GPT partition.
fn load_option(desc: &str, esp: &EspLocation, file: &str) -> Vec<u8> {
    let mut dp = Vec::new();
    // Hard Drive media device path (type 4, subtype 1, 42 bytes)
    dp.extend_from_slice(&[4, 1]);
    dp.extend_from_slice(&42u16.to_le_bytes());
    dp.extend_from_slice(&esp.part_number.to_le_bytes());
    dp.extend_from_slice(&esp.start_lba.to_le_bytes());
    dp.extend_from_slice(&esp.size_lba.to_le_bytes());
    dp.extend_from_slice(&esp.part_guid.to_bytes_le());
    dp.push(2); // partition format: GPT
    dp.push(2); // signature type: GUID
    // File path (type 4, subtype 4)
    let path = utf16z(file);
    dp.extend_from_slice(&[4, 4]);
    dp.extend_from_slice(&((4 + path.len()) as u16).to_le_bytes());
    dp.extend_from_slice(&path);
    // End of device path
    dp.extend_from_slice(&[0x7f, 0xff, 4, 0]);

    let mut v = Vec::new();
    v.extend_from_slice(&LOAD_OPTION_ACTIVE.to_le_bytes());
    v.extend_from_slice(&(dp.len() as u16).to_le_bytes());
    v.extend_from_slice(&utf16z(desc));
    v.extend_from_slice(&dp);
    v
}

/// Description stored in an existing BootXXXX variable.
fn entry_description(data: &[u8]) -> Option<String> {
    let units: Vec<u16> = data.get(6..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let end = units.iter().position(|&u| u == 0)?;
    Some(String::from_utf16_lossy(&units[..end]))
}

fn boot_numbers() -> Vec<u16> {
    let suffix = format!("-{GLOBAL_GUID}");
    fs::read_dir(EFIVARS)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    let hex = n.strip_prefix("Boot")?.strip_suffix(&suffix)?;
                    (hex.len() == 4).then(|| u16::from_str_radix(hex, 16).ok()).flatten()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Creates (or replaces, when reinstalling) the boot entry `desc` and puts it
/// first in BootOrder if `make_default`, last otherwise. Returns its number.
pub fn add_boot_entry(desc: &str, esp: &EspLocation, file: &str, make_default: bool) -> Result<u16, String> {
    if !available() {
        return Err("EFI variables aren't available (is efivarfs mounted?)".into());
    }
    let existing = boot_numbers();
    let num = existing
        .iter()
        .copied()
        .find(|n| read_var(&format!("Boot{n:04X}")).and_then(|d| entry_description(&d)).as_deref() == Some(desc))
        .or_else(|| (0..=0xffffu16).find(|n| !existing.contains(n)))
        .ok_or("no free boot entry number")?;
    write_var(&format!("Boot{num:04X}"), &load_option(desc, esp, file))?;

    let mut order: Vec<u16> = read_var("BootOrder")
        .map(|d| d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect())
        .unwrap_or_default();
    order.retain(|&n| n != num);
    if make_default {
        order.insert(0, num);
    } else {
        order.push(num);
    }
    let bytes: Vec<u8> = order.iter().flat_map(|n| n.to_le_bytes()).collect();
    write_var("BootOrder", &bytes)?;
    Ok(num)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_option_layout() {
        let esp = EspLocation {
            part_number: 1,
            start_lba: 2048,
            size_lba: 1048576,
            part_guid: uuid::Uuid::parse_str("c12a7328-f81f-11d2-ba4b-00a0c93ec93b").unwrap(),
        };
        let v = load_option("Wired Linux", &esp, "\\EFI\\wired\\BOOTX64.EFI");
        assert_eq!(&v[0..4], &1u32.to_le_bytes());
        let dp_len = u16::from_le_bytes([v[4], v[5]]) as usize;
        let desc_len = utf16z("Wired Linux").len();
        assert_eq!(v.len(), 6 + desc_len + dp_len);
        assert_eq!(entry_description(&v).as_deref(), Some("Wired Linux"));
        let dp = &v[6 + desc_len..];
        assert_eq!(&dp[0..4], &[4, 1, 42, 0]);
        assert_eq!(&dp[dp.len() - 4..], &[0x7f, 0xff, 4, 0]);
        // GUID is stored mixed-endian, like every EFI_GUID
        assert_eq!(&dp[24..28], &[0x28, 0x73, 0x2a, 0xc1]);
    }
}
