//! Resolve PCI vendor/device IDs to names using the system's local
//! `pci.ids` database (shipped by pciutils / hwdata).

use std::collections::HashMap;
use std::fs;

const PCI_IDS_PATHS: &[&str] = &[
    "/usr/share/hwdata/pci.ids",
    "/usr/share/misc/pci.ids",
    "/usr/share/pci.ids",
];

pub struct PciIds {
    devices: HashMap<(u16, u16), String>,
}

impl PciIds {
    pub fn load() -> Option<Self> {
        let text = PCI_IDS_PATHS
            .iter()
            .find_map(|p| fs::read(p).ok())
            .map(|b| String::from_utf8_lossy(&b).into_owned())?;
        Some(Self::parse(&text))
    }

    fn parse(text: &str) -> Self {
        let mut devices = HashMap::new();
        let mut vendor: Option<u16> = None;

        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // Class section starts after the vendor list; nothing we need there.
            if line.starts_with("C ") {
                break;
            }
            if line.starts_with("\t\t") {
                continue; // subsystem entry
            }
            if let Some(rest) = line.strip_prefix('\t') {
                if let (Some(v), Some((id, name))) = (vendor, split_id(rest)) {
                    devices.insert((v, id), name.to_string());
                }
            } else {
                vendor = split_id(line).map(|(id, _)| id);
            }
        }

        Self { devices }
    }

    pub fn device_name(&self, vendor: u16, device: u16) -> Option<&str> {
        self.devices.get(&(vendor, device)).map(String::as_str)
    }
}

fn split_id(s: &str) -> Option<(u16, &str)> {
    let (id, name) = s.split_once("  ")?;
    Some((u16::from_str_radix(id.trim(), 16).ok()?, name.trim()))
}

/// pci.ids names often look like `GP107M [GeForce MX150]`:
/// chip outside the brackets, marketing name inside.
/// Returns `(chip, model)`.
pub fn split_name(name: &str) -> (Option<String>, Option<String>) {
    match (name.find('['), name.rfind(']')) {
        (Some(open), Some(close)) if open < close => {
            let chip = name[..open].trim();
            let model = name[open + 1..close].trim();
            (
                (!chip.is_empty()).then(|| chip.to_string()),
                Some(model.to_string()),
            )
        }
        _ => (None, Some(name.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vendor_and_device() {
        let db = PciIds::parse(
            "# comment\n10de  NVIDIA Corporation\n\t1c90  GP107M [GeForce MX150]\n\t\t1028 09c1  Sub\n8086  Intel Corporation\n\t9bc4  CometLake-H GT2 [UHD Graphics]\nC 00  Unclassified\n",
        );
        assert_eq!(db.device_name(0x10de, 0x1c90), Some("GP107M [GeForce MX150]"));
        assert_eq!(db.device_name(0x8086, 0x9bc4), Some("CometLake-H GT2 [UHD Graphics]"));
        assert_eq!(db.device_name(0x8086, 0x1c90), None);
    }

    #[test]
    fn splits_chip_and_model() {
        assert_eq!(
            split_name("GP107M [GeForce MX150]"),
            (Some("GP107M".into()), Some("GeForce MX150".into()))
        );
        assert_eq!(split_name("Some GPU"), (None, Some("Some GPU".into())));
    }
}
