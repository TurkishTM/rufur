# device_font_control_characters

A minimal SWF (129 bytes, one DefineEditText on the device-font path, font id 0, so the text goes through shaping) whose initial text holds one control character per line. Load it in the build before and after the change you are testing and compare.

1. `Plain ASCII line`
2. `A` U+0628 U+200C (ZWNJ) U+0627
3. `ab` U+200C (ZWNJ) `cd`
4. U+0628 U+200D (ZWJ) U+0627
5. U+0628 U+200F (RLM) U+0627
6. U+0628 U+200E (LRM) U+0627
7. U+0647 U+0644 U+0627

`before-e6223b72.png` and `after-16eec8f5.png` are captures of this file on a release build of each commit. Before #70 each control character on lines 2, 4, 5 and 6 drew a visible missing-glyph stroke between the letters; after it they draw nothing.

Line 3 (`ab` ZWNJ `cd`) has no right-to-left letter, so it reaches the shared unshaped loop rather than the shaping pass, and it kept its stroke in both of those builds. #73 changes that loop, so on a build with #73 line 3 draws nothing either: the six controls are dropped wherever the loop is reached. `after-16eec8f5.png` is therefore a capture of the build before #73 and does not show the current behaviour on line 3.
