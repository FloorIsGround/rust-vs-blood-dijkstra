# Rust and Blood on three fixed targets in Central London

The colored point with a white ring marks the start near a corner. Light travels along the shortest-path trees. When Dijkstra settles the yellow target, the spread stops and the target turns green. The bright path is a visual reveal of the returned route. The programs know the destination from the beginning. They compute the shortest road distance to it.

## Measurement

Both original programs ran on the same WSL2 logical CPU with the same input graph and the trace switch enabled. Each of three source–target pairs ran 21 times per language, alternating first position. The source of every pair is near a different corner. The target positions are individual road nodes by the named places.

The film plays the actual median-duration capture of each group, including initial workspace resets and pauses. Both panels are aligned at their internal clock starts, not recorded simultaneously. Every second of search footage represents 0.5 ms of execution. Timestamping every settled vertex adds overhead. The elapsed clock includes this logging and the return path reconstruction. Treat the numbers as timings of these traced searches, not typical throughput. They cannot be compared directly to the 10,000-route batch benchmark.

Each edge lights up between its parent's and child's settlement times. The street geometry is interpolated between those two timestamps. Only the recorded parent tree is shown. The final white path and small camera push hold the confirmed answer for readability. The daylight edition uses a separately drawn light map from the same OpenStreetMap geometries. The film has no audio.

The reference uses SciPy on the same bounded, directed, distance-weighted graph. All 126 results must agree on the solution, parent tree and settlement order within each case. Validation checks each parent distance and the full returned path. The map excludes traffic, turn restrictions and roads beyond the study boundary. Results describe the selected graph, not driving instructions.

## Files

The six .bin files contain little-endian unsigned 64-bit words. The first four are distance in mm, length of path in nodes, number settled, and elapsed time in ns. The path follows in reverse. Each event then has two words, a parent and vertex packed together followed by the timestamp in ns. The timings.csv file lists every run, with the actual replay selections recorded in captures.json. The timing signature excludes clock values.

From the extracted london-routing folder run python corners/verify.py. Run python corners/daylight.py movie and python corners/audit_light.py to reproduce and check the film. Python packages include numpy, scipy, opencv-python, pillow, fonttools[woff] and imageio-ffmpeg. The video writes to an adjacent outputs directory. The pre-rendered daylight map is included. For an optional rebuild of that map, run corners/light_atlas.py from the london-routing directory with the original data/areas.ndjson supplied by geography.py. The light and dark versions use exactly the same route timings.

For a fresh measurement, build both programs as in the companion London benchmark. The original run.py checks the original binary hashes in results/trials.json. Use an independent copy for a new experiment and point ROUTE_BIN at the folder containing the rust and blood executables. A fresh build may have a different hash. Record that explicitly in a new trials.json in that copy. Run python3 corners/run.py in Linux with taskset, GNU time and bubblewrap. The Windows host may schedule other tasks. No full-system isolation or frequency lock was used.

Map data © OpenStreetMap contributors, https://www.openstreetmap.org/copyright . The graph and derived geographical data are distributed under the Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/ . The Central London graph was derived from the Greater London extract by Geofabrik. See data/meta.json in the parent folder for the exact snapshot. Inter is licensed under SIL OFL 1.1.
