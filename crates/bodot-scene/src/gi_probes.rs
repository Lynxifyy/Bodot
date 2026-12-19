//! GI and projection nodes: `Decal`, `ReflectionProbe`, `VoxelGI`, `LightmapGI`
//! and `LightmapGIData`.
//!
//! All five are data holders for the renderer: the property surfaces, defaults
//! and the small amount of bookkeeping (`Decal` textures, `LightmapGIData` user
//! lists) are implemented; baking is a no-op until the Vulkan backend exists.

use crate::node_3d::init_node3d_class;
use crate::visual_instance_3d::init_visual_instance_3d_classes;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{Aabb, Color, Vector3};
use bodot_core::object::{class_db, method, register_class, ClassInfo, Object};
use bodot_core::variant::{Array, Variant, VariantType};

crate::prop_class! {
    DecalState,
    "albedo_mix", Float, Variant::Float(1.0);
    "cull_mask", Int, Variant::Int(1048575);
    "distance_fade_begin", Float, Variant::Float(10.0);
    "distance_fade_enabled", Bool, Variant::Bool(false);
    "distance_fade_length", Float, Variant::Float(1.0);
    "emission_energy", Float, Variant::Float(1.0);
    "lower_fade", Float, Variant::Float(0.3);
    "modulate", Color, Variant::Color(Color::WHITE);
    "normal_fade", Float, Variant::Float(0.0);
    "size", Vector3, Variant::Vector3(Vector3::new(2.0, 2.0, 2.0));
    "texture_albedo", Object, Variant::Nil;
    "texture_emission", Object, Variant::Nil;
    "texture_normal", Object, Variant::Nil;
    "texture_orm", Object, Variant::Nil;
    "upper_fade", Float, Variant::Float(0.3);
}

crate::prop_class! {
    ReflectionProbeState,
    "ambient_color", Color, Variant::Color(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
    "ambient_color_energy", Float, Variant::Float(1.0);
    "ambient_mode", Int, Variant::Int(1);
    "blend_distance", Float, Variant::Float(1.0);
    "box_projection", Bool, Variant::Bool(false);
    "cull_mask", Int, Variant::Int(1048575);
    "enable_shadows", Bool, Variant::Bool(false);
    "intensity", Float, Variant::Float(1.0);
    "interior", Bool, Variant::Bool(false);
    "max_distance", Float, Variant::Float(0.0);
    "mesh_lod_threshold", Float, Variant::Float(1.0);
    "origin_offset", Vector3, Variant::Vector3(Vector3::ZERO);
    "reflection_mask", Int, Variant::Int(1048575);
    "size", Vector3, Variant::Vector3(Vector3::new(20.0, 20.0, 20.0));
    "update_mode", Int, Variant::Int(0);
}

crate::prop_class! {
    VoxelGIState,
    "camera_attributes", Object, Variant::Nil;
    "data", Object, Variant::Nil;
    "size", Vector3, Variant::Vector3(Vector3::new(20.0, 20.0, 20.0));
    "subdiv", Int, Variant::Int(1);
}

crate::prop_class! {
    LightmapGIState,
    "bias", Float, Variant::Float(0.0005);
    "bounce_indirect_energy", Float, Variant::Float(1.0);
    "bounces", Int, Variant::Int(3);
    "camera_attributes", Object, Variant::Nil;
    "denoiser_range", Int, Variant::Int(10);
    "denoiser_strength", Float, Variant::Float(0.1);
    "directional", Bool, Variant::Bool(false);
    "environment_custom_color", Color, Variant::Color(Color::WHITE);
    "environment_custom_energy", Float, Variant::Float(1.0);
    "environment_custom_sky", Object, Variant::Nil;
    "environment_mode", Int, Variant::Int(1);
    "generate_probes_subdiv", Int, Variant::Int(2);
    "interior", Bool, Variant::Bool(false);
    "light_data", Object, Variant::Nil;
    "max_texture_size", Int, Variant::Int(16384);
    "quality", Int, Variant::Int(1);
    "shadowmask_mode", Int, Variant::Int(0);
    "specular_intensity", Float, Variant::Float(1.0);
    "supersampling", Bool, Variant::Bool(false);
    "supersampling_factor", Int, Variant::Int(2);
    "texel_scale", Float, Variant::Float(1.0);
    "use_denoiser", Bool, Variant::Bool(true);
    "use_texture_for_bounces", Bool, Variant::Bool(true);
}

crate::prop_class! {
    LightmapGIDataState,
    "light_texture", Object, Variant::Nil;
    "lightmap_textures", Array, Variant::Array(Array::new());
    "shadowmask_textures", Array, Variant::Array(Array::new());
}

fn arg_object(args: &[Variant], index: usize) -> Option<u64> {
    match args.get(index) {
        Some(Variant::Object(id)) => Some(*id),
        _ => None,
    }
}

fn decal_value(object: &Object, name: &'static str) -> Variant {
    object
        .state::<DecalState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_decal_value(object: &mut Object, name: &'static str, value: Variant) {
    if let Some(state) = object.state_mut::<DecalState>() {
        state.values.insert(name.to_string(), value);
    }
}

/// `Decal.texture_albedo` alias: `set_texture`/`get_texture`.
fn m_set_texture(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let texture = arg_object(args, 1).map(Variant::Object).unwrap_or(Variant::Nil);
    set_decal_value(object, "texture_albedo", texture);
    Ok(Variant::Nil)
}

fn m_get_texture(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(decal_value(object, "texture_albedo"))
}

fn m_bake(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // Baking needs the Vulkan backend; the call is accepted and does nothing.
    let _ = object;
    Ok(Variant::Nil)
}

fn m_debug_bake(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = object;
    Ok(Variant::Nil)
}

fn m_add_user(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = match args.first() {
        Some(Variant::String(path)) => path.to_string(),
        _ => String::new(),
    };
    let aabb = match args.get(1) {
        Some(Variant::Aabb(aabb)) => *aabb,
        _ => Aabb::new(Vector3::ZERO, Vector3::ZERO),
    };
    let lightmap = match args.get(2) {
        Some(Variant::Int(index)) => *index,
        _ => -1,
    };
    let slice = match args.get(3) {
        Some(Variant::Int(index)) => *index,
        _ => -1,
    };
    if let Some(state) = object.state_mut::<LightmapGIDataState>() {
        let mut users = match state.values.get("users").cloned() {
            Some(Variant::Array(users)) => users,
            _ => Array::new(),
        };
        let entry = bodot_core::variant::Dictionary::new();
        entry.insert(
            Variant::String(bodot_core::string::GString::from_utf8("path")),
            Variant::String(bodot_core::string::GString::from_utf8(&path)),
        );
        entry.insert(
            Variant::String(bodot_core::string::GString::from_utf8("uv_scale")),
            Variant::Vector4(bodot_core::math::Vector4::new(
                aabb.size.x, aabb.size.y, aabb.position.x, aabb.position.y,
            )),
        );
        entry.insert(
            Variant::String(bodot_core::string::GString::from_utf8("lightmap")),
            Variant::Int(lightmap),
        );
        entry.insert(
            Variant::String(bodot_core::string::GString::from_utf8("slice")),
            Variant::Int(slice),
        );
        users.push_back(Variant::Dictionary(entry));
        state.values.insert("users".to_string(), Variant::Array(users));
    }
    Ok(Variant::Nil)
}

fn users(object: &Object) -> Array {
    match object
        .state::<LightmapGIDataState>()
        .and_then(|state| state.values.get("users").cloned())
    {
        Some(Variant::Array(users)) => users,
        _ => Array::new(),
    }
}

fn m_clear_users(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<LightmapGIDataState>() {
        state.values.insert("users".to_string(), Variant::Array(Array::new()));
    }
    Ok(Variant::Nil)
}

fn m_get_user_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(users(object).size() as i64))
}

fn m_get_user_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let entry = if index < 0 {
        None
    } else {
        users(object).get(index as usize)
    };
    let path = match entry {
        Some(Variant::Dictionary(dict)) => dict
            .get(&Variant::String(bodot_core::string::GString::from_utf8("path")))
            .unwrap_or(Variant::Nil),
        _ => Variant::Nil,
    };
    Ok(path)
}

fn m_set_uses_spherical_harmonics(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let enabled = args.first().map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = object.state_mut::<LightmapGIDataState>() {
        state
            .values
            .insert("uses_spherical_harmonics".to_string(), Variant::Bool(enabled));
    }
    Ok(Variant::Nil)
}

fn m_is_using_spherical_harmonics(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<LightmapGIDataState>()
            .and_then(|state| state.values.get("uses_spherical_harmonics"))
            .map(|value| value.as_bool())
            .unwrap_or(false),
    ))
}

/// Registers the GI and projection classes.
pub fn init_gi_classes() {
    init_node3d_class();
    init_visual_instance_3d_classes();
    init_resource_classes();
    if class_db().class_exists("Decal") {
        return;
    }
    let info = DecalState::register(ClassInfo::new("Decal", Some("VisualInstance3D")))
        .constructor(|| Box::new(DecalState::default()))
        .method(method(
            "set_texture",
            &[("type", VariantType::Int), ("texture", VariantType::Object)],
            VariantType::Nil,
            m_set_texture,
        ))
        .method(method(
            "get_texture",
            &[("type", VariantType::Int)],
            VariantType::Object,
            m_get_texture,
        ));
    register_class(info).expect("Decal");

    let info = ReflectionProbeState::register(ClassInfo::new("ReflectionProbe", Some("VisualInstance3D")))
        .constructor(|| Box::new(ReflectionProbeState::default()));
    register_class(info).expect("ReflectionProbe");

    let info = VoxelGIState::register(ClassInfo::new("VoxelGI", Some("VisualInstance3D")))
        .constructor(|| Box::new(VoxelGIState::default()))
        .method(method("bake", &[], VariantType::Nil, m_bake))
        .method(method("debug_bake", &[], VariantType::Nil, m_debug_bake));
    register_class(info).expect("VoxelGI");

    let info = LightmapGIState::register(ClassInfo::new("LightmapGI", Some("VisualInstance3D")))
        .constructor(|| Box::new(LightmapGIState::default()));
    register_class(info).expect("LightmapGI");

    let info = LightmapGIDataState::register(ClassInfo::new("LightmapGIData", Some("Resource")))
        .constructor(|| Box::new(LightmapGIDataState::default()))
        .method(method(
            "add_user",
            &[
                ("path", VariantType::String),
                ("uv_scale", VariantType::Aabb),
                ("lightmap", VariantType::Int),
                ("slice", VariantType::Int),
            ],
            VariantType::Nil,
            m_add_user,
        ))
        .method(method("clear_users", &[], VariantType::Nil, m_clear_users))
        .method(method(
            "get_user_count",
            &[],
            VariantType::Int,
            m_get_user_count,
        ))
        .method(method(
            "get_user_path",
            &[("user_idx", VariantType::Int)],
            VariantType::String,
            m_get_user_path,
        ))
        .method(method(
            "set_uses_spherical_harmonics",
            &[("uses_spherical_harmonics", VariantType::Bool)],
            VariantType::Nil,
            m_set_uses_spherical_harmonics,
        ))
        .method(method(
            "is_using_spherical_harmonics",
            &[],
            VariantType::Bool,
            m_is_using_spherical_harmonics,
        ));
    register_class(info).expect("LightmapGIData");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_gi_classes();
        guard
    }

    #[test]
    fn decal_defaults_and_texture_alias() {
        let _guard = setup();
        let node = Object::new("Decal").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("size"), Variant::Vector3(Vector3::new(2.0, 2.0, 2.0)));
        assert_eq!(object.get("albedo_mix"), Variant::Float(1.0));
        assert_eq!(object.get("cull_mask"), Variant::Int(1048575));
        assert_eq!(object.get("upper_fade"), Variant::Float(0.3));
        let texture = Object::new("Resource").unwrap();
        let id = {
            let handle = texture.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        object
            .call("set_texture", &[Variant::Int(0), Variant::Object(id)])
            .unwrap();
        assert_eq!(object.get("texture_albedo"), Variant::Object(id));
        assert_eq!(
            object.call("get_texture", &[Variant::Int(0)]).unwrap(),
            Variant::Object(id)
        );
    }

    #[test]
    fn probe_defaults() {
        let _guard = setup();
        let probe = Object::new("ReflectionProbe").unwrap();
        let object = probe.lock().unwrap();
        assert_eq!(object.get("size"), Variant::Vector3(Vector3::new(20.0, 20.0, 20.0)));
        assert_eq!(object.get("update_mode"), Variant::Int(0));
        assert_eq!(object.get("ambient_mode"), Variant::Int(1));
        drop(object);
        let voxel = Object::new("VoxelGI").unwrap();
        let mut object = voxel.lock().unwrap();
        assert_eq!(object.get("subdiv"), Variant::Int(1));
        object.call("bake", &[]).unwrap();
        drop(object);
        let lightmap = Object::new("LightmapGI").unwrap();
        let object = lightmap.lock().unwrap();
        assert_eq!(object.get("bounces"), Variant::Int(3));
        assert_eq!(object.get("max_texture_size"), Variant::Int(16384));
    }

    #[test]
    fn lightmap_data_users() {
        let _guard = setup();
        let node = Object::new("LightmapGIData").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(
            object.call("get_user_count", &[]).unwrap(),
            Variant::Int(0)
        );
        object
            .call(
                "add_user",
                &[
                    Variant::String(bodot_core::string::GString::from_utf8("res://level.tscn")),
                    Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::new(1.0, 1.0, 1.0))),
                    Variant::Int(0),
                    Variant::Int(0),
                ],
            )
            .unwrap();
        assert_eq!(
            object.call("get_user_count", &[]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            object.call("get_user_path", &[Variant::Int(0)]).unwrap(),
            Variant::String(bodot_core::string::GString::from_utf8("res://level.tscn"))
        );
        object
            .call("set_uses_spherical_harmonics", &[Variant::Bool(true)])
            .unwrap();
        assert_eq!(
            object.call("is_using_spherical_harmonics", &[]).unwrap(),
            Variant::Bool(true)
        );
        object.call("clear_users", &[]).unwrap();
        assert_eq!(
            object.call("get_user_count", &[]).unwrap(),
            Variant::Int(0)
        );
    }
}
