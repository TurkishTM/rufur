# Explicit direction in device text

This is a Rufur regression test. None of the six output lines was checked
by hand against Adobe Flash Player. Flash comparison is still open.
The expected ordering follows [Unicode UAX #9](https://www.unicode.org/reports/tr9/).
The booleans compare the x coordinates of character bounds at logical
UTF-16 indices, so the assertions do not depend on the glyph design.

The first line checks that the two controls stay in the eight characters
of the original string. Six visible characters with an advance of 10 px
give 60 px. The second checks that RLO puts A to the right of B.
The third checks for absent bounds on RLO and PDF. This is a sanity
check because this font has no glyph for either control.
The embedded control fixture separately supplies visible glyphs with
kerning pairs to catch accidental ink and advance.

The player setting in test.toml forces RTL. Without an Arabic letter,
the Latin run AB must still appear left of the digits 09.
In the RLI case, A stays left of the trailing B across the isolate.
In the LRI case, A moves to the right of the isolated BC.
All three comparisons and the RLO comparison failed on the original
implementation.

TestArabic.ttf is byte-identical to the sibling Arabic shaping fixture.
To regenerate the font, install fonttools and run the following command
from this directory.

```sh
python3 ../device_font_arabic_shaping/make_test_font.py TestArabic.ttf
```
