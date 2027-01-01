# Blood Optimization Benchmark Results

All measurements were collected on the same hardware using alternating trials inside `bwrap --unshare-all --clearenv` pinned to logical CPU `3` via `taskset -c 3`:

- **CPU:** AMD Ryzen 9 9900X (Zen 5, x86-64, single logical CPU `3`, 48 KiB L1d / 1 MiB L2 per core)
- **OS:** Linux x86-64
- **Compilers:**
  - `blood 0.0.30` (`BLOOD_CPU=native blood build --release --opt 3 --lto full`)
  - `rustc 1.97.1` (`--edition=2021 -C opt-level=3 -C target-cpu=native -C codegen-units=1 -C lto=fat -C panic=abort` for PR #2; `-C opt-level=3` for `main` and PR #1)
- **Verification:**
  - All 3 traced single-query routes passed full SciPy verification (`corners/verify.py` protocol): exact shortest distance, returned path, predecessor tree, exact lexicographic `(distance, vertex)` settlement order, identical cross-language signature, and monotonic timestamps bounded by total elapsed time.
  - Full 10,000-query `trace = 0` batch matched `london-routing/data/reference-mm.txt` and the exact repository route digest `cf3dd8af76bad9eafecf6693b7f9e5d20543b26773a3a12a96205a963fe26900`.
  - Edge-case and non-quadratic stress suite verified: overflow-checked header parsing, `queries = 0` with CSR validation, `n = 1` / `m = 0` / `src == dst`, zero-weight ties, `weight >= 2^31` and `dist >= 2^32` (wide `u64` Radix Heap fallback), parallel edges, sinks, self-loops, `n = 65535` compact boundary, `n = 65536` wide fallback, and a 16,384-node equal-weight star (3.7 ms wall time).

## Traced Single-Query Results (21 alternating trials, `trace = 1`)

| Route (Settled) | `rust_main` | `rust_pr1` | `rust_pr2` | `blood_main` (0.0.30) | `blood_pure` (no FFI) | **`blood_opt` (this branch)** | `blood_opt` vs `rust_pr2` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Priory Road → Trafalgar Square (9,264) | 0.604 ms | 0.278 ms | 0.191 ms (min 0.176) | 0.500 ms | 0.265 ms (min 0.260) | **0.185 ms** (min **0.161**) | **1.03× faster** (min 1.09×) |
| Studholme Street → St Paul's (7,428) | 0.480 ms | 0.230 ms | 0.172 ms (min 0.146) | 0.387 ms | 0.207 ms (min 0.205) | **0.147 ms** (min **0.125**) | **1.17× faster** (min 1.17×) |
| Richmond Road → Westminster Bridge (16,298) | 1.023 ms | 0.429 ms | 0.348 ms (min 0.299) | 0.865 ms | 0.451 ms (min 0.442) | **0.282 ms** (min **0.263**) | **1.23× faster** (min 1.14×) |

> **Note on `blood_pure` vs `blood_opt` for `trace = 1`:** `blood_pure` uses 100% pure Blood (`std.perf.now_ns()` → Linux vDSO `clock_gettime`), which costs ~16.9 ns/call (`0.276 ms` for 16,298 calls on Route 3 alone) vs ~6.9 ns/call (`0.112 ms`) for x86-64 `rdtsc` + `_mm_stream_si64` used by Rust PR #2 (`std::arch::x86_64`). `blood_opt` exposes the exact same 3 hardware intrinsics via a 15-line `tsc.c` shim for `trace = 1` only (with ordered boundary fences and portable `CLOCK_MONOTONIC` fallback on non-x86-64), while using `std.perf.now_ns()` directly for untraced batches (`trace = 0`).

## Untraced Batch Results (`trace = 0`)

### 250-Query Batch (5 alternating trials)

| Binary | Median | Per-query | Min – Max | vs `rust_pr2` |
|---|---:|---:|---:|---:|
| `rust_main` | 140.762 ms | 0.5630 ms/q | 138.111 – 142.402 ms | 0.43× |
| `rust_pr1` | 78.285 ms | 0.3131 ms/q | 77.997 – 79.320 ms | 0.78× |
| `rust_pr2` | 60.768 ms | 0.2431 ms/q | 60.072 – 61.674 ms | 1.00× |
| `blood_main` (0.0.30) | 133.763 ms | 0.5351 ms/q | 132.522 – 134.773 ms | 0.45× |
| **`blood_pure` (100% pure Blood)** | **52.553 ms** | **0.2102 ms/q** | 52.397 – 52.844 ms | **1.16× faster** |
| **`blood_opt` (this branch)** | **52.710 ms** | **0.2108 ms/q** | 52.343 – 53.076 ms | **1.15× faster** |

### Full 10,000-Query Batch (3 alternating trials, exact digest verified)

| Binary | Internal median | Per-query | Process wall | Peak RSS | vs `rust_pr2` |
|---|---:|---:|---:|---:|---:|
| `blood_main` (0.0.30) | 5.2237 s | 0.5224 ms/q | 5.2357 s | 32,996 KiB | 0.46× |
| `rust_pr2` | 2.3923 s | 0.2392 ms/q | 2.4160 s | 25,496 KiB | 1.00× |
| **`blood_pure` (100% pure Blood)** | **2.0388 s** | **0.2039 ms/q** | **2.0543 s** | 37,796 KiB | **1.17× faster** |
| **`blood_opt` (this branch)** | **2.0501 s** | **0.2050 ms/q** | **2.0679 s** | 37,796 KiB | **1.17× faster** |

## Summary of Blood Optimizations (Including Gains Beyond PR #2)

1. **L1d-resident 1024×4 ring bucket queue (`32 KiB` slab) + unbounded far-edge min-heap:** Dynamically selects bucket shift from the 99th-percentile edge weight (`shift = 8`, width `256 mm` on London) instead of coarsening the entire ring to fit the single longest outlier edge (`616 km`). Fits completely inside Zen 5's 48 KiB L1d (vs PR #2's 64 KiB slab), eliminates same-bucket insertions on London (`min_w = 485 >= 256`), leaves 91% of buckets with 1–2 items (inline fast-path refill with `shifted >> start_bit` `tzcnt`), and handles arbitrary long edges cleanly via a binary min-heap without any `max_w` cap.
2. **32-byte half-cache-line-aligned `InlineNode3` + decrementing-generation single-CMP stamp:** Covers 97.42% of London intersections inline (vs 73.64% for 24B `InlineNode2`), eliminates cache-line straddling, uses shift addressing (`idx << 5`), and replaces PR #2's 642 KiB per-query reset loop (`6.42 GB` of writes across 10,000 queries) with a single decrementing generation counter (`cur_gen -= 1`, resetting only every 4.29 billion queries). Degree-0 sinks use a harmless weight-1 self-loop to eliminate per-node empty checks.
3. **`Hybrid16` RCM + 16-node DFS-burst vertex ordering:** Preserves RCM's bounded bandwidth while keeping sequential street corridors contiguous (`42.2%` same-cache-line edge hits vs `1.2%` for pure RCM).
4. **Zero-trap safe Blood codegen + branchless parent exclusion:** Uses `@overflow(wrap)` and outer `requires` slice lengths (`65536` / `4096`) with power-of-two masked indexing so Blood 0.0.30 eliminates all inner-loop bounds and overflow traps in safe code (`0` lint findings, `0` unsafe pointer dereferences in Blood). Uses branchless CMOV parent-exclusion on reciprocal degree-2 (and degree-3 in batch) intersections, defers node loads until after traced event recording to eliminate call-clobber spills, and specializes `gen_hi == 0` for single-query traced runs.
5. **No arbitrary caps & `O(K log K)` worst cases:** Guards the 32-bit compact path with a load-time proof (`sum_max_out_weight < u32::MAX`, `n <= 65535`, positive weights `< 2^31`, `extra_start < 65535`), falls back to an unbounded `u64` 65-bucket Radix Heap for arbitrary graphs/weights/distances, uses dynamically growing path buffers, and uses `O(K log K)` heapsort on large overflow/tie groups.
