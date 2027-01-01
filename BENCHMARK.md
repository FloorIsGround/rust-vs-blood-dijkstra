# Rust Optimization Benchmark (`Richmond Road → Westminster Bridge`)

All measurements use the exact single-query traced protocol from [README.md](README.md) (`queries = 1`, `trace = 1`, $1$ warm-up followed by $21$ alternating trials per language inside `bwrap --unshare-all --clearenv` pinned to logical CPU $3$ via `taskset -c 3`), executed via `nix develop --command just bench` on:

- **CPU:** AMD Ryzen 9 5900X (Zen 3, x86-64, single logical CPU `3`)
- **Operating system:** NixOS Linux `7.4.0` x86-64
- **Compilers:** `rustc 1.100.1` (`--edition=2021 --target x86_64-unknown-linux-musl -C opt-level=3`) and `blood 0.0.22` (`blood build --release --opt 3`)
- **Route:** Richmond Road → Westminster Bridge (`1200 → 286`, shortest distance $8{,}969{,}757\text{ mm}$, $16{,}298$ settled vertices)
- **Verification:** Every commit passed SciPy verification for shortest distance, path, predecessor tree, exact lexicographic `(distance, vertex)` settlement order, and monotonic timestamps.

| Commit | Description | Rust median | Blood median |
|---|---|---:|---:|
| `c388f9e` | Baseline (`main`) | 1.312 ms | 0.832 ms |
| `bc775ae` | Pre-fault workspace buffers before timer | 1.029 ms | 0.836 ms |
| `32e49b1` | Replace binary heap with branchless bottom-up 4-ary heap | 0.839 ms | 0.831 ms |
| `1e05417` | Shrink graph/vertex arrays to `u32` and pack `(cost, prev)` | 0.788 ms | 0.836 ms |
| `a1c286c` | Use calibrated x86-64 `rdtsc` for per-vertex timestamps | 0.553 ms | 0.845 ms |
