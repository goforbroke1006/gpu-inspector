//! Enumerate GPUs on macOS. There is no sysfs, so ask the built-in
//! `system_profiler SPDisplaysDataType -json`. It covers both
//! architectures:
//!
//! * Apple Silicon (arm64): one built-in Apple GPU on unified memory,
//!   with no PCI vendor/device IDs.
//! * Intel Macs (x86_64): an Intel iGPU and/or AMD/NVIDIA cards with PCI IDs,
//!   with VRAM reported either as dedicated or as shared ("Dynamic, Max").
//!
//! The JSON keys are stable across locales, unlike the text output.
//! Everything stays local.

use std::process::Command;

use crate::gpu::{Gpu, Vendor};

const APPLE_VENDOR_ID: u16 = 0x106b;

pub fn scan() -> Vec<Gpu> {
    let Ok(out) = Command::new("system_profiler")
        .args(["SPDisplaysDataType", "-json"])
        .output()
    else {
        return Vec::new();
    };
    parse(&String::from_utf8_lossy(&out.stdout))
}

fn parse(text: &str) -> Vec<Gpu> {
    let Some(root) = Json::parse(text) else {
        return Vec::new();
    };
    let Some(Json::Arr(items)) = root.get("SPDisplaysDataType") else {
        return Vec::new();
    };
    items.iter().filter_map(parse_gpu).collect()
}

fn parse_gpu(item: &Json) -> Option<Gpu> {
    let s = |key: &str| item.get(key).and_then(Json::as_str);
    let model = s("sppci_model").or_else(|| s("_name"))?.to_string();

    let vendor_id = s("spdisplays_vendor")
        .and_then(vendor_id_from_str)
        .or_else(|| vendor_id_from_str(&model))
        .unwrap_or(0);
    let device_id = s("spdisplays_device-id").and_then(parse_hex).unwrap_or(0);

    let builtin = s("sppci_bus").is_some_and(|b| b.contains("builtin"));
    let dedicated = s("spdisplays_vram").or_else(|| s("_spdisplays_vram"));
    let shared_vram = s("spdisplays_vram_shared");
    // Apple Silicon has unified memory: no VRAM key at all.
    let shared_memory =
        vendor_id == APPLE_VENDOR_ID || (dedicated.is_none() && shared_vram.is_some());

    let pci_slot = match (builtin, vendor_id == APPLE_VENDOR_ID) {
        (_, true) => "N/A (SoC)".to_string(),
        (true, false) => "Built-In".to_string(),
        (false, false) => "PCIe".to_string(),
    };

    Some(Gpu {
        pci_slot,
        vendor: Vendor::from_pci_id(vendor_id),
        vendor_id,
        device_id,
        model: Some(model),
        chip: None,
        driver: s("spdisplays_mtlgpufamilysupport")
            .or_else(|| s("spdisplays_metal"))
            .and_then(metal_name),
        vram_total_bytes: dedicated.filter(|_| !shared_memory).and_then(parse_size),
        vram_used_bytes: None,
        shared_memory,
    })
}

/// `"sppci_vendor_amd"`, `"AMD (0x1002)"`, `"Intel"`, `"Apple M2"`... -> PCI vendor ID.
fn vendor_id_from_str(s: &str) -> Option<u16> {
    if let Some(start) = s.find("(0x") {
        let hex = &s[start + 1..];
        return parse_hex(&hex[..hex.find(')')?]);
    }
    let lower = s.to_ascii_lowercase();
    [
        ("apple", APPLE_VENDOR_ID),
        ("nvidia", 0x10de),
        ("intel", 0x8086),
        ("amd", 0x1002),
        ("radeon", 0x1002),
        ("ati", 0x1002),
    ]
    .iter()
    .find(|(name, _)| lower.contains(name))
    .map(|&(_, id)| id)
}

fn parse_hex(s: &str) -> Option<u16> {
    u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

/// `"4 GB"`, `"1536 MB"` -> bytes.
fn parse_size(s: &str) -> Option<u64> {
    let mut parts = s.split_whitespace();
    let n: u64 = parts.next()?.parse().ok()?;
    let mult = match parts.next()?.to_ascii_uppercase().as_str() {
        "KB" => 1 << 10,
        "MB" => 1 << 20,
        "GB" => 1 << 30,
        "TB" => 1 << 40,
        _ => return None,
    };
    Some(n * mult)
}

/// `"spdisplays_metal3"` -> `"Metal 3"`; any other Metal value -> `"Metal"`.
fn metal_name(s: &str) -> Option<String> {
    let rest = s.strip_prefix("spdisplays_").unwrap_or(s).strip_prefix("metal")?;
    Some(if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
        format!("Metal {rest}")
    } else {
        "Metal".into()
    })
}

/// Just enough JSON to read `system_profiler` output without a dependency.
#[derive(Debug)]
enum Json {
    Null,
    Bool(#[allow(dead_code)] bool),
    Num(#[allow(dead_code)] f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Option<Json> {
        let mut p = Parser { s: text.as_bytes(), i: 0 };
        let v = p.value()?;
        p.ws();
        (p.i == p.s.len()).then_some(v)
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        let ok = self.s[self.i..].starts_with(lit.as_bytes());
        if ok {
            self.i += lit.len();
        }
        ok
    }

    fn value(&mut self) -> Option<Json> {
        self.ws();
        match *self.s.get(self.i)? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::Str),
            b't' if self.eat("true") => Some(Json::Bool(true)),
            b'f' if self.eat("false") => Some(Json::Bool(false)),
            b'n' if self.eat("null") => Some(Json::Null),
            _ => self.number(),
        }
    }

    fn object(&mut self) -> Option<Json> {
        self.i += 1;
        let mut fields = Vec::new();
        self.ws();
        if self.eat("}") {
            return Some(Json::Obj(fields));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if !self.eat(":") {
                return None;
            }
            fields.push((key, self.value()?));
            self.ws();
            if self.eat("}") {
                return Some(Json::Obj(fields));
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    fn array(&mut self) -> Option<Json> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.eat("]") {
            return Some(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.ws();
            if self.eat("]") {
                return Some(Json::Arr(items));
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat("\"") {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode_escape()?,
                        _ => return None,
                    };
                    let mut buf = [0; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }

    fn unicode_escape(&mut self) -> Option<char> {
        let hi = self.hex4()?;
        if (0xd800..0xdc00).contains(&hi) && self.eat("\\u") {
            let lo = self.hex4()?;
            return char::from_u32(0x10000 + ((hi - 0xd800) << 10) + (lo.wrapping_sub(0xdc00) & 0x3ff));
        }
        Some(char::from_u32(hi).unwrap_or('\u{fffd}'))
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.i;
        while self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
        {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok().map(Json::Num)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPLE_SILICON: &str = r#"{
      "SPDisplaysDataType" : [
        {
          "_name" : "Apple M1 Pro",
          "spdisplays_mtlgpufamilysupport" : "spdisplays_metal3",
          "spdisplays_ndrvs" : [
            { "_name" : "Color LCD", "spdisplays_main" : "spdisplays_yes", "_spdisplays_pixels" : "3456 x 2234" }
          ],
          "spdisplays_vendor" : "sppci_vendor_Apple",
          "sppci_bus" : "spdisplays_builtin",
          "sppci_cores" : "16",
          "sppci_device_type" : "spdisplays_gpu",
          "sppci_model" : "Apple M1 Pro"
        }
      ]
    }"#;

    const INTEL_MAC: &str = r#"{
      "SPDisplaysDataType" : [
        {
          "_name" : "kHW_IntelUHDGraphics630Item",
          "spdisplays_automatic_graphics_switching" : "spdisplays_supported",
          "spdisplays_device-id" : "0x3e9b",
          "spdisplays_metal" : "spdisplays_metalfeaturesetfamily12",
          "spdisplays_vendor" : "sppci_vendor_intel",
          "spdisplays_vram_shared" : "1536 MB",
          "sppci_bus" : "spdisplays_builtin",
          "sppci_model" : "Intel UHD Graphics 630"
        },
        {
          "_name" : "AMD Radeon Pro 5500M",
          "spdisplays_device-id" : "0x7340",
          "spdisplays_mtlgpufamilysupport" : "spdisplays_metal2",
          "spdisplays_vendor" : "sppci_vendor_amd",
          "spdisplays_vram" : "4 GB",
          "sppci_bus" : "spdisplays_pcie_device",
          "sppci_model" : "AMD Radeon Pro 5500M",
          "sppci_pcie_width" : "x16"
        }
      ]
    }"#;

    #[test]
    fn parses_apple_silicon() {
        let gpus = parse(APPLE_SILICON);
        assert_eq!(gpus.len(), 1);
        let g = &gpus[0];
        assert_eq!(g.vendor, Vendor::Apple);
        assert_eq!(g.model.as_deref(), Some("Apple M1 Pro"));
        assert_eq!(g.driver.as_deref(), Some("Metal 3"));
        assert!(g.shared_memory);
        assert_eq!(g.vram_total_bytes, None);
    }

    #[test]
    fn parses_intel_mac_with_dgpu() {
        let gpus = parse(INTEL_MAC);
        assert_eq!(gpus.len(), 2);

        let igpu = &gpus[0];
        assert_eq!(igpu.vendor, Vendor::Intel);
        assert_eq!(igpu.device_id, 0x3e9b);
        assert_eq!(igpu.pci_slot, "Built-In");
        assert!(igpu.shared_memory);

        let dgpu = &gpus[1];
        assert_eq!(dgpu.vendor, Vendor::Amd);
        assert_eq!((dgpu.vendor_id, dgpu.device_id), (0x1002, 0x7340));
        assert_eq!(dgpu.pci_slot, "PCIe");
        assert!(!dgpu.shared_memory);
        assert_eq!(dgpu.vram_total_bytes, Some(4 << 30));
        assert_eq!(dgpu.driver.as_deref(), Some("Metal 2"));
    }

    #[test]
    fn vendor_from_text() {
        assert_eq!(vendor_id_from_str("NVIDIA (0x10de)"), Some(0x10de));
        assert_eq!(vendor_id_from_str("sppci_vendor_nvidia"), Some(0x10de));
        assert_eq!(vendor_id_from_str("Apple M3"), Some(APPLE_VENDOR_ID));
    }

    #[test]
    fn handles_garbage() {
        assert!(parse("").is_empty());
        assert!(parse("{\"SPDisplaysDataType\": [").is_empty());
        assert_eq!(Json::parse(r#""aé\n""#).unwrap().as_str(), Some("aé\n"));
    }
}
