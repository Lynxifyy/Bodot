//! `Shape3D` resources, backed by `PhysicsServer3D` shape RIDs.

use bodot_core::math::{Plane, Vector3};
use bodot_core::object::{class_db, init_object_classes, method, property, register_class, ClassInfo, Object, PropertyDef};
use bodot_core::variant::{Array, PackedVector3Array, Variant, VariantType};
use bodot_servers::physics_3d::shape::ShapeData3D;

#[derive(Clone, Debug)]
pub struct Shape3DState {
    pub kind: ShapeData3D,
    pub rid: Option<bodot_core::rid::Rid>,
    pub custom_solver_bias: f32,
}

impl Default for Shape3DState {
    fn default() -> Self {
        Self {
            kind: ShapeData3D::Sphere { radius: 0.5 },
            rid: None,
            custom_solver_bias: 0.0,
        }
    }
}

fn sync(object: &mut Object) {
    let Some(state) = object.state::<Shape3DState>() else {
        return;
    };
    let (rid, kind) = (state.rid, state.kind.clone());
    if let Some(rid) = rid {
        bodot_servers::physics_3d::api::shape_set_data(rid, kind);
    }
}

/// RID of the backing shape, creating it on first use.
pub fn rid_of(object: &mut Object) -> bodot_core::rid::Rid {
    shape_rid(object)
}

fn shape_rid(object: &mut Object) -> bodot_core::rid::Rid {
    if let Some(rid) = object.state::<Shape3DState>().and_then(|state| state.rid) {
        return rid;
    }
    let Some(kind) = object.state::<Shape3DState>().map(|state| state.kind.clone()) else {
        return bodot_core::rid::Rid::none();
    };
    let rid = bodot_servers::physics_3d::api::shape_create(kind.shape_type());
    bodot_servers::physics_3d::api::shape_set_data(rid, kind);
    if let Some(state) = object.state_mut::<Shape3DState>() {
        state.rid = Some(rid);
    }
    rid
}

fn set_kind(object: &mut Object, kind: ShapeData3D) {
    if let Some(state) = object.state_mut::<Shape3DState>() {
        state.kind = kind;
    }
    sync(object);
}

fn kind_of(object: &Object) -> ShapeData3D {
    object
        .state::<Shape3DState>()
        .map(|state| state.kind.clone())
        .unwrap_or(ShapeData3D::Sphere { radius: 0.5 })
}

fn g_radius(object: &Object) -> Variant {
    Variant::Float(match kind_of(object) {
        ShapeData3D::Sphere { radius } => radius,
        ShapeData3D::Capsule { radius, .. } | ShapeData3D::Cylinder { radius, .. } => radius,
        _ => 0.5,
    } as f64)
}

fn s_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    let kind = match kind_of(object) {
        ShapeData3D::Capsule { height, .. } => ShapeData3D::Capsule { radius, height },
        ShapeData3D::Cylinder { height, .. } => ShapeData3D::Cylinder { radius, height },
        _ => ShapeData3D::Sphere { radius },
    };
    set_kind(object, kind);
}

fn g_height(object: &Object) -> Variant {
    Variant::Float(match kind_of(object) {
        ShapeData3D::Capsule { height, .. } | ShapeData3D::Cylinder { height, .. } => height,
        _ => 2.0,
    } as f64)
}

fn s_height(object: &mut Object, value: Variant) {
    let height = value.as_float() as f32;
    let kind = match kind_of(object) {
        ShapeData3D::Capsule { radius, .. } => ShapeData3D::Capsule { radius, height },
        ShapeData3D::Cylinder { radius, .. } => ShapeData3D::Cylinder { radius, height },
        _ => ShapeData3D::Capsule { radius: 0.5, height },
    };
    set_kind(object, kind);
}

fn g_size(object: &Object) -> Variant {
    Variant::Vector3(match kind_of(object) {
        ShapeData3D::Box { size } => size,
        _ => Vector3::ONE,
    })
}

fn s_size(object: &mut Object, value: Variant) {
    if let Variant::Vector3(size) = value {
        set_kind(object, ShapeData3D::Box { size });
    }
}

fn g_points(object: &Object) -> Variant {
    let points = match kind_of(object) {
        ShapeData3D::ConvexPolygon { points } => points,
        _ => Vec::new(),
    };
    Variant::PackedVector3Array(PackedVector3Array::from_slice(&points))
}

fn s_points(object: &mut Object, value: Variant) {
    if let Variant::PackedVector3Array(points) = value {
        set_kind(
            object,
            ShapeData3D::ConvexPolygon {
                points: points.as_slice().to_vec(),
            },
        );
    }
}

fn g_faces(object: &Object) -> Variant {
    let faces = match kind_of(object) {
        ShapeData3D::ConcavePolygon { faces } => faces,
        _ => Vec::new(),
    };
    Variant::PackedVector3Array(PackedVector3Array::from_slice(&faces))
}

fn s_faces(object: &mut Object, value: Variant) {
    if let Variant::PackedVector3Array(faces) = value {
        set_kind(
            object,
            ShapeData3D::ConcavePolygon {
                faces: faces.as_slice().to_vec(),
            },
        );
    }
}

fn g_plane(object: &Object) -> Variant {
    Variant::Plane(match kind_of(object) {
        ShapeData3D::WorldBoundary { plane } => plane,
        _ => Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0),
    })
}

fn s_plane(object: &mut Object, value: Variant) {
    if let Variant::Plane(plane) = value {
        set_kind(object, ShapeData3D::WorldBoundary { plane });
    }
}

fn g_length(object: &Object) -> Variant {
    Variant::Float(match kind_of(object) {
        ShapeData3D::SeparationRay { length, .. } => length,
        _ => 1.0,
    } as f64)
}

fn s_length(object: &mut Object, value: Variant) {
    set_kind(
        object,
        ShapeData3D::SeparationRay {
            length: value.as_float() as f32,
            slide_on_slope: false,
        },
    );
}

fn g_solver_bias(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Shape3DState>()
            .map(|state| state.custom_solver_bias as f64)
            .unwrap_or(0.0),
    )
}

fn s_solver_bias(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Shape3DState>() {
        state.custom_solver_bias = value.as_float() as f32;
    }
}

fn m_get_rect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (min, max) = object
        .state::<Shape3DState>()
        .map(|state| {
            let half = match state.kind {
                ShapeData3D::Box { size } => size * 0.5,
                ShapeData3D::Sphere { radius } => Vector3::new(radius, radius, radius),
                ShapeData3D::Capsule { radius, height } | ShapeData3D::Cylinder { radius, height } => {
                    Vector3::new(radius, height * 0.5, radius)
                }
                _ => Vector3::ZERO,
            };
            (-half, half)
        })
        .unwrap_or((Vector3::ZERO, Vector3::ZERO));
    let _ = Array::new();
    Ok(Variant::Aabb(bodot_core::math::Aabb::new(min, max - min)))
}

fn property3(name: &str, type_: VariantType, getter: bodot_core::object::GetterFn, setter: bodot_core::object::SetterFn) -> PropertyDef {
    property(name, type_, getter, setter)
}

fn ctor_with(kind: ShapeData3D) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(Shape3DState { kind, rid: None, custom_solver_bias: 0.0 })
}

fn ctor_sphere() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::Sphere { radius: 0.5 }) }
fn ctor_box() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::Box { size: Vector3::ONE }) }
fn ctor_capsule() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::Capsule { radius: 0.5, height: 2.0 }) }
fn ctor_cylinder() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::Cylinder { radius: 0.5, height: 2.0 }) }
fn ctor_convex() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::ConvexPolygon { points: Vec::new() }) }
fn ctor_concave() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::ConcavePolygon { faces: Vec::new() }) }
fn ctor_boundary() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::WorldBoundary { plane: Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0) }) }
fn ctor_ray() -> Box<dyn std::any::Any + Send + Sync> { ctor_with(ShapeData3D::SeparationRay { length: 1.0, slide_on_slope: false }) }

fn register_shape(name: &str, ctor: bodot_core::object::CtorFn) {
    let mut info = ClassInfo::new(name, Some("Shape3D"))
        .constructor(ctor)
        .property(property3("custom_solver_bias", VariantType::Float, g_solver_bias, s_solver_bias));
    info = match name {
        "SphereShape3D" => info
            .property(property3("radius", VariantType::Float, g_radius, s_radius)),
        "BoxShape3D" => info
            .property(property3("size", VariantType::Vector3, g_size, s_size)),
        "CapsuleShape3D" | "CylinderShape3D" => info
            .property(property3("radius", VariantType::Float, g_radius, s_radius))
            .property(property3("height", VariantType::Float, g_height, s_height)),
        "ConvexPolygonShape3D" => info
            .property(property3("points", VariantType::PackedVector3Array, g_points, s_points)),
        "ConcavePolygonShape3D" => info
            .property(property3("faces", VariantType::PackedVector3Array, g_faces, s_faces)),
        "WorldBoundaryShape3D" => info
            .property(property3("plane", VariantType::Plane, g_plane, s_plane)),
        "SeparationRayShape3D" => info
            .property(property3("length", VariantType::Float, g_length, s_length)),
        _ => info,
    };
    register_class(info).unwrap();
}

/// Registers `Shape3D` and its concrete resources (idempotent).
pub fn init_shape_3d_classes() {
    init_object_classes();
    if class_db().class_exists("Shape3D") {
        return;
    }
    register_class(
        ClassInfo::new("Shape3D", Some("Resource"))
            .abstract_class()
            .constructor(|| Box::new(Shape3DState::default()))
            .method(method("get_rect", &[], VariantType::Aabb, m_get_rect))
            .property(property3("custom_solver_bias", VariantType::Float, g_solver_bias, s_solver_bias)),
    )
    .unwrap();
    register_shape("SphereShape3D", ctor_sphere);
    register_shape("BoxShape3D", ctor_box);
    register_shape("CapsuleShape3D", ctor_capsule);
    register_shape("CylinderShape3D", ctor_cylinder);
    register_shape("ConvexPolygonShape3D", ctor_convex);
    register_shape("ConcavePolygonShape3D", ctor_concave);
    register_shape("WorldBoundaryShape3D", ctor_boundary);
    register_shape("SeparationRayShape3D", ctor_ray);
}
