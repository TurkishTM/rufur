# Recipe: record `device_font_arabic_shaping`'s expected output from real Flash Player 32

Everything below was run on this box on 2026-12-24 and reproduces from an empty directory in about
30 seconds (`reproduce.sh` is this recipe as one script; `cleanroom_run.log` is a from-scratch run).

Target: the fixture at `tests/tests/swfs/fonts/device_font_arabic_shaping` on
`TurkishTM/rufur`, branch `fix/arabic-shaping-on-master` (the repo was renamed from `ruffle`).

Prerequisites, unprivileged: `java` (8-17), `python3`, `curl`, `unzip`, `Xvfb`, `fontconfig`
(`fc-cache`). No root, no Wine, no 32-bit libraries: Adobe shipped a 64-bit Linux projector, so
none of that is needed.

## 1. Get the projector

```bash
mkdir -p player && cd player
curl -sSL -O https://fpdownload.macromedia.com/pub/flashplayer/updaters/32/flash_player_sa_linux_debug.x86_64.tar.gz
tar xzf flash_player_sa_linux_debug.x86_64.tar.gz
chmod +x flashplayerdebugger
```

16,076,280 bytes, dated 2020-11-25. Use the **debug** build: the release projector does not write
trace output to a file. It is the same engine and reports itself as `LNX 32,0,0,465`.

## 2. Turn the trace log on

The projector reads `$HOME/mm.cfg` at startup:

```bash
cat > "$HOME/mm.cfg" <<'EOF'
TraceOutputFileEnable=1
ErrorReportingEnable=1
EOF
```

`TraceOutputFileName` is ignored by this build. The log always goes to
`$HOME/.macromedia/Flash_Player/Logs/flashlog.txt` (delete it before a run; the player appends).

## 3. Get the compiler the repo uses

```bash
curl -sSL -o asc.jar https://raw.githubusercontent.com/ruffle-rs/ruffle/master/tools/asc/asc.jar
```

1,359,221 bytes, Apache asc build 20220715. This is the jar `tests/framework/src/compiler/asc.rs`
invokes, so the SWF matches what Ruffle's own test runner produces from the same `Test.as`.

## 4. Get playerglobal for Flash 32 and unpack it

```bash
curl -sSL -o playerglobal32_0.swc https://fpdownload.macromedia.com/get/flashplayer/updaters/32/playerglobal32_0.swc
mkdir -p pg && ( cd pg && unzip -oq ../playerglobal32_0.swc )     # -> pg/library.swf
python3 extract_all_abc.py pg/library.swf pg/abc                  # -> pg/abc/pkg0000.abc ... 521 files
```

`reproduce.sh` writes `extract_all_abc.py` into the current directory. The SWC carries one `DoABC`
tag per package (521 of them, 1,039,079 bytes total), and asc's `-import` takes one abc per flag,
so all 521 are passed. Passing the `.swc` itself does not work: asc then reports `The definition
of base class Sprite was not found`.

## 5. Fetch the fixture

```bash
BASE=https://raw.githubusercontent.com/TurkishTM/rufur/fix/arabic-shaping-on-master/tests/tests/swfs/fonts/device_font_arabic_shaping
mkdir -p fx && cd fx
for f in Test.as test.toml output.txt test.swf TestArabic.ttf make_test_font.py; do curl -sSf -O "$BASE/$f"; done
```

`Test.as` 2089 B, `test.toml` 173 B, `output.txt` 476 B, `test.swf` 1248 B, `TestArabic.ttf`
18152 B.

## 6. Register the test font with fontconfig

`test.toml`'s `[fonts.a]` block hands Ruffle a font file for family `TestArabic`; Flash has no such
injection point, so the same font has to be visible to fontconfig:

```bash
mkdir -p "$HOME/.local/share/fonts"
cp TestArabic.ttf "$HOME/.local/share/fonts/"
fc-cache -f
fc-match TestArabic        # must print: TestArabic.ttf: "TestArabic" "Regular"
```

If `fc-match` prints anything else, every number below is meaningless. The check that it worked is
in the trace: each glyph is 5px at size 10, and the single `"A"` line matches the committed
`output.txt` exactly.

## 7. Compile `Test.as`

Same flags as Ruffle's Asc compiler (`-AS3 -md`, one `-import` per abc), with asc emitting the SWF
itself:

```bash
cd fx
IMPORTS=(); for f in ../pg/abc/*.abc; do IMPORTS+=(-import "$f"); done
java -jar ../asc.jar -AS3 -md "${IMPORTS[@]}" -swf Test,200,120,24 Test.as
```

Expected: `Test.swf, 1242 bytes written`. The branch's committed `test.swf` is 1248 bytes; the
difference is the header/stage metadata Ruffle's own builder writes. Both play identically (step 9).

asc writes SWF version 10 in the header. The fixture's `test.toml` says `swf_version = 41`; to
match it exactly, patch byte 3 of the SWF (`d[3] = 41`) or compile with `-config`. Flash Player 32
accepts both and the trace is byte-identical, so this does not affect the result.

## 8. Run it and capture the trace

```bash
mkdir -p /tmp/.X11-unix
Xvfb :99 -screen 0 1024x768x24 -nolisten tcp &
sleep 3
LOG="$HOME/.macromedia/Flash_Player/Logs/flashlog.txt"
rm -f "$LOG"
DISPLAY=:99 timeout 20 ../player/flashplayerdebugger Test.swf
cp "$LOG" output.flash.txt
```

The fixture never quits (no `fscommand("quit")`), so `timeout` ends it with status 124. Traces are
already flushed to the log by then, so that exit status is expected, not a failure. `libGL` prints
two harmless `Failed to open VDPAU backend` lines on stderr; ignore them.

## 9. Confirm the toolchain against a fixture with known-good output

Before trusting a new trace, run one whose expected output was recorded from Flash years ago:

```bash
BASE=https://raw.githubusercontent.com/ruffle-rs/ruffle/master/tests/tests/swfs/avm2/add
curl -sSf -O "$BASE/test.swf"
curl -sSf -O "$BASE/output.txt"
DISPLAY=:99 timeout 20 ../player/flashplayerdebugger test.swf
cmp output.txt "$HOME/.macromedia/Flash_Player/Logs/flashlog.txt"    # must be silent
```

That fixture is 14,165 bytes / 1058 lines and came out byte-identical. Running the same SWF twice
also gives byte-identical logs.

## 10. Read the result

```
text 4: 20x10
  bounds 0: 2+5
  bounds 1: 7+5
  bounds 2: 12+5
  bounds 3: 17+5
  at 2: 0     at 7: 1     at 12: 2     at 17: 3     at 22: -1 ...
text 7: 35x10
  bounds 0..6: 2+5, 7+5, 12+5, 17+5, 22+5, 27+5, 32+5
text 1: 5x10
  bounds 0: 2+5
  at 2: 0     at 7: -1 ...
```

Against the committed `output.txt` (which is the patched build's output):

| | committed `output.txt` | real Flash Player 32 |
|---|---|---|
| `"سلام"` | `15x10` | `20x10` |
| bounds | 0:12+5, 1:7+5, 2:null, 3:2+5 | 0:2+5, 1:7+5, 2:12+5, 3:17+5 |
| `at` 2/7/12/17 | 3 / 1 / 0 / -1 | 0 / 1 / 2 / 3 |
| `"ab سلام"` | `30x10`, one null cell, bounds out of order | `35x10`, seven cells, logical order |
| `"A"` | `5x10`, 0:2+5, at 2 -> 0 | identical |

Flash lays out four unshaped isolated glyphs in logical order (index 0 at x=2, index 3 at x=17):
no joining, no lam-alef ligature, no RTL reorder, no merged cell, and `textWidth` is the plain sum
of the unshaped advances (4 x 5 = 20). The committed output is three shaped glyphs drawn right to
left (meem at 2, lam-alef at 7, seen at 12, alef null), total 15.

## Caveats

- Linux projector. Flash on Windows may differ and was not tested here (no Wine, no root, no 32-bit
  libraries). Ruffle's `test.toml` has a `platform` key for exactly this reason; this is the Linux
  reference, the platform whose device-font rendering Ruffle's freetype backend reproduces.
- Only the classic `TextField` device-font path was exercised. The embedded-font path
  (`embedFonts = true` with a `DefineFont`) was not.
- The patched build was not run here (no Rust toolchain, 1 CPU / 1 GB box). The comparison is
  against the branch's committed `output.txt`, which the patched build produced.
