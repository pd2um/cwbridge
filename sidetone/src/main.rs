//! sidetone — low-latency audio sidetone for CWBridge.
//!
//! Audio runs on a dedicated thread with a pre-running oscillator gated by
//! two atomics (DIT_ON / DAH_ON).  Key events set those atomics directly —
//! no mutex or channel in the hot path.
//!
//! Build:  cargo build --release
//! Run:    ./target/release/sidetone [--freq HZ] [--vol PCT] [--dit KEY] [--dah KEY]
//!         ./target/release/sidetone --no-device         # standalone, no USB lookup
//!         ./target/release/sidetone --ignore-config     # connect but ignore device settings
//!
//! macOS: grant Accessibility to Terminal:
//!   System Settings → Privacy & Security → Accessibility

use std::env;
use std::f32::consts::TAU;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, StreamConfig};
use rdev::{listen, Event, EventType, Key, Button};

// Shared state between key-event thread and audio callback — atomics only.
static DIT_ON: AtomicBool = AtomicBool::new(false);
static DAH_ON: AtomicBool = AtomicBool::new(false);

// ── trigger type ─────────────────────────────────────────────────────────────

#[derive(Clone, PartialEq)]
enum Trigger {
    Key(Key),
    Button(Button),
}

fn trigger_from_str(s: &str) -> Trigger {
    match s.to_lowercase().as_str() {
        "mouse1" | "lmb" | "left"   => Trigger::Button(Button::Left),
        "mouse2" | "rmb" | "right"  => Trigger::Button(Button::Right),
        "mouse3" | "mmb" | "middle" => Trigger::Button(Button::Middle),
        _                           => Trigger::Key(key_from_str(s)),
    }
}

fn key_from_str(s: &str) -> Key {
    match s.to_lowercase().as_str() {
        // Letters
        "a" => Key::KeyA, "b" => Key::KeyB, "c" => Key::KeyC, "d" => Key::KeyD,
        "e" => Key::KeyE, "f" => Key::KeyF, "g" => Key::KeyG, "h" => Key::KeyH,
        "i" => Key::KeyI, "j" => Key::KeyJ, "k" => Key::KeyK, "l" => Key::KeyL,
        "m" => Key::KeyM, "n" => Key::KeyN, "o" => Key::KeyO, "p" => Key::KeyP,
        "q" => Key::KeyQ, "r" => Key::KeyR, "s" => Key::KeyS, "t" => Key::KeyT,
        "u" => Key::KeyU, "v" => Key::KeyV, "w" => Key::KeyW, "x" => Key::KeyX,
        "y" => Key::KeyY, "z" => Key::KeyZ,
        // Numbers
        "0" => Key::Num0, "1" => Key::Num1, "2" => Key::Num2, "3" => Key::Num3,
        "4" => Key::Num4, "5" => Key::Num5, "6" => Key::Num6, "7" => Key::Num7,
        "8" => Key::Num8, "9" => Key::Num9,
        // Function keys
        "f1"  => Key::F1,  "f2"  => Key::F2,  "f3"  => Key::F3,  "f4"  => Key::F4,
        "f5"  => Key::F5,  "f6"  => Key::F6,  "f7"  => Key::F7,  "f8"  => Key::F8,
        "f9"  => Key::F9,  "f10" => Key::F10, "f11" => Key::F11, "f12" => Key::F12,
        // Symbols (accept both the symbol itself and a name)
        "`" | "backquote"  => Key::BackQuote,
        "-" | "minus"      => Key::Minus,
        "=" | "equal"      => Key::Equal,
        "[" | "lbracket"   => Key::LeftBracket,
        "]" | "rbracket"   => Key::RightBracket,
        "\\"| "backslash"  => Key::BackSlash,
        ";" | "semicolon"  => Key::SemiColon,
        "'" | "quote"      => Key::Quote,
        "," | "comma"      => Key::Comma,
        "." | "dot"        => Key::Dot,
        "/" | "slash"      => Key::Slash,
        // Special keys
        "space"                        => Key::Space,
        "enter" | "return"             => Key::Return,
        "tab"                          => Key::Tab,
        "backspace"                    => Key::Backspace,
        "esc" | "escape"               => Key::Escape,
        "delete" | "del"               => Key::Delete,
        "insert" | "ins"               => Key::Insert,
        "home"                         => Key::Home,
        "end"                          => Key::End,
        "pageup"   | "pgup"            => Key::PageUp,
        "pagedown" | "pgdn"            => Key::PageDown,
        "capslock"                     => Key::CapsLock,
        // Modifier keys
        "ctrl" | "lctrl"               => Key::ControlLeft,
        "rctrl"                        => Key::ControlRight,
        "shift" | "lshift"             => Key::ShiftLeft,
        "rshift"                       => Key::ShiftRight,
        "alt" | "lalt" | "option"      => Key::Alt,
        "ralt" | "altgr"               => Key::AltGr,
        "gui" | "lgui" | "cmd" | "win" | "meta" => Key::MetaLeft,
        "rgui" | "rmeta"               => Key::MetaRight,
        // Arrow keys
        "up"    | "uparrow"    => Key::UpArrow,
        "down"  | "downarrow"  => Key::DownArrow,
        "left"  | "leftarrow"  => Key::LeftArrow,
        "right" | "rightarrow" => Key::RightArrow,
        // Numpad
        "kp0" => Key::Kp0, "kp1" => Key::Kp1, "kp2" => Key::Kp2, "kp3" => Key::Kp3,
        "kp4" => Key::Kp4, "kp5" => Key::Kp5, "kp6" => Key::Kp6, "kp7" => Key::Kp7,
        "kp8" => Key::Kp8, "kp9" => Key::Kp9,
        "kpenter" | "kpreturn" => Key::KpReturn,
        "kp+" | "kpplus"       => Key::KpPlus,
        "kp-" | "kpminus"      => Key::KpMinus,
        "kp*" | "kpmultiply"   => Key::KpMultiply,
        "kp/" | "kpdivide"     => Key::KpDivide,
        "kpdel" | "kpdelete"   => Key::KpDelete,
        other => { eprintln!("error: unknown key {:?}", other); std::process::exit(1); }
    }
}

// ── audio callback factory ───────────────────────────────────────────────────
//
// Returns a new closure each call so we can retry with a different buffer size
// without reusing moved state.

fn make_cb(
    freq: f32,
    vol: f32,
    sample_rate: f32,
    channels: usize,
) -> impl FnMut(&mut [f32], &cpal::OutputCallbackInfo) + Send + 'static {
    let mut phase: f32 = 0.0;
    let mut gain:  f32 = 0.0;
    // 3 ms attack, 10 ms release — short enough not to blur dits, long enough
    // to avoid audible clicks.
    let attack  = 1.0_f32 / (0.003 * sample_rate);
    let release = 1.0_f32 / (0.010 * sample_rate);
    let phase_inc = freq / sample_rate * TAU;

    move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
        let on = DIT_ON.load(Ordering::Relaxed) || DAH_ON.load(Ordering::Relaxed);
        for frame in data.chunks_mut(channels) {
            if on { gain = (gain + attack).min(1.0); }
            else  { gain = (gain - release).max(0.0); }
            let s = phase.sin() * gain * vol;
            phase = (phase + phase_inc).rem_euclid(TAU);
            for out in frame.iter_mut() { *out = s; }
        }
    }
}

// ── audio thread ─────────────────────────────────────────────────────────────

fn run_audio(freq: f32, vol: f32) {
    let host   = cpal::default_host();
    let device = host.default_output_device().expect("no audio output device");
    let cfg    = device.default_output_config().expect("no audio config");

    let sr       = cfg.sample_rate();
    let channels = cfg.channels() as usize;
    let sr_f32   = sr.0 as f32;
    let err_fn   = |e: cpal::StreamError| eprintln!("audio error: {e}");

    // Try 256 frames (~5 ms at 48 kHz) first; fall back to device default.
    let fixed = StreamConfig { channels: cfg.channels(), sample_rate: sr, buffer_size: BufferSize::Fixed(256) };
    let dflt  = StreamConfig { channels: cfg.channels(), sample_rate: sr, buffer_size: BufferSize::Default  };

    let stream = device
        .build_output_stream(&fixed, make_cb(freq, vol, sr_f32, channels), err_fn, None)
        .or_else(|_| device.build_output_stream(&dflt, make_cb(freq, vol, sr_f32, channels), err_fn, None))
        .expect("could not create audio stream");

    stream.play().expect("could not start audio stream");
    eprintln!("[audio] {} Hz, {} ch, target buffer 256 frames ({:.1} ms)",
        sr.0, channels, 256.0 / sr_f32 * 1000.0);

    // Keep the stream alive — nothing else to do in this thread.
    loop { thread::park(); }
}

// ── main ─────────────────────────────────────────────────────────────────────

// CWBridge Seeed XIAO SAMD21 VID
const CWBRIDGE_VID: u16 = 0x2886;
// Bootloader PID to skip
const CWBRIDGE_BOOTLOADER_PID: u16 = 0x002D;

struct DeviceConfig {
    frequency: f32,
    volume: f32,
    dit: String,
    dah: String,
}

// Base64url alphabet (matches firmware B64[])
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut tbl = [255u8; 128];
    for (i, &ch) in B64.iter().enumerate() {
        tbl[ch as usize] = i as u8;
    }
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let v0 = *tbl.get(*bytes.get(i)? as usize)? as u32; i += 1;
        if v0 == 255 { return None; }
        let v1 = if i < bytes.len() { *tbl.get(*bytes.get(i)? as usize)? as u32 } else { 255 }; i += 1;
        if v1 == 255 { return None; }
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if i >= bytes.len() { break; }
        let v2 = *tbl.get(*bytes.get(i)? as usize)? as u32; i += 1;
        if v2 == 255 { break; }
        out.push((((v1 & 0xF) << 4) | (v2 >> 2)) as u8);
        if i >= bytes.len() { break; }
        let v3 = *tbl.get(*bytes.get(i)? as usize)? as u32; i += 1;
        if v3 == 255 { break; }
        out.push((((v2 & 0x3) << 6) | v3) as u8);
    }
    Some(out)
}

fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

/// Map CWBridge config byte (Arduino HID key code / ASCII) to an rdev trigger string.
fn keycode_to_trigger_name(code: u8) -> Option<String> {
    match code {
        // Printable ASCII
        0x20 => Some("space".into()),
        0x21..=0x7E => Some(String::from(code as char)),
        // Arduino modifier keys
        0x80 => Some("lctrl".into()),   // KEY_LEFT_CTRL  → rdev doesn't distinguish left/right ctrl well,
        0x81 => Some("lshift".into()),  // but key_from_str handles it
        0x82 => Some("lalt".into()),
        0x83 => Some("lgui".into()),    // left GUI/Cmd/Win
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
        _ => None,
    }
}

/// Parse a KB1: export string and extract sidetone-relevant fields.
fn parse_kb1(line: &str) -> Option<DeviceConfig> {
    let line = line.trim();
    if !line.starts_with("KB1:") { return None; }
    let rest = &line[4..];
    let last_colon = rest.rfind(':')?;
    let enc = &rest[..last_colon];
    let crc_str = &rest[last_colon + 1..];
    if crc_str.len() != 4 { return None; }

    let payload = b64_decode(enc)?;
    // 2 version header bytes + 26 struct bytes = 28
    if payload.len() != 28 { return None; }

    let expected_crc = u16::from_str_radix(crc_str, 16).ok()?;
    if crc16_ccitt(&payload) != expected_crc { return None; }

    let cfg = &payload[2..]; // skip 2-byte version header

    let emulation_mode = cfg[9];
    let left_key_code = cfg[10];
    let right_key_code = cfg[11];
    let frequency = u16::from_le_bytes([cfg[14], cfg[15]]) as f32;
    let volume = cfg[16] as f32 / 100.0;

    // Map key codes to trigger names
    let dit_name = if emulation_mode == 1 {
        // Mouse mode
        "mouse1".to_string()
    } else {
        keycode_to_trigger_name(left_key_code).unwrap_or_else(|| "z".into())
    };
    let dah_name = if emulation_mode == 1 {
        "mouse2".to_string()
    } else {
        keycode_to_trigger_name(right_key_code).unwrap_or_else(|| "x".into())
    };

    Some(DeviceConfig { frequency, volume, dit: dit_name, dah: dah_name })
}

// ── config cache ─────────────────────────────────────────────────────────────

fn cache_dir() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|p| p.join("cwbridge"))
}

fn cache_path(device_id: &str) -> Option<PathBuf> {
    // Sanitize device_id for use as filename
    let safe: String = device_id.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    cache_dir().map(|d| d.join(format!("sidetone-{}.json", safe)))
}

fn save_cache(device_id: &str, cfg: &DeviceConfig) {
    if let Some(path) = cache_path(device_id) {
        let _ = fs::create_dir_all(path.parent().unwrap());
        let json = format!(
            "{{\"freq\":{},\"vol\":{},\"dit\":\"{}\",\"dah\":\"{}\"}}",
            cfg.frequency as u32,
            (cfg.volume * 100.0) as u32,
            cfg.dit,
            cfg.dah
        );
        if fs::write(&path, &json).is_ok() {
            eprintln!("[cache] Saved to {}", path.display());
        }
    }
}

fn load_cache(device_id: &str) -> Option<DeviceConfig> {
    let path = cache_path(device_id)?;
    let data = fs::read_to_string(&path).ok()?;
    // Minimal JSON parse — we wrote it ourselves so the format is known
    let freq = extract_json_num(&data, "freq")?;
    let vol  = extract_json_num(&data, "vol")?;
    let dit  = extract_json_str(&data, "dit")?;
    let dah  = extract_json_str(&data, "dah")?;
    eprintln!("[cache] Loaded from {}", path.display());
    Some(DeviceConfig { frequency: freq as f32, volume: vol as f32 / 100.0, dit, dah })
}

fn extract_json_num(json: &str, key: &str) -> Option<u32> {
    let pat = format!("\"{}\":", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ── device read ──────────────────────────────────────────────────────────────

/// Try to find and read config from a connected CWBridge device.
/// On success the config is cached; on port-busy the cache is used as fallback.
fn read_device_config() -> Option<DeviceConfig> {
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
        usb.serial_number.clone()
            .unwrap_or_else(|| format!("pid-{:04x}", usb.pid))
    } else {
        "unknown".to_string()
    };

    eprintln!("[device] Found CWBridge on {} ({})", cwbridge_port.port_name, device_id);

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
                eprintln!("[device] Config: {} Hz, {}%, dit='{}', dah='{}'",
                    cfg.frequency as u32, (cfg.volume * 100.0) as u32, cfg.dit, cfg.dah);
                save_cache(&device_id, &cfg);
                return Some(cfg);
            }
        }
    }
    eprintln!("[device] No valid config received");
    None
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let mut freq  = 700.0_f32;
    let mut vol   = 0.5_f32;
    let mut dit_s = "z".to_string();
    let mut dah_s = "x".to_string();
    let mut no_device = false;
    let mut ignore_config = false;
    let mut kb1_string: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--freq" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { freq = v; } }
            "--vol"  => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse::<f32>().ok()) { vol = v / 100.0; } }
            "--dit"  => { i += 1; if let Some(s) = args.get(i) { dit_s = s.clone(); } }
            "--dah"  => { i += 1; if let Some(s) = args.get(i) { dah_s = s.clone(); } }
            "--config" => { i += 1; if let Some(s) = args.get(i) { kb1_string = Some(s.clone()); } }
            "--no-device"     => { no_device = true; }
            "--ignore-config" => { ignore_config = true; }
            "--help" | "-h" => {
                println!("sidetone — CWBridge audio sidetone\n");
                println!("  --freq HZ        tone frequency in Hz (default 700)");
                println!("  --vol PCT        volume 0-100 (default 50)");
                println!("  --dit KEY        dit key (default z)");
                println!("  --dah KEY        dah key (default x)");
                println!("  --config KB1:... use config string from web configurator export");
                println!("  --no-device      don't look for a CWBridge device");
                println!("  --ignore-config  connect to device but ignore its settings");
                println!();
                println!("  Keys: a-z, 0-9, f1-f12, space, enter, tab, backspace, esc,");
                println!("        delete, insert, home, end, pageup, pagedown, capslock,");
                println!("        up, down, left, right,  ` - = [ ] \\ ; ' , . /");
                println!("        kp0-kp9, kpenter, kp+ kp- kp* kp/ kpdel");
                println!("  Mouse: mouse1/lmb/left  mouse2/rmb/right  mouse3/mmb/middle");
                println!();
                println!("  Device config is read automatically via USB and cached in");
                println!("  ~/.config/cwbridge/sidetone.json. If the port is busy (e.g.");
                println!("  browser connected), the cached config is used. CLI flags override.");
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }

    // Track which settings were explicitly set via CLI
    let cli_freq = args.windows(2).any(|w| w[0] == "--freq");
    let cli_vol  = args.windows(2).any(|w| w[0] == "--vol");
    let cli_dit  = args.windows(2).any(|w| w[0] == "--dit");
    let cli_dah  = args.windows(2).any(|w| w[0] == "--dah");

    // Resolve device config: --config string > device read (with cache fallback) > defaults
    let dev_cfg = if let Some(ref kb1) = kb1_string {
        match parse_kb1(kb1) {
            Some(cfg) => {
                eprintln!("[config] Parsed KB1 string: {} Hz, {}%, dit='{}', dah='{}'",
                    cfg.frequency as u32, (cfg.volume * 100.0) as u32, cfg.dit, cfg.dah);
                save_cache("cli", &cfg);
                Some(cfg)
            }
            None => { eprintln!("[config] Invalid KB1 string"); None }
        }
    } else if !no_device && !ignore_config {
        let result = read_device_config();
        if result.is_none() {
            eprintln!("[device] No CWBridge found — using defaults / CLI settings");
        }
        result
    } else {
        if ignore_config {
            eprintln!("[config] Ignoring device config — using defaults / CLI settings");
        } else {
            eprintln!("[config] Device lookup disabled — using defaults / CLI settings");
        }
        None
    };

    if let Some(dev) = dev_cfg {
        if !cli_freq { freq = dev.frequency; }
        if !cli_vol  { vol  = dev.volume; }
        if !cli_dit  { dit_s = dev.dit; }
        if !cli_dah  { dah_s = dev.dah; }
    }

    let dit = trigger_from_str(&dit_s);
    let dah = trigger_from_str(&dah_s);

    println!("sidetone  {} Hz  {}%  (dit='{}' dah='{}')",
        freq as u32, (vol * 100.0) as u32, dit_s, dah_s);
    println!("Accessibility required — Ctrl+C to quit");

    // Audio on a background thread; rdev::listen blocks the main thread.
    thread::spawn(move || run_audio(freq, vol));

    listen(move |event: Event| {
        match &event.event_type {
            EventType::KeyPress(k)      => {
                if dit == Trigger::Key(*k) { DIT_ON.store(true,  Ordering::Release); }
                if dah == Trigger::Key(*k) { DAH_ON.store(true,  Ordering::Release); }
            }
            EventType::KeyRelease(k)    => {
                if dit == Trigger::Key(*k) { DIT_ON.store(false, Ordering::Release); }
                if dah == Trigger::Key(*k) { DAH_ON.store(false, Ordering::Release); }
            }
            EventType::ButtonPress(b)   => {
                if dit == Trigger::Button(*b) { DIT_ON.store(true,  Ordering::Release); }
                if dah == Trigger::Button(*b) { DAH_ON.store(true,  Ordering::Release); }
            }
            EventType::ButtonRelease(b) => {
                if dit == Trigger::Button(*b) { DIT_ON.store(false, Ordering::Release); }
                if dah == Trigger::Button(*b) { DAH_ON.store(false, Ordering::Release); }
            }
            _ => {}
        }
    }).unwrap_or_else(|e| {
        eprintln!("Cannot listen for key events: {:?}", e);
        eprintln!("Grant Accessibility: System Settings → Privacy & Security → Accessibility");
        std::process::exit(1);
    });
}
