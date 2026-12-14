//! NVIDIA with the open-source nouveau driver: ask the kernel for VRAM
//! via the DRM_NOUVEAU_GETPARAM ioctl on the GPU's render node.
//! Render nodes are normally accessible to the logged-in user, no root needed.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use crate::gpu::{Gpu, Vendor};

/// DRM_IOWR(DRM_COMMAND_BASE + DRM_NOUVEAU_GETPARAM, struct drm_nouveau_getparam)
#[cfg(target_os = "linux")]
const DRM_IOCTL_NOUVEAU_GETPARAM: u64 = 0xC010_6440;
/// VRAM available to userspace, bytes.
const NOUVEAU_GETPARAM_FB_SIZE: u64 = 8;
/// VRAM currently in use, bytes (kernel 6.6+).
const NOUVEAU_GETPARAM_VRAM_USED: u64 = 19;

pub fn enrich(gpus: &mut [Gpu]) {
    for gpu in gpus
        .iter_mut()
        .filter(|g| g.vendor == Vendor::Nvidia && g.driver.as_deref() == Some("nouveau"))
    {
        if gpu.vram_total_bytes.is_some() {
            continue;
        }
        let Some(node) = render_node(&gpu.pci_slot) else {
            continue;
        };
        gpu.vram_total_bytes = get_param(&node, NOUVEAU_GETPARAM_FB_SIZE);
        gpu.vram_used_bytes = get_param(&node, NOUVEAU_GETPARAM_VRAM_USED);
    }
}

/// `/sys/bus/pci/devices/<slot>/drm/renderD*` -> `/dev/dri/renderD*`
fn render_node(pci_slot: &str) -> Option<PathBuf> {
    let drm = Path::new("/sys/bus/pci/devices").join(pci_slot).join("drm");
    fs::read_dir(drm).ok()?.flatten().find_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        name.starts_with("renderD")
            .then(|| Path::new("/dev/dri").join(name))
    })
}

#[cfg(target_os = "linux")]
fn get_param(node: &Path, param: u64) -> Option<u64> {
    use std::os::fd::AsRawFd;

    #[repr(C)]
    struct DrmNouveauGetparam {
        param: u64,
        value: u64,
    }

    unsafe extern "C" {
        fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
    }

    let file = OpenOptions::new().read(true).write(true).open(node).ok()?;
    let mut arg = DrmNouveauGetparam { param, value: 0 };
    // SAFETY: valid open fd, and `arg` matches the kernel's struct layout.
    let rc = unsafe {
        ioctl(
            file.as_raw_fd(),
            DRM_IOCTL_NOUVEAU_GETPARAM as std::ffi::c_ulong,
            &mut arg as *mut DrmNouveauGetparam,
        )
    };
    (rc == 0).then_some(arg.value)
}

#[cfg(not(target_os = "linux"))]
fn get_param(_node: &Path, _param: u64) -> Option<u64> {
    let _ = OpenOptions::new();
    None
}
