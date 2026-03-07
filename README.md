# CWBridge

USB HID interface for morse keys and iambic paddles, based on the Seeeduino XIAO SAMD21.
Paddle presses are translated to configurable keyboard or mouse events, making it
compatible with any CW training or logging application without special drivers.

![Status](https://img.shields.io/badge/status-stable-brightgreen)
![Platform](https://img.shields.io/badge/platform-SAMD21-blue)
![License](https://img.shields.io/badge/license-MIT-green)
![Security](https://img.shields.io/badge/security-scanned-blue)

## Quick Start

No installation needed — everything runs from the browser.

1. Open **[pd2um.codeberg.page/cwbridge](https://pd2um.codeberg.page/cwbridge/)** in Chrome or Edge.
2. **First use:** go to the **Tools** tab and click **Flash firmware** to install the firmware on a blank XIAO.
   Double-press the reset button if prompted, then select the *Arduino* disk.
3. Connect CWBridge via USB, click **Connect Device**, and select the serial port.
4. Adjust settings and click **Apply & Save**.

That's it — no drivers, no build tools, no software to install.

## Features

- **USB HID emulation** — keyboard, mouse, or morse text mode; configurable key assignments, modifier keys
- **Iambic keyer** — Iambic A/B, Ultimatic, Bug mode; squeeze memory; configurable WPM
- **LED feedback** — blinks with each element, idle breathing pattern
- **Flash storage** — configuration survives power cycles (`save` / `erase` commands)
- **Web configurator** — browser-based UI via Web Serial (Chrome/Edge, no install needed), with presets, PWA install support, and responsive layout
- **Debouncing** — stable-window debounce, configurable 1–50 ms
- **Paddle reversal** — swap left/right in firmware without rewiring
- **Sidetone companion** — low-latency desktop audio sidetone, auto-reading CWBridge config

### On the roadmap

- PWM sidetone on-device (not yet implemented)
- Memory keyer (store and replay messages)
- Morse decoder

## Hardware

### Requirements

- Seeeduino XIAO SAMD21
- Morse straight key or iambic paddle
- USB-C cable

CWBridge runs on the same hardware as [PE1HVH's Configurable Morse Code Interface](https://github.com/pe1hvh/configurable_morse_code_interface), a well-documented DIY project by PE1HVH. His project is where this hardware
combination originated: Seeeduino XIAO SAMD21 on pins 6/7/GND, housed in a 3D-printed case.
If you want a ready-made enclosure design or an alternative firmware with a WebUSB
online configurator, take a look at his project.

### Wiring

```text
Pin 6  →  Left paddle / dit  (closes to GND when pressed)
Pin 7  →  Right paddle / dah (closes to GND when pressed)
GND    →  Key common
```

A 3.5 mm or 6.35 mm stereo jack works well. Tip = dit, ring = dah, sleeve = GND.

## Getting Started

### Build and upload from source

Only needed if you want to modify the firmware.

```bash
git clone https://codeberg.org/pd2um/cwbridge.git
cd cwbridge
platformio run --target upload
```

PlatformIO installs all dependencies automatically. Alternatively, install the
PlatformIO extension for VS Code and use the built-in upload button.

Once uploaded, open a text editor and press the paddle — `z` (dit) and `x` (dah)
appear by default.

### Serial monitor

```bash
platformio device monitor --filter send_on_enter --echo
```

`--filter send_on_enter` sends the full line on Enter (required for multi-word commands);
`--echo` shows what you type.

Or use any terminal at 115200 baud.

**Commands:**

```text
set mode <0-4>        key mode  0=Straight  1=IambicA  2=IambicB  3=Ultimatic  4=Bug
set emulation <k|m|t> emulation k=Keyboard  m=Mouse  t=Morse text
set leftkey <key>     dit key (e.g. z, [, <space>, <f1>)
set rightkey <key>    dah key
set key <key>         both paddles (straight key)
set wpm <5-60>        words per minute
set debounce <1-50>   debounce window in ms
set reverse <0|1>     swap left/right paddle
set led <0|1>         LED on/off
set pin left <0-10>   GPIO pin for left/straight key
set pin right <0-10>  GPIO pin for right paddle
set pin swap          swap left and right pins

status                show current configuration
help                  show all commands
save                  save configuration to flash
erase                 erase saved configuration
reset                 reset to compiled defaults
export                export config as KB1 string
```

### Default settings

```text
Mode:          Iambic B
Left key:      z  (dit)
Right key:     x  (dah)
WPM:           20  (dit = 60 ms)
Debounce:      5 ms
Emulation:     Keyboard
LED:           on
```

### Persistent configuration

```text
set wpm 25
set leftkey [
set rightkey ]
save
```

Configuration loads automatically on startup. Use `erase` to revert to compiled defaults.

### Changing compile-time defaults

Edit `include/Config.h` and rebuild:

```cpp
const CWBridgeConfig DEFAULT_CONFIG = {
    .wpm            = 25,
    .leftPaddleKey  = '[',
    .rightPaddleKey = ']',
    // ...
};
```

## Sidetone

The `sidetone/` directory contains a Rust companion app that listens for CWBridge USB HID key events and plays a low-latency audio tone on the host computer.

Key features:

- Auto-configuration from connected CWBridge (`getconfig` over serial)
- Per-device cache by USB serial number (used when serial port is busy, for example while browser is connected)
- Manual overrides via CLI flags
- Optional `KB1:` import (`--config`) for fully offline/standalone use

```bash
cd sidetone
cargo build --release
./target/release/sidetone
```

Useful options:

```text
--freq HZ        tone frequency in Hz
--vol PCT        volume 0-100
--dit KEY        dit key override
--dah KEY        dah key override
--config KB1:... parse CWBridge export string directly
--no-device      start without attempting serial device lookup
--ignore-config  ignore device config and use defaults/CLI only
```

See `sidetone/README.md` for platform-specific build notes.

Pre-built binaries for **Linux x86_64**, **Linux armhf**, and **Windows x64** are attached to each versioned sidetone release, and mirrored in **Latest Downloads** (`latest`). For macOS, build from source with `cargo build --release` in `sidetone/`.

## Web Configurator

The configurator is hosted at **[pd2um.codeberg.page/cwbridge](https://pd2um.codeberg.page/cwbridge/)** — open it in Chrome or Edge, click **Connect Device**, select the CWBridge serial port, and adjust settings from the browser.

You can also run it offline: open `web/index.html` directly from the repository folder in Chrome or Edge — no server or internet connection required.

Capabilities:

- All runtime parameters (mode, keys, WPM, debounce, pins, LED)
- Named profile management — save, load, delete
- Application presets for common CW apps
- Export / import config strings (`KB1:…`) for backup and sharing
- Raw serial console
- PWA support (installable app)
- Responsive layout for mobile/tablet

Requires the Web Serial API: Chrome 89+ or Edge 89+. Not supported in Firefox or Safari.

### Firmware update

The configurator can flash new firmware without PlatformIO or any other tools.
When the embedded web version is newer than the device firmware, an update notice
appears automatically.

1. Click **Flash firmware** on the Tools tab.
   If the device is connected, it enters bootloader mode automatically.
   Otherwise, double-press the XIAO reset button until the *Arduino* disk appears.
2. A folder picker opens — select the **Arduino** boot disk and click Open.
3. The firmware is written and the XIAO reboots. The configurator reconnects and
   confirms the new version.

## Architecture

A central event loop reads paddle state, runs the keyer state machine, and
broadcasts events to registered modules (HID, LED, Audio). Modules implement
a common interface and can be enabled or disabled at runtime.

```text
InputHandler → IambicKeyer → broadcastEvent() → [ HIDModule, LEDModule, AudioModule ]
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for diagrams and detail.

### Adding a module

1. Subclass `ModuleInterface` in `include/` and `src/`
2. Add any new config fields to `include/Config.h`
3. Call `registerModule(&myModule)` in `setup()` in `main.cpp`

The module then receives `handleEvent()` calls for every paddle event and
`update()` on every loop iteration.

## Versioning

The three components are versioned independently:

| Component | Version location | Current |
|---|---|---|
| Firmware | `include/Version.h` | 1.3.0 |
| Web configurator | `web/index.html` (`_webVersion`) | 1.4.1 |
| Sidetone app | `sidetone/Cargo.toml` | 1.4.0 |

Git tags use a component prefix: `fw/1.3.0`, `web/1.4.1`, `sidetone/1.4.0`.

The web-configurator and firmware share the same config struct (26-byte binary
format). When the struct changes, both must be updated. The sidetone app is fully
independent — it only listens for USB HID events.

See the compatibility matrix in [CHANGELOG.md](CHANGELOG.md) for which versions
work together.

## Project Status

| Component                      | Status   | Notes |
|-------------------------------|----------|-------|
| USB HID — keyboard            | done     | |
| USB HID — mouse               | done     | |
| USB HID — morse text output   | done     | types ITU dot-dash notation (`. - / `) via keyboard HID |
| Iambic keyer (A/B/Ultimatic/Bug) | done  | |
| Input debouncing              | done     | |
| Flash storage                 | done     | |
| Serial commands               | done     | |
| LED feedback                  | done     | element blink + idle breathing |
| Web configurator              | done     | |
| Firmware update (web UI)      | done     | UF2 flash from browser, auto-reconnect |
| Sidetone (companion app)      | done     | see `sidetone/` |
| PWM sidetone on-device        | planned  | |
| Memory keyer                  | planned  | |
| Morse decoder                 | planned  | |

## Project Structure

```text
cwbridge/
├── include/          header files
│   └── Version.h     firmware version (CWBRIDGE_VERSION)
├── src/              firmware source
│   └── main.cpp      main loop and serial command handler
├── web/
│   └── index.html    browser-based configurator (own version: _webVersion)
├── sidetone/         low-latency audio sidetone (Rust, own version in Cargo.toml)
├── tools/
│   ├── bootloader.py emergency bootloader trigger (1200-baud touch)
│   └── embed_firmware.py
├── ARCHITECTURE.md
├── CONFIGURATION.md
├── CHANGELOG.md      changelog + compatibility matrix
└── platformio.ini
```

## Use Cases

- CW practice with [LCWO](https://lcwo.net/), [didahdit.com](https://didahdit.com/), [vband](https://hamradio.solutions/vband/) or [Morse Code Trainer](https://morsecode.world/)
- Contest logging with software that accepts keyboard input
- Custom input device for accessibility needs

## Troubleshooting

**No keyboard output** — check USB connection, verify `status` in serial monitor
shows the expected key mode, try in a plain text editor first.

**Double triggers / missed inputs** — adjust `set debounce`. Increase for bouncy
contacts (try 10–15 ms), decrease if inputs are missed at high speed.

**Paddle wired backwards** — use `set reverse 1` or swap physically.

**Compilation errors** — run `platformio run --target clean` then rebuild.

## License

MIT — see [LICENSE](LICENSE).

## Author

[PD2UM](https://codeberg.org/pd2um)

## Related

**Similar hardware interface projects:**

- [pe1hvh/configurable_morse_code_interface](https://github.com/pe1hvh/configurable_morse_code_interface) — Same XIAO SAMD21 hardware, WebUSB online configurator, 3D-printed case by PE1HVH
- [dilshan/usb-morse-keyer](https://github.com/dilshan/usb-morse-keyer) — PIC16F886-based USB CW keyer with own PCB design
- [bontebok/PicoKeyer](https://github.com/bontebok/PicoKeyer) — Raspberry Pi Pico keyer, outputs USB MIDI instead of HID keyboard
- [entitybtw/arduino-nano-morse-keyboard](https://github.com/entitybtw/arduino-nano-morse-keyboard) — Arduino Nano USB adapter for straight key

**Keyer firmware:**

- [k3ng/k3ng_cw_keyer](https://github.com/k3ng/k3ng_cw_keyer) — Full-featured Arduino CW keyer, RF/sidetone focused

**Training and practice:**

- [LCWO](https://lcwo.net/)
- [didahdit.com](https://didahdit.com/)
- [vband](https://hamradio.solutions/vband/)
- [Morse Code Trainer](https://morsecode.world/)
- [ARRL — Learning Morse Code](http://www.arrl.org/learning-morse-code)
