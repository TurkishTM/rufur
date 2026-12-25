#!/bin/bash
set -u
FR=/downloads/flash-reference
SRC="$1"        # directory holding Test.as
OUT="$2"        # output swf path
VER="${3:-10}"  # swf version to write in the header
cd "$SRC"
rm -f Test.swf Test.abc "$OUT"
IMPORTS=""
for f in $FR/pg/abc/*.abc; do IMPORTS="$IMPORTS -import $f"; done
java -jar $FR/asc.jar -AS3 -md $IMPORTS -swf Test,550,400,24 Test.as 2>&1 | head -20
if [ ! -f Test.swf ]; then echo "COMPILE FAILED"; exit 1; fi
python3 - "$SRC/Test.swf" "$OUT" "$VER" <<'PY'
import sys
src, dst, ver = sys.argv[1], sys.argv[2], int(sys.argv[3])
d = bytearray(open(src,'rb').read())
d[3] = ver
open(dst,'wb').write(bytes(d))
print('wrote %s (swf version %d, %d bytes)' % (dst, ver, len(d)))
PY
