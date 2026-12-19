//! 2D shape data and convex geometry, mirroring `servers/physics_2d/shapes/`
//! and `core/math/geometry_2d.cpp` for the parts the server needs.
//!
//! Every shape stores the same `Dictionary` payload `shape_set_data` accepts and
//! `shape_get_data` returns, so a round trip through the server is lossless.
//! Collision works on a shape *core* (a point, a segment or a polygon) plus a
//! radius, which covers circles, capsules and all polygon shapes uniformly.

use bodot_core::math::{Rect2, Transform2D, Vector2};
use bodot_core::string::GString;
use bodot_core::variant::{Dictionary, PackedVector2Array, Variant};

/// Godot's `real_t` in a single-precision build.
#[allow(non_camel_case_types)]
pub type real = f32;

/// `PhysicsServer2D::ShapeType`.
pub mod shape_type {
    pub const WORLD_BOUNDARY: i64 = 0;
    pub const SEPARATION_RAY: i64 = 1;
    pub const SEGMENT: i64 = 2;
    pub const CIRCLE: i64 = 3;
    pub const RECTANGLE: i64 = 4;
    pub const CAPSULE: i64 = 5;
    pub const CONVEX_POLYGON: i64 = 6;
    pub const CONCAVE_POLYGON: i64 = 7;
    pub const CUSTOM: i64 = 8;
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeData {
    WorldBoundary { normal: Vector2, distance: real },
    SeparationRay { length: real, slide_on_slope: bool },
    Segment { a: Vector2, b: Vector2 },
    Circle { radius: real },
    Rectangle { size: Vector2 },
    Capsule { radius: real, height: real },
    ConvexPolygon { points: Vec<Vector2> },
    ConcavePolygon { segments: Vec<Vector2> },
}

impl ShapeData {
    pub fn shape_type(&self) -> i64 {
        match self {
            ShapeData::WorldBoundary { .. } => shape_type::WORLD_BOUNDARY,
            ShapeData::SeparationRay { .. } => shape_type::SEPARATION_RAY,
            ShapeData::Segment { .. } => shape_type::SEGMENT,
            ShapeData::Circle { .. } => shape_type::CIRCLE,
            ShapeData::Rectangle { .. } => shape_type::RECTANGLE,
            ShapeData::Capsule { .. } => shape_type::CAPSULE,
            ShapeData::ConvexPolygon { .. } => shape_type::CONVEX_POLYGON,
            ShapeData::ConcavePolygon { .. } => shape_type::CONCAVE_POLYGON,
        }
    }
}

/// The zero-radius set a shape reduces to; the radius is added back by the
/// narrow phase. `Segment` also covers capsules, `Point` covers circles.
#[derive(Clone, Debug, PartialEq)]
pub enum Core {
    Point(Vector2),
    Segment(Vector2, Vector2),
    Polygon(Vec<Vector2>),
}

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

pub fn dict_vec2(dict: &Dictionary, name: &str) -> Option<Vector2> {
    match dict.get(&key(name)) {
        Some(Variant::Vector2(v)) => Some(v),
        _ => None,
    }
}

pub fn dict_real(dict: &Dictionary, name: &str, default: real) -> real {
    match dict.get(&key(name)) {
        Some(Variant::Float(v)) => v as real,
        Some(Variant::Int(v)) => v as real,
        _ => default,
    }
}

pub fn dict_bool(dict: &Dictionary, name: &str, default: bool) -> bool {
    match dict.get(&key(name)) {
        Some(Variant::Bool(v)) => v,
        _ => default,
    }
}

pub fn dict_points(dict: &Dictionary, name: &str) -> Option<Vec<Vector2>> {
    match dict.get(&key(name)) {
        Some(Variant::PackedVector2Array(points)) => Some(points.as_slice().to_vec()),
        _ => None,
    }
}

impl ShapeData {
    /// `shape_set_data`: parses the payload documented for each shape type.
    pub fn from_variant(kind: i64, value: &Variant) -> Result<Self, String> {
        let dict = match value {
            Variant::Dictionary(dict) => dict.clone(),
            Variant::Nil => Dictionary::new(),
            other => {
                return Err(format!(
                    "shape_set_data: expected a Dictionary, got {}",
                    other.type_name()
                ))
            }
        };
        Ok(match kind {
            shape_type::WORLD_BOUNDARY => ShapeData::WorldBoundary {
                normal: dict_vec2(&dict, "normal").unwrap_or(Vector2::new(0.0, -1.0)),
                distance: dict_real(&dict, "distance", 0.0),
            },
            shape_type::SEPARATION_RAY => ShapeData::SeparationRay {
                length: dict_real(&dict, "length", 1.0),
                slide_on_slope: dict_bool(&dict, "slide_on_slope", false),
            },
            shape_type::SEGMENT => ShapeData::Segment {
                a: dict_vec2(&dict, "a").unwrap_or(Vector2::ZERO),
                b: dict_vec2(&dict, "b").unwrap_or(Vector2::ZERO),
            },
            shape_type::CIRCLE => ShapeData::Circle {
                radius: dict_real(&dict, "radius", 0.0),
            },
            shape_type::RECTANGLE => ShapeData::Rectangle {
                size: dict_vec2(&dict, "size").unwrap_or(Vector2::ZERO),
            },
            shape_type::CAPSULE => ShapeData::Capsule {
                radius: dict_real(&dict, "radius", 0.0),
                height: dict_real(&dict, "height", 0.0),
            },
            shape_type::CONVEX_POLYGON => {
                let points = dict_points(&dict, "points")
                    .ok_or_else(|| "convex polygon shape needs a points array".to_string())?;
                if points.len() < 3 {
                    return Err("convex polygon shape needs at least three points".to_string());
                }
                ShapeData::ConvexPolygon { points }
            }
            shape_type::CONCAVE_POLYGON => {
                let segments = dict_points(&dict, "segments")
                    .ok_or_else(|| "concave polygon shape needs a segments array".to_string())?;
                if segments.len() < 2 || segments.len() % 2 != 0 {
                    return Err("concave polygon segments must be point pairs".to_string());
                }
                ShapeData::ConcavePolygon { segments }
            }
            other => return Err(format!("unsupported shape type {other}")),
        })
    }

    pub fn to_variant(&self) -> Variant {
        let dict = Dictionary::new();
        match self {
            ShapeData::WorldBoundary { normal, distance } => {
                dict.insert(key("normal"), Variant::Vector2(*normal));
                dict.insert(key("distance"), Variant::Float(*distance as f64));
            }
            ShapeData::SeparationRay {
                length,
                slide_on_slope,
            } => {
                dict.insert(key("length"), Variant::Float(*length as f64));
                dict.insert(key("slide_on_slope"), Variant::Bool(*slide_on_slope));
            }
            ShapeData::Segment { a, b } => {
                dict.insert(key("a"), Variant::Vector2(*a));
                dict.insert(key("b"), Variant::Vector2(*b));
            }
            ShapeData::Circle { radius } => {
                dict.insert(key("radius"), Variant::Float(*radius as f64));
            }
            ShapeData::Rectangle { size } => {
                dict.insert(key("size"), Variant::Vector2(*size));
            }
            ShapeData::Capsule { radius, height } => {
                dict.insert(key("radius"), Variant::Float(*radius as f64));
                dict.insert(key("height"), Variant::Float(*height as f64));
            }
            ShapeData::ConvexPolygon { points } => {
                dict.insert(
                    key("points"),
                    Variant::PackedVector2Array(PackedVector2Array::from_slice(points)),
                );
            }
            ShapeData::ConcavePolygon { segments } => {
                dict.insert(
                    key("segments"),
                    Variant::PackedVector2Array(PackedVector2Array::from_slice(segments)),
                );
            }
        }
        Variant::Dictionary(dict)
    }

    /// Half the length of the capsule's core segment (`height` includes caps).
    pub fn capsule_half_height(radius: real, height: real) -> real {
        (height * 0.5 - radius).max(0.0)
    }

    pub fn core(&self) -> Core {
        match self {
            ShapeData::Circle { .. } => Core::Point(Vector2::ZERO),
            ShapeData::Capsule { radius, height } => {
                let half = Self::capsule_half_height(*radius, *height);
                Core::Segment(Vector2::new(0.0, -half), Vector2::new(0.0, half))
            }
            ShapeData::Rectangle { size } => Core::Polygon(vec![
                Vector2::new(-size.x * 0.5, -size.y * 0.5),
                Vector2::new(size.x * 0.5, -size.y * 0.5),
                Vector2::new(size.x * 0.5, size.y * 0.5),
                Vector2::new(-size.x * 0.5, size.y * 0.5),
            ]),
            ShapeData::ConvexPolygon { points } => Core::Polygon(points.clone()),
            ShapeData::Segment { a, b } => Core::Segment(*a, *b),
            ShapeData::WorldBoundary { .. } | ShapeData::SeparationRay { .. } => {
                Core::Point(Vector2::ZERO)
            }
            ShapeData::ConcavePolygon { segments } => {
                let first = segments.first().copied().unwrap_or(Vector2::ZERO);
                let second = segments.get(1).copied().unwrap_or(Vector2::ZERO);
                Core::Segment(first, second)
            }
        }
    }

    pub fn radius(&self) -> real {
        match self {
            ShapeData::Circle { radius } => *radius,
            ShapeData::Capsule { radius, .. } => *radius,
            _ => 0.0,
        }
    }

    pub fn aabb(&self) -> Rect2 {
        match self {
            ShapeData::WorldBoundary { .. } => Rect2::new(
                Vector2::new(-1.0e10, -1.0e10),
                Vector2::new(2.0e10, 2.0e10),
            ),
            ShapeData::SeparationRay { length, .. } => {
                Rect2::new(Vector2::new(0.0, -0.01), Vector2::new(*length, 0.02))
            }
            ShapeData::Segment { a, b } => {
                let min = a.min(*b);
                let max = a.max(*b);
                Rect2::new(min, max - min)
            }
            ShapeData::Circle { radius } => {
                Rect2::new(Vector2::splat(-*radius), Vector2::splat(radius * 2.0))
            }
            ShapeData::Rectangle { size } => Rect2::new(-*size * 0.5, *size),
            ShapeData::Capsule { radius, height } => {
                let half = Self::capsule_half_height(*radius, *height) + radius;
                Rect2::new(
                    Vector2::new(-*radius, -half),
                    Vector2::new(radius * 2.0, half * 2.0),
                )
            }
            ShapeData::ConvexPolygon { points } => points_aabb(points),
            ShapeData::ConcavePolygon { segments } => points_aabb(segments),
        }
    }

    /// Area of the solid shape, used for automatic mass and inertia.
    pub fn area(&self) -> real {
        match self {
            ShapeData::Circle { radius } => std::f32::consts::PI * radius * radius,
            ShapeData::Rectangle { size } => size.x * size.y,
            ShapeData::Capsule { radius, height } => {
                let half = Self::capsule_half_height(*radius, *height);
                std::f32::consts::PI * radius * radius + 4.0 * radius * half
            }
            ShapeData::ConvexPolygon { points } => polygon_area(points).abs(),
            ShapeData::Segment { a, b } => a.distance_to(*b),
            ShapeData::SeparationRay { length, .. } => *length,
            ShapeData::ConcavePolygon { .. } | ShapeData::WorldBoundary { .. } => 0.0,
        }
    }

    /// Moment of inertia per unit mass about the shape origin.
    pub fn inertia_per_mass(&self) -> real {
        match self {
            ShapeData::Circle { radius } => radius * radius * 0.5,
            ShapeData::Rectangle { size } => (size.x * size.x + size.y * size.y) / 12.0,
            ShapeData::Capsule { radius, height } => {
                let half = Self::capsule_half_height(*radius, *height);
                (radius * radius * 0.5 + half * half / 3.0).max(0.0001)
            }
            ShapeData::ConvexPolygon { points } => {
                let area = polygon_area(points).abs().max(0.0001);
                let mut numerator = 0.0;
                for index in 0..points.len() {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    numerator += a.cross(b) * (a.dot(a) + a.dot(b) + b.dot(b));
                }
                (numerator / (6.0 * area)).abs().max(0.0001)
            }
            _ => 0.0001,
        }
    }

    pub fn contains_point(&self, point: Vector2) -> bool {
        match self {
            ShapeData::Circle { radius } => point.length_squared() <= radius * radius,
            ShapeData::Rectangle { size } => {
                point.x.abs() <= size.x * 0.5 && point.y.abs() <= size.y * 0.5
            }
            ShapeData::Capsule { radius, height } => {
                let half = Self::capsule_half_height(*radius, *height);
                let core = Vector2::new(0.0, point.y.clamp(-half, half));
                point.distance_squared_to(core) <= radius * radius
            }
            ShapeData::ConvexPolygon { points } => point_in_polygon(point, points),
            ShapeData::Segment { a, b } => {
                closest_point_on_segment(point, *a, *b).distance_to(point) < 0.01
            }
            ShapeData::ConcavePolygon { segments } => segments.chunks_exact(2).any(|pair| {
                closest_point_on_segment(point, pair[0], pair[1]).distance_to(point) < 0.01
            }),
            ShapeData::WorldBoundary { normal, distance } => normal.dot(point) <= *distance,
            ShapeData::SeparationRay { .. } => false,
        }
    }
}

fn points_aabb(points: &[Vector2]) -> Rect2 {
    let mut min = points.first().copied().unwrap_or(Vector2::ZERO);
    let mut max = min;
    for point in points {
        min = min.min(*point);
        max = max.max(*point);
    }
    Rect2::new(min, max - min)
}

pub fn polygon_area(points: &[Vector2]) -> real {
    let mut sum = 0.0;
    for index in 0..points.len() {
        sum += points[index].cross(points[(index + 1) % points.len()]);
    }
    sum * 0.5
}

pub fn point_in_polygon(point: Vector2, polygon: &[Vector2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[j];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn closest_point_on_segment(point: Vector2, a: Vector2, b: Vector2) -> Vector2 {
    let ab = b - a;
    let length_squared = ab.length_squared();
    if length_squared <= 1.0e-12 {
        return a;
    }
    let t = ((point - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    a + ab * t
}

pub fn segment_segment_closest(
    p1: Vector2,
    q1: Vector2,
    p2: Vector2,
    q2: Vector2,
) -> (Vector2, Vector2) {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (mut s, mut t);
    if a <= 1.0e-12 && e <= 1.0e-12 {
        return (p1, p2);
    }
    if a <= 1.0e-12 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1.0e-12 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            s = if denom.abs() > 1.0e-12 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }
    (p1 + d1 * s, p2 + d2 * t)
}

pub fn closest_point_on_polygon(point: Vector2, polygon: &[Vector2]) -> (Vector2, bool) {
    if polygon.len() == 1 {
        return (polygon[0], polygon[0].distance_to(point) < 1.0e-6);
    }
    let mut best = polygon[0];
    let mut best_distance = real::INFINITY;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let candidate = closest_point_on_segment(point, polygon[j], polygon[i]);
        let distance = candidate.distance_squared_to(point);
        if distance < best_distance {
            best_distance = distance;
            best = candidate;
        }
        j = i;
    }
    (best, point_in_polygon(point, polygon))
}

pub fn transform_core(core: &Core, transform: Transform2D) -> Core {
    match core {
        Core::Point(p) => Core::Point(transform * *p),
        Core::Segment(a, b) => Core::Segment(transform * *a, transform * *b),
        Core::Polygon(points) => Core::Polygon(points.iter().map(|p| transform * *p).collect()),
    }
}

pub fn core_points(core: &Core) -> Vec<Vector2> {
    match core {
        Core::Point(p) => vec![*p],
        Core::Segment(a, b) => vec![*a, *b],
        Core::Polygon(points) => points.clone(),
    }
}

pub fn aabb_for(shape: &ShapeData, transform: Transform2D) -> Rect2 {
    let local = shape.aabb();
    let corners = [
        local.position,
        local.position + Vector2::new(local.size.x, 0.0),
        local.position + local.size,
        local.position + Vector2::new(0.0, local.size.y),
    ];
    let mut min = transform * corners[0];
    let mut max = min;
    for corner in corners {
        let point = transform * corner;
        min = min.min(point);
        max = max.max(point);
    }
    Rect2::new(min, max - min)
}
