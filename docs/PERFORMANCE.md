# Performance engineering

## Performance contract

Cloud optimizes for stable latency, bounded memory and predictable throughput rather than a single synthetic maximum.

No comparative speed claim is made until equivalent workloads are measured on equivalent hardware.

## Current choices

| Choice | Rationale | Trade-off |
|---|---|---|
| Iced Tokio executor + async file operations | Runs Tokio filesystem, timers and blocking workers in the runtime expected by app tasks | Runtime feature must stay enabled in the Iced dependency |
| SQLite WAL | Allows readers while writes are appended to the WAL | Requires checkpoint policy and disk-space monitoring |
| Indexed parent/name lookup | Fast folder views and name search without reading file bodies | Full-text and locale-aware search may need a dedicated index later |
| 250-entry keyset pages | Bounds metadata allocations and visible UI work | Virtualized row reuse remains a future improvement |
| Blocking worker for scans/SQLite | Avoids blocking the Iced update loop | Worker scheduling and cancellation must be measured |
| 1 MiB checksum buffer | Keeps whole-file hashing memory constant | May not be optimal for every storage device |
| 8 MiB initial transfer chunk | Tuning baseline for future remote transfers | Needs measurement across networks |
| Bounded MPSC queue | Backpressure protects memory | Producers wait when workers are saturated |
| Streaming import | Avoids loading complete files into memory and installs with no-clobber semantics | Throughput depends on storage and copy buffer; hard-link/rename semantics vary by filesystem |
| Temporary-file commit | Stages in the destination directory, syncs file contents and persists only after completion | No-clobber does not guarantee atomicity on every platform; interruption may leave an orphan temporary link |
| Explicit atomic replacement | Kept separate from import APIs so intentional replacement is visible at call sites | Callers must choose replacement semantics deliberately |
| BLAKE3 | Fast integrity digest with streaming API | Digest is not encryption |
| Thin LTO | Release optimization without maximum link-time cost | Longer release builds |

## Catalog behavior

The catalog stores names, paths, timestamps, sizes, flags and stable IDs only. It never stores file contents. An explicit full scan walks the vault and commits a new metadata generation in one SQLite transaction. Navigation, search, Favorites and Recents query the metadata database without re-reading file bodies. Startup opens the last committed catalog snapshot without forcing a full disk walk. Explicit Refresh runs reconciliation on a separate SQLite connection, so ordinary catalog reads keep using the prior WAL snapshot while the scan is in progress. File imports, folder creation, rename, trash and restore operations update only affected catalog paths. Folder restores re-index only the restored subtree. File/folder/byte statistics are maintained by SQLite triggers, so displaying storage totals is a constant-time row read rather than a full-table aggregate.

Startup opens the last committed snapshot, then schedules a delayed reconciliation on a blocking worker after the first view has rendered. Explicit Refresh can request another reconciliation. Filesystem watcher-based reconciliation is not included yet; changes made outside the application are picked up by the startup scan or a manual refresh. Search input is debounced and older asynchronous results are discarded when a newer view request supersedes them.

Smart collections are SQL-filtered views over indexed file names and do not read file bodies. Duplicate detection is on-demand: it groups by file size, fetches candidates in batches of 96 and streams uncached bytes through one reusable 1 MiB buffer. Verified BLAKE3 digests are stored in a local hash-cache table keyed by relative path, byte size and nanosecond modification time. SQLite triggers invalidate rows when an indexed path or file metadata changes, and deletion removes the associated digest. Every duplicate run marks only files whose current size and modification time were checked; final groups are selected from that run's scan generation so stale cache rows do not leak into results. Opening the Duplicates section does not start hashing. A user-triggered scan runs in a blocking worker, and the last result is filtered locally while searching. Catalog pages contain at most 250 rows and subsequent pages are fetched only when explicitly requested. Text preview reads at most 8 KiB for the detail panel, while the storage layer enforces a 32 KiB hard cap. Raster thumbnails support JPEG, PNG, WebP, GIF and BMP, reject source files above 32 MiB or 20 megapixels, cap the decoder allocation budget and keep at most 256 cached thumbnails, each no larger than 512 KiB. Local version snapshots are explicit copies and consume disk space; per-file retention is capped at 25 snapshots in this milestone.

## Proposed acceptance thresholds

The following are **engineering targets**, not measured claims about the current release. Before publication, record the exact CPU, memory, filesystem, OS, dataset seed and cache state.

| Workload | Proposed target | Required measurement |
|---|---:|---|
| Warm catalog page (250 rows, 100k entries) | p95 ≤ 200 ms | SQL + mapping + UI task dispatch |
| Indexed filename search (100k entries) | p95 ≤ 300 ms | Cold and warm query latency |
| Startup from committed catalog (100k entries) | UI-ready p95 ≤ 1.5 s | Exclude the later background reconciliation |
| Streamed 1 GiB import | Additional peak RSS ≤ 64 MiB per worker | Measure process RSS over baseline |
| Hash one large file | Memory independent of file size | Report buffer size and maximum RSS |
| Duplicate scan | Candidate metadata bounded to 96 rows per batch | Include cold and warm digest-cache runs |
| Background reconciliation | No unbounded task or row allocation | Record peak RSS, queue depth and UI frame pacing |
| Failed no-clobber install | Existing destination remains byte-for-byte unchanged | Include concurrent writers and destination races |

A target is not considered achieved from one run. Use at least five measured runs after one warm-up, report median and p95, preserve raw JSON Lines, and investigate outliers rather than deleting them. If reference hardware cannot meet a target, publish the measured result and revise the target through a documented decision.

## Benchmark protocol

Run benchmarks on a named machine and record CPU model, core count, RAM, operating system, filesystem, drive model, file-set distribution, cache state, concurrency, chunk size, read/write throughput, scan duration, query p50/p95 latency, peak RSS, compiler version, build profile and lockfile hash.

Do not compare a warm page-cache read against a cold physical read. Do not publish a single throughput number without the dataset and environment.

## Required benchmark groups

1. Small-file enumeration (1k / 10k / 100k entries).
2. Full catalog scan (1k / 10k / 100k entries), including concurrent read latency during reconciliation.
3. Search query latency with different vault sizes.
4. Directory rendering (100 / 1k / 2k visible items).
5. Sequential streamed import and read (1 GiB / 10 GiB test data).
6. Concurrent independent streams (1 / 2 / 4 / 8 workers).
7. Hash throughput for BLAKE3 versus baseline.
8. Memory stability under long-running transfers.
9. UI frame pacing during indexing and background transfer.
10. Duplicate scan duration by candidate count and size distribution.
11. Snapshot copy/restore latency and disk-space overhead.
12. Thumbnail generation latency, decoder memory and cache hit ratio.

## Memory budget

The transfer engine should use a bounded number of chunk buffers. A useful upper-bound estimate is:

`in_flight_chunks × chunk_size + hash_buffers + metadata_cache + runtime_overhead`

For example, four 8 MiB chunks reserve roughly 32 MiB before the rest of the process. Concurrency must be configured, not inferred from file count.

The catalog caps each keyset page at 250 rows and configures a modest SQLite page cache. Duplicate hashing retains one 1 MiB I/O buffer and at most 96 candidate metadata records at a time; verified digest strings are persisted in SQLite instead of rebuilding a whole-vault in-memory map. The vault file contents are not loaded to paint a list row. A cap is a safety bound, not a substitute for virtualized rendering when very large folders become a supported workload.

## Tooling

- The headless UI capture keeps one lossless 4K PNG. Short walkthroughs are captured as 800×450 PNG frame sequences at 3 fps and encoded with one shared 128-color Pillow palette; this avoids the expensive software-rendered FFmpeg palette filter graph.
- Every frame-capture command has a hard timeout and minimum-frame check. The workflow verifies PNG dimensions, visible image detail, GIF dimensions/frame metadata and non-empty output before publication.
- The capture job has a 20-minute overall limit; per-command timeouts are shorter so a stuck encoder cannot occupy a runner for the full job.
- Capture raw JSON Lines benchmark records.
- Run `python tools/benchmark_report.py results.jsonl` to produce a summary.
- Keep raw results with the commit SHA and machine notes.
- Profile before changing algorithms; optimize measured bottlenecks, not aesthetics.

## Release gates

A release that changes catalog or storage code should include scan duration, query latency, import throughput and peak memory measurements. Regressions must be investigated rather than hidden by changing the benchmark workload.
