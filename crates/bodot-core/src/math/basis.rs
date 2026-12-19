//! `Basis`, `Quaternion` and `EulerOrder`, mirroring `core/math/basis.*` and
//! `core/math/quaternion.*`.

use super::{
    fmt_real, is_equal_approx, is_zero_approx, lerp, real, sign, Vector3, CMP_EPSILON, PI,
    UNIT_EPSILON,
};
use std::fmt;
use std::ops::{Mul, MulAssign};

/// Rotation order used by `Basis::get_euler`/`from_euler`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EulerOrder {
    #[default]
    XYZ,
    XZY,
    YXZ,
    YZX,
    ZXY,
    ZYX,
}

/// A 3x3 matrix in row-major storage, matching Godot's `Basis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub rows: [Vector3; 3],
}

impl Default for Basis {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Basis {
    pub const IDENTITY: Basis = Basis {
        rows: [
            Vector3 { x: 1.0, y: 0.0, z: 0.0 },
            Vector3 { x: 0.0, y: 1.0, z: 0.0 },
            Vector3 { x: 0.0, y: 0.0, z: 1.0 },
        ],
    };

    /// Result of inverting a singular matrix; upstream divides by zero, we
    /// return a zero matrix and document the difference in PARITY_LOG.md.
    const ZERO_ROW_INVERSE: Basis = Basis {
        rows: [
            Vector3 { x: 0.0, y: 0.0, z: 0.0 },
            Vector3 { x: 0.0, y: 0.0, z: 0.0 },
            Vector3 { x: 0.0, y: 0.0, z: 0.0 },
        ],
    };

    pub const fn from_rows(x: Vector3, y: Vector3, z: Vector3) -> Self {
        Self { rows: [x, y, z] }
    }

    /// Row-major constructor, matching `Basis(real_t, ..., real_t)`.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        xx: real,
        xy: real,
        xz: real,
        yx: real,
        yy: real,
        yz: real,
        zx: real,
        zy: real,
        zz: real,
    ) -> Self {
        Self {
            rows: [
                Vector3::new(xx, xy, xz),
                Vector3::new(yx, yy, yz),
                Vector3::new(zx, zy, zz),
            ],
        }
    }

    pub fn from_columns(x: Vector3, y: Vector3, z: Vector3) -> Self {
        let mut b = Self::default();
        b.set_columns(x, y, z);
        b
    }

    pub fn from_scale(scale: Vector3) -> Self {
        Self::new(scale.x, 0.0, 0.0, 0.0, scale.y, 0.0, 0.0, 0.0, scale.z)
    }

    pub fn from_axis_angle(axis: Vector3, angle: real) -> Self {
        let d = axis.length();
        if d == 0.0 {
            return Self::IDENTITY;
        }
        let x = axis.x / d;
        let y = axis.y / d;
        let z = axis.z / d;
        let c = angle.cos();
        let s = angle.sin();
        let t = 1.0 - c;
        Self::new(
            t * x * x + c,
            t * x * y - s * z,
            t * x * z + s * y,
            t * x * y + s * z,
            t * y * y + c,
            t * y * z - s * x,
            t * x * z - s * y,
            t * y * z + s * x,
            t * z * z + c,
        )
    }

    pub fn from_euler(euler: Vector3, order: EulerOrder) -> Self {
        let (c, s) = (euler.x.cos(), euler.x.sin());
        let xmat = Self::new(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c);
        let (c, s) = (euler.y.cos(), euler.y.sin());
        let ymat = Self::new(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c);
        let (c, s) = (euler.z.cos(), euler.z.sin());
        let zmat = Self::new(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0);

        match order {
            EulerOrder::XYZ => xmat * (ymat * zmat),
            EulerOrder::XZY => xmat * zmat * ymat,
            EulerOrder::YXZ => ymat * xmat * zmat,
            EulerOrder::YZX => ymat * zmat * xmat,
            EulerOrder::ZXY => zmat * xmat * ymat,
            EulerOrder::ZYX => zmat * ymat * xmat,
        }
    }

    pub fn get_row(&self, i: usize) -> Vector3 {
        self.rows[i]
    }

    pub fn set_row(&mut self, i: usize, v: Vector3) {
        self.rows[i] = v;
    }

    pub fn get_column(&self, i: usize) -> Vector3 {
        Vector3::new(self.rows[0][i], self.rows[1][i], self.rows[2][i])
    }

    pub fn set_column(&mut self, i: usize, v: Vector3) {
        self.rows[0][i] = v.x;
        self.rows[1][i] = v.y;
        self.rows[2][i] = v.z;
    }

    pub fn set_columns(&mut self, x: Vector3, y: Vector3, z: Vector3) {
        self.set_column(0, x);
        self.set_column(1, y);
        self.set_column(2, z);
    }

    #[inline]
    pub fn tdotx(&self, v: Vector3) -> real {
        self.rows[0].x * v.x + self.rows[1].x * v.y + self.rows[2].x * v.z
    }

    #[inline]
    pub fn tdoty(&self, v: Vector3) -> real {
        self.rows[0].y * v.x + self.rows[1].y * v.y + self.rows[2].y * v.z
    }

    #[inline]
    pub fn tdotz(&self, v: Vector3) -> real {
        self.rows[0].z * v.x + self.rows[1].z * v.y + self.rows[2].z * v.z
    }

    pub fn xform(&self, v: Vector3) -> Vector3 {
        Vector3::new(self.rows[0].dot(v), self.rows[1].dot(v), self.rows[2].dot(v))
    }

    pub fn xform_inv(&self, v: Vector3) -> Vector3 {
        Vector3::new(self.tdotx(v), self.tdoty(v), self.tdotz(v))
    }

    pub fn determinant(&self) -> real {
        self.rows[0].x * (self.rows[1].y * self.rows[2].z - self.rows[2].y * self.rows[1].z)
            - self.rows[0].y * (self.rows[1].x * self.rows[2].z - self.rows[1].z * self.rows[2].x)
            + self.rows[0].z * (self.rows[1].x * self.rows[2].y - self.rows[1].y * self.rows[2].x)
    }

    pub fn transposed(&self) -> Self {
        Self::from_rows(self.get_column(0), self.get_column(1), self.get_column(2))
    }

    /// Transposed inverse, as `Basis::inverse` (assumes an orthonormal basis).
    pub fn inverse(&self) -> Self {
        self.transposed()
    }

    /// General inverse, as `Basis::affine_inverse`.
    #[allow(clippy::needless_range_loop)]
    pub fn affine_inverse(&self) -> Self {
        let mut a = [[0.0f64; 6]; 3];
        for r in 0..3 {
            for c in 0..3 {
                a[r][c] = self.rows[r][c] as f64;
            }
            a[r][3 + r] = 1.0;
        }
        for col in 0..3 {
            let mut pivot = col;
            for r in col + 1..3 {
                if a[r][col].abs() > a[pivot][col].abs() {
                    pivot = r;
                }
            }
            if a[pivot][col].abs() < 1e-12 {
                return Self::ZERO_ROW_INVERSE;
            }
            a.swap(col, pivot);
            let p = a[col][col];
            for c in 0..6 {
                a[col][c] /= p;
            }
            for r in 0..3 {
                if r != col {
                    let f = a[r][col];
                    if f != 0.0 {
                        for c in 0..6 {
                            a[r][c] -= f * a[col][c];
                        }
                    }
                }
            }
        }
        Self::new(
            a[0][3] as real, a[0][4] as real, a[0][5] as real,
            a[1][3] as real, a[1][4] as real, a[1][5] as real,
            a[2][3] as real, a[2][4] as real, a[2][5] as real,
        )
    }

    pub fn orthonormalize(&mut self) {
        let mut x = self.get_column(0);
        let mut y = self.get_column(1);
        let mut z = self.get_column(2);
        x = x.normalized();
        y = (y - x * x.dot(y)).normalized();
        z = (z - x * x.dot(z) - y * y.dot(z)).normalized();
        self.set_columns(x, y, z);
    }

    pub fn orthonormalized(&self) -> Self {
        let mut c = *self;
        c.orthonormalize();
        c
    }

    pub fn is_orthogonal(&self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        is_zero_approx(x.dot(y)) && is_zero_approx(x.dot(z)) && is_zero_approx(y.dot(z))
    }

    pub fn is_orthonormal(&self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        is_equal_approx(x.length_squared(), 1.0)
            && is_equal_approx(y.length_squared(), 1.0)
            && is_equal_approx(z.length_squared(), 1.0)
            && is_zero_approx(x.dot(y))
            && is_zero_approx(x.dot(z))
            && is_zero_approx(y.dot(z))
    }

    pub fn is_conformal(&self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        let x_len_sq = x.length_squared();
        is_equal_approx(x_len_sq, y.length_squared())
            && is_equal_approx(x_len_sq, z.length_squared())
            && is_zero_approx(x.dot(y))
            && is_zero_approx(x.dot(z))
            && is_zero_approx(y.dot(z))
    }

    pub fn is_equal_approx(&self, other: Basis) -> bool {
        self.rows[0].is_equal_approx(other.rows[0])
            && self.rows[1].is_equal_approx(other.rows[1])
            && self.rows[2].is_equal_approx(other.rows[2])
    }

    pub fn is_finite(&self) -> bool {
        self.rows[0].is_finite() && self.rows[1].is_finite() && self.rows[2].is_finite()
    }

    pub fn get_scale_abs(&self) -> Vector3 {
        Vector3::new(
            Vector3::new(self.rows[0].x, self.rows[1].x, self.rows[2].x).length(),
            Vector3::new(self.rows[0].y, self.rows[1].y, self.rows[2].y).length(),
            Vector3::new(self.rows[0].z, self.rows[1].z, self.rows[2].z).length(),
        )
    }

    pub fn get_scale(&self) -> Vector3 {
        sign(self.determinant()) * self.get_scale_abs()
    }

    pub fn get_scale_global(&self) -> Vector3 {
        sign(self.determinant())
            * Vector3::new(self.rows[0].length(), self.rows[1].length(), self.rows[2].length())
    }

    pub fn get_euler(&self, order: EulerOrder) -> Vector3 {
        const EPSILON: real = 0.00000025;
        let r = &self.rows;
        match order {
            EulerOrder::XYZ => {
                let sy = r[0].z;
                if sy < 1.0 - EPSILON {
                    if sy > -(1.0 - EPSILON) {
                        if r[1].x == 0.0
                            && r[0].y == 0.0
                            && r[1].z == 0.0
                            && r[2].y == 0.0
                            && r[1].y == 1.0
                        {
                            Vector3::new(0.0, r[0].z.atan2(r[0].x), 0.0)
                        } else {
                            Vector3::new((-r[1].z).atan2(r[2].z), sy.asin(), (-r[0].y).atan2(r[0].x))
                        }
                    } else {
                        Vector3::new(r[2].y.atan2(r[1].y), -PI / 2.0, 0.0)
                    }
                } else {
                    Vector3::new(r[2].y.atan2(r[1].y), PI / 2.0, 0.0)
                }
            }
            EulerOrder::XZY => {
                let sz = r[0].y;
                if sz < 1.0 - EPSILON {
                    if sz > -(1.0 - EPSILON) {
                        Vector3::new(r[2].y.atan2(r[1].y), r[0].z.atan2(r[0].x), (-sz).asin())
                    } else {
                        Vector3::new(-(r[1].z.atan2(r[2].z)), 0.0, PI / 2.0)
                    }
                } else {
                    Vector3::new(-(r[1].z.atan2(r[2].z)), 0.0, -PI / 2.0)
                }
            }
            EulerOrder::YXZ => {
                let m12 = r[1].z;
                if m12 < 1.0 - EPSILON {
                    if m12 > -(1.0 - EPSILON) {
                        if r[1].x == 0.0 && r[0].y == 0.0 && r[0].z == 0.0 && r[2].x == 0.0 && r[0].x == 1.0
                        {
                            Vector3::new((-m12).atan2(r[1].y), 0.0, 0.0)
                        } else {
                            Vector3::new((-m12).asin(), r[0].z.atan2(r[2].z), r[1].x.atan2(r[1].y))
                        }
                    } else {
                        Vector3::new(PI * 0.5, r[0].y.atan2(r[0].x), 0.0)
                    }
                } else {
                    Vector3::new(-PI * 0.5, -(r[0].y.atan2(r[0].x)), 0.0)
                }
            }
            EulerOrder::YZX => {
                let sz = r[1].x;
                if sz < 1.0 - EPSILON {
                    if sz > -(1.0 - EPSILON) {
                        Vector3::new((-r[1].z).atan2(r[1].y), (-r[2].x).atan2(r[0].x), sz.asin())
                    } else {
                        Vector3::new(r[2].y.atan2(r[2].z), 0.0, -PI / 2.0)
                    }
                } else {
                    Vector3::new(r[2].y.atan2(r[2].z), 0.0, PI / 2.0)
                }
            }
            EulerOrder::ZXY => {
                let sx = r[2].y;
                if sx < 1.0 - EPSILON {
                    if sx > -(1.0 - EPSILON) {
                        Vector3::new(sx.asin(), (-r[2].x).atan2(r[2].z), (-r[0].y).atan2(r[1].y))
                    } else {
                        Vector3::new(-PI / 2.0, r[0].z.atan2(r[0].x), 0.0)
                    }
                } else {
                    Vector3::new(PI / 2.0, r[0].z.atan2(r[0].x), 0.0)
                }
            }
            EulerOrder::ZYX => {
                let sy = r[2].x;
                if sy < 1.0 - EPSILON {
                    if sy > -(1.0 - EPSILON) {
                        Vector3::new(r[2].y.atan2(r[2].z), (-sy).asin(), r[1].x.atan2(r[0].x))
                    } else {
                        Vector3::new(0.0, PI / 2.0, -(r[0].y.atan2(r[1].y)))
                    }
                } else {
                    Vector3::new(0.0, -PI / 2.0, -(r[0].y.atan2(r[1].y)))
                }
            }
        }
    }

    pub fn get_quaternion(&self) -> Quaternion {
        let m = *self;
        let trace = m.rows[0].x + m.rows[1].y + m.rows[2].z;
        let temp: [real; 4];
        if trace > 0.0 {
            let mut s = (trace + 1.0).sqrt();
            let w = s * 0.5;
            s = 0.5 / s;
            temp = [
                (m.rows[2].y - m.rows[1].z) * s,
                (m.rows[0].z - m.rows[2].x) * s,
                (m.rows[1].x - m.rows[0].y) * s,
                w,
            ];
        } else {
            let i = if m.rows[0].x < m.rows[1].y {
                if m.rows[1].y < m.rows[2].z {
                    2
                } else {
                    1
                }
            } else if m.rows[0].x < m.rows[2].z {
                2
            } else {
                0
            };
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let mut s = (m.rows[i][i] - m.rows[j][j] - m.rows[k][k] + 1.0).sqrt();
            let mut t = [0.0; 4];
            t[i] = s * 0.5;
            s = 0.5 / s;
            t[3] = (m.rows[k][j] - m.rows[j][k]) * s;
            t[j] = (m.rows[j][i] + m.rows[i][j]) * s;
            t[k] = (m.rows[k][i] + m.rows[i][k]) * s;
            temp = t;
        }
        Quaternion::new(temp[0], temp[1], temp[2], temp[3])
    }

    pub fn get_rotation_quaternion(&self) -> Quaternion {
        let mut m = self.orthonormalized();
        if m.determinant() < 0.0 {
            m.scale(Vector3::new(-1.0, -1.0, -1.0));
        }
        m.get_quaternion()
    }

    /// Rotates the basis from left: `Basis(axis, angle) * self`.
    pub fn rotated(&self, axis: Vector3, angle: real) -> Self {
        Self::from_axis_angle(axis, angle) * (*self)
    }

    pub fn scaled(&self, scale: Vector3) -> Self {
        let mut m = *self;
        m.scale(scale);
        m
    }

    /// Left-multiplies by the scaling matrix: `M -> S.M`.
    pub fn scale(&mut self, scale: Vector3) {
        self.rows[0] *= scale.x;
        self.rows[1] *= scale.y;
        self.rows[2] *= scale.z;
    }

    /// Right-multiplies by the scaling matrix: `M -> M.S`.
    pub fn scale_local(&mut self, scale: Vector3) {
        self.rows[0] *= scale;
        self.rows[1] *= scale;
        self.rows[2] *= scale;
    }

    pub fn scaled_local(&self, scale: Vector3) -> Self {
        let mut m = *self;
        m.scale_local(scale);
        m
    }

    pub fn slerp(&self, to: Basis, weight: real) -> Self {
        let from_q = Quaternion::from_basis(*self);
        let to_q = Quaternion::from_basis(to);
        let mut b = Basis::from_quaternion(from_q.slerp(to_q, weight));
        b.rows[0] *= lerp(self.rows[0].length(), to.rows[0].length(), weight);
        b.rows[1] *= lerp(self.rows[1].length(), to.rows[1].length(), weight);
        b.rows[2] *= lerp(self.rows[2].length(), to.rows[2].length(), weight);
        b
    }

    pub fn looking_at(target: Vector3, up: Vector3, use_model_front: bool) -> Self {
        let mut v_z = target.normalized();
        if !use_model_front {
            v_z = -v_z;
        }
        let mut v_x = up.cross(v_z);
        if v_x.is_zero_approx() {
            v_x = up.get_any_perpendicular();
        }
        v_x = v_x.normalized();
        let v_y = v_z.cross(v_x);
        Self::from_columns(v_x, v_y, v_z)
    }

    pub fn from_quaternion(q: Quaternion) -> Self {
        let d = q.length_squared();
        let s = 2.0 / d;
        let xs = q.x * s;
        let ys = q.y * s;
        let zs = q.z * s;
        let wx = q.w * xs;
        let wy = q.w * ys;
        let wz = q.w * zs;
        let xx = q.x * xs;
        let xy = q.x * ys;
        let xz = q.x * zs;
        let yy = q.y * ys;
        let yz = q.y * zs;
        let zz = q.z * zs;
        Self::from_rows(
            Vector3::new(1.0 - (yy + zz), xy - wz, xz + wy),
            Vector3::new(xy + wz, 1.0 - (xx + zz), yz - wx),
            Vector3::new(xz - wy, yz + wx, 1.0 - (xx + yy)),
        )
    }
}

impl Mul for Basis {
    type Output = Basis;
    fn mul(self, o: Basis) -> Basis {
        Basis::from_rows(
            Vector3::new(o.tdotx(self.rows[0]), o.tdoty(self.rows[0]), o.tdotz(self.rows[0])),
            Vector3::new(o.tdotx(self.rows[1]), o.tdoty(self.rows[1]), o.tdotz(self.rows[1])),
            Vector3::new(o.tdotx(self.rows[2]), o.tdoty(self.rows[2]), o.tdotz(self.rows[2])),
        )
    }
}

impl MulAssign for Basis {
    fn mul_assign(&mut self, o: Basis) {
        *self = *self * o;
    }
}

impl Mul<Vector3> for Basis {
    type Output = Vector3;
    fn mul(self, v: Vector3) -> Vector3 {
        self.xform(v)
    }
}

impl fmt::Display for Basis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[X: {}, Y: {}, Z: {}]",
            self.get_column(0),
            self.get_column(1),
            self.get_column(2)
        )
    }
}

impl std::hash::Hash for Basis {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.rows[0].hash(state);
        self.rows[1].hash(state);
        self.rows[2].hash(state);
    }
}

/// A rotation quaternion `(x, y, z, w)` matching `core/math/quaternion.h`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion {
    pub x: real,
    pub y: real,
    pub z: real,
    pub w: real,
}

impl Default for Quaternion {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quaternion {
    pub const IDENTITY: Quaternion = Quaternion { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    pub const fn new(x: real, y: real, z: real, w: real) -> Self {
        Self { x, y, z, w }
    }

    pub fn from_axis_angle(axis: Vector3, angle: real) -> Self {
        let d = axis.length();
        if d == 0.0 {
            return Self::new(0.0, 0.0, 0.0, 0.0);
        }
        let sin_angle = (angle * 0.5).sin();
        let cos_angle = (angle * 0.5).cos();
        let s = sin_angle / d;
        Self::new(axis.x * s, axis.y * s, axis.z * s, cos_angle)
    }

    pub fn from_basis(b: Basis) -> Self {
        b.get_quaternion()
    }

    pub fn from_euler(euler: Vector3, order: EulerOrder) -> Self {
        Basis::from_euler(euler, order).get_quaternion()
    }

    pub fn get_euler(&self, order: EulerOrder) -> Vector3 {
        Basis::from_quaternion(*self).get_euler(order)
    }

    pub fn angle_to(&self, to: Quaternion) -> real {
        let d = self.dot(to);
        (d * d * 2.0 - 1.0).acos()
    }

    pub fn dot(&self, b: Quaternion) -> real {
        self.x * b.x + self.y * b.y + self.z * b.z + self.w * b.w
    }

    pub fn length_squared(&self) -> real {
        self.dot(*self)
    }

    pub fn length(&self) -> real {
        self.length_squared().sqrt()
    }

    pub fn normalized(&self) -> Self {
        let l = self.length();
        Self::new(self.x / l, self.y / l, self.z / l, self.w / l)
    }

    pub fn is_normalized(&self) -> bool {
        super::is_equal_approx_tolerance(self.length_squared(), 1.0, UNIT_EPSILON)
    }

    pub fn inverse(&self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }

    pub fn get_axis(&self) -> Vector3 {
        if self.w.abs() > 1.0 - CMP_EPSILON {
            return Vector3::new(self.x, self.y, self.z);
        }
        let r = 1.0 / (1.0 - self.w * self.w).sqrt();
        Vector3::new(self.x * r, self.y * r, self.z * r)
    }

    pub fn get_angle(&self) -> real {
        2.0 * self.w.acos()
    }

    pub fn log(&self) -> Quaternion {
        if self.w.abs() > 1.0 - CMP_EPSILON {
            return Quaternion::new(self.x * 2.0, self.y * 2.0, self.z * 2.0, 0.0);
        }
        let src_v = self.get_axis() * self.get_angle();
        Quaternion::new(src_v.x, src_v.y, src_v.z, 0.0)
    }

    pub fn exp(&self) -> Quaternion {
        let src_v = Vector3::new(self.x, self.y, self.z);
        let theta = src_v.length();
        let axis = src_v.normalized();
        if theta < CMP_EPSILON || !axis.is_normalized() {
            return Quaternion::new(0.0, 0.0, 0.0, 1.0);
        }
        Quaternion::from_axis_angle(axis, theta)
    }

    pub fn slerp(&self, to: Quaternion, weight: real) -> Self {
        let mut cosom = self.dot(to);
        let to1;
        if cosom < 0.0 {
            cosom = -cosom;
            to1 = -to;
        } else {
            to1 = to;
        }
        let (scale0, scale1);
        if (1.0 - cosom) > CMP_EPSILON {
            let omega = cosom.acos();
            let sinom = omega.sin();
            scale0 = ((1.0 - weight) * omega).sin() / sinom;
            scale1 = (weight * omega).sin() / sinom;
        } else {
            scale0 = 1.0 - weight;
            scale1 = weight;
        }
        Self::new(
            scale0 * self.x + scale1 * to1.x,
            scale0 * self.y + scale1 * to1.y,
            scale0 * self.z + scale1 * to1.z,
            scale0 * self.w + scale1 * to1.w,
        )
    }

    pub fn slerpni(&self, to: Quaternion, weight: real) -> Self {
        let dot = self.dot(to);
        if dot.abs() > 0.9999 {
            return *self;
        }
        let theta = dot.acos();
        let sin_t = 1.0 / theta.sin();
        let new_factor = (weight * theta).sin() * sin_t;
        let inv_factor = ((1.0 - weight) * theta).sin() * sin_t;
        Self::new(
            inv_factor * self.x + new_factor * to.x,
            inv_factor * self.y + new_factor * to.y,
            inv_factor * self.z + new_factor * to.z,
            inv_factor * self.w + new_factor * to.w,
        )
    }

    pub fn is_equal_approx(&self, other: Quaternion) -> bool {
        is_equal_approx(self.x, other.x)
            && is_equal_approx(self.y, other.y)
            && is_equal_approx(self.z, other.z)
            && is_equal_approx(self.w, other.w)
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }

    /// Spherical cubic interpolation through expmap (upstream `spherical_cubic_interpolate`).
    pub fn spherical_cubic_interpolate(
        &self,
        b: Quaternion,
        pre_a: Quaternion,
        post_b: Quaternion,
        weight: real,
    ) -> Self {
        self.spherical_cubic_impl(b, pre_a, post_b, weight, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spherical_cubic_interpolate_in_time(
        &self,
        b: Quaternion,
        pre_a: Quaternion,
        post_b: Quaternion,
        weight: real,
        b_t: real,
        pre_a_t: real,
        post_b_t: real,
    ) -> Self {
        self.spherical_cubic_impl(b, pre_a, post_b, weight, Some((b_t, pre_a_t, post_b_t)))
    }

    fn spherical_cubic_impl(
        &self,
        b: Quaternion,
        pre_a: Quaternion,
        post_b: Quaternion,
        weight: real,
        times: Option<(real, real, real)>,
    ) -> Self {
        let from_q = Basis::from_quaternion(*self).get_rotation_quaternion();
        let mut pre_q = Basis::from_quaternion(pre_a).get_rotation_quaternion();
        let mut to_q = Basis::from_quaternion(b).get_rotation_quaternion();
        let mut post_q = Basis::from_quaternion(post_b).get_rotation_quaternion();

        if from_q.dot(pre_q).is_sign_negative() {
            pre_q = -pre_q;
        }
        let flip2 = from_q.dot(to_q).is_sign_negative();
        if flip2 {
            to_q = -to_q;
        }
        let flip3 = if flip2 {
            to_q.dot(post_q) <= 0.0
        } else {
            to_q.dot(post_q).is_sign_negative()
        };
        if flip3 {
            post_q = -post_q;
        }

        let blend_q = from_q.slerp(to_q, weight).normalized();
        let ln_from = (blend_q.inverse() * from_q).log();
        let ln_to = (blend_q.inverse() * to_q).log();
        let ln_pre = (blend_q.inverse() * pre_q).log();
        let ln_post = (blend_q.inverse() * post_q).log();

        let interp = |from: real, to: real, pre: real, post: real| match times {
            Some((b_t, pre_a_t, post_b_t)) => {
                super::cubic_interpolate_in_time(from, to, pre, post, weight, b_t, pre_a_t, post_b_t)
            }
            None => super::cubic_interpolate(from, to, pre, post, weight),
        };

        let ln_res = Quaternion::new(
            interp(ln_from.x, ln_to.x, ln_pre.x, ln_post.x),
            interp(ln_from.y, ln_to.y, ln_pre.y, ln_post.y),
            interp(ln_from.z, ln_to.z, ln_pre.z, ln_post.z),
            interp(ln_from.w, ln_to.w, ln_pre.w, ln_post.w),
        );

        blend_q * ln_res.exp()
    }

    pub fn xform(&self, v: Vector3) -> Vector3 {
        let q = *self * Quaternion::new(v.x, v.y, v.z, 0.0) * self.inverse();
        Vector3::new(q.x, q.y, q.z)
    }
}

impl std::ops::Neg for Quaternion {
    type Output = Quaternion;
    fn neg(self) -> Quaternion {
        Quaternion::new(-self.x, -self.y, -self.z, -self.w)
    }
}

impl Mul for Quaternion {
    type Output = Quaternion;
    fn mul(self, q: Quaternion) -> Quaternion {
        Quaternion::new(
            self.w * q.x + self.x * q.w + self.y * q.z - self.z * q.y,
            self.w * q.y + self.y * q.w + self.z * q.x - self.x * q.z,
            self.w * q.z + self.z * q.w + self.x * q.y - self.y * q.x,
            self.w * q.w - self.x * q.x - self.y * q.y - self.z * q.z,
        )
    }
}

impl Mul<Vector3> for Quaternion {
    type Output = Vector3;
    fn mul(self, v: Vector3) -> Vector3 {
        self.xform(v)
    }
}

impl fmt::Display for Quaternion {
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

impl std::hash::Hash for Quaternion {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
        self.z.to_bits().hash(state);
        self.w.to_bits().hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basis_axis_angle_matches_rotation() {
        let b = Basis::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), PI / 2.0);
        let v = b * Vector3::new(0.0, 0.0, 1.0);
        assert!(v.is_equal_approx(Vector3::new(1.0, 0.0, 0.0)), "{v}");
        assert!(b.is_orthonormal());
        assert!(b.is_conformal());
    }

    #[test]
    fn basis_euler_roundtrip_all_orders() {
        let euler = Vector3::new(0.3, -0.7, 1.1);
        for order in [
            EulerOrder::XYZ,
            EulerOrder::XZY,
            EulerOrder::YXZ,
            EulerOrder::YZX,
            EulerOrder::ZXY,
            EulerOrder::ZYX,
        ] {
            let b = Basis::from_euler(euler, order);
            let back = b.get_euler(order);
            let b2 = Basis::from_euler(back, order);
            assert!(b.is_equal_approx(b2), "{order:?}: {back}");
        }
    }

    #[test]
    fn basis_inverse_roundtrip() {
        let b = Basis::from_euler(Vector3::new(0.2, 0.4, -0.1), EulerOrder::XYZ)
            .scaled(Vector3::new(2.0, 3.0, 4.0));
        let inv = b.affine_inverse();
        let v = Vector3::new(1.0, -2.0, 3.0);
        assert!((inv * (b * v)).is_equal_approx(v));
        assert!((b.determinant() - 24.0).abs() < 1e-4);
    }

    #[test]
    fn quaternion_basis_conversion() {
        let q = Quaternion::from_axis_angle(Vector3::new(1.0, 2.0, 3.0), 0.9);
        let b = Basis::from_quaternion(q);
        let back = b.get_quaternion();
        assert!(q.is_equal_approx(back) || q.is_equal_approx(-back), "{q} vs {back}");
        assert!(q.is_normalized());
        assert!((q.length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn quaternion_slerp_endpoints() {
        let a = Quaternion::IDENTITY;
        let b = Quaternion::from_axis_angle(Vector3::new(0.0, 0.0, 1.0), PI / 2.0);
        assert!(a.slerp(b, 0.0).is_equal_approx(a));
        let half = a.slerp(b, 0.5);
        let expected = Quaternion::from_axis_angle(Vector3::new(0.0, 0.0, 1.0), PI / 4.0);
        assert!(half.is_equal_approx(expected) || half.is_equal_approx(-expected), "{half}");
    }

    #[test]
    fn quaternion_log_exp_roundtrip() {
        let q = Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), 0.5).normalized();
        let r = q.log().exp();
        assert!(q.is_equal_approx(r), "{q} vs {r}");
    }

    #[test]
    fn looking_at_points_forward() {
        let b = Basis::looking_at(Vector3::new(0.0, 0.0, -5.0), Vector3::UP, false);
        let fwd = b * Vector3::new(0.0, 0.0, -1.0);
        assert!(fwd.is_equal_approx(Vector3::new(0.0, 0.0, -1.0)), "{fwd}");
        assert!(b.is_orthonormal());
    }

    #[test]
    fn scale_decomposition() {
        // `scaled_local` is the M -> M.S form, so the column scales are exact.
        let b = Basis::from_euler(Vector3::new(0.0, 0.6, 0.0), EulerOrder::XYZ)
            .scaled_local(Vector3::new(1.0, 2.0, 3.0));
        let s = b.get_scale();
        assert!(s.is_equal_approx(Vector3::new(1.0, 2.0, 3.0)), "{s}");
    }

    #[test]
    fn slerp_preserves_scale() {
        let a = Basis::from_axis_angle(Vector3::UP, 0.1).scaled(Vector3::new(2.0, 2.0, 2.0));
        let b = Basis::from_axis_angle(Vector3::UP, 0.5).scaled(Vector3::new(4.0, 4.0, 4.0));
        let m = a.slerp(b, 0.5);
        assert!((m.rows[0].length() - 3.0).abs() < 1e-4);
    }
}
