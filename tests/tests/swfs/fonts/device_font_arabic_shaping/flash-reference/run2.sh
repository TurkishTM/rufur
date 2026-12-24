#!/bin/bash
# Run a SWF in the real Flash Player 32 debug projector under Xvfb and capture its trace log.
# usage: run2.sh <swf> <out-log> [seconds]
set -u
FR=/downloads/flash-reference
SWF="$1"
OUT="$2"
SECS="${3:-30}"
LOG="$HOME/.macromedia/Flash_Player/Logs/flashlog.txt"
mkdir -p /tmp/.X11-unix
pkill -f "Xvfb :99" 2>/dev/null
sleep 1
Xvfb :99 -screen 0 1024x768x24 -nolisten tcp > /tmp/xvfb.log 2>&1 &
XPID=$!
sleep 3
rm -f "$LOG" "$OUT"
cd "$(dirname "$SWF")"
DISPLAY=:99 timeout "$SECS" "$FR/debug/flashplayerdebugger" "$(basename "$SWF")" > /tmp/fp_run.log 2>&1
RC=$?
kill $XPID 2>/dev/null; wait $XPID 2>/dev/null
echo "player exit=$RC (0=quit normally, 124=timed out)"
if [ -f "$LOG" ]; then cp "$LOG" "$OUT"; echo "trace log: $OUT ($(wc -l < "$OUT") lines)"; else echo "NO TRACE LOG"; fi
grep -v VDPAU /tmp/fp_run.log | head -10
