# Show HN — submission text (prepared 2026-12-11)

**Title:**
Show HN: NEBULA — a 3D city with real shadow maps in 220 KB of Rust/WASM, plus a fly brain and the US Code in an in-browser database

**URL:** https://aikitllc.github.io/nebula-wasm/hard/

**First comment (post immediately after submitting):**

Hi HN — NEBULA is a set of twelve 3D/data demos built with Rust + macroquad compiled to WebAssembly. The link goes to the flagship: a procedural golden-hour waterfront city with real meshes, a real-time shadow map, and true planar water reflection — in 220 KB of gzipped WASM (measured 40–199 FPS on an M-series Mac in Chrome).

A few things that might be interesting here:

- The shadow map exists because macroquad's material API can't expose a sampleable hardware depth texture — so depth is packed into RGB in a colour render target and PCF-sampled from there. (Linear filtering corrupts packed depth; the target has to be `Nearest`. We learned that from the screenshots.)
- Before choosing macroquad we benchmarked the same 5,000-point scene in Bevy/wgpu (63.9 MB raw WASM, 19m45s clean build), threers and three-d. macroquad came out at 583 KB raw / ~177 KB gzip with a 55-second build. Write-up: https://github.com/AIKitLLC/nebula-wasm/blob/main/docs/rust-wasm-3d-bake-off.md
- Half the demos aren't graphics at all: they run *rulite*, a columnar database engine (also Rust→WASM) inside the page. It answers queries in ~0.2 ms over the full FlyWire fly brain (139,255 neurons — https://aikitllc.github.io/nebula-wasm/flybrain/) and the complete US Code (60,547 sections, full-text search — https://aikitllc.github.io/nebula-wasm/law/).
- Everything is scored and measured in the open, including the failures — e.g. the city looked "too dark" for days because the ground slab's winding produced a down-facing normal. The full log (41 sections) is linked from the hub: https://aikitllc.github.io/nebula-wasm/

Source is MIT: https://github.com/AIKitLLC/nebula-wasm — happy to answer questions about the packed-depth trick, the bake-off methodology, or running a database as your graphics data layer.
