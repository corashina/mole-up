//! Browser shell: WebGL2 drawing, input, sound and the on-screen text.
use crate::sim::*;
use crate::terrain::*;
use glow::HasContext;
use rapier3d::glamx::{Mat4, Quat, Vec3};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, prelude::*};

const SHADOW: i32 = 2048;
const TEX_W: usize = 256;
const MAX_BITS: usize = 1600;

const VS: &str = r#"#version 300 es
precision highp float; precision highp sampler2D;
layout(location=0) in vec3 pos; layout(location=1) in vec3 normal; layout(location=2) in vec4 color; layout(location=3) in float node;
uniform mat4 view_proj, sun_proj; uniform sampler2D nodes;
out vec3 v_pos, v_normal, v_shadow; out vec4 v_color;
vec3 spin(vec4 q, vec3 v){ return v + 2.0*cross(q.xyz, cross(q.xyz, v) + q.w*v); }
void main(){
  int i = int(node + 0.5) * 3;
  vec4 a = texelFetch(nodes, ivec2(i % 256, i / 256), 0), q = texelFetch(nodes, ivec2((i+1) % 256, (i+1) / 256), 0), c = texelFetch(nodes, ivec2((i+2) % 256, (i+2) / 256), 0);
  // Cracked pieces shrink a little, which opens jagged dark seams.
  vec3 p = spin(q, c.xyz + (pos - c.xyz) * a.w) + a.xyz;
  v_pos = p; v_normal = spin(q, normal); v_color = color;
  vec4 s = sun_proj * vec4(p + v_normal * 0.05, 1.0); v_shadow = s.xyz * 0.5 + 0.5;
  gl_Position = view_proj * vec4(p, 1.0);
}"#;

const FS: &str = r#"#version 300 es
precision highp float; precision mediump sampler2DShadow;
in vec3 v_pos, v_normal, v_shadow; in vec4 v_color; out vec4 o;
uniform sampler2DShadow shadow; uniform vec3 eye, look, sun; uniform float below;
void main(){
  vec3 n = normalize(v_normal), d = eye - v_pos; float r = length(d); d /= max(r, 0.001);
  float s = 0.0; const float e = 0.0006;
  s += texture(shadow, v_shadow + vec3(-e, -e, -0.0015)); s += texture(shadow, v_shadow + vec3(e, -e, -0.0015));
  s += texture(shadow, v_shadow + vec3(-e, e, -0.0015)); s += texture(shadow, v_shadow + vec3(e, e, -0.0015));
  s *= 0.25;
  float lit = smoothstep(-0.05, 0.35, dot(n, sun)) * s;
  float sky = v_color.a;
  vec3 light = vec3(1.0, 0.86, 0.62) * lit * 1.0 + mix(vec3(0.30, 0.24, 0.34), vec3(0.52, 0.56, 0.78), n.y * 0.5 + 0.5) * sky * 0.9 + vec3(0.09, 0.07, 0.10);
  float cone = smoothstep(0.55, 0.92, dot(-d, look));
  float lamp = (0.25 + 0.75 * cone) * (0.35 + 0.65 * max(dot(n, d), 0.0)) / (1.0 + 0.16 * r * r);
  light += vec3(1.0, 0.80, 0.52) * lamp * mix(0.12, 1.15, below) * (1.0 - 0.7 * sky * (1.0 - below));
  vec3 c = v_color.rgb * v_color.rgb * light;
  float fog = 1.0 - exp(-r * mix(0.012, 0.05 * (1.0 - sky), below));
  c = mix(c, mix(vec3(0.72, 0.62, 0.62), vec3(0.05, 0.03, 0.04), below), fog);
  c = c * (1.0 + c * 0.25) / (1.0 + c * 0.55);
  o = vec4(sqrt(c), 1.0);
}"#;

const SKY_VS: &str = r#"#version 300 es
uniform mat4 inv; out vec3 dir;
void main(){ vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  vec4 a = inv * vec4(p, 1.0, 1.0); dir = a.xyz / a.w; gl_Position = vec4(p, 0.99999, 1.0); }"#;
const SKY_FS: &str = r#"#version 300 es
precision highp float; in vec3 dir; out vec4 o; uniform vec3 sun;
float h(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5); }
float f(vec2 p){ vec2 i = floor(p), t = fract(p); t = t*t*(3.0-2.0*t); return mix(mix(h(i), h(i+vec2(1,0)), t.x), mix(h(i+vec2(0,1)), h(i+vec2(1,1)), t.x), t.y); }
void main(){ vec3 d = normalize(dir);
  vec3 c = mix(vec3(0.99, 0.74, 0.55), vec3(0.30, 0.48, 0.80), smoothstep(-0.05, 0.55, d.y));
  vec2 p = d.xz / (abs(d.y) + 0.18) * 1.6; float k = f(p) * 0.6 + f(p * 2.1) * 0.4;
  c = mix(c, vec3(1.0, 0.92, 0.86), smoothstep(0.55, 0.62, k) * 0.75 * smoothstep(0.02, 0.2, d.y));
  c += vec3(1.0, 0.8, 0.5) * smoothstep(0.996, 0.998, dot(d, sun));
  o = vec4(c, 1.0); }"#;

const BIT_VS: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec3 at; layout(location=1) in vec3 normal; layout(location=2) in vec4 a; layout(location=3) in vec4 color;
uniform mat4 view_proj; out vec4 c;
void main(){ float t = a.x * 3.0 + a.z * 5.0, s = sin(t), k = cos(t); vec3 p = at * a.w; p.xz = mat2(k, s, -s, k) * p.xz;
  c = vec4(color.rgb * (0.72 + 0.28 * normal.y), color.a); gl_Position = view_proj * vec4(a.xyz + p, 1.0); }"#;
const BIT_FS: &str = r#"#version 300 es
precision mediump float; in vec4 c; out vec4 o; void main(){ o = vec4(c.rgb * c.a, 1.0); }"#;

struct Mesh {
    vao: glow::VertexArray,
    vb: glow::Buffer,
    ib: glow::Buffer,
    count: i32,
}

#[derive(Clone, Copy)]
struct Bit {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    life: f32,
    span: f32,
    color: [f32; 3],
    puff: bool,
}

struct Sound {
    ctx: web_sys::AudioContext,
    muffle: web_sys::BiquadFilterNode,
    creaks: Vec<web_sys::AudioBuffer>,
    cracks: Vec<web_sys::AudioBuffer>,
    thuds: Vec<web_sys::AudioBuffer>,
    digs: Vec<web_sys::AudioBuffer>,
    fanfare: web_sys::AudioBuffer,
}

impl Sound {
    fn new() -> Result<Self, JsValue> {
        let ctx = web_sys::AudioContext::new()?;
        let muffle = ctx.create_biquad_filter()?;
        muffle.connect_with_audio_node(&ctx.destination())?;
        const R: f32 = 22050.0;
        let make = |secs: f32, mut f: Box<dyn FnMut(f32, usize) -> f32>| -> Result<web_sys::AudioBuffer, JsValue> {
            let n = (secs * R) as usize;
            let data: Vec<f32> = (0..n).map(|i| f(i as f32 / R, i).clamp(-1.0, 1.0)).collect();
            let b = ctx.create_buffer(1, n as u32, R)?;
            b.copy_to_channel(&data, 0)?;
            Ok(b)
        };
        let noise = |i: usize, k: i32| hash(i as i32, k, 17) * 2.0 - 1.0;
        let (mut creaks, mut cracks, mut thuds, mut digs) = (vec![], vec![], vec![], vec![]);
        for k in 0..4 {
            let kf = k as f32;
            // Stick-slip pulses ringing two wooden resonances.
            let (mut ph, mut y1, mut y2, mut z1, mut z2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            creaks.push(make(0.9, Box::new(move |t, i| {
                let rate = 38.0 + 16.0 * kf + 30.0 * (t * (3.0 + kf)).sin().abs() + 8.0 * noise(i / 700, k);
                ph += rate / R;
                let kick = if ph > 1.0 { ph -= 1.0; 0.6 + 0.4 * noise(i, k) } else { 0.0 };
                let ring = |a: &mut f32, b: &mut f32, hz: f32, q: f32| {
                    let r = 1.0 - q;
                    let v = kick + 2.0 * r * (std::f32::consts::TAU * hz / R).cos() * *a - r * r * *b;
                    *b = *a;
                    *a = v;
                    v
                };
                let v = ring(&mut y1, &mut y2, 420.0 + 90.0 * kf, 0.03) * 0.22 + ring(&mut z1, &mut z2, 1150.0 + 160.0 * kf, 0.06) * 0.12;
                v * (t * 12.0).min(1.0) * ((0.9 - t) * 5.0).min(1.0)
            }))?);
            cracks.push(make(0.22, Box::new(move |t, i| {
                let snap = noise(i, k + 10) * (-t * (55.0 + 10.0 * kf)).exp();
                snap * 0.9 + (t * (900.0 - 100.0 * kf) * 6.28).sin() * (-t * 60.0).exp() * 0.5
            }))?);
            let mut low = 0.0f32;
            thuds.push(make(1.1, Box::new(move |t, i| {
                low += (noise(i, k + 20) - low) * (0.05 + 0.25 * (-t * 9.0).exp());
                low * (-t * 4.5).exp() * 1.7 + (6.28 * (62.0 - 6.0 * kf) * t).sin() * (-t * 9.0).exp() * 0.8
            }))?);
            let (mut a, mut b) = (0.0f32, 0.0f32);
            digs.push(make(0.17, Box::new(move |t, i| {
                a += (noise(i, k + 30) - a) * 0.35;
                b += (a - b) * 0.05;
                (a - b) * (t * 80.0).min(1.0) * (-t * 16.0).exp() * 1.3
            }))?);
        }
        let fanfare = make(1.5, Box::new(|t, _| {
            let notes = [392.0, 523.25, 659.25, 783.99];
            let i = ((t / 0.16) as usize).min(3);
            let u = t - i as f32 * 0.16;
            let p = (notes[i] * t).fract();
            (if p < 0.5 { 0.3 } else { -0.3 }) * (-u * if i == 3 { 2.6 } else { 5.0 }).exp()
        }))?;
        Ok(Self { ctx, muffle, creaks, cracks, thuds, digs, fanfare })
    }

    fn play(&self, b: &web_sys::AudioBuffer, gain: f32, rate: f32) {
        let go = || -> Result<(), JsValue> {
            let s = self.ctx.create_buffer_source()?;
            s.set_buffer(Some(b));
            s.playback_rate().set_value(rate);
            let g = self.ctx.create_gain()?;
            g.gain().set_value(gain.clamp(0.0, 1.0));
            s.connect_with_audio_node(&g)?.connect_with_audio_node(&self.muffle)?;
            s.start()
        };
        let _ = go();
    }
}

struct Keys {
    held: std::collections::HashSet<String>,
    dig: bool,
    yaw: f32,
    pitch: f32,
    drag: bool,
    started: bool,
    restart: bool,
    test: bool,
}

struct Game {
    gl: glow::Context,
    canvas: web_sys::HtmlCanvasElement,
    scene: glow::Program,
    sky: glow::Program,
    bit: glow::Program,
    chunks: Vec<Mesh>,
    house: Mesh,
    decor: Mesh,
    paws: Mesh,
    bit_vao: glow::VertexArray,
    bit_vb: glow::Buffer,
    nodes: glow::Texture,
    node_data: Vec<f32>,
    shadow_fb: glow::Framebuffer,
    sim: Sim,
    bits: Vec<Bit>,
    sound: Option<Sound>,
    last: f64,
    debt: f32,
    scale: f32,
    smooth: f32,
    sim_ms: f32,
    below: f32,
    shake: f32,
    swing: f32,
    next_creak: f32,
    drip: f32,
    won: f32,
    hud: f32,
    seed: i32,
    replay: bool,
    view: (f32, f32),
    loaded: f32,
    /// Frame times in ms, then time spent in our own code, while the speed test runs.
    test: Option<Vec<(f32, f32)>>,
    /// The shadow map has to be drawn from scratch.
    fresh: bool,
}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn text(id: &str, s: &str) {
    if let Some(e) = doc().get_element_by_id(id) {
        e.set_text_content(Some(s));
    }
}

fn show(id: &str, on: bool) {
    if let Some(e) = doc().get_element_by_id(id) {
        let _ = e.class_list().toggle_with_force("on", on);
    }
}

unsafe fn program(gl: &glow::Context, vs: &str, fs: &str) -> Result<glow::Program, String> {
    unsafe {
        let p = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(gl.get_shader_info_log(s));
            }
            gl.attach_shader(p, s);
        }
        gl.link_program(p);
        if gl.get_program_link_status(p) { Ok(p) } else { Err(gl.get_program_info_log(p)) }
    }
}

fn raw<T>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

unsafe fn mesh(gl: &glow::Context) -> Result<Mesh, String> {
    unsafe {
        let vao = gl.create_vertex_array()?;
        let vb = gl.create_buffer()?;
        let ib = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vb));
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ib));
        for i in 0..4 {
            gl.enable_vertex_attrib_array(i);
        }
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
        gl.vertex_attrib_pointer_f32(1, 3, glow::BYTE, true, 24, 12);
        gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 24, 16);
        gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, 24, 20);
        Ok(Mesh { vao, vb, ib, count: 0 })
    }
}

unsafe fn fill(gl: &glow::Context, m: &mut Mesh, v: &[Vertex], t: &[u32]) {
    unsafe {
        gl.bind_vertex_array(Some(m.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(m.vb));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, raw(v), glow::DYNAMIC_DRAW);
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, raw(t), glow::DYNAMIC_DRAW);
        m.count = t.len() as i32;
    }
}

/// Simple solids for scenery and paws.
#[derive(Default)]
struct Shapes {
    v: Vec<Vertex>,
    t: Vec<u32>,
}

impl Shapes {
    fn push(&mut self, p: Vec3, n: Vec3, c: [u8; 3], node: f32) -> u32 {
        self.v.push(Vertex { pos: p.to_array(), normal: pack_normal(n), color: [c[0], c[1], c[2], 255], node });
        self.v.len() as u32 - 1
    }
    fn cuboid(&mut self, c: Vec3, h: Vec3, q: Quat, col: [u8; 3], node: f32) {
        for a in 0..3 {
            for d in [-1.0, 1.0] {
                let mut n = Vec3::ZERO;
                n[a] = d;
                let (mut u, mut w) = (Vec3::ZERO, Vec3::ZERO);
                u[(a + 1) % 3] = 1.0;
                w[(a + 2) % 3] = d;
                let i: Vec<u32> = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].iter().map(|(s, t)| self.push(c + q * ((n + u * *s + w * *t) * h), q * n, col, node)).collect();
                self.t.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
    }
    fn ball(&mut self, c: Vec3, r: Vec3, q: Quat, col: [u8; 3], node: f32, wobble: f32) {
        let (n, m) = (12, 8);
        let first = self.v.len() as u32;
        for j in 0..=m {
            for i in 0..=n {
                let (a, b) = (i as f32 / n as f32 * std::f32::consts::TAU, j as f32 / m as f32 * std::f32::consts::PI);
                let d = Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
                let k = 1.0 + wobble * (hash(i % n, j, c.x as i32) - 0.5);
                self.push(c + q * (d * r * k), (q * (d / r)).normalize(), col, node);
            }
        }
        let w = n as u32 + 1;
        for j in 0..m as u32 {
            for i in 0..n as u32 {
                let a = first + j * w + i;
                self.t.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
            }
        }
    }
}

fn scenery() -> Shapes {
    let mut s = Shapes::default();
    let g = [112, 178, 70];
    // Lawn beyond the diggable plot.
    for (x, z, w, d) in [(0.0, -36.0, 60.0, 24.0), (0.0, 36.0, 60.0, 24.0), (-36.0, 0.0, 24.0, 12.0), (36.0, 0.0, 24.0, 12.0)] {
        s.cuboid(Vec3::new(x, -0.25, z), Vec3::new(w, 0.25, d), Quat::IDENTITY, g, 0.0);
    }
    for i in 0..46 {
        let t = -11.25 + i as f32 * 0.5;
        for (x, z, side) in [(t, -11.6, false), (t, 11.6, false), (-11.6, t, true), (11.6, t, true)] {
            let r = hash(i, side as i32, x as i32 + z as i32);
            let h = 0.62 + r * 0.16;
            let half = if side { Vec3::new(0.05, h, 0.17) } else { Vec3::new(0.17, h, 0.05) };
            let tilt = Quat::from_rotation_z((r - 0.5) * 0.12) * Quat::from_rotation_x((r - 0.4) * 0.1);
            let k = (225.0 + r * 28.0) as u8;
            s.cuboid(Vec3::new(x, h - 0.05, z), half, tilt, [k, k - 10, k - 34], 0.0);
        }
    }
    for (x, z, k) in [(-14.5, -15.0, 1.3), (-5.0, -17.0, 1.0), (6.0, -15.5, 1.5), (15.5, -12.0, 1.1), (17.0, 3.0, 1.4), (-17.0, 2.0, 1.2), (-15.0, 13.0, 1.4), (13.5, 15.5, 1.0), (1.0, 18.0, 1.5)] {
        let c = Vec3::new(x, 0.0, z);
        let lean = Quat::from_rotation_z((hash(x as i32, 1, z as i32) - 0.5) * 0.3);
        s.cuboid(c + Vec3::Y * 1.1 * k, Vec3::new(0.2, 1.2, 0.2) * k, lean, [128, 82, 62], 0.0);
        let green = if hash(x as i32, 2, z as i32) > 0.5 { [74, 146, 92] } else { [226, 142, 62] };
        s.ball(c + lean * (Vec3::Y * 3.0 * k), Vec3::new(1.3, 1.5, 1.3) * k, lean, green, 0.0, 0.18);
        s.ball(c + lean * (Vec3::new(0.7, 2.3, 0.4) * k), Vec3::splat(0.8 * k), lean, green, 0.0, 0.18);
    }
    s
}

fn paws(node: f32) -> Shapes {
    let mut s = Shapes::default();
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let n = node + i as f32;
        let q = Quat::IDENTITY;
        s.ball(Vec3::new(0.0, -0.01, 0.10), Vec3::new(0.05, 0.045, 0.13), q, [84, 66, 84], n, 0.0);
        s.ball(Vec3::new(0.0, 0.0, -0.05), Vec3::new(0.075, 0.035, 0.085), q, [240, 158, 150], n, 0.0);
        for k in 0..4 {
            let a = (k as f32 - 1.5) * 0.3 + side * 0.08;
            let q = Quat::from_rotation_y(-a);
            let c = Vec3::new(0.0, 0.0, -0.05) + q * Vec3::new(0.0, 0.004, -0.115);
            s.ball(c, Vec3::new(0.016, 0.013, 0.055), q, [250, 238, 208], n, 0.0);
        }
    }
    s
}

impl Game {
    fn new() -> Result<Self, String> {
        let canvas: web_sys::HtmlCanvasElement = doc().get_element_by_id("view").unwrap().dyn_into().unwrap();
        let opts = js_sys::Object::new();
        for (k, v) in [("antialias", JsValue::TRUE), ("alpha", JsValue::FALSE), ("powerPreference", JsValue::from_str("high-performance"))] {
            let _ = js_sys::Reflect::set(&opts, &k.into(), &v);
        }
        let ctx = canvas.get_context_with_context_options("webgl2", &opts).ok().flatten().ok_or("This browser has WebGL2 turned off.")?;
        let gl = glow::Context::from_webgl2_context(ctx.dyn_into().unwrap());
        unsafe {
            let scene = program(&gl, VS, FS)?;
            let sky = program(&gl, SKY_VS, SKY_FS)?;
            let bit = program(&gl, BIT_VS, BIT_FS)?;
            let sim = Sim::new();
            let mut chunks = Vec::new();
            for _ in 0..CX * CY * CZ {
                chunks.push(mesh(&gl)?);
            }
            let mut house = mesh(&gl)?;
            fill(&gl, &mut house, &sim.house.verts, &sim.house.tris);
            let mut decor = mesh(&gl)?;
            let d = scenery();
            fill(&gl, &mut decor, &d.v, &d.t);
            let mut pw = mesh(&gl)?;
            let n = sim.house.pieces.len();
            let p = paws(n as f32 + 1.0);
            fill(&gl, &mut pw, &p.v, &p.t);

            let nodes = gl.create_texture()?;
            let rows = ((n + 3) * 3).div_ceil(TEX_W);
            gl.bind_texture(glow::TEXTURE_2D, Some(nodes));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA32F, TEX_W as i32, rows as i32);
            for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::NEAREST as i32);
            }
            let st = gl.create_texture()?;
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(st));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::DEPTH_COMPONENT24, SHADOW, SHADOW);
            for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::LINEAR as i32);
            }
            for k in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::CLAMP_TO_EDGE as i32);
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_COMPARE_MODE, glow::COMPARE_REF_TO_TEXTURE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_COMPARE_FUNC, glow::LEQUAL as i32);
            let fb = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fb));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(st), 0);
            gl.active_texture(glow::TEXTURE0);

            // One little cube, drawn once per dust speck.
            let mut cube = Shapes::default();
            cube.cuboid(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY, [255; 3], 0.0);
            let flat: Vec<f32> = cube.t.iter().flat_map(|&i| {
                let v = cube.v[i as usize];
                [v.pos[0], v.pos[1], v.pos[2], v.normal[0] as f32 / 127.0, v.normal[1] as f32 / 127.0, v.normal[2] as f32 / 127.0]
            }).collect();
            let bit_vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(bit_vao));
            let cb = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(cb));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, raw(&flat), glow::STATIC_DRAW);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 24, 12);
            let bit_vb = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(bit_vb));
            gl.buffer_data_size(glow::ARRAY_BUFFER, (MAX_BITS * 32) as i32, glow::DYNAMIC_DRAW);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, 32, 0);
            gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, 32, 16);
            for i in 0..4 {
                gl.enable_vertex_attrib_array(i);
            }
            gl.vertex_attrib_divisor(2, 1);
            gl.vertex_attrib_divisor(3, 1);
            Ok(Self {
                gl, canvas, scene, sky, bit, chunks, house, decor, paws: pw, bit_vao, bit_vb, nodes,
                node_data: vec![0.0; rows * TEX_W * 4], shadow_fb: fb, sim, bits: Vec::new(), sound: None,
                last: 0.0, debt: 0.0, scale: 1.0, smooth: 16.0, sim_ms: 0.0, below: 0.0, shake: 0.0, swing: 0.0,
                next_creak: 0.0, drip: 0.0, won: 0.0, hud: 0.0, seed: 0, replay: false, view: (0.0, 0.0), loaded: 0.0, test: None, fresh: true,
            })
        }
    }

    fn rnd(&mut self) -> f32 {
        self.seed += 1;
        hash(self.seed, 3, self.seed >> 8)
    }

    fn spray(&mut self, at: Vec3, n: usize, speed: f32, size: f32, color: [f32; 3], puff: bool) {
        for _ in 0..n {
            if self.bits.len() >= MAX_BITS {
                return;
            }
            let d = Vec3::new(self.rnd() - 0.5, self.rnd() - 0.3, self.rnd() - 0.5) * 2.0;
            let (a, b, c) = (self.rnd(), self.rnd(), self.rnd());
            let span = if puff { 1.2 + a * 1.6 } else { 0.5 + a * 0.7 };
            let k = 0.85 + c * 0.3;
            self.bits.push(Bit { pos: at + d * size * 2.0, vel: d * speed, size: size * (0.5 + b), life: span, span, color: color.map(|v| v * k), puff });
        }
    }

    fn react(&mut self) {
        let me = self.sim.pos;
        let mut budget = 10;
        for e in std::mem::take(&mut self.sim.events) {
            let near = |p: Vec3, r: f32| (1.0 / (1.0 + (p - me).length() / r)).powf(1.2);
            let r = self.rnd();
            let pick = (r * 3.99) as usize;
            match e {
                Event::Dig(p) => {
                    self.spray(p + Sim::look(self.view.0, self.view.1) * 0.35, 7, 1.5, 0.022, [0.62, 0.40, 0.25], false);
                    if let Some(s) = &self.sound {
                        s.play(&s.digs[pick], 0.35, 0.8 + r * 0.4);
                    }
                }
                Event::Crack(p, force) => {
                    self.spray(p, 5, 1.4, 0.045, [0.86, 0.68, 0.45], false);
                    self.spray(p, 2, 0.5, 0.12, [0.80, 0.74, 0.70], true);
                    self.shake += 0.05 * near(p, 3.0);
                    budget -= 1;
                    if budget >= 0 {
                        if let Some(s) = &self.sound {
                            s.play(&s.cracks[pick], (0.25 + force / 9000.0).min(0.8) * near(p, 5.0), 0.7 + r * 0.6);
                        }
                    }
                }
                Event::Impact(p, push) => {
                    let k = (push / 900.0).min(1.0);
                    self.spray(p, 2 + (k * 12.0) as usize, 1.2 + k, 0.10 + 0.12 * k, [0.93, 0.84, 0.75], true);
                    self.shake += k * 0.5 * near(p, 5.0);
                    budget -= 2;
                    if budget >= 0 {
                        if let Some(s) = &self.sound {
                            s.play(&s.thuds[pick], (0.12 + k) * near(p, 7.0), 1.25 - k * 0.5 + r * 0.2);
                        }
                    }
                }
                Event::Fall(p, mass) => {
                    let k = (mass / 4000.0).min(1.0);
                    self.spray(p, 6 + (k * 40.0) as usize, 1.6, 0.16, [0.93, 0.84, 0.75], true);
                    self.shake += k * 0.6 * near(p, 6.0);
                    if let Some(s) = &self.sound {
                        s.play(&s.creaks[pick], (0.3 + k) * near(p, 7.0), 0.55 + r * 0.2);
                    }
                }
            }
        }
        self.shake = self.shake.min(1.0);
        // Strain warns the player: groans, and soil trickling from the tunnel roof.
        let strain = self.sim.strain;
        if strain > 0.35 && self.sim.intact() > 60 {
            self.next_creak -= DT;
            if self.next_creak <= 0.0 {
                let r = self.rnd();
                self.next_creak = 0.25 + (1.05 - strain) * (1.5 + 3.0 * r);
                self.shake += strain * strain * 0.10;
                if let Some(s) = &self.sound {
                    s.play(&s.creaks[(r * 3.99) as usize], 0.15 + strain * 0.55, 0.65 + r * 0.5);
                }
            }
            self.drip -= DT * strain;
            if self.drip <= 0.0 && self.sim.burrowed {
                self.drip = 0.09;
                let p = me + Vec3::new(self.rnd() - 0.5, 0.25, self.rnd() - 0.5) * 1.6;
                self.spray(p, 1, 0.1, 0.035, [0.62, 0.40, 0.25], false);
            }
        }
        if self.sim.ruined >= 0.7 && self.won == 0.0 {
            self.won = 0.001;
        }
        if self.won > 0.0 {
            let before = self.won;
            self.won += DT;
            if before < 2.0 && self.won >= 2.0 {
                show("win", true);
                if let Some(s) = &self.sound {
                    s.play(&s.fanfare, 0.5, 1.0);
                }
            }
        }
        self.bits.retain_mut(|b| {
            b.life -= DT;
            if b.puff {
                b.vel *= 0.965;
                b.vel.y += 0.25 * DT;
            } else {
                b.vel.y -= 9.0 * DT;
            }
            b.pos += b.vel * DT;
            b.life > 0.0
        });
    }

    fn upload_nodes(&mut self, eye: Vec3, turn: Quat) {
        let n = self.sim.house.pieces.len();
        let mut put = |i: usize, p: Vec3, s: f32, q: Quat, c: Vec3| {
            self.node_data[i * 12..i * 12 + 12].copy_from_slice(&[p.x, p.y, p.z, s, q.x, q.y, q.z, q.w, c.x, c.y, c.z, 0.0]);
        };
        put(0, Vec3::ZERO, 1.0, Quat::IDENTITY, Vec3::ZERO);
        for i in 0..n {
            let p = self.sim.placed(i);
            put(i + 1, p.pos, 1.0 - 0.055 * p.crack, p.rot, self.sim.house.pieces[i].center);
        }
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let ph = self.swing + k as f32 * std::f32::consts::PI;
            let reach = Vec3::new(side * 0.25 - side * 0.09 * ph.cos(), -0.215 + 0.055 * ph.sin(), -0.42 - 0.10 * ph.cos());
            let q = turn * Quat::from_rotation_y(side * 0.25) * Quat::from_rotation_x(0.25 + 0.35 * ph.sin()) * Quat::from_rotation_z(-side * 0.35);
            put(n + 1 + k, eye + turn * reach, 1.0, q, Vec3::ZERO);
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.nodes));
            let rows = (self.node_data.len() / 4 / TEX_W) as i32;
            self.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, TEX_W as i32, rows, glow::RGBA, glow::FLOAT, glow::PixelUnpackData::Slice(Some(raw(&self.node_data))));
        }
    }

    fn frame(&mut self, now: f64, keys: &mut Keys) {
        let ms = if self.last == 0.0 { 16.0 } else { (now - self.last) as f32 };
        if self.last == 0.0 {
            self.loaded = now as f32 / 1000.0;
        }
        self.last = now;
        self.view = (keys.yaw, keys.pitch);
        if ms < 400.0 {
            self.smooth += (ms - self.smooth) * 0.05;
        }
        // One look for everyone: a slow PC gets fewer pixels, never a settings menu.
        if self.smooth > 19.5 && self.scale > 0.5 {
            self.scale = (self.scale - 0.08).max(0.5);
            self.smooth = 16.0;
        } else if self.smooth < 14.0 && self.scale < 1.0 {
            self.scale += 0.002;
        }
        if keys.restart || keys.test {
            self.test = keys.test.then(Vec::new);
            keys.test = false;
            keys.restart = false;
            show("bench", self.test.is_some());
            self.sim = Sim::new();
            self.fresh = true;
            self.bits.clear();
            self.won = 0.0;
            show("win", false);
            (keys.yaw, keys.pitch) = (0.0, 0.0);
            if self.test.is_some() {
                keys.started = true;
                show("menu", false);
                text("bench", "Speed test running, hands off for 16 seconds");
                self.sim.pos = Vec3::new(-6.2, 0.5, 7.4);
                (self.scale, self.smooth) = (1.0, 16.0);
            }
        }
        if let Some(t) = &self.test {
            // The same dig every time: two sides of the shed, a bit per frame.
            (keys.yaw, keys.pitch) = (0.72, 0.0);
            let k = self.sim.time / 4.0;
            if k < 1.0 {
                let (a, b) = if k < 0.5 { (-2.6 + k * 10.4, 2.0) } else { (-2.5, 2.0 - (k - 0.5) * 8.0) };
                self.sim.dig(Vec3::new(a, -0.95, b), 1.0, 0.5);
            }
            if self.sim.time > 16.0 || t.iter().map(|x| x.0).sum::<f32>() > 40_000.0 {
                let mut all: Vec<f32> = t.iter().map(|x| x.0).collect();
                all.sort_by(f32::total_cmp);
                let mut own: Vec<f32> = t.iter().map(|x| x.1).collect();
                own.sort_by(f32::total_cmp);
                let at = |v: &[f32], q: f32| v[((v.len() - 1) as f32 * q) as usize];
                let avg = all.iter().sum::<f32>() / all.len() as f32;
                let gpu = unsafe {
                    let info = self.gl.supported_extensions().contains("WEBGL_debug_renderer_info");
                    self.gl.get_parameter_string(if info { 0x9246 } else { glow::RENDERER })
                };
                let line = format!(
                    "Speed test: average {:.0} FPS, slowest 1% {:.0} FPS, worst frame {:.0} ms. Game code: typical {:.1} ms, worst {:.1} ms. {}x{} at {:.0}% resolution. {} loose pieces. {}",
                    1000.0 / avg, 1000.0 / at(&all, 0.99), at(&all, 1.0), at(&own, 0.5), at(&own, 1.0),
                    self.canvas.width(), self.canvas.height(), self.scale * 100.0, self.sim.bodies(), gpu
                );
                text("bench", &line);
                web_sys::console::log_1(&line.into());
                self.test = None;
            }
        }
        let axis = |a: &str, b: &str, c: &str, d: &str| {
            (keys.held.contains(a) || keys.held.contains(b)) as i32 as f32 - (keys.held.contains(c) || keys.held.contains(d)) as i32 as f32
        };
        let input = Input {
            forward: axis("KeyW", "ArrowUp", "KeyS", "ArrowDown"),
            right: axis("KeyD", "ArrowRight", "KeyA", "ArrowLeft"),
            up: keys.held.contains("Space"),
            dig: keys.dig || keys.held.contains("KeyE"),
            yaw: keys.yaw,
            pitch: keys.pitch,
        };
        self.debt = (self.debt + ms.min(100.0) / 1000.0).min(0.05);
        let clock = web_sys::window().unwrap().performance().unwrap();
        let t0 = clock.now();
        let mut steps = 0;
        while self.debt >= DT && !self.replay {
            self.debt -= DT;
            steps += 1;
            if keys.started {
                self.sim.step(&input);
            }
            self.react();
            self.shake *= 0.93;
            self.swing += if input.dig { 0.30 } else { 0.015 + 0.10 * input.forward.abs() };
            self.below += ((self.sim.burrowed as i32 as f32) - self.below) * 0.06;
        }
        if steps > 0 {
            self.sim_ms += ((clock.now() - t0) as f32 / steps as f32 - self.sim_ms) * 0.1;
        }
        if let Some(s) = &self.sound {
            s.muffle.frequency().set_value(12000.0 - 10300.0 * self.below);
        }
        self.draw(keys);
        if let Some(t) = &mut self.test {
            if self.sim.time > 0.5 {
                t.push((ms, (clock.now() - t0) as f32));
            }
        }
        self.hud -= ms;
        if self.hud <= 0.0 {
            self.hud = 200.0;
            text("ruin", &format!("{:.0}%", self.sim.ruined * 100.0));
            text("strain", match self.sim.strain {
                _ if self.sim.ruined > 0.7 => "rubble",
                s if self.sim.ruined > 0.05 && s < 0.9 => "falling apart",
                s if s < 0.3 => "solid",
                s if s < 0.6 => "creaking",
                s if s < 0.9 => "cracking",
                _ => "about to go",
            });
            if let Some(e) = doc().get_element_by_id("bar") {
                let _ = e.unchecked_ref::<web_sys::HtmlElement>().style().set_property("width", &format!("{:.0}%", self.sim.ruined * 100.0));
            }
            text("fps", &format!("{:.0} FPS, physics {:.1} ms, {} loose pieces, resolution {:.0}%, loaded in {:.1} s", 1000.0 / self.smooth, self.sim_ms, self.sim.bodies(), self.scale * 100.0, self.loaded));
        }
    }

    fn draw(&mut self, keys: &Keys) {
        let win = web_sys::window().unwrap();
        let (cw, ch) = (self.canvas.client_width() as f32, self.canvas.client_height() as f32);
        let dpr = win.device_pixel_ratio() as f32;
        // Never shade more than about a 1080p frame.
        let cap = (2_100_000.0 / (cw * ch * dpr * dpr).max(1.0)).sqrt().min(1.0);
        let k = dpr * cap * self.scale;
        let (w, h) = ((cw * k).max(1.0) as i32, (ch * k).max(1.0) as i32);
        if self.canvas.width() != w as u32 || self.canvas.height() != h as u32 {
            self.canvas.set_width(w as u32);
            self.canvas.set_height(h as u32);
        }
        let t = self.sim.time * 38.0;
        let j = self.shake * self.shake * 0.12 + self.shake * 0.02;
        let yaw = keys.yaw + (t * 1.1).sin() * j;
        let pitch = keys.pitch + (t * 1.7).cos() * j;
        let eye = self.sim.eye();
        let look = Sim::look(yaw, pitch);
        let turn = Quat::from_rotation_y(-yaw) * Quat::from_rotation_x(pitch);
        let proj = Mat4::perspective_rh_gl(1.22, w as f32 / h as f32, 0.04, 90.0);
        let vp = proj * Mat4::from_quat(turn.inverse()) * Mat4::from_translation(-eye);
        let sun = Vec3::new(0.52, 0.62, 0.58).normalize();
        let sp = Mat4::orthographic_rh_gl(-13.5, 13.5, -13.5, 13.5, 1.0, 50.0) * Mat4::look_at_rh(sun * 25.0, Vec3::ZERO, Vec3::Y);
        self.upload_nodes(eye, turn);
        unsafe {
            let (mut v, mut tr) = (Vec::new(), Vec::new());
            // Soil is remeshed a few chunks at a time, so digging never stalls a frame.
            let mut left = if self.sim.time < 0.05 { usize::MAX } else { 10 };
            for c in 0..self.chunks.len() {
                if self.sim.terrain.dirty[c] && left > 0 {
                    left -= 1;
                    self.sim.terrain.dirty[c] = false;
                    self.sim.terrain.mesh_chunk(c, &mut v, &mut tr);
                    fill(&self.gl, &mut self.chunks[c], &v, &tr);
                }
            }
            // A still scene keeps its old shadows, which saves about half the drawing.
            let moved = self.fresh || left < 10 || left > 10 || self.sim.moving();
            self.fresh = false;
            let gl = &self.gl;
            let mat = |p, n: &str, m: &Mat4| gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(p, n).as_ref(), false, &m.to_cols_array());
            let vec = |p, n: &str, v: Vec3| gl.uniform_3_f32(gl.get_uniform_location(p, n).as_ref(), v.x, v.y, v.z);
            let draw = |m: &Mesh| {
                if m.count > 0 {
                    gl.bind_vertex_array(Some(m.vao));
                    gl.draw_elements(glow::TRIANGLES, m.count, glow::UNSIGNED_INT, 0);
                }
            };
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.use_program(Some(self.scene));
            gl.uniform_1_i32(gl.get_uniform_location(self.scene, "nodes").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(self.scene, "shadow").as_ref(), 1);

            gl.active_texture(glow::TEXTURE1);
            let depth_tex = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_fb));
            gl.viewport(0, 0, SHADOW, SHADOW);
            mat(self.scene, "view_proj", &sp);
            mat(self.scene, "sun_proj", &sp);
            if moved {
                gl.clear(glow::DEPTH_BUFFER_BIT);
                self.chunks.iter().for_each(&draw);
                draw(&self.house);
                draw(&self.decor);
            }
            gl.bind_texture(glow::TEXTURE_2D, depth_tex);

            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, w, h);
            gl.clear(glow::DEPTH_BUFFER_BIT | glow::COLOR_BUFFER_BIT);
            mat(self.scene, "view_proj", &vp);
            vec(self.scene, "eye", eye);
            vec(self.scene, "look", look);
            vec(self.scene, "sun", sun);
            gl.uniform_1_f32(gl.get_uniform_location(self.scene, "below").as_ref(), self.below);
            draw(&self.paws);
            draw(&self.house);
            self.chunks.iter().for_each(&draw);
            draw(&self.decor);

            let bits: Vec<f32> = self.bits.iter().flat_map(|b| {
                let u = b.life / b.span;
                let s = if b.puff { b.size * (1.6 - u) * (u * 3.0).min(1.0) } else { b.size * u.sqrt() };
                [b.pos.x, b.pos.y, b.pos.z, s, b.color[0], b.color[1], b.color[2], 1.0 - 0.45 * self.below]
            }).collect();
            if !bits.is_empty() {
                gl.use_program(Some(self.bit));
                mat(self.bit, "view_proj", &vp);
                gl.bind_vertex_array(Some(self.bit_vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.bit_vb));
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, raw(&bits));
                gl.draw_arrays_instanced(glow::TRIANGLES, 0, 36, self.bits.len() as i32);
            }
            // The sky fills only what is still empty.
            gl.use_program(Some(self.sky));
            mat(self.sky, "inv", &(proj * Mat4::from_quat(turn.inverse())).inverse());
            vec(self.sky, "sun", sun);
            gl.depth_func(glow::LEQUAL);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_func(glow::LESS);
        }
    }
}

thread_local! {
    static GAME: RefCell<Option<(Game, Keys)>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Game, &mut Keys) -> R) -> Option<R> {
    GAME.with(|g| g.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(|(a, b)| f(a, b))))
}

fn listen<E: JsCast + 'static>(on: &web_sys::EventTarget, name: &str, mut f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| f(e.unchecked_into()));
    let _ = on.add_event_listener_with_callback(name, c.as_ref().unchecked_ref());
    c.forget();
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|p| web_sys::console::error_1(&p.to_string().into())));
    let game = match Game::new() {
        Ok(g) => g,
        Err(e) => {
            text("status", &format!("The game can't start: {e}"));
            return;
        }
    };
    let keys = Keys { held: Default::default(), dig: false, yaw: 0.0, pitch: 0.0, drag: false, started: false, restart: false, test: false };
    let canvas = game.canvas.clone();
    GAME.with(|g| *g.borrow_mut() = Some((game, keys)));
    let win = web_sys::window().unwrap();
    text("status", "Click to start");
    show("menu", true);

    let locked = || doc().pointer_lock_element().is_some();
    let c = canvas.clone();
    let begin = move |e: web_sys::MouseEvent| {
        e.prevent_default();
        show("menu", false);
        let _ = c.focus();
        if !locked() {
            c.request_pointer_lock();
        }
        with(|g, k| {
            if g.sound.is_none() {
                g.sound = Sound::new().ok();
            }
            if let Some(s) = &g.sound {
                let _ = s.ctx.resume();
            }
            k.drag = true;
            // The first click only starts the game.
            k.dig = k.started && e.button() == 0;
            k.started = true;
        });
    };
    listen(&doc().get_element_by_id("menu").unwrap(), "mousedown", begin.clone());
    listen(&canvas, "mousedown", begin);
    listen(&win, "mouseup", |_: web_sys::Event| {
        with(|_, k| (k.dig, k.drag) = (false, false));
    });
    listen(&win, "contextmenu", |e: web_sys::Event| e.prevent_default());
    listen(&win, "blur", |_: web_sys::Event| {
        with(|_, k| {
            k.held.clear();
            k.dig = false;
        });
    });
    listen(&win, "mousemove", move |e: web_sys::MouseEvent| {
        with(|_, k| {
            // Where the page may not capture the mouse, dragging looks around.
            if k.started && (locked() || k.drag) {
                k.yaw += (e.movement_x() as f32).clamp(-200.0, 200.0) * 0.0023;
                k.pitch = (k.pitch - (e.movement_y() as f32).clamp(-200.0, 200.0) * 0.0023).clamp(-1.5, 1.5);
            }
        });
    });
    listen(&win, "keydown", |e: web_sys::KeyboardEvent| {
        let code = e.code();
        if code == "Space" || code.starts_with("Arrow") {
            e.prevent_default();
        }
        with(|_, k| {
            if code == "KeyR" && !e.repeat() && !e.ctrl_key() && !e.meta_key() {
                k.restart = true;
            }
            if code == "KeyB" && !e.repeat() {
                k.test = true;
            }
            k.held.insert(code);
        });
    });
    listen(&win, "keyup", |e: web_sys::KeyboardEvent| {
        with(|_, k| k.held.remove(&e.code()));
    });

    let tick: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let again = tick.clone();
    *tick.borrow_mut() = Some(Closure::new(move |now: f64| {
        with(|g, k| g.frame(now, k));
        let _ = web_sys::window().unwrap().request_animation_frame(again.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }));
    let _ = win.request_animation_frame(tick.borrow().as_ref().unwrap().as_ref().unchecked_ref());
}

/// Test hooks: run the simulation without waiting for real time, and place the camera.
#[wasm_bindgen]
pub fn test_run(seconds: f32) -> String {
    with(|g, k| {
        k.started = true;
        g.replay = true;
        let clock = web_sys::window().unwrap().performance().unwrap();
        let input = Input { yaw: k.yaw, pitch: k.pitch, dig: k.dig, forward: k.held.contains("KeyW") as i32 as f32, ..Default::default() };
        let (mut worst, mut sum, n) = (0.0f64, 0.0, (seconds / DT) as usize);
        for _ in 0..n {
            let t = clock.now();
            g.sim.step(&input);
            let ms = clock.now() - t;
            (worst, sum) = (worst.max(ms), sum + ms);
            g.react();
            g.shake *= 0.93;
            g.below += ((g.sim.burrowed as i32 as f32) - g.below) * 0.06;
        }
        format!("strain {:.2} ruined {:.2} loose {} step avg {:.2} ms worst {:.1} ms pos {:.1}", g.sim.strain, g.sim.ruined, g.sim.bodies(), sum / n as f64, worst, g.sim.pos)
    })
    .unwrap_or_default()
}

#[wasm_bindgen]
pub fn test_look(yaw: f32, pitch: f32, forward: bool, dig: bool) {
    with(|_, k| {
        (k.yaw, k.pitch, k.dig) = (yaw, pitch, dig);
        if forward { k.held.insert("KeyW".into()); } else { k.held.remove("KeyW"); }
    });
}

#[wasm_bindgen]
pub fn test_place(x: f32, y: f32, z: f32) {
    with(|g, _| {
        g.sim.pos = Vec3::new(x, y, z);
        g.sim.vel = Vec3::ZERO;
    });
}

#[wasm_bindgen]
pub fn test_trench(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) {
    with(|g, _| {
        for i in 0..=40 {
            let t = i as f32 / 40.0;
            for _ in 0..3 {
                g.sim.dig(Vec3::new(x0 + (x1 - x0) * t, y, z0 + (z1 - z0) * t), 0.7, 1.0);
            }
        }
    });
}
