"""Redraw src/icons: three limit bars on a light plate. Requires Pillow.

Run from the repository root:
    python tools/app_icon.py
"""
import io
import struct

from PIL import Image, ImageDraw

VIOLET, MAGENTA, PLATE, TRACK = "#2c1a72", "#e11b76", "#f2ecdc", "#b9a8dc"
COLOURS = (VIOLET, MAGENTA, VIOLET)
# Master geometry on a 256 grid: bar tops, filled widths, height and corner.
TOPS, FILLS, LEFT, WIDTH, HEIGHT, CORNER = (44, 106, 168), (140, 72, 108), 40, 176, 44, 14
# Small sizes are drawn on whole pixels so the bars stay sharp:
# size: (plate corner, left, width, height, corner, tops, filled widths)
HINTED = {
    16: (3, 3, 10, 2, 0, (3, 7, 11), (8, 4, 6)),
    20: (4, 3, 14, 3, 0, (3, 8, 13), (11, 6, 9)),
    24: (5, 4, 16, 4, 1, (4, 10, 16), (13, 6, 10)),
    32: (7, 5, 22, 6, 1, (5, 13, 21), (18, 9, 13)),
}


def bars(image, scale, corner, left, width, height, tops, fills):
    for top, fill, colour in zip(tops, fills, COLOURS):
        size = (width * scale, height * scale)
        bar = Image.new("RGBA", size, TRACK)
        ImageDraw.Draw(bar).rectangle((0, 0, fill * scale - 1, size[1]), fill=colour)
        mask = Image.new("L", size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), corner * scale, fill=255)
        image.paste(bar, (left * scale, top * scale), mask)


def draw(size):
    if size in HINTED:
        plate, left, width, height, corner, tops, fills = HINTED[size]
        big = Image.new("RGBA", (size * 8, size * 8), (0, 0, 0, 0))
        ImageDraw.Draw(big).rounded_rectangle((0, 0, size * 8 - 1, size * 8 - 1), plate * 8, fill=PLATE)
        bars(big, 8, corner, left, width, height, tops, fills)
        return big.resize((size, size), Image.Resampling.BOX)
    big = Image.new("RGBA", (2048, 2048), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle((64, 64, 1983, 1983), 53 * 8, fill=PLATE)
    bars(big, 8, CORNER, LEFT, WIDTH, HEIGHT, TOPS, FILLS)
    return big.resize((size, size), Image.Resampling.LANCZOS)


def svg():
    rows = "".join(
        f'\n  <clipPath id="bar{i}"><rect x="{LEFT}" y="{top}" width="{WIDTH}" height="{HEIGHT}" rx="{CORNER}"/></clipPath>'
        f'\n  <g clip-path="url(#bar{i})"><path fill="{TRACK}" d="M{LEFT} {top}h{WIDTH}v{HEIGHT}h-{WIDTH}z"/>'
        f'<path fill="{colour}" d="M{LEFT} {top}h{fill}v{HEIGHT}h-{fill}z"/></g>'
        for i, (top, fill, colour) in enumerate(zip(TOPS, FILLS, COLOURS))
    )
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">\n'
        f'  <rect x="8" y="8" width="240" height="240" rx="53" fill="{PLATE}"/>{rows}\n</svg>\n'
    )


def png(size):
    buffer = io.BytesIO()
    draw(size).save(buffer, "PNG", optimize=True)
    return buffer.getvalue()


for size in (16, 32, 48, 256):
    with open(f"src/icons/{size}x{size}.png", "wb") as file:
        file.write(png(size))
with open("src/icons/icon.svg", "w", encoding="utf-8", newline="\n") as file:
    file.write(svg())

images = [(size, png(size)) for size in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
offset = 6 + 16 * len(images)
header = struct.pack("<HHH", 0, 1, len(images))
for size, data in images:
    header += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
with open("src/icons/icon.ico", "wb") as file:
    file.write(header + b"".join(data for _, data in images))
