# Performance engineering

## Performance contract

Cloud optimizes for stable latency, bounded memory and predictable throughput rather than a single synthetic maximum.

No claim that Cloud is faster than iCloud, Syncthing, Seafile or another file manager is made until equivalent workloads are measured on equivalent hardware.

## Current resource limits

| Area | Bound | Rationale |
|---|---:|---|
| Watcher MPSC channel | 512 messages in the desktop subscription | Prevent an unbounded event backlog |
| Debounce window | 250 ms | Coalesce bursty save/rename events |
| Watcher output batch | 2,048 changes | Convert large bursts into a full reconciliation |
| Catalog result snapshot | 2,000 rows | Bound metadata allocation and UI layout |
| Indexed vault entries | 1,000,000 | Fail safely rather than allow an unbounded catalog scan |
| AEAD plaintext chunk | 8 MiB | Bound per-chunk encryption buffers |\n| FastCDC average chunk | 1 MiB | Starting point for incremental transfer; tune with real datasets |\n| FastCDC maximum chunk | 4 MiB | Bound one content-defined chunk buffer |
| Thumbnail source file | 32 MiB | Reject large/untrusted image inputs |
| Thumbnail source dimensions | 4,096 px maximum side and 16 million pixels total | Reject unusually large images before full decode |
| Thumbnail target | 512 px maximum dimension | Keep preview derivatives compact |
| Thumbnail cache | 256 MiB | Prevent unbounded disk growth |
| Journal scheduler batch | 1,000 rows | Bound dispatch work per pass |
| Journal retry budget | 12 attempts, capped 15 minutes | Avoid permanent retry storms |

These are current implementation constants, not measured optimal values.

## Current design choices

| Choice | Rationale | Trade-off |
|---|---|---|
| Native filesystem watcher | Low-latency hints for local changes | Platform events can be coalesced, lost or ambiguous |
| Full scan on overflow | Restores correctness after lost native events | A scan can be expensive for a very large vault |
| SQLite WAL | Fast local queries while writes are appended to the WAL | Needs checkpoint/disk-space monitoring |
| Durable journal | Work survives UI/process restarts | Requires compaction and retention policy |
| Bounded MPSC queue | Backpressure protects memory | Producers wait when workers are saturated |
| 8 MiB independent AEAD chunks | Bounded crypto memory and retry granularity | Nonce/tag/manifest overhead and chunk-size tuning |
| FastCDC 2020 | Retains chunk boundaries around local insertions/deletions | Chunk-size parameters need dataset-specific benchmarking |\n| WebP thumbnails | Compact local derivatives | Encoding/decoding consumes CPU |
| Thin LTO | Release optimization without maximum link-time cost | Longer release builds |

## No invented benchmarks

There are no measured performance results for the new watcher, journal scheduler, AEAD or thumbnail pipeline yet. Benchmark results must record:
- CPU model, core count, RAM and OS;
- filesystem and drive model;
- dataset file count, size distribution and directory depth;
- cold/warm cache conditions;
- event-to-catalog latency and scan duration;
- journal append/claim/dispatch p50/p95;
- encrypted and decrypted MiB/s at 1/2/4 workers;
- thumbnail decode/encode latency and cache hit ratio;
- peak RSS and UI frame pacing;
- compiler, build profile and lockfile hash.

Do not compare a warm page-cache read against a cold physical read. Do not publish a single throughput figure without the dataset and environment.

## Required benchmark groups

1. Watcher latency and event-burst coalescing (1k / 10k / 100k events).
2. Overflow-triggered full reconciliation (1k / 10k / 100k files).
3. Full catalog scan and indexed search.
4. Journal append, claim, retry recovery and scheduler backpressure.
5. FastCDC chunking throughput and chunk-boundary stability on representative data.\n6. Sequential AEAD encrypt/decrypt throughput at bounded chunk size.
7. Streaming local import/read throughput.
8. Thumbnail processing across dimensions and input formats.
9. Memory stability during long-running watcher and transfer simulations.
10. UI frame pacing during indexing and event bursts.

## Release gates

A release that changes storage, journal, crypto or preview code should include before/after scan, query, dispatch, throughput, p95 latency and peak-memory measurements. Regressions must be investigated rather than hidden by changing the benchmark workload.
