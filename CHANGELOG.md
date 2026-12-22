# Changelog

All notable changes to **Ryunix Deck** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.5] - 2026-12-23

### Added
- Added **Line** and **Logo** shortcut icon packs with icon pack selector and per-icon background toggle.
- Added **Copy Layout** action to copy all keys from the current page to another selected page.
- Added **Outline: On / Off** toggle in the Home header applying across all pages in the active profile.

### Changed
- Improved **Next Page / Prev Page / Home** switching responsiveness and speed (faster UI repaint and HID read timeout, shorter image push delays, skipped redundant brightness writes).

### Fixed
- Fixed adding shortcuts on pages other than Home.
- Fixed inconsistent Next/Prev Page switching.
- Cleared and put the XD100 screen to sleep cleanly on app shutdown/quit.
- Redesigned `volume_up`, `volume_down`, `mute`, and `audio_switch` icons for clarity.

## [0.1.4] - 2026-12-22

### Added
- Added a **Favorite** section at the top of the right **Actions** sidebar grouping the most-used Open App, Audio & Media, and System shortcuts.

### Changed
- Defaulted **Open App** shortcuts with extracted application icons to outline-free `MinimalDark` (`#000000`, `Standard`, no border, empty label).

## [0.1.3] - 2026-12-22

### Changed
- Redesigned the app icon (`assets/ryunix-deck.svg`, `assets/ryunix-deck-small.svg`, `assets/ryunix-deck-256.png`, and 8-size `assets/ryunix-deck.ico`) in a clean full-bleed dark slate (`#222B31`) stream deck style with a dedicated 16–24 px tray cut.

### Fixed
- Loaded the system tray icon at `SM_CXSMICON` × `SM_CYSMICON` instead of hardcoded `32×32` so Windows uses the tuned small-size `.ico` frame directly.

## [0.1.2] - 2026-12-22

### Added
- Blank the deck display on Windows sleep/lock and ignore display writes while asleep/locked.

### Changed
- Changed the default accent color for **Active Time** to warm gold (`[224, 179, 92]`).

### Fixed
- Kept a fixed 6% bottom accent line on the **Active Time** `LiquidGauge` tile instead of a rising fill level.

## [0.1.1] - 2026-12-21

### Added
- Multi-page profiles (up to 3 pages per profile) with `Next Page`, `Previous Page`, and `Home Page` device controls and toast notifications.
- Application screenshots in `docs/screenshots/` (`deck.png`, `icons.png`, `wallpaper.png`, `profiles.png`, `settings.png`) and screenshot gallery in `README.md`.
- `CHANGELOG.md` tracking releases and changes.

### Changed
- Updated publisher metadata and repository URLs from `rodoelinah` to `Rodiala`.
- Replaced the small page pill delete icon with a 2-click **Delete Page** button outside the device bezel.

### Fixed
- Protected the Home page (page 0) from deletion.
- Consolidated `cfg.icon_theme` as the single source of truth; fixed per-key theme dropdown overwriting the global theme, drag-and-drop shortcuts ignoring the active theme, and deferred saving when changing icon packs.
- Made `config.json` saves atomic using unique temp files and backed up unparseable configs to `config.json.corrupt` instead of resetting silently.
- System tray double-click / single-click / **Open Ryunix Deck**, **Sync Display**, and **Quit** actions now work reliably when the window is hidden to the tray (`Visible(false)`) or started minimized, with improved hidden startup to tray.
- Auto-focused the search input in the Installed Apps picker.

## [0.1.0] - 2026-12-21

### Added
- **USB HID Controller (`0x5548:0x6670`)** — Native Rust controller for the Sades Ryunix XD100 (Mirabox HSV293S) with `pv0`/`pv1` protocol support, live connection diagnostics, and automatic reconnect.
- **5×3 Key Grid + 3 Side LCD Windows** — Full editor with drag-and-drop action assignment, key swapping, Explorer file drop (`.exe`, `.lnk`, images), configurable key/LCD pixel sizes (`85×85`–`112×112` / `80×80`–`96×96`), and `0°`/`90°`/`180°`/`270°` orientation.
- **Actions & Automation** — Hotkeys, audio/media controls, mouse clicks/scrolls, Unicode text input, shell commands, URLs, multi-action sequences, action cycles, profile switching, brightness control, and idle auto-sleep.
- **Installed Apps Picker & Smart App Toggle** — Enumerates installed Windows apps, extracts icons, focuses running app windows instead of launching duplicates, and minimizes active windows on repeat press.
- **Per-Key Press Modes & Debounce** — `Instant (1x)`, `Double Press (2x)`, and `Triple Press (3x)` activation modes plus configurable hardware debounce (`0–500 ms`).
- **Key Styles & Procedural Icon Library** — Standard, Neon Frame, Liquid Gauge, and Ring Gauge keycap styles, plus Dark, Brand, Tint, Neon Frame, Memphis, Vaporwave, Win Style, and Win Ultra icon theme packs.
- **Live System Telemetry Gauges** — Real-time CPU, RAM, NVIDIA GPU, GPU Temp, Disk, Network Down/Up, Battery, Clock, and Uptime readouts rendered to keys.
- **Wallpaper & Boot Logo Manager** — `854×480` full-screen BGR888 wallpaper upload (`LOG`) and stored logo recall (`CLE 0x44 0x43`).
- **Profiles & System Tray** — Multi-profile create/duplicate/rename/delete/switch, close-to-tray background mode, `--minimized` startup flag, and Windows Run-key startup toggle synced with `HKCU\...\Run\RyunixDeck`.
- **Windows Installer & Release Workflow** — Per-user Inno Setup 6 installer (`installer/ryunix-deck.iss`, `RyunixDeck-Setup-0.1.0.exe`) with clean uninstaller and GitHub Actions workflow (`.github/workflows/release.yml`).
