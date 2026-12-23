#!/usr/bin/env python3
"""Generate TestArabic.ttf, the font the device-font Arabic tests measure with.

Every glyph is a 400x600 box with an advance of 500 units on a 1000 unit em, so
a glyph is exactly half the font size wide and the expected widths in a test are
arithmetic. The family name is "TestArabic"; test.toml registers this file for
that family, so a TextField using it lays out in a device font.

Usage: python3 make_test_font.py TestArabic.ttf
"""

import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

UPEM = 1000
ADVANCE = 500

CODEPOINTS = (
    [0x0020, 0x0030, 0x0039]
    + list(range(0x0041, 0x005B))  # A-Z
    + list(range(0x0061, 0x007B))  # a-z
    + list(range(0x0600, 0x0700))  # Arabic
    + list(range(0xFE70, 0xFF00))  # Arabic Presentation Forms-B
)


def box():
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0))
    pen.lineTo((50, 600))
    pen.lineTo((450, 600))
    pen.lineTo((450, 0))
    pen.closePath()
    return pen.glyph()


def main(path):
    glyph_order = [".notdef"] + ["g%04X" % cp for cp in CODEPOINTS]
    glyphs = {name: box() for name in glyph_order}
    glyphs[".notdef"] = TTGlyphPen(None).glyph()

    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(glyph_order)
    fb.setupCharacterMap({cp: "g%04X" % cp for cp in CODEPOINTS})
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics({name: (ADVANCE, 0) for name in glyph_order})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable(
        {
            "familyName": "TestArabic",
            "styleName": "Regular",
            "psName": "TestArabic-Regular",
            "fullName": "TestArabic Regular",
            "version": "Version 1.0",
        }
    )
    fb.setupOS2(
        sTypoAscender=800,
        sTypoDescender=-200,
        usWinAscent=800,
        usWinDescent=200,
    )
    fb.setupPost()
    fb.save(path)
    print("wrote %s with %d glyphs" % (path, len(glyph_order)))


if __name__ == "__main__":
    main(sys.argv[1])
