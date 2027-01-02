use macroquad::prelude::*;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};

// NEBULA v0 — Day 1 (research report §8 spec)
// One procedural spiral galaxy: 20,000 shader-rotated points (batched quads
// in u16-safe chunks), soft round sprites + colour ramp + twinkle in GLSL,
// orbit/pinch controls, fullscreen post pass (vignette + grain + CA),
// auto-quality that sheds points when FPS stays under 45.

const MAX_POINTS: usize = 20_000;
const CHUNK_POINTS: usize = 3_000; // 12k verts / 18k indices per chunk: u16-safe
const QUALITY_LEVELS: [usize; 3] = [20_000, 14_000, 8_000];

const POINT_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
varying lowp float phase;
uniform mat4 Model;
uniform mat4 Projection;
uniform float u_angle;
uniform float u_time;
// Day 11 audio-reactive (globe mode): band levels of the synthesized
// loop (see audio_bands). u_audio_on = 0 everywhere else, and every
// term below is multiplied by it, so the legacy path is unchanged.
uniform mediump float u_bass;
uniform mediump float u_mid;
uniform mediump float u_treble;
uniform mediump float u_audio_on;
void main() {
    float c = cos(u_angle);
    float s = sin(u_angle);
    vec3 p = position;
    float ph = fract(sin(dot(position.xz, vec2(12.9898, 78.233))) * 43758.5453);
    // bass pushes points radially outward (the globe "breathes" on the
    // kick); mid adds a gentle vertical swell. Per-point phase keeps it
    // from looking like a uniform scale.
    float r = length(p);
    if (r > 0.001) {
        p += (p / r) * (u_audio_on * u_bass * 0.45 * (0.35 + 0.65 * ph));
    }
    p.y += u_audio_on * u_mid * 0.18 * sin(ph * 40.0);
    p.xz = mat2(c, -s, s, c) * p.xz;
    gl_Position = Projection * Model * vec4(p, 1.0);
    // macroquad passes color0 as bytes 0..255 (VertexFormat::Byte4) --
    // its own shaders divide by 255. Without that, every channel
    // saturates to 1.0 and the whole galaxy renders white (this was why
    // the color ramp never showed, even before the brightness tuning).
    color = color0 / 255.0;
    uv = texcoord;
    phase = fract(sin(dot(position.xz, vec2(12.9898, 78.233))) * 43758.5453);
}
"#;

const POINT_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
varying lowp float phase;
uniform sampler2D Texture;
uniform float u_time;
// Day 11: treble brightens + speeds the twinkle (audio_on-gated).
uniform mediump float u_treble;
uniform mediump float u_audio_on;
void main() {
    float d = length(uv - vec2(0.5));
    float a = smoothstep(0.5, 0.04, d);
    float twinkle = 0.72 + 0.28 * sin(u_time * (1.0 + u_audio_on * u_treble * 2.0 + phase * 2.5) + phase * 40.0);
    float boost = 1.0 + u_audio_on * u_treble * 0.35;
    gl_FragColor = vec4(color.rgb * boost, color.a * a * twinkle);
}
"#;

const POST_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying lowp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
}
"#;

// Day 2 fake bloom, pass 1: bright-pass — keep only the parts of the
// scene above the threshold (soft knee), at half resolution.
const BRIGHT_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform float u_threshold;
void main() {
    vec3 c = texture2D(Texture, uv).rgb;
    float l = max(c.r, max(c.g, c.b));
    float w = smoothstep(u_threshold, u_threshold + 0.4, l);
    gl_FragColor = vec4(c * w, 1.0);
}
"#;

// Day 2 fake bloom, pass 2: separable 9-tap gaussian (5 texture samples
// via linear filtering), ping-ponged horizontally/vertically.
const BLUR_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform vec2 u_dir;
void main() {
    vec3 col = texture2D(Texture, uv).rgb * 0.2270270270;
    vec2 o1 = u_dir * 1.3846153846;
    vec2 o2 = u_dir * 3.2307692308;
    col += (texture2D(Texture, uv + o1).rgb + texture2D(Texture, uv - o1).rgb) * 0.3162162162;
    col += (texture2D(Texture, uv + o2).rgb + texture2D(Texture, uv - o2).rgb) * 0.0702702703;
    gl_FragColor = vec4(col, 1.0);
}
"#;

const POST_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform sampler2D u_bloom;
uniform float u_bloom_strength;
uniform float u_time;
// Day 6 shader playground: every post knob is a uniform driven by the
// selected look (see post_look). Look 0 reproduces the pre-Day-6
// hardcoded values exactly, so the default image is unchanged.
uniform float u_exposure;
uniform float u_vig;
uniform float u_grain_amt;
uniform float u_ca_amt;
uniform float u_sat;
float rnd(vec2 co) { return fract(sin(dot(co, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
    vec2 d = uv - vec2(0.5);
    float r2 = dot(d, d);
    // subtle chromatic aberration, growing toward the edges
    vec2 off = d * r2 * u_ca_amt;
    vec3 col;
    col.r = texture2D(Texture, uv + off).r;
    col.g = texture2D(Texture, uv).g;
    col.b = texture2D(Texture, uv - off).b;
    // Day 2: add the blurred bright-pass back (fake bloom)
    col += texture2D(u_bloom, uv).rgb * u_bloom_strength;
    // saturation around luma (1.0 = identity, 0.0 = monochrome)
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(vec3(luma), col, u_sat);
    // vignette
    col *= 1.0 - u_vig * smoothstep(0.15, 0.85, r2);
    // Reinhard rolloff: additive point overlap saturates the core; this
    // keeps bright areas in hue instead of clipping to white. Exposure
    // lifts mid-tones back up after the rolloff (still capped at 1).
    col = (col * u_exposure) / (1.0 + col * u_exposure);
    // film grain
    col += (rnd(uv * (1.0 + fract(u_time))) - 0.5) * u_grain_amt;
    gl_FragColor = vec4(col, 1.0);
}
"#;

#[derive(Clone, Copy)]
struct GalaxyPoint {
    center: Vec3,
    size: f32,
    color: Color,
}

// Nebula haze for the procedural galaxy (Day 2 polish): ~70 huge, very
// soft sprites hugging the spiral arms. Same point material — the
// fragment's radial falloff makes them read as volumetric fog in the
// galactic plane, and additive blending keeps draw order irrelevant.
// Procedural mode only; data modes render their real points untouched.
fn generate_fog() -> Vec<GalaxyPoint> {
    let mut rng: u64 = 0x1234_5678_9abc_def0;
    (0..70)
        .map(|i| {
            let t = gltf_rand01(&mut rng);
            let r = 9.5 * t.powf(0.65);
            let a = i as f32 * 2.399_963_1 + r * 0.5 + (gltf_rand01(&mut rng) - 0.5) * 0.7;
            let thick = (gltf_rand01(&mut rng) + gltf_rand01(&mut rng) - 1.0) * 1.5 * (1.0 - t * 0.6);
            let center = vec3(r * a.cos(), thick, r * a.sin());
            let size = 1.6 + 2.8 * gltf_rand01(&mut rng);
            let mut color = if t < 0.5 {
                let k = t * 2.0;
                Color::new(0.92 - 0.25 * k, 0.95 - 0.45 * k, 1.0, 0.45)
            } else {
                let k = (t - 0.5) * 2.0;
                Color::new(0.67 + 0.33 * k, 0.50 - 0.28 * k, 1.0 - 0.25 * k, 0.45)
            };
            color.a = 0.05;
            GalaxyPoint { center, size, color }
        })
        .collect()
}

// ---- Day 3 mobile/touch helpers (pure, unit-testable) ----
// Camera fovy is 45 deg (macroquad Camera3D default), so at the home
// distance 17.0 the visible half-height is 17*tan(22.5deg) = 7.04 world
// units. The galaxy disk radius is 9.5; in landscape (aspect >= ~1.5)
// the half-width 7.04*aspect already covers it, but in portrait the
// disk is cropped hard. aspect_fit returns the distance multiplier
// that restores a 10.5-unit half-width (disk + margin), clamped so
// landscape/desktop is untouched (1.0) and extreme portrait phones
// (aspect ~0.46) cap at 3.2x.
fn aspect_fit(aspect: f32) -> f32 {
    if !aspect.is_finite() || aspect <= 0.0 {
        return 1.0;
    }
    (10.5 / (17.0 * 0.414_213_56 * aspect)).clamp(1.0, 3.2)
}

// A double-tap: two touch starts within 350 ms and 60 px of each other.
fn is_double_tap(last_t: f64, last_pos: Vec2, now: f64, pos: Vec2) -> bool {
    last_t > 0.0 && now - last_t < 0.35 && (pos - last_pos).length() < 60.0
}

// Touch drag gain unified with the mouse: the mouse path consumes
// macroquad's normalized delta (full screen width = 1.0) with gain
// 2.6/2.2, so touch pixel deltas are divided by the screen size first
// — the same swipe rotates the same amount on a 360 px phone and a
// 1280 px tablet (the old fixed 0.006 rad/px did not).
fn touch_gain_yaw(d_px: f32, screen_w: f32) -> f32 {
    if screen_w <= 0.0 { 0.0 } else { d_px / screen_w * 2.6 }
}
fn touch_gain_pitch(d_px: f32, screen_h: f32) -> f32 {
    if screen_h <= 0.0 { 0.0 } else { d_px / screen_h * 2.2 }
}

#[cfg(not(target_arch = "wasm32"))]
fn touch_self_test() {
    // aspect_fit: landscape untouched, portrait pulls back
    assert!((aspect_fit(16.0 / 9.0) - 1.0).abs() < 1e-6);
    assert!((aspect_fit(1.0) - 1.4915).abs() < 0.001);
    assert!((aspect_fit(0.5) - 2.9831).abs() < 0.001);
    assert!((aspect_fit(0.46) - 3.2).abs() < 1e-6); // clamped
    assert!((aspect_fit(0.0) - 1.0).abs() < 1e-6);
    // double-tap window + radius
    assert!(is_double_tap(1.0, vec2(100.0, 100.0), 1.30, vec2(120.0, 110.0)));
    assert!(!is_double_tap(1.0, vec2(100.0, 100.0), 1.40, vec2(120.0, 110.0)));
    assert!(!is_double_tap(1.0, vec2(100.0, 100.0), 1.30, vec2(300.0, 110.0)));
    assert!(!is_double_tap(-1.0, vec2(0.0, 0.0), 0.1, vec2(0.0, 0.0)));
    // unified gain: full-width swipe = 2.6 rad at any resolution
    assert!((touch_gain_yaw(360.0, 360.0) - 2.6).abs() < 1e-6);
    assert!((touch_gain_yaw(1280.0, 1280.0) - 2.6).abs() < 1e-6);
    assert!((touch_gain_pitch(800.0, 800.0) - 2.2).abs() < 1e-6);
    println!("TOUCH TEST PASS aspect_fit(1.0)={:.4} aspect_fit(0.5)={:.4}", aspect_fit(1.0), aspect_fit(0.5));
}

// ---- Day 4 hero pack: cinematic preset views + intro fly-in ----
// Presets only move the damped camera targets (t_yaw/t_pitch/t_dist);
// the existing exp damping (k = 1-exp(-7dt)) tweens the camera there,
// so a preset press is a smooth flight, not a cut. All values respect
// the interactive clamps (pitch [-1.35, 1.35], dist [6, 34]).
const HERO_HOME: (f32, f32, f32) = (0.6, 0.45, 17.0);
fn hero_preset(idx: u8) -> Option<(f32, f32, f32)> {
    match idx {
        1 => Some(HERO_HOME),              // home three-quarter view
        2 => Some((0.6, 0.16, 7.5)),       // core dive: close, near disk plane
        3 => Some((0.6, 0.04, 19.0)),      // edge-on: disk as a line
        4 => Some((0.6, 1.30, 20.0)),      // top-down: spiral from above
        _ => None,
    }
}
// Intro: the camera starts far/high/sideways and the same damping
// flies it into HERO_HOME on load; any drag/wheel input retargets
// immediately, so the intro never fights the user.
fn hero_intro_start() -> (f32, f32, f32) {
    (-0.9, 1.02, 33.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn hero_self_test() {
    for idx in 1..=4u8 {
        let (y, p, d) = hero_preset(idx).expect("preset exists");
        assert!(p >= -1.35 && p <= 1.35, "preset {idx} pitch in clamp");
        assert!(d >= 6.0 && d <= 34.0, "preset {idx} dist in clamp");
        assert!(y.is_finite());
    }
    assert!(hero_preset(0).is_none() && hero_preset(5).is_none());
    assert_eq!(hero_preset(1), Some(HERO_HOME));
    let (iy, ip, id) = hero_intro_start();
    assert!(id > HERO_HOME.2 && ip > HERO_HOME.1 && iy != HERO_HOME.0);
    assert!(ip <= 1.35 && id <= 34.0, "intro start inside clamps");
    // core dive is the closest preset; top-down the steepest
    assert!(hero_preset(2).unwrap().2 < hero_preset(1).unwrap().2);
    assert!(hero_preset(4).unwrap().1 > hero_preset(3).unwrap().1);
    println!("HERO TEST PASS intro=({:.2},{:.2},{:.1}) presets=4", iy, ip, id);
}

fn generate_points() -> Vec<GalaxyPoint> {
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
    let golden = 2.399_963_1_f32;
    let mut pts: Vec<GalaxyPoint> = (0..MAX_POINTS)
        .map(|i| {
            let t = i as f32 / MAX_POINTS as f32;
            let r = 9.5 * t.powf(0.65);
            let a = i as f32 * golden + r * 0.5;
            // gaussian-ish thickness via sum of two uniforms
            let thick = (gltf_rand01(&mut rng) + gltf_rand01(&mut rng) - 1.0) * 0.9 * (1.0 - t * 0.75);
            let center = vec3(r * a.cos(), thick, r * a.sin());
            // Brightness tuning (2026-12-09, after Option A): with additive
            // blending, alpha 0.9 + large sprites burned the disk white once
            // all 20k points drew. Native check at alpha 0.38 / size 0.7x
            // still showed a near-white disk (lit pixels ~198/255), so:
            // alpha 0.12, sprites ~0.55x, plus a Reinhard rolloff in the
            // post pass so dense-core overlap keeps its hue instead of
            // clipping to white. Correction: the /255 fix also unmasked
            // alpha (byte 31 had been clamping to 1.0), so the true working
            // alpha is 0.45 -- the earlier 0.12 was far too dim.
            let size = 0.04 + 0.11 * (1.0 - t) * (0.4 + 0.6 * gltf_rand01(&mut rng));
            // colour ramp: white-blue core -> violet -> magenta edge
            let color = if t < 0.5 {
                let k = t * 2.0;
                Color::new(0.92 - 0.25 * k, 0.95 - 0.45 * k, 1.0, 0.45)
            } else {
                let k = (t - 0.5) * 2.0;
                Color::new(0.67 + 0.33 * k, 0.50 - 0.28 * k, 1.0 - 0.25 * k, 0.45)
            };
            GalaxyPoint { center, size, color }
        })
        .collect();
    // deterministic shuffle so shedding chunks thins the galaxy uniformly
    for i in (1..pts.len()).rev() {
        let j = (gltf_rand01(&mut rng) * (i + 1) as f32) as usize;
        pts.swap(i, j.min(i));
    }
    pts
}

// ---- Day 5 shape-morph (procedural galaxy only) ----
// The same 20,000 points (same size/colour per index) morph between
// four shapes: spiral galaxy -> sphere -> torus ring -> cube. Shape
// targets are pure functions of the point index (deterministic RNG,
// same style as generate_points), so a native self-test can verify
// each shape's statistics and Xvfb screenshots can verify the look.
// Data modes (points.bin / LIVE movies) never enter this path.
const SHAPE_COUNT: u8 = 4;
fn shape_name(shape: u8) -> &'static str {
    match shape {
        1 => "sphere",
        2 => "ring",
        3 => "cube",
        _ => "spiral galaxy",
    }
}

fn shape_positions(shape: u8, base: &[GalaxyPoint]) -> Vec<Vec3> {
    let n = base.len();
    if shape == 0 || n == 0 {
        return base.iter().map(|p| p.center).collect();
    }
    let golden = 2.399_963_1_f32;
    let mut rng: u64 = 0x51de_5eed_0001 + shape as u64;
    (0..n)
        .map(|i| {
            let fi = i as f32;
            match shape {
                1 => {
                    // Fibonacci sphere, radius jittered 6.2..8.2 so the
                    // ball has volume instead of being a thin shell.
                    let y = 1.0 - (fi / (n - 1).max(1) as f32) * 2.0;
                    let rr = (1.0 - y * y).max(0.0).sqrt();
                    let th = golden * fi;
                    let rad = 6.2 + 2.0 * gltf_rand01(&mut rng);
                    vec3(rad * rr * th.cos(), rad * y, rad * rr * th.sin())
                }
                2 => {
                    // Torus: main radius 7.0 in the disk plane, tube
                    // radius up to 1.15 (sqrt for uniform tube density).
                    let a = golden * fi;
                    let tube_a = gltf_rand01(&mut rng) * std::f32::consts::TAU;
                    let tube_r = 1.15 * gltf_rand01(&mut rng).sqrt();
                    let ring_r = 7.0 + tube_r * tube_a.cos();
                    vec3(ring_r * a.cos(), tube_r * tube_a.sin(), ring_r * a.sin())
                }
                _ => {
                    // Filled cube, half-size 6.3 (fits the disk's frame).
                    vec3(
                        (gltf_rand01(&mut rng) * 2.0 - 1.0) * 6.3,
                        (gltf_rand01(&mut rng) * 2.0 - 1.0) * 6.3,
                        (gltf_rand01(&mut rng) * 2.0 - 1.0) * 6.3,
                    )
                }
            }
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn shape_self_test() {
    let base = generate_points();
    let n = base.len();
    let spiral = shape_positions(0, &base);
    assert!(spiral.iter().zip(&base).all(|(a, b)| *a == b.center), "shape 0 == base");
    let stats = |pts: &[Vec3]| {
        let (mut my, mut rad_in) = (0.0f32, 0usize);
        for p in pts {
            assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
            // component bound (cube corners reach length 6.3*sqrt(3)=10.9)
            assert!(p.x.abs() <= 9.6 && p.y.abs() <= 9.6 && p.z.abs() <= 9.6, "point inside frame");
            my += p.y.abs();
            let hr = (p.x * p.x + p.z * p.z).sqrt();
            if (5.5..=8.6).contains(&hr) { rad_in += 1; }
        }
        (my / n as f32, rad_in as f32 / n as f32)
    };
    let (sp_y, _) = stats(&spiral);
    let sphere = shape_positions(1, &base);
    let (sph_y, _) = stats(&sphere);
    let ring = shape_positions(2, &base);
    let (ring_y, ring_rad) = stats(&ring);
    let cube = shape_positions(3, &base);
    let _ = stats(&cube);
    let cube_out = cube.iter().filter(|p| p.x.abs() > 5.0).count() as f32 / n as f32;
    // shapes are statistically distinct, not relabels of the spiral
    assert!(sph_y > sp_y * 2.0, "sphere is tall: {sph_y} vs spiral {sp_y}");
    // ring tube (|y| <= 1.15) is far flatter than the sphere, though the
    // spiral's thin disk has a smaller mean |y| than the tube -- compare
    // against the sphere, and check the tube bound directly.
    assert!(ring_y < sph_y * 0.5, "ring is flat vs sphere: {ring_y} vs {sph_y}");
    assert!(ring.iter().all(|p| p.y.abs() <= 1.16), "ring inside tube bound");
    assert!(ring_rad > 0.95, "ring points hug the ring radius: {ring_rad}");
    assert!(cube_out > 0.15 && cube_out < 0.30, "cube |x|>5 fraction ~0.206: {cube_out}");
    // morph actually travels: mean spiral->sphere distance is large
    let mean_travel = spiral.iter().zip(&sphere).map(|(a, b)| (*a - *b).length()).sum::<f32>() / n as f32;
    assert!(mean_travel > 2.0, "mean morph travel {mean_travel}");
    // §82 regression asserts for the rand01 [0,0.5) bug in shape_positions:
    // the old code put the cube entirely in the negative octant (mean
    // -3.15 per axis, no x>0), capped sphere radius at 7.2, and kept the
    // ring tube in y>=0 only. These asserts fail on the old distribution.
    let cube_mean = (
        cube.iter().map(|p| p.x).sum::<f32>() / n as f32,
        cube.iter().map(|p| p.y).sum::<f32>() / n as f32,
        cube.iter().map(|p| p.z).sum::<f32>() / n as f32,
    );
    assert!(cube_mean.0.abs() < 0.35 && cube_mean.1.abs() < 0.35 && cube_mean.2.abs() < 0.35, "cube centred: {cube_mean:?}");
    let cube_x_pos = cube.iter().filter(|p| p.x > 0.0).count() as f32 / n as f32;
    assert!((0.44..=0.56).contains(&cube_x_pos), "cube x>0 fraction ~0.5: {cube_x_pos}");
    let sphere_max_rad = sphere.iter().map(|p| p.length()).fold(0.0f32, f32::max);
    assert!(sphere_max_rad > 7.9, "sphere radius reaches 8.2: max {sphere_max_rad}");
    let ring_y_neg = ring.iter().filter(|p| p.y < 0.0).count() as f32 / n as f32;
    assert!((0.40..=0.60).contains(&ring_y_neg), "ring y<0 fraction ~0.5: {ring_y_neg}");
    println!("SHAPE STATS cube_mean=({:.3},{:.3},{:.3}) cube_x_pos={cube_x_pos:.3} sphere_max_rad={sphere_max_rad:.3} ring_y_neg={ring_y_neg:.3}", cube_mean.0, cube_mean.1, cube_mean.2);
    println!("SHAPE TEST PASS spiral_y={sp_y:.3} sphere_y={sph_y:.3} ring_y={ring_y:.3} ring_rad={ring_rad:.3} cube_out={cube_out:.3} travel={mean_travel:.2}");
}

#[cfg(not(target_arch = "wasm32"))]
fn galaxy_self_test() {
    // §83 regression test for the rand01 [0, 0.5) bug in generate_points /
    // generate_fog (same root cause as §81/§82). With the old half-range
    // draws: galaxy thickness (u1+u2-1) was always <= 0 (disk entirely on
    // one side of the plane, mean y = -0.28 in simulation), the size
    // factor was capped at 0.7 of its range, the shuffle never picked
    // j > i/2, and fog t stayed < 0.5 (radius capped ~6.0, the magenta
    // colour branch never ran). Every assert below fails on that
    // distribution and passes on the intended symmetric one.
    let pts = generate_points();
    let n = pts.len() as f32;
    let mean_y = pts.iter().map(|p| p.center.y).sum::<f32>() / n;
    let frac_y_pos = pts.iter().filter(|p| p.center.y > 0.0).count() as f32 / n;
    // Shuffle proxy: a point's horizontal radius hr = 9.5 * t^0.65 is a
    // strictly increasing function of its pre-shuffle index, so the
    // original first 2,000 points are exactly those with hr < 2.127.
    // A fair Fisher-Yates leaves ~half of them in the second half of
    // the shuffled vec; the old j <= i/2 shuffle does not.
    let early: Vec<usize> = pts
        .iter()
        .enumerate()
        .filter(|(_, p)| (p.center.x * p.center.x + p.center.z * p.center.z).sqrt() < 2.127)
        .map(|(idx, _)| idx)
        .collect();
    let early_second_half =
        early.iter().filter(|&&idx| idx >= pts.len() / 2).count() as f32 / early.len() as f32;
    let size_max = pts.iter().map(|p| p.size).fold(0.0f32, f32::max);
    let fog = generate_fog();
    let fog_r_max = fog
        .iter()
        .map(|p| (p.center.x * p.center.x + p.center.z * p.center.z).sqrt())
        .fold(0.0f32, f32::max);
    // Magenta-branch proxy from the real output: only the t >= 0.5
    // branch drives the green channel below 0.49 (it is 0.50 - 0.28k);
    // the t < 0.5 branch keeps g in [0.50, 0.95].
    let fog_magenta = fog.iter().filter(|p| p.color.g < 0.49).count();
    println!(
        "GALAXY STATS mean_y={mean_y:.4} frac_y_pos={frac_y_pos:.4} early_count={} early_second_half={early_second_half:.4} size_max={size_max:.4} fog_r_max={fog_r_max:.3} fog_magenta={fog_magenta}/{}",
        early.len(),
        fog.len()
    );
    assert!((0.44..=0.56).contains(&frac_y_pos), "galaxy y>0 fraction ~0.5: {frac_y_pos}");
    assert!(mean_y.abs() < 0.05, "galaxy mean y ~0: {mean_y}");
    assert!((0.40..=0.60).contains(&early_second_half), "shuffle spreads early points: {early_second_half}");
    assert!(fog_r_max > 8.5, "fog radius reaches 9.5: max {fog_r_max}");
    assert!(fog_magenta > 0, "fog magenta branch (t>=0.5) runs: {fog_magenta}");
    println!("GALAXY TEST PASS mean_y={mean_y:.4} frac_y_pos={frac_y_pos:.4} fog_r_max={fog_r_max:.3} fog_magenta={fog_magenta}");
}

// ---- Day 12 mini-game: Morph Match (procedural galaxy only) ----
// Key G starts a 5-round game on top of the Day 5 morph machinery:
// each round names a target shape; the player presses M to morph to
// it before the 12 s round timer runs out. Landing the target shape
// with the morph finished scores 100 + 10 per whole second left.
// The rules are pure functions so a native self-test can simulate a
// perfect game end to end; the game is off by default and never
// enters data / LIVE / player modes, so old behaviour is untouched.
const GAME_ROUNDS: u8 = 5;
const GAME_ROUND_SECS: f32 = 12.0;

// Deterministic target for a round: a shape different from the one
// currently shown (so a round always needs at least one M press).
// The draw uses the full-range gltf_rand01 (compare §84): the global
// rand01 only returns [0, 0.5), so pick stayed in {0, 1} and, after
// the +1 skip over current, shape 3 (cube) could never be a target.
fn game_target(round: u8, current: u8) -> u8 {
    let mut s: u64 = 0x6a09_e667_f3bc_c909 ^ (round as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let r = gltf_rand01(&mut s);
    let mut pick = (r * (SHAPE_COUNT as f32 - 1.0)) as u8 % (SHAPE_COUNT - 1);
    if pick >= current % SHAPE_COUNT {
        pick += 1;
    }
    pick % SHAPE_COUNT
}

fn game_round_score(time_left: f32) -> u32 {
    100 + (time_left.clamp(0.0, GAME_ROUND_SECS) * 10.0) as u32
}

#[cfg(not(target_arch = "wasm32"))]
fn game_self_test() {
    // a perfect game: every target differs from the current shape,
    // consecutive targets differ, and the score accumulates inside
    // the theoretical bounds (5 rounds x 100..220).
    let mut current: u8 = 0;
    let mut prev_target: Option<u8> = None;
    let mut total: u32 = 0;
    for round in 0..GAME_ROUNDS {
        let t = game_target(round, current);
        assert!(t != current, "round {round}: target {t} != current {current}");
        assert!(t < SHAPE_COUNT, "target in range");
        if let Some(p) = prev_target {
            assert!(t != p, "consecutive targets differ");
        }
        prev_target = Some(t);
        current = t; // player morphs to the target and lands it
        total += game_round_score(GAME_ROUND_SECS - 1.4); // morph time
    }
    assert!(total >= GAME_ROUNDS as u32 * 100, "score floor: {total}");
    assert!(total <= GAME_ROUNDS as u32 * 220, "score ceiling: {total}");
    // scoring rewards speed monotonically and clamps out-of-range time
    assert!(game_round_score(11.0) > game_round_score(5.0));
    assert!(game_round_score(5.0) > game_round_score(0.0));
    assert_eq!(game_round_score(0.0), 100);
    assert_eq!(game_round_score(99.0), game_round_score(GAME_ROUND_SECS));
    // target choice is deterministic
    assert_eq!(game_target(2, 1), game_target(2, 1));
    // coverage (compare §84): over a wide grid of rounds x currents,
    // every target differs from its current shape, stays in range,
    // and the target set covers ALL shapes -- cube (3) included. The
    // old half-range rand01 draw failed this: cube count was 0.
    let mut cover = [0u32; SHAPE_COUNT as usize];
    for round in 0..=20u8 {
        for current in 0..SHAPE_COUNT {
            let t = game_target(round, current);
            assert!(t != current, "grid round {round}: target {t} != current {current}");
            assert!(t < SHAPE_COUNT, "grid target in range");
            cover[t as usize] += 1;
        }
    }
    for (shape, &n) in cover.iter().enumerate() {
        assert!(n > 0, "shape {shape} is reachable as a target (count {n})");
    }
    println!("GAME TARGET COVERAGE spiral={} sphere={} ring={} cube={} (grid 21x4)", cover[0], cover[1], cover[2], cover[3]);
    println!("GAME TEST PASS rounds={GAME_ROUNDS} perfect_total={total} target0={}", game_target(0, 0));
}

// ---- Day 13 NEBULA v2: cinematic auto-tour (procedural only) ----
// Key T starts a hands-free tour that composes the three systems
// already shipped -- Day 4 hero presets, Day 5 shape-morph and
// Day 6 shader looks -- into a 6-step showcase: every TOUR_STEP_SECS
// the tour retargets the damped camera, morphs the shape and swaps
// the post look in one move. The step table is a pure function so a
// native self-test can verify the whole loop (coverage + variety)
// without a browser. Any manual input (drag, wheel, M/P/1-4) stops
// the tour instantly; T toggles it off; it never starts during the
// Morph Match game and never enters data / LIVE / player modes.
const TOUR_STEPS: usize = 6;
const TOUR_STEP_SECS: f32 = 6.0;
// (hero preset, shape, post look) per step
fn tour_step(step: usize) -> (u8, u8, u8) {
    match step % TOUR_STEPS {
        0 => (1, 0, 0), // home, spiral, original
        1 => (2, 0, 4), // core dive, spiral, vivid
        2 => (1, 1, 2), // home, sphere, dream
        3 => (4, 2, 1), // top-down, ring, cinema
        4 => (3, 3, 4), // edge-on, cube, vivid
        _ => (4, 0, 2), // top-down, spiral, dream
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn tour_self_test() {
    let mut shapes = std::collections::HashSet::new();
    let mut looks = std::collections::HashSet::new();
    let mut presets = std::collections::HashSet::new();
    let mut prev: Option<(u8, u8, u8)> = None;
    for s in 0..TOUR_STEPS {
        let (p, sh, lk) = tour_step(s);
        assert!(hero_preset(p).is_some(), "step {s} preset {p} valid");
        assert!(sh < SHAPE_COUNT, "step {s} shape in range");
        assert!(lk < 5, "step {s} look in range");
        if let Some(q) = prev {
            assert!(q != (p, sh, lk), "step {s} differs from previous");
            assert!(q.1 != sh || q.0 != p, "step {s} changes shape or camera");
        }
        prev = Some((p, sh, lk));
        shapes.insert(sh);
        looks.insert(lk);
        presets.insert(p);
    }
    // the loop showcases everything: all 4 shapes, all 4 presets,
    // at least 4 distinct looks, and wraps deterministically
    assert_eq!(shapes.len(), SHAPE_COUNT as usize, "tour covers all shapes");
    assert_eq!(presets.len(), 4, "tour covers all presets");
    assert!(looks.len() >= 4, "tour covers >=4 looks: {}", looks.len());
    assert_eq!(tour_step(TOUR_STEPS), tour_step(0), "tour wraps");
    assert!(TOUR_STEP_SECS >= 5.0, "steps are watchable");
    println!("TOUR TEST PASS steps={TOUR_STEPS} shapes={} presets={} looks={}", shapes.len(), presets.len(), looks.len());
}

// ---- Day 6 shader playground ----
// Five post-processing looks over the existing post pass; P cycles
// them, [ ] trim bloom and - = trim exposure on top of the look.
// Look 0 ("original") is exactly the pre-Day-6 hardcoded pipeline
// (bloom 0.55, threshold 0.72, exposure 1.5, vignette 0.55, grain
// 0.045, CA 0.012, saturation 1.0), so the default image is unchanged
// and every other look is a pure uniform change -- no new render path.
#[derive(Clone, Copy)]
struct PostLook {
    name: &'static str,
    bloom: f32,
    threshold: f32,
    exposure: f32,
    vig: f32,
    grain: f32,
    ca: f32,
    sat: f32,
}
const LOOK_COUNT: u8 = 5;
fn post_look(idx: u8) -> PostLook {
    match idx {
        1 => PostLook { name: "cinema", bloom: 0.35, threshold: 0.78, exposure: 1.35, vig: 0.75, grain: 0.070, ca: 0.008, sat: 0.85 },
        2 => PostLook { name: "dream", bloom: 1.10, threshold: 0.60, exposure: 1.65, vig: 0.35, grain: 0.020, ca: 0.020, sat: 1.15 },
        3 => PostLook { name: "mono", bloom: 0.45, threshold: 0.72, exposure: 1.50, vig: 0.65, grain: 0.060, ca: 0.000, sat: 0.00 },
        4 => PostLook { name: "vivid", bloom: 0.70, threshold: 0.68, exposure: 1.60, vig: 0.45, grain: 0.030, ca: 0.015, sat: 1.45 },
        _ => PostLook { name: "original", bloom: 0.55, threshold: 0.72, exposure: 1.50, vig: 0.55, grain: 0.045, ca: 0.012, sat: 1.00 },
    }
}
// Playground trims: [ ] adjust bloom, - = adjust exposure, clamped.
fn trim_clamp(v: f32, delta: f32, lo: f32, hi: f32) -> f32 {
    (v + delta).clamp(lo, hi)
}

#[cfg(not(target_arch = "wasm32"))]
fn playground_self_test() {
    let orig = post_look(0);
    // look 0 must reproduce the pre-Day-6 pipeline bit-for-bit in values
    assert_eq!(orig.name, "original");
    assert!(orig.bloom == 0.55 && orig.threshold == 0.72 && orig.exposure == 1.50
        && orig.vig == 0.55 && orig.grain == 0.045 && orig.ca == 0.012 && orig.sat == 1.00,
        "look 0 == legacy constants");
    let mut names = std::collections::HashSet::new();
    for i in 0..LOOK_COUNT {
        let l = post_look(i);
        assert!(names.insert(l.name), "look names unique");
        assert!(l.bloom >= 0.0 && l.bloom <= 1.5, "bloom sane");
        assert!(l.threshold > 0.3 && l.threshold < 0.95, "threshold sane");
        assert!(l.exposure >= 1.0 && l.exposure <= 2.0, "exposure sane");
        assert!(l.vig >= 0.0 && l.vig <= 1.0 && l.grain >= 0.0 && l.grain <= 0.1, "vig/grain sane");
        assert!(l.ca >= 0.0 && l.ca <= 0.03 && l.sat >= 0.0 && l.sat <= 1.6, "ca/sat sane");
        if i > 0 {
            let o = post_look(0);
            assert!(l.bloom != o.bloom || l.exposure != o.exposure || l.sat != o.sat || l.vig != o.vig,
                "look {i} differs from original");
        }
    }
    assert_eq!(post_look(3).sat, 0.0, "mono is monochrome");
    assert!(post_look(2).bloom > post_look(0).bloom, "dream blooms hardest");
    // trims clamp at both ends
    assert_eq!(trim_clamp(1.45, 0.1, 0.0, 1.5), 1.5);
    assert_eq!(trim_clamp(0.05, -0.1, 0.0, 1.5), 0.0);
    assert_eq!(trim_clamp(1.5, 0.1, 1.0, 2.0), 1.6);
    println!("PLAYGROUND TEST PASS looks={} orig=({:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{:.2})",
        LOOK_COUNT, orig.bloom, orig.threshold, orig.exposure, orig.vig, orig.grain, orig.ca, orig.sat);
}

// Shared GalaxyPoint record reader: 8 x f32 per point -- xyz, size,
// rgba. Used by the points.bin data mode and by the LIVE rulite bridge
// (points built by live queries in the page's JS). Returns None on any
// inconsistency so callers fall back safely.
fn points_from_f32(records: &[f32]) -> Option<Vec<GalaxyPoint>> {
    if records.is_empty() || records.len() % 8 != 0 {
        return None;
    }
    let count = records.len() / 8;
    if count > 1_000_000 {
        return None;
    }
    let mut pts = Vec::with_capacity(count);
    for rec in records.chunks_exact(8) {
        let (x, y, z, size) = (rec[0], rec[1], rec[2], rec[3]);
        let color = Color::new(rec[4], rec[5], rec[6], rec[7]);
        // sanity ranges matching what the generator emits; also guards
        // against a web 404 body ever being parsed as points
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return None;
        }
        if !(0.01..=1.0).contains(&size)
            || !(0.0..=1.05).contains(&color.r)
            || !(0.0..=1.05).contains(&color.g)
            || !(0.0..=1.05).contains(&color.b)
            || !(0.0..=1.0).contains(&color.a)
        {
            return None;
        }
        pts.push(GalaxyPoint { center: vec3(x, y, z), size, color });
    }
    Some(pts)
}

// Data mode (NEBULA x Movies): points.bin is a flat buffer of GalaxyPoint
// records, 8 x f32 little-endian each -- xyz, size, rgba -- produced
// offline from a real dataset aggregated by the rulite engine
// (see ../movies/build_movies.mjs). Returns None on any inconsistency so
// the caller falls back to the procedural galaxy.
fn parse_points_bin(bytes: &[u8]) -> Option<Vec<GalaxyPoint>> {
    // PB2 pilot (2026-12-20): quantized points format — magic "PTB2" +
    // u32 count + bbox min/max xyz (6 x f32) + size min/max (2 x f32),
    // header 40 B; per point 12 B: xyz u16 quantized over the bbox axis,
    // size u16 over [size_min, size_max], rgba u8 x4. Shipped only for
    // globe/globe.bin + movies/points.bin; every other file stays legacy.
    if bytes.len() >= 4 && &bytes[0..4] == b"PTB2" {
        return parse_points_pb2(bytes);
    }
    if bytes.len() < 32 || bytes.len() % 32 != 0 {
        return None;
    }
    let floats: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    points_from_f32(&floats)
}

// PB2 parser: strict validation — exact file length for the declared
// count, finite header ranges, and the dequantized records must pass the
// exact same sanity gate as legacy records (points_from_f32). Any
// inconsistency returns None so the caller falls back safely.
fn parse_points_pb2(bytes: &[u8]) -> Option<Vec<GalaxyPoint>> {
    if bytes.len() < 40 {
        return None;
    }
    let u32le = |o: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(o..o + 4)?.try_into().ok()?))
    };
    let f32le = |o: usize| -> Option<f32> { Some(f32::from_bits(u32le(o)?)) };
    let count = u32le(4)? as usize;
    if count == 0 || count > 1_000_000 {
        return None;
    }
    if bytes.len() != 40 + count * 12 {
        return None;
    }
    let mut min = [0.0f32; 3];
    let mut max = [0.0f32; 3];
    for a in 0..3 {
        min[a] = f32le(8 + a * 4)?;
        max[a] = f32le(20 + a * 4)?;
        if !min[a].is_finite() || !max[a].is_finite() || min[a] > max[a] {
            return None;
        }
    }
    let (size_min, size_max) = (f32le(32)?, f32le(36)?);
    if !size_min.is_finite() || !size_max.is_finite() || size_min > size_max {
        return None;
    }
    let deq = |q: u16, lo: f32, hi: f32| -> f32 {
        if hi == lo {
            lo
        } else {
            lo + (q as f32 / 65535.0) * (hi - lo)
        }
    };
    let mut records: Vec<f32> = Vec::with_capacity(count * 8);
    for i in 0..count {
        let o = 40 + i * 12;
        let q = |k: usize| -> u16 {
            u16::from_le_bytes(bytes[o + k * 2..o + k * 2 + 2].try_into().unwrap())
        };
        records.push(deq(q(0), min[0], max[0]));
        records.push(deq(q(1), min[1], max[1]));
        records.push(deq(q(2), min[2], max[2]));
        records.push(deq(q(3), size_min, size_max));
        for c in 0..4 {
            records.push(bytes[o + 8 + c] as f32 / 255.0);
        }
    }
    // points_from_f32 re-checks finiteness + size/colour ranges per point
    points_from_f32(&records)
}

// ---- PB2 pilot: native self-test over a PB2 file vs its legacy twin ----
// NEBULA_PB2_FILE=<pb2> NEBULA_PB2_LEGACY_FILE=<legacy>: both must parse
// to the same count and every field of every point must agree within
// half a quantization step (xyz/size) or half an LSB (rgba).
#[cfg(not(target_arch = "wasm32"))]
fn pb2_self_test() {
    let pb2_path = std::env::var("NEBULA_PB2_FILE").unwrap();
    let legacy_path = std::env::var("NEBULA_PB2_LEGACY_FILE").unwrap();
    let pb2 = parse_points_bin(&std::fs::read(&pb2_path).expect("pb2 readable"))
        .expect("pb2 parses");
    let legacy = parse_points_bin(&std::fs::read(&legacy_path).expect("legacy readable"))
        .expect("legacy parses");
    assert_eq!(pb2.len(), legacy.len(), "pb2 count == legacy count");
    let (mut mx, mut my, mut mz, mut ms, mut mc) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (a, b) in pb2.iter().zip(legacy.iter()) {
        mx = mx.max((a.center.x - b.center.x).abs());
        my = my.max((a.center.y - b.center.y).abs());
        mz = mz.max((a.center.z - b.center.z).abs());
        ms = ms.max((a.size - b.size).abs());
        mc = mc
            .max((a.color.r - b.color.r).abs())
            .max((a.color.g - b.color.g).abs())
            .max((a.color.b - b.color.b).abs())
            .max((a.color.a - b.color.a).abs());
    }
    // Per-file half-step bounds read from the PB2 header itself (bbox /
    // size ranges), plus f32 dequantization slack (~2 ulp at these
    // magnitudes). The pilot hardcoded 1.4e-4 from its two files' spans
    // (<= 17); the 2026-12-20 rollout files span up to ~22.8, where the
    // true half step is up to ~1.75e-4 — the old bound false-failed
    // correct parses. The independent Python decoder checks the same
    // per-file half steps in f64.
    let hdr = std::fs::read(&pb2_path).expect("pb2 re-readable");
    let f32_at = |o: usize| f32::from_le_bytes(hdr[o..o + 4].try_into().unwrap());
    let half = |a: usize, b: usize| (f32_at(b) - f32_at(a)) as f64 / 65535.0 / 2.0 + 4e-6;
    let (hx, hy, hz) = (half(8, 20), half(12, 24), half(16, 28));
    let hs = (f32_at(36) - f32_at(32)) as f64 / 65535.0 / 2.0 + 1e-7;
    assert!(
        (mx as f64) <= hx && (my as f64) <= hy && (mz as f64) <= hz,
        "xyz err {mx} {my} {mz} vs half-steps {hx} {hy} {hz}"
    );
    assert!((ms as f64) <= hs, "size err {ms} vs half-step {hs}");
    assert!(mc <= 0.5 / 255.0 + 1e-6, "rgba err {mc}");
    println!(
        "PB2 TEST PASS total={} first=({:.4},{:.4},{:.4}) max_err xyz=({mx:.2e},{my:.2e},{mz:.2e}) size={ms:.2e} rgba={mc:.2e}",
        pb2.len(), pb2[0].center.x, pb2[0].center.y, pb2[0].center.z
    );
}

// ---- Day 8 glTF spike: minimal in-app GLB loader ----
// Scope (measured, see compare.html): static geometry only — GLB
// container, POSITION f32 accessors + u8/u16/u32 indices, merged
// across primitives. NO PBR/materials/textures/skinning/animation:
// that stays the recorded Bevy switch trigger. The mesh is turned
// into a NEBULA point cloud by area-weighted surface sampling, so any
// static GLB dropped next to the page renders in the house style.
// Returns None on any inconsistency -> caller falls back safely.
struct GlbMesh {
    positions: Vec<f32>, // xyz triples, raw model units
    indices: Vec<u32>,
}

fn glb_json_numbers_after<'a>(json: &'a str, key: &str) -> Vec<f64> {
    // every `key: <number>` occurrence, in order (used for POSITION /
    // indices accessor indices inside mesh primitives)
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = json[from..].find(key) {
        let at = from + rel + key.len();
        let rest = &json[at..];
        if let Some(colon) = rest.find(':') {
            let tail = rest[colon + 1..].trim_start();
            let num: String = tail
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '.')
                .collect();
            if let Ok(v) = num.parse::<f64>() {
                out.push(v);
            }
        }
        from = at;
    }
    out
}

fn glb_json_objects(json: &str, key: &str) -> Vec<String> {
    // the {...} objects of the array stored under `key`, in order
    let mut out = Vec::new();
    let Some(krel) = json.find(key) else { return out };
    let rest = &json[krel + key.len()..];
    let Some(brel) = rest.find('[') else { return out };
    let arr = &rest[brel..];
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, c) in arr.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(arr[s..=i].to_string());
                    }
                }
            }
            ']' if depth == 0 => break,
            _ => {}
        }
    }
    out
}

fn glb_obj_num(obj: &str, key: &str) -> Option<f64> {
    let rel = obj.find(key)?;
    let rest = &obj[rel + key.len()..];
    let colon = rest.find(':')?;
    let tail = rest[colon + 1..].trim_start();
    let num: String = tail
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '.')
        .collect();
    num.parse::<f64>().ok()
}

fn parse_glb(bytes: &[u8]) -> Option<GlbMesh> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return None;
    }
    let u32le = |o: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(o..o + 4)?.try_into().ok()?))
    };
    if u32le(4)? != 2 {
        return None;
    }
    let json_len = u32le(12)? as usize;
    if &bytes.get(16..20)? != b"JSON" {
        return None;
    }
    let json = std::str::from_utf8(bytes.get(20..20 + json_len)?).ok()?;
    let bin_at = 20 + json_len;
    let bin_len = u32le(bin_at)? as usize;
    if &bytes.get(bin_at + 4..bin_at + 8)? != b"BIN\0" {
        return None;
    }
    let bin = bytes.get(bin_at + 8..bin_at + 8 + bin_len)?;

    // accessors + bufferViews as (bufferView, byteOffset, componentType, count)
    let mut accessors: Vec<(usize, usize, u32, usize)> = Vec::new();
    for obj in glb_json_objects(json, "\"accessors\"") {
        accessors.push((
            glb_obj_num(&obj, "\"bufferView\"")? as usize,
            glb_obj_num(&obj, "\"byteOffset\"").unwrap_or(0.0) as usize,
            glb_obj_num(&obj, "\"componentType\"")? as u32,
            glb_obj_num(&obj, "\"count\"")? as usize,
        ));
    }
    let mut views: Vec<(usize, usize)> = Vec::new(); // (byteOffset, byteLength)
    for obj in glb_json_objects(json, "\"bufferViews\"") {
        views.push((
            glb_obj_num(&obj, "\"byteOffset\"").unwrap_or(0.0) as usize,
            glb_obj_num(&obj, "\"byteLength\"")? as usize,
        ));
    }
    let pos_accs = glb_json_numbers_after(json, "\"POSITION\"");
    let idx_accs = glb_json_numbers_after(json, "\"indices\"");
    if pos_accs.is_empty() || pos_accs.len() != idx_accs.len() && !idx_accs.is_empty() {
        // primitives without indices are allowed only if ALL lack them
        if !(idx_accs.is_empty()) {
            return None;
        }
    }
    let mut positions: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (pi, pacc) in pos_accs.iter().enumerate() {
        let (bv, aoff, ct, count) = *accessors.get(*pacc as usize)?;
        if ct != 5126 {
            return None; // POSITION must be f32 VEC3 in this spike
        }
        let (voff, _vlen) = *views.get(bv)?;
        let base = voff + aoff;
        let vbase = positions.len() / 3;
        for i in 0..count * 3 {
            let o = base + i * 4;
            positions.push(f32::from_le_bytes(bin.get(o..o + 4)?.try_into().ok()?));
        }
        if let Some(iacc) = idx_accs.get(pi) {
            let (ibv, iaoff, ict, icount) = *accessors.get(*iacc as usize)?;
            let (ioff, _ilen) = *views.get(ibv)?;
            let ibase = ioff + iaoff;
            for i in 0..icount {
                let v = match ict {
                    5123 => {
                        let o = ibase + i * 2;
                        u16::from_le_bytes(bin.get(o..o + 2)?.try_into().ok()?) as u32
                    }
                    5125 => {
                        let o = ibase + i * 4;
                        u32::from_le_bytes(bin.get(o..o + 4)?.try_into().ok()?)
                    }
                    5121 => *bin.get(ibase + i)? as u32,
                    _ => return None,
                };
                indices.push(vbase as u32 + v);
            }
        } else {
            for i in 0..count {
                indices.push(vbase as u32 + i as u32);
            }
        }
    }
    if positions.len() < 9 || indices.len() < 3 || !positions.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(GlbMesh { positions, indices })
}

// Day 9 configurator (glTF mode): a "finish" is a colour ramp over a
// point's relative radius (centre distance / 7.5, the normalised model
// radius). Finish 0 reproduces the Day 8 ramp value-for-value, so the
// default glTF image is unchanged; C cycles finishes, S cycles the
// point-size steps, both recomputed from the untouched base points.
const FINISH_COUNT: u8 = 4;
fn finish_name(idx: u8) -> &'static str {
    match idx {
        1 => "ember",
        2 => "ice",
        3 => "gold",
        _ => "nebula",
    }
}
fn finish_color(idx: u8, rel: f32) -> Color {
    let rel = rel.clamp(0.0, 1.0);
    match idx {
        1 => {
            if rel < 0.5 {
                let k = rel * 2.0;
                Color::new(1.0, 0.96 - 0.30 * k, 0.88 - 0.68 * k, 0.45)
            } else {
                let k = (rel - 0.5) * 2.0;
                Color::new(1.0 - 0.15 * k, 0.66 - 0.46 * k, 0.20 - 0.12 * k, 0.45)
            }
        }
        2 => {
            if rel < 0.5 {
                let k = rel * 2.0;
                Color::new(0.90 - 0.55 * k, 0.98 - 0.18 * k, 1.0, 0.45)
            } else {
                let k = (rel - 0.5) * 2.0;
                Color::new(0.35 - 0.20 * k, 0.80 - 0.45 * k, 1.0 - 0.30 * k, 0.45)
            }
        }
        3 => {
            if rel < 0.5 {
                let k = rel * 2.0;
                Color::new(1.0, 0.92 - 0.10 * k, 0.70 - 0.35 * k, 0.45)
            } else {
                let k = (rel - 0.5) * 2.0;
                Color::new(1.0 - 0.25 * k, 0.82 - 0.30 * k, 0.35 - 0.25 * k, 0.45)
            }
        }
        _ => {
            if rel < 0.5 {
                let k = rel * 2.0;
                Color::new(0.92 - 0.25 * k, 0.95 - 0.45 * k, 1.0, 0.45)
            } else {
                let k = (rel - 0.5) * 2.0;
                Color::new(0.67 + 0.33 * k, 0.50 - 0.28 * k, 1.0 - 0.25 * k, 0.45)
            }
        }
    }
}
const SIZE_STEPS: [f32; 4] = [0.7, 1.0, 1.5, 2.2];
fn apply_config(base: &[GalaxyPoint], finish: u8, size_idx: usize) -> Vec<GalaxyPoint> {
    let scale = SIZE_STEPS[size_idx % SIZE_STEPS.len()];
    base.iter()
        .map(|p| GalaxyPoint {
            center: p.center,
            size: p.size * scale,
            color: finish_color(finish, p.center.length() / 7.5),
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn config_self_test() {
    // finish 0 must equal the Day 8 inline ramp value-for-value
    for rel in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        let legacy = if rel < 0.5 {
            let k = rel * 2.0;
            Color::new(0.92 - 0.25 * k, 0.95 - 0.45 * k, 1.0, 0.45)
        } else {
            let k = (rel - 0.5) * 2.0;
            Color::new(0.67 + 0.33 * k, 0.50 - 0.28 * k, 1.0 - 0.25 * k, 0.45)
        };
        let c = finish_color(0, rel);
        assert!(c.r == legacy.r && c.g == legacy.g && c.b == legacy.b && c.a == legacy.a, "finish 0 == legacy at rel {rel}");
    }
    let mut names = std::collections::HashSet::new();
    for i in 0..FINISH_COUNT {
        assert!(names.insert(finish_name(i)), "finish names unique");
        if i > 0 {
            let (a, b) = (finish_color(0, 0.75), finish_color(i, 0.75));
            assert!(a.r != b.r || a.g != b.g || a.b != b.b, "finish {i} differs from nebula");
        }
    }
    // apply_config: positions untouched float-for-float, sizes scaled,
    // colours come from the finish ramp at the point's own radius
    let base = vec![
        GalaxyPoint { center: vec3(3.0, 0.0, 0.0), size: 0.10, color: Color::new(0.0, 0.0, 0.0, 0.45) },
        GalaxyPoint { center: vec3(0.0, -6.0, 0.0), size: 0.14, color: Color::new(0.0, 0.0, 0.0, 0.45) },
    ];
    let out = apply_config(&base, 1, 2);
    assert_eq!(out.len(), 2);
    assert!(out[0].center == base[0].center && out[1].center == base[1].center, "positions preserved");
    assert!((out[0].size - 0.15).abs() < 1e-6 && (out[1].size - 0.21).abs() < 1e-6, "size x1.5");
    let e = finish_color(1, 0.4);
    assert!(out[0].color.r == e.r && out[0].color.g == e.g && out[0].color.b == e.b, "colour from finish");
    let id = apply_config(&base, 0, 1);
    assert!(id[0].size == base[0].size, "size step 1 is identity");
    println!("CONFIG TEST PASS finishes={} sizes={:?}", FINISH_COUNT, SIZE_STEPS);
}

// Full-range RNG for glTF surface sampling ONLY (2026-12-19, compare
// §81): same LCG as hard_rand, scaled by 2^31, so it covers [0, 1).
// The old global rand01 only returned [0, 0.5) — fine for the galaxy
// modes built and screenshot-verified on it, but wrong here: pick
// never reached the second half of the cumulative-area table and
// r1/r2 covered only half the barycentric range. rand01 was removed
// in §88: it had 0 callers left after every call site moved to
// gltf_rand01 in §81–§84; every other mode keeps its distribution.
fn gltf_rand01(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 33) as u32) as f32 / 2147483648.0
}

// Area-weighted surface sampling -> MAX_POINTS GalaxyPoints, centred
// and scaled so the model's largest extent spans ~15 world units.
// Colour = the galaxy ramp by relative radius; deterministic RNG.
fn glb_to_points(mesh: &GlbMesh) -> Vec<GalaxyPoint> {
    let n = mesh.positions.len() / 3;
    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in 0..n {
        for k in 0..3 {
            mn[k] = mn[k].min(mesh.positions[i * 3 + k]);
            mx[k] = mx[k].max(mesh.positions[i * 3 + k]);
        }
    }
    let center = vec3((mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0);
    let extent = ((mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2])).max(1e-6);
    let scale = 15.0 / extent;
    let vert = |i: u32| -> Vec3 {
        let j = (i as usize) * 3;
        (vec3(mesh.positions[j], mesh.positions[j + 1], mesh.positions[j + 2]) - center) * scale
    };
    // cumulative triangle areas
    let tris = mesh.indices.len() / 3;
    let mut cum: Vec<f32> = Vec::with_capacity(tris);
    let mut total = 0.0f32;
    for t in 0..tris {
        let (a, b, c) = (vert(mesh.indices[t * 3]), vert(mesh.indices[t * 3 + 1]), vert(mesh.indices[t * 3 + 2]));
        total += (b - a).cross(c - a).length() * 0.5;
        cum.push(total);
    }
    let mut rng: u64 = 0x51_7c_c1_b7_27_22_0a_95;
    let mut pts = Vec::with_capacity(MAX_POINTS);
    for _ in 0..MAX_POINTS {
        let pick = gltf_rand01(&mut rng) * total;
        let t = cum.partition_point(|&c| c < pick).min(tris - 1);
        let (a, b, c) = (vert(mesh.indices[t * 3]), vert(mesh.indices[t * 3 + 1]), vert(mesh.indices[t * 3 + 2]));
        let (r1, r2) = (gltf_rand01(&mut rng), gltf_rand01(&mut rng));
        let sq = r1.sqrt();
        let p = a * (1.0 - sq) + b * (sq * (1.0 - r2)) + c * (sq * r2);
        let rel = (p.length() / 7.5).clamp(0.0, 1.0);
        let color = finish_color(0, rel);
        pts.push(GalaxyPoint { center: p, size: 0.05 + 0.09 * gltf_rand01(&mut rng), color });
    }
    pts
}

fn parse_glb_points(bytes: &[u8]) -> Option<Vec<GalaxyPoint>> {
    let mesh = parse_glb(bytes)?;
    Some(glb_to_points(&mesh))
}

#[cfg(not(target_arch = "wasm32"))]
fn gltf_self_test() {
    // NEBULA_GLTF_FILE points at a GLB; prints stats the harness
    // compares against an independent Node reference parse.
    let path = std::env::var("NEBULA_GLTF_FILE").expect("NEBULA_GLTF_FILE set");
    let bytes = std::fs::read(&path).expect("read glb");
    let mesh = parse_glb(&bytes).expect("parse glb");
    let n = mesh.positions.len() / 3;
    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in 0..n {
        for k in 0..3 {
            mn[k] = mn[k].min(mesh.positions[i * 3 + k]);
            mx[k] = mx[k].max(mesh.positions[i * 3 + k]);
        }
    }
    let pts = glb_to_points(&mesh);
    assert_eq!(pts.len(), MAX_POINTS);
    assert!(pts.iter().all(|p| p.center.is_finite() && p.center.length() <= 7.6));
    println!(
        "GLTF TEST PASS verts={} tris={} sampled={} bbox=({:.4},{:.4},{:.4})..({:.4},{:.4},{:.4})",
        n,
        mesh.indices.len() / 3,
        pts.len(),
        mn[0], mn[1], mn[2], mx[0], mx[1], mx[2]
    );
}

// ---- Day 11 globe audio-reactive: synthesized band levels ----
// A deterministic 8-second, 120 BPM loop analysed into bass/mid/treble
// levels in [0, 1] — a pure function of time, so the native self-test
// can pin its behaviour exactly and screenshots can pin a beat phase
// (NEBULA_TEST_AUDIO_T). The patterns mimic a dance loop: kick on every
// beat (0.5 s), a 16-step bassline amplitude pattern, a snare-like mid
// transient on odd beats, off-beat hats in the treble, and a slow pad
// swell in the mid over the whole loop. No audio is played by the app
// itself; a future page-side WebAudio analyser can feed the same three
// bands through the same uniforms.
fn audio_bands(t: f32) -> (f32, f32, f32) {
    let t = t.rem_euclid(8.0);
    let beat = (t / 0.5).floor();
    let frac = (t / 0.5).fract();
    let kick = (-6.0 * frac).exp();
    const BASSLINE: [f32; 16] = [
        1.0, 0.55, 0.8, 0.55, 0.9, 0.55, 0.75, 0.6, 1.0, 0.55, 0.85, 0.55, 0.7, 0.6, 0.9, 0.65,
    ];
    let step = (beat as usize) % 16;
    let bass = (0.25 + 0.75 * kick) * BASSLINE[step];
    let snare = if (beat as i32) % 2 == 1 { (-10.0 * frac).exp() } else { 0.0 };
    let pad = 0.45 + 0.30 * (std::f32::consts::TAU * t / 8.0).sin();
    let mid = pad * 0.6 + snare * 0.55;
    let hat_frac = (frac + 0.5).fract();
    let hat = (-14.0 * hat_frac).exp();
    let sparkle = 0.5 + 0.5 * (std::f32::consts::TAU * t * 2.0 + step as f32).sin();
    let treble = hat * 0.75 + sparkle * 0.25 * kick;
    (
        bass.clamp(0.0, 1.0),
        mid.clamp(0.0, 1.0),
        treble.clamp(0.0, 1.0),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn audio_self_test() {
    let (mut sum_bass, mut max_bass, mut max_treb) = (0.0f32, 0.0f32, 0.0f32);
    let mut n = 0usize;
    let mut t = 0.0f32;
    while t < 8.0 {
        let (b, m, tr) = audio_bands(t);
        assert!((0.0..=1.0).contains(&b) && (0.0..=1.0).contains(&m) && (0.0..=1.0).contains(&tr));
        sum_bass += b;
        max_bass = max_bass.max(b);
        max_treb = max_treb.max(tr);
        n += 1;
        t += 0.01;
    }
    let mean_bass = sum_bass / n as f32;
    // kick decay: just after a beat the bass must dwarf the tail
    assert!(audio_bands(0.02).0 > audio_bands(0.45).0 + 0.3, "kick decay");
    assert!(mean_bass > 0.15, "mean bass {mean_bass}");
    assert!(max_treb > 0.5, "treble peak {max_treb}");
    // the loop is exactly periodic with 8 s
    for probe in [0.13f32, 1.77, 3.99, 7.5] {
        let a = audio_bands(probe);
        let b = audio_bands(probe + 8.0);
        // f32 tolerance: rem_euclid + sin of large arguments is not
        // bit-exact across the loop boundary, but must agree to ~1e-3
        assert!((a.0 - b.0).abs() < 2e-3 && (a.1 - b.1).abs() < 2e-3 && (a.2 - b.2).abs() < 2e-3);
    }
    println!("AUDIO TEST PASS bass_mean={mean_bass:.3} bass_peak={max_bass:.3} treb_peak={max_treb:.3}");
}

// ---- Day 10 globe: native self-test over the shipped globe.bin ----
// Land points (size 0.055..0.095, alpha 0.9) sit on R=7.5 +/- 0.03;
// ocean shell points (size 0.03, alpha 0.16) on R=7.42 exactly.
// The generator's sampling stats (land fraction, per-region counts)
// are verified in Node (see ../globe/gen_globe.mjs + globe-meta.json);
// this test pins the shipped file's geometry to that contract.
#[cfg(not(target_arch = "wasm32"))]
fn globe_self_test() {
    let path = std::env::var("NEBULA_GLOBE_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("globe.bin readable");
    let pts = parse_points_bin(&bytes).expect("globe.bin parses");
    assert_eq!(pts.len(), 20_000, "globe point count");
    let (mut land, mut ocean) = (0usize, 0usize);
    for p in &pts {
        let r = p.center.length();
        if p.size > 0.04 {
            land += 1;
            assert!((7.44..=7.56).contains(&r), "land radius {r}");
            assert!((p.color.a - 0.9).abs() < 1e-6, "land alpha");
        } else {
            ocean += 1;
            assert!((7.41..=7.43).contains(&r), "ocean radius {r}");
        }
    }
    assert_eq!(land, 16_000, "land points");
    assert_eq!(ocean, 4_000, "ocean points");
    println!("GLOBE TEST PASS land={land} ocean={ocean} total={}", pts.len());
}

// ---- HYG Stars: native self-test over the shipped stars.bin ----
// Contract of ../stars/gen_stars.py: exactly 20,000 points (brightest of
// the catalog, mag ascending so auto-quality sheds the faintest first),
// every radius in (0, 9.5], sizes in [0.03, 0.18], alpha 0.55.
#[cfg(not(target_arch = "wasm32"))]
fn stars_self_test() {
    let path = std::env::var("NEBULA_STARS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("stars.bin readable");
    let pts = parse_points_bin(&bytes).expect("stars.bin parses");
    assert_eq!(pts.len(), 20_000, "stars point count");
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 9.51, "star radius {r}");
        assert!((0.03..=0.18).contains(&p.size), "star size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "star alpha");
        max_r = max_r.max(r);
    }
    // brightest first: the first point (Sirius, mag -1.44) has the
    // largest size of the whole file
    let max_size = pts.iter().map(|p| p.size).fold(0.0f32, f32::max);
    assert!((pts[0].size - max_size).abs() < 1e-6, "brightest first");
    println!("STARS TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Lichess Chess: native self-test over the shipped chess.bin ----
// Contract of ../chess/gen_chess.py: exactly 20,000 points (every 25th
// game of the 500k slice, sorted by min-Elo desc), sizes in [0.03, 0.16],
// alpha 0.55, colours exactly one of the four result colours, centres
// on a Fibonacci-sphere shell (centres at 8.2, jitter sigma <= 0.89,
// gaussian tail measured max radius 11.x on the shipped file; bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn chess_self_test() {
    let path = std::env::var("NEBULA_CHESS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("chess.bin readable");
    let pts = parse_points_bin(&bytes).expect("chess.bin parses");
    assert_eq!(pts.len(), 20_000, "chess point count");
    let cols: [(f32, f32, f32); 4] = [
        (0.72, 0.84, 1.0),
        (1.0, 0.42, 0.72),
        (0.60, 0.48, 0.95),
        (0.62, 0.62, 0.62),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "chess radius {r}");
        assert!((0.03..=0.161).contains(&p.size), "chess size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "chess alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "chess colour not a result colour"
        );
        max_r = max_r.max(r);
    }
    println!("CHESS TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- WordNet: native self-test over the shipped wordnet.bin ----
// Contract of ../wordnet/gen_wordnet.py: exactly 20,000 points (the
// most-connected synsets of WordNet 3.0), sizes in [0.03, 0.16], alpha
// 0.55, colours exactly one of the four part-of-speech colours, cluster
// centres on a Fibonacci-sphere shell (centres at 8.2, jitter sigma
// <= 0.89; bound 12 as in the chess contract).
#[cfg(not(target_arch = "wasm32"))]
fn wordnet_self_test() {
    let path = std::env::var("NEBULA_WORDNET_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("wordnet.bin readable");
    let pts = parse_points_bin(&bytes).expect("wordnet.bin parses");
    assert_eq!(pts.len(), 20_000, "wordnet point count");
    let cols: [(f32, f32, f32); 4] = [
        (0.72, 0.84, 1.0),
        (1.0, 0.42, 0.72),
        (0.60, 0.48, 0.95),
        (0.55, 0.95, 0.65),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "wordnet radius {r}");
        assert!((0.03..=0.161).contains(&p.size), "wordnet size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "wordnet alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "wordnet colour not a POS colour"
        );
        max_r = max_r.max(r);
    }
    println!("WORDNET TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- ABO: native self-test over the shipped abo.bin ----
// Contract of ../abo/gen_abo.py: exactly 20,000 points (all 7,960
// has-3D listings first by vertex count desc, then the rest by
// information score), sizes in [0.03, 0.16], alpha 0.55, colours
// exactly one of the 12 cluster palette colours, cluster centres on
// a Fibonacci-sphere shell (centres at 8.2, jitter sigma <= 0.89;
// bound 12 as in the chess/wordnet contract).
#[cfg(not(target_arch = "wasm32"))]
fn abo_self_test() {
    let path = std::env::var("NEBULA_ABO_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("abo.bin readable");
    let pts = parse_points_bin(&bytes).expect("abo.bin parses");
    assert_eq!(pts.len(), 20_000, "abo point count");
    let cols: [(f32, f32, f32); 12] = [
        (0.72, 0.84, 1.0),
        (1.0, 0.42, 0.72),
        (0.60, 0.48, 0.95),
        (0.55, 0.95, 0.65),
        (1.0, 0.75, 0.35),
        (0.35, 0.85, 0.95),
        (0.95, 0.55, 0.40),
        (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.0),
        (1.0, 0.55, 0.85),
        (0.50, 0.90, 0.80),
        (0.90, 0.80, 0.55),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "abo radius {r}");
        assert!((0.03..=0.161).contains(&p.size), "abo size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "abo alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "abo colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("ABO TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- ASMR: native self-test over the shipped asmr.bin ----
// Contract of ../asmr/gen_asmr.py: exactly 240 points (the whole
// FSD50K trigger slice, one point per clip), sizes in [0.10, 0.42],
// alpha 0.55, colours exactly one of the 20 primary-class palette
// colours, cluster centres on a Fibonacci-sphere shell (centres at
// 8.2, jitter sigma <= 0.89; bound 12 as in the chess contract).
#[cfg(not(target_arch = "wasm32"))]
fn asmr_self_test() {
    let path = std::env::var("NEBULA_ASMR_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("asmr.bin readable");
    let pts = parse_points_bin(&bytes).expect("asmr.bin parses");
    assert_eq!(pts.len(), 240, "asmr point count");
    let cols: [(f32, f32, f32); 20] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "asmr radius {r}");
        assert!((0.10..=0.421).contains(&p.size), "asmr size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "asmr alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "asmr colour not a class palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("ASMR TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Poly Haven: native self-test over the shipped poly.bin ----
// Contract of ../polyhaven/gen_poly.py: exactly 2,400 points (every
// asset in the Poly Haven API list = 1 point), sizes in [0.05, 0.18],
// alpha 0.55, colours exactly one of the 20 cluster palette colours or
// the grey "other categories" colour, radial clamp 11.9 in the
// generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn poly_self_test() {
    let path = std::env::var("NEBULA_POLY_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("poly.bin readable");
    let pts = parse_points_bin(&bytes).expect("poly.bin parses");
    assert_eq!(pts.len(), 2_400, "poly point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "poly radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "poly size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "poly alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "poly colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("POLY TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- The Met: native self-test over the shipped met.bin ----
// Contract of ../met/gen_met.py: exactly 20,000 points (round-robin
// selection across the 19 departments of the Met Open Access CSV),
// sizes in {0.06, 0.10, 0.16} (highlight 0.16 / public-domain 0.10 /
// other 0.06), alpha 0.55, colours exactly one of the 20 cluster
// palette colours or the grey overflow colour, radial clamp 11.9 in
// the generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn met_self_test() {
    let path = std::env::var("NEBULA_MET_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("met.bin readable");
    let pts = parse_points_bin(&bytes).expect("met.bin parses");
    assert_eq!(pts.len(), 20_000, "met point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "met radius {r}");
        assert!((0.059..=0.161).contains(&p.size), "met size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "met alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "met colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("MET TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Hugging Face: native self-test over the shipped hf.bin ----
// Contract of ../hf/gen_hf.py: exactly 20,000 points (ALL of the top
// 20,000 HF Hub models by downloads, round-robin across the 25
// pipeline_tag clusters: top 24 tags + "other"), sizes
// 0.05 + 0.015*log10(max(downloads,1)) clamped to [0.05, 0.18],
// alpha 0.55, colours exactly one of the 20 cluster palette colours
// (cluster rank mod 20) or the grey "other" colour, radial clamp 11.9
// in the generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn hf_self_test() {
    let path = std::env::var("NEBULA_HF_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("hf.bin readable");
    let pts = parse_points_bin(&bytes).expect("hf.bin parses");
    assert_eq!(pts.len(), 20_000, "hf point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "hf radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "hf size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "hf alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "hf colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("HF TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Crossref: native self-test over the shipped crossref.bin ----
// Contract of ../crossref/gen_crossref.py: exactly 20,000 points (ALL
// of the top 20,000 Crossref works by is-referenced-by-count,
// round-robin across the 25 publisher clusters: top 24 publishers +
// "other"), sizes 0.05 + 0.015*log10(max(citations,1)) clamped to
// [0.05, 0.18], alpha 0.55, colours exactly one of the 20 cluster
// palette colours (cluster rank mod 20) or the grey "other" colour,
// radial clamp 11.9 in the generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn crossref_self_test() {
    let path = std::env::var("NEBULA_CROSSREF_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("crossref.bin readable");
    let pts = parse_points_bin(&bytes).expect("crossref.bin parses");
    assert_eq!(pts.len(), 20_000, "crossref point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "crossref radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "crossref size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "crossref alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "crossref colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("CROSSREF TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Airports: native self-test over the shipped airports.bin ----
// Contract of ../airports/gen_airports.py: exactly 20,000 points
// (selection documented there) at TRUE lon/lat directions on the
// R=7.5 sphere; sizes by type rank in {0.05..0.16}; alpha 0.55;
// colours exactly one of the 7 type palette colours.
#[cfg(not(target_arch = "wasm32"))]
fn airports_self_test() {
    let path = std::env::var("NEBULA_AIRPORTS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("airports.bin readable");
    let pts = parse_points_bin(&bytes).expect("airports.bin parses");
    assert_eq!(pts.len(), 20_000, "airports point count");
    let cols: [(f32, f32, f32); 7] = [
        (1.00, 0.85, 0.35), (0.55, 0.85, 1.00), (0.55, 0.95, 0.65), (1.00, 0.55, 0.85),
        (0.35, 0.85, 0.95), (1.00, 0.65, 0.35), (0.55, 0.55, 0.60),
    ];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "airports radius {r}");
        assert!((0.049..=0.161).contains(&p.size), "airports size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "airports alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "airports colour not a type palette colour"
        );
    }
    println!("AIRPORTS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Cities: native self-test over the shipped cities.bin ----
// Contract of ../cities/gen_cities.py: exactly 20,000 points
// (selection documented there) at TRUE lon/lat directions on the
// R=7.5 sphere; sizes clamp(-0.02 + 0.025*log10(pop)) in [0.06, 0.18];
// alpha 0.55; colours exactly one of the 4 population-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn cities_self_test() {
    let path = std::env::var("NEBULA_CITIES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("cities.bin readable");
    let pts = parse_points_bin(&bytes).expect("cities.bin parses");
    assert_eq!(pts.len(), 20_000, "cities point count");
    let cols: [(f32, f32, f32); 4] = [
        (1.00, 0.85, 0.35), (1.00, 0.55, 0.35), (0.55, 0.85, 1.00), (0.55, 0.95, 0.65),
    ];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "cities radius {r}");
        assert!((0.059..=0.181).contains(&p.size), "cities size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "cities alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "cities colour not a population-tier palette colour"
        );
    }
    println!("CITIES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Power: native self-test over the shipped power.bin ----
// Contract of ../power/gen_power.py: exactly 20,000 points
// (selection documented there) at TRUE lon/lat directions on the
// R=7.5 sphere; sizes clamp(-0.01 + 0.04*log10(capacity_mw)) in
// [0.05, 0.18]; alpha 0.55; colours exactly one of the 15 fuel colours.
#[cfg(not(target_arch = "wasm32"))]
fn power_self_test() {
    let path = std::env::var("NEBULA_POWER_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("power.bin readable");
    let pts = parse_points_bin(&bytes).expect("power.bin parses");
    assert_eq!(pts.len(), 20_000, "power point count");
    // palette in sorted fuel order: Biomass, Coal, Cogeneration, Gas,
    // Geothermal, Hydro, Nuclear, Oil, Other, Petcoke, Solar, Storage,
    // Waste, Wave and Tidal, Wind
    let cols: [(f32, f32, f32); 15] = [
        (0.45, 0.85, 0.40), (0.55, 0.50, 0.50), (0.90, 0.75, 0.55), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.30), (0.30, 0.65, 1.00), (1.00, 0.30, 0.85), (0.75, 0.45, 0.25),
        (0.62, 0.62, 0.68), (0.45, 0.40, 0.45), (1.00, 0.85, 0.25), (0.60, 0.55, 1.00),
        (0.70, 0.65, 0.35), (0.25, 0.85, 0.85), (0.65, 0.90, 1.00),
    ];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "power radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "power size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "power alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "power colour not a fuel palette colour"
        );
    }
    println!("POWER TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Volcanoes: native self-test over the shipped volcanoes.bin ----
// Contract of ../volcanoes/gen_volcanoes.py: exactly 3,121 points
// (ALL unique Earth-globe volcanoes of the Wikidata SPARQL snapshot
// 2026-12-13 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes clamp(0.05 + elevation_m/5000*0.13) in
// [0.05, 0.18] (missing elevation -> 0.05); alpha 0.55; colours
// exactly one of the 5 elevation-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn volcano_self_test() {
    let path = std::env::var("NEBULA_VOLCANO_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("volcanoes.bin readable");
    let pts = parse_points_bin(&bytes).expect("volcanoes.bin parses");
    assert_eq!(pts.len(), 3_121, "volcano point count");
    let cols: [(f32, f32, f32); 5] = [
        (0.62, 0.62, 0.68), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.95, 1.00),
    ];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "volcano radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "volcano size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "volcano alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "volcano colour not an elevation-tier palette colour"
        );
    }
    println!("VOLCANO TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Zoos: native self-test over the shipped zoos.bin ----
// Contract of ../zoos/gen_zoos.py: exactly 1,974 points (ALL unique
// Earth-globe zoos of the Wikidata SPARQL snapshot 2026-12-28 after
// the documented dedupe) at TRUE lon/lat directions on the R=7.5
// sphere; sizes by inception-year tier {0.05, 0.17, 0.14, 0.115,
// 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn zoos_self_test() {
    let path = std::env::var("NEBULA_ZOOS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("zoos.bin readable");
    let pts = parse_points_bin(&bytes).expect("zoos.bin parses");
    assert_eq!(pts.len(), 1_974, "zoo point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "zoo radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "zoo size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "zoo alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "zoo colour not a year-tier palette colour"
        );
    }
    println!("ZOOS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Parks: native self-test over the shipped parks.bin ----
// Contract of ../parks/gen_parks.py: exactly 2,446 points (ALL unique
// Earth-globe parks of the Wikidata SPARQL snapshot 2026-12-28 after
// the documented dedupe) at TRUE lon/lat directions on the R=7.5
// sphere; sizes by inception-year tier {0.05, 0.17, 0.14, 0.115,
// 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn parks_self_test() {
    let path = std::env::var("NEBULA_PARKS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("parks.bin readable");
    let pts = parse_points_bin(&bytes).expect("parks.bin parses");
    assert_eq!(pts.len(), 2_446, "park point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "park radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "park size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "park alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "park colour not a year-tier palette colour"
        );
    }
    println!("PARKS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Cathedrals: native self-test over the shipped cathedrals.bin ----
// Contract of ../cathedrals/gen_cathedrals.py: exactly 1,505 points (ALL
// unique Earth-globe cathedrals of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn cathedrals_self_test() {
    let path = std::env::var("NEBULA_CATHEDRALS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("cathedrals.bin readable");
    let pts = parse_points_bin(&bytes).expect("cathedrals.bin parses");
    assert_eq!(pts.len(), 1_505, "cathedral point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "cathedral radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "cathedral size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "cathedral alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "cathedral colour not a year-tier palette colour"
        );
    }
    println!("CATHEDRALS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Concert Halls: native self-test over the shipped concerthalls.bin ----
// Contract of ../concerthalls/gen_concerthalls.py: exactly 1,346 points
// (ALL unique Earth-globe concert halls of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn concerthalls_self_test() {
    let path = std::env::var("NEBULA_CONCERTHALLS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("concerthalls.bin readable");
    let pts = parse_points_bin(&bytes).expect("concerthalls.bin parses");
    assert_eq!(pts.len(), 1_346, "concert hall point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "concert hall radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "concert hall size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "concert hall alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "concert hall colour not a year-tier palette colour"
        );
    }
    println!("CONCERTHALLS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Synagogues: native self-test over the shipped synagogues.bin ----
// Contract of ../synagogues/gen_synagogues.py: exactly 4,644 points
// (ALL unique Earth-globe synagogues of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn synagogues_self_test() {
    let path = std::env::var("NEBULA_SYNAGOGUES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("synagogues.bin readable");
    let pts = parse_points_bin(&bytes).expect("synagogues.bin parses");
    assert_eq!(pts.len(), 4_644, "synagogue point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "synagogue radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "synagogue size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "synagogue alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "synagogue colour not a year-tier palette colour"
        );
    }
    println!("SYNAGOGUES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Opera Houses: native self-test over the shipped operahouses.bin ----
// Contract of ../operahouses/gen_operahouses.py: exactly 806 points
// (ALL unique Earth-globe operahouses of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn operahouses_self_test() {
    let path = std::env::var("NEBULA_OPERAHOUSES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("operahouses.bin readable");
    let pts = parse_points_bin(&bytes).expect("operahouses.bin parses");
    assert_eq!(pts.len(), 806, "opera house point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "opera house radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "opera house size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "opera house alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "opera house colour not a year-tier palette colour"
        );
    }
    println!("OPERAHOUSES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Amusement Parks: native self-test over the shipped amusementparks.bin ----
// Contract of ../amusementparks/gen_amusementparks.py: exactly 2,375 points
// (ALL unique Earth-globe amusementparks of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn amusementparks_self_test() {
    let path = std::env::var("NEBULA_AMUSEMENTPARKS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("amusementparks.bin readable");
    let pts = parse_points_bin(&bytes).expect("amusementparks.bin parses");
    assert_eq!(pts.len(), 2_375, "amusement park point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "amusement park radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "amusement park size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "amusement park alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "amusement park colour not a year-tier palette colour"
        );
    }
    println!("AMUSEMENTPARKS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Wineries: native self-test over the shipped wineries.bin ----
// Contract of ../wineries/gen_wineries.py: exactly 1,409 points
// (ALL unique Earth-globe wineries of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn wineries_self_test() {
    let path = std::env::var("NEBULA_WINERIES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("wineries.bin readable");
    let pts = parse_points_bin(&bytes).expect("wineries.bin parses");
    assert_eq!(pts.len(), 1_409, "winery point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "winery radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "winery size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "winery alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "winery colour not a year-tier palette colour"
        );
    }
    println!("WINERIES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Breweries: native self-test over the shipped breweries.bin ----
// Contract of ../breweries/gen_breweries.py: exactly 1,926 points
// (ALL unique Earth-globe breweries of the Wikidata SPARQL snapshot
// 2026-12-28 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn breweries_self_test() {
    let path = std::env::var("NEBULA_BREWERIES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("breweries.bin readable");
    let pts = parse_points_bin(&bytes).expect("breweries.bin parses");
    assert_eq!(pts.len(), 1_926, "brewery point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "brewery radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "brewery size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "brewery alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "brewery colour not a year-tier palette colour"
        );
    }
    println!("BREWERIES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}


// ---- Windmills: native self-test over the shipped windmills.bin ----
// Contract of ../windmills/gen_windmills.py: exactly 4,922 points
// (ALL unique Earth-globe windmills of the Wikidata SPARQL snapshot
// 2026-12-29 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn windmills_self_test() {
    let path = std::env::var("NEBULA_WINDMILLS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("windmills.bin readable");
    let pts = parse_points_bin(&bytes).expect("windmills.bin parses");
    assert_eq!(pts.len(), 4_922, "windmill point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "windmill radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "windmill size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "windmill alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "windmill colour not a year-tier palette colour"
        );
    }
    println!("WINDMILLS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Fortresses: native self-test over the shipped fortresses.bin ----
// Contract of ../fortresses/gen_fortresses.py: exactly 2,683 points
// (ALL unique Earth-globe fortresses of the Wikidata SPARQL snapshot
// 2026-12-29 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn fortresses_self_test() {
    let path = std::env::var("NEBULA_FORTRESSES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("fortresses.bin readable");
    let pts = parse_points_bin(&bytes).expect("fortresses.bin parses");
    assert_eq!(pts.len(), 2_683, "fortress point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "fortress radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "fortress size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "fortress alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "fortress colour not a year-tier palette colour"
        );
    }
    println!("FORTRESSES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Observatories: native self-test over the shipped observatories.bin ----
// Contract of ../observatories/gen_observatories.py: exactly 3,536 points
// (ALL unique Earth-globe observatories of the Wikidata SPARQL snapshot
// 2026-12-30 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn observatories_self_test() {
    let path = std::env::var("NEBULA_OBSERVATORIES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("observatories.bin readable");
    let pts = parse_points_bin(&bytes).expect("observatories.bin parses");
    assert_eq!(pts.len(), 3_536, "observatory point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "observatory radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "observatory size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "observatory alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "observatory colour not a year-tier palette colour"
        );
    }
    println!("OBSERVATORIES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Water Towers: native self-test over the shipped watertowers.bin ----
// Contract of ../watertowers/gen_watertowers.py: exactly 3,001 points
// (ALL unique Earth-globe water towers of the Wikidata SPARQL snapshot
// 2026-12-30 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn watertowers_self_test() {
    let path = std::env::var("NEBULA_WATERTOWERS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("watertowers.bin readable");
    let pts = parse_points_bin(&bytes).expect("watertowers.bin parses");
    assert_eq!(pts.len(), 3_001, "water tower point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "water tower radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "water tower size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "water tower alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "water tower colour not a year-tier palette colour"
        );
    }
    println!("WATERTOWERS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Obelisks: native self-test over the shipped obelisks.bin ----
// Contract of ../obelisks/gen_obelisks.py: exactly 1,155 points
// (ALL unique Earth-globe obelisks of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn obelisks_self_test() {
    let path = std::env::var("NEBULA_OBELISKS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("obelisks.bin readable");
    let pts = parse_points_bin(&bytes).expect("obelisks.bin parses");
    assert_eq!(pts.len(), 1_155, "obelisk point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "obelisk radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "obelisk size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "obelisk alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "obelisk colour not a year-tier palette colour"
        );
    }
    println!("OBELISKS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Clock Towers: native self-test over the shipped clocktowers.bin ----
// Contract of ../clocktowers/gen_clocktowers.py: exactly 891 points
// (ALL unique Earth-globe clock towers of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn clocktowers_self_test() {
    let path = std::env::var("NEBULA_CLOCKTOWERS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("clocktowers.bin readable");
    let pts = parse_points_bin(&bytes).expect("clocktowers.bin parses");
    assert_eq!(pts.len(), 891, "clock tower point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "clock tower radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "clock tower size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "clock tower alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "clock tower colour not a year-tier palette colour"
        );
    }

    println!("CLOCKTOWERS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Amphitheatres: native self-test over the shipped amphitheatres.bin ----
// Contract of ../amphitheatres/gen_amphitheatres.py: exactly 1,292 points
// (ALL unique Earth-globe amphitheatres of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn amphitheatres_self_test() {
    let path = std::env::var("NEBULA_AMPHITHEATRES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("amphitheatres.bin readable");
    let pts = parse_points_bin(&bytes).expect("amphitheatres.bin parses");
    assert_eq!(pts.len(), 1_292, "amphitheatre point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "amphitheatre radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "amphitheatre size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "amphitheatre alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "amphitheatre colour not a year-tier palette colour"
        );
    }
    println!("AMPHITHEATRES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Botanical Gardens: native self-test over the shipped botanicalgardens.bin ----
// Contract of ../botanicalgardens/gen_botanicalgardens.py: exactly 3,298 points
// (ALL unique Earth-globe botanical gardens of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn botanicalgardens_self_test() {
    let path = std::env::var("NEBULA_BOTANICALGARDENS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("botanicalgardens.bin readable");
    let pts = parse_points_bin(&bytes).expect("botanicalgardens.bin parses");
    assert_eq!(pts.len(), 3_298, "botanical garden point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "botanical garden radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "botanical garden size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "botanical garden alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "botanical garden colour not a year-tier palette colour"
        );
    }
    println!("BOTANICALGARDENS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- City Gates: native self-test over the shipped citygates.bin ----
// Contract of ../citygates/gen_citygates.py: exactly 3,425 points
// (ALL unique Earth-globe city gates of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe; 3,426 unique QIDs minus 1
// blank-node-coordinate item) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn citygates_self_test() {
    let path = std::env::var("NEBULA_CITYGATES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("citygates.bin readable");
    let pts = parse_points_bin(&bytes).expect("citygates.bin parses");
    assert_eq!(pts.len(), 3_425, "city gate point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "city gate radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "city gate size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "city gate alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "city gate colour not a year-tier palette colour"
        );
    }
    println!("CITYGATES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Theatres: native self-test over the shipped theatres.bin ----
// Contract of ../theatres/gen_theatres.py: exactly 15,365 points
// (ALL unique Earth-globe theatres of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe; 15,369 unique QIDs minus 4
// non-plain-Point items) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn theatres_self_test() {
    let path = std::env::var("NEBULA_THEATRES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("theatres.bin readable");
    let pts = parse_points_bin(&bytes).expect("theatres.bin parses");
    assert_eq!(pts.len(), 15_365, "theatre point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "theatre radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "theatre size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "theatre alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "theatre colour not a year-tier palette colour"
        );
    }
    println!("THEATRES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Marketplaces: native self-test over the shipped marketplaces.bin ----
// Contract of ../marketplaces/gen_marketplaces.py: exactly 2,315 points
// (ALL unique Earth-globe marketplaces of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe; 2,317 unique QIDs minus 2
// non-plain-Point items) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn marketplaces_self_test() {
    let path = std::env::var("NEBULA_MARKETPLACES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("marketplaces.bin readable");
    let pts = parse_points_bin(&bytes).expect("marketplaces.bin parses");
    assert_eq!(pts.len(), 2_315, "marketplace point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "marketplace radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "marketplace size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "marketplace alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "marketplace colour not a year-tier palette colour"
        );
    }
    println!("MARKETPLACES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Abbeys: native self-test over the shipped abbeys.bin ----
// Contract of ../abbeys/gen_abbeys.py: exactly 2,744 points
// (ALL unique Earth-globe abbeys of the Wikidata SPARQL snapshot
// 2026-12-31 after the documented dedupe; 2,744 unique QIDs minus 0
// non-plain-Point items) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn abbeys_self_test() {
    let path = std::env::var("NEBULA_ABBEYS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("abbeys.bin readable");
    let pts = parse_points_bin(&bytes).expect("abbeys.bin parses");
    assert_eq!(pts.len(), 2_744, "abbey point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "abbey radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "abbey size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "abbey alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "abbey colour not a year-tier palette colour"
        );
    }
    println!("ABBEYS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Basilicas: native self-test over the shipped basilicas.bin ----
// Contract of ../basilicas/gen_basilicas.py: exactly 1,799 points
// (ALL unique Earth-globe basilicas of the Wikidata SPARQL snapshot
// 2027-01-01 after the documented dedupe; 1,801 unique QIDs minus 2
// non-plain-Point items) at TRUE lon/lat directions
// on the R=7.5 sphere; sizes by inception-year tier {0.05, 0.17, 0.14,
// 0.115, 0.09, 0.07}; alpha 0.55; colours exactly one of the 6 tier
// colours.
#[cfg(not(target_arch = "wasm32"))]
fn basilicas_self_test() {
    let path = std::env::var("NEBULA_BASILICAS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("basilicas.bin readable");
    let pts = parse_points_bin(&bytes).expect("basilicas.bin parses");
    assert_eq!(pts.len(), 1_799, "basilica point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.75, 0.35),
        (0.95, 0.55, 0.40), (0.35, 0.85, 0.95), (0.55, 0.95, 0.65),
    ];
    let sizes: [f32; 6] = [0.05, 0.17, 0.14, 0.115, 0.09, 0.07];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "basilica radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "basilica size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "basilica alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "basilica colour not a year-tier palette colour"
        );
    }
    println!("BASILICAS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- UNESCO: native self-test over the shipped unesco.bin ----
// Contract of ../unesco/gen_unesco.py: exactly 5,894 points (ALL
// deduped Earth-globe UNESCO World Heritage items of the Wikidata
// SPARQL snapshot 2026-12-13, P757 + P625) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + id_tier*0.012 in
// {0.06, 0.072, 0.084, 0.096, 0.108}; alpha 0.55; colours exactly
// one of the 5 UNESCO-ID-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn unesco_self_test() {
    let path = std::env::var("NEBULA_UNESCO_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("unesco.bin readable");
    let pts = parse_points_bin(&bytes).expect("unesco.bin parses");
    assert_eq!(pts.len(), 5_894, "unesco point count");
    let cols: [(f32, f32, f32); 5] = [
        (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30), (0.55, 0.75, 1.00),
        (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 5] = [0.06, 0.072, 0.084, 0.096, 0.108];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "unesco radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "unesco size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "unesco alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "unesco colour not an ID-tier palette colour"
        );
    }
    println!("UNESCO TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Lighthouses: native self-test over the shipped lighthouses.bin ----
// Contract of ../lighthouses/gen_lighthouses.py: exactly 9,837 points
// (ALL deduped Earth-globe lighthouses of the Wikidata SPARQL snapshot
// 2026-12-18, P31/P279* Q39715 + P625) at TRUE lon/lat directions on
// the R=7.5 sphere; sizes 0.06 + century_tier*0.012 in
// {0.06, 0.072, 0.084, 0.096, 0.108}; alpha 0.55; colours exactly one
// of the 5 inception-century-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn lighthouses_self_test() {
    let path = std::env::var("NEBULA_LIGHTHOUSES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("lighthouses.bin readable");
    let pts = parse_points_bin(&bytes).expect("lighthouses.bin parses");
    assert_eq!(pts.len(), 9_837, "lighthouses point count");
    let cols: [(f32, f32, f32); 5] = [
        (0.62, 0.62, 0.68), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 5] = [0.06, 0.072, 0.084, 0.096, 0.108];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "lighthouses radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "lighthouses size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "lighthouses alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "lighthouses colour not a century-tier palette colour"
        );
    }
    println!("LIGHTHOUSES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Peaks: native self-test over the shipped peaks.bin ----
// Contract of ../peaks/gen_peaks.py: exactly 20,000 points (the top
// 20,000 by KNOWN elevation of the 89,234 deduped Earth-globe
// Wikidata mountains with both P625 and P2044, snapshot 2026-12-18;
// sort elevation desc, tie-break QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + elevation_tier*0.012
// in {0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132}; alpha 0.55;
// colours exactly one of the 7 elevation-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn peaks_self_test() {
    let path = std::env::var("NEBULA_PEAKS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("peaks.bin readable");
    let pts = parse_points_bin(&bytes).expect("peaks.bin parses");
    assert_eq!(pts.len(), 20_000, "peaks point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (0.80, 0.50, 1.00), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "peaks radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "peaks size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "peaks alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "peaks colour not an elevation-tier palette colour"
        );
    }
    println!("PEAKS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Stadiums: native self-test over the shipped stadiums.bin ----
// Contract of ../stadiums/gen_stadiums.py: exactly 7,859 points (ALL
// deduped Earth-globe Wikidata stadiums with both P625 and a numeric
// P1083 capacity, snapshot 2026-12-18; sort QID numeric asc) at TRUE
// lon/lat directions on the R=7.5 sphere; sizes 0.06 +
// capacity_tier*0.012 in {0.06, 0.072, 0.084, 0.096, 0.108, 0.12};
// alpha 0.55; colours exactly one of the 6 capacity-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn stadiums_self_test() {
    let path = std::env::var("NEBULA_STADIUMS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("stadiums.bin readable");
    let pts = parse_points_bin(&bytes).expect("stadiums.bin parses");
    assert_eq!(pts.len(), 7_859, "stadiums point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 6] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "stadiums radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "stadiums size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "stadiums alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "stadiums colour not a capacity-tier palette colour"
        );
    }
    println!("STADIUMS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Bridges: native self-test over the shipped bridges.bin ----
// Contract of ../bridges/gen_bridges.py: exactly 10,237 points (ALL
// deduped Earth-globe Wikidata bridges with both P625 and a numeric
// P2043 length, normalised to metres, snapshot 2026-12-18; sort QID
// numeric asc) at TRUE lon/lat directions on the R=7.5 sphere; sizes
// 0.06 + length_tier*0.012 in {0.06, 0.072, 0.084, 0.096, 0.108,
// 0.12}; alpha 0.55; colours exactly one of the 6 length-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn bridges_self_test() {
    let path = std::env::var("NEBULA_BRIDGES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("bridges.bin readable");
    let pts = parse_points_bin(&bytes).expect("bridges.bin parses");
    assert_eq!(pts.len(), 10_237, "bridges point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 6] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "bridges radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "bridges size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "bridges alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "bridges colour not a length-tier palette colour"
        );
    }
    println!("BRIDGES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Islands: native self-test over the shipped islands.bin ----
// Contract of ../islands/gen_islands.py: exactly 20,000 points (the
// top 20,000 by declared area, normalised to km2, of the 32,673
// deduped Earth-globe Wikidata islands with both P625 and P2046,
// snapshot 2026-12-18; sort area desc, tie-break QID numeric asc)
// at TRUE lon/lat directions on the R=7.5 sphere; sizes
// 0.06 + area_tier*0.012 in {0.06, 0.072, 0.084, 0.096, 0.108,
// 0.12, 0.132}; alpha 0.55; colours exactly one of the 7
// area-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn islands_self_test() {
    let path = std::env::var("NEBULA_ISLANDS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("islands.bin readable");
    let pts = parse_points_bin(&bytes).expect("islands.bin parses");
    assert_eq!(pts.len(), 20_000, "islands point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (0.80, 0.50, 1.00), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "islands radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "islands size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "islands alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "islands colour not an area-tier palette colour"
        );
    }
    println!("ISLANDS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Lakes: native self-test over the shipped lakes.bin ----
// Contract of ../lakes/gen_lakes.py: exactly 20,000 points (the
// top 20,000 by declared area, normalised to km2, of the 73,989
// deduped Earth-globe Wikidata lakes with both P625 and a P2046
// statement in a genuine area unit, snapshot 2026-12-18; sort
// area desc, tie-break QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + area_tier*0.012
// in {0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132}; alpha
// 0.55; colours exactly one of the 7 area-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn lakes_self_test() {
    let path = std::env::var("NEBULA_LAKES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("lakes.bin readable");
    let pts = parse_points_bin(&bytes).expect("lakes.bin parses");
    assert_eq!(pts.len(), 20_000, "lakes point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (0.80, 0.50, 1.00), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "lakes radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "lakes size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "lakes alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "lakes colour not an area-tier palette colour"
        );
    }
    println!("LAKES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Rivers: native self-test over the shipped rivers.bin ----
// Contract of ../rivers/gen_rivers.py: exactly 20,000 points (the
// top 20,000 by declared length, normalised to km, of the 59,653
// deduped Earth-globe Wikidata rivers with both P625 and a P2043
// statement in a genuine length unit, snapshot 2026-12-18; sort
// length desc, tie-break QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + length_tier*0.012
// in {0.06, 0.072, 0.084, 0.096, 0.108, 0.12}; alpha 0.55;
// colours exactly one of the 6 length-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn rivers_self_test() {
    let path = std::env::var("NEBULA_RIVERS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("rivers.bin readable");
    let pts = parse_points_bin(&bytes).expect("rivers.bin parses");
    assert_eq!(pts.len(), 20_000, "rivers point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.45, 0.35), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 6] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "rivers radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "rivers size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "rivers alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "rivers colour not a length-tier palette colour"
        );
    }
    println!("RIVERS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Waterfalls: native self-test over the shipped waterfalls.bin ----
// Contract of ../waterfalls/gen_waterfalls.py: exactly 14,277 points
// (ALL deduped Earth-globe Wikidata waterfalls with P625, snapshot
// 2026-12-19; sort QID numeric asc) at TRUE lon/lat directions on
// the R=7.5 sphere; sizes 0.06 + height_tier*0.012 in {0.06, 0.072,
// 0.084, 0.096, 0.108, 0.12}; alpha 0.55; colours exactly one of the
// 6 height-tier colours (tier 0 = height unknown, grey).
#[cfg(not(target_arch = "wasm32"))]
fn waterfalls_self_test() {
    let path = std::env::var("NEBULA_WATERFALLS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("waterfalls.bin readable");
    let pts = parse_points_bin(&bytes).expect("waterfalls.bin parses");
    assert_eq!(pts.len(), 14_277, "waterfalls point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (0.55, 0.70, 0.85), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35),
        (1.00, 0.60, 0.30), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 6] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "waterfalls radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "waterfalls size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "waterfalls alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "waterfalls colour not a height-tier palette colour"
        );
    }
    println!("WATERFALLS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Castles: native self-test over the shipped castles.bin ----
// Contract of ../castles/gen_castles.py: exactly 20,000 points
// (drawn from 34,022 deduped Earth-globe Wikidata castles with
// P625, snapshot 2026-12-19: ALL 5,309 with a parseable P571
// inception year first, then unknown-inception by QID asc; file
// order QID numeric asc) at TRUE lon/lat directions on the R=7.5
// sphere; sizes 0.06 + age_tier*0.012 in {0.06, 0.072, 0.084,
// 0.096, 0.108, 0.12, 0.132}; alpha 0.55; colours exactly one of
// the 7 age-tier colours (tier 0 = inception unknown, grey).
#[cfg(not(target_arch = "wasm32"))]
fn castles_self_test() {
    let path = std::env::var("NEBULA_CASTLES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("castles.bin readable");
    let pts = parse_points_bin(&bytes).expect("castles.bin parses");
    assert_eq!(pts.len(), 20_000, "castles point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "castles radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "castles size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "castles alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "castles colour not an age-tier palette colour"
        );
    }
    println!("CASTLES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Stations: native self-test over the shipped stations.bin ----
// Contract of ../stations/gen_stations.py: exactly 20,000 points
// (the OLDEST 20,000 of 25,847 deduped Earth-globe Wikidata train
// stations with a parseable P571 inception year, drawn from 137,115
// eligible stations with P625, snapshot 2026-12-19; file order QID
// numeric asc) at TRUE lon/lat directions on the R=7.5 sphere;
// sizes 0.06 + year_tier*0.012 in {0.06, 0.072, 0.084, 0.096,
// 0.108, 0.12}; alpha 0.55; colours exactly one of the 6 year-tier
// colours (tier 0 = inception unknown, grey -- no tier-0 or tier-5
// points survive the oldest-first selection, but both stay in the
// palette contract).
#[cfg(not(target_arch = "wasm32"))]
fn stations_self_test() {
    let path = std::env::var("NEBULA_STATIONS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("stations.bin readable");
    let pts = parse_points_bin(&bytes).expect("stations.bin parses");
    assert_eq!(pts.len(), 20_000, "stations point count");
    let cols: [(f32, f32, f32); 6] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85),
    ];
    let sizes: [f32; 6] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "stations radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "stations size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "stations alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "stations colour not a year-tier palette colour"
        );
    }
    println!("STATIONS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Museums: native self-test over the shipped museums.bin ----
// Contract of ../museums/gen_museums.py: exactly 20,000 points
// (the OLDEST 20,000 of 31,766 deduped Earth-globe Wikidata museums
// with a parseable P571 inception year, drawn from 70,203 eligible
// museums with P625, snapshot 2026-12-19; file order QID numeric
// asc) at TRUE lon/lat directions on the R=7.5 sphere; sizes
// 0.06 + year_tier*0.012 in {0.06, 0.072, 0.084, 0.096, 0.108,
// 0.12, 0.132}; alpha 0.55; colours exactly one of the 7 year-tier
// colours (tier 0 = inception unknown, grey -- no tier-0 or tier-6
// points survive the oldest-first selection, but both stay in the
// palette contract).
#[cfg(not(target_arch = "wasm32"))]
fn museums_self_test() {
    let path = std::env::var("NEBULA_MUSEUMS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("museums.bin readable");
    let pts = parse_points_bin(&bytes).expect("museums.bin parses");
    assert_eq!(pts.len(), 20_000, "museums point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "museums radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "museums size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "museums alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "museums colour not a year-tier palette colour"
        );
    }
    println!("MUSEUMS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Universities: native self-test over the shipped universities.bin ----
// Contract of ../universities/gen_universities.py: exactly 16,131 points
// (ALL eligible deduped Earth-globe Wikidata universities with P625,
// snapshot 2026-12-19; eligible 16,131 is below the 20,000 budget so
// nothing is truncated; file order QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + year_tier*0.012 in
// {0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132}; alpha 0.55; colours
// exactly one of the 7 year-tier colours (tier 0 = inception unknown,
// grey -- 1,550 tier-0 points ARE present here, unlike Museums).
#[cfg(not(target_arch = "wasm32"))]
fn universities_self_test() {
    let path = std::env::var("NEBULA_UNIVERSITIES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("universities.bin readable");
    let pts = parse_points_bin(&bytes).expect("universities.bin parses");
    assert_eq!(pts.len(), 16_131, "universities point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "universities radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "universities size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "universities alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "universities colour not a year-tier palette colour"
        );
    }
    println!("UNIVERSITIES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Palaces: native self-test over the shipped palaces.bin ----
// Contract of ../palaces/gen_palaces.py: exactly 18,302 points
// (ALL eligible deduped Earth-globe Wikidata palaces with P625,
// snapshot 2026-12-20; eligible 18,302 is below the 20,000 budget so
// nothing is truncated; file order QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + year_tier*0.012 in
// {0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132}; alpha 0.55; colours
// exactly one of the 7 year-tier colours (tier 0 = inception unknown,
// grey -- 12,333 tier-0 points ARE present here, like Universities).
#[cfg(not(target_arch = "wasm32"))]
fn palaces_self_test() {
    let path = std::env::var("NEBULA_PALACES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("palaces.bin readable");
    let pts = parse_points_bin(&bytes).expect("palaces.bin parses");
    assert_eq!(pts.len(), 18_302, "palaces point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "palaces radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "palaces size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "palaces alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "palaces colour not a year-tier palette colour"
        );
    }
    println!("PALACES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Skyscrapers: native self-test over the shipped skyscrapers.bin ----
// Contract of ../skyscrapers/gen_skyscrapers.py: exactly 4,616 points
// (ALL eligible deduped Earth-globe Wikidata skyscrapers with P625,
// snapshot 2026-12-20; eligible 4,616 is below the 20,000 budget so
// nothing is truncated; file order QID numeric asc) at TRUE lon/lat
// directions on the R=7.5 sphere; sizes 0.06 + year_tier*0.012 in
// {0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132}; alpha 0.55; colours
// exactly one of the 7 year-tier colours (tier 0 = inception unknown,
// grey -- 1,674 tier-0 points ARE present here).
#[cfg(not(target_arch = "wasm32"))]
fn skyscrapers_self_test() {
    let path = std::env::var("NEBULA_SKYSCRAPERS_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("skyscrapers.bin readable");
    let pts = parse_points_bin(&bytes).expect("skyscrapers.bin parses");
    assert_eq!(pts.len(), 4_616, "skyscrapers point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.62, 0.62, 0.68), (1.00, 0.95, 1.00), (1.00, 0.60, 0.30), (0.95, 0.85, 0.35),
        (0.35, 0.80, 0.45), (0.55, 0.70, 0.85), (0.80, 0.50, 1.00),
    ];
    let sizes: [f32; 7] = [0.06, 0.072, 0.084, 0.096, 0.108, 0.12, 0.132];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "skyscrapers radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "skyscrapers size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "skyscrapers alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "skyscrapers colour not a year-tier palette colour"
        );
    }
    println!("SKYSCRAPERS TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Smithsonian: native self-test over the shipped smithsonian.bin ----
// Contract of ../smithsonian/gen_smithsonian.mjs: exactly 20,000
// points area-weighted surface-sampled (deterministic seed) from the
// engine-tier GLB of the 1903 Wright Flyer (Smithsonian Open Access
// CC0 via HF codepawl/smithsonian-3d-glb; 130,436 verts, 149,980
// tris), centred and scaled so the largest extent (the 12.29 m
// wingspan) spans 15 world units; colours = finish_color(0, rel)
// (the gltf-mode nebula ramp), alpha 0.45, sizes in [0.05, 0.14].
// Biplane proportions are part of the contract: span (x) > length
// (z) > height (y).
#[cfg(not(target_arch = "wasm32"))]
fn smithsonian_self_test() {
    let path = std::env::var("NEBULA_SMITHSONIAN_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("smithsonian.bin readable");
    let pts = parse_points_bin(&bytes).expect("smithsonian.bin parses");
    assert_eq!(pts.len(), 20_000, "smithsonian point count");
    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &pts {
        let v = [p.center.x, p.center.y, p.center.z];
        for k in 0..3 {
            mn[k] = mn[k].min(v[k]);
            mx[k] = mx[k].max(v[k]);
        }
        assert!(p.center.length() <= 7.7, "smithsonian radius {}", p.center.length());
        assert!((0.049..=0.141).contains(&p.size), "smithsonian size {}", p.size);
        assert!((p.color.a - 0.45).abs() < 1e-6, "smithsonian alpha");
        let e = finish_color(0, p.center.length() / 7.5);
        assert!(
            (p.color.r - e.r).abs() < 1e-5 && (p.color.g - e.g).abs() < 1e-5 && (p.color.b - e.b).abs() < 1e-5,
            "smithsonian colour not finish_color(0, rel)"
        );
    }
    let span = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
    assert!(span[0] > 14.0 && span[0] <= 15.01, "smithsonian span x {}", span[0]);
    assert!(span[2] > 7.0 && span[2] <= 7.87, "smithsonian span z {}", span[2]);
    assert!(span[1] > 2.5 && span[1] <= 3.4, "smithsonian span y {}", span[1]);
    assert!(span[0] > span[2] && span[2] > span[1], "smithsonian biplane proportions");
    println!(
        "SMITHSONIAN TEST PASS total={} span=({:.3},{:.3},{:.3})",
        pts.len(), span[0], span[1], span[2]
    );
}

// ---- Meteorites: native self-test over the shipped meteorites.bin ----
// Contract of ../meteorites/gen_meteorites.py: exactly 20,000 points
// (the 20,000 heaviest of the 32,187 kept NASA Meteorite Landings
// rows, snapshot 2026-12-13; kept = reclat/reclong parse and are not
// exactly (0,0); sort = mass desc with missing mass as 0, tie-break
// NASA id asc) at TRUE lon/lat directions on the R=7.5 sphere; sizes
// 0.06 + log-mass band*0.012 in {0.06, 0.072, 0.084, 0.096, 0.108};
// alpha 0.55; colours exactly one of the 5 log-mass band colours.
#[cfg(not(target_arch = "wasm32"))]
fn meteorites_self_test() {
    let path = std::env::var("NEBULA_METEORITES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("meteorites.bin readable");
    let pts = parse_points_bin(&bytes).expect("meteorites.bin parses");
    assert_eq!(pts.len(), 20_000, "meteorites point count");
    let cols: [(f32, f32, f32); 5] = [
        (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30), (0.55, 0.75, 1.00),
        (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 5] = [0.06, 0.072, 0.084, 0.096, 0.108];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "meteorites radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "meteorites size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "meteorites alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "meteorites colour not a log-mass band palette colour"
        );
    }
    println!("METEORITES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Satellites: native self-test over the shipped satellites.bin ----
// Contract of ../satellites/gen_satellites.py: exactly 20,000 points
// (systematic sample of the 35,097 kept CelesTrak SATCAT rows,
// snapshot 2026-12-14; kept = DECAY_DATE empty AND PERIGEE/APOGEE/
// INCLINATION parse; sample = kept sorted by NORAD asc, indices
// floor(i*35097/20000)) at SCHEMATIC directions (SATCAT has no live
// positions: lat/lon derived deterministically from NORAD hash +
// inclination tilt, radius = 7.5 + 1.1*log10(1+mean_alt/100),
// log-compressed, NOT to scale — radii lie in [7.94, 12.25] for this
// snapshot); sizes exactly one of the 4 altitude-band sizes
// {0.06, 0.08, 0.11, 0.14}; alpha 0.55; colours exactly one of the
// 4 OBJECT_TYPE colours.
#[cfg(not(target_arch = "wasm32"))]
fn satellites_self_test() {
    let path = std::env::var("NEBULA_SATELLITES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("satellites.bin readable");
    let pts = parse_points_bin(&bytes).expect("satellites.bin parses");
    assert_eq!(pts.len(), 20_000, "satellites point count");
    let cols: [(f32, f32, f32); 4] = [
        (1.00, 0.35, 0.45), (0.45, 0.85, 1.00), (1.00, 0.65, 0.30), (0.75, 0.75, 0.75),
    ];
    let sizes: [f32; 4] = [0.06, 0.08, 0.11, 0.14];
    for p in &pts {
        let r = p.center.length();
        assert!((7.9..=12.3).contains(&r), "satellites radius {r}");
        assert!(sizes.iter().any(|sz| (p.size - sz).abs() < 1e-6), "satellites size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "satellites alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "satellites colour not an OBJECT_TYPE palette colour"
        );
    }
    println!("SATELLITES TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- OpenAlex: native self-test over the shipped openalex.bin ----
// Contract of ../openalex/gen_openalex.py: exactly 20,000 points =
// the top-20,000 most-cited works of the OpenAlex snapshot (quarterly
// parquet release 2026-10-14; pass 1 kept cited_by_count >= 2,500 over
// all 464,765,485 works, pass 2 fetched metadata for the top 20,000),
// in 25 field clusters (top 24 fields + "other") on a Fibonacci
// sphere of cluster centres (radius 8.2, gaussian scatter, radial
// clamp 11.9); sizes = min(0.18, 0.05 + 0.015*log10(citations)) so
// they lie in [0.05, 0.18]; alpha 0.55; colours exactly one of the
// 20 cluster palette colours or the "other" grey.
#[cfg(not(target_arch = "wasm32"))]
fn openalex_self_test() {
    let path = std::env::var("NEBULA_OPENALEX_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("openalex.bin readable");
    let pts = parse_points_bin(&bytes).expect("openalex.bin parses");
    assert_eq!(pts.len(), 20_000, "openalex point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "openalex radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "openalex size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "openalex alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "openalex colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("OPENALEX TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- MusicBrainz: native self-test over the shipped musicbrainz.bin ----
// Contract of ../musicbrainz/gen_musicbrainz.py: exactly 20,000 points =
// the top-20,000 artists of the MusicBrainz fullexport 2026-12-16 by
// release-group count (rg_count desc, artist id asc), in 25 country
// clusters (top 24 countries + "other") on a Fibonacci sphere of
// cluster centres (radius 8.2, gaussian scatter, radial clamp 11.9);
// sizes = min(0.18, 0.05 + 0.015*log10(rg_count)) so they lie in
// [0.05, 0.18]; alpha 0.55; colours exactly one of the 20 cluster
// palette colours or the "other" grey.
#[cfg(not(target_arch = "wasm32"))]
fn musicbrainz_self_test() {
    let path = std::env::var("NEBULA_MUSICBRAINZ_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("musicbrainz.bin readable");
    let pts = parse_points_bin(&bytes).expect("musicbrainz.bin parses");
    assert_eq!(pts.len(), 20_000, "musicbrainz point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "musicbrainz radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "musicbrainz size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "musicbrainz alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "musicbrainz colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("MUSICBRAINZ TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}


// ---- SEC EDGAR: native self-test over the shipped edgar.bin ----
// Contract of ../edgar/gen_edgar.py: exactly 20,000 points = the
// top-20,000 filings of EDGAR 2026 QTR3 by filer activity (filer_count
// desc, filed_day desc, Filename asc), in form clusters (24 largest
// form types + "other") on a Fibonacci sphere of cluster centres
// (radius 8.2, gaussian scatter, radial clamp 11.9); sizes =
// min(0.18, 0.05 + 0.015*log10(filer_count)) so they lie in
// [0.05, 0.18]; alpha 0.55; colours exactly one of the 20 cluster
// palette colours or the "other" grey.
#[cfg(not(target_arch = "wasm32"))]
fn edgar_self_test() {
    let path = std::env::var("NEBULA_EDGAR_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("edgar.bin readable");
    let pts = parse_points_bin(&bytes).expect("edgar.bin parses");
    assert_eq!(pts.len(), 20_000, "edgar point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "edgar radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "edgar size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "edgar alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "edgar colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("EDGAR TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Flight Routes: native self-test over the shipped routes.bin ----
// Contract of ../routes/gen_routes.py: exactly 20,000 points sampled
// ALONG great-circle arcs between unique airport pairs of the
// OpenFlights snapshot (pairs sorted by route count desc, src id asc,
// dst id asc; alloc = max(2, floor(sqrt(dist_km)/4)) until the budget
// is spent; endpoints excluded). Direction = slerp of the endpoint
// unit vectors; radius = 7.5 + sin(pi*t)*0.35*(dist_km/20000)
// (illustrative lift), so radii lie in [7.5, 7.79]; sizes exactly one
// of the 4 distance-band sizes {0.06, 0.08, 0.11, 0.15}; alpha 0.55;
// colours exactly one of the 4 distance-band colours.
#[cfg(not(target_arch = "wasm32"))]
fn routes_self_test() {
    let path = std::env::var("NEBULA_ROUTES_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("routes.bin readable");
    let pts = parse_points_bin(&bytes).expect("routes.bin parses");
    assert_eq!(pts.len(), 20_000, "routes point count");
    let cols: [(f32, f32, f32); 4] = [
        (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30), (1.00, 0.95, 1.00),
    ];
    let sizes: [f32; 4] = [0.06, 0.08, 0.11, 0.15];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!((7.49..=7.79).contains(&r), "routes radius {r}");
        assert!(sizes.iter().any(|s| (p.size - s).abs() < 1e-6), "routes size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "routes alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "routes colour not a distance-band palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("ROUTES TEST PASS total={} max_r={:.3} first_size={:.3}", pts.len(), max_r, pts[0].size);
}

// ---- GHCN: native self-test over the shipped ghcn.bin ----
// Contract of ../ghcn/gen_ghcn.py: exactly 20,000 points
// (selection documented there) at TRUE lon/lat directions on the
// R=7.5 sphere; sizes clamp(0.05 + elevation_m/5000*0.13) in
// [0.05, 0.18] (missing elevation -> 0.05); alpha 0.55; colours
// exactly one of the 5 elevation-tier colours.
#[cfg(not(target_arch = "wasm32"))]
fn ghcn_self_test() {
    let path = std::env::var("NEBULA_GHCN_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("ghcn.bin readable");
    let pts = parse_points_bin(&bytes).expect("ghcn.bin parses");
    assert_eq!(pts.len(), 20_000, "ghcn point count");
    let cols: [(f32, f32, f32); 5] = [
        (0.62, 0.62, 0.68), (0.35, 0.80, 0.45), (0.95, 0.85, 0.35), (1.00, 0.60, 0.30),
        (1.00, 0.95, 1.00),
    ];
    for p in &pts {
        let r = p.center.length();
        assert!((r - 7.5).abs() <= 0.01, "ghcn radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "ghcn size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "ghcn alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "ghcn colour not an elevation-tier palette colour"
        );
    }
    println!("GHCN TEST PASS total={} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- Earthquakes: native self-test over the shipped quake.bin ----
// Contract of ../quake/gen_quake.py: exactly 10,702 points (ALL events
// of the USGS past-month feed snapshot 2026-12-13) at TRUE lon/lat
// directions on a sphere; radius 7.5 - min(max(depth,0),700)/700*1.2
// (depth encoding, illustrative), so radii lie in [6.30, 7.50]; sizes
// 0.05 + 0.018*mag clamped to [0.04, 0.20] (missing mag -> 0.04);
// alpha 0.55; colours exactly one of the 7 mag-class palette colours.
#[cfg(not(target_arch = "wasm32"))]
fn quake_self_test() {
    let path = std::env::var("NEBULA_QUAKE_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("quake.bin readable");
    let pts = parse_points_bin(&bytes).expect("quake.bin parses");
    assert_eq!(pts.len(), 10_702, "quake point count");
    let cols: [(f32, f32, f32); 7] = [
        (0.55, 0.55, 0.60), (0.55, 0.75, 1.00), (0.55, 0.95, 0.65), (1.00, 0.90, 0.45),
        (1.00, 0.65, 0.35), (1.00, 0.45, 0.30), (1.00, 0.30, 0.55),
    ];
    let mut max_r = 0.0f32;
    let mut min_r = f32::MAX;
    for p in &pts {
        let r = p.center.length();
        assert!(r >= 6.29 && r <= 7.51, "quake radius {r}");
        assert!((0.039..=0.201).contains(&p.size), "quake size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "quake alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "quake colour not a mag-class palette colour"
        );
        max_r = max_r.max(r);
        min_r = min_r.min(r);
    }
    println!("QUAKE TEST PASS total={} r=[{min_r:.3},{max_r:.3}] first_size={:.3}", pts.len(), pts[0].size);
}

// ---- GSO: native self-test over the shipped gso.bin ----
// Contract of ../gso/gen_gso.py: exactly 1,033 points (every model in
// the Fuel union list = 1 point), sizes in [0.05, 0.18], alpha 0.55,
// colours exactly one of the 20 cluster palette colours or the grey
// "other brands" colour, radial clamp 11.9 in the generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn gso_self_test() {
    let path = std::env::var("NEBULA_GSO_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("gso.bin readable");
    let pts = parse_points_bin(&bytes).expect("gso.bin parses");
    assert_eq!(pts.len(), 1_033, "gso point count");
    let cols: [(f32, f32, f32); 21] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
        (0.62, 0.62, 0.68),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "gso radius {r}");
        assert!((0.049..=0.181).contains(&p.size), "gso size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "gso alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "gso colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("GSO TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- UniProt: native self-test over the shipped uniprot.bin ----
// Contract of ../uniprot/gen_uniprot.py: exactly 20,000 points
// (round-robin over the top-24 organisms, longest first), sizes in
// [0.03, 0.16], alpha 0.55, colours exactly one of the 20 cluster
// palette colours, radial clamp 11.9 in the generator (bound 12).
#[cfg(not(target_arch = "wasm32"))]
fn uniprot_self_test() {
    let path = std::env::var("NEBULA_UNIPROT_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("uniprot.bin readable");
    let pts = parse_points_bin(&bytes).expect("uniprot.bin parses");
    assert_eq!(pts.len(), 20_000, "uniprot point count");
    let cols: [(f32, f32, f32); 20] = [
        (0.72, 0.84, 1.00), (1.00, 0.42, 0.72), (0.60, 0.48, 0.95), (0.55, 0.95, 0.65),
        (1.00, 0.75, 0.35), (0.35, 0.85, 0.95), (0.95, 0.55, 0.40), (0.80, 0.95, 0.45),
        (0.45, 0.65, 1.00), (1.00, 0.55, 0.85), (0.50, 0.90, 0.80), (0.90, 0.80, 0.55),
        (0.65, 0.55, 1.00), (0.40, 1.00, 0.75), (1.00, 0.65, 0.45), (0.55, 0.75, 1.00),
        (0.95, 0.85, 0.40), (0.75, 0.95, 0.55), (0.85, 0.60, 0.90), (0.60, 0.90, 1.00),
    ];
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 12.0, "uniprot radius {r}");
        assert!((0.03..=0.161).contains(&p.size), "uniprot size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "uniprot alpha");
        assert!(
            cols.iter().any(|c| (p.color.r - c.0).abs() < 1e-6 && (p.color.g - c.1).abs() < 1e-6 && (p.color.b - c.2).abs() < 1e-6),
            "uniprot colour not a cluster palette colour"
        );
        max_r = max_r.max(r);
    }
    println!("UNIPROT TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), pts[0].size);
}

// ---- NASA Exoplanets: native self-test over the shipped exo.bin ----
// Contract of ../exoplanets/gen_exo.py: exactly 6,449 points (planets
// with a measured host distance), every radius in (0, 9.5], sizes in
// [0.03, 0.18], alpha 0.55, sorted temperate+small first — so the first
// point is a temperate small planet: green-dominant colour, size from a
// radius <= 2 R_earth (<= 0.05 + 0.03*ln 2 = 0.071).
#[cfg(not(target_arch = "wasm32"))]
fn exo_self_test() {
    let path = std::env::var("NEBULA_EXO_FILE").unwrap();
    let bytes = std::fs::read(&path).expect("exo.bin readable");
    let pts = parse_points_bin(&bytes).expect("exo.bin parses");
    assert_eq!(pts.len(), 6_449, "exo point count");
    let mut max_r = 0.0f32;
    for p in &pts {
        let r = p.center.length();
        assert!(r > 0.0 && r <= 9.51, "exo radius {r}");
        assert!((0.03..=0.18).contains(&p.size), "exo size {}", p.size);
        assert!((p.color.a - 0.55).abs() < 1e-6, "exo alpha");
        max_r = max_r.max(r);
    }
    let f = &pts[0];
    assert!(f.color.g > f.color.r && f.color.g > f.color.b, "first point temperate-green");
    assert!(f.size <= 0.072, "first point small size {}", f.size);
    println!("EXO TEST PASS total={} max_r={max_r:.3} first_size={:.3}", pts.len(), f.size);
}

fn build_chunks(points: &[GalaxyPoint]) -> Vec<Mesh> {
    points
        .chunks(CHUNK_POINTS)
        .map(|chunk| {
            let mut vertices: Vec<Vertex> = Vec::with_capacity(chunk.len() * 4);
            let mut indices: Vec<u16> = Vec::with_capacity(chunk.len() * 6);
            for p in chunk {
                let base = vertices.len() as u16;
                for (dx, dz, u, v) in [
                    (-1.0, -1.0, 0.0, 0.0),
                    (1.0, -1.0, 1.0, 0.0),
                    (1.0, 1.0, 1.0, 1.0),
                    (-1.0, 1.0, 0.0, 1.0),
                ] {
                    vertices.push(Vertex::new(
                        p.center.x + dx * p.size,
                        p.center.y,
                        p.center.z + dz * p.size,
                        u,
                        v,
                        p.color,
                    ));
                }
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            Mesh { vertices, indices, texture: None }
        })
        .collect()
}

// ================= rulite LIVE bridge =================
// The LIVE pages (live/, live-movies/) host a real rulite WASM Engine in
// JS and register a miniquad plugin ("rulite_bridge") whose env
// functions serve the calls below. The app therefore queries the
// database AT RUNTIME — batch slice for video frames, group_by + column
// slices for movie points — and no points/segment file is the data path.
//
// Safety on legacy pages: the plugin is absent there, and miniquad's JS
// bundle stubs missing imports (console warning + undefined return,
// which coerces to 0 for i32), so probing bridge::mode() is harmless
// and the galaxy/movies/segment pages behave exactly as before.
//
// Stat kinds (contract with the pages' JS):
//   0 last frame fetch ms · 1 median frame fetch ms · 2 table rows
//   3 dataset bytes (in-memory format) · 4 last points-build query ms
//   5 page boot ms (engine init + dataset load) · 6 wire bytes fetched
mod bridge {
    pub const STAT_LAST_FETCH_MS: i32 = 0;
    pub const STAT_MEDIAN_FETCH_MS: i32 = 1;
    pub const STAT_ROWS: i32 = 2;
    pub const STAT_DATASET_BYTES: i32 = 3;
    pub const STAT_BUILD_MS: i32 = 4;
    pub const STAT_BOOT_MS: i32 = 5;
    pub const STAT_WIRE_BYTES: i32 = 6;
    pub const STAT_VIEW_REV: i32 = 7;
    pub const STAT_MIN_RATING: i32 = 8;
    pub const STAT_YEAR_MIN: i32 = 9;
    pub const STAT_YEAR_MAX: i32 = 10;
    pub const STAT_MIN_VOTES: i32 = 11;
    pub const STAT_RUNTIME_MIN: i32 = 12;
    pub const STAT_RUNTIME_MAX: i32 = 13;

    #[cfg(target_arch = "wasm32")]
    mod imp {
        // wasm_import_module is what turns these into env imports the
        // page's plugin can provide (same mechanism miniquad itself
        // uses for its sapp_* bindings); without it rust-lld fails
        // with "undefined symbol" at link time.
        #[link(wasm_import_module = "env")]
        extern "C" {
            fn rulite_mode() -> i32;
            fn rulite_fetch_frame(frame: i32, dst: *mut u16, len: i32);
            fn rulite_stat(kind: i32) -> f64;
            fn rulite_brightness(sec: i32) -> f64;
            fn rulite_genre() -> i32;
            fn rulite_build_points(genre: i32, dst: *mut f32, cap: i32) -> i32;
        }
        pub fn mode() -> i32 {
            unsafe { rulite_mode() }
        }
        pub fn fetch_frame(frame: i32, dst: &mut [u16]) {
            unsafe { rulite_fetch_frame(frame, dst.as_mut_ptr(), dst.len() as i32) }
        }
        pub fn stat(kind: i32) -> f64 {
            unsafe { rulite_stat(kind) }
        }
        pub fn brightness(sec: i32) -> f64 {
            unsafe { rulite_brightness(sec) }
        }
        pub fn genre() -> i32 {
            unsafe { rulite_genre() }
        }
        pub fn build_points(genre: i32, dst: &mut [f32]) -> i32 {
            unsafe { rulite_build_points(genre, dst.as_mut_ptr(), dst.len() as i32) }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod imp {
        // Native test path: the same interface served from the dataset
        // files on disk (NEBULA_LIVE_MODE=1 + clip.u16col in the cwd),
        // so the live player can be screenshot-verified under Xvfb. The
        // pixels are identical to the web path; only the transport
        // differs (file slice instead of a JS-hosted engine). Query
        // timings published in the docs come from the Node harness
        // (live/bench_live.mjs), not from here — stat() fetch times
        // below measure this native copy honestly as what they are.
        use std::sync::{Mutex, OnceLock};
        static CLIP: OnceLock<Vec<u16>> = OnceLock::new();
        static CLIP_BYTES: OnceLock<f64> = OnceLock::new();
        static LAST_MS: Mutex<f64> = Mutex::new(0.0);

        fn clip() -> &'static Vec<u16> {
            CLIP.get_or_init(|| {
                let bytes = std::fs::read("clip.u16col").unwrap_or_default();
                let mut v = Vec::new();
                if bytes.len() >= 8 {
                    let n = u64::from_le_bytes(bytes[0..8].try_into().unwrap()) as usize;
                    if bytes.len() == 8 + n * 2 {
                        v = bytes[8..]
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        CLIP_BYTES.set(bytes.len() as f64).ok();
                    }
                }
                v
            })
        }
        pub fn mode() -> i32 {
            std::env::var("NEBULA_LIVE_MODE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        }
        pub fn fetch_frame(frame: i32, dst: &mut [u16]) {
            let t0 = std::time::Instant::now();
            let c = clip();
            let start = frame as usize * dst.len();
            if start + dst.len() <= c.len() {
                dst.copy_from_slice(&c[start..start + dst.len()]);
            }
            *LAST_MS.lock().unwrap() = t0.elapsed().as_secs_f64() * 1000.0;
        }
        pub fn stat(kind: i32) -> f64 {
            let c = clip();
            match kind {
                0 | 1 => *LAST_MS.lock().unwrap(),
                2 => c.len() as f64,
                3 => CLIP_BYTES.get().copied().unwrap_or(0.0),
                // Native screenshot-test hook (never in the wasm build):
                // NEBULA_TEST_MIN_RATING=<x> pins the rating filter so
                // the LIVE overlay's "★ ≥ x" suffix can be verified
                // under Xvfb (points remain the points.bin stand-in).
                8 => std::env::var("NEBULA_TEST_MIN_RATING")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0),
                // Same idea for the era filter (Movies LIVE run
                // 2026-12-10 07:05): NEBULA_TEST_YEAR_MIN/MAX pin the
                // range so the overlay suffix can be screenshot-checked.
                9 => std::env::var("NEBULA_TEST_YEAR_MIN")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0),
                10 => std::env::var("NEBULA_TEST_YEAR_MAX")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(9999.0),
                // Same idea for the votes filter (Movies LIVE run
                // 2026-12-10 09:05): NEBULA_TEST_MIN_VOTES pins the
                // threshold so the overlay suffix can be checked.
                11 => std::env::var("NEBULA_TEST_MIN_VOTES")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0),
                // Same idea for the runtime filter (Movies LIVE run
                // 2026-12-11 09:05): NEBULA_TEST_RUNTIME_MIN/MAX pin
                // the range so the overlay suffix can be checked.
                12 => std::env::var("NEBULA_TEST_RUNTIME_MIN")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0),
                13 => std::env::var("NEBULA_TEST_RUNTIME_MAX")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(9999.0),
                _ => 0.0,
            }
        }
        pub fn brightness(sec: i32) -> f64 {
            let c = clip();
            let px = 256 * 144;
            let start = sec as usize * 20 * px;
            if start + 20 * px > c.len() {
                return 0.0;
            }
            let mut sum = 0f64;
            for &v in &c[start..start + 20 * px] {
                let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                sum += 0.299 * (r as f64 * 255.0 / 31.0)
                    + 0.587 * (g as f64 * 255.0 / 63.0)
                    + 0.114 * (b as f64 * 255.0 / 31.0);
            }
            sum / (20 * px) as f64
        }
        pub fn genre() -> i32 {
            // Native screenshot-test hook (never in the wasm build):
            // NEBULA_TEST_GENRE=<id> pins the selection so the LIVE
            // overlay's genre label can be verified under Xvfb.
            std::env::var("NEBULA_TEST_GENRE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(-1)
        }
        pub fn build_points(_genre: i32, dst: &mut [f32]) -> i32 {
            // Native test path only: serve the shipped points.bin from
            // the cwd as the point set (all-genres layout), so the LIVE
            // movies overlay can be screenshot-verified under Xvfb.
            // The web path's points come from real rulite queries in
            // the page; timings in the docs come from the Node harness.
            let bytes = match std::fs::read("points.bin") {
                Ok(b) => b,
                Err(_) => return 0,
            };
            let n = (bytes.len() / 4).min(dst.len());
            for i in 0..n {
                dst[i] = f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
            }
            n as i32
        }
    }
    pub use imp::*;
}

// Primary-genre names in dictionary (genre id) order — identical to
// live/genres.json, which build_rows.mjs generates from the same IMDb
// dictionary the rulite table encodes. Static copy so the in-app
// overlay can name the selected genre without a new bridge call; the
// improve-log run of 2026-12-10 verifies this table against
// genres.json entry-for-entry. Unknown ids fall back to "genre #id".
const GENRE_NAMES: [&str; 23] = [
    "Drama", "Crime", "Adventure", "Action", "Biography", "Mystery",
    "Comedy", "Horror", "Sci-Fi", "Animation", "Fantasy", "Thriller",
    "Documentary", "Western", "Romance", "Unknown", "Family", "Music",
    "Film-Noir", "History", "Musical", "War", "Adult",
];

fn genre_name(id: i32) -> String {
    GENRE_NAMES
        .get(id as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("genre #{}", id))
}

// Build one point set through the bridge (LIVE movies): the page's JS
// runs the engine queries (group_by + slices), lays the points out and
// writes GalaxyPoint records into the buffer. None when unavailable.
fn bridge_build_points(genre: i32) -> Option<Vec<GalaxyPoint>> {
    let mut buf = vec![0f32; MAX_POINTS * 8];
    let written = bridge::build_points(genre, &mut buf);
    if written <= 0 || written as usize > buf.len() {
        return None;
    }
    points_from_f32(&buf[..written as usize])
}

// ================= NEBULA Player — video stored in rulite =================
// The clip lives in the rulite column database (one row per pixel, frames
// retrievable by random-access point() queries — see ../video/). Playback
// segments (seg_NN.bin) are exported FROM those queries, byte-exact vs the
// ffmpeg reference. Segment format, 16-byte header (all LE):
//   "NSEG" | u16 ver=1 | u16 fps | u16 width | u16 height | u32 start_frame
//   then frame_count * width*height u16 LE RGB565 frames
//   (frame_count derived from body length).
// Player mode is entered only when seg_00.bin sits next to the page/binary;
// the galaxy pages never ship segments, so they fall through untouched.

struct Segment {
    fps: u32,
    width: u32,
    height: u32,
    start_frame: u32,
    frames: Vec<u8>, // raw RGB565 LE bytes
}

impl Segment {
    fn frame_count(&self) -> u32 {
        (self.frames.len() / (self.width as usize * self.height as usize * 2)) as u32
    }
    fn frame_bytes(&self, idx_in_seg: u32) -> &[u8] {
        let fb = self.width as usize * self.height as usize * 2;
        &self.frames[idx_in_seg as usize * fb..(idx_in_seg as usize + 1) * fb]
    }
}

fn parse_segment(bytes: &[u8]) -> Option<Segment> {
    if bytes.len() < 16 || &bytes[0..4] != b"NSEG" {
        return None;
    }
    let u16le = |i: usize| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()) as u32;
    if u16le(4) != 1 {
        return None;
    }
    let (fps, width, height) = (u16le(6), u16le(8), u16le(10));
    let start_frame = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if fps == 0 || fps > 120 || !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
        return None;
    }
    let body = &bytes[16..];
    let frame_bytes = width as usize * height as usize * 2;
    if body.is_empty() || body.len() % frame_bytes != 0 {
        return None;
    }
    Some(Segment { fps, width, height, start_frame, frames: body.to_vec() })
}

// ---- VD2 (2026-12-20): delta+RLE lossless segment format ----
// File seg_NN.vd2, all LE:
//   header 20 B: "NVD2" | u16 ver=1 | u16 fps | u16 width | u16 height
//                | u32 start_frame | u32 frame_count
//   table: frame_count x (u32 offset, u32 size), offsets absolute
//   per-frame payload: u16 token stream producing width*height deltas,
//     delta[i] = frame[i] XOR prev_frame[i] (prev = zeros for frame 0)
//     token t: t & 0x8000 -> zero-run, count = t & 0x7FFF (>= 1)
//              t & 0x4000 -> reserved, invalid
//              else       -> literal-run, count = t & 0x3FFF (>= 1),
//                            followed by count u16 literal delta values
// Decodes to the exact legacy Segment body (byte-exact vs seg_NN.bin,
// verified 160/160 frames by an independent Python decoder). Any
// inconsistency returns None so the caller falls back to legacy.
fn parse_segment_vd2(bytes: &[u8]) -> Option<Segment> {
    if bytes.len() < 20 || &bytes[0..4] != b"NVD2" {
        return None;
    }
    let u16le = |i: usize| -> Option<u32> {
        Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?) as u32)
    };
    let u32le = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
    };
    if u16le(4)? != 1 {
        return None;
    }
    let (fps, width, height) = (u16le(6)?, u16le(8)?, u16le(10)?);
    let start_frame = u32le(12)?;
    let frame_count = u32le(16)? as usize;
    if fps == 0 || fps > 120 || !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
        return None;
    }
    if frame_count == 0 || frame_count > 10_000 {
        return None;
    }
    if bytes.len() < 20 + frame_count * 8 {
        return None;
    }
    let npix = width as usize * height as usize;
    let mut prev = vec![0u16; npix];
    let mut frames: Vec<u8> = Vec::with_capacity(frame_count * npix * 2);
    for f in 0..frame_count {
        let tbase = 20 + f * 8;
        let (off, size) = (u32le(tbase)? as usize, u32le(tbase + 4)? as usize);
        if size == 0 || size % 2 != 0 || off.checked_add(size)? > bytes.len() {
            return None;
        }
        let payload = &bytes[off..off + size];
        let nvals = size / 2;
        let val = |k: usize| -> u16 {
            u16::from_le_bytes(payload[k * 2..k * 2 + 2].try_into().unwrap())
        };
        let mut delta = vec![0u16; npix];
        let (mut ti, mut pos) = (0usize, 0usize);
        while pos < npix {
            if ti >= nvals {
                return None;
            }
            let t = val(ti);
            ti += 1;
            if t & 0x8000 != 0 {
                let cnt = (t & 0x7FFF) as usize;
                if cnt == 0 || pos + cnt > npix {
                    return None;
                }
                pos += cnt; // delta already zero there
            } else if t & 0x4000 != 0 {
                return None;
            } else {
                let cnt = (t & 0x3FFF) as usize;
                if cnt == 0 || pos + cnt > npix || ti + cnt > nvals {
                    return None;
                }
                for k in 0..cnt {
                    delta[pos + k] = val(ti + k);
                }
                ti += cnt;
                pos += cnt;
            }
        }
        if ti != nvals {
            return None;
        }
        for i in 0..npix {
            let v = delta[i] ^ prev[i];
            prev[i] = v;
            frames.extend_from_slice(&v.to_le_bytes());
        }
    }
    Some(Segment { fps, width, height, start_frame, frames })
}

// Try VD2 first (magic-routed), then the legacy NSEG parser untouched.
fn parse_segment_any(bytes: &[u8]) -> Option<Segment> {
    if bytes.len() >= 4 && &bytes[0..4] == b"NVD2" {
        return parse_segment_vd2(bytes);
    }
    parse_segment(bytes)
}

// ---- VD2 native self-test: NEBULA_VD2_FILE + NEBULA_VD2_LEGACY_FILE ----
// The VD2 parse of a segment must equal the legacy parse byte-for-byte.
#[cfg(not(target_arch = "wasm32"))]
fn vd2_self_test() {
    let vd2_path = std::env::var("NEBULA_VD2_FILE").unwrap();
    let legacy_path = std::env::var("NEBULA_VD2_LEGACY_FILE").unwrap();
    let vd2_bytes = std::fs::read(&vd2_path).expect("vd2 readable");
    let legacy_bytes = std::fs::read(&legacy_path).expect("legacy readable");
    let a = parse_segment_vd2(&vd2_bytes).expect("vd2 parses");
    let b = parse_segment(&legacy_bytes).expect("legacy parses");
    assert_eq!(a.fps, b.fps, "vd2 fps");
    assert_eq!(a.width, b.width, "vd2 width");
    assert_eq!(a.height, b.height, "vd2 height");
    assert_eq!(a.start_frame, b.start_frame, "vd2 start_frame");
    assert_eq!(a.frame_count(), b.frame_count(), "vd2 frame_count");
    assert!(a.frames == b.frames, "vd2 frames byte-exact vs legacy");
    println!(
        "VD2 TEST PASS frames={} legacy={} vd2={}",
        a.frame_count(),
        legacy_bytes.len(),
        vd2_bytes.len()
    );
}

// Minimal extractors for the flat meta.json the pipeline emits — no serde
// dependency for two numbers and one array.
fn json_u32(text: &str, key: &str) -> Option<u32> {
    let pos = text.find(key)?;
    let rest = text[pos + key.len()..].trim_start_matches(|c| c == '"' || c == ':' || c == ' ');
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    num.parse().ok()
}

fn json_f32_array(text: &str, key: &str) -> Vec<f32> {
    let mut out = Vec::new();
    if let Some(pos) = text.find(key) {
        if let Some(open) = text[pos..].find('[') {
            let rest = &text[pos + open + 1..];
            if let Some(close) = rest.find(']') {
                for tok in rest[..close].split(',') {
                    if let Ok(v) = tok.trim().parse::<f32>() {
                        out.push(v);
                    }
                }
            }
        }
    }
    out
}

// macroquad's load_file future resolves through a callback-filled slot, so
// it can be polled manually once per frame with a noop waker — this is what
// lets the player prefetch the next segment without blocking rendering.
struct PendingLoad {
    seg: usize,
    vd2: bool, // true while trying seg_NN.vd2; falls back to seg_NN.bin
    fut: std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<u8>, macroquad::Error>>>>,
}

fn seg_load(seg: usize, vd2: bool) -> PendingLoad {
    // load_file's future borrows the path, so leak it (<= total_segs tiny
    // strings for the app's lifetime — bounded and intentional).
    let path: &'static str = if vd2 {
        Box::leak(format!("seg_{:02}.vd2", seg).into_boxed_str())
    } else {
        Box::leak(format!("seg_{:02}.bin", seg).into_boxed_str())
    };
    PendingLoad { seg, vd2, fut: Box::pin(macroquad::file::load_file(path)) }
}

fn poll_load(p: &mut PendingLoad) -> Option<Result<Vec<u8>, macroquad::Error>> {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone_raw(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    unsafe fn noop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone_raw, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    match p.fut.as_mut().poll(&mut cx) {
        Poll::Ready(v) => Some(v),
        Poll::Pending => None,
    }
}

async fn run_player(first: Segment, meta_text: Option<String>) {
    use std::collections::HashMap;
    let meta = meta_text.unwrap_or_default();
    let fps = first.fps as f64;
    let seg_len = first.frame_count();
    let total_frames = json_u32(&meta, "\"frames\"").unwrap_or(seg_len * 8);
    let total_segs = (total_frames / seg_len.max(1)) as usize;
    let duration = total_frames as f64 / fps;
    let brightness = json_f32_array(&meta, "\"brightness\"");
    let bright_max = brightness.iter().cloned().fold(1.0_f32, f32::max);

    let (vw, vh) = (first.width, first.height);
    let mut image = Image::gen_image_color(vw as u16, vh as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);

    let mut segs: HashMap<usize, Segment> = HashMap::new();
    segs.insert(0, first);
    let mut pending: Option<PendingLoad> = None;
    let mut start_load = |seg: usize,
                          pending: &mut Option<PendingLoad>,
                          last_query: &mut String,
                          why: &str| {
        let a = seg as u32 * seg_len;
        *last_query = format!(
            "query ({}): frames {}-{} · seg_{:02}.vd2 · rulite point() x{}",
            why,
            a,
            a + seg_len - 1,
            seg,
            seg_len * vw * vh
        );
        *pending = Some(seg_load(seg, true));
    };

    let mut last_query = format!(
        "query (startup): frames 0-{} · seg_00 (VD2 delta+RLE or legacy) · rulite point() x{}",
        seg_len - 1,
        seg_len * vw * vh
    );
    let mut playing = true;
    let mut time_pos: f64 = 0.0;
    let mut displayed: i64 = -1;
    // Headless-verification hook (native runs only): seek once at t>=1s to
    // the second named by the env var, so screenshots can prove seeking.
    let test_seek: Option<f64> = std::env::var("NEBULA_PLAYER_TEST_SEEK")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut test_seek_done = false;

    loop {
        let dt = get_frame_time().min(0.05) as f64;
        let (sw, sh) = (screen_width(), screen_height());

        // ---- resolve any finished segment load ----
        if let Some(p) = &mut pending {
            if let Some(res) = poll_load(p) {
                let seg_idx = p.seg;
                let was_vd2 = p.vd2;
                pending = None;
                let parsed = match res {
                    Ok(bytes) => parse_segment_any(&bytes),
                    Err(_) => None,
                };
                match parsed {
                    Some(seg) => {
                        if !was_vd2 {
                            last_query = last_query.replace(".vd2", ".bin (legacy fallback)");
                        }
                        segs.insert(seg_idx, seg);
                    }
                    // VD2 missing/corrupt -> retry this segment as legacy.
                    None if was_vd2 => {
                        pending = Some(seg_load(seg_idx, false));
                    }
                    None => {}
                }
            }
        }

        if playing {
            time_pos += dt;
            if time_pos >= duration {
                time_pos -= duration; // loop the clip
            }
        }
        if let Some(target) = test_seek {
            if !test_seek_done && time_pos >= 1.0 {
                time_pos = target.clamp(0.0, duration - 0.01);
                test_seek_done = true;
            }
        }

        let frame_idx = ((time_pos * fps) as u32).min(total_frames - 1);
        let cur_seg = (frame_idx / seg_len) as usize;

        // ---- make sure the current segment is in memory (seek/fetch) ----
        if !segs.contains_key(&cur_seg) {
            let need_new = match &pending {
                None => true,
                Some(p) => p.seg != cur_seg,
            };
            if need_new {
                start_load(cur_seg, &mut pending, &mut last_query, "seek");
            }
        } else if pending.is_none() {
            // ---- prefetch the next segment while playing ----
            let next = cur_seg + 1;
            if next < total_segs && !segs.contains_key(&next) {
                start_load(next, &mut pending, &mut last_query, "prefetch");
            }
        }

        // ---- upload the current frame to the texture when it changes ----
        if frame_idx as i64 != displayed {
            if let Some(seg) = segs.get(&cur_seg) {
                let src = seg.frame_bytes(frame_idx - seg.start_frame);
                for (i, px) in src.chunks_exact(2).enumerate() {
                    let v = u16::from_le_bytes([px[0], px[1]]) as u32;
                    let (r5, g6, b5) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                    let o = i * 4;
                    image.bytes[o] = ((r5 << 3) | (r5 >> 2)) as u8;
                    image.bytes[o + 1] = ((g6 << 2) | (g6 >> 4)) as u8;
                    image.bytes[o + 2] = ((b5 << 3) | (b5 >> 2)) as u8;
                    image.bytes[o + 3] = 255;
                }
                texture.update(&image);
                displayed = frame_idx as i64;
            }
        }

        // ---- layout ----
        let ui_h = 118.0_f32;
        let area_h = (sh - ui_h).max(50.0);
        let scale = (sw / vw as f32).min(area_h / vh as f32);
        let (dw, dh) = (vw as f32 * scale, vh as f32 * scale);
        let (dx, dy) = ((sw - dw) / 2.0, (area_h - dh) / 2.0);
        let bar_x = 18.0_f32;
        let bar_w = sw - 36.0;
        let bar_y = sh - 30.0;
        let bar_h = 10.0_f32;

        // ---- input ----
        if is_key_pressed(KeyCode::Space) {
            playing = !playing;
        }
        if is_key_pressed(KeyCode::Right) {
            time_pos = (time_pos + 1.0).min(duration - 0.01);
        }
        if is_key_pressed(KeyCode::Left) {
            time_pos = (time_pos - 1.0).max(0.0);
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let (mx, my) = mouse_position();
            if my >= bar_y - 6.0 && my <= bar_y + bar_h + 6.0 && mx >= bar_x && mx <= bar_x + bar_w {
                // click-to-seek on the progress bar
                let frac = ((mx - bar_x) / bar_w).clamp(0.0, 1.0) as f64;
                time_pos = frac * (duration - 0.01);
                displayed = -1;
            } else if mx >= dx && mx <= dx + dw && my >= dy && my <= dy + dh {
                playing = !playing;
            }
        }

        // ---- draw ----
        clear_background(BLACK);
        if segs.contains_key(&cur_seg) {
            draw_texture_ex(
                &texture,
                dx,
                dy,
                WHITE,
                DrawTextureParams { dest_size: Some(vec2(dw, dh)), ..Default::default() },
            );
        } else {
            draw_text("querying rulite…", sw / 2.0 - 90.0, area_h / 2.0, 28.0, WHITE);
        }
        if !playing {
            draw_text("|| PAUSED", sw / 2.0 - 52.0, dy + 34.0, 26.0, WHITE);
        }

        let dim = Color::new(0.75, 0.8, 1.0, 0.9);
        draw_text("NEBULA Player - video stored in rulite, drawn by macroquad", 18.0, sh - 92.0, 22.0, WHITE);
        draw_text(
            &format!(
                "frame {}/{} · t={:.2}s / {:.0}s · {} · FPS {} · segs cached {}/{}",
                frame_idx + 1,
                total_frames,
                time_pos,
                duration,
                if playing { "playing" } else { "paused" },
                get_fps(),
                segs.len(),
                total_segs
            ),
            18.0,
            sh - 70.0,
            18.0,
            dim,
        );
        draw_text(&last_query, 18.0, sh - 50.0, 16.0, Color::new(0.55, 0.62, 0.9, 0.9));

        // per-second brightness chart (rulite group_by result from meta.json)
        if !brightness.is_empty() {
            let chart_x = sw - 18.0 - brightness.len() as f32 * 30.0;
            let base = sh - 44.0;
            draw_text("avg brightness/s", chart_x, sh - 92.0, 14.0, dim);
            for (i, b) in brightness.iter().enumerate() {
                let bh = (b / bright_max) * 30.0;
                let bx = chart_x + i as f32 * 30.0;
                let col = if i == (frame_idx / seg_len) as usize {
                    Color::new(1.0, 0.75, 0.3, 1.0)
                } else {
                    Color::new(0.4, 0.5, 0.95, 0.85)
                };
                draw_rectangle(bx, base - bh, 22.0, bh, col);
            }
        }

        // progress bar with per-second ticks
        draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.16, 0.18, 0.3, 1.0));
        let frac = (frame_idx as f32 + 1.0) / total_frames as f32;
        draw_rectangle(bar_x, bar_y, bar_w * frac, bar_h, Color::new(0.45, 0.6, 1.0, 1.0));
        for s in 1..total_segs {
            let tx = bar_x + bar_w * (s as f32 / total_segs as f32);
            draw_rectangle(tx, bar_y - 3.0, 1.5, bar_h + 6.0, Color::new(0.6, 0.65, 0.9, 0.8));
        }

        next_frame().await;
    }
}

// ================= NEBULA Player LIVE — rulite WASM in the page =========
// Same player, but the frames are NOT read from segment files: every
// displayed frame is one live batch query (slice_u16) against the
// rulite engine hosted by the page (see mod bridge). The whole 8 s clip
// is one packed u16 column — 5,898,240 rows, 11,796,488 B in memory
// (the f64 form of the same column is 47,185,928 B; the full 5-column
// f64 database is 235,929,640 B). Seek = a new query; nothing is
// prefetched or exported.
async fn run_live_player() {
    const VW: u32 = 256;
    const VH: u32 = 144;
    const FPS: f64 = 20.0;
    let px = (VW * VH) as usize;
    let rows = bridge::stat(bridge::STAT_ROWS) as usize;
    let total_frames = (rows / px.max(1)).max(1) as u32;
    let duration = total_frames as f64 / FPS;
    let dataset_bytes = bridge::stat(bridge::STAT_DATASET_BYTES);
    let boot_ms = bridge::stat(bridge::STAT_BOOT_MS);

    let secs = (total_frames as f64 / FPS).ceil() as i32;
    let brightness: Vec<f32> = (0..secs).map(|s| bridge::brightness(s) as f32).collect();
    let bright_max = brightness.iter().cloned().fold(1.0_f32, f32::max);

    let mut image = Image::gen_image_color(VW as u16, VH as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    let mut frame_buf: Vec<u16> = vec![0; px];

    let mut playing = true;
    let mut time_pos: f64 = 0.0;
    let mut displayed: i64 = -1;
    let mut last_fetch_ms = 0.0_f64;
    let mut median_fetch_ms = 0.0_f64;
    // Headless-verification hook, same as the segment player.
    let test_seek: Option<f64> = std::env::var("NEBULA_PLAYER_TEST_SEEK")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut test_seek_done = false;

    loop {
        let dt = get_frame_time().min(0.05) as f64;
        let (sw, sh) = (screen_width(), screen_height());

        if playing {
            time_pos += dt;
            if time_pos >= duration {
                time_pos -= duration;
            }
        }
        if let Some(target) = test_seek {
            if !test_seek_done && time_pos >= 1.0 {
                time_pos = target.clamp(0.0, duration - 0.01);
                test_seek_done = true;
            }
        }
        let frame_idx = ((time_pos * FPS) as u32).min(total_frames - 1);

        // ---- THE live query: one batch slice per displayed frame ----
        if frame_idx as i64 != displayed {
            bridge::fetch_frame(frame_idx as i32, &mut frame_buf);
            last_fetch_ms = bridge::stat(bridge::STAT_LAST_FETCH_MS);
            median_fetch_ms = bridge::stat(bridge::STAT_MEDIAN_FETCH_MS);
            for (i, &v) in frame_buf.iter().enumerate() {
                let v = v as u32;
                let (r5, g6, b5) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                let o = i * 4;
                image.bytes[o] = ((r5 << 3) | (r5 >> 2)) as u8;
                image.bytes[o + 1] = ((g6 << 2) | (g6 >> 4)) as u8;
                image.bytes[o + 2] = ((b5 << 3) | (b5 >> 2)) as u8;
                image.bytes[o + 3] = 255;
            }
            texture.update(&image);
            displayed = frame_idx as i64;
        }

        // ---- layout (same geometry as the segment player) ----
        let ui_h = 118.0_f32;
        let area_h = (sh - ui_h).max(50.0);
        let scale = (sw / VW as f32).min(area_h / VH as f32);
        let (dw, dh) = (VW as f32 * scale, VH as f32 * scale);
        let (dx, dy) = ((sw - dw) / 2.0, (area_h - dh) / 2.0);
        let bar_x = 18.0_f32;
        let bar_w = sw - 36.0;
        let bar_y = sh - 30.0;
        let bar_h = 10.0_f32;

        // ---- input (same controls as the segment player) ----
        if is_key_pressed(KeyCode::Space) {
            playing = !playing;
        }
        if is_key_pressed(KeyCode::Right) {
            time_pos = (time_pos + 1.0).min(duration - 0.01);
        }
        if is_key_pressed(KeyCode::Left) {
            time_pos = (time_pos - 1.0).max(0.0);
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let (mx, my) = mouse_position();
            if my >= bar_y - 6.0 && my <= bar_y + bar_h + 6.0 && mx >= bar_x && mx <= bar_x + bar_w {
                let frac = ((mx - bar_x) / bar_w).clamp(0.0, 1.0) as f64;
                time_pos = frac * (duration - 0.01);
                displayed = -1;
            } else if mx >= dx && mx <= dx + dw && my >= dy && my <= dy + dh {
                playing = !playing;
            }
        }

        // ---- draw ----
        clear_background(BLACK);
        draw_texture_ex(
            &texture,
            dx,
            dy,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(dw, dh)), ..Default::default() },
        );
        if !playing {
            draw_text("|| PAUSED", sw / 2.0 - 52.0, dy + 34.0, 26.0, WHITE);
        }
        let dim = Color::new(0.75, 0.8, 1.0, 0.9);
        draw_text("NEBULA Player LIVE - rulite WASM in-page, frames by live query", 18.0, sh - 92.0, 22.0, WHITE);
        draw_text(
            &format!(
                "frame {}/{} · t={:.2}s / {:.0}s · {} · FPS {} · slice_u16 last {:.3} ms · median {:.3} ms",
                frame_idx + 1,
                total_frames,
                time_pos,
                duration,
                if playing { "playing" } else { "paused" },
                get_fps(),
                last_fetch_ms,
                median_fetch_ms
            ),
            18.0,
            sh - 70.0,
            18.0,
            dim,
        );
        draw_text(
            &format!(
                "rulite DB: {} rows · 1 packed u16 column {:.1} MB (f64 form 47.2 MB) · engine boot {:.0} ms · no segment files",
                rows,
                dataset_bytes / 1_000_000.0,
                boot_ms
            ),
            18.0,
            sh - 50.0,
            16.0,
            Color::new(0.55, 0.62, 0.9, 0.9),
        );

        if !brightness.is_empty() {
            let chart_x = sw - 18.0 - brightness.len() as f32 * 30.0;
            let base = sh - 44.0;
            draw_text("avg brightness/s", chart_x, sh - 92.0, 14.0, dim);
            for (i, b) in brightness.iter().enumerate() {
                let bh = (b / bright_max) * 30.0;
                let bx = chart_x + i as f32 * 30.0;
                let col = if i == (frame_idx as usize / FPS as usize) {
                    Color::new(1.0, 0.75, 0.3, 1.0)
                } else {
                    Color::new(0.4, 0.5, 0.95, 0.85)
                };
                draw_rectangle(bx, base - bh, 22.0, bh, col);
            }
        }

        draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.16, 0.18, 0.3, 1.0));
        let frac = (frame_idx as f32 + 1.0) / total_frames as f32;
        draw_rectangle(bar_x, bar_y, bar_w * frac, bar_h, Color::new(0.45, 0.6, 1.0, 1.0));
        for s in 1..secs {
            let tx = bar_x + bar_w * (s as f32 / secs as f32);
            draw_rectangle(tx, bar_y - 3.0, 1.5, bar_h + 6.0, Color::new(0.6, 0.65, 0.9, 0.8));
        }

        next_frame().await;
    }
}

// Fullscreen texture -> render-target pass used by the Day 2 bloom
// chain. Every pass draws with flip_y (the same convention as the
// existing scene->screen post pass), so orientation is preserved pass
// to pass — verified natively against the asymmetric Movies clusters,
// whose halos must sit on the clusters, not mirrored.
fn rt_pass(rt: &RenderTarget, src: &Texture2D, w: f32, h: f32) {
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h));
    cam.render_target = Some(rt.clone());
    set_camera(&cam);
    clear_background(BLACK);
    draw_texture_ex(
        src,
        0.0,
        0.0,
        WHITE,
        DrawTextureParams { flip_y: true, dest_size: Some(vec2(w, h)), ..Default::default() },
    );
    set_default_camera();
}

fn window_conf() -> macroquad::conf::Conf {
    // Native-only test hook (Day 3): NEBULA_WINDOW=<w>x<h> sizes the
    // window for portrait/mobile screenshots; wasm ignores it (the
    // canvas fills the page there).
    #[cfg(not(target_arch = "wasm32"))]
    let (win_w, win_h) = std::env::var("NEBULA_WINDOW")
        .ok()
        .and_then(|s| {
            let mut it = s.split('x');
            Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
        })
        .unwrap_or((1280, 720));
    #[cfg(target_arch = "wasm32")]
    let (win_w, win_h) = (1280, 720);
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: "NEBULA".to_owned(),
            window_width: win_w,
            window_height: win_h,
            ..Default::default()
        },
        // Option A (Tony, 2026-12-09): macroquad's default per-drawcall cap
        // (10k verts / 5k indices) clamped each 3k-point chunk (12k / 18k),
        // silently dropping ~71% of the galaxy. 80k/120k fits a chunk — and
        // even all 20k points in one draw call — with headroom.
        draw_call_vertex_capacity: 80_000,
        draw_call_index_capacity: 120_000,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Day 3 native self-test hook (not compiled into the wasm ship):
    // NEBULA_TOUCH_TEST=1 verifies the pure touch/aspect helpers.
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("NEBULA_TOUCH_TEST").is_ok() {
        touch_self_test();
        audio_self_test();
        hero_self_test();
        shape_self_test();
        galaxy_self_test();
        game_self_test();
        tour_self_test();
        playground_self_test();
        config_self_test();
        hard_self_test();
        if std::env::var("NEBULA_PB2_FILE").is_ok() {
            pb2_self_test();
        }
        if std::env::var("NEBULA_VD2_FILE").is_ok() {
            vd2_self_test();
        }
        if std::env::var("NEBULA_GLTF_FILE").is_ok() {
            gltf_self_test();
        }
        if std::env::var("NEBULA_GLOBE_FILE").is_ok() {
            globe_self_test();
        }
        if std::env::var("NEBULA_STARS_FILE").is_ok() {
            stars_self_test();
        }
        if std::env::var("NEBULA_EXO_FILE").is_ok() {
            exo_self_test();
        }
        if std::env::var("NEBULA_CHESS_FILE").is_ok() {
            chess_self_test();
        }
        if std::env::var("NEBULA_WORDNET_FILE").is_ok() {
            wordnet_self_test();
        }
        if std::env::var("NEBULA_ABO_FILE").is_ok() {
            abo_self_test();
        }
        if std::env::var("NEBULA_ASMR_FILE").is_ok() {
            asmr_self_test();
        }
        if std::env::var("NEBULA_UNIPROT_FILE").is_ok() {
            uniprot_self_test();
        }
        if std::env::var("NEBULA_GSO_FILE").is_ok() {
            gso_self_test();
        }
        if std::env::var("NEBULA_POLY_FILE").is_ok() {
            poly_self_test();
        }
        if std::env::var("NEBULA_MET_FILE").is_ok() {
            met_self_test();
        }
        if std::env::var("NEBULA_HF_FILE").is_ok() {
            hf_self_test();
        }
        if std::env::var("NEBULA_CROSSREF_FILE").is_ok() {
            crossref_self_test();
        }
        if std::env::var("NEBULA_AIRPORTS_FILE").is_ok() {
            airports_self_test();
        }
        if std::env::var("NEBULA_CITIES_FILE").is_ok() {
            cities_self_test();
        }
        if std::env::var("NEBULA_POWER_FILE").is_ok() {
            power_self_test();
        }
        if std::env::var("NEBULA_VOLCANO_FILE").is_ok() {
            volcano_self_test();
        }
        if std::env::var("NEBULA_ZOOS_FILE").is_ok() {
            zoos_self_test();
        }
        if std::env::var("NEBULA_PARKS_FILE").is_ok() {
            parks_self_test();
        }
        if std::env::var("NEBULA_CATHEDRALS_FILE").is_ok() {
            cathedrals_self_test();
        }
        if std::env::var("NEBULA_CONCERTHALLS_FILE").is_ok() {
            concerthalls_self_test();
        }
        if std::env::var("NEBULA_SYNAGOGUES_FILE").is_ok() {
            synagogues_self_test();
        }
        if std::env::var("NEBULA_OPERAHOUSES_FILE").is_ok() {
            operahouses_self_test();
        }
        if std::env::var("NEBULA_AMUSEMENTPARKS_FILE").is_ok() {
            amusementparks_self_test();
        }
        if std::env::var("NEBULA_WINERIES_FILE").is_ok() {
            wineries_self_test();
        }
        if std::env::var("NEBULA_BREWERIES_FILE").is_ok() {
            breweries_self_test();
        }
        if std::env::var("NEBULA_WINDMILLS_FILE").is_ok() {
            windmills_self_test();
        }
        if std::env::var("NEBULA_FORTRESSES_FILE").is_ok() {
            fortresses_self_test();
        }
        if std::env::var("NEBULA_OBSERVATORIES_FILE").is_ok() {
            observatories_self_test();
        }
        if std::env::var("NEBULA_WATERTOWERS_FILE").is_ok() {
            watertowers_self_test();
        }
        if std::env::var("NEBULA_OBELISKS_FILE").is_ok() {
            obelisks_self_test();
        }
        if std::env::var("NEBULA_CLOCKTOWERS_FILE").is_ok() {
            clocktowers_self_test();
        }
        if std::env::var("NEBULA_AMPHITHEATRES_FILE").is_ok() {
            amphitheatres_self_test();
        }
        if std::env::var("NEBULA_BOTANICALGARDENS_FILE").is_ok() {
            botanicalgardens_self_test();
        }
        if std::env::var("NEBULA_CITYGATES_FILE").is_ok() {
            citygates_self_test();
        }
        if std::env::var("NEBULA_THEATRES_FILE").is_ok() {
            theatres_self_test();
        }
        if std::env::var("NEBULA_MARKETPLACES_FILE").is_ok() {
            marketplaces_self_test();
        }
        if std::env::var("NEBULA_ABBEYS_FILE").is_ok() {
            abbeys_self_test();
        }
        if std::env::var("NEBULA_BASILICAS_FILE").is_ok() {
            basilicas_self_test();
        }
        if std::env::var("NEBULA_UNESCO_FILE").is_ok() {
            unesco_self_test();
        }
        if std::env::var("NEBULA_LIGHTHOUSES_FILE").is_ok() {
            lighthouses_self_test();
        }
        if std::env::var("NEBULA_PEAKS_FILE").is_ok() {
            peaks_self_test();
        }
        if std::env::var("NEBULA_STADIUMS_FILE").is_ok() {
            stadiums_self_test();
        }
        if std::env::var("NEBULA_BRIDGES_FILE").is_ok() {
            bridges_self_test();
        }
        if std::env::var("NEBULA_WATERFALLS_FILE").is_ok() {
            waterfalls_self_test();
        }
        if std::env::var("NEBULA_CASTLES_FILE").is_ok() {
            castles_self_test();
        }
        if std::env::var("NEBULA_STATIONS_FILE").is_ok() {
            stations_self_test();
        }
        if std::env::var("NEBULA_MUSEUMS_FILE").is_ok() {
            museums_self_test();
        }
        if std::env::var("NEBULA_PALACES_FILE").is_ok() {
            palaces_self_test();
        }
        if std::env::var("NEBULA_SKYSCRAPERS_FILE").is_ok() {
            skyscrapers_self_test();
        }
        if std::env::var("NEBULA_UNIVERSITIES_FILE").is_ok() {
            universities_self_test();
        }
        if std::env::var("NEBULA_RIVERS_FILE").is_ok() {
            rivers_self_test();
        }
        if std::env::var("NEBULA_SMITHSONIAN_FILE").is_ok() {
            smithsonian_self_test();
        }
        if std::env::var("NEBULA_LAKES_FILE").is_ok() {
            lakes_self_test();
        }
        if std::env::var("NEBULA_ISLANDS_FILE").is_ok() {
            islands_self_test();
        }
        if std::env::var("NEBULA_METEORITES_FILE").is_ok() {
            meteorites_self_test();
        }
        if std::env::var("NEBULA_SATELLITES_FILE").is_ok() {
            satellites_self_test();
        }
        if std::env::var("NEBULA_OPENALEX_FILE").is_ok() {
            openalex_self_test();
        }
        if std::env::var("NEBULA_MUSICBRAINZ_FILE").is_ok() {
            musicbrainz_self_test();
        }
        if std::env::var("NEBULA_EDGAR_FILE").is_ok() {
            edgar_self_test();
        }
        if std::env::var("NEBULA_ROUTES_FILE").is_ok() {
            routes_self_test();
        }
        if std::env::var("NEBULA_GHCN_FILE").is_ok() {
            ghcn_self_test();
        }
        if std::env::var("NEBULA_QUAKE_FILE").is_ok() {
            quake_self_test();
        }
    }

    // LIVE player mode: the hosting page registered the rulite bridge
    // (a real rulite WASM engine lives in the page) — frames come from
    // live queries, not files. Probed first; absent bridge -> 0.
    if bridge::mode() == 1 {
        run_live_player().await;
        return;
    }

    // Player mode (NEBULA Player): if a segment file sits next to the
    // page, the video player owns the app; galaxy modes below never see
    // segments. VD2 (seg_00.vd2) is tried first; the legacy seg_00.bin
    // path is the untouched fallback when VD2 is absent or invalid.
    let mut player_first: Option<Segment> = None;
    if let Ok(bytes) = macroquad::file::load_file("seg_00.vd2").await {
        player_first = parse_segment_vd2(&bytes);
    }
    if player_first.is_none() {
        if let Ok(bytes) = macroquad::file::load_file("seg_00.bin").await {
            player_first = parse_segment(&bytes);
        }
    }
    if let Some(seg) = player_first {
        let meta = macroquad::file::load_string("meta.json").await.ok();
        run_player(seg, meta).await;
        return;
    }

    // NEBULA HARD mode: a hard.bin next to the page (magic + city seed)
    // hands the app to the hard-3D spike — real meshes, a shadow-mapped
    // sun, a cinematic camera. Every other page falls through exactly
    // as before (the file simply is not there).
    if let Ok(bytes) = macroquad::file::load_file("hard.bin").await {
        if let Some(seed) = parse_hard_bin(&bytes) {
            run_hard(seed).await;
            return;
        }
    }

    let point_material = load_material(
        ShaderSource::Glsl { vertex: POINT_VERT, fragment: POINT_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_angle", UniformType::Float1),
                UniformDesc::new("u_time", UniformType::Float1),
                UniformDesc::new("u_bass", UniformType::Float1),
                UniformDesc::new("u_mid", UniformType::Float1),
                UniformDesc::new("u_treble", UniformType::Float1),
                UniformDesc::new("u_audio_on", UniformType::Float1),
            ],
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::One,
                )),
                depth_write: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("point material");

    let post_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: POST_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_time", UniformType::Float1),
                UniformDesc::new("u_bloom_strength", UniformType::Float1),
                UniformDesc::new("u_exposure", UniformType::Float1),
                UniformDesc::new("u_vig", UniformType::Float1),
                UniformDesc::new("u_grain_amt", UniformType::Float1),
                UniformDesc::new("u_ca_amt", UniformType::Float1),
                UniformDesc::new("u_sat", UniformType::Float1),
            ],
            textures: vec!["u_bloom".to_string()],
            ..Default::default()
        },
    )
    .expect("post material");

    // Day 2 fake bloom materials: bright-pass + separable blur.
    let bright_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: BRIGHT_FRAG },
        MaterialParams {
            uniforms: vec![UniformDesc::new("u_threshold", UniformType::Float1)],
            ..Default::default()
        },
    )
    .expect("bright material");
    let blur_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: BLUR_FRAG },
        MaterialParams {
            uniforms: vec![UniformDesc::new("u_dir", UniformType::Float2)],
            ..Default::default()
        },
    )
    .expect("blur material");

    // LIVE movies mode: the page hosts the rulite engine; the initial
    // point set is built by live queries (group_by + slices) in JS and
    // pushed through the bridge. Falls through to the file modes when
    // the bridge is absent or returns nothing.
    let mut live_movies = bridge::mode() == 2;
    let mut gltf_mode = false;
    let mut globe_mode = false;
    let mut stars_mode = false;
    let mut exo_mode = false;
    let mut chess_mode = false;
    let mut wordnet_mode = false;
    let mut abo_mode = false;
    let mut asmr_mode = false;
    let mut uniprot_mode = false;
    let mut gso_mode = false;
    let mut poly_mode = false;
    let mut met_mode = false;
    let mut hf_mode = false;
    let mut crossref_mode = false;
    let mut airports_mode = false;
    let mut cities_mode = false;
    let mut power_mode = false;
    let mut ghcn_mode = false;
    let mut volcano_mode = false;
    let mut zoos_mode = false;
    let mut parks_mode = false;
    let mut cathedrals_mode = false;
    let mut concerthalls_mode = false;
    let mut synagogues_mode = false;
    let mut operahouses_mode = false;
    let mut amusementparks_mode = false;
    let mut wineries_mode = false;
    let mut breweries_mode = false;
    let mut windmills_mode = false;
    let mut fortresses_mode = false;
    let mut observatories_mode = false;
    let mut watertowers_mode = false;
    let mut obelisks_mode = false;
    let mut clocktowers_mode = false;
    let mut amphitheatres_mode = false;
    let mut botanicalgardens_mode = false;
    let mut citygates_mode = false;
    let mut theatres_mode = false;
    let mut marketplaces_mode = false;
    let mut abbeys_mode = false;
    let mut basilicas_mode = false;
    let mut unesco_mode = false;
    let mut lighthouses_mode = false;
    let mut peaks_mode = false;
    let mut stadiums_mode = false;
    let mut bridges_mode = false;
    let mut smithsonian_mode = false;
    let mut waterfalls_mode = false;
    let mut museums_mode = false;
    let mut skyscrapers_mode = false;
    let mut palaces_mode = false;
    let mut universities_mode = false;
    let mut stations_mode = false;
    let mut castles_mode = false;
    let mut rivers_mode = false;
    let mut lakes_mode = false;
    let mut islands_mode = false;
    let mut meteorites_mode = false;
    let mut satellites_mode = false;
    let mut openalex_mode = false;
    let mut musicbrainz_mode = false;
    let mut edgar_mode = false;
    let mut routes_mode = false;
    let mut quake_mode = false;
    let (points, data_mode) = if live_movies {
        match bridge_build_points(-1) {
            Some(pts) => (pts, true),
            None => {
                live_movies = false;
                (generate_points(), false)
            }
        }
    } else {
        // Hugging Face mode first: an hf.bin next to the page (same
        // record format; then met.bin, poly.bin, ...); HYG Stars: a
        // stars.bin next to the page (same record
        // format as points.bin — brightest 20,000 stars of the HYG v4.4
        // catalog at true directions, log-compressed radius; see
        // ../stars/gen_stars.py); then Day 10 globe; then Day 8 glTF;
        // then the points.bin data mode; else procedural.
        match macroquad::file::load_file("skyscrapers.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    skyscrapers_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("palaces.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    palaces_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("universities.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    universities_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("museums.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    museums_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("stations.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    stations_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("castles.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    castles_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("waterfalls.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    waterfalls_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("smithsonian.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    smithsonian_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("rivers.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    rivers_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("lakes.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    lakes_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("islands.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    islands_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("bridges.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    bridges_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("stadiums.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    stadiums_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("peaks.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    peaks_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("satellites.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    satellites_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("meteorites.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    meteorites_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("unesco.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    unesco_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("routes.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    routes_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("volcanoes.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    volcano_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("observatories.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        observatories_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("watertowers.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        watertowers_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("obelisks.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        obelisks_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("clocktowers.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        clocktowers_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("theatres.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        theatres_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("abbeys.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        abbeys_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("basilicas.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        basilicas_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("marketplaces.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        marketplaces_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("citygates.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        citygates_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("botanicalgardens.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        botanicalgardens_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("amphitheatres.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        amphitheatres_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("fortresses.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        fortresses_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("windmills.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        windmills_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("breweries.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        breweries_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("wineries.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        wineries_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("amusementparks.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        amusementparks_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("operahouses.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        operahouses_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("synagogues.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        synagogues_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("concerthalls.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        concerthalls_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("cathedrals.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        cathedrals_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("parks.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        parks_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("zoos.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => {
                        zoos_mode = true;
                        (pts, true)
                    }
                    None => (generate_points(), false),
                },
            Err(_) => match macroquad::file::load_file("ghcn.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    ghcn_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("power.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    power_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("cities.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    cities_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("airports.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    airports_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("quake.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    quake_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("crossref.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    crossref_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("hf.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    hf_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("met.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    met_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("poly.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    poly_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("gso.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    gso_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("uniprot.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    uniprot_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("asmr.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    asmr_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("abo.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    abo_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("wordnet.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    wordnet_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("chess.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    chess_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("exo.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    exo_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("stars.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    stars_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("globe.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    globe_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("model.glb").await {
            Ok(bytes) => match parse_glb_points(&bytes) {
                Some(pts) => {
                    gltf_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("openalex.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    openalex_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("musicbrainz.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    musicbrainz_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("edgar.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    edgar_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("lighthouses.bin").await {
            Ok(bytes) => match parse_points_bin(&bytes) {
                Some(pts) => {
                    lighthouses_mode = true;
                    (pts, true)
                }
                None => (generate_points(), false),
            },
            Err(_) => match macroquad::file::load_file("points.bin").await {
                Ok(bytes) => match parse_points_bin(&bytes) {
                    Some(pts) => (pts, true),
                    None => (generate_points(), false),
                },
                Err(_) => (generate_points(), false),
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            },
            }
            },
            },
            },
            },
            },
            },
            },
            }
        }
    };
    let mut total_points = points.len();
    // LIVE movies morph state: display lerps toward target on genre change
    let mut display_points: Vec<GalaxyPoint> = points.clone();
    let mut from_points: Vec<GalaxyPoint> = points.clone();
    let mut target_points: Vec<GalaxyPoint> = points;
    let mut cur_genre: i32 = -1;
    let mut last_rev: i64 = 0;
    let mut morph_t: f32 = 1.0;
    let mut last_query_ms: f64 = bridge::stat(bridge::STAT_BUILD_MS);
    // Day 5 shape-morph state (procedural mode only): base points keep
    // the spiral layout + per-point size/colour; M cycles the shape and
    // display centres lerp from -> target over ~1.4 s (same smoothstep
    // as the LIVE movies morph). NEBULA_TEST_SHAPE=<0-3> (native only)
    // pins a shape at t=1 for screenshot checks.
    let shape_base: Vec<GalaxyPoint> = target_points.clone();
    let mut shape_idx: u8 = 0;
    let mut shape_from: Vec<Vec3> = shape_positions(0, &shape_base);
    let mut shape_target: Vec<Vec3> = shape_from.clone();
    let mut shape_t: f32 = 1.0;
    #[cfg(not(target_arch = "wasm32"))]
    if !data_mode {
        if let Ok(s) = std::env::var("NEBULA_TEST_SHAPE") {
            if let Ok(v) = s.parse::<u8>() {
                if v < SHAPE_COUNT {
                    shape_idx = v;
                    let pos = shape_positions(v, &shape_base);
                    for (p, c) in display_points.iter_mut().zip(&pos) {
                        p.center = *c;
                    }
                    target_points = display_points.clone();
                    shape_from = pos.clone();
                    shape_target = pos;
                }
            }
        }
    }
    // Day 12 Morph Match state (procedural mode only). Off by default;
    // NEBULA_TEST_GAME=1 (native only) pins a mid-game state so the
    // overlay can be screenshot-checked.
    let mut game_on = false;
    let mut game_over = false;
    let mut game_round: u8 = 0;
    let mut game_score: u32 = 0;
    let mut game_time: f32 = GAME_ROUND_SECS;
    let mut game_tgt: u8 = 1;
    // Day 13 v2 auto-tour state (procedural mode only). Off by
    // default; NEBULA_TEST_TOUR=<step> (native only) pins the tour
    // at a step so the composed state can be screenshot-checked.
    let mut tour_on = false;
    let mut tour_step_idx: usize = 0;
    let mut tour_time: f32 = 0.0;
    #[cfg(not(target_arch = "wasm32"))]
    if !data_mode && std::env::var("NEBULA_TEST_GAME").is_ok() {
        game_on = true;
        game_round = 1;
        game_score = 206;
        game_time = 7.3;
        game_tgt = game_target(game_round, shape_idx);
    }
    let mut chunks = build_chunks(&display_points);
    // Day 6 shader playground state: current look + user trims on top
    // (bloom trim in [0, 1.5], exposure trim in [1.0, 2.0] effective).
    // NEBULA_TEST_LOOK=<0-4> (native only) pins a look for screenshots.
    let mut look_idx: u8 = 0;
    let mut bloom_trim: f32 = 0.0;
    let mut exposure_trim: f32 = 0.0;
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(s) = std::env::var("NEBULA_TEST_LOOK") {
        if let Ok(v) = s.parse::<u8>() {
            if v < LOOK_COUNT {
                look_idx = v;
            }
        }
    }
    // Day 9 configurator state (glTF mode only): finish + point-size
    // step, recomputed from the untouched base points on every change.
    // NEBULA_TEST_FINISH / NEBULA_TEST_SIZE (native only) pin a config
    // for screenshot checks.
    let config_base: Vec<GalaxyPoint> = target_points.clone();
    let mut finish_idx: u8 = 0;
    let mut size_idx: usize = 1;
    #[cfg(not(target_arch = "wasm32"))]
    if gltf_mode {
        let mut dirty = false;
        if let Ok(s) = std::env::var("NEBULA_TEST_FINISH") {
            if let Ok(v) = s.parse::<u8>() {
                if v < FINISH_COUNT {
                    finish_idx = v;
                    dirty = true;
                }
            }
        }
        if let Ok(s) = std::env::var("NEBULA_TEST_SIZE") {
            if let Ok(v) = s.parse::<usize>() {
                if v < SIZE_STEPS.len() {
                    size_idx = v;
                    dirty = true;
                }
            }
        }
        if dirty {
            display_points = apply_config(&config_base, finish_idx, size_idx);
            target_points = display_points.clone();
            chunks = build_chunks(&display_points);
        }
    }
    // nebula haze (procedural galaxy only)
    let fog_chunks = if !data_mode { build_chunks(&generate_fog()) } else { Vec::new() };

    // camera orbit state (damped). Day 4: start at the hero intro
    // position; targets are HERO_HOME, so the damping flies the
    // camera in on load. NEBULA_TEST_PRESET=<1-4> (native only) pins
    // both current and target to a preset for screenshot checks.
    let (mut yaw, mut pitch, mut dist) = hero_intro_start();
    let (mut t_yaw, mut t_pitch, mut t_dist) = HERO_HOME;
    // Day 10: the globe (R=7.5 sphere) needs a wider home than the
    // galaxy disk — at dist 17 the visible half-height is ~7.0 and the
    // poles crop. Pull the home target back to 21 in globe mode only.
    if globe_mode {
        t_dist = 21.0;
    }
    // HYG Stars: the star field is a sphere of radius 9.5 (log-compressed
    // catalog distances) — same wide home as the globe.
    if stars_mode {
        t_dist = 21.0;
    }
    // NASA Exoplanets: same 9.5-radius log-distance sphere — same home.
    if exo_mode {
        t_dist = 21.0;
    }
    // Lichess Chess: cluster field spans ~11 units across — pull home
    // back a touch so edge clusters are not cropped.
    if chess_mode {
        t_dist = 26.0;
    }
    // WordNet: same lexfile-cluster field span as chess — same home.
    if wordnet_mode {
        t_dist = 26.0;
    }
    // ABO: same product-cluster field span — same home.
    if abo_mode {
        t_dist = 26.0;
    }
    // ASMR: same class-cluster field span — same home.
    if asmr_mode {
        t_dist = 26.0;
    }
    // UniProt: same organism-cluster field span — same home.
    if uniprot_mode {
        t_dist = 26.0;
    }
    // GSO: same brand-cluster field span — same home.
    if gso_mode {
        t_dist = 26.0;
    }
    // Poly Haven: same category-cluster field span — same home.
    if poly_mode {
        t_dist = 26.0;
    }
    // The Met: same department-cluster field span — same home.
    if met_mode {
        t_dist = 26.0;
    }
    // Hugging Face: same pipeline-cluster field span — same home.
    if hf_mode {
        t_dist = 26.0;
    }
    // Crossref: same publisher-cluster field span — same home.
    if crossref_mode {
        t_dist = 26.0;
    }
    // OpenAlex: same field-cluster span — same home.
    if openalex_mode {
        t_dist = 26.0;
    }
    // MusicBrainz: same country-cluster span — same home.
    if musicbrainz_mode {
        t_dist = 26.0;
    }
    // SEC EDGAR: same form-cluster span — same home.
    if edgar_mode {
        t_dist = 26.0;
    }
    // Earthquakes: true-position globe of radius 7.5 — wide home so
    // the whole sphere fits the frame.
    // Cities: true-position globe of radius 7.5 — same wide home.
    if cities_mode {
        t_dist = 26.0;
    }
    // Power: true-position globe of radius 7.5 — same wide home.
    if power_mode {
        t_dist = 26.0;
    }
    // GHCN: true-position globe of radius 7.5 — same wide home.
    if ghcn_mode {
        t_dist = 26.0;
    }
    // Volcanoes: true-position globe of radius 7.5 — same wide home.
    if volcano_mode {
        t_dist = 26.0;
    }
    // Zoos: true-position globe of radius 7.5 — same wide home.
    if zoos_mode {
        t_dist = 26.0;
    }
    // Parks: true-position globe of radius 7.5 — same wide home.
    if parks_mode {
        t_dist = 26.0;
    }
    // Cathedrals: true-position globe of radius 7.5 — same wide home.
    if cathedrals_mode {
        t_dist = 26.0;
    }
    // Concert Halls: true-position globe of radius 7.5 — same wide home.
    if concerthalls_mode {
        t_dist = 26.0;
    }
    // Synagogues: true-position globe of radius 7.5 — same wide home.
    if synagogues_mode {
        t_dist = 26.0;
    }
    // Opera Houses: true-position globe of radius 7.5 — same wide home.
    if operahouses_mode {
        t_dist = 26.0;
    }
    // Amusement Parks: true-position globe of radius 7.5 — same wide home.
    if amusementparks_mode {
        t_dist = 26.0;
    }
    // Wineries: true-position globe of radius 7.5 — same wide home.
    if wineries_mode {
        t_dist = 26.0;
    }
    // Breweries: true-position globe of radius 7.5 — same wide home.
    if breweries_mode {
        t_dist = 26.0;
    }
    // Windmills: true-position globe of radius 7.5 — same wide home.
    if windmills_mode {
        t_dist = 26.0;
    }
    // Fortresses: true-position globe of radius 7.5 — same wide home.
    if fortresses_mode {
        t_dist = 26.0;
    }
    // Observatories: true-position globe of radius 7.5 — same wide home.
    if observatories_mode {
        t_dist = 26.0;
    }
    // Water Towers: true-position globe of radius 7.5 — same wide home.
    if watertowers_mode {
        t_dist = 26.0;
    }
    // Obelisks: true-position globe of radius 7.5 — same wide home.
    if obelisks_mode {
        t_dist = 26.0;
    }
    // Clock Towers: true-position globe of radius 7.5 — same wide home.
    if clocktowers_mode {
        t_dist = 26.0;
    }
    // Amphitheatres: true-position globe of radius 7.5 — same wide home.
    if amphitheatres_mode {
        t_dist = 26.0;
    }
    // Botanical Gardens: true-position globe of radius 7.5 — same wide home.
    if botanicalgardens_mode {
        t_dist = 26.0;
    }
    // City Gates: true-position globe of radius 7.5 — same wide home.
    if citygates_mode {
        t_dist = 26.0;
    }
    // Theatres: true-position globe of radius 7.5 — same wide home.
    if theatres_mode {
        t_dist = 26.0;
    }
    // Marketplaces: true-position globe of radius 7.5 — same wide home.
    if marketplaces_mode {
        t_dist = 26.0;
    }
    // Abbeys: true-position globe of radius 7.5 — same wide home.
    if abbeys_mode {
        t_dist = 26.0;
    }
    // Basilicas: true-position globe of radius 7.5 — same wide home.
    if basilicas_mode {
        t_dist = 26.0;
    }
    // UNESCO: true-position globe of radius 7.5 — same wide home.
    if unesco_mode {
        t_dist = 26.0;
    }
    // Lighthouses: true-position globe of radius 7.5 — same wide home.
    if lighthouses_mode {
        t_dist = 26.0;
    }
    // Peaks: true-position globe of radius 7.5 — same wide home.
    if peaks_mode {
        t_dist = 26.0;
    }
    // Stadiums: true-position globe of radius 7.5 — same wide home.
    if stadiums_mode {
        t_dist = 26.0;
    }
    // Bridges: true-position globe of radius 7.5 — same wide home.
    if bridges_mode {
        t_dist = 26.0;
    }
    // Islands: true-position globe of radius 7.5 — same wide home.
    if islands_mode {
        t_dist = 26.0;
    }
    // Rivers: true-position globe of radius 7.5 — same wide home.
    if rivers_mode {
        t_dist = 26.0;
    }
    // Waterfalls: true-position globe of radius 7.5 — same wide home.
    if waterfalls_mode {
        t_dist = 26.0;
    }
    // Skyscrapers: true-position globe of radius 7.5 — same wide home.
    if skyscrapers_mode {
        t_dist = 26.0;
    }
    // Palaces: true-position globe of radius 7.5 — same wide home.
    if palaces_mode {
        t_dist = 26.0;
    }
    // Universities: true-position globe of radius 7.5 — same wide home.
    if universities_mode {
        t_dist = 26.0;
    }
    // Museums: true-position globe of radius 7.5 — same wide home.
    if museums_mode {
        t_dist = 26.0;
    }
    // Stations: true-position globe of radius 7.5 — same wide home.
    if stations_mode {
        t_dist = 26.0;
    }
    // Castles: true-position globe of radius 7.5 — same wide home.
    if castles_mode {
        t_dist = 26.0;
    }
    // Lakes: true-position globe of radius 7.5 — same wide home.
    if lakes_mode {
        t_dist = 26.0;
    }
    // Meteorites: true-position globe of radius 7.5 — same wide home.
    if meteorites_mode {
        t_dist = 26.0;
    }
    // Satellites: schematic orbital shells out to radius ~12.25 —
    // same wide home as the other globe demos.
    if satellites_mode {
        t_dist = 26.0;
    }
    // Flight Routes: arc samples around the R=7.5 sphere (with the
    // illustrative lift) — same wide home.
    if routes_mode {
        t_dist = 26.0;
    }
    if airports_mode {
        t_dist = 26.0;
    }
    if quake_mode {
        t_dist = 26.0;
    }
    // Day 11: audio-reactive is ON by default in globe mode only and
    // toggled with A. NEBULA_TEST_AUDIO_T pins the band time and
    // NEBULA_TEST_AUDIO_OFF=1 forces it off (native screenshot hooks).
    let mut audio_on = globe_mode;
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("NEBULA_TEST_AUDIO_OFF").is_ok() {
        audio_on = false;
    }
    let audio_t_pin: Option<f32> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::env::var("NEBULA_TEST_AUDIO_T").ok().and_then(|s| s.parse().ok())
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(s) = std::env::var("NEBULA_TEST_PRESET") {
        if let Some(p) = s.parse::<u8>().ok().and_then(hero_preset) {
            (yaw, pitch, dist) = p;
            (t_yaw, t_pitch, t_dist) = p;
        }
    }
    // Day 13: pin the v2 tour at a step (native screenshot hook):
    // camera, shape and look all land on the step's composed state.
    #[cfg(not(target_arch = "wasm32"))]
    if !data_mode {
        if let Ok(s) = std::env::var("NEBULA_TEST_TOUR") {
            if let Ok(v) = s.parse::<usize>() {
                tour_on = true;
                tour_time = 0.0;
                let (p, sh, lk) = tour_step(v % TOUR_STEPS);
                // idx holds the NEXT step once one is applied
                tour_step_idx = (v + 1) % TOUR_STEPS;
                if let Some(hp) = hero_preset(p) {
                    (yaw, pitch, dist) = hp;
                    (t_yaw, t_pitch, t_dist) = hp;
                }
                shape_idx = sh;
                let pos = shape_positions(sh, &shape_base);
                for (pt, c) in display_points.iter_mut().zip(&pos) {
                    pt.center = *c;
                }
                target_points = display_points.clone();
                shape_from = pos.clone();
                shape_target = pos;
                shape_t = 1.0;
                chunks = build_chunks(&display_points);
                look_idx = lk;
            }
        }
    }
    let mut angle = 0.0_f32;
    let mut paused = false;
    let mut show_debug = true;
    let mut last_click = -1.0_f64;
    let mut prev_pinch: Option<f32> = None;
    let mut prev_touch: Option<Vec2> = None;
    // Day 3: double-tap reset + fling inertia + touch-aware help text
    let mut last_tap_t = -1.0_f64;
    let mut last_tap_pos = Vec2::ZERO;
    let mut fling_yaw = 0.0_f32; // rad/s, applied while no finger is down
    let mut fling_pitch = 0.0_f32;
    let mut touch_seen = false;

    // auto-quality state
    let mut quality = 0_usize;
    let mut low_fps_time = 0.0_f32;
    let mut high_fps_time = 0.0_f32;

    let mut scene_target: Option<RenderTarget> = None;
    // Day 2 bloom targets at half resolution: bright, blur A, blur B
    let mut bloom_targets: Option<(RenderTarget, RenderTarget, RenderTarget)> = None;

    loop {
        let dt = get_frame_time().min(0.05);
        let now = get_time();

        // ---- input: drag orbit / wheel zoom / pinch zoom ----
        if is_mouse_button_down(MouseButton::Left) {
            let d = mouse_delta_position();
            t_yaw -= d.x * 2.6;
            t_pitch = (t_pitch + d.y * 2.2).clamp(-1.35, 1.35);
        }
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            t_dist = (t_dist - wheel * 1.4).clamp(6.0, 34.0);
        }
        let touches = touches();
        if !touches.is_empty() {
            touch_seen = true;
        }
        if touches.len() == 1 {
            let t = touches[0].clone();
            if t.phase == TouchPhase::Started {
                // double-tap resets the camera (touch twin of dbl-click)
                if is_double_tap(last_tap_t, last_tap_pos, now, t.position) {
                    t_yaw = 0.6;
                    t_pitch = 0.45;
                    t_dist = 17.0;
                    fling_yaw = 0.0;
                    fling_pitch = 0.0;
                    last_tap_t = -1.0;
                } else {
                    last_tap_t = now;
                    last_tap_pos = t.position;
                }
                fling_yaw = 0.0;
                fling_pitch = 0.0;
            }
            if t.phase == TouchPhase::Moved {
                if let Some(prev) = prev_touch {
                    let d = t.position - prev;
                    let dyaw = touch_gain_yaw(d.x, screen_width());
                    let dpitch = touch_gain_pitch(d.y, screen_height());
                    t_yaw -= dyaw;
                    t_pitch = (t_pitch + dpitch).clamp(-1.35, 1.35);
                    // fling velocity (rad/s), smoothed; released below
                    if dt > 0.0 {
                        fling_yaw = fling_yaw * 0.6 + (-dyaw / dt) * 0.4;
                        fling_pitch = fling_pitch * 0.6 + (dpitch / dt) * 0.4;
                    }
                }
            }
            prev_touch = Some(t.position);
            prev_pinch = None;
        } else if touches.len() == 2 {
            let p = (touches[0].position - touches[1].position).length();
            if let Some(prev) = prev_pinch {
                t_dist = (t_dist - (p - prev) * 0.03).clamp(6.0, 34.0);
            }
            prev_pinch = Some(p);
            fling_yaw = 0.0;
            fling_pitch = 0.0;
        } else {
            prev_pinch = None;
            prev_touch = None;
            // fling inertia: a released swipe keeps orbiting, decaying
            // exponentially (~0.35 s half-life feel via exp(-3dt))
            if fling_yaw.abs() > 0.01 || fling_pitch.abs() > 0.01 {
                if !is_mouse_button_down(MouseButton::Left) {
                    t_yaw += fling_yaw * dt;
                    t_pitch = (t_pitch + fling_pitch * dt).clamp(-1.35, 1.35);
                    let decay = (-3.0 * dt).exp();
                    fling_yaw *= decay;
                    fling_pitch *= decay;
                } else {
                    fling_yaw = 0.0;
                    fling_pitch = 0.0;
                }
            }
        }
        // double-click / double-tap resets the camera
        if is_mouse_button_pressed(MouseButton::Left) {
            if now - last_click < 0.32 {
                t_yaw = 0.6;
                t_pitch = 0.45;
                t_dist = 17.0;
            }
            last_click = now;
        }
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
        }
        if is_key_pressed(KeyCode::H) {
            show_debug = !show_debug;
        }
        // Day 11: A toggles the globe's audio-reactive pulse
        if globe_mode && is_key_pressed(KeyCode::A) {
            audio_on = !audio_on;
        }
        // Day 12 Morph Match: G (re)starts the game (procedural only)
        if !data_mode && is_key_pressed(KeyCode::G) {
            game_on = true;
            game_over = false;
            game_round = 0;
            game_score = 0;
            game_time = GAME_ROUND_SECS;
            game_tgt = game_target(0, shape_idx);
        }
        if game_on && !paused {
            game_time -= dt;
            if game_time <= 0.0 {
                // round timed out: no score, advance or finish
                if game_round + 1 >= GAME_ROUNDS {
                    game_on = false;
                    game_over = true;
                } else {
                    game_round += 1;
                    game_time = GAME_ROUND_SECS;
                    game_tgt = game_target(game_round, shape_idx);
                }
            }
        }
        // Day 13 NEBULA v2 auto-tour: T toggles it (procedural only,
        // never during a Morph Match game). Any manual input stops
        // it at once, so the tour never fights the user.
        if !data_mode && is_key_pressed(KeyCode::T) {
            if tour_on {
                tour_on = false;
            } else if !game_on {
                tour_on = true;
                tour_step_idx = 0;
                tour_time = TOUR_STEP_SECS; // apply step 0 this frame
            }
        }
        if tour_on
            && (is_mouse_button_pressed(MouseButton::Left)
                || wheel != 0.0
                || is_key_pressed(KeyCode::M)
                || is_key_pressed(KeyCode::P)
                || is_key_pressed(KeyCode::Key1)
                || is_key_pressed(KeyCode::Key2)
                || is_key_pressed(KeyCode::Key3)
                || is_key_pressed(KeyCode::Key4))
        {
            tour_on = false;
        }
        if tour_on && !paused {
            tour_time += dt;
            if tour_time >= TOUR_STEP_SECS {
                tour_time = 0.0;
                let (p, sh, lk) = tour_step(tour_step_idx);
                if let Some((y, pp, d)) = hero_preset(p) {
                    t_yaw = y;
                    t_pitch = pp;
                    t_dist = d;
                    fling_yaw = 0.0;
                    fling_pitch = 0.0;
                }
                if sh != shape_idx {
                    shape_idx = sh;
                    shape_from = display_points.iter().map(|pt| pt.center).collect();
                    shape_target = shape_positions(sh, &shape_base);
                    shape_t = 0.0;
                }
                look_idx = lk;
                bloom_trim = 0.0;
                exposure_trim = 0.0;
                tour_step_idx = (tour_step_idx + 1) % TOUR_STEPS;
            }
        }
        // Day 5 shape-morph: M cycles spiral -> sphere -> ring -> cube
        // (procedural mode only; data modes keep their real layouts)
        if !data_mode && is_key_pressed(KeyCode::M) {
            shape_idx = (shape_idx + 1) % SHAPE_COUNT;
            shape_from = display_points.iter().map(|p| p.center).collect();
            shape_target = shape_positions(shape_idx, &shape_base);
            shape_t = 0.0;
        }
        if !data_mode && shape_t < 1.0 {
            shape_t = (shape_t + dt / 1.4).min(1.0);
            let t = shape_t * shape_t * (3.0 - 2.0 * shape_t);
            let fl = shape_from.len().max(1);
            let tl = shape_target.len().max(1);
            for (i, p) in display_points.iter_mut().enumerate() {
                let a = shape_from[i % fl];
                let b = shape_target[i % tl];
                p.center = a.lerp(b, t);
            }
            if shape_t >= 1.0 {
                for (i, p) in display_points.iter_mut().enumerate() {
                    p.center = shape_target[i % tl];
                }
                // Day 12: landing the target shape with the morph
                // finished scores the round and advances the game.
                if game_on && shape_idx == game_tgt {
                    game_score += game_round_score(game_time);
                    if game_round + 1 >= GAME_ROUNDS {
                        game_on = false;
                        game_over = true;
                    } else {
                        game_round += 1;
                        game_time = GAME_ROUND_SECS;
                        game_tgt = game_target(game_round, shape_idx);
                    }
                }
            }
            chunks = build_chunks(&display_points);
        }

        // Day 6 shader playground: P cycles the post look; [ ] trim
        // bloom, - = trim exposure (effective values clamp in render).
        // Switching look resets the trims so each look starts pure.
        if is_key_pressed(KeyCode::P) {
            look_idx = (look_idx + 1) % LOOK_COUNT;
            bloom_trim = 0.0;
            exposure_trim = 0.0;
        }
        if is_key_pressed(KeyCode::LeftBracket) {
            bloom_trim = trim_clamp(bloom_trim, -0.1, -1.5, 1.5);
        }
        if is_key_pressed(KeyCode::RightBracket) {
            bloom_trim = trim_clamp(bloom_trim, 0.1, -1.5, 1.5);
        }
        if is_key_pressed(KeyCode::Minus) {
            exposure_trim = trim_clamp(exposure_trim, -0.1, -1.0, 1.0);
        }
        if is_key_pressed(KeyCode::Equal) {
            exposure_trim = trim_clamp(exposure_trim, 0.1, -1.0, 1.0);
        }

        // Day 9 configurator (glTF mode only): C cycles the finish,
        // S cycles the point-size step; both rebuild from the base
        // points so positions never drift and combos are exact.
        if gltf_mode && is_key_pressed(KeyCode::C) {
            finish_idx = (finish_idx + 1) % FINISH_COUNT;
            display_points = apply_config(&config_base, finish_idx, size_idx);
            target_points = display_points.clone();
            chunks = build_chunks(&display_points);
        }
        if gltf_mode && is_key_pressed(KeyCode::S) {
            size_idx = (size_idx + 1) % SIZE_STEPS.len();
            display_points = apply_config(&config_base, finish_idx, size_idx);
            target_points = display_points.clone();
            chunks = build_chunks(&display_points);
        }

        // Day 4 hero presets: keys 1-4 retarget the damped camera
        for (key, idx) in [
            (KeyCode::Key1, 1u8),
            (KeyCode::Key2, 2),
            (KeyCode::Key3, 3),
            (KeyCode::Key4, 4),
        ] {
            if is_key_pressed(key) {
                if let Some((y, p, d)) = hero_preset(idx) {
                    t_yaw = y;
                    t_pitch = p;
                    t_dist = d;
                    fling_yaw = 0.0;
                    fling_pitch = 0.0;
                }
            }
        }

        // damping
        let k = 1.0 - (-dt * 7.0).exp();
        yaw += (t_yaw - yaw) * k;
        pitch += (t_pitch - pitch) * k;
        dist += (t_dist - dist) * k;

        if !paused {
            angle += dt * 0.12;
        }

        // ---- auto-quality: shed points under sustained <45 FPS, restore when comfortable ----
        let fps = get_fps() as f32;
        if fps > 0.0 && fps < 45.0 {
            low_fps_time += dt;
            high_fps_time = 0.0;
            if low_fps_time > 2.0 && quality < QUALITY_LEVELS.len() - 1 {
                quality += 1;
                low_fps_time = 0.0;
            }
        } else if fps >= 57.0 {
            high_fps_time += dt;
            low_fps_time = 0.0;
            if high_fps_time > 6.0 && quality > 0 {
                quality -= 1;
                high_fps_time = 0.0;
            }
        } else {
            low_fps_time = 0.0;
            high_fps_time = 0.0;
        }
        let active_points = QUALITY_LEVELS[quality].min(total_points);
        let active_chunks = active_points.div_ceil(CHUNK_POINTS);

        // ---- LIVE movies: poll the page's genre selection; a change
        // re-queries the engine (in JS) and morphs the galaxy over ~1.2 s
        if live_movies {
            let g = bridge::genre();
            // The page bumps a view revision on any view-param change
            // that is not a genre change (currently the min-rating
            // slider); rebuild + morph when either changes. Pages that
            // do not provide stat 7 return 0 forever, so their behaviour
            // is exactly the old genre-only polling.
            let rev = bridge::stat(bridge::STAT_VIEW_REV) as i64;
            if g != cur_genre || rev != last_rev {
                if let Some(pts) = bridge_build_points(g) {
                    from_points = display_points.clone();
                    target_points = pts;
                    cur_genre = g;
                    last_rev = rev;
                    morph_t = 0.0;
                    last_query_ms = bridge::stat(bridge::STAT_BUILD_MS);
                }
            }
            if morph_t < 1.0 {
                morph_t = (morph_t + dt / 1.2).min(1.0);
                let t = morph_t * morph_t * (3.0 - 2.0 * morph_t);
                let fl = from_points.len().max(1);
                let tl = target_points.len().max(1);
                let n = fl.max(tl);
                display_points.clear();
                for i in 0..n {
                    let a = from_points[i % fl];
                    let b = target_points[i % tl];
                    let mut p = GalaxyPoint {
                        center: a.center.lerp(b.center, t),
                        size: a.size + (b.size - a.size) * t,
                        color: Color::new(
                            a.color.r + (b.color.r - a.color.r) * t,
                            a.color.g + (b.color.g - a.color.g) * t,
                            a.color.b + (b.color.b - a.color.b) * t,
                            a.color.a + (b.color.a - a.color.a) * t,
                        ),
                    };
                    if i >= tl {
                        p.size *= 1.0 - t; // leaving points shrink out
                    }
                    if i >= fl {
                        p.size *= t; // entering points grow in
                    }
                    display_points.push(p);
                }
                total_points = display_points.len();
                chunks = build_chunks(&display_points);
                if morph_t >= 1.0 {
                    display_points = target_points.clone();
                    total_points = display_points.len();
                    chunks = build_chunks(&display_points);
                }
            }
        }

        // ---- render scene to target, then post pass to screen ----
        let (w, h) = (screen_width(), screen_height());
        let need_new = match &scene_target {
            Some(rt) => (rt.texture.width() - w).abs() > 1.0 || (rt.texture.height() - h).abs() > 1.0,
            None => true,
        };
        if need_new {
            scene_target = Some(render_target(w as u32, h as u32));
            let (bw, bh) = ((w / 2.0).max(1.0) as u32, (h / 2.0).max(1.0) as u32);
            bloom_targets = Some((render_target(bw, bh), render_target(bw, bh), render_target(bw, bh)));
        }
        let rt = scene_target.as_ref().unwrap();
        let (bright_rt, blur_a, blur_b) = bloom_targets.as_ref().unwrap();

        // Day 3: portrait/narrow screens pull the camera back so the
        // whole disk stays in frame (aspect_fit = 1.0 in landscape).
        let fit_dist = dist * aspect_fit(if h > 0.0 { w / h } else { 1.0 });
        let cam_pos = vec3(
            fit_dist * pitch.cos() * yaw.sin(),
            fit_dist * pitch.sin(),
            fit_dist * pitch.cos() * yaw.cos(),
        );
        {
            let mut cam = Camera3D {
                position: cam_pos,
                target: vec3(0.0, 0.0, 0.0),
                up: vec3(0.0, 1.0, 0.0),
                ..Default::default()
            };
            cam.render_target = Some(rt.clone());
            set_camera(&cam);
            clear_background(BLACK);
            point_material.set_uniform("u_angle", angle);
            point_material.set_uniform("u_time", now as f32);
            // Day 11: feed the synthesized band levels (globe only)
            let (ab, am, at) = audio_bands(audio_t_pin.unwrap_or(now as f32));
            let aon = if audio_on && globe_mode { 1.0f32 } else { 0.0 };
            point_material.set_uniform("u_bass", if aon > 0.0 { ab } else { 0.0 });
            point_material.set_uniform("u_mid", if aon > 0.0 { am } else { 0.0 });
            point_material.set_uniform("u_treble", if aon > 0.0 { at } else { 0.0 });
            point_material.set_uniform("u_audio_on", aon);
            gl_use_material(&point_material);
            for chunk in chunks.iter().take(active_chunks) {
                draw_mesh(chunk);
            }
            // spiral haze only belongs to the spiral shape
            if shape_idx == 0 {
                for chunk in fog_chunks.iter() {
                    draw_mesh(chunk);
                }
            }
            gl_use_default_material();
        }

        // ---- Day 2 fake bloom: bright-pass, blur ping-pong, composite ----
        // Day 6: the active playground look drives threshold + post.
        let look = post_look(look_idx);
        let eff_bloom = trim_clamp(look.bloom, bloom_trim, 0.0, 1.5);
        let eff_exposure = trim_clamp(look.exposure, exposure_trim, 1.0, 2.0);
        let (bw, bh) = (w / 2.0, h / 2.0);
        bright_material.set_uniform("u_threshold", look.threshold);
        gl_use_material(&bright_material);
        rt_pass(bright_rt, &rt.texture, bw, bh);
        gl_use_default_material();
        // two H/V rounds at half res: A holds the result last, B final
        blur_material.set_uniform("u_dir", vec2(1.0 / bw, 0.0));
        gl_use_material(&blur_material);
        rt_pass(blur_a, &bright_rt.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(0.0, 1.0 / bh));
        rt_pass(blur_b, &blur_a.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(1.0 / bw, 0.0));
        rt_pass(blur_a, &blur_b.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(0.0, 1.0 / bh));
        rt_pass(blur_b, &blur_a.texture, bw, bh);
        gl_use_default_material();

        set_default_camera();
        clear_background(BLACK);
        post_material.set_uniform("u_time", now as f32);
        post_material.set_uniform("u_bloom_strength", eff_bloom);
        post_material.set_uniform("u_exposure", eff_exposure);
        post_material.set_uniform("u_vig", look.vig);
        post_material.set_uniform("u_grain_amt", look.grain);
        post_material.set_uniform("u_ca_amt", look.ca);
        post_material.set_uniform("u_sat", look.sat);
        post_material.set_texture("u_bloom", blur_b.texture.clone());
        gl_use_material(&post_material);
        // render-target texture is flipped on Y
        draw_texture_ex(
            &rt.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams { flip_y: true, dest_size: Some(vec2(w, h)), ..Default::default() },
        );
        gl_use_default_material();

        if show_debug {
            // Day 3: shrink overlay type on narrow (phone) screens
            let ui = (w.min(h) / 800.0).clamp(0.62, 1.0);
            draw_text(
                if live_movies {
                    "NEBULA x Movies LIVE"
                } else if edgar_mode {
                    "NEBULA x SEC EDGAR"
                } else if musicbrainz_mode {
                    "NEBULA x MusicBrainz"
                } else if openalex_mode {
                    "NEBULA x OpenAlex"
                } else if satellites_mode {
                    "NEBULA x Satellites"
                } else if skyscrapers_mode {
                    "NEBULA x Skyscrapers"
                } else if palaces_mode {
                    "NEBULA x Palaces"
                } else if universities_mode {
                    "NEBULA x Universities"
                } else if museums_mode {
                    "NEBULA x Museums"
                } else if stations_mode {
                    "NEBULA x Train Stations"
                } else if castles_mode {
                    "NEBULA x Castles"
                } else if waterfalls_mode {
                    "NEBULA x Waterfalls"
                } else if smithsonian_mode {
                    "NEBULA x Smithsonian"
                } else if rivers_mode {
                    "NEBULA x Rivers"
                } else if lakes_mode {
                    "NEBULA x Lakes"
                } else if islands_mode {
                    "NEBULA x Islands"
                } else if bridges_mode {
                    "NEBULA x Bridges"
                } else if stadiums_mode {
                    "NEBULA x Stadiums"
                } else if peaks_mode {
                    "NEBULA x Peaks"
                } else if lighthouses_mode {
                    "NEBULA x Lighthouses"
                } else if unesco_mode {
                    "NEBULA x UNESCO"
                } else if meteorites_mode {
                    "NEBULA x Meteorites"
                } else if routes_mode {
                    "NEBULA x Flight Routes"
                } else if volcano_mode {
                    "NEBULA x Volcanoes"
                } else if zoos_mode {
                    "NEBULA x Zoos"
                } else if parks_mode {
                    "NEBULA x Parks"
                } else if cathedrals_mode {
                    "NEBULA x Cathedrals"
                } else if concerthalls_mode {
                    "NEBULA x Concert Halls"
                } else if synagogues_mode {
                    "NEBULA x Synagogues"
                } else if operahouses_mode {
                    "NEBULA x Opera Houses"
                } else if amusementparks_mode {
                    "NEBULA x Amusement Parks"
                } else if wineries_mode {
                    "NEBULA x Wineries"
                } else if breweries_mode {
                    "NEBULA x Breweries"
                } else if windmills_mode {
                    "NEBULA x Windmills"
                } else if fortresses_mode {
                    "NEBULA x Fortresses"
                } else if observatories_mode {
                    "NEBULA x Observatories"
                } else if watertowers_mode {
                    "NEBULA x Water Towers"
                } else if obelisks_mode {
                    "NEBULA x Obelisks"
                } else if clocktowers_mode {
                    "NEBULA x Clock Towers"
                } else if amphitheatres_mode {
                    "NEBULA x Amphitheatres"
                } else if botanicalgardens_mode {
                    "NEBULA x Botanical Gardens"
                } else if citygates_mode {
                    "NEBULA x City Gates"
                } else if theatres_mode {
                    "NEBULA x Theatres"
                } else if marketplaces_mode {
                    "NEBULA x Marketplaces"
                } else if abbeys_mode {
                    "NEBULA x Abbeys"
                } else if basilicas_mode {
                    "NEBULA x Basilicas"
                } else if ghcn_mode {
                    "NEBULA x GHCN"
                } else if power_mode {
                    "NEBULA x Power"
                } else if cities_mode {
                    "NEBULA x Cities"
                } else if airports_mode {
                    "NEBULA x Airports"
                } else if quake_mode {
                    "NEBULA x Earthquakes"
                } else if crossref_mode {
                    "NEBULA x Crossref"
                } else if hf_mode {
                    "NEBULA x Hugging Face"
                } else if met_mode {
                    "NEBULA x The Met"
                } else if poly_mode {
                    "NEBULA x Poly Haven"
                } else if gso_mode {
                    "NEBULA x GSO"
                } else if uniprot_mode {
                    "NEBULA x UniProt"
                } else if asmr_mode {
                    "NEBULA x ASMR"
                } else if abo_mode {
                    "NEBULA x ABO"
                } else if wordnet_mode {
                    "NEBULA x WordNet"
                } else if chess_mode {
                    "NEBULA x Chess"
                } else if exo_mode {
                    "NEBULA x Exoplanets"
                } else if stars_mode {
                    "NEBULA x Stars"
                } else if globe_mode {
                    "NEBULA x Globe"
                } else if gltf_mode {
                    "NEBULA x glTF"
                } else if data_mode {
                    "NEBULA x Movies"
                } else {
                    "NEBULA v2"
                },
                18.0 * ui,
                30.0 * ui,
                26.0 * ui,
                WHITE,
            );
            draw_text(
                &format!(
                    "FPS {} · {} points · {}",
                    fps as i32,
                    active_points,
                    if w < 640.0 {
                        // short form: the long help line overflows phones
                        if touch_seen { "drag orbit · pinch zoom · 2x-tap reset" } else { "drag orbit · pinch zoom" }
                    } else if touch_seen {
                        "drag orbit · pinch zoom · double-tap reset"
                    } else {
                        "drag orbit · wheel zoom · dbl-click reset · Space pause · 1-4 hero views · M morph · P shader look · G game · T v2 tour"
                    }
                ),
                18.0 * ui,
                54.0 * ui,
                18.0 * ui,
                Color::new(0.75, 0.8, 1.0, 0.9),
            );
            if !data_mode && !live_movies {
                draw_text(
                    &format!("shape: {} · press M to morph", shape_name(shape_idx)),
                    18.0 * ui,
                    76.0 * ui,
                    16.0 * ui,
                    Color::new(0.55, 0.62, 0.9, 0.9),
                );
                // Day 12 Morph Match status (procedural mode only;
                // y=120 is free here -- gltf/globe own it in their modes)
                if game_on {
                    draw_text(
                        &format!(
                            "GAME round {}/{} · target: {} · score {} · {:.0}s left · M morph to target",
                            game_round + 1,
                            GAME_ROUNDS,
                            shape_name(game_tgt),
                            game_score,
                            game_time.max(0.0).ceil()
                        ),
                        18.0 * ui,
                        120.0 * ui,
                        16.0 * ui,
                        Color::new(1.0, 0.85, 0.45, 0.95),
                    );
                } else if game_over {
                    draw_text(
                        &format!("GAME OVER · final score {} · press G to play again", game_score),
                        18.0 * ui,
                        120.0 * ui,
                        16.0 * ui,
                        Color::new(1.0, 0.85, 0.45, 0.95),
                    );
                } else {
                    draw_text(
                        "press G to play Morph Match",
                        18.0 * ui,
                        120.0 * ui,
                        16.0 * ui,
                        Color::new(0.55, 0.62, 0.9, 0.9),
                    );
                }
                // Day 13 v2 auto-tour status (procedural mode only)
                if tour_on {
                    let shown = (tour_step_idx + TOUR_STEPS - 1) % TOUR_STEPS;
                    let (_, tsh, tlk) = tour_step(shown);
                    draw_text(
                        &format!(
                            "TOUR v2 · step {}/{} · shape {} · look {} · any input stops",
                            shown + 1,
                            TOUR_STEPS,
                            shape_name(tsh),
                            post_look(tlk).name
                        ),
                        18.0 * ui,
                        142.0 * ui,
                        16.0 * ui,
                        Color::new(1.0, 0.85, 0.45, 0.95),
                    );
                } else if !game_on && !game_over {
                    draw_text(
                        "press T for the v2 auto-tour",
                        18.0 * ui,
                        142.0 * ui,
                        16.0 * ui,
                        Color::new(0.55, 0.62, 0.9, 0.9),
                    );
                }
            }
            // Day 6: current shader-playground look, on its own line so
            // it never collides with the shape / LIVE-query lines above.
            draw_text(
                &format!(
                    "look: {} · bloom {:.2} · exposure {:.2} · P next look · [ ] bloom · - = exposure",
                    look.name, eff_bloom, eff_exposure
                ),
                18.0 * ui,
                98.0 * ui,
                16.0 * ui,
                Color::new(0.55, 0.62, 0.9, 0.9),
            );
            if gltf_mode {
                draw_text(
                    &format!(
                        "finish: {} · size x{:.1} · C finish · S size",
                        finish_name(finish_idx),
                        SIZE_STEPS[size_idx % SIZE_STEPS.len()]
                    ),
                    18.0 * ui,
                    120.0 * ui,
                    16.0 * ui,
                    Color::new(0.55, 0.62, 0.9, 0.9),
                );
            }
            if globe_mode {
                draw_text(
                    "earth: Natural Earth land · 16000 land + 4000 ocean points",
                    18.0 * ui,
                    120.0 * ui,
                    16.0 * ui,
                    Color::new(0.55, 0.62, 0.9, 0.9),
                );
                // Day 11: band levels + meters for the audio-reactive pulse
                let (ab, am, at) = audio_bands(audio_t_pin.unwrap_or(now as f32));
                draw_text(
                    &format!(
                        "audio-reactive {} · synth loop 120 BPM · bass {:.2} mid {:.2} treb {:.2} · A toggle",
                        if audio_on { "ON" } else { "OFF" },
                        ab, am, at
                    ),
                    18.0 * ui,
                    142.0 * ui,
                    16.0 * ui,
                    Color::new(0.55, 0.62, 0.9, 0.9),
                );
                if audio_on {
                    let bw = 130.0 * ui;
                    draw_rectangle(18.0 * ui, 150.0 * ui, bw * ab, 5.0 * ui, Color::new(0.45, 0.65, 1.0, 0.9));
                    draw_rectangle(18.0 * ui, 158.0 * ui, bw * am, 5.0 * ui, Color::new(0.65, 0.55, 1.0, 0.9));
                    draw_rectangle(18.0 * ui, 166.0 * ui, bw * at, 5.0 * ui, Color::new(1.0, 0.45, 0.85, 0.9));
                }
            }
            if live_movies {
                let min_rating = bridge::stat(bridge::STAT_MIN_RATING);
                let rating_suffix = if min_rating > 0.0 {
                    // ASCII only: macroquad's bundled font has no ★/≥
                    // glyphs (they render as tofu boxes — caught by the
                    // native Xvfb screenshot of the first version).
                    format!(" · rating >= {:.1}", min_rating)
                } else {
                    String::new()
                };
                let year_min = bridge::stat(bridge::STAT_YEAR_MIN);
                let year_max_raw = bridge::stat(bridge::STAT_YEAR_MAX);
                // A page too old to provide stat 10 stubs it to 0;
                // treat that as "no upper bound", never as year <= 0.
                let year_max = if year_max_raw <= 0.0 { 9999.0 } else { year_max_raw };
                let era_suffix = if year_min > 0.0 && year_max < 9999.0 {
                    format!(" · years {}-{}", year_min as i32, year_max as i32)
                } else if year_max < 9999.0 {
                    format!(" · years <= {}", year_max as i32)
                } else if year_min > 0.0 {
                    format!(" · years >= {}", year_min as i32)
                } else {
                    String::new()
                };
                let min_votes = bridge::stat(bridge::STAT_MIN_VOTES);
                let votes_suffix = if min_votes > 0.0 {
                    format!(" · votes >= {}", min_votes as i64)
                } else {
                    String::new()
                };
                let runtime_min = bridge::stat(bridge::STAT_RUNTIME_MIN);
                let runtime_max_raw = bridge::stat(bridge::STAT_RUNTIME_MAX);
                // Same stub guard as stat 10: an old page returns 0,
                // which means "no upper bound", never runtime <= 0.
                let runtime_max = if runtime_max_raw <= 0.0 { 9999.0 } else { runtime_max_raw };
                let runtime_suffix = if runtime_min > 0.0 && runtime_max < 9999.0 {
                    format!(" · runtime {}-{} min", runtime_min as i32, runtime_max as i32)
                } else if runtime_max < 9999.0 {
                    format!(" · runtime <= {} min", runtime_max as i32)
                } else if runtime_min > 0.0 {
                    format!(" · runtime >= {} min", runtime_min as i32)
                } else {
                    String::new()
                };
                draw_text(
                    &format!(
                        "rulite LIVE query · {} · {} phim{}{}{}{} · group_by+slice {:.2} ms · pick a genre in the page",
                        if cur_genre < 0 { "all genres".to_string() } else { genre_name(cur_genre) },
                        target_points.len(),
                        rating_suffix,
                        era_suffix,
                        votes_suffix,
                        runtime_suffix,
                        last_query_ms
                    ),
                    18.0 * ui,
                    76.0 * ui,
                    16.0 * ui,
                    Color::new(0.55, 0.62, 0.9, 0.9),
                );
            }
        }
        next_frame().await;
    }
}

// ================= NEBULA HARD — macroquad tới hạn (2026-12-11) =================
// Tony's call: push macroquad to its visual limit ("Đẩy macroquad tới
// hạn") as the flagship hard-3D track. Everything the point-cloud
// NEBULA never did, in one scene:
//   * REAL MESHES — a procedural low-poly city diorama (merged
//     geometry, flat-shaded vertex colours, fragment-level AO gradient
//     near the ground), streets, trees, lamps, and one animated hero
//     craft on a banking flight loop. All procedural; no assets.
//   * REAL LIGHTING — a custom Material: directional sun (Blinn-Phong)
//     + hemisphere ambient + distance fog, through the existing bloom
//     post chain (look 0 constants, unchanged).
//   * REAL SHADOWS — a directional shadow map: the city is rendered
//     from the sun into a 1024x1024 colour render target with depth
//     packed into RGB (the classic WebGL1 technique — macroquad's
//     material API cannot hand a shader a sampleable hardware depth
//     texture), then sampled with 3x3 PCF in the lit pass. The scene
//     target itself is created with depth: true so the city depth-
//     tests properly (the galaxy's target never needed depth).
// Mode gate: hard.bin (magic "NHRD" + u32 seed) next to the page.
// Fragment shaders that touch the packed depth use highp — desktop
// WebGL1 supports OES_fragment_precision_high essentially everywhere;
// that requirement is recorded in compare.html as part of the ceiling.
//
// V2 GORGEOUS PASS (2026-12-11, Tony: "KHÓ VÀ ĐẸP LỘNG LẪY"): the
// same tech foundation, transformed into a golden-hour waterfront:
//   * SKY — a gradient dome shader (zenith -> sunset horizon) with a
//     sun disc + glow and procedural FBM clouds tinted by the sunset.
//   * WATER — a real PLANAR REFLECTION: the scene is rendered a
//     second time from the camera mirrored across y=0 into a half-res
//     target (safe with the flipped winding because miniquad's
//     default pipeline never culls), then the water samples it
//     projectively with ripple distortion, fresnel, sun glitter and
//     the same shadow map the land uses.
//   * LIGHT — the sun drops to ~18 degrees (long shadows), colours go
//     warm, and the hard page gets its own ACES post chain instead of
//     the shared Reinhard one (galaxy pages keep theirs, untouched).
//   * LIFE — traffic light trails on the streets, blinking aviation
//     beacons on the tall towers, rooftop props (water towers,
//     antennae, AC boxes), a small bird flock, a hero engine trail.
//   * CAMERA — the 96 s cycle now opens with a low pass over the bay
//     (city + reflection + sky in one frame) and dives into a street
//     canyon dolly for its last third.

use macroquad::miniquad::Comparison as MqComparison;

const HARD_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_color;
varying vec2 v_uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    // Meshes are baked in world space and Model is identity for
    // draw_mesh, so the attribute position IS the world position.
    v_world = position;
    v_normal = normal.xyz;
    // Same lesson as the point shader: color0 arrives as bytes 0..255.
    v_color = color0 / 255.0;
    v_uv = texcoord;
}
"#;

// Lit pass. uv.x = AO strength (0 = exempt: ground/roofs, 1 = walls),
// uv.y = specular strength. Sun + hemisphere + fog + shadow map.
const HARD_FRAG: &str = r#"#version 100
precision highp float;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_color;
varying vec2 v_uv;
uniform sampler2D Texture;
uniform sampler2D u_shadow_map;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_sky_col;
uniform vec3 u_ground_col;
uniform vec3 u_cam_pos;
uniform vec3 u_fog_color;
uniform float u_fog_near;
uniform float u_fog_far;
uniform float u_texel;
uniform mat4 u_light_vp;
float unpack_depth(vec3 e) {
    return dot(e, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0));
}
float shadow_factor(vec3 n, vec3 l) {
    vec4 lc = u_light_vp * vec4(v_world, 1.0);
    vec3 ndc = lc.xyz / lc.w;
    vec2 uv = ndc.xy * 0.5 + 0.5;
    float cur = ndc.z * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || cur > 1.0) {
        return 1.0;
    }
    float bias = clamp(0.0022 * (1.0 - max(dot(n, l), 0.0)) + 0.0007, 0.0007, 0.005);
    float sum = 0.0;
    for (int i = -1; i <= 1; i++) {
        for (int j = -1; j <= 1; j++) {
            float d = unpack_depth(texture2D(u_shadow_map, uv + vec2(float(i), float(j)) * u_texel).rgb);
            sum += (cur - bias <= d) ? 1.0 : 0.0;
        }
    }
    return sum / 9.0;
}
void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    vec3 v = normalize(u_cam_pos - v_world);
    vec3 base = v_color.rgb * texture2D(Texture, v_uv).rgb;
    // hemisphere ambient: sky colour from above, ground bounce below
    vec3 amb = mix(u_ground_col, u_sky_col, n.y * 0.5 + 0.5);
    float diff = max(dot(n, l), 0.0);
    float sh = shadow_factor(n, l);
    vec3 h = normalize(l + v);
    float spec = pow(max(dot(n, h), 0.0), 42.0) * v_uv.y * 0.55;
    vec3 col = base * (amb + u_sun_color * diff * sh) + u_sun_color * spec * sh;

    // baked-AO feel: walls darken smoothly toward the ground line
    float ao = mix(1.0, 0.55 + 0.45 * clamp(v_world.y / 3.0, 0.0, 1.0), v_uv.x);
    col *= ao;
    float fd = distance(u_cam_pos, v_world);
    col = mix(col, u_fog_color, smoothstep(u_fog_near, u_fog_far, fd));
    gl_FragColor = vec4(col, 1.0);
}
"#;

// Unlit pass for emissive geometry (lit windows, lamp heads, hero
// glow, sun disc). uv.y = fog scale (1 = normal fog, 0 = exempt).
const EMISSIVE_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_color;
varying vec2 v_uv;
uniform sampler2D Texture;
uniform vec3 u_cam_pos;
uniform vec3 u_fog_color;
uniform float u_fog_near;
uniform float u_fog_far;
void main() {
    // Intensity is a shader constant, NOT a uniform: a set_uniform
    // for u_intensity silently never landed on this material during
    // the spike (windows rendered black) — bisected 2026-12-11, the
    // texture multiply and fog mix below are innocent. The hero's
    // engine pulse is done by scaling vertex colours per frame
    // instead (see pose_mesh_glow).
    vec3 col = v_color.rgb * texture2D(Texture, v_uv).rgb * 1.50;
    float fd = distance(u_cam_pos, v_world);
    float ff = smoothstep(u_fog_near, u_fog_far, fd) * v_uv.y;
    col = mix(col, u_fog_color, ff);
    gl_FragColor = vec4(col, 1.0);
}
"#;

// Depth pass: writes the fragment's light-space depth packed into RGB
// (three.js-style packing; the Rust mirror below feeds the self-test
// and the pass clear colour, which must encode "far", not black).
const DEPTH_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp float v_depth;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    vec4 clip = Projection * Model * vec4(position, 1.0);
    v_depth = clip.z / clip.w * 0.5 + 0.5;
    gl_Position = clip;
}
"#;

const DEPTH_FRAG: &str = r#"#version 100
precision highp float;
varying highp float v_depth;
vec3 pack_depth(float d) {
    vec3 enc = vec3(1.0, 255.0, 65025.0) * d;
    enc = fract(enc);
    enc -= enc.yzx * vec3(1.0 / 255.0, 1.0 / 255.0, 0.0);
    return enc;
}
void main() {
    gl_FragColor = vec4(pack_depth(clamp(v_depth, 0.0, 1.0)), 1.0);
}
"#;

// Sky dome. The dome is a big box centred on the origin, so the
// gradient direction is just the world position normalised — view-
// independent, which is exactly what the planar-reflection pass
// needs (the mirrored camera sees the same sky the real one would
// reflect). Clouds are 3-octave value-noise FBM on a plane project-
// ion, tinted warm near the sun. highp: dome vertices sit at +-270.
const SKY_FRAG: &str = r#"#version 100
precision highp float;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_color;
varying vec2 v_uv;
uniform vec3 u_sun_dir;
uniform vec3 u_horizon;
uniform vec3 u_sun_tint;
uniform vec3 u_cam_pos;
uniform float u_time;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    float a = 0.55 * vnoise(p);
    a += 0.30 * vnoise(p * 2.13 + 7.7);
    a += 0.15 * vnoise(p * 4.41 + 3.1);
    return a;
}
void main() {
    vec3 dir = normalize(v_world - u_cam_pos);
    float y = dir.y;
    vec3 zen = vec3(0.075, 0.17, 0.40);
    vec3 mid = vec3(0.34, 0.30, 0.50);
    vec3 col = mix(u_horizon, mid, smoothstep(0.02, 0.30, y));
    col = mix(col, zen, smoothstep(0.16, 0.62, y));
    // below the horizon the dome fades to deep haze (seen past the
    // ground slab edges and inside the reflection pass)
    col = mix(col, u_horizon * 0.42, smoothstep(0.02, -0.25, y));
    float s = max(dot(dir, normalize(u_sun_dir)), 0.0);
    col += u_sun_tint * (pow(s, 5.0) * 0.20 + pow(s, 42.0) * 0.50);
    col += vec3(1.35, 1.02, 0.66) * smoothstep(0.99930, 0.99965, s) * 2.6;
    if (y > 0.015) {
        vec2 cuv = dir.xz / (y + 0.22) * 0.85 + vec2(u_time * 0.006, u_time * 0.0016);
        float n = fbm(cuv * 1.35);
        float cov = smoothstep(0.52, 0.75, n) * smoothstep(0.015, 0.16, y);
        float lit = clamp(pow(s, 2.0) * 0.9 + n * 0.35, 0.0, 1.0);
        vec3 cloud = mix(vec3(0.33, 0.26, 0.38), vec3(1.18, 0.68, 0.42), lit);
        col = mix(col, cloud, cov * 0.82);
    }
    gl_FragColor = vec4(col, 1.0);
}
"#;

// Water: planar reflection sampled projectively (u_refl_vp is the
// mirrored camera's VP, built in glam with the same formula
// Camera3D::matrix uses, so texels line up with the reflection
// render exactly as the shadow map's do), ripple-perturbed normals
// from an analytic sine-sum height field, fresnel to the deep
// colour, Blinn sun glitter, and the land's shadow map so towers
// shade the bay at golden hour.
const WATER_FRAG: &str = r#"#version 100
precision highp float;
varying vec3 v_world;
varying vec3 v_normal;
varying vec4 v_color;
varying vec2 v_uv;
uniform sampler2D Texture;
uniform sampler2D u_refl_map;
uniform sampler2D u_shadow_map;
uniform mat4 u_refl_vp;
uniform mat4 u_light_vp;
uniform vec3 u_sun_dir;
uniform vec3 u_sun_color;
uniform vec3 u_cam_pos;
uniform vec3 u_fog_color;
uniform float u_fog_near;
uniform float u_fog_far;
uniform float u_time;
uniform float u_texel;
float unpack_depth(vec3 e) {
    return dot(e, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0));
}
float shadow_factor(vec3 wp) {
    vec4 lc = u_light_vp * vec4(wp, 1.0);
    vec3 ndc = lc.xyz / lc.w;
    vec2 uv = ndc.xy * 0.5 + 0.5;
    float cur = ndc.z * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || cur > 1.0) {
        return 1.0;
    }
    float bias = 0.0029;
    float sum = 0.0;
    for (int i = -1; i <= 1; i++) {
        for (int j = -1; j <= 1; j++) {
            float d = unpack_depth(texture2D(u_shadow_map, uv + vec2(float(i), float(j)) * u_texel).rgb);
            sum += (cur - bias <= d) ? 1.0 : 0.0;
        }
    }
    return sum / 9.0;
}
void main() {
    vec2 p = v_world.xz;
    float t = u_time;
    float dhx = 0.650 * cos(p.x * 1.30 + t * 1.20)
              + 0.247 * cos((p.x + p.y) * 0.55 + t * 0.60)
              + 0.465 * cos(p.x * 3.10 - t * 1.70)
              + 0.424 * cos(p.x * 5.30 + t * 2.30);
    float dhz = 0.595 * cos(p.y * 1.70 - t * 0.80)
              + 0.247 * cos((p.x + p.y) * 0.55 + t * 0.60)
              + 0.390 * cos(p.y * 2.60 + t * 1.40)
              + 0.376 * cos(p.y * 4.70 - t * 2.00);
    vec3 n = normalize(vec3(-dhx * 0.16, 1.0, -dhz * 0.16));
    vec3 v = normalize(u_cam_pos - v_world);
    vec4 rc = u_refl_vp * vec4(v_world, 1.0);
    vec2 ruv = rc.xy / rc.w * 0.5 + 0.5;
    ruv += n.xz * 0.05;
    // v3 (§41): reflection gained 1.30x and the deep colour lifted
    // ~1.6x along its OWN teal-navy hue, toward the horizon colour
    // the water actually reflects — brighter, never greyer.
    vec3 refl = texture2D(u_refl_map, clamp(ruv, 0.001, 0.999)).rgb * 1.30;
    float fres = pow(1.0 - max(v.y, 0.0), 3.0);
    fres = mix(0.10, 1.0, fres);
    float sh = shadow_factor(v_world);
    vec3 deep = vec3(0.034, 0.118, 0.180);
    vec3 col = mix(deep, refl, fres);
    vec3 hv = normalize(normalize(u_sun_dir) + v);
    float ndh = max(dot(n, hv), 0.0);
    col += u_sun_color * (pow(ndh, 340.0) * 2.6 + pow(ndh, 48.0) * 0.16) * sh;
    // gentle brightening where the water meets the quay
    col += vec3(0.10, 0.085, 0.06) * (1.0 - smoothstep(0.0, 2.4, v_world.z - 12.5));
    float fd = distance(u_cam_pos, v_world);
    col = mix(col, u_fog_color, smoothstep(u_fog_near, u_fog_far, fd));
    gl_FragColor = vec4(col, 1.0);
}
"#;

// The hard page's own post chain: identical knobs to POST_FRAG but
// the Reinhard rolloff is replaced by the ACES fitted curve — filmic
// highlight rolloff that keeps the sunset's hue instead of washing
// it to white. Only run_hard loads this shader; the galaxy pages
// keep POST_FRAG byte-for-byte.
const HARD_POST_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform sampler2D u_bloom;
uniform float u_bloom_strength;
uniform float u_time;
uniform float u_exposure;
uniform float u_vig;
uniform float u_grain_amt;
uniform float u_ca_amt;
uniform float u_sat;
float rnd(vec2 co) { return fract(sin(dot(co, vec2(12.9898, 78.233))) * 43758.5453); }
vec3 aces(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
    vec2 d = uv - vec2(0.5);
    float r2 = dot(d, d);
    vec2 off = d * r2 * u_ca_amt;
    vec3 col;
    col.r = texture2D(Texture, uv + off).r;
    col.g = texture2D(Texture, uv).g;
    col.b = texture2D(Texture, uv - off).b;
    col += texture2D(u_bloom, uv).rgb * u_bloom_strength;
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(vec3(luma), col, u_sat);
    col *= 1.0 - u_vig * smoothstep(0.15, 0.85, r2);
    col = aces(col * u_exposure);
    col += (rnd(uv * (1.0 + fract(u_time))) - 0.5) * u_grain_amt;
    gl_FragColor = vec4(col, 1.0);
}
"#;

/// hard.bin: 4-byte magic "NHRD" + little-endian u32 city seed.
fn parse_hard_bin(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 8 || &bytes[0..4] != b"NHRD" {
        return None;
    }
    Some(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]))
}

/// The hard module's own RNG: same LCG family as gltf_rand01, scaled
/// to the full [0, 1) range (the old rand01 topped out at 0.5 — fine
/// for the galaxy's uses, wrong for the city's branch probabilities).
fn hard_rand(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 33) as u32) as f32 / 2147483648.0
}

/// Rust mirror of the GLSL depth packing (for the self-test roundtrip
/// and the shadow-pass clear colour).
fn pack_depth_rgb(d: f32) -> (f32, f32, f32) {
    let d = d.clamp(0.0, 1.0);
    let mut e = (d, d * 255.0, d * 65025.0);
    e = (e.0.fract(), e.1.fract(), e.2.fract());
    (
        e.0 - e.1 * (1.0 / 255.0),
        e.1 - e.2 * (1.0 / 255.0),
        e.2,
    )
}

fn unpack_depth_rgb(e: (f32, f32, f32)) -> f32 {
    e.0 + e.1 / 255.0 + e.2 / 65025.0
}

fn cbytes(c: Color) -> [u8; 4] {
    [
        (c.r.clamp(0.0, 1.0) * 255.0) as u8,
        (c.g.clamp(0.0, 1.0) * 255.0) as u8,
        (c.b.clamp(0.0, 1.0) * 255.0) as u8,
        (c.a.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// Flat-shaded triangle soup builder: every triangle gets its face
/// normal computed from its winding, so boxes/cones/prisms all shade
/// as crisp low-poly facets. Indices stay u32 internally; build()
/// asserts the mesh fits macroquad's u16 index space.
#[derive(Default)]
struct MeshBuilder {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    /// uvx/uvy carry the lit shader's per-vertex flags (AO strength,
    /// specular strength) or the emissive shader's (unused, fog scale).
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color, uvx: f32, uvy: f32) {
        let n = (b - a).cross(c - a);
        let n = if n.length() > 1e-9 { n.normalize() } else { vec3(0.0, 1.0, 0.0) };
        let base = self.vertices.len() as u32;
        for p in [a, b, c] {
            self.vertices.push(Vertex {
                position: p,
                uv: vec2(uvx, uvy),
                color: cbytes(color),
                normal: vec4(n.x, n.y, n.z, 0.0),
            });
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color, uvx: f32, uvy: f32) {
        self.tri(a, b, c, color, uvx, uvy);
        self.tri(a, c, d, color, uvx, uvy);
    }

    /// Axis-aligned box. `wall` colours the four sides, `roof` the top
    /// (bottom is never visible; it gets `wall`). Side faces carry AO
    /// strength 1, top/bottom 0.
    fn box3(&mut self, center: Vec3, size: Vec3, wall: Color, roof: Color, spec: f32) {
        let (x0, y0, z0) = (center.x - size.x / 2.0, center.y - size.y / 2.0, center.z - size.z / 2.0);
        let (x1, y1, z1) = (center.x + size.x / 2.0, center.y + size.y / 2.0, center.z + size.z / 2.0);
        // top (+Y) and bottom (-Y), AO-exempt
        self.quad(vec3(x0, y1, z0), vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), roof, 0.0, spec);
        self.quad(vec3(x0, y0, z1), vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), wall, 0.0, spec);
        // four walls, full AO gradient
        self.quad(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), wall, 1.0, spec);
        self.quad(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), wall, 1.0, spec);
        self.quad(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), wall, 1.0, spec);
        self.quad(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), wall, 1.0, spec);
    }

    /// Open cone (foliage): base ring + apex, no cap.
    fn cone(&mut self, base: Vec3, radius: f32, height: f32, seg: usize, color: Color) {
        let apex = base + vec3(0.0, height, 0.0);
        for i in 0..seg {
            let a0 = (i as f32 / seg as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / seg as f32) * std::f32::consts::TAU;
            let p0 = base + vec3(a0.cos() * radius, 0.0, a0.sin() * radius);
            let p1 = base + vec3(a1.cos() * radius, 0.0, a1.sin() * radius);
            self.tri(p0, p1, apex, color, 1.0, 0.0);
        }
    }

    fn build(self) -> Mesh {
        assert!(
            self.vertices.len() < 65_536,
            "hard mesh exceeds u16 index space: {} verts",
            self.vertices.len()
        );
        Mesh {
            vertices: self.vertices,
            indices: self.indices.iter().map(|&i| i as u16).collect(),
            texture: None,
        }
    }
}

struct CityScene {
    lit: Mesh,
    emissive: Mesh,
    buildings: u32,
    windows: u32,
    max_roof: f32,
    /// Aviation-beacon positions on the tallest towers (world space);
    /// the per-frame dynamic pass pulses their colour.
    blinkers: Vec<Vec3>,
    /// Furthest +Z extent of any building box — the self-test holds
    /// it landward of the shoreline.
    max_extent_z: f32,
}

const CITY_PITCH: f32 = 7.0;
const CITY_HALF: i32 = 4; // blocks from -4..=4 on both axes
/// The bay starts here: land (ground slab, streets, buildings) lives
/// at z <= SHORE_Z, the water plane covers z >= SHORE_Z. Blocks with
/// bz >= 2 would stand in the bay, so the generator skips them and
/// the street grid is clipped at the promenade (z = 10.5).
const SHORE_Z: f32 = 12.5;

/// Deterministic procedural city. One merged lit mesh (ground, pads,
/// buildings, trees, lamp poles, street dashes) + one merged emissive
/// mesh (lit windows + lamp heads). Same seed -> same city, byte for
/// byte (the self-test builds it twice and compares checksums).
fn build_city(seed: u32) -> CityScene {
    let mut rng = (seed as u64) ^ 0x9E3779B97F4A7C15;
    let mut lit = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut buildings = 0_u32;
    let mut windows = 0_u32;
    let mut max_roof = 0.0_f32;
    let mut blinkers: Vec<Vec3> = Vec::new();
    let mut max_extent_z = f32::MIN;
    // every single tower, for the post-pass that guarantees the
    // tallest ones carry antenna masts + beacons
    let mut towers: Vec<(f32, f32, f32, f32, f32, bool)> = Vec::new(); // (h, cx, cz, w, roof_y, has_mast)

    // v3 round 2 (§41): lifted ~1.75x along its own blue-grey hue —
    // dusk asphalt holds a sky sheen, it is not a black hole; this
    // was the last big crushed-black reservoir (the street canyon's
    // road plane).
    let asphalt = Color::new(0.10, 0.105, 0.145, 1.0);
    let concrete = Color::new(0.16, 0.155, 0.15, 1.0);
    let dash_col = Color::new(0.42, 0.40, 0.34, 1.0);
    let trunk_col = Color::new(0.23, 0.16, 0.11, 1.0);
    let pole_col = Color::new(0.10, 0.10, 0.12, 1.0);
    let lamp_col = Color::new(1.0, 0.82, 0.52, 1.0);
    let palette = [
        Color::new(0.66, 0.56, 0.45, 1.0), // warm sand
        Color::new(0.58, 0.36, 0.29, 1.0), // brick
        Color::new(0.42, 0.47, 0.57, 1.0), // slate
        Color::new(0.74, 0.69, 0.60, 1.0), // cream
        Color::new(0.33, 0.47, 0.52, 1.0), // teal glass
        Color::new(0.55, 0.50, 0.44, 1.0), // stone
    ];

    // ground slab (single quad, AO-exempt): land only — everything
    // past SHORE_Z is bay, covered by the water plane.
    // WINDING FIX (v3, §41): the original corner order made quad()'s
    // cross-product normal point DOWN (0,-1,0), so the slab only
    // ever received the hemisphere's ground-bounce term — the road
    // rendered ~0/255 in every grade, the single biggest "too dark"
    // reservoir in the scene (found by bisect: ambient-only debug
    // render + magenta/green material tags). Corners now run the
    // other way around so the normal points up like the dashes'.
    lit.quad(
        vec3(-85.0, 0.0, SHORE_Z),
        vec3(85.0, 0.0, SHORE_Z),
        vec3(85.0, 0.0, -85.0),
        vec3(-85.0, 0.0, -85.0),
        asphalt,
        0.0,
        0.02,
    );

    // street centre dashes along every street line, clipped at the
    // shoreline so no dash floats on the water
    for i in -CITY_HALF..=CITY_HALF {
        let s = i as f32 * CITY_PITCH + CITY_PITCH / 2.0;
        let mut t = -CITY_PITCH * (CITY_HALF as f32 + 0.5);
        let end = CITY_PITCH * (CITY_HALF as f32 + 0.5);
        while t < end {
            // vertical street (line x = s), dash along z; and the twin
            for (cx, cz, along_z) in [(s, t + 0.8, true), (t + 0.8, s, false)] {
                if cz > SHORE_Z - 0.8 {
                    continue;
                }
                let (dx, dz) = if along_z { (0.09, 0.7) } else { (0.7, 0.09) };
                lit.quad(
                    vec3(cx - dx, 0.02, cz - dz),
                    vec3(cx - dx, 0.02, cz + dz),
                    vec3(cx + dx, 0.02, cz + dz),
                    vec3(cx + dx, 0.02, cz - dz),
                    dash_col,
                    0.0,
                    0.0,
                );
            }
            t += 3.0;
        }
    }

    let tree = |lit: &mut MeshBuilder, rng: &mut u64, x: f32, z: f32| {
        let s = 0.8 + hard_rand(rng) * 0.5;
        lit.box3(vec3(x, 0.45 * s, z), vec3(0.16 * s, 0.9 * s, 0.16 * s), trunk_col, trunk_col, 0.0);
        let green = Color::new(0.13 + hard_rand(rng) * 0.08, 0.30 + hard_rand(rng) * 0.12, 0.16, 1.0);
        lit.cone(vec3(x, 0.8 * s, z), 0.95 * s, 1.7 * s, 7, green);
        lit.cone(vec3(x, 1.7 * s, z), 0.68 * s, 1.4 * s, 7, green);
    };

    for bx in -CITY_HALF..=CITY_HALF {
        for bz in -CITY_HALF..=CITY_HALF {
            if bz >= 2 {
                continue; // the bay: no blocks past the promenade
            }
            let cx = bx as f32 * CITY_PITCH;
            let cz = bz as f32 * CITY_PITCH;
            // block pad
            lit.box3(vec3(cx, 0.06, cz), vec3(4.7, 0.12, 4.7), concrete, concrete, 0.03);
            let roll = hard_rand(&mut rng);
            let d_center = (cx * cx + cz * cz).sqrt();
            if roll < 0.12 {
                // park block: trees only
                for _ in 0..7 {
                    let x = cx + (hard_rand(&mut rng) - 0.5) * 3.6;
                    let z = cz + (hard_rand(&mut rng) - 0.5) * 3.6;
                    tree(&mut lit, &mut rng, x, z);
                }
                continue;
            }
            if roll < 0.20 {
                // plaza: lamps at the corners + a couple of trees
                for (ox, oz) in [(-1.9, -1.9), (1.9, -1.9), (-1.9, 1.9), (1.9, 1.9)] {
                    lit.box3(vec3(cx + ox, 1.3, cz + oz), vec3(0.09, 2.6, 0.09), pole_col, pole_col, 0.2);
                    glow.box3(vec3(cx + ox, 2.68, cz + oz), vec3(0.34, 0.13, 0.34), lamp_col, lamp_col, 0.0);
                }
                tree(&mut lit, &mut rng, cx - 1.2, cz + 1.1);
                tree(&mut lit, &mut rng, cx + 1.3, cz - 1.0);
                continue;
            }
            // building block: one tower, or a 2x2 of smaller blocks
            let cw = 1.0 / (1.0 + (d_center / 17.0).powi(2));
            if hard_rand(&mut rng) < 0.68 {
                let w = 3.3 + hard_rand(&mut rng) * 1.1;
                let mut h = (2.0 + 12.5 * cw * (0.30 + 0.70 * hard_rand(&mut rng))).min(14.0);
                // downtown spike: the central blocks get a height
                // boost so the skyline reliably towers (and carries
                // the aviation beacons) instead of depending on the
                // raw roll landing high near the centre
                if d_center < 12.0 {
                    h = (h * 1.45).min(14.0);
                }
                let col = palette[(hard_rand(&mut rng) * palette.len() as f32) as usize % palette.len()];
                let roof = Color::new(col.r * 0.55, col.g * 0.55, col.b * 0.6, 1.0);
                lit.box3(vec3(cx, 0.12 + h / 2.0, cz), vec3(w, h, w), col, roof, 0.22);
                buildings += 1;
                max_roof = max_roof.max(0.12 + h);
                max_extent_z = max_extent_z.max(cz + w / 2.0);
                windows += add_windows(&mut glow, &mut rng, cx, cz, w, 0.12, 0.12 + h);
                // rooftop props: the tall towers get antenna masts
                // with aviation beacons; mid towers get water towers
                // or AC boxes — silhouette detail for the skyline
                let roof_y = 0.12 + h;
                let prop_roll = hard_rand(&mut rng);
                let mut has_mast = false;
                if h >= 10.5 {
                    let mx = cx + (hard_rand(&mut rng) - 0.5) * (w - 1.4);
                    let mz = cz + (hard_rand(&mut rng) - 0.5) * (w - 1.4);
                    let mh = 1.6 + hard_rand(&mut rng) * 1.1;
                    lit.box3(vec3(mx, roof_y + mh / 2.0, mz), vec3(0.10, mh, 0.10), pole_col, pole_col, 0.1);
                    if blinkers.len() < 20 {
                        blinkers.push(vec3(mx, roof_y + mh + 0.14, mz));
                    }
                    has_mast = true;
                } else if prop_roll < 0.30 {
                    // water tower: four legs, a tank, a cone cap
                    let ox = (hard_rand(&mut rng) - 0.5) * (w - 1.7);
                    let oz = (hard_rand(&mut rng) - 0.5) * (w - 1.7);
                    let wood = Color::new(0.36, 0.25, 0.17, 1.0);
                    let wood_dark = Color::new(0.24, 0.16, 0.11, 1.0);
                    for (lx, lz) in [(-0.32, -0.32), (0.32, -0.32), (-0.32, 0.32), (0.32, 0.32)] {
                        lit.box3(vec3(cx + ox + lx, roof_y + 0.4, cz + oz + lz), vec3(0.09, 0.8, 0.09), wood_dark, wood_dark, 0.0);
                    }
                    lit.box3(vec3(cx + ox, roof_y + 1.22, cz + oz), vec3(0.95, 0.85, 0.95), wood, wood, 0.05);
                    lit.cone(vec3(cx + ox, roof_y + 1.65, cz + oz), 0.74, 0.52, 7, wood_dark);
                } else if prop_roll < 0.58 {
                    let n = 1 + (hard_rand(&mut rng) * 2.0) as usize;
                    for _ in 0..n {
                        let ax = cx + (hard_rand(&mut rng) - 0.5) * (w - 1.3);
                        let az2 = cz + (hard_rand(&mut rng) - 0.5) * (w - 1.3);
                        let ah = 0.28 + hard_rand(&mut rng) * 0.3;
                        lit.box3(vec3(ax, roof_y + ah / 2.0, az2), vec3(0.62, ah, 0.62), pole_col, pole_col, 0.15);
                    }
                }
                towers.push((h, cx, cz, w, roof_y, has_mast));
            } else {
                for (ox, oz) in [(-1.15, -1.15), (1.15, -1.15), (-1.15, 1.15), (1.15, 1.15)] {
                    let w = 1.8;
                    let h = (1.6 + 6.0 * cw * (0.3 + 0.7 * hard_rand(&mut rng))).min(8.0);
                    let col = palette[(hard_rand(&mut rng) * palette.len() as f32) as usize % palette.len()];
                    let roof = Color::new(col.r * 0.55, col.g * 0.55, col.b * 0.6, 1.0);
                    lit.box3(vec3(cx + ox, 0.12 + h / 2.0, cz + oz), vec3(w, h, w), col, roof, 0.18);
                    buildings += 1;
                    max_roof = max_roof.max(0.12 + h);
                    max_extent_z = max_extent_z.max(cz + oz + w / 2.0);
                    // the odd AC box on a small roof
                    if ox < 0.0 && oz < 0.0 && hard_rand(&mut rng) < 0.35 {
                        lit.box3(vec3(cx + ox, 0.12 + h + 0.16, cz + oz), vec3(0.55, 0.32, 0.55), pole_col, pole_col, 0.15);
                    }
                }
            }
            // a street tree or two on some blocks
            if hard_rand(&mut rng) < 0.4 {
                let tz = cz + (hard_rand(&mut rng) - 0.5) * 3.0;
                tree(&mut lit, &mut rng, cx + 2.05, tz);
            }
        }
    }

    // beacon guarantee: the five tallest towers overall carry
    // antenna masts + beacons, even when the in-loop roll only gave
    // masts to some of them — a skyline whose spikes all blink
    towers.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for &(h, cx, cz, w, roof_y, has_mast) in towers.iter() {
        if blinkers.len() >= 5 {
            break;
        }
        if has_mast || h < 7.5 {
            continue;
        }
        let mx = cx + (w / 2.0 - 0.75);
        let mz = cz + (w / 2.0 - 0.75);
        let mh = 1.6 + hard_rand(&mut rng) * 1.1;
        lit.box3(vec3(mx, roof_y + mh / 2.0, mz), vec3(0.10, mh, 0.10), pole_col, pole_col, 0.1);
        blinkers.push(vec3(mx, roof_y + mh + 0.14, mz));
    }

    // lamps along street corners (pole in lit, head in emissive) —
    // landward ones only; the bay rows would stand in the water
    for i in (-CITY_HALF..=CITY_HALF).step_by(2) {
        for j in (-CITY_HALF..=CITY_HALF).step_by(2) {
            let x = i as f32 * CITY_PITCH + CITY_PITCH / 2.0 - 0.35;
            let z = j as f32 * CITY_PITCH + CITY_PITCH / 2.0 - 0.35;
            if z > SHORE_Z {
                continue;
            }
            lit.box3(vec3(x, 1.3, z), vec3(0.09, 2.6, 0.09), pole_col, pole_col, 0.2);
            glow.box3(vec3(x, 2.68, z), vec3(0.34, 0.13, 0.34), lamp_col, lamp_col, 0.0);
        }
    }

    // the quay: a raised concrete lip along the shoreline, with a
    // row of promenade lamps looking over the bay
    lit.box3(vec3(0.0, 0.15, SHORE_Z + 0.1), vec3(82.0, 0.3, 1.7), concrete, concrete, 0.05);
    let mut qx = -36.0;
    while qx <= 36.0 {
        lit.box3(vec3(qx, 1.3, SHORE_Z - 0.35), vec3(0.09, 2.6, 0.09), pole_col, pole_col, 0.2);
        glow.box3(vec3(qx, 2.68, SHORE_Z - 0.35), vec3(0.34, 0.13, 0.34), lamp_col, lamp_col, 0.0);
        qx += 8.0;
    }

    CityScene { lit: lit.build(), emissive: glow.build(), buildings, windows, max_roof, blinkers, max_extent_z }
}

/// Lit-window quads on all four facades of a tower. Only lit windows
/// get geometry (unlit ones read as facade). Returns the count added.
/// Window quads sit 0.03 proud of the wall so depth keeps them on the
/// surface; their emissive colour is warm or cool white.
fn add_windows(glow: &mut MeshBuilder, rng: &mut u64, cx: f32, cz: f32, w: f32, y_base: f32, y_top: f32) -> u32 {
    let mut count = 0_u32;
    let warm = Color::new(1.0, 0.74, 0.40, 1.0);
    let cool = Color::new(0.72, 0.84, 1.0, 1.0);
    let half = w / 2.0 + 0.03;
    let cols = ((w - 0.9) / 1.05).floor().max(1.0) as i32;
    let mut y = y_base + 0.85;
    while y < y_top - 0.45 {
        for c in 0..cols {
            let off = if cols == 1 {
                0.0
            } else {
                -w / 2.0 + 0.75 + (w - 1.5) * (c as f32 / (cols - 1) as f32)
            };
            for face in 0..4 {
                if hard_rand(rng) > 0.52 {
                    continue; // dark window: no geometry
                }
                let col = if hard_rand(rng) < 0.72 { warm } else { cool };
                let (dx, dz) = [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)][face];
                let wx = cx + dx * half + if dz != 0.0 { off } else { 0.0 };
                let wz = cz + dz * half + if dx != 0.0 { off } else { 0.0 };
                // quad in the facade plane, 0.44 x 0.56
                let (tx, tz) = (dz, dx); // in-plane tangent
                let a = vec3(wx - tx * 0.22, y - 0.28, wz - tz * 0.22);
                let b = vec3(wx + tx * 0.22, y - 0.28, wz + tz * 0.22);
                let c2 = vec3(wx + tx * 0.22, y + 0.28, wz + tz * 0.22);
                let d = vec3(wx - tx * 0.22, y + 0.28, wz - tz * 0.22);
                // emissive builder: uv.y = 1 -> normal fog
                glow.quad(a, b, c2, d, col, 0.0, 1.0);
                count += 1;
            }
        }
        y += 1.12;
    }
    count
}

/// Direction TO the sun. Azimuth drifts very slowly so shadows crawl;
/// elevation is fixed at golden hour (~18 degrees — long shadows
/// raking across the streets and out over the bay).
fn sun_dir_at(t: f32) -> Vec3 {
    let az = -0.8 + t * 0.006;
    vec3(az.cos() * 0.94, 0.30, az.sin() * 0.94).normalize()
}

const SHADOW_RES: u32 = 1024;
const SHADOW_HALF: f32 = 52.0; // ortho half-extent of the sun frustum
const SHADOW_NEAR: f32 = 15.0;
const SHADOW_FAR: f32 = 170.0;
const SHADOW_DIST: f32 = 80.0;
/// The light frustum is centred a little down-shadow of the origin:
/// at an 18-degree sun the interesting shadows land up to ~44 units
/// from their casters, toward the bay (+Z) and -X.
const LIGHT_CENTER: Vec3 = vec3(-6.0, 0.0, 6.0);

/// The sun's view-projection matrix, built with the exact formula
/// macroquad's Camera3D uses for Projection::Orthographics
/// (orthographic_rh_gl * look_at_rh, fovy = full height), so the
/// matrix the lit shader samples with matches the depth pass pixel
/// for pixel.
fn light_vp(sun_to: Vec3) -> Mat4 {
    let top = SHADOW_HALF;
    let right = SHADOW_HALF; // aspect 1
    Mat4::orthographic_rh_gl(-right, right, -top, top, SHADOW_NEAR, SHADOW_FAR)
        * Mat4::look_at_rh(sun_to * SHADOW_DIST + LIGHT_CENTER, LIGHT_CENTER, Vec3::Y)
}

/// Hero craft flight path: a closed ellipse over the city. Pure
/// function of t (period 48 s) so poses are testable and screenshot
/// pins are deterministic.
fn hero_path_pos(t: f32) -> Vec3 {
    let th = t * std::f32::consts::TAU / 48.0;
    vec3(29.0 * th.sin(), 18.0 + 2.2 * (2.0 * th + 1.0).sin(), 21.0 * th.cos())
}

/// Pose at time t: (position, right, up, forward). Banking comes from
/// the path's turn rate: roll is proportional to the signed turn, so
/// the craft leans into the ellipse. Sign worked out against the
/// right-handed basis (see hard_self_test for the invariant checks).
fn hero_pose(t: f32) -> (Vec3, Vec3, Vec3, Vec3) {
    let e = 0.05;
    let p = hero_path_pos(t);
    let pa = hero_path_pos(t - e);
    let pb = hero_path_pos(t + e);
    let f = (pb - pa).normalize();
    let v1 = (p - pa).normalize();
    let v2 = (pb - p).normalize();
    let turn_y = v1.cross(v2).y;
    let speed = (pb - pa).length() / (2.0 * e);
    // turn_y is sin(heading change over the 2e window); divide it out
    // to get the turn rate, then bank proportional to rate x speed.
    let roll = (-(turn_y / (2.0 * e)) * speed * 1.25).clamp(-0.9, 0.9);
    let r0 = Vec3::Y.cross(f).normalize();
    let u0 = f.cross(r0);
    let (s, c) = (roll.sin(), roll.cos());
    let r = r0 * c + u0 * s;
    let u = u0 * c - r0 * s;
    (p, r, u, f)
}

/// The hero craft in local space (nose +Z, ~3.2 units long), built
/// once; per frame its vertices are re-based by the pose. Two meshes:
/// lit hull + emissive canopy/engine/tip lights. Also returns the
/// vertex range of the engine glow quad inside the emissive set, so
/// the per-frame pose step can pulse its colour.
fn hero_base_meshes() -> (Vec<Vertex>, Vec<u16>, Vec<Vertex>, Vec<u16>, std::ops::Range<usize>) {
    let mut hull = MeshBuilder::default();
    let body = Color::new(0.60, 0.64, 0.71, 1.0);
    let dark = Color::new(0.36, 0.40, 0.48, 1.0);
    let accent = Color::new(0.85, 0.45, 0.20, 1.0);
    // fuselage: two stacked boxes (sleek enough at diorama scale)
    hull.box3(vec3(0.0, 0.0, 0.35), vec3(0.52, 0.42, 1.9), body, body, 0.8);
    hull.box3(vec3(0.0, -0.03, -1.05), vec3(0.66, 0.5, 1.1), dark, dark, 0.8);
    // nose taper: a wedge made of two triangles pairs (top/bottom)
    let nose = vec3(0.0, 0.02, 1.85);
    hull.tri(vec3(-0.26, -0.21, 1.3), vec3(0.26, -0.21, 1.3), nose, accent, 0.0, 0.8);
    hull.tri(vec3(0.26, 0.21, 1.3), vec3(-0.26, 0.21, 1.3), nose, accent, 0.0, 0.8);
    hull.tri(vec3(-0.26, 0.21, 1.3), vec3(-0.26, -0.21, 1.3), nose, accent, 0.0, 0.8);
    hull.tri(vec3(0.26, -0.21, 1.3), vec3(0.26, 0.21, 1.3), nose, accent, 0.0, 0.8);
    // main wing + tail plane + fin
    hull.box3(vec3(0.0, -0.10, -0.15), vec3(3.4, 0.09, 0.85), dark, dark, 0.7);
    hull.box3(vec3(0.0, -0.02, -1.45), vec3(1.5, 0.07, 0.5), dark, dark, 0.7);
    hull.box3(vec3(0.0, 0.32, -1.45), vec3(0.09, 0.62, 0.55), accent, accent, 0.7);

    let mut glow = MeshBuilder::default();
    let canopy = Color::new(0.55, 0.85, 1.0, 1.0);
    glow.box3(vec3(0.0, 0.28, 0.55), vec3(0.34, 0.16, 0.8), canopy, canopy, 0.0);
    // engine glow quad at the tail (faces -Z); its vertex range is
    // returned so the pose step can pulse its colour per frame
    let engine_start = glow.vertices.len();
    let eng = Color::new(1.0, 0.55, 0.18, 1.0);
    glow.quad(
        vec3(-0.24, -0.20, -1.62),
        vec3(0.24, -0.20, -1.62),
        vec3(0.24, 0.20, -1.62),
        vec3(-0.24, 0.20, -1.62),
        eng,
        0.0,
        1.0,
    );
    let engine_range = engine_start..glow.vertices.len();
    // wingtip lights: port red, starboard green
    glow.box3(vec3(-1.72, -0.10, -0.15), vec3(0.10, 0.10, 0.3), Color::new(1.0, 0.15, 0.12, 1.0), Color::new(1.0, 0.15, 0.12, 1.0), 0.0);
    glow.box3(vec3(1.72, -0.10, -0.15), vec3(0.10, 0.10, 0.3), Color::new(0.15, 1.0, 0.3, 1.0), Color::new(0.15, 1.0, 0.3, 1.0), 0.0);

    let hull_mesh = hull.build();
    let glow_mesh = glow.build();
    (hull_mesh.vertices, hull_mesh.indices, glow_mesh.vertices, glow_mesh.indices, engine_range)
}

/// Re-base local-space vertices by a pose (right/up/forward basis).
fn pose_mesh(base_v: &[Vertex], base_i: &[u16], pos: Vec3, r: Vec3, u: Vec3, f: Vec3) -> Mesh {
    let vertices = base_v
        .iter()
        .map(|v| {
            let p = v.position;
            let n = v.normal.truncate();
            Vertex {
                position: pos + r * p.x + u * p.y + f * p.z,
                uv: v.uv,
                color: v.color,
                normal: vec4(
                    r.x * n.x + u.x * n.y + f.x * n.z,
                    r.y * n.x + u.y * n.y + f.y * n.z,
                    r.z * n.x + u.z * n.y + f.z * n.z,
                    0.0,
                ),
            }
        })
        .collect();
    Mesh { vertices, indices: base_i.to_vec(), texture: None }
}

/// pose_mesh + a colour pulse on one vertex range (the hero's
/// engine glow). Colour bytes are scaled in place after the pose.
fn pose_mesh_glow(
    base_v: &[Vertex],
    base_i: &[u16],
    pos: Vec3,
    r: Vec3,
    u: Vec3,
    f: Vec3,
    pulse_range: &std::ops::Range<usize>,
    pulse: f32,
) -> Mesh {
    let mut m = pose_mesh(base_v, base_i, pos, r, u, f);
    for v in &mut m.vertices[pulse_range.clone()] {
        v.color = [
            ((v.color[0] as f32 * pulse).min(255.0)) as u8,
            ((v.color[1] as f32 * pulse).min(255.0)) as u8,
            ((v.color[2] as f32 * pulse).min(255.0)) as u8,
            v.color[3],
        ];
    }
    m
}

/// The sky dome: a box rebuilt each frame AROUND THE CAMERA
/// (half-extent 170, corners at 294 — always inside the 320 far
/// plane; a fixed world-space dome at ±270 had its side faces
/// clipped by the far plane, leaving clear-colour wedges in the
/// sky, caught on the v2 screenshots). Normals/colours are
/// irrelevant — SKY_FRAG shades from the world position alone.
fn sky_mesh_at(c: Vec3) -> Mesh {
    let mut b = MeshBuilder::default();
    let s = 170.0;
    let w = Color::new(1.0, 1.0, 1.0, 1.0);
    let (x0, y0, z0) = (c.x - s, c.y - s, c.z - s);
    let (x1, y1, z1) = (c.x + s, c.y + s, c.z + s);
    b.quad(vec3(x0, y0, z1), vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), w, 0.0, 0.0);
    b.quad(vec3(x0, y1, z0), vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), w, 0.0, 0.0);
    b.quad(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), w, 0.0, 0.0);
    b.quad(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), w, 0.0, 0.0);
    b.quad(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), w, 0.0, 0.0);
    b.quad(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), w, 0.0, 0.0);
    b.build()
}

/// The bay: one quad from the shoreline to the haze, just above the
/// ground plane so the quay wall meets it cleanly.
fn water_mesh() -> Mesh {
    let mut b = MeshBuilder::default();
    let w = Color::new(1.0, 1.0, 1.0, 1.0);
    b.quad(
        vec3(-280.0, 0.04, 280.0),
        vec3(-280.0, 0.04, SHORE_Z - 0.5),
        vec3(280.0, 0.04, SHORE_Z - 0.5),
        vec3(280.0, 0.04, 280.0),
        w,
        0.0,
        0.0,
    );
    b.build()
}

// ---- traffic: light trails on the street grid ----
// Cars are pure functions of t (deterministic specs from a fixed
// seed), so screenshot pins and the self-test see the same traffic
// as the live page. Each car renders as a bright headlight box, a
// red tail box and a three-step fading trail behind it — at diorama
// scale that reads as a light streak, not a vehicle.
struct CarSpec {
    vertical: bool,
    line: f32,
    dir: f32,
    lane: f32,
    speed: f32,
    phase: f32,
}

fn car_specs() -> Vec<CarSpec> {
    let mut rng: u64 = 0xCA25_2026_1211;
    let vlines = [-24.5, -17.5, -10.5, -3.5, 3.5, 10.5, 17.5, 24.5, 31.5];
    let hlines = [-24.5, -17.5, -10.5, -3.5, 3.5, 10.5];
    let mut specs = Vec::new();
    for i in 0..30 {
        let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
        specs.push(CarSpec {
            vertical: true,
            line: vlines[i % vlines.len()],
            dir,
            lane: dir * 0.85,
            speed: 5.0 + hard_rand(&mut rng) * 4.5,
            phase: hard_rand(&mut rng) * 39.0,
        });
    }
    for i in 0..16 {
        let dir = if i % 2 == 0 { -1.0 } else { 1.0 };
        specs.push(CarSpec {
            vertical: false,
            line: hlines[i % hlines.len()],
            dir,
            lane: dir * 0.85,
            speed: 5.0 + hard_rand(&mut rng) * 4.5,
            phase: hard_rand(&mut rng) * 60.0,
        });
    }
    specs
}

fn wrap_range(v: f32, lo: f32, hi: f32) -> f32 {
    lo + (v - lo).rem_euclid(hi - lo)
}

/// (position, forward) of every car at time t. Vertical cars run the
/// full land depth (z -30..9, stopping at the promenade); horizontal
/// cars run the full width.
fn traffic_cars(t: f32) -> Vec<(Vec3, Vec3)> {
    car_specs()
        .iter()
        .map(|c| {
            if c.vertical {
                let z = wrap_range(c.phase + c.dir * c.speed * t, -30.0, 9.0);
                (vec3(c.line + c.lane, 0.32, z), vec3(0.0, 0.0, c.dir))
            } else {
                let x = wrap_range(c.phase + c.dir * c.speed * t, -30.0, 30.0);
                (vec3(x, 0.32, c.line + c.lane), vec3(c.dir, 0.0, 0.0))
            }
        })
        .collect()
}

fn build_traffic(b: &mut MeshBuilder, t: f32) {
    let head = Color::new(1.0, 0.88, 0.60, 1.0);
    let tail = Color::new(0.85, 0.15, 0.10, 1.0);
    for (pos, fwd) in traffic_cars(t) {
        // car footprint 0.55 wide x 1.35 long; front box = headlight
        // end (front ~42% of the length), rear box = tail lights
        let (front_size, rear_size, trail_size) = if fwd.z != 0.0 {
            (vec3(0.51, 0.26, 0.57), vec3(0.51, 0.26, 0.74), vec3(0.44, 0.18, 0.49))
        } else {
            (vec3(0.57, 0.26, 0.51), vec3(0.74, 0.26, 0.51), vec3(0.49, 0.18, 0.44))
        };
        let fc = pos + fwd * 0.38;
        let rc = pos - fwd * 0.30;
        b.box3(fc, front_size, head, head, 0.0);
        b.box3(rc, rear_size, tail, tail, 0.0);
        // fading trail behind the tail
        for k in 1..=3 {
            let f = [0.42, 0.22, 0.10][k - 1];
            let tc = pos - fwd * (0.85 + k as f32 * 0.55);
            let col = Color::new(0.85 * f, 0.16 * f, 0.08 * f, 1.0);
            b.box3(tc, trail_size, col, col, 0.0);
        }
    }
}

/// A small flock: dark V silhouettes circling over the bay, wings
/// flapping on a sine. Emissive material with near-black colour —
/// against the sunset they read as pure silhouette.
fn build_birds(b: &mut MeshBuilder, t: f32) {
    let col = Color::new(0.05, 0.04, 0.055, 1.0);
    for i in 0..7 {
        let fi = i as f32;
        let ang = t * 0.055 + fi * 0.9;
        let center = vec3(
            24.0 * ang.cos(),
            21.5 + 1.8 * (fi * 1.7).sin() + 0.6 * (t * 0.23 + fi).sin(),
            24.0 * ang.sin() - 4.0,
        );
        let fwd = vec3(-ang.sin(), 0.0, ang.cos());
        let right = vec3(fwd.z, 0.0, -fwd.x);
        let flap = (t * 6.5 + fi * 2.1).sin() * 0.38;
        let tip_l = center - right * 0.85 + vec3(0.0, flap, 0.0);
        let tip_r = center + right * 0.85 + vec3(0.0, flap, 0.0);
        let nose = center + fwd * 0.42;
        let tailp = center - fwd * 0.38;
        b.tri(nose, tip_l, tailp, col, 0.0, 0.0);
        b.tri(nose, tailp, tip_r, col, 0.0, 0.0);
    }
}

/// Everything emissive that moves, rebuilt per frame into one mesh:
/// traffic trails, tower beacons (pulsed red), the bird flock and
/// the hero's engine trail (fading quads sampled back along its
/// path). Drawn with the city-glow material instance.
fn build_dynamic_glow(city: &CityScene, t: f32) -> Mesh {
    let mut b = MeshBuilder::default();
    build_traffic(&mut b, t);
    for (i, p) in city.blinkers.iter().enumerate() {
        let pulse = 0.07 + 0.93 * (0.5 + 0.5 * (t * 1.7 + i as f32 * 1.93).sin()).powf(6.0);
        let col = Color::new(pulse, 0.14 * pulse, 0.10 * pulse, 1.0);
        b.box3(*p, vec3(0.24, 0.24, 0.24), col, col, 0.0);
    }
    build_birds(&mut b, t);
    for k in 1..=7 {
        let tk = t - k as f32 * 0.13;
        let (pp, pr, pu, pf) = hero_pose(tk);
        let fade = (1.0 - k as f32 / 8.0) * 0.5;
        let col = Color::new(fade, 0.52 * fade, 0.16 * fade, 1.0);
        let s = 1.0 - k as f32 * 0.09;
        let c = pp - pf * 1.75;
        b.quad(
            c - pr * 0.26 * s - pu * 0.22 * s,
            c + pr * 0.26 * s - pu * 0.22 * s,
            c + pr * 0.26 * s + pu * 0.22 * s,
            c - pr * 0.26 * s + pu * 0.22 * s,
            col,
            0.0,
            1.0,
        );
    }
    b.build()
}

fn sstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The orbit leg of the cinematic cycle: a slow drone orbit around a
/// centre pulled toward the shore, whose height dips as it swings
/// over the bay — at th ~ 0 the camera skims the water looking back
/// at the skyline (the waterfront reveal).
fn orbit_pose(t: f32) -> (Vec3, Vec3) {
    let tau = std::f32::consts::TAU;
    let th = t * tau / 75.0;
    // elliptical orbit: on the bay side (th ~ 0) the radius grows
    // so the camera pulls back over the water and the reveal frames
    // skyline + reflection + sky in one shot (the round orbit sat
    // ~13 units off the first tower row — all towers, no water)
    let bay_push = 13.0 * th.cos().max(0.0).powf(1.5);
    let r = 29.0 + 6.0 * (t * tau / 53.0).sin() + bay_push;
    let y = 9.5 - 4.0 * th.cos();
    let pos = vec3(r * th.sin(), y, -7.0 + r * th.cos());
    // target: skyline height, drifting a little with the hero's
    // x/z (its y ~ 20 is ignored — weighting it pitched the camera
    // up and the reveal never framed the water)
    let hero = hero_path_pos(t);
    let target = vec3(hero.x * 0.22, 4.8 + 1.2 * (t * tau / 61.0).sin(), hero.z * 0.22 - 5.25);
    (pos, target)
}

/// The street leg: a dolly down the x = 3.6 lane from the promenade
/// to the far side of the grid, towers on both sides.
fn street_pose(tc: f32) -> (Vec3, Vec3) {
    let u = ((tc - 62.0) / 30.0).clamp(0.0, 1.0);
    let z = 9.5 - 36.5 * u;
    let pos = vec3(3.6 + 0.25 * (tc * 0.9).sin(), 2.3, z);
    let target = vec3(3.6 + 0.4 * (tc * 0.5).sin(), 2.1, z - 12.0);
    (pos, target)
}

/// Cinematic camera, 96 s cycle: orbit (with the low waterfront
/// reveal) -> blend -> street-canyon dolly -> blend -> orbit. The
/// orbit leg is a smooth function of absolute t, so the cycle wrap
/// at 96 s is invisible; only the street leg is cycle-local.
fn hard_cam(t: f32) -> (Vec3, Vec3) {
    let tc = t.rem_euclid(96.0);
    let (op, ot) = orbit_pose(t);
    let (sp, st) = street_pose(tc);
    let w = if tc < 58.0 {
        0.0
    } else if tc < 63.0 {
        sstep((tc - 58.0) / 5.0)
    } else if tc < 90.0 {
        1.0
    } else if tc < 95.0 {
        1.0 - sstep((tc - 90.0) / 5.0)
    } else {
        0.0
    };
    (op.lerp(sp, w), ot.lerp(st, w))
}

fn hard_self_test() {
    // hard.bin format
    assert_eq!(parse_hard_bin(b"NHRD\x39\x05\x00\x00"), Some(1337));
    assert_eq!(parse_hard_bin(b"NHRD"), None);
    assert_eq!(parse_hard_bin(b"XXXX\x39\x05\x00\x00"), None);
    assert_eq!(parse_hard_bin(b""), None);

    // depth pack/unpack roundtrip (the GLSL pair, mirrored in Rust)
    for d in [0.0_f32, 0.13, 0.37, 0.5, 0.71, 0.87, 0.999] {
        let back = unpack_depth_rgb(pack_depth_rgb(d));
        assert!((back - d).abs() < 0.004, "depth roundtrip {d} -> {back}");
    }

    // city generation is deterministic and inside the index budget
    let a = build_city(1337);
    let b = build_city(1337);
    assert_eq!(a.lit.vertices.len(), b.lit.vertices.len());
    assert_eq!(a.emissive.vertices.len(), b.emissive.vertices.len());
    let checksum = |m: &Mesh| m.vertices.iter().map(|v| v.position.x + v.position.y * 3.0 + v.position.z * 7.0).sum::<f32>();
    assert!((checksum(&a.lit) - checksum(&b.lit)).abs() < 1e-2);
    assert!(a.buildings >= 40, "city too sparse: {} buildings", a.buildings);
    assert!(a.windows >= 250, "too few lit windows: {}", a.windows);
    assert!(a.max_roof <= 14.13, "roof cap broken: {}", a.max_roof); // 0.12 pad + 14.0 height cap
    // waterfront: every building stays landward of the shoreline,
    // and the tall towers carry aviation beacons above 10 units
    assert!(a.max_extent_z < SHORE_Z - 1.0, "building in the bay: extent z {}", a.max_extent_z);
    assert_eq!(a.blinkers.len(), b.blinkers.len());
    assert!(a.blinkers.len() >= 3 && a.blinkers.len() <= 20, "beacons: {}", a.blinkers.len());
    for p in &a.blinkers {
        assert!(p.y > 9.0 && p.x.abs() < 34.0 && p.z < SHORE_Z, "beacon off-roof: {p}");
    }
    assert!(a.lit.vertices.len() < 65_536 && a.emissive.vertices.len() < 65_536);
    for m in [&a.lit, &a.emissive] {
        assert_eq!(m.indices.len() % 3, 0);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    }

    // hero path: periodic, always above the tallest roof + margin,
    // always moving, banking bounded and actually banking somewhere
    let city = build_city(1337);
    let mut min_y = f32::MAX;
    let mut max_roll = 0.0_f32;
    for i in 0..200 {
        let t = i as f32 * 48.0 / 200.0;
        let (p, r, u, f) = hero_pose(t);
        let (p2, _, _, _) = hero_pose(t + 48.0);
        assert!((p - p2).length() < 1e-2, "hero path not periodic at {t}");
        min_y = min_y.min(p.y);
        // basis stays orthonormal
        assert!((r.length() - 1.0).abs() < 1e-3 && (u.length() - 1.0).abs() < 1e-3 && (f.length() - 1.0).abs() < 1e-3);
        assert!(r.dot(u).abs() < 1e-3 && r.dot(f).abs() < 1e-3 && u.dot(f).abs() < 1e-3);
        // roll magnitude from the up vector's tilt vs world up
        max_roll = max_roll.max((1.0 - u.y).max(0.0));
        let _ = city;
    }
    assert!(min_y > city.max_roof + 1.0, "hero min altitude {min_y} vs roof {}", city.max_roof);
    assert!(max_roll > 0.05, "hero never banks (tilt metric {max_roll})");

    // light VP: at the golden-hour sun the frustum must still cover
    // the whole land grid plus the near bay (shadow receivers), with
    // depth strictly inside (0, 1)
    let sun = sun_dir_at(0.0);
    let vp = light_vp(sun);
    for p in [
        Vec3::ZERO,
        vec3(0.0, 14.0, 0.0),
        vec3(33.0, 0.0, -33.0),
        vec3(-33.0, 0.0, 20.0),
        vec3(20.0, 0.0, 25.0),
        vec3(-28.0, 6.0, -28.0),
    ] {
        let clip = vp * p.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "light frustum misses {p}: {ndc}");
        let d = ndc.z * 0.5 + 0.5;
        assert!(d > 0.0 && d < 1.0, "light depth out of range at {p}: {d}");
    }
    // cinematic camera: never underground over the full 96 s cycle;
    // the cycle contains a low pass over the bay (the reveal) and a
    // street-canyon leg on the x = 3.6 lane
    let mut saw_reveal = false;
    for i in 0..260 {
        let t = i as f32 * 96.0 / 260.0;
        let (pos, _) = hard_cam(t);
        assert!(pos.y > 1.4, "cinematic cam underground at {t}: {pos}");
        if pos.z > 16.0 && pos.y < 6.0 {
            saw_reveal = true;
        }
    }
    assert!(saw_reveal, "camera cycle never makes the waterfront reveal");
    let (spos, _) = hard_cam(76.0);
    assert!((spos.x - 3.6).abs() < 0.6 && spos.z > -27.5 && spos.z < 9.5, "street leg off-lane: {spos}");
    // traffic: every car stays on a street line, on land, at all times
    let vlines = [-24.5, -17.5, -10.5, -3.5, 3.5, 10.5, 17.5, 24.5, 31.5];
    let hlines = [-24.5, -17.5, -10.5, -3.5, 3.5, 10.5];
    for i in 0..120 {
        let t = i as f32 * 0.61;
        let cars = traffic_cars(t);
        assert_eq!(cars.len(), 46, "car count drifted");
        for (pos, fwd) in cars {
            assert!(pos.y > 0.2 && pos.y < 0.45, "car floats: {pos}");
            if fwd.z != 0.0 {
                assert!(vlines.iter().any(|l| (pos.x - l).abs() < 1.2), "car off street: {pos}");
                assert!(pos.z >= -30.5 && pos.z <= 9.5, "car past the promenade: {pos}");
            } else {
                assert!(hlines.iter().any(|l| (pos.z - l).abs() < 1.2), "car off street: {pos}");
                assert!(pos.x >= -30.5 && pos.x <= 30.5, "car out of grid: {pos}");
            }
        }
    }
    // reflection VP mirror property. The water samples the
    // reflection target with refl_vp, built from the exact formula
    // Camera3D::matrix uses, so sampling is self-consistent with
    // the mirrored render by construction (the mirrored camera, the
    // water point and the reflected source are collinear — the
    // source lands on the water point's own pixel). The checkable
    // invariant: against the main camera's projection of the
    // mirrored point, the mirrored camera negates NDC x and keeps
    // y and z (the handedness flip of the mirror, given the
    // flipped up vector).
    {
        let (cp, ct) = hard_cam(10.0);
        let aspect = 1280.0 / 800.0;
        let proj = Mat4::perspective_rh_gl(45.0_f32.to_radians(), aspect, 1.0, 320.0);
        let main_vp = proj * Mat4::look_at_rh(cp, ct, Vec3::Y);
        let refl_vp = proj
            * Mat4::look_at_rh(
                vec3(cp.x, -cp.y, cp.z),
                vec3(ct.x, -ct.y, ct.z),
                vec3(0.0, -1.0, 0.0),
            );
        for p in [vec3(5.0, 3.0, -5.0), vec3(-12.0, 8.0, 0.0), vec3(0.0, 14.0, -20.0), vec3(9.0, 0.5, 11.0)] {
            let a = main_vp * vec3(p.x, -p.y, p.z).extend(1.0);
            let b = refl_vp * p.extend(1.0);
            let (na, nb) = (a.truncate() / a.w, b.truncate() / b.w);
            assert!((na.x + nb.x).abs() < 1e-3, "refl x not mirrored at {p}: {na} vs {nb}");
            assert!((na.y - nb.y).abs() < 1e-3, "refl y mismatch at {p}: {na} vs {nb}");
            assert!((na.z - nb.z).abs() < 1e-3, "refl z mismatch at {p}: {na} vs {nb}");
        }
    }
    println!("HARD TEST PASS");
}

async fn run_hard(seed: u32) {
    // Note on culling: miniquad 0.4.11's PipelineParams default is
    // CullFace::Nothing, and every v1 material ran with it — no
    // geometry in this scene is ever culled. That is also exactly
    // what the planar-reflection pass needs (the mirrored view
    // matrix flips winding), so the reflection pass reuses these
    // same material instances with the mirrored camera's uniforms.
    let lit_material = load_material(
        ShaderSource::Glsl { vertex: HARD_VERT, fragment: HARD_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_sun_dir", UniformType::Float3),
                UniformDesc::new("u_sun_color", UniformType::Float3),
                UniformDesc::new("u_sky_col", UniformType::Float3),
                UniformDesc::new("u_ground_col", UniformType::Float3),
                UniformDesc::new("u_cam_pos", UniformType::Float3),
                UniformDesc::new("u_fog_color", UniformType::Float3),
                UniformDesc::new("u_fog_near", UniformType::Float1),
                UniformDesc::new("u_fog_far", UniformType::Float1),
                UniformDesc::new("u_texel", UniformType::Float1),
                UniformDesc::new("u_light_vp", UniformType::Mat4),
            ],
            textures: vec!["u_shadow_map".to_string()],
            pipeline_params: PipelineParams {
                depth_test: MqComparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("hard lit material");

    // Two instances of the emissive shader (city glow + hero glow)
    // so their uniform sets never have to split a batch mid-pass.
    let make_emissive = || {
        load_material(
            ShaderSource::Glsl { vertex: HARD_VERT, fragment: EMISSIVE_FRAG },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_fog_color", UniformType::Float3),
                    UniformDesc::new("u_fog_near", UniformType::Float1),
                    UniformDesc::new("u_fog_far", UniformType::Float1),
                ],
                pipeline_params: PipelineParams {
                    depth_test: MqComparison::LessOrEqual,
                    depth_write: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .expect("hard emissive material")
    };
    let glow_material = make_emissive();
    let hero_glow_material = make_emissive();

    let sky_material = load_material(
        ShaderSource::Glsl { vertex: HARD_VERT, fragment: SKY_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_sun_dir", UniformType::Float3),
                UniformDesc::new("u_horizon", UniformType::Float3),
                UniformDesc::new("u_sun_tint", UniformType::Float3),
                UniformDesc::new("u_cam_pos", UniformType::Float3),
                UniformDesc::new("u_time", UniformType::Float1),
            ],
            pipeline_params: PipelineParams {
                depth_test: MqComparison::LessOrEqual,
                depth_write: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("hard sky material");

    let water_material = load_material(
        ShaderSource::Glsl { vertex: HARD_VERT, fragment: WATER_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_sun_dir", UniformType::Float3),
                UniformDesc::new("u_sun_color", UniformType::Float3),
                UniformDesc::new("u_cam_pos", UniformType::Float3),
                UniformDesc::new("u_fog_color", UniformType::Float3),
                UniformDesc::new("u_fog_near", UniformType::Float1),
                UniformDesc::new("u_fog_far", UniformType::Float1),
                UniformDesc::new("u_time", UniformType::Float1),
                UniformDesc::new("u_texel", UniformType::Float1),
                UniformDesc::new("u_refl_vp", UniformType::Mat4),
                UniformDesc::new("u_light_vp", UniformType::Mat4),
            ],
            textures: vec!["u_refl_map".to_string(), "u_shadow_map".to_string()],
            pipeline_params: PipelineParams {
                depth_test: MqComparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("hard water material");

    let depth_material = load_material(
        ShaderSource::Glsl { vertex: DEPTH_VERT, fragment: DEPTH_FRAG },
        MaterialParams {
            pipeline_params: PipelineParams {
                depth_test: MqComparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("hard depth material");

    // The Day 2 bloom chain, but the composite is the hard page's
    // own ACES post (HARD_POST_FRAG) with golden-hour constants
    // tuned locally — richer bloom on the emissives, a gentle
    // saturation lift. The galaxy pages keep POST_FRAG untouched.
    let post_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: HARD_POST_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_time", UniformType::Float1),
                UniformDesc::new("u_bloom_strength", UniformType::Float1),
                UniformDesc::new("u_exposure", UniformType::Float1),
                UniformDesc::new("u_vig", UniformType::Float1),
                UniformDesc::new("u_grain_amt", UniformType::Float1),
                UniformDesc::new("u_ca_amt", UniformType::Float1),
                UniformDesc::new("u_sat", UniformType::Float1),
            ],
            textures: vec!["u_bloom".to_string()],
            ..Default::default()
        },
    )
    .expect("hard post material");
    let bright_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: BRIGHT_FRAG },
        MaterialParams {
            uniforms: vec![UniformDesc::new("u_threshold", UniformType::Float1)],
            ..Default::default()
        },
    )
    .expect("hard bright material");
    let blur_material = load_material(
        ShaderSource::Glsl { vertex: POST_VERT, fragment: BLUR_FRAG },
        MaterialParams {
            uniforms: vec![UniformDesc::new("u_dir", UniformType::Float2)],
            ..Default::default()
        },
    )
    .expect("hard blur material");

    let city = build_city(seed);
    let (hero_hull_v, hero_hull_i, hero_glow_v, hero_glow_i, engine_range) = hero_base_meshes();
    let lit_verts = city.lit.vertices.len();
    let glow_verts = city.emissive.vertices.len();
    // (the sky dome is rebuilt per frame around each pass's camera — see sky_mesh_at)
    let water = water_mesh();

    let shadow_rt = render_target_ex(
        SHADOW_RES,
        SHADOW_RES,
        macroquad::texture::RenderTargetParams { sample_count: 1, depth: true },
    );
    // Packed depth must NEVER be linearly filtered: blending two
    // packed codes produces a third, unrelated depth. Nearest only.
    shadow_rt.texture.set_filter(macroquad::texture::FilterMode::Nearest);
    // "far" for the packed-depth clear: pack(0.999), NOT black.
    let (pr, pg, pb) = pack_depth_rgb(0.999);
    let shadow_clear = Color::new(pr, pg, pb, 1.0);

    // Golden-hour grade: the fog IS the horizon colour (the sky
    // shader takes it as u_horizon so dome, haze and water all meet
    // at the same warm line), the sun runs hot orange, and the
    // hemisphere ambient splits warm ground bounce vs dusk-blue sky.
    let fog_color = vec3(0.46, 0.27, 0.17);
    let fog_clear = Color::new(fog_color.x, fog_color.y, fog_color.z, 1.0);
    let sun_color = vec3(1.0, 0.60, 0.32) * 1.5;
    let sun_tint = vec3(1.0, 0.55, 0.26);
    // v3 layer pass (2026-12-11, §41): Tony read v2 as much too dark.
    // Measured cause: shadow-side facades sat at ~21/255 with 10–18%
    // of pixels crushed under 8. The lift stays INSIDE the golden-
    // hour palette: shadow fill is the sky's own blue-hour ambient
    // (same hue, ~1.35x), ground bounce stays warm brown (~1.5x) —
    // no neutral-grey or context-free brightness anywhere.
    let sky_col = vec3(0.40, 0.43, 0.65);
    let ground_col = vec3(0.30, 0.19, 0.125);
    let fog_near = 34.0_f32;
    let fog_far = 120.0_f32;
    // ACES post constants for this page (see HARD_POST_FRAG).
    let (post_threshold, post_bloom, post_exposure) = (0.55_f32, 0.9_f32, 1.28_f32);
    let (post_vig, post_grain, post_ca, post_sat) = (0.40_f32, 0.035_f32, 0.010_f32, 1.12_f32);

    let mut scene_target: Option<RenderTarget> = None;
    let mut refl_target: Option<RenderTarget> = None;
    let mut bloom_targets: Option<(RenderTarget, RenderTarget, RenderTarget)> = None;

    // camera state: cinematic by default; drag/wheel take over, C
    // hands it back (the Day 13 tour pattern).
    let mut cinematic = true;
    let (mut yaw, mut pitch, mut dist) = (0.7_f32, 0.42_f32, 34.0_f32);
    let (mut t_yaw, mut t_pitch, mut t_dist) = (yaw, pitch, dist);
    let manual_target = vec3(0.0, 3.5, -5.0);
    let mut paused = false;
    let mut show_debug = true;
    let mut sim_t = 0.0_f32;
    // Native screenshot pin (not in the wasm ship's behaviour — the
    // env var simply never exists there).
    let t_pin: Option<f32> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::env::var("NEBULA_TEST_HARD_T").ok().and_then(|s| s.parse().ok())
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    };

    loop {
        let dt = get_frame_time().min(0.05);
        if !paused {
            sim_t += dt;
        }
        let t = t_pin.unwrap_or(sim_t);
        let now = get_time();

        // ---- input ----
        if is_mouse_button_down(MouseButton::Left) {
            let d = mouse_delta_position();
            if d.length() > 0.0 {
                cinematic = false;
                t_yaw -= d.x * 2.6;
                t_pitch = (t_pitch + d.y * 2.2).clamp(-0.05, 1.35);
            }
        }
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            cinematic = false;
            t_dist = (t_dist - wheel * 1.6).clamp(10.0, 60.0);
        }
        if is_key_pressed(KeyCode::C) {
            cinematic = true;
        }
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
        }
        if is_key_pressed(KeyCode::H) {
            show_debug = !show_debug;
        }
        let damp = 1.0 - (-7.0 * dt).exp();
        yaw += (t_yaw - yaw) * damp;
        pitch += (t_pitch - pitch) * damp;
        dist += (t_dist - dist) * damp;

        let (cam_pos, cam_target) = if cinematic {
            hard_cam(t)
        } else {
            let p = vec3(
                dist * pitch.cos() * yaw.sin(),
                dist * pitch.sin(),
                dist * pitch.cos() * yaw.cos(),
            ) + manual_target;
            (p, manual_target)
        };
        if cinematic {
            // keep the manual state parked on the cinematic pose so
            // taking over never jumps
            let rel = cam_pos - manual_target;
            t_dist = rel.length().clamp(10.0, 60.0);
            t_pitch = (rel.y / t_dist).asin().clamp(-0.05, 1.35);
            t_yaw = rel.x.atan2(rel.z);
            dist = t_dist;
            pitch = t_pitch;
            yaw = t_yaw;
        }

        let sun_to = sun_dir_at(t);
        let vp = light_vp(sun_to);
        let (hero_pos, hero_r, hero_u, hero_f) = hero_pose(t);
        let hero_hull = pose_mesh(&hero_hull_v, &hero_hull_i, hero_pos, hero_r, hero_u, hero_f);
        let engine_pulse = 1.15 + 0.45 * (t * 23.0).sin();
        let hero_glow = pose_mesh_glow(
            &hero_glow_v,
            &hero_glow_i,
            hero_pos,
            hero_r,
            hero_u,
            hero_f,
            &engine_range,
            engine_pulse,
        );
        let dyn_glow = build_dynamic_glow(&city, t);

        // render targets, (re)created on resize: scene (full res,
        // depth), planar reflection (half res, depth), bloom chain
        let (w, h) = (screen_width(), screen_height());
        let need_new = match &scene_target {
            Some(rt) => (rt.texture.width() - w).abs() > 1.0 || (rt.texture.height() - h).abs() > 1.0,
            None => true,
        };
        if need_new {
            scene_target = Some(render_target_ex(
                w as u32,
                h as u32,
                macroquad::texture::RenderTargetParams { sample_count: 1, depth: true },
            ));
            let (bw, bh) = ((w / 2.0).max(1.0) as u32, (h / 2.0).max(1.0) as u32);
            refl_target = Some(render_target_ex(
                bw,
                bh,
                macroquad::texture::RenderTargetParams { sample_count: 1, depth: true },
            ));
            bloom_targets = Some((render_target(bw, bh), render_target(bw, bh), render_target(bw, bh)));
        }
        let rt = scene_target.as_ref().unwrap();
        let refl_rt = refl_target.as_ref().unwrap();
        let (bright_rt, blur_a, blur_b) = bloom_targets.as_ref().unwrap();

        // shared uniform sets for the lit / emissive materials
        let set_lit = |m: &Material, cam: Vec3| {
            m.set_uniform("u_sun_dir", sun_to);
            m.set_uniform("u_sun_color", sun_color);
            m.set_uniform("u_sky_col", sky_col);
            m.set_uniform("u_ground_col", ground_col);
            m.set_uniform("u_cam_pos", cam);
            m.set_uniform("u_fog_color", fog_color);
            m.set_uniform("u_fog_near", fog_near);
            m.set_uniform("u_fog_far", fog_far);
            m.set_uniform("u_texel", 1.0 / SHADOW_RES as f32);
            m.set_uniform("u_light_vp", vp);
            m.set_texture("u_shadow_map", shadow_rt.texture.clone());
        };
        let set_glow = |m: &Material, cam: Vec3| {
            m.set_uniform("u_cam_pos", cam);
            m.set_uniform("u_fog_color", fog_color);
            m.set_uniform("u_fog_near", fog_near);
            m.set_uniform("u_fog_far", fog_far);
        };
        sky_material.set_uniform("u_sun_dir", sun_to);
        sky_material.set_uniform("u_horizon", fog_color);
        sky_material.set_uniform("u_sun_tint", sun_tint);
        sky_material.set_uniform("u_time", t);

        // ---- pass 1: shadow map (city + hero from the sun) ----
        {
            let mut cam = Camera3D {
                position: sun_to * SHADOW_DIST + LIGHT_CENTER,
                target: LIGHT_CENTER,
                up: Vec3::Y,
                fovy: SHADOW_HALF * 2.0,
                aspect: Some(1.0),
                z_near: SHADOW_NEAR,
                z_far: SHADOW_FAR,
                projection: macroquad::camera::Projection::Orthographics,
                ..Default::default()
            };
            cam.render_target = Some(shadow_rt.clone());
            set_camera(&cam);
            clear_background(shadow_clear);
            gl_use_material(&depth_material);
            draw_mesh(&city.lit);
            draw_mesh(&hero_hull);
            gl_use_default_material();
        }

        // ---- pass 2: planar reflection — the scene from the camera
        // mirrored across y = 0, at half res, culling off (the
        // mirrored view flips winding). The water samples this
        // target projectively with refl_vp, built from the same
        // formula Camera3D::matrix uses. ----
        let mpos = vec3(cam_pos.x, -cam_pos.y, cam_pos.z);
        let mtgt = vec3(cam_target.x, -cam_target.y, cam_target.z);
        let sky_refl = sky_mesh_at(mpos);
        let sky_main = sky_mesh_at(cam_pos);
        let refl_vp = Mat4::perspective_rh_gl(45.0_f32.to_radians(), w / h, 1.0, 320.0)
            * Mat4::look_at_rh(mpos, mtgt, vec3(0.0, -1.0, 0.0));
        {
            let mut cam = Camera3D {
                position: mpos,
                target: mtgt,
                up: vec3(0.0, -1.0, 0.0),
                z_near: 1.0,
                z_far: 320.0,
                ..Default::default()
            };
            cam.render_target = Some(refl_rt.clone());
            set_camera(&cam);
            clear_background(fog_clear);
            sky_material.set_uniform("u_cam_pos", mpos);
            gl_use_material(&sky_material);
            draw_mesh(&sky_refl);
            gl_use_default_material();
            set_lit(&lit_material, mpos);
            gl_use_material(&lit_material);
            draw_mesh(&city.lit);
            draw_mesh(&hero_hull);
            gl_use_default_material();
            set_glow(&glow_material, mpos);
            gl_use_material(&glow_material);
            draw_mesh(&city.emissive);
            draw_mesh(&hero_glow);
            draw_mesh(&dyn_glow);
            gl_use_default_material();
        }

        // ---- pass 3: the scene, depth-tested, into the post chain ----
        {
            let mut cam = Camera3D {
                position: cam_pos,
                target: cam_target,
                up: Vec3::Y,
                z_near: 1.0,
                z_far: 320.0,
                ..Default::default()
            };
            cam.render_target = Some(rt.clone());
            set_camera(&cam);
            clear_background(fog_clear);
            // sky first, depth-write off: everything else overdraws
            sky_material.set_uniform("u_cam_pos", cam_pos);
            gl_use_material(&sky_material);
            draw_mesh(&sky_main);
            gl_use_default_material();
            set_lit(&lit_material, cam_pos);
            gl_use_material(&lit_material);
            draw_mesh(&city.lit);
            draw_mesh(&hero_hull);
            gl_use_default_material();
            // the bay, sampling the reflection pass
            water_material.set_uniform("u_sun_dir", sun_to);
            water_material.set_uniform("u_sun_color", sun_color);
            water_material.set_uniform("u_cam_pos", cam_pos);
            water_material.set_uniform("u_fog_color", fog_color);
            water_material.set_uniform("u_fog_near", fog_near);
            water_material.set_uniform("u_fog_far", fog_far);
            water_material.set_uniform("u_time", t);
            water_material.set_uniform("u_texel", 1.0 / SHADOW_RES as f32);
            water_material.set_uniform("u_refl_vp", refl_vp);
            water_material.set_uniform("u_light_vp", vp);
            water_material.set_texture("u_refl_map", refl_rt.texture.clone());
            water_material.set_texture("u_shadow_map", shadow_rt.texture.clone());
            gl_use_material(&water_material);
            draw_mesh(&water);
            gl_use_default_material();
            set_glow(&glow_material, cam_pos);
            set_glow(&hero_glow_material, cam_pos);
            gl_use_material(&glow_material);
            draw_mesh(&city.emissive);
            draw_mesh(&dyn_glow);
            gl_use_default_material();
            gl_use_material(&hero_glow_material);
            draw_mesh(&hero_glow);
            gl_use_default_material();
        }

        // ---- bloom + ACES post ----
        let (bw, bh) = (w / 2.0, h / 2.0);
        bright_material.set_uniform("u_threshold", post_threshold);
        gl_use_material(&bright_material);
        rt_pass(bright_rt, &rt.texture, bw, bh);
        gl_use_default_material();
        blur_material.set_uniform("u_dir", vec2(1.0 / bw, 0.0));
        gl_use_material(&blur_material);
        rt_pass(blur_a, &bright_rt.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(0.0, 1.0 / bh));
        rt_pass(blur_b, &blur_a.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(1.0 / bw, 0.0));
        rt_pass(blur_a, &blur_b.texture, bw, bh);
        blur_material.set_uniform("u_dir", vec2(0.0, 1.0 / bh));
        rt_pass(blur_b, &blur_a.texture, bw, bh);
        gl_use_default_material();

        set_default_camera();
        clear_background(BLACK);
        post_material.set_uniform("u_time", now as f32);
        post_material.set_uniform("u_bloom_strength", post_bloom);
        post_material.set_uniform("u_exposure", post_exposure);
        post_material.set_uniform("u_vig", post_vig);
        post_material.set_uniform("u_grain_amt", post_grain);
        post_material.set_uniform("u_ca_amt", post_ca);
        post_material.set_uniform("u_sat", post_sat);
        post_material.set_texture("u_bloom", blur_b.texture.clone());
        gl_use_material(&post_material);
        draw_texture_ex(
            &rt.texture,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams { flip_y: true, dest_size: Some(vec2(w, h)), ..Default::default() },
        );
        gl_use_default_material();

        if show_debug {
            draw_text("NEBULA HARD v2 - golden-hour waterfront", 18.0, 30.0, 26.0, WHITE);
            draw_text(
                &format!(
                    "FPS {} · {} buildings · {} lit verts · {} glow verts · hero craft on a banking loop",
                    get_fps(),
                    city.buildings,
                    lit_verts,
                    glow_verts
                ),
                18.0,
                54.0,
                18.0,
                Color::new(0.75, 0.8, 1.0, 0.9),
            );
            draw_text(
                "real meshes · planar-reflection water · shadow map 1024x1024 (packed depth, PCF 3x3) · ACES post",
                18.0,
                76.0,
                16.0,
                Color::new(0.55, 0.62, 0.9, 0.9),
            );
            draw_text(
                if cinematic {
                    "cinematic camera · drag to take over · wheel zoom · C cinematic · Space pause · H hide"
                } else {
                    "manual camera · drag orbit · wheel zoom · C cinematic · Space pause · H hide"
                },
                18.0,
                98.0,
                16.0,
                Color::new(0.55, 0.62, 0.9, 0.9),
            );
        }
        next_frame().await;
    }
}
