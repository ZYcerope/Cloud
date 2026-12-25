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

The visual language is inspired by familiar cloud-drive conventions, while the icon artwork is independently licensed from Tabler Icons under MIT.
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
- A real video thumbnail renderer is planned.
- This placeholder demonstrates the media smart collection.
EOF

cat > "$ROOT/Archives/release-notes.md" <<'EOF'
Release archive
Cloud 0.4.1 demo data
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
