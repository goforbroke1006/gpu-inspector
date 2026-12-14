//! Enumerate GPUs on Windows. There is no sysfs, so ask the OS through the
//! built-in Windows PowerShell: WMI (`Win32_VideoController`) for the adapter
//! list and names, PnP device properties for the PCI location and driver,
//! and the display-adapter class key in the registry for the VRAM size
//! (`HardwareInformation.qwMemorySize`, which unlike WMI's `AdapterRAM`
//! is not capped at 4 GiB). Everything stays local.

use std::process::Command;

use crate::gpu::{Gpu, Vendor};

const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Num($v) {
  if ($null -eq $v) { return '' }
  if ($v -is [byte[]]) {
    $b = [byte[]]::new(8)
    [Array]::Copy($v, $b, [Math]::Min($v.Length, 8))
    return [BitConverter]::ToUInt64($b, 0)
  }
  return [uint64]$v
}
function Prop($id, $key) { (Get-PnpDeviceProperty -InstanceId $id -KeyName $key).Data }
foreach ($vc in Get-CimInstance Win32_VideoController) {
  $id = $vc.PNPDeviceID
  if ($id -notlike 'PCI\*') { continue }
  $mem = ''
  $drv = Prop $id 'DEVPKEY_Device_Driver'
  if ($drv) {
    $reg = Get-ItemProperty ('HKLM:\SYSTEM\CurrentControlSet\Control\Class\' + $drv)
    $mem = Num $reg.'HardwareInformation.qwMemorySize'
    if (-not $mem) { $mem = Num $reg.'HardwareInformation.MemorySize' }
  }
  if (-not $mem) { $mem = Num $vc.AdapterRAM }
  @($id, $vc.Name, (Prop $id 'DEVPKEY_Device_BusNumber'), (Prop $id 'DEVPKEY_Device_Address'),
    $mem, (Prop $id 'DEVPKEY_Device_Service'), $vc.DriverVersion) -join "`t"
}
"#;

pub fn scan() -> Vec<Gpu> {
    let Ok(out) = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(encode_command(SCRIPT))
        .output()
    else {
        return Vec::new();
    };

    let mut gpus: Vec<Gpu> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(parse_line)
        .collect();
    gpus.sort_by(|a, b| a.pci_slot.cmp(&b.pci_slot));
    gpus
}

/// One tab-separated line from `SCRIPT`:
/// PnP id, name, bus number, address, VRAM bytes, driver service, driver version.
fn parse_line(line: &str) -> Option<Gpu> {
    let fields: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
    let [pnp_id, name, bus, address, mem, service, version] = fields[..] else {
        return None;
    };

    let vendor_id = pnp_hex(pnp_id, "VEN_")?;
    let device_id = pnp_hex(pnp_id, "DEV_")?;

    let pci_slot = match (bus.parse::<u32>(), address.parse::<u32>()) {
        // PCI address: device number in the high word, function in the low.
        (Ok(bus), Ok(addr)) => format!("0000:{bus:02x}:{:02x}.{:x}", addr >> 16, addr & 0xffff),
        _ => pnp_id.to_string(),
    };

    let driver = match (service.is_empty(), version.is_empty()) {
        (true, true) => None,
        (false, true) => Some(service.to_string()),
        (true, false) => Some(version.to_string()),
        (false, false) => Some(format!("{service} {version}")),
    };

    Some(Gpu {
        pci_slot,
        vendor: Vendor::from_pci_id(vendor_id),
        vendor_id,
        device_id,
        model: (!name.is_empty()).then(|| name.to_string()),
        chip: None,
        driver,
        vram_total_bytes: mem.parse().ok().filter(|&b| b > 0),
        vram_used_bytes: None,
        shared_memory: false,
    })
}

/// `PCI\VEN_10DE&DEV_1D10&SUBSYS_...` -> the 4 hex digits after `key`.
fn pnp_hex(pnp_id: &str, key: &str) -> Option<u16> {
    let upper = pnp_id.to_ascii_uppercase();
    let start = upper.find(key)? + key.len();
    u16::from_str_radix(upper.get(start..start + 4)?, 16).ok()
}

/// `-EncodedCommand` takes base64 of UTF-16LE, which sidesteps all
/// command-line quoting issues with the script.
fn encode_command(script: &str) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_line() {
        let line = "PCI\\VEN_10DE&DEV_1D10&SUBSYS_00000000&REV_A1\\4&1\tNVIDIA GeForce MX150\t1\t0\t2147483648\tnvlddmkm\t31.0.15.5222\r";
        let gpu = parse_line(line).unwrap();
        assert_eq!(gpu.vendor, Vendor::Nvidia);
        assert_eq!(gpu.device_id, 0x1d10);
        assert_eq!(gpu.pci_slot, "0000:01:00.0");
        assert_eq!(gpu.model.as_deref(), Some("NVIDIA GeForce MX150"));
        assert_eq!(gpu.driver.as_deref(), Some("nvlddmkm 31.0.15.5222"));
        assert_eq!(gpu.vram_total_bytes, Some(2 << 30));
    }

    #[test]
    fn parses_intel_igpu_address() {
        // Device 2, function 0 -> address 0x00020000.
        let line = "PCI\\VEN_8086&DEV_5917&SUBSYS_1\\3&1\tIntel(R) UHD Graphics 620\t0\t131072\t\tigfx\t";
        let gpu = parse_line(line).unwrap();
        assert_eq!(gpu.pci_slot, "0000:00:02.0");
        assert_eq!(gpu.vram_total_bytes, None);
        assert_eq!(gpu.driver.as_deref(), Some("igfx"));
    }

    #[test]
    fn base64_matches_reference() {
        // "ab" as UTF-16LE = 61 00 62 00
        assert_eq!(encode_command("ab"), "YQBiAA==");
        assert_eq!(encode_command("abc"), "YQBiAGMA");
    }
}
