# We benchmarked 5 ways to build 3D for the web in Rust/WASM

*How we picked a long-term 3D stack for the browser — with the same scene, the same machine, and no vendor numbers.*

When we set out to build [NEBULA](https://aikitllc.github.io/nebula-wasm/) — a line of "WOW" 3D demos that ship to the web daily — the first decision was also the most expensive to get wrong: **which Rust/WASM 3D stack do we bet on?** The candidates people usually name are Bevy/wgpu, macroquad, three-d, threers (the unofficial Rust rewrite of Three.js), and — because it kept coming up in our own discussions — Vlang.

Opinions about these stacks are cheap and plentiful. Measurements are not. So before writing any product code, we ran a bake-off.

## Methodology

One scene, deliberately boring: a **5,000-point spiral galaxy** with per-point colour — small enough to build everywhere, real enough to exercise the render path. For every candidate we measured, on the same machine:

- **Clean-build time** (cold target directory)
- **`.wasm` size**, raw and gzip — the number your users actually download
- **Lines of code** for the scene

Then we scored each stack out of 100 on ten weighted criteria fixed *before* measuring: ship speed / WOW per day (18), long-term 3D ceiling (14), WASM deploy size (12), ecosystem & maintenance (10), monetisation potential (10), Rust/WASM mandate fit + native reuse (9), mobile/browser reach (8), AI-agent fit (8), stability / migration cost (6), exit cost (5). A pre-agreed decision gate said: if re-measurement flipped the ranking by more than 5 points, we stop and escalate instead of locking in.

One correction before the table, because it confuses every discussion of this space: **Three.js has never been ported to WASM.** It is still JavaScript with WebGL/WebGPU renderers. The "three.wasm" announcement of 2026-04-01 was an April Fool's joke. threers is a separate, unofficial Rust rewrite on top of wgpu — a different project with different trade-offs.

## Results

| Stack | LOC | Clean build | .wasm raw | .wasm gzip | Score /100 |
|---|---:|---:|---:|---:|---:|
| **Rust + macroquad 0.4.16** | 98 | **54.6 s** | **583,652 B** | **~177 KB** | **81.4** |
| Rust + Bevy 0.17 / wgpu (WebGL2) | 86 | 19 min 45 s | 63,864,640 B | ~10.7 MB | 67.8 |
| Rust + three-d | — | — | — | — | 65.6 |
| threers 0.1.2 (after improvement spike) | 53 | 405 s | 6,114,960 B | 1,584,629 B | 63.2 |
| Vlang + gg/sokol | — | — | — | — | 27.6 |

### macroquad: small, fast, honest about its ceiling

macroquad won on the things that compound daily: a **55-second** clean build (vs Bevy's ~20 minutes — the difference between iterating ten times a day and twice), and a payload of **~177 KB gzip**. That size is not a vanity metric: it is what lets every demo load instantly on GitHub Pages and embed anywhere.

The surprise was how far it stretches. After locking the stack we pushed it deliberately — real merged meshes, a custom lit material, a **real-time shadow map** (depth packed into RGB, because macroquad's material API won't expose a sampleable depth texture), and a **true planar-reflection waterfront** — and the whole "hard mode" city ships in **220,558 B gzip** and runs at **40–199 FPS** measured on a real M-series Mac in Chrome. Its ceilings are equally real: no PBR, no skeletal animation, no instancing via the public API. We wrote those down as explicit *switch triggers* (below) rather than discovering them mid-project.

### Bevy: the highest ceiling, priced in megabytes and minutes

Bevy/wgpu is the only candidate here with a genuine high-end 3D story (PBR, glTF, compute). It also produced a **63,864,640-byte** raw binary — **~109× macroquad's**, ~10.7 MB even gzipped, and over Cloudflare Pages' 25 MiB per-file limit before you've added a single asset. For a product whose entire distribution model is "click a link, it's running", that payload is disqualifying *today*. Bevy remains our documented fallback, not our reject.

### threers: a good idea that isn't ready

threers started at 59.4 and we gave it a fair chance to climb — an improvement spike got a full browser build working (6,114,960 B raw / 1,584,629 B gzip) and lifted it to 63.2. Then reality checks accumulated:

- The published npm package, `@threers/threers@0.0.12`, is **broken out of the box** — the WASM is missing.
- Its shim `ShaderMaterial` is WGSL-only, so GLSL materials must be redesigned, not converted.
- Converting a real Three.js demo (20,000 points, custom shader attributes) produced a payload of **7,652,730 B raw / 1,898,279 B gzip vs Three.js's own 537,631 B / 133,752 B — 14.2× heavier** than the thing it rewrites.

Verdict: watch-only. We revisit if upstream fixes the package/material story or shows a measured FPS advantage.

### three-d and Vlang

three-d (65.6) is a respectable middle option that simply lost on ship speed and ecosystem gravity for our use. Vlang (27.6) was eliminated on evidence, not taste: its `gg` layer is primarily 2D, its 3D engine is still developing, and the Emscripten WASM path isn't there for browser 3D in 2026.

## What we shipped on the decision

Fourteen milestones in about two days of wall-clock work on the locked stack, all live at **[aikitllc.github.io/nebula-wasm](https://aikitllc.github.io/nebula-wasm/)**:

- The galaxy (20,000 points, fake bloom, shape-morphing, shader playground, a mini-game, a cinematic auto-tour) at **76–129 FPS** on real hardware
- **NEBULA HARD**: the shadow-mapped, reflection-rendered city above
- A second engine in the page: **rulite**, a columnar database compiled to WASM, answering live queries in ~0.2 ms — powering an explorable **fly brain (139,255 real neurons)**, the **complete US Code (60,547 sections)** with full-text search, and a 20,000-movie dataset you filter by pointing at it

Every number in this article comes from the project's public technical log, [compare.html](https://aikitllc.github.io/nebula-wasm/compare.html) (41 sections, in Vietnamese — the measurements are language-independent), and the source is MIT at [github.com/AIKitLLC/nebula-wasm](https://github.com/AIKitLLC/nebula-wasm).

## When we would switch

A scored decision is only honest if it names its own expiry conditions. Ours: switch to Bevy when a paying client requires photoreal PBR; when glTF meshes over ~65k verts, skeletal animation or physics become core; when GPU compute *is* the product; or when the load budget reaches ≥5 MiB gzip for a desktop-Chromium-first audience. Until one of those fires, the fastest build and the smallest payload win — every day, measurably.

---

*NEBULA is built by AI Kit LLC. Demos: [aikitllc.github.io/nebula-wasm](https://aikitllc.github.io/nebula-wasm/) · Source (MIT): [github.com/AIKitLLC/nebula-wasm](https://github.com/AIKitLLC/nebula-wasm) · Full measurement log: [compare.html](https://aikitllc.github.io/nebula-wasm/compare.html)*
