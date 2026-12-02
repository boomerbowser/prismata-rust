//! The transcendental functions the ports call, behind one switch.
//!
//! `prismata-core` is `no_std`, where `f64::cbrt` and its kin do not exist; the
//! `libm` crate supplies them. With the `std-math` feature the standard
//! library's methods (the platform's own maths library) are used instead, so
//! that S-06 can measure both against V8 (`examples/math_bits.rs`).
//!
//! `sqrt`, `floor` and `trunc` are exact under IEEE 754 in every
//! implementation; they are here only because `no_std` has no `f64` methods.

#[cfg(feature = "std-math")]
mod backend {
    extern crate std;
    pub fn cbrt(x: f64) -> f64 {
        x.cbrt()
    }
    pub fn pow(x: f64, y: f64) -> f64 {
        x.powf(y)
    }
    pub fn exp(x: f64) -> f64 {
        x.exp()
    }
    pub fn sin(x: f64) -> f64 {
        x.sin()
    }
    pub fn cos(x: f64) -> f64 {
        x.cos()
    }
    pub fn atan2(y: f64, x: f64) -> f64 {
        y.atan2(x)
    }
    pub fn hypot(x: f64, y: f64) -> f64 {
        x.hypot(y)
    }
    pub fn floor(x: f64) -> f64 {
        x.floor()
    }
    pub fn sqrt(x: f64) -> f64 {
        x.sqrt()
    }
    pub fn trunc(x: f64) -> f64 {
        x.trunc()
    }
    pub const NAME: &str = "std (platform libm)";
}

#[cfg(all(feature = "libm", not(feature = "std-math")))]
mod backend {
    pub fn cbrt(x: f64) -> f64 {
        libm::cbrt(x)
    }
    pub fn pow(x: f64, y: f64) -> f64 {
        libm::pow(x, y)
    }
    pub fn exp(x: f64) -> f64 {
        libm::exp(x)
    }
    pub fn sin(x: f64) -> f64 {
        libm::sin(x)
    }
    pub fn cos(x: f64) -> f64 {
        libm::cos(x)
    }
    pub fn atan2(y: f64, x: f64) -> f64 {
        libm::atan2(y, x)
    }
    pub fn hypot(x: f64, y: f64) -> f64 {
        libm::hypot(x, y)
    }
    pub fn floor(x: f64) -> f64 {
        libm::floor(x)
    }
    pub fn sqrt(x: f64) -> f64 {
        libm::sqrt(x)
    }
    pub fn trunc(x: f64) -> f64 {
        libm::trunc(x)
    }
    pub const NAME: &str = "libm crate";
}

#[cfg(not(any(feature = "libm", feature = "std-math")))]
compile_error!("s06-core needs a maths backend: feature `libm` (default) or `std-math`");

/// Which backend this build uses.
pub const BACKEND: &str = backend::NAME;

/// `Math.cbrt`
#[must_use]
pub fn cbrt(x: f64) -> f64 {
    backend::cbrt(x)
}
/// `Math.pow` and `**`
#[must_use]
pub fn pow(x: f64, y: f64) -> f64 {
    backend::pow(x, y)
}
/// `Math.exp`
#[must_use]
pub fn exp(x: f64) -> f64 {
    backend::exp(x)
}
/// `Math.sin`
#[must_use]
pub fn sin(x: f64) -> f64 {
    backend::sin(x)
}
/// `Math.cos`
#[must_use]
pub fn cos(x: f64) -> f64 {
    backend::cos(x)
}
/// `Math.atan2`
#[must_use]
pub fn atan2(y: f64, x: f64) -> f64 {
    backend::atan2(y, x)
}
/// `Math.hypot` with two arguments
#[must_use]
pub fn hypot(x: f64, y: f64) -> f64 {
    backend::hypot(x, y)
}
/// `Math.floor`
#[must_use]
pub fn floor(x: f64) -> f64 {
    backend::floor(x)
}
/// `Math.trunc`
#[must_use]
pub fn trunc(x: f64) -> f64 {
    backend::trunc(x)
}
/// `Math.sqrt` (correctly rounded in every implementation)
#[must_use]
pub fn sqrt(x: f64) -> f64 {
    backend::sqrt(x)
}
