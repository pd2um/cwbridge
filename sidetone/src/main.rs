//! sidetone — low-latency audio sidetone for KeyBridge.
//!
//! Audio runs on a dedicated thread with a pre-running oscillator gated by
//! two atomics (DIT_ON / DAH_ON).  Key events set those atomics directly —
//! no mutex or channel in the hot path.
//!
//! Build:  cargo build --release
//! Run:    ./target/release/sidetone [--freq HZ] [--vol PCT] [--dit KEY] [--dah KEY]
//!
//! macOS: grant Accessibility to Terminal:
//!   System Settings → Privacy & Security → Accessibility

use std::env;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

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

fn main() {
    let args: Vec<String> = env::args().collect();

    let mut freq  = 700.0_f32;
    let mut vol   = 0.5_f32;
    let mut dit_s = "z".to_string();
    let mut dah_s = "x".to_string();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--freq" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { freq = v; } }
            "--vol"  => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse::<f32>().ok()) { vol = v / 100.0; } }
            "--dit"  => { i += 1; if let Some(s) = args.get(i) { dit_s = s.clone(); } }
            "--dah"  => { i += 1; if let Some(s) = args.get(i) { dah_s = s.clone(); } }
            "--help" | "-h" => {
                println!("sidetone — KeyBridge audio sidetone\n");
                println!("  --freq HZ   tone frequency in Hz (default 700)");
                println!("  --vol PCT   volume 0-100 (default 50)");
                println!("  --dit KEY   dit key (default z)");
                println!("  --dah KEY   dah key (default x)");
                println!("  Keys: a-z, 0-9, f1-f12, space, enter, tab, backspace, esc,");
                println!("        delete, insert, home, end, pageup, pagedown, capslock,");
                println!("        up, down, left, right,  ` - = [ ] \\ ; ' , . /");
                println!("        kp0-kp9, kpenter, kp+ kp- kp* kp/ kpdel");
                println!("  Mouse: mouse1/lmb/left  mouse2/rmb/right  mouse3/mmb/middle");
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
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
