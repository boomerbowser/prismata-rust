// lint-tokens: ported-constants
//! The sums of `plate.wgsl`: Gaussians, and what is made of them. Their numbers are
//! mathematics, and none is of the design.
#![allow(
    clippy::many_single_char_names,
    clippy::manual_midpoint,
    reason = "it has the names and the terms of the shader, to be read beside it"
)]

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// Error function, to 1.5 parts in ten million.
pub(super) fn erf(x: f32) -> f32 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let y =
        ((((1.061_405_4 * t - 1.453_152) * t) + 1.421_413_8) * t - 0.284_496_72) * t + 0.254_829_6;
    let y = 1.0 - y * t * (-a * a).exp();
    if x < 0.0 { -y } else { y }
}

/// How long a line is. `hypot` guards against numbers that no picture has, and takes ten
/// times as long.
#[allow(clippy::imprecise_flops, reason = "as above")]
pub(super) fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

pub(super) fn phi(x: f32) -> f32 {
    0.5 + 0.5 * erf(x * FRAC_1_SQRT_2)
}

pub(super) fn inverse_normal(v: f32) -> f32 {
    let p = v.clamp(1e-5, 0.999_99);
    let t = (-2.0 * p.min(1.0 - p).ln()).sqrt();
    let above = (0.010_328 * t + 0.802_853) * t + 2.515_517;
    let below = ((0.001_308 * t + 0.189_269) * t + 1.432_788) * t + 1.0;
    let x = t - above / below;
    if p < 0.5 { -x } else { x }
}

/// The chance that two normals with correlation `rho` are below `a` and `b`.
pub(super) fn both(a: f32, b: f32, rho: f32) -> f32 {
    const AT: [(f32, f32); 5] = [
        (0.046_910_08, 0.118_463_44),
        (0.230_765_34, 0.239_314_34),
        (0.5, 0.284_444_44),
        (0.769_234_66, 0.239_314_34),
        (0.953_089_9, 0.118_463_44),
    ];
    let top = rho.asin();
    let sum: f32 = AT
        .iter()
        .map(|(x, weight)| {
            let s = (top * x).sin();
            weight * ((a * b * s - 0.5 * (a * a + b * b)) / (1.0 - s * s)).exp()
        })
        .sum();
    (phi(a) * phi(b) + sum * top / TAU).clamp(0.0, 1.0)
}
