mod gpu;
mod providers;

use gpu::Gpu;

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

fn main() {
    println!("GPU Inspector v{}", env!("CARGO_PKG_VERSION"));

    let gpus = providers::detect();

    for (i, gpu) in gpus.iter().enumerate() {
        println!();
        print_gpu(i, gpu);
    }

    println!();
    print_summary(&gpus);
}

fn print_gpu(index: usize, gpu: &Gpu) {
    println!("GPU #{index}");
    row("Vendor:", gpu.vendor.to_string());
    row("Model:", opt(gpu.model.as_deref()));
    row("Chip:", opt(gpu.chip.as_deref()));
    row("PCI ID:", format!("{:04x}:{:04x}", gpu.vendor_id, gpu.device_id));
    row("PCI slot:", gpu.pci_slot.clone());
    row("Driver:", opt(gpu.driver.as_deref()));
    if gpu.shared_memory {
        row("VRAM:", "Shared with system RAM".into());
        row("Free VRAM:", "N/A".into());
    } else {
        row("VRAM:", mib(gpu.vram_total_bytes));
        row("Free VRAM:", mib(gpu.vram_free_bytes()));
    }
}

fn print_summary(gpus: &[Gpu]) {
    println!("SUMMARY");
    row("GPUs:", gpus.len().to_string());
    // Integrated GPUs have no VRAM of their own; leave them out of the totals.
    let dedicated = || gpus.iter().filter(|g| !g.shared_memory);
    row("Total VRAM:", mib_sum(dedicated().map(|g| g.vram_total_bytes)));
    row("Free VRAM:", mib_sum(dedicated().map(Gpu::vram_free_bytes)));
}

fn row(label: &str, value: String) {
    println!("{label:<17}{value}");
}

fn opt(v: Option<&str>) -> String {
    v.unwrap_or("Unknown").to_string()
}

fn mib(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "Unknown".into(), |b| format!("{} MiB", b / MIB))
}

/// Sum of known values; marks the result as partial if some GPUs are unknown.
fn mib_sum(values: impl Iterator<Item = Option<u64>>) -> String {
    let (mut sum, mut known, mut unknown) = (0u64, 0, 0);
    for v in values {
        match v {
            Some(b) => {
                sum += b;
                known += 1;
            }
            None => unknown += 1,
        }
    }
    match (known, unknown) {
        (0, _) => "Unknown".into(),
        (_, 0) => human(sum),
        _ => format!("{} (+{unknown} GPU(s) unknown)", human(sum)),
    }
}

/// Whole GiB when large enough, otherwise MiB (a 2 GiB card minus a few KiB
/// would otherwise round down to "1 GiB").
fn human(bytes: u64) -> String {
    if bytes >= 8 * GIB {
        format!("{} GiB", bytes / GIB)
    } else {
        format!("{} MiB", bytes / MIB)
    }
}
