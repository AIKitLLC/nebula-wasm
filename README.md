# NEBULA — 3D WOW on WASM

A 20,000-point spiral galaxy rendered in the browser by **Rust + macroquad/miniquad** compiled to WebAssembly — plus a family of demos that run **rulite**, a real columnar database engine (also Rust → WASM), live in the page.

**Live:** https://aikitllc.github.io/nebula-wasm/ · Full technical log with measured numbers: [`compare.html`](https://aikitllc.github.io/nebula-wasm/compare.html)

## The galaxy (root page)

- 20,000 points, batched quads; shader rotation + twinkle; colour ramp white-blue → violet → magenta
- Post pass: fake bloom, Reinhard tonemap, vignette, film grain, chromatic aberration, saturation
- Day 3: mobile/touch (portrait framing, double-tap reset, fling inertia)
- Day 4: hero camera presets on keys 1–4 + intro fly-in
- Day 5: shape-morph on key M — spiral → sphere → ring → cube
- Day 6: shader playground on key P — 5 post looks (original/cinema/dream/mono/vivid), `[` `]` bloom trim, `-` `=` exposure trim
- Controls: drag = orbit, wheel/pinch = zoom, double-click/double-tap = reset, Space = pause, H = overlay
- Auto-quality: drops 20k → 14k → 8k points when FPS < 45 sustained
- Current binary: **492,268 B raw / 190,334 B gzip** (wasm-opt -Oz)

## rulite live demos

| Demo | What it shows |
|---|---|
| `live-movies/` | 20,000 IMDb movies as points; click a genre / filter by rating, era, votes — every click is a live rulite query in the page, the galaxy morphs to the result |
| `live/` | Video stored as database rows, played by querying one frame per tick (`slice_u16` ≈ 0.07–0.09 ms/frame) |
| `video/` | The same player fed by pre-exported segments (full 8 s clip) |
| `movies/` | The movies galaxy from a static points file (the pre-live version) |
| `flybrain/` | FlyWire FAFB v783 fly brain — 139k neurons on rulite, BFS pulse waves, click the legend to re-seed |
| `law/` | The full US Code + Constitution on rulite: full-text phrase search, citation graph vs the fly brain |
| `replaydb/` | Screen recordings stored as queryable block data (RDB3 scroll compensation: 9.93× smaller on real scroll) |

## Stack decision

macroquad was locked after a measured bake-off against Bevy/wgpu and threers on the same scene (build time, .wasm raw+gzip, LOC): macroquad 81.4 vs Bevy 67.8 vs threers 63.2 — details and all subsequent measurements are in `compare.html` (§1–§27).

Source: `nebula-src/` (Rust, macroquad 0.4.16). Build: `cargo build --release --target wasm32-unknown-unknown`, then `wasm-opt -Oz`.

## Template / starter kit (Day 14)

**[nebula-template.zip](https://aikitllc.github.io/nebula-wasm/nebula-template.zip)**
(211,433 B) — the shippable starter: the Day 13 `nebula.wasm`
(511,130 B raw / 198,096 B gzip), the macroquad JS glue (37,407 B), a
minimal shell with a no-WebGL fallback, and a README that documents the
three data swaps (`points.bin` = N × 8 f32 records xyz/size/rgba,
`model.glb` = static GLB → point-cloud configurator, `globe.bin`) plus an
iframe embed snippet. Unzip, serve statically, swap the data file — no
build step.
