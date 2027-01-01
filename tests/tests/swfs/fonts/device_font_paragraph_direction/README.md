# Directional TextBlock composition

This Rufur regression passes a paragraph level of 1 to the TextBlock
constructor. The supplied font advances each glyph by 10 px at size 20.
Eleven characters cannot fit in 65 px. The first line should expose its
actual width, and the second should continue where the first ended.
The original text stays intact, including all eleven UTF-16 units.
Changing bidiLevel invalidates the line.

The mixed line uses TestFontA from the sibling device font glyph fallback
fixture for two Latin letters and TestArabic for beh. The advances are
12, 10 and 16 px, giving a 38 px line inside a 200 px composition width.

The default-level paragraph begins with beh. After the first soft break,
only Latin text remains. The second line must still have a measured width
and leave content for a third TextLine at the correct UTF-16 offset.
The hard-break case checks the UTF-16 offsets across CRLF and U+2028.

No output was checked against Adobe Flash Player. These assertions use
the TextBlock and TextLine API contracts. The font is a copy of the
sibling Arabic shaping fixture. Regenerate it with fonttools.

```sh
python3 ../device_font_arabic_shaping/make_test_font.py TestArabic.ttf
```
