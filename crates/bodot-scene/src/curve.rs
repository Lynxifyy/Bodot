//! `Curve` (`scene/resources/curve.cpp`).
//!
//! Points stay sorted by domain. Each point has independent left/right
//! tangents; linear mode derives them from the neighboring points, free mode
//! keeps the caller's value.

use std::sync::Mutex;

use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{bezier_interpolate, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, signal, ClassInfo, Object,
};
use bodot_core::variant::{Variant, VariantType};

const MIN_DOMAIN_RANGE: f32 = 0.01;
const MIN_VALUE_RANGE: f32 = 0.01;
const CMP_EPSILON: f32 = 1.0e-5;
const DEFAULT_BAKE_RESOLUTION: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TangentMode {
    Free = 0,
    Linear = 1,
}

impl TangentMode {
    fn from_int(value: i64) -> Self {
        match value {
            1 => Self::Linear,
            _ => Self::Free,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePoint {
    pub position: Vector2,
    pub left_tangent: f32,
    pub right_tangent: f32,
    pub left_mode: TangentMode,
    pub right_mode: TangentMode,
}

impl Default for CurvePoint {
    fn default() -> Self {
        Self {
            position: Vector2::ZERO,
            left_tangent: 0.0,
            right_tangent: 0.0,
            left_mode: TangentMode::Free,
            right_mode: TangentMode::Free,
        }
    }
}

#[derive(Debug)]
pub struct CurveState {
    pub points: Vec<CurvePoint>,
    pub bake_resolution: i32,
    pub min_value: f32,
    pub max_value: f32,
    pub min_domain: f32,
    pub max_domain: f32,
    baked: Mutex<Option<Vec<f32>>>,
}

impl Default for CurveState {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            bake_resolution: DEFAULT_BAKE_RESOLUTION,
            min_value: 0.0,
            max_value: 1.0,
            min_domain: 0.0,
            max_domain: 1.0,
            baked: Mutex::new(None),
        }
    }
}

impl CurveState {
    fn invalidate(&mut self) {
        *self.baked.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn domain_range(&self) -> f32 {
        self.max_domain - self.min_domain
    }

    fn get_index(&self, offset: f32) -> usize {
        if self.points.len() <= 1 {
            return 0;
        }
        let mut min = 0;
        let mut max = self.points.len() - 1;
        while max - min > 1 {
            let middle = (min + max) / 2;
            let a = self.points[middle].position.x;
            let b = self.points[middle + 1].position.x;
            if a < offset && b < offset {
                min = middle;
            } else if a > offset {
                max = middle;
            } else {
                return middle;
            }
        }
        if offset > self.points[max].position.x {
            max
        } else {
            min
        }
    }

    fn update_auto_tangents(&mut self, index: usize) {
        if index >= self.points.len() {
            return;
        }
        let position = self.points[index].position;
        if index > 0 {
            let previous = self.points[index - 1].position;
            if self.points[index].left_mode == TangentMode::Linear {
                self.points[index].left_tangent = slope(position, previous);
            }
            if self.points[index - 1].right_mode == TangentMode::Linear {
                self.points[index - 1].right_tangent = slope(previous, position);
            }
        }
        if index + 1 < self.points.len() {
            let next = self.points[index + 1].position;
            if self.points[index].right_mode == TangentMode::Linear {
                self.points[index].right_tangent = slope(position, next);
            }
            if self.points[index + 1].left_mode == TangentMode::Linear {
                self.points[index + 1].left_tangent = slope(next, position);
            }
        }
    }

    fn add_point(&mut self, mut point: CurvePoint) -> usize {
        point.position.x = point.position.x.clamp(self.min_domain, self.max_domain);
        point.position.y = point.position.y.clamp(self.min_value, self.max_value);
        let index = if self.points.is_empty() {
            0
        } else if self.points.len() == 1 {
            usize::from(point.position.x > self.points[0].position.x)
        } else {
            let found = self.get_index(point.position.x);
            if found == 0 && point.position.x < self.points[0].position.x {
                0
            } else {
                found + 1
            }
        };
        self.points.insert(index, point);
        self.update_auto_tangents(index);
        index
    }

    fn sample(&self, offset: f32) -> f32 {
        if self.points.is_empty() {
            return 0.0;
        }
        if self.points.len() == 1 {
            return self.points[0].position.y;
        }
        let index = self.get_index(offset);
        if index == self.points.len() - 1 {
            return self.points[index].position.y;
        }
        let local = offset - self.points[index].position.x;
        if index == 0 && local <= 0.0 {
            return self.points[0].position.y;
        }
        self.sample_local_nocheck(index, local)
    }

    fn sample_local_nocheck(&self, index: usize, local_offset: f32) -> f32 {
        let a = self.points[index];
        let b = self.points[index + 1];
        let mut interval = b.position.x - a.position.x;
        if interval.abs() <= f32::EPSILON {
            return b.position.y;
        }
        let t = local_offset / interval;
        interval /= 3.0;
        let control_a = a.position.y + interval * a.right_tangent;
        let control_b = b.position.y - interval * b.left_tangent;
        bezier_interpolate(a.position.y, control_a, control_b, b.position.y, t)
    }

    fn bake_values(&self) -> Vec<f32> {
        let resolution = self.bake_resolution.clamp(1, 1000) as usize;
        let mut values = vec![0.0; resolution];
        for (index, value) in values
            .iter_mut()
            .enumerate()
            .take(resolution.saturating_sub(1))
            .skip(1)
        {
            let x = self.domain_range() * index as f32 / (resolution - 1) as f32 + self.min_domain;
            *value = self.sample(x);
        }
        if !self.points.is_empty() {
            values[0] = self.points[0].position.y;
            values[resolution - 1] = self.points[self.points.len() - 1].position.y;
        }
        values
    }

    fn with_baked<R>(&self, f: impl FnOnce(&[f32]) -> R) -> R {
        let mut guard = self.baked.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(self.bake_values());
        }
        f(guard.as_ref().expect("baked curve"))
    }

    fn sample_baked(&self, offset: f32) -> f32 {
        if self.points.is_empty() {
            return 0.0;
        }
        self.with_baked(|values| {
            if values.len() == 1 {
                return values[0];
            }
            let range = self.domain_range();
            let position = if range.abs() <= f32::EPSILON {
                0.0
            } else {
                (offset - self.min_domain) / range * (values.len() - 1) as f32
            };
            let mut index = position.floor();
            if index < 0.0 {
                index = 0.0;
            } else if index >= values.len() as f32 {
                return values[values.len() - 1];
            }
            let index = index as usize;
            if index + 1 < values.len() {
                let weight = position - index as f32;
                values[index] + (values[index + 1] - values[index]) * weight
            } else {
                values[values.len() - 1]
            }
        })
    }
}

fn slope(from: Vector2, to: Vector2) -> f32 {
    let direction = (to - from).normalized();
    if direction.x.abs() <= f32::EPSILON {
        0.0
    } else {
        direction.y / direction.x
    }
}

fn state(object: &Object) -> Option<&CurveState> {
    object.state::<CurveState>()
}

fn state_mut(object: &mut Object) -> Option<&mut CurveState> {
    object.state_mut::<CurveState>()
}

fn emit_changed(object: &mut Object) {
    let _ = object.emit_signal("changed", &[]);
}

fn arg_float(args: &[Variant], index: usize, fallback: f32) -> f32 {
    args.get(index)
        .map(|value| value.as_float() as f32)
        .unwrap_or(fallback)
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    args.get(index)
        .map(|value| value.as_int())
        .unwrap_or(fallback)
}

fn arg_vector(args: &[Variant], index: usize) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    }
}

fn m_set_point_count(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let count = arg_int(args, 0, 0).max(0) as usize;
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        let old = state.points.len();
        match old.cmp(&count) {
            std::cmp::Ordering::Greater => {
                state.points.truncate(count);
                changed = true;
            }
            std::cmp::Ordering::Less => {
                let x = if old == 0 {
                    0.0f32.clamp(state.min_domain, state.max_domain)
                } else {
                    state.max_domain
                };
                let y = 0.0f32.clamp(state.min_value, state.max_value);
                for _ in old..count {
                    state.add_point(CurvePoint {
                        position: Vector2::new(x, y),
                        ..CurvePoint::default()
                    });
                }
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

fn m_add_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = CurvePoint {
        position: arg_vector(args, 0),
        left_tangent: arg_float(args, 1, 0.0),
        right_tangent: arg_float(args, 2, 0.0),
        left_mode: TangentMode::from_int(arg_int(args, 3, 0)),
        right_mode: TangentMode::from_int(arg_int(args, 4, 0)),
    };
    let mut index = 0;
    if let Some(state) = state_mut(object) {
        index = state.add_point(point);
        state.invalidate();
    }
    emit_changed(object);
    Ok(Variant::Int(index as i64))
}

fn m_remove_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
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

fn m_clean_dupes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        let mut index = 1;
        while index < state.points.len() {
            if state.points[index - 1].position.x - state.points[index].position.x <= CMP_EPSILON {
                state.points.remove(index);
                changed = true;
            } else {
                index += 1;
            }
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

fn m_bake(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = state(object) {
        state.with_baked(|_| ());
    }
    Ok(Variant::Nil)
}

fn m_get_point_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let position = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.position)
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(position))
}

fn m_set_point_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let value = arg_float(args, 1, 0.0);
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            state.points[index as usize].position.y = value;
            state.update_auto_tangents(index as usize);
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_set_point_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let offset = arg_float(args, 1, 0.0);
    let mut result = -1;
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            let old_index = index as usize;
            let mut moved = state.points.remove(old_index);
            moved.position.x = offset;
            result = state.add_point(moved) as i64;
            if old_index != result as usize {
                state.update_auto_tangents(old_index.min(state.points.len().saturating_sub(1)));
            }
            state.update_auto_tangents(result as usize);
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
    Ok(Variant::Int(result))
}

fn m_get_point_left_tangent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    Ok(Variant::Float(
        state(object)
            .and_then(|state| state.points.get(index.max(0) as usize))
            .map(|point| point.left_tangent)
            .unwrap_or(0.0) as f64,
    ))
}

fn m_get_point_right_tangent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    Ok(Variant::Float(
        state(object)
            .and_then(|state| state.points.get(index.max(0) as usize))
            .map(|point| point.right_tangent)
            .unwrap_or(0.0) as f64,
    ))
}

fn m_get_point_left_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let mode = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.left_mode)
        .unwrap_or(TangentMode::Free);
    Ok(Variant::Int(mode as i64))
}

fn m_get_point_right_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let mode = state(object)
        .and_then(|state| state.points.get(index.max(0) as usize))
        .map(|point| point.right_mode)
        .unwrap_or(TangentMode::Free);
    Ok(Variant::Int(mode as i64))
}

fn set_tangent(object: &mut Object, index: i64, left: bool, value: f32) {
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            let point = &mut state.points[index as usize];
            if left {
                point.left_tangent = value;
                point.left_mode = TangentMode::Free;
            } else {
                point.right_tangent = value;
                point.right_mode = TangentMode::Free;
            }
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
}

fn m_set_point_left_tangent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_tangent(object, arg_int(args, 0, -1), true, arg_float(args, 1, 0.0));
    Ok(Variant::Nil)
}

fn m_set_point_right_tangent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_tangent(object, arg_int(args, 0, -1), false, arg_float(args, 1, 0.0));
    Ok(Variant::Nil)
}

fn set_mode(object: &mut Object, index: i64, left: bool, mode: TangentMode) {
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if index >= 0 && (index as usize) < state.points.len() {
            let index = index as usize;
            if left {
                state.points[index].left_mode = mode;
                if mode == TangentMode::Linear && index > 0 {
                    state.points[index].left_tangent = slope(
                        state.points[index].position,
                        state.points[index - 1].position,
                    );
                }
            } else {
                state.points[index].right_mode = mode;
                if mode == TangentMode::Linear && index + 1 < state.points.len() {
                    state.points[index].right_tangent = slope(
                        state.points[index].position,
                        state.points[index + 1].position,
                    );
                }
            }
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
}

fn m_set_point_left_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_mode(
        object,
        arg_int(args, 0, -1),
        true,
        TangentMode::from_int(arg_int(args, 1, 0)),
    );
    Ok(Variant::Nil)
}

fn m_set_point_right_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_mode(
        object,
        arg_int(args, 0, -1),
        false,
        TangentMode::from_int(arg_int(args, 1, 0)),
    );
    Ok(Variant::Nil)
}

fn m_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0, 0.0);
    Ok(Variant::Float(
        state(object)
            .map(|state| state.sample(offset))
            .unwrap_or(0.0) as f64,
    ))
}

fn m_sample_baked(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = arg_float(args, 0, 0.0);
    Ok(Variant::Float(
        state(object)
            .map(|state| state.sample_baked(offset))
            .unwrap_or(0.0) as f64,
    ))
}

fn g_point_count(object: &Object) -> Variant {
    Variant::Int(state(object).map(|state| state.points.len()).unwrap_or(0) as i64)
}

fn g_bake_resolution(object: &Object) -> Variant {
    Variant::Int(
        state(object)
            .map(|state| state.bake_resolution)
            .unwrap_or(DEFAULT_BAKE_RESOLUTION) as i64,
    )
}

fn s_bake_resolution(object: &mut Object, value: Variant) {
    let resolution = value.as_int().clamp(1, 1000) as i32;
    let mut changed = false;
    if let Some(state) = state_mut(object) {
        if state.bake_resolution != resolution {
            state.bake_resolution = resolution;
            state.invalidate();
            changed = true;
        }
    }
    if changed {
        emit_changed(object);
    }
}

fn g_min_value(object: &Object) -> Variant {
    Variant::Float(state(object).map(|state| state.min_value).unwrap_or(0.0) as f64)
}

fn s_min_value(object: &mut Object, value: Variant) {
    let requested = value.as_float() as f32;
    if let Some(state) = state_mut(object) {
        let mut minimum = requested.min(state.max_value - MIN_VALUE_RANGE);
        for point in &state.points {
            minimum = minimum.min(point.position.y);
        }
        state.min_value = minimum;
    }
    let _ = object.emit_signal("range_changed", &[]);
}

fn g_max_value(object: &Object) -> Variant {
    Variant::Float(state(object).map(|state| state.max_value).unwrap_or(1.0) as f64)
}

fn s_max_value(object: &mut Object, value: Variant) {
    let requested = value.as_float() as f32;
    if let Some(state) = state_mut(object) {
        let mut maximum = requested.max(state.min_value + MIN_VALUE_RANGE);
        for point in &state.points {
            maximum = maximum.max(point.position.y);
        }
        state.max_value = maximum;
    }
    let _ = object.emit_signal("range_changed", &[]);
}

fn g_min_domain(object: &Object) -> Variant {
    Variant::Float(state(object).map(|state| state.min_domain).unwrap_or(0.0) as f64)
}

fn s_min_domain(object: &mut Object, value: Variant) {
    let requested = value.as_float() as f32;
    if let Some(state) = state_mut(object) {
        let mut minimum = requested.min(state.max_domain - MIN_DOMAIN_RANGE);
        if let Some(first) = state.points.first() {
            minimum = minimum.min(first.position.x);
        }
        state.min_domain = minimum;
        state.invalidate();
    }
    emit_changed(object);
    let _ = object.emit_signal("domain_changed", &[]);
}

fn g_max_domain(object: &Object) -> Variant {
    Variant::Float(state(object).map(|state| state.max_domain).unwrap_or(1.0) as f64)
}

fn s_max_domain(object: &mut Object, value: Variant) {
    let requested = value.as_float() as f32;
    if let Some(state) = state_mut(object) {
        let mut maximum = requested.max(state.min_domain + MIN_DOMAIN_RANGE);
        if let Some(last) = state.points.last() {
            maximum = maximum.max(last.position.x);
        }
        state.max_domain = maximum;
        state.invalidate();
    }
    emit_changed(object);
    let _ = object.emit_signal("domain_changed", &[]);
}

fn resolved_name(template: &str) -> String {
    bodot_core::object::current_indexed_property().unwrap_or_else(|| template.to_string())
}

fn point_index_field(template: &str) -> Option<(usize, &'static str)> {
    let name = resolved_name(template);
    let (index, field) = name.strip_prefix("point_")?.split_once('/')?;
    let index = index.parse().ok()?;
    let field = match field {
        "position" => "position",
        "left_tangent" => "left_tangent",
        "right_tangent" => "right_tangent",
        "left_mode" => "left_mode",
        "right_mode" => "right_mode",
        _ => return None,
    };
    Some((index, field))
}

fn g_point_component(object: &Object, template: &str) -> Variant {
    let Some((index, field)) = point_index_field(template) else {
        return Variant::Nil;
    };
    let Some(point) = state(object).and_then(|state| state.points.get(index)) else {
        return Variant::Nil;
    };
    match field {
        "position" => Variant::Vector2(point.position),
        "left_tangent" => Variant::Float(point.left_tangent as f64),
        "right_tangent" => Variant::Float(point.right_tangent as f64),
        "left_mode" => Variant::Int(point.left_mode as i64),
        "right_mode" => Variant::Int(point.right_mode as i64),
        _ => Variant::Nil,
    }
}

fn s_point_component(object: &mut Object, template: &str, value: Variant) {
    let Some((index, field)) = point_index_field(template) else {
        return;
    };
    match field {
        "position" => {
            let Variant::Vector2(position) = value else {
                return;
            };
            let _ = m_set_point_value(
                object,
                &[
                    Variant::Int(index as i64),
                    Variant::Float(position.y as f64),
                ],
            );
            let _ = m_set_point_offset(
                object,
                &[
                    Variant::Int(index as i64),
                    Variant::Float(position.x as f64),
                ],
            );
        }
        "left_tangent" => {
            let _ = m_set_point_left_tangent(
                object,
                &[Variant::Int(index as i64), Variant::Float(value.as_float())],
            );
        }
        "right_tangent" => {
            let _ = m_set_point_right_tangent(
                object,
                &[Variant::Int(index as i64), Variant::Float(value.as_float())],
            );
        }
        "left_mode" => {
            let _ = m_set_point_left_mode(
                object,
                &[Variant::Int(index as i64), Variant::Int(value.as_int())],
            );
        }
        "right_mode" => {
            let _ = m_set_point_right_mode(
                object,
                &[Variant::Int(index as i64), Variant::Int(value.as_int())],
            );
        }
        _ => {}
    }
}

fn g_point_position(object: &Object) -> Variant {
    g_point_component(object, "point_{index}/position")
}
fn g_point_left_tangent(object: &Object) -> Variant {
    g_point_component(object, "point_{index}/left_tangent")
}
fn g_point_right_tangent(object: &Object) -> Variant {
    g_point_component(object, "point_{index}/right_tangent")
}
fn g_point_left_mode(object: &Object) -> Variant {
    g_point_component(object, "point_{index}/left_mode")
}
fn g_point_right_mode(object: &Object) -> Variant {
    g_point_component(object, "point_{index}/right_mode")
}
fn s_point_position(object: &mut Object, value: Variant) {
    s_point_component(object, "point_{index}/position", value)
}
fn s_point_left_tangent(object: &mut Object, value: Variant) {
    s_point_component(object, "point_{index}/left_tangent", value)
}
fn s_point_right_tangent(object: &mut Object, value: Variant) {
    s_point_component(object, "point_{index}/right_tangent", value)
}
fn s_point_left_mode(object: &mut Object, value: Variant) {
    s_point_component(object, "point_{index}/left_mode", value)
}
fn s_point_right_mode(object: &mut Object, value: Variant) {
    s_point_component(object, "point_{index}/right_mode", value)
}

fn m_get_point_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_point_count(object))
}

fn s_point_count(object: &mut Object, value: Variant) {
    let _ = m_set_point_count(object, &[Variant::Int(value.as_int())]);
}

fn m_get_domain_range(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        state(object)
            .map(|state| state.domain_range())
            .unwrap_or(1.0) as f64,
    ))
}

fn m_get_value_range(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        state(object)
            .map(|state| state.max_value - state.min_value)
            .unwrap_or(1.0) as f64,
    ))
}

/// Registers `Curve`.
pub fn init_curve_class() {
    init_resource_classes();
    if class_db().class_exists("Curve") {
        return;
    }
    register_class(
        ClassInfo::new("Curve", Some("Resource"))
            .constructor(|| Box::new(CurveState::default()))
            .constant("TANGENT_FREE", 0)
            .constant("TANGENT_LINEAR", 1)
            .constant("TANGENT_MODE_COUNT", 2)
            .signal(signal("changed", &[]))
            .signal(signal("domain_changed", &[]))
            .signal(signal("range_changed", &[]))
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
                    ("left_tangent", VariantType::Float),
                    ("right_tangent", VariantType::Float),
                    ("left_mode", VariantType::Int),
                    ("right_mode", VariantType::Int),
                ],
                &[
                    Variant::Float(0.0),
                    Variant::Float(0.0),
                    Variant::Int(0),
                    Variant::Int(0),
                ],
                VariantType::Int,
                m_add_point,
            ))
            .method(method(
                "remove_point",
                &[("index", VariantType::Int)],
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
                "get_point_position",
                &[("index", VariantType::Int)],
                VariantType::Vector2,
                m_get_point_position,
            ))
            .method(method(
                "set_point_value",
                &[("index", VariantType::Int), ("y", VariantType::Float)],
                VariantType::Nil,
                m_set_point_value,
            ))
            .method(method(
                "set_point_offset",
                &[("index", VariantType::Int), ("offset", VariantType::Float)],
                VariantType::Int,
                m_set_point_offset,
            ))
            .method(method(
                "sample",
                &[("offset", VariantType::Float)],
                VariantType::Float,
                m_sample,
            ))
            .method(method(
                "sample_baked",
                &[("offset", VariantType::Float)],
                VariantType::Float,
                m_sample_baked,
            ))
            .method(method(
                "get_point_left_tangent",
                &[("index", VariantType::Int)],
                VariantType::Float,
                m_get_point_left_tangent,
            ))
            .method(method(
                "get_point_right_tangent",
                &[("index", VariantType::Int)],
                VariantType::Float,
                m_get_point_right_tangent,
            ))
            .method(method(
                "get_point_left_mode",
                &[("index", VariantType::Int)],
                VariantType::Int,
                m_get_point_left_mode,
            ))
            .method(method(
                "get_point_right_mode",
                &[("index", VariantType::Int)],
                VariantType::Int,
                m_get_point_right_mode,
            ))
            .method(method(
                "set_point_left_tangent",
                &[("index", VariantType::Int), ("tangent", VariantType::Float)],
                VariantType::Nil,
                m_set_point_left_tangent,
            ))
            .method(method(
                "set_point_right_tangent",
                &[("index", VariantType::Int), ("tangent", VariantType::Float)],
                VariantType::Nil,
                m_set_point_right_tangent,
            ))
            .method(method(
                "set_point_left_mode",
                &[("index", VariantType::Int), ("mode", VariantType::Int)],
                VariantType::Nil,
                m_set_point_left_mode,
            ))
            .method(method(
                "set_point_right_mode",
                &[("index", VariantType::Int), ("mode", VariantType::Int)],
                VariantType::Nil,
                m_set_point_right_mode,
            ))
            .method(method(
                "get_domain_range",
                &[],
                VariantType::Float,
                m_get_domain_range,
            ))
            .method(method(
                "get_value_range",
                &[],
                VariantType::Float,
                m_get_value_range,
            ))
            .method(method("clean_dupes", &[], VariantType::Nil, m_clean_dupes))
            .method(method("bake", &[], VariantType::Nil, m_bake))
            .property(property(
                "bake_resolution",
                VariantType::Int,
                g_bake_resolution,
                s_bake_resolution,
            ))
            .property(property(
                "min_value",
                VariantType::Float,
                g_min_value,
                s_min_value,
            ))
            .property(property(
                "max_value",
                VariantType::Float,
                g_max_value,
                s_max_value,
            ))
            .property(property(
                "min_domain",
                VariantType::Float,
                g_min_domain,
                s_min_domain,
            ))
            .property(property(
                "max_domain",
                VariantType::Float,
                g_max_domain,
                s_max_domain,
            ))
            .property(property(
                "point_count",
                VariantType::Int,
                g_point_count,
                s_point_count,
            ))
            .property(property(
                "point_{index}/position",
                VariantType::Vector2,
                g_point_position,
                s_point_position,
            ))
            .property(property(
                "point_{index}/left_tangent",
                VariantType::Float,
                g_point_left_tangent,
                s_point_left_tangent,
            ))
            .property(property(
                "point_{index}/right_tangent",
                VariantType::Float,
                g_point_right_tangent,
                s_point_right_tangent,
            ))
            .property(property(
                "point_{index}/left_mode",
                VariantType::Int,
                g_point_left_mode,
                s_point_left_mode,
            ))
            .property(property(
                "point_{index}/right_mode",
                VariantType::Int,
                g_point_right_mode,
                s_point_right_mode,
            )),
    )
    .expect("Curve");
}

/// Registers the curve and gradient resources as one family.
pub fn init_curve_classes() {
    init_curve_class();
    crate::curve_2d::init_curve_2d_class();
    crate::curve_3d::init_curve_3d_classes();
    crate::gradient::init_gradient_class();
    crate::gradient_texture::init_gradient_texture_classes();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_curve_classes();
        guard
    }

    fn curve() -> bodot_core::object::ObjectHandle {
        Object::new("Curve").unwrap()
    }

    #[test]
    fn samples_between_points() {
        let _guard = setup();
        let node = curve();
        let mut object = node.lock().unwrap();
        object
            .call("add_point", &[Variant::Vector2(Vector2::ZERO)])
            .unwrap();
        object
            .call("add_point", &[Variant::Vector2(Vector2::new(1.0, 1.0))])
            .unwrap();
        assert_eq!(object.get("point_count"), Variant::Int(2));
        let Variant::Float(mid) = object.call("sample", &[Variant::Float(0.5)]).unwrap() else {
            panic!("expected a float");
        };
        assert!((mid - 0.5).abs() < 0.05, "sample midpoint {mid}");
        let Variant::Float(end) = object.call("sample", &[Variant::Float(1.0)]).unwrap() else {
            panic!("expected a float");
        };
        assert!((end - 1.0).abs() < 0.05);
    }

    #[test]
    fn point_count_and_ranges_follow_points() {
        let _guard = setup();
        let node = curve();
        let mut object = node.lock().unwrap();
        object.set("max_domain", Variant::Float(2.0));
        object.set("max_value", Variant::Float(4.0));
        object
            .call("add_point", &[Variant::Vector2(Vector2::new(1.0, 3.0))])
            .unwrap();
        object
            .call("add_point", &[Variant::Vector2(Vector2::new(2.0, 4.0))])
            .unwrap();
        assert_eq!(
            object.call("get_point_count", &[]).unwrap(),
            Variant::Int(2)
        );
        assert_eq!(
            object.call("get_domain_range", &[]).unwrap(),
            Variant::Float(2.0)
        );
        assert_eq!(
            object.call("get_value_range", &[]).unwrap(),
            Variant::Float(4.0)
        );
        object.set("point_count", Variant::Int(0));
        assert_eq!(object.get("point_count"), Variant::Int(0));
    }
}
