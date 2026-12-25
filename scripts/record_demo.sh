#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="$ROOT/docs/media"
DEMO_DIR="${RUNNER_TEMP:-/tmp}/cloud-demo-data"

mkdir -p "$OUTPUT_DIR" "$DEMO_DIR/vault/Projects" "$DEMO_DIR/vault/Notes"
rm -f "$OUTPUT_DIR/cloud-library.png" "$OUTPUT_DIR/cloud-recents.png" "$OUTPUT_DIR/cloud-favorites.png" "$OUTPUT_DIR/cloud-demo.mp4"

cat > "$DEMO_DIR/vault/Read me.md" <<'EOF'
# Welcome to Cloud

A quiet place for your files.

This demo uses sample content only.
EOF

cat > "$DEMO_DIR/vault/Projects/Launch plan.md" <<'EOF'
# Launch plan

- Product design
- Desktop experience
- Reliability and testing
EOF

cat > "$DEMO_DIR/vault/Notes/Meeting notes.txt" <<'EOF'
Product review
- Keep the library simple
- Preserve every revision
- Make sync status explicit
EOF

cat > "$DEMO_DIR/vault/Projects/Release checklist.txt" <<'EOF'
Build
Test
Review
Release
EOF

printf 'name,category,status\nCloud,Desktop,Preview\n' > "$DEMO_DIR/vault/Notes/Library.csv"

export CLOUD_VAULT_DIR="$DEMO_DIR/vault"
export CLOUD_INDEX_DB="$DEMO_DIR/catalog.sqlite3"
export CLOUD_ASSET_DIR="$ROOT/assets/icons"
export DISPLAY=:99
export WGPU_BACKEND=gl
export LIBGL_ALWAYS_SOFTWARE=1

Xvfb :99 -screen 0 1360x860x24 -nolisten tcp > "$DEMO_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
APP_PID=""
cleanup() {
  if [[ -n "$APP_PID" ]] && kill -0 "$APP_PID" 2>/dev/null; then
    kill "$APP_PID" || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  if kill -0 "$XVFB_PID" 2>/dev/null; then
    kill "$XVFB_PID" || true
    wait "$XVFB_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

sleep 2
"$ROOT/target/release/cloud-desktop" > "$DEMO_DIR/desktop.log" 2>&1 &
APP_PID=$!

WINDOW_ID=""
for attempt in $(seq 1 60); do
  WINDOW_ID="$(xdotool search --onlyvisible --name 'Cloud' 2>/dev/null | head -n 1 || true)"
  if [[ -n "$WINDOW_ID" ]]; then
    break
  fi
  if ! kill -0 "$APP_PID" 2>/dev/null; then
    cat "$DEMO_DIR/desktop.log"
    exit 1
  fi
  sleep 1
done

if [[ -z "$WINDOW_ID" ]]; then
  cat "$DEMO_DIR/desktop.log"
  echo "The Cloud desktop window did not appear."
  exit 1
fi

sleep 5

# Seed realistic, non-sensitive preview data through the same SQLite catalog the app reads.
python3 - "$DEMO_DIR/catalog.sqlite3" <<'PY'
import sqlite3
import sys
import time

connection = sqlite3.connect(sys.argv[1], timeout=10)
now = int(time.time() * 1000)
connection.execute(
    "UPDATE files SET starred = 1 WHERE relative_path = ?",
    ("Read me.md",),
)
connection.execute(
    "UPDATE files SET last_activity_unix_ms = ? WHERE relative_path IN (?, ?)",
    (now, "Read me.md", "Projects/Launch plan.md"),
)
connection.commit()
connection.close()
PY

xdotool windowactivate --sync "$WINDOW_ID"
ffmpeg -y -loglevel error -f x11grab -framerate 1 -video_size 1360x860 -i :99.0 -frames:v 1 "$OUTPUT_DIR/cloud-library.png"

# Capture the built in Recents and Favorites views from the live application.
xdotool mousemove --sync 86 154 click 1 || true
sleep 2
ffmpeg -y -loglevel error -f x11grab -framerate 1 -video_size 1360x860 -i :99.0 -frames:v 1 "$OUTPUT_DIR/cloud-recents.png"

xdotool mousemove --sync 86 190 click 1 || true
sleep 2
ffmpeg -y -loglevel error -f x11grab -framerate 1 -video_size 1360x860 -i :99.0 -frames:v 1 "$OUTPUT_DIR/cloud-favorites.png"

# Return to All Files and record real navigation at 60 fps.
xdotool mousemove --sync 86 120 click 1 || true
sleep 1
ffmpeg -y -loglevel error -f x11grab -framerate 60 -video_size 1360x860 -i :99.0 -t 15 \
  -an -c:v libx264 -preset veryfast -crf 22 -pix_fmt yuv420p -r 60 -movflags +faststart \
  "$OUTPUT_DIR/cloud-demo.mp4" &
RECORD_PID=$!

sleep 1
xdotool mousemove --sync 86 154 click 1 || true
sleep 2
xdotool mousemove --sync 86 190 click 1 || true
sleep 2
xdotool mousemove --sync 86 120 click 1 || true
sleep 2
xdotool mousemove --sync 690 260
sleep 2
xdotool mousemove --sync 1040 315
sleep 2
xdotool mousemove --sync 520 420
wait "$RECORD_PID"

FPS="$(ffprobe -v error -select_streams v:0 -show_entries stream=avg_frame_rate -of csv=p=0 "$OUTPUT_DIR/cloud-demo.mp4")"
FRAME_COUNT="$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames -of csv=p=0 "$OUTPUT_DIR/cloud-demo.mp4")"
if [[ "$FPS" != "60/1" ]]; then
  echo "Expected a 60 fps recording, received $FPS."
  exit 1
fi
if [[ ! "$FRAME_COUNT" =~ ^[0-9]+$ ]] || (( FRAME_COUNT < 600 )); then
  echo "The recording contains too few frames: $FRAME_COUNT."
  exit 1
fi

test -s "$OUTPUT_DIR/cloud-library.png"
test -s "$OUTPUT_DIR/cloud-recents.png"
test -s "$OUTPUT_DIR/cloud-favorites.png"
test -s "$OUTPUT_DIR/cloud-demo.mp4"
