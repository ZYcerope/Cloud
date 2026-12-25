#!/usr/bin/env python3
"""Summarise JSONL benchmark records emitted by Cloud benchmark runners.

Expected fields per line: name, elapsed_ns, bytes, optional peak_rss_bytes.
This helper uses only the Python standard library.
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path


def load_records(path: Path) -> list[dict]:
    records: list[dict] = []
    with path.open("r", encoding="utf-8") as source:
        for line_number, line in enumerate(source, start=1):
            if not line.strip():
                continue
            try:
                record = json.loads(line)
            except json.JSONDecodeError as exc:
                raise ValueError(f"{path}:{line_number}: invalid JSON: {exc}") from exc
            if not isinstance(record, dict):
                raise ValueError(f"{path}:{line_number}: each record must be an object")
            if not {"name", "elapsed_ns", "bytes"} <= record.keys():
                raise ValueError(f"{path}:{line_number}: required fields are name, elapsed_ns, bytes")
            if record["elapsed_ns"] <= 0 or record["bytes"] < 0:
                raise ValueError(f"{path}:{line_number}: invalid elapsed_ns or bytes")
            records.append(record)
    return records


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, help="JSONL benchmark file")
    args = parser.parse_args()

    try:
        records = load_records(args.input)
    except (OSError, ValueError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    groups: dict[str, list[dict]] = defaultdict(list)
    for record in records:
        groups[str(record["name"])].append(record)

    print("| Benchmark | Runs | Median MiB/s | p95 ms | Peak RSS MiB |")
    print("|---|---:|---:|---:|---:|")
    for name, samples in sorted(groups.items()):
        throughput = [
            item["bytes"] / (item["elapsed_ns"] / 1_000_000_000) / (1024 * 1024)
            for item in samples
        ]
        elapsed_ms = sorted(item["elapsed_ns"] / 1_000_000 for item in samples)
        p95_index = min(len(elapsed_ms) - 1, int(0.95 * (len(elapsed_ms) - 1)))
        rss = [item.get("peak_rss_bytes", 0) for item in samples]
        peak_rss = max(rss, default=0) / (1024 * 1024)
        print(
            f"| {name} | {len(samples)} | {statistics.median(throughput):.2f} "
            f"| {elapsed_ms[p95_index]:.2f} | {peak_rss:.2f} |"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
