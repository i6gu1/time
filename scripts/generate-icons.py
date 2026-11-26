"""Generates the Tauri icon set from the pixel-art source icon."""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "Pixel app icon.ico"
OUT = ROOT / "src-tauri" / "icons"


def load_source() -> Image.Image:
    image = Image.open(SRC).convert("RGBA")
    # The source ships on a solid black backdrop; keep it for the app icon.
    return image


def resized(size: int) -> Image.Image:
    src = load_source()
    return src.resize((size, size), Image.NEAREST)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    resized(32).save(OUT / "32x32.png")
    resized(128).save(OUT / "128x128.png")
    resized(256).save(OUT / "128x128@2x.png")
    resized(512).save(OUT / "icon.png")

    ico = load_source()
    ico.save(
        OUT / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print("icons written to", OUT)


if __name__ == "__main__":
    main()
