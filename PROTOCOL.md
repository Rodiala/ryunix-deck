# Sades Ryunix XD100 — Protocol Findings

## Hardware Identity (Observed)
- Installed vendor app: `C:\Program Files (x86)\StreamDock\StreamDock.exe` (`3.10.206.1211`, ~275 MB install with Qt5, QCefView, Node, FFmpeg)
- User data: `%APPDATA%\HotSpot\StreamDock\`
- Active device reported by StreamDock: `StreamDock[293S]`, `columns: 6`, `rows: 3`, `type: 2`
- Connected USB HID device: `HID\VID_5548&PID_6670` (`VID = 0x5548`, `PID = 0x6670`, `USB\VID_5548&PID_6670`)
- Symbols observed in `StreamDock.exe` / `StreamDock.pdb`: `StreamDock293S`, `HSV293S`, `VID_293S`, `PID_293S`, `CRT\0\0` command strings (`BAT`, `LIG`, `CLE`, `DIS`, `STP`, `DELED`, `SETLB`, `LBLIG`, `RGBS`, `QUCMD`, `SLIDE`, `sleep`, `wake`, `LOG`, `KEY`).

## HID Transport & Protocol (Reference: `mirajazz` + `opendeck-akp153`, corroborated by `CRT\0` hits)
- **VID / PID:** `0x5548` / `0x6670` (Mirabox HSV293S)
- **Usage Page / ID:** `0xFFA0` (65440) / `0x0001`
- **Protocol Version:** `1` (auto-fallback to `0` if device reports no serial number)
- **Packet Size:** `512` bytes payload + `1` byte HID report ID (`0x00`) = `513` bytes output report
- **Serial Quirk (Windows):** pv1 devices share static serial `355499441494` and Windows reports unstable serials on reconnect. Do not use OS serial for device identity.
- **Key Event Limitation (pv1 / pv0):** Down-only events (no hardware KeyUp). Long-press / Push-to-Talk cannot be detected natively.

## Output Commands (`[0x00, b'C', b'R', b'T', 0x00, 0x00, ...]`, zero-padded to 513 bytes)
| Command | Payload after `CRT\0\0` | Purpose |
| --- | --- | --- |
| Init | `DIS` | Wake/initialize display |
| Brightness | `LIG`, `0x00`, `0x00`, `<0..100>` | Backlight brightness percentage |
| Clear key | `CLE`, `0x00`, `0x00`, `0x00`, `<dev_key+1>` | Clear one key (`0xFF` clears all) |
| Show stored logo | `CLE`, `0x00`, `0x00`, `0x44`, `0x43` | Clears keys and displays stored boot logo/wallpaper |
| Image header | `BAT`, `0x00`, `0x00`, `<len_hi>`, `<len_lo>`, `<dev_key+1>` | Followed by raw JPEG chunks (`0x00` + 512B, zero-padded) |
| Wallpaper / Boot logo | `LOG`, `0x00`, `0x12`, `0xC3`, `0xC0`, `0x01` | Followed by `1,229,760` bytes (`854×480×3` raw BGR888, rot 90° CCW) |
| Flush | `STP` | Commit pending screen updates |
| Sleep | `HAN` | Put display to sleep |
| Keep-alive | `CONNECT` | Keep device awake |

## Input Report (512 bytes)
- **pv1:** Starts with `ACK` (`0x41, 0x43, 0x4B`). Byte `9` = 1-based device key index (`1..=18`). Byte `10` is only used on pv2+ for up/down state.
- **pv0:** Same layout without the `ACK` prefix check.

## Grid & Key Mapping (6 × 3 = 18 slots)
- Columns `0..=4`: 15 physical buttons.
- Column `5` (logical indices `5, 11, 17`): 3 side LCD-only display windows.
- `logical_to_device(logical)`:
  - Row 0: `12, 9, 6, 3, 0, 15`
  - Row 1: `13, 10, 7, 4, 1, 16`
  - Row 2: `14, 11, 8, 5, 2, 17`
- **Official `StreamDock293s` SDK Formats (MiraboxSpace/StreamDock-Device-SDK):**
  - **Main keys (1–15):** JPEG (q90), `85 × 85` px, rotated 90° CCW (= 270° CW in `image` crate). Configurable `85 / 96 / 100 / 112` in Settings.
  - **Side LCD windows (16–18 / logical `5, 11, 17`):** JPEG (q90), `80 × 80` px, rotated 90° CCW. Configurable `80 / 85 / 96` in Settings.
  - **Full-screen wallpaper / boot logo (`LOG`):** **RAW `BGR888`**, `854 × 480` px, rotated 90° CCW (= `480 × 854 × 3 = 1,229,760 = 0x0012C3C0` bytes). **Do not alter dimensions/format when sending `LOG`.**
- **Note on keycap framing:** The XD100 sits over one continuous `854×480` LCD panel; the `85×85` key tiles leave a margin inside each keycap window where the stored background wallpaper shows through until replaced via `LOG`.

## Hardware Test Findings (Observed)
- Live photo confirmed `270°` CW (= 90° CCW) renders all 18 slots upright on XD100 (`0x5548:0x6670`).
- Prior build sent only `BAT` tiles (no `LOG` wallpaper), so the factory blue desk/microphone wallpaper showed around every key and between the side LCD windows (`XD100`, `MAIN`, `RUST`).
- Prior build also sent `85×85` to side LCD windows (official SDK is `80×80`) and shrunk button icons with `size - 14` inset + 1px inner border.

## Vendor App Built-In Plugins Inventoried (`C:\Program Files (x86)\StreamDock\plugins\`)
- **System:** Hotkey, HotkeySwitch, Super Hotkeys, Text/Plain Text, Password, Open/OpenApps, Website, Close, Multimedia/SystemVolume, Mouse event.
- **Automation:** Multi Action (sequence, carousel, cycle/toggle, action wheel, delay), Pages/Folders (open child, back to parent, scene shift).
- **Controls:** Quick Control (sleep, desktop, mute, vol +/-, mic), Quick Tool (calc, mail, music, task mgr, control panel, search), Browser (back, forward, refresh, collect), Device Brightness / Sleep.
- **Third-party / Store plugins (installed in `%APPDATA%\HotSpot\StreamDock\plugins\`):** OBS Studio, Spotify, vMix, YouTube, Soundboard, Weather, Clock/Timer/Stopwatch/Calendar, Audio Switcher, ETS2, Premiere Pro, Emoji/Emoticons, Pigment/Watertank/Screensaver/MusicalRhythm.
