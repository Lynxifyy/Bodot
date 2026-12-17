//! `Vector2`, `Vector2i`, `Vector3`, `Vector3i`, `Vector4`, `Vector4i`
//! mirroring `core/math/vector*.h`.

use super::{
    clamp, fmt_real, is_equal_approx, is_zero_approx, lerp, posmod, real, sign, snapped,
    CMP_EPSILON, UNIT_EPSILON,
};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign};

macro_rules! impl_common_f {
    ($t:ty) => {
        impl Add for $t {
            type Output = $t;
            fn add(self, o: $t) -> $t {
                <$t>::new(self.x + o.x, self.y + o.y)
            }
        }
        impl Sub for $t {
            type Output = $t;
            fn sub(self, o: $t) -> $t {
                <$t>::new(self.x - o.x, self.y - o.y)
            }
        }
        impl Mul<real> for $t {
            type Output = $t;
            fn mul(self, s: real) -> $t {
                <$t>::new(self.x * s, self.y * s)
            }
        }
        impl Mul<$t> for $t {
            type Output = $t;
            fn mul(self, o: $t) -> $t {
                <$t>::new(self.x * o.x, self.y * o.y)
            }
        }
        impl Div<real> for $t {
            type Output = $t;
            fn div(self, s: real) -> $t {
                <$t>::new(self.x / s, self.y / s)
            }
        }
        impl Div<$t> for $t {
            type Output = $t;
            fn div(self, o: $t) -> $t {
                <$t>::new(self.x / o.x, self.y / o.y)
            }
        }
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t {
                <$t>::new(-self.x, -self.y)
            }
        }
        impl AddAssign for $t {
            fn add_assign(&mut self, o: $t) {
                self.x += o.x;
                self.y += o.y;
            }
        }
        impl SubAssign for $t {
            fn sub_assign(&mut self, o: $t) {
                self.x -= o.x;
                self.y -= o.y;
            }
        }
        impl MulAssign<real> for $t {
            fn mul_assign(&mut self, s: real) {
                self.x *= s;
                self.y *= s;
            }
        }
        impl MulAssign<$t> for $t {
            fn mul_assign(&mut self, o: $t) {
                self.x *= o.x;
                self.y *= o.y;
            }
        }
        impl DivAssign<real> for $t {
            fn div_assign(&mut self, s: real) {
                self.x /= s;
                self.y /= s;
            }
        }
        impl Index<usize> for $t {
            type Output = real;
            fn index(&self, i: usize) -> &real {
                match i {
                    0 => &self.x,
                    1 => &self.y,
                    _ => panic!("Vector2 index out of range: {i}"),
                }
            }
        }
        impl IndexMut<usize> for $t {
            fn index_mut(&mut self, i: usize) -> &mut real {
                match i {
                    0 => &mut self.x,
                    1 => &mut self.y,
                    _ => panic!("Vector2 index out of range: {i}"),
                }
            }
        }
        impl Hash for $t {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.x.to_bits().hash(state);
                self.y.to_bits().hash(state);
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "({}, {})", fmt_real(self.x), fmt_real(self.y))
            }
        }
    };
}

macro_rules! impl_common_i {
    ($t:ty) => {
        impl Add for $t {
            type Output = $t;
            fn add(self, o: $t) -> $t {
                <$t>::new(self.x + o.x, self.y + o.y)
            }
        }
        impl Sub for $t {
            type Output = $t;
            fn sub(self, o: $t) -> $t {
                <$t>::new(self.x - o.x, self.y - o.y)
            }
        }
        impl Mul<i32> for $t {
            type Output = $t;
            fn mul(self, s: i32) -> $t {
                <$t>::new(self.x * s, self.y * s)
            }
        }
        impl Mul<$t> for $t {
            type Output = $t;
            fn mul(self, o: $t) -> $t {
                <$t>::new(self.x * o.x, self.y * o.y)
            }
        }
        impl Div<i32> for $t {
            type Output = $t;
            fn div(self, s: i32) -> $t {
                <$t>::new(self.x / s, self.y / s)
            }
        }
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t {
                <$t>::new(-self.x, -self.y)
            }
        }
        impl AddAssign for $t {
            fn add_assign(&mut self, o: $t) {
                self.x += o.x;
                self.y += o.y;
            }
        }
        impl SubAssign for $t {
            fn sub_assign(&mut self, o: $t) {
                self.x -= o.x;
                self.y -= o.y;
            }
        }
        impl MulAssign<i32> for $t {
            fn mul_assign(&mut self, s: i32) {
                self.x *= s;
                self.y *= s;
            }
        }
        impl MulAssign<$t> for $t {
            fn mul_assign(&mut self, o: $t) {
                self.x *= o.x;
                self.y *= o.y;
            }
        }
        impl Div<$t> for $t {
            type Output = $t;
            fn div(self, o: $t) -> $t {
                <$t>::new(self.x / o.x, self.y / o.y)
            }
        }
        impl Index<usize> for $t {
            type Output = i32;
            fn index(&self, i: usize) -> &i32 {
                match i {
                    0 => &self.x,
                    1 => &self.y,
                    _ => panic!("Vector2i index out of range: {i}"),
                }
            }
        }
        impl IndexMut<usize> for $t {
            fn index_mut(&mut self, i: usize) -> &mut i32 {
                match i {
                    0 => &mut self.x,
                    1 => &mut self.y,
                    _ => panic!("Vector2i index out of range: {i}"),
                }
            }
        }
        impl Hash for $t {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.x.hash(state);
                self.y.hash(state);
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "({}, {})", self.x, self.y)
            }
        }
    };
}

/// A 2D vector using floating-point coordinates (`core/math/vector2.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2 {
    pub x: real,
    pub y: real,
}

impl Mul<Vector2> for real {
    type Output = Vector2;
    fn mul(self, v: Vector2) -> Vector2 {
        v * self
    }
}

impl Mul<Vector3> for real {
    type Output = Vector3;
    fn mul(self, v: Vector3) -> Vector3 {
        v * self
    }
}

impl Mul<Vector4> for real {
    type Output = Vector4;
    fn mul(self, v: Vector4) -> Vector4 {
        v * self
    }
}

impl Mul<Vector2i> for i32 {
    type Output = Vector2i;
    fn mul(self, v: Vector2i) -> Vector2i {
        v * self
    }
}

impl Mul<Vector3i> for i32 {
    type Output = Vector3i;
    fn mul(self, v: Vector3i) -> Vector3i {
        v * self
    }
}

impl Mul<Vector4i> for i32 {
    type Output = Vector4i;
    fn mul(self, v: Vector4i) -> Vector4i {
        v * self
    }
}

impl MulAssign<Vector3> for Vector3 {
    fn mul_assign(&mut self, o: Vector3) {
        self.x *= o.x;
        self.y *= o.y;
        self.z *= o.z;
    }
}

impl DivAssign<real> for Vector3 {
    fn div_assign(&mut self, s: real) {
        self.x /= s;
        self.y /= s;
        self.z /= s;
    }
}

impl DivAssign<real> for Vector4 {
    fn div_assign(&mut self, s: real) {
        self.x /= s;
        self.y /= s;
        self.z /= s;
        self.w /= s;
    }
}

impl MulAssign<real> for Vector4 {
    fn mul_assign(&mut self, s: real) {
        self.x *= s;
        self.y *= s;
        self.z *= s;
        self.w *= s;
    }
}

impl AddAssign for Vector4 {
    fn add_assign(&mut self, o: Vector4) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
        self.w += o.w;
    }
}

impl MulAssign<Vector4> for Vector4 {
    fn mul_assign(&mut self, o: Vector4) {
        self.x *= o.x;
        self.y *= o.y;
        self.z *= o.z;
        self.w *= o.w;
    }
}

impl_common_f!(Vector2);

impl Vector2 {
    pub const ZERO: Vector2 = Vector2 { x: 0.0, y: 0.0 };

    /// All components set to `v` (`Vector2.splat` is not exposed in 4.8 but is
    /// used internally by the Variant operator table).
    pub const fn splat(v: real) -> Self {
        Self { x: v, y: v }
    }
    pub const ONE: Vector2 = Vector2 { x: 1.0, y: 1.0 };
    pub const INF: Vector2 = Vector2 { x: real::INFINITY, y: real::INFINITY };
    pub const LEFT: Vector2 = Vector2 { x: -1.0, y: 0.0 };
    pub const RIGHT: Vector2 = Vector2 { x: 1.0, y: 0.0 };
    pub const UP: Vector2 = Vector2 { x: 0.0, y: -1.0 };
    pub const DOWN: Vector2 = Vector2 { x: 0.0, y: 1.0 };

    pub const fn new(x: real, y: real) -> Self {
        Self { x, y }
    }

    pub fn from_angle(angle: real) -> Self {
        Self::new(angle.cos(), angle.sin())
    }

    pub fn angle(self) -> real {
        self.y.atan2(self.x)
    }

    pub fn angle_to(self, to: Vector2) -> real {
        self.cross(to).atan2(self.dot(to))
    }

    pub fn angle_to_point(self, to: Vector2) -> real {
        (to - self).angle()
    }

    pub fn aspect(self) -> real {
        self.x / self.y
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    pub fn bezier_interpolate(self, control_1: Vector2, control_2: Vector2, end: Vector2, t: real) -> Self {
        Self::new(
            super::bezier_interpolate(self.x, control_1.x, control_2.x, end.x, t),
            super::bezier_interpolate(self.y, control_1.y, control_2.y, end.y, t),
        )
    }

    pub fn bezier_derivative(self, control_1: Vector2, control_2: Vector2, end: Vector2, t: real) -> Self {
        Self::new(
            super::bezier_derivative(self.x, control_1.x, control_2.x, end.x, t),
            super::bezier_derivative(self.y, control_1.y, control_2.y, end.y, t),
        )
    }

    pub fn bounce(self, normal: Vector2) -> Self {
        -self.reflect(normal)
    }

    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil())
    }

    pub fn clamp(self, min: Vector2, max: Vector2) -> Self {
        Self::new(clamp(self.x, min.x, max.x), clamp(self.y, min.y, max.y))
    }

    pub fn clampf(self, min: real, max: real) -> Self {
        Self::new(clamp(self.x, min, max), clamp(self.y, min, max))
    }

    pub fn cross(self, with: Vector2) -> real {
        self.x * with.y - self.y * with.x
    }

    pub fn cubic_interpolate(self, b: Vector2, pre_a: Vector2, post_b: Vector2, weight: real) -> Self {
        Self::new(
            super::cubic_interpolate(self.x, b.x, pre_a.x, post_b.x, weight),
            super::cubic_interpolate(self.y, b.y, pre_a.y, post_b.y, weight),
        )
    }

    pub fn cubic_interpolate_in_time(
        self,
        b: Vector2,
        pre_a: Vector2,
        post_b: Vector2,
        weight: real,
        b_t: real,
        pre_a_t: real,
        post_b_t: real,
    ) -> Self {
        Self::new(
            super::cubic_interpolate_in_time(self.x, b.x, pre_a.x, post_b.x, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.y, b.y, pre_a.y, post_b.y, weight, b_t, pre_a_t, post_b_t),
        )
    }

    pub fn direction_to(self, to: Vector2) -> Self {
        (to - self).normalized()
    }

    pub fn distance_squared_to(self, to: Vector2) -> real {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector2) -> real {
        (to - self).length()
    }

    pub fn dot(self, with: Vector2) -> real {
        self.x * with.x + self.y * with.y
    }

    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor())
    }

    pub fn inverse(self) -> Self {
        Self::new(1.0 / self.x, 1.0 / self.y)
    }

    pub fn is_equal_approx(self, to: Vector2) -> bool {
        is_equal_approx(self.x, to.x) && is_equal_approx(self.y, to.y)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn is_normalized(self) -> bool {
        super::is_equal_approx_tolerance(self.length_squared(), 1.0, UNIT_EPSILON)
    }

    pub fn is_zero_approx(self) -> bool {
        is_zero_approx(self.x) && is_zero_approx(self.y)
    }

    pub fn length(self) -> real {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn length_squared(self) -> real {
        self.x * self.x + self.y * self.y
    }

    pub fn lerp(self, to: Vector2, weight: real) -> Self {
        Self::new(lerp(self.x, to.x, weight), lerp(self.y, to.y, weight))
    }

    pub fn limit_length(self, length: Option<real>) -> Self {
        let l = length.unwrap_or(1.0);
        let v = self;
        let len = v.length();
        if len > 0.0 && l < len {
            v / len * l
        } else {
            v
        }
    }

    pub fn max(self, with: Vector2) -> Self {
        Self::new(self.x.max(with.x), self.y.max(with.y))
    }

    pub fn min(self, with: Vector2) -> Self {
        Self::new(self.x.min(with.x), self.y.min(with.y))
    }

    pub fn maxf(self, with: real) -> Self {
        Self::new(self.x.max(with), self.y.max(with))
    }

    pub fn minf(self, with: real) -> Self {
        Self::new(self.x.min(with), self.y.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            1
        } else {
            0
        }
    }

    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            0
        } else {
            1
        }
    }

    pub fn move_toward(self, to: Vector2, delta: real) -> Self {
        let vd = to - self;
        let len = vd.length();
        if len <= delta || len < CMP_EPSILON {
            to
        } else {
            self + vd / len * delta
        }
    }

    pub fn normalized(self) -> Self {
        let lengthsq = self.length_squared();
        if lengthsq == 0.0 {
            Vector2::ZERO
        } else {
            let len = lengthsq.sqrt();
            self / len
        }
    }

    /// Returns the vector rotated 90 degrees counter-clockwise.
    pub fn orthogonal(self) -> Self {
        Self::new(self.y, -self.x)
    }

    pub fn posmod(self, modulus: real) -> Self {
        Self::new(posmod(self.x, modulus), posmod(self.y, modulus))
    }

    pub fn posmodv(self, modulusv: Vector2) -> Self {
        Self::new(posmod(self.x, modulusv.x), posmod(self.y, modulusv.y))
    }

    pub fn project(self, b: Vector2) -> Self {
        b * (self.dot(b) / b.dot(b))
    }

    pub fn reflect(self, normal: Vector2) -> Self {
        normal * 2.0 * self.dot(normal) - self
    }

    pub fn rotated(self, angle: real) -> Self {
        let sine = angle.sin();
        let cosi = angle.cos();
        Self::new(self.x * cosi - self.y * sine, self.x * sine + self.y * cosi)
    }

    pub fn round(self) -> Self {
        Self::new(self.x.round(), self.y.round())
    }

    pub fn sign(self) -> Self {
        Self::new(sign(self.x), sign(self.y))
    }

    pub fn slerp(self, to: Vector2, weight: real) -> Self {
        let start_length_sq = self.length_squared();
        let end_length_sq = to.length_squared();
        if start_length_sq == 0.0 || end_length_sq == 0.0 {
            return self.lerp(to, weight);
        }
        let start_length = start_length_sq.sqrt();
        let result_length = lerp(start_length, end_length_sq.sqrt(), weight);
        let angle = self.angle_to(to);
        self.rotated(angle * weight) * (result_length / start_length)
    }

    pub fn slide(self, normal: Vector2) -> Self {
        self - normal * self.dot(normal)
    }

    pub fn snapped(self, step: Vector2) -> Self {
        Self::new(snapped(self.x, step.x), snapped(self.y, step.y))
    }

    pub fn snappedf(self, step: real) -> Self {
        Self::new(snapped(self.x, step), snapped(self.y, step))
    }

    /// Applies a `Transform2D` (upstream `xform`).
    pub fn xform(self, t: super::Transform2D) -> Self {
        t.xform(self)
    }

    pub fn is_same(self, other: Vector2) -> bool {
        self.x.to_bits() == other.x.to_bits() && self.y.to_bits() == other.y.to_bits()
    }
}

/// A 2D vector using integer coordinates (`core/math/vector2i.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vector2i {
    pub x: i32,
    pub y: i32,
}

impl_common_i!(Vector2i);

impl Vector2i {
    pub const ZERO: Vector2i = Vector2i { x: 0, y: 0 };

    pub const fn splat(v: i32) -> Self {
        Self { x: v, y: v }
    }
    pub const ONE: Vector2i = Vector2i { x: 1, y: 1 };
    pub const LEFT: Vector2i = Vector2i { x: -1, y: 0 };
    pub const RIGHT: Vector2i = Vector2i { x: 1, y: 0 };
    pub const UP: Vector2i = Vector2i { x: 0, y: -1 };
    pub const DOWN: Vector2i = Vector2i { x: 0, y: 1 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    pub fn aspect(self) -> i32 {
        self.x / self.y
    }

    pub fn clamp(self, min: Vector2i, max: Vector2i) -> Self {
        Self::new(self.x.clamp(min.x, max.x), self.y.clamp(min.y, max.y))
    }

    pub fn clampi(self, min: i32, max: i32) -> Self {
        Self::new(self.x.clamp(min, max), self.y.clamp(min, max))
    }

    pub fn distance_squared_to(self, to: Vector2i) -> i32 {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector2i) -> real {
        (to - self).length()
    }

    pub fn length(self) -> real {
        ((self.x * self.x + self.y * self.y) as real).sqrt()
    }

    pub fn length_squared(self) -> i32 {
        self.x * self.x + self.y * self.y
    }

    pub fn max(self, with: Vector2i) -> Self {
        Self::new(self.x.max(with.x), self.y.max(with.y))
    }

    pub fn min(self, with: Vector2i) -> Self {
        Self::new(self.x.min(with.x), self.y.min(with.y))
    }

    pub fn maxi(self, with: i32) -> Self {
        Self::new(self.x.max(with), self.y.max(with))
    }

    pub fn mini(self, with: i32) -> Self {
        Self::new(self.x.min(with), self.y.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            1
        } else {
            0
        }
    }

    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            0
        } else {
            1
        }
    }

    pub fn sign(self) -> Self {
        Self::new(sign(self.x as real) as i32, sign(self.y as real) as i32)
    }

    pub fn snapped(self, step: Vector2i) -> Self {
        Self::new(
            snapped(self.x as real, step.x as real) as i32,
            snapped(self.y as real, step.y as real) as i32,
        )
    }

    pub fn snappedi(self, step: i32) -> Self {
        Self::new(
            snapped(self.x as real, step as real) as i32,
            snapped(self.y as real, step as real) as i32,
        )
    }
}

impl From<Vector2> for Vector2i {
    fn from(v: Vector2) -> Self {
        Self::new(v.x as i32, v.y as i32)
    }
}

impl From<Vector2i> for Vector2 {
    fn from(v: Vector2i) -> Self {
        Self::new(v.x as real, v.y as real)
    }
}

macro_rules! impl_common_v3 {
    ($t:ty, $scalar:ty) => {
        impl Add for $t {
            type Output = $t;
            fn add(self, o: $t) -> $t {
                <$t>::new(self.x + o.x, self.y + o.y, self.z + o.z)
            }
        }
        impl Sub for $t {
            type Output = $t;
            fn sub(self, o: $t) -> $t {
                <$t>::new(self.x - o.x, self.y - o.y, self.z - o.z)
            }
        }
        impl Mul<$scalar> for $t {
            type Output = $t;
            fn mul(self, s: $scalar) -> $t {
                <$t>::new(self.x * s, self.y * s, self.z * s)
            }
        }
        impl Mul<$t> for $t {
            type Output = $t;
            fn mul(self, o: $t) -> $t {
                <$t>::new(self.x * o.x, self.y * o.y, self.z * o.z)
            }
        }
        impl Div<$scalar> for $t {
            type Output = $t;
            fn div(self, s: $scalar) -> $t {
                <$t>::new(self.x / s, self.y / s, self.z / s)
            }
        }
        impl Div<$t> for $t {
            type Output = $t;
            fn div(self, o: $t) -> $t {
                <$t>::new(self.x / o.x, self.y / o.y, self.z / o.z)
            }
        }
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t {
                <$t>::new(-self.x, -self.y, -self.z)
            }
        }
        impl AddAssign for $t {
            fn add_assign(&mut self, o: $t) {
                self.x += o.x;
                self.y += o.y;
                self.z += o.z;
            }
        }
        impl SubAssign for $t {
            fn sub_assign(&mut self, o: $t) {
                self.x -= o.x;
                self.y -= o.y;
                self.z -= o.z;
            }
        }
        impl MulAssign<$scalar> for $t {
            fn mul_assign(&mut self, s: $scalar) {
                self.x *= s;
                self.y *= s;
                self.z *= s;
            }
        }
        impl Index<usize> for $t {
            type Output = $scalar;
            fn index(&self, i: usize) -> &$scalar {
                match i {
                    0 => &self.x,
                    1 => &self.y,
                    2 => &self.z,
                    _ => panic!("Vector3 index out of range: {i}"),
                }
            }
        }
        impl IndexMut<usize> for $t {
            fn index_mut(&mut self, i: usize) -> &mut $scalar {
                match i {
                    0 => &mut self.x,
                    1 => &mut self.y,
                    2 => &mut self.z,
                    _ => panic!("Vector3 index out of range: {i}"),
                }
            }
        }
    };
}

/// A 3D vector using floating-point coordinates (`core/math/vector3.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: real,
    pub y: real,
    pub z: real,
}

impl_common_v3!(Vector3, real);

impl Hash for Vector3 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
        self.z.to_bits().hash(state);
    }
}

impl fmt::Display for Vector3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", fmt_real(self.x), fmt_real(self.y), fmt_real(self.z))
    }
}

impl Vector3 {
    pub const ZERO: Vector3 = Vector3 { x: 0.0, y: 0.0, z: 0.0 };

    pub const fn splat(v: real) -> Self {
        Self { x: v, y: v, z: v }
    }
    pub const ONE: Vector3 = Vector3 { x: 1.0, y: 1.0, z: 1.0 };
    pub const INF: Vector3 = Vector3 { x: real::INFINITY, y: real::INFINITY, z: real::INFINITY };
    pub const LEFT: Vector3 = Vector3 { x: -1.0, y: 0.0, z: 0.0 };
    pub const RIGHT: Vector3 = Vector3 { x: 1.0, y: 0.0, z: 0.0 };
    pub const UP: Vector3 = Vector3 { x: 0.0, y: 1.0, z: 0.0 };
    pub const DOWN: Vector3 = Vector3 { x: 0.0, y: -1.0, z: 0.0 };
    pub const FORWARD: Vector3 = Vector3 { x: 0.0, y: 0.0, z: -1.0 };
    pub const BACK: Vector3 = Vector3 { x: 0.0, y: 0.0, z: 1.0 };
    pub const MODEL_LEFT: Vector3 = Vector3 { x: 1.0, y: 0.0, z: 0.0 };
    pub const MODEL_RIGHT: Vector3 = Vector3 { x: -1.0, y: 0.0, z: 0.0 };
    pub const MODEL_TOP: Vector3 = Vector3 { x: 0.0, y: 1.0, z: 0.0 };
    pub const MODEL_BOTTOM: Vector3 = Vector3 { x: 0.0, y: -1.0, z: 0.0 };
    pub const MODEL_FRONT: Vector3 = Vector3 { x: 0.0, y: 0.0, z: 1.0 };
    pub const MODEL_REAR: Vector3 = Vector3 { x: 0.0, y: 0.0, z: -1.0 };

    pub const fn new(x: real, y: real, z: real) -> Self {
        Self { x, y, z }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    pub fn angle_to(self, to: Vector3) -> real {
        let denom = (self.length_squared() * to.length_squared()).sqrt();
        if denom < CMP_EPSILON {
            0.0
        } else {
            clamp(self.dot(to) / denom, -1.0, 1.0).acos()
        }
    }

    pub fn signed_angle_to(self, to: Vector3, axis: Vector3) -> real {
        let cross = self.cross(to);
        cross.dot(axis).atan2(self.dot(to))
    }

    pub fn bezier_interpolate(self, control_1: Vector3, control_2: Vector3, end: Vector3, t: real) -> Self {
        Self::new(
            super::bezier_interpolate(self.x, control_1.x, control_2.x, end.x, t),
            super::bezier_interpolate(self.y, control_1.y, control_2.y, end.y, t),
            super::bezier_interpolate(self.z, control_1.z, control_2.z, end.z, t),
        )
    }

    pub fn bezier_derivative(self, control_1: Vector3, control_2: Vector3, end: Vector3, t: real) -> Self {
        Self::new(
            super::bezier_derivative(self.x, control_1.x, control_2.x, end.x, t),
            super::bezier_derivative(self.y, control_1.y, control_2.y, end.y, t),
            super::bezier_derivative(self.z, control_1.z, control_2.z, end.z, t),
        )
    }

    pub fn bounce(self, normal: Vector3) -> Self {
        -self.reflect(normal)
    }

    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil(), self.z.ceil())
    }

    pub fn clamp(self, min: Vector3, max: Vector3) -> Self {
        Self::new(
            clamp(self.x, min.x, max.x),
            clamp(self.y, min.y, max.y),
            clamp(self.z, min.z, max.z),
        )
    }

    pub fn clampf(self, min: real, max: real) -> Self {
        Self::new(clamp(self.x, min, max), clamp(self.y, min, max), clamp(self.z, min, max))
    }

    pub fn cross(self, with: Vector3) -> Self {
        Self::new(
            self.y * with.z - self.z * with.y,
            self.z * with.x - self.x * with.z,
            self.x * with.y - self.y * with.x,
        )
    }

    pub fn cubic_interpolate(self, b: Vector3, pre_a: Vector3, post_b: Vector3, weight: real) -> Self {
        Self::new(
            super::cubic_interpolate(self.x, b.x, pre_a.x, post_b.x, weight),
            super::cubic_interpolate(self.y, b.y, pre_a.y, post_b.y, weight),
            super::cubic_interpolate(self.z, b.z, pre_a.z, post_b.z, weight),
        )
    }

    pub fn cubic_interpolate_in_time(
        self,
        b: Vector3,
        pre_a: Vector3,
        post_b: Vector3,
        weight: real,
        b_t: real,
        pre_a_t: real,
        post_b_t: real,
    ) -> Self {
        Self::new(
            super::cubic_interpolate_in_time(self.x, b.x, pre_a.x, post_b.x, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.y, b.y, pre_a.y, post_b.y, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.z, b.z, pre_a.z, post_b.z, weight, b_t, pre_a_t, post_b_t),
        )
    }

    pub fn direction_to(self, to: Vector3) -> Self {
        (to - self).normalized()
    }

    pub fn distance_squared_to(self, to: Vector3) -> real {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector3) -> real {
        (to - self).length()
    }

    pub fn dot(self, with: Vector3) -> real {
        self.x * with.x + self.y * with.y + self.z * with.z
    }

    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor(), self.z.floor())
    }

    pub fn inverse(self) -> Self {
        Self::new(1.0 / self.x, 1.0 / self.y, 1.0 / self.z)
    }

    pub fn is_equal_approx(self, to: Vector3) -> bool {
        is_equal_approx(self.x, to.x) && is_equal_approx(self.y, to.y) && is_equal_approx(self.z, to.z)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn is_normalized(self) -> bool {
        super::is_equal_approx_tolerance(self.length_squared(), 1.0, UNIT_EPSILON)
    }

    pub fn is_zero_approx(self) -> bool {
        is_zero_approx(self.x) && is_zero_approx(self.y) && is_zero_approx(self.z)
    }

    pub fn length(self) -> real {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn length_squared(self) -> real {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn lerp(self, to: Vector3, weight: real) -> Self {
        Self::new(
            lerp(self.x, to.x, weight),
            lerp(self.y, to.y, weight),
            lerp(self.z, to.z, weight),
        )
    }

    pub fn limit_length(self, length: Option<real>) -> Self {
        let l = length.unwrap_or(1.0);
        let len = self.length();
        if len > 0.0 && l < len {
            self / len * l
        } else {
            self
        }
    }

    pub fn max(self, with: Vector3) -> Self {
        Self::new(self.x.max(with.x), self.y.max(with.y), self.z.max(with.z))
    }

    pub fn min(self, with: Vector3) -> Self {
        Self::new(self.x.min(with.x), self.y.min(with.y), self.z.min(with.z))
    }

    pub fn maxf(self, with: real) -> Self {
        Self::new(self.x.max(with), self.y.max(with), self.z.max(with))
    }

    pub fn minf(self, with: real) -> Self {
        Self::new(self.x.min(with), self.y.min(with), self.z.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            if self.y < self.z {
                2
            } else {
                1
            }
        } else if self.x < self.z {
            2
        } else {
            0
        }
    }

    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            if self.x < self.z {
                0
            } else {
                2
            }
        } else if self.y < self.z {
            1
        } else {
            2
        }
    }

    pub fn move_toward(self, to: Vector3, delta: real) -> Self {
        let vd = to - self;
        let len = vd.length();
        if len <= delta || len < CMP_EPSILON {
            to
        } else {
            self + vd / len * delta
        }
    }

    pub fn normalized(self) -> Self {
        let lengthsq = self.length_squared();
        if lengthsq == 0.0 {
            Vector3::ZERO
        } else {
            self / lengthsq.sqrt()
        }
    }

    /// Returns the outer product with `with` (upstream `Vector3::outer`).
    pub fn outer(self, with: Vector3) -> super::Basis {
        super::Basis::from_rows(with * self.x, with * self.y, with * self.z)
    }

    pub fn posmod(self, modulus: real) -> Self {
        Self::new(posmod(self.x, modulus), posmod(self.y, modulus), posmod(self.z, modulus))
    }

    pub fn posmodv(self, modulusv: Vector3) -> Self {
        Self::new(
            posmod(self.x, modulusv.x),
            posmod(self.y, modulusv.y),
            posmod(self.z, modulusv.z),
        )
    }

    pub fn project(self, b: Vector3) -> Self {
        b * (self.dot(b) / b.dot(b))
    }

    pub fn reflect(self, normal: Vector3) -> Self {
        normal * 2.0 * self.dot(normal) - self
    }

    pub fn rotated(self, axis: Vector3, angle: real) -> Self {
        super::Basis::from_axis_angle(axis, angle) * self
    }

    pub fn round(self) -> Self {
        Self::new(self.x.round(), self.y.round(), self.z.round())
    }

    pub fn sign(self) -> Self {
        Self::new(sign(self.x), sign(self.y), sign(self.z))
    }

    pub fn slerp(self, to: Vector3, weight: real) -> Self {
        let start_length_sq = self.length_squared();
        let end_length_sq = to.length_squared();
        if start_length_sq == 0.0 || end_length_sq == 0.0 {
            return self.lerp(to, weight);
        }
        let start_length = start_length_sq.sqrt();
        let result_length = lerp(start_length, end_length_sq.sqrt(), weight);
        let axis = self.cross(to);
        if axis.length_squared() == 0.0 {
            return self * (result_length / start_length);
        }
        self.rotated(axis.normalized(), self.angle_to(to) * weight) * (result_length / start_length)
    }

    pub fn slide(self, normal: Vector3) -> Self {
        self - normal * self.dot(normal)
    }

    pub fn snapped(self, step: Vector3) -> Self {
        Self::new(
            snapped(self.x, step.x),
            snapped(self.y, step.y),
            snapped(self.z, step.z),
        )
    }

    pub fn snappedf(self, step: real) -> Self {
        Self::new(snapped(self.x, step), snapped(self.y, step), snapped(self.z, step))
    }

    /// Octahedral normal encoding (`Vector3::octahedron_encode`).
    pub fn octahedron_encode(self) -> Vector2 {
        let mut n = self;
        n /= n.x.abs() + n.y.abs() + n.z.abs();
        let mut o;
        if n.z >= 0.0 {
            o = Vector2::new(n.x, n.y);
        } else {
            o = Vector2::new(
                (1.0 - n.y.abs()) * if n.x >= 0.0 { 1.0 } else { -1.0 },
                (1.0 - n.x.abs()) * if n.y >= 0.0 { 1.0 } else { -1.0 },
            );
        }
        o.x = o.x * 0.5 + 0.5;
        o.y = o.y * 0.5 + 0.5;
        o
    }

    /// Octahedral normal decoding (`Vector3::octahedron_decode`).
    pub fn octahedron_decode(oct: Vector2) -> Vector3 {
        let f = Vector2::new(oct.x * 2.0 - 1.0, oct.y * 2.0 - 1.0);
        let mut n = Vector3::new(f.x, f.y, 1.0 - f.x.abs() - f.y.abs());
        let t = clamp(-n.z, 0.0, 1.0);
        n.x += if n.x >= 0.0 { -t } else { t };
        n.y += if n.y >= 0.0 { -t } else { t };
        n.normalized()
    }

    pub fn is_same(self, other: Vector3) -> bool {
        self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
            && self.z.to_bits() == other.z.to_bits()
    }

    /// Returns any unit vector perpendicular to `self` (`Vector3::get_any_perpendicular`).
    pub fn get_any_perpendicular(self) -> Vector3 {
        let mut axis = self.cross(Vector3::new(1.0, 0.0, 0.0));
        if axis.length_squared() < 0.0001 {
            axis = self.cross(Vector3::new(0.0, 1.0, 0.0));
        }
        axis.normalized()
    }
}

/// A 3D vector using integer coordinates (`core/math/vector3i.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vector3i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl_common_v3!(Vector3i, i32);

impl Hash for Vector3i {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.hash(state);
        self.y.hash(state);
        self.z.hash(state);
    }
}

impl fmt::Display for Vector3i {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

impl Vector3i {
    pub const ZERO: Vector3i = Vector3i { x: 0, y: 0, z: 0 };

    pub const fn splat(v: i32) -> Self {
        Self { x: v, y: v, z: v }
    }
    pub const ONE: Vector3i = Vector3i { x: 1, y: 1, z: 1 };
    pub const LEFT: Vector3i = Vector3i { x: -1, y: 0, z: 0 };
    pub const RIGHT: Vector3i = Vector3i { x: 1, y: 0, z: 0 };
    pub const UP: Vector3i = Vector3i { x: 0, y: 1, z: 0 };
    pub const DOWN: Vector3i = Vector3i { x: 0, y: -1, z: 0 };
    pub const FORWARD: Vector3i = Vector3i { x: 0, y: 0, z: -1 };
    pub const BACK: Vector3i = Vector3i { x: 0, y: 0, z: 1 };

    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    pub fn clamp(self, min: Vector3i, max: Vector3i) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
        )
    }

    pub fn clampi(self, min: i32, max: i32) -> Self {
        Self::new(self.x.clamp(min, max), self.y.clamp(min, max), self.z.clamp(min, max))
    }

    pub fn distance_squared_to(self, to: Vector3i) -> i32 {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector3i) -> real {
        (to - self).length()
    }

    pub fn length(self) -> real {
        ((self.x * self.x + self.y * self.y + self.z * self.z) as real).sqrt()
    }

    pub fn length_squared(self) -> i32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn max(self, with: Vector3i) -> Self {
        Self::new(self.x.max(with.x), self.y.max(with.y), self.z.max(with.z))
    }

    pub fn min(self, with: Vector3i) -> Self {
        Self::new(self.x.min(with.x), self.y.min(with.y), self.z.min(with.z))
    }

    pub fn maxi(self, with: i32) -> Self {
        Self::new(self.x.max(with), self.y.max(with), self.z.max(with))
    }

    pub fn mini(self, with: i32) -> Self {
        Self::new(self.x.min(with), self.y.min(with), self.z.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            if self.y < self.z {
                2
            } else {
                1
            }
        } else if self.x < self.z {
            2
        } else {
            0
        }
    }

    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            if self.x < self.z {
                0
            } else {
                2
            }
        } else if self.y < self.z {
            1
        } else {
            2
        }
    }

    pub fn sign(self) -> Self {
        Self::new(
            sign(self.x as real) as i32,
            sign(self.y as real) as i32,
            sign(self.z as real) as i32,
        )
    }

    pub fn snapped(self, step: Vector3i) -> Self {
        Self::new(
            snapped(self.x as real, step.x as real) as i32,
            snapped(self.y as real, step.y as real) as i32,
            snapped(self.z as real, step.z as real) as i32,
        )
    }

    pub fn snappedi(self, step: i32) -> Self {
        Self::new(
            snapped(self.x as real, step as real) as i32,
            snapped(self.y as real, step as real) as i32,
            snapped(self.z as real, step as real) as i32,
        )
    }
}

impl From<Vector3> for Vector3i {
    fn from(v: Vector3) -> Self {
        Self::new(v.x as i32, v.y as i32, v.z as i32)
    }
}

impl From<Vector3i> for Vector3 {
    fn from(v: Vector3i) -> Self {
        Self::new(v.x as real, v.y as real, v.z as real)
    }
}

macro_rules! impl_common_v4 {
    ($t:ty, $scalar:ty) => {
        impl Add for $t {
            type Output = $t;
            fn add(self, o: $t) -> $t {
                <$t>::new(self.x + o.x, self.y + o.y, self.z + o.z, self.w + o.w)
            }
        }
        impl Sub for $t {
            type Output = $t;
            fn sub(self, o: $t) -> $t {
                <$t>::new(self.x - o.x, self.y - o.y, self.z - o.z, self.w - o.w)
            }
        }
        impl Mul<$scalar> for $t {
            type Output = $t;
            fn mul(self, s: $scalar) -> $t {
                <$t>::new(self.x * s, self.y * s, self.z * s, self.w * s)
            }
        }
        impl Mul<$t> for $t {
            type Output = $t;
            fn mul(self, o: $t) -> $t {
                <$t>::new(self.x * o.x, self.y * o.y, self.z * o.z, self.w * o.w)
            }
        }
        impl Div<$scalar> for $t {
            type Output = $t;
            fn div(self, s: $scalar) -> $t {
                <$t>::new(self.x / s, self.y / s, self.z / s, self.w / s)
            }
        }
        impl Div<$t> for $t {
            type Output = $t;
            fn div(self, o: $t) -> $t {
                <$t>::new(self.x / o.x, self.y / o.y, self.z / o.z, self.w / o.w)
            }
        }
        impl Neg for $t {
            type Output = $t;
            fn neg(self) -> $t {
                <$t>::new(-self.x, -self.y, -self.z, -self.w)
            }
        }
        impl Index<usize> for $t {
            type Output = $scalar;
            fn index(&self, i: usize) -> &$scalar {
                match i {
                    0 => &self.x,
                    1 => &self.y,
                    2 => &self.z,
                    3 => &self.w,
                    _ => panic!("Vector4 index out of range: {i}"),
                }
            }
        }
        impl IndexMut<usize> for $t {
            fn index_mut(&mut self, i: usize) -> &mut $scalar {
                match i {
                    0 => &mut self.x,
                    1 => &mut self.y,
                    2 => &mut self.z,
                    3 => &mut self.w,
                    _ => panic!("Vector4 index out of range: {i}"),
                }
            }
        }
    };
}

/// A 4D vector using floating-point coordinates (`core/math/vector4.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector4 {
    pub x: real,
    pub y: real,
    pub z: real,
    pub w: real,
}

impl_common_v4!(Vector4, real);

impl Hash for Vector4 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
        self.z.to_bits().hash(state);
        self.w.to_bits().hash(state);
    }
}

impl fmt::Display for Vector4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({}, {}, {}, {})",
            fmt_real(self.x),
            fmt_real(self.y),
            fmt_real(self.z),
            fmt_real(self.w)
        )
    }
}

impl Vector4 {
    pub const ZERO: Vector4 = Vector4 { x: 0.0, y: 0.0, z: 0.0, w: 0.0 };

    pub const fn splat(v: real) -> Self {
        Self { x: v, y: v, z: v, w: v }
    }
    pub const ONE: Vector4 = Vector4 { x: 1.0, y: 1.0, z: 1.0, w: 1.0 };
    pub const INF: Vector4 = Vector4 {
        x: real::INFINITY,
        y: real::INFINITY,
        z: real::INFINITY,
        w: real::INFINITY,
    };

    pub const fn new(x: real, y: real, z: real, w: real) -> Self {
        Self { x, y, z, w }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs(), self.w.abs())
    }

    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil(), self.z.ceil(), self.w.ceil())
    }

    pub fn clamp(self, min: Vector4, max: Vector4) -> Self {
        Self::new(
            clamp(self.x, min.x, max.x),
            clamp(self.y, min.y, max.y),
            clamp(self.z, min.z, max.z),
            clamp(self.w, min.w, max.w),
        )
    }

    pub fn clampf(self, min: real, max: real) -> Self {
        Self::new(
            clamp(self.x, min, max),
            clamp(self.y, min, max),
            clamp(self.z, min, max),
            clamp(self.w, min, max),
        )
    }

    pub fn cubic_interpolate(self, b: Vector4, pre_a: Vector4, post_b: Vector4, weight: real) -> Self {
        Self::new(
            super::cubic_interpolate(self.x, b.x, pre_a.x, post_b.x, weight),
            super::cubic_interpolate(self.y, b.y, pre_a.y, post_b.y, weight),
            super::cubic_interpolate(self.z, b.z, pre_a.z, post_b.z, weight),
            super::cubic_interpolate(self.w, b.w, pre_a.w, post_b.w, weight),
        )
    }

    pub fn cubic_interpolate_in_time(
        self,
        b: Vector4,
        pre_a: Vector4,
        post_b: Vector4,
        weight: real,
        b_t: real,
        pre_a_t: real,
        post_b_t: real,
    ) -> Self {
        Self::new(
            super::cubic_interpolate_in_time(self.x, b.x, pre_a.x, post_b.x, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.y, b.y, pre_a.y, post_b.y, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.z, b.z, pre_a.z, post_b.z, weight, b_t, pre_a_t, post_b_t),
            super::cubic_interpolate_in_time(self.w, b.w, pre_a.w, post_b.w, weight, b_t, pre_a_t, post_b_t),
        )
    }

    pub fn direction_to(self, to: Vector4) -> Self {
        (to - self).normalized()
    }

    pub fn distance_squared_to(self, to: Vector4) -> real {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector4) -> real {
        (to - self).length()
    }

    pub fn dot(self, with: Vector4) -> real {
        self.x * with.x + self.y * with.y + self.z * with.z + self.w * with.w
    }

    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor(), self.z.floor(), self.w.floor())
    }

    pub fn inverse(self) -> Self {
        Self::new(1.0 / self.x, 1.0 / self.y, 1.0 / self.z, 1.0 / self.w)
    }

    pub fn is_equal_approx(self, to: Vector4) -> bool {
        is_equal_approx(self.x, to.x)
            && is_equal_approx(self.y, to.y)
            && is_equal_approx(self.z, to.z)
            && is_equal_approx(self.w, to.w)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }

    pub fn is_normalized(self) -> bool {
        super::is_equal_approx_tolerance(self.length_squared(), 1.0, UNIT_EPSILON)
    }

    pub fn is_zero_approx(self) -> bool {
        is_zero_approx(self.x) && is_zero_approx(self.y) && is_zero_approx(self.z) && is_zero_approx(self.w)
    }

    pub fn length(self) -> real {
        self.length_squared().sqrt()
    }

    pub fn length_squared(self) -> real {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }

    pub fn lerp(self, to: Vector4, weight: real) -> Self {
        Self::new(
            lerp(self.x, to.x, weight),
            lerp(self.y, to.y, weight),
            lerp(self.z, to.z, weight),
            lerp(self.w, to.w, weight),
        )
    }

    pub fn max(self, with: Vector4) -> Self {
        Self::new(
            self.x.max(with.x),
            self.y.max(with.y),
            self.z.max(with.z),
            self.w.max(with.w),
        )
    }

    pub fn min(self, with: Vector4) -> Self {
        Self::new(
            self.x.min(with.x),
            self.y.min(with.y),
            self.z.min(with.z),
            self.w.min(with.w),
        )
    }

    pub fn maxf(self, with: real) -> Self {
        Self::new(self.x.max(with), self.y.max(with), self.z.max(with), self.w.max(with))
    }

    pub fn minf(self, with: real) -> Self {
        Self::new(self.x.min(with), self.y.min(with), self.z.min(with), self.w.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            if self.y < self.z {
                if self.z < self.w {
                    3
                } else {
                    2
                }
            } else if self.y < self.w {
                3
            } else {
                1
            }
        } else if self.x < self.z {
            if self.z < self.w {
                3
            } else {
                2
            }
        } else if self.x < self.w {
            3
        } else {
            0
        }
    }

    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            if self.x < self.z {
                if self.x < self.w {
                    0
                } else {
                    3
                }
            } else if self.z < self.w {
                2
            } else {
                3
            }
        } else if self.y < self.z {
            if self.y < self.w {
                1
            } else {
                3
            }
        } else if self.z < self.w {
            2
        } else {
            3
        }
    }

    pub fn normalized(self) -> Self {
        let lengthsq = self.length_squared();
        if lengthsq == 0.0 {
            Vector4::ZERO
        } else {
            self / lengthsq.sqrt()
        }
    }

    pub fn posmod(self, modulus: real) -> Self {
        Self::new(
            posmod(self.x, modulus),
            posmod(self.y, modulus),
            posmod(self.z, modulus),
            posmod(self.w, modulus),
        )
    }

    pub fn posmodv(self, modulusv: Vector4) -> Self {
        Self::new(
            posmod(self.x, modulusv.x),
            posmod(self.y, modulusv.y),
            posmod(self.z, modulusv.z),
            posmod(self.w, modulusv.w),
        )
    }

    pub fn round(self) -> Self {
        Self::new(self.x.round(), self.y.round(), self.z.round(), self.w.round())
    }

    pub fn sign(self) -> Self {
        Self::new(sign(self.x), sign(self.y), sign(self.z), sign(self.w))
    }

    pub fn snapped(self, step: Vector4) -> Self {
        Self::new(
            snapped(self.x, step.x),
            snapped(self.y, step.y),
            snapped(self.z, step.z),
            snapped(self.w, step.w),
        )
    }

    pub fn snappedf(self, step: real) -> Self {
        Self::new(
            snapped(self.x, step),
            snapped(self.y, step),
            snapped(self.z, step),
            snapped(self.w, step),
        )
    }

    pub fn is_same(self, other: Vector4) -> bool {
        self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
            && self.z.to_bits() == other.z.to_bits()
            && self.w.to_bits() == other.w.to_bits()
    }
}

/// A 4D vector using integer coordinates (`core/math/vector4i.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vector4i {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub w: i32,
}

impl_common_v4!(Vector4i, i32);

impl Hash for Vector4i {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.hash(state);
        self.y.hash(state);
        self.z.hash(state);
        self.w.hash(state);
    }
}

impl fmt::Display for Vector4i {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {}, {})", self.x, self.y, self.z, self.w)
    }
}

impl Vector4i {
    pub const ZERO: Vector4i = Vector4i { x: 0, y: 0, z: 0, w: 0 };

    pub const fn splat(v: i32) -> Self {
        Self { x: v, y: v, z: v, w: v }
    }
    pub const ONE: Vector4i = Vector4i { x: 1, y: 1, z: 1, w: 1 };

    pub const fn new(x: i32, y: i32, z: i32, w: i32) -> Self {
        Self { x, y, z, w }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs(), self.w.abs())
    }

    pub fn clamp(self, min: Vector4i, max: Vector4i) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
            self.w.clamp(min.w, max.w),
        )
    }

    pub fn clampi(self, min: i32, max: i32) -> Self {
        Self::new(
            self.x.clamp(min, max),
            self.y.clamp(min, max),
            self.z.clamp(min, max),
            self.w.clamp(min, max),
        )
    }

    pub fn distance_squared_to(self, to: Vector4i) -> i32 {
        (to - self).length_squared()
    }

    pub fn distance_to(self, to: Vector4i) -> real {
        (to - self).length()
    }

    pub fn length(self) -> real {
        ((self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w) as real).sqrt()
    }

    pub fn length_squared(self) -> i32 {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }

    pub fn max(self, with: Vector4i) -> Self {
        Self::new(
            self.x.max(with.x),
            self.y.max(with.y),
            self.z.max(with.z),
            self.w.max(with.w),
        )
    }

    pub fn min(self, with: Vector4i) -> Self {
        Self::new(
            self.x.min(with.x),
            self.y.min(with.y),
            self.z.min(with.z),
            self.w.min(with.w),
        )
    }

    pub fn maxi(self, with: i32) -> Self {
        Self::new(self.x.max(with), self.y.max(with), self.z.max(with), self.w.max(with))
    }

    pub fn mini(self, with: i32) -> Self {
        Self::new(self.x.min(with), self.y.min(with), self.z.min(with), self.w.min(with))
    }

    pub fn max_axis_index(self) -> usize {
        Vector4::new(self.x as real, self.y as real, self.z as real, self.w as real).max_axis_index()
    }

    pub fn min_axis_index(self) -> usize {
        Vector4::new(self.x as real, self.y as real, self.z as real, self.w as real).min_axis_index()
    }

    pub fn sign(self) -> Self {
        Self::new(
            sign(self.x as real) as i32,
            sign(self.y as real) as i32,
            sign(self.z as real) as i32,
            sign(self.w as real) as i32,
        )
    }

    pub fn snapped(self, step: Vector4i) -> Self {
        Self::new(
            snapped(self.x as real, step.x as real) as i32,
            snapped(self.y as real, step.y as real) as i32,
            snapped(self.z as real, step.z as real) as i32,
            snapped(self.w as real, step.w as real) as i32,
        )
    }

    pub fn snappedi(self, step: i32) -> Self {
        Self::new(
            snapped(self.x as real, step as real) as i32,
            snapped(self.y as real, step as real) as i32,
            snapped(self.z as real, step as real) as i32,
            snapped(self.w as real, step as real) as i32,
        )
    }
}

impl From<Vector4> for Vector4i {
    fn from(v: Vector4) -> Self {
        Self::new(v.x as i32, v.y as i32, v.z as i32, v.w as i32)
    }
}

impl From<Vector4i> for Vector4 {
    fn from(v: Vector4i) -> Self {
        Self::new(v.x as real, v.y as real, v.z as real, v.w as real)
    }
}

// Silence unused warnings for helpers used only by some vector types.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::PI;

    #[test]
    fn vector2_basic_ops() {
        let a = Vector2::new(1.0, 2.0);
        let b = Vector2::new(3.0, 4.0);
        assert_eq!(a + b, Vector2::new(4.0, 6.0));
        assert_eq!(a * 2.0, Vector2::new(2.0, 4.0));
        assert_eq!(a.dot(b), 11.0);
        assert_eq!(a.cross(b), -2.0);
        assert_eq!(a.length_squared(), 5.0);
        assert_eq!(a.orthogonal(), Vector2::new(2.0, -1.0));
    }

    #[test]
    fn vector2_angle_and_rotation() {
        let v = Vector2::new(1.0, 0.0);
        assert!((v.angle_to(Vector2::new(0.0, 1.0)) - PI / 2.0).abs() < 1e-5);
        let r = v.rotated(PI / 2.0);
        assert!(r.is_equal_approx(Vector2::new(0.0, 1.0)));
        assert!(Vector2::from_angle(PI).is_equal_approx(Vector2::new(-1.0, 0.0)));
    }

    #[test]
    fn vector2_reflect_and_slide() {
        let v = Vector2::new(1.0, -1.0);
        let n = Vector2::new(0.0, 1.0);
        // Upstream semantics: the component along the normal is mirrored.
        assert_eq!(v.reflect(n), Vector2::new(-1.0, -1.0));
        assert_eq!(v.slide(n), Vector2::new(1.0, 0.0));
        assert_eq!(v.bounce(n), Vector2::new(1.0, 1.0));
    }

    #[test]
    fn vector2_move_toward_and_limit() {
        let v = Vector2::new(0.0, 0.0);
        assert_eq!(v.move_toward(Vector2::new(10.0, 0.0), 2.0), Vector2::new(2.0, 0.0));
        assert_eq!(
            Vector2::new(3.0, 4.0).limit_length(None),
            Vector2::new(0.6, 0.8)
        );
    }

    #[test]
    fn vector2_string_format_matches_godot() {
        assert_eq!(Vector2::new(1.0, 2.5).to_string(), "(1, 2.5)");
    }

    #[test]
    fn vector3_cross_and_octahedron_roundtrip() {
        let x = Vector3::new(1.0, 0.0, 0.0);
        let y = Vector3::new(0.0, 1.0, 0.0);
        assert_eq!(x.cross(y), Vector3::new(0.0, 0.0, 1.0));
        for n in [
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, -1.0, 0.0),
            Vector3::new(0.3, 0.4, -0.5).normalized(),
        ] {
            let decoded = Vector3::octahedron_decode(n.octahedron_encode());
            assert!(decoded.is_equal_approx(n), "{decoded} != {n}");
        }
    }

    #[test]
    fn vector3_rotated_matches_axis_rotation() {
        let v = Vector3::new(0.0, 0.0, 1.0);
        let r = v.rotated(Vector3::new(0.0, 1.0, 0.0), PI / 2.0);
        assert!(r.is_equal_approx(Vector3::new(1.0, 0.0, 0.0)), "{r}");
    }

    #[test]
    fn vector2i_snapped() {
        assert_eq!(Vector2i::new(3, 4).snappedi(2), Vector2i::new(4, 4));
        assert_eq!(Vector2i::new(5, 6).length_squared(), 61);
    }

    #[test]
    fn vector4_axis_index() {
        assert_eq!(Vector4::new(1.0, 9.0, 3.0, 2.0).max_axis_index(), 1);
        assert_eq!(Vector4::new(1.0, 9.0, 3.0, 0.0).min_axis_index(), 3);
    }
}
