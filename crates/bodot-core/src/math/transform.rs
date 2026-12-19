//! `Transform2D` and `Transform3D`, mirroring `core/math/transform_2d.*` and
//! `transform_3d.*`.

use super::{
    clamp, fmt_real, is_equal_approx, real, sign, Basis, Quaternion, Vector2, Vector3,
};
use std::fmt;
use std::ops::{Mul, MulAssign};

/// A 2D affine transform stored as three column vectors (`core/math/transform_2d.h`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2D {
    pub columns: [Vector2; 3],
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2D {
    pub const IDENTITY: Transform2D = Transform2D {
        columns: [
            Vector2 { x: 1.0, y: 0.0 },
            Vector2 { x: 0.0, y: 1.0 },
            Vector2 { x: 0.0, y: 0.0 },
        ],
    };

    pub const fn from_columns(x: Vector2, y: Vector2, origin: Vector2) -> Self {
        Self { columns: [x, y, origin] }
    }

    pub fn new(rotation: real, position: Vector2) -> Self {
        let (c, s) = (rotation.cos(), rotation.sin());
        Self::from_columns(Vector2::new(c, s), Vector2::new(-s, c), position)
    }

    pub fn get_origin(self) -> Vector2 {
        self.columns[2]
    }

    pub fn set_origin(&mut self, origin: Vector2) {
        self.columns[2] = origin;
    }

    #[inline]
    pub fn tdotx(self, v: Vector2) -> real {
        self.columns[0].x * v.x + self.columns[1].x * v.y
    }

    #[inline]
    pub fn tdoty(self, v: Vector2) -> real {
        self.columns[0].y * v.x + self.columns[1].y * v.y
    }

    pub fn xform(self, v: Vector2) -> Vector2 {
        Vector2::new(
            self.tdotx(v) + self.columns[2].x,
            self.tdoty(v) + self.columns[2].y,
        )
    }

    pub fn xform_inv(self, v: Vector2) -> Vector2 {
        let d = v - self.columns[2];
        Vector2::new(self.columns[0].dot(d), self.columns[1].dot(d))
    }

    pub fn basis_xform(self, v: Vector2) -> Vector2 {
        Vector2::new(self.tdotx(v), self.tdoty(v))
    }

    pub fn basis_xform_inv(self, v: Vector2) -> Vector2 {
        Vector2::new(self.columns[0].dot(v), self.columns[1].dot(v))
    }

    pub fn determinant(self) -> real {
        self.columns[0].x * self.columns[1].y - self.columns[0].y * self.columns[1].x
    }

    pub fn get_rotation(self) -> real {
        self.columns[0].y.atan2(self.columns[0].x)
    }

    pub fn set_rotation(&mut self, rotation: real) {
        let scale = self.get_scale();
        let (cr, sr) = (rotation.cos(), rotation.sin());
        self.columns[0][0] = cr;
        self.columns[0][1] = sr;
        self.columns[1][0] = -sr;
        self.columns[1][1] = cr;
        self.set_scale(scale);
    }

    pub fn get_scale(self) -> Vector2 {
        let det_sign = sign(self.determinant());
        Vector2::new(self.columns[0].length(), det_sign * self.columns[1].length())
    }

    pub fn set_scale(&mut self, scale: Vector2) {
        self.columns[0] = self.columns[0].normalized();
        self.columns[1] = self.columns[1].normalized();
        self.columns[0] *= scale.x;
        self.columns[1] *= scale.y;
    }

    pub fn get_skew(self) -> real {
        let det = self.determinant();
        self.columns[0]
            .normalized()
            .dot(sign(det) * self.columns[1].normalized())
            .acos()
            - std::f32::consts::PI * 0.5
    }

    pub fn set_skew(&mut self, angle: real) {
        let det = self.determinant();
        self.columns[1] = sign(det)
            * self.columns[0]
                .rotated(std::f32::consts::PI * 0.5 + angle)
                .normalized()
            * self.columns[1].length();
    }

    pub fn inverse(self) -> Self {
        let mut inv = self;
        let tmp = inv.columns[0][1];
        inv.columns[0][1] = inv.columns[1][0];
        inv.columns[1][0] = tmp;
        inv.columns[2] = self.basis_xform(-self.columns[2]);
        inv
    }

    pub fn affine_inverse(self) -> Self {
        let det = self.determinant();
        let idet = 1.0 / det;
        let mut inv = self;
        let tmp = inv.columns[0][0];
        inv.columns[0][0] = inv.columns[1][1];
        inv.columns[1][1] = tmp;
        inv.columns[0] *= Vector2::new(idet, -idet);
        inv.columns[1] *= Vector2::new(-idet, idet);
        // Upstream computes the origin with the already-inverted basis.
        inv.columns[2] = inv.basis_xform(-self.columns[2]);
        inv
    }

    pub fn orthonormalized(self) -> Self {
        let mut t = self;
        let mut x = t.columns[0];
        let mut y = t.columns[1];
        x = x.normalized();
        y = (y - x * x.dot(y)).normalized();
        t.columns[0] = x;
        t.columns[1] = y;
        t
    }

    pub fn is_conformal(self) -> bool {
        if is_equal_approx(self.columns[0][0], self.columns[1][1])
            && is_equal_approx(self.columns[0][1], -self.columns[1][0])
        {
            return true;
        }
        if is_equal_approx(self.columns[0][0], -self.columns[1][1])
            && is_equal_approx(self.columns[0][1], self.columns[1][0])
        {
            return true;
        }
        false
    }

    pub fn is_equal_approx(self, other: Transform2D) -> bool {
        self.columns[0].is_equal_approx(other.columns[0])
            && self.columns[1].is_equal_approx(other.columns[1])
            && self.columns[2].is_equal_approx(other.columns[2])
    }

    pub fn is_finite(self) -> bool {
        self.columns[0].is_finite() && self.columns[1].is_finite() && self.columns[2].is_finite()
    }

    pub fn interpolate_with(self, other: Transform2D, weight: real) -> Self {
        let p1 = self.get_origin();
        let p2 = other.get_origin();
        let r1 = self.get_rotation();
        let r2 = other.get_rotation();
        let s1 = self.get_scale();
        let s2 = other.get_scale();

        let v1 = Vector2::new(r1.cos(), r1.sin());
        let v2 = Vector2::new(r2.cos(), r2.sin());
        let dot = clamp(v1.dot(v2), -1.0, 1.0);
        let v = if dot > 0.9995 {
            v1.lerp(v2, weight).normalized()
        } else {
            let angle = weight * dot.acos();
            let v3 = (v2 - v1 * dot).normalized();
            v1 * angle.cos() + v3 * angle.sin()
        };
        let mut res = Transform2D::new(v.angle(), p1.lerp(p2, weight));
        res.scale_basis(s1.lerp(s2, weight));
        res
    }

    pub fn looking_at(self, target: Vector2) -> Self {
        let mut ret = Transform2D::new(self.get_rotation(), self.get_origin());
        let target_position = self.affine_inverse().xform(target);
        ret.set_rotation(ret.get_rotation() + (target_position * self.get_scale()).angle());
        ret
    }

    pub fn scale_basis(&mut self, scale: Vector2) {
        self.columns[0][0] *= scale.x;
        self.columns[0][1] *= scale.y;
        self.columns[1][0] *= scale.x;
        self.columns[1][1] *= scale.y;
    }

    pub fn scaled(self, scale: Vector2) -> Self {
        let mut t = self;
        t.scale_basis(scale);
        t.columns[2] *= scale;
        t
    }

    pub fn scaled_local(self, scale: Vector2) -> Self {
        let mut t = self;
        t.columns[0] *= scale.x;
        t.columns[1] *= scale.y;
        t
    }

    pub fn rotated(self, angle: real) -> Self {
        Transform2D::new(angle, Vector2::ZERO) * self
    }

    pub fn rotated_local(self, angle: real) -> Self {
        self * Transform2D::new(angle, Vector2::ZERO)
    }

    pub fn translated(self, offset: Vector2) -> Self {
        let mut t = self;
        t.columns[2] += offset;
        t
    }

    pub fn translated_local(self, offset: Vector2) -> Self {
        let mut t = self;
        t.columns[2] += self.basis_xform(offset);
        t
    }
}

impl Mul for Transform2D {
    type Output = Transform2D;
    fn mul(self, other: Transform2D) -> Transform2D {
        let mut result = self;
        result.columns[2] = self.xform(other.columns[2]);
        let x0 = self.tdotx(other.columns[0]);
        let x1 = self.tdoty(other.columns[0]);
        let y0 = self.tdotx(other.columns[1]);
        let y1 = self.tdoty(other.columns[1]);
        result.columns[0][0] = x0;
        result.columns[0][1] = x1;
        result.columns[1][0] = y0;
        result.columns[1][1] = y1;
        result
    }
}

impl MulAssign for Transform2D {
    fn mul_assign(&mut self, other: Transform2D) {
        *self = *self * other;
    }
}

impl Mul<Vector2> for Transform2D {
    type Output = Vector2;
    fn mul(self, v: Vector2) -> Vector2 {
        self.xform(v)
    }
}

impl fmt::Display for Transform2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[X: ({}, {}), Y: ({}, {}), O: ({}, {})]",
            fmt_real(self.columns[0].x),
            fmt_real(self.columns[0].y),
            fmt_real(self.columns[1].x),
            fmt_real(self.columns[1].y),
            fmt_real(self.columns[2].x),
            fmt_real(self.columns[2].y)
        )
    }
}

/// A 3D affine transform (`core/math/transform_3d.h`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform3D {
    pub basis: Basis,
    pub origin: Vector3,
}

impl Default for Transform3D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform3D {
    pub const IDENTITY: Transform3D = Transform3D {
        basis: Basis::IDENTITY,
        origin: Vector3 { x: 0.0, y: 0.0, z: 0.0 },
    };

    pub const fn new(basis: Basis, origin: Vector3) -> Self {
        Self { basis, origin }
    }

    /// The affine transform as a 4x4 matrix (`Transform3D::as_projection`).
    pub fn as_projection(self) -> super::Projection {
        let rows = &self.basis.rows;
        super::Projection {
            columns: [
                super::Vector4::new(rows[0].x, rows[1].x, rows[2].x, 0.0),
                super::Vector4::new(rows[0].y, rows[1].y, rows[2].y, 0.0),
                super::Vector4::new(rows[0].z, rows[1].z, rows[2].z, 0.0),
                super::Vector4::new(self.origin.x, self.origin.y, self.origin.z, 1.0),
            ],
        }
    }

    pub fn xform(self, v: Vector3) -> Vector3 {
        self.basis.xform(v) + self.origin
    }

    pub fn xform_inv(self, v: Vector3) -> Vector3 {
        self.basis.xform_inv(v - self.origin)
    }

    pub fn determinant(self) -> real {
        self.basis.determinant()
    }

    pub fn inverse(self) -> Self {
        let b = self.basis.transposed();
        Self::new(b, -b.xform(self.origin))
    }

    pub fn affine_inverse(self) -> Self {
        let b = self.basis.affine_inverse();
        Self::new(b, -b.xform(self.origin))
    }

    pub fn orthonormalized(self) -> Self {
        Self::new(self.basis.orthonormalized(), self.origin)
    }

    pub fn is_equal_approx(self, other: Transform3D) -> bool {
        self.basis.is_equal_approx(other.basis) && self.origin.is_equal_approx(other.origin)
    }

    pub fn is_finite(self) -> bool {
        self.basis.is_finite() && self.origin.is_finite()
    }

    pub fn interpolate_with(self, other: Transform3D, weight: real) -> Self {
        let b1 = self.basis.orthonormalized();
        let b2 = other.basis.orthonormalized();
        let q = Quaternion::from_basis(b1).slerp(Quaternion::from_basis(b2), weight).normalized();
        let s = self.basis.get_scale().lerp(other.basis.get_scale(), weight);
        Self::new(Basis::from_quaternion(q).scaled(s), self.origin.lerp(other.origin, weight))
    }

    pub fn looking_at(self, target: Vector3, up: Vector3, use_model_front: bool) -> Self {
        Self::new(
            Basis::looking_at(target - self.origin, up, use_model_front),
            self.origin,
        )
    }

    pub fn rotated(self, axis: Vector3, angle: real) -> Self {
        Self::new(self.basis.rotated(axis, angle), self.origin)
    }

    pub fn rotated_local(self, axis: Vector3, angle: real) -> Self {
        Self::new(self.basis * Basis::from_axis_angle(axis, angle), self.origin)
    }

    pub fn scaled(self, scale: Vector3) -> Self {
        Self::new(self.basis.scaled(scale), self.origin)
    }

    pub fn scaled_local(self, scale: Vector3) -> Self {
        Self::new(self.basis.scaled_local(scale), self.origin)
    }

    pub fn translated(self, offset: Vector3) -> Self {
        Self::new(self.basis, self.origin + offset)
    }

    pub fn translated_local(self, offset: Vector3) -> Self {
        Self::new(self.basis, self.origin + self.basis.xform(offset))
    }
}

impl Mul for Transform3D {
    type Output = Transform3D;
    fn mul(self, other: Transform3D) -> Transform3D {
        Self::new(self.basis * other.basis, self.xform(other.origin))
    }
}

impl Mul<Vector3> for Transform3D {
    type Output = Vector3;
    fn mul(self, v: Vector3) -> Vector3 {
        self.xform(v)
    }
}

impl fmt::Display for Transform3D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[X: {}, Y: {}, Z: {}, O: {}]",
            self.basis.get_column(0),
            self.basis.get_column(1),
            self.basis.get_column(2),
            self.origin
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform2d_roundtrip() {
        let t = Transform2D::new(0.7, Vector2::new(3.0, -2.0)).scaled(Vector2::new(2.0, 0.5));
        let v = Vector2::new(1.5, -4.0);
        let back = t.affine_inverse().xform(t.xform(v));
        assert!(back.is_equal_approx(v), "{back}");
        assert!(t.affine_inverse().xform(t.get_origin()).is_zero_approx());
    }

    #[test]
    fn transform2d_composition() {
        let a = Transform2D::new(0.3, Vector2::new(1.0, 2.0));
        let b = Transform2D::new(-0.9, Vector2::new(-3.0, 0.5));
        let v = Vector2::new(2.0, 1.0);
        assert!((a * b).xform(v).is_equal_approx(a.xform(b.xform(v))));
    }

    #[test]
    fn transform2d_rotation_scale_skew() {
        let t = Transform2D::new(0.5, Vector2::ZERO);
        assert!((t.get_rotation() - 0.5).abs() < 1e-5);
        let s = Transform2D::new(0.0, Vector2::ZERO).scaled(Vector2::new(2.0, 3.0));
        assert!(s.get_scale().is_equal_approx(Vector2::new(2.0, 3.0)), "{}", s.get_scale());
        assert!((s.get_skew()).abs() < 1e-5);
        assert!(!s.is_conformal());
        let uniform = Transform2D::new(0.4, Vector2::ZERO).scaled(Vector2::new(2.0, 2.0));
        assert!(uniform.is_conformal());
        assert!((uniform.get_rotation() - 0.4).abs() < 1e-5);
    }

    #[test]
    fn transform3d_roundtrip_and_composition() {
        let t = Transform3D::new(
            Basis::from_euler(Vector3::new(0.2, 0.5, -0.1), super::super::EulerOrder::XYZ),
            Vector3::new(1.0, -2.0, 3.0),
        );
        let v = Vector3::new(0.5, 1.5, -2.5);
        assert!(t.affine_inverse().xform(t.xform(v)).is_equal_approx(v));
        let u = Transform3D::new(Basis::from_axis_angle(Vector3::UP, 0.3), Vector3::new(0.0, 1.0, 0.0));
        assert!((t * u).xform(v).is_equal_approx(t.xform(u.xform(v))));
    }

    #[test]
    fn transform3d_interpolation_midpoint() {
        let a = Transform3D::IDENTITY;
        let b = Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, 1.0).scaled(Vector3::new(2.0, 2.0, 2.0)),
            Vector3::new(2.0, 0.0, 0.0),
        );
        let m = a.interpolate_with(b, 0.5);
        assert!(m.origin.is_equal_approx(Vector3::new(1.0, 0.0, 0.0)));
        assert!((m.basis.get_scale().x - 1.5).abs() < 1e-4);
    }
}
