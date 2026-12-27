//! `Shape3D` data owned by `PhysicsServer3D` (`servers/physics_server_3d.h`).

use bodot_core::math::{Plane, Transform3D, Vector3};
use bodot_core::variant::{Dictionary, PackedFloat32Array, PackedVector3Array, Variant};

pub mod shape_type {
    pub const WORLD_BOUNDARY: i64 = 0;
    pub const SEPARATION_RAY: i64 = 1;
    pub const SPHERE: i64 = 2;
    pub const BOX: i64 = 3;
    pub const CAPSULE: i64 = 4;
    pub const CYLINDER: i64 = 5;
    pub const CONVEX_POLYGON: i64 = 6;
    pub const CONCAVE_POLYGON: i64 = 7;
    pub const HEIGHTMAP: i64 = 8;
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeData3D {
    WorldBoundary {
        plane: Plane,
    },
    SeparationRay {
        length: f32,
        slide_on_slope: bool,
    },
    Sphere {
        radius: f32,
    },
    Box {
        size: Vector3,
    },
    Capsule {
        radius: f32,
        height: f32,
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
    ConvexPolygon {
        points: Vec<Vector3>,
    },
    ConcavePolygon {
        faces: Vec<Vector3>,
    },
    Heightmap {
        width: i32,
        depth: i32,
        heights: Vec<f32>,
        scale: Vector3,
    },
}

fn key(name: &str) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(name))
}

fn dict_vector(dict: &Dictionary, name: &str) -> Vector3 {
    match dict.get(&key(name)) {
        Some(Variant::Vector3(vector)) => vector,
        _ => Vector3::ZERO,
    }
}

fn dict_float(dict: &Dictionary, name: &str) -> f32 {
    dict.get(&key(name))
        .map(|value| value.as_float() as f32)
        .unwrap_or(0.0)
}

impl ShapeData3D {
    pub fn shape_type(&self) -> i64 {
        match self {
            ShapeData3D::WorldBoundary { .. } => shape_type::WORLD_BOUNDARY,
            ShapeData3D::SeparationRay { .. } => shape_type::SEPARATION_RAY,
            ShapeData3D::Sphere { .. } => shape_type::SPHERE,
            ShapeData3D::Box { .. } => shape_type::BOX,
            ShapeData3D::Capsule { .. } => shape_type::CAPSULE,
            ShapeData3D::Cylinder { .. } => shape_type::CYLINDER,
            ShapeData3D::ConvexPolygon { .. } => shape_type::CONVEX_POLYGON,
            ShapeData3D::ConcavePolygon { .. } => shape_type::CONCAVE_POLYGON,
            ShapeData3D::Heightmap { .. } => shape_type::HEIGHTMAP,
        }
    }

    /// `shape_set_data`: a `Dictionary` with the same keys upstream uses.
    pub fn from_variant(value: &Variant) -> Option<Self> {
        let Variant::Dictionary(dict) = value else {
            return None;
        };
        let type_name = match dict.get(&key("type")) {
            Some(Variant::String(name)) => name.to_string(),
            Some(Variant::Int(id)) => match id {
                shape_type::SPHERE => "Sphere".into(),
                shape_type::BOX => "Box".into(),
                shape_type::CAPSULE => "Capsule".into(),
                shape_type::CYLINDER => "Cylinder".into(),
                shape_type::CONVEX_POLYGON => "ConvexPolygon".into(),
                shape_type::CONCAVE_POLYGON => "ConcavePolygon".into(),
                shape_type::WORLD_BOUNDARY => "WorldBoundary".into(),
                shape_type::SEPARATION_RAY => "SeparationRay".into(),
                shape_type::HEIGHTMAP => "Heightmap".into(),
                _ => return None,
            },
            _ => return None,
        };
        Some(match type_name.as_str() {
            "Sphere" => ShapeData3D::Sphere {
                radius: dict_float(dict, "radius"),
            },
            "Box" => ShapeData3D::Box {
                size: dict_vector(dict, "size"),
            },
            "Capsule" => ShapeData3D::Capsule {
                radius: dict_float(dict, "radius"),
                height: dict_float(dict, "height"),
            },
            "Cylinder" => ShapeData3D::Cylinder {
                radius: dict_float(dict, "radius"),
                height: dict_float(dict, "height"),
            },
            "ConvexPolygon" => ShapeData3D::ConvexPolygon {
                points: points_of(dict, "points"),
            },
            "ConcavePolygon" => ShapeData3D::ConcavePolygon {
                faces: points_of(dict, "faces"),
            },
            "WorldBoundary" => ShapeData3D::WorldBoundary {
                plane: match dict.get(&key("plane")) {
                    Some(Variant::Plane(plane)) => plane,
                    _ => Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0),
                },
            },
            "SeparationRay" => ShapeData3D::SeparationRay {
                length: dict_float(dict, "length"),
                slide_on_slope: dict
                    .get(&key("slide_on_slope"))
                    .map(|value| value.as_bool())
                    .unwrap_or(false),
            },
            _ => return None,
        })
    }

    pub fn to_variant(&self) -> Variant {
        let dict = Dictionary::new();
        match self {
            ShapeData3D::Sphere { radius } => {
                dict.insert(key("type"), key("Sphere"));
                dict.insert(key("radius"), Variant::Float(*radius as f64));
            }
            ShapeData3D::Box { size } => {
                dict.insert(key("type"), key("Box"));
                dict.insert(key("size"), Variant::Vector3(*size));
            }
            ShapeData3D::Capsule { radius, height } => {
                dict.insert(key("type"), key("Capsule"));
                dict.insert(key("radius"), Variant::Float(*radius as f64));
                dict.insert(key("height"), Variant::Float(*height as f64));
            }
            ShapeData3D::Cylinder { radius, height } => {
                dict.insert(key("type"), key("Cylinder"));
                dict.insert(key("radius"), Variant::Float(*radius as f64));
                dict.insert(key("height"), Variant::Float(*height as f64));
            }
            ShapeData3D::ConvexPolygon { points } => {
                dict.insert(key("type"), key("ConvexPolygon"));
                dict.insert(
                    key("points"),
                    Variant::PackedVector3Array(PackedVector3Array::from_slice(points)),
                );
            }
            ShapeData3D::ConcavePolygon { faces } => {
                dict.insert(key("type"), key("ConcavePolygon"));
                dict.insert(
                    key("faces"),
                    Variant::PackedVector3Array(PackedVector3Array::from_slice(faces)),
                );
            }
            ShapeData3D::WorldBoundary { plane } => {
                dict.insert(key("type"), key("WorldBoundary"));
                dict.insert(key("plane"), Variant::Plane(*plane));
            }
            ShapeData3D::SeparationRay {
                length,
                slide_on_slope,
            } => {
                dict.insert(key("type"), key("SeparationRay"));
                dict.insert(key("length"), Variant::Float(*length as f64));
                dict.insert(key("slide_on_slope"), Variant::Bool(*slide_on_slope));
            }
            ShapeData3D::Heightmap {
                width,
                depth,
                heights,
                scale,
            } => {
                dict.insert(key("type"), key("Heightmap"));
                dict.insert(key("width"), Variant::Int(*width as i64));
                dict.insert(key("depth"), Variant::Int(*depth as i64));
                dict.insert(
                    key("heights"),
                    Variant::PackedFloat32Array(PackedFloat32Array::from_slice(heights)),
                );
                dict.insert(key("scale"), Variant::Vector3(*scale));
            }
        }
        Variant::Dictionary(dict)
    }

    /// Point containment for areas (sphere/box/capsule/cylinder/convex hull).
    pub fn contains_point(&self, transform: Transform3D, point: Vector3) -> bool {
        let local = transform.affine_inverse() * point;
        match self {
            ShapeData3D::Sphere { radius } => local.length_squared() <= radius * radius,
            ShapeData3D::Box { size } => {
                let half = *size * 0.5;
                local.x.abs() <= half.x && local.y.abs() <= half.y && local.z.abs() <= half.z
            }
            ShapeData3D::Capsule { radius, height } => {
                let half = (height * 0.5 - radius).max(0.0);
                let clamped = local.y.clamp(-half, half);
                let axis_point = Vector3::new(0.0, clamped, 0.0);
                (local - axis_point).length_squared() <= radius * radius
            }
            ShapeData3D::Cylinder { radius, height } => {
                local.y.abs() <= height * 0.5
                    && local.x * local.x + local.z * local.z <= radius * radius
            }
            ShapeData3D::ConvexPolygon { points } => {
                // Convex hull test against every face plane is not available yet;
                // the AABB of the hull is the conservative stand-in.
                let mut min = Vector3::new(f32::MAX, f32::MAX, f32::MAX);
                let mut max = Vector3::new(f32::MIN, f32::MIN, f32::MIN);
                for point in points {
                    min = Vector3::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z));
                    max = Vector3::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z));
                }
                local.x >= min.x
                    && local.x <= max.x
                    && local.y >= min.y
                    && local.y <= max.y
                    && local.z >= min.z
                    && local.z <= max.z
            }
            ShapeData3D::WorldBoundary { plane } => plane.distance_to(point) >= 0.0,
            _ => false,
        }
    }
}

fn points_of(dict: &Dictionary, name: &str) -> Vec<Vector3> {
    match dict.get(&key(name)) {
        Some(Variant::PackedVector3Array(points)) => points.as_slice().to_vec(),
        _ => Vec::new(),
    }
}
