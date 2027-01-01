set shell := ["bash", "-euo", "pipefail", "-c"]

# Benchmark Rust vs Blood on one traced London route using the README.md setup.
# Default scene 3 is Richmond Road -> Westminster Bridge (1200 -> 286).
bench scene="3" cpu="3" reps="21":
    #!/usr/bin/env bash
    set -euo pipefail
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    mkdir -p "$tmp/project"
    cp london-routing/src/*.blood "$tmp/project/"

    rustc --version
    blood --version
    rustc --edition=2021 --target x86_64-unknown-linux-musl \
      -C linker=x86_64-unknown-linux-musl-cc \
      -C opt-level=3 \
      -C target-cpu=native \
      -C codegen-units=1 \
      -C lto=fat \
      -C panic=abort \
      london-routing/src/main.rs -o "$tmp/rust"
    (cd "$tmp/project" && blood build --release --opt 3 -o "$tmp/blood")

    TIME_BIN="$(type -P time)"
    python3 - "$tmp" "{{scene}}" "{{cpu}}" "{{reps}}" "$TIME_BIN" <<'PY'
    import array, hashlib, json, os, struct, subprocess, sys, tempfile, time
    from pathlib import Path
    import numpy as np
    from scipy.sparse import csr_matrix
    from scipy.sparse.csgraph import dijkstra

    tmp = Path(sys.argv[1])
    scene_num = int(sys.argv[2])
    cpu = int(sys.argv[3])
    reps = int(sys.argv[4])
    time_bin = sys.argv[5]

    scenes = [
        (1445, 290, "Priory Road", "Trafalgar Square"),
        (7125, 3905, "Studholme Street", "St Paul's"),
        (1200, 286, "Richmond Road", "Westminster Bridge"),
    ]
    scene_idx = scene_num - 1
    u, v, start_name, goal_name = scenes[scene_idx]

    src_bytes = Path("london-routing/data/input.bin").read_bytes()
    V, M, N, _ = struct.unpack_from("<4Q", src_bytes)
    payload = struct.pack("<4Q", V, M, 1, 1) + src_bytes[32:-8 * N] + struct.pack("<Q", (u << 32) | v)

    def execute(name):
        cmd = [
            "taskset", "-c", str(cpu),
            "bwrap", "--unshare-all", "--clearenv", "--die-with-parent", "--new-session",
            "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
            "--ro-bind", "/nix", "/nix",
            "--ro-bind", str(tmp / name), "/main",
            "--", time_bin, "-f", "%U %S %M", "/main",
        ]
        with tempfile.TemporaryFile(dir="/tmp") as f, tempfile.TemporaryFile(dir="/tmp") as g, tempfile.TemporaryFile(dir="/tmp") as err:
            f.write(payload)
            f.seek(0)
            p = subprocess.Popen(cmd, stdin=f, stdout=g, stderr=err)
            _, rc, _ = os.wait4(p.pid, 0)
            code = os.waitstatus_to_exitcode(rc)
            if code != 0:
                err.seek(0)
                raise RuntimeError(f"{name} failed with {code}: {err.read().decode(errors='replace')}")
            g.seek(0)
            return g.read()

    def one(name):
        outbytes = execute(name)
        a = array.array("Q")
        a.frombytes(outbytes)
        d, k, count, ns = a[:4]
        assert len(a) == 4 + k + count * 2 and a[4] == v and a[3 + k] == u
        assert (a[-2] & 4294967295) == v and a[-1] <= ns
        sig = hashlib.sha256(a[:3].tobytes() + a[4:4 + k].tobytes() + a[4 + k::2].tobytes()).hexdigest()
        return ns, d, count, sig, outbytes

    names = ["rust", "blood"]
    for name in names:
        one(name)

    samples = {name: [] for name in names}
    sigs = set()
    for r in range(reps):
        for name in names[::1 if (scene_idx + r) % 2 == 0 else -1]:
            ns, d, count, sig, buf = one(name)
            sigs.add(sig)
            samples[name].append((ns, r + 1, buf))

    assert len(sigs) == 1, f"Signature mismatch across trials: {sigs}"

    # Verify median captures against SciPy (matching corners/verify.py)
    graph_data = json.loads(Path("london-routing/data/map.json").read_bytes())
    edges = graph_data["edges"]
    n_nodes = len(graph_data["nodes"])
    ea, eb, ec = np.array([x[:3] for x in edges], np.int64).T
    G = csr_matrix((ec, (ea, eb)), shape=(n_nodes, n_nodes))
    arc = {(x[0], x[1]): idx for idx, x in enumerate(edges)}
    reference = dijkstra(G, directed=True, indices=u)
    ids = np.lexsort((np.arange(n_nodes), reference))
    expected_count = int(np.nonzero(ids == v)[0][0]) + 1
    expected_order = ids[:expected_count].tolist()

    print(f"Route: {start_name} -> {goal_name} (distance={int(reference[v])} mm, settled={expected_count}, cpu={cpu}, reps={reps})")
    for name in names:
        ordered = sorted(samples[name])
        ns, run_id, buf = ordered[reps // 2]
        h = np.frombuffer(buf, "<u8")
        d, k, r_count, r_ns = map(int, h[:4])
        trace = h[4 + k:].reshape(-1, 2)
        assert d == reference[v] and expected_count == r_count == len(trace)
        assert np.all(trace[1:, 1] >= trace[:-1, 1]) and trace[-1, 1] <= r_ns
        path = h[4:4 + k].tolist()[::-1]
        parents = (trace[:, 0] >> 32).tolist()
        order = (trace[:, 0] & 4294967295).tolist()
        assert order == expected_order and parents[0] == u
        prev = dict(zip(order, parents))
        for node in order[1:]:
            par = prev[node]
            assert reference[par] + edges[arc[par, node]][2] == reference[node]
        assert path[0] == u and path[-1] == v and all(prev[b] == a for a, b in zip(path, path[1:]))
        assert sum(edges[arc[a, b]][2] for a, b in zip(path, path[1:])) == d
        print(
            f"  {name:5s}: median={ns / 1e6:.3f} ms (run {run_id:2d}, "
            f"first={int(trace[0, 1]) / 1e6:.3f} ms, arrival={int(trace[-1, 1]) / 1e6:.3f} ms, "
            f"min={ordered[0][0] / 1e6:.3f} ms, max={ordered[-1][0] / 1e6:.3f} ms)"
        )
    print("Verification: PASSED (SciPy distance, path, predecessor tree, settlement order, monotonic timestamps)")
    PY
