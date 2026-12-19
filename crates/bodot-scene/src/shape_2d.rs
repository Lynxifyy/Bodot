//! `Shape2D` resources: the geometry `CollisionShape2D` and `CollisionPolygon2D`
//! hand to `PhysicsServer2D`, mirroring `scene/resources/shape_2d.cpp` and the
//! concrete shapes in `scene/resources/2d/`.

use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{Rect2, Vector2};
use bodot_core::object::{
    class_db, method, register_class, ClassInfo, Object, PropertyDef, PropertyInfo,
};
use bodot_core::variant::{PackedVector2Array, Variant, VariantType};
use bodot_servers::physics_2d::shape::ShapeData;

pub const SHAPE_RECTANGLE: i64 = 0;
pub const SHAPE_CIRCLE: i64 = 1;
pub const SHAPE_CAPSULE: i64 = 2;
pub const SHAPE_SEGMENT: i64 = 3;
pub const SHAPE_WORLD_BOUNDARY: i64 = 4;
pub const SHAPE_CONVEX_POLYGON: i64 = 5;
pub const SHAPE_CONCAVE_POLYGON: i64 = 6;

#[derive(Clone, Debug)]
pub struct Shape2DState {
    pub kind: i64,
    pub custom_solver_bias: f32,
    pub size: Vector2,
    pub radius: f32,
    pub height: f32,
    pub a: Vector2,
    pub b: Vector2,
    pub normal: Vector2,
    pub distance: f32,
    pub points: Vec<Vector2>,
    pub segments: Vec<Vector2>,
}

impl Default for Shape2DState {
    fn default() -> Self {
        Self {
            kind: SHAPE_RECTANGLE,
            custom_solver_bias: 0.0,
            size: Vector2::new(20.0, 20.0),
            radius: 10.0,
            height: 20.0,
            a: Vector2::new(-10.0, 0.0),
            b: Vector2::new(10.0, 0.0),
            normal: Vector2::new(0.0, -1.0),
            distance: 0.0,
            points: Vec::new(),
            segments: Vec::new(),
        }
    }
}

impl Shape2DState {
    fn of(kind: i64) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    pub fn rect(&self) -> Rect2 {
        match self.kind {
            SHAPE_CIRCLE => Rect2::new(
                Vector2::new(-self.radius, -self.radius),
                Vector2::new(self.radius * 2.0, self.radius * 2.0),
            ),
            SHAPE_CAPSULE => Rect2::new(
                Vector2::new(-self.radius, -self.height * 0.5),
                Vector2::new(self.radius * 2.0, self.height),
            ),
            SHAPE_SEGMENT => {
                let min = Vector2::new(self.a.x.min(self.b.x), self.a.y.min(self.b.y));
                let max = Vector2::new(self.a.x.max(self.b.x), self.a.y.max(self.b.y));
                Rect2::new(min, max - min)
            }
            SHAPE_CONVEX_POLYGON | SHAPE_CONCAVE_POLYGON => {
                let points: &[Vector2] = if self.kind == SHAPE_CONVEX_POLYGON {
                    &self.points
                } else {
                    &self.segments
                };
                let Some(first) = points.first() else {
                    return Rect2::new(Vector2::ZERO, Vector2::ZERO);
                };
                let mut min = *first;
                let mut max = *first;
                for point in points {
                    min = Vector2::new(min.x.min(point.x), min.y.min(point.y));
                    max = Vector2::new(max.x.max(point.x), max.y.max(point.y));
                }
                Rect2::new(min, max - min)
            }
            _ => Rect2::new(
                Vector2::new(-self.size.x * 0.5, -self.size.y * 0.5),
                self.size,
            ),
        }
    }

    pub fn to_shape_data(&self) -> ShapeData {
        match self.kind {
            SHAPE_CIRCLE => ShapeData::Circle {
                radius: self.radius,
            },
            SHAPE_CAPSULE => ShapeData::Capsule {
                radius: self.radius,
                height: self.height,
            },
            SHAPE_SEGMENT => ShapeData::Segment {
                a: self.a,
                b: self.b,
            },
            SHAPE_WORLD_BOUNDARY => ShapeData::WorldBoundary {
                normal: self.normal,
                distance: self.distance,
            },
            SHAPE_CONVEX_POLYGON => ShapeData::ConvexPolygon {
                points: self.points.clone(),
            },
            SHAPE_CONCAVE_POLYGON => ShapeData::ConcavePolygon {
                segments: self.segments.clone(),
            },
            _ => ShapeData::Rectangle { size: self.size },
        }
    }
}

/// `ShapeData` for a `Shape2D` resource object, if it is one.
pub fn shape_data_for(object: &Object) -> Option<ShapeData> {
    object.state::<Shape2DState>().map(|state| state.to_shape_data())
}

pub fn shape_data_for_id(id: u64) -> Option<ShapeData> {
    let handle = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))?;
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    shape_data_for(&object)
}

fn state_of(object: &Object) -> Option<&Shape2DState> {
    object.state::<Shape2DState>()
}

fn get_bias(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Float(state.custom_solver_bias as f64))
        .unwrap_or(Variant::Nil)
}

fn set_bias(object: &mut Object, value: Variant) {
    let bias = value.as_float() as f32;
    if let Some(state) = object.state_mut::<Shape2DState>() {
        state.custom_solver_bias = bias;
    }
}

fn m_get_rect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(state_of(object)
        .map(|state| Variant::Rect2(state.rect()))
        .unwrap_or(Variant::Nil))
}

fn m_get_rect_for(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_get_rect(object, &[])
}

macro_rules! float_prop {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::Float(state.$field as f64))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            let value = value.as_float() as f32;
            if let Some(state) = object.state_mut::<Shape2DState>() {
                state.$field = value;
            }
        }
    };
}

macro_rules! vec2_prop {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::Vector2(state.$field))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            if let Variant::Vector2(value) = value {
                if let Some(state) = object.state_mut::<Shape2DState>() {
                    state.$field = value;
                }
            }
        }
    };
}

float_prop!(get_radius, set_radius, radius);
float_prop!(get_height, set_height, height);
float_prop!(get_distance, set_distance, distance);
vec2_prop!(get_size, set_size, size);
vec2_prop!(get_a, set_a, a);
vec2_prop!(get_b, set_b, b);
vec2_prop!(get_normal, set_normal, normal);

fn get_points(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::PackedVector2Array(PackedVector2Array::from_slice(&state.points)))
        .unwrap_or(Variant::Nil)
}

fn set_points(object: &mut Object, value: Variant) {
    if let Variant::PackedVector2Array(points) = value {
        if let Some(state) = object.state_mut::<Shape2DState>() {
            state.points = points.as_slice().to_vec();
        }
    }
}

fn get_segments(object: &Object) -> Variant {
    state_of(object)
        .map(|state| {
            Variant::PackedVector2Array(PackedVector2Array::from_slice(&state.segments))
        })
        .unwrap_or(Variant::Nil)
}

fn set_segments(object: &mut Object, value: Variant) {
    if let Variant::PackedVector2Array(segments) = value {
        if let Some(state) = object.state_mut::<Shape2DState>() {
            state.segments = segments.as_slice().to_vec();
        }
    }
}

fn bias_property(class: ClassInfo) -> ClassInfo {
    class.property(PropertyDef {
        info: PropertyInfo::new("custom_solver_bias", VariantType::Float),
        getter: Some(get_bias),
        setter: Some(set_bias),
        default: Some(Variant::Float(0.0)),
    })
}

fn rect_methods(class: ClassInfo) -> ClassInfo {
    class.method(method("get_rect", &[], VariantType::Rect2, m_get_rect_for))
}

/// Registers `Shape2D` and the 2D shape resources (idempotent).
pub fn init_shape_2d_classes() {
    init_resource_classes();
    if class_db().class_exists("Shape2D") {
        return;
    }
    register_class(bias_property(
        ClassInfo::new("Shape2D", Some("Resource"))
            .abstract_class()
            .constructor(|| Box::new(Shape2DState::default())),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("RectangleShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_RECTANGLE))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("size", VariantType::Vector2),
            getter: Some(get_size),
            setter: Some(set_size),
            default: Some(Variant::Vector2(Vector2::new(20.0, 20.0))),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("CircleShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_CIRCLE))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("radius", VariantType::Float),
            getter: Some(get_radius),
            setter: Some(set_radius),
            default: Some(Variant::Float(10.0)),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("CapsuleShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_CAPSULE))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("radius", VariantType::Float),
            getter: Some(get_radius),
            setter: Some(set_radius),
            default: Some(Variant::Float(10.0)),
        })
        .property(PropertyDef {
            info: PropertyInfo::new("height", VariantType::Float),
            getter: Some(get_height),
            setter: Some(set_height),
            default: Some(Variant::Float(20.0)),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("SegmentShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_SEGMENT))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("a", VariantType::Vector2),
            getter: Some(get_a),
            setter: Some(set_a),
            default: Some(Variant::Vector2(Vector2::new(-10.0, 0.0))),
        })
        .property(PropertyDef {
            info: PropertyInfo::new("b", VariantType::Vector2),
            getter: Some(get_b),
            setter: Some(set_b),
            default: Some(Variant::Vector2(Vector2::new(10.0, 0.0))),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("WorldBoundaryShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_WORLD_BOUNDARY))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("normal", VariantType::Vector2),
            getter: Some(get_normal),
            setter: Some(set_normal),
            default: Some(Variant::Vector2(Vector2::new(0.0, -1.0))),
        })
        .property(PropertyDef {
            info: PropertyInfo::new("distance", VariantType::Float),
            getter: Some(get_distance),
            setter: Some(set_distance),
            default: Some(Variant::Float(0.0)),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("ConvexPolygonShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_CONVEX_POLYGON))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("points", VariantType::PackedVector2Array),
            getter: Some(get_points),
            setter: Some(set_points),
            default: Some(Variant::PackedVector2Array(PackedVector2Array::new())),
        }),
    ))
    .unwrap();
    register_class(rect_methods(
        bias_property(
            ClassInfo::new("ConcavePolygonShape2D", Some("Shape2D"))
                .constructor(|| Box::new(Shape2DState::of(SHAPE_CONCAVE_POLYGON))),
        )
        .property(PropertyDef {
            info: PropertyInfo::new("segments", VariantType::PackedVector2Array),
            getter: Some(get_segments),
            setter: Some(set_segments),
            default: Some(Variant::PackedVector2Array(PackedVector2Array::new())),
        }),
    ))
    .unwrap();
}
