# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
versioning follows [Semantic Versioning](https://semver.org/).

Components are versioned independently:  
**fw** = firmware · **web** = web-configurator · **sidetone** = sidetone app

## Compatibility Matrix

| Web | Firmware | Sidetone | Config struct | Notes |
|-----|----------|----------|---------------|-------|
| 1.4.1 | ≥ 1.3.0 | ≥ 1.4.0 | v26-byte | Header/version label fixes and UI polish |
| 1.4.0 | ≥ 1.3.0 | ≥ 1.4.0 | v26-byte | Presets, PWA, responsive, CI overhaul; sidetone auto-config |
| 1.3.0 | 1.3.0 | 1.3.0 | v26-byte | CWBridge rename — all components in sync |
| 1.2.0 | 1.2.0 | 1.2.0 | v26-byte | Initial KeyBridge release |

---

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
