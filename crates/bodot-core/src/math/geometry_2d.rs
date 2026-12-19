//! `Geometry2D` helpers and `Triangulate`, ported from `core/math/geometry_2d.h`,
//! `core/math/geometry_2d.cpp` and `core/math/triangulate.cpp`.
//!
//! Boolean polygon operations (`merge_polygons`, `clip_polygons`,
//! `intersect_polygons`, `exclude_polygons`, `offset_polygon`, `clip_polyline_*`) and
//! `partial_pack_rects` are **not** ported yet: upstream implements them on Clipper2 and
//! stb_rect_pack, which are separate third-party ports tracked in `ROADMAP.md`.

use crate::math::{Vector2, Vector2i};

const CMP_EPSILON: f32 = 0.00001;

/// `Geometry2D::vec2_cross`.
pub fn vec2_cross(o: Vector2, a: Vector2, b: Vector2) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// `Geometry2D::segment_intersects_segment`.
pub fn segment_intersects_segment(
    from_a: Vector2,
    to_a: Vector2,
    from_b: Vector2,
    to_b: Vector2,
) -> Option<Vector2> {
    let b = to_a - from_a;
    let c = from_b - from_a;
    let d = to_b - from_a;

    let ab_len = b.dot(b);
    if ab_len <= 0.0 {
        return None;
    }
    let bn = b / ab_len;
    let c = Vector2::new(c.x * bn.x + c.y * bn.y, c.y * bn.x - c.x * bn.y);
    let d = Vector2::new(d.x * bn.x + d.y * bn.y, d.y * bn.x - d.x * bn.y);

    if (c.y < -CMP_EPSILON && d.y < -CMP_EPSILON) || (c.y > CMP_EPSILON && d.y > CMP_EPSILON) {
        return None;
    }
    if is_equal_approx(c.y, d.y) {
        return None;
    }

    let ab_pos = d.x + (c.x - d.x) * d.y / (d.y - c.y);
    if !(0.0..=1.0).contains(&ab_pos) {
        return None;
    }
    Some(from_a + b * ab_pos)
}

/// `Math::is_equal_approx` on the float (`real_t`) side.
pub fn is_equal_approx(a: f32, b: f32) -> bool {
    if a == b {
        return true;
    }
    let mut tolerance = CMP_EPSILON * a.abs();
    if tolerance < CMP_EPSILON {
        tolerance = CMP_EPSILON;
    }
    (a - b).abs() < tolerance
}

/// `Geometry2D::is_point_in_circle`.
pub fn is_point_in_circle(point: Vector2, center: Vector2, radius: f32) -> bool {
    point.distance_squared_to(center) <= radius * radius
}

/// `Geometry2D::is_polygon_clockwise`.
pub fn is_polygon_clockwise(polygon: &[Vector2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut sum = 0.0f32;
    for i in 0..polygon.len() {
        let v1 = polygon[i];
        let v2 = polygon[(i + 1) % polygon.len()];
        sum += (v2.x - v1.x) * (v2.y + v1.y);
    }
    sum > 0.0
}

/// `Geometry2D::is_point_in_polygon`.
pub fn is_point_in_polygon(point: Vector2, polygon: &[Vector2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut further_away = Vector2::new(-1e20, -1e20);
    let mut further_away_opposite = Vector2::new(1e20, 1e20);
    for vertex in polygon {
        further_away = further_away.max(*vertex);
        further_away_opposite = further_away_opposite.min(*vertex);
    }
    further_away += (further_away - further_away_opposite) * Vector2::new(1.221313, 1.512312);

    let mut intersections = 0;
    for i in 0..polygon.len() {
        let v1 = polygon[i];
        let v2 = polygon[(i + 1) % polygon.len()];
        if let Some(hit) = segment_intersects_segment(v1, v2, point, further_away) {
            intersections += 1;
            if is_equal_approx(hit.x, point.x) && is_equal_approx(hit.y, point.y) {
                return true;
            }
        }
    }
    intersections & 1 == 1
}

/// `Geometry2D::is_segment_intersecting_polygon`.
pub fn is_segment_intersecting_polygon(from: Vector2, to: Vector2, polygon: &[Vector2]) -> bool {
    for i in 0..polygon.len() {
        let v1 = polygon[i];
        let v2 = polygon[(i + 1) % polygon.len()];
        if segment_intersects_segment(from, to, v1, v2).is_some() {
            return true;
        }
    }
    false
}

/// `Geometry2D::convex_hull`: counter-clockwise hull whose last point repeats the first.
pub fn convex_hull(points: &[Vector2]) -> Vec<Vector2> {
    let n = points.len();
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal).then(
        a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal),
    ));
    let mut hull: Vec<Vector2> = Vec::with_capacity(2 * n);
    let mut k = 0usize;
    for point in &sorted {
        while k >= 2 && vec2_cross(hull[k - 2], hull[k - 1], *point) <= 0.0 {
            k -= 1;
            hull.truncate(k);
        }
        if hull.len() > k {
            hull[k] = *point;
        } else {
            hull.push(*point);
        }
        k += 1;
    }
    let lower = k;
    for point in sorted.iter().rev().skip(1) {
        while k > lower && k >= 2 && vec2_cross(hull[k - 2], hull[k - 1], *point) <= 0.0 {
            k -= 1;
            hull.truncate(k);
        }
        if hull.len() > k {
            hull[k] = *point;
        } else {
            hull.push(*point);
        }
        k += 1;
    }
    hull.truncate(k);
    hull
}

/// `Triangulate::get_area`: twice the signed area times a half.
pub fn get_area(contour: &[Vector2]) -> f32 {
    let n = contour.len();
    if n == 0 {
        return 0.0;
    }
    let mut area = 0.0f32;
    let mut q = 0;
    let mut p = n - 1;
    while q < n {
        area += contour[p].cross(contour[q]);
        p = q;
        q += 1;
    }
    area * 0.5
}

fn is_inside_triangle(
    a: Vector2,
    b: Vector2,
    c: Vector2,
    p: Vector2,
    include_edges: bool,
) -> bool {
    let ax = c.x - b.x;
    let ay = c.y - b.y;
    let bx = a.x - c.x;
    let by = a.y - c.y;
    let cx = b.x - a.x;
    let cy = b.y - a.y;
    let apx = p.x - a.x;
    let apy = p.y - a.y;
    let bpx = p.x - b.x;
    let bpy = p.y - b.y;
    let cpx = p.x - c.x;
    let cpy = p.y - c.y;

    let a_cross_bp = ax * bpy - ay * bpx;
    let c_cross_ap = cx * apy - cy * apx;
    let b_cross_cp = bx * cpy - by * cpx;

    if include_edges {
        a_cross_bp > 0.0 && b_cross_cp > 0.0 && c_cross_ap > 0.0
    } else {
        a_cross_bp >= 0.0 && b_cross_cp >= 0.0 && c_cross_ap >= 0.0
    }
}

fn snip(
    contour: &[Vector2],
    values: &[i32],
    u: usize,
    v: usize,
    w: usize,
    n: usize,
    relaxed: bool,
) -> bool {
    let a = contour[values[u] as usize];
    let b = contour[values[v] as usize];
    let c = contour[values[w] as usize];
    let threshold = if relaxed { -CMP_EPSILON } else { CMP_EPSILON };
    if threshold > ((b.x - a.x) * (c.y - a.y)) - ((b.y - a.y) * (c.x - a.x)) {
        return false;
    }
    for index in 0..n {
        if index == u || index == v || index == w {
            continue;
        }
        let p = contour[values[index] as usize];
        if is_inside_triangle(a, b, c, p, relaxed) {
            return false;
        }
    }
    true
}

/// `Triangulate::triangulate`: ear clipping with upstream's relaxed retry, returning
/// triangle indices into `contour`.
pub fn triangulate(contour: &[Vector2]) -> Option<Vec<i32>> {
    let n = contour.len();
    if n < 3 {
        return None;
    }
    let mut v: Vec<i32> = if 0.0 < get_area(contour) {
        (0..n as i32).collect()
    } else {
        (0..n as i32).rev().collect()
    };
    let mut result = Vec::new();
    let mut relaxed = false;
    let mut nv = n;
    let mut count = 2 * nv;
    let mut cursor = nv - 1;

    while nv > 2 {
        if count == 0 {
            if relaxed {
                return None;
            }
            count = 2 * nv;
            relaxed = true;
        }
        count -= 1;

        let mut u = cursor;
        if nv <= u {
            u = 0;
        }
        let mut vv = u + 1;
        if nv <= vv {
            vv = 0;
        }
        let mut w = vv + 1;
        if nv <= w {
            w = 0;
        }

        if snip(contour, &v, u, vv, w, nv, relaxed) {
            result.push(v[u]);
            result.push(v[vv]);
            result.push(v[w]);
            for s in vv..nv.saturating_sub(1) {
                v[s] = v[s + 1];
            }
            nv -= 1;
            count = 2 * nv;
            if nv == 0 {
                break;
            }
            cursor = nv - 1;
        } else {
            cursor = if cursor == 0 { nv.saturating_sub(1) } else { cursor - 1 };
        }
    }
    Some(result)
}

/// `Geometry2D::triangulate_polygon`.
pub fn triangulate_polygon(polygon: &[Vector2]) -> Vec<i32> {
    triangulate(polygon).unwrap_or_default()
}

#[derive(Clone)]
struct AtlasRect {
    size: Vector2i,
    position: Vector2i,
    index: usize,
}

fn next_power_of_2(value: u32) -> u32 {
    if value <= 1 {
        return 1;
    }
    1 << (32 - (value - 1).leading_zeros())
}

/// `Geometry2D::make_atlas`: the scanline stacking fitter that prefers a square atlas.
pub fn make_atlas(sizes: &[Vector2i]) -> Option<(Vec<Vector2i>, Vector2i)> {
    if sizes.is_empty() || sizes.iter().any(|s| s.x <= 0 || s.y <= 0) {
        return None;
    }
    let mut rects: Vec<AtlasRect> = sizes
        .iter()
        .enumerate()
        .map(|(index, size)| AtlasRect {
            size: *size,
            position: Vector2i::ZERO,
            index,
        })
        .collect();
    // Upstream sorts by width descending (`operator<` compares `s.width > p_r.s.width`).
    rects.sort_by_key(|rect| std::cmp::Reverse(rect.size.x));
    let widest = rects[0].size.x;

    let mut results: Vec<(Vec<AtlasRect>, i32, i32)> = Vec::new();
    for i in 0..=12 {
        let w = 1 << i;
        if w < widest {
            continue;
        }
        let mut hmax = vec![0i32; w as usize];
        let mut ofs: i32 = 0;
        let mut limit_h: i32 = 0;
        let mut max_h: i32 = 0;
        let mut max_w: i32 = 0;
        for rect in rects.iter_mut() {
            if ofs + rect.size.x > w {
                ofs = 0;
            }
            let mut from_y = 0;
            for k in 0..rect.size.x {
                from_y = from_y.max(hmax[(ofs + k) as usize]);
            }
            rect.position = Vector2i::new(ofs, from_y);
            let end_h = from_y + rect.size.y;
            let end_w = ofs + rect.size.x;
            if ofs == 0 {
                limit_h = end_h;
            }
            for k in 0..rect.size.x {
                hmax[(ofs + k) as usize] = end_h;
            }
            max_h = max_h.max(end_h);
            max_w = max_w.max(end_w);
            if ofs == 0 || end_h > limit_h {
                ofs += rect.size.x;
            }
        }
        results.push((rects.clone(), max_w, max_h));
    }
    if results.is_empty() {
        return None;
    }

    let mut best = 0usize;
    let mut best_aspect = f64::INFINITY;
    for (index, (_, max_w, max_h)) in results.iter().enumerate() {
        let h = next_power_of_2(*max_h as u32) as f64;
        let w = next_power_of_2(*max_w as u32) as f64;
        let aspect = if h > w { h / w } else { w / h };
        if aspect < best_aspect {
            best = index;
            best_aspect = aspect;
        }
    }

    let (chosen, max_w, max_h) = &results[best];
    let mut positions = vec![Vector2i::ZERO; sizes.len()];
    for rect in chosen {
        positions[rect.index] = rect.position;
    }
    Some((positions, Vector2i::new(*max_w, *max_h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vector2> {
        vec![
            Vector2::new(0.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(1.0, 0.0),
        ]
    }

    #[test]
    fn orientation_and_point_containment() {
        let square = square();
        assert!(is_polygon_clockwise(&square));
        let mut reversed = square.clone();
        reversed.reverse();
        assert!(!is_polygon_clockwise(&reversed));

        assert!(is_point_in_polygon(Vector2::new(0.5, 0.5), &square));
        assert!(!is_point_in_polygon(Vector2::new(2.0, 2.0), &square));
        // A point on an edge counts as inside (the hit is compared to the query point).
        assert!(is_point_in_polygon(Vector2::new(0.0, 0.5), &square));
        assert!(!is_point_in_polygon(Vector2::new(0.5, 0.5), &square[..2]));
    }

    #[test]
    fn segments_intersect_only_when_they_cross() {
        let hit = segment_intersects_segment(
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, 2.0),
            Vector2::new(0.0, 2.0),
            Vector2::new(2.0, 0.0),
        )
        .expect("segments cross");
        assert!((hit.x - 1.0).abs() < 1e-4 && (hit.y - 1.0).abs() < 1e-4, "{hit:?}");
        assert!(segment_intersects_segment(
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
        )
        .is_none());
        assert!(is_segment_intersecting_polygon(
            Vector2::new(-1.0, 0.5),
            Vector2::new(2.0, 0.5),
            &square()
        ));
    }

    #[test]
    fn triangulation_covers_the_polygon_area() {
        let square = square();
        let indices = triangulate(&square).expect("square triangulates");
        assert_eq!(indices.len(), 6);
        let mut area = 0.0f32;
        for triangle in indices.chunks(3) {
            let a = square[triangle[0] as usize];
            let b = square[triangle[1] as usize];
            let c = square[triangle[2] as usize];
            area += ((b - a).cross(c - a) * 0.5).abs();
        }
        assert!((area - 1.0).abs() < 1e-4, "area {area}");
        assert!(triangulate(&square[..2]).is_none());
        // `get_area` is signed: this winding yields -1.
        assert!((get_area(&square) + 1.0).abs() < 1e-4, "{}", get_area(&square));
    }

    #[test]
    fn convex_hull_wraps_interior_points() {
        let points = vec![
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(0.5, 0.5),
        ];
        let hull = convex_hull(&points);
        assert_eq!(hull.len(), 5, "{hull:?}");
        assert_eq!(hull.first(), hull.last());
        assert!(!hull.contains(&Vector2::new(0.5, 0.5)));
    }

    #[test]
    fn atlas_packing_stays_in_bounds_and_does_not_overlap() {
        let sizes = vec![
            Vector2i::new(4, 4),
            Vector2i::new(2, 2),
            Vector2i::new(2, 2),
            Vector2i::new(1, 3),
        ];
        let (positions, atlas) = make_atlas(&sizes).expect("atlas fits");
        assert!(atlas.x >= 4 && atlas.y >= 4);
        for (i, position) in positions.iter().enumerate() {
            assert!(position.x >= 0 && position.y >= 0);
            assert!(position.x + sizes[i].x <= atlas.x);
            assert!(position.y + sizes[i].y <= atlas.y);
        }
        for i in 0..sizes.len() {
            for j in (i + 1)..sizes.len() {
                let a = (positions[i], sizes[i]);
                let b = (positions[j], sizes[j]);
                let separated = a.0.x + a.1.x <= b.0.x
                    || b.0.x + b.1.x <= a.0.x
                    || a.0.y + a.1.y <= b.0.y
                    || b.0.y + b.1.y <= a.0.y;
                assert!(separated, "rects {i} and {j} overlap");
            }
        }
        assert!(make_atlas(&[]).is_none());
        assert!(make_atlas(&[Vector2i::new(0, 2)]).is_none());
    }
}
