# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
versioning follows [Semantic Versioning](https://semver.org/).

Components are versioned independently:  
**fw** = firmware · **web** = web-configurator · **sidetone** = sidetone app

## Compatibility Matrix

| Web | Firmware | Sidetone | Config struct | Notes |
|-----|----------|----------|---------------|-------|
| 1.6.1 | 1.6.1 | 1.6.1 | v26-byte | Documentation overhaul: ARCHITECTURE.md accuracy pass, CI pre-release fix |
| 1.6.0 | 1.6.0 | 1.6.0 | v26-byte | Documentation fix: removed incorrect hardware note, corrected pin defaults and audio implementation details |
| 1.6.0 | 1.6.0 | 1.6.0 | v26-byte | Stable release of Morse decode updates and iambic decode fixes |
| 1.6.0-alpha | 1.6.0-alpha.1 | 1.6.0-alpha | v26-byte | Firmware-only fix: Morse decode keeps consecutive dah elements in one character |
| 1.6.0-alpha | 1.6.0-alpha | 1.6.0-alpha | v26-byte | Added Morse decode emulation mode (decoded text output) |
| 1.5.0 | 1.5.0 | 1.5.0 | v26-byte | Unified stable release; aligned major.minor across components |
| 1.5.0-α2 | 1.4.0-α2 | 1.5.0-α1 | v26-byte | On-device DAC sidetone (TC5 + PAM8403); web configurator updated |
| 1.5.0-α2 | 1.4.0-α1 | 1.5.0-α1 | v26-byte | Fix: web update-check uses full prerelease versions (alpha < beta < rc) |
| 1.5.0-α1 | 1.4.0-α1 | 1.5.0-α1 | v26-byte | Stealth events (F13/F16 HID keys); transactional web serial |
| 1.4.1 | ≥ 1.3.0 | ≥ 1.4.0 | v26-byte | Header/version label fixes and UI polish |
| 1.4.0 | ≥ 1.3.0 | ≥ 1.4.0 | v26-byte | Presets, PWA, responsive, CI overhaul; sidetone auto-config |
| 1.3.0 | 1.3.0 | 1.3.0 | v26-byte | CWBridge rename — all components in sync |
| 1.2.0 | 1.2.0 | 1.2.0 | v26-byte | Initial KeyBridge release |

---

## [fw 1.6.1 / web 1.6.1 / sidetone 1.6.1] — 2026-03-13

### Fixed

- **ARCHITECTURE.md**: comprehensive accuracy overhaul — removed non-existent features
  (Configuration Mode, Test Mode, Farnsworth spacing, phantom serial commands), corrected
  command table (added 7 missing commands, removed 3 non-existent ones), fixed export
  format (28 bytes / 38-char Base64url), fixed KB1 payload comment in ConfigStorage.cpp,
  simplified class/lifecycle diagrams, marked all unimplemented features as *(planned)*.
- **CI**: release artifacts now correctly marked as `draft:false`; alpha/beta/rc releases
  automatically flagged as pre-release via Codeberg API.

---

## [docs 1.6.1] — 2026-03-13

### Fixed

- **README**: removed incorrect note claiming D6/D7 are hardwired to the TX/RX LEDs.
  The TX\_LED (PA19) and RX\_LED (PA18) are separate MCU pins not exposed on the header;
  D6/D7 are ordinary GPIO/UART pins. The LED activity visible during Morse decode output
  is caused by USB HID report transmission, not by paddle GPIO state.
- **ARCHITECTURE.md**: corrected default paddle pin numbers from Pin 6/7 to Pin 1/2 in
  all three locations (Physical Connections section, main system diagram, data-flow diagram).
- **ARCHITECTURE.md**: corrected audio sidetone description from PWM/square-wave to
  DAC-based DDS (TC5 ISR, sine wavetable on A0/DAC0).
- **ARCHITECTURE.md**: corrected sidetone frequency range from 400–1000 Hz to 500–900 Hz;
  default from 600 Hz to 550 Hz (matching `Config.h`).
- **ARCHITECTURE.md**: updated stale source-file comments that described AudioModule as
  a PWM skeleton; it is a fully implemented DAC/DDS module.
- **include/Config.h**: removed the same incorrect D6/D7 LED comment.

---

## [fw 1.6.0] — 2026-03-11

### Changed

- Release stabilization from `1.6.0-alpha.1` to **1.6.0**

## [web 1.6.0] — 2026-03-11

### Changed

- Release stabilization from `1.6.0-alpha` to **1.6.0**

## [sidetone 1.6.0] — 2026-03-11

### Changed

- Release stabilization from `1.6.0-alpha` to **1.6.0**
- Firmware compatibility label set to `1.6.0`

## [fw 1.6.0-alpha] — 2026-03-11

### Added

- New emulation mode: **Morse decode** (`set emulation d`) that translates Morse timing to text characters

### Changed

- Emulation enum extended with `EMULATION_MORSE_DECODE`
- Config validation accepts the new emulation mode value

## [fw 1.6.0-alpha.1] — 2026-03-11

### Fixed

- Morse decode in iambic modes no longer splits consecutive dah elements into separate letters
- Letter/word boundary detection now relies on inactivity timing, preventing `m` (`--`) from becoming `tt`

## [web 1.6.0-alpha] — 2026-03-11

### Added

- New Emulation option: **Morse decode**
- Test tab notes and adaptive timing UI now apply to Morse text and Morse decode modes

### Changed

- Preset text updated to describe decoded text output mode

## [sidetone 1.6.0-alpha] — 2026-03-11

### Changed

- Firmware compatibility label set to `1.6.0-alpha`

## [fw 1.5.0] — 2026-03-10

### Changed

- Release stabilization from `1.4.0-alpha.x` to **1.5.0**
- Major.minor aligned with web configurator and sidetone app

## [web 1.5.0] — 2026-03-10

### Changed

- Release stabilization from `1.5.0-alpha.x` to **1.5.0**
- Version label and embedded firmware target updated to stable 1.5.0

## [sidetone 1.5.0] — 2026-03-10

### Changed

- Release stabilization from `1.5.0-alpha.1` to **1.5.0**
- Firmware compatibility label set to `1.5.0`

## [fw 1.4.0-alpha.2] — 2026-03-12

### Added

- **AudioModule**: full on-device sidetone via internal DAC (A0/DAC0) and PAM8403 amplifier
  - TC5 hardware timer at 24 kHz sample rate (Match Frequency mode, GCLK0)
  - DDS phase accumulator with 64-entry sine LUT (int16_t, ±511 range)
  - 4 ms linear amplitude envelope for click suppression on start/stop
  - Q15 volume scaling; runtime frequency (500–900 Hz) and volume (0–100%) control
  - Auto-powers-down DAC output when envelope reaches zero
- Wiring documentation added to README (DAC → 1 kΩ/100 nF RC → PAM8403 BTL)

### Changed

- Default sidetone frequency: 600 Hz → **700 Hz** (`Config.h`)
- CONFIGURATION.md: audio section updated to reflect implemented module

---

## [web 1.5.0-alpha.2] — 2026-03-08

### Fixed

- Update-check now compares full prerelease versions with intelligent prerelease ordering (alpha < beta < rc)
- Device with v1.4.0-alpha.321 vs embedded v1.4.0-beta.123 now correctly shows update available

### Changed

- `versiondetail` is fetched only when KB1 prerelease flag is true (lazy on-demand)
- Update comparison uses parsed version components: base semver + prerelease tag + numeric suffix

---

## [fw 1.4.0-alpha.1] — 2026-03-08

### Added

- `set stealth <0|1>` command — configures F13/F16 as paddle keys for lock-free sidetone
- F13-F24 (0xF0-0xFB) as assignable HID key codes
- PrintScreen (0xCE), ScrollLock (0xCF), Pause (0xD0) as assignable HID key codes

## [sidetone 1.5.0-alpha.1] — 2026-03-08

### Added

- `--stealth-events` flag — listen for F13/F16 instead of serial key stream
- F13-F24 support with platform-specific keycode mapping (macOS, Linux, Windows)
- ScrollLock, Pause, PrintScreen in key-from-string parser and keycode maps

## [web 1.5.0-alpha.1] — 2026-03-08

### Added

- Stealth Events toggle in Keys tab — one-click switch to F13/F16 mode
- "Stealth Sidetone" application preset
- F13-F24, PrintScreen, ScrollLock, Pause in key datalist and browser test keyMap

### Changed

- Serial port is now non-locking: opens only during commands, frees port for sidetone between actions

## [web 1.4.1] — 2026-03-07

### Changed

- Apply & Save is now disabled when no settings are changed
- Renamed the Transfer tab to Tools
- Fixed header label: embedded firmware version now shows as `fw v...` (not `web v...`)

## [sidetone 1.4.0] — 2026-03-07

### Added

- Read CWBridge config automatically over serial (`getconfig` / `KB1:`)
- New `--config KB1:...` option to import config directly from export string
- Per-device config cache using USB serial number

### Changed

- If serial port is busy (for example browser connected), sidetone now falls back to cached config
- CLI overrides remain available (`--freq`, `--vol`, `--dit`, `--dah`)
- Added `--no-device` and `--ignore-config` startup modes

## [web 1.4.0] — 2026-03-06

### Added

- Application presets for VBand, didahdit.com, MorseCode.World, CWBridge Default, Mouse, and Morse Text
- Own version number for web-configurator (shown in header)
- PWA support — installable as app from Chrome/Edge (standalone window, app icon)
- Downloadable as standalone HTML file in Forgejo releases
- Responsive layout for mobile and tablet (Android + USB OTG)
- Presets section collapsed by default, expandable on click

### Changed

- Web-configurator, firmware, and sidetone now versioned independently
- CI: selective builds (only changed components), per-component releases, rolling "Latest" release

## [fw 1.3.0 · web 1.3.0 · sidetone 1.3.0] — 2026-03-03

### Changed

- Project renamed from **KeyBridge** to **CWBridge**
- All references to the old name updated across source code, documentation, and web interface

## [1.2.0] — earlier

### Added

- Initial stable release under the KeyBridge name
