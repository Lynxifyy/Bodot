//! `PhysicsServer3D` soft bodies (`servers/physics_server_3d.h`).
//!
//! A soft body is a point cloud with structural springs generated from a
//! triangle list. Points integrate under gravity and spring forces, collide
//! against the axis-aligned bounds of the bodies in their space, and can be
//! pinned. Rendering is the scene layer's job: the server only owns motion.

use super::*;
use bodot_core::math::Aabb;
use std::collections::HashMap;

pub mod soft_body_state {
    pub const INACTIVE: i64 = 0;
    pub const ACTIVE: i64 = 1;
}

#[derive(Clone, Debug)]
pub struct SoftPoint {
    pub rest: Vector3,
    pub position: Vector3,
    pub previous: Vector3,
    pub pinned: bool,
}

#[derive(Clone, Debug)]
pub struct SoftBody3D {
    pub transform: Transform3D,
    pub points: Vec<SoftPoint>,
    pub springs: Vec<(usize, usize, f32)>,
    pub triangles: Vec<[usize; 3]>,
    pub total_mass: f32,
    pub simulation_precision: i64,
    pub pressure_coefficient: f32,
    pub drag_coefficient: f32,
    pub damping_coefficient: f32,
    pub linear_stiffness: f32,
    pub shrinking_factor: f32,
    pub layer: u32,
    pub mask: u32,
    pub ray_pickable: bool,
    pub space: Option<Rid>,
    pub state: i64,
    pub exceptions: Vec<Rid>,
    pub external_force: Vector3,
    /// Velocities injected by impulses, consumed on the next step.
    pub impulses: HashMap<usize, Vector3>,
}

impl Default for SoftBody3D {
    fn default() -> Self {
        Self {
            transform: Transform3D::IDENTITY,
            points: Vec::new(),
            springs: Vec::new(),
            triangles: Vec::new(),
            total_mass: 1.0,
            simulation_precision: 5,
            pressure_coefficient: 0.0,
            drag_coefficient: 0.0,
            damping_coefficient: 0.01,
            linear_stiffness: 0.5,
            shrinking_factor: 0.0,
            layer: 1,
            mask: 1,
            ray_pickable: true,
            space: None,
            state: soft_body_state::ACTIVE,
            exceptions: Vec::new(),
            external_force: Vector3::ZERO,
            impulses: HashMap::new(),
        }
    }
}

impl SoftBody3D {
    /// Replaces the point cloud from a vertex list and a triangle index list,
    /// generating a spring for every triangle edge.
    pub fn set_mesh(&mut self, vertices: &[Vector3], indices: &[i32]) {
        self.points = vertices
            .iter()
            .map(|vertex| SoftPoint {
                rest: *vertex,
                position: *vertex,
                previous: *vertex,
                pinned: false,
            })
            .collect();
        self.triangles = indices
            .chunks_exact(3)
            .filter(|triple| {
                triple
                    .iter()
                    .all(|index| *index >= 0 && (*index as usize) < self.points.len())
            })
            .map(|triple| [triple[0] as usize, triple[1] as usize, triple[2] as usize])
            .collect();
        let mut springs = Vec::new();
        for triangle in &self.triangles {
            for (a, b) in [
                (triangle[0], triangle[1]),
                (triangle[1], triangle[2]),
                (triangle[2], triangle[0]),
            ] {
                let key = (a.min(b), a.max(b));
                if springs.iter().any(|(x, y, _)| (*x, *y) == key) {
                    continue;
                }
                let rest = (self.points[a].rest - self.points[b].rest).length();
                springs.push((key.0, key.1, rest));
            }
        }
        self.springs = springs;
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn global_position(&self, index: usize) -> Vector3 {
        self.points
            .get(index)
            .map(|point| self.transform * point.position)
            .unwrap_or(Vector3::ZERO)
    }

    pub fn bounds(&self) -> Aabb {
        if self.points.is_empty() {
            return Aabb::new(self.transform.origin, Vector3::ZERO);
        }
        let mut min = Vector3::splat(f32::INFINITY);
        let mut max = Vector3::splat(f32::NEG_INFINITY);
        for point in &self.points {
            let global = self.transform * point.position;
            min = Vector3::new(
                min.x.min(global.x),
                min.y.min(global.y),
                min.z.min(global.z),
            );
            max = Vector3::new(
                max.x.max(global.x),
                max.y.max(global.y),
                max.z.max(global.z),
            );
        }
        Aabb::new(min, max - min)
    }

    fn step(&mut self, delta: f32, gravity: Vector3, obstacles: &[(Rid, Body3D)]) {
        if self.state != soft_body_state::ACTIVE || self.points.is_empty() {
            return;
        }
        let substeps = self.simulation_precision.clamp(1, 20);
        let step = delta / substeps as f32;
        for _ in 0..substeps {
            self.substep(step, gravity, obstacles);
        }
    }

    fn substep(&mut self, delta: f32, gravity: Vector3, obstacles: &[(Rid, Body3D)]) {
        let count = self.points.len();
        let mass = (self.total_mass / count.max(1) as f32).max(1e-4);
        let stiffness = self.linear_stiffness.clamp(0.0, 1.0) * 60.0;
        let damping = self.damping_coefficient.max(0.0);

        let mut forces =
            vec![gravity * mass + self.external_force * (1.0 / count.max(1) as f32); count];
        for (a, b, rest) in &self.springs {
            let offset = self.points[*b].position - self.points[*a].position;
            let length = offset.length();
            if length <= 1e-6 {
                continue;
            }
            let direction = offset * (1.0 / length);
            let stretch = length - rest * (1.0 - self.shrinking_factor);
            let relative = (self.points[*b].position - self.points[*b].previous)
                - (self.points[*a].position - self.points[*a].previous);
            let force = direction * (stretch * stiffness)
                + direction * (relative.dot(direction) * damping / delta);
            forces[*a] += force;
            forces[*b] -= force;
        }
        for (index, point) in self.points.iter_mut().enumerate() {
            if point.pinned {
                point.previous = point.position;
                continue;
            }
            let acceleration = forces[index] * (1.0 / mass);
            let velocity =
                (point.position - point.previous) * (1.0 - self.drag_coefficient * delta);
            point.previous = point.position;
            point.position += velocity + acceleration * delta * delta;
            if let Some(impulse) = self.impulses.get(&index) {
                point.position += *impulse * (delta / mass);
            }
        }
        self.impulses.clear();
        self.collide(obstacles);
    }

    fn collide(&mut self, obstacles: &[(Rid, Body3D)]) {
        for (rid, body) in obstacles {
            if self.exceptions.contains(rid) {
                continue;
            }
            if self.layer & body.mask == 0 || body.layer & self.mask == 0 {
                continue;
            }
            let Some((min, max)) = collide::body_aabb(body) else {
                continue;
            };
            for point in self.points.iter_mut() {
                if point.pinned {
                    continue;
                }
                let global = self.transform * point.position;
                if global.x < min.x
                    || global.x > max.x
                    || global.y < min.y
                    || global.y > max.y
                    || global.z < min.z
                    || global.z > max.z
                {
                    continue;
                }
                let mut best = f32::INFINITY;
                let mut normal = Vector3::ZERO;
                for (distance, axis_normal) in [
                    (global.x - min.x, Vector3::new(-1.0, 0.0, 0.0)),
                    (max.x - global.x, Vector3::new(1.0, 0.0, 0.0)),
                    (global.y - min.y, Vector3::new(0.0, -1.0, 0.0)),
                    (max.y - global.y, Vector3::new(0.0, 1.0, 0.0)),
                    (global.z - min.z, Vector3::new(0.0, 0.0, -1.0)),
                    (max.z - global.z, Vector3::new(0.0, 0.0, 1.0)),
                ] {
                    if distance < best {
                        best = distance;
                        normal = axis_normal;
                    }
                }
                let local_normal = self.transform.basis.affine_inverse() * normal;
                let target = point.position + local_normal * best;
                point.previous = point.position;
                point.position = target;
            }
        }
    }
}

pub fn soft_body_snapshot(rid: Rid) -> Option<SoftBody3D> {
    physics_server_3d().soft_bodies.get(rid)
}

/// Steps every soft body attached to `space_rid`.
pub fn step_soft_bodies(space_rid: Rid, space: &Space3D, delta: f32) {
    let server = physics_server_3d();
    let obstacles = space_body_list(space);
    let gravity = space.gravity_vector * space.gravity_magnitude;
    let soft = space.soft_bodies.clone();
    let _ = space_rid;
    for rid in soft {
        let Some(mut body) = server.soft_bodies.get(rid) else {
            continue;
        };
        body.step(delta, gravity, &obstacles);
        server.soft_bodies.with_mut(rid, |slot| *slot = body);
    }
}

fn mesh_arrays(value: &Variant) -> Option<(Vec<Vector3>, Vec<i32>)> {
    let Variant::Dictionary(dict) = value else {
        return None;
    };
    let key = |name: &str| Variant::String(bodot_core::string::GString::from_utf8(name));
    let vertices = match dict.get(&key("vertices")) {
        Some(Variant::PackedVector3Array(array)) => array.as_slice().to_vec(),
        _ => return None,
    };
    let indices = match dict.get(&key("indices")) {
        Some(Variant::PackedInt32Array(array)) => array.as_slice().to_vec(),
        _ => (0..vertices.len() as i32).collect(),
    };
    Some((vertices, indices))
}

pub(crate) fn m_soft_body_create(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server_3d()
            .soft_bodies
            .allocate(SoftBody3D::default()),
    ))
}

pub(crate) fn m_soft_body_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let server = physics_server_3d();
    if let Some(space_rid) = server.soft_bodies.get(rid).and_then(|body| body.space) {
        server.spaces.with_mut(space_rid, |space| {
            space.soft_bodies.retain(|other| *other != rid)
        });
    }
    server.soft_bodies.free(rid);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_set_space(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let space_rid = arg_rid(args, 1);
    let server = physics_server_3d();
    if let Some(previous) = server.soft_bodies.get(rid).and_then(|body| body.space) {
        server.spaces.with_mut(previous, |space| {
            space.soft_bodies.retain(|other| *other != rid)
        });
    }
    server.soft_bodies.with_mut(rid, |body| {
        body.space = if space_rid == Rid::none() {
            None
        } else {
            Some(space_rid)
        };
    });
    if space_rid != Rid::none() {
        server.spaces.with_mut(space_rid, |space| {
            if !space.soft_bodies.contains(&rid) {
                space.soft_bodies.push(rid);
            }
        });
    }
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_space(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let space = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.space)
        .flatten()
        .unwrap_or_else(Rid::none);
    Ok(Variant::Rid(space))
}

pub(crate) fn m_soft_body_set_mesh(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let data = args.get(1).cloned().unwrap_or(Variant::Nil);
    let Some((vertices, indices)) = mesh_arrays(&data) else {
        return Ok(Variant::Nil);
    };
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.set_mesh(&vertices, &indices));
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_set_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let transform = arg_transform(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.transform = transform);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_state(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let state = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.state)
        .unwrap_or(soft_body_state::INACTIVE);
    Ok(Variant::Int(state))
}

pub(crate) fn m_soft_body_set_state(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let state = arg_int(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.state = state);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_bounds(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let bounds = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.bounds())
        .unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO));
    Ok(Variant::Aabb(bounds))
}

pub(crate) fn m_soft_body_get_point_global_position(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let position = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.global_position(index))
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(position))
}

pub(crate) fn m_soft_body_move_point(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let position = arg_vector(args, 2);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        if let Some(point) = body.points.get_mut(index) {
            point.position = position;
            point.previous = position;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_pin_point(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let pinned = arg_bool(args, 2);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        if let Some(point) = body.points.get_mut(index) {
            point.pinned = pinned;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_is_point_pinned(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let pinned = physics_server_3d()
        .soft_bodies
        .with(rid, |body| {
            body.points
                .get(index)
                .map(|point| point.pinned)
                .unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(Variant::Bool(pinned))
}

pub(crate) fn m_soft_body_remove_all_pinned_points(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        for point in body.points.iter_mut() {
            point.pinned = false;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_apply_central_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.external_force += force);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_apply_central_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let impulse = arg_vector(args, 1);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        for index in 0..body.points.len() {
            body.impulses.insert(index, impulse);
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_apply_point_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let force = arg_vector(args, 2);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        if index < body.points.len() {
            body.external_force += force;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_apply_point_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let impulse = arg_vector(args, 2);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        if index < body.points.len() {
            *body.impulses.entry(index).or_insert(Vector3::ZERO) += impulse;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_add_collision_exception(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let other = arg_rid(args, 1);
    physics_server_3d().soft_bodies.with_mut(rid, |body| {
        if !body.exceptions.contains(&other) {
            body.exceptions.push(other);
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_remove_collision_exception(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let other = arg_rid(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.exceptions.retain(|rid| *rid != other));
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_update_rendering_server(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    // Bodot renders soft bodies from the point cloud the scene node reads back.
    Ok(Variant::Nil)
}

macro_rules! soft_body_scalar {
    ($set:ident, $get:ident, $field:ident, $default:expr) => {
        pub(crate) fn $set(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            let rid = arg_rid(args, 0);
            let value = arg_float(args, 1);
            physics_server_3d()
                .soft_bodies
                .with_mut(rid, |body| body.$field = value);
            Ok(Variant::Nil)
        }

        pub(crate) fn $get(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            let rid = arg_rid(args, 0);
            let value = physics_server_3d()
                .soft_bodies
                .with(rid, |body| body.$field)
                .unwrap_or($default);
            Ok(Variant::Float(value as f64))
        }
    };
}

soft_body_scalar!(
    m_soft_body_set_total_mass,
    m_soft_body_get_total_mass,
    total_mass,
    1.0
);
soft_body_scalar!(
    m_soft_body_set_pressure_coefficient,
    m_soft_body_get_pressure_coefficient,
    pressure_coefficient,
    0.0
);
soft_body_scalar!(
    m_soft_body_set_drag_coefficient,
    m_soft_body_get_drag_coefficient,
    drag_coefficient,
    0.0
);
soft_body_scalar!(
    m_soft_body_set_damping_coefficient,
    m_soft_body_get_damping_coefficient,
    damping_coefficient,
    0.01
);
soft_body_scalar!(
    m_soft_body_set_linear_stiffness,
    m_soft_body_get_linear_stiffness,
    linear_stiffness,
    0.5
);
soft_body_scalar!(
    m_soft_body_set_shrinking_factor,
    m_soft_body_get_shrinking_factor,
    shrinking_factor,
    0.0
);

pub(crate) fn m_soft_body_set_simulation_precision(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let precision = arg_int(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.simulation_precision = precision);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_simulation_precision(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let precision = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.simulation_precision)
        .unwrap_or(5);
    Ok(Variant::Int(precision))
}

pub(crate) fn m_soft_body_set_collision_layer(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let layer = arg_int(args, 1) as u32;
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.layer = layer);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_collision_layer(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let layer = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.layer)
        .unwrap_or(0);
    Ok(Variant::Int(layer as i64))
}

pub(crate) fn m_soft_body_set_collision_mask(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let mask = arg_int(args, 1) as u32;
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.mask = mask);
    Ok(Variant::Nil)
}

pub(crate) fn m_soft_body_get_collision_mask(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let mask = physics_server_3d()
        .soft_bodies
        .with(rid, |body| body.mask)
        .unwrap_or(0);
    Ok(Variant::Int(mask as i64))
}

pub(crate) fn m_soft_body_set_ray_pickable(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let pickable = arg_bool(args, 1);
    physics_server_3d()
        .soft_bodies
        .with_mut(rid, |body| body.ray_pickable = pickable);
    Ok(Variant::Nil)
}
