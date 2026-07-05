from __future__ import annotations

from pathlib import Path

import typst
from PIL import Image, ImageDraw, ImageFont


def save_png(document: typst.content, path: str | Path) -> Path:
    frame = getattr(typst, "_layout_frame")(document)

    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)

    image = Image.new("RGB", (round(frame.width), round(frame.height)), "#f7f5f0")
    draw = ImageDraw.Draw(image)
    font = _font(30)
    small_font = _font(17)

    for item in frame.boxes:
        xy = (
            round(item.x),
            round(item.y),
            round(item.x + item.width),
            round(item.y + item.height),
        )
        draw.rounded_rectangle(xy, radius=8, fill=item.fill, outline="#27313a", width=3)
        _center_text(draw, xy, item.body, font)

        debug = f"{round(item.width)} x {round(item.height)}"
        draw.text((item.x + 14, item.y + 12), debug, fill="#52606d", font=small_font)

    image.save(path)
    return path


def _font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for name in (
        "Aptos.ttf",
        "Arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "DejaVuSans.ttf",
    ):
        try:
            return ImageFont.truetype(name, size=size)
        except OSError:
            pass
    return ImageFont.load_default()


def _center_text(draw: ImageDraw.ImageDraw, xy: tuple[int, int, int, int], text: str, font: ImageFont.ImageFont) -> None:
    left, top, right, bottom = xy
    bbox = draw.textbbox((0, 0), text, font=font)
    text_width = bbox[2] - bbox[0]
    text_height = bbox[3] - bbox[1]
    draw.text(
        (left + (right - left - text_width) / 2, top + (bottom - top - text_height) / 2),
        text,
        fill="#111827",
        font=font,
    )
