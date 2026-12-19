//! `Camera3D` (`scene/3d/camera_3d.cpp`).
//!
//! The projection matrix is built from the viewport size and pushed to the
//! rendering server's camera table; the node also answers the screen/world
//! projection queries gameplay code uses (`unproject_position`,
//! `project_ray_normal`, frustum tests).

use crate::node::NOTIFICATION_ENTER_TREE;
use crate::node_3d::{global_transform_of, init_node3d_class};
use bodot_core::math::{Aabb, Plane, Projection, ProjectionPlane, Transform3D, Vector2, Vector3};
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object, PropertyDef};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};

pub mod projection {
    pub const PERSPECTIVE: i64 = 0;
    pub const ORTHOGONAL: i64 = 1;
    pub const FRUSTUM: i64 = 2;
}

pub mod keep_aspect {
    pub const KEEP_WIDTH: i64 = 0;
    pub const KEEP_HEIGHT: i64 = 1;
}

#[derive(Clone, Debug)]
pub struct Camera3DState {
    pub camera_rid: Option<Rid>,
    pub projection: i64,
    pub fov: f32,
    pub size: f32,
    pub near: f32,
    pub far: f32,
    pub keep_aspect: i64,
    pub frustum_offset: Vector2,
    pub h_offset: f32,
    pub v_offset: f32,
    pub cull_mask: u32,
    pub current: bool,
    pub environment: Option<u64>,
    pub attributes: Option<u64>,
    pub compositor: Option<u64>,
    pub doppler_tracking: i64,
}

impl Default for Camera3DState {
    fn default() -> Self {
        Self {
            camera_rid: None,
            projection: projection::PERSPECTIVE,
            fov: 75.0,
            size: 1.0,
            near: 0.05,
            far: 4000.0,
            keep_aspect: keep_aspect::KEEP_HEIGHT,
            frustum_offset: Vector2::ZERO,
            h_offset: 0.0,
            v_offset: 0.0,
            cull_mask: 0x000F_FFFF,
            current: false,
            environment: None,
            attributes: None,
            compositor: None,
            doppler_tracking: 0,
        }
    }
}

fn camera(object: &Object) -> Option<&Camera3DState> {
    object.state::<Camera3DState>()
}

fn camera_mut(object: &mut Object) -> Option<&mut Camera3DState> {
    object.state_mut::<Camera3DState>()
}

fn ensure_rid(object: &mut Object) -> Option<Rid> {
    if let Some(rid) = camera(object).and_then(|state| state.camera_rid) {
        return Some(rid);
    }
    let rid = bodot_servers::rendering::camera_create();
    camera_mut(object)?.camera_rid = Some(rid);
    Some(rid)
}

/// Projection matrix for the current viewport, matching upstream's
/// `_update_camera_mode` (the flip in `keep_aspect` swaps the FOV axis).
pub fn projection_matrix(state: &Camera3DState, aspect: f32) -> Projection {
    match state.projection {
        projection::ORTHOGONAL => {
            Projection::create_orthogonal_aspect(state.size, aspect, state.near, state.far, false)
        }
        projection::FRUSTUM => Projection::create_frustum_aspect(
            state.size,
            aspect,
            state.frustum_offset,
            state.near,
            state.far,
            false,
        ),
        _ => Projection::create_perspective(
            state.fov,
            aspect,
            state.near,
            state.far,
            state.keep_aspect == keep_aspect::KEEP_WIDTH,
        ),
    }
}

fn view_transform(object: &Object) -> Transform3D {
    global_transform_of(object).affine_inverse()
}

/// Pushes projection + view transform to the rendering server.
fn update_camera(object: &mut Object) {
    let Some(rid) = ensure_rid(object) else {
        return;
    };
    let aspect = bodot_servers::rendering::viewport_aspect();
    let transform = view_transform(object);
    let Some(state) = camera(object) else {
        return;
    };
    let (projection_type, fov, size, offset, near, far) = (
        state.projection,
        state.fov,
        state.size,
        state.frustum_offset,
        state.near,
        state.far,
    );
    let cull_mask = state.cull_mask;
    let environment = state.environment.unwrap_or(0);
    match projection_type {
        projection::ORTHOGONAL => {
            bodot_servers::rendering::camera_set_orthogonal(rid, size, aspect, near, far)
        }
        projection::FRUSTUM => {
            bodot_servers::rendering::camera_set_frustum(rid, size, offset, near, far)
        }
        _ => bodot_servers::rendering::camera_set_perspective(rid, fov, aspect, near, far),
    }
    bodot_servers::rendering::camera_set_transform(rid, transform);
    bodot_servers::rendering::camera_set_cull_mask(rid, cull_mask);
    bodot_servers::rendering::camera_set_environment(
        rid,
        if environment == 0 {
            Rid::none()
        } else {
            Rid::from(environment)
        },
    );
}

fn m_set_perspective(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let fov = args.first().map(|value| value.as_float() as f32).unwrap_or(75.0);
    let near = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.05);
    let far = args.get(2).map(|value| value.as_float() as f32).unwrap_or(4000.0);
    if let Some(state) = camera_mut(object) {
        state.projection = projection::PERSPECTIVE;
        state.fov = fov.clamp(0.1, 179.9);
        state.near = near.max(0.001);
        state.far = far.max(state.near + 0.001);
    }
    update_camera(object);
    Ok(Variant::Nil)
}

fn m_set_orthogonal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = args.first().map(|value| value.as_float() as f32).unwrap_or(1.0);
    let near = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.05);
    let far = args.get(2).map(|value| value.as_float() as f32).unwrap_or(4000.0);
    if let Some(state) = camera_mut(object) {
        state.projection = projection::ORTHOGONAL;
        state.size = size.max(0.001);
        state.near = near;
        state.far = far.max(near + 0.001);
    }
    update_camera(object);
    Ok(Variant::Nil)
}

fn m_set_frustum(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = args.first().map(|value| value.as_float() as f32).unwrap_or(1.0);
    let offset = match args.get(1) {
        Some(Variant::Vector2(offset)) => *offset,
        _ => Vector2::ZERO,
    };
    let near = args.get(2).map(|value| value.as_float() as f32).unwrap_or(0.05);
    let far = args.get(3).map(|value| value.as_float() as f32).unwrap_or(4000.0);
    if let Some(state) = camera_mut(object) {
        state.projection = projection::FRUSTUM;
        state.size = size.max(0.001);
        state.frustum_offset = offset;
        state.near = near;
        state.far = far.max(near + 0.001);
    }
    update_camera(object);
    Ok(Variant::Nil)
}

fn m_make_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = camera_mut(object) {
        state.current = true;
    }
    update_camera(object);
    Ok(Variant::Nil)
}

fn m_clear_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = camera_mut(object) {
        state.current = false;
    }
    Ok(Variant::Nil)
}

fn m_get_camera_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(ensure_rid(object).unwrap_or_else(Rid::none)))
}

fn m_get_camera_transform(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    update_camera(object);
    Ok(Variant::Transform3D(view_transform(object)))
}

fn m_get_camera_projection(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let aspect = bodot_servers::rendering::viewport_aspect();
    let projection = camera(object)
        .map(|state| projection_matrix(state, aspect))
        .unwrap_or(Projection::IDENTITY);
    Ok(Variant::Projection(projection))
}

fn frustum_planes(object: &Object) -> [Plane; 6] {
    let aspect = bodot_servers::rendering::viewport_aspect();
    let projection = camera(object)
        .map(|state| projection_matrix(state, aspect))
        .unwrap_or(Projection::IDENTITY);
    let combined = projection * view_transform(object).as_projection();
    [
        combined.get_projection_plane(ProjectionPlane::Near),
        combined.get_projection_plane(ProjectionPlane::Far),
        combined.get_projection_plane(ProjectionPlane::Left),
        combined.get_projection_plane(ProjectionPlane::Top),
        combined.get_projection_plane(ProjectionPlane::Right),
        combined.get_projection_plane(ProjectionPlane::Bottom),
    ]
}

fn m_get_frustum(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let planes = Array::new();
    for plane in frustum_planes(object) {
        planes.push_back(Variant::Plane(plane));
    }
    Ok(Variant::Array(planes))
}

fn m_is_position_behind(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector3(point)) => *point,
        _ => return Ok(Variant::Bool(false)),
    };
    let local = view_transform(object).xform(point);
    Ok(Variant::Bool(local.z > 0.0))
}

fn m_is_position_in_frustum(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector3(point)) => *point,
        _ => return Ok(Variant::Bool(false)),
    };
    Ok(Variant::Bool(
        frustum_planes(object)
            .iter()
            .all(|plane| !plane.is_point_over(point)),
    ))
}

fn m_unproject_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let world_point = match args.first() {
        Some(Variant::Vector3(point)) => *point,
        _ => return Ok(Variant::Vector2(Vector2::ZERO)),
    };
    let viewport = bodot_servers::rendering::viewport_size();
    let camera_transform = global_transform_of(object);
    let camera_local = camera_transform.affine_inverse().xform(world_point);
    if camera_local.z > -0.001 {
        return Ok(Variant::Vector2(Vector2::ZERO));
    }
    let aspect = bodot_servers::rendering::viewport_aspect();
    let projection = camera(object)
        .map(|state| projection_matrix(state, aspect))
        .unwrap_or(Projection::IDENTITY);
    let clip = projection.xform(bodot_core::math::Vector4::new(
        camera_local.x,
        camera_local.y,
        camera_local.z,
        1.0,
    ));
    if clip.w.abs() < 1e-8 {
        return Ok(Variant::Vector2(Vector2::ZERO));
    }
    let ndc_x = clip.x / clip.w;
    let ndc_y = clip.y / clip.w;
    Ok(Variant::Vector2(Vector2::new(
        (ndc_x + 1.0) * 0.5 * viewport.x,
        (1.0 - ndc_y) * 0.5 * viewport.y,
    )))
}

fn ray_direction_local(object: &Object, screen: Vector2) -> Vector3 {
    let viewport = bodot_servers::rendering::viewport_size();
    let ndc = Vector3::new(
        (screen.x / viewport.x) * 2.0 - 1.0,
        1.0 - (screen.y / viewport.y) * 2.0,
        0.0,
    );
    let aspect = bodot_servers::rendering::viewport_aspect();
    let projection = camera(object)
        .map(|state| projection_matrix(state, aspect))
        .unwrap_or(Projection::IDENTITY);
    let inverse = projection.inverse();
    let near_point = inverse.xform(bodot_core::math::Vector4::new(ndc.x, ndc.y, -1.0, 1.0));
    let far_point = inverse.xform(bodot_core::math::Vector4::new(ndc.x, ndc.y, 1.0, 1.0));
    if near_point.w.abs() < 1e-8 || far_point.w.abs() < 1e-8 {
        return Vector3::new(0.0, 0.0, -1.0);
    }
    let near_local = Vector3::new(
        near_point.x / near_point.w,
        near_point.y / near_point.w,
        near_point.z / near_point.w,
    );
    let far_local = Vector3::new(
        far_point.x / far_point.w,
        far_point.y / far_point.w,
        far_point.z / far_point.w,
    );
    let direction = (far_local - near_local).normalized();
    if direction.length_squared() == 0.0 {
        Vector3::new(0.0, 0.0, -1.0)
    } else {
        direction
    }
}

fn m_project_ray_normal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let screen = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Ok(Variant::Vector3(Vector3::new(0.0, 0.0, -1.0))),
    };
    let direction = ray_direction_local(object, screen);
    let normal = global_transform_of(object).basis.xform(direction).normalized();
    Ok(Variant::Vector3(normal))
}

fn m_project_local_ray_normal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let screen = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Ok(Variant::Vector3(Vector3::new(0.0, 0.0, -1.0))),
    };
    Ok(Variant::Vector3(ray_direction_local(object, screen)))
}

fn m_project_ray_origin(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let screen = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Ok(Variant::Vector3(Vector3::ZERO)),
    };
    let direction = ray_direction_local(object, screen);
    let camera_transform = global_transform_of(object);
    let near = camera(object).map(|state| state.near).unwrap_or(0.05);
    let local_origin = Vector3::new(0.0, 0.0, 0.0)
        + direction * (near / (-direction.z).max(1e-6));
    Ok(Variant::Vector3(camera_transform * local_origin))
}

fn m_project_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let screen = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Ok(Variant::Vector3(Vector3::ZERO)),
    };
    let depth = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.0);
    let direction = ray_direction_local(object, screen);
    let camera_transform = global_transform_of(object);
    let near = camera(object).map(|state| state.near).unwrap_or(0.05);
    let distance = near + depth;
    let local = direction * (distance / (-direction.z).max(1e-6));
    Ok(Variant::Vector3(camera_transform * local))
}

fn m_set_cull_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(1..=20).contains(&layer) {
        return Ok(Variant::Nil);
    }
    let bit = 1u32 << (layer - 1);
    let value = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = camera_mut(object) {
        if value {
            state.cull_mask |= bit;
        } else {
            state.cull_mask &= !bit;
        }
    }
    update_camera(object);
    Ok(Variant::Nil)
}

fn m_get_cull_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(1..=20).contains(&layer) {
        return Ok(Variant::Bool(false));
    }
    let bit = 1u32 << (layer - 1);
    Ok(Variant::Bool(
        camera(object).map(|state| state.cull_mask & bit != 0).unwrap_or(false),
    ))
}

fn m_get_pyramid_shape_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // The pyramid used for culling is derived from the frustum planes; the
    // physics server needs a convex shape RID, which is created on demand.
    let planes = frustum_planes(object);
    let mut points: Vec<Vector3> = Vec::new();
    for (index, plane) in planes.iter().enumerate() {
        for other in planes.iter().skip(index + 1) {
            for third in planes.iter().skip(index + 2) {
                if let Some(point) = plane.intersect_3(*other, *third) {
                    if !points.iter().any(|existing| existing.distance_to(point) < 1e-4) {
                        points.push(point);
                    }
                }
            }
        }
    }
    let rid = bodot_servers::physics_3d::call_method(
        "convex_polygon_shape_create",
        &[],
    )
    .ok()
    .and_then(|value| match value {
        Variant::Rid(rid) => Some(rid),
        _ => None,
    });
    if let Some(rid) = rid {
        let mut packed = bodot_core::variant::PackedVector3Array::new();
        for point in &points {
            packed.push_back(*point);
        }
        let _ = bodot_servers::physics_3d::call_method(
            "shape_set_data",
            &[Variant::Rid(rid), Variant::PackedVector3Array(packed)],
        );
    }
    Ok(Variant::Rid(rid.unwrap_or_else(Rid::none)))
}

fn notify(object: &mut Object, what: i32) {
    if what == NOTIFICATION_ENTER_TREE {
        update_camera(object);
    }
}

fn g_current(object: &Object) -> Variant {
    Variant::Bool(camera(object).map(|state| state.current).unwrap_or(false))
}

fn s_current(object: &mut Object, value: Variant) {
    if value.as_bool() {
        let _ = m_make_current(object, &[]);
    } else {
        let _ = m_clear_current(object, &[]);
    }
}

fn g_projection(object: &Object) -> Variant {
    Variant::Int(camera(object).map(|state| state.projection).unwrap_or(0))
}

fn s_projection(object: &mut Object, value: Variant) {
    let projection = value.as_int();
    if let Some(state) = camera_mut(object) {
        state.projection = projection;
    }
    update_camera(object);
}

fn g_fov(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.fov as f64).unwrap_or(75.0))
}

fn s_fov(object: &mut Object, value: Variant) {
    let fov = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.fov = fov.clamp(0.1, 179.9);
    }
    update_camera(object);
}

fn g_size(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.size as f64).unwrap_or(1.0))
}

fn s_size(object: &mut Object, value: Variant) {
    let size = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.size = size.max(0.001);
    }
    update_camera(object);
}

fn g_near(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.near as f64).unwrap_or(0.05))
}

fn s_near(object: &mut Object, value: Variant) {
    let near = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.near = near.max(0.001);
        state.far = state.far.max(state.near + 0.001);
    }
    update_camera(object);
}

fn g_far(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.far as f64).unwrap_or(4000.0))
}

fn s_far(object: &mut Object, value: Variant) {
    let far = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.far = far.max(state.near + 0.001);
    }
    update_camera(object);
}

fn g_keep_aspect(object: &Object) -> Variant {
    Variant::Int(camera(object).map(|state| state.keep_aspect).unwrap_or(1))
}

fn s_keep_aspect(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    if let Some(state) = camera_mut(object) {
        state.keep_aspect = mode;
    }
    update_camera(object);
}

fn g_frustum_offset(object: &Object) -> Variant {
    Variant::Vector2(
        camera(object)
            .map(|state| state.frustum_offset)
            .unwrap_or(Vector2::ZERO),
    )
}

fn s_frustum_offset(object: &mut Object, value: Variant) {
    let offset = match value {
        Variant::Vector2(offset) => offset,
        _ => Vector2::ZERO,
    };
    if let Some(state) = camera_mut(object) {
        state.frustum_offset = offset;
    }
    update_camera(object);
}

fn g_h_offset(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.h_offset as f64).unwrap_or(0.0))
}

fn s_h_offset(object: &mut Object, value: Variant) {
    let offset = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.h_offset = offset;
    }
    update_camera(object);
}

fn g_v_offset(object: &Object) -> Variant {
    Variant::Float(camera(object).map(|state| state.v_offset as f64).unwrap_or(0.0))
}

fn s_v_offset(object: &mut Object, value: Variant) {
    let offset = value.as_float() as f32;
    if let Some(state) = camera_mut(object) {
        state.v_offset = offset;
    }
    update_camera(object);
}

fn g_cull_mask(object: &Object) -> Variant {
    Variant::Int(camera(object).map(|state| state.cull_mask as i64).unwrap_or(0x000F_FFFF))
}

fn s_cull_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int().clamp(1, 0x000F_FFFF) as u32;
    if let Some(state) = camera_mut(object) {
        state.cull_mask = mask;
    }
    update_camera(object);
}

fn g_doppler_tracking(object: &Object) -> Variant {
    Variant::Int(camera(object).map(|state| state.doppler_tracking).unwrap_or(0))
}

fn s_doppler_tracking(object: &mut Object, value: Variant) {
    let tracking = value.as_int();
    if let Some(state) = camera_mut(object) {
        state.doppler_tracking = tracking;
    }
}

macro_rules! object_property {
    ($name:literal, $field:ident) => {
        property(
            $name,
            VariantType::Object,
            |object| match camera(object).and_then(|state| state.$field) {
                Some(id) => Variant::Object(id),
                None => Variant::Nil,
            },
            |object, value| {
                let value = match value {
                    Variant::Object(id) => Some(id),
                    _ => None,
                };
                if let Some(state) = camera_mut(object) {
                    state.$field = value;
                }
                update_camera(object);
            },
        )
    };
}

/// Registers `Camera3D`.
pub fn init_camera_3d_classes() {
    init_node3d_class();
    if class_db().class_exists("Camera3D") {
        return;
    }
    let _: Option<PropertyDef> = None;
    register_class(
        ClassInfo::new("Camera3D", Some("Node3D"))
            .constructor(|| Box::new(Camera3DState::default()))
            .notification_handler(notify)
            .method(method(
                "set_perspective",
                &[("fov", VariantType::Float), ("z_near", VariantType::Float), ("z_far", VariantType::Float)],
                VariantType::Nil,
                m_set_perspective,
            ))
            .method(method(
                "set_orthogonal",
                &[("size", VariantType::Float), ("z_near", VariantType::Float), ("z_far", VariantType::Float)],
                VariantType::Nil,
                m_set_orthogonal,
            ))
            .method(method(
                "set_frustum",
                &[
                    ("size", VariantType::Float),
                    ("offset", VariantType::Vector2),
                    ("z_near", VariantType::Float),
                    ("z_far", VariantType::Float),
                ],
                VariantType::Nil,
                m_set_frustum,
            ))
            .method(method("make_current", &[], VariantType::Nil, m_make_current))
            .method(method("clear_current", &[], VariantType::Nil, m_clear_current))
            .method(method("get_camera_rid", &[], VariantType::Rid, m_get_camera_rid))
            .method(method("get_camera_transform", &[], VariantType::Transform3D, m_get_camera_transform))
            .method(method("get_camera_projection", &[], VariantType::Projection, m_get_camera_projection))
            .method(method("get_frustum", &[], VariantType::Array, m_get_frustum))
            .method(method(
                "is_position_behind",
                &[("world_point", VariantType::Vector3)],
                VariantType::Bool,
                m_is_position_behind,
            ))
            .method(method(
                "is_position_in_frustum",
                &[("world_point", VariantType::Vector3)],
                VariantType::Bool,
                m_is_position_in_frustum,
            ))
            .method(method(
                "unproject_position",
                &[("world_point", VariantType::Vector2)],
                VariantType::Vector2,
                m_unproject_position,
            ))
            .method(method(
                "project_ray_normal",
                &[("screen_point", VariantType::Vector2)],
                VariantType::Vector3,
                m_project_ray_normal,
            ))
            .method(method(
                "project_local_ray_normal",
                &[("screen_point", VariantType::Vector2)],
                VariantType::Vector3,
                m_project_local_ray_normal,
            ))
            .method(method(
                "project_ray_origin",
                &[("screen_point", VariantType::Vector2)],
                VariantType::Vector3,
                m_project_ray_origin,
            ))
            .method(method(
                "project_position",
                &[("screen_point", VariantType::Vector2), ("z_depth", VariantType::Float)],
                VariantType::Vector3,
                m_project_position,
            ))
            .method(method(
                "set_cull_mask_value",
                &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
                VariantType::Nil,
                m_set_cull_mask_value,
            ))
            .method(method(
                "get_cull_mask_value",
                &[("layer_number", VariantType::Int)],
                VariantType::Bool,
                m_get_cull_mask_value,
            ))
            .method(method("get_pyramid_shape_rid", &[], VariantType::Rid, m_get_pyramid_shape_rid))
            .property(object_property!("attributes", attributes))
            .property(object_property!("compositor", compositor))
            .property(object_property!("environment", environment))
            .property(property("cull_mask", VariantType::Int, g_cull_mask, s_cull_mask))
            .property(property("current", VariantType::Bool, g_current, s_current))
            .property(property(
                "doppler_tracking",
                VariantType::Int,
                g_doppler_tracking,
                s_doppler_tracking,
            ))
            .property(property("far", VariantType::Float, g_far, s_far))
            .property(property("fov", VariantType::Float, g_fov, s_fov))
            .property(property(
                "frustum_offset",
                VariantType::Vector2,
                g_frustum_offset,
                s_frustum_offset,
            ))
            .property(property("h_offset", VariantType::Float, g_h_offset, s_h_offset))
            .property(property(
                "keep_aspect",
                VariantType::Int,
                g_keep_aspect,
                s_keep_aspect,
            ))
            .property(property("near", VariantType::Float, g_near, s_near))
            .property(property("projection", VariantType::Int, g_projection, s_projection))
            .property(property("size", VariantType::Float, g_size, s_size))
            .property(property("v_offset", VariantType::Float, g_v_offset, s_v_offset)),
    )
    .expect("Camera3D");
}

#[allow(dead_code)]
fn _unused(_: Aabb) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::NOTIFICATION_ENTER_TREE;
    use crate::node_3d::set_global_transform_of;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::mesh_3d::init_mesh_3d_classes();
        init_camera_3d_classes();
        guard
    }

    #[test]
    fn perspective_camera_projects_and_unprojects() {
        let _guard = setup();
        let camera_object = Object::new("Camera3D").unwrap();
        let mut camera = camera_object.lock().unwrap();
        camera.notification(NOTIFICATION_ENTER_TREE);
        set_global_transform_of(
            &mut camera,
            Transform3D::new(
                bodot_core::math::Basis::IDENTITY,
                Vector3::new(0.0, 0.0, 5.0),
            ),
        );
        let center = bodot_servers::rendering::viewport_size() * 0.5;
        let Variant::Vector3(origin) = camera.call("project_ray_origin", &[Variant::Vector2(center)]).unwrap() else {
            panic!("expected a vector");
        };
        assert!((origin.z - 4.95).abs() < 0.02, "ray origin sits on the near plane: {origin:?}");
        let Variant::Vector3(normal) = camera.call("project_ray_normal", &[Variant::Vector2(center)]).unwrap() else {
            panic!("expected a vector");
        };
        assert!(normal.z < -0.99, "center ray looks down -Z: {normal:?}");
        let Variant::Vector3(point) = camera.call("project_position", &[Variant::Vector2(center), Variant::Float(10.0)]).unwrap() else {
            panic!("expected a vector");
        };
        assert!((point.z - (-5.0)).abs() < 0.1, "10 m in front of the camera: {point:?}");
        let Variant::Vector2(screen) = camera.call("unproject_position", &[Variant::Vector3(point)]).unwrap() else {
            panic!("expected a vector2");
        };
        assert!((screen.x - center.x).abs() < 1.0 && (screen.y - center.y).abs() < 1.0);
        assert_eq!(
            camera.call("is_position_behind", &[Variant::Vector3(Vector3::new(0.0, 0.0, 10.0))]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            camera.call("is_position_in_frustum", &[Variant::Vector3(Vector3::ZERO)]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            camera.call("is_position_in_frustum", &[Variant::Vector3(Vector3::new(0.0, 0.0, 50.0))]).unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn camera_modes_update_the_rid_and_frustum() {
        let _guard = setup();
        let camera_object = Object::new("Camera3D").unwrap();
        let mut camera = camera_object.lock().unwrap();
        camera.call("make_current", &[]).unwrap();
        assert_eq!(camera.get("current"), Variant::Bool(true));
        let Variant::Rid(rid) = camera.call("get_camera_rid", &[]).unwrap() else {
            panic!("expected a rid");
        };
        assert!(rid.is_valid());
        let info = bodot_servers::rendering::camera_get(rid).expect("camera registered");
        assert!((info.projection.get_z_far() - 4000.0).abs() < 10.0);

        camera.call("set_orthogonal", &[Variant::Float(4.0), Variant::Float(0.1), Variant::Float(100.0)]).unwrap();
        assert_eq!(camera.get("projection"), Variant::Int(projection::ORTHOGONAL));
        let info = bodot_servers::rendering::camera_get(rid).unwrap();
        assert!(info.projection.is_orthogonal());

        camera.call("set_frustum", &[Variant::Float(2.0), Variant::Vector2(Vector2::ZERO), Variant::Float(0.1), Variant::Float(10.0)]).unwrap();
        assert_eq!(camera.get("projection"), Variant::Int(projection::FRUSTUM));

        let Variant::Array(frustum) = camera.call("get_frustum", &[]).unwrap() else {
            panic!("expected planes");
        };
        assert_eq!(frustum.size(), 6);
        camera.call("clear_current", &[]).unwrap();
        assert_eq!(camera.get("current"), Variant::Bool(false));
    }

    #[test]
    fn cull_mask_values_round_trip() {
        let _guard = setup();
        let camera_object = Object::new("Camera3D").unwrap();
        let mut camera = camera_object.lock().unwrap();
        camera.call("set_cull_mask_value", &[Variant::Int(2), Variant::Bool(false)]).unwrap();
        assert_eq!(
            camera.call("get_cull_mask_value", &[Variant::Int(2)]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            camera.call("get_cull_mask_value", &[Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
        camera.set("cull_mask", Variant::Int(0b1010));
        assert_eq!(
            camera.call("get_cull_mask_value", &[Variant::Int(4)]).unwrap(),
            Variant::Bool(true)
        );
    }
}
