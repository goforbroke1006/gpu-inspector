//! AMD: the amdgpu driver exposes VRAM counters directly in sysfs.

use std::path::Path;

use super::pci::read_u64;
use crate::gpu::{Gpu, Vendor};

pub fn enrich(gpus: &mut [Gpu]) {
    for gpu in gpus.iter_mut().filter(|g| g.vendor == Vendor::Amd) {
        // Already known from another source (e.g. the Windows registry).
        if gpu.vram_total_bytes.is_some() {
            continue;
        }
        let dev = Path::new("/sys/bus/pci/devices").join(&gpu.pci_slot);
        gpu.vram_total_bytes = read_u64(&dev.join("mem_info_vram_total"));
        gpu.vram_used_bytes = read_u64(&dev.join("mem_info_vram_used"));
    }
}
