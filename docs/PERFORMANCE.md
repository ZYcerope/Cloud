# Performance engineering

## Performance contract

Cloud optimizes for stable latency, bounded memory and predictable throughput rather than a single synthetic maximum.

No claim that Cloud is faster than iCloud, Windows Explorer or another file manager is made until equivalent workloads are measured on equivalent hardware.

## Current choices

| Choice | Rationale | Trade-off |
|---|---|---|
| Tokio async filesystem I/O | Keeps storage operations off the immediate UI update path | Async task overhead must be bounded |
| 1 MiB checksum buffer | Keeps whole-file hashing memory constant | May not be optimal for every storage device |
| 8 MiB initial transfer chunk | Tuning baseline for large transfers | Needs measurement across networks |
| 2,000-entry directory snapshot limit | Bounds metadata allocations and layout work per view | Large folders need paging/virtualization |
| Bounded MPSC queue | Backpressure protects memory | Producers wait when workers are saturated |
| Streaming import | Avoids loading complete files into memory | Throughput depends on storage and copy buffer |
| BLAKE3 | Fast integrity digest with streaming API | Digest is not encryption |
| Thin LTO | Release optimization without maximum link-time cost | Longer release builds |
| Single codegen unit | Enables whole-crate optimization | Slower compilation |

## Benchmark protocol

Run benchmarks on a named machine and record CPU model, core count, RAM, operating system, filesystem, drive model, file-set distribution, cache state, concurrency, chunk size, read/write throughput, p50/p95 latency, peak RSS, compiler version, build profile and lockfile hash.

Do not compare a warm page-cache read against a cold physical read. Do not publish a single throughput number without the dataset and environment.

## Required benchmark groups

1. Small-file enumeration (1k / 10k / 100k entries).
2. Directory rendering (100 / 1k / 2k visible items).
3. Sequential streamed import and read (1 GiB / 10 GiB test data).
4. Concurrent independent streams (1 / 2 / 4 / 8 workers).
5. Hash throughput for BLAKE3 versus baseline.
6. Memory stability under long-running transfers.
7. UI frame pacing during directory enumeration and background transfer.

## Memory budget

The transfer engine should use a bounded number of chunk buffers. A useful upper-bound estimate is:

`in_flight_chunks × chunk_size + hash_buffers + metadata_cache + runtime_overhead`

For example, four 8 MiB chunks reserve roughly 32 MiB before the rest of the process. Concurrency must be configured, not inferred from file count.

The desktop directory snapshot is capped at 2,000 metadata records. File contents are not read to render a list row. This limit is a first safety bound, not a substitute for a virtualized list when very large folders become a supported workload.

## Tooling

- Capture raw JSON Lines benchmark records.
- Run `python tools/benchmark_report.py results.jsonl` to produce a summary.
- Keep raw results with the commit SHA and machine notes.
- Profile before changing algorithms; optimize measured bottlenecks, not aesthetics.

## Release gates

A release that changes storage or transfer code should include before/after throughput, p95 latency and peak memory results. Regressions must be investigated rather than hidden by changing the benchmark workload.
