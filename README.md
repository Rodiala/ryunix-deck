# Ryunix Deck

Native Rust Windows controller for the **Sades Ryunix XD100** (Mirabox HSV293S, USB HID `0x5548:0x6670`).

<p align="center">
  <a href="https://github.com/Rodiala/ryunix-deck/releases/latest">
    <img src="https://img.shields.io/github/v/release/Rodiala/ryunix-deck?style=for-the-badge&label=RELEASE&labelColor=0d1117&color=3b82c4" alt="Latest Release" />
  </a>
  <a href="https://github.com/Rodiala/ryunix-deck/releases">
    <img src="https://img.shields.io/github/downloads/Rodiala/ryunix-deck/total?style=for-the-badge&label=DOWNLOADS&labelColor=0d1117&color=58b847" alt="Total Downloads" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/LICENSE-GPL--3.0-34d399?style=for-the-badge&labelColor=0d1117" alt="GPL-3.0 License" />
  </a>
</p>

![Ryunix Deck vs. Stream Dock](docs/comparison-vs-vendor.png)

Replaces **Stream Dock `v3.10.190.0402`** (**653.83 MB** excl. `.pdb` / **732.20 MB** incl. `.pdb`; **609.85 MB** WS / **362.41 MB** Private across 12 processes on a Win10 LTSC VM) with a single **5.60 MB** binary (**41.07 MB** WS / **119.61 MB** Private live on host PC).

## Download

1. Grab **`RyunixDeck-Setup-0.1.6.exe`** or portable **`ryunix-deck.exe`** from [Releases](https://github.com/Rodiala/ryunix-deck/releases).
2. Install (per-user, no admin required) and launch with your XD100 connected.

Config and icon cache live in `%APPDATA%\ryunix-deck`.

## Features

- **5×3 Key Grid + 3 Side LCDs** (`85×85` / `80×80` JPEG tiles, `854×480` boot wallpaper)
- **Smart App Toggle** — picks installed apps, extracts icons, focuses existing windows, minimizes on repeat press
- **Activation Modes & Debounce** — `1×`, `2×`, `3×` press modes + configurable hardware debounce (`0–500 ms`)
- **Live Telemetry** — CPU, RAM, GPU (NVIDIA), GPU temp, disk, network, battery, clock, uptime
- **Actions & Profiles** — hotkeys, media keys, mouse, Unicode text, commands, URLs, multi-actions, action cycles, multi-page profiles, brightness, sleep blank, tray/startup

## Screenshots

| Deck Editor | Icon Library |
| --- | --- |
| ![Ryunix Deck Editor](docs/screenshots/deck.png) | ![Icon Library](docs/screenshots/icons.png) |

| Wallpaper (`854×480`) | Profiles | Settings & HID Diagnostics |
| --- | --- | --- |
| ![Wallpaper Editor](docs/screenshots/wallpaper.png) | ![Profiles](docs/screenshots/profiles.png) | ![Settings](docs/screenshots/settings.png) |

## Build

Requires Rust (MSVC on Windows). Optional: Windows SDK (`rc.exe` for `.ico`), [Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer.

```powershell
cargo test --no-fail-fast
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\ryunix-deck.iss
```

## Docs

[CHANGELOG](CHANGELOG.md) · [PRODUCT](PRODUCT.md) · [DESIGN](DESIGN.md) · [PROTOCOL](PROTOCOL.md)

## License

Copyright (C) 2026 Rodiala. Licensed under the [GNU GPL v3.0](LICENSE).

Third-party Rust crates remain under their respective licenses (including default fonts bundled by `epaint_default_fonts` under OFL-1.1 and Ubuntu Font License 1.0).
