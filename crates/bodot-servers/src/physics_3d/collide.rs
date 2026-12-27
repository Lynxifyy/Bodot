//! 3D narrow phase: contacts, ray casts and sweeps.
//!
//! Sphere/sphere, sphere/box and box/box are solved from shape geometry; box/box
//! uses a 15-axis SAT. Capsules, cylinders, convex and concave shapes fall back
//! to their world AABBs, which is conservative rather than exact. Rays are exact
//! against spheres and boxes and use the AABB otherwise. Documented in
//! `PARITY_LOG.md`.

use super::shape::ShapeData3D;
use super::Body3D;
use bodot_core::math::{Plane, Transform3D, Vector3};
use bodot_core::rid::Rid;

#[derive(Clone, Copy, Debug)]
pub struct Contact3D {
    pub normal: Vector3,
    pub depth: f32,
    pub point: Vector3,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit3D {
    pub t: f32,
    pub position: Vector3,
    pub normal: Vector3,
}

#[derive(Clone, Copy, Debug)]
pub struct SweepHit3D {
    pub safe: f32,
    pub normal: Vector3,
    pub point: Vector3,
    pub collider: Rid,
}

/// Half extents of a shape in its own space.
pub fn half_extents(shape: &ShapeData3D) -> Vector3 {
    match shape {
        ShapeData3D::Sphere { radius } => Vector3::new(*radius, *radius, *radius),
        ShapeData3D::Box { size } => *size * 0.5,
        ShapeData3D::Capsule { radius, height } | ShapeData3D::Cylinder { radius, height } => {
            Vector3::new(*radius, height * 0.5, *radius)
        }
        ShapeData3D::ConvexPolygon { points } | ShapeData3D::ConcavePolygon { faces: points } => {
            let mut extent = Vector3::ZERO;
            for point in points {
                extent = Vector3::new(
                    extent.x.max(point.x.abs()),
                    extent.y.max(point.y.abs()),
                    extent.z.max(point.z.abs()),
                );
            }
            extent
        }
        ShapeData3D::SeparationRay { .. } => Vector3::ZERO,
        // A world boundary is an infinite half-space, matching upstream's
        // deliberately huge AABB so it cannot be culled by the broad phase.
        ShapeData3D::WorldBoundary { .. } => Vector3::new(1.0e15, 1.0e15, 1.0e15),
        ShapeData3D::Heightmap { scale, .. } => *scale * 0.5,
    }
}

/// World-space AABB of a shape instance.
pub fn shape_aabb(shape: &ShapeData3D, transform: Transform3D) -> (Vector3, Vector3) {
    let half = half_extents(shape);
    let basis = transform.basis;
    let extent = basis.xform(Vector3::new(half.x, 0.0, 0.0)).abs()
        + basis.xform(Vector3::new(0.0, half.y, 0.0)).abs()
        + basis.xform(Vector3::new(0.0, 0.0, half.z)).abs();
    (transform.origin - extent, transform.origin + extent)
}

pub fn body_aabb(body: &Body3D) -> Option<(Vector3, Vector3)> {
    let mut result: Option<(Vector3, Vector3)> = None;
    for instance in &body.shapes {
        if instance.disabled {
            continue;
        }
        let Some(shape) = super::shape_data(instance.shape) else {
            continue;
        };
        let (min, max) = shape_aabb(&shape, body.transform * instance.transform);
        result = Some(match result {
            Some((current_min, current_max)) => (
                Vector3::new(
                    current_min.x.min(min.x),
                    current_min.y.min(min.y),
                    current_min.z.min(min.z),
                ),
                Vector3::new(
                    current_max.x.max(max.x),
                    current_max.y.max(max.y),
                    current_max.z.max(max.z),
                ),
            ),
            None => (min, max),
        });
    }
    result
}

fn sphere_contact(
    center_a: Vector3,
    radius_a: f32,
    center_b: Vector3,
    radius_b: f32,
) -> Option<Contact3D> {
    let delta = center_b - center_a;
    let distance = delta.length();
    let sum = radius_a + radius_b;
    if distance >= sum {
        return None;
    }
    let normal = if distance > 1.0e-5 {
        delta / distance
    } else {
        Vector3::new(0.0, 1.0, 0.0)
    };
    Some(Contact3D {
        normal,
        depth: sum - distance,
        point: center_a + normal * radius_a,
    })
}

fn sphere_box_contact(
    center: Vector3,
    radius: f32,
    box_transform: Transform3D,
    size: Vector3,
) -> Option<Contact3D> {
    let half = size * 0.5;
    let local = box_transform.affine_inverse() * center;
    let clamped = Vector3::new(
        local.x.clamp(-half.x, half.x),
        local.y.clamp(-half.y, half.y),
        local.z.clamp(-half.z, half.z),
    );
    let closest = box_transform * clamped;
    let delta = center - closest;
    let distance = delta.length();
    if distance > radius {
        return None;
    }
    let normal = if distance > 1.0e-5 {
        delta / distance
    } else {
        let basis = box_transform.basis;
        basis.xform(Vector3::new(0.0, 1.0, 0.0)).normalized()
    };
    Some(Contact3D {
        normal,
        depth: radius - distance,
        point: closest,
    })
}

fn aabb_contact(
    a_min: Vector3,
    a_max: Vector3,
    b_min: Vector3,
    b_max: Vector3,
) -> Option<Contact3D> {
    let overlap_x = (a_max.x.min(b_max.x) - a_min.x.max(b_min.x))
        .min(a_max.x - a_min.x)
        .min(b_max.x - b_min.x);
    let overlap_y = (a_max.y.min(b_max.y) - a_min.y.max(b_min.y))
        .min(a_max.y - a_min.y)
        .min(b_max.y - b_min.y);
    let overlap_z = (a_max.z.min(b_max.z) - a_min.z.max(b_min.z))
        .min(a_max.z - a_min.z)
        .min(b_max.z - b_min.z);
    if overlap_x <= 0.0 || overlap_y <= 0.0 || overlap_z <= 0.0 {
        return None;
    }
    let center_a = (a_min + a_max) * 0.5;
    let center_b = (b_min + b_max) * 0.5;
    let (normal, depth) = if overlap_x <= overlap_y && overlap_x <= overlap_z {
        (
            Vector3::new(if center_b.x >= center_a.x { 1.0 } else { -1.0 }, 0.0, 0.0),
            overlap_x,
        )
    } else if overlap_y <= overlap_z {
        (
            Vector3::new(0.0, if center_b.y >= center_a.y { 1.0 } else { -1.0 }, 0.0),
            overlap_y,
        )
    } else {
        (
            Vector3::new(0.0, 0.0, if center_b.z >= center_a.z { 1.0 } else { -1.0 }),
            overlap_z,
        )
    };
    let point = Vector3::new(
        a_min.x.max(b_min.x) + (a_max.x.min(b_max.x) - a_min.x.max(b_min.x)) * 0.5,
        a_min.y.max(b_min.y) + (a_max.y.min(b_max.y) - a_min.y.max(b_min.y)) * 0.5,
        a_min.z.max(b_min.z) + (a_max.z.min(b_max.z) - a_min.z.max(b_min.z)) * 0.5,
    );
    Some(Contact3D {
        normal,
        depth,
        point,
    })
}

fn box_axes(transform: Transform3D) -> [Vector3; 3] {
    [
        transform.basis.get_column(0).normalized(),
        transform.basis.get_column(1).normalized(),
        transform.basis.get_column(2).normalized(),
    ]
}

fn box_support(transform: Transform3D, half: Vector3, direction: Vector3) -> Vector3 {
    let axes = box_axes(transform);
    let mut point = transform.origin;
    for (axis, axis_direction) in axes.iter().enumerate() {
        let extent = [half.x, half.y, half.z][axis];
        let dot = direction.dot(*axis_direction);
        // A zero projection has two equally valid supports; taking neither
        // keeps the contact point on the face instead of at a far corner.
        let offset = if dot > 0.0 {
            extent
        } else if dot < 0.0 {
            -extent
        } else {
            0.0
        };
        point += *axis_direction * offset;
    }
    point
}

fn box_box_contact(
    transform_a: Transform3D,
    size_a: Vector3,
    transform_b: Transform3D,
    size_b: Vector3,
) -> Option<Contact3D> {
    let half_a = size_a * 0.5;
    let half_b = size_b * 0.5;
    let axes_a = box_axes(transform_a);
    let axes_b = box_axes(transform_b);
    let centers = transform_b.origin - transform_a.origin;
    let mut best_depth = f32::INFINITY;
    let mut best_normal = Vector3::ZERO;

    let mut test_axis = |axis: Vector3| {
        let length = axis.length();
        if length <= 1.0e-6 {
            return true;
        }
        let axis = axis / length;
        let radius_a = half_a.x * axis.dot(axes_a[0]).abs()
            + half_a.y * axis.dot(axes_a[1]).abs()
            + half_a.z * axis.dot(axes_a[2]).abs();
        let radius_b = half_b.x * axis.dot(axes_b[0]).abs()
            + half_b.y * axis.dot(axes_b[1]).abs()
            + half_b.z * axis.dot(axes_b[2]).abs();
        let distance = centers.dot(axis);
        let overlap = radius_a + radius_b - distance.abs();
        if overlap <= 0.0 {
            return false;
        }
        if overlap < best_depth {
            best_depth = overlap;
            best_normal = axis * distance.signum();
        }
        true
    };

    for axis in axes_a.into_iter().chain(axes_b) {
        if !test_axis(axis) {
            return None;
        }
    }
    for axis_a in axes_a {
        for axis_b in axes_b {
            if !test_axis(axis_a.cross(axis_b)) {
                return None;
            }
        }
    }

    let support_b = box_support(transform_b, half_b, -best_normal);
    Some(Contact3D {
        normal: best_normal,
        depth: best_depth,
        // Keep the lateral position on B's face; averaging the two supports
        // would place the point halfway between the body centres.
        point: support_b - best_normal * (best_depth * 0.5),
    })
}

fn shape_support(shape: &ShapeData3D, transform: Transform3D, direction: Vector3) -> Vector3 {
    match shape {
        ShapeData3D::Sphere { radius } => transform.origin + direction.normalized() * *radius,
        ShapeData3D::Box { size } => box_support(transform, *size * 0.5, direction),
        ShapeData3D::Capsule { radius, height } => {
            let axis = transform.basis.get_column(1).normalized();
            let half = (height * 0.5 - radius).max(0.0);
            let center = transform.origin + axis * direction.dot(axis).signum() * half;
            center + direction.normalized() * *radius
        }
        ShapeData3D::Cylinder { radius, height } => {
            let local = transform.basis.xform_inv(direction);
            let radial = Vector3::new(local.x, 0.0, local.z);
            let radial = if radial.length_squared() > 1.0e-12 {
                radial.normalized() * *radius
            } else {
                Vector3::ZERO
            };
            transform * (radial + Vector3::new(0.0, height * 0.5 * local.y.signum(), 0.0))
        }
        ShapeData3D::ConvexPolygon { points } | ShapeData3D::ConcavePolygon { faces: points } => {
            let mut best = transform.origin;
            let mut best_dot = f32::NEG_INFINITY;
            for point in points {
                let world = transform * *point;
                let dot = world.dot(direction);
                if dot > best_dot {
                    best_dot = dot;
                    best = world;
                }
            }
            best
        }
        _ => {
            let (min, max) = shape_aabb(shape, transform);
            let center = (min + max) * 0.5;
            let half = (max - min) * 0.5;
            center + direction.normalized() * half.length()
        }
    }
}

fn boundary_plane(plane: Plane, transform: Transform3D) -> (Vector3, f32) {
    let normal = transform.basis.xform(plane.normal).normalized();
    let distance = plane.d + normal.dot(transform.origin);
    (normal, distance)
}

fn world_boundary_contact(
    plane: Plane,
    transform: Transform3D,
    shape: &ShapeData3D,
    shape_transform: Transform3D,
) -> Option<Contact3D> {
    let (normal, distance) = boundary_plane(plane, transform);
    let support = shape_support(shape, shape_transform, -normal);
    let signed = support.dot(normal) - distance;
    if signed > 0.0 {
        return None;
    }
    Some(Contact3D {
        normal,
        depth: -signed,
        point: support,
    })
}

/// Contact between two shape instances, `normal` pointing from `a` to `b`.
pub fn collide(
    a: &ShapeData3D,
    ta: Transform3D,
    b: &ShapeData3D,
    tb: Transform3D,
) -> Option<Contact3D> {
    match (a, b) {
        (ShapeData3D::WorldBoundary { .. }, ShapeData3D::WorldBoundary { .. }) => None,
        (ShapeData3D::WorldBoundary { plane }, _) => world_boundary_contact(*plane, ta, b, tb),
        (_, ShapeData3D::WorldBoundary { plane }) => {
            world_boundary_contact(*plane, tb, a, ta).map(|mut contact| {
                contact.normal = -contact.normal;
                contact
            })
        }
        (ShapeData3D::Sphere { radius: ra }, ShapeData3D::Sphere { radius: rb }) => {
            sphere_contact(ta.origin, *ra, tb.origin, *rb)
        }
        (ShapeData3D::Sphere { radius }, ShapeData3D::Box { size }) => {
            // `sphere_box_contact` points from the box towards the sphere; the
            // contract here is a -> b, so flip it when the sphere is `a`.
            sphere_box_contact(ta.origin, *radius, tb, *size).map(|mut contact| {
                contact.normal = -contact.normal;
                contact
            })
        }
        (ShapeData3D::Box { size }, ShapeData3D::Sphere { radius }) => {
            sphere_box_contact(tb.origin, *radius, ta, *size)
        }
        (ShapeData3D::Box { size: size_a }, ShapeData3D::Box { size: size_b }) => {
            box_box_contact(ta, *size_a, tb, *size_b)
        }
        _ => {
            let (a_min, a_max) = shape_aabb(a, ta);
            let (b_min, b_max) = shape_aabb(b, tb);
            aabb_contact(a_min, a_max, b_min, b_max)
        }
    }
}

fn ray_sphere(center: Vector3, radius: f32, from: Vector3, motion: Vector3) -> Option<RayHit3D> {
    let offset = from - center;
    let a = motion.dot(motion);
    if a <= 0.0 {
        return None;
    }
    let b = 2.0 * offset.dot(motion);
    let c = offset.dot(offset) - radius * radius;
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }
    let t = (-b - discriminant.sqrt()) / (2.0 * a);
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let position = from + motion * t;
    let normal = (position - center).normalized();
    Some(RayHit3D {
        t,
        position,
        normal,
    })
}

fn ray_aabb(min: Vector3, max: Vector3, from: Vector3, motion: Vector3) -> Option<RayHit3D> {
    let mut t_min = 0.0f32;
    let mut t_max = 1.0f32;
    let mut normal = Vector3::ZERO;
    for axis in 0..3 {
        let (origin, direction, low, high) = match axis {
            0 => (from.x, motion.x, min.x, max.x),
            1 => (from.y, motion.y, min.y, max.y),
            _ => (from.z, motion.z, min.z, max.z),
        };
        if direction.abs() < 1.0e-8 {
            if origin < low || origin > high {
                return None;
            }
            continue;
        }
        let inv = 1.0 / direction;
        let mut t1 = (low - origin) * inv;
        let mut t2 = (high - origin) * inv;
        let mut sign = -1.0;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
            sign = 1.0;
        }
        if t1 > t_min {
            t_min = t1;
            normal = match axis {
                0 => Vector3::new(sign, 0.0, 0.0),
                1 => Vector3::new(0.0, sign, 0.0),
                _ => Vector3::new(0.0, 0.0, sign),
            };
        }
        t_max = t_max.min(t2);
        if t_min > t_max {
            return None;
        }
    }
    if !(0.0..=1.0).contains(&t_min) {
        return None;
    }
    Some(RayHit3D {
        t: t_min,
        position: from + motion * t_min,
        normal,
    })
}

/// Ray from `from` along `motion` against one shape instance.
pub fn ray(
    shape: &ShapeData3D,
    transform: Transform3D,
    from: Vector3,
    motion: Vector3,
) -> Option<RayHit3D> {
    match shape {
        ShapeData3D::Sphere { radius } => ray_sphere(transform.origin, *radius, from, motion),
        ShapeData3D::Box { size } => {
            let inverse = transform.affine_inverse();
            let local_from = inverse * from;
            let local_motion = inverse.basis.xform_inv(motion);
            let hit = ray_aabb(-*size * 0.5, *size * 0.5, local_from, local_motion)?;
            Some(RayHit3D {
                t: hit.t,
                position: transform * hit.position,
                normal: transform.basis.xform(hit.normal).normalized(),
            })
        }
        _ => {
            let (min, max) = shape_aabb(shape, transform);
            ray_aabb(min, max, from, motion)
        }
    }
}

/// First hit of a ray against the bodies of a space.
pub fn ray_bodies(
    bodies: &[(Rid, Body3D)],
    from: Vector3,
    motion: Vector3,
    exclude: &[Rid],
) -> Option<(RayHit3D, Rid)> {
    let mut best: Option<(RayHit3D, Rid)> = None;
    for (rid, body) in bodies {
        if exclude.contains(rid) {
            continue;
        }
        for instance in &body.shapes {
            if instance.disabled {
                continue;
            }
            let Some(shape) = super::shape_data(instance.shape) else {
                continue;
            };
            let transform = body.transform * instance.transform;
            let Some(hit) = ray(&shape, transform, from, motion) else {
                continue;
            };
            if best
                .as_ref()
                .map(|(current, _)| hit.t < current.t)
                .unwrap_or(true)
            {
                best = Some((hit, *rid));
            }
        }
    }
    best
}

/// Contact between the shapes of two bodies, `normal` pointing from `a` to `b`.
pub fn body_contact(a: &Body3D, b: &Body3D) -> Option<Contact3D> {
    let (a_min, a_max) = body_aabb(a)?;
    let (b_min, b_max) = body_aabb(b)?;
    if a_min.x > b_max.x
        || b_min.x > a_max.x
        || a_min.y > b_max.y
        || b_min.y > a_max.y
        || a_min.z > b_max.z
        || b_min.z > a_max.z
    {
        return None;
    }
    for instance_a in &a.shapes {
        if instance_a.disabled {
            continue;
        }
        let Some(shape_a) = super::shape_data(instance_a.shape) else {
            continue;
        };
        for instance_b in &b.shapes {
            if instance_b.disabled {
                continue;
            }
            let Some(shape_b) = super::shape_data(instance_b.shape) else {
                continue;
            };
            if let Some(contact) = collide(
                &shape_a,
                a.transform * instance_a.transform,
                &shape_b,
                b.transform * instance_b.transform,
            ) {
                return Some(contact);
            }
        }
    }
    None
}

/// Sweeps the body's AABB along `motion` against the other bodies.
pub fn sweep(
    body: &Body3D,
    motion: Vector3,
    bodies: &[(Rid, Body3D)],
    exclude: &[Rid],
) -> Option<SweepHit3D> {
    let (min, max) = body_aabb(body)?;
    let extent = (max - min) * 0.5;
    let center = (min + max) * 0.5;
    let mut best: Option<SweepHit3D> = None;
    for (rid, other) in bodies {
        if exclude.contains(rid) {
            continue;
        }
        let Some((other_min, other_max)) = body_aabb(other) else {
            continue;
        };
        let expanded_min = other_min - extent;
        let expanded_max = other_max + extent;
        let Some(hit) = ray_aabb(expanded_min, expanded_max, center, motion) else {
            continue;
        };
        if best.map(|current| hit.t < current.safe).unwrap_or(true) {
            best = Some(SweepHit3D {
                safe: hit.t,
                normal: hit.normal,
                point: hit.position,
                collider: *rid,
            });
        }
    }
    best
}

/// Area containment test for a body's centre.
pub fn body_inside(body: &Body3D, shape: &ShapeData3D, transform: Transform3D) -> bool {
    shape.contains_point(transform, body.transform.origin)
}
