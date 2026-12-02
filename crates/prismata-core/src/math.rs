//! The transcendental functions the ports call.
//!
//! `prismata-core` is `no_std`, where `f64::cbrt` and its kin do not exist, so
//! every function comes from the `libm` crate: pure Rust, and so the same bits
//! on every system the library runs on. Spike S-06 measured it against V8: it
//! agrees with V8's `exp` on every sampled input and differs from its `pow`,
//! `cbrt`, `sin`, `cos`, `atan2` and `hypot` by at most 2 ulp
//! (`docs/spikes/S-06-generation.md` §3), which is the tolerance the
//! conformance vectors are held to.

/// `Math.cbrt`
#[must_use]
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}
/// `Math.pow` and `**`
#[must_use]
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}
/// `Math.exp`
#[must_use]
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}
/// `Math.sin`
#[must_use]
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}
/// `Math.cos`
#[must_use]
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}
/// `Math.atan2`
#[must_use]
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
/// `Math.hypot` with two arguments
#[must_use]
pub fn hypot(x: f64, y: f64) -> f64 {
    libm::hypot(x, y)
}
/// `Math.sqrt` (correctly rounded everywhere)
#[must_use]
pub fn sqrt(x: f64) -> f64 {
    libm::sqrt(x)
}
/// `Math.floor`
#[must_use]
pub fn floor(x: f64) -> f64 {
    libm::floor(x)
}
/// `Math.trunc`
#[must_use]
pub fn trunc(x: f64) -> f64 {
    libm::trunc(x)
}
