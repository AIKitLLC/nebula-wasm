# r/WebAssembly — post text (prepared 2026-12-11)

**Title:**
NEBULA: a shadow-mapped 3D city in 220 KB of Rust/WASM — plus a whole fly brain and the US Code queried by an in-browser database engine

**Body:**

NEBULA is twelve live demos built with Rust compiled to WebAssembly (macroquad/miniquad for graphics, plus *rulite*, a columnar database engine that also compiles to WASM and runs inside the page).

The flagship is a procedural waterfront city — real meshes, a real-time directional shadow map, true planar water reflection — at **220,558 B gzip** total WASM, 40–199 FPS measured on a real Mac in Chrome:
https://aikitllc.github.io/nebula-wasm/hard/

The stack was chosen by measurement, not vibes: same scene in macroquad (583,652 B raw, 54.6 s build), Bevy/wgpu (63,864,640 B raw, 19m45 s build), threers and three-d. Bake-off write-up: https://github.com/AIKitLLC/nebula-wasm/blob/main/docs/rust-wasm-3d-bake-off.md

The database demos are the other half: rulite group-by over 20,000 rows takes 0.143 ms, so the page can query the **complete FlyWire fly brain (139,255 neurons)** and the **entire US Code (60,547 sections)** live, in the browser, with no server:
https://aikitllc.github.io/nebula-wasm/flybrain/ · https://aikitllc.github.io/nebula-wasm/law/

All twelve demos: https://aikitllc.github.io/nebula-wasm/
Source (MIT): https://github.com/AIKitLLC/nebula-wasm

Everything is measured in the open — including the failures (ask us about the down-facing normal that made a whole city render at 2/255 brightness). Feedback on the WASM size/perf trade-offs very welcome.
