#!/usr/bin/env bash
set -euo pipefail

ROOT="${1:-demo-vault}"
mkdir -p "$ROOT/Projects/Cloud" "$ROOT/Photos/Trips" "$ROOT/Documents" "$ROOT/Media" "$ROOT/Archives"

cat > "$ROOT/Projects/Cloud/README.md" <<'EOF'
# Cloud workspace

Cloud is a local-first drive built with Rust.

## Library notes
- Smart collections group images, documents and media.
- Duplicate detection compares exact file content with BLAKE3.
- Local version snapshots can be restored without a remote account.

This file is a deterministic demo fixture for the Cloud desktop capture workflow.
EOF

cat > "$ROOT/Projects/Cloud/design-notes.md" <<'EOF'
# Design notes

The Cloud desktop uses a white surface, blue gradients, restrained dividers and system typography.

The visual language uses the original Cloud Color SVG icon family introduced in Cloud 0.4.3.
EOF

cat > "$ROOT/Projects/Cloud/duplicate-source.txt" <<'EOF'
Cloud sample payload used to demonstrate exact duplicate detection.
EOF
cp "$ROOT/Projects/Cloud/duplicate-source.txt" "$ROOT/Documents/duplicate-copy.txt"

cat > "$ROOT/Documents/quarterly-report.txt" <<'EOF'
Quarterly report
================

This is a text preview sample. Cloud displays a bounded UTF-8 preview and never executes local HTML or scripts.

Storage: local
Sync: not connected
Snapshots: manual
EOF

cat > "$ROOT/Documents/inventory.csv" <<'EOF'
name,category,status
Cloud workspace,project,active
Smart collections,feature,ready
Local snapshots,feature,ready
EOF

cat > "$ROOT/Media/clip-notes.md" <<'EOF'
Media library demo
This folder includes a short generated MP4 clip and notes for the media collection.
EOF

# Generate a deterministic raster landscape so the Photos collection exercises
# the same thumbnail path used by real user images.
python3 - "$ROOT/Photos/Trips/landscape.png" <<'PY'
import sys
from PIL import Image, ImageDraw

width, height = 1600, 900
image = Image.new("RGB", (width, height))
pixels = image.load()
for y in range(height):
    t = y / max(1, height - 1)
    top = (205, 235, 252)
    bottom = (246, 250, 255)
    rgb = tuple(round(a + (b - a) * t) for a, b in zip(top, bottom))
    for x in range(width):
        pixels[x, y] = rgb

draw = ImageDraw.Draw(image)
draw.ellipse((1190, 95, 1360, 265), fill=(255, 239, 174))
draw.polygon([(0, 610), (260, 350), (520, 600), (790, 245), (1120, 610), (1390, 385), (1600, 590), (1600, 900), (0, 900)], fill=(166, 211, 242))
draw.polygon([(0, 690), (340, 465), (650, 700), (1030, 390), (1320, 690), (1510, 540), (1600, 620), (1600, 900), (0, 900)], fill=(53, 127, 190))
draw.polygon([(0, 785), (380, 680), (760, 800), (1190, 700), (1600, 780), (1600, 900), (0, 900)], fill=(225, 241, 252))
image.save(sys.argv[1], format="PNG", optimize=True)
PY

# A short deterministic clip gives the Media collection a real video asset.
ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "testsrc2=size=640x360:rate=12" -t 5 \
  -an -c:v libx264 -preset ultrafast -crf 28 -pix_fmt yuv420p \
  "$ROOT/Media/cloud-demo-clip.mp4"

cat > "$ROOT/Archives/release-notes.md" <<'EOF'
Release archive
Cloud 0.4.3 demo data
EOF

cat > "$ROOT/Photos/Trips/landscape.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="900" viewBox="0 0 1600 900">
 <defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="#D9F1FF"/><stop offset="1" stop-color="#FFFFFF"/></linearGradient><linearGradient id="hill" x2="1"><stop stop-color="#77B9E8"/><stop offset="1" stop-color="#2F78C9"/></linearGradient></defs>
 <rect width="1600" height="900" fill="url(#sky)"/>
 <circle cx="1250" cy="180" r="92" fill="#FFFFFF" opacity=".8"/>
 <path d="M0 600 280 360 520 590 780 250 1120 610 1370 390 1600 590V900H0Z" fill="#A7D6F7"/>
 <path d="M0 690 350 470 650 700 1020 390 1320 700 1500 540 1600 610V900H0Z" fill="url(#hill)"/>
 <path d="M0 790Q360 650 710 790T1600 760V900H0Z" fill="#E7F4FF"/>
</svg>
EOF
echo "Seeded demo vault at $ROOT"
