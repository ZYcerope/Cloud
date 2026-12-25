# Performance engineering

## Performance policy

Cloud optimizes for low idle activity, stable interaction latency and bounded memory. A single high throughput number is not enough to establish that a desktop drive feels fast.

All values below are proposed release budgets, not measured results. The current 0.1.4 branch must pass the test matrix before a result is published.

## Proposed desktop budgets

| Metric | Proposed budget | Measurement |
|---|---:|---|
| Idle CPU after warm up | Median below 0.5%; p95 below 1% | Five minute sample with no filesystem changes |
| Idle memory | Below 180 MiB RSS target | Fresh launch after indexing settles |
| UI frame pacing | p95 frame interval at or below 16.7 ms | 60 Hz display, scroll and selection workload |
| Search responsiveness | p95 below 50 ms | 100,000 indexed entries on reference NVMe |
| Watcher update visibility | p95 below 300 ms | Local create, rename and save event |
| Chunk memory | At most one configured FastCDC chunk buffer | Stream 10 GiB test input |
| Retry queue | Bounded memory under prolonged server outage | Simulated unavailable server |

Budgets are goals for a named reference machine, not universal guarantees. A screenshot or a 60 fps video file proves recording cadence, not that the app rendered every frame at 60 fps. Frame pacing must be measured independently.

## Reference hardware

A reference baseline should include a recent mobile CPU with integrated graphics, 16 to 32 GiB RAM and an NVMe SSD. No discrete GPU should be required for file browsing, metadata work, hashing, encryption or previews.

Record the exact CPU, RAM configuration, storage, operating system, graphics backend, power mode and display refresh rate with every run. Also run an entry level machine and a large vault workload.

## Current resource limits

| Area | Bound | Purpose |
|---|---:|---|
| Watcher queue | 512 messages in desktop subscription | Prevent unbounded event backlog |
| Debounce | 250 ms | Coalesce bursty saves |
| Watcher batch | 2,048 changes | Fall back to reconciliation for large bursts |
| Catalog result snapshot | 2,000 rows | Limit UI snapshot size |
| Indexed entries | 1,000,000 | Fail safely instead of unbounded catalog growth |
| AEAD plaintext chunk | 8 MiB | Bound crypto memory |
| FastCDC minimum | 256 KiB | Default lower chunk boundary |
| FastCDC average | 1 MiB | Default average target |
| FastCDC maximum | 4 MiB | Bound chunk buffer |
| Thumbnail source | 32 MiB | Reject oversized image input |
| Thumbnail source dimensions | 4,096 px maximum side; 16 million pixels | Limit decoder work |
| Thumbnail target | 512 px | Keep local derivatives compact |
| Thumbnail cache | 256 MiB | Bound disk use |
| Scheduler batch | 1,000 journal entries | Bound dispatch work |
| Retry budget | 12 attempts, capped at 15 minutes | Avoid a hot retry loop |

## Idle behavior

- Use event driven monitoring during normal operation.
- Do not keep a polling loop active while the app is idle.
- Use a jittered reconciliation schedule and a full reconciliation after watcher restart, sleep/wake or overflow.
- Reconcile only metadata first. Rehash file content only when size, timestamps or a stronger file identity indicate a change.
- Pause non urgent thumbnails and deep hashing on battery saver or low power mode.
- Apply back pressure rather than accumulating work in memory.
- Do not wake the network stack when there are no due operations.

Syncthing's documentation is a useful reminder that periodic scans remain necessary even when a watcher is enabled. Cloud should tune the interval with large library tests rather than disable correctness checks.

## Required benchmark groups

1. Cold start, warm start and idle CPU/RSS.
2. Full scan and reconciliation at 1,000, 10,000, 100,000 and 1,000,000 files.
3. Search p50/p95 at each catalog size.
4. Watcher update delay and event burst coalescing.
5. Journal append, claim, retry recovery and queue back pressure.
6. FastCDC throughput and chunk size distribution across text, source code, archives, photos and video.
7. Reupload ratio after edits near the start, middle and end of large files.
8. BLAKE3 hashing and XChaCha20 Poly1305 throughput with bounded concurrency.
9. Thumbnail decode, cache hit ratio and peak RSS.
10. UI frame pacing while loading, searching, scrolling and changing sections.
11. Long running tests during sleep/wake cycles and simulated network outages.

## Benchmark hygiene

- Use identical input datasets and storage conditions.
- Separate cold and warm cache results.
- Report median, p95, p99, peak RSS and CPU time.
- Report total and changed bytes for sync reuse.
- Record the compiler, dependency lockfile hash and release flags.
- Never compare the app's local scan against another product's remote upload test.
- Keep raw JSONL output and the machine profile beside the summarized report.

## Release gate

A release that changes storage, the journal, cryptography, chunking or preview decoding must pass formatting, Clippy, unit tests and integration tests. Performance changes must include before and after results; no benchmark number is inferred from queue sizes or design limits.
