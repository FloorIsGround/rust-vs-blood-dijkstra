# All-Out Pure-Rust Benchmark Results

All traced measurements use the exact single-query protocol from [README.md](README.md) (`queries = 1`, `trace = 1`, $1$ warm-up followed by $21$ alternating trials per language inside `bwrap --unshare-all --clearenv` pinned to logical CPU $3$ via `taskset -c 3`), executed via `nix develop --command just bench <scene>` on:

- **CPU:** AMD Ryzen 9 5900X (Zen 3, x86-64, single logical CPU `3`)
- **Operating system:** NixOS Linux `7.4.0` x86-64
- **Compilers:** `rustc 1.100.1` (`--edition=2021 --target x86_64-unknown-linux-musl -C opt-level=3 -C target-cpu=native -C codegen-units=1 -C lto=fat -C panic=abort`) and `blood 0.0.22` (`blood build --release --opt 3`)
- **Verification:** All three routes passed SciPy verification for shortest distance, returned path, predecessor tree, exact lexicographic `(distance, vertex)` settlement order, and monotonic timestamps. The multi-query `trace = 0` path was also verified against the first $250$ queries of `london-routing/data/reference-mm.txt` ($66.36\text{ ms}$ total, $0.265\text{ ms/query}$).

## Traced Single-Query Results (All Three Routes)

| Route | Distance | Settled | Rust median | Blood median | Rust vs Blood |
|---|---:|---:|---:|---:|---:|
| Priory Road → Trafalgar Square | 7,036,472 mm | 9,264 | **0.199 ms** (0.197–0.205 ms) | 0.475 ms (0.471–0.544 ms) | $2.39\times$ faster |
| Studholme Street → St Paul's | 5,876,404 mm | 7,428 | **0.157 ms** (0.156–0.158 ms) | 0.363 ms (0.360–0.431 ms) | $2.31\times$ faster |
| Richmond Road → Westminster Bridge | 8,969,757 mm | 16,298 | **0.341 ms** (0.337–0.351 ms) | 0.839 ms (0.825–0.924 ms) | $2.46\times$ faster |

## Progression on `Richmond Road → Westminster Bridge`

| Version | Rust median | Blood median |
|---|---:|---:|
| Baseline `main` (`c388f9e`) | 1.312 ms | 0.832 ms |
| Incremental 4-optimization branch (`perf/rust-optimizations` best) | 0.553 ms | 0.845 ms |
| **All-out pure Rust (`perf/rust-idiomatic-all-out`)** | **0.341 ms** | **0.839 ms** |

## Summary of Design Changes

1. **Two-level 64-byte-aligned circular ring bucket queue (`RingBucketQueue`):** $512$ coarse buckets of width $2^{11}\text{ mm}$ ($2{,}048\text{ mm}$) with $16$ inline `u64` slots per bucket ($2$ aligned cache lines per bucket, $64\text{ KiB}$ total slab, lazy overflow fallback). $99.7\%$ of pushes append to a future bucket in $O(1)$ with zero comparisons; the active bucket stays inline on the stack in descending order with branchless sorting networks for $l \in \{2, 3, 4\}$, making pops a single decrement and indexed load.
2. **Reverse Cuthill-McKee (RCM) vertex reordering + 24-byte `InlineNode2` layout:** 2-sweep pseudo-peripheral BFS + RCM reordering at load time packs geographically adjacent intersections into contiguous cache lines, while inlining `cost`, `prev`, `orig`, and the first two outgoing edges directly in each vertex record eliminates `ptr` lookups and covers $73.6\%$ of intersections without touching `extra_edges`.
3. **Compact 8-byte non-temporal trace events + deferred `rdtsc` conversion:** Packs `(prev: u16, u: u16, tick_low: u32)` into one `u64`, writes via `_mm_stream_si64` to avoid polluting L1/L2 cache, and converts ticks to nanoseconds after stopping the timer.
4. **Upfront validation, monomorphization, and release compiler flags:** Validates graph bounds once at load time to eliminate inner-loop bounds checks, skips `v == prev[u]` ($34.4\%$ of edge scans) and the initial `src` heap round-trip, monomorphizes `TRACE`, `ALL_NONEMPTY`, and `FIXED_SHIFT`, and builds with `-C target-cpu=native -C codegen-units=1 -C lto=fat -C panic=abort`.
