//! sidetone — low-latency audio sidetone for CWBridge
//!
//! Audio runs on a dedicated thread with a pre-running oscillator gated by
//! two atomics (DIT_ON / DAH_ON). Key events set those atomics directly —
//! no mutex or channel in the hot path.
//!
//! Build:  cargo build --release
//! Run:    ./target/release/sidetone [options]
//!         ./target/release/sidetone --interactive  # interactive console mode
//!         ./target/release/sidetone --no-device    # standalone, no USB lookup
//!
//! macOS: grant Accessibility to Terminal:
//!   System Settings → Privacy & Security → Accessibility

use std::env;
use std::io::IsTerminal;
use std::sync::{Arc, Mutex};
use std::thread;

use sidetone::audio::run_audio;
use sidetone::config::{encode_kb1, parse_kb1, trigger_name_to_keycode, DeviceConfig, SharedConfig};
use sidetone::device::{read_device_config, save_cache};
use sidetone::input::{run_key_listener, trigger_from_str};
use sidetone::interactive::run_interactive;
use sidetone::profile::{delete_profile, list_profiles, load_profile, save_profile};

fn main() {
    let args: Vec<String> = env::args().collect();

    // Default settings
    let mut freq = 700.0_f32;
    let mut vol = 0.5_f32;
    let mut dit_s = "z".to_string();
    let mut dah_s = "x".to_string();
    let mut no_device = false;
    let mut ignore_config = false;
    let mut stealth_events = false;
    let mut kb1_string: Option<String> = None;
    let mut export_config = false;
    let mut profile_save_name: Option<String> = None;
    let mut profile_load_name: Option<String> = None;
    let mut profile_delete_name: Option<String> = None;
    let mut profile_list = false;

    // Parse arguments
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--freq" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f32>().ok()) {
                    freq = v.clamp(300.0, 1200.0);
                }
            }
            "--vol" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f32>().ok()) {
                    vol = v.clamp(0.0, 100.0) / 100.0;
                }
            }
            "--dit" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    dit_s = s.clone();
                }
            }
            "--dah" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    dah_s = s.clone();
                }
            }
            "--config" | "--import" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    kb1_string = Some(s.clone());
                }
            }
            "--export-config" => {
                export_config = true;
            }
            "--profile-save" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    profile_save_name = Some(s.clone());
                }
            }
            "--profile-load" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    profile_load_name = Some(s.clone());
                }
            }
            "--profile-delete" => {
                i += 1;
                if let Some(s) = args.get(i) {
                    profile_delete_name = Some(s.clone());
                }
            }
            "--profile-list" => {
                profile_list = true;
            }
            "--interactive" | "-i" => {
                // Handled after config resolution
            }
            "--daemon" => {
                // Handled after config resolution
            }
            "--no-device" => {
                no_device = true;
            }
            "--ignore-config" => {
                ignore_config = true;
            }
            "--stealth-events" => {
                stealth_events = true;
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            _ => {
                if args[i].starts_with('-') {
                    eprintln!("warning: unknown option '{}' (ignored)", args[i]);
                }
            }
        }
        i += 1;
    }

    // Track which settings were explicitly set via CLI
    let cli_freq = args.windows(2).any(|w| w[0] == "--freq");
    let cli_vol = args.windows(2).any(|w| w[0] == "--vol");
    let cli_dit = args.windows(2).any(|w| w[0] == "--dit");
    let cli_dah = args.windows(2).any(|w| w[0] == "--dah");

    // Handle profile list command
    if profile_list {
        let list = list_profiles();
        if list.is_empty() {
            println!("No profiles found.");
        } else {
            for p in list {
                println!("{}", p);
            }
        }
        std::process::exit(0);
    }

    // Handle profile delete command
    if let Some(name) = profile_delete_name {
        match delete_profile(&name) {
            Ok(()) => println!("Deleted profile '{}'.", name),
            Err(e) => {
                eprintln!("[profile] {}", e);
                std::process::exit(1);
            }
        }
        std::process::exit(0);
    }

    // Load profile if specified
    if kb1_string.is_none() {
        if let Some(name) = profile_load_name {
            match load_profile(&name) {
                Ok(s) => {
                    eprintln!("[profile] Loaded '{}'.", name);
                    kb1_string = Some(s);
                }
                Err(e) => {
                    eprintln!("[profile] {}", e);
                    std::process::exit(1);
                }
            }
        }
    }

    // Resolve device config: --config string > device read (with cache fallback) > defaults
    let dev_cfg = if let Some(ref kb1) = kb1_string {
        match parse_kb1(kb1) {
            Some(cfg) => {
                eprintln!(
                    "[config] Parsed KB1 string: {} Hz, {}%, dit='{}', dah='{}'",
                    cfg.frequency as u32,
                    (cfg.volume * 100.0) as u32,
                    cfg.dit,
                    cfg.dah
                );
                save_cache("cli", &cfg);
                Some(cfg)
            }
            None => {
                eprintln!("[config] Invalid KB1 string");
                None
            }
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

    // Merge device config with CLI overrides
    if let Some(dev) = dev_cfg {
        if !cli_freq {
            freq = dev.frequency;
        }
        if !cli_vol {
            vol = dev.volume;
        }
        if !cli_dit {
            dit_s = dev.dit.clone();
        }
        if !cli_dah {
            dah_s = dev.dah.clone();
        }

        let mut resolved = dev;
        if cli_freq {
            resolved.frequency = freq;
        }
        if cli_vol {
            resolved.volume = vol;
        }
        if cli_dit {
            resolved.dit = dit_s.clone();
        }
        if cli_dah {
            resolved.dah = dah_s.clone();
        }

        // Handle export/save commands with resolved config
        if export_config || profile_save_name.is_some() {
            let Some(kb1) = encode_kb1(&resolved) else {
                eprintln!("[config] Unable to export KB1 (unsupported key mapping)");
                std::process::exit(1);
            };

            if let Some(name) = profile_save_name {
                match save_profile(&name, &kb1) {
                    Ok(path) => println!("Saved profile '{}' to {}", name, path.display()),
                    Err(e) => {
                        eprintln!("[profile] {}", e);
                        std::process::exit(1);
                    }
                }
                std::process::exit(0);
            }

            if export_config {
                println!("{}", kb1);
                std::process::exit(0);
            }
        }
    }

    // Handle export/save with defaults (no device config)
    if export_config || profile_save_name.is_some() {
        let base = DeviceConfig {
            emulation_mode: if dit_s.starts_with("mouse") || dah_s.starts_with("mouse") {
                1
            } else {
                0
            },
            left_key_code: trigger_name_to_keycode(&dit_s).unwrap_or(b'z'),
            right_key_code: trigger_name_to_keycode(&dah_s).unwrap_or(b'x'),
            frequency: freq,
            volume: vol,
            dit: dit_s.clone(),
            dah: dah_s.clone(),
            payload: None,
        };
        let Some(kb1) = encode_kb1(&base) else {
            eprintln!("[config] Unable to export KB1 (unsupported key mapping)");
            std::process::exit(1);
        };
        if let Some(name) = profile_save_name {
            match save_profile(&name, &kb1) {
                Ok(path) => println!("Saved profile '{}' to {}", name, path.display()),
                Err(e) => {
                    eprintln!("[profile] {}", e);
                    std::process::exit(1);
                }
            }
            std::process::exit(0);
        }
        println!("{}", kb1);
        std::process::exit(0);
    }

    // Lock-free "invisible" event mode over keyboard HID.
    // Apply this after device/CLI resolution so it cannot be overwritten by device config.
    if stealth_events {
        if !cli_dit {
            dit_s = "f13".to_string();
        }
        if !cli_dah {
            dah_s = "f16".to_string();
        }
    }

    // Create shared configuration
    let dit = trigger_from_str(&dit_s);
    let dah = trigger_from_str(&dah_s);

    let shared_config = Arc::new(Mutex::new(SharedConfig {
        frequency: freq,
        volume: vol,
        dit_trigger: dit.clone(),
        dah_trigger: dah.clone(),
        dit_name: dit_s.clone(),
        dah_name: dah_s.clone(),
    }));

    const SIDETONE_VERSION: &str = env!("CARGO_PKG_VERSION");
    const FIRMWARE_VERSION: &str = "1.6.0-alpha";
    
    println!("sidetone v{} (fw v{})  {} Hz  {}%  (dit='{}' dah='{}')",
        SIDETONE_VERSION,
        FIRMWARE_VERSION,
        freq as u32,
        (vol * 100.0) as u32,
        dit_s,
        dah_s
    );

    // Interactive mode selection:
    // - explicit --interactive/-i forces interactive mode
    // - explicit --daemon forces daemon mode
    // - otherwise, auto-enable interactive mode on TTY stdin+stdout
    let interactive_flag = args.iter().any(|a| a == "--interactive" || a == "-i");
    let daemon_flag = args.iter().any(|a| a == "--daemon");
    let auto_interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let interactive = if daemon_flag {
        false
    } else if interactive_flag {
        true
    } else {
        auto_interactive
    };

    if interactive {
        println!("Interactive TUI mode — press 'h' for keys, 'q' to quit");
        run_interactive(shared_config);
    } else {
        println!("Daemon mode — Ctrl+C to quit");
        println!("Accessibility required for key/mouse capture");

        // Sync audio atomics before starting audio thread
        sidetone::sync_audio_params(&shared_config.lock().unwrap());

        // Audio on a background thread; rdev::listen blocks the main thread
        thread::spawn(|| run_audio());

        run_key_listener(Some(shared_config));
    }
}

fn print_help() {
    const SIDETONE_VERSION: &str = env!("CARGO_PKG_VERSION");
    const FIRMWARE_VERSION: &str = "1.6.0-alpha";
    
    println!("sidetone {} — CWBridge audio sidetone (for fw {})\n", SIDETONE_VERSION, FIRMWARE_VERSION);
    println!("  --freq HZ        tone frequency in Hz (default 700)");
    println!("  --vol PCT        volume 0-100 (default 50)");
    println!("  --dit KEY        dit key (default z)");
    println!("  --dah KEY        dah key (default x)");
    println!("  --config KB1:... use config string from web configurator export");
    println!("  --import KB1:... alias of --config");
    println!("  --export-config  print current settings as KB1 string and exit");
    println!("  --profile-list   list local sidetone profiles");
    println!("  --profile-load NAME   load KB1 profile before device lookup");
    println!("  --profile-save NAME   save current settings as KB1 profile and exit");
    println!("  --profile-delete NAME delete a local profile and exit");
    println!("  --interactive, -i     force interactive TUI mode");
    println!("  --daemon              force non-interactive daemon mode");
    println!("  --no-device      don't look for a CWBridge device");
    println!("  --ignore-config  connect to device but ignore its settings");
    println!("  --stealth-events use lock-free hidden HID keys (F13/F16)");
    println!();
    println!("  Keys: a-z, 0-9, f1-f24, space, enter, tab, esc,");
    println!("        space, enter, tab, backspace, esc,");
    println!("        delete, insert, home, end, pageup, pagedown, capslock,");
    println!("        up, down, left, right,  ` - = [ ] \\ ; ' , . /");
    println!("        kp0-kp9, kpenter, kp+ kp- kp* kp/ kpdel");
    println!("  Mouse: mouse1/lmb/left  mouse2/rmb/right  mouse3/mmb/middle");
    println!();
    println!("  Auto mode: interactive shell => interactive console, otherwise daemon.");
    println!("  In interactive mode, a full-screen TUI is shown.");
    println!("  Use arrows for freq/volume, 1/2 to remap dit/dah, q to quit.");
    println!();
    println!("  Device config is read automatically via USB and cached in");
    println!("  ~/.config/cwbridge/sidetone-<serial>.json. If the port is busy (e.g.");
    println!("  browser connected), the cached config is used. CLI flags override.");
}
