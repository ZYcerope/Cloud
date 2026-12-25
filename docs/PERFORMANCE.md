# Performance engineering

## Performance contract

Cloud optimizes for stable latency, bounded memory and predictable throughput rather than a single synthetic maximum.

No claim that Cloud is faster than iCloud, Windows Explorer or another file manager is made until equivalent workloads are measured on equivalent hardware.

## Current choices

| Choice | Rationale | Trade-off |
|---|---|---|
| Tokio async I/O | Non-blocking file and network operations | Async task overhead must be bounded |
| 1 MiB checksum buffer | Keeps whole-file hashing memory constant | May not be optimal for every storage device |
| 8 MiB initial chunk | Tuning baseline for large transfers | Needs measurement across networks |
| Bounded MPSC queue | Backpressure protects memory | Producers wait when workers are saturated |
| BLAKE3 | Fast integrity digest with streaming API | Digest is not encryption |
| Thin LTO | Release optimization without maximum link-time cost | Longer release builds |
| Single codegen unit | Enables whole-crate optimization | Slower compilation |

## Benchmark protocol

Run benchmarks on a named machine and record CPU model, core count, RAM, operating system, filesystem, drive model, file-set distribution, cache state, concurrency, chunk size, read/write throughput, p50/p95 latency, peak RSS, compiler version, build profile and lockfile hash.

Do not compare a warm page-cache read against a cold physical read. Do not publish a single throughput number without the dataset and environment.

## Required benchmark groups

1. Small-file enumeration (1k / 10k / 100k entries).
2. Sequential read and write (1 GiB / 10 GiB test data).
3. Concurrent independent streams (1 / 2 / 4 / 8 workers).
4. Hash throughput for BLAKE3 versus baseline.
5. Memory stability under long-running transfers.
6. UI frame pacing during indexing and background transfer.

## Memory budget

The transfer engine should use a bounded number of chunk buffers. A useful upper-bound estimate is:

`in_flight_chunks × chunk_size + hash_buffers + metadata_cache + runtime_overhead`

For example, four 8 MiB chunks reserve roughly 32 MiB before the rest of the process. Concurrency must be configured, not inferred from file count.

## Tooling

- Capture raw JSON Lines benchmark records.
- Run `python tools/benchmark_report.py results.jsonl` to produce a summary.
- Keep raw results with the commit SHA and machine notes.
- Profile before changing algorithms; optimize measured bottlenecks, not aesthetics.

## Release gates

A release that changes storage or transfer code should include before/after throughput, p95 latency and peak memory results. Regressions must be investigated rather than hidden by changing the benchmark workload.
