# Design System — Ryunix Deck (Elgato Stream Deck Graphite Parity)

## Direction
Colors and control chrome sampled directly from the live installed **Elgato Stream Deck** desktop app (`#2D2D2D` canvas, `#222222` panels, `#3B3B3B` inputs/dropdowns, `#474747` hover), paired with pure-black `#000000` full-bleed keycaps, 40 crisp anti-aliased SDF vector icons, live Windows telemetry gauges, neon framed shortcuts, and original procedural icon packs.
- **Mode:** Operate (precision hardware studio).
- **Dials:** ENERGY 1 · RHYTHM 1 · MOTION 1.

## Palette (Sampled Live from `StreamDeck.exe`)
- Canvas / Deck workspace: `#2D2D2D`
- Sidebar / Action Library / Bottom Inspector: `#222222`
- Header chrome: `#262626`
- Status bar: `#1C1C1C`
- Elevated card: `#292929`
- Hardware bezel: `#181818` (hairline `#3A3A3A`)
- Keycap face: `#000000` (resting rim `#323232`, hover `#666666`, selected `#2F8BFF`, drop target `#60B2FF`)
- Input / Dropdown / Search fill: `#3B3B3B` (hover `#474747`, border `#4E4E4E`)
- Text: Primary `#F0F0F0` · Secondary `#BEBEBE` · Muted `#9A9A9A`
- Accent: `#2F8BFF` · Semantic: Success `#3FC27D`, Warning `#E5A93C`, Error `#E85D66`

## Keycap Styles (`KeyStyle`)
- **Standard:** Full-bleed edge-to-edge or centered SDF / extracted app icon + optional label.
- **Neon Frame:** Pure-black tile with double-halo colored rounded inner bezel, matching monochrome icon, and small uppercase bottom label.
- **Liquid Gauge:** Pure-black tile with rising translucent liquid level fill, bright horizontal meniscus line, crisp uppercase top header, and large bold numeric readout overlapping the meniscus.
- **Ring Gauge:** Pure-black tile with 20 clockwise radial arc segments, lit segments in accent color, subtle dark unlit segments, centered uppercase header, and bold numeric readout.

## Original Icon Style Packs (`KeyTheme`)
- **Dark / Brand / Tint / Neon Frame** (Stream Deck & sci-fi bezel styles)
- **Memphis** (original geometric retro motif: coral dot, yellow stripe, teal ring on navy)
- **Vaporwave** (original synthwave indigo→magenta gradient + cyan horizon perspective grid)
- **Win Style** (original clean Windows 11 Fluent dark-slate frosted card)
- **Win Ultra** (original layered glass bevel card with center radial glow and bottom accent pill)

## Interactions
- **Drag & Drop:** Drag any action from the right **Actions** library onto any key slot; drag any key on the deck onto another slot to swap; drag `.exe`/`.lnk`/image files directly from Windows Explorer onto any key slot.
- **App Shortcut Icons:** Creating or browsing an **Open App** shortcut (`.exe`, `.lnk`, `.bat`, `.cmd`) automatically extracts and caches the real Windows app icon (up to 256×256) as a transparent PNG.
- **Live System Monitor:** Real-time CPU, RAM, GPU (NVIDIA `nvidia-smi` when present), GPU °C, Disk (C:), Net Down/Up, Battery, Clock, and Uptime gauges pushed cleanly to the XD100.

## Theme Lock (`egui 0.31`)
`ctx.set_theme(Theme::Dark)` + `ThemePreference::Dark` + explicit `set_style_of` for both Dark and Light ensures Windows Light Mode never overrides dropdowns, popups, or search inputs back to light gray/white.
