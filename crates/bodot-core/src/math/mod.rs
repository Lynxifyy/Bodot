//! Math primitives mirroring `core/math/` of Godot 4.8.
//!
//! Scalar type and constants follow the upstream default build: `real_t` is a
//! 32-bit float (`REAL_T_IS_DOUBLE` off), while `Variant` floats are 64-bit.

mod a_star;
mod expression;
mod geometry_2d;
mod geometry_3d;
mod basis;
mod color;
mod misc;
mod rng;
mod named_colors;
mod rect;
mod transform;
mod vectors;

pub use a_star::{init_astar_classes, AStar, AStarPosition};
pub use expression::{init_expression_class, Expression};
pub use geometry_2d::*;
pub use geometry_3d::*;
pub use basis::{Basis, EulerOrder, Quaternion};
pub use color::{Color, NamedColor};
pub use misc::{Aabb, Plane, Projection, ProjectionPlane};
pub use rng::{init_random_classes, RandomPcg, PCG_DEFAULT_INC_64};
pub use rect::{Rect2, Rect2i};
pub use transform::{Transform2D, Transform3D};
pub use vectors::{Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i};

/// Godot's `real_t` in a single-precision build.
#[allow(non_camel_case_types)]
pub type real = f32;

pub const CMP_EPSILON: real = 0.00001;
pub const CMP_EPSILON2: real = CMP_EPSILON * CMP_EPSILON;
pub const UNIT_EPSILON: real = 0.00001;
pub const PI: real = std::f32::consts::PI;
pub const TAU: real = std::f32::consts::TAU;

/// C++ `SIGN` macro used throughout `core/math`.
#[inline]
pub fn sign(x: real) -> real {
    if x < 0.0 {
        -1.0
    } else if x > 0.0 {
        1.0
    } else {
        0.0
    }
}

#[inline]
pub fn clamp(x: real, min: real, max: real) -> real {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

#[inline]
pub fn lerp(from: real, to: real, weight: real) -> real {
    from + (to - from) * weight
}

#[inline]
pub fn inverse_lerp(from: real, to: real, value: real) -> real {
    if (to - from).abs() < CMP_EPSILON {
        0.0
    } else {
        (value - from) / (to - from)
    }
}

#[inline]
pub fn remap(value: real, istart: real, istop: real, ostart: real, ostop: real) -> real {
    lerp(ostart, ostop, inverse_lerp(istart, istop, value))
}

#[inline]
pub fn is_equal_approx(a: real, b: real) -> bool {
    // Exact comparison first so that infinities compare equal.
    if a == b {
        return true;
    }
    let mut tolerance = CMP_EPSILON * a.abs();
    if tolerance < CMP_EPSILON {
        tolerance = CMP_EPSILON;
    }
    (a - b).abs() < tolerance
}

#[inline]
pub fn is_equal_approx_tolerance(a: real, b: real, tolerance: real) -> bool {
    (a - b).abs() < tolerance
}

#[inline]
pub fn is_zero_approx(x: real) -> bool {
    x.abs() < CMP_EPSILON
}

#[inline]
pub fn is_finite(x: real) -> bool {
    x.is_finite()
}

/// Godot `Math::snapped`: rounds `value` to the nearest multiple of `step`.
#[inline]
pub fn snapped(value: real, step: real) -> real {
    if step != 0.0 {
        ((value / step) + 0.5).floor() * step
    } else {
        0.0
    }
}

/// Godot `Math::posmod` (result has the sign of the modulus).
#[inline]
pub fn posmod(value: real, modulus: real) -> real {
    let mut v = value % modulus;
    if v < 0.0 {
        v += modulus;
    }
    v
}

#[inline]
pub fn posmod_i(value: i32, modulus: i32) -> i32 {
    let mut v = value % modulus;
    if v < 0 {
        v += modulus;
    }
    v
}

#[inline]
pub fn step_decimals(step: f64) -> i32 {
    if step == 0.0 {
        return 0;
    }
    let mut sd = 0;
    let mut s = step.abs();
    while s < 1.0 && sd < 15 {
        s *= 10.0;
        sd += 1;
    }
    sd
}

#[inline]
pub fn deg_to_rad(deg: real) -> real {
    deg * PI / 180.0
}

#[inline]
pub fn rad_to_deg(rad: real) -> real {
    rad * 180.0 / PI
}

/// Godot `Math::cubic_interpolate` (Catmull-Rom style, uniform in time).
#[inline]
pub fn cubic_interpolate(from: real, to: real, pre: real, post: real, weight: real) -> real {
    let w2 = weight * weight;
    let w3 = w2 * weight;
    0.5 * ((from * 2.0)
        + (-pre + to) * weight
        + (2.0 * pre - 5.0 * from + 4.0 * to - post) * w2
        + (-pre + 3.0 * from - 3.0 * to + post) * w3)
}

/// Godot `Math::cubic_interpolate_in_time` (Barry-Goldman).
#[inline]
pub fn cubic_interpolate_in_time(
    from: real,
    to: real,
    pre: real,
    post: real,
    weight: real,
    to_t: real,
    pre_t: real,
    post_t: real,
) -> real {
    let t = lerp(0.0, to_t, weight);
    let a1 = lerp(pre, from, if pre_t == 0.0 { 0.0 } else { (t - pre_t) / -pre_t });
    let a2 = lerp(from, to, if to_t == 0.0 { 0.5 } else { t / to_t });
    let a3 = lerp(
        to,
        post,
        if post_t - to_t == 0.0 { 1.0 } else { (t - to_t) / (post_t - to_t) },
    );
    let b1 = lerp(
        a1,
        a2,
        if to_t - pre_t == 0.0 { 0.0 } else { (t - pre_t) / (to_t - pre_t) },
    );
    let b2 = lerp(a2, a3, if post_t == 0.0 { 1.0 } else { t / post_t });
    lerp(b1, b2, if to_t == 0.0 { 0.5 } else { t / to_t })
}

#[inline]
pub fn bezier_interpolate(start: real, control_1: real, control_2: real, end: real, t: real) -> real {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let omt3 = omt2 * omt;
    let t2 = t * t;
    let t3 = t2 * t;
    start * omt3 + control_1 * omt2 * t * 3.0 + control_2 * omt * t2 * 3.0 + end * t3
}

#[inline]
pub fn bezier_derivative(start: real, control_1: real, control_2: real, end: real, t: real) -> real {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let t2 = t * t;
    3.0 * (control_1 - start) * omt2 + 6.0 * (control_2 - control_1) * omt * t + 3.0 * (end - control_2) * t2
}

#[inline]
pub fn fposmod(x: f64, y: f64) -> f64 {
    let mut v = x % y;
    if v < 0.0 {
        v += y;
    }
    v
}

/// Equivalent of `String::num_real(v, false)`: shortest representation without
/// trailing zeros, used by every `operator String()` in `core/math`.
pub(crate) fn fmt_real(v: real) -> String {
    if v == v.trunc() && v.abs() < 1.0e16 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Public wrapper used by `Variant` stringification.
pub fn fmt_num_public(v: real, decimals: i32) -> String {
    fmt_num(v, decimals)
}

/// Equivalent of `String::num(v, decimals)`: fixed decimals with trailing zeros
/// (and a bare trailing dot) removed.
pub(crate) fn fmt_num(v: real, decimals: i32) -> String {
    let s = format!("{:.*}", decimals.max(0) as usize, v);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapped_rounds_to_step() {
        assert_eq!(snapped(1.4, 1.0), 1.0);
        assert_eq!(snapped(1.6, 1.0), 2.0);
        assert_eq!(snapped(0.26, 0.25), 0.25);
        assert_eq!(snapped(5.0, 0.0), 0.0);
    }

    #[test]
    fn posmod_matches_upstream_sign() {
        assert_eq!(posmod(-1.0, 4.0), 3.0);
        assert_eq!(posmod(5.0, 4.0), 1.0);
        assert_eq!(posmod_i(-1, 4), 3);
    }

    #[test]
    fn approx_equality_uses_relative_tolerance() {
        assert!(is_equal_approx(100000.0, 100000.5));
        assert!(!is_equal_approx(1.0, 1.1));
        assert!(is_equal_approx(f32::INFINITY, f32::INFINITY));
    }

    #[test]
    fn cubic_interpolate_endpoints() {
        assert!((cubic_interpolate(1.0, 2.0, 0.0, 3.0, 0.0) - 1.0).abs() < 1e-5);
        assert!((cubic_interpolate(1.0, 2.0, 0.0, 3.0, 1.0) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn cubic_in_time_matches_upstream_example() {
        // Straight-line motion must be reproduced exactly.
        let v = cubic_interpolate_in_time(0.0, 1.0, -1.0, 2.0, 0.5, 1.0, -1.0, 2.0);
        assert!((v - 0.5).abs() < 1e-5, "got {v}");
    }

    #[test]
    fn bezier_endpoints() {
        assert!(bezier_interpolate(0.0, 1.0, 2.0, 3.0, 0.0).abs() < 1e-6);
        assert!((bezier_interpolate(0.0, 1.0, 2.0, 3.0, 1.0) - 3.0).abs() < 1e-6);
    }
}
