#!/usr/bin/env python3
"""Build a web font (WOFF) from TempleOS's 8x8 system font.

usage: mkfont.py <path to TempleOS/Kernel/FontStd.HC> <out.woff>

FontStd.HC holds 256 glyphs as U64 bitmaps: byte 0 is the top row, bit 0 of a byte is the leftmost
pixel. TempleOS credits it to FreeDOS and calls it public domain. Each lit pixel becomes a square
in the outline, so the font is crisp at multiples of 8 px (16 px = 2x, 24 px = 3x).
Glyph indexes are CP437, which is what TempleOS text uses.
"""
import re, sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

src, out = sys.argv[1], sys.argv[2]
text = open(src, encoding="latin-1").read()
body = text[text.index("{"):text.index("};")]
vals = [int(v, 16) for v in re.findall(r"0x([0-9A-Fa-f]{16})", body)]
assert len(vals) == 256, len(vals)

PX = 100                      # font units per font pixel; em = 8 px
ASC = 700                     # baseline sits one pixel row above the bottom of the cell

def cp437_char(i):
    if i == 32: return " "
    if 33 <= i <= 126: return chr(i)
    if i == 127: return "⌂"
    if i >= 128: return bytes([i]).decode("cp437")
    return None

glyphs, cmap, order = {}, {}, [".notdef"]
for i, g in enumerate(vals):
    ch = cp437_char(i)
    if ch is None and i != 0: continue
    name = ".notdef" if i == 0 else f"g{i:03d}"
    pen = TTGlyphPen(None)
    for y in range(8):
        x = 0
        while x < 8:
            if (g >> (y * 8 + x)) & 1:
                x0 = x
                while x < 8 and (g >> (y * 8 + x)) & 1: x += 1
                top = ASC - y * PX
                bot = top - PX
                # one extra unit upward so rows overlap instead of leaving hairline seams
                ytop = top + (1 if y > 0 else 0)
                pen.moveTo((x0 * PX, bot)); pen.lineTo((x0 * PX, ytop))
                pen.lineTo((x * PX, ytop)); pen.lineTo((x * PX, bot)); pen.closePath()
            else:
                x += 1
    glyphs[name] = pen.glyph()
    if i != 0:
        order.append(name)
        cmap[ord(ch)] = name
cmap[0xA0] = glyphs_space = "g032"

fb = FontBuilder(8 * PX, isTTF=True)
fb.setupGlyphOrder(order)
fb.setupCharacterMap(cmap)
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({n: (8 * PX, 0) for n in order})
fb.setupHorizontalHeader(ascent=ASC, descent=-PX, lineGap=0)
fb.setupNameTable({"familyName": "TempleOS 8x8", "styleName": "Regular",
                   "uniqueFontIdentifier": "TempleOS 8x8 Regular", "fullName": "TempleOS 8x8",
                   "psName": "TempleOS-8x8",
                   "copyright": "Glyphs from TempleOS Kernel/FontStd.HC (FreeDOS), public domain"})
fb.setupOS2(sTypoAscender=ASC, sTypoDescender=-PX, sTypoLineGap=0, usWinAscent=ASC, usWinDescent=PX,
            sxHeight=500, sCapHeight=700)
fb.setupPost(isFixedPitch=1)
fb.font.flavor = "woff"
fb.save(out)
print("wrote", out, len(order), "glyphs")
