// Port of core/assets/shaders/resin-caustics.frag and the parts of _common.glsl
// it uses (core 51e876c), line for line. Spike S-07; throwaway.
//
// The uniform block is the shader manifest's contract, in its declared order,
// u_radius included (declared since 3.1.0). WGSL's alignment rules place it.
struct Uniforms {
  u_time: f32,
  u_resolution: vec2<f32>,
  u_radius: f32,
  u_progress: f32,
  u_pressure: f32,
  u_contact: vec2<f32>,
  u_tint: vec3<f32>,
  u_intensity: f32,
}

@group(0) @binding(0) var<uniform> U: Uniforms;

var<private> g_aspect: vec2<f32> = vec2<f32>(1.0);

fn panelSpace(resolution: vec2<f32>) {
  g_aspect = resolution / max(min(resolution.x, resolution.y), 1.0);
}

fn roundedPanelSDF(uv: vec2<f32>, radius: f32) -> f32 {
  let halfSize = 0.5 * g_aspect;
  let d = abs((uv - 0.5) * g_aspect) - halfSize + radius;
  return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - radius;
}

fn edgeLens(sdf: f32, thickness: f32) -> f32 {
  let depth = clamp(-sdf / max(thickness, 0.0001), 0.0, 1.0);
  return pow(1.0 - depth, 2.6);
}

fn surface(uv: vec2<f32>, contact: vec2<f32>, time: f32, progress: f32, pressure: f32) -> f32 {
  let radius = U.u_radius;
  let sdf = roundedPanelSDF(uv, radius);
  let thickness = 0.10 + 0.10 * progress + pressure * 0.10;
  let lens = edgeLens(sdf, thickness);
  let bias = 1.0 - 0.35 * clamp(length(uv - contact), 0.0, 1.0);
  let breathe = 1.0 + 0.05 * sin(time * 1.3 + (uv.x + uv.y) * 2.0);
  return lens * bias * breathe * progress;
}

fn panelMask(uv: vec2<f32>, radius: f32, softness: f32) -> f32 {
  return 1.0 - smoothstep(-softness, softness, roundedPanelSDF(uv, radius));
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  // One triangle that covers the target.
  let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
  let y = f32(i & 2u) * 2.0 - 1.0;
  return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
  // GLSL's gl_FragCoord has its origin at the bottom left; WebGPU's at the top
  // left. Flip, so `uv` means what the GLSL means.
  let uv = vec2<f32>(frag.x, U.u_resolution.y - frag.y) / U.u_resolution;
  panelSpace(U.u_resolution);
  let e = 0.0032;

  let centre = surface(uv, U.u_contact, U.u_time, U.u_progress, U.u_pressure);
  let dx = surface(uv + vec2<f32>(e, 0.0), U.u_contact, U.u_time, U.u_progress, U.u_pressure)
         + surface(uv - vec2<f32>(e, 0.0), U.u_contact, U.u_time, U.u_progress, U.u_pressure) - 2.0 * centre;
  let dy = surface(uv + vec2<f32>(0.0, e), U.u_contact, U.u_time, U.u_progress, U.u_pressure)
         + surface(uv - vec2<f32>(0.0, e), U.u_contact, U.u_time, U.u_progress, U.u_pressure) - 2.0 * centre;
  let focus = -(dx + dy) / (e * e);

  let caustic = pow(clamp(focus * 0.18, 0.0, 1.0), 2.4);
  let drift = 0.85 + 0.15 * sin(U.u_time * 0.9 + (uv.x - uv.y) * 5.0);

  let colour = mix(U.u_tint, vec3<f32>(1.0), 0.6) * caustic * drift;
  let mask = panelMask(uv, U.u_radius, 0.02);
  let alpha = clamp(caustic * drift * U.u_progress * U.u_intensity, 0.0, 0.45) * mask;

  // Premultiplied, for the fixed-function `screen` below.
  return vec4<f32>(colour * alpha, alpha);
}

// The ground the caustics are composited over: a fixed two-colour gradient,
// standing in for whatever a Resin control sits on.
@fragment
fn ground(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
  let t = frag.x / U.u_resolution.x;
  return vec4<f32>(mix(vec3<f32>(0.20, 0.10, 0.55), vec3<f32>(0.85, 0.30, 0.65), t), 1.0);
}
