# Ryunix Deck

Lightweight native Rust Windows controller for the **Sades Ryunix XD100** (Mirabox HSV293S, USB HID `0x5548:0x6670`).

<p align="center">
  <a href="https://github.com/Rodiala/ryunix-deck/releases/latest">
    <img src="https://img.shields.io/github/v/release/Rodiala/ryunix-deck?style=for-the-badge&label=RELEASE&labelColor=0d1117&color=3b82c4" alt="Latest Release" />
  </a>
  <a href="https://github.com/Rodiala/ryunix-deck/releases">
    <img src="https://img.shields.io/github/downloads/Rodiala/ryunix-deck/total?style=for-the-badge&label=DOWNLOADS&labelColor=0d1117&color=58b847" alt="Total Downloads" />
  </a>
</p>

![Ryunix Deck vs. Stream Dock](docs/comparison-vs-vendor.png)

Replaces the **653.83 MB** Stream Dock `v3.10.190.0402` installed folder (**732.20 MB** incl. `.pdb`; **609.85 MB** WS / **362.41 MB** Private across 12 processes, **0.32%** CPU on 16-core Win10 VM 200) with a single **5.60 MB** native binary (**41.07 MB** WS / **119.61 MB** Private live on host PC).

## Screenshots

### Deck Editor (5×3 Grid, 3 Side LCDs, Action Library & Inspector)
![Ryunix Deck Editor](docs/screenshots/deck.png)

### Icon Library & Theme Packs
![Icon Library](docs/screenshots/icons.png)

### Wallpaper & Boot Logo (`854×480`)
![Wallpaper Editor](docs/screenshots/wallpaper.png)

### Profiles & Settings
| Profiles | Settings & HID Diagnostics |
| --- | --- |
| ![Profiles](docs/screenshots/profiles.png) | ![Settings](docs/screenshots/settings.png) |

## Features

- **Full 5×3 Key Grid + 3 Side LCD Windows** (`85×85` / `80×80` JPEG tiles + `854×480` full-screen BGR888 boot wallpaper via `LOG`)
- **Installed Apps Picker & Smart App Toggle** — lists installed Windows apps, extracts app icons, focuses existing windows instead of spawning duplicates, and minimizes active windows on repeat press
- **Per-Key Press Activation Modes & Debounce** — `Instant (1x)`, `Double Press (2x)`, `Triple Press (3x)` (first-launch protection for `Open App`), plus configurable hardware debounce (`0–500 ms`)
- **Key Styles & Procedural Icon Packs** — Standard, Neon Frame, Liquid Gauge, Ring Gauge, Dark/Brand/Tint/Memphis/Vaporwave/Win Style/Win Ultra
- **Live System Telemetry Gauges** — CPU, RAM, GPU (NVIDIA), GPU Temp, Disk, Network Down/Up, Battery, Clock, Uptime
- **Actions & Profiles** — Hotkeys, media keys, mouse events, Unicode text, commands, URLs, multi-action sequences, action cycles, profile switching, brightness, idle auto-sleep, and system tray / Windows startup support

## Download & Install

1. Download **`RyunixDeck-Setup-0.1.1.exe`** (Windows installer) or portable **`ryunix-deck.exe`** from [Releases](https://github.com/Rodiala/ryunix-deck/releases).
2. Run the installer (per-user install by default, no admin required, optional Desktop shortcut and minimized Windows startup).
3. Plug in your Sades Ryunix XD100 and launch **Ryunix Deck**.

> Config and cached icons are stored in `%APPDATA%\ryunix-deck`.

## Building from Source

### Prerequisites
- Rust toolchain (MSVC target on Windows)
- Windows SDK (`rc.exe`, optional — embeds `assets/ryunix-deck.ico` into the `.exe`)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (only needed to compile the installer)

### Build & Test

```powershell
cargo test --no-fail-fast
cargo build --release
```

Binary output: `target\release\ryunix-deck.exe`

### Build the Windows Installer

```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\ryunix-deck.iss
```

Installer output: `target\installer\RyunixDeck-Setup-0.1.1.exe`

## Documentation

- [CHANGELOG.md](CHANGELOG.md) — Release history and notable changes
- [PRODUCT.md](PRODUCT.md) — Product scope and capabilities
- [DESIGN.md](DESIGN.md) — Visual design system, palette, and keycap styles
- [PROTOCOL.md](PROTOCOL.md) — Reverse-engineered XD100 / HSV293S USB HID protocol notes
