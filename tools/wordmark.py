"""Draw the "limitik" wordmark into src/icons/brand-marks.ttf at U+F008.

Outlines come from Unbounded SemiBold (OFL-1.1). Requires fontTools and brotli.
Run from the repository root:
    python tools/wordmark.py path/to/unbounded-variable.woff2
"""
import sys

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

CODEPOINT, NAME, TRACKING = 0xF008, "uniF008", -20
source = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": 600})
scale = 1000 / source["head"].unitsPerEm
glyphs, names = source.getGlyphSet(), source.getBestCmap()
pen, x = TTGlyphPen(None), 0
for letter in "limitik":
    name = names[ord(letter)]
    recording = DecomposingRecordingPen(glyphs)
    glyphs[name].draw(recording)
    recording.replay(TransformPen(pen, (scale, 0, 0, scale, x * scale, 0)))
    x += glyphs[name].width + TRACKING

path = "src/icons/brand-marks.ttf"
font = TTFont(path)
if NAME not in font.getGlyphOrder():
    font.setGlyphOrder(font.getGlyphOrder() + [NAME])
font["glyf"][NAME] = pen.glyph()
font["glyf"][NAME].recalcBounds(font["glyf"])
font["hmtx"][NAME] = (round((x - TRACKING) * scale), font["glyf"][NAME].xMin)
for table in font["cmap"].tables:
    table.cmap[CODEPOINT] = NAME
font.save(path)
print(font["hmtx"][NAME], font["glyf"][NAME].yMin, font["glyf"][NAME].yMax)
