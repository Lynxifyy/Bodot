//! Selection bounds for the viewport overlays.
//!
//! Upstream draws per-item rectangles in `editor/scene/canvas_item_editor_plugin.cpp`
//! and the 3D viewport aggregates selected AABBs in
//! `editor/scene/3d/node_3d_editor_viewport.cpp`. Bodot's scene classes expose
//! transforms directly; `Control` additionally exposes `size`, so those items
//! contribute their transformed rectangle while plain `Node2D`/`Node3D` items
//! contribute their origin.

use bodot_core::math::{Aabb, Rect2, Transform2D, Vector2, Vector3};
use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::variant::Variant;

use crate::scene_session::SceneSession;

/// Axis-aligned bounds of every selected 2D item, in global space.
pub fn bounds_2d(session: &SceneSession) -> Option<Rect2> {
    let mut bounds: Option<Rect2> = None;
    for id in session.top_selected_ids() {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            continue;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Variant::Transform2D(transform) = object.get("global_transform") else {
            continue;
        };
        let rect = item_rect_2d(&object, transform);
        bounds = Some(match bounds {
            Some(current) => current.merge(rect),
            None => rect,
        });
    }
    bounds
}

/// Axis-aligned bounds of every selected 3D item, in global space.
pub fn bounds_3d(session: &SceneSession) -> Option<Aabb> {
    let mut bounds: Option<Aabb> = None;
    for id in session.top_selected_ids() {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            continue;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Variant::Transform3D(transform) = object.get("global_transform") else {
            continue;
        };
        let point = transform.origin;
        bounds = Some(match bounds {
            Some(current) => current.expand(point),
            None => Aabb::new(point, Vector3::ZERO),
        });
    }
    bounds
}

/// Every 2D item in the active scene with its global rectangle. Node2D items
/// without a size contribute a zero-size rectangle at their origin.
pub fn node_rects_2d(session: &SceneSession) -> Vec<(u64, Rect2)> {
    let Some(root) = session.active_root() else {
        return Vec::new();
    };
    let root_id = root
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id();
    let mut rects = Vec::new();
    collect_rects_2d(root_id, &mut rects);
    rects
}

fn collect_rects_2d(id: u64, rects: &mut Vec<(u64, Rect2)>) {
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
        return;
    };
    let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
    if let Variant::Transform2D(transform) = object.get("global_transform") {
        rects.push((id, item_rect_2d(&object, transform)));
    }
    let children = match object.call("get_children", &[]) {
        Ok(Variant::Array(children)) => (0..children.size())
            .filter_map(|index| match children.get(index) {
                Some(Variant::Object(id)) if id != 0 => Some(id),
                _ => None,
            })
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    drop(object);
    for child in children {
        collect_rects_2d(child, rects);
    }
}

/// Topmost 2D item containing `point`, in world space.
pub fn node_at_2d(session: &SceneSession, point: Vector2) -> Option<u64> {
    node_rects_2d(session)
        .into_iter()
        .rev()
        .find_map(|(id, rect)| {
            let hit = if rect.has_area() {
                rect.has_point(point)
            } else {
                rect.position.distance_to(point) <= 6.0
            };
            hit.then_some(id)
        })
}

/// 2D items whose rectangles intersect `rect`, in scene-tree order.
pub fn nodes_in_rect_2d(session: &SceneSession, rect: Rect2) -> Vec<u64> {
    node_rects_2d(session)
        .into_iter()
        .filter(|(_, item)| {
            if item.has_area() {
                item.intersects(rect, true)
            } else {
                rect.has_point(item.position) || item.position.distance_to(rect.get_center()) <= 6.0
            }
        })
        .map(|(id, _)| id)
        .collect()
}

/// Average origin of the selected 2D items. This is the shared rotate/scale
/// pivot and the gizmo origin for `PivotMode::Center`.
pub fn center_2d(session: &SceneSession) -> Option<Vector2> {
    let mut sum = Vector2::ZERO;
    let mut count = 0;
    for id in session.top_selected_ids() {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            continue;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Variant::Transform2D(transform) = object.get("global_transform") {
            sum += transform.columns[2];
            count += 1;
        }
    }
    (count > 0).then_some(sum / count as f32)
}

/// Average origin of the selected 3D items.
pub fn center_3d(session: &SceneSession) -> Option<Vector3> {
    let mut sum = Vector3::ZERO;
    let mut count = 0;
    for id in session.top_selected_ids() {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            continue;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Variant::Transform3D(transform) = object.get("global_transform") {
            sum += transform.origin;
            count += 1;
        }
    }
    (count > 0).then_some(sum / count as f32)
}

fn item_rect_2d(object: &bodot_core::object::Object, transform: Transform2D) -> Rect2 {
    let origin = transform.columns[2];
    let size = match object.get("size") {
        Variant::Vector2(size) if size.x > 0.0 || size.y > 0.0 => size,
        _ => return Rect2::new(origin, Vector2::ZERO),
    };
    let corners = [
        transform.xform(Vector2::ZERO),
        transform.xform(Vector2::new(size.x, 0.0)),
        transform.xform(size),
        transform.xform(Vector2::new(0.0, size.y)),
    ];
    let mut min = corners[0];
    let mut max = corners[0];
    for corner in &corners[1..] {
        min = min.min(*corner);
        max = max.max(*corner);
    }
    Rect2::new(min, max - min)
}
