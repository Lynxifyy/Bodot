//! `RenderingServer` exposed to `ClassDB` (`servers/rendering/rendering_server.h`
//! and `doc/classes/RenderingServer.xml`).
//!
//! This is the headless A3 surface: scene graph, recorded draws, viewport and
//! camera binding. Texture storage, shaders, lights, shadows, GI, post effects
//! and the Vulkan device are deliberately absent, so their methods stay
//! unregistered and visible in `parity_manifest.json` instead of returning a
//! plausible-but-false `Nil`.

use std::sync::OnceLock;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::math::{Aabb, Color, Rect2, Transform2D, Transform3D, Vector2};
use bodot_core::object::{
    method, property, register_class, ClassInfo, GetterFn, MethodFn, Object, SetterFn,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{
    Array as VariantArray, Dictionary as VariantDictionary, Variant, VariantType,
};

use super::{camera, canvas, collect, mesh_arrays, scene};

#[derive(Clone, Debug)]
pub struct RenderingServerState {
    pub render_loop_enabled: bool,
}

impl Default for RenderingServerState {
    fn default() -> Self {
        Self {
            render_loop_enabled: true,
        }
    }
}

fn arg_rid(args: &[Variant], index: usize) -> Rid {
    match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

fn arg_float(args: &[Variant], index: usize, fallback: f64) -> f64 {
    match args.get(index) {
        Some(Variant::Float(value)) => *value,
        Some(Variant::Int(value)) => *value as f64,
        _ => fallback,
    }
}

fn arg_bool(args: &[Variant], index: usize, fallback: bool) -> bool {
    match args.get(index) {
        Some(Variant::Bool(value)) => *value,
        _ => fallback,
    }
}

fn arg_vector2(args: &[Variant], index: usize) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    }
}

fn arg_rect2(args: &[Variant], index: usize) -> Rect2 {
    match args.get(index) {
        Some(Variant::Rect2(value)) => *value,
        _ => Rect2::default(),
    }
}

fn arg_color(args: &[Variant], index: usize, fallback: Color) -> Color {
    match args.get(index) {
        Some(Variant::Color(value)) => *value,
        _ => fallback,
    }
}

fn arg_transform2d(args: &[Variant], index: usize) -> Transform2D {
    match args.get(index) {
        Some(Variant::Transform2D(value)) => *value,
        _ => Transform2D::IDENTITY,
    }
}

fn arg_transform3d(args: &[Variant], index: usize) -> Transform3D {
    match args.get(index) {
        Some(Variant::Transform3D(value)) => *value,
        _ => Transform3D::IDENTITY,
    }
}

fn arg_aabb(args: &[Variant], index: usize) -> Aabb {
    match args.get(index) {
        Some(Variant::Aabb(value)) => *value,
        _ => Aabb::default(),
    }
}

fn arg_image(args: &[Variant], index: usize) -> Result<ImageState, String> {
    let Some(Variant::Object(id)) = args.get(index) else {
        return Err("argument is not an Image".to_string());
    };
    let Some(handle) =
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))
    else {
        return Err("Image argument has been freed".to_string());
    };
    let state = handle
        .lock()
        .map_err(|_| "Image argument is locked".to_string())?
        .state::<ImageState>()
        .cloned();
    state.ok_or_else(|| "argument is not an Image".to_string())
}

fn image_variant(state: ImageState) -> Result<Variant, String> {
    bodot_core::io::image::init_image_class();
    let image = bodot_core::object::Object::new("Image")
        .ok_or_else(|| "Image class is not registered".to_string())?;
    {
        let mut image = image.lock().map_err(|_| "Image is locked".to_string())?;
        *image
            .state_mut::<ImageState>()
            .ok_or_else(|| "Image state is missing".to_string())? = state;
    }
    let id = image
        .lock()
        .map_err(|_| "Image is locked".to_string())?
        .get_instance_id()
        .get_id();
    Ok(Variant::Object(id))
}

fn rgba_image(state: &ImageState) -> Result<(u32, u32, Vec<u8>), String> {
    let mut state = state.clone();
    if state.format != ImageFormat::Rgba8 as i32 {
        state.convert(ImageFormat::Rgba8);
    }
    if state.width <= 0 || state.height <= 0 {
        return Err("Image has no pixels".to_string());
    }
    Ok((state.width as u32, state.height as u32, state.data))
}

fn m_texture_2d_create(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let image = arg_image(args, 0)?;
    let (width, height, pixels) = rgba_image(&image)?;
    super::gpu_storage::texture_2d_create(width, height, &pixels)
        .map(Variant::Rid)
        .map_err(|error| error.to_string())
}

fn m_texture_2d_update(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let image = arg_image(args, 1)?;
    if arg_int(args, 2, 0) != 0 {
        return Err("texture_2d_update layer must be 0 until array textures are supported".into());
    }
    let (width, height, pixels) = rgba_image(&image)?;
    super::gpu_storage::texture_2d_update(rid, width, height, &pixels)
        .map_err(|error| error.to_string())?;
    Ok(Variant::Nil)
}

fn m_texture_2d_get(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let (width, height) = super::gpu_storage::texture_size(rid)
        .ok_or_else(|| format!("texture RID {} does not exist", rid.get_id()))?;
    let data = super::gpu_storage::texture_2d_get(rid).map_err(|error| error.to_string())?;
    image_variant(ImageState {
        width: width as i32,
        height: height as i32,
        mipmaps: false,
        format: ImageFormat::Rgba8 as i32,
        data,
    })
}

fn m_texture_2d_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    super::gpu_storage::texture_2d_free(arg_rid(args, 0));
    Ok(Variant::Nil)
}

fn m_texture_2d_is_valid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(super::gpu_storage::texture_2d_is_valid(
        arg_rid(args, 0),
    )))
}

fn white() -> Color {
    canvas::WHITE
}

fn m_canvas_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(canvas::canvas_create()))
}

fn m_canvas_item_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(canvas::canvas_item_create()))
}

fn m_viewport_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(scene::viewport_create()))
}

fn m_scenario_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(scene::scenario_create()))
}

fn m_camera_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(camera::camera_create()))
}

fn m_instance_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(scene::instance_create()))
}

fn m_mesh_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(scene::mesh_create()))
}

fn m_mesh_add_surface_from_arrays(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let mesh = arg_rid(args, 0);
    let primitive = scene::MeshPrimitive::from_render_server(arg_int(args, 1, 3))
        .ok_or_else(|| "mesh primitive must be between 0 and 4".to_string())?;
    let Some(Variant::Array(arrays)) = args.get(2) else {
        return Err("mesh arrays argument is not an Array".to_string());
    };
    if let Some(Variant::Array(blend_shapes)) = args.get(3) {
        if !blend_shapes.is_empty() {
            return Err("blend shape arrays are not implemented yet".to_string());
        }
    }
    if let Some(Variant::Dictionary(lods)) = args.get(4) {
        if !lods.is_empty() {
            return Err("mesh LOD arrays are not implemented yet".to_string());
        }
    }
    let surface = mesh_arrays::surface_from_arrays(primitive, arrays)?;
    scene::mesh_add_surface(mesh, surface)?;
    Ok(Variant::Nil)
}

fn m_mesh_get_surface_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        scene::mesh_get_surface_count(arg_rid(args, 0)) as i64,
    ))
}

fn m_free_rid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    collect::free_rid(arg_rid(args, 0));
    Ok(Variant::Nil)
}

fn m_force_draw(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    collect::force_draw(arg_bool(args, 0, true), arg_float(args, 1, 0.0));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_parent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_parent(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_visible(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_visible(arg_rid(args, 0), arg_bool(args, 1, true));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_transform(arg_rid(args, 0), arg_transform2d(args, 1));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_modulate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_modulate(arg_rid(args, 0), arg_color(args, 1, white()));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_self_modulate(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_set_self_modulate(arg_rid(args, 0), arg_color(args, 1, white()));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_z_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_z_index(arg_rid(args, 0), arg_int(args, 1, 0) as i32);
    Ok(Variant::Nil)
}

fn m_canvas_item_set_z_as_relative_to_parent(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_set_z_as_relative_to_parent(arg_rid(args, 0), arg_bool(args, 1, true));
    Ok(Variant::Nil)
}

fn m_canvas_item_set_draw_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_set_draw_index(arg_rid(args, 0), arg_int(args, 1, 0) as i32);
    Ok(Variant::Nil)
}

fn m_canvas_item_set_visibility_layer(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_set_visibility_layer(
        arg_rid(args, 0),
        arg_int(args, 1, u32::MAX as i64) as u32,
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_clear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_clear(arg_rid(args, 0));
    Ok(Variant::Nil)
}

fn m_canvas_item_add_set_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_add_set_transform(arg_rid(args, 0), arg_transform2d(args, 1));
    Ok(Variant::Nil)
}

fn m_canvas_item_add_rect(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_add_rect(
        arg_rid(args, 0),
        arg_rect2(args, 1),
        arg_color(args, 2, white()),
        arg_bool(args, 3, false),
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_add_line(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_add_line(
        arg_rid(args, 0),
        arg_vector2(args, 1),
        arg_vector2(args, 2),
        arg_color(args, 3, white()),
        arg_float(args, 4, -1.0) as f32,
        arg_bool(args, 5, false),
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_add_texture_rect(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_add_texture_rect(
        arg_rid(args, 0),
        arg_rect2(args, 1),
        arg_rid(args, 2),
        arg_bool(args, 3, false),
        arg_color(args, 4, white()),
        arg_bool(args, 5, false),
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_add_texture_rect_region(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    canvas::canvas_item_add_texture_rect_region(
        arg_rid(args, 0),
        arg_rect2(args, 1),
        arg_rid(args, 2),
        arg_rect2(args, 3),
        arg_color(args, 4, white()),
        arg_bool(args, 5, false),
        arg_bool(args, 6, true),
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_add_mesh(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    canvas::canvas_item_add_mesh(
        arg_rid(args, 0),
        arg_rid(args, 1),
        arg_transform2d(args, 2),
        arg_color(args, 3, white()),
        arg_rid(args, 4),
    );
    Ok(Variant::Nil)
}

fn m_canvas_item_add_polygon(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let points = match args.get(1) {
        Some(Variant::PackedVector2Array(value)) => value.0.clone(),
        _ => Vec::new(),
    };
    let colors = match args.get(2) {
        Some(Variant::PackedColorArray(value)) => value.0.clone(),
        _ => Vec::new(),
    };
    let uvs = match args.get(3) {
        Some(Variant::PackedVector2Array(value)) => value.0.clone(),
        _ => Vec::new(),
    };
    canvas::canvas_item_add_polygon(arg_rid(args, 0), points, colors, uvs, arg_rid(args, 4));
    Ok(Variant::Nil)
}

fn m_viewport_set_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_set_size(
        arg_rid(args, 0),
        arg_int(args, 1, 0) as i32,
        arg_int(args, 2, 0) as i32,
        arg_int(args, 3, 1) as i32,
    );
    Ok(Variant::Nil)
}

fn m_viewport_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_set_active(arg_rid(args, 0), arg_bool(args, 1, false));
    Ok(Variant::Nil)
}

fn m_viewport_attach_camera(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_attach_camera(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_viewport_set_scenario(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_set_scenario(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_viewport_attach_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_attach_canvas(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_viewport_remove_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_remove_canvas(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_viewport_set_canvas_cull_mask(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    scene::viewport_set_canvas_cull_mask(arg_rid(args, 0), arg_int(args, 1, -1) as u32);
    Ok(Variant::Nil)
}

fn m_viewport_set_canvas_stacking(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    scene::viewport_set_canvas_stacking(
        arg_rid(args, 0),
        arg_rid(args, 1),
        arg_int(args, 2, 0) as i32,
        arg_int(args, 3, 0) as i32,
    );
    Ok(Variant::Nil)
}

fn m_viewport_set_canvas_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    scene::viewport_set_canvas_transform(
        arg_rid(args, 0),
        arg_rid(args, 1),
        arg_transform2d(args, 2),
    );
    Ok(Variant::Nil)
}

fn m_viewport_set_global_canvas_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    scene::viewport_set_global_canvas_transform(arg_rid(args, 0), arg_transform2d(args, 1));
    Ok(Variant::Nil)
}

fn m_viewport_set_update_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_set_update_mode(arg_rid(args, 0), arg_int(args, 1, 4));
    Ok(Variant::Nil)
}

fn m_viewport_set_clear_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::viewport_set_clear_mode(arg_rid(args, 0), arg_int(args, 1, 0));
    Ok(Variant::Nil)
}

fn m_viewport_set_parent_viewport(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    scene::viewport_set_parent_viewport(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_camera_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_transform(arg_rid(args, 0), arg_transform3d(args, 1));
    Ok(Variant::Nil)
}

fn m_camera_set_perspective(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_perspective(
        arg_rid(args, 0),
        arg_float(args, 1, 75.0) as f32,
        arg_float(args, 2, 1.0) as f32,
        arg_float(args, 3, 0.05) as f32,
        arg_float(args, 4, 4000.0) as f32,
    );
    Ok(Variant::Nil)
}

fn m_camera_set_orthogonal(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_orthogonal(
        arg_rid(args, 0),
        arg_float(args, 1, 1.0) as f32,
        arg_float(args, 2, 1.0) as f32,
        arg_float(args, 3, 0.05) as f32,
        arg_float(args, 4, 4000.0) as f32,
    );
    Ok(Variant::Nil)
}

fn m_camera_set_frustum(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_frustum(
        arg_rid(args, 0),
        arg_float(args, 1, 1.0) as f32,
        arg_vector2(args, 2),
        arg_float(args, 3, 0.05) as f32,
        arg_float(args, 4, 4000.0) as f32,
    );
    Ok(Variant::Nil)
}

fn m_camera_set_cull_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_cull_mask(arg_rid(args, 0), arg_int(args, 1, -1) as u32);
    Ok(Variant::Nil)
}

fn m_camera_set_environment(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    camera::camera_set_environment(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_instance_set_scenario(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::instance_set_scenario(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_instance_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::instance_set_transform(arg_rid(args, 0), arg_transform3d(args, 1));
    Ok(Variant::Nil)
}

fn m_instance_set_base(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::instance_set_base(arg_rid(args, 0), arg_rid(args, 1));
    Ok(Variant::Nil)
}

fn m_instance_set_visible(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::instance_set_visible(arg_rid(args, 0), arg_bool(args, 1, true));
    Ok(Variant::Nil)
}

fn m_instance_set_layer_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    scene::instance_set_layers(arg_rid(args, 0), arg_int(args, 1, 1) as u32);
    Ok(Variant::Nil)
}

fn m_instance_set_custom_aabb(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let aabb = arg_aabb(args, 1);
    let custom = if aabb.size == bodot_core::math::Vector3::ZERO {
        None
    } else {
        Some(aabb)
    };
    scene::instance_set_custom_aabb(arg_rid(args, 0), custom);
    Ok(Variant::Nil)
}

fn g_render_loop(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<RenderingServerState>()
            .map(|state| state.render_loop_enabled)
            .unwrap_or(true),
    )
}

fn s_render_loop(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<RenderingServerState>() {
        state.render_loop_enabled = value.as_bool();
    }
}

struct MethodDef {
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
}

fn def(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults: Vec::new(),
        ret,
        call,
    }
}

fn with_defaults(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults,
        ret,
        call,
    }
}

fn rows() -> Vec<MethodDef> {
    use VariantType::*;
    vec![
        def("canvas_create", &[], Rid, m_canvas_create),
        def("canvas_item_create", &[], Rid, m_canvas_item_create),
        def("viewport_create", &[], Rid, m_viewport_create),
        def("scenario_create", &[], Rid, m_scenario_create),
        def("camera_create", &[], Rid, m_camera_create),
        def("instance_create", &[], Rid, m_instance_create),
        def("mesh_create", &[], Rid, m_mesh_create),
        def(
            "texture_2d_create",
            &[("image", Object)],
            Rid,
            m_texture_2d_create,
        ),
        with_defaults(
            "texture_2d_update",
            &[("texture", Rid), ("image", Object), ("layer", Int)],
            vec![Variant::Int(0)],
            Nil,
            m_texture_2d_update,
        ),
        def(
            "texture_2d_get",
            &[("texture", Rid)],
            Object,
            m_texture_2d_get,
        ),
        def(
            "texture_2d_free",
            &[("texture", Rid)],
            Nil,
            m_texture_2d_free,
        ),
        def(
            "texture_2d_is_valid",
            &[("texture", Rid)],
            Bool,
            m_texture_2d_is_valid,
        ),
        with_defaults(
            "mesh_add_surface_from_arrays",
            &[
                ("mesh", Rid),
                ("primitive", Int),
                ("arrays", Array),
                ("blend_shapes", Array),
                ("lods", Dictionary),
                ("compress_format", Int),
            ],
            vec![
                Variant::Array(VariantArray::new()),
                Variant::Dictionary(VariantDictionary::new()),
                Variant::Int(0),
            ],
            Nil,
            m_mesh_add_surface_from_arrays,
        ),
        def(
            "mesh_get_surface_count",
            &[("mesh", Rid)],
            Int,
            m_mesh_get_surface_count,
        ),
        def("free_rid", &[("rid", Rid)], Nil, m_free_rid),
        with_defaults(
            "force_draw",
            &[("swap_buffers", Bool), ("frame_step", Float)],
            vec![Variant::Bool(true), Variant::Float(0.0)],
            Nil,
            m_force_draw,
        ),
        def(
            "canvas_item_set_parent",
            &[("item", Rid), ("parent", Rid)],
            Nil,
            m_canvas_item_set_parent,
        ),
        def(
            "canvas_item_set_visible",
            &[("item", Rid), ("visible", Bool)],
            Nil,
            m_canvas_item_set_visible,
        ),
        def(
            "canvas_item_set_transform",
            &[("item", Rid), ("transform", Transform2D)],
            Nil,
            m_canvas_item_set_transform,
        ),
        def(
            "canvas_item_set_modulate",
            &[("item", Rid), ("color", Color)],
            Nil,
            m_canvas_item_set_modulate,
        ),
        def(
            "canvas_item_set_self_modulate",
            &[("item", Rid), ("color", Color)],
            Nil,
            m_canvas_item_set_self_modulate,
        ),
        def(
            "canvas_item_set_z_index",
            &[("item", Rid), ("z_index", Int)],
            Nil,
            m_canvas_item_set_z_index,
        ),
        def(
            "canvas_item_set_z_as_relative_to_parent",
            &[("item", Rid), ("enabled", Bool)],
            Nil,
            m_canvas_item_set_z_as_relative_to_parent,
        ),
        def(
            "canvas_item_set_draw_index",
            &[("item", Rid), ("index", Int)],
            Nil,
            m_canvas_item_set_draw_index,
        ),
        def(
            "canvas_item_set_visibility_layer",
            &[("item", Rid), ("visibility_layer", Int)],
            Nil,
            m_canvas_item_set_visibility_layer,
        ),
        def(
            "canvas_item_clear",
            &[("item", Rid)],
            Nil,
            m_canvas_item_clear,
        ),
        def(
            "canvas_item_add_set_transform",
            &[("item", Rid), ("transform", Transform2D)],
            Nil,
            m_canvas_item_add_set_transform,
        ),
        with_defaults(
            "canvas_item_add_rect",
            &[
                ("item", Rid),
                ("rect", Rect2),
                ("color", Color),
                ("antialiased", Bool),
            ],
            vec![Variant::Bool(false)],
            Nil,
            m_canvas_item_add_rect,
        ),
        with_defaults(
            "canvas_item_add_line",
            &[
                ("item", Rid),
                ("from", Vector2),
                ("to", Vector2),
                ("color", Color),
                ("width", Float),
                ("antialiased", Bool),
            ],
            vec![Variant::Float(-1.0), Variant::Bool(false)],
            Nil,
            m_canvas_item_add_line,
        ),
        with_defaults(
            "canvas_item_add_texture_rect",
            &[
                ("item", Rid),
                ("rect", Rect2),
                ("texture", Rid),
                ("tile", Bool),
                ("modulate", Color),
                ("transpose", Bool),
            ],
            vec![
                Variant::Bool(false),
                Variant::Color(white()),
                Variant::Bool(false),
            ],
            Nil,
            m_canvas_item_add_texture_rect,
        ),
        with_defaults(
            "canvas_item_add_texture_rect_region",
            &[
                ("item", Rid),
                ("rect", Rect2),
                ("texture", Rid),
                ("src_rect", Rect2),
                ("modulate", Color),
                ("transpose", Bool),
                ("clip_uv", Bool),
            ],
            vec![
                Variant::Color(white()),
                Variant::Bool(false),
                Variant::Bool(true),
            ],
            Nil,
            m_canvas_item_add_texture_rect_region,
        ),
        with_defaults(
            "canvas_item_add_mesh",
            &[
                ("item", Rid),
                ("mesh", Rid),
                ("transform", Transform2D),
                ("modulate", Color),
                ("texture", Rid),
            ],
            vec![
                Variant::Transform2D(bodot_core::math::Transform2D::IDENTITY),
                Variant::Color(white()),
                Variant::Rid(bodot_core::rid::Rid::none()),
            ],
            Nil,
            m_canvas_item_add_mesh,
        ),
        with_defaults(
            "canvas_item_add_polygon",
            &[
                ("item", Rid),
                ("points", PackedVector2Array),
                ("colors", PackedColorArray),
                ("uvs", PackedVector2Array),
                ("texture", Rid),
            ],
            vec![
                Variant::PackedVector2Array(bodot_core::variant::PackedVector2Array(Vec::new())),
                Variant::Rid(bodot_core::rid::Rid::none()),
            ],
            Nil,
            m_canvas_item_add_polygon,
        ),
        with_defaults(
            "viewport_set_size",
            &[
                ("viewport", Rid),
                ("width", Int),
                ("height", Int),
                ("view_count", Int),
            ],
            vec![Variant::Int(1)],
            Nil,
            m_viewport_set_size,
        ),
        def(
            "viewport_set_active",
            &[("viewport", Rid), ("active", Bool)],
            Nil,
            m_viewport_set_active,
        ),
        def(
            "viewport_attach_camera",
            &[("viewport", Rid), ("camera", Rid)],
            Nil,
            m_viewport_attach_camera,
        ),
        def(
            "viewport_set_scenario",
            &[("viewport", Rid), ("scenario", Rid)],
            Nil,
            m_viewport_set_scenario,
        ),
        def(
            "viewport_attach_canvas",
            &[("viewport", Rid), ("canvas", Rid)],
            Nil,
            m_viewport_attach_canvas,
        ),
        def(
            "viewport_remove_canvas",
            &[("viewport", Rid), ("canvas", Rid)],
            Nil,
            m_viewport_remove_canvas,
        ),
        def(
            "viewport_set_canvas_cull_mask",
            &[("viewport", Rid), ("canvas_cull_mask", Int)],
            Nil,
            m_viewport_set_canvas_cull_mask,
        ),
        def(
            "viewport_set_canvas_stacking",
            &[
                ("viewport", Rid),
                ("canvas", Rid),
                ("layer", Int),
                ("sublayer", Int),
            ],
            Nil,
            m_viewport_set_canvas_stacking,
        ),
        def(
            "viewport_set_canvas_transform",
            &[("viewport", Rid), ("canvas", Rid), ("offset", Transform2D)],
            Nil,
            m_viewport_set_canvas_transform,
        ),
        def(
            "viewport_set_global_canvas_transform",
            &[("viewport", Rid), ("transform", Transform2D)],
            Nil,
            m_viewport_set_global_canvas_transform,
        ),
        def(
            "viewport_set_update_mode",
            &[("viewport", Rid), ("update_mode", Int)],
            Nil,
            m_viewport_set_update_mode,
        ),
        def(
            "viewport_set_clear_mode",
            &[("viewport", Rid), ("clear_mode", Int)],
            Nil,
            m_viewport_set_clear_mode,
        ),
        def(
            "viewport_set_parent_viewport",
            &[("viewport", Rid), ("parent_viewport", Rid)],
            Nil,
            m_viewport_set_parent_viewport,
        ),
        def(
            "camera_set_transform",
            &[("camera", Rid), ("transform", Transform3D)],
            Nil,
            m_camera_set_transform,
        ),
        def(
            "camera_set_perspective",
            &[
                ("camera", Rid),
                ("fov", Float),
                ("aspect", Float),
                ("near", Float),
                ("far", Float),
            ],
            Nil,
            m_camera_set_perspective,
        ),
        def(
            "camera_set_orthogonal",
            &[
                ("camera", Rid),
                ("size", Float),
                ("aspect", Float),
                ("near", Float),
                ("far", Float),
            ],
            Nil,
            m_camera_set_orthogonal,
        ),
        def(
            "camera_set_frustum",
            &[
                ("camera", Rid),
                ("size", Float),
                ("offset", Vector2),
                ("near", Float),
                ("far", Float),
            ],
            Nil,
            m_camera_set_frustum,
        ),
        def(
            "camera_set_cull_mask",
            &[("camera", Rid), ("layers", Int)],
            Nil,
            m_camera_set_cull_mask,
        ),
        def(
            "camera_set_environment",
            &[("camera", Rid), ("environment", Rid)],
            Nil,
            m_camera_set_environment,
        ),
        def(
            "instance_set_scenario",
            &[("instance", Rid), ("scenario", Rid)],
            Nil,
            m_instance_set_scenario,
        ),
        def(
            "instance_set_transform",
            &[("instance", Rid), ("transform", Transform3D)],
            Nil,
            m_instance_set_transform,
        ),
        def(
            "instance_set_base",
            &[("instance", Rid), ("base", Rid)],
            Nil,
            m_instance_set_base,
        ),
        def(
            "instance_set_visible",
            &[("instance", Rid), ("visible", Bool)],
            Nil,
            m_instance_set_visible,
        ),
        def(
            "instance_set_layer_mask",
            &[("instance", Rid), ("mask", Int)],
            Nil,
            m_instance_set_layer_mask,
        ),
        def(
            "instance_set_custom_aabb",
            &[("instance", Rid), ("aabb", Aabb)],
            Nil,
            m_instance_set_custom_aabb,
        ),
    ]
}

fn constants() -> &'static [(&'static str, i64)] {
    &[
        ("CANVAS_ITEM_Z_MIN", -4096),
        ("CANVAS_ITEM_Z_MAX", 4096),
        ("VIEWPORT_UPDATE_DISABLED", 0),
        ("VIEWPORT_UPDATE_ONCE", 1),
        ("VIEWPORT_UPDATE_WHEN_VISIBLE", 2),
        ("VIEWPORT_UPDATE_WHEN_PARENT_VISIBLE", 3),
        ("VIEWPORT_UPDATE_ALWAYS", 4),
        ("VIEWPORT_CLEAR_ALWAYS", 0),
        ("VIEWPORT_CLEAR_NEVER", 1),
        ("VIEWPORT_CLEAR_ONLY_NEXT_FRAME", 2),
        ("CANVAS_ITEM_TEXTURE_FILTER_DEFAULT", 0),
        ("CANVAS_ITEM_TEXTURE_FILTER_NEAREST", 1),
        ("CANVAS_ITEM_TEXTURE_FILTER_LINEAR", 2),
        ("CANVAS_ITEM_TEXTURE_FILTER_NEAREST_WITH_MIPMAPS", 3),
        ("CANVAS_ITEM_TEXTURE_FILTER_LINEAR_WITH_MIPMAPS", 4),
        (
            "CANVAS_ITEM_TEXTURE_FILTER_NEAREST_WITH_MIPMAPS_ANISOTROPIC",
            5,
        ),
        (
            "CANVAS_ITEM_TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC",
            6,
        ),
        ("CANVAS_ITEM_TEXTURE_FILTER_MAX", 7),
        ("CANVAS_ITEM_TEXTURE_REPEAT_DEFAULT", 0),
        ("CANVAS_ITEM_TEXTURE_REPEAT_DISABLED", 1),
        ("CANVAS_ITEM_TEXTURE_REPEAT_ENABLED", 2),
        ("CANVAS_ITEM_TEXTURE_REPEAT_MIRROR", 3),
        ("CANVAS_ITEM_TEXTURE_REPEAT_MAX", 4),
        ("NINE_PATCH_STRETCH", 0),
        ("NINE_PATCH_TILE", 1),
        ("NINE_PATCH_TILE_FIT", 2),
        ("PRIMITIVE_POINTS", 0),
        ("PRIMITIVE_LINES", 1),
        ("PRIMITIVE_LINE_STRIP", 2),
        ("PRIMITIVE_TRIANGLES", 3),
        ("PRIMITIVE_TRIANGLE_STRIP", 4),
        ("ARRAY_VERTEX", 0),
        ("ARRAY_NORMAL", 1),
        ("ARRAY_TANGENT", 2),
        ("ARRAY_COLOR", 3),
        ("ARRAY_TEX_UV", 4),
        ("ARRAY_TEX_UV2", 5),
        ("ARRAY_CUSTOM0", 6),
        ("ARRAY_CUSTOM1", 7),
        ("ARRAY_CUSTOM2", 8),
        ("ARRAY_CUSTOM3", 9),
        ("ARRAY_BONES", 10),
        ("ARRAY_WEIGHTS", 11),
        ("ARRAY_INDEX", 12),
        ("ARRAY_MAX", 13),
    ]
}

/// Registers `RenderingServer`. Idempotent and safe from every initializer.
pub fn init_rendering_classes() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        bodot_core::object::init_object_classes();
        bodot_core::io::image::init_image_class();
        let mut builder = ClassInfo::new("RenderingServer", Some("Object"))
            .constructor(|| Box::new(RenderingServerState::default()))
            .property(property(
                "render_loop_enabled",
                VariantType::Bool,
                g_render_loop as GetterFn,
                s_render_loop as SetterFn,
            ));
        for (name, value) in constants() {
            builder = builder.constant(name, *value);
        }
        for method_def in rows() {
            let info = if method_def.defaults.is_empty() {
                method(
                    method_def.name,
                    method_def.args,
                    method_def.ret,
                    method_def.call,
                )
            } else {
                bodot_core::object::method_with_defaults(
                    method_def.name,
                    method_def.args,
                    &method_def.defaults,
                    method_def.ret,
                    method_def.call,
                )
            };
            builder = builder.method(info);
        }
        register_class(builder).unwrap();
        super::device_class::init_rendering_device_class();
        super::rd_classes::init_rd_classes();
    });
}
