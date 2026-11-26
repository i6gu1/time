"""Generates high-DPI Inno Setup wizard art for TimeGuard.

English-only lettering is intentional: Pillow on this build has no libraqm, so
shaped Arabic text would render incorrectly. The installer UI itself is fully
bilingual via [CustomMessages] and the bundled Arabic language file.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "installer"
ICON = ROOT / "src-tauri" / "icons" / "icon.png"

W, H = 492, 942  # 3x Inno Setup's 164x314 reference size
S = 165          # 3x Inno Setup's 55x55 reference size


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    names = (
        ["segoeuib.ttf", "arialbd.ttf", "calibrib.ttf"]
        if bold
        else ["segoeui.ttf", "arial.ttf", "calibri.ttf"]
    )
    for name in names:
        path = Path("C:/Windows/Fonts") / name
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def gradient(size: tuple[int, int], top: tuple[int, int, int], bottom: tuple[int, int, int]) -> Image.Image:
    image = Image.new("RGBA", size, top + (255,))
    draw = ImageDraw.Draw(image)
    for y in range(size[1]):
        t = y / max(size[1] - 1, 1)
        color = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3)) + (255,)
        draw.line([(0, y), (size[0], y)], fill=color)
    return image


def brand_icon(size: int, radius_ratio: float = 0.22) -> Image.Image:
    icon = Image.open(ICON).convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)
    radius = int(size * radius_ratio)
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    icon.putalpha(mask)
    return icon


def glow(canvas: Image.Image, boxes: list[tuple[tuple[int, int, int, int], tuple[int, int, int, int]]]) -> None:
    overlay = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    for box, color in boxes:
        draw.ellipse(box, fill=color)
    overlay = overlay.filter(ImageFilter.GaussianBlur(48))
    canvas.alpha_composite(overlay)


def centered(draw: ImageDraw.ImageDraw, y: int, text: str, fnt: ImageFont.FreeTypeFont,
             width: int, fill: tuple[int, int, int, int]) -> None:
    box = draw.textbbox((0, 0), text, font=fnt)
    draw.text(((width - (box[2] - box[0])) / 2 - box[0], y), text, font=fnt, fill=fill)


def wizard_panel() -> Image.Image:
    canvas = gradient((W, H), (6, 11, 23), (12, 31, 51))

    glow(
        canvas,
        [
            ((-120, -130, 330, 300), (45, 220, 158, 78)),
            ((250, 520, 700, 970), (55, 160, 255, 72)),
            ((-80, 700, 280, 1100), (130, 95, 255, 42)),
        ],
    )

    draw = ImageDraw.Draw(canvas, "RGBA")

    # Subtle technical grid.
    for x in range(0, W, 36):
        draw.line([(x, 0), (x, H)], fill=(255, 255, 255, 7))
    for y in range(0, H, 36):
        draw.line([(0, y), (W, y)], fill=(255, 255, 255, 7))

    # Side accent rails.
    draw.rounded_rectangle((0, 0, 5, H), radius=2, fill=(67, 240, 166, 190))
    draw.rounded_rectangle((W - 3, 0, W, H), radius=1, fill=(79, 163, 255, 120))

    logo_size = 218
    logo = brand_icon(logo_size, 0.24)
    canvas.paste(logo, ((W - logo_size) // 2, 128), logo)

    centered(draw, 372, "TimeGuard", font(56, True), W, (240, 246, 255, 255))
    centered(draw, 432, "YOUR FILES' TIME MACHINE", font(19, True), W, (88, 228, 177, 255))
    centered(draw, 478, "Automatic snapshots. Ransomware guard.", font(19), W, (156, 180, 214, 255))
    centered(draw, 507, "Restore any version in one click.", font(19), W, (156, 180, 214, 255))

    draw.line([(58, 566), (W - 58, 566)], fill=(140, 180, 225, 55), width=1)

    features = [
        ("01", "Encrypted local vault"),
        ("02", "Behavioural detection"),
        ("03", "Safe version restore"),
    ]
    y = 602
    for number, label in features:
        draw.rounded_rectangle((66, y, 126, y + 40), radius=12, fill=(67, 240, 166, 34),
                               outline=(67, 240, 166, 90), width=1)
        centered(draw, y + 7, number, font(17, True), 192, (103, 236, 181, 255))
        draw.text((146, y + 7), label, font=font(20), fill=(224, 233, 248, 255))
        y += 64

    draw.rounded_rectangle((58, 806, W - 58, 872), radius=18,
                           fill=(255, 255, 255, 12), outline=(255, 255, 255, 26), width=1)
    centered(draw, 824, "ENCRYPTED  •  OFFLINE  •  LOCAL", font(18, True), W, (225, 236, 252, 255))

    centered(draw, 898, "v0.1.0   •   Windows 10 / 11", font(16), W, (112, 144, 184, 255))
    return canvas.convert("RGB")


def small_panel() -> Image.Image:
    canvas = gradient((S, S), (9, 19, 33), (18, 45, 47))
    glow(canvas, [((-30, -30, 120, 120), (67, 240, 166, 95))])

    logo_size = 118
    logo = brand_icon(logo_size, 0.24)
    canvas.paste(logo, ((S - logo_size) // 2, (S - logo_size) // 2), logo)
    return canvas.convert("RGB")


def main() -> None:
    wizard_panel().save(OUT / "wizard.png", optimize=True)
    small_panel().save(OUT / "wizard-small.png", optimize=True)
    print("installer art written to", OUT)


if __name__ == "__main__":
    main()
