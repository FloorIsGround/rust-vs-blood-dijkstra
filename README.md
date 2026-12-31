# Rust vs Blood on London streets

Three destinations, the same Dijkstra implementation in two languages, and 21 timed searches per language per route. Both programs returned the same shortest paths. Blood had the lower median on each of these three traced searches.

[Watch or download the video](https://github.com/bebuu-998/rust-vs-blood-dijkstra/raw/refs/heads/main/outputs/London-Target-Hunt-Light.mp4) · [Rust](london-routing/src/main.rs) · [Blood](london-routing/src/main.blood) · [All 126 timings](london-routing/corners/data/timings.csv)

[![Rust and Blood searching from Priory Road toward Trafalgar Square](outputs/London-Target-Light-Preview.jpg)](https://github.com/bebuu-998/rust-vs-blood-dijkstra/raw/refs/heads/main/outputs/London-Target-Hunt-Light.mp4)

| Route | Distance | Nodes settled | Rust median | Blood median |
|---|---:|---:|---:|---:|
| Priory Road → Trafalgar Square | 7.036 km | 9,264 | 3.073 ms | 1.791 ms |
| Studholme Street → St Paul’s | 5.876 km | 7,428 | 2.014 ms | 1.496 ms |
| Richmond Road → Westminster Bridge | 8.970 km | 16,298 | 3.954 ms | 2.865 ms |

## What the clocks include

Rust 1.100.1 and Blood 0.0.22 ran separately on one logical CPU of an AMD Ryzen 5 5625U under WSL2. The first program alternated across trials for each route. Both used level 3 optimization, a binary min-heap, the same directed graph and integer road distances in millimetres.

The clock includes workspace reset, the search, **a timestamp for each settled node**, and path reconstruction. Input loading, writing results and rendering the film are outside the clock. The cost of timing thousands of nodes, runtime initialization and laptop scheduling can affect these short measurements. The results apply to these instrumented programs and routes.

The film plays the median-duration run of each group at 2,000× slow motion. Each panel starts from the same clock origin. The colored branches follow recorded parent edges, with motion interpolated between the two endpoint timestamps. The target turns green when its shortest distance is settled. The last stroke shows the returned path.

## Verify the saved results

From a clone of the repository, run the following with Python 3.

```bash
python -m pip install numpy scipy opencv-python
python london-routing/corners/verify.py
python london-routing/corners/audit_light.py
```

The [route verifier](london-routing/corners/verify.py) checks the six median captures, the timing records, predecessor edges, settlement order and shortest distances against SciPy. The [video check](london-routing/corners/audit_light.py) decodes all 808 frames and checks the six target changes against the recorded timestamps. The repository includes [all timing records and selected run IDs](london-routing/corners/data/captures.json), [six binary traces](london-routing/corners/data), the [film renderer](london-routing/corners/daylight.py) and the [original graph](london-routing/data/map.json).

To render a fresh MP4, install `pillow fonttools[woff] imageio-ffmpeg` in addition to the verification dependencies and run `python london-routing/corners/daylight.py movie`. This writes to the video path above. Use a separate clone to preserve the original.

## Benchmark on your own machine

Use Linux x86-64 with Rust, the Rust musl target, Blood, bubblewrap, taskset and GNU time. The following script builds the two programs and runs the same three queries in an isolated working folder. It saves your measurements separately from the published ones.

```bash
cd london-routing
bash rerun.sh
```

Set `CPU` to a logical CPU available to the process if needed. The default is 3. [Measurement details and binary format](london-routing/corners/README.md) explain the raw files. The underlying graph was originally made for a larger batch experiment. Only the three queries in [run.py](london-routing/corners/run.py) contribute to this video.

## Map and attribution

The study area covers part of Central London with 26,744 nodes and 52,217 directed edges. Costs use road geometry, static access filters and one-way directions. Traffic, timed rules, turn restrictions and roads outside the boundary are excluded. Distances are specific to this graph.

Map data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), via [Geofabrik](https://download.geofabrik.de/europe/united-kingdom/england/greater-london.html). The adapted road data is available under [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). The [snapshot metadata](london-routing/data/meta.json) includes the original download URL and checksum. Inter is distributed under the [SIL Open Font License](london-routing/film/public/race/inter-LICENSE).
