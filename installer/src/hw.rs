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

/// USB devices from `vendor` (4 hex digits, e.g. "0bda").
fn usb(vendor: &str) -> bool {
    let Ok(rd) = fs::read_dir("/sys/bus/usb/devices") else { return false };
    rd.flatten().any(|e| fs::read_to_string(e.path().join("idVendor")).is_ok_and(|v| v.trim() == vendor))
}

/// The CPU's vendor string, e.g. "AuthenticAMD".
fn cpu_vendor() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("vendor_id").map(|v| v.trim_start_matches([' ', '\t', ':']).to_string())))
        .unwrap_or_default()
}

/// AMD/ATI display controllers.
pub fn amd_gpus() -> Vec<String> {
    pci("0x1002", "0x03")
}

/// An Intel display controller (i915/xe).
pub fn intel_gpu() -> bool {
    !pci("0x8086", "0x03").is_empty()
}

/// An NVIDIA display controller (nouveau).
pub fn nvidia_gpu() -> bool {
    !pci("0x10de", "0x03").is_empty()
}

/// Arch firmware and microcode packages this machine needs. linux-firmware-realtek is always
/// in: Realtek network chips are everywhere (r8169 loads its firmware at link-up), USB Wi-Fi
/// too, and it's small. Wi-Fi is class 0x0280 on PCI; USB adapters go by vendor.
pub fn firmware_packages() -> Vec<&'static str> {
    let mut pkgs = vec!["linux-firmware-realtek"];
    let wifi = |vendor: &str| !pci(vendor, "0x028").is_empty();
    if !amd_gpus().is_empty() {
        pkgs.push("linux-firmware-amdgpu");
    }
    // i915/xe GuC, HuC and DMC; iwlwifi; Intel Bluetooth (USB 8087)
    if intel_gpu() || wifi("0x8086") || usb("8087") {
        pkgs.push("linux-firmware-intel");
    }
    if nvidia_gpu() {
        pkgs.push("linux-firmware-nvidia"); // nouveau (GSP on Turing and newer)
    }
    if wifi("0x14e4") {
        pkgs.push("linux-firmware-broadcom"); // brcmfmac
    }
    // ath9k/ath10k (Atheros), ath11k/ath12k (Qualcomm)
    if wifi("0x168c") || wifi("0x17cb") || usb("0cf3") {
        pkgs.push("linux-firmware-atheros");
    }
    if wifi("0x14c3") || usb("0e8d") {
        pkgs.push("linux-firmware-mediatek");
    }
    // early microcode: dracut puts it in the initramfs
    match cpu_vendor().as_str() {
        "AuthenticAMD" => pkgs.push("amd-ucode"),
        "GenuineIntel" => pkgs.push("intel-ucode"),
        _ => {}
    }
    pkgs
}
