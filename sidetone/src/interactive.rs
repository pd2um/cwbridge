//! Interactive TUI mode - simple, fast, and functional
//!
//! Lightweight terminal UI for real-time control and profile management.

use std::io::{self, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::style::{Color, Print, ResetColor, SetForegroundColor};
use crossterm::terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{execute, queue};

use crate::audio::run_audio;
use crate::config::{encode_kb1, parse_kb1, trigger_name_to_keycode, DeviceConfig, SharedConfig};
use crate::device::list_device_profiles;
use crate::input::{run_key_listener, trigger_from_str};
use crate::profile::{delete_profile, list_profiles, load_profile, save_profile};
use crate::{DAH_ON, DIT_ON};

#[derive(Clone, Copy)]
enum InputMode {
    None,
    Save,
    Load,
    Import,
}

#[derive(Clone, Copy, PartialEq)]
enum FocusArea {
    Config,
    Profiles,
}

#[derive(Clone, Copy, PartialEq)]
enum ConfigItem {
    Frequency,
    Volume,
    DitKey,
    DahKey,
}

struct UiState {
    input_mode: InputMode,
    input_buffer: String,
    capture_dit: bool,
    capture_dah: bool,
    selected_profile: usize,
    profiles: Vec<(String, bool)>,  // (name, is_device)
    status_line: String,
    exported_kb1: String,
    exported_kb1_time: Option<Instant>,
    show_help: bool,
    last_refresh: Instant,
    focus: FocusArea,
    selected_config_item: ConfigItem,
    first_draw: bool,
    profile_rx: mpsc::Receiver<Vec<(String, bool)>>,
    profile_tx: mpsc::Sender<()>,  // trigger a refresh
    refreshing: bool,
}

impl UiState {
    fn new() -> Self {
        let (result_tx, result_rx) = mpsc::channel();
        let (trigger_tx, trigger_rx) = mpsc::channel::<()>();

        // Background thread for device profile scanning (slow serial I/O)
        thread::spawn(move || {
            // Do initial scan immediately
            let profiles = Self::scan_all_profiles();
            let _ = result_tx.send(profiles);

            // Then wait for refresh triggers
            while trigger_rx.recv().is_ok() {
                let profiles = Self::scan_all_profiles();
                if result_tx.send(profiles).is_err() {
                    break;
                }
            }
        });

        // Start with just local profiles (instant) while device scan runs in background
        let local: Vec<(String, bool)> = list_profiles().into_iter().map(|n| (n, false)).collect();

        Self {
            input_mode: InputMode::None,
            input_buffer: String::new(),
            capture_dit: false,
            capture_dah: false,
            selected_profile: 0,
            profiles: local,
            status_line: "Ready".to_string(),
            exported_kb1: String::new(),
            exported_kb1_time: None,
            show_help: true,
            last_refresh: Instant::now(),
            focus: FocusArea::Config,
            selected_config_item: ConfigItem::Frequency,
            first_draw: true,
            profile_rx: result_rx,
            profile_tx: trigger_tx,
            refreshing: true,  // initial scan is running
        }
    }

    fn input_label(&self) -> &'static str {
        match self.input_mode {
            InputMode::None => "",
            InputMode::Save => "Save profile",
            InputMode::Load => "Load profile",
            InputMode::Import => "Import KB1",
        }
    }

    /// Full scan including device profiles (slow - runs in background thread)
    fn scan_all_profiles() -> Vec<(String, bool)> {
        let mut profiles = Vec::new();
        for name in list_device_profiles() {
            profiles.push((name, true));
        }
        for name in list_profiles() {
            profiles.push((name, false));
        }
        profiles
    }

    /// Quick refresh: only local profiles (instant), triggers background device scan
    fn refresh_local_and_trigger_scan(&mut self) {
        // Immediately update local profiles
        let mut profiles: Vec<(String, bool)> = self.profiles.iter()
            .filter(|(_, is_device)| *is_device)
            .cloned()
            .collect();
        for name in list_profiles() {
            profiles.push((name, false));
        }
        self.profiles = profiles;

        // Trigger background device scan
        let _ = self.profile_tx.send(());
        self.refreshing = true;
    }

    /// Check if background scan has completed
    fn poll_profile_update(&mut self) {
        if let Ok(profiles) = self.profile_rx.try_recv() {
            self.profiles = profiles;
            if self.selected_profile >= self.profiles.len() && !self.profiles.is_empty() {
                self.selected_profile = self.profiles.len() - 1;
            }
            self.refreshing = false;
        }
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(
            stdout,
            EnterAlternateScreen,
            Hide,
            SetForegroundColor(Color::White),
        )?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, ResetColor, Show, LeaveAlternateScreen);
    }
}

/// Run the interactive TUI mode.
pub fn run_interactive(config: Arc<Mutex<SharedConfig>>) {
    // Sync audio atomics from initial config
    if let Ok(cfg) = config.lock() {
        crate::sync_audio_params(&cfg);
    }

    thread::spawn(|| run_audio());

    let listener_config = config.clone();
    thread::spawn(move || run_key_listener(Some(listener_config)));

    thread::sleep(Duration::from_millis(200));

    let guard = TerminalGuard::enter();
    if let Err(e) = guard {
        eprintln!("Failed to initialize terminal UI: {}", e);
        std::process::exit(1);
    }

    let mut state = UiState::new();

    loop {
        // Poll for events with 50ms timeout for smooth updates
        match event::poll(Duration::from_millis(50)) {
            Ok(true) => {
                if let Ok(Event::Key(key)) = event::read() {
                    if handle_key_event(key, &config, &mut state) {
                        break;
                    }
                }
            }
            Ok(false) => {
                // Timeout - continue to update state
            }
            Err(e) => {
                state.status_line = format!("Error: {}", e);
            }
        }

        // Auto-clear KB1 export after 5 seconds
        if let Some(export_time) = state.exported_kb1_time {
            if export_time.elapsed() > Duration::from_secs(5) {
                state.exported_kb1.clear();
                state.exported_kb1_time = None;
            }
        }

        // Check for background profile scan results (non-blocking)
        state.poll_profile_update();

        // Trigger periodic refresh in background
        if state.last_refresh.elapsed() > Duration::from_secs(10) {
            state.refresh_local_and_trigger_scan();
            state.last_refresh = Instant::now();
        }

        // Always redraw at end of loop
        if let Err(e) = draw_ui(&config, &mut state) {
            state.status_line = format!("Draw error: {}", e);
        }
    }
}

/// Create a progress bar visualization
fn progress_bar(value: f32, min: f32, max: f32, width: usize) -> String {
    let ratio = ((value - min) / (max - min)).clamp(0.0, 1.0);
    let filled = (ratio * width as f32) as usize;
    let empty = width.saturating_sub(filled);
    format!("[{}{}]", "█".repeat(filled), "░".repeat(empty))
}

/// Check if a key name conflicts with TUI control keys
fn is_tui_control_key(key_name: &str) -> bool {
    matches!(
        key_name.to_lowercase().as_str(),
        "q" | "h" | "tab" | "j" | "k" | "s" | "l" | "d" | "r" | "i" | "e"
        | "1" | "2" | "esc" | "escape" | "enter" | "return"
        | "up" | "down" | "left" | "right"
        | "arrowup" | "arrowdown" | "arrowleft" | "arrowright"
    )
}

fn draw_ui(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) -> io::Result<()> {
    let mut stdout = io::stdout();
    let (cols, rows) = terminal::size()?;

    // Only do full clear on first draw, then just overwrite lines
    if state.first_draw {
        queue!(stdout, MoveTo(0, 0), Clear(ClearType::All))?;
        state.first_draw = false;
    }
    
    queue!(stdout, SetForegroundColor(Color::White))?;

    if cols < 60 || rows < 15 {
        queue!(
            stdout,
            MoveTo(2, 2),
            Print("Terminal too small. Minimum 60x15")
        )?;
        stdout.flush()?;
        return Ok(());
    }

    let mut y = 0u16;
    let box_width = cols.min(100);

    // Top border
    queue!(
        stdout,
        MoveTo(0, y),
        SetForegroundColor(Color::DarkGrey),
        Print("┌"),
        Print("─".repeat(box_width.saturating_sub(2) as usize)),
        Print("┐"),
        SetForegroundColor(Color::White)
    )?;
    y += 1;

    // Header
    queue!(
        stdout,
        MoveTo(0, y),
        SetForegroundColor(Color::DarkGrey),
        Print("│"),
        SetForegroundColor(Color::Cyan),
        MoveTo(2, y),
        Print("Sidetone Control"),
        SetForegroundColor(Color::DarkGrey),
        MoveTo(box_width.saturating_sub(30), y),
        SetForegroundColor(Color::Green),
        Print("q:quit  h:help  tab:switch"),
        SetForegroundColor(Color::DarkGrey),
        MoveTo(box_width.saturating_sub(1), y),
        Print("│"),
        SetForegroundColor(Color::White)
    )?;
    y += 1;

    // Divider with T-junctions
    let left_col = (box_width / 2).max(32);
    queue!(
        stdout,
        MoveTo(0, y),
        SetForegroundColor(Color::DarkGrey),
        Print("├"),
        Print("─".repeat(left_col.saturating_sub(1) as usize)),
        Print("┬"),
        Print("─".repeat(box_width.saturating_sub(left_col + 2) as usize)),
        Print("┤"),
        SetForegroundColor(Color::White)
    )?;
    y += 1;

    let content_top = y;
    let content_lines = rows.saturating_sub(y + 5);
    // Fixed layout: no shifting when KB1/prompt appears or disappears
    let bottom_lines: u16 = if state.show_help { 12 } else { 3 };
    // collapsed: divider(1) + info(1) + border(1) = 3
    // expanded: divider(1) + header+8 shortcuts(9) + info(1) + border(1) = 12
    let help_y = rows.saturating_sub(bottom_lines);

    if let Ok(cfg) = config.lock() {
        let dit_on = DIT_ON.load(Ordering::Relaxed);
        let dah_on = DAH_ON.load(Ordering::Relaxed);

        // Left column: Configuration
        let config_focused = state.focus == FocusArea::Config;
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(if config_focused { Color::Yellow } else { Color::Cyan }),
            Print(if config_focused { "● CONFIGURATION" } else { "○ CONFIGURATION" }),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        // Frequency with progress bar
        let freq_selected = config_focused && state.selected_config_item == ConfigItem::Frequency;
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(if freq_selected { Color::Yellow } else { Color::White }),
            Print(if freq_selected { "▶ " } else { "  " }),
            Print(format!("Frequency: {:>4} Hz", cfg.frequency as u32)),
            SetForegroundColor(Color::White)
        )?;
        y += 1;
        
        let freq_bar = progress_bar(cfg.frequency, 300.0, 1200.0, 20);
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│   "),
            SetForegroundColor(Color::Green),
            Print(freq_bar),
            SetForegroundColor(Color::DarkGrey),
            Print(" 300-1200"),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        // Volume with progress bar
        let vol_selected = config_focused && state.selected_config_item == ConfigItem::Volume;
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(if vol_selected { Color::Yellow } else { Color::White }),
            Print(if vol_selected { "▶ " } else { "  " }),
            Print(format!("Volume:    {:>3}%", (cfg.volume * 100.0) as u32)),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        let vol_bar = progress_bar(cfg.volume, 0.0, 1.0, 20);
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│   "),
            SetForegroundColor(Color::Green),
            Print(vol_bar),
            SetForegroundColor(Color::DarkGrey),
            Print(" 0-100"),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        // Key mappings
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        let dit_selected = config_focused && state.selected_config_item == ConfigItem::DitKey;
        let dit_conflict = is_tui_control_key(&cfg.dit_name);
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(if dit_selected { Color::Yellow } else { Color::White }),
            Print(if dit_selected { "▶ " } else { "  " }),
            Print(format!("DIT Key:   {:<15}", cfg.dit_name)),
            SetForegroundColor(if dit_conflict { Color::Red } else { Color::DarkGrey }),
            Print(if dit_conflict { " ⚠" } else { "" }),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        let dah_selected = config_focused && state.selected_config_item == ConfigItem::DahKey;
        let dah_conflict = is_tui_control_key(&cfg.dah_name);
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(if dah_selected { Color::Yellow } else { Color::White }),
            Print(if dah_selected { "▶ " } else { "  " }),
            Print(format!("DAH Key:   {:<15}", cfg.dah_name)),
            SetForegroundColor(if dah_conflict { Color::Red } else { Color::DarkGrey }),
            Print(if dah_conflict { " ⚠" } else { "" }),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        // Key states - blinking blocks
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
        y += 1;

        // DIT/DAH indicators: solid when active, dim when off
        queue!(
            stdout,
            MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("DIT  "),
            SetForegroundColor(if dit_on { Color::Yellow } else { Color::DarkGrey }),
            Print(if dit_on { "██" } else { "░░" }),
            SetForegroundColor(Color::White),
            Print("    DAH  "),
            SetForegroundColor(if dah_on { Color::Yellow } else { Color::DarkGrey }),
            Print(if dah_on { "██" } else { "░░" }),
            SetForegroundColor(Color::White)
        )?;
        y += 1;
    }

    // Right column: Profiles
    let prof_x = left_col;
    let mut prof_y = y.saturating_sub(y.saturating_sub(3));
    let profile_focused = state.focus == FocusArea::Profiles;

    queue!(
        stdout,
        MoveTo(prof_x, prof_y),
        SetForegroundColor(Color::DarkGrey),
        Print("│ "),
        SetForegroundColor(if profile_focused { Color::Yellow } else { Color::Cyan }),
        Print(if profile_focused { "● PROFILES" } else { "○ PROFILES" }),
        SetForegroundColor(Color::White)
    )?;
    prof_y += 1;

    if state.profiles.is_empty() {
        queue!(
            stdout,
            MoveTo(prof_x, prof_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("No profiles saved yet")
        )?;
        prof_y += 1;
        queue!(
            stdout,
            MoveTo(prof_x, prof_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::Green),
            Print("Press S to save current config"),
            SetForegroundColor(Color::White)
        )?;
    } else {
        let visible = (content_lines as usize).saturating_sub(5);
        let start = if state.selected_profile >= visible {
            state.selected_profile.saturating_sub(visible - 1)
        } else {
            0
        };

        for (idx, (name, is_device)) in state.profiles.iter().enumerate().skip(start).take(visible) {
            let marker = if idx == state.selected_profile { "▶" } else { " " };
            let src = if *is_device { "[D]" } else { "[L]" };
            let truncated = if name.len() > 25 {
                format!("{}...", &name[..22])
            } else {
                name.clone()
            };

            queue!(
                stdout,
                MoveTo(prof_x, prof_y),
                SetForegroundColor(Color::DarkGrey),
                Print("│ "),
                SetForegroundColor(if idx == state.selected_profile { Color::Green } else { Color::White }),
                Print(format!("{} {} {}", marker, src, truncated)),
                SetForegroundColor(Color::White)
            )?;
            prof_y += 1;
        }
    }

    // Draw vertical borders for the full content area so lines stay continuous.
    for line_y in content_top..help_y {
        queue!(
            stdout,
            MoveTo(0, line_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│"),
            MoveTo(left_col, line_y),
            Print("│"),
            MoveTo(box_width.saturating_sub(1), line_y),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
    }

    // Bottom divider
    queue!(
        stdout,
        MoveTo(0, help_y),
        SetForegroundColor(Color::DarkGrey),
        Print("├"),
        Print("─".repeat(left_col.saturating_sub(1) as usize)),
        Print("┴"),
        Print("─".repeat(box_width.saturating_sub(left_col + 2) as usize)),
        Print("┤"),
        SetForegroundColor(Color::White)
    )?;

    if state.show_help {
        let hy = help_y + 1;
        queue!(
            stdout,
            MoveTo(0, hy),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::Cyan),
            Print("Navigation"),
            SetForegroundColor(Color::DarkGrey)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 1),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  TAB             "),
            SetForegroundColor(Color::DarkGrey),
            Print("switch focus area (Config/Profiles)"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 2),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  ↑/↓ J/K         "),
            SetForegroundColor(Color::DarkGrey),
            Print("navigate items within focus area"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 3),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  ←/→             "),
            SetForegroundColor(Color::DarkGrey),
            Print("adjust frequency/volume (when selected)"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 4),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  ENTER / D       "),
            SetForegroundColor(Color::DarkGrey),
            Print("remap key / load profile / (D)elete"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 5),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  1 / 2           "),
            SetForegroundColor(Color::DarkGrey),
            Print("quick remap DIT/DAH keys"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 6),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  S / L           "),
            SetForegroundColor(Color::DarkGrey),
            Print("save/load profile by name"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 7),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  R / I / E / H   "),
            SetForegroundColor(Color::DarkGrey),
            Print("refresh/import/export KB1/help"),
            SetForegroundColor(Color::White)
        )?;
        queue!(
            stdout,
            MoveTo(0, hy + 8),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::White),
            Print("  Q / ESC         "),
            SetForegroundColor(Color::DarkGrey),
            Print("quit/clear"),
            SetForegroundColor(Color::White)
        )?;

        for line_y in hy..=hy + 8 {
            queue!(
                stdout,
                MoveTo(box_width.saturating_sub(1), line_y),
                SetForegroundColor(Color::DarkGrey),
                Print("│"),
                SetForegroundColor(Color::White)
            )?;
        }
    }

    // Info line: shown in both collapsed and expanded mode, inside the box
    // Priority: prompt/capture > KB1 > (H)elp + status
    let info_y = if state.show_help { help_y + 10 } else { help_y + 1 };
    let max_info_width = box_width.saturating_sub(4) as usize;

    if state.capture_dit || state.capture_dah || !matches!(state.input_mode, InputMode::None) {
        let prompt = if state.capture_dit {
            "▶ Capture DIT: press a key (Esc to cancel)".to_string()
        } else if state.capture_dah {
            "▶ Capture DAH: press a key (Esc to cancel)".to_string()
        } else {
            format!("▶ {}: {}█", state.input_label(), state.input_buffer)
        };
        let display = if prompt.len() > max_info_width {
            format!("{}...", &prompt[..max_info_width.saturating_sub(3)])
        } else {
            format!("{:<width$}", prompt, width = max_info_width)
        };
        queue!(
            stdout,
            MoveTo(0, info_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::Yellow),
            Print(display),
            SetForegroundColor(Color::DarkGrey),
            MoveTo(box_width.saturating_sub(1), info_y),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
    } else if !state.exported_kb1.is_empty() {
        let kb1_text = format!("KB1: {}", &state.exported_kb1);
        let display = if kb1_text.len() > max_info_width {
            format!("{}...", &kb1_text[..max_info_width.saturating_sub(3)])
        } else {
            format!("{:<width$}", kb1_text, width = max_info_width)
        };
        queue!(
            stdout,
            MoveTo(0, info_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::Green),
            Print(display),
            SetForegroundColor(Color::DarkGrey),
            MoveTo(box_width.saturating_sub(1), info_y),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
    } else {
        // Default: help toggle + status
        let status_text = format!("(H)elp │ {}", &state.status_line);
        let display = if status_text.len() > max_info_width {
            format!("{}...", &status_text[..max_info_width.saturating_sub(3)])
        } else {
            format!("{:<width$}", status_text, width = max_info_width)
        };
        queue!(
            stdout,
            MoveTo(0, info_y),
            SetForegroundColor(Color::DarkGrey),
            Print("│ "),
            SetForegroundColor(Color::Green),
            Print("(H)"),
            SetForegroundColor(Color::DarkGrey),
            Print(&display[3..]),
            SetForegroundColor(Color::DarkGrey),
            MoveTo(box_width.saturating_sub(1), info_y),
            Print("│"),
            SetForegroundColor(Color::White)
        )?;
    }

    // Bottom border - always at fixed position
    let bottom_y = if state.show_help { help_y + 11 } else { help_y + 2 };
    queue!(
        stdout,
        MoveTo(0, bottom_y),
        SetForegroundColor(Color::DarkGrey),
        Print("└"),
        Print("─".repeat(box_width.saturating_sub(2) as usize)),
        Print("┘"),
        SetForegroundColor(Color::White)
    )?;

    stdout.flush()?;
    Ok(())
}

fn handle_key_event(key: KeyEvent, config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) -> bool {
    if state.capture_dit || state.capture_dah {
        return handle_capture_key(key, config, state);
    }

    if !matches!(state.input_mode, InputMode::None) {
        return handle_prompt_key(key, config, state);
    }

    match key.code {
        KeyCode::Char('q') | KeyCode::Char('Q') => return true,
        KeyCode::Char('h') | KeyCode::Char('H') => {
            state.show_help = !state.show_help;
            state.first_draw = true; // force full redraw on layout change
        }
        KeyCode::Tab => {
            state.focus = match state.focus {
                FocusArea::Config => FocusArea::Profiles,
                FocusArea::Profiles => FocusArea::Config,
            };
        }
        KeyCode::Up => {
            if state.focus == FocusArea::Config {
                state.selected_config_item = match state.selected_config_item {
                    ConfigItem::Frequency => ConfigItem::Frequency,
                    ConfigItem::Volume => ConfigItem::Frequency,
                    ConfigItem::DitKey => ConfigItem::Volume,
                    ConfigItem::DahKey => ConfigItem::DitKey,
                };
            } else if !state.profiles.is_empty() && state.selected_profile > 0 {
                state.selected_profile -= 1;
            }
        }
        KeyCode::Down => {
            if state.focus == FocusArea::Config {
                state.selected_config_item = match state.selected_config_item {
                    ConfigItem::Frequency => ConfigItem::Volume,
                    ConfigItem::Volume => ConfigItem::DitKey,
                    ConfigItem::DitKey => ConfigItem::DahKey,
                    ConfigItem::DahKey => ConfigItem::DahKey,
                };
            } else if !state.profiles.is_empty() {
                state.selected_profile = (state.selected_profile + 1).min(state.profiles.len() - 1);
            }
        }
        KeyCode::Right => {
            if state.focus == FocusArea::Config {
                match state.selected_config_item {
                    ConfigItem::Frequency => adjust_frequency(config, state, 10.0),
                    ConfigItem::Volume => adjust_volume(config, state, 1.0),
                    _ => {}
                }
            }
        }
        KeyCode::Left => {
            if state.focus == FocusArea::Config {
                match state.selected_config_item {
                    ConfigItem::Frequency => adjust_frequency(config, state, -10.0),
                    ConfigItem::Volume => adjust_volume(config, state, -1.0),
                    _ => {}
                }
            }
        }
        KeyCode::Char('j') | KeyCode::Char('J') => {
            if state.focus == FocusArea::Config {
                state.selected_config_item = match state.selected_config_item {
                    ConfigItem::Frequency => ConfigItem::Volume,
                    ConfigItem::Volume => ConfigItem::DitKey,
                    ConfigItem::DitKey => ConfigItem::DahKey,
                    ConfigItem::DahKey => ConfigItem::DahKey,
                };
            } else if !state.profiles.is_empty() {
                state.selected_profile = (state.selected_profile + 1).min(state.profiles.len() - 1);
            }
        }
        KeyCode::Char('k') | KeyCode::Char('K') => {
            if state.focus == FocusArea::Config {
                state.selected_config_item = match state.selected_config_item {
                    ConfigItem::Frequency => ConfigItem::Frequency,
                    ConfigItem::Volume => ConfigItem::Frequency,
                    ConfigItem::DitKey => ConfigItem::Volume,
                    ConfigItem::DahKey => ConfigItem::DitKey,
                };
            } else if !state.profiles.is_empty() && state.selected_profile > 0 {
                state.selected_profile -= 1;
            }
        }
        KeyCode::Char('1') => {
            state.capture_dit = true;
        }
        KeyCode::Char('2') => {
            state.capture_dah = true;
        }
        KeyCode::Char('e') | KeyCode::Char('E') => {
            export_kb1(config, state);
        }
        KeyCode::Char('i') | KeyCode::Char('I') => {
            state.input_mode = InputMode::Import;
            state.input_buffer.clear();
            state.status_line = "Enter KB1 string to import:".to_string();
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            state.refresh_local_and_trigger_scan();
            state.last_refresh = Instant::now();
            state.status_line = "Refreshing profiles...".to_string();
        }
        KeyCode::Enter => {
            if state.focus == FocusArea::Config {
                match state.selected_config_item {
                    ConfigItem::DitKey => state.capture_dit = true,
                    ConfigItem::DahKey => state.capture_dah = true,
                    _ => {}
                }
            } else {
                load_selected_profile(config, state);
            }
        }
        KeyCode::Char('S') => {
            state.input_mode = InputMode::Save;
            state.input_buffer.clear();
        }
        KeyCode::Char('L') => {
            state.input_mode = InputMode::Load;
            state.input_buffer.clear();
        }
        KeyCode::Char('D') => {
            delete_selected_profile(state);
        }
        KeyCode::Esc => {
            state.exported_kb1.clear();
            state.exported_kb1_time = None;
            state.status_line = "Cleared".to_string();
        }
        _ => {}
    }

    false
}

fn handle_capture_key(key: KeyEvent, config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) -> bool {
    if key.code == KeyCode::Esc {
        state.capture_dit = false;
        state.capture_dah = false;
        state.status_line = "Capture canceled".to_string();
        return false;
    }

    let Some(name) = key_event_to_trigger_name(key) else {
        state.status_line = "Unsupported key".to_string();
        return false;
    };

    let conflict_warning = if is_tui_control_key(&name) {
        " ⚠ conflicts with TUI controls"
    } else {
        ""
    };

    if let Ok(mut cfg) = config.lock() {
        if state.capture_dit {
            cfg.dit_trigger = trigger_from_str(&name);
            cfg.dit_name = name.clone();
            state.status_line = format!("DIT set to '{}'{}",  name, conflict_warning);
        } else if state.capture_dah {
            cfg.dah_trigger = trigger_from_str(&name);
            cfg.dah_name = name.clone();
            state.status_line = format!("DAH set to '{}'{}",  name, conflict_warning);
        }
    }

    state.capture_dit = false;
    state.capture_dah = false;
    false
}

fn handle_prompt_key(key: KeyEvent, config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) -> bool {
    match key.code {
        KeyCode::Esc => {
            state.input_mode = InputMode::None;
            state.input_buffer.clear();
            state.status_line = "Canceled".to_string();
        }
        KeyCode::Enter => {
            let name = state.input_buffer.trim().to_string();
            match state.input_mode {
                InputMode::Save => save_named_profile(config, state, &name),
                InputMode::Load => load_named_profile(config, state, &name),
                InputMode::Import => import_kb1(config, state, &name),
                InputMode::None => {}
            }
            state.input_mode = InputMode::None;
            state.input_buffer.clear();
        }
        KeyCode::Backspace => {
            state.input_buffer.pop();
        }
        KeyCode::Char(c) => {
            if !key.modifiers.contains(KeyModifiers::CONTROL) {
                state.input_buffer.push(c);
            }
        }
        _ => {}
    }
    false
}

fn adjust_frequency(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, delta: f32) {
    if let Ok(mut cfg) = config.lock() {
        let new = (cfg.frequency + delta).clamp(300.0, 1200.0);
        cfg.frequency = new;
        crate::sync_audio_params(&cfg);
        state.status_line = format!("Frequency: {} Hz", new as u32);
    }
}

fn adjust_volume(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, delta_percent: f32) {
    if let Ok(mut cfg) = config.lock() {
        let current = cfg.volume * 100.0;
        let new = (current + delta_percent).clamp(0.0, 100.0);
        cfg.volume = new / 100.0;
        crate::sync_audio_params(&cfg);
        state.status_line = format!("Volume: {}%", new as u32);
    }
}

fn current_device_config(config: &Arc<Mutex<SharedConfig>>) -> Option<DeviceConfig> {
    let cfg = config.lock().ok()?;
    Some(DeviceConfig {
        emulation_mode: if cfg.dit_name.starts_with("mouse") || cfg.dah_name.starts_with("mouse") {
            1
        } else {
            0
        },
        left_key_code: trigger_name_to_keycode(&cfg.dit_name).unwrap_or(b'z'),
        right_key_code: trigger_name_to_keycode(&cfg.dah_name).unwrap_or(b'x'),
        frequency: cfg.frequency,
        volume: cfg.volume,
        dit: cfg.dit_name.clone(),
        dah: cfg.dah_name.clone(),
        payload: None,
    })
}

fn export_kb1(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) {
    let Some(dev_cfg) = current_device_config(config) else {
        state.status_line = "Cannot read config".to_string();
        return;
    };

    if let Some(kb1) = encode_kb1(&dev_cfg) {
        // Write to file for easy copy (raw mode prevents text selection)
        let export_path = dirs_export_path();
        if let Some(parent) = export_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&export_path, &kb1) {
            Ok(()) => {
                state.status_line = format!("KB1 exported → {}", export_path.display());
            }
            Err(_) => {
                state.status_line = "KB1 exported (file write failed)".to_string();
            }
        }
        state.exported_kb1 = kb1;
        state.exported_kb1_time = Some(Instant::now());
    } else {
        state.status_line = "Export failed (unsupported mapping)".to_string();
    }
}

fn dirs_export_path() -> std::path::PathBuf {
    let mut p = dirs_config_dir();
    p.push("last-export.kb1");
    p
}

fn dirs_config_dir() -> std::path::PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let mut p = std::path::PathBuf::from(home);
        p.push(".config/cwbridge");
        return p;
    }
    std::path::PathBuf::from(".")
}

fn import_kb1(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, kb1_string: &str) {
    match parse_kb1(kb1_string) {
        Some(dev_cfg) => {
            if let Ok(mut cfg) = config.lock() {
                cfg.frequency = dev_cfg.frequency;
                cfg.volume = dev_cfg.volume;
                cfg.dit_name = dev_cfg.dit.clone();
                cfg.dah_name = dev_cfg.dah.clone();
                cfg.dit_trigger = trigger_from_str(&dev_cfg.dit);
                cfg.dah_trigger = trigger_from_str(&dev_cfg.dah);
                crate::sync_audio_params(&cfg);
                state.status_line = format!("Imported: {}Hz, {}%, DIT={}, DAH={}",
                    dev_cfg.frequency, dev_cfg.volume, dev_cfg.dit, dev_cfg.dah);
            } else {
                state.status_line = "Failed to lock config".to_string();
            }
        }
        None => {
            state.status_line = "Import failed: invalid KB1 format".to_string();
        }
    }
}

fn save_named_profile(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, name: &str) {
    if name.is_empty() {
        state.status_line = "Name required".to_string();
        return;
    }

    let Some(dev_cfg) = current_device_config(config) else {
        state.status_line = "Cannot read config".to_string();
        return;
    };

    let Some(kb1) = encode_kb1(&dev_cfg) else {
        state.status_line = "Export failed".to_string();
        return;
    };

    match save_profile(name, &kb1) {
        Ok(_) => {
            state.status_line = format!("Saved '{}'", name);
            state.refresh_local_and_trigger_scan();
            if let Some(pos) = state.profiles.iter().position(|(p, _)| p == name) {
                state.selected_profile = pos;
            }
        }
        Err(e) => {
            state.status_line = format!("Save error: {}", e);
        }
    }
}

fn load_named_profile(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, name: &str) {
    if name.is_empty() {
        state.status_line = "Name required".to_string();
        return;
    }

    match load_profile(name) {
        Ok(kb1) => apply_loaded_kb1(config, state, name, &kb1),
        Err(e) => {
            state.status_line = format!("Load error: {}", e);
        }
    }
}

fn delete_selected_profile(state: &mut UiState) {
    if state.profiles.is_empty() {
        state.status_line = "No profiles".to_string();
        return;
    }

    let (name, is_device) = state.profiles[state.selected_profile].clone();
    if is_device {
        state.status_line = "Cannot delete device profiles".to_string();
        return;
    }

    match delete_profile(&name) {
        Ok(()) => {
            state.status_line = format!("Deleted '{}'", name);
            state.refresh_local_and_trigger_scan();
        }
        Err(e) => {
            state.status_line = format!("Delete error: {}", e);
        }
    }
}

fn load_selected_profile(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState) {
    if state.profiles.is_empty() {
        state.status_line = "No profiles".to_string();
        return;
    }

    let (name, is_device) = state.profiles[state.selected_profile].clone();

    if is_device {
        state.status_line = format!("[D] '{}' — device profiles are read-only", name);
        return;
    }

    match load_profile(&name) {
        Ok(kb1) => apply_loaded_kb1(config, state, &name, &kb1),
        Err(e) => {
            state.status_line = format!("Load error: {}", e);
        }
    }
}

fn apply_loaded_kb1(config: &Arc<Mutex<SharedConfig>>, state: &mut UiState, name: &str, kb1: &str) {
    let Some(dev_cfg) = parse_kb1(kb1) else {
        state.status_line = "Invalid KB1".to_string();
        return;
    };

    if let Ok(mut cfg) = config.lock() {
        cfg.frequency = dev_cfg.frequency;
        cfg.volume = dev_cfg.volume;
        cfg.dit_trigger = trigger_from_str(&dev_cfg.dit);
        cfg.dah_trigger = trigger_from_str(&dev_cfg.dah);
        cfg.dit_name = dev_cfg.dit;
        cfg.dah_name = dev_cfg.dah;
        crate::sync_audio_params(&cfg);
    }

    state.status_line = format!("Loaded '{}'", name);
}

fn key_event_to_trigger_name(key: KeyEvent) -> Option<String> {
    match key.code {
        KeyCode::Char(c) => {
            if c.is_ascii() {
                Some(c.to_ascii_lowercase().to_string())
            } else {
                None
            }
        }
        KeyCode::Enter => Some("enter".to_string()),
        KeyCode::Tab => Some("tab".to_string()),
        KeyCode::Backspace => Some("backspace".to_string()),
        KeyCode::Esc => Some("esc".to_string()),
        KeyCode::Delete => Some("delete".to_string()),
        KeyCode::Insert => Some("insert".to_string()),
        KeyCode::Home => Some("home".to_string()),
        KeyCode::End => Some("end".to_string()),
        KeyCode::PageUp => Some("pageup".to_string()),
        KeyCode::PageDown => Some("pagedown".to_string()),
        KeyCode::Up => Some("up".to_string()),
        KeyCode::Down => Some("down".to_string()),
        KeyCode::Left => Some("left".to_string()),
        KeyCode::Right => Some("right".to_string()),
        KeyCode::F(n) => Some(format!("f{}", n)),
        _ => None,
    }
}
