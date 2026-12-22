#!/usr/bin/env python3
"""Generate 42 bold, function-driven geometric logo marks (viewBox 0 0 256 256)
for every Ryunix Deck shortcut, following the logo-design skill principles:
- Derived from shortcut name & purpose (NOT copied from the default SDF icons)
- Bold solid silhouettes + purposeful negative space (fill-rule="evenodd")
- Readable at 16px, 32px, and 85x85 XD100 LCD keys
- Monochrome white (#FFFFFF) with clean alpha so every theme & fg_color tints cleanly

Outputs:
- assets/icons-logo/<slug>.svg      (clean 256x256 master vector)
- assets/icons-logo/png/<slug>.png  (96x96 RGBA PNG embedded via include_bytes!)
- docs/icon-logo-pack-preview.png   (contact sheet preview at both 64px & 24px)
"""

from pathlib import Path
import subprocess
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SVG_DIR = ROOT / "assets" / "icons-logo"
PNG_DIR = SVG_DIR / "png"
PREVIEW_PATH = ROOT / "docs" / "icon-logo-pack-preview.png"

SVG_HEAD = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">'
SVG_TAIL = "</svg>"

# Each mark is designed strictly from what the shortcut does — bold, solid, single-color (#FFFFFF)
# geometric marks on a 256x256 canvas with optical padding (~28..228).
ICONS: dict[str, str] = {
    # Audio & Media
    "play": (
        # Kinetic forward wedge with speed notch (resume/start motion)
        '<path fill="#FFFFFF" d="M68 42c0-14 15-22 27-15l122 86c10 7 10 23 0 30L95 229c-12 7-27-1-27-15v-44l56-42-56-42V42z"/>'
    ),
    "pause": (
        # Twin architectural monolith pills (hold playback)
        '<rect fill="#FFFFFF" x="52" y="38" width="58" height="180" rx="22"/>'
        '<rect fill="#FFFFFF" x="146" y="38" width="58" height="180" rx="22"/>'
    ),
    "play_pause": (
        # Fused toggle: solid play prism + clean pause bar
        '<path fill="#FFFFFF" d="M34 52c0-11 13-18 22-11l92 75c7 6 7 18 0 24l-92 75c-9 7-22 0-22-11V52z"/>'
        '<rect fill="#FFFFFF" x="166" y="46" width="26" height="164" rx="13"/>'
        '<rect fill="#FFFFFF" x="206" y="46" width="26" height="164" rx="13"/>'
    ),
    "stop": (
        # Heavy chamfered anchor block with inset square void (full halt)
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M72 40h112a32 32 0 0 1 32 32v112a32 32 0 0 1-32 32H72a32 32 0 0 1-32-32V72a32 32 0 0 1 32-32zm28 56h56a12 12 0 0 1 12 12v40a12 12 0 0 1-12 12h-56a12 12 0 0 1-12-12v-40a12 12 0 0 1 12-12z"/>'
    ),
    "next": (
        # Twin forward kinetic wedges + end rail (skip track forward)
        '<path fill="#FFFFFF" d="M30 58c0-10 12-16 20-10l66 64c8 8 8 24 0 32l-66 64c-8 6-20 0-20-10V58z"/>'
        '<path fill="#FFFFFF" d="M110 58c0-10 12-16 20-10l62 64c8 8 8 24 0 32l-62 64c-8 6-20 0-20-10V58z"/>'
        '<rect fill="#FFFFFF" x="202" y="46" width="26" height="164" rx="13"/>'
    ),
    "prev": (
        # Anchor rail + twin backward kinetic wedges (jump track back)
        '<rect fill="#FFFFFF" x="28" y="46" width="26" height="164" rx="13"/>'
        '<path fill="#FFFFFF" d="M146 58c0-10-12-16-20-10l-62 64c-8 8-8 24 0 32l62 64c8 6 20 0 20-10V58z"/>'
        '<path fill="#FFFFFF" d="M226 58c0-10-12-16-20-10l-66 64c-8 8-8 24 0 32l66 64c8 6 20 0 20-10V58z"/>'
    ),
    "volume_up": (
        # Bold solid speaker + crisp + sign (unmistakable volume up)
        '<path fill="#FFFFFF" d="M26 92h40l54-46c9-8 22-1 22 10v144c0 11-13 18-22 10l-54-46H26a14 14 0 0 1-14-14v-44a14 14 0 0 1 14-14z"/>'
        '<path fill="#FFFFFF" d="M188 86h20v32h32v20h-32v32h-20v-32h-32v-20h32V86z"/>'
    ),
    "volume_down": (
        # Bold solid speaker + crisp - sign (unmistakable volume down)
        '<path fill="#FFFFFF" d="M26 92h40l54-46c9-8 22-1 22 10v144c0 11-13 18-22 10l-54-46H26a14 14 0 0 1-14-14v-44a14 14 0 0 1 14-14z"/>'
        '<rect fill="#FFFFFF" x="158" y="116" width="84" height="24" rx="12"/>'
    ),
    "mute": (
        # Bold solid speaker + crisp X sign (cohesive family with Volume Up/Down)
        '<path fill="#FFFFFF" d="M26 92h40l54-46c9-8 22-1 22 10v144c0 11-13 18-22 10l-54-46H26a14 14 0 0 1-14-14v-44a14 14 0 0 1 14-14z"/>'
        '<path fill="#FFFFFF" d="M170 86l28 28 28-28 16 16-28 28 28 28-16 16-28-28-28 28-16-16 28-28-28-28 16-16z"/>'
    ),
    "audio_switch": (
        # Wide dual circular recycle arrows surrounding a crisp, well-separated center speaker + wave
        '<path fill="none" stroke="#FFFFFF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round" d="M32 116a96 96 0 0 1 162-64l12 12"/>'
        '<path fill="none" stroke="#FFFFFF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round" d="M206 30v42h-42"/>'
        '<path fill="none" stroke="#FFFFFF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round" d="M224 140a96 96 0 0 1-162 64l-12-12"/>'
        '<path fill="none" stroke="#FFFFFF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round" d="M50 226v-42h42"/>'
        '<path fill="#FFFFFF" d="M84 110h26l36-21c5-3 12 1 12 7v64c0 6-7 10-12 7l-36-21H84a9 9 0 0 1-9-9v-18a9 9 0 0 1 9-9z"/>'
        '<path fill="none" stroke="#FFFFFF" stroke-width="13" stroke-linecap="round" d="M174 108a30 30 0 0 1 0 40"/>'
    ),
    "mic": (
        # Solid studio condenser capsule + wide cradle + weighted base (voice input)
        '<rect fill="#FFFFFF" x="86" y="28" width="84" height="118" rx="42"/>'
        '<path fill="#FFFFFF" d="M52 118c0 42 34 76 76 76s76-34 76-76a14 14 0 1 0-28 0c0 27-21 48-48 48s-48-21-48-48a14 14 0 1 0-28 0z"/>'
        '<rect fill="#FFFFFF" x="114" y="182" width="28" height="34" rx="8"/>'
        '<rect fill="#FFFFFF" x="78" y="206" width="100" height="24" rx="12"/>'
    ),
    "mic_off": (
        # Condenser capsule muted by a bold diagonal slash
        '<rect fill="#FFFFFF" x="86" y="28" width="84" height="118" rx="42" opacity="0.42"/>'
        '<path fill="#FFFFFF" d="M52 118c0 42 34 76 76 76s76-34 76-76a14 14 0 1 0-28 0c0 27-21 48-48 48s-48-21-48-48a14 14 0 1 0-28 0z" opacity="0.42"/>'
        '<rect fill="#FFFFFF" x="114" y="182" width="28" height="34" rx="8" opacity="0.42"/>'
        '<rect fill="#FFFFFF" x="78" y="206" width="100" height="24" rx="12" opacity="0.42"/>'
        '<path fill="#FFFFFF" d="M36 38c7-7 19-7 26 0l158 158c7 7 7 19 0 26s-19 7-26 0L36 64c-7-7-7-19 0-26z"/>'
    ),
    "music": (
        # Iconic vinyl record disc with negative-space groove & spindle hole
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 28a100 100 0 1 1 0 200 100 100 0 0 1 0-200zm0 32a68 68 0 0 0-68 68h18a50 50 0 0 1 50-50V60zm0 34a34 34 0 1 0 0 68 34 34 0 0 0 0-68zm0 20a14 14 0 1 1 0 28 14 14 0 0 1 0-28z"/>'
    ),
    # System & Apps
    "terminal": (
        # Solid rounded shell badge with bold ">_" carved out cleanly
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M54 44h148a30 30 0 0 1 30 30v108a30 30 0 0 1-30 30H54a30 30 0 0 1-30-30V74a30 30 0 0 1 30-30zm20 44 48 40-48 40 16 18 68-58-68-58-16 18zm64 78h56v-24h-56v24z"/>'
    ),
    "task_mgr": (
        # Solid frame with balanced live activity heartbeat wave carved out (solid top/bottom rims)
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M52 40h152a28 28 0 0 1 28 28v120a28 28 0 0 1-28 28H52a28 28 0 0 1-28-28V68a28 28 0 0 1 28-28zm-6 98h40l22-46 30 78 22-32h50v-20h-60l-12 18-28-72-32 54H46v20z"/>'
    ),
    "lock": (
        # Monolithic vault block + clean keyhole cutout
        '<path fill="#FFFFFF" d="M78 106V84a50 50 0 0 1 100 0v22h-26V84a24 24 0 0 0-48 0v22H78z"/>'
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M62 104h132a24 24 0 0 1 24 24v78a26 26 0 0 1-26 26H64a26 26 0 0 1-26-26v-78a24 24 0 0 1 24-24zm66 36a18 18 0 0 0-10 33v23a10 10 0 1 0 20 0v-23a18 18 0 0 0-10-33z"/>'
    ),
    "desktop": (
        # Clean workspace tile descending to bottom dock rail (Show Desktop)
        '<rect fill="#FFFFFF" x="28" y="42" width="200" height="122" rx="22" opacity="0.38"/>'
        '<rect fill="#FFFFFF" x="28" y="182" width="200" height="32" rx="16"/>'
        '<path fill="#FFFFFF" d="M128 158l-46-46h28V66h36v46h28l-46 46z"/>'
    ),
    "sleep": (
        # Crisp geometric crescent cradling a 4-point night spark
        '<path fill="#FFFFFF" d="M188 158A82 82 0 0 1 98 46a88 88 0 1 0 118 112 72 72 0 0 1-28 0z"/>'
        '<path fill="#FFFFFF" d="M184 36l9 26 26 9-26 9-9 26-9-26-26-9 26-9 9-26z"/>'
    ),
    "power": (
        # Heavy open power ring with tall central breaker pin
        '<path fill="#FFFFFF" d="M77 62a16 16 0 0 1 20 25 66 66 0 1 0 62 0 16 16 0 1 1 20-25 98 98 0 1 1-102 0z"/>'
        '<rect fill="#FFFFFF" x="110" y="24" width="36" height="106" rx="18"/>'
    ),
    "close": (
        # Solid rounded-square dismiss stamp with sharp X cutout
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M62 34h132a28 28 0 0 1 28 28v132a28 28 0 0 1-28 28H62a28 28 0 0 1-28-28V62a28 28 0 0 1 28-28zm28 40-16 16 38 38-38 38 16 16 38-38 38 38 16-16-38-38 38-38-16-16-38 38-38-38z"/>'
    ),
    "screenshot": (
        # 4 heavy L-corner viewfinder brackets + center capture disc
        '<path fill="#FFFFFF" d="M32 32h64v26H58v38H32V32zm128 0h64v64h-26V58h-38V32zM32 160h26v38h38v26H32v-64zm166 0h26v64h-64v-26h38v-38z"/>'
        '<circle fill="#FFFFFF" cx="128" cy="128" r="34"/>'
    ),
    "camera": (
        # Sleek geometric camera body with bold aperture cutout
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M88 42h80l18 28h20a26 26 0 0 1 26 26v92a26 26 0 0 1-26 26H50a26 26 0 0 1-26-26V96a26 26 0 0 1 26-26h20l18-28zm40 52a48 48 0 1 0 0 96 48 48 0 0 0 0-96zm0 22a26 26 0 1 1 0 52 26 26 0 0 1 0-52z"/>'
    ),
    "calculator": (
        # Iconic 2x2 math operator badge (+, -, x, =) with clear vertical & horizontal separation
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M58 34h140a24 24 0 0 1 24 24v140a24 24 0 0 1-24 24H58a24 24 0 0 1-24-24V58a24 24 0 0 1 24-24z'
        'M66 80v16h18v18h16V96h18V80h-18V62H84v18H66z'
        'M142 80v16h50V80h-50z'
        'M69 184l11 11 12-12 12 12 11-11-12-12 12-12-11-11-12 12-12-12-11 11 12 12-12 12z'
        'M142 154v14h50v-14h-50z'
        'M142 178v14h50v-14h-50z"/>'
    ),
    "folder": (
        # Clean dual-layer file dossier silhouette
        '<path fill="#FFFFFF" d="M28 66a24 24 0 0 1 24-24h52l22 24h78a24 24 0 0 1 24 24v16H28V66z" opacity="0.5"/>'
        '<rect fill="#FFFFFF" x="28" y="96" width="200" height="118" rx="22"/>'
    ),
    "search": (
        # Heavy optical lens + detached bold angled handle
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M112 34a78 78 0 1 1 0 156 78 78 0 0 1 0-156zm0 32a46 46 0 1 0 0 92 46 46 0 0 0 0-92z"/>'
        '<path fill="#FFFFFF" d="M166 166c8-8 20-8 28 0l30 30c8 8 8 20 0 28s-20 8-28 0l-30-30c-8-8-8-20 0-28z"/>'
    ),
    "settings": (
        # Bold 8-tooth precision rotor dial with crisp circular bore
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M110 26h36l6 28a74 74 0 0 1 20 8l24-16 26 26-16 24a74 74 0 0 1 8 20l28 6v36l-28 6a74 74 0 0 1-8 20l16 24-26 26-24-16a74 74 0 0 1-20 8l-6 28h-36l-6-28a74 74 0 0 1-20-8l-24 16-26-26 16-24a74 74 0 0 1-8-20l-28-6v-36l28-6a74 74 0 0 1 8-20L34 72l26-26 24 16a74 74 0 0 1 20-8l6-28zm18 66a36 36 0 1 0 0 72 36 36 0 0 0 0-72z"/>'
    ),
    # Browser & Web
    "globe": (
        # Bold orbital sphere with tilted meridian ring cut
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 30a98 98 0 1 1 0 196 98 98 0 0 1 0-196zm0 26c-16 0-34 29-38 60h76c-4-31-22-60-38-60zm-42 60c3-24 12-45 24-56a72 72 0 0 0-58 56h34zm84 0h34a72 72 0 0 0-58-56c12 11 21 32 24 56zm-42 84c16 0 34-29 38-60H90c4 31 22 60 38 60zm-42-60H52a72 72 0 0 0 58 56c-12-11-21-32-24-56zm84 0c-3 24-12 45-24 56a72 72 0 0 0 58-56h-34z"/>'
    ),
    "back": (
        # Bold left navigation chevron carved inside a crisp disc
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 30a98 98 0 1 1 0 196 98 98 0 0 1 0-196zm18 46-52 52 52 52 22-22-30-30 30-30-22-22z"/>'
    ),
    "forward": (
        # Bold right navigation chevron carved inside a crisp disc
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 30a98 98 0 1 1 0 196 98 98 0 0 1 0-196zm-18 46-22 22 30 30-30 30 22 22 52-52-52-52z"/>'
    ),
    "refresh": (
        # Thick clockwise momentum arc + bold arrowhead
        '<path fill="#FFFFFF" d="M128 32c28 0 53 12 71 31l25-25v74h-74l29-29a66 66 0 1 0 15 69l30 8a96 96 0 1 1-96-128z"/>'
    ),
    "bookmark": (
        # Bold symmetric pennant ribbon with deep V-notch
        '<path fill="#FFFFFF" d="M58 34h140a20 20 0 0 1 20 20v168a10 10 0 0 1-16 8l-74-54-74 54a10 10 0 0 1-16-8V54a20 20 0 0 1 20-20z"/>'
    ),
    # Stream Deck / Automation / Input
    "mouse": (
        # Ergonomic vertical mouse body with scroll wheel void
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 28c42 0 74 32 74 74v52c0 42-32 74-74 74s-74-32-74-74v-52c0-42 32-74 74-74zm-12 36v42a12 12 0 0 0 24 0V64a12 12 0 0 0-24 0z"/>'
    ),
    "brightness_up": (
        # Bright solid sun core with 8 bold outer rays
        '<circle fill="#FFFFFF" cx="128" cy="128" r="46"/>'
        '<rect fill="#FFFFFF" x="114" y="20" width="28" height="40" rx="14"/>'
        '<rect fill="#FFFFFF" x="114" y="196" width="28" height="40" rx="14"/>'
        '<rect fill="#FFFFFF" x="20" y="114" width="40" height="28" rx="14"/>'
        '<rect fill="#FFFFFF" x="196" y="114" width="40" height="28" rx="14"/>'
        '<rect fill="#FFFFFF" x="48" y="48" width="28" height="36" rx="14" transform="rotate(-45 62 66)"/>'
        '<rect fill="#FFFFFF" x="180" y="172" width="28" height="36" rx="14" transform="rotate(-45 194 190)"/>'
        '<rect fill="#FFFFFF" x="180" y="48" width="28" height="36" rx="14" transform="rotate(45 194 66)"/>'
        '<rect fill="#FFFFFF" x="48" y="172" width="28" height="36" rx="14" transform="rotate(45 62 190)"/>'
    ),
    "brightness_down": (
        # Dim hollow core ring + 8 compact dots (distinct contrast vs Brightness Up)
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 84a44 44 0 1 1 0 88 44 44 0 0 1 0-88zm0 24a20 20 0 1 0 0 40 20 20 0 0 0 0-40z"/>'
        '<circle fill="#FFFFFF" cx="128" cy="48" r="14"/>'
        '<circle fill="#FFFFFF" cx="128" cy="208" r="14"/>'
        '<circle fill="#FFFFFF" cx="48" cy="128" r="14"/>'
        '<circle fill="#FFFFFF" cx="208" cy="128" r="14"/>'
        '<circle fill="#FFFFFF" cx="72" cy="72" r="12"/>'
        '<circle fill="#FFFFFF" cx="184" cy="72" r="12"/>'
        '<circle fill="#FFFFFF" cx="72" cy="184" r="12"/>'
        '<circle fill="#FFFFFF" cx="184" cy="184" r="12"/>'
    ),
    "layers": (
        # 3 bold stacked isometric deck plates
        '<path fill="#FFFFFF" d="M128 28l100 50-100 50L28 78l100-50z"/>'
        '<path fill="#FFFFFF" d="M28 128l100 50 100-50-24-12-76 38-76-38-24 12z" opacity="0.78"/>'
        '<path fill="#FFFFFF" d="M28 176l100 50 100-50-24-12-76 38-76-38-24 12z" opacity="0.52"/>'
    ),
    "multi_action": (
        # Cascading step-pipeline blocks -> forward momentum
        '<rect fill="#FFFFFF" x="30" y="42" width="128" height="40" rx="16"/>'
        '<rect fill="#FFFFFF" x="30" y="108" width="196" height="40" rx="16"/>'
        '<rect fill="#FFFFFF" x="30" y="174" width="146" height="40" rx="16"/>'
        '<circle fill="#FFFFFF" cx="198" cy="62" r="20" opacity="0.55"/>'
        '<circle fill="#FFFFFF" cx="206" cy="194" r="20" opacity="0.55"/>'
    ),
    "cycle": (
        # Dual interlocking curved arrows chasing in a tight loop
        '<path fill="#FFFFFF" d="M56 122a74 74 0 0 1 124-48l22-22v68h-68l26-26a46 46 0 0 0-76 28H56z"/>'
        '<path fill="#FFFFFF" d="M200 134a74 74 0 0 1-124 48l-22 22v-68h68l-26 26a46 46 0 0 0 76-28h28z"/>'
    ),
    "record": (
        # Broadcast tally target: solid dense core + thick outer ring
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 30a98 98 0 1 1 0 196 98 98 0 0 1 0-196zm0 28a70 70 0 1 0 0 140 70 70 0 0 0 0-140z"/>'
        '<circle fill="#FFFFFF" cx="128" cy="128" r="46"/>'
    ),
    "chat": (
        # Solid speech bubble with bold negative-space text bars
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M56 42h144a30 30 0 0 1 30 30v90a30 30 0 0 1-30 30h-86l-46 36a10 10 0 0 1-16-8v-28a30 30 0 0 1-26-30V72a30 30 0 0 1 30-30zm18 52v22h108V94H74zm0 42v22h72v-22H74z"/>'
    ),
    "code": (
        # Heavy architectural angle brackets < / >
        '<path fill="#FFFFFF" d="M88 64 26 128l62 64 20-20-42-44 42-44-20-20zm80 0-20 20 42 44-42 44 20 20 62-64-62-64z"/>'
        '<path fill="#FFFFFF" d="M142 48l-32 160h-24l32-160h24z" opacity="0.8"/>'
    ),
    "bolt": (
        # High-velocity diagonal lightning blade (hotkey / instant trigger)
        '<path fill="#FFFFFF" d="M150 22 46 142h68l-16 92 112-122h-70l10-90z"/>'
    ),
    "clock": (
        # Solid circular dial with crisp right-angle hands carved out
        '<path fill="#FFFFFF" fill-rule="evenodd" d="M128 30a98 98 0 1 1 0 196 98 98 0 0 1 0-196zm-14 40v68l56 32 14-24-42-24V70h-28z"/>'
    ),
    "history": (
        # Counter-clockwise return ring with vertical pivot hands
        '<path fill="#FFFFFF" d="M128 32a96 96 0 1 1-92 124l30-8a66 66 0 1 0 12-62l30 30H34V42l23 23a95 95 0 0 1 71-33z"/>'
        '<path fill="#FFFFFF" d="M114 78h28v44l32 18-14 24-46-26V78z"/>'
    ),
}


def main() -> None:
    SVG_DIR.mkdir(parents=True, exist_ok=True)
    PNG_DIR.mkdir(parents=True, exist_ok=True)
    PREVIEW_PATH.parent.mkdir(parents=True, exist_ok=True)

    magick = r"C:\Program Files\ImageMagick-7.1.2-Q16-HDRI\magick.exe"

    for slug, body in ICONS.items():
        svg_path = SVG_DIR / f"{slug}.svg"
        png_path = PNG_DIR / f"{slug}.png"
        svg_path.write_text(f"{SVG_HEAD}{body}{SVG_TAIL}\n", encoding="utf-8")
        subprocess.run(
            [
                magick,
                "-background",
                "none",
                "-density",
                "192",
                str(svg_path),
                "-resize",
                "96x96",
                f"PNG32:{png_path}",
            ],
            check=True,
        )

    # Render contact sheet preview (7 cols x 6 rows = 42 icons) with 64px & 24px size check
    cols, rows = 7, 7
    cell_w, cell_h = 136, 146
    pad = 24
    sheet = Image.new("RGBA", (cols * cell_w + pad * 2, rows * cell_h + pad * 2), (16, 20, 26, 255))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 12)
    except Exception:
        font = ImageFont.load_default()

    for idx, slug in enumerate(ICONS):
        r, c = divmod(idx, cols)
        x0 = pad + c * cell_w
        y0 = pad + r * cell_h
        draw.rounded_rectangle(
            [x0 + 8, y0 + 8, x0 + cell_w - 8, y0 + cell_w - 8],
            radius=16,
            fill=(28, 34, 44, 255),
            outline=(52, 62, 78, 255),
            width=1,
        )
        raw = Image.open(PNG_DIR / f"{slug}.png").convert("RGBA")
        big = raw.resize((60, 60), Image.LANCZOS)
        small = raw.resize((20, 20), Image.LANCZOS)
        sheet.alpha_composite(big, (x0 + (cell_w - 60) // 2, y0 + 24))
        sheet.alpha_composite(small, (x0 + cell_w - 34, y0 + 96))
        draw.text((x0 + 18, y0 + 108), slug, fill=(195, 205, 220, 255), font=font, anchor="lm")

    sheet.save(PREVIEW_PATH)
    print(f"Generated {len(ICONS)} bold logo SVGs & PNGs -> {PREVIEW_PATH}")


if __name__ == "__main__":
    main()
