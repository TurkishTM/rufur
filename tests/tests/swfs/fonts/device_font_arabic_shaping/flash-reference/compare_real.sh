#!/bin/bash
set -u
FR=/downloads/flash-reference
D="$FR/real_fixture"
python3 - "$D/Test.swf" "$D/test_v41.swf" <<'PY'
import sys
d=bytearray(open(sys.argv[1],'rb').read()); print('orig swf version', d[3]); d[3]=41
open(sys.argv[2],'wb').write(bytes(d)); print('wrote', sys.argv[2], 'version 41')
PY
bash "$FR/run2.sh" "$D/test_v41.swf" "$D/output.flash.v41.txt" 20
echo "== v41 trace =="
cat "$D/output.flash.v41.txt" 2>/dev/null | head -20
echo
echo "== diff: Flash (v10 run) vs committed output.txt (from the patched build) =="
diff -u "$D/output.txt" "$D/output.flash.v10.txt" || true
