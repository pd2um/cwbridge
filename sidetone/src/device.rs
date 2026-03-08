//! USB device discovery and communication
//!
//! This module handles finding and communicating with CWBridge devices over
//! USB serial. Configuration is cached to support graceful fallback when the
//! port is busy (e.g., web configurator is connected).

use serialport;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::config::{parse_kb1, trigger_name_to_keycode, DeviceConfig};

/// CWBridge Seeed XIAO SAMD21 VID
pub const CWBRIDGE_VID: u16 = 0x2886;

/// Bootloader PID to skip (not a CWBridge application)
pub const CWBRIDGE_BOOTLOADER_PID: u16 = 0x002D;

/// Get config directory path (~/.config/cwbridge or $XDG_CONFIG_HOME/cwbridge)
fn cache_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
        })
        .map(|p| p.join("cwbridge"))
}

/// Get cache file path for a specific device
fn cache_path(device_id: &str) -> Option<PathBuf> {
    // Sanitize device_id for use as filename
    let safe: String = device_id
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cache_dir().map(|d| d.join(format!("sidetone-{}.json", safe)))
}

/// Save device config to cache file
pub fn save_cache(device_id: &str, cfg: &DeviceConfig) {
    if let Some(path) = cache_path(device_id) {
        let _ = fs::create_dir_all(path.parent().unwrap());
        let json = format!(
            "{{\"freq\":{},\"vol\":{},\"dit\":\"{}\",\"dah\":\"{}\"}}",
            cfg.frequency as u32,
            (cfg.volume * 100.0) as u32,
            cfg.dit.replace('\\', "\\\\").replace('"', "\\\""),
            cfg.dah.replace('\\', "\\\\").replace('"', "\\\"")
        );
        if fs::write(&path, &json).is_ok() {
            eprintln!("[cache] Saved to {}", path.display());
        }
    }
}

/// Load device config from cache file
pub fn load_cache(device_id: &str) -> Option<DeviceConfig> {
    let path = cache_path(device_id)?;
    let data = fs::read_to_string(&path).ok()?;
    
    // Minimal JSON parse — we wrote it ourselves so format is known
    let freq = extract_json_num(&data, "freq")?;
    let vol = extract_json_num(&data, "vol")?;
    let dit = extract_json_str(&data, "dit")?;
    let dah = extract_json_str(&data, "dah")?;
    
    eprintln!("[cache] Loaded from {}", path.display());
    
    let emulation_mode = if dit.starts_with("mouse") || dah.starts_with("mouse") {
        1
    } else {
        0
    };
    let left_key_code = trigger_name_to_keycode(&dit).unwrap_or(b'z');
    let right_key_code = trigger_name_to_keycode(&dah).unwrap_or(b'x');
    
    Some(DeviceConfig {
        emulation_mode,
        left_key_code,
        right_key_code,
        frequency: freq as f32,
        volume: vol as f32 / 100.0,
        dit,
        dah,
        payload: None,
    })
}

/// Extract number from simple JSON string
fn extract_json_num(json: &str, key: &str) -> Option<u32> {
    let pat = format!("\"{}\":", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Extract string from simple JSON
fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Try to find and read config from a connected CWBridge device
///
/// On success the config is cached. If the port is busy (e.g., web configurator
/// is connected), the cached config is used as fallback.
pub fn read_device_config() -> Option<DeviceConfig> {
    let ports = serialport::available_ports().ok()?;
    let cwbridge_port = ports.iter().find(|p| {
        if let serialport::SerialPortType::UsbPort(usb) = &p.port_type {
            usb.vid == CWBRIDGE_VID && usb.pid != CWBRIDGE_BOOTLOADER_PID
        } else {
            false
        }
    })?;

    // Use serial number as device ID, fall back to PID
    let device_id = if let serialport::SerialPortType::UsbPort(usb) = &cwbridge_port.port_type {
        usb.serial_number
            .clone()
            .unwrap_or_else(|| format!("pid-{:04x}", usb.pid))
    } else {
        "unknown".to_string()
    };

    eprintln!(
        "[device] Found CWBridge on {} ({})",
        cwbridge_port.port_name, device_id
    );

    let mut port = match serialport::new(&cwbridge_port.port_name, 115200)
        .timeout(Duration::from_millis(2000))
        .open()
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[device] Port busy ({})", e);
            eprintln!("[device] Trying cached config…");
            return load_cache(&device_id);
        }
    };

    // Small delay for device to be ready after port open
    thread::sleep(Duration::from_millis(500));

    port.write_all(b"getconfig\n")
        .map_err(|e| eprintln!("[device] Write error: {}", e))
        .ok()?;
    port.flush().ok();

    let reader = BufReader::new(port);
    for line in reader.lines().take(20) {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.starts_with("KB1:") {
            if let Some(cfg) = parse_kb1(&line) {
                eprintln!(
                    "[device] Config: {} Hz, {}%, dit='{}', dah='{}'",
                    cfg.frequency as u32,
                    (cfg.volume * 100.0) as u32,
                    cfg.dit,
                    cfg.dah
                );
                save_cache(&device_id, &cfg);
                return Some(cfg);
            }
        }
    }
    eprintln!("[device] No valid config received");
    None
}

/// Try to list profiles stored on the connected CWBridge device
///
/// Returns a Vec of profile names, or empty Vec if device not found or communication fails.
pub fn list_device_profiles() -> Vec<String> {
    let mut profiles = Vec::new();
    
    let ports = match serialport::available_ports() {
        Ok(p) => p,
        Err(_) => return profiles,
    };
    
    let cwbridge_port = match ports.iter().find(|p| {
        if let serialport::SerialPortType::UsbPort(usb) = &p.port_type {
            usb.vid == CWBRIDGE_VID && usb.pid != CWBRIDGE_BOOTLOADER_PID
        } else {
            false
        }
    }) {
        Some(p) => p,
        None => return profiles,
    };

    let mut port = match serialport::new(&cwbridge_port.port_name, 115200)
        .timeout(Duration::from_millis(2000))
        .open()
    {
        Ok(p) => p,
        Err(e) => {
            let _ = e;
            return profiles;
        }
    };

    // Small delay for device to be ready after port open
    thread::sleep(Duration::from_millis(500));

    if port.write_all(b"profile list\n").is_err() {
        return profiles;
    }
    let _ = port.flush();

    let reader = BufReader::new(port);
    for line in reader.lines().take(30) {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        
        // Parse lines like "  [1] profile_name"
        if line.trim_start().starts_with('[') {
            // Extract profile name after the "] " part
            if let Some(pos) = line.find(']') {
                let name = line[pos + 1..].trim();
                if !name.is_empty() {
                    profiles.push(name.to_string());
                }
            }
        }
    }
    profiles
}
