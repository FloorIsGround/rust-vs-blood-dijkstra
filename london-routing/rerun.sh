#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
dest=$(mktemp -d "$PWD/local-run-XXXXXXXX")
printf 'Run folder %s\n' "$dest"
mkdir -p "$dest"/{native,project,corners,data,results}
cp src/*.blood src/*.c "$dest/project/"
cp bench.py "$dest/"
cp corners/{run,verify}.py "$dest/corners/"
cp data/{input.bin,map.json} "$dest/data/"
rustc --version
blood --version
rustc --edition=2021 --target x86_64-unknown-linux-musl -C linker=rust-lld -C opt-level=3 src/main.rs -o "$dest/native/rust"
(cd "$dest/project" && BLOOD_CPU=native blood build --release --opt 3 --lto full -o "$dest/native/blood")
cd "$dest"
export ROUTE_BIN="$dest/native"
python3 - <<'PY'
import hashlib, json, pathlib
def digest(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
meta = dict(input_sha256=digest("data/input.bin"), binary_sha256={n:digest("native/"+n) for n in ("rust", "blood")})
pathlib.Path("results/trials.json").write_text(json.dumps(meta,indent=2))
PY
python3 -u corners/run.py
python3 corners/verify.py
printf 'Results in %s/corners/data\n' "$dest"
