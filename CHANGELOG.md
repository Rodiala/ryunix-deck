# Changelog

All notable changes to **Ryunix Deck** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Application screenshots in `docs/screenshots/` (`deck.png`, `icons.png`, `wallpaper.png`, `profiles.png`, `settings.png`) and screenshot gallery in `README.md`.
- `CHANGELOG.md` tracking releases and changes.

### Fixed
- System tray double-click / single-click / **Open Ryunix Deck**, **Sync Display**, and **Quit** actions now work reliably when the window is hidden to the tray (`Visible(false)`) or started minimized.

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
