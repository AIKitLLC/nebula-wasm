# r/rust — post text (prepared 2026-12-11)

**Title:**
We benchmarked macroquad vs Bevy vs threers vs three-d for web 3D — then pushed the winner to shadow maps and planar reflections in 220 KB of WASM

**Body:**

Before building NEBULA (a line of Rust/WASM 3D demos), we ran a bake-off: the same 5,000-point galaxy scene in every candidate stack, measuring clean-build time, .wasm raw+gzip, and LOC on one machine.

| Stack | LOC | Clean build | .wasm raw | .wasm gzip | Score /100 |
|---|---:|---:|---:|---:|---:|
| macroquad 0.4.16 | 98 | 54.6 s | 583,652 B | ~177 KB | 81.4 |
| Bevy 0.17 / wgpu | 86 | 19m45s | 63,864,640 B | ~10.7 MB | 67.8 |
| three-d | — | — | — | — | 65.6 |
| threers 0.1.2 | 53 | 405 s | 6,114,960 B | 1,584,629 B | 63.2 |
| Vlang | — | — | — | — | 27.6 |

macroquad won on build speed and payload, so we locked it — with written switch triggers (photoreal PBR requirement, skeletal animation, GPU compute as the product → Bevy). Then we stress-tested the choice: the flagship demo is a procedural city with **real merged meshes, a real-time shadow map (depth packed into RGB, since macroquad's material API won't expose a depth texture), and true planar reflection** for its waterfront. The whole thing is 220,558 B gzip and runs 40–199 FPS on a real M-series Mac.

Live demos (12): https://aikitllc.github.io/nebula-wasm/
Flagship: https://aikitllc.github.io/nebula-wasm/hard/
Full write-up: https://github.com/AIKitLLC/nebula-wasm/blob/main/docs/rust-wasm-3d-bake-off.md
Source (MIT): https://github.com/AIKitLLC/nebula-wasm

Half the demos pair the renderer with *rulite*, a columnar DB compiled to WASM that answers queries in-page in ~0.2 ms (fly brain: 139,255 neurons; the full US Code: 60,547 sections). Curious what this community thinks of a database as the data layer for graphics — and whether anyone else has shipped packed-depth shadow maps on miniquad.
