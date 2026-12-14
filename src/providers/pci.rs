//! Enumerate display-class PCI devices via sysfs (Linux).

use std::fs;
use std::path::Path;

use crate::gpu::{Gpu, Vendor};

const PCI_DEVICES: &str = "/sys/bus/pci/devices";
/// PCI base class 0x03 = display controller (VGA, XGA, 3D, other).
const PCI_CLASS_DISPLAY: u32 = 0x03;

pub fn scan() -> Vec<Gpu> {
    let Ok(entries) = fs::read_dir(PCI_DEVICES) else {
        return Vec::new();
    };

    let mut gpus: Vec<Gpu> = entries
        .flatten()
        .filter_map(|entry| read_device(&entry.path()))
        .collect();

    gpus.sort_by(|a, b| a.pci_slot.cmp(&b.pci_slot));
    gpus
}

fn read_device(path: &Path) -> Option<Gpu> {
    let class = read_hex(&path.join("class"))?;
    if class >> 16 != PCI_CLASS_DISPLAY {
        return None;
    }

    let vendor_id = read_hex(&path.join("vendor"))? as u16;
    let device_id = read_hex(&path.join("device"))? as u16;
    let driver = fs::read_link(path.join("driver"))
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

    Some(Gpu {
        pci_slot: path.file_name()?.to_string_lossy().into_owned(),
        vendor: Vendor::from_pci_id(vendor_id),
        vendor_id,
        device_id,
        model: None,
        chip: None,
        driver,
        vram_total_bytes: None,
        vram_used_bytes: None,
        shared_memory: false,
    })
}

pub fn read_hex(path: &Path) -> Option<u32> {
    let s = fs::read_to_string(path).ok()?;
    u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

pub fn read_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}
