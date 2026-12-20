# Product — Ryunix Deck

Native, lightweight Windows desktop controller for the **Sades Ryunix XD100** (Mirabox HSV293S, USB HID `0x5548:0x6670`), replacing the ~275 MB Qt/CEF vendor StreamDock utility with a single ~5 MB Rust binary.

## Mode
- **Primary mode:** Operate (hardware configuration & control utility).

## Users & Scene
- Single-user desktop setup sitting next to the physical XD100 hardware pad in a dark/low-light workspace.
- Needs immediate visual parity with the physical 5×3 button grid + 3 vertical side LCD windows.
- Needs full offline editing even when the device is unplugged or busy, with clear hardware diagnostics and recovery when USB HID fails.

## Core Capabilities
1. Configure all 15 physical buttons and 3 side LCD windows (label, colors, full-bleed/contain icon, optional border, actions & presets).
2. Execute local Windows actions (hotkeys, media keys, mouse events, apps, validated URLs, commands, Unicode text, multi-action sequences, action cycles, profile switching, device controls).
3. Manage full-screen `854×480` raw BGR888 wallpaper/boot logo (`LOG`) and display stored logo (`CLE 0x44 0x43`).
4. Manage multiple profiles (create, rename, duplicate, delete, switch).
5. Control display settings (brightness, orientation, key px, side LCD px, idle auto-sleep) and inspect live USB HID diagnostics.

## Explicit Assumptions
- No separate `PRODUCT.md` existed; captured directly from user requests and observed hardware/protocol findings in `PROTOCOL.md`.
- Hardware (`pv0`/`pv1`) reports KeyDown only (no native KeyUp / long-press / push-to-talk).
