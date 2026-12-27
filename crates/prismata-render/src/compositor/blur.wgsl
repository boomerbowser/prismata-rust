// A Gaussian in three passes: a box reduction by a whole factor, then across and
// down. Reads clamp to `box`, so a pane sees its own pixels and repeats its edge.
struct Pass { box_: vec4f, dir: vec2f, sigma: f32, factor: f32, size: vec2f, count: f32, pad: f32 }
@group(0) @binding(0) var<uniform> u: Pass;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smooth_: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
fn read(p: vec2f) -> vec4f {
  return textureSampleLevel(src, smooth_, clamp(p, u.box_.xy + 0.5, u.box_.xy + u.box_.zw - 0.5) / u.size, 0.0);
}
@fragment fn reduce(@builtin(position) at: vec4f) -> @location(0) vec4f {
  // pairs of pixels with one bilinear read each; a factor of 1 is a copy
  let n = i32(max(1.0, u.factor * 0.5)); var sum = vec4f(0.0);
  // `pad` pixels more on every side repeat the edge, so that the pane's own last pixels
  // are read between two of these and not beside the last one
  let origin = u.box_.xy + (floor(at.xy) - u.pad) * u.factor;
  for (var y = 0; y < n; y++) { for (var x = 0; x < n; x++) {
    sum += read(origin + (vec2f(f32(x), f32(y)) + 0.5) * (u.factor / f32(n)));
  } }
  return sum / f32(n * n);
}
@fragment fn line(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let n = i32(u.count); var sum = read(at.xy); var w = 1.0;
  let k = -0.5 / (u.sigma * u.sigma);
  // two pixels a read, placed between them by their weights
  for (var i = 1; i <= n; i += 2) {
    let a = exp(k * f32(i * i)); let b = exp(k * f32((i + 1) * (i + 1)));
    let g = a + b; let o = f32(i) + b / g;
    sum += g * (read(at.xy + o * u.dir) + read(at.xy - o * u.dir)); w += 2.0 * g;
  }
  return sum / w;
}

// A finished picture laid over another: all of it, or a group at its opacity.
@fragment fn lay(@builtin(position) at: vec4f) -> @location(0) vec4f {
  return vec4f(textureSampleLevel(src, smooth_, at.xy / u.size, 0.0).rgb, 1.0) * u.sigma;
}

// Words and icons, pixel for pixel. Their colours are multiplied by their alpha already.
@fragment fn words(@builtin(position) at: vec4f) -> @location(0) vec4f {
  return textureSampleLevel(src, smooth_, (at.xy - u.box_.xy) / u.size, 0.0);
}
