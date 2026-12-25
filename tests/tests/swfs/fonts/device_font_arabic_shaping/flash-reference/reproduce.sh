#!/bin/bash
# Reproduce the Flash Player 32 reference trace for Ruffle's device_font_arabic_shaping fixture.
#
# Usage:  WORK=/some/empty/dir bash reproduce.sh
# Runs unprivileged. Needs: java (8-17), python3, curl, unzip, Xvfb, fontconfig (fc-cache).
# Downloads about 21 MB, writes only inside $WORK and $HOME.
set -euo pipefail

WORK="${WORK:-$HOME/flash-ref-repro}"
REPO=TurkishTM/rufur
BRANCH=fix/arabic-shaping-on-master
FX=tests/tests/swfs/fonts/device_font_arabic_shaping

mkdir -p "$WORK"
cd "$WORK"

echo "== 0. tool check"
for c in java python3 curl unzip Xvfb fc-cache; do
    command -v "$c" >/dev/null || { echo "MISSING: $c"; exit 1; }
done
java -version 2>&1 | head -1

echo "== 1. Adobe Flash Player 32 projector (64-bit Linux debug build; the release build writes no trace log)"
mkdir -p player
curl -sSL -o player/fp.tar.gz "https://fpdownload.macromedia.com/pub/flashplayer/updaters/32/flash_player_sa_linux_debug.x86_64.tar.gz"
tar xzf player/fp.tar.gz -C player
chmod +x player/flashplayerdebugger
ls -l player/flashplayerdebugger

echo "== 2. mm.cfg: enable the trace log (projector reads \$HOME/mm.cfg)"
cat > "$HOME/mm.cfg" <<'EOF'
TraceOutputFileEnable=1
ErrorReportingEnable=1
EOF
cat "$HOME/mm.cfg"

echo "== 3. asc.jar: the compiler Ruffle's own test runner uses (tools/asc/asc.jar in the repo)"
curl -sSL -o asc.jar "https://raw.githubusercontent.com/ruffle-rs/ruffle/master/tools/asc/asc.jar"
ls -l asc.jar

echo "== 4. playerglobal for Flash 32, unpacked to one .abc per package"
curl -sSL -o playerglobal32_0.swc "https://fpdownload.macromedia.com/get/flashplayer/updaters/32/playerglobal32_0.swc"
rm -rf pg && mkdir -p pg && ( cd pg && unzip -oq ../playerglobal32_0.swc )
cat > extract_all_abc.py <<'PY'
#!/usr/bin/env python3
"""Write every DoABC payload of a SWF to its own file (playerglobal.swc ships one per package)."""
import sys, struct, zlib, os

def body_of(path):
    data = open(path, 'rb').read()
    if data[0:3] == b'FWS':
        return data[8:]
    if data[0:3] == b'CWS':
        return zlib.decompress(data[8:])
    raise SystemExit('unsupported swf signature %r' % data[0:3])

def tags(body):
    nbits = body[0] >> 3
    i = (5 + nbits * 4 + 7) // 8 + 4          # skip RECT, frame rate, frame count
    while i + 2 <= len(body):
        code_len = struct.unpack('<H', body[i:i+2])[0]
        code, length = code_len >> 6, code_len & 0x3f
        i += 2
        if length == 0x3f:
            length = struct.unpack('<I', body[i:i+4])[0]
            i += 4
        yield code, body[i:i+length]
        i += length
        if code == 0:
            return

src, outdir = sys.argv[1], sys.argv[2]
os.makedirs(outdir, exist_ok=True)
n = 0
for code, payload in tags(body_of(src)):
    if code == 72:                             # DoABC
        abc = payload[4:]
    elif code == 82:                           # DoABC2 (flags, name, abc)
        p = 4
        while p < len(payload) and payload[p] != 0:
            p += 1
        abc = payload[p+1:]
    else:
        continue
    open(os.path.join(outdir, 'pkg%04d.abc' % n), 'wb').write(abc)
    n += 1
print('extracted %d abc files' % n)
PY
python3 extract_all_abc.py pg/library.swf pg/abc

echo "== 5. the fixture as it exists on $REPO $BRANCH"
mkdir -p fx
for f in Test.as test.toml output.txt test.swf TestArabic.ttf make_test_font.py; do
    curl -sSf -o "fx/$f" "https://raw.githubusercontent.com/$REPO/$BRANCH/$FX/$f"
    printf '  %-18s %s bytes\n' "$f" "$(stat -c%s "fx/$f")"
done

echo "== 6. register TestArabic.ttf with fontconfig, the way test.toml's [fonts.a] does for Ruffle"
mkdir -p "$HOME/.local/share/fonts"
cp fx/TestArabic.ttf "$HOME/.local/share/fonts/TestArabic.ttf"
fc-cache -f >/dev/null 2>&1
fc-match TestArabic

echo "== 7. compile Test.as with asc (same flags as Ruffle's Asc compiler: -AS3 -md, one -import per abc)"
cd fx
IMPORTS=()
for f in ../pg/abc/*.abc; do IMPORTS+=(-import "$f"); done
java -jar ../asc.jar -AS3 -md "${IMPORTS[@]}" -swf Test,200,120,24 Test.as
ls -l Test.swf

echo "== 8. run it in the real player under Xvfb and capture the trace log"
mkdir -p /tmp/.X11-unix 2>/dev/null || true
pkill -f "Xvfb :99" 2>/dev/null || true
Xvfb :99 -screen 0 1024x768x24 -nolisten tcp > /tmp/xvfb.log 2>&1 &
XPID=$!
sleep 3
LOG="$HOME/.macromedia/Flash_Player/Logs/flashlog.txt"
rm -f "$LOG"
DISPLAY=:99 timeout 20 ../player/flashplayerdebugger Test.swf > /tmp/fp.log 2>&1 || true
kill $XPID 2>/dev/null || true
wait $XPID 2>/dev/null || true
cp "$LOG" output.flash.txt
echo "-- trace follows --"
cat output.flash.txt

echo "== 9. compare with the committed output.txt"
diff -u output.txt output.flash.txt || true
