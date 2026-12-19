//! Narrow phase: convex manifolds, one-sided segment soup and world boundaries.
//!
//! Circles, capsules and segments reduce to a core (point or segment) plus a
//! radius, so a single closest-feature path covers every pair that involves
//! them. Polygon/polygon pairs use SAT with reference-face clipping, which is
//! what upstream's `SeparatingAxisTheorem` solver does and yields up to two
//! contact points for a resting box.

use super::shape::{
    closest_point_on_polygon, closest_point_on_segment, point_in_polygon, segment_segment_closest,
    transform_core, Core, ShapeData,
};
use bodot_core::math::{Transform2D, Vector2};

/// Godot's `real_t` in a single-precision build.
#[allow(non_camel_case_types)]
pub type real = f32;

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vector2,
    pub depth: real,
}

#[derive(Clone, Debug)]
pub struct Manifold {
    /// Unit normal pointing from shape A to shape B.
    pub normal: Vector2,
    pub contacts: Vec<Contact>,
}

fn core_center(core: &Core) -> Vector2 {
    match core {
        Core::Point(p) => *p,
        Core::Segment(a, b) => (*a + *b) * 0.5,
        Core::Polygon(points) => {
            let mut sum = Vector2::ZERO;
            for point in points {
                sum += *point;
            }
            sum * (1.0 / points.len() as real)
        }
    }
}

fn normalize_or(value: Vector2, fallback: Vector2) -> Vector2 {
    if value.length_squared() > 1.0e-12 {
        value.normalized()
    } else {
        fallback
    }
}

/// Returns the contact manifold with the normal pointing from `a` to `b`.
pub fn collide(
    a: &ShapeData,
    ta: Transform2D,
    b: &ShapeData,
    tb: Transform2D,
) -> Option<Manifold> {
    match (a, b) {
        (ShapeData::WorldBoundary { normal, distance }, _) => {
            boundary_manifold(*normal, *distance, b, tb)
        }
        (_, ShapeData::WorldBoundary { normal, distance }) => {
            boundary_manifold(*normal, *distance, a, ta).map(|mut manifold| {
                manifold.normal = -manifold.normal;
                manifold
            })
        }
        (ShapeData::ConcavePolygon { segments }, _) => segments_manifold(segments, ta, b, tb),
        (_, ShapeData::ConcavePolygon { segments }) => {
            segments_manifold(segments, tb, a, ta).map(|mut manifold| {
                manifold.normal = -manifold.normal;
                manifold
            })
        }
        _ => convex_collide(
            &transform_core(&a.core(), ta),
            a.radius(),
            &transform_core(&b.core(), tb),
            b.radius(),
        ),
    }
}

pub fn convex_collide(a: &Core, ra: real, b: &Core, rb: real) -> Option<Manifold> {
    match (a, b) {
        (Core::Point(ca), Core::Point(cb)) => circle_circle(*ca, ra, *cb, rb),
        (Core::Point(c), Core::Segment(s0, s1)) => capsule_capsule(*c, *c, ra, *s0, *s1, rb),
        (Core::Segment(s0, s1), Core::Point(c)) => capsule_capsule(*s0, *s1, ra, *c, *c, rb),
        (Core::Segment(a0, a1), Core::Segment(b0, b1)) => {
            capsule_capsule(*a0, *a1, ra, *b0, *b1, rb)
        }
        (Core::Point(c), Core::Polygon(poly)) => circle_polygon(*c, ra, poly),
        (Core::Polygon(poly), Core::Point(c)) => circle_polygon(*c, rb, poly).map(|mut m| {
            m.normal = -m.normal;
            m
        }),
        (Core::Segment(s0, s1), Core::Polygon(poly)) => capsule_polygon(*s0, *s1, ra, poly),
        (Core::Polygon(poly), Core::Segment(s0, s1)) => {
            capsule_polygon(*s0, *s1, rb, poly).map(|mut m| {
                m.normal = -m.normal;
                m
            })
        }
        (Core::Polygon(a), Core::Polygon(b)) => polygon_polygon(a, b),
    }
}

pub fn circle_circle(ca: Vector2, ra: real, cb: Vector2, rb: real) -> Option<Manifold> {
    let delta = cb - ca;
    let distance = delta.length();
    let total = ra + rb;
    if distance > total {
        return None;
    }
    let normal = normalize_or(delta, Vector2::new(0.0, -1.0));
    Some(Manifold {
        normal,
        contacts: vec![Contact {
            point: ca + normal * ra,
            depth: total - distance,
        }],
    })
}

pub fn circle_polygon(center: Vector2, radius: real, polygon: &[Vector2]) -> Option<Manifold> {
    if polygon.is_empty() {
        return None;
    }
    let (closest, inside) = closest_point_on_polygon(center, polygon);
    let delta = closest - center;
    let distance = delta.length();
    let normal = normalize_or(delta, Vector2::new(0.0, -1.0));
    if inside {
        return Some(Manifold {
            normal,
            contacts: vec![Contact {
                point: closest,
                depth: radius + distance,
            }],
        });
    }
    if distance > radius {
        return None;
    }
    Some(Manifold {
        normal,
        contacts: vec![Contact {
            point: closest,
            depth: radius - distance,
        }],
    })
}

pub fn capsule_capsule(
    a0: Vector2,
    a1: Vector2,
    ra: real,
    b0: Vector2,
    b1: Vector2,
    rb: real,
) -> Option<Manifold> {
    let (pa, pb) = segment_segment_closest(a0, a1, b0, b1);
    let delta = pb - pa;
    let distance = delta.length();
    let total = ra + rb;
    if distance > total {
        return None;
    }
    let normal = normalize_or(delta, Vector2::new(0.0, -1.0));
    Some(Manifold {
        normal,
        contacts: vec![Contact {
            point: pa + normal * ra,
            depth: total - distance,
        }],
    })
}

pub fn capsule_polygon(
    a0: Vector2,
    a1: Vector2,
    radius: real,
    polygon: &[Vector2],
) -> Option<Manifold> {
    let inside_a = point_in_polygon(a0, polygon);
    let inside_b = point_in_polygon(a1, polygon);
    if inside_a || inside_b {
        let segment = [a0, a1];
        let (normal, depth) = sat_axis(&segment, polygon)?;
        let point = if inside_a { a0 } else { a1 };
        return Some(Manifold {
            normal,
            contacts: vec![Contact {
                point,
                depth: depth + radius,
            }],
        });
    }
    let mut best: Option<(real, Vector2, Vector2)> = None;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let (pa, pb) = segment_segment_closest(a0, a1, polygon[j], polygon[i]);
        let distance = pa.distance_to(pb);
        if best.map(|(d, _, _)| distance < d).unwrap_or(true) {
            best = Some((distance, pa, pb));
        }
        j = i;
    }
    let (distance, pa, pb) = best?;
    if distance > radius {
        return None;
    }
    let normal = normalize_or(pb - pa, Vector2::new(0.0, -1.0));
    Some(Manifold {
        normal,
        contacts: vec![Contact {
            point: pa + normal * radius,
            depth: radius - distance,
        }],
    })
}

fn edge_normals(polygon: &[Vector2]) -> Vec<Vector2> {
    let mut normals = Vec::with_capacity(polygon.len());
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let edge = polygon[i] - polygon[j];
        let length = edge.length();
        if length > 1.0e-9 {
            normals.push(Vector2::new(edge.y, -edge.x) * (1.0 / length));
        }
        j = i;
    }
    normals
}

/// Smallest overlap axis between two convex point sets; the normal points from
/// `a` to `b`.
fn sat_axis(a: &[Vector2], b: &[Vector2]) -> Option<(Vector2, real)> {
    let center_a = core_center(&Core::Polygon(a.to_vec()));
    let center_b = core_center(&Core::Polygon(b.to_vec()));
    let mut best_overlap = real::INFINITY;
    let mut best_axis = Vector2::ZERO;
    for normal in edge_normals(a).into_iter().chain(edge_normals(b)) {
        let (min_a, max_a) = project(a, normal);
        let (min_b, max_b) = project(b, normal);
        let overlap = max_a.min(max_b) - min_a.max(min_b);
        if overlap <= 0.0 {
            return None;
        }
        if overlap < best_overlap {
            best_overlap = overlap;
            best_axis = normal;
        }
    }
    if best_axis.dot(center_b - center_a) < 0.0 {
        best_axis = -best_axis;
    }
    Some((best_axis, best_overlap))
}

fn project(points: &[Vector2], axis: Vector2) -> (real, real) {
    let mut min = real::INFINITY;
    let mut max = real::NEG_INFINITY;
    for point in points {
        let value = point.dot(axis);
        min = min.min(value);
        max = max.max(value);
    }
    (min, max)
}

pub fn polygon_polygon(a: &[Vector2], b: &[Vector2]) -> Option<Manifold> {
    let (normal, depth) = sat_axis(a, b)?;
    let contacts = clip_contacts(a, b, normal, depth);
    Some(Manifold { normal, contacts })
}

/// Reference-face clipping: the reference face is the edge of one polygon whose
/// normal is closest to the separating axis, the incident face is the most
/// anti-parallel edge of the other. Clipping the incident edge to the reference
/// edge's side planes yields the contact points.
fn clip_contacts(a: &[Vector2], b: &[Vector2], normal: Vector2, _depth: real) -> Vec<Contact> {
    let reference_is_a = edge_normals(a)
        .iter()
        .map(|n| n.dot(normal))
        .fold(real::NEG_INFINITY, real::max)
        >= edge_normals(b)
            .iter()
            .map(|n| n.dot(normal))
            .fold(real::NEG_INFINITY, real::max);
    let (reference, incident) = if reference_is_a { (a, b) } else { (b, a) };

    let mut best_reference = (Vector2::ZERO, Vector2::ZERO, real::NEG_INFINITY);
    let mut j = reference.len() - 1;
    for i in 0..reference.len() {
        let edge = reference[i] - reference[j];
        let length = edge.length();
        if length > 1.0e-9 {
            let edge_normal = Vector2::new(edge.y, -edge.x) * (1.0 / length);
            let alignment = edge_normal.dot(normal);
            if alignment > best_reference.2 {
                best_reference = (reference[j], reference[i], alignment);
            }
        }
        j = i;
    }
    let (ref_a, ref_b, _) = best_reference;
    let edge = ref_b - ref_a;
    let length = edge.length();
    if length <= 1.0e-9 {
        return vec![Contact {
            point: ref_a,
            depth: 0.0,
        }];
    }
    let direction = edge * (1.0 / length);
    let face_normal = Vector2::new(direction.y, -direction.x);
    let face_offset = face_normal.dot(ref_a);

    let mut best_incident = (Vector2::ZERO, Vector2::ZERO, real::INFINITY);
    let mut j = incident.len() - 1;
    for i in 0..incident.len() {
        let inc_edge = incident[i] - incident[j];
        let inc_length = inc_edge.length();
        if inc_length > 1.0e-9 {
            let inc_normal = Vector2::new(inc_edge.y, -inc_edge.x) * (1.0 / inc_length);
            let alignment = inc_normal.dot(face_normal);
            if alignment < best_incident.2 {
                best_incident = (incident[j], incident[i], alignment);
            }
        }
        j = i;
    }
    let mut points = vec![best_incident.0, best_incident.1];
    for plane in [
        (-direction, -direction.dot(ref_a)),
        (direction, direction.dot(ref_b)),
    ] {
        points = clip_points(&points, plane.0, plane.1);
        if points.is_empty() {
            break;
        }
    }
    let mut contacts: Vec<Contact> = points
        .into_iter()
        .map(|point| Contact {
            depth: face_offset - face_normal.dot(point),
            point,
        })
        .collect();
    contacts.retain(|contact| contact.depth > -0.01);
    for contact in &mut contacts {
        contact.depth = contact.depth.max(0.0);
    }
    if contacts.is_empty() {
        contacts.push(Contact {
            point: (ref_a + ref_b) * 0.5,
            depth: 0.0,
        });
    }
    contacts
}

fn clip_points(points: &[Vector2], normal: Vector2, offset: real) -> Vec<Vector2> {
    let mut out = Vec::with_capacity(2);
    for i in 0..points.len() {
        let current = points[i];
        let next = points[(i + 1) % points.len()];
        let d1 = normal.dot(current) - offset;
        let d2 = normal.dot(next) - offset;
        if d1 <= 0.0 {
            out.push(current);
        }
        if (d1 < 0.0 && d2 > 0.0) || (d1 > 0.0 && d2 < 0.0) {
            let t = d1 / (d1 - d2);
            out.push(current + (next - current) * t);
        }
    }
    out
}

/// Contact against a half-plane `{p : normal.dot(p) == distance}` whose solid
/// side is `normal.dot(p) <= distance`. The returned normal points away from
/// the plane (toward the shape), which is the A -> B direction when A is the
/// boundary.
fn boundary_manifold(
    normal: Vector2,
    distance: real,
    shape: &ShapeData,
    transform: Transform2D,
) -> Option<Manifold> {
    let core = transform_core(&shape.core(), transform);
    let radius = shape.radius();
    let points = match &core {
        Core::Point(p) => vec![*p],
        Core::Segment(a, b) => vec![*a, *b],
        Core::Polygon(points) => points.clone(),
    };
    let mut contacts = Vec::new();
    for point in &points {
        let signed = normal.dot(*point) - distance;
        let penetration = signed + radius;
        if penetration >= 0.0 {
            contacts.push(Contact {
                point: *point - normal * signed,
                depth: penetration,
            });
        }
    }
    if contacts.is_empty() {
        return None;
    }
    if contacts.len() > 2 {
        contacts.sort_by(|l, r| r.depth.total_cmp(&l.depth));
        contacts.truncate(2);
    }
    Some(Manifold {
        normal: -normal,
        contacts,
    })
}

/// One-sided segment soup: a vertex below a segment's plane (and within the
/// segment's span) is in contact. This is how 2D concave shapes collide
/// upstream: segments are one-sided and never have thickness.
fn segments_manifold(
    segments: &[Vector2],
    transform: Transform2D,
    shape: &ShapeData,
    shape_transform: Transform2D,
) -> Option<Manifold> {
    let core = transform_core(&shape.core(), shape_transform);
    let radius = shape.radius();
    let points = match &core {
        Core::Point(p) => vec![*p],
        Core::Segment(a, b) => vec![*a, *b],
        Core::Polygon(points) => points.clone(),
    };
    let mut contacts: Vec<(Contact, Vector2)> = Vec::new();
    for pair in segments.chunks_exact(2) {
        let a = transform * pair[0];
        let b = transform * pair[1];
        let edge = b - a;
        let length = edge.length();
        if length <= 1.0e-9 {
            continue;
        }
        let direction = edge * (1.0 / length);
        let normal = Vector2::new(direction.y, -direction.x);
        let offset = normal.dot(a);
        for point in &points {
            let along = (*point - a).dot(direction);
            if along < -0.01 || along > length + 0.01 {
                continue;
            }
            let signed = normal.dot(*point) - offset;
            let penetration = signed + radius;
            if penetration >= 0.0 {
                contacts.push((
                    Contact {
                        point: *point - normal * signed,
                        depth: penetration,
                    },
                    normal,
                ));
            }
        }
    }
    if contacts.is_empty() {
        return None;
    }
    contacts.sort_by(|l, r| r.0.depth.total_cmp(&l.0.depth));
    contacts.truncate(2);
    let normal = contacts[0].1;
    Some(Manifold {
        normal,
        contacts: contacts.into_iter().map(|(contact, _)| contact).collect(),
    })
}

/// Ray against a shape in world space; returns `(t, normal)` with `t` in `[0, 1]`
/// along `from -> to`.
pub fn ray_cast(
    shape: &ShapeData,
    transform: Transform2D,
    from: Vector2,
    to: Vector2,
) -> Option<(real, Vector2)> {
    let delta = to - from;
    match shape {
        ShapeData::Circle { radius } => {
            let center = transform * Vector2::ZERO;
            let oc = from - center;
            let a = delta.dot(delta);
            if a <= 1.0e-12 {
                return None;
            }
            let b = 2.0 * oc.dot(delta);
            let c = oc.dot(oc) - radius * radius;
            let discriminant = b * b - 4.0 * a * c;
            if discriminant < 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            let mut t = (-b - root) / (2.0 * a);
            if t < 0.0 {
                t = (-b + root) / (2.0 * a);
            }
            if !(0.0..=1.0).contains(&t) {
                return None;
            }
            let hit = from + delta * t;
            Some((t, (hit - center).normalized()))
        }
        ShapeData::Rectangle { .. } | ShapeData::ConvexPolygon { .. } | ShapeData::Segment { .. } => {
            let core = transform_core(&shape.core(), transform);
            let points = match core {
                Core::Polygon(points) => points,
                Core::Segment(a, b) => vec![a, b],
                Core::Point(p) => vec![p],
            };
            ray_polygon(&points, from, to)
        }
        ShapeData::Capsule { radius, .. } => {
            let core = transform_core(&shape.core(), transform);
            if let Core::Segment(a, b) = core {
                ray_capsule(a, b, *radius, from, to)
            } else {
                None
            }
        }
        ShapeData::ConcavePolygon { segments } => {
            let mut best: Option<(real, Vector2)> = None;
            for pair in segments.chunks_exact(2) {
                let a = transform * pair[0];
                let b = transform * pair[1];
                if let Some((t, normal)) = ray_polygon(&[a, b], from, to) {
                    if best.map(|(bt, _)| t < bt).unwrap_or(true) {
                        best = Some((t, normal));
                    }
                }
            }
            best
        }
        ShapeData::WorldBoundary { normal, distance } => {
            let denominator = normal.dot(delta);
            if denominator.abs() <= 1.0e-9 {
                return None;
            }
            let t = (distance - normal.dot(from)) / denominator;
            if !(0.0..=1.0).contains(&t) {
                return None;
            }
            Some((t, *normal))
        }
        ShapeData::SeparationRay { .. } => None,
    }
}

fn ray_polygon(points: &[Vector2], from: Vector2, to: Vector2) -> Option<(real, Vector2)> {
    let delta = to - from;
    let mut best: Option<(real, Vector2)> = None;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let a = points[j];
        let b = points[i];
        let edge = b - a;
        let normal = Vector2::new(edge.y, -edge.x);
        let denominator = normal.dot(delta);
        if denominator.abs() <= 1.0e-9 {
            j = i;
            continue;
        }
        let t = normal.dot(a - from) / denominator;
        if !(0.0..=1.0).contains(&t) {
            j = i;
            continue;
        }
        let hit = from + delta * t;
        let along = (hit - a).dot(edge) / edge.length_squared().max(1.0e-12);
        if !(-0.001..=1.001).contains(&along) {
            j = i;
            continue;
        }
        let mut hit_normal = normal.normalized();
        if hit_normal.dot(delta) > 0.0 {
            hit_normal = -hit_normal;
        }
        if best.map(|(bt, _)| t < bt).unwrap_or(true) {
            best = Some((t, hit_normal));
        }
        j = i;
    }
    best
}

fn ray_capsule(
    a: Vector2,
    b: Vector2,
    radius: real,
    from: Vector2,
    to: Vector2,
) -> Option<(real, Vector2)> {
    let delta = to - from;
    // Sample the capsule as the swept circle: find the first parameter where the
    // ray enters the capsule, then bisect to the surface.
    let steps = 16;
    let mut previous = 0.0;
    for step in 0..=steps {
        let t = step as real / steps as real;
        let point = from + delta * t;
        let core = closest_point_on_segment(point, a, b);
        if point.distance_to(core) <= radius {
            let mut low = previous;
            let mut high = t;
            for _ in 0..24 {
                let mid = (low + high) * 0.5;
                let mid_point = from + delta * mid;
                let mid_core = closest_point_on_segment(mid_point, a, b);
                if mid_point.distance_to(mid_core) <= radius {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            let hit = from + delta * high;
            let core = closest_point_on_segment(hit, a, b);
            let normal = normalize_or(hit - core, Vector2::new(0.0, -1.0));
            return Some((high, normal));
        }
        previous = t;
    }
    None
}
