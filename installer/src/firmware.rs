//! GPU firmware for the installed system.
//!
//! Wired's kernel has amdgpu built in, so the driver probes before the root
//! partition is mounted and can't read /lib/firmware from it. Instead Limine
//! loads a tiny uncompressed cpio (`wired-fw.cpio`, firmware only, no /init)
//! as the initramfs: the kernel unpacks it, amdgpu finds its blobs there, and
//! since there's no /init the kernel goes on to mount `root=` as usual.
//!
//! Which blobs? The live ISO carries the whole amdgpu/ set. The kernel just
//! read the ones this GPU needs, and reading a file updates its atime, while
//! files nobody touched keep atime == mtime (as unpacked from the live cpio).
//! So: AMD GPU present -> the files it read; if none look read (booted with
//! nomodeset, odd clock...) -> the whole set, which always works.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const FW_DIR: &str = "/lib/firmware";
const AMDGPU: &str = "amdgpu";

pub struct Selection {
    /// paths relative to /lib/firmware, e.g. "amdgpu/polaris12_mc.bin.zst"
    pub files: Vec<String>,
    pub bytes: u64,
    /// human-readable explanation for the install log
    pub why: String,
}

/// PCI display controllers made by AMD/ATI (vendor 0x1002, class 0x03xxxx).
pub fn amd_gpus() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/sys/bus/pci/devices") else { return out };
    for e in rd.flatten() {
        let p = e.path();
        let read = |f: &str| fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        if read("vendor") == "0x1002" && read("class").starts_with("0x03") {
            out.push(format!("{} (device {})", e.file_name().to_string_lossy(), read("device")));
        }
    }
    out.sort();
    out
}

/// The firmware the installed system needs, or None if it needs none.
pub fn select() -> Option<Selection> {
    let gpus = amd_gpus();
    if gpus.is_empty() {
        return None;
    }
    let dir = Path::new(FW_DIR).join(AMDGPU);
    let mut all: Vec<(String, u64, bool)> = Vec::new(); // (relative path, size, was read)
    for e in fs::read_dir(&dir).ok()?.flatten() {
        let Ok(md) = e.metadata() else { continue };
        if !md.is_file() {
            continue;
        }
        let read = (md.atime(), md.atime_nsec()) != (md.mtime(), md.mtime_nsec());
        all.push((format!("{AMDGPU}/{}", e.file_name().to_string_lossy()), md.len(), read));
    }
    if all.is_empty() {
        return None;
    }
    all.sort();
    let used: Vec<&(String, u64, bool)> = all.iter().filter(|f| f.2).collect();
    let (picked, why): (Vec<&(String, u64, bool)>, String) = if used.is_empty() {
        (
            all.iter().collect(),
            format!("AMD GPU {}: no firmware was loaded by this live session, taking all of amdgpu/", gpus.join(", ")),
        )
    } else {
        (used, format!("AMD GPU {}: taking the firmware it loaded", gpus.join(", ")))
    };
    Some(Selection {
        bytes: picked.iter().map(|f| f.1).sum(),
        files: picked.into_iter().map(|f| f.0.clone()).collect(),
        why,
    })
}

/// Writes an uncompressed "newc" cpio with lib/firmware/<files> to `out`.
/// Files are read with O_NOATIME, so a second wired-install run still sees
/// which blobs the kernel used.
pub fn write_cpio(sel: &Selection, out: &Path) -> Result<(), String> {
    let mut w = Vec::<u8>::with_capacity(sel.bytes as usize + 64 * 1024);
    let mut ino = 1u32;
    let mut dirs: Vec<String> = vec!["lib".into(), "lib/firmware".into()];
    for f in &sel.files {
        if let Some(parent) = Path::new(f).parent().filter(|p| !p.as_os_str().is_empty()) {
            let d = format!("lib/firmware/{}", parent.display());
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    for d in &dirs {
        cpio_entry(&mut w, ino, 0o040755, d, &[]);
        ino += 1;
    }
    for f in &sel.files {
        let src: PathBuf = Path::new(FW_DIR).join(f);
        let mut file = open_noatime(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| format!("{}: {e}", src.display()))?;
        cpio_entry(&mut w, ino, 0o100644, &format!("lib/firmware/{f}"), &data);
        ino += 1;
    }
    cpio_entry(&mut w, 0, 0, "TRAILER!!!", &[]);
    let mut o = File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    o.write_all(&w).and_then(|_| o.sync_all()).map_err(|e| format!("{}: {e}", out.display()))
}

fn open_noatime(p: &Path) -> std::io::Result<File> {
    // O_NOATIME needs the file owner or CAP_FOWNER; fall back to a plain open
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOATIME)
        .open(p)
        .or_else(|_| File::open(p))
}

fn cpio_entry(w: &mut Vec<u8>, ino: u32, mode: u32, name: &str, data: &[u8]) {
    let nlink = if mode & 0o040000 != 0 { 2 } else { 1 };
    let fields = [
        ino,
        mode,
        0, // uid
        0, // gid
        if mode == 0 { 1 } else { nlink },
        0, // mtime
        data.len() as u32,
        0, // devmajor
        0, // devminor
        0, // rdevmajor
        0, // rdevminor
        name.len() as u32 + 1,
        0, // check
    ];
    w.extend_from_slice(b"070701");
    for f in fields {
        w.extend_from_slice(format!("{f:08X}").as_bytes());
    }
    w.extend_from_slice(name.as_bytes());
    w.push(0);
    pad4(w);
    w.extend_from_slice(data);
    pad4(w);
}

fn pad4(w: &mut Vec<u8>) {
    while w.len() % 4 != 0 {
        w.push(0);
    }
}
