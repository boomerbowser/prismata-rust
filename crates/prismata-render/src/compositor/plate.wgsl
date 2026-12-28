// One plate, in one pass: its glass, its paint, its light, its rim and its shadows.
// Colours are encoded sRGB and are blended as they are (B-6). Nothing here is a value of
// the design: they are all in `op`, which `uniforms.rs` writes. What is written here is
// arithmetic, from S-04 (docs/spikes/S-04-materials.md).
//
//  0 rectangle            1 radius, feather, shaded, fills    2 clip rectangle
//  3 clip radius, is clipped, shadows, grain             4 rim colour
//  5 rim width, is glass, saturation, brightness         6 bend
//  7 picture size, scale, the grain's side               8 what is drawn
//  9 where the blurred picture lies                     10 the plain middle
// 11 the picture of the outer shadows: what of each half side it leaves out, its middle
// 12.. fills, ten each
// 62.. shadows, two each
struct Op { v: array<vec4f, 96> }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var blurred: texture_2d<f32>;
@group(0) @binding(2) var grain: texture_2d<f32>;
@group(0) @binding(3) var smooth_: sampler;
@group(0) @binding(4) var tiled: sampler;
@group(0) @binding(5) var shades: texture_2d<f32>;

const FILLS = 12u;
const SHADOWS = 62u;

struct Out { @builtin(position) at: vec4f, @location(0) p: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let quad = op.v[8]; let canvas = op.v[7].xy;
  let c = vec2f(f32(i & 1u), f32(i >> 1u));
  let p = quad.xy + c * quad.zw;
  return Out(vec4f(p.x / canvas.x * 2.0 - 1.0, 1.0 - p.y / canvas.y * 2.0, 0.0, 1.0), p);
}

// The ring between the shape's reach and its plain middle (op.v[10]), as one strip.
@vertex fn vs_ring(@builtin(vertex_index) i: u32) -> Out {
  let quad = op.v[8]; let middle = op.v[10]; let canvas = op.v[7].xy;
  let turn = (i / 2u) % 4u;
  let c = vec2f(select(0.0, 1.0, turn == 1u || turn == 2u), select(0.0, 1.0, turn >= 2u));
  let p = select(quad.xy + c * quad.zw, middle.xy + c * middle.zw, (i & 1u) == 1u);
  return Out(vec4f(p.x / canvas.x * 2.0 - 1.0, 1.0 - p.y / canvas.y * 2.0, 0.0, 1.0), p);
}
@vertex fn vs_middle(@builtin(vertex_index) i: u32) -> Out {
  let quad = op.v[10]; let canvas = op.v[7].xy;
  let p = quad.xy + vec2f(f32(i & 1u), f32(i >> 1u)) * quad.zw;
  return Out(vec4f(p.x / canvas.x * 2.0 - 1.0, 1.0 - p.y / canvas.y * 2.0, 0.0, 1.0), p);
}

fn erf_(x: f32) -> f32 {
  let a = abs(x); let t = 1.0 / (1.0 + 0.3275911 * a);
  let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-a * a);
  return select(y, -y, x < 0.0);
}
fn sdf(p: vec2f, h: vec2f, r: f32) -> f32 {
  let q = abs(p) - (h - r);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}
fn cover(p: vec2f, h: vec2f, r: f32) -> f32 { return clamp(0.5 - sdf(p, h, r) * op.v[7].z, 0.0, 1.0); }

// Coverage of a rounded rectangle after a Gaussian of `s`: exact spans across,
// integrated down the rows within three sigma. The straight middle has a closed form.
fn soft(p: vec2f, h: vec2f, r0: f32, s: f32) -> f32 {
  if (h.x <= 0.0 || h.y <= 0.0) { return 0.0; }
  if (s < 0.02) { return cover(p, h, r0); }
  let r = clamp(r0, 0.0, min(h.x, h.y));
  let k = 0.70710678 / s;
  let far = 3.2 * s;
  let d0 = sdf(p, h, r);
  if (d0 > far) { return 0.0; }
  // whole rows and columns of the Gaussian are inside the shape
  if (d0 < -far) { return 1.0; }
  // away from the corners the shape is a slab in one direction
  if (r < 0.01 || abs(p.x) + far < h.x - r || abs(p.y) + far < h.y - r) {
    let x = 0.5 * (erf_((p.x + h.x) * k) - erf_((p.x - h.x) * k));
    let y = 0.5 * (erf_((p.y + h.y) * k) - erf_((p.y - h.y) * k));
    return x * y;
  }
  let lo = max(-h.y, p.y - far); let hi = min(h.y, p.y + far);
  if (hi <= lo) { return 0.0; }
  let n = 24; let d = (hi - lo) / f32(n);
  var sum = 0.0;
  for (var i = 0; i < n; i++) {
    let y = lo + (f32(i) + 0.5) * d;
    let e = max(0.0, abs(y) - (h.y - r));
    let span = h.x - r + sqrt(max(0.0, r * r - e * e));
    // the row's own Gaussian weight, integrated and not sampled
    let w = 0.5 * (erf_((y + 0.5 * d - p.y) * k) - erf_((y - 0.5 * d - p.y) * k));
    sum += w * 0.5 * (erf_((p.x + span) * k) - erf_((p.x - span) * k));
  }
  return sum;
}
fn phi(x: f32) -> f32 { return 0.5 + 0.5 * erf_(x * 0.70710678); }
// The chance that two normals with correlation `rho` are below `a` and `b` (Drezner and
// Wesolowsky's integral, five Gauss points).
fn both(a: f32, b: f32, rho: f32) -> f32 {
  let top = asin(rho); var sum = 0.0;
  var x = array<f32, 5>(0.04691008, 0.23076534, 0.5, 0.76923466, 0.95308992);
  var w = array<f32, 5>(0.11846344, 0.23931434, 0.28444444, 0.23931434, 0.11846344);
  for (var i = 0; i < 5; i++) { let s = sin(top * x[i]); sum += w[i] * exp((a * b * s - 0.5 * (a * a + b * b)) / (1.0 - s * s)); }
  return clamp(phi(a) * phi(b) + sum * top / 6.28318531, 0.0, 1.0);
}
fn inv_norm(v: f32) -> f32 {
  let p = clamp(v, 1e-5, 0.99999); let q = min(p, 1.0 - p); let t = sqrt(-2.0 * log(q));
  let x = t - ((0.010328 * t + 0.802853) * t + 2.515517) / (((0.001308 * t + 0.189269) * t + 1.432788) * t + 1.0);
  return select(x, -x, p < 0.5);
}
// The record's bend: toward the centre, strongest at the rim, zero past the band.
fn bend(c: vec2f, h: vec2f, r: f32) -> vec2f {
  let b = op.v[6];
  if (b.x == 0.0) { return vec2f(0.0); }
  let raw = -sdf(c, h, r);
  if (raw <= 0.0 || raw > b.y + 3.0 * b.w + 1.0) { return vec2f(0.0); }
  let depth = max(-1.5, b.w * inv_norm(soft(c, h, r, b.w)));
  if (depth >= b.y) { return vec2f(0.0); }
  let dir = -c / (2.0 * h); let len = length(dir);
  if (len < 1e-6) { return vec2f(0.0); }
  return b.x * pow(1.0 - depth / b.y, b.z) * dir / len;
}
fn tone(c: vec3f, sat: f32, bri: f32) -> vec3f {
  let l = dot(c, vec3f(0.299, 0.587, 0.114));
  return clamp(mix(vec3f(l), c, sat) + (bri - 1.0) * 0.5, vec3f(0.0), vec3f(1.0));
}
fn over(a: vec4f, c: vec4f) -> vec4f { return vec4f(c.rgb * c.a, c.a) + a * (1.0 - c.a); }

fn stop_at(f: u32, i: u32) -> f32 { return op.v[f + 8u + i / 4u][i % 4u]; }
fn fill(f: u32, u: vec2f, size: vec2f) -> vec4f {
  let head = op.v[f]; let kind = head.x;
  if (kind == 0.0) { return op.v[f + 2u]; }
  let line = op.v[f + 1u]; var t = 0.0;
  let a = line.xy * size; let z = line.zw * size; let d = z - a; let q = u * size - a;
  if (kind == 1.0) { t = dot(q, d) / dot(d, d); }
  else {
    let len = length(d); let e = d / len; let n = vec2f(-e.y, e.x);
    t = length(vec2f(dot(q, e), dot(q, n) / head.z)) / len;
  }
  let n = u32(head.y);
  if (t <= stop_at(f, 0u)) { return op.v[f + 2u]; }
  for (var i = 1u; i < n; i++) {
    let s1 = stop_at(f, i);
    if (t <= s1) { let s0 = stop_at(f, i - 1u); return mix(op.v[f + 1u + i], op.v[f + 2u + i], (t - s0) / max(1e-6, s1 - s0)); }
  }
  return op.v[f + 1u + n];
}

// The blurred picture. It has a pixel more than the pane on every side, so nothing of
// another pane, which may have had the same texture, is ever read.
fn behind(p: vec2f) -> vec4f {
  let g = op.v[9];
  return textureSampleLevel(blurred, smooth_, (p - g.xy) / g.zw, 0.0);
}
fn grained(body: vec4f, p: vec2f) -> vec4f {
  let much = op.v[3].w;
  if (much <= 0.0) { return body; }
  let g = textureSampleLevel(grain, tiled, p / op.v[7].w, 0.0);
  return over(body, vec4f(g.rgb, g.a * much));
}

// How much of an outer shadow there is. A feathered shape is blurred with its shadow,
// which was first cut out from under it.
fn thrown(i: u32, c: vec2f, h: vec2f, r: f32, f: f32, edge: f32) -> f32 {
  let s = op.v[SHADOWS + i * 2u];
  let sigma = s.z - 0.001; let wide = sqrt(sigma * sigma + f * f);
  let k = soft(c - s.xy, h + s.w, r + s.w, wide);
  if (f <= 0.0) { return k; }
  return clamp(both(inv_norm(k), -inv_norm(edge), -f / wide) / max(1.0 - edge, 1e-3), 0.0, 1.0);
}
// The same of the first four, from the picture of them. The straight part of a side is the
// same all along.
fn shaded(c: vec2f) -> vec4f {
  let lies = op.v[11];
  let q = sign(c) * max(abs(c) - lies.xy, vec2f(0.0));
  return textureSampleLevel(shades, smooth_, (q + lies.zw) * op.v[7].z / vec2f(textureDimensions(shades)), 0.0);
}
// What is in that picture: one shadow in each channel, without its colour.
@fragment fn fs_shade(in: Out) -> @location(0) vec4f {
  let rect = op.v[0]; let a = op.v[1];
  let h = rect.zw * 0.5; let c = in.p - rect.xy - h; let edge = soft(c, h, a.x, a.y);
  // Written out: Direct3D's older compiler gives up on a loop that writes to channel `i`.
  let n = u32(op.v[3].z); var all = vec4f(0.0);
  if (n > 0u) { all.x = thrown(0u, c, h, a.x, a.y, edge); }
  if (n > 1u) { all.y = thrown(1u, c, h, a.x, a.y, edge); }
  if (n > 2u) { all.z = thrown(2u, c, h, a.x, a.y, edge); }
  if (n > 3u) { all.w = thrown(3u, c, h, a.x, a.y, edge); }
  return all;
}

@fragment fn fs(in: Out) -> @location(0) vec4f {
  let rect = op.v[0]; let a = op.v[1]; let m = op.v[3]; let e = op.v[5]; let g = op.v[9];
  var mask = 1.0;
  if (m.y > 0.0) { let k = op.v[2]; mask = cover(in.p - k.xy - k.zw * 0.5, k.zw * 0.5, m.x); }
  let h = rect.zw * 0.5; let c = in.p - rect.xy - h; let r = a.x; let f = a.y;
  let edge = soft(c, h, r, f);
  var body = vec4f(0.0);
  if (e.y > 0.0 && edge > 0.0) {
    let at = in.p + bend(c, h, r);
    body = vec4f(tone(behind(at).rgb, e.z, e.w), 1.0);
  }
  for (var i = 0u; i < u32(a.w) && edge > 0.0; i++) { body = over(body, fill(FILLS + i * 10u, (in.p - rect.xy) / rect.zw, rect.zw)); }
  var outer = vec4f(0.0);
  var kept = vec4f(0.0); var nth = 0u;
  if (a.z > 0.0 && edge < 1.0) { kept = shaded(c); }
  for (var i = 0u; i < u32(m.z); i++) {
    let s = op.v[SHADOWS + i * 2u]; let ink = op.v[SHADOWS + 1u + i * 2u];
    let sigma = abs(s.z) - 0.001; let q = c - s.xy;
    let wide = sqrt(sigma * sigma + f * f);
    if (s.z < 0.0) {
      if (edge <= 0.0) { continue; }
      var k = 1.0 - soft(q, h - s.w, max(0.0, r - s.w), wide);
      if (f > 0.0) { k = clamp(both(inv_norm(k), inv_norm(edge), -f / wide) / max(edge, 1e-3), 0.0, 1.0); }
      body = over(body, vec4f(ink.rgb, ink.a * k));
    } else {
      if (edge >= 1.0) { continue; }
      var k = 0.0;
      if (a.z > 0.0) { k = kept[nth]; nth++; } else { k = thrown(i, c, h, r, f, edge); }
      outer = over(outer, vec4f(ink.rgb, ink.a * k));
    }
  }
  if (e.x > 0.0) { let line = clamp(cover(c, h, r) - cover(c, h - e.x, r - e.x), 0.0, 1.0); body = over(body, vec4f(op.v[4].rgb, op.v[4].a * line / max(1e-4, cover(c, h, r)))); }
  body = grained(body, in.p - rect.xy);
  // glass shows the scene and not its own shadow, so outer layers are cut out of the shape
  return (outer * (1.0 - edge) + body * edge) * mask;
}

// Deep enough inside that no edge, inner line, feather or bend reaches: glass and fills.
@fragment fn fs_middle(in: Out) -> @location(0) vec4f {
  let rect = op.v[0]; let a = op.v[1]; let m = op.v[3]; let e = op.v[5]; let g = op.v[9];
  var mask = 1.0;
  if (m.y > 0.0) { let k = op.v[2]; mask = cover(in.p - k.xy - k.zw * 0.5, k.zw * 0.5, m.x); }
  var body = vec4f(0.0);
  if (e.y > 0.0) { body = vec4f(tone(behind(in.p).rgb, e.z, e.w), 1.0); }
  for (var i = 0u; i < u32(a.w); i++) { body = over(body, fill(FILLS + i * 10u, (in.p - rect.xy) / rect.zw, rect.zw)); }
  return grained(body, in.p - rect.xy) * mask;
}
