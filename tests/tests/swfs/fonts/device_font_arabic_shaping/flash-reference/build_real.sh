#!/bin/bash
set -u
FR=/downloads/flash-reference
D="$FR/real_fixture"
FONTDIR="$HOME/.local/share/fonts"
mkdir -p "$FONTDIR"
cp "$D/TestArabic.ttf" "$FONTDIR/TestArabic.ttf"
fc-cache -f "$FONTDIR" > /dev/null 2>&1
echo "== fc-match TestArabic =="
fc-match "TestArabic"
fc-list | grep -i TestArabic | head -3
echo "== compile =="
cd "$D"
rm -f Test.swf Test.abc
IMPORTS=""
for f in $FR/pg/abc/*.abc; do IMPORTS="$IMPORTS -import $f"; done
java -jar $FR/asc.jar -AS3 -md $IMPORTS -swf Test,200,120,24 Test.as 2>&1 | head -20
ls -l Test.swf 2>/dev/null || echo "COMPILE FAILED"
