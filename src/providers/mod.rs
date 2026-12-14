//! Local GPU discovery. Everything here reads only from this machine
//! (sysfs / Windows WMI and registry / macOS system_profiler, local files, locally installed
//! vendor tools) — no network.

pub mod amd;
pub mod intel;
pub mod macos;
pub mod nouveau;
pub mod nvidia;
pub mod pci;
pub mod pci_ids;
pub mod windows;

use crate::gpu::{Gpu, Vendor};

/// Discover all GPUs on the local machine and enrich them with
/// vendor-specific details where available.
pub fn detect() -> Vec<Gpu> {
    let mut gpus = if cfg!(windows) {
        windows::scan()
    } else if cfg!(target_os = "macos") {
        macos::scan()
    } else {
        pci::scan()
    };
    let names = pci_ids::PciIds::load();

    for gpu in &mut gpus {
        if let Some(name) = names
            .as_ref()
            .and_then(|db| db.device_name(gpu.vendor_id, gpu.device_id))
        {
            let (chip, model) = pci_ids::split_name(name);
            gpu.chip = chip;
            gpu.model = model;
        }
    }

    if gpus.iter().any(|g| g.vendor == Vendor::Nvidia) {
        nvidia::enrich(&mut gpus);
        nouveau::enrich(&mut gpus);
    }
    amd::enrich(&mut gpus);
    intel::enrich(&mut gpus);

    gpus
}
