//! `AABB`, `Plane` and `Projection`, mirroring `core/math/aabb.*`,
//! `plane.*` and `projection.*`.

use super::{
    clamp, fmt_real, is_equal_approx, is_zero_approx, real, sign, Basis, Transform3D, Vector2,
    Vector3, Vector4, CMP_EPSILON,
};
use std::fmt;

/// An axis-aligned bounding box (`core/math/aabb.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aabb {
    pub position: Vector3,
    pub size: Vector3,
}

impl Aabb {
    pub const fn new(position: Vector3, size: Vector3) -> Self {
        Self { position, size }
    }

    pub fn abs(self) -> Self {
        let mut ret = self;
        ret.position += ret.size.min(Vector3::ZERO);
        ret.size = ret.size.abs();
        ret
    }

    pub fn encloses(self, b: Aabb) -> bool {
        b.position.x >= self.position.x
            && b.position.y >= self.position.y
            && b.position.z >= self.position.z
            && (b.position.x + b.size.x) <= (self.position.x + self.size.x)
            && (b.position.y + b.size.y) <= (self.position.y + self.size.y)
            && (b.position.z + b.size.z) <= (self.position.z + self.size.z)
    }

    pub fn expand(self, to: Vector3) -> Self {
        let mut r = self;
        r.expand_to(to);
        r
    }

    pub fn expand_to(&mut self, to: Vector3) {
        let mut begin = self.position;
        let mut end = self.position + self.size;
        for i in 0..3 {
            if to[i] < begin[i] {
                begin[i] = to[i];
            }
            if to[i] > end[i] {
                end[i] = to[i];
            }
        }
        self.position = begin;
        self.size = end - begin;
    }

    pub fn get_center(self) -> Vector3 {
        self.position + self.size * 0.5
    }

    pub fn get_endpoint(self, point: i32) -> Vector3 {
        let mut ret = self.position;
        if point & 1 != 0 {
            ret.x += self.size.x;
        }
        if point & 2 != 0 {
            ret.y += self.size.y;
        }
        if point & 4 != 0 {
            ret.z += self.size.z;
        }
        ret
    }

    // Upstream `AABB::get_longest_axis` assigns the same axis in both branches.
    #[allow(clippy::if_same_then_else)]
    pub fn get_longest_axis(self) -> Vector3 {
        let mut axis = Vector3::new(1.0, 0.0, 0.0);
        if self.size.x < self.size.y {
            axis = Vector3::new(0.0, 1.0, 0.0);
        }
        if axis.y == 1.0 && self.size.y < self.size.z {
            axis = Vector3::new(0.0, 0.0, 1.0);
        } else if self.size.x < self.size.z {
            axis = Vector3::new(0.0, 0.0, 1.0);
        }
        axis
    }

    pub fn get_longest_axis_index(self) -> usize {
        self.size.max_axis_index()
    }

    pub fn get_longest_axis_size(self) -> real {
        self.size[self.get_longest_axis_index()]
    }

    #[allow(clippy::if_same_then_else)]
    pub fn get_shortest_axis(self) -> Vector3 {
        let mut axis = Vector3::new(1.0, 0.0, 0.0);
        if self.size.x > self.size.y {
            axis = Vector3::new(0.0, 1.0, 0.0);
        }
        if axis.y == 1.0 && self.size.y > self.size.z {
            axis = Vector3::new(0.0, 0.0, 1.0);
        } else if self.size.x > self.size.z {
            axis = Vector3::new(0.0, 0.0, 1.0);
        }
        axis
    }

    pub fn get_shortest_axis_index(self) -> usize {
        self.size.min_axis_index()
    }

    pub fn get_shortest_axis_size(self) -> real {
        self.size[self.get_shortest_axis_index()]
    }

    pub fn get_support(self, direction: Vector3) -> Vector3 {
        let mut half = Vector3::ZERO;
        if direction.x > 0.0 {
            half.x = self.size.x;
        }
        if direction.y > 0.0 {
            half.y = self.size.y;
        }
        if direction.z > 0.0 {
            half.z = self.size.z;
        }
        self.position + half
    }

    pub fn get_volume(self) -> real {
        self.size.x * self.size.y * self.size.z
    }

    pub fn grow(self, by: real) -> Self {
        let mut r = self;
        r.grow_by(by);
        r
    }

    pub fn grow_by(&mut self, by: real) {
        self.position -= Vector3::new(by, by, by);
        self.size += Vector3::new(by, by, by) * 2.0;
    }

    pub fn has_point(self, point: Vector3) -> bool {
        for i in 0..3 {
            if point[i] < self.position[i] {
                return false;
            }
            if point[i] >= (self.position[i] + self.size[i]) {
                return false;
            }
        }
        true
    }

    pub fn has_surface(self) -> bool {
        self.size.x > 0.0 || self.size.y > 0.0 || self.size.z > 0.0
    }

    pub fn has_volume(self) -> bool {
        self.size.x > 0.0 && self.size.y > 0.0 && self.size.z > 0.0
    }

    pub fn intersection(self, b: Aabb) -> Self {
        let src_min = self.position;
        let src_max = self.position + self.size;
        let dst_min = b.position;
        let dst_max = b.position + b.size;

        let mut min = Vector3::ZERO;
        let mut max = Vector3::ZERO;
        for i in 0..3 {
            if src_min[i] > dst_max[i] || src_max[i] < dst_min[i] {
                return Aabb::default();
            }
            min[i] = if src_min[i] > dst_min[i] {
                src_min[i]
            } else {
                dst_min[i]
            };
            max[i] = if src_max[i] < dst_max[i] {
                src_max[i]
            } else {
                dst_max[i]
            };
        }
        Aabb::new(min, max - min)
    }

    pub fn intersects(self, b: Aabb, include_borders: bool) -> bool {
        for i in 0..3 {
            if include_borders {
                if self.position[i] > (b.position[i] + b.size[i])
                    || (self.position[i] + self.size[i]) < b.position[i]
                {
                    return false;
                }
            } else if self.position[i] >= (b.position[i] + b.size[i])
                || (self.position[i] + self.size[i]) <= b.position[i]
            {
                return false;
            }
        }
        true
    }

    pub fn intersects_plane(self, plane: Plane) -> bool {
        let half_extents = self.size * 0.5;
        let center = self.position + half_extents;
        plane.distance_to(center)
            <= half_extents.x * plane.normal.x.abs()
                + half_extents.y * plane.normal.y.abs()
                + half_extents.z * plane.normal.z.abs()
    }

    /// Slab test. `inside` reports whether the ray origin is inside the box.
    pub fn find_intersects_ray(
        self,
        from: Vector3,
        dir: Vector3,
    ) -> Option<(bool, Vector3, Vector3)> {
        let end = self.position + self.size;
        let mut tmin = -1e20;
        let mut tmax = 1e20;
        let mut axis = 0usize;

        for i in 0..3 {
            if dir[i] == 0.0 {
                if from[i] < self.position[i] || from[i] > end[i] {
                    return None;
                }
            } else {
                let mut t1 = (self.position[i] - from[i]) / dir[i];
                let mut t2 = (end[i] - from[i]) / dir[i];
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                if t1 >= tmin {
                    tmin = t1;
                    axis = i;
                }
                if t2 < tmax {
                    if t2 < 0.0 {
                        return None;
                    }
                    tmax = t2;
                }
                if tmin > tmax {
                    return None;
                }
            }
        }

        let inside = tmin < 0.0;
        let mut point = from + dir * tmin;
        point[axis] = if dir[axis] >= 0.0 {
            self.position[axis]
        } else {
            end[axis]
        };
        let mut normal = Vector3::ZERO;
        normal[axis] = if dir[axis] >= 0.0 { -1.0 } else { 1.0 };
        Some((inside, point, normal))
    }

    pub fn intersects_ray(self, from: Vector3, dir: Vector3) -> Option<(Vector3, Vector3)> {
        self.find_intersects_ray(from, dir).map(|(_, p, n)| (p, n))
    }

    pub fn intersects_segment(self, from: Vector3, to: Vector3) -> Option<(Vector3, Vector3)> {
        let mut tmin: real = 0.0;
        let mut tmax: real = 1.0;
        let mut axis = 0usize;
        let mut axis_sign: real = 0.0;

        for i in 0..3 {
            let seg_from = from[i];
            let seg_to = to[i];
            let box_begin = self.position[i];
            let box_end = box_begin + self.size[i];
            let (cmin, cmax, csign);
            if seg_from < seg_to {
                if seg_from > box_end || seg_to < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to > box_end {
                    (box_end - seg_from) / length
                } else {
                    1.0
                };
                csign = -1.0;
            } else {
                if seg_to > box_end || seg_from < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from > box_end {
                    (box_end - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    1.0
                };
                csign = 1.0;
            }
            if cmin > tmin {
                tmin = cmin;
                axis = i;
                axis_sign = csign;
            }
            if cmax < tmax {
                tmax = cmax;
            }
            if tmax < tmin {
                return None;
            }
        }

        let rel = to - from;
        let mut normal = Vector3::ZERO;
        normal[axis] = axis_sign;
        Some((from + rel * tmin, normal))
    }

    /// `AABB::transform`: the AABB enclosing the eight transformed corners.
    pub fn transformed(self, transform: super::Transform3D) -> Aabb {
        let corners = [
            self.position,
            self.position + Vector3::new(self.size.x, 0.0, 0.0),
            self.position + Vector3::new(0.0, self.size.y, 0.0),
            self.position + Vector3::new(0.0, 0.0, self.size.z),
            self.position + Vector3::new(self.size.x, self.size.y, 0.0),
            self.position + Vector3::new(self.size.x, 0.0, self.size.z),
            self.position + Vector3::new(0.0, self.size.y, self.size.z),
            self.position + self.size,
        ];
        let mut first = transform.xform(corners[0]);
        let mut min = first;
        let mut max = first;
        for corner in &corners[1..] {
            let point = transform.xform(*corner);
            min = Vector3::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z));
            max = Vector3::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z));
        }
        first = min;
        Aabb::new(first, max - min)
    }

    pub fn is_equal_approx(self, b: Aabb) -> bool {
        self.position.is_equal_approx(b.position) && self.size.is_equal_approx(b.size)
    }

    pub fn is_finite(self) -> bool {
        self.position.is_finite() && self.size.is_finite()
    }

    pub fn merge(self, b: Aabb) -> Self {
        let mut r = self;
        r.merge_with(b);
        r
    }

    pub fn merge_with(&mut self, b: Aabb) {
        self.expand_to(b.position);
        self.expand_to(b.position + b.size);
    }
}

impl fmt::Display for Aabb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[P: ({}, {}, {}), S: ({}, {}, {})]",
            fmt_real(self.position.x),
            fmt_real(self.position.y),
            fmt_real(self.position.z),
            fmt_real(self.size.x),
            fmt_real(self.size.y),
            fmt_real(self.size.z)
        )
    }
}

/// A plane in Hessian form: `normal · x = d` (`core/math/plane.h`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Vector3,
    pub d: real,
}

impl Default for Plane {
    fn default() -> Self {
        Self {
            normal: Vector3::new(0.0, 0.0, 0.0),
            d: 0.0,
        }
    }
}

impl Plane {
    pub const fn new(normal: Vector3, d: real) -> Self {
        Self { normal, d }
    }

    pub fn from_coefficients(a: real, b: real, c: real, d: real) -> Self {
        Self::new(Vector3::new(a, b, c), d)
    }

    /// Plane through three points (`Plane(p1, p2, p3)`).
    pub fn from_points(p1: Vector3, p2: Vector3, p3: Vector3) -> Self {
        let normal = (p1 - p3).cross(p1 - p2).normalized();
        Self::new(normal, normal.dot(p1))
    }

    pub fn normalized(self) -> Self {
        let l = self.normal.length();
        if l == 0.0 {
            self
        } else {
            Self::new(self.normal / l, self.d / l)
        }
    }

    pub fn distance_to(self, point: Vector3) -> real {
        self.normal.dot(point) - self.d
    }

    pub fn get_center(self) -> Vector3 {
        self.normal * self.d
    }

    pub fn has_point(self, point: Vector3, tolerance: real) -> bool {
        self.distance_to(point) <= tolerance
    }

    pub fn is_point_over(self, point: Vector3) -> bool {
        self.distance_to(point) > 0.0
    }

    pub fn project(self, point: Vector3) -> Vector3 {
        point - self.normal * self.distance_to(point)
    }

    pub fn intersect_3(self, b: Plane, c: Plane) -> Option<Vector3> {
        let denom = self.normal.cross(b.normal).dot(c.normal);
        if is_zero_approx(denom) {
            return None;
        }
        Some(
            (b.normal.cross(c.normal) * self.d
                + c.normal.cross(self.normal) * b.d
                + self.normal.cross(b.normal) * c.d)
                / denom,
        )
    }

    pub fn intersects_ray(self, from: Vector3, dir: Vector3) -> Option<Vector3> {
        let den = self.normal.dot(dir);
        if is_zero_approx(den) {
            return None;
        }
        let mut dist = (self.normal.dot(from) - self.d) / den;
        if dist > CMP_EPSILON {
            return None;
        }
        dist = -dist;
        Some(from + dir * dist)
    }

    pub fn intersects_segment(self, begin: Vector3, end: Vector3) -> Option<Vector3> {
        let segment = end - begin;
        let den = self.normal.dot(segment);
        if is_zero_approx(den) {
            return None;
        }
        let dist = (self.normal.dot(begin) - self.d) / den;
        if !(-CMP_EPSILON..=(1.0 + CMP_EPSILON)).contains(&dist) {
            return None;
        }
        Some(begin + segment * dist)
    }

    pub fn is_equal_approx(self, b: Plane) -> bool {
        self.normal.is_equal_approx(b.normal) && is_equal_approx(self.d, b.d)
    }

    pub fn is_finite(self) -> bool {
        self.normal.is_finite() && self.d.is_finite()
    }
}

impl fmt::Display for Plane {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[N: {}, D: {}]", self.normal, fmt_real(self.d))
    }
}

/// Clip-space plane indices used by `get_projection_plane`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionPlane {
    Near,
    Far,
    Left,
    Top,
    Right,
    Bottom,
}

/// A 4x4 column-major projection matrix (`core/math/projection.h`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    pub columns: [Vector4; 4],
}

impl Default for Projection {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Projection {
    pub const IDENTITY: Projection = Projection {
        columns: [
            Vector4 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
        ],
    };

    pub const ZERO: Projection = Projection {
        columns: [
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            Vector4 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
        ],
    };

    pub fn create_perspective(
        fovy_degrees: real,
        aspect: real,
        z_near: real,
        z_far: real,
        flip_fov: bool,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_perspective(fovy_degrees, aspect, z_near, z_far, flip_fov);
        proj
    }

    pub fn create_perspective_hmd(
        fovy_degrees: real,
        aspect: real,
        z_near: real,
        z_far: real,
        flip_fov: bool,
        eye: i32,
        intraocular_dist: real,
        convergence_dist: real,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_perspective_hmd(
            fovy_degrees,
            aspect,
            z_near,
            z_far,
            flip_fov,
            eye,
            intraocular_dist,
            convergence_dist,
        );
        proj
    }

    pub fn create_for_hmd(
        eye: i32,
        aspect: real,
        intraocular_dist: real,
        display_width: real,
        display_to_lens: real,
        oversample: real,
        z_near: real,
        z_far: real,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_for_hmd(
            eye,
            aspect,
            intraocular_dist,
            display_width,
            display_to_lens,
            oversample,
            z_near,
            z_far,
        );
        proj
    }

    pub fn create_orthogonal(
        left: real,
        right: real,
        bottom: real,
        top: real,
        znear: real,
        zfar: real,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_orthogonal(left, right, bottom, top, znear, zfar);
        proj
    }

    pub fn create_orthogonal_aspect(
        size: real,
        aspect: real,
        znear: real,
        zfar: real,
        flip_fov: bool,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_orthogonal_aspect(size, aspect, znear, zfar, flip_fov);
        proj
    }

    pub fn create_frustum(
        left: real,
        right: real,
        bottom: real,
        top: real,
        near: real,
        far: real,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_frustum(left, right, bottom, top, near, far);
        proj
    }

    pub fn create_frustum_aspect(
        size: real,
        aspect: real,
        offset: Vector2,
        near: real,
        far: real,
        flip_fov: bool,
    ) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_frustum_aspect(size, aspect, offset, near, far, flip_fov);
        proj
    }

    pub fn create_depth_correction(flip_y: bool, reverse_z: bool, remap_z: bool) -> Self {
        let mut proj = Self::IDENTITY;
        proj.set_depth_correction(flip_y, reverse_z, remap_z);
        proj
    }

    pub fn create_light_atlas_rect(rect: super::Rect2) -> Self {
        let mut m = Self::IDENTITY;
        m.columns[0][0] = rect.size.x;
        m.columns[1][1] = rect.size.y;
        m.columns[3][0] = rect.position.x;
        m.columns[3][1] = rect.position.y;
        m
    }

    pub fn create_fit_aabb(aabb: Aabb) -> Self {
        let mut proj = Self::IDENTITY;
        let min = aabb.position;
        let max = aabb.position + aabb.size;
        proj.columns[0][0] = 2.0 / (max.x - min.x);
        proj.columns[1][1] = 2.0 / (max.y - min.y);
        proj.columns[2][2] = 2.0 / (max.z - min.z);
        proj.columns[3][0] = -(max.x + min.x) / (max.x - min.x);
        proj.columns[3][1] = -(max.y + min.y) / (max.y - min.y);
        proj.columns[3][2] = -(max.z + min.z) / (max.z - min.z);
        proj
    }

    pub fn set_perspective(
        &mut self,
        fovy_degrees: real,
        aspect: real,
        z_near: real,
        z_far: real,
        flip_fov: bool,
    ) {
        let mut fovy = fovy_degrees;
        if flip_fov {
            fovy = Self::get_fovy(fovy, 1.0 / aspect);
        }
        let radians = super::deg_to_rad(fovy / 2.0);
        let delta_z = z_far - z_near;
        let sine = radians.sin();
        if delta_z == 0.0 || sine == 0.0 || aspect == 0.0 {
            return;
        }
        let cotangent = radians.cos() / sine;
        *self = Self::IDENTITY;
        self.columns[0][0] = cotangent / aspect;
        self.columns[1][1] = cotangent;
        self.columns[2][2] = -(z_far + z_near) / delta_z;
        self.columns[2][3] = -1.0;
        self.columns[3][2] = -2.0 * z_near * z_far / delta_z;
        self.columns[3][3] = 0.0;
    }

    pub fn set_perspective_hmd(
        &mut self,
        mut fovy_degrees: real,
        aspect: real,
        z_near: real,
        z_far: real,
        flip_fov: bool,
        eye: i32,
        intraocular_dist: real,
        convergence_dist: real,
    ) {
        if flip_fov {
            fovy_degrees = Self::get_fovy(fovy_degrees, 1.0 / aspect);
        }
        let ymax = z_near * super::deg_to_rad(fovy_degrees / 2.0).tan();
        let xmax = ymax * aspect;
        let frustum_shift = (intraocular_dist / 2.0) * z_near / convergence_dist;
        let (left, right, model_translation) = match eye {
            1 => (
                -xmax + frustum_shift,
                xmax + frustum_shift,
                intraocular_dist / 2.0,
            ),
            2 => (
                -xmax - frustum_shift,
                xmax - frustum_shift,
                -intraocular_dist / 2.0,
            ),
            _ => (-xmax, xmax, 0.0),
        };
        self.set_frustum(left, right, -ymax, ymax, z_near, z_far);
        let mut translation = Self::IDENTITY;
        translation.columns[3][0] = model_translation;
        *self = *self * translation;
    }

    pub fn set_for_hmd(
        &mut self,
        eye: i32,
        aspect: real,
        intraocular_dist: real,
        display_width: real,
        display_to_lens: real,
        oversample: real,
        z_near: real,
        z_far: real,
    ) {
        let mut f1 = (intraocular_dist * 0.5) / display_to_lens;
        let mut f2 = ((display_width - intraocular_dist) * 0.5) / display_to_lens;
        let mut f3 = (display_width / 4.0) / display_to_lens;
        let add = ((f1 + f2) * (oversample - 1.0)) / 2.0;
        f1 += add;
        f2 += add;
        f3 *= oversample;
        f3 /= aspect;
        match eye {
            1 => self.set_frustum(
                -f2 * z_near,
                f1 * z_near,
                -f3 * z_near,
                f3 * z_near,
                z_near,
                z_far,
            ),
            2 => self.set_frustum(
                -f1 * z_near,
                f2 * z_near,
                -f3 * z_near,
                f3 * z_near,
                z_near,
                z_far,
            ),
            _ => {}
        }
    }

    pub fn set_orthogonal(
        &mut self,
        left: real,
        right: real,
        bottom: real,
        top: real,
        znear: real,
        zfar: real,
    ) {
        *self = Self::IDENTITY;
        self.columns[0][0] = 2.0 / (right - left);
        self.columns[3][0] = -((right + left) / (right - left));
        self.columns[1][1] = 2.0 / (top - bottom);
        self.columns[3][1] = -((top + bottom) / (top - bottom));
        self.columns[2][2] = -2.0 / (zfar - znear);
        self.columns[3][2] = -((zfar + znear) / (zfar - znear));
        self.columns[3][3] = 1.0;
    }

    pub fn set_orthogonal_aspect(
        &mut self,
        mut size: real,
        aspect: real,
        znear: real,
        zfar: real,
        flip_fov: bool,
    ) {
        if !flip_fov {
            size *= aspect;
        }
        self.set_orthogonal(
            -size / 2.0,
            size / 2.0,
            -size / aspect / 2.0,
            size / aspect / 2.0,
            znear,
            zfar,
        );
    }

    pub fn set_frustum(
        &mut self,
        left: real,
        right: real,
        bottom: real,
        top: real,
        near: real,
        far: real,
    ) {
        assert!(right > left, "right must be greater than left");
        assert!(top > bottom, "top must be greater than bottom");
        assert!(far > near, "far must be greater than near");
        let x = 2.0 * near / (right - left);
        let y = 2.0 * near / (top - bottom);
        let a = (right + left) / (right - left);
        let b = (top + bottom) / (top - bottom);
        let c = -(far + near) / (far - near);
        let d = -2.0 * far * near / (far - near);
        *self = Self::ZERO;
        self.columns[0][0] = x;
        self.columns[1][1] = y;
        self.columns[2][0] = a;
        self.columns[2][1] = b;
        self.columns[2][2] = c;
        self.columns[2][3] = -1.0;
        self.columns[3][2] = d;
        self.columns[3][3] = 0.0;
    }

    pub fn set_frustum_aspect(
        &mut self,
        mut size: real,
        aspect: real,
        offset: Vector2,
        near: real,
        far: real,
        flip_fov: bool,
    ) {
        if !flip_fov {
            size *= aspect;
        }
        self.set_frustum(
            -size / 2.0 + offset.x,
            size / 2.0 + offset.x,
            -size / aspect / 2.0 + offset.y,
            size / aspect / 2.0 + offset.y,
            near,
            far,
        );
    }

    pub fn set_depth_correction(&mut self, flip_y: bool, reverse_z: bool, remap_z: bool) {
        *self = Self::IDENTITY;
        self.columns[1][1] = if flip_y { -1.0 } else { 1.0 };
        self.columns[2][2] = if remap_z {
            if reverse_z {
                -0.5
            } else {
                0.5
            }
        } else if reverse_z {
            -1.0
        } else {
            1.0
        };
        self.columns[3][2] = if remap_z { 0.5 } else { 0.0 };
    }

    pub fn xform(&self, v: Vector4) -> Vector4 {
        Vector4::new(
            self.columns[0][0] * v.x
                + self.columns[1][0] * v.y
                + self.columns[2][0] * v.z
                + self.columns[3][0] * v.w,
            self.columns[0][1] * v.x
                + self.columns[1][1] * v.y
                + self.columns[2][1] * v.z
                + self.columns[3][1] * v.w,
            self.columns[0][2] * v.x
                + self.columns[1][2] * v.y
                + self.columns[2][2] * v.z
                + self.columns[3][2] * v.w,
            self.columns[0][3] * v.x
                + self.columns[1][3] * v.y
                + self.columns[2][3] * v.z
                + self.columns[3][3] * v.w,
        )
    }

    pub fn xform_inv(&self, v: Vector4) -> Vector4 {
        Vector4::new(
            self.columns[0][0] * v.x
                + self.columns[0][1] * v.y
                + self.columns[0][2] * v.z
                + self.columns[0][3] * v.w,
            self.columns[1][0] * v.x
                + self.columns[1][1] * v.y
                + self.columns[1][2] * v.z
                + self.columns[1][3] * v.w,
            self.columns[2][0] * v.x
                + self.columns[2][1] * v.y
                + self.columns[2][2] * v.z
                + self.columns[2][3] * v.w,
            self.columns[3][0] * v.x
                + self.columns[3][1] * v.y
                + self.columns[3][2] * v.z
                + self.columns[3][3] * v.w,
        )
    }

    pub fn determinant(&self) -> real {
        // Expand along the first row of the row-major representation.
        let m = |r: usize, c: usize| self.columns[c][r];
        let mut det = 0.0;
        for c in 0..4 {
            let mut minor = [[0.0; 3]; 3];
            let mut mi = 0;
            for r in 1..4 {
                let mut mj = 0;
                for cc in 0..4 {
                    if cc == c {
                        continue;
                    }
                    minor[mi][mj] = m(r, cc);
                    mj += 1;
                }
                mi += 1;
            }
            let d3 = minor[0][0] * (minor[1][1] * minor[2][2] - minor[2][1] * minor[1][2])
                - minor[0][1] * (minor[1][0] * minor[2][2] - minor[1][2] * minor[2][0])
                + minor[0][2] * (minor[1][0] * minor[2][1] - minor[1][1] * minor[2][0]);
            let sign = if c % 2 == 0 { 1.0 } else { -1.0 };
            det += sign * m(0, c) * d3;
        }
        det
    }

    /// General inverse via Gauss-Jordan elimination.
    #[allow(clippy::needless_range_loop)]
    pub fn inverse(&self) -> Self {
        let mut a = [[0.0f64; 8]; 4];
        for r in 0..4 {
            for c in 0..4 {
                a[r][c] = self.columns[c][r] as f64;
            }
            a[r][4 + r] = 1.0;
        }
        for col in 0..4 {
            let mut pivot = col;
            for r in col + 1..4 {
                if a[r][col].abs() > a[pivot][col].abs() {
                    pivot = r;
                }
            }
            if a[pivot][col].abs() < 1e-12 {
                return Self::ZERO;
            }
            a.swap(col, pivot);
            let p = a[col][col];
            for c in 0..8 {
                a[col][c] /= p;
            }
            for r in 0..4 {
                if r != col {
                    let f = a[r][col];
                    if f != 0.0 {
                        for c in 0..8 {
                            a[r][c] -= f * a[col][c];
                        }
                    }
                }
            }
        }
        let mut out = Self::ZERO;
        for r in 0..4 {
            for c in 0..4 {
                out.columns[c][r] = a[r][4 + c] as real;
            }
        }
        out
    }

    pub fn get_z_far(&self) -> real {
        (self.columns[3][3] - self.columns[3][2]) / (self.columns[2][3] - self.columns[2][2])
    }

    pub fn get_z_near(&self) -> real {
        (self.columns[3][3] + self.columns[3][2]) / (self.columns[2][3] + self.columns[2][2])
    }

    pub fn get_aspect(&self) -> real {
        self.columns[1][1] / self.columns[0][0]
    }

    pub fn get_fov(&self) -> real {
        if self.columns[2][0] == 0.0 {
            super::rad_to_deg(2.0 * (1.0 / self.columns[0][0]).atan2(1.0))
        } else {
            let right = (self.columns[2][0] + 1.0).atan2(self.columns[0][0]);
            let left = (self.columns[2][0] - 1.0).atan2(self.columns[0][0]);
            super::rad_to_deg(right - left)
        }
    }

    pub fn get_fovy(fovx: real, aspect: real) -> real {
        super::rad_to_deg(2.0 * (aspect * (super::deg_to_rad(fovx) * 0.5).tan()).atan())
    }

    pub fn get_viewport_half_extents(&self) -> Vector2 {
        let w = -self.get_z_near() * self.columns[2][3] + self.columns[3][3];
        Vector2::new(w / self.columns[0][0], w / self.columns[1][1])
    }

    pub fn get_far_plane_half_extents(&self) -> Vector2 {
        let w = -self.get_z_far() * self.columns[2][3] + self.columns[3][3];
        Vector2::new(w / self.columns[0][0], w / self.columns[1][1])
    }

    pub fn get_pixels_per_meter(&self, for_pixel_width: i32) -> i32 {
        let width = 2.0 * (-self.get_z_near() * self.columns[2][3] + self.columns[3][3])
            / self.columns[0][0];
        (for_pixel_width as real / width) as i32
    }

    pub fn get_lod_multiplier(&self) -> real {
        2.0 / self.columns[0][0]
    }

    pub fn is_orthogonal(&self) -> bool {
        self.columns[2][3] == 0.0
    }

    pub fn get_projection_plane(&self, plane: ProjectionPlane) -> Plane {
        // Godot reads `columns` as a flat column-major array: matrix[i] is
        // column `i / 4`, row `i % 4`.
        let c = |col: usize, row: usize| self.columns[col][row];
        let (j, s) = match plane {
            ProjectionPlane::Near => (2, 1.0),
            ProjectionPlane::Far => (2, -1.0),
            ProjectionPlane::Left => (0, 1.0),
            ProjectionPlane::Right => (0, -1.0),
            ProjectionPlane::Top => (1, -1.0),
            ProjectionPlane::Bottom => (1, 1.0),
        };
        // Row `j * s + row 3` of the matrix is the clip-space inequality whose
        // positive side is outside; the plane is its negation so that
        // `is_point_over` reports outside points.
        let normal = Vector3::new(
            -(s * c(0, j) + c(0, 3)),
            -(s * c(1, j) + c(1, 3)),
            -(s * c(2, j) + c(2, 3)),
        );
        let d = s * c(3, j) + c(3, 3);
        Plane::new(normal, d).normalized()
    }

    pub fn flipped_y(&self) -> Self {
        let mut p = *self;
        for i in 0..4 {
            p.columns[1][i] = -p.columns[1][i];
        }
        p
    }

    pub fn jitter_offseted(&self, offset: Vector2) -> Self {
        let mut p = *self;
        p.columns[3][0] += offset.x;
        p.columns[3][1] += offset.y;
        p
    }

    pub fn perspective_znear_adjusted(&self, new_znear: real) -> Self {
        let mut p = *self;
        let zfar = p.get_z_far();
        let delta_z = zfar - new_znear;
        p.columns[2][2] = -(zfar + new_znear) / delta_z;
        p.columns[3][2] = -2.0 * new_znear * zfar / delta_z;
        p
    }

    /// Converts to the equivalent affine transform when the last row is (0,0,0,1).
    pub fn as_transform3d(&self) -> Transform3D {
        let c = |col: usize, row: usize| self.columns[col][row];
        Transform3D::new(
            Basis::new(
                c(0, 0),
                c(0, 1),
                c(0, 2),
                c(1, 0),
                c(1, 1),
                c(1, 2),
                c(2, 0),
                c(2, 1),
                c(2, 2),
            ),
            Vector3::new(c(3, 0), c(3, 1), c(3, 2)),
        )
    }
}

impl std::ops::Mul for Projection {
    type Output = Projection;
    fn mul(self, o: Projection) -> Projection {
        let mut out = Projection::ZERO;
        for c in 0..4 {
            let v = self.xform(o.columns[c]);
            out.columns[c] = v;
        }
        out
    }
}

impl fmt::Display for Projection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[X: {}, Y: {}, Z: {}, W: {}]",
            self.columns[0], self.columns[1], self.columns[2], self.columns[3]
        )
    }
}

// Helpers used above to keep the formulas readable.
#[allow(dead_code)]
fn _keep_imports(a: real) -> real {
    clamp(sign(a), -1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmd_projection_offsets_the_eye() {
        let mono = Projection::create_perspective(90.0, 1.5, 0.1, 100.0, false);
        let left =
            Projection::create_perspective_hmd(90.0, 1.5, 0.1, 100.0, false, 1, 0.064, 100.0);
        let right =
            Projection::create_perspective_hmd(90.0, 1.5, 0.1, 100.0, false, 2, 0.064, 100.0);
        assert!(left.columns[2][0] > mono.columns[2][0]);
        assert!(right.columns[2][0] < mono.columns[2][0]);
        let hmd = Projection::create_for_hmd(1, 1.5, 0.064, 0.14, 0.05, 1.0, 0.1, 100.0);
        assert!((hmd.get_z_far() - 100.0).abs() < 1e-3);
    }

    #[test]
    fn projection_planes_mark_outside_points() {
        let projection = Projection::create_perspective(75.0, 1.5, 0.1, 100.0, false);
        let near = projection.get_projection_plane(ProjectionPlane::Near);
        let far = projection.get_projection_plane(ProjectionPlane::Far);
        let left = projection.get_projection_plane(ProjectionPlane::Left);
        let right = projection.get_projection_plane(ProjectionPlane::Right);
        let top = projection.get_projection_plane(ProjectionPlane::Top);
        let bottom = projection.get_projection_plane(ProjectionPlane::Bottom);
        // Inside the frustum, no plane reports the point as over.
        let inside = Vector3::new(0.0, 0.0, -10.0);
        for plane in [near, far, left, right, top, bottom] {
            assert!(
                !plane.is_point_over(inside),
                "inside point flagged: {plane:?}"
            );
        }
        assert!(
            near.is_point_over(Vector3::new(0.0, 0.0, 1.0)),
            "behind the camera"
        );
        assert!(
            far.is_point_over(Vector3::new(0.0, 0.0, -1000.0)),
            "beyond far"
        );
        assert!(
            right.is_point_over(Vector3::new(100.0, 0.0, -10.0)),
            "far right"
        );
        assert!(
            left.is_point_over(Vector3::new(-100.0, 0.0, -10.0)),
            "far left"
        );
        assert!(top.is_point_over(Vector3::new(0.0, 100.0, -10.0)), "far up");
        assert!(
            bottom.is_point_over(Vector3::new(0.0, -100.0, -10.0)),
            "far down"
        );
        assert!((near.distance_to(Vector3::new(0.0, 0.0, -0.1))).abs() < 1e-3);
    }

    #[test]
    fn aabb_basics() {
        let a = Aabb::new(Vector3::ZERO, Vector3::new(2.0, 2.0, 2.0));
        assert!(a.has_point(Vector3::new(1.0, 1.0, 1.0)));
        assert!(!a.has_point(Vector3::new(2.0, 1.0, 1.0)));
        assert_eq!(a.get_volume(), 8.0);
        assert_eq!(a.get_center(), Vector3::new(1.0, 1.0, 1.0));
        assert_eq!(a.get_endpoint(7), Vector3::new(2.0, 2.0, 2.0));
        assert_eq!(a.get_longest_axis_index(), 0);
    }

    #[test]
    fn aabb_ray_and_segment() {
        let a = Aabb::new(Vector3::new(-1.0, -1.0, -1.0), Vector3::new(2.0, 2.0, 2.0));
        let hit = a.intersects_ray(Vector3::new(0.0, 0.0, -5.0), Vector3::new(0.0, 0.0, 1.0));
        let (point, normal) = hit.expect("ray should hit");
        assert!(
            point.is_equal_approx(Vector3::new(0.0, 0.0, -1.0)),
            "{point}"
        );
        assert!(
            normal.is_equal_approx(Vector3::new(0.0, 0.0, -1.0)),
            "{normal}"
        );
        assert!(a
            .intersects_ray(Vector3::new(5.0, 5.0, 5.0), Vector3::new(1.0, 0.0, 0.0))
            .is_none());
        assert!(a
            .intersects_segment(Vector3::new(0.0, 0.0, -5.0), Vector3::new(0.0, 0.0, 5.0))
            .is_some());
        assert!(a
            .intersects_segment(Vector3::new(0.0, 0.0, -5.0), Vector3::new(0.0, 0.0, -2.0))
            .is_none());
    }

    #[test]
    fn aabb_plane_intersection() {
        let a = Aabb::new(Vector3::ZERO, Vector3::new(2.0, 2.0, 2.0));
        assert!(a.intersects_plane(Plane::new(Vector3::UP, 1.0)));
        assert!(!a.intersects_plane(Plane::new(Vector3::UP, -10.0)));
    }

    #[test]
    fn plane_geometry() {
        let p = Plane::new(Vector3::new(0.0, 1.0, 0.0), 2.0);
        assert_eq!(p.distance_to(Vector3::new(0.0, 5.0, 0.0)), 3.0);
        assert_eq!(p.get_center(), Vector3::new(0.0, 2.0, 0.0));
        assert_eq!(
            p.project(Vector3::new(0.0, 5.0, 0.0)),
            Vector3::new(0.0, 2.0, 0.0)
        );
        let x = Plane::new(Vector3::new(1.0, 0.0, 0.0), 0.0);
        let y = Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0);
        let z = Plane::new(Vector3::new(0.0, 0.0, 1.0), 0.0);
        assert_eq!(x.intersect_3(y, z), Some(Vector3::ZERO));
        assert!(x.intersect_3(x, z).is_none());
    }

    #[test]
    fn projection_perspective_getters() {
        let p = Projection::create_perspective(70.0, 16.0 / 9.0, 0.05, 100.0, false);
        assert!((p.get_z_near() - 0.05).abs() < 1e-5, "{}", p.get_z_near());
        assert!((p.get_z_far() - 100.0).abs() < 1e-2, "{}", p.get_z_far());
        assert!((p.get_aspect() - 16.0 / 9.0).abs() < 1e-5);
        // get_fov() is the horizontal FOV; 70 deg vertical at 16:9 is ~102.45.
        assert!((p.get_fov() - 102.4479).abs() < 1e-2, "{}", p.get_fov());
        assert!((Projection::get_fovy(p.get_fov(), 9.0 / 16.0) - 70.0).abs() < 0.1);
        assert!(!p.is_orthogonal());
    }

    #[test]
    fn projection_orthogonal_getters() {
        let p = Projection::create_orthogonal(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);
        assert!(p.is_orthogonal());
        let v = p.xform(Vector4::new(1.0, 1.0, -0.1, 1.0));
        assert!((v.x - 1.0).abs() < 1e-5 && (v.y - 1.0).abs() < 1e-5);
    }

    #[test]
    fn projection_inverse_roundtrip() {
        let p = Projection::create_perspective(60.0, 1.5, 0.1, 50.0, false);
        let inv = p.inverse();
        let v = Vector4::new(0.3, -0.2, 5.0, 1.0);
        let back = inv.xform(p.xform(v));
        assert!(back.is_equal_approx(v), "{back}");
    }

    #[test]
    fn projection_planes_point_inwards() {
        let p = Projection::create_perspective(60.0, 1.0, 0.1, 50.0, false);
        let near = p.get_projection_plane(ProjectionPlane::Near);
        // Godot's plane normals point away from the frustum interior, so a
        // point in front of the camera has a negative distance to the near plane.
        assert!(near.normal.z > 0.5, "{near}");
        assert!(near.distance_to(Vector3::new(0.0, 0.0, -5.0)) < 0.0);
        let left = p.get_projection_plane(ProjectionPlane::Left);
        // Plane normals point outward, so the left plane has a negative X normal.
        assert!(left.normal.x < 0.0, "{left}");
    }

    #[test]
    fn projection_depth_correction() {
        let p = Projection::create_depth_correction(true, false, true);
        let v = p.xform(Vector4::new(0.0, 1.0, -1.0, 1.0));
        assert!((v.y + 1.0).abs() < 1e-6);
        // z' = 0.5 * z + 0.5 * w with w = 1.
        assert!((v.z - 0.0).abs() < 1e-6, "{v}");
    }
}
