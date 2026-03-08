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
            eprintln!("examples: a-z, 0-9, f1-f12, space, enter, tab, esc, ctrl, shift, alt,");
            eprintln!("          lctrl, rctrl, lshift, rshift, lalt, ralt, cmd, up, down,");
            eprintln!("          left, right, comma, dot, slash, minus, equal, backquote,");
            eprintln!("          mouse1, mouse2, mouse3");
            std::process::exit(1);
        }
    }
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
        let (dit, dah) = if let Some(ref cfg) = config {
            if let Ok(c) = cfg.lock() {
                (c.dit_trigger.clone(), c.dah_trigger.clone())
            } else {
                return;
            }
        } else {
            // Static triggers when no config provided (shouldn't happen but safe fallback)
            (Trigger::Key(Key::KeyZ), Trigger::Key(Key::KeyX))
        };

        match &event.event_type {
            EventType::KeyPress(k) => {
                if dit == Trigger::Key(*k) {
                    DIT_ON.store(true, Ordering::Release);
                }
                if dah == Trigger::Key(*k) {
                    DAH_ON.store(true, Ordering::Release);
                }
            }
            EventType::KeyRelease(k) => {
                if dit == Trigger::Key(*k) {
                    DIT_ON.store(false, Ordering::Release);
                }
                if dah == Trigger::Key(*k) {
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
