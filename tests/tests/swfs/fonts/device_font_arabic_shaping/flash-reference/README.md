# Flash Player 32 reference for `device_font_arabic_shaping`

What this is: the real Adobe Flash Player 32 projector, running the fixture's own `Test.as`
and `TestArabic.ttf`, with its trace output captured. Plus the toolchain notes so anyone can
re-run it.

**Headline: real Flash Player 32 does not shape Arabic in a classic device-font `TextField`.
The fixture's committed `output.txt` (15px, meem at 2, lam-alef at 7, alef null) is the patched
build's behaviour, not Flash's. Flash prints 20px with four separate 5px cells in logical order.**

## The numbers

The fixture's `../Test.as`, as it stood before the patch, at size 10 with `TestArabic.ttf`
(every glyph = 500/1000 em = 5px):

| | committed `output.txt` (patched build) | real Flash Player 32 |
|---|---|---|
| `"سلام"` | `15x10` | **`20x10`** |
| char bounds | 0:12+5, 1:7+5, 2:**null**, 3:2+5 | **0:2+5, 1:7+5, 2:12+5, 3:17+5** |
| `getCharIndexAtPoint` at 2/7/12/17 | 3 / 1 / 0 / -1 | **0 / 1 / 2 / 3** |
| `"ab سلام"` | `30x10`, one null cell, bounds out of order | **`35x10`, seven cells, logical order** |
| `"A"` | `5x10`, 0:2+5, at 2 → 0 | **identical** |

Flash lays out four unshaped isolated glyphs, left to right in logical order: no joining, no
lam-alef ligature, no RTL reorder, no merged cell. `textWidth` is the plain sum of the
unshaped per-character advances (4 × 5 = 20).

The `"A"` line matching exactly is the control: the font resolved to `TestArabic` for both
players and the 5px-per-glyph arithmetic holds. Only the Arabic lines differ, and they differ
exactly where shaping would apply.

Full diff: the fixture's committed `../output.txt` vs `real_fixture/output.flash.txt` here.

## The textWidth question

Does Flash's `textWidth` for shaped Arabic equal the sum of the unshaped logical advances, or
the shaped measure?

**The sum of the unshaped logical advances.** Not because Flash measures logically while
drawing shaped - it does not shape at all in this path. Measured with ordinary system fonts at
size 20 (see `logs/classic_measure_and_art.txt`):

- Noto Naskh Arabic, `"ببب"`: textWidth 46.40 = sum of three isolated beh advances (3 × 15.45 = 46.35,
  the 0.05 is per-glyph pixel rounding). Forcing isolated forms with ZWNJ gives 46.40 as well.
- `"السلام"`: 64.45 = sum of isolated advances, ZWNJ version identical.
- Same result for Noto Sans Arabic and DejaVu Sans, with `antiAliasType` NORMAL and ADVANCED.
- A coarse pixel dump of the drawn field shows three separate isolated beh shapes, each with
  its own dot - not a connected run.

Shaping does exist in Flash Player 32, but in the other text engine. Via `flash.text.engine`
(same font, same size, `logs/classic_vs_fte.txt`):

- FTE `"ببب"` = 28.0, while FTE `"ببب"` with ZWNJ = 48.0 (= 3 × 16.0 single beh). So FTE shapes
  and reports the shaped width; classic `TextField` reports 46.4 and never shapes.
- FTE `"السلام"` = 44.0, classic `"السلام"` = 64.45, and FTE with ZWNJ forced = 65.0 - that last
  one is FTE with its own shaping switched off, not the classic field.
- The same Latin string measures differently in the two engines: `"Hello"` is 64.45 classic
  against 50.9961 FTE. Absolute widths are comparable within one path, never across the two.

So the patch's model - device text shaped, `textWidth` = shaped measure - is what FTE does, and
the opposite of what classic `TextField` device text does. Issue #12's claim is the one Flash
agrees with.

## How it was produced

- Ubuntu 22.04 x86_64, unprivileged, no root, no Wine, no 32-bit libs. Not needed: Adobe shipped a
  64-bit Linux projector, so the "32-bit projector" route in the brief was unnecessary.
- Player: `flash_player_sa_linux_debug.x86_64.tar.gz` from
  `https://fpdownload.macromedia.com/pub/flashplayer/updaters/32/`
  (`flashplayerdebugger`, reports `LNX 32,0,0,465`). The debug build is used because the release
  projector does not write trace logs; same engine, same version.
- Compiler: `tools/asc/asc.jar` taken straight from the ruffle repo (that is the compiler Ruffle's
  test runner uses for `type = "Asc"`), with `playerglobal32_0.swc` from
  `https://fpdownload.macromedia.com/get/flashplayer/updaters/32/`. The SWC holds one ABC per
  package, so all 521 DoABC payloads are extracted and passed as separate `-import` arguments.
  asc then emits the SWF itself with `-swf Test,200,120,24`.
  Our compiled `Test.swf` is 1242 bytes; the branch's committed one is 1248, so the toolchain
  matches Ruffle's (the delta is the header/stage metadata Ruffle's builder writes).
- Display: `Xvfb :99 -screen 0 1024x768x24`.
- Trace capture: `~/.macromedia/Flash_Player/Logs/flashlog.txt` (the projector's default trace
  log; `TraceOutputFileName` in `mm.cfg` is ignored by this build). `mm.cfg` lives at `$HOME/mm.cfg`
  with `TraceOutputFileEnable=1`.
- Font: `TestArabic.ttf` installed into `~/.local/share/fonts` + `fc-cache`, so fontconfig resolves
  family `TestArabic` the way `test.toml`'s `[fonts.a]` block does for Ruffle.

Scripts here: `build.sh` (compile any Test.as + set SWF version), `run2.sh` (run a SWF, capture
the trace log), `build_real.sh` (font install + compile the real fixture), `compare_real.sh`
(diff against the committed output). Those four are the working scripts exactly as they were run
on the recording box: they hardcode `/downloads/flash-reference` and expect the projector, `asc`
and the extracted ABCs to be in place from earlier steps, so they are here as the record of how
the numbers below were produced rather than as a portable entry point. `reproduce.sh` is the
portable one.

For a reproduction from a clean box, use `RECIPE.md` (numbered steps, exact commands, expected
outputs) or `reproduce.sh`, which is the same thing as one script: `WORK=/tmp/x bash reproduce.sh`.
A from-scratch run of it is in `cleanroom_run.log`; it rebuilt the SWF (1242 bytes) and printed the
same trace in about 30 seconds.

## Pipeline validation

Before trusting any of this, the same setup reproduced an existing Ruffle fixture's expected
output byte for byte: `tests/tests/swfs/avm2/add` (14,165 bytes, 1058 lines) came out identical
to its committed `output.txt`. A second run of the same SWF also produced a byte-identical log.

## Caveats

- Linux projector. Flash on Windows may differ; it could not be tested here (no Wine, no root to
  install it, and no 32-bit libraries). Ruffle's `test.toml` has a `platform` key for exactly this
  reason. This reference is the Linux one, which is the platform whose device-font rendering
  Ruffle's freetype backend reproduces.
- Only the classic `TextField` device-font path was tested against the fixture. The embedded-font
  path (`embedFonts = true` with a `DefineFont`) was not exercised.
- The patched build itself could not be built or run here: no Rust toolchain, and a 1 CPU / 1 GB
  box. The comparison is against the committed `output.txt`, which is the patched build's output.

## Files

- `real_fixture/output.flash.txt` - Flash Player 32's trace for the fixture, captured from the
  projector running the fixture's own `Test.as` and `TestArabic.ttf`. The fixture itself
  (`Test.as`, `test.toml`, `TestArabic.ttf`, `make_test_font.py`, `test.swf` and the committed
  `output.txt` this change updates) lives one directory up.
- `RECIPE.md` - the same run as ten numbered steps with the exact commands, the file sizes and the
  expected output of each step.
- `reproduce.sh` - the recipe as one script: `WORK=/tmp/x bash reproduce.sh` rebuilds the SWF and
  prints the trace, unprivileged.
- `cleanroom_run.log` - a from-scratch run of `reproduce.sh` on an empty directory, about 30
  seconds, ending in the same trace.
- `build.sh`, `run2.sh`, `build_real.sh`, `compare_real.sh` - the working scripts, unedited, as
  described above.
- `logs/classic_vs_fte.txt` - the measurement behind the `flash.text.engine` numbers: the same
  strings through FTE and through a classic `TextField`, plus the ZWNJ variants.
- `logs/classic_measure_and_art.txt` - the measurement behind the claim that classic device-font
  text never shapes: `textWidth`, `getLineMetrics` and a per-glyph pixel dump for each string, at
  both anti-alias settings, for three fonts. Its first two lines are the projector's version and,
  mislabelled, the SWF's byte length: the probe prints `root.loaderInfo.bytes.length` as
  `swf_version`, so the log records no SWF version at all. Nothing here depends on one.
- `probes/Test-classic.as` and `probes/Test-fte.as` - the probe sources those two logs were
  produced from. They are not the fixture: the fixture's own `Test.as` is one directory up and is
  what `real_fixture/output.flash.txt` was recorded from.
