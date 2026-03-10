//! Configuration structures and KB1 codec
//!
//! This module handles device configuration, including the KB1 format used by
//! the CWBridge web configurator and firmware. The KB1 format consists of:
//! - Base64url encoded payload (2 version bytes + 26 config struct bytes)
//! - CRC16-CCITT checksum
//!
//! Format: `KB1:<base64url>:<4-hex-crc>`

use crate::input::Trigger;

/// Runtime configuration shared between threads
#[derive(Clone)]
pub struct SharedConfig {
    pub frequency: f32,
    pub volume: f32,
    pub dit_trigger: Trigger,
    pub dah_trigger: Trigger,
    pub dit_name: String,
    pub dah_name: String,
}

/// Device configuration parsed from KB1 or device query
pub struct DeviceConfig {
    pub emulation_mode: u8,
    pub left_key_code: u8,
    pub right_key_code: u8,
    pub frequency: f32,
    pub volume: f32,
    pub dit: String,
    pub dah: String,
    /// Full KB1 payload (2 version bytes + 26 struct bytes) for roundtrip preservation
    pub payload: Option<Vec<u8>>,
}

/// Base64url alphabet (matches firmware encoding)
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Decode base64url string to bytes
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut tbl = [255u8; 128];
    for (i, &ch) in B64.iter().enumerate() {
        tbl[ch as usize] = i as u8;
    }
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let v0 = *tbl.get(*bytes.get(i)? as usize)? as u32;
        i += 1;
        if v0 == 255 {
            return None;
        }
        let v1 = if i < bytes.len() {
            *tbl.get(*bytes.get(i)? as usize)? as u32
        } else {
            255
        };
        i += 1;
        if v1 == 255 {
            return None;
        }
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if i >= bytes.len() {
            break;
        }
        let v2 = *tbl.get(*bytes.get(i)? as usize)? as u32;
        i += 1;
        if v2 == 255 {
            break;
        }
        out.push((((v1 & 0xF) << 4) | (v2 >> 2)) as u8);
        if i >= bytes.len() {
            break;
        }
        let v3 = *tbl.get(*bytes.get(i)? as usize)? as u32;
        i += 1;
        if v3 == 255 {
            break;
        }
        out.push((((v2 & 0x3) << 6) | v3) as u8);
    }
    Some(out)
}

/// Encode bytes to base64url string
fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() {
            bytes[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < bytes.len() {
            bytes[i + 2] as u32
        } else {
            0
        };
        let v = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((v >> 18) & 63) as usize] as char);
        out.push(B64[((v >> 12) & 63) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(B64[((v >> 6) & 63) as usize] as char);
        }
        if i + 2 < bytes.len() {
            out.push(B64[(v & 63) as usize] as char);
        }
        i += 3;
    }
    out
}

/// Calculate CRC16-CCITT checksum
fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Map CWBridge config byte (Arduino HID key code / ASCII) to a trigger name
pub fn keycode_to_trigger_name(code: u8) -> Option<String> {
    match code {
        // Printable ASCII
        0x20 => Some("space".into()),
        0x21..=0x7E => Some(String::from(code as char)),
        // Arduino modifier keys
        0x80 => Some("lctrl".into()),
        0x81 => Some("lshift".into()),
        0x82 => Some("lalt".into()),
        0x83 => Some("lgui".into()),
        0x84 => Some("rctrl".into()),
        0x85 => Some("rshift".into()),
        0x86 => Some("ralt".into()),
        0x87 => Some("rgui".into()),
        // Arduino special keys
        0xB0 => Some("enter".into()),
        0xB1 => Some("esc".into()),
        0xB2 => Some("backspace".into()),
        0xB3 => Some("tab".into()),
        0xD1 => Some("insert".into()),
        0xD2 => Some("home".into()),
        0xD3 => Some("pageup".into()),
        0xD4 => Some("delete".into()),
        0xD5 => Some("end".into()),
        0xD6 => Some("pagedown".into()),
        0xD7 => Some("right".into()),
        0xD8 => Some("left".into()),
        0xD9 => Some("down".into()),
        0xDA => Some("up".into()),
        0xC2 => Some("f1".into()),
        0xC3 => Some("f2".into()),
        0xC4 => Some("f3".into()),
        0xC5 => Some("f4".into()),
        0xC6 => Some("f5".into()),
        0xC7 => Some("f6".into()),
        0xC8 => Some("f7".into()),
        0xC9 => Some("f8".into()),
        0xCA => Some("f9".into()),
        0xCB => Some("f10".into()),
        0xCC => Some("f11".into()),
        0xCD => Some("f12".into()),
        0xCE => Some("printscreen".into()),
        0xCF => Some("scrolllock".into()),
        0xD0 => Some("pause".into()),
        0xF0 => Some("f13".into()),
        0xF1 => Some("f14".into()),
        0xF2 => Some("f15".into()),
        0xF3 => Some("f16".into()),
        0xF4 => Some("f17".into()),
        0xF5 => Some("f18".into()),
        0xF6 => Some("f19".into()),
        0xF7 => Some("f20".into()),
        0xF8 => Some("f21".into()),
        0xF9 => Some("f22".into()),
        0xFA => Some("f23".into()),
        0xFB => Some("f24".into()),
        _ => None,
    }
}

/// Map trigger name to CWBridge config byte
pub fn trigger_name_to_keycode(name: &str) -> Option<u8> {
    let n = name.trim().to_lowercase();
    match n.as_str() {
        "space" => Some(0x20),
        "lctrl" | "ctrl" => Some(0x80),
        "lshift" | "shift" => Some(0x81),
        "lalt" | "alt" | "option" => Some(0x82),
        "lgui" | "gui" | "cmd" | "win" | "meta" => Some(0x83),
        "rctrl" => Some(0x84),
        "rshift" => Some(0x85),
        "ralt" | "altgr" => Some(0x86),
        "rgui" | "rmeta" => Some(0x87),
        "enter" | "return" => Some(0xB0),
        "esc" | "escape" => Some(0xB1),
        "backspace" => Some(0xB2),
        "tab" => Some(0xB3),
        "insert" | "ins" => Some(0xD1),
        "home" => Some(0xD2),
        "pageup" | "pgup" => Some(0xD3),
        "delete" | "del" => Some(0xD4),
        "end" => Some(0xD5),
        "pagedown" | "pgdn" => Some(0xD6),
        "right" | "rightarrow" => Some(0xD7),
        "left" | "leftarrow" => Some(0xD8),
        "down" | "downarrow" => Some(0xD9),
        "up" | "uparrow" => Some(0xDA),
        "f1" => Some(0xC2),
        "f2" => Some(0xC3),
        "f3" => Some(0xC4),
        "f4" => Some(0xC5),
        "f5" => Some(0xC6),
        "f6" => Some(0xC7),
        "f7" => Some(0xC8),
        "f8" => Some(0xC9),
        "f9" => Some(0xCA),
        "f10" => Some(0xCB),
        "f11" => Some(0xCC),
        "f12" => Some(0xCD),
        "printscreen" | "prtsc" => Some(0xCE),
        "scrolllock" => Some(0xCF),
        "pause" => Some(0xD0),
        "f13" => Some(0xF0),
        "f14" => Some(0xF1),
        "f15" => Some(0xF2),
        "f16" => Some(0xF3),
        "f17" => Some(0xF4),
        "f18" => Some(0xF5),
        "f19" => Some(0xF6),
        "f20" => Some(0xF7),
        "f21" => Some(0xF8),
        "f22" => Some(0xF9),
        "f23" => Some(0xFA),
        "f24" => Some(0xFB),
        _ => {
            // Single character ASCII
            if n.len() == 1 {
                let b = n.as_bytes()[0];
                if (0x20..=0x7E).contains(&b) {
                    Some(b)
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}

/// Parse a KB1 export string and extract sidetone-relevant fields
///
/// Preserves the full 28-byte payload for roundtrip integrity, only extracts
/// the fields sidetone needs: frequency, volume, emulation mode, and key codes.
pub fn parse_kb1(line: &str) -> Option<DeviceConfig> {
    let line = line.trim();
    if !line.starts_with("KB1:") {
        return None;
    }
    let rest = &line[4..];
    let last_colon = rest.rfind(':')?;
    let enc = &rest[..last_colon];
    let crc_str = &rest[last_colon + 1..];
    if crc_str.len() != 4 {
        return None;
    }

    let payload = b64_decode(enc)?;
    // 2 version header bytes + 26 struct bytes = 28
    if payload.len() != 28 {
        return None;
    }

    let expected_crc = u16::from_str_radix(crc_str, 16).ok()?;
    if crc16_ccitt(&payload) != expected_crc {
        return None;
    }

    let cfg = &payload[2..]; // skip 2-byte version header

    let emulation_mode = cfg[9];
    let left_key_code = cfg[10];
    let right_key_code = cfg[11];
    let frequency = u16::from_le_bytes([cfg[14], cfg[15]]) as f32;
    let volume = cfg[16] as f32 / 100.0;

    // Map key codes to trigger names
    let dit_name = if emulation_mode == 1 {
        "mouse1".to_string()
    } else {
        keycode_to_trigger_name(left_key_code).unwrap_or_else(|| "z".into())
    };
    let dah_name = if emulation_mode == 1 {
        "mouse2".to_string()
    } else {
        keycode_to_trigger_name(right_key_code).unwrap_or_else(|| "x".into())
    };

    Some(DeviceConfig {
        emulation_mode,
        left_key_code,
        right_key_code,
        frequency,
        volume,
        dit: dit_name,
        dah: dah_name,
        payload: Some(payload),
    })
}

/// Ensure payload exists and update sidetone-relevant fields
///
/// This preserves all firmware fields that sidetone doesn't use, only patching
/// bytes 9-11 (emulation mode, key codes) and 14-16 (frequency, volume).
fn ensure_payload_with_current_settings(cfg: &DeviceConfig) -> Option<Vec<u8>> {
    let mut payload = cfg.payload.clone().unwrap_or_else(|| {
        // Create zero-filled template if no payload exists
        let mut p = vec![0u8; 28];
        p[0] = 0; // Unknown version
        p[1] = 0;
        p
    });

    if payload.len() != 28 {
        return None;
    }

    let emulation_mode = if cfg.dit.starts_with("mouse") || cfg.dah.starts_with("mouse") {
        1u8
    } else {
        cfg.emulation_mode
    };

    let left_key_code = if emulation_mode == 1 {
        cfg.left_key_code
    } else {
        trigger_name_to_keycode(&cfg.dit)?
    };
    let right_key_code = if emulation_mode == 1 {
        cfg.right_key_code
    } else {
        trigger_name_to_keycode(&cfg.dah)?
    };

    let hz = cfg.frequency.clamp(0.0, 65535.0) as u16;
    let vol = (cfg.volume.clamp(0.0, 1.0) * 100.0).round() as u8;

    // Patch only sidetone-relevant bytes (struct begins at payload[2])
    payload[2 + 9] = emulation_mode;
    payload[2 + 10] = left_key_code;
    payload[2 + 11] = right_key_code;
    payload[2 + 14] = (hz & 0xFF) as u8;
    payload[2 + 15] = (hz >> 8) as u8;
    payload[2 + 16] = vol;

    Some(payload)
}

/// Encode device config to KB1 format string
pub fn encode_kb1(cfg: &DeviceConfig) -> Option<String> {
    let payload = ensure_payload_with_current_settings(cfg)?;
    let enc = b64_encode(&payload);
    let crc = crc16_ccitt(&payload);
    Some(format!("KB1:{}:{:04X}", enc, crc))
}
