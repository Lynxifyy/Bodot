//! `Curve3D` and `Path3D` (`scene/resources/curve.cpp`, `scene/3d/path_3d.cpp`).
//!
//! Control points store the in/out handles as offsets from the point position,
//! as upstream does. Baking subdivides each cubic segment until the chord of a
//! sub-interval is at most `bake_interval`, then accumulates arc length so
//! `sample_baked` can walk the curve by distance.

use crate::node_3d::init_node3d_class;
use bodot_core::math::{Basis, Transform3D, Vector3};
use bodot_core::object::{class_db, method_with_defaults, property, register_class, ClassInfo, Object};
use bodot_core::variant::{
    PackedFloat32Array, PackedVector3Array, Variant, VariantType,
};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CurvePoint {
    pub position: Vector3,
    /// Handle offset relative to `position`.
    pub in_: Vector3,
    /// Handle offset relative to `position`.
    pub out: Vector3,
    pub tilt: f32,
}

#[derive(Clone, Debug, Default)]
struct Baked {
    points: Vec<Vector3>,
    tilts: Vec<f32>,
    up_vectors: Vec<Vector3>,
    lengths: Vec<f32>,
    total_length: f32,
}

pub struct Curve3DState {
    pub points: Vec<CurvePoint>,
    pub bake_interval: f32,
    pub closed: bool,
    pub up_vector_enabled: bool,
    baked: Mutex<Option<Baked>>,
}

impl Default for Curve3DState {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            bake_interval: 0.2,
            closed: false,
            up_vector_enabled: true,
            baked: Mutex::new(None),
        }
    }
}

impl std::fmt::Debug for Curve3DState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Curve3DState")
            .field("points", &self.points)
            .field("bake_interval", &self.bake_interval)
            .field("closed", &self.closed)
            .field("up_vector_enabled", &self.up_vector_enabled)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct Path3DState {
    pub curve: Option<u64>,
    pub debug_color: bodot_core::math::Color,
}

impl Default for Path3DState {
    fn default() -> Self {
        Self {
            curve: None,
            debug_color: bodot_core::math::Color {
                r: 0.5,
                g: 0.6,
                b: 1.0,
                a: 0.9,
            },
        }
    }
}

const MAX_BAKE_DEPTH: u32 = 10;

fn curve(object: &Object) -> Option<&Curve3DState> {
    object.state::<Curve3DState>()
}

fn curve_mut(object: &mut Object) -> Option<&mut Curve3DState> {
    object.state_mut::<Curve3DState>()
}

fn bezier(t: f32, a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> Vector3 {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let t2 = t * t;
    a * (omt2 * omt) + b * (3.0 * omt2 * t) + c * (3.0 * omt * t2) + d * (t2 * t)
}

fn bake(state: &Curve3DState) -> Baked {
    let mut baked = Baked::default();
    let count = state.points.len();
    if count == 0 {
        return baked;
    }
    baked.points.push(state.points[0].position);
    baked.tilts.push(state.points[0].tilt);
    if count == 1 {
        baked.lengths.push(0.0);
        baked.up_vectors.push(Vector3::UP);
        return baked;
    }
    let interval = state.bake_interval.max(0.01);
    let segments = if state.closed { count } else { count - 1 };
    for index in 0..segments {
        let a = state.points[index];
        let b = state.points[(index + 1) % count];
        let p0 = a.position;
        let p1 = a.position + a.out;
        let p2 = b.position + b.in_;
        let p3 = b.position;
        let mut stack = vec![(0.0f32, 1.0f32, 0u32)];
        while let Some((t0, t1, depth)) = stack.pop() {
            let start = bezier(t0, p0, p1, p2, p3);
            let end = bezier(t1, p0, p1, p2, p3);
            if start.distance_to(end) > interval && depth < MAX_BAKE_DEPTH {
                let mid = (t0 + t1) * 0.5;
                stack.push((mid, t1, depth + 1));
                stack.push((t0, mid, depth + 1));
            } else {
                baked.points.push(end);
                baked.tilts.push(a.tilt + (b.tilt - a.tilt) * t1);
            }
        }
    }
    let mut total = 0.0f32;
    for (index, point) in baked.points.iter().enumerate() {
        if index > 0 {
            total += baked.points[index - 1].distance_to(*point);
        }
        baked.lengths.push(total);
    }
    baked.total_length = total;

    let mut up = Vector3::UP;
    for index in 0..baked.points.len() {
        let forward = if index + 1 < baked.points.len() {
            baked.points[index + 1] - baked.points[index]
        } else if index > 0 {
            baked.points[index] - baked.points[index - 1]
        } else {
            Vector3::FORWARD
        };
        let forward = if forward.length_squared() > 1e-12 {
            forward.normalized()
        } else {
            Vector3::FORWARD
        };
        let projected = up - forward * up.dot(forward);
        if projected.length_squared() > 1e-8 {
            up = projected.normalized();
        }
        baked.up_vectors.push(up);
    }
    baked
}

fn with_baked<R>(state: &Curve3DState, f: impl FnOnce(&Baked) -> R) -> R {
    let mut guard = state.baked.lock().unwrap();
    if guard.is_none() {
        *guard = Some(bake(state));
    }
    f(guard.as_ref().expect("baked cache"))
}

fn sample_baked_at(baked: &Baked, offset: f32) -> Vector3 {
    if baked.points.is_empty() {
        return Vector3::ZERO;
    }
    if baked.points.len() == 1 || offset <= 0.0 {
        return baked.points[0];
    }
    if offset >= baked.total_length {
        return *baked.points.last().unwrap_or(&Vector3::ZERO);
    }
    let index = baked
        .lengths
        .partition_point(|length| *length <= offset)
        .saturating_sub(1)
        .min(baked.points.len() - 2);
    let segment = baked.lengths[index + 1] - baked.lengths[index];
    let weight = if segment > 0.0 {
        (offset - baked.lengths[index]) / segment
    } else {
        0.0
    };
    baked.points[index].lerp(baked.points[index + 1], weight)
}

fn tilt_at(baked: &Baked, offset: f32) -> f32 {
    if baked.tilts.is_empty() {
        return 0.0;
    }
    if baked.tilts.len() == 1 || offset <= 0.0 {
        return baked.tilts[0];
    }
    if offset >= baked.total_length {
        return *baked.tilts.last().unwrap_or(&0.0);
    }
    let index = baked
        .lengths
        .partition_point(|length| *length <= offset)
        .saturating_sub(1)
        .min(baked.tilts.len() - 2);
    let segment = baked.lengths[index + 1] - baked.lengths[index];
    let weight = if segment > 0.0 {
        (offset - baked.lengths[index]) / segment
    } else {
        0.0
    };
    baked.tilts[index] + (baked.tilts[index + 1] - baked.tilts[index]) * weight
}

fn up_vector_at(baked: &Baked, offset: f32, apply_tilt: bool) -> Vector3 {
    if baked.up_vectors.is_empty() {
        return Vector3::UP;
    }
    if baked.up_vectors.len() == 1 {
        return baked.up_vectors[0];
    }
    let index = baked
        .lengths
        .partition_point(|length| *length <= offset)
        .saturating_sub(1)
        .min(baked.up_vectors.len() - 2);
    let up = baked.up_vectors[index].lerp(baked.up_vectors[index + 1], 0.5).normalized();
    if !apply_tilt {
        return up;
    }
    let forward = sample_baked_at(baked, offset + 0.01) - sample_baked_at(baked, offset - 0.01);
    let forward = if forward.length_squared() > 1e-12 {
        forward.normalized()
    } else {
        Vector3::FORWARD
    };
    let tilt = tilt_at(baked, offset);
    let (sin, cos) = (tilt.sin(), tilt.cos());
    (up * cos + forward.cross(up) * sin).normalized()
}

fn arg_index(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(-1)
}

fn arg_vector(args: &[Variant], index: usize) -> Vector3 {
    match args.get(index) {
        Some(Variant::Vector3(value)) => *value,
        _ => Vector3::ZERO,
    }
}

fn arg_float(args: &[Variant], index: usize) -> f32 {
    args.get(index).map(|value| value.as_float() as f32).unwrap_or(0.0)
}

fn arg_bool(args: &[Variant], index: usize) -> bool {
    args.get(index).map(|value| value.as_bool()).unwrap_or(false)
}

fn m_add_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = arg_vector(args, 0);
    let in_ = arg_vector(args, 1);
    let out = arg_vector(args, 2);
    let index = arg_index(args, 3);
    if let Some(state) = curve_mut(object) {
        let point = CurvePoint {
            position,
            in_,
            out,
            tilt: 0.0,
        };
        if index < 0 || index as usize >= state.points.len() {
            state.points.push(point);
        } else {
            state.points.insert(index as usize, point);
        }
        *state.baked.lock().unwrap() = None;
    }
    Ok(Variant::Nil)
}

fn m_remove_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    if let Some(state) = curve_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points.remove(index as usize);
            *state.baked.lock().unwrap() = None;
        }
    }
    Ok(Variant::Nil)
}

fn m_clear_points(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = curve_mut(object) {
        state.points.clear();
        *state.baked.lock().unwrap() = None;
    }
    Ok(Variant::Nil)
}

fn point_setter(
    object: &mut Object,
    index: i64,
    apply: impl FnOnce(&mut CurvePoint),
) {
    if let Some(state) = curve_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            apply(&mut state.points[index as usize]);
            *state.baked.lock().unwrap() = None;
        }
    }
}

fn m_set_point_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let position = arg_vector(args, 1);
    point_setter(object, index, |point| point.position = position);
    Ok(Variant::Nil)
}

fn m_set_point_in(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let in_ = arg_vector(args, 1);
    point_setter(object, index, |point| point.in_ = in_);
    Ok(Variant::Nil)
}

fn m_set_point_out(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let out = arg_vector(args, 1);
    point_setter(object, index, |point| point.out = out);
    Ok(Variant::Nil)
}

fn m_set_point_tilt(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let tilt = arg_float(args, 1);
    point_setter(object, index, |point| point.tilt = tilt);
    Ok(Variant::Nil)
}

fn m_get_point_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = curve(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.position)
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(value))
}

fn m_get_point_in(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = curve(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.in_)
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(value))
}

fn m_get_point_out(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = curve(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.out)
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(value))
}

fn m_get_point_tilt(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = curve(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.tilt)
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let t = arg_float(args, 1).clamp(0.0, 1.0);
    let Some(state) = curve(object) else {
        return Ok(Variant::Vector3(Vector3::ZERO));
    };
    if index < 0 || index as usize >= state.points.len() {
        return Ok(Variant::Vector3(Vector3::ZERO));
    }
    let index = index as usize;
    if index + 1 >= state.points.len() {
        return Ok(Variant::Vector3(state.points[index].position));
    }
    let a = state.points[index];
    let b = state.points[index + 1];
    let position = bezier(
        t,
        a.position,
        a.position + a.out,
        b.position + b.in_,
        b.position,
    );
    Ok(Variant::Vector3(position))
}

fn m_sample_baked(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0);
    let Some(state) = curve(object) else {
        return Ok(Variant::Vector3(Vector3::ZERO));
    };
    Ok(Variant::Vector3(with_baked(state, |baked| sample_baked_at(baked, offset))))
}

fn m_samplef(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let fofs = arg_float(args, 0);
    let Some(state) = curve(object) else {
        return Ok(Variant::Vector3(Vector3::ZERO));
    };
    if !(0.0..=1.0).contains(&fofs) {
        return Ok(Variant::Vector3(Vector3::ZERO));
    }
    Ok(Variant::Vector3(with_baked(state, |baked| {
        sample_baked_at(baked, baked.total_length * fofs)
    })))
}

fn m_get_baked_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let length = curve(object)
        .map(|state| with_baked(state, |baked| baked.total_length))
        .unwrap_or(0.0);
    Ok(Variant::Float(length as f64))
}

fn m_get_baked_points(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let points = curve(object)
        .map(|state| with_baked(state, |baked| baked.points.clone()))
        .unwrap_or_default();
    Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
        &points,
    )))
}

fn m_get_baked_tilts(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let tilts = curve(object)
        .map(|state| with_baked(state, |baked| baked.tilts.clone()))
        .unwrap_or_default();
    Ok(Variant::PackedFloat32Array(PackedFloat32Array::from_slice(
        &tilts,
    )))
}

fn m_get_baked_up_vectors(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let up_vectors = curve(object)
        .map(|state| with_baked(state, |baked| baked.up_vectors.clone()))
        .unwrap_or_default();
    Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
        &up_vectors,
    )))
}

fn m_sample_baked_up_vector(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0);
    let apply_tilt = arg_bool(args, 1);
    let Some(state) = curve(object) else {
        return Ok(Variant::Vector3(Vector3::UP));
    };
    Ok(Variant::Vector3(with_baked(state, |baked| {
        up_vector_at(baked, offset, apply_tilt)
    })))
}

fn m_sample_baked_with_rotation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0);
    let apply_tilt = arg_bool(args, 2);
    let Some(state) = curve(object) else {
        return Ok(Variant::Transform3D(Transform3D::IDENTITY));
    };
    let (position, up, ahead, behind) = with_baked(state, |baked| {
        (
            sample_baked_at(baked, offset),
            up_vector_at(baked, offset, apply_tilt),
            sample_baked_at(baked, offset + 0.01),
            sample_baked_at(baked, offset - 0.01),
        )
    });
    let forward = ahead - behind;
    let forward = if forward.length_squared() > 1e-12 {
        forward.normalized()
    } else {
        Vector3::FORWARD
    };
    let right = forward.cross(up);
    let right = if right.length_squared() > 1e-12 {
        right.normalized()
    } else {
        Vector3::RIGHT
    };
    let up = right.cross(forward).normalized();
    let basis = Basis::from_columns(right, up, -forward);
    Ok(Variant::Transform3D(Transform3D::new(basis, position)))
}

fn m_get_closest_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let to_point = arg_vector(args, 0);
    let Some(state) = curve(object) else {
        return Ok(Variant::Vector3(Vector3::ZERO));
    };
    let best = with_baked(state, |baked| {
        let mut best = Vector3::ZERO;
        let mut best_distance = f32::INFINITY;
        for point in &baked.points {
            let distance = point.distance_squared_to(to_point);
            if distance < best_distance {
                best_distance = distance;
                best = *point;
            }
        }
        best
    });
    Ok(Variant::Vector3(best))
}

fn m_get_closest_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let to_point = arg_vector(args, 0);
    let Some(state) = curve(object) else {
        return Ok(Variant::Float(0.0));
    };
    let best_offset = with_baked(state, |baked| {
        let mut best_offset = 0.0f32;
        let mut best_distance = f32::INFINITY;
        for (index, point) in baked.points.iter().enumerate() {
            let distance = point.distance_squared_to(to_point);
            if distance < best_distance {
                best_distance = distance;
                best_offset = baked.lengths.get(index).copied().unwrap_or(0.0);
            }
        }
        best_offset
    });
    Ok(Variant::Float(best_offset as f64))
}

fn m_tessellate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let max_stages = arg_index(args, 0).clamp(0, 10) as u32;
    let tolerance = arg_float(args, 1).to_radians();
    let Some(state) = curve(object) else {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::new()));
    };
    let count = state.points.len();
    let mut points = Vec::new();
    if count == 0 {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
            &points,
        )));
    }
    points.push(state.points[0].position);
    if count == 1 {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
            &points,
        )));
    }
    let segments = if state.closed { count } else { count - 1 };
    for index in 0..segments {
        let a = state.points[index];
        let b = state.points[(index + 1) % count];
        let p0 = a.position;
        let p1 = a.position + a.out;
        let p2 = b.position + b.in_;
        let p3 = b.position;
        let mut stack = vec![(0.0f32, 1.0f32, 0u32)];
        while let Some((t0, t1, depth)) = stack.pop() {
            let start = bezier(t0, p0, p1, p2, p3);
            let end = bezier(t1, p0, p1, p2, p3);
            let mid = bezier((t0 + t1) * 0.5, p0, p1, p2, p3);
            let angle = (start - mid).angle_to(end - mid);
            if angle > tolerance && depth < max_stages {
                let half = (t0 + t1) * 0.5;
                stack.push((half, t1, depth + 1));
                stack.push((t0, half, depth + 1));
            } else {
                points.push(end);
            }
        }
    }
    Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
        &points,
    )))
}

fn m_tessellate_even_length(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let max_stages = arg_index(args, 0).clamp(0, 10) as u32;
    let tolerance = arg_float(args, 1).max(0.001);
    let Some(state) = curve(object) else {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::new()));
    };
    let count = state.points.len();
    let mut points = Vec::new();
    if count == 0 {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
            &points,
        )));
    }
    points.push(state.points[0].position);
    if count == 1 {
        return Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
            &points,
        )));
    }
    let segments = if state.closed { count } else { count - 1 };
    for index in 0..segments {
        let a = state.points[index];
        let b = state.points[(index + 1) % count];
        let p0 = a.position;
        let p1 = a.position + a.out;
        let p2 = b.position + b.in_;
        let p3 = b.position;
        let mut stack = vec![(0.0f32, 1.0f32, 0u32)];
        while let Some((t0, t1, depth)) = stack.pop() {
            let start = bezier(t0, p0, p1, p2, p3);
            let end = bezier(t1, p0, p1, p2, p3);
            if start.distance_to(end) > tolerance && depth < max_stages {
                let half = (t0 + t1) * 0.5;
                stack.push((half, t1, depth + 1));
                stack.push((t0, half, depth + 1));
            } else {
                points.push(end);
            }
        }
    }
    Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
        &points,
    )))
}

fn g_point_count(object: &Object) -> Variant {
    Variant::Int(curve(object).map(|state| state.points.len()).unwrap_or(0) as i64)
}

fn g_bake_interval(object: &Object) -> Variant {
    Variant::Float(curve(object).map(|state| state.bake_interval).unwrap_or(0.2) as f64)
}

fn s_bake_interval(object: &mut Object, value: Variant) {
    let interval = (value.as_float() as f32).max(0.01);
    if let Some(state) = curve_mut(object) {
        state.bake_interval = interval;
        *state.baked.lock().unwrap() = None;
    }
}

fn g_closed(object: &Object) -> Variant {
    Variant::Bool(curve(object).map(|state| state.closed).unwrap_or(false))
}

fn s_closed(object: &mut Object, value: Variant) {
    let closed = value.as_bool();
    if let Some(state) = curve_mut(object) {
        state.closed = closed;
        *state.baked.lock().unwrap() = None;
    }
}

fn g_up_vector_enabled(object: &Object) -> Variant {
    Variant::Bool(
        curve(object)
            .map(|state| state.up_vector_enabled)
            .unwrap_or(true),
    )
}

fn s_up_vector_enabled(object: &mut Object, value: Variant) {
    let enabled = value.as_bool();
    if let Some(state) = curve_mut(object) {
        state.up_vector_enabled = enabled;
        *state.baked.lock().unwrap() = None;
    }
}

/// Resolves the concrete indexed name (`point_2/position`) for the current
/// property access, falling back to the registered template.
fn resolved_name(template: &str) -> String {
    bodot_core::object::current_indexed_property().unwrap_or_else(|| template.to_string())
}

fn point_component(object: &Object, template: &str) -> Variant {
    let name = resolved_name(template);
    let Some(rest) = name.strip_prefix("point_") else {
        return Variant::Nil;
    };
    let Some((index, field)) = rest.split_once('/') else {
        return Variant::Nil;
    };
    let Ok(index) = index.parse::<usize>() else {
        return Variant::Nil;
    };
    let Some(point) = curve(object).and_then(|state| state.points.get(index)) else {
        return Variant::Nil;
    };
    match field {
        "position" => Variant::Vector3(point.position),
        "in" => Variant::Vector3(point.in_),
        "out" => Variant::Vector3(point.out),
        "tilt" => Variant::Float(point.tilt as f64),
        _ => Variant::Nil,
    }
}

fn set_point_component(object: &mut Object, template: &str, value: Variant) {
    let name = resolved_name(template);
    let Some(rest) = name.strip_prefix("point_") else {
        return;
    };
    let Some((index, field)) = rest.split_once('/') else {
        return;
    };
    let Ok(index) = index.parse::<usize>() else {
        return;
    };
    let Some(state) = curve_mut(object) else {
        return;
    };
    let Some(point) = state.points.get_mut(index) else {
        return;
    };
    match (field, value) {
        ("position", Variant::Vector3(vector)) => point.position = vector,
        ("in", Variant::Vector3(vector)) => point.in_ = vector,
        ("out", Variant::Vector3(vector)) => point.out = vector,
        ("tilt", value) => point.tilt = value.as_float() as f32,
        _ => return,
    }
    *state.baked.lock().unwrap() = None;
}

fn g_point_position(object: &Object) -> Variant {
    point_component(object, "point_{index}/position")
}

fn g_point_in(object: &Object) -> Variant {
    point_component(object, "point_{index}/in")
}

fn g_point_out(object: &Object) -> Variant {
    point_component(object, "point_{index}/out")
}

fn g_point_tilt(object: &Object) -> Variant {
    point_component(object, "point_{index}/tilt")
}

fn s_point_position(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/position", value)
}

fn s_point_in(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/in", value)
}

fn s_point_out(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/out", value)
}

fn s_point_tilt(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/tilt", value)
}

fn g_path_curve(object: &Object) -> Variant {
    match object.state::<Path3DState>().and_then(|state| state.curve) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_path_curve(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<Path3DState>() {
        state.curve = id;
    }
}

fn g_debug_color(object: &Object) -> Variant {
    object
        .state::<Path3DState>()
        .map(|state| Variant::Color(state.debug_color))
        .unwrap_or(Variant::Nil)
}

fn s_debug_color(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Color(color)) = (object.state_mut::<Path3DState>(), value) {
        state.debug_color = color;
    }
}

/// Registers `Curve3D` and `Path3D`.
pub fn init_curve_classes() {
    init_node3d_class();
    if class_db().class_exists("Curve3D") {
        return;
    }
    register_class(
        ClassInfo::new("Curve3D", Some("Resource"))
            .constructor(|| Box::new(Curve3DState::default()))
            .method(method_with_defaults(
                "add_point",
                &[
                    ("position", VariantType::Vector3),
                    ("in", VariantType::Vector3),
                    ("out", VariantType::Vector3),
                    ("index", VariantType::Int),
                ],
                &[
                    Variant::Vector3(Vector3::ZERO),
                    Variant::Vector3(Vector3::ZERO),
                    Variant::Int(-1),
                ],
                VariantType::Nil,
                m_add_point,
            ))
            .method(method_with_defaults(
                "remove_point",
                &[("index", VariantType::Int)],
                &[],
                VariantType::Nil,
                m_remove_point,
            ))
            .method(method_with_defaults(
                "clear_points",
                &[],
                &[],
                VariantType::Nil,
                m_clear_points,
            ))
            .method(method_with_defaults(
                "set_point_position",
                &[("index", VariantType::Int), ("position", VariantType::Vector3)],
                &[],
                VariantType::Nil,
                m_set_point_position,
            ))
            .method(method_with_defaults(
                "get_point_position",
                &[("index", VariantType::Int)],
                &[],
                VariantType::Vector3,
                m_get_point_position,
            ))
            .method(method_with_defaults(
                "set_point_in",
                &[("index", VariantType::Int), ("position", VariantType::Vector3)],
                &[],
                VariantType::Nil,
                m_set_point_in,
            ))
            .method(method_with_defaults(
                "get_point_in",
                &[("index", VariantType::Int)],
                &[],
                VariantType::Vector3,
                m_get_point_in,
            ))
            .method(method_with_defaults(
                "set_point_out",
                &[("index", VariantType::Int), ("position", VariantType::Vector3)],
                &[],
                VariantType::Nil,
                m_set_point_out,
            ))
            .method(method_with_defaults(
                "get_point_out",
                &[("index", VariantType::Int)],
                &[],
                VariantType::Vector3,
                m_get_point_out,
            ))
            .method(method_with_defaults(
                "set_point_tilt",
                &[("index", VariantType::Int), ("tilt", VariantType::Float)],
                &[],
                VariantType::Nil,
                m_set_point_tilt,
            ))
            .method(method_with_defaults(
                "get_point_tilt",
                &[("index", VariantType::Int)],
                &[],
                VariantType::Float,
                m_get_point_tilt,
            ))
            .method(method_with_defaults(
                "sample",
                &[("idx", VariantType::Int), ("t", VariantType::Float)],
                &[],
                VariantType::Vector3,
                m_sample,
            ))
            .method(method_with_defaults(
                "samplef",
                &[("fofs", VariantType::Float)],
                &[],
                VariantType::Vector3,
                m_samplef,
            ))
            .method(method_with_defaults(
                "sample_baked",
                &[("offset", VariantType::Float), ("cubic", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Vector3,
                m_sample_baked,
            ))
            .method(method_with_defaults(
                "get_baked_length",
                &[],
                &[],
                VariantType::Float,
                m_get_baked_length,
            ))
            .method(method_with_defaults(
                "get_baked_points",
                &[],
                &[],
                VariantType::PackedVector3Array,
                m_get_baked_points,
            ))
            .method(method_with_defaults(
                "get_baked_tilts",
                &[],
                &[],
                VariantType::PackedFloat32Array,
                m_get_baked_tilts,
            ))
            .method(method_with_defaults(
                "get_baked_up_vectors",
                &[],
                &[],
                VariantType::PackedVector3Array,
                m_get_baked_up_vectors,
            ))
            .method(method_with_defaults(
                "sample_baked_up_vector",
                &[("offset", VariantType::Float), ("apply_tilt", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Vector3,
                m_sample_baked_up_vector,
            ))
            .method(method_with_defaults(
                "sample_baked_with_rotation",
                &[
                    ("offset", VariantType::Float),
                    ("cubic", VariantType::Bool),
                    ("apply_tilt", VariantType::Bool),
                ],
                &[Variant::Bool(false), Variant::Bool(false)],
                VariantType::Transform3D,
                m_sample_baked_with_rotation,
            ))
            .method(method_with_defaults(
                "get_closest_point",
                &[("to_point", VariantType::Vector3)],
                &[],
                VariantType::Vector3,
                m_get_closest_point,
            ))
            .method(method_with_defaults(
                "get_closest_offset",
                &[("to_point", VariantType::Vector3)],
                &[],
                VariantType::Float,
                m_get_closest_offset,
            ))
            .method(method_with_defaults(
                "tessellate",
                &[
                    ("max_stages", VariantType::Int),
                    ("tolerance_degrees", VariantType::Float),
                ],
                &[Variant::Int(5), Variant::Float(4.0)],
                VariantType::PackedVector3Array,
                m_tessellate,
            ))
            .method(method_with_defaults(
                "tessellate_even_length",
                &[
                    ("max_stages", VariantType::Int),
                    ("tolerance_length", VariantType::Float),
                ],
                &[Variant::Int(5), Variant::Float(0.2)],
                VariantType::PackedVector3Array,
                m_tessellate_even_length,
            ))
            .property(property("bake_interval", VariantType::Float, g_bake_interval, s_bake_interval))
            .property(property("closed", VariantType::Bool, g_closed, s_closed))
            .property(property("point_count", VariantType::Int, g_point_count, |_object, _value| {}))
            .property(property(
                "up_vector_enabled",
                VariantType::Bool,
                g_up_vector_enabled,
                s_up_vector_enabled,
            ))
            .property(property(
                "point_{index}/position",
                VariantType::Vector3,
                g_point_position,
                s_point_position,
            ))
            .property(property(
                "point_{index}/in",
                VariantType::Vector3,
                g_point_in,
                s_point_in,
            ))
            .property(property(
                "point_{index}/out",
                VariantType::Vector3,
                g_point_out,
                s_point_out,
            ))
            .property(property(
                "point_{index}/tilt",
                VariantType::Float,
                g_point_tilt,
                s_point_tilt,
            )),
    )
    .expect("Curve3D");

    register_class(
        ClassInfo::new("Path3D", Some("Node3D"))
            .constructor(|| Box::new(Path3DState::default()))
            .property(property("curve", VariantType::Object, g_path_curve, s_path_curve))
            .property(property(
                "debug_custom_color",
                VariantType::Color,
                g_debug_color,
                s_debug_color,
            )),
    )
    .expect("Path3D");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Color;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_curve_classes();
        guard
    }

    fn straight_curve() -> bodot_core::object::ObjectHandle {
        let node = Object::new("Curve3D").unwrap();
        let mut object = node.lock().unwrap();
        object
            .call(
                "add_point",
                &[Variant::Vector3(Vector3::new(0.0, 0.0, 0.0))],
            )
            .unwrap();
        object
            .call(
                "add_point",
                &[Variant::Vector3(Vector3::new(10.0, 0.0, 0.0))],
            )
            .unwrap();
        object
            .call(
                "add_point",
                &[Variant::Vector3(Vector3::new(10.0, 0.0, 10.0))],
            )
            .unwrap();
        drop(object);
        node
    }

    #[test]
    fn points_and_baked_length() {
        let _guard = setup();
        let node = straight_curve();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("point_count"), Variant::Int(3));
        let length = match object.call("get_baked_length", &[]).unwrap() {
            Variant::Float(length) => length,
            other => panic!("expected a float, got {other:?}"),
        };
        assert!((length - 20.0).abs() < 0.6, "polyline length ~20, got {length}");
        let Variant::PackedVector3Array(points) = object.call("get_baked_points", &[]).unwrap()
        else {
            panic!("expected baked points");
        };
        assert!(points.size() > 10);
        assert_eq!(points.as_slice()[0], Vector3::new(0.0, 0.0, 0.0));
        let Variant::PackedVector3Array(up) = object.call("get_baked_up_vectors", &[]).unwrap()
        else {
            panic!("expected up vectors");
        };
        assert_eq!(up.size(), points.size());
    }

    #[test]
    fn sampling_walks_the_curve() {
        let _guard = setup();
        let node = straight_curve();
        let mut object = node.lock().unwrap();
        let start = object.call("sample_baked", &[Variant::Float(0.0)]).unwrap();
        assert_eq!(start, Variant::Vector3(Vector3::new(0.0, 0.0, 0.0)));
        let mid = match object.call("sample_baked", &[Variant::Float(5.0)]).unwrap() {
            Variant::Vector3(point) => point,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!((mid.x - 5.0).abs() < 0.3 && mid.z.abs() < 0.3, "mid point {mid:?}");
        let end = match object.call("sample_baked", &[Variant::Float(1000.0)]).unwrap() {
            Variant::Vector3(point) => point,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!((end.x - 10.0).abs() < 1e-3 && (end.z - 10.0).abs() < 1e-3);
        let closest = match object
            .call(
                "get_closest_point",
                &[Variant::Vector3(Vector3::new(9.8, 0.0, 9.9))],
            )
            .unwrap()
        {
            Variant::Vector3(point) => point,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!(
            closest.distance_to(Vector3::new(10.0, 0.0, 10.0)) < 0.3,
            "closest baked point {closest:?}"
        );
        let offset = match object
            .call(
                "get_closest_offset",
                &[Variant::Vector3(Vector3::new(10.0, 0.0, 10.0))],
            )
            .unwrap()
        {
            Variant::Float(offset) => offset,
            other => panic!("expected a float, got {other:?}"),
        };
        assert!((offset - 20.0).abs() < 0.6, "offset at the end, got {offset}");
    }

    #[test]
    fn tessellate_and_rotation_frames() {
        let _guard = setup();
        let node = straight_curve();
        let mut object = node.lock().unwrap();
        let Variant::PackedVector3Array(points) = object
            .call("tessellate", &[Variant::Int(5), Variant::Float(4.0)])
            .unwrap()
        else {
            panic!("expected tessellated points");
        };
        assert!(points.size() >= 3);
        let Variant::PackedVector3Array(even) = object
            .call(
                "tessellate_even_length",
                &[Variant::Int(5), Variant::Float(1.0)],
            )
            .unwrap()
        else {
            panic!("expected tessellated points");
        };
        assert!(even.size() >= 3);
        let mut longest = 0.0f32;
        for pair in even.as_slice().windows(2) {
            longest = longest.max(pair[0].distance_to(pair[1]));
        }
        assert!(longest <= 1.05, "even tessellation spacing {longest}");
        let transform = match object
            .call(
                "sample_baked_with_rotation",
                &[Variant::Float(0.0), Variant::Bool(false), Variant::Bool(false)],
            )
            .unwrap()
        {
            Variant::Transform3D(transform) => transform,
            other => panic!("expected a transform, got {other:?}"),
        };
        assert!((transform.origin.x).abs() < 1e-3);
        let forward = transform.basis.xform(Vector3::FORWARD);
        assert!(forward.x > 0.9, "forward follows +x: {forward:?}");
    }

    #[test]
    fn indexed_point_properties_resolve() {
        let _guard = setup();
        let node = Object::new("Curve3D").unwrap();
        let mut object = node.lock().unwrap();
        object.call("add_point", &[Variant::Vector3(Vector3::new(1.0, 2.0, 3.0))]).unwrap();
        object.call("add_point", &[Variant::Vector3(Vector3::new(4.0, 5.0, 6.0))]).unwrap();
        assert_eq!(
            object.get("point_1/position"),
            Variant::Vector3(Vector3::new(4.0, 5.0, 6.0))
        );
        object.set("point_1/position", Variant::Vector3(Vector3::new(7.0, 8.0, 9.0)));
        assert_eq!(
            object.call("get_point_position", &[Variant::Int(1)]).unwrap(),
            Variant::Vector3(Vector3::new(7.0, 8.0, 9.0))
        );
        assert!(object.has_property("point_0/tilt"));
        assert!(!object.has_property("point_x/tilt"));
    }

    #[test]
    fn path3d_holds_a_curve() {
        let _guard = setup();
        let curve_node = straight_curve();
        let curve_id = {
            let handle = curve_node.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("Path3D").unwrap();
        let mut object = node.lock().unwrap();
        object.set("curve", Variant::Object(curve_id));
        assert_eq!(object.get("curve"), Variant::Object(curve_id));
        assert_eq!(
            object.get("debug_custom_color"),
            Variant::Color(Color {
                r: 0.5,
                g: 0.6,
                b: 1.0,
                a: 0.9
            })
        );
    }
}
