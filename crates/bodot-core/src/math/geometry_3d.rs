//! `Geometry3D` helpers, ported from `core/math/geometry_3d.h` and
//! `core/math/geometry_3d.cpp`.
//!
//! Not ported yet (tracked in `ROADMAP.md`): `wrap_geometry`/`MeshData` (the mesh
//! optimizer), `build_convex_mesh`, `tetrahedralize_delaunay` (needs the `Delaunay3D`
//! port), and `segment_intersects_sphere`/`_cylinder`/`_convex` plus the
//! `triangle_sphere_intersection_test` family.

use crate::math::{Color, Plane, Vector2, Vector3, Vector3i};

const CMP_EPSILON: f32 = 0.00001;
const CMP_POINT_IN_PLANE_EPSILON: f32 = 0.00001;

fn axis_set(v: &mut Vector3, axis: usize, value: f32) {
    match axis {
        0 => v.x = value,
        1 => v.y = value,
        _ => v.z = value,
    }
}

fn axis_unit(axis: usize) -> Vector3 {
    let mut v = Vector3::ZERO;
    axis_set(&mut v, axis, 1.0);
    v
}

/// `Geometry3D::get_closest_points_between_segments`, following Eberly's algorithm.
#[allow(unused_assignments)] // s/t are assigned in every branch below, as upstream does.
pub fn get_closest_points_between_segments(
    p0: Vector3,
    p1: Vector3,
    q0: Vector3,
    q1: Vector3,
) -> (Vector3, Vector3) {
    let p = p1 - p0;
    let q = q1 - q0;
    let r = p0 - q0;

    let a = p.dot(p);
    let b = p.dot(q);
    let c = q.dot(q);
    let d = p.dot(r);
    let e = q.dot(r);

    let mut s = 0.0f32;
    let mut t = 0.0f32;

    let det = a * c - b * b;
    if det > CMP_EPSILON {
        let bte = b * e;
        let ctd = c * d;
        if bte <= ctd {
            if e <= 0.0 {
                s = if -d >= a {
                    1.0
                } else if -d > 0.0 {
                    -d / a
                } else {
                    0.0
                };
                t = 0.0;
            } else if e < c {
                s = 0.0;
                t = e / c;
            } else {
                s = if b - d >= a {
                    1.0
                } else if b - d > 0.0 {
                    (b - d) / a
                } else {
                    0.0
                };
                t = 1.0;
            }
        } else {
            s = bte - ctd;
            if s >= det {
                if b + e <= 0.0 {
                    s = if -d <= 0.0 {
                        0.0
                    } else if -d < a {
                        -d / a
                    } else {
                        1.0
                    };
                    t = 0.0;
                } else if b + e < c {
                    s = 1.0;
                    t = (b + e) / c;
                } else {
                    s = if b - d <= 0.0 {
                        0.0
                    } else if b - d < a {
                        (b - d) / a
                    } else {
                        1.0
                    };
                    t = 1.0;
                }
            } else {
                let ate = a * e;
                let btd = b * d;
                if ate <= btd {
                    s = if -d <= 0.0 {
                        0.0
                    } else if -d >= a {
                        1.0
                    } else {
                        -d / a
                    };
                    t = 0.0;
                } else {
                    t = ate - btd;
                    if t >= det {
                        s = if b - d <= 0.0 {
                            0.0
                        } else if b - d >= a {
                            1.0
                        } else {
                            (b - d) / a
                        };
                        t = 1.0;
                    } else {
                        s /= det;
                        t /= det;
                    }
                }
            }
        }
    } else if e <= 0.0 {
        s = if -d <= 0.0 {
            0.0
        } else if -d >= a {
            1.0
        } else {
            -d / a
        };
        t = 0.0;
    } else if e >= c {
        s = if b - d <= 0.0 {
            0.0
        } else if b - d >= a {
            1.0
        } else {
            (b - d) / a
        };
        t = 1.0;
    } else {
        s = 0.0;
        t = e / c;
    }

    (
        p0 * (1.0 - s) + p1 * s,
        q0 * (1.0 - t) + q1 * t,
    )
}

/// `Geometry3D::get_closest_distance_between_segments`.
pub fn get_closest_distance_between_segments(
    p0: Vector3,
    p1: Vector3,
    q0: Vector3,
    q1: Vector3,
) -> f32 {
    let (ps, qt) = get_closest_points_between_segments(p0, p1, q0, q1);
    ps.distance_to(qt)
}

/// `Geometry3D::ray_intersects_triangle`.
pub fn ray_intersects_triangle(
    from: Vector3,
    dir: Vector3,
    v0: Vector3,
    v1: Vector3,
    v2: Vector3,
) -> Option<Vector3> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = dir.cross(e2);
    let a = e1.dot(h);
    if crate::math::geometry_2d::is_equal_approx(a, 0.0) {
        return None;
    }
    let f = 1.0 / a;
    let s = from - v0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * e2.dot(q);
    if t > 0.00001 {
        Some(from + dir * t)
    } else {
        None
    }
}

/// `Geometry3D::segment_intersects_triangle`.
pub fn segment_intersects_triangle(
    from: Vector3,
    to: Vector3,
    v0: Vector3,
    v1: Vector3,
    v2: Vector3,
) -> Option<Vector3> {
    let rel = to - from;
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = rel.cross(e2);
    let a = e1.dot(h);
    if crate::math::geometry_2d::is_equal_approx(a, 0.0) {
        return None;
    }
    let f = 1.0 / a;
    let s = from - v0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * rel.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * e2.dot(q);
    if t > CMP_EPSILON && t <= 1.0 {
        Some(from + rel * t)
    } else {
        None
    }
}

/// `Geometry3D::get_closest_point_to_segment`.
pub fn get_closest_point_to_segment(point: Vector3, a: Vector3, b: Vector3) -> Vector3 {
    let p = point - a;
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a;
    }
    let d = n.dot(p) / l2;
    if d <= 0.0 {
        a
    } else if d >= 1.0 {
        b
    } else {
        a + n * d
    }
}

/// `Geometry3D::get_closest_point_to_segment_uncapped`.
pub fn get_closest_point_to_segment_uncapped(point: Vector3, a: Vector3, b: Vector3) -> Vector3 {
    let p = point - a;
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a;
    }
    let d = n.dot(p) / l2;
    a + n * d
}

/// `Geometry3D::clip_polygon`: Sutherland-Hodgman against a single plane.
pub fn clip_polygon(polygon: &[Vector3], plane: Plane) -> Vec<Vector3> {
    const LOC_INSIDE: i32 = 1;
    const LOC_BOUNDARY: i32 = 0;
    const LOC_OUTSIDE: i32 = -1;

    if polygon.is_empty() {
        return Vec::new();
    }

    let mut location_cache = vec![LOC_BOUNDARY; polygon.len()];
    let mut inside_count = 0;
    let mut outside_count = 0;
    for (index, vertex) in polygon.iter().enumerate() {
        let dist = plane.distance_to(*vertex);
        if dist < -CMP_POINT_IN_PLANE_EPSILON {
            location_cache[index] = LOC_INSIDE;
            inside_count += 1;
        } else if dist > CMP_POINT_IN_PLANE_EPSILON {
            location_cache[index] = LOC_OUTSIDE;
            outside_count += 1;
        }
    }

    if outside_count == 0 {
        return polygon.to_vec();
    }
    if inside_count == 0 {
        return Vec::new();
    }

    let mut previous = polygon.len() - 1;
    let mut clipped = Vec::new();
    for index in 0..polygon.len() {
        let loc = location_cache[index];
        if loc == LOC_OUTSIDE {
            if location_cache[previous] == LOC_INSIDE {
                let v1 = polygon[previous];
                let v2 = polygon[index];
                let segment = v1 - v2;
                let den = plane.normal.dot(segment);
                let dist = -(plane.distance_to(v1) / den);
                clipped.push(v1 + segment * dist);
            }
        } else {
            let v1 = polygon[index];
            if loc == LOC_INSIDE && location_cache[previous] == LOC_OUTSIDE {
                let v2 = polygon[previous];
                let segment = v1 - v2;
                let den = plane.normal.dot(segment);
                let dist = -(plane.distance_to(v1) / den);
                clipped.push(v1 + segment * dist);
            }
            clipped.push(v1);
        }
        previous = index;
    }
    clipped
}

/// `Geometry3D::build_box_planes`.
pub fn build_box_planes(extents: Vector3) -> Vec<Plane> {
    vec![
        Plane {
            normal: Vector3::new(1.0, 0.0, 0.0),
            d: extents.x,
        },
        Plane {
            normal: Vector3::new(-1.0, 0.0, 0.0),
            d: extents.x,
        },
        Plane {
            normal: Vector3::new(0.0, 1.0, 0.0),
            d: extents.y,
        },
        Plane {
            normal: Vector3::new(0.0, -1.0, 0.0),
            d: extents.y,
        },
        Plane {
            normal: Vector3::new(0.0, 0.0, 1.0),
            d: extents.z,
        },
        Plane {
            normal: Vector3::new(0.0, 0.0, -1.0),
            d: extents.z,
        },
    ]
}

/// `Geometry3D::build_cylinder_planes`.
pub fn build_cylinder_planes(radius: f32, height: f32, sides: i32, axis: usize) -> Vec<Plane> {
    if axis > 2 || sides <= 0 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let sides_step = std::f64::consts::TAU / sides as f64;
    for i in 0..sides {
        let mut normal = Vector3::ZERO;
        axis_set(&mut normal, (axis + 1) % 3, (i as f64 * sides_step).cos() as f32);
        axis_set(&mut normal, (axis + 2) % 3, (i as f64 * sides_step).sin() as f32);
        planes.push(Plane {
            normal,
            d: radius,
        });
    }
    let unit = axis_unit(axis);
    planes.push(Plane {
        normal: unit,
        d: height * 0.5,
    });
    planes.push(Plane {
        normal: -unit,
        d: height * 0.5,
    });
    planes
}

/// `Geometry3D::build_sphere_planes`.
pub fn build_sphere_planes(radius: f32, lats: i32, lons: i32, axis: usize) -> Vec<Plane> {
    if axis > 2 || lats <= 0 || lons <= 0 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let unit = axis_unit(axis);
    let mut axis_neg = Vector3::ZERO;
    axis_set(&mut axis_neg, (axis + 1) % 3, 1.0);
    axis_set(&mut axis_neg, (axis + 2) % 3, 1.0);
    axis_set(&mut axis_neg, axis, -1.0);

    let lon_step = std::f64::consts::TAU / lons as f64;
    for i in 0..lons {
        let mut normal = Vector3::ZERO;
        axis_set(&mut normal, (axis + 1) % 3, (i as f64 * lon_step).cos() as f32);
        axis_set(&mut normal, (axis + 2) % 3, (i as f64 * lon_step).sin() as f32);
        planes.push(Plane {
            normal,
            d: radius,
        });
        for j in 1..=lats {
            let plane_normal = normal.lerp(unit, j as f32 / lats as f32).normalized();
            planes.push(Plane {
                normal: plane_normal,
                d: radius,
            });
            planes.push(Plane {
                normal: plane_normal * axis_neg,
                d: radius,
            });
        }
    }
    planes
}

/// `Geometry3D::build_capsule_planes`.
pub fn build_capsule_planes(
    radius: f32,
    height: f32,
    sides: i32,
    lats: i32,
    axis: usize,
) -> Vec<Plane> {
    if axis > 2 || sides <= 0 || lats <= 0 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let unit = axis_unit(axis);
    let mut axis_neg = Vector3::ZERO;
    axis_set(&mut axis_neg, (axis + 1) % 3, 1.0);
    axis_set(&mut axis_neg, (axis + 2) % 3, 1.0);
    axis_set(&mut axis_neg, axis, -1.0);

    let sides_step = std::f64::consts::TAU / sides as f64;
    for i in 0..sides {
        let mut normal = Vector3::ZERO;
        axis_set(&mut normal, (axis + 1) % 3, (i as f64 * sides_step).cos() as f32);
        axis_set(&mut normal, (axis + 2) % 3, (i as f64 * sides_step).sin() as f32);
        planes.push(Plane {
            normal,
            d: radius,
        });
        for j in 1..=lats {
            let plane_normal = normal.lerp(unit, j as f32 / lats as f32).normalized();
            // Upstream constructs `Plane(normal, point)`, i.e. d = normal.dot(point).
            let position = unit * height * 0.5 + plane_normal * radius;
            planes.push(Plane {
                normal: plane_normal,
                d: plane_normal.dot(position),
            });
            planes.push(Plane {
                normal: plane_normal * axis_neg,
                d: (plane_normal * axis_neg).dot(position * axis_neg),
            });
        }
    }
    planes
}

/// `Geometry3D::compute_convex_mesh_points`: the vertices of the convex region defined by
/// the intersection of every triple of planes, filtered by the remaining planes.
pub fn compute_convex_mesh_points(planes: &[Plane]) -> Vec<Vector3> {
    let mut points = Vec::new();
    let count = planes.len() as i64;
    for i in (0..count).rev() {
        for j in (0..i).rev() {
            for k in (0..j).rev() {
                let Some(point) = planes[i as usize]
                    .intersect_3(planes[j as usize], planes[k as usize])
                else {
                    continue;
                };
                let mut excluded = false;
                for n in 0..count {
                    if n != i && n != j && n != k {
                        let dp = planes[n as usize].normal.dot(point);
                        if dp - planes[n as usize].d > CMP_EPSILON {
                            excluded = true;
                            break;
                        }
                    }
                }
                if !excluded {
                    points.push(point);
                }
            }
        }
    }
    points
}

const BIG_VAL: f32 = 1e20;

/// The 1D squared-distance transform of `edt()` in `geometry_3d.cpp`.
fn edt(data: &mut [f32], start: usize, stride: usize, n: usize) {
    let mut v = vec![0usize; n];
    let mut z = vec![0f32; n + 1];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = -BIG_VAL;
    z[1] = BIG_VAL;
    for q in 1..n {
        let mut s = ((data[start + q * stride] + (q * q) as f32)
            - (data[start + v[k] * stride] + (v[k] * v[k]) as f32))
            / (2 * q - 2 * v[k]) as f32;
        while s <= z[k] {
            k -= 1;
            s = ((data[start + q * stride] + (q * q) as f32)
                - (data[start + v[k] * stride] + (v[k] * v[k]) as f32))
                / (2 * q - 2 * v[k]) as f32;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = BIG_VAL;
    }

    let mut k = 0usize;
    let mut distances = vec![0f32; n];
    for (q, distance) in distances.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let diff = q as f32 - v[k] as f32;
        *distance = diff * diff + data[start + v[k] * stride];
    }
    for i in 0..n {
        data[start + i * stride] = distances[i];
    }
}

/// `Geometry3D::generate_edf`: Euclidean distance field of a voxel grid, in voxels.
pub fn generate_edf(voxels: &[bool], size: Vector3i, negative: bool) -> Vec<u32> {
    let count = (size.x * size.y * size.z) as usize;
    if count == 0 || voxels.len() != count {
        return Vec::new();
    }
    let mut work = vec![BIG_VAL; count];
    for i in 0..count {
        let plot = if negative { !voxels[i] } else { voxels[i] };
        if plot {
            work[i] = 0.0;
        }
    }
    let y_mult = size.x as usize;
    let z_mult = y_mult * size.y as usize;

    for i in 0..size.x as usize {
        for j in 0..size.y as usize {
            edt(&mut work, i + j * y_mult, z_mult, size.z as usize);
        }
    }
    for i in 0..size.x as usize {
        for j in 0..size.z as usize {
            edt(&mut work, i + j * z_mult, y_mult, size.y as usize);
        }
    }
    for i in 0..size.y as usize {
        for j in 0..size.z as usize {
            edt(&mut work, i * y_mult + j * z_mult, 1, size.x as usize);
        }
    }

    work.iter().map(|value| value.sqrt() as u32).collect()
}

/// `Geometry3D::generate_sdf8`.
pub fn generate_sdf8(positive: &[u32], negative: &[u32]) -> Vec<i8> {
    if positive.len() != negative.len() {
        return Vec::new();
    }
    positive
        .iter()
        .zip(negative)
        .map(|(pos, neg)| (*pos as i64 - *neg as i64).clamp(-128, 127) as i8)
        .collect()
}

/// `Geometry3D::triangle_get_barycentric_coords`.
pub fn triangle_get_barycentric_coords(a: Vector3, b: Vector3, c: Vector3, pos: Vector3) -> Vector3 {
    let v0 = b - a;
    let v1 = c - a;
    let v2 = pos - a;
    let d00 = v0.dot(v0);
    let d01 = v0.dot(v1);
    let d11 = v1.dot(v1);
    let d20 = v2.dot(v0);
    let d21 = v2.dot(v1);
    let denom = d00 * d11 - d01 * d01;
    if denom == 0.0 {
        return Vector3::ZERO;
    }
    let v = (d11 * d20 - d01 * d21) / denom;
    let w = (d00 * d21 - d01 * d20) / denom;
    let u = 1.0 - v - w;
    Vector3::new(u, v, w)
}

/// `Geometry3D::tetrahedron_get_barycentric_coords`.
pub fn tetrahedron_get_barycentric_coords(
    a: Vector3,
    b: Vector3,
    c: Vector3,
    d: Vector3,
    pos: Vector3,
) -> Color {
    let vap = pos - a;
    let vbp = pos - b;
    let vab = b - a;
    let vac = c - a;
    let vad = d - a;
    let vbc = c - b;
    let vbd = d - b;
    let stp = |x: Vector3, y: Vector3, z: Vector3| x.dot(y.cross(z));
    let va6 = stp(vbp, vbd, vbc);
    let vb6 = stp(vap, vac, vad);
    let vc6 = stp(vap, vad, vab);
    let vd6 = stp(vap, vab, vac);
    let v6 = 1.0 / stp(vab, vac, vad);
    Color::new(va6 * v6, vb6 * v6, vc6 * v6, vd6 * v6)
}

/// `Geometry3D::octahedron_map_decode`.
pub fn octahedron_map_decode(uv: Vector2) -> Vector3 {
    let f = uv * 2.0 - Vector2::new(1.0, 1.0);
    let mut n = Vector3::new(f.x, f.y, 1.0 - f.x.abs() - f.y.abs());
    let t = (-n.z).clamp(0.0, 1.0);
    n.x += if n.x >= 0.0 { -t } else { t };
    n.y += if n.y >= 0.0 { -t } else { t };
    n.normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3::new(x, y, z)
    }

    #[test]
    fn closest_points_between_segments_handles_crossing_and_parallel() {
        let (ps, qt) = get_closest_points_between_segments(
            v(0.0, 0.0, 0.0),
            v(2.0, 0.0, 0.0),
            v(1.0, -1.0, 0.0),
            v(1.0, 1.0, 0.0),
        );
        assert!((ps - v(1.0, 0.0, 0.0)).length() < 1e-4, "{ps:?}");
        assert!((qt - v(1.0, 0.0, 0.0)).length() < 1e-4, "{qt:?}");
        assert!(get_closest_distance_between_segments(
            v(0.0, 0.0, 0.0),
            v(2.0, 0.0, 0.0),
            v(1.0, -1.0, 0.0),
            v(1.0, 1.0, 0.0),
        ) < 1e-4);

        let distance = get_closest_distance_between_segments(
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
            v(1.0, 1.0, 0.0),
        );
        assert!((distance - 1.0).abs() < 1e-4, "{distance}");
    }

    #[test]
    fn ray_and_segment_intersect_triangle() {
        let hit = ray_intersects_triangle(
            v(0.25, 0.25, 1.0),
            v(0.0, 0.0, -1.0),
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
        )
        .expect("ray hits");
        assert!((hit - v(0.25, 0.25, 0.0)).length() < 1e-4, "{hit:?}");
        assert!(ray_intersects_triangle(
            v(2.0, 2.0, 1.0),
            v(0.0, 0.0, -1.0),
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
        )
        .is_none());

        let hit = segment_intersects_triangle(
            v(0.25, 0.25, 1.0),
            v(0.25, 0.25, -1.0),
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
        )
        .expect("segment crosses");
        assert!((hit.z).abs() < 1e-4, "{hit:?}");
        assert!(segment_intersects_triangle(
            v(0.25, 0.25, 1.0),
            v(0.25, 0.25, 0.5),
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
        )
        .is_none());
    }

    #[test]
    fn closest_point_to_segment_clamps_unless_uncapped() {
        assert!((get_closest_point_to_segment(v(0.5, 1.0, 0.0), v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0))
            - v(0.5, 0.0, 0.0))
            .length()
            < 1e-4);
        assert!((get_closest_point_to_segment(v(-1.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0))
            - v(0.0, 0.0, 0.0))
            .length()
            < 1e-4);
        assert!(
            (get_closest_point_to_segment_uncapped(v(-1.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0))
                - v(-1.0, 0.0, 0.0))
            .length()
                < 1e-4
        );
    }

    #[test]
    fn clip_polygon_keeps_the_inside_half() {
        let square = [
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(1.0, 1.0, 0.0),
            v(0.0, 1.0, 0.0),
        ];
        let plane = Plane {
            normal: v(1.0, 0.0, 0.0),
            d: 0.5,
        };
        let clipped = clip_polygon(&square, plane);
        assert_eq!(clipped.len(), 4);
        for point in &clipped {
            assert!(point.x <= 0.5 + 1e-4, "{point:?}");
            assert!(plane.distance_to(*point) <= 1e-4);
        }
        assert!(clip_polygon(&square, Plane {
            normal: v(1.0, 0.0, 0.0),
            d: -1.0
        })
        .is_empty());
        assert_eq!(
            clip_polygon(&square, Plane {
                normal: v(1.0, 0.0, 0.0),
                d: 5.0
            })
            .len(),
            4
        );
    }

    #[test]
    fn plane_builders_and_convex_points() {
        let box_planes = build_box_planes(v(1.0, 2.0, 3.0));
        assert_eq!(box_planes.len(), 6);
        assert!(box_planes[0].distance_to(v(1.0, 0.0, 0.0)).abs() < 1e-5);
        assert!(box_planes[3].distance_to(v(0.0, -2.0, 0.0)).abs() < 1e-5);

        let points = compute_convex_mesh_points(&box_planes);
        assert_eq!(points.len(), 8, "{points:?}");
        for point in &points {
            assert!((point.x.abs() - 1.0).abs() < 1e-4);
            assert!((point.y.abs() - 2.0).abs() < 1e-4);
            assert!((point.z.abs() - 3.0).abs() < 1e-4);
        }

        assert_eq!(build_cylinder_planes(1.0, 2.0, 8, 1).len(), 10);
        assert!(build_cylinder_planes(1.0, 2.0, 8, 3).is_empty());
        assert_eq!(build_sphere_planes(1.0, 2, 4, 2).len(), 4 + 4 * 2 * 2);
        assert_eq!(build_capsule_planes(1.0, 2.0, 4, 2, 2).len(), 4 + 4 * 2 * 2);
    }

    #[test]
    fn edf_and_sdf_match_voxel_distances() {
        let edf = generate_edf(&[false, true, false], Vector3i::new(3, 1, 1), false);
        assert_eq!(edf, vec![1, 0, 1]);

        let edf = generate_edf(
            &[true, false, true, false, false, false, false, false],
            Vector3i::new(2, 2, 2),
            false,
        );
        assert_eq!(edf.len(), 8);
        assert_eq!(edf[0], 0);
        // The voxel at (1,1,1) is diagonal to (0,0,0), so its distance is sqrt(3).
        assert_eq!(edf[7], 1);

        let sdf = generate_sdf8(&[200, 5, 0], &[0, 10, 0]);
        assert_eq!(sdf, vec![127, -5, 0]);
        assert!(generate_sdf8(&[1], &[]).is_empty());
    }

    #[test]
    fn barycentric_helpers_reconstruct_vertices() {
        let (a, b, c) = (v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        let centroid = (a + b + c) / 3.0;
        let coords = triangle_get_barycentric_coords(a, b, c, centroid);
        assert!((coords.x - 1.0 / 3.0).abs() < 1e-4);
        assert!((coords.y - 1.0 / 3.0).abs() < 1e-4);
        assert!((coords.z - 1.0 / 3.0).abs() < 1e-4);
        assert_eq!(
            triangle_get_barycentric_coords(a, a, a, centroid),
            Vector3::ZERO
        );

        let d = v(0.0, 0.0, 1.0);
        let inside = v(0.25, 0.25, 0.25);
        let color = tetrahedron_get_barycentric_coords(a, b, c, d, inside);
        assert!((color.r - 0.25).abs() < 1e-4);
        assert!((color.g - 0.25).abs() < 1e-4);
        assert!((color.b - 0.25).abs() < 1e-4);
        assert!((color.a - 0.25).abs() < 1e-4);

        let decoded = octahedron_map_decode(Vector2::new(0.5, 0.5));
        assert!((decoded - v(0.0, 0.0, 1.0)).length() < 1e-4, "{decoded:?}");
    }
}
