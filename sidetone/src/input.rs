//! Input handling for keyboard and mouse events
//!
//! This module provides cross-platform keyboard and mouse input capture using
//! rdev. Events are processed at the OS level and trigger atomics that control
//! the audio sidetone.

use rdev::{listen, Button, Event, EventType, Key};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use crate::config::SharedConfig;
use crate::{DAH_ON, DIT_ON};

/// Input trigger - can be a keyboard key or mouse button
#[derive(Clone, PartialEq)]
pub enum Trigger {
    Key(Key),
    Button(Button),
}

/// Parse a trigger from a string (e.g., "z", "mouse1", "f1")
pub fn trigger_from_str(s: &str) -> Trigger {
    match s.to_lowercase().as_str() {
        "mouse1" | "lmb" | "left" => Trigger::Button(Button::Left),
        "mouse2" | "rmb" | "right" => Trigger::Button(Button::Right),
        "mouse3" | "mmb" | "middle" => Trigger::Button(Button::Middle),
        _ => Trigger::Key(key_from_str(s)),
    }
}

/// Platform-specific raw keycode for F13..F24.
/// `idx`: 0 = F13, 1 = F14, ..., 11 = F24.
fn _fkey_code(idx: u32) -> u32 {
    // macOS CGKeyCode values (non-contiguous)
    #[cfg(target_os = "macos")]
    {
        const CODES: [u32; 12] = [105, 107, 113, 106, 64, 79, 80, 90, 91, 92, 93, 94];
        CODES[idx as usize]
    }
    // Linux evdev scancodes: F13=183 .. F24=194
    #[cfg(target_os = "linux")]
    {
        183 + idx
    }
    // Windows virtual keycodes: VK_F13=0x7C .. VK_F24=0x87
    #[cfg(target_os = "windows")]
    {
        0x7C + idx
    }
}

/// Parse a keyboard key from a string
fn key_from_str(s: &str) -> Key {
    match s.to_lowercase().as_str() {
        // Letters
        "a" => Key::KeyA,
        "b" => Key::KeyB,
        "c" => Key::KeyC,
        "d" => Key::KeyD,
        "e" => Key::KeyE,
        "f" => Key::KeyF,
        "g" => Key::KeyG,
        "h" => Key::KeyH,
        "i" => Key::KeyI,
        "j" => Key::KeyJ,
        "k" => Key::KeyK,
        "l" => Key::KeyL,
        "m" => Key::KeyM,
        "n" => Key::KeyN,
        "o" => Key::KeyO,
        "p" => Key::KeyP,
        "q" => Key::KeyQ,
        "r" => Key::KeyR,
        "s" => Key::KeyS,
        "t" => Key::KeyT,
        "u" => Key::KeyU,
        "v" => Key::KeyV,
        "w" => Key::KeyW,
        "x" => Key::KeyX,
        "y" => Key::KeyY,
        "z" => Key::KeyZ,
        // Numbers
        "0" => Key::Num0,
        "1" => Key::Num1,
        "2" => Key::Num2,
        "3" => Key::Num3,
        "4" => Key::Num4,
        "5" => Key::Num5,
        "6" => Key::Num6,
        "7" => Key::Num7,
        "8" => Key::Num8,
        "9" => Key::Num9,
        // Function keys
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        // Extended special keys
        "printscreen" | "prtsc" => Key::PrintScreen,
        "scrolllock" => Key::ScrollLock,
        "pause" => Key::Pause,
        // F13-F24 — not in rdev's Key enum; arrive as Key::Unknown(platform_code).
        // macOS CGKeyCode: F13=105 F14=107 F15=113 F16=106 F17=64 F18=79 F19=80 F20=90
        // Linux evdev:     F13=183 F14=184 F15=185 F16=186 F17=187 F18=188 F19=189 F20=190
        // Windows VK:      F13=124 F14=125 F15=126 F16=127 F17=128 F18=129 F19=130 F20=131
        "f13" => Key::Unknown(_fkey_code(0)),
        "f14" => Key::Unknown(_fkey_code(1)),
        "f15" => Key::Unknown(_fkey_code(2)),
        "f16" => Key::Unknown(_fkey_code(3)),
        "f17" => Key::Unknown(_fkey_code(4)),
        "f18" => Key::Unknown(_fkey_code(5)),
        "f19" => Key::Unknown(_fkey_code(6)),
        "f20" => Key::Unknown(_fkey_code(7)),
        "f21" => Key::Unknown(_fkey_code(8)),
        "f22" => Key::Unknown(_fkey_code(9)),
        "f23" => Key::Unknown(_fkey_code(10)),
        "f24" => Key::Unknown(_fkey_code(11)),
        // Symbols
        "`" | "backquote" => Key::BackQuote,
        "-" | "minus" => Key::Minus,
        "=" | "equal" => Key::Equal,
        "[" | "lbracket" => Key::LeftBracket,
        "]" | "rbracket" => Key::RightBracket,
        "\\" | "backslash" => Key::BackSlash,
        ";" | "semicolon" => Key::SemiColon,
        "'" | "quote" => Key::Quote,
        "," | "comma" => Key::Comma,
        "." | "dot" => Key::Dot,
        "/" | "slash" => Key::Slash,
        // Special keys
        "space" => Key::Space,
        "enter" | "return" => Key::Return,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "esc" | "escape" => Key::Escape,
        "delete" | "del" => Key::Delete,
        "insert" | "ins" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "pgup" => Key::PageUp,
        "pagedown" | "pgdn" => Key::PageDown,
        "capslock" => Key::CapsLock,
        // Modifier keys
        "ctrl" | "lctrl" => Key::ControlLeft,
        "rctrl" => Key::ControlRight,
        "shift" | "lshift" => Key::ShiftLeft,
        "rshift" => Key::ShiftRight,
        "alt" | "lalt" | "option" => Key::Alt,
        "ralt" | "altgr" => Key::AltGr,
        "gui" | "lgui" | "cmd" | "win" | "meta" => Key::MetaLeft,
        "rgui" | "rmeta" => Key::MetaRight,
        // Arrow keys
        "up" | "uparrow" => Key::UpArrow,
        "down" | "downarrow" => Key::DownArrow,
        "left" | "leftarrow" => Key::LeftArrow,
        "right" | "rightarrow" => Key::RightArrow,
        // Numpad
        "kp0" => Key::Kp0,
        "kp1" => Key::Kp1,
        "kp2" => Key::Kp2,
        "kp3" => Key::Kp3,
        "kp4" => Key::Kp4,
        "kp5" => Key::Kp5,
        "kp6" => Key::Kp6,
        "kp7" => Key::Kp7,
        "kp8" => Key::Kp8,
        "kp9" => Key::Kp9,
        "kpenter" | "kpreturn" => Key::KpReturn,
        "kp+" | "kpplus" => Key::KpPlus,
        "kp-" | "kpminus" => Key::KpMinus,
        "kp*" | "kpmultiply" => Key::KpMultiply,
        "kp/" | "kpdivide" => Key::KpDivide,
        "kpdel" | "kpdelete" => Key::KpDelete,
        other => {
            eprintln!("error: unknown key '{}'", other);
            eprintln!("examples: a-z, 0-9, f1-f24, space, enter, tab, esc,");
            eprintln!("          lctrl, rctrl, lshift, rshift, lalt, ralt, cmd, up, down,");
            eprintln!("          left, right, comma, dot, slash, minus, equal, backquote,");
            eprintln!("          mouse1, mouse2, mouse3");
            std::process::exit(1);
        }
    }
}

fn normalize_trigger_name(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "control" => "ctrl".to_string(),
        "leftcontrol" | "controlleft" => "lctrl".to_string(),
        "rightcontrol" | "controlright" => "rctrl".to_string(),
        "leftshift" | "shiftleft" => "lshift".to_string(),
        "rightshift" | "shiftright" => "rshift".to_string(),
        "leftalt" | "altleft" | "leftoption" | "optionleft" => "lalt".to_string(),
        "rightalt" | "altright" | "rightoption" | "optionright" => "ralt".to_string(),
        "leftmeta" | "metaleft" | "leftgui" | "guileft" | "leftcommand" | "commandleft" => {
            "lgui".to_string()
        }
        "rightmeta" | "metaright" | "rightgui" | "guiright" | "rightcommand"
        | "commandright" => "rgui".to_string(),
        other => other.to_string(),
    }
}

fn normalize_event_name(name: &str) -> String {
    let compact: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    normalize_trigger_name(&compact)
}

fn names_match(wanted: &str, seen: &str) -> bool {
    if wanted == seen {
        return true;
    }
    matches!(
        (wanted, seen),
        ("ctrl", "lctrl")
            | ("ctrl", "rctrl")
            | ("shift", "lshift")
            | ("shift", "rshift")
            | ("alt", "lalt")
            | ("alt", "ralt")
            | ("gui", "lgui")
            | ("gui", "rgui")
    )
}

fn unknown_code_matches_name(code: u32, wanted: &str) -> bool {
    match wanted {
        // Accept common platform values so matching remains robust across backends.
        "f13" => matches!(code, 105 | 183 | 124),
        "f14" => matches!(code, 107 | 184 | 125),
        "f15" => matches!(code, 113 | 185 | 126),
        "f16" => matches!(code, 106 | 186 | 127),
        "f17" => matches!(code, 64 | 187 | 128),
        "f18" => matches!(code, 79 | 188 | 129),
        "f19" => matches!(code, 80 | 189 | 130),
        "f20" => matches!(code, 90 | 190 | 131),
        "f21" => matches!(code, 91 | 191 | 132),
        "f22" => matches!(code, 92 | 192 | 133),
        "f23" => matches!(code, 93 | 193 | 134),
        "f24" => matches!(code, 94 | 194 | 135),
        "lctrl" => matches!(code, 59),
        "rctrl" => matches!(code, 62),
        "lshift" => matches!(code, 56),
        "rshift" => matches!(code, 60),
        "lalt" => matches!(code, 58),
        "ralt" => matches!(code, 61),
        "lgui" => matches!(code, 55),
        "rgui" => matches!(code, 54),
        _ => false,
    }
}

fn key_matches_name(key: Key, wanted: &str) -> bool {
    match key {
        Key::ControlLeft => names_match(wanted, "lctrl"),
        Key::ControlRight => names_match(wanted, "rctrl"),
        Key::ShiftLeft => names_match(wanted, "lshift"),
        Key::ShiftRight => names_match(wanted, "rshift"),
        Key::Alt => names_match(wanted, "lalt") || names_match(wanted, "alt"),
        Key::AltGr => names_match(wanted, "ralt") || names_match(wanted, "alt"),
        Key::MetaLeft => names_match(wanted, "lgui") || names_match(wanted, "gui"),
        Key::MetaRight => names_match(wanted, "rgui") || names_match(wanted, "gui"),
        Key::Unknown(code) => unknown_code_matches_name(code, wanted),
        _ => false,
    }
}

fn key_event_matches_trigger(
    trigger: &Trigger,
    trigger_name: &str,
    key: Key,
    event_name: Option<&str>,
) -> bool {
    let Trigger::Key(bound) = trigger else {
        return false;
    };

    if *bound == key {
        return true;
    }

    let wanted = normalize_trigger_name(trigger_name);

    if let Some(name) = event_name {
        let seen = normalize_event_name(name);
        if names_match(&wanted, &seen) {
            return true;
        }
    }

    key_matches_name(key, &wanted)
}

/// Run the key/mouse event listener
///
/// This listens for all keyboard and mouse events and triggers the audio
/// sidetone when configured keys/buttons are pressed. Runs in a blocking loop.
///
/// # Platform Requirements
///
/// - macOS: Requires Accessibility permissions
/// - Linux: May require X11/Wayland depending on configuration
/// - Windows: Usually works without special permissions
pub fn run_key_listener(config: Option<Arc<Mutex<SharedConfig>>>) {
    listen(move |event: Event| {
        let (dit, dah, dit_name, dah_name) = if let Some(ref cfg) = config {
            if let Ok(c) = cfg.lock() {
                (
                    c.dit_trigger.clone(),
                    c.dah_trigger.clone(),
                    c.dit_name.clone(),
                    c.dah_name.clone(),
                )
            } else {
                return;
            }
        } else {
            // Static triggers when no config provided (shouldn't happen but safe fallback)
            (
                Trigger::Key(Key::KeyZ),
                Trigger::Key(Key::KeyX),
                "z".to_string(),
                "x".to_string(),
            )
        };

        match &event.event_type {
            EventType::KeyPress(k) => {
                if key_event_matches_trigger(&dit, &dit_name, *k, event.name.as_deref()) {
                    DIT_ON.store(true, Ordering::Release);
                }
                if key_event_matches_trigger(&dah, &dah_name, *k, event.name.as_deref()) {
                    DAH_ON.store(true, Ordering::Release);
                }
            }
            EventType::KeyRelease(k) => {
                if key_event_matches_trigger(&dit, &dit_name, *k, event.name.as_deref()) {
                    DIT_ON.store(false, Ordering::Release);
                }
                if key_event_matches_trigger(&dah, &dah_name, *k, event.name.as_deref()) {
                    DAH_ON.store(false, Ordering::Release);
                }
            }
            EventType::ButtonPress(b) => {
                if dit == Trigger::Button(*b) {
                    DIT_ON.store(true, Ordering::Release);
                }
                if dah == Trigger::Button(*b) {
                    DAH_ON.store(true, Ordering::Release);
                }
            }
            EventType::ButtonRelease(b) => {
                if dit == Trigger::Button(*b) {
                    DIT_ON.store(false, Ordering::Release);
                }
                if dah == Trigger::Button(*b) {
                    DAH_ON.store(false, Ordering::Release);
                }
            }
            _ => {}
        }
    })
    .unwrap_or_else(|e| {
        eprintln!("Cannot listen for key events: {:?}", e);
        eprintln!(
            "Grant Accessibility: System Settings → Privacy & Security → Accessibility"
        );
        std::process::exit(1);
    });
}
