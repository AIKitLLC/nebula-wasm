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
void main() {
    float c = cos(u_angle);
    float s = sin(u_angle);
    vec3 p = position;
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
void main() {
    float d = length(uv - vec2(0.5));
    float a = smoothstep(0.5, 0.04, d);
    float twinkle = 0.72 + 0.28 * sin(u_time * (1.0 + phase * 2.5) + phase * 40.0);
    gl_FragColor = vec4(color.rgb, color.a * a * twinkle);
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

const POST_FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform float u_time;
float rnd(vec2 co) { return fract(sin(dot(co, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
    vec2 d = uv - vec2(0.5);
    float r2 = dot(d, d);
    // subtle chromatic aberration, growing toward the edges
    vec2 off = d * r2 * 0.012;
    vec3 col;
    col.r = texture2D(Texture, uv + off).r;
    col.g = texture2D(Texture, uv).g;
    col.b = texture2D(Texture, uv - off).b;
    // vignette
    col *= 1.0 - 0.55 * smoothstep(0.15, 0.85, r2);
    // Reinhard rolloff: additive point overlap saturates the core; this
    // keeps bright areas in hue instead of clipping to white. Exposure
    // 1.5x lifts mid-tones back up after the rolloff (still capped at 1).
    col = (col * 1.5) / (1.0 + col * 1.5);
    // film grain
    col += (rnd(uv * (1.0 + fract(u_time))) - 0.5) * 0.045;
    gl_FragColor = vec4(col, 1.0);
}
"#;

fn rand01(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 33) as u32) as f32 / u32::MAX as f32
}

struct GalaxyPoint {
    center: Vec3,
    size: f32,
    color: Color,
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
            let thick = (rand01(&mut rng) + rand01(&mut rng) - 1.0) * 0.9 * (1.0 - t * 0.75);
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
            let size = 0.04 + 0.11 * (1.0 - t) * (0.4 + 0.6 * rand01(&mut rng));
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
        let j = (rand01(&mut rng) * (i + 1) as f32) as usize;
        pts.swap(i, j.min(i));
    }
    pts
}

// Data mode (NEBULA x Movies): points.bin is a flat buffer of GalaxyPoint
// records, 8 x f32 little-endian each -- xyz, size, rgba -- produced
// offline from a real dataset aggregated by the rulite engine
// (see ../movies/build_movies.mjs). Returns None on any inconsistency so
// the caller falls back to the procedural galaxy.
fn parse_points_bin(bytes: &[u8]) -> Option<Vec<GalaxyPoint>> {
    if bytes.len() < 32 || bytes.len() % 32 != 0 {
        return None;
    }
    let count = bytes.len() / 32;
    if count == 0 || count > 1_000_000 {
        return None;
    }
    let mut pts = Vec::with_capacity(count);
    for rec in bytes.chunks_exact(32) {
        let f = |i: usize| f32::from_le_bytes(rec[i * 4..i * 4 + 4].try_into().unwrap());
        let (x, y, z, size) = (f(0), f(1), f(2), f(3));
        let color = Color::new(f(4), f(5), f(6), f(7));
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

fn window_conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: "NEBULA".to_owned(),
            window_width: 1280,
            window_height: 720,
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
    let point_material = load_material(
        ShaderSource::Glsl { vertex: POINT_VERT, fragment: POINT_FRAG },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("u_angle", UniformType::Float1),
                UniformDesc::new("u_time", UniformType::Float1),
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
            uniforms: vec![UniformDesc::new("u_time", UniformType::Float1)],
            ..Default::default()
        },
    )
    .expect("post material");

    // Data mode: if a points.bin sits next to the page/binary, render the
    // dataset it encodes (NEBULA x Movies); otherwise the procedural galaxy.
    let (points, data_mode) = match macroquad::file::load_file("points.bin").await {
        Ok(bytes) => match parse_points_bin(&bytes) {
            Some(pts) => (pts, true),
            None => (generate_points(), false),
        },
        Err(_) => (generate_points(), false),
    };
    let total_points = points.len();
    let chunks = build_chunks(&points);

    // camera orbit state (damped)
    let (mut yaw, mut pitch, mut dist) = (0.6_f32, 0.45_f32, 17.0_f32);
    let (mut t_yaw, mut t_pitch, mut t_dist) = (yaw, pitch, dist);
    let mut angle = 0.0_f32;
    let mut paused = false;
    let mut show_debug = true;
    let mut last_click = -1.0_f64;
    let mut prev_pinch: Option<f32> = None;
    let mut prev_touch: Option<Vec2> = None;

    // auto-quality state
    let mut quality = 0_usize;
    let mut low_fps_time = 0.0_f32;
    let mut high_fps_time = 0.0_f32;

    let mut scene_target: Option<RenderTarget> = None;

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
        if touches.len() == 1 {
            let t = touches[0].clone();
            if t.phase == TouchPhase::Moved {
                if let Some(prev) = prev_touch {
                    let d = t.position - prev;
                    t_yaw -= d.x * 0.006;
                    t_pitch = (t_pitch + d.y * 0.005).clamp(-1.35, 1.35);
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
        } else {
            prev_pinch = None;
            prev_touch = None;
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

        // ---- render scene to target, then post pass to screen ----
        let (w, h) = (screen_width(), screen_height());
        let need_new = match &scene_target {
            Some(rt) => (rt.texture.width() - w).abs() > 1.0 || (rt.texture.height() - h).abs() > 1.0,
            None => true,
        };
        if need_new {
            scene_target = Some(render_target(w as u32, h as u32));
        }
        let rt = scene_target.as_ref().unwrap();

        let cam_pos = vec3(
            dist * pitch.cos() * yaw.sin(),
            dist * pitch.sin(),
            dist * pitch.cos() * yaw.cos(),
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
            gl_use_material(&point_material);
            for chunk in chunks.iter().take(active_chunks) {
                draw_mesh(chunk);
            }
            gl_use_default_material();
        }
        set_default_camera();
        clear_background(BLACK);
        post_material.set_uniform("u_time", now as f32);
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
            draw_text(if data_mode { "NEBULA x Movies" } else { "NEBULA v0" }, 18.0, 30.0, 26.0, WHITE);
            draw_text(
                &format!("FPS {} · {} points · drag orbit · wheel zoom · dbl-click reset · Space pause", fps as i32, active_points),
                18.0,
                54.0,
                18.0,
                Color::new(0.75, 0.8, 1.0, 0.9),
            );
        }
        next_frame().await;
    }
}
