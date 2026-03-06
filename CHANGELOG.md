# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
versioning follows [Semantic Versioning](https://semver.org/).

Components are versioned independently:  
**fw** = firmware · **web** = web-configurator · **sidetone** = sidetone app

## Compatibility Matrix

| Web | Firmware | Sidetone | Config struct | Notes |
|-----|----------|----------|---------------|-------|
| 1.6.0 | ≥ 1.3.0 | ≥ 1.3.0 | v26-byte | Responsive layout for mobile/tablet |
| 1.5.0 | ≥ 1.3.0 | ≥ 1.3.0 | v26-byte | PWA support, downloadable release |
| 1.4.0 | ≥ 1.3.0 | ≥ 1.3.0 | v26-byte | Presets feature (web-only change) |
| 1.3.0 | 1.3.0 | 1.3.0 | v26-byte | CWBridge rename — all components in sync |
| 1.2.0 | 1.2.0 | 1.2.0 | v26-byte | Initial KeyBridge release |

---

## [web 1.6.0] — 2026-03-06

### Added

- Responsive layout for mobile and tablet (Android + USB OTG)
- Touch-friendly buttons, tabs, and form controls (≥36px targets)
- Stacking form fields on narrow screens
- Header wraps into two rows on small viewports

## [web 1.5.0] — 2026-03-06

### Added

- PWA support — installable as app from Chrome/Edge (standalone window, app icon)
- Downloadable as standalone HTML file in Forgejo releases
- CI: release job now creates Forgejo releases for web/* tags

## [web 1.4.0] — 2026-03-06

### Added

- Application presets for VBand, didahdit.com, MorseCode.World, CWBridge Default, Mouse, and Morse Text
- Own version number for web-configurator (shown in header as "web v1.4.0")

### Changed

- Web-configurator, firmware, and sidetone now versioned independently

## [fw 1.3.0 · web 1.3.0 · sidetone 1.3.0] — 2026-03-03

### Changed

- Project renamed from **KeyBridge** to **CWBridge**
- All references to the old name updated across source code, documentation, and web interface

## [1.2.0] — earlier

### Added

- Initial stable release under the KeyBridge name
