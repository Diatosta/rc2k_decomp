//! The maths functions with the same bits on every machine: the `libm` crate's (musl's), not the
//! platform's, so that a road built on one machine is the road built on any other.

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// The sine and the cosine.
pub fn sin_cos(x: f64) -> (f64, f64) {
    libm::sincos(x)
}

/// The angle of (`x`, `y`).
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

pub fn powf(x: f32, y: f32) -> f32 {
    libm::powf(x, y)
}
