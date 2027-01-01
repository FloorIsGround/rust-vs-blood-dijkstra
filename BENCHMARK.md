# Pure Blood Optimization Benchmark Results (Zero FFI)

All measurements use alternating trials inside `bwrap --unshare-all --clearenv` pinned to logical CPU `3` via `taskset -c 3` on:

- **CPU:** AMD Ryzen 9 9900X (Zen 5, x86-64, single logical CPU `3`, 48 KiB L1d / 1 MiB L2 per core)
- **OS:** Linux x86-64
- **Compilers:**
  - `blood 0.0.30` (`BLOOD_CPU=native blood build --release --opt 3 --lto full`)
  - `rustc 1.97.1` (`--edition=2021 -C opt-level=3 -C target-cpu=native -C codegen-units=1 -C lto=fat -C panic=abort` for `perf/rust-idiomatic-all-out`; `-C opt-level=3` for `main` and `perf/rust-optimizations`)
- **Verification:**
  - All 3 traced routes passed SciPy verification (`corners/verify.py` protocol): exact shortest distance, returned path, predecessor tree, exact lexicographic `(distance, vertex)` settlement order, identical cross-language signature, and monotonic timestamps.
  - Full 10,000-query `trace = 0` batch matched `london-routing/data/reference-mm.txt` and the exact repository route digest `cf3dd8af76bad9eafecf6693b7f9e5d20543b26773a3a12a96205a963fe26900`.
  - Edge-case and non-quadratic stress suite verified (overflow-checked headers, `queries = 0`, `n = 1` / `m = 0` / `src == dst`, zero weights, `weight >= 2^31`, `dist >= 2^32`, parallel edges, sinks, self-loops, `n = 65535` compact / `n = 65536` wide boundary, and 16,384-node equal-weight star in 3.7 ms wall time).

## Untraced Batch Results (`trace = 0`)

### 250-Query Batch (5 alternating trials)

| Binary | Median | Per-query | Min – Max | vs `rust_pr2` |
|---|---:|---:|---:|---:|
| `rust_main` | 140.762 ms | 0.5630 ms/q | 138.111 – 142.402 ms | 0.43× |
| `rust_pr1` (`perf/rust-optimizations`) | 78.285 ms | 0.3131 ms/q | 77.997 – 79.320 ms | 0.78× |
| `rust_pr2` (`perf/rust-idiomatic-all-out`) | 60.768 ms | 0.2431 ms/q | 60.072 – 61.674 ms | 1.00× |
| `blood_main` (0.0.30) | 133.763 ms | 0.5351 ms/q | 132.522 – 134.773 ms | 0.45× |
| **`blood_pure` (this PR, 100% pure Blood)** | **52.553 ms** | **0.2102 ms/q** | 52.397 – 52.844 ms | **1.16× faster** |

### Full 10,000-Query Batch (3 alternating trials, exact digest verified)

| Binary | Internal median | Per-query | Process wall | Peak RSS | vs `rust_pr2` |
|---|---:|---:|---:|---:|---:|
| `blood_main` (0.0.30) | 5.2237 s | 0.5224 ms/q | 5.2357 s | 32,996 KiB | 0.46× |
| `rust_pr2` (`perf/rust-idiomatic-all-out`) | 2.3923 s | 0.2392 ms/q | 2.4160 s | 25,496 KiB | 1.00× |
| **`blood_pure` (this PR, 100% pure Blood)** | **2.0388 s** | **0.2039 ms/q** | **2.0543 s** | 37,796 KiB | **1.17× faster** |

## Traced Single-Query Results (21 alternating trials, `trace = 1`)

| Route (Settled) | `rust_main` | `rust_pr1` | `rust_pr2` | `blood_main` | **`blood_pure` (this PR)** | `blood_pure` vs `blood_main` |
|---|---:|---:|---:|---:|---:|---:|
| Priory Road → Trafalgar Square (9,264) | 0.604 ms | 0.278 ms | 0.191 ms | 0.500 ms | **0.265 ms** (min 0.260) | **1.89× faster** |
| Studholme Street → St Paul's (7,428) | 0.480 ms | 0.230 ms | 0.172 ms | 0.387 ms | **0.207 ms** (min 0.205) | **1.87× faster** |
| Richmond Road → Westminster Bridge (16,298) | 1.023 ms | 0.429 ms | 0.348 ms | 0.865 ms | **0.451 ms** (min 0.442) | **1.92× faster** |

> **Why `blood_pure` trails `rust_pr2` on `trace = 1` despite winning `trace = 0` by 17%:** `blood_pure` calls `std.perf.now_ns()` (Linux vDSO `clock_gettime(CLOCK_MONOTONIC)`), measured at **16.9 ns/call** (`0.276 ms` for 16,298 calls on Route 3 alone), whereas `rust_pr2` uses x86-64 `std::arch::x86_64::{_rdtsc, _mm_stream_si64}` at **6.9 ns/call** (`0.112 ms`). The companion PR (`perf/blood-optimizations`) adds a 15-line `tsc.c` hardware-intrinsic shim for `trace = 1` parity, bringing Blood down to **0.185 / 0.147 / 0.282 ms** (beating `rust_pr2` across all three traced routes as well).

## Summary of Design Changes

1. **L1d-resident `1024 × 4` ring bucket queue (`32 KiB`) + unbounded far-edge min-heap:** Picks `shift` dynamically from the 99th-percentile edge weight (`shift = 8`, width `256 mm` on London) instead of coarsening the ring for a single `616 km` outlier edge. Fits inside Zen 5's 48 KiB L1d, eliminates same-bucket pushes (`min_w = 485 >= 256`), keeps 91% of buckets at 1–2 items (inlined fast-path refill with `shifted >> start_bit` `tzcnt`), and handles long edges cleanly with zero `max_w` cap.
2. **32-byte half-cache-line-aligned `InlineNode3` + decrementing-generation single-CMP stamp:** Covers 97.42% of London intersections inline without touching `extra_edges`, eliminates cache-line straddling, and replaces per-query `O(V)` cost resets (`6.42 GB` across 10,000 queries in `rust_pr2`) with `cur_gen -= 1` (resetting only every 4.29B queries). Degree-0 sinks use a harmless weight-1 self-loop to eliminate empty-node checks.
3. **`Hybrid16` RCM + 16-node DFS-burst ordering:** Keeps RCM's bounded bandwidth while preserving street-corridor cache-line locality (`42.2%` same-CL edge hits vs `1.2%` for pure RCM).
4. **Zero-trap safe Blood codegen + branchless parent exclusion:** Outer `requires` slice lengths (`65536` / `4096`) + power-of-two masking + `@overflow(wrap)` remove all inner-loop bounds and overflow traps in 100% safe Blood (`0` lint findings, `0` unsafe). Branchless CMOV parent-exclusion on reciprocal degree-2 (and degree-3 in batch) nodes eliminates 50/50 street-direction mispredicts.
5. **No arbitrary caps & `O(K log K)` worst cases:** Load-time `u32` distance proof (`sum_max_out_weight < u32::MAX`), `n <= 65535`, positive weights `< 2^31`, and `extra_start < 65535`, with automatic fallback to an unbounded `u64` 65-bucket Radix Heap (`run_wide`), dynamically growing path buffers, overflow-free header parsing, and `O(K log K)` heapsort for large overflow/tie/neighbor groups.
