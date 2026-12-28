//! `Curve2D` (`scene/resources/curve.cpp`).
//!
//! The baked cache follows upstream: each cubic segment is recursively split
//! until its chord is no longer than `bake_interval`, then distances are
//! accumulated so `sample_baked` can walk the curve by arc length.

use std::sync::Mutex;

use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{is_zero_approx, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, signal, ClassInfo, Object,
};
use bodot_core::variant::{PackedVector2Array, Variant, VariantType};

const MAX_BAKE_DEPTH: u32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Curve2DPoint {
    pub position: Vector2,
    /// Handle offset relative to `position`.
    pub in_: Vector2,
    /// Handle offset relative to `position`.
    pub out: Vector2,
}

#[derive(Clone, Debug, Default)]
struct Baked2D {
    points: Vec<Vector2>,
    forwards: Vec<Vector2>,
    distances: Vec<f32>,
    total: f32,
}

#[derive(Debug)]
pub struct Curve2DState {
    pub points: Vec<Curve2DPoint>,
    pub bake_interval: f32,
    baked: Mutex<Option<Baked2D>>,
}

impl Default for Curve2DState {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            bake_interval: 5.0,
            baked: Mutex::new(None),
        }
    }
}

impl Curve2DState {
    fn invalidate(&mut self) {
        *self.baked.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

fn bezier(point: Curve2DPoint, next: Curve2DPoint, t: f32) -> Vector2 {
    point.position.bezier_interpolate(
        point.position + point.out,
        next.position + next.in_,
        next.position,
        t,
    )
}

fn tangent(
    begin: Vector2,
    control_1: Vector2,
    control_2: Vector2,
    end: Vector2,
    t: f32,
) -> Vector2 {
    if is_zero_approx(t) && control_1.is_equal_approx(begin) {
        return if control_1.is_equal_approx(control_2) {
            (end - begin).normalized()
        } else {
            (control_2 - begin).normalized()
        };
    }
    if is_zero_approx(t - 1.0) && control_2.is_equal_approx(end) {
        return if control_2.is_equal_approx(control_1) {
            (end - begin).normalized()
        } else {
            (end - control_1).normalized()
        };
    }
    if control_1.is_equal_approx(end) && control_2.is_equal_approx(begin) {
        return (end - begin).normalized();
    }
    begin
        .bezier_derivative(control_1, control_2, end, t)
        .normalized()
}

#[allow(clippy::too_many_arguments)]
fn collect_even(
    point: Curve2DPoint,
    next: Curve2DPoint,
    begin: f32,
    end: f32,
    depth: u32,
    max_depth: u32,
    length: f32,
    out: &mut Vec<(f32, Vector2)>,
) {
    let start = bezier(point, next, begin);
    let finish = bezier(point, next, end);
    if start.distance_to(finish) > length && depth < max_depth {
        let middle = (begin + end) * 0.5;
        out.push((middle, bezier(point, next, middle)));
        collect_even(
            point,
            next,
            begin,
            middle,
            depth + 1,
            max_depth,
            length,
            out,
        );
        collect_even(point, next, middle, end, depth + 1, max_depth, length, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_angle(
    point: Curve2DPoint,
    next: Curve2DPoint,
    begin: f32,
    end: f32,
    depth: u32,
    max_depth: u32,
    tolerance: f32,
    out: &mut Vec<(f32, Vector2)>,
) {
    let middle = (begin + end) * 0.5;
    let start = bezier(point, next, begin);
    let mid = bezier(point, next, middle);
    let finish = bezier(point, next, end);
    let before = (mid - start).normalized();
    let after = (finish - mid).normalized();
    if before.dot(after) < tolerance.cos() {
        out.push((middle, mid));
    }
    if depth < max_depth {
        collect_angle(
            point,
            next,
            begin,
            middle,
            depth + 1,
            max_depth,
            tolerance,
            out,
        );
        collect_angle(
            point,
            next,
            middle,
            end,
            depth + 1,
            max_depth,
            tolerance,
            out,
        );
    }
}

fn bake(state: &Curve2DState) -> Baked2D {
    let mut baked = Baked2D::default();
    match state.points.len() {
        0 => return baked,
        1 => {
            baked.points.push(state.points[0].position);
            baked.distances.push(0.0);
            baked.forwards.push(Vector2::new(0.0, 0.1));
            return baked;
        }
        _ => {}
    }

    baked.points.push(state.points[0].position);
    let first = state.points[0];
    let second = state.points[1];
    baked.forwards.push(tangent(
        first.position,
        first.position + first.out,
        second.position + second.in_,
        second.position,
        0.0,
    ));

    let interval = state.bake_interval.max(0.001);
    for index in 0..state.points.len() - 1 {
        let point = state.points[index];
        let next = state.points[index + 1];
        let mut mids = Vec::new();
        collect_even(
            point,
            next,
            0.0,
            1.0,
            0,
            MAX_BAKE_DEPTH,
            interval,
            &mut mids,
        );
        mids.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (t, baked_point) in mids {
            baked.points.push(baked_point);
            baked.forwards.push(tangent(
                point.position,
                point.position + point.out,
                next.position + next.in_,
                next.position,
                t,
            ));
        }
        baked.points.push(next.position);
        baked.forwards.push(tangent(
            point.position,
            point.position + point.out,
            next.position + next.in_,
            next.position,
            1.0,
        ));
    }

    let mut total = 0.0;
    for index in 0..baked.points.len() {
        if index > 0 {
            total += baked.points[index - 1].distance_to(baked.points[index]);
        }
        baked.distances.push(total);
    }
    baked.total = total;
    baked
}

fn with_baked<R>(state: &Curve2DState, f: impl FnOnce(&Baked2D) -> R) -> R {
    let mut guard = state.baked.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(bake(state));
    }
    f(guard.as_ref().expect("baked curve"))
}

fn interval_at(baked: &Baked2D, offset: f32) -> Option<(usize, f32)> {
    let count = baked.points.len();
    if count < 2 {
        return None;
    }
    let index = baked
        .distances
        .partition_point(|distance| *distance < offset)
        .saturating_sub(1)
        .min(count - 2);
    let span = baked.distances[index + 1] - baked.distances[index];
    let fraction = if span <= f32::EPSILON {
        0.5
    } else {
        (offset - baked.distances[index]) / span
    };
    Some((index, fraction))
}

fn sample_baked(baked: &Baked2D, offset: f32, cubic: bool) -> Vector2 {
    let Some((index, fraction)) = interval_at(baked, offset) else {
        return baked.points.first().copied().unwrap_or(Vector2::ZERO);
    };
    if cubic {
        let pre = if index > 0 {
            baked.points[index - 1]
        } else {
            baked.points[index]
        };
        let post = if index + 2 < baked.points.len() {
            baked.points[index + 2]
        } else {
            baked.points[index + 1]
        };
        baked.points[index].cubic_interpolate(baked.points[index + 1], pre, post, fraction)
    } else {
        baked.points[index].lerp(baked.points[index + 1], fraction)
    }
}

fn sample_state(state: &Curve2DState, index: i64, t: f32) -> Vector2 {
    let count = state.points.len();
    if count == 0 {
        return Vector2::ZERO;
    }
    if index >= count as i64 - 1 {
        return state.points[count - 1].position;
    }
    if index < 0 {
        return state.points[0].position;
    }
    bezier(
        state.points[index as usize],
        state.points[index as usize + 1],
        t,
    )
}

fn state(object: &Object) -> Option<&Curve2DState> {
    object.state::<Curve2DState>()
}

fn state_mut(object: &mut Object) -> Option<&mut Curve2DState> {
    object.state_mut::<Curve2DState>()
}

fn emit_changed(object: &mut Object) {
    let _ = object.emit_signal("changed", &[]);
}

fn arg_index(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(-1)
}

fn arg_float(args: &[Variant], index: usize, fallback: f32) -> f32 {
    args.get(index)
        .map(|value| value.as_float() as f32)
        .unwrap_or(fallback)
}

fn arg_vector(args: &[Variant], index: usize) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    }
}

fn m_add_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = arg_vector(args, 0);
    let in_ = arg_vector(args, 1);
    let out = arg_vector(args, 2);
    let at = arg_index(args, 3);
    if let Some(state) = state_mut(object) {
        let point = Curve2DPoint { position, in_, out };
        if at >= 0 && (at as usize) < state.points.len() {
            state.points.insert(at as usize, point);
        } else {
            state.points.push(point);
        }
        state.invalidate();
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_set_point_count(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let count = arg_index(args, 0).max(0) as usize;
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        let old = state.points.len();
        match old.cmp(&count) {
            std::cmp::Ordering::Greater => {
                state.points.truncate(count);
                changed = true;
            }
            std::cmp::Ordering::Less => {
                state
                    .points
                    .extend(std::iter::repeat_n(Curve2DPoint::default(), count - old));
                changed = true;
            }
            std::cmp::Ordering::Equal => {}
        }
        if changed {
            state.invalidate();
        }
    }
    if changed {
        emit_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_remove_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points.remove(index as usize);
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_clear_points(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if !state.points.is_empty() {
            state.points.clear();
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_set_point_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let position = arg_vector(args, 1);
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points[index as usize].position = position;
            state.invalidate();
        }
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_get_point_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.position)
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_set_point_in(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let in_ = arg_vector(args, 1);
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points[index as usize].in_ = in_;
            state.invalidate();
        }
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_get_point_in(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.in_)
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_set_point_out(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let out = arg_vector(args, 1);
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points[index as usize].out = out;
            state.invalidate();
        }
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_get_point_out(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let value = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.out)
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_index(args, 0);
    let t = arg_float(args, 1, 0.0);
    let value = state(object)
        .map(|state| sample_state(state, index, t))
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_samplef(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut findex = arg_float(args, 0, 0.0);
    let Some(state) = state(object) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    if findex < 0.0 {
        findex = 0.0;
    } else if findex >= state.points.len() as f32 {
        findex = state.points.len() as f32;
    }
    let index = findex.floor() as i64;
    let t = findex.fract();
    Ok(Variant::Vector2(sample_state(state, index, t)))
}

fn m_get_baked_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let length = state(object)
        .map(|state| with_baked(state, |baked| baked.total))
        .unwrap_or(0.0);
    Ok(Variant::Float(length as f64))
}

fn m_sample_baked(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut offset = arg_float(args, 0, 0.0);
    let cubic = args.get(1).map(Variant::as_bool).unwrap_or(false);
    let value = state(object)
        .map(|state| {
            with_baked(state, |baked| {
                offset = offset.clamp(0.0, baked.total);
                sample_baked(baked, offset, cubic)
            })
        })
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_sample_baked_with_rotation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut offset = arg_float(args, 0, 0.0);
    let cubic = args.get(1).map(Variant::as_bool).unwrap_or(false);
    let Some(state) = state(object) else {
        return Ok(Variant::Transform2D(
            bodot_core::math::Transform2D::IDENTITY,
        ));
    };
    let transform = with_baked(state, |baked| {
        if baked.points.len() < 2 {
            let mut transform = bodot_core::math::Transform2D::IDENTITY;
            transform.set_origin(baked.points.first().copied().unwrap_or(Vector2::ZERO));
            return transform;
        }
        offset = offset.clamp(0.0, baked.total);
        let Some((index, fraction)) = interval_at(baked, offset) else {
            return bodot_core::math::Transform2D::IDENTITY;
        };
        let forward = baked.forwards[index]
            .slerp(baked.forwards[index + 1], fraction)
            .normalized();
        let side = Vector2::new(-forward.y, forward.x);
        let mut transform =
            bodot_core::math::Transform2D::from_columns(forward, side, Vector2::ZERO);
        transform.set_origin(sample_baked(baked, offset, cubic));
        transform
    });
    Ok(Variant::Transform2D(transform))
}

fn m_get_baked_points(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let points = state(object)
        .map(|state| with_baked(state, |baked| baked.points.clone()))
        .unwrap_or_default();
    Ok(Variant::PackedVector2Array(PackedVector2Array::from_slice(
        &points,
    )))
}

fn m_get_closest_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = arg_vector(args, 0);
    let point = state(object)
        .map(|state| {
            with_baked(state, |baked| {
                if baked.points.len() == 1 {
                    return baked.points[0];
                }
                let mut best = Vector2::ZERO;
                let mut best_distance = f32::INFINITY;
                for index in 0..baked.points.len().saturating_sub(1) {
                    let origin = baked.points[index];
                    let interval = baked.distances[index + 1] - baked.distances[index];
                    if interval <= f32::EPSILON {
                        continue;
                    }
                    let direction = (baked.points[index + 1] - origin) / interval;
                    let distance = (target - origin).dot(direction).clamp(0.0, interval);
                    let projected = origin + direction * distance;
                    let squared = projected.distance_squared_to(target);
                    if squared < best_distance {
                        best_distance = squared;
                        best = projected;
                    }
                }
                best
            })
        })
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(point))
}

fn m_get_closest_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = arg_vector(args, 0);
    let offset = state(object)
        .map(|state| {
            with_baked(state, |baked| {
                if baked.points.len() < 2 {
                    return 0.0;
                }
                let mut nearest = 0.0;
                let mut best_distance = f32::INFINITY;
                for index in 0..baked.points.len() - 1 {
                    let origin = baked.points[index];
                    let interval = baked.distances[index + 1] - baked.distances[index];
                    if interval <= f32::EPSILON {
                        continue;
                    }
                    let direction = (baked.points[index + 1] - origin) / interval;
                    let distance = (target - origin).dot(direction).clamp(0.0, interval);
                    let projected = origin + direction * distance;
                    let squared = projected.distance_squared_to(target);
                    if squared < best_distance {
                        best_distance = squared;
                        nearest = baked.distances[index] + distance;
                    }
                }
                nearest
            })
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(offset as f64))
}

fn m_tessellate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let max_stages = arg_index(args, 0).clamp(0, MAX_BAKE_DEPTH as i64) as u32;
    let tolerance = arg_float(args, 1, 4.0).to_radians();
    let points = state(object)
        .map(|state| tessellate(state, max_stages, tolerance))
        .unwrap_or_default();
    Ok(Variant::PackedVector2Array(PackedVector2Array::from_slice(
        &points,
    )))
}

fn m_tessellate_even_length(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let max_stages = arg_index(args, 0).clamp(0, MAX_BAKE_DEPTH as i64) as u32;
    let length = arg_float(args, 1, 20.0).max(0.001);
    let points = state(object)
        .map(|state| tessellate_even_length(state, max_stages, length))
        .unwrap_or_default();
    Ok(Variant::PackedVector2Array(PackedVector2Array::from_slice(
        &points,
    )))
}

fn tessellate(state: &Curve2DState, max_stages: u32, tolerance: f32) -> Vec<Vector2> {
    if state.points.is_empty() {
        return Vec::new();
    }
    let mut points = vec![state.points[0].position];
    for index in 0..state.points.len().saturating_sub(1) {
        let point = state.points[index];
        let next = state.points[index + 1];
        let mut mids = Vec::new();
        collect_angle(point, next, 0.0, 1.0, 0, max_stages, tolerance, &mut mids);
        mids.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.extend(mids.into_iter().map(|(_, point)| point));
        points.push(next.position);
    }
    points
}

fn tessellate_even_length(state: &Curve2DState, max_stages: u32, length: f32) -> Vec<Vector2> {
    if state.points.is_empty() {
        return Vec::new();
    }
    let mut points = vec![state.points[0].position];
    for index in 0..state.points.len().saturating_sub(1) {
        let point = state.points[index];
        let next = state.points[index + 1];
        let mut mids = Vec::new();
        collect_even(point, next, 0.0, 1.0, 0, max_stages, length, &mut mids);
        mids.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.extend(mids.into_iter().map(|(_, point)| point));
        points.push(next.position);
    }
    points
}

fn g_point_count(object: &Object) -> Variant {
    Variant::Int(state(object).map(|state| state.points.len()).unwrap_or(0) as i64)
}

fn m_get_point_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_point_count(object))
}

fn g_bake_interval(object: &Object) -> Variant {
    Variant::Float(
        state(object)
            .map(|state| state.bake_interval)
            .unwrap_or(5.0) as f64,
    )
}

fn s_bake_interval(object: &mut Object, value: Variant) {
    let interval = value.as_float() as f32;
    if let Some(state) = state_mut(object) {
        state.bake_interval = interval;
        state.invalidate();
    }
    emit_changed(object);
}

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
    let Some(point) = state(object).and_then(|state| state.points.get(index)) else {
        return Variant::Nil;
    };
    match field {
        "position" => Variant::Vector2(point.position),
        "in" => Variant::Vector2(point.in_),
        "out" => Variant::Vector2(point.out),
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
    let Variant::Vector2(vector) = value else {
        return;
    };
    if let Some(state) = state_mut(object) {
        let Some(point) = state.points.get_mut(index) else {
            return;
        };
        match field {
            "position" => point.position = vector,
            "in" => point.in_ = vector,
            "out" => point.out = vector,
            _ => return,
        }
        state.invalidate();
    }
    emit_changed(object);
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
fn s_point_position(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/position", value)
}
fn s_point_in(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/in", value)
}
fn s_point_out(object: &mut Object, value: Variant) {
    set_point_component(object, "point_{index}/out", value)
}

/// Registers `Curve2D`.
pub fn init_curve_2d_class() {
    init_resource_classes();
    if class_db().class_exists("Curve2D") {
        return;
    }
    register_class(
        ClassInfo::new("Curve2D", Some("Resource"))
            .constructor(|| Box::new(Curve2DState::default()))
            .signal(signal("changed", &[]))
            .method(method(
                "get_point_count",
                &[],
                VariantType::Int,
                m_get_point_count,
            ))
            .method(method(
                "set_point_count",
                &[("count", VariantType::Int)],
                VariantType::Nil,
                m_set_point_count,
            ))
            .method(method_with_defaults(
                "add_point",
                &[
                    ("position", VariantType::Vector2),
                    ("in", VariantType::Vector2),
                    ("out", VariantType::Vector2),
                    ("index", VariantType::Int),
                ],
                &[
                    Variant::Vector2(Vector2::ZERO),
                    Variant::Vector2(Vector2::ZERO),
                    Variant::Int(-1),
                ],
                VariantType::Nil,
                m_add_point,
            ))
            .method(method(
                "set_point_position",
                &[
                    ("idx", VariantType::Int),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_set_point_position,
            ))
            .method(method(
                "get_point_position",
                &[("idx", VariantType::Int)],
                VariantType::Vector2,
                m_get_point_position,
            ))
            .method(method(
                "set_point_in",
                &[
                    ("idx", VariantType::Int),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_set_point_in,
            ))
            .method(method(
                "get_point_in",
                &[("idx", VariantType::Int)],
                VariantType::Vector2,
                m_get_point_in,
            ))
            .method(method(
                "set_point_out",
                &[
                    ("idx", VariantType::Int),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_set_point_out,
            ))
            .method(method(
                "get_point_out",
                &[("idx", VariantType::Int)],
                VariantType::Vector2,
                m_get_point_out,
            ))
            .method(method(
                "remove_point",
                &[("idx", VariantType::Int)],
                VariantType::Nil,
                m_remove_point,
            ))
            .method(method(
                "clear_points",
                &[],
                VariantType::Nil,
                m_clear_points,
            ))
            .method(method(
                "sample",
                &[("idx", VariantType::Int), ("t", VariantType::Float)],
                VariantType::Vector2,
                m_sample,
            ))
            .method(method(
                "samplef",
                &[("fofs", VariantType::Float)],
                VariantType::Vector2,
                m_samplef,
            ))
            .method(method_with_defaults(
                "sample_baked",
                &[("offset", VariantType::Float), ("cubic", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Vector2,
                m_sample_baked,
            ))
            .method(method_with_defaults(
                "sample_baked_with_rotation",
                &[("offset", VariantType::Float), ("cubic", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Transform2D,
                m_sample_baked_with_rotation,
            ))
            .method(method(
                "get_baked_length",
                &[],
                VariantType::Float,
                m_get_baked_length,
            ))
            .method(method(
                "get_baked_points",
                &[],
                VariantType::PackedVector2Array,
                m_get_baked_points,
            ))
            .method(method(
                "get_closest_point",
                &[("to_point", VariantType::Vector2)],
                VariantType::Vector2,
                m_get_closest_point,
            ))
            .method(method(
                "get_closest_offset",
                &[("to_point", VariantType::Vector2)],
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
                VariantType::PackedVector2Array,
                m_tessellate,
            ))
            .method(method_with_defaults(
                "tessellate_even_length",
                &[
                    ("max_stages", VariantType::Int),
                    ("tolerance_length", VariantType::Float),
                ],
                &[Variant::Int(5), Variant::Float(20.0)],
                VariantType::PackedVector2Array,
                m_tessellate_even_length,
            ))
            .property(property(
                "bake_interval",
                VariantType::Float,
                g_bake_interval,
                s_bake_interval,
            ))
            .property(property(
                "point_count",
                VariantType::Int,
                g_point_count,
                |object, value| {
                    let _ = m_set_point_count(object, &[Variant::Int(value.as_int())]);
                },
            ))
            .property(property(
                "point_{index}/in",
                VariantType::Vector2,
                g_point_in,
                s_point_in,
            ))
            .property(property(
                "point_{index}/out",
                VariantType::Vector2,
                g_point_out,
                s_point_out,
            ))
            .property(property(
                "point_{index}/position",
                VariantType::Vector2,
                g_point_position,
                s_point_position,
            )),
    )
    .expect("Curve2D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::curve::init_curve_classes();
        guard
    }

    fn curve() -> bodot_core::object::ObjectHandle {
        Object::new("Curve2D").unwrap()
    }

    #[test]
    fn baked_length_and_sampling() {
        let _guard = setup();
        let node = curve();
        let mut object = node.lock().unwrap();
        object
            .call("add_point", &[Variant::Vector2(Vector2::ZERO)])
            .unwrap();
        object
            .call("add_point", &[Variant::Vector2(Vector2::new(10.0, 0.0))])
            .unwrap();
        let Variant::Float(length) = object.call("get_baked_length", &[]).unwrap() else {
            panic!("expected a float");
        };
        assert!((length - 10.0).abs() < 0.1, "baked length {length}");
        let Variant::Vector2(mid) = object.call("samplef", &[Variant::Float(0.5)]).unwrap() else {
            panic!("expected a point");
        };
        assert!(
            (mid.x - 5.0).abs() < 0.1 && mid.y.abs() < 1e-5,
            "samplef {mid:?}"
        );
        let Variant::Vector2(end) = object
            .call("sample_baked", &[Variant::Float(100.0)])
            .unwrap()
        else {
            panic!("expected a point");
        };
        assert!((end.x - 10.0).abs() < 0.1);
    }

    #[test]
    fn point_count_setter_creates_points() {
        let _guard = setup();
        let node = curve();
        let mut object = node.lock().unwrap();
        object.call("set_point_count", &[Variant::Int(3)]).unwrap();
        assert_eq!(object.get("point_count"), Variant::Int(3));
        assert_eq!(
            object.get("point_2/position"),
            Variant::Vector2(Vector2::ZERO)
        );
    }
}
