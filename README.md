# NEBULA v0 — 3D WOW on WASM, Day 1

A 20,000-point spiral galaxy rendered in the browser by Rust + macroquad/miniquad compiled to WebAssembly.

- Live demo: GitHub Pages (this repo's root is the site)
- Galaxy shader: rotation + twinkle, colour ramp white-blue → violet → magenta
- Post pass: vignette + film grain + chromatic aberration
- Controls: drag = orbit, wheel/pinch = zoom, double-click = reset, Space = pause, H = debug overlay (FPS + point count)
- Auto-quality: drops 20k → 14k → 8k points when FPS < 45 sustained

Measured (VM, 2026-12-09): .wasm 533,207 B raw / ~172 KB gzip · dist total ~572 KB.
Stack chosen by a measured bake-off vs Bevy/wgpu and threers — see the AI Kit 3D WOW research.

Source: `nebula-src/` (Rust, macroquad 0.4.16). Build: `cargo build --release --target wasm32-unknown-unknown`.
