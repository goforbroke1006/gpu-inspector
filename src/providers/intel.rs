//! Intel: integrated GPUs (on the root PCI bus 00) have no dedicated VRAM,
//! they carve memory out of system RAM. Discrete Arc cards are not handled yet.

use crate::gpu::{Gpu, Vendor};

pub fn enrich(gpus: &mut [Gpu]) {
    for gpu in gpus.iter_mut().filter(|g| g.vendor == Vendor::Intel) {
        // Windows reports a small "dedicated" carve-out for these; it is
        // still system RAM, so treat it as shared.
        if is_root_bus(&gpu.pci_slot) {
            gpu.shared_memory = true;
        }
    }
}

/// `0000:00:02.0` -> bus `00`.
fn is_root_bus(pci_slot: &str) -> bool {
    pci_slot.split(':').nth(1) == Some("00")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_root_bus() {
        assert!(is_root_bus("0000:00:02.0"));
        assert!(!is_root_bus("0000:03:00.0"));
    }
}
