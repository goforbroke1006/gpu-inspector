//! NVIDIA: query the locally installed `nvidia-smi` (proprietary driver).
//! If it is missing (e.g. nouveau driver), GPUs keep their PCI-only info.

use std::process::Command;

use crate::gpu::{Gpu, Vendor};

const MIB: u64 = 1024 * 1024;

pub fn enrich(gpus: &mut [Gpu]) {
    let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=pci.bus_id,name,memory.total,memory.used",
            "--format=csv,noheader,nounits",
        ])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }

    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let [bus_id, name, total, used] = fields[..] else {
            continue;
        };
        let slot = normalize_bus_id(bus_id);
        let Some(gpu) = gpus
            .iter_mut()
            .find(|g| g.vendor == Vendor::Nvidia && g.pci_slot == slot)
        else {
            continue;
        };

        gpu.model = Some(name.to_string());
        gpu.vram_total_bytes = total.parse::<u64>().ok().map(|v| v * MIB);
        gpu.vram_used_bytes = used.parse::<u64>().ok().map(|v| v * MIB);
    }
}

/// nvidia-smi prints `00000000:01:00.0`; sysfs uses `0000:01:00.0`.
fn normalize_bus_id(id: &str) -> String {
    let id = id.to_ascii_lowercase();
    match id.split_once(':') {
        Some((domain, rest)) if domain.len() > 4 => {
            format!("{}:{rest}", &domain[domain.len() - 4..])
        }
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_bus_id() {
        assert_eq!(normalize_bus_id("00000000:01:00.0"), "0000:01:00.0");
        assert_eq!(normalize_bus_id("0000:0A:00.0"), "0000:0a:00.0");
    }
}
