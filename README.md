# NEBULA — 3D for the web in Rust + WebAssembly, measured honestly

**NEBULA** is a family of twelve live browser demos built with **Rust + macroquad/miniquad compiled to WebAssembly**, plus **rulite** — a real columnar database engine (also Rust → WASM) that runs *inside the page* and answers queries in ~0.2 ms. Everything here was built by scoring options first, shipping, and then verifying with real measurements — including on real hardware, not just in a VM.

**▶ Start here — the demo hub (one click to every demo): https://aikitllc.github.io/nebula-wasm/**

![NEBULA HARD — a golden-hour waterfront city with real-time shadow maps and true planar water reflection, running in 220 KB of gzipped WASM](docs/images/hard-city-reveal.jpg)

## Flagship: NEBULA HARD — pushing macroquad to its limit

[**hard/**](https://aikitllc.github.io/nebula-wasm/hard/) — a procedural golden-hour waterfront city made of **real merged meshes** (81 buildings, ~14.4k lit vertices), not a point cloud:

- **Real-time directional shadow map** — macroquad's material API cannot expose a sampleable hardware depth texture, so depth is **packed into RGB** in a 1024×1024 colour render target and sampled with 3×3 PCF + slope bias. (Lesson learned the hard way: linear filtering corrupts packed depth — the shadow target must use `Nearest`.)
- **True planar water reflection** — the scene is re-rendered each frame from the camera mirrored across the water plane into a half-resolution target, sampled projectively with ripple normals, fresnel and sun glitter.
- Blinn-Phong sun + hemisphere ambient, ACES tone mapping, FBM sunset clouds, 46 traffic cars with light trails, blinking aviation beacons, and a hero craft on a banking flight loop.
- **Measured on real hardware** (M-series Mac, Chrome, live GitHub Pages): **40–199 FPS** depending on the camera shot. Total cost of the entire hard-3D mode: **575,526 B raw / 220,558 B gzip** of WASM.

The scene is graded in **9 scored layers** (sky, water, light & shadow, architecture, surface detail, life, camera, post, performance) with measured proxies per layer — see [`compare.html` §41](https://aikitllc.github.io/nebula-wasm/compare.html). One memorable find from that pass: the city looked "too dark" for a subtle reason — the ground slab's winding produced a **down-facing normal**, so the road received ~2/255 of light and was immune to every colour-grade lift. One reversed quad later, crushed blacks fell from 11–18% of frame to 0.5–2.5%.

## All twelve demos

| Demo | What it is |
|---|---|
| [**Hub / Galaxy**](https://aikitllc.github.io/nebula-wasm/) | 20,000-point spiral galaxy: shader rotation, fake bloom, shape-morph (spiral → sphere → ring → cube), 5 post looks, a mini-game and a cinematic auto-tour. **76–129 FPS** on real hardware. |
| [**NEBULA HARD**](https://aikitllc.github.io/nebula-wasm/hard/) | The flagship above: real meshes, real shadow map, planar-reflection waterfront. |
| [**Movies LIVE**](https://aikitllc.github.io/nebula-wasm/live-movies/) | 20,000 IMDb movies as points. Filter by genre, rating, era, votes, runtime or title — every interaction is a **live rulite query in the page** and the galaxy morphs to the result. |
| [**Fly Brain**](https://aikitllc.github.io/nebula-wasm/flybrain/) | The real FlyWire FAFB v783 fruit-fly brain: **139,255 neurons** on rulite, activity pulses (BFS) over the real connectome; click the legend to re-seed. Structure is real data; activity is a simulation over it. |
| [**US Law**](https://aikitllc.github.io/nebula-wasm/law/) | The **complete US Code + Constitution (60,547 sections)** in rulite: full-text phrase search and a citation graph, compared side-by-side with the fly brain's graph. ~61 MB lazy-loaded with a progress bar. |
| [**Player LIVE**](https://aikitllc.github.io/nebula-wasm/live/) | Video stored as database rows in rulite and played back by querying one frame per tick (`slice_u16` ≈ 0.07–0.09 ms/frame). |
| [**NEBULA Player**](https://aikitllc.github.io/nebula-wasm/video/) | The same player fed by pre-exported segments. |
| [**Movies (static)**](https://aikitllc.github.io/nebula-wasm/movies/) | The movies galaxy rendered from a static points file — the pre-live version. |
| [**Globe**](https://aikitllc.github.io/nebula-wasm/globe/) | Earth as 20,000 points from real Natural Earth landmass data, pulsing to synthesized bass/mid/treble bands. |
| [**glTF Configurator**](https://aikitllc.github.io/nebula-wasm/gltf/) | A minimal GLB loader written inside the app: model parsed in WASM to a point cloud, with live finish/size controls. |
| [**ReplayDB**](https://aikitllc.github.io/nebula-wasm/replaydb/) | Screen recordings stored as queryable block data and searched by content (RDB3 scroll compensation: **9.93× smaller** than RDB2 on a synthetic scroll test). Includes a Chrome extension download. |
| [**Template kit**](https://aikitllc.github.io/nebula-wasm/nebula-template.zip) | A 211 KB starter zip: the galaxy WASM + JS glue + a shell with a no-WebGL fallback + a README documenting the three data swaps. Unzip, serve statically, swap the data file — no build step. |

The full technical log — every decision, benchmark and bug, in Vietnamese — is [`compare.html`](https://aikitllc.github.io/nebula-wasm/compare.html) (41 sections). An English article version of the stack decision is in [`docs/rust-wasm-3d-bake-off.md`](docs/rust-wasm-3d-bake-off.md).

## Why macroquad? The bake-off

Before writing any product code we built the **same 5,000-point galaxy scene** in every candidate stack and measured clean-build time, `.wasm` size (raw + gzip) and lines of code on the same machine:

| Stack | LOC | Clean build | .wasm raw | .wasm gzip | Final score /100 |
|---|---:|---:|---:|---:|---:|
| **Rust + macroquad 0.4.16** ✅ chosen | 98 | **54.6 s** | **583,652 B** | **~177 KB** | **81.4** |
| Rust + Bevy 0.17 / wgpu (WebGL2) | 86 | 19 min 45 s | 63,864,640 B | ~10.7 MB | 67.8 |
| threers 0.1.2 (full build, after our spike) | 53 | 405 s | 6,114,960 B | 1,584,629 B | 63.2 |
| Rust + three-d | — | — | — | — | 65.6 |
| Vlang + gg/sokol | — | — | — | — | 27.6 |

Notes that matter:

- Bevy's raw binary is **~109× macroquad's** and by itself exceeds Cloudflare Pages' 25 MiB per-file limit. Its 3D ceiling is far higher — that's a deliberate trade, not a dismissal.
- threers (an unofficial Rust rewrite of Three.js on wgpu) took real work to build for the browser at all, and its published npm package `@threers/threers@0.0.12` is **broken out of the box** (missing WASM). Converting a real Three.js demo to it produced a payload **14.2× heavier** than the original Three.js (7,652,730 B raw vs 537,631 B). Verdict: watch-only.
- Three.js itself has **never** been ported to WASM — it is still JavaScript. (The "three.wasm" post of 2026-04-01 was an April Fool's joke.)

**Bevy switch triggers** — we will re-open the decision if any of these become true: a paying client requires photoreal PBR; glTF meshes over ~65k verts, skeletal animation or physics become core; GPU compute becomes the product; or the load budget grows to ≥5 MiB gzip with a desktop-Chromium-first audience.

## Techniques worth stealing

- **Packed-depth shadow maps** when your framework won't give you a depth texture (with `Nearest` filtering — see above).
- **Planar reflection on miniquad**: mirrored-camera render target + a view-projection matrix built from `Camera3D`'s exact formula, so the reflection is self-consistent.
- **A database as the data layer for graphics**: rulite group-by over 20,000 movie rows takes **0.143 ms**; the full fly-brain edge table (2.7M aggregated pairs) loads in ~193 ms. Shipping ~2 KB of aggregates beats shipping the dataset.
- **Exact-equality verification**: every data path is checked against an independent implementation (counts exact, sums to 0 relative deviation) before it ships. FPS claims are only made from real-hardware reads of the live site.

## Honest ceilings

macroquad is not Unreal, and this project doesn't pretend otherwise: no PBR (Blinn-Phong + hemisphere only), no metallic/roughness/normal maps or IBL, a single 1024² shadow cascade, no skeletal animation or scene graph, no instancing through the public API (dynamic objects rebuild vertices on CPU per frame), and vertex colours are the only surface-detail channel. Those ceilings are recorded, scored, and priced into the stack decision — see the switch triggers above.

## Source & build

Rust source lives in [`nebula-src/`](nebula-src/) (macroquad 0.4.16). Build: `cargo build --release --target wasm32-unknown-unknown`, then `wasm-opt -Oz`. The site is plain static files served by GitHub Pages from this repo's root.

## License

MIT. FlyWire data is CC BY-NC 4.0 (per flywire.ai guidelines for Codex snapshot data); US Code text is public domain (17 USC §105); IMDb data is from the IMDb Non-Commercial Datasets.
