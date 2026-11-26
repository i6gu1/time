"""Generates the Inno Setup wizard bitmaps (164x314 and 55x55)."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "installer"
ICON = ROOT / "src-tauri" / "icons" / "icon.png"


def font(size, bold=True):
    names = ["segoeuib.ttf", "arialbd.ttf", "calibrib.ttf"] if bold else ["segoeui.ttf", "arial.ttf"]
    for name in names:
        path = Path("C:/Windows/Fonts") / name
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def vertical_gradient(size, top, bottom):
    image = Image.new("RGB", size, top)
    draw = ImageDraw.Draw(image)
    height = size[1]
    for y in range(height):
        t = y / max(height - 1, 1)
        color = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
        draw.line([(0, y), (size[0], y)], fill=color)
    return image


def wizard_panel() -> Image.Image:
    width, height = 164, 314
    canvas = vertical_gradient((width, height), (7, 11, 22), (14, 32, 52))
    draw = ImageDraw.Draw(canvas, "RGBA")

    # Soft glows.
    draw.ellipse((-60, -70, 120, 110), fill=(61, 220, 151, 26))
    draw.ellipse((40, 230, 230, 390), fill=(47, 183, 255, 26))
    draw.line([(18, 150), (width - 18, 150)], fill=(120, 180, 220, 45), width=1)

    icon = Image.open(ICON).convert("RGBA").resize((92, 92), Image.NEAREST)
    canvas.paste(icon, ((width - 92) // 2, 34), icon)

    title = font(25)
    subtitle = font(12, bold=False)
    small = font(10, bold=False)

    text = "TimeGuard"
    box = draw.textbbox((0, 0), text, font=title)
    draw.text(((width - (box[2] - box[0])) / 2, 136), text, font=title, fill=(232, 238, 251))

    tagline = ["Your files' time machine", "Ransomware guard built in"]
    y = 172
    for line in tagline:
        box = draw.textbbox((0, 0), line, font=subtitle)
        draw.text(((width - (box[2] - box[0])) / 2, y), line, font=subtitle, fill=(143, 163, 196))
        y += 22

    footer = ["Encrypted - Offline - Local", "Windows 10 / 11"]
    y = 258
    for line in footer:
        box = draw.textbbox((0, 0), line, font=small)
        draw.text(((width - (box[2] - box[0])) / 2, y), line, font=small, fill=(96, 128, 168))
        y += 18

    return canvas


def small_panel() -> Image.Image:
    size = 55
    canvas = vertical_gradient((size, size), (10, 20, 34), (18, 44, 46))
    icon = Image.open(ICON).convert("RGBA").resize((44, 44), Image.NEAREST)
    canvas.paste(icon, (5, 5), icon)
    return canvas


def main() -> None:
    wizard_panel().save(OUT / "wizard.bmp")
    small_panel().save(OUT / "wizard-small.bmp")
    print("installer art written to", OUT)


if __name__ == "__main__":
    main()
