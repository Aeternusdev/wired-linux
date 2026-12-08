//! Hardware detection for package choices.

use std::fs;

pub fn console_font() -> &'static str {
    let size = fs::read_to_string("/sys/class/graphics/fb0/virtual_size").unwrap_or_default();
    let mut it = size.trim().split(',').filter_map(|n| n.parse::<u64>().ok());
    match (it.next(), it.next()) {
        (Some(x), Some(y)) if (x / 8) * (y / 16) / 1000 > 20 => "ter-v32n",
        _ => "ter-v16n",
    }
}

/// PCI devices from `vendor` whose class starts with `class` (hex, e.g. "0x03" = display).
fn pci(vendor: &str, class: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/sys/bus/pci/devices") else { return out };
    for e in rd.flatten() {
        let p = e.path();
        let read = |f: &str| fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        if read("vendor") == vendor && read("class").starts_with(class) {
            out.push(format!("{} (device {})", e.file_name().to_string_lossy(), read("device")));
        }
    }
    out.sort();
    out
}

/// AMD/ATI display controllers.
pub fn amd_gpus() -> Vec<String> {
    pci("0x1002", "0x03")
}

/// An AMD CPU (its microcode ships in linux-firmware-amd too).
pub fn amd_cpu() -> bool {
    fs::read_to_string("/proc/cpuinfo").map(|s| s.contains("AuthenticAMD")).unwrap_or(false)
}

/// An Intel display controller (i915/xe).
pub fn intel_gpu() -> bool {
    !pci("0x8086", "0x03").is_empty()
}

/// Void firmware packages this machine needs, besides linux-firmware-network (always
/// installed: Wi-Fi, Bluetooth and NIC blobs for Intel, Atheros, MediaTek, Realtek...).
pub fn firmware_packages() -> Vec<&'static str> {
    let mut pkgs = Vec::new();
    if !amd_gpus().is_empty() || amd_cpu() {
        pkgs.push("linux-firmware-amd"); // amdgpu + AMD CPU microcode
    }
    if !pci("0x8086", "0x03").is_empty() {
        pkgs.push("linux-firmware-intel"); // i915/xe GuC, HuC, DMC
    }
    if !pci("0x10de", "0x03").is_empty() {
        pkgs.push("linux-firmware-nvidia"); // nouveau (GSP on Turing and newer)
    }
    if !pci("0x14e4", "0x028").is_empty() {
        pkgs.push("linux-firmware-broadcom"); // brcmfmac Wi-Fi
    }
    pkgs
}
