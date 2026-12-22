#!/usr/bin/env python3
"""Generate 42 crisp rounded monoline UI icons (IconPack::Line, viewBox 0 0 256 256)
for every Ryunix Deck shortcut — clean, high-craft stroke aesthetic inspired by
modern hardware/product UIs (stageshow / Lucide).

Outputs:
- assets/icons-line/<slug>.svg
- assets/icons-line/png/<slug>.png  (96x96 RGBA white+alpha PNG embedded via include_bytes!)
- docs/icon-line-pack-preview.png
"""

from pathlib import Path
import subprocess
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SVG_DIR = ROOT / "assets" / "icons-line"
PNG_DIR = SVG_DIR / "png"
PREVIEW_PATH = ROOT / "docs" / "icon-line-pack-preview.png"

SVG_HEAD = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256" '
    'fill="none" stroke="#FFFFFF" stroke-width="18" stroke-linecap="round" stroke-linejoin="round">'
)
SVG_TAIL = "</svg>"

ICONS: dict[str, str] = {
    "play": '<polygon points="74,46 206,128 74,210" />',
    "pause": '<rect x="58" y="46" width="46" height="164" rx="14"/><rect x="152" y="46" width="46" height="164" rx="14"/>',
    "play_pause": '<polygon points="36,60 134,128 36,196"/><line x1="176" y1="60" x2="176" y2="196"/><line x1="216" y1="60" x2="216" y2="196"/>',
    "stop": '<rect x="52" y="52" width="152" height="152" rx="24"/>',
    "next": '<polygon points="38,60 120,128 38,196"/><polygon points="122,60 198,128 122,196"/><line x1="218" y1="58" x2="218" y2="198"/>',
    "prev": '<line x1="38" y1="58" x2="38" y2="198"/><polygon points="134,60 58,128 134,196"/><polygon points="218,60 136,128 218,196"/>',
    "volume_up": '<polygon points="122,56 74,96 30,96 30,160 74,160 122,200"/><line x1="162" y1="128" x2="226" y2="128"/><line x1="194" y1="96" x2="194" y2="160"/>',
    "volume_down": '<polygon points="122,56 74,96 30,96 30,160 74,160 122,200"/><line x1="162" y1="128" x2="226" y2="128"/>',
    "mute": '<polygon points="122,56 74,96 30,96 30,160 74,160 122,200"/><line x1="166" y1="98" x2="222" y2="158"/><line x1="222" y1="98" x2="166" y2="158"/>',
    "audio_switch": '<path d="M30 116a98 98 0 0 1 164-66l12 12" stroke-width="16"/><polyline points="206,30 206,70 166,70" stroke-width="16"/><path d="M226 140a98 98 0 0 1-164 66l-12-12" stroke-width="16"/><polyline points="50,226 50,186 90,186" stroke-width="16"/><path fill="#FFFFFF" stroke="#FFFFFF" stroke-width="6" stroke-linejoin="round" d="M84 109h26l38-22v82l-38-22H84a6 6 0 0 1-6-6v-26a6 6 0 0 1 6-6z"/><path d="M168 108a28 28 0 0 1 0 40" stroke-width="12"/>',
    "mic": '<rect x="92" y="34" width="72" height="114" rx="36"/><path d="M58 118a70 70 0 0 0 140 0"/><line x1="128" y1="188" x2="128" y2="222"/><line x1="88" y1="222" x2="168" y2="222"/>',
    "mic_off": '<path d="M92 92V70a36 36 0 0 1 72 0v48"/><path d="M164 148a36 36 0 0 1-72 0"/><path d="M58 118a70 70 0 0 0 118 51"/><line x1="128" y1="188" x2="128" y2="222"/><line x1="88" y1="222" x2="168" y2="222"/><line x1="38" y1="38" x2="218" y2="218"/>',
    "music": '<circle cx="128" cy="128" r="92"/><circle cx="128" cy="128" r="28"/><path d="M72 128a56 56 0 0 1 56-56"/>',
    "terminal": '<rect x="30" y="46" width="196" height="164" rx="24"/><polyline points="72,102 108,128 72,154"/><line x1="130" y1="158" x2="184" y2="158"/>',
    "task_mgr": '<rect x="30" y="46" width="196" height="164" rx="24"/><polyline points="54,132 88,132 108,90 138,166 158,132 202,132"/>',
    "lock": '<rect x="52" y="110" width="152" height="112" rx="22"/><path d="M84 110V78a44 44 0 0 1 88 0v32"/><circle cx="128" cy="162" r="10" fill="#FFFFFF" stroke="none"/><line x1="128" y1="170" x2="128" y2="192"/>',
    "desktop": '<rect x="32" y="44" width="192" height="124" rx="18"/><line x1="36" y1="204" x2="220" y2="204"/><polyline points="98,108 128,138 158,108"/><line x1="128" y1="74" x2="128" y2="136"/>',
    "sleep": '<path d="M196 156A84 84 0 0 1 100 44a88 88 0 1 0 96 112z"/><line x1="184" y1="54" x2="184" y2="94"/><line x1="164" y1="74" x2="204" y2="74"/>',
    "power": '<path d="M74 68a86 86 0 1 0 108 0"/><line x1="128" y1="32" x2="128" y2="124"/>',
    "close": '<rect x="36" y="36" width="184" height="184" rx="28"/><line x1="88" y1="88" x2="168" y2="168"/><line x1="168" y1="88" x2="88" y2="168"/>',
    "screenshot": '<path d="M36 90V52a16 16 0 0 1 16-16h38M166 36h38a16 16 0 0 1 16 16v38M220 166v38a16 16 0 0 1-16 16h-38M90 220H52a16 16 0 0 1-16-16v-38"/><circle cx="128" cy="128" r="28"/>',
    "camera": '<path d="M36 92a22 22 0 0 1 22-22h22l16-24h64l16 24h22a22 22 0 0 1 22 22v96a22 22 0 0 1-22 22H58a22 22 0 0 1-22-22z"/><circle cx="128" cy="138" r="36"/>',
    "calculator": '<rect x="42" y="34" width="172" height="188" rx="24"/><line x1="76" y1="86" x2="112" y2="86"/><line x1="94" y1="68" x2="94" y2="104"/><line x1="146" y1="86" x2="182" y2="86"/><line x1="78" y1="154" x2="110" y2="186"/><line x1="110" y1="154" x2="78" y2="186"/><line x1="146" y1="158" x2="182" y2="158"/><line x1="146" y1="184" x2="182" y2="184"/>',
    "folder": '<path d="M32 76a22 22 0 0 1 22-22h48l22 24h78a22 22 0 0 1 22 22v82a22 22 0 0 1-22 22H54a22 22 0 0 1-22-22z"/>',
    "search": '<circle cx="112" cy="112" r="68"/><line x1="162" y1="162" x2="218" y2="218"/>',
    "settings": '<circle cx="128" cy="128" r="36"/><circle cx="128" cy="128" r="78" stroke-dasharray="30 28"/><line x1="128" y1="24" x2="128" y2="48"/><line x1="128" y1="208" x2="128" y2="232"/><line x1="24" y1="128" x2="48" y2="128"/><line x1="208" y1="128" x2="232" y2="128"/>',
    "globe": '<circle cx="128" cy="128" r="90"/><ellipse cx="128" cy="128" rx="42" ry="90"/><line x1="42" y1="98" x2="214" y2="98"/><line x1="42" y1="158" x2="214" y2="158"/>',
    "back": '<circle cx="128" cy="128" r="90"/><polyline points="146,84 102,128 146,172"/>',
    "forward": '<circle cx="128" cy="128" r="90"/><polyline points="110,84 154,128 110,172"/>',
    "refresh": '<path d="M204 106a82 82 0 1 0-12 68"/><polyline points="208,48 208,108 148,108"/>',
    "bookmark": '<path d="M64 40h128a16 16 0 0 1 16 16v162l-80-56-80 56V56a16 16 0 0 1 16-16z"/>',
    "mouse": '<rect x="68" y="34" width="120" height="188" rx="60"/><line x1="128" y1="74" x2="128" y2="112"/><line x1="72" y1="118" x2="184" y2="118"/>',
    "brightness_up": '<circle cx="128" cy="128" r="42"/><line x1="128" y1="26" x2="128" y2="56"/><line x1="128" y1="200" x2="128" y2="230"/><line x1="26" y1="128" x2="56" y2="128"/><line x1="200" y1="128" x2="230" y2="128"/><line x1="56" y1="56" x2="78" y2="78"/><line x1="178" y1="178" x2="200" y2="200"/><line x1="200" y1="56" x2="178" y2="78"/><line x1="78" y1="178" x2="56" y2="200"/>',
    "brightness_down": '<circle cx="128" cy="128" r="36"/><line x1="128" y1="44" x2="128" y2="62"/><line x1="128" y1="194" x2="128" y2="212"/><line x1="44" y1="128" x2="62" y2="128"/><line x1="194" y1="128" x2="212" y2="128"/><line x1="68" y1="68" x2="82" y2="82"/><line x1="174" y1="174" x2="188" y2="188"/><line x1="188" y1="68" x2="174" y2="82"/><line x1="82" y1="174" x2="68" y2="188"/>',
    "layers": '<polygon points="128,36 222,84 128,132 34,84"/><polyline points="34,132 128,180 222,132"/><polyline points="34,176 128,224 222,176"/>',
    "multi_action": '<line x1="44" y1="66" x2="212" y2="66"/><line x1="44" y1="128" x2="212" y2="128"/><line x1="44" y1="190" x2="156" y2="190"/>',
    "cycle": '<path d="M52 114a80 80 0 0 1 136-46l18 18"/><polyline points="208,42 208,88 162,88"/><path d="M204 142a80 80 0 0 1-136 46l-18-18"/><polyline points="48,214 48,168 94,168"/>',
    "record": '<circle cx="128" cy="128" r="90"/><circle cx="128" cy="128" r="36" fill="#FFFFFF" stroke="none"/>',
    "chat": '<path d="M40 62a24 24 0 0 1 24-24h128a24 24 0 0 1 24 24v94a24 24 0 0 1-24 24h-88l-46 38v-38H64a24 24 0 0 1-24-24z"/><line x1="84" y1="94" x2="172" y2="94"/><line x1="84" y1="134" x2="144" y2="134"/>',
    "code": '<polyline points="90,74 36,128 90,182"/><polyline points="166,74 220,128 166,182"/><line x1="146" y1="54" x2="110" y2="202"/>',
    "bolt": '<polygon points="146,28 52,142 122,142 110,228 204,114 134,114"/>',
    "clock": '<circle cx="128" cy="128" r="90"/><polyline points="128,74 128,128 168,152"/>',
    "history": '<path d="M42 128a86 86 0 1 0 26-62L42 92"/><polyline points="42,44 42,92 90,92"/><polyline points="128,80 128,128 162,148"/>',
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
    print(f"Generated {len(ICONS)} Line SVGs & PNGs -> {PREVIEW_PATH}")


if __name__ == "__main__":
    main()
