# sidetone

Low-latency audio sidetone companion for CWBridge.

Listens for the key events that CWBridge sends over USB HID and plays a
continuous sine tone as long as a paddle key is held.  The oscillator runs
permanently in the audio thread and is gated by lock-free atomics, keeping
key-to-sound latency well under 10 ms on all platforms.

## Requirements

| Platform | Prerequisite |
|----------|-------------|
| **macOS** | [Rust toolchain](https://rustup.rs) — no system libraries needed |
| **Linux** | Rust + `libasound2-dev libxtst-dev libx11-dev` (Debian/Ubuntu) or `alsa-lib-devel libX11-devel libXtst-devel` (Fedora) |
| **Windows** | Rust + Visual Studio Build Tools |

## Build

```bash
cd sidetone
cargo build --release
```

Binary ends up at `target/release/sidetone` (or `sidetone.exe` on Windows).

## Usage

```text
./target/release/sidetone [options]

Options:
  --freq HZ        tone frequency in Hz (default: 700, or from device)
  --vol PCT        volume 0-100 (default: 50, or from device)
  --dit KEY        dit paddle key override
  --dah KEY        dah paddle key override
  --config KB1:... parse CWBridge export string directly
  --no-device      do not attempt serial device lookup
  --ignore-config  ignore device config and use defaults/CLI only

Without flags, sidetone tries to read config from connected CWBridge first.
```

**macOS:** grant Terminal Accessibility access the first time:
System Settings → Privacy & Security → Accessibility.

## Notes

- Does **not** implement keyer logic — that runs on the CWBridge device.
- If the serial port is busy (for example browser connected), sidetone falls back
  to cached per-device config in `~/.config/cwbridge/sidetone-<serial>.json`.
- `--dit` and `--dah` override the device-configured keys (`set leftkey` / `set rightkey`).
- Keys are observed passively; they still reach whatever application is in focus.
