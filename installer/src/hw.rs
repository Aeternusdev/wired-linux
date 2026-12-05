//! Hardware detection for package choices.

use std::fs;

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

/// An AMD CPU (its microcode ships in linux-firmware-amd too).
pub fn amd_cpu() -> bool {
    fs::read_to_string("/proc/cpuinfo").map(|s| s.contains("AuthenticAMD")).unwrap_or(false)
}

/// Release of the running kernel (the live system's), e.g. "7.3.0-wired".
pub fn kernel_release() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/osrelease").ok().map(|s| s.trim().to_string())
}
