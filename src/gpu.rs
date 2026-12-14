use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Other(u16),
}

impl Vendor {
    pub fn from_pci_id(id: u16) -> Self {
        match id {
            0x10de => Vendor::Nvidia,
            0x1002 | 0x1022 => Vendor::Amd,
            0x8086 => Vendor::Intel,
            0x106b => Vendor::Apple,
            other => Vendor::Other(other),
        }
    }
}

impl fmt::Display for Vendor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Vendor::Nvidia => write!(f, "NVIDIA"),
            Vendor::Amd => write!(f, "AMD"),
            Vendor::Intel => write!(f, "Intel"),
            Vendor::Apple => write!(f, "Apple"),
            Vendor::Other(id) => write!(f, "Unknown (0x{id:04x})"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Gpu {
    pub pci_slot: String,
    pub vendor: Vendor,
    pub vendor_id: u16,
    pub device_id: u16,
    /// Marketing name, e.g. "GeForce MX150".
    pub model: Option<String>,
    /// Chip / die name, e.g. "GP107M".
    pub chip: Option<String>,
    pub driver: Option<String>,
    pub vram_total_bytes: Option<u64>,
    pub vram_used_bytes: Option<u64>,
    /// Integrated GPU that uses system RAM instead of dedicated VRAM.
    pub shared_memory: bool,
}

impl Gpu {
    pub fn vram_free_bytes(&self) -> Option<u64> {
        Some(self.vram_total_bytes?.saturating_sub(self.vram_used_bytes?))
    }
}
