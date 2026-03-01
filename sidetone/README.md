# sidetone

Low-latency audio sidetone companion for KeyBridge.

Listens for the key events that KeyBridge sends over USB HID and plays a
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
  --freq HZ   tone frequency in Hz       (default: 700)
  --vol PCT   volume, 0–100              (default: 50)
  --dit KEY   dit paddle key             (default: [)
  --dah KEY   dah paddle key             (default: ])

Supported keys: [ ] z x q w a s 1 2 f1 f2
```

**macOS:** grant Terminal Accessibility access the first time:
System Settings → Privacy & Security → Accessibility.

## Notes

- Does **not** implement keyer logic — that runs on the KeyBridge device.
- `--dit` and `--dah` must match the keys configured in KeyBridge
  (`set leftkey` / `set rightkey`).
- Keys are observed passively; they still reach whatever application is in focus.
