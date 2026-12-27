# Colour changes inside an Arabic word

Apply a different colour to one letter of a classic device-font text field.
The width and every logical character's bounds should match the plain word.
The last two flags check that the chosen letter keeps its new colour and
the first letter keeps its original colour.

`TestArabic.ttf` is the same generated font as in `device_font_arabic_shaping`.
At 20 px it advances 10 px per glyph.
The first two words have five glyphs each.
The lam and alef in the third word share a glyph, so the word takes 30 px.
The Latin row is a control.

The reference is Rufur's plain word in the same field.
Flash Player 32 does not join Arabic in classic device text.
The boxes in this font test geometry.
The desktop comparison in the pull request uses real Arabic glyphs at high
quality.
