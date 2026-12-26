//! `JSON` singleton (chunked bag-class batch; more classes follow).

use crate::node::init_node_classes;
use bodot_core::object::{class_db, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::string::GString;
use bodot_core::variant::{Variant, VariantType};

crate::prop_class! { BagState, "dummy", Nil, Variant::Nil; }

fn bg(object: &Object, name: &str) -> Variant {
    object.state::<BagState>().and_then(|s| s.values.get(name).cloned()).unwrap_or(Variant::Nil)
}

fn bs(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<BagState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn text(value: &Variant) -> String {
    match value {
        Variant::Nil => String::new(),
        other => other.to_string(),
    }
}

fn arg_str(args: &[Variant], index: usize, default: &str) -> String {
    match args.get(index) {
        Some(Variant::Nil) | None => default.to_string(),
        Some(value) => text(value),
    }
}

fn gs(value: &str) -> Variant {
    Variant::String(GString::from_utf8(value))
}

fn m_parse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "");
    match bodot_core::json::parse(&source) {
        Ok(value) => {
            bs(object, "data", value);
            bs(object, "text", gs(&source));
            bs(object, "error_line", Variant::Int(0));
            bs(object, "error_message", gs(""));
            Ok(Variant::Int(0))
        }
        Err(error) => {
            bs(object, "data", Variant::Nil);
            bs(object, "error_message", gs(&error));
            Ok(Variant::Int(1))
        }
    }
}

fn m_parse_string(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_parse(object, args)?;
    Ok(bg(object, "data"))
}

fn m_stringify(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = args.first().cloned().unwrap_or(Variant::Nil);
    Ok(gs(&bodot_core::json::stringify(
        &value,
        &arg_str(args, 1, ""),
        crate::arg_b(args, 2, true),
        crate::arg_b(args, 3, false),
    )))
}

fn m_to_native(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(bodot_core::json::parse_string(&arg_str(args, 0, "")))
}

fn m_from_native(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&bodot_core::json::stringify(
        &args.first().cloned().unwrap_or(Variant::Nil),
        "",
        true,
        false,
    )))
}

fn m_error_line(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "error_line"))
}

fn m_error_message(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "error_message"))
}

fn m_parsed_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "text"))
}

type Handler = fn(&mut Object, &[Variant]) -> Result<Variant, String>;
type Row = (&'static str, &'static [(&'static str, VariantType)], VariantType, Handler);

const JSON_PROPS: &[&str] = &["data"];

const ENGINE_PROPS: &[&str] = &[
    "max_fps",
    "max_physics_steps_per_frame",
    "physics_jitter_fix",
    "physics_ticks_per_second",
    "print_error_messages",
    "print_to_stdout",
    "time_scale",
];

const TRANSLATION_PROPS: &[&str] = &["pseudolocalization_enabled"];

const JSON_ROWS: &[Row] = &[
    ("parse", &[("json_text", VariantType::String)], VariantType::Int, m_parse),
    ("parse_string", &[("json_string", VariantType::String)], VariantType::Nil, m_parse_string),
    ("stringify", &[("data", VariantType::Nil), ("indent", VariantType::String), ("sort_keys", VariantType::Bool), ("full_precision", VariantType::Bool)], VariantType::String, m_stringify),
    ("to_native", &[("json_text", VariantType::String), ("allow_objects", VariantType::Bool)], VariantType::Nil, m_to_native),
    ("from_native", &[("variant", VariantType::Nil), ("full_objects", VariantType::Bool)], VariantType::String, m_from_native),
    ("get_error_line", &[], VariantType::Int, m_error_line),
    ("get_error_message", &[], VariantType::String, m_error_message),
    ("get_parsed_text", &[], VariantType::String, m_parsed_text),
];

fn reg(name: &str, parent: &str, rows: &[Row]) {
    reg_rows(name, parent, rows);
}

fn bag_default() -> BagState {
    let mut state = BagState::default();
    let keys: &[(&str, Variant)] = &[
        ("data", Variant::Nil),
        ("text", Variant::String(GString::from_utf8(""))),
        ("error_line", Variant::Int(0)),
        ("error_message", Variant::String(GString::from_utf8(""))),
        ("config", Variant::Dictionary(Dictionary::new())),
        ("actions", Variant::Dictionary(Dictionary::new())),
        ("monitors", Variant::Dictionary(Dictionary::new())),
        ("singletons", Variant::Dictionary(Dictionary::new())),
        ("frames_drawn", Variant::Int(0)),
        ("physics_frames", Variant::Int(0)),
        ("process_frames", Variant::Int(0)),
        ("settings", Variant::Dictionary(Dictionary::new())),
        ("changed", Variant::Array(Array::new())),
        ("property_info", Variant::Array(Array::new())),
        ("order", Variant::Dictionary(Dictionary::new())),
        ("flags", Variant::Dictionary(Dictionary::new())),
        ("domains", Variant::Dictionary(Dictionary::new())),
        ("locale", Variant::String(GString::from_utf8("en"))),
        ("translations", Variant::Array(Array::new())),
        ("uids", Variant::Dictionary(Dictionary::new())),
        ("hash_type", Variant::Int(2)),
        ("hash_buffer", Variant::Array(Array::new())),
        ("dir", Variant::String(GString::from_utf8(""))),
        ("dir_list", Variant::Array(Array::new())),
        ("dir_index", Variant::Int(0)),
        ("open_error", Variant::Int(0)),
        ("sync_id", Variant::Int(0)),
        ("tasks", Variant::Dictionary(Dictionary::new())),
        ("group_elements", Variant::Dictionary(Dictionary::new())),
        ("next_task", Variant::Int(0)),
        ("next_group", Variant::Int(0)),
        ("undo", Variant::Array(Array::new())),
        ("redo", Variant::Array(Array::new())),
        ("action", Variant::Dictionary(Dictionary::new())),
        ("committing", Variant::Bool(false)),
        ("version", Variant::Int(0)),
        ("merge_ends", Variant::Bool(false)),
        ("locale_override", Variant::String(GString::from_utf8(""))),
        ("handle", Variant::Int(0)),
        ("path", Variant::String(GString::from_utf8(""))),
        ("error", Variant::Int(0)),
        ("eof", Variant::Bool(false)),
        ("big_endian", Variant::Bool(false)),
    ];
    for (key, value) in keys {
        state.values.insert((*key).to_string(), value.clone());
    }
    state
}

fn reg_rows(name: &str, parent: &str, rows: &[Row]) {
    if class_db().class_exists(name) {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new(name, Some(parent))).constructor(|| Box::new(bag_default()) as Box<dyn std::any::Any + Send + Sync>);
    for (method_name, args, return_type, handler) in rows {
        builder = builder.method(method_with_defaults(
            method_name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("bag class");
}


fn default_for(ty: VariantType) -> Variant {
    match ty {
        VariantType::Bool => Variant::Bool(false),
        VariantType::Int => Variant::Int(0),
        VariantType::Float => Variant::Float(0.0),
        VariantType::String | VariantType::StringName => Variant::String(GString::from_utf8("")),
        VariantType::Array => Variant::Array(Array::new()),
        VariantType::Dictionary => Variant::Dictionary(Dictionary::new()),
        VariantType::PackedStringArray => {
            Variant::PackedStringArray(bodot_core::variant::PackedStringArray::new())
        }
        _ => Variant::Nil,
    }
}

/// Registers a class whose properties are backed by state values with typed defaults.
/// Falls back to the Object parent when the upstream parent is not registered.
fn reg_props_full(
    name: &str,
    parent: &str,
    rows: &[Row],
    props: &[(&'static str, VariantType, bodot_core::object::GetterFn, bodot_core::object::SetterFn)],
    ctor: fn() -> Box<dyn std::any::Any + Send + Sync>,
) {
    if class_db().class_exists(name) {
        return;
    }
    let build = |parent: &str| -> Result<(), bodot_core::error::Error> {
        let mut builder = BagState::register(ClassInfo::new(name, Some(parent))).constructor(ctor);
        for (method_name, args, return_type, handler) in rows {
            builder = builder.method(method_with_defaults(
                method_name,
                args,
                &vec![Variant::Nil; args.len()],
                *return_type,
                *handler,
            ));
        }
        for (property, ty, getter, setter) in props {
            builder.properties.push(bodot_core::object::PropertyDef {
                info: bodot_core::object::PropertyInfo::new(property, *ty),
                getter: Some(*getter),
                setter: Some(*setter),
                default: None,
            });
        }
        register_class(builder)
    };
    if build(parent).is_err() {
        build("Object").expect("bag class");
    }
}

/// Registers a class with metadata-only properties (no accessors yet).
fn reg_props(name: &str, parent: &str, rows: &[Row], props: &[&str]) {
    if class_db().class_exists(name) {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new(name, Some(parent)))
        .constructor(|| {
            let mut state = BagState::default();
            state.values.insert("data".into(), Variant::Nil);
            state.values.insert("text".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("error_line".into(), Variant::Int(0));
            state.values.insert("error_message".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("config".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("actions".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("monitors".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("singletons".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("frames_drawn".into(), Variant::Int(0));
            state.values.insert("physics_frames".into(), Variant::Int(0));
            state.values.insert("process_frames".into(), Variant::Int(0));
            state.values.insert("uids".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("hash_type".into(), Variant::Int(2));
            state.values.insert("hash_buffer".into(), Variant::Array(Array::new()));
            state.values.insert("dir".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("dir_list".into(), Variant::Array(Array::new()));
            state.values.insert("dir_index".into(), Variant::Int(0));
            state.values.insert("open_error".into(), Variant::Int(0));
            state.values.insert("sync_id".into(), Variant::Int(0));
            state.values.insert("tasks".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("group_elements".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("next_task".into(), Variant::Int(0));
            state.values.insert("next_group".into(), Variant::Int(0));
            state.values.insert("undo".into(), Variant::Array(Array::new()));
            state.values.insert("redo".into(), Variant::Array(Array::new()));
            state.values.insert("action".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("committing".into(), Variant::Bool(false));
            state.values.insert("version".into(), Variant::Int(0));
            state.values.insert("merge_ends".into(), Variant::Bool(false));
            state.values.insert("locale_override".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("settings".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("changed".into(), Variant::Array(Array::new()));
            state.values.insert("property_info".into(), Variant::Array(Array::new()));
            state.values.insert("order".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("flags".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("domains".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("locale".into(), Variant::String(GString::from_utf8("en")));
            state.values.insert("translations".into(), Variant::Array(Array::new()));
            Box::new(state)
        });
    for (method_name, args, return_type, handler) in rows {
        builder = builder.method(method_with_defaults(
            method_name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    for property in props {
        builder.properties.push(bodot_core::object::PropertyDef {
            info: bodot_core::object::PropertyInfo::new(property, VariantType::Nil),
            getter: None,
            setter: None,
            default: None,
        });
    }
    register_class(builder).expect("bag class");
}

/// Registers the small engine singletons.
pub fn init_bag_classes() {
    crate::global_scope_class::register();
    crate::string_class::register_string_class();
    crate::string_name_class::register_string_name_class();
    crate::node_path_class::register_node_path_class();
    bodot_core::io::image::init_image_class();
    crate::camera_2d::init_camera_classes();
    crate::light_3d::init_light_3d_classes();
    crate::navigation_server::init_navigation_server_classes();
    crate::containers::init_container_classes();
    crate::sprite_2d::init_texture_classes();
    crate::animation::init_animation_classes();
    crate::animation_player::init_animation_player_classes();
    crate::sprite_3d::init_sprite_3d_classes();
    crate::physics_2d_nodes::init_physics_2d_node_classes();
    crate::surface_tool::init_surface_tool_classes();
    crate::visual_instance_3d::init_visual_instance_3d_classes();
    crate::audio_server::init_audio_server_classes();
    crate::audio::init_audio_classes();
    crate::physics_3d_motion::init_physics_3d_motion_classes();
    crate::tween::init_tween_classes();
    crate::camera_3d::init_camera_3d_classes();
    crate::navigation::init_navigation_classes();
    crate::gi_probes::init_gi_classes();
    crate::primitive_mesh::init_primitive_mesh_classes();
    crate::shape_3d::init_shape_3d_classes();
    crate::particles_3d::init_particles_3d_classes();
    crate::ray_cast_3d::init_ray_cast_classes();
    crate::multimesh::init_multimesh_classes();
    crate::misc_classes::init_misc_classes();
    crate::physics_3d_nodes::init_physics_3d_node_classes();
    crate::environment::init_environment_classes();
    crate::mesh_3d::init_mesh_3d_classes();
    crate::soft_body_3d::init_soft_body_3d_classes();
    crate::shape_2d::init_shape_2d_classes();
    crate::joints_3d::init_joint_3d_classes();
    bodot_servers::init_server_classes();
    text_server_impl::init_text_server_class();
    bodot_servers::physics_2d::init_physics_2d_classes();
    bodot_servers::physics_3d::init_physics_3d_classes();
    crate::curve_3d::init_curve_classes();
    bodot_servers::physics_3d::direct::init_direct_state_classes();
    init_node_classes();
    reg_props("JSON", "RefCounted", JSON_ROWS, JSON_PROPS);
    reg("ConfigFile", "RefCounted", CONFIG_ROWS);
    reg("InputMap", "Object", INPUT_MAP_ROWS);
    reg("Performance", "Object", PERFORMANCE_ROWS);
    reg("ClassDB", "Object", CLASSDB_ROWS);
    reg_props("Engine", "Object", ENGINE_ROWS, ENGINE_PROPS);
    reg("Time", "Object", TIME_ROWS);
    reg_props(
        "ProjectSettings",
        "Object",
        PROJECT_ROWS,
        crate::project_settings_props::PROJECT_SETTING_NAMES,
    );
    reg("ResourceUID", "Object", RESOURCE_UID_ROWS);
    reg("Marshalls", "Object", MARSHALLS_ROWS);
    reg("HashingContext", "RefCounted", HASHING_ROWS);
    reg_dir_access();
    reg_file_access();
    reg("Semaphore", "RefCounted", SEMAPHORE_ROWS);
    reg("Mutex", "RefCounted", MUTEX_ROWS);
    reg("Thread", "RefCounted", THREAD_ROWS);
    reg("WorkerThreadPool", "Object", WTP_ROWS);
    reg("Crypto", "RefCounted", CRYPTO_ROWS);
    reg("UndoRedo", "Object", UNDOREDO_ROWS);
    reg("TranslationDomain", "RefCounted", TRANSLATION_DOMAIN_ROWS);
    reg("ResourceSaver", "Object", RESOURCE_SAVER_ROWS);
    reg("ResourceLoader", "Object", RESOURCE_LOADER_ROWS);
    reg("OS", "Object", OS_ALL_ROWS);
    reg("Geometry2D", "Object", GEOMETRY2D_ROWS);
    reg("Geometry3D", "Object", GEOMETRY3D_ROWS);
    reg("Curve", "Resource", CURVE_ROWS);
    reg("Gradient", "Resource", GRADIENT_ROWS);
    reg("Curve2D", "Resource", CURVE2D_ROWS);
    reg("SceneState", "RefCounted", SCENE_STATE_ROWS);
    scaffold_classes::register_all();
    reg_props("TranslationServer", "Object", TRANSLATION_ROWS, TRANSLATION_PROPS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let json = Object::new("JSON").unwrap();
        let mut json = json.lock().unwrap();
        assert_eq!(json.call("parse", &[gs("{\"a\": 1}")]).unwrap(), Variant::Int(0));
        match json.call("parse_string", &[gs("[1, 2]")]).unwrap() {
            Variant::Array(array) => assert_eq!(array.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(json.call("stringify", &[Variant::Int(7), gs("")]).unwrap(), gs("7"));
        assert_eq!(json.call("parse", &[gs("{bad")]).unwrap(), Variant::Int(1));
        assert_ne!(json.call("get_error_message", &[]).unwrap(), gs(""));
    }
}

// ------------------------------------------------------------- ConfigFile

use bodot_core::variant::{Dictionary, PackedStringArray};

fn dict(object: &Object, name: &str) -> Dictionary {
    match bg(object, name) {
        Variant::Dictionary(d) => d,
        _ => Dictionary::new(),
    }
}

fn store_dict(object: &mut Object, name: &str, d: Dictionary) {
    bs(object, name, Variant::Dictionary(d));
}

fn section_of(object: &Object, section: &str) -> Dictionary {
    match dict(object, "config").get(&gs(section)) {
        Some(Variant::Dictionary(d)) => d,
        _ => Dictionary::new(),
    }
}

fn m_cfg_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let key = arg_str(args, 1, "");
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    let config = dict(object, "config");
    let entries = section_of(object, &section);
    entries.insert(gs(&key), value);
    config.insert(gs(&section), Variant::Dictionary(entries));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let key = arg_str(args, 1, "");
    Ok(section_of(object, &section)
        .get(&gs(&key))
        .unwrap_or_else(|| args.get(2).cloned().unwrap_or(Variant::Nil)))
}

fn m_cfg_has_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "config").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_cfg_has_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    Ok(Variant::Bool(section_of(object, &section).get(&gs(&arg_str(args, 1, ""))).is_some()))
}

fn m_cfg_sections(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "config").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cfg_section_keys(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in section_of(object, &arg_str(args, 0, "")).keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cfg_erase_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let config = dict(object, "config");
    config.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_erase_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let config = dict(object, "config");
    let entries = section_of(object, &section);
    entries.erase(&gs(&arg_str(args, 1, "")));
    config.insert(gs(&section), Variant::Dictionary(entries));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_dict(object, "config", Dictionary::new());
    Ok(Variant::Nil)
}

fn m_cfg_encode(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut out = String::new();
    for section in dict(object, "config").keys() {
        out.push('[');
        out.push_str(&text(&section));
        out.push_str("]\n");
        for key in section_of(object, &text(&section)).keys() {
            let value = section_of(object, &text(&section))
                .get(&key)
                .unwrap_or(Variant::Nil);
            let rendered = match &value {
                Variant::String(s) => {
                    format!("\"{}\"", s.to_string().replace('\\', "\\\\").replace('"', "\\\""))
                }
                other => other.stringify(true),
            };
            out.push_str(&text(&key));
            out.push('=');
            out.push_str(&rendered);
            out.push('\n');
        }
    }
    Ok(gs(&out))
}

fn m_cfg_parse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "");
    let config = Dictionary::new();
    let mut section = String::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            if config.get(&gs(&section)).is_none() {
                config.insert(gs(&section), Variant::Dictionary(Dictionary::new()));
            }
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let entries = match config.get(&gs(&section)) {
                Some(Variant::Dictionary(d)) => d,
                _ => Dictionary::new(),
            };
            let stored = match bodot_core::json::parse_string(value.trim()) {
                Variant::Nil => gs(value.trim()),
                other => other,
            };
            entries.insert(gs(key.trim()), stored);
            config.insert(gs(&section), Variant::Dictionary(entries));
        }
    }
    store_dict(object, "config", config);
    Ok(Variant::Int(0))
}

fn m_cfg_load(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::read_to_string(arg_str(args, 0, "")) {
        Ok(source) => m_cfg_parse(object, &[gs(&source)]),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_cfg_save(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = text(&m_cfg_encode(object, &[])?);
    match std::fs::write(arg_str(args, 0, ""), source) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_cfg_load_encrypted(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_cfg_load(object, &args[..1.min(args.len())])
}

fn m_cfg_save_encrypted(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_cfg_save(object, &args[..1.min(args.len())])
}

const CONFIG_ROWS: &[Row] = &[
    ("set_value", &[("section", VariantType::String), ("key", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_cfg_set),
    ("get_value", &[("section", VariantType::String), ("key", VariantType::String), ("default", VariantType::Nil)], VariantType::Nil, m_cfg_get),
    ("has_section", &[("section", VariantType::String)], VariantType::Bool, m_cfg_has_section),
    ("has_section_key", &[("section", VariantType::String), ("key", VariantType::String)], VariantType::Bool, m_cfg_has_key),
    ("get_sections", &[], VariantType::PackedStringArray, m_cfg_sections),
    ("get_section_keys", &[("section", VariantType::String)], VariantType::PackedStringArray, m_cfg_section_keys),
    ("erase_section", &[("section", VariantType::String)], VariantType::Nil, m_cfg_erase_section),
    ("erase_section_key", &[("section", VariantType::String), ("key", VariantType::String)], VariantType::Nil, m_cfg_erase_key),
    ("clear", &[], VariantType::Nil, m_cfg_clear),
    ("encode_to_text", &[], VariantType::String, m_cfg_encode),
    ("parse", &[("data", VariantType::String)], VariantType::Int, m_cfg_parse),
    ("load", &[("path", VariantType::String)], VariantType::Int, m_cfg_load),
    ("save", &[("path", VariantType::String)], VariantType::Int, m_cfg_save),
    ("load_encrypted", &[("path", VariantType::String), ("key", VariantType::PackedByteArray)], VariantType::Int, m_cfg_load_encrypted),
    ("load_encrypted_pass", &[("path", VariantType::String), ("password", VariantType::String)], VariantType::Int, m_cfg_load_encrypted),
    ("save_encrypted", &[("path", VariantType::String), ("key", VariantType::PackedByteArray)], VariantType::Int, m_cfg_save_encrypted),
    ("save_encrypted_pass", &[("path", VariantType::String), ("password", VariantType::String)], VariantType::Int, m_cfg_save_encrypted),
];

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn config_text_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let config = Object::new("ConfigFile").unwrap();
        {
            let mut config = config.lock().unwrap();
            config
                .call("set_value", &[gs("app"), gs("name"), gs("bodot")])
                .unwrap();
            config
                .call("set_value", &[gs("app"), gs("width"), Variant::Int(800)])
                .unwrap();
            let encoded = text(&config.call("encode_to_text", &[]).unwrap());
            assert!(encoded.contains("[app]"), "{encoded}");
            assert!(encoded.contains("name=\"bodot\""), "{encoded}");
        }
        let other = Object::new("ConfigFile").unwrap();
        {
            let encoded = text(&config.lock().unwrap().call("encode_to_text", &[]).unwrap());
            let mut other = other.lock().unwrap();
            assert_eq!(other.call("parse", &[gs(&encoded)]).unwrap(), Variant::Int(0));
            assert_eq!(
                other.call("get_value", &[gs("app"), gs("name")]).unwrap(),
                gs("bodot")
            );
            assert_eq!(
                other.call("get_value", &[gs("app"), gs("width")]).unwrap(),
                Variant::Int(800)
            );
            assert_eq!(
                other.call("has_section_key", &[gs("app"), gs("width")]).unwrap(),
                Variant::Bool(true)
            );
            other.call("erase_section_key", &[gs("app"), gs("width")]).unwrap();
            assert_eq!(
                other.call("has_section_key", &[gs("app"), gs("width")]).unwrap(),
                Variant::Bool(false)
            );
        }
    }

    #[test]
    fn config_file_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let path = std::env::temp_dir().join("bodot-config-test.cfg");
        let config = Object::new("ConfigFile").unwrap();
        config
            .lock()
            .unwrap()
            .call("set_value", &[gs("net"), gs("port"), Variant::Int(7777)])
            .unwrap();
        let saved = config
            .lock()
            .unwrap()
            .call("save", &[gs(&path.to_string_lossy())])
            .unwrap();
        assert_eq!(saved, Variant::Int(0));
        let other = Object::new("ConfigFile").unwrap();
        let loaded = other
            .lock()
            .unwrap()
            .call("load", &[gs(&path.to_string_lossy())])
            .unwrap();
        assert_eq!(loaded, Variant::Int(0));
        assert_eq!(
            other
                .lock()
                .unwrap()
                .call("get_value", &[gs("net"), gs("port")])
                .unwrap(),
            Variant::Int(7777)
        );
        let _ = std::fs::remove_file(path);
    }
}

// ---------------------------------------------------------------- InputMap

use bodot_core::variant::Array;

fn action_of(object: &Object, action: &str) -> Dictionary {
    match dict(object, "actions").get(&gs(action)) {
        Some(Variant::Dictionary(d)) => d,
        _ => Dictionary::new(),
    }
}

fn store_action(object: &mut Object, action: &str, entry: Dictionary) {
    let actions = dict(object, "actions");
    actions.insert(gs(action), Variant::Dictionary(entry));
    store_dict(object, "actions", actions);
}

fn events_of(entry: &Dictionary) -> Array {
    match entry.get(&gs("events")) {
        Some(Variant::Array(a)) => a,
        _ => Array::new(),
    }
}

fn m_im_add_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let entry = Dictionary::new();
    entry.insert(gs("deadzone"), Variant::Float(crate::arg_f(args, 1, 0.5)));
    entry.insert(gs("events"), Variant::Array(Array::new()));
    entry.insert(gs("description"), gs(""));
    store_action(object, &arg_str(args, 0, ""), entry);
    Ok(Variant::Nil)
}

fn m_im_erase_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let actions = dict(object, "actions");
    actions.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "actions", actions);
    Ok(Variant::Nil)
}

fn m_im_has_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "actions").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_im_actions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "actions").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_im_add_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    let events = events_of(&entry);
    events.push_back(args.get(1).cloned().unwrap_or(Variant::Nil));
    entry.insert(gs("events"), Variant::Array(events));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_erase_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let wanted = text(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let entry = action_of(object, &action);
    let events = events_of(&entry);
    let kept = Array::new();
    for index in 0..events.size() {
        if let Some(item) = events.get(index) {
            if text(&item) != wanted {
                kept.push_back(item);
            }
        }
    }
    entry.insert(gs("events"), Variant::Array(kept));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_erase_events(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    entry.insert(gs("events"), Variant::Array(Array::new()));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_get_deadzone(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(action_of(object, &arg_str(args, 0, ""))
        .get(&gs("deadzone"))
        .unwrap_or(Variant::Float(0.5)))
}

fn m_im_set_deadzone(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    entry.insert(gs("deadzone"), Variant::Float(crate::arg_f(args, 1, 0.5)));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_get_events(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(events_of(&action_of(object, &arg_str(args, 0, "")))))
}

fn m_im_has_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let events = events_of(&action_of(object, &arg_str(args, 0, "")));
    let wanted = text(&args.get(1).cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..events.size()).any(|i| events.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_im_event_is_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let events = events_of(&action_of(object, &arg_str(args, 1, "")));
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..events.size()).any(|i| events.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_im_description(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(action_of(object, &arg_str(args, 0, ""))
        .get(&gs("description"))
        .unwrap_or_else(|| gs("")))
}

fn m_im_load(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

// ------------------------------------------------------------ Performance

fn m_perf_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let monitors = dict(object, "monitors");
    monitors.insert(gs(&arg_str(args, 0, "")), args.get(1).cloned().unwrap_or(Variant::Nil));
    store_dict(object, "monitors", monitors);
    Ok(Variant::Nil)
}

fn m_perf_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let monitors = dict(object, "monitors");
    monitors.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "monitors", monitors);
    Ok(Variant::Nil)
}

fn m_perf_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "monitors").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_perf_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(dict(object, "monitors").get(&gs(&arg_str(args, 0, ""))).unwrap_or(Variant::Nil))
}

fn m_perf_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "monitors").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_perf_types(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let types = Array::new();
    for _ in dict(object, "monitors").keys() {
        types.push_back(Variant::Int(0));
    }
    Ok(Variant::Array(types))
}

fn m_perf_monitor(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_perf_modified(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

const INPUT_MAP_ROWS: &[Row] = &[
    ("add_action", &[("action", VariantType::StringName), ("deadzone", VariantType::Float)], VariantType::Nil, m_im_add_action),
    ("erase_action", &[("action", VariantType::StringName)], VariantType::Nil, m_im_erase_action),
    ("has_action", &[("action", VariantType::StringName)], VariantType::Bool, m_im_has_action),
    ("get_actions", &[], VariantType::PackedStringArray, m_im_actions),
    ("action_add_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Nil, m_im_add_event),
    ("action_erase_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Nil, m_im_erase_event),
    ("action_erase_events", &[("action", VariantType::StringName)], VariantType::Nil, m_im_erase_events),
    ("action_get_deadzone", &[("action", VariantType::StringName)], VariantType::Float, m_im_get_deadzone),
    ("action_set_deadzone", &[("action", VariantType::StringName), ("deadzone", VariantType::Float)], VariantType::Nil, m_im_set_deadzone),
    ("action_get_events", &[("action", VariantType::StringName)], VariantType::Array, m_im_get_events),
    ("action_has_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Bool, m_im_has_event),
    ("event_is_action", &[("event", VariantType::Object), ("action", VariantType::StringName), ("exact_match", VariantType::Bool)], VariantType::Bool, m_im_event_is_action),
    ("get_action_description", &[("action", VariantType::StringName)], VariantType::String, m_im_description),
    ("load_from_project_settings", &[], VariantType::Nil, m_im_load),
];

const PERFORMANCE_ROWS: &[Row] = &[
    ("add_custom_monitor", &[("id", VariantType::StringName), ("callable", VariantType::Callable), ("arguments", VariantType::Array)], VariantType::Nil, m_perf_add),
    ("remove_custom_monitor", &[("id", VariantType::StringName)], VariantType::Nil, m_perf_remove),
    ("has_custom_monitor", &[("id", VariantType::StringName)], VariantType::Bool, m_perf_has),
    ("get_custom_monitor", &[("id", VariantType::StringName)], VariantType::Nil, m_perf_get),
    ("get_custom_monitor_names", &[], VariantType::PackedStringArray, m_perf_names),
    ("get_custom_monitor_types", &[], VariantType::Array, m_perf_types),
    ("get_monitor", &[("monitor", VariantType::Int)], VariantType::Float, m_perf_monitor),
    ("get_monitor_modification_time", &[], VariantType::Int, m_perf_modified),
];

#[cfg(test)]
mod singleton_tests {
    use super::*;

    #[test]
    fn input_map_actions() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let map = Object::new("InputMap").unwrap();
        let mut map = map.lock().unwrap();
        map.call("add_action", &[gs("jump"), Variant::Float(0.25)]).unwrap();
        assert_eq!(map.call("has_action", &[gs("jump")]).unwrap(), Variant::Bool(true));
        assert_eq!(
            map.call("action_get_deadzone", &[gs("jump")]).unwrap(),
            Variant::Float(0.25)
        );
        map.call("action_add_event", &[gs("jump"), Variant::Int(1)]).unwrap();
        assert_eq!(
            map.call("action_has_event", &[gs("jump"), Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
        map.call("action_erase_event", &[gs("jump"), Variant::Int(1)]).unwrap();
        assert_eq!(
            map.call("action_has_event", &[gs("jump"), Variant::Int(1)]).unwrap(),
            Variant::Bool(false)
        );
        match map.call("get_actions", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        map.call("erase_action", &[gs("jump")]).unwrap();
        assert_eq!(map.call("has_action", &[gs("jump")]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn performance_monitors() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let perf = Object::new("Performance").unwrap();
        let mut perf = perf.lock().unwrap();
        perf.call("add_custom_monitor", &[gs("fps")]).unwrap();
        assert_eq!(
            perf.call("has_custom_monitor", &[gs("fps")]).unwrap(),
            Variant::Bool(true)
        );
        match perf.call("get_custom_monitor_names", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        perf.call("remove_custom_monitor", &[gs("fps")]).unwrap();
        assert_eq!(
            perf.call("has_custom_monitor", &[gs("fps")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// ----------------------------------------------------------------- ClassDB

fn class_names() -> Vec<String> {
    let mut names: Vec<String> = class_db()
        .class_names()
        .into_iter()
        .map(|name| name.to_string())
        .collect();
    names.sort();
    names
}

fn property_info(name: &str, type_: VariantType) -> Variant {
    let entry = Dictionary::new();
    entry.insert(gs("name"), gs(name));
    entry.insert(gs("type"), Variant::Int(type_ as i64));
    entry.insert(gs("class_name"), gs(""));
    entry.insert(gs("hint"), Variant::Int(0));
    entry.insert(gs("hint_string"), gs(""));
    entry.insert(gs("usage"), Variant::Int(6));
    Variant::Dictionary(entry)
}

fn m_cdb_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(class_db().class_exists(&arg_str(args, 0, ""))))
}

fn m_cdb_list(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for name in class_names() {
        names.push_back(GString::from_utf8(&name));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_parent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match class_db().get_parent_class(&arg_str(args, 0, "")) {
        Some(parent) => gs(&parent.to_string()),
        None => gs(""),
    })
}

fn m_cdb_is_parent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(class_db().is_parent_class(
        &arg_str(args, 0, ""),
        &arg_str(args, 1, ""),
    )))
}

fn m_cdb_can_instantiate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        class_db()
            .get_class(&arg_str(args, 0, ""))
            .map(|info| info.is_instantiable)
            .unwrap_or(false),
    ))
}

fn m_cdb_instantiate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match Object::new(&arg_str(args, 0, "")) {
        Some(handle) => Ok(Variant::Object(
            handle.lock().unwrap_or_else(|e| e.into_inner()).get_instance_id().get_id(),
        )),
        None => Ok(Variant::Nil),
    }
}

fn m_cdb_true(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(true))
}

fn m_cdb_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_cdb_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_cdb_methods(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for method in &info.methods {
            let entry = Dictionary::new();
            entry.insert(gs("name"), gs(&method.name.to_string()));
            entry.insert(gs("flags"), Variant::Int(1));
            entry.insert(gs("id"), Variant::Int(0));
            let method_args = Array::new();
            for arg in &method.args {
                method_args.push_back(property_info(&arg.name.to_string(), arg.type_));
            }
            entry.insert(gs("args"), Variant::Array(method_args));
            let defaults = Array::new();
            for value in &method.defaults {
                defaults.push_back(value.clone());
            }
            entry.insert(gs("default_args"), Variant::Array(defaults));
            entry.insert(
                gs("return"),
                property_info("", method.return_info.type_),
            );
            list.push_back(Variant::Dictionary(entry));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_properties(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for property in &info.properties {
            list.push_back(property_info(&property.info.name.to_string(), property.info.type_));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_signals(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for signal in &info.signals {
            let entry = Dictionary::new();
            entry.insert(gs("name"), gs(&signal.name.to_string()));
            let signal_args = Array::new();
            for arg in &signal.args {
                signal_args.push_back(property_info(&arg.name.to_string(), arg.type_));
            }
            entry.insert(gs("args"), Variant::Array(signal_args));
            list.push_back(Variant::Dictionary(entry));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_has_method(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let method = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.methods.iter().any(|m| m.name.to_string() == method))
            .unwrap_or(false),
    ))
}

fn m_cdb_has_signal(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let signal = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.signals.iter().any(|s| s.name.to_string() == signal))
            .unwrap_or(false),
    ))
}

fn m_cdb_has_constant(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let constant = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.constants.iter().any(|(name, _)| name.to_string() == constant))
            .unwrap_or(false),
    ))
}

fn m_cdb_constant(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let constant = arg_str(args, 1, "");
    Ok(class_db()
        .get_class(&class)
        .and_then(|info| {
            info.constants
                .iter()
                .find(|(name, _)| name.to_string() == constant)
                .map(|(_, value)| Variant::Int(*value))
        })
        .unwrap_or(Variant::Int(0)))
}

fn m_cdb_constants(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for (name, _) in &info.constants {
            names.push_back(GString::from_utf8(&name.to_string()));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_argument_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let method = arg_str(args, 1, "");
    Ok(Variant::Int(
        class_db()
            .get_class(&class)
            .and_then(|info| info.methods.iter().find(|m| m.name.to_string() == method).map(|m| m.args.len() as i64))
            .unwrap_or(0),
    ))
}

fn m_cdb_inheriters(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let base = arg_str(args, 0, "");
    let mut names = PackedStringArray::new();
    for name in class_names() {
        if name != base && class_db().is_parent_class(&name, &base) {
            names.push_back(GString::from_utf8(&name));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_cdb_empty(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(""))
}

fn m_cdb_empty_names(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(PackedStringArray::new()))
}

const CLASSDB_ROWS: &[Row] = &[
    ("can_instantiate", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_can_instantiate),
    ("class_call_static", &[("class", VariantType::StringName), ("method", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_exists", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_exists),
    ("class_get_api_type", &[("class", VariantType::StringName)], VariantType::Int, m_cdb_zero),
    ("class_get_enum_constants", &[("class", VariantType::StringName), ("enum", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_empty_names),
    ("class_get_enum_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_empty_names),
    ("class_get_integer_constant", &[("class", VariantType::StringName), ("name", VariantType::StringName)], VariantType::Int, m_cdb_constant),
    ("class_get_integer_constant_enum", &[("class", VariantType::StringName), ("name", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::StringName, m_cdb_empty),
    ("class_get_integer_constant_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_constants),
    ("class_get_method_argument_count", &[("class", VariantType::StringName), ("method", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Int, m_cdb_argument_count),
    ("class_get_method_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_methods),
    ("class_get_property", &[("object", VariantType::Object), ("property", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_property_default_value", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_property_getter", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::StringName, m_cdb_empty),
    ("class_get_property_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_properties),
    ("class_get_property_setter", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::StringName, m_cdb_empty),
    ("class_get_signal", &[("class", VariantType::StringName), ("signal", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_signal_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_signals),
    ("class_has_enum", &[("class", VariantType::StringName), ("name", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_false),
    ("class_has_integer_constant", &[("class", VariantType::StringName), ("name", VariantType::StringName)], VariantType::Bool, m_cdb_has_constant),
    ("class_has_method", &[("class", VariantType::StringName), ("method", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_has_method),
    ("class_has_signal", &[("class", VariantType::StringName), ("signal", VariantType::StringName)], VariantType::Bool, m_cdb_has_signal),
    ("class_set_property", &[("object", VariantType::Object), ("property", VariantType::StringName), ("value", VariantType::Nil)], VariantType::Nil, m_cdb_nil),
    ("get_class_list", &[], VariantType::PackedStringArray, m_cdb_list),
    ("get_inheriters_from_class", &[("class", VariantType::StringName)], VariantType::PackedStringArray, m_cdb_inheriters),
    ("get_parent_class", &[("class", VariantType::StringName)], VariantType::StringName, m_cdb_parent),
    ("instantiate", &[("class", VariantType::StringName)], VariantType::Object, m_cdb_instantiate),
    ("is_class_enabled", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_true),
    ("is_class_enum_bitfield", &[("class", VariantType::StringName), ("enum", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_false),
    ("is_class_exposed", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_true),
    ("is_parent_class", &[("class", VariantType::StringName), ("inherits", VariantType::StringName)], VariantType::Bool, m_cdb_is_parent),
];

#[cfg(test)]
mod classdb_tests {
    use super::*;

    #[test]
    fn class_db_introspection() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let db = Object::new("ClassDB").unwrap();
        let mut db = db.lock().unwrap();
        assert_eq!(
            db.call("class_exists", &[gs("Node")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            db.call("get_parent_class", &[gs("Node2D")]).unwrap(),
            gs("CanvasItem")
        );
        assert_eq!(
            db.call("is_parent_class", &[gs("Node2D"), gs("Node")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            db.call("class_has_method", &[gs("Node"), gs("get_name")]).unwrap(),
            Variant::Bool(true)
        );
        match db.call("get_class_list", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert!(names.size() > 10),
            other => panic!("unexpected {other:?}"),
        }
        match db.call("class_get_method_list", &[gs("Node")]).unwrap() {
            Variant::Array(methods) => assert!(methods.size() > 0),
            other => panic!("unexpected {other:?}"),
        }
        match db.call("instantiate", &[gs("Node2D")]).unwrap() {
            Variant::Object(id) => assert_ne!(id, 0),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// ------------------------------------------------------------------ Engine

fn m_eng_version_info(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let info = Dictionary::new();
    info.insert(gs("major"), Variant::Int(4));
    info.insert(gs("minor"), Variant::Int(8));
    info.insert(gs("patch"), Variant::Int(0));
    info.insert(gs("hex"), Variant::Int(0x04_08_00));
    info.insert(gs("status"), gs("stable"));
    info.insert(gs("build"), gs(""));
    info.insert(gs("hash"), gs("6b1d9928"));
    info.insert(gs("timestamp"), Variant::Int(0));
    info.insert(gs("string"), gs("4.8.stable.bodot"));
    Ok(Variant::Dictionary(info))
}

fn m_eng_architecture(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(std::env::consts::ARCH))
}

fn m_eng_empty_dict(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(Dictionary::new()))
}

fn m_eng_license(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(
        "Bodot is a clean-room Rust rewrite of Godot Engine 4.8-stable (MIT). \
         Godot Engine is Copyright (c) 2014-present Godot Engine contributors; \
         Copyright (c) 2007-2014 Juan Linietsky, Ariel Manzur.",
    ))
}

fn m_eng_counter(object: &mut Object, _args: &[Variant], name: &'static str) -> Result<Variant, String> {
    Ok(bg(object, name))
}

fn m_eng_fps(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_eng_zero_float(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_eng_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_eng_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_eng_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_eng_register_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let singletons = dict(object, "singletons");
    singletons.insert(gs(&name), value);
    store_dict(object, "singletons", singletons);
    Ok(Variant::Nil)
}

fn m_eng_unregister_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let singletons = dict(object, "singletons");
    singletons.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "singletons", singletons);
    Ok(Variant::Nil)
}

fn m_eng_has_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    Ok(Variant::Bool(
        dict(object, "singletons").get(&gs(&name)).is_some()
            || crate::singletons::is_implemented(&name),
    ))
}

fn m_eng_get_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    if let Some(value) = dict(object, "singletons").get(&gs(&name)) {
        return Ok(value);
    }
    if crate::singletons::is_known(&name) {
        return crate::singletons::get(&name);
    }
    Ok(Variant::Nil)
}

fn m_eng_singleton_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for name in crate::singletons::IMPLEMENTED {
        names.push_back(GString::from_utf8(name));
    }
    for key in dict(object, "singletons").keys() {
        let name = GString::from_utf8(&text(&key));
        if !names.as_slice().iter().any(|known| *known == name) {
            names.push_back(name);
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_eng_empty_array(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_eng_frames_drawn(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "frames_drawn")
}

fn m_eng_physics_frames(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "physics_frames")
}

fn m_eng_process_frames(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "process_frames")
}

const ENGINE_ROWS: &[Row] = &[
    ("capture_script_backtraces", &[("enabled", VariantType::Bool)], VariantType::Nil, m_eng_nil),
    ("get_architecture_name", &[], VariantType::String, m_eng_architecture),
    ("get_author_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_copyright_info", &[], VariantType::Array, m_eng_empty_array),
    ("get_donor_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_frames_drawn", &[], VariantType::Int, m_eng_frames_drawn),
    ("get_frames_per_second", &[], VariantType::Float, m_eng_fps),
    ("get_license_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_license_text", &[], VariantType::String, m_eng_license),
    ("get_main_loop", &[], VariantType::Object, m_eng_nil),
    ("get_physics_frames", &[], VariantType::Int, m_eng_physics_frames),
    ("get_physics_interpolation_fraction", &[], VariantType::Float, m_eng_zero_float),
    ("get_process_frames", &[], VariantType::Int, m_eng_process_frames),
    ("get_script_language", &[("index", VariantType::Int)], VariantType::Object, m_eng_nil),
    ("get_script_language_count", &[], VariantType::Int, m_eng_zero),
    ("get_singleton", &[("name", VariantType::StringName)], VariantType::Object, m_eng_get_singleton),
    ("get_singleton_list", &[], VariantType::PackedStringArray, m_eng_singleton_list),
    ("get_version_info", &[], VariantType::Dictionary, m_eng_version_info),
    ("get_write_movie_path", &[], VariantType::String, m_cdb_empty),
    ("has_singleton", &[("name", VariantType::StringName)], VariantType::Bool, m_eng_has_singleton),
    ("is_editor_hint", &[], VariantType::Bool, m_eng_false),
    ("is_embedded_in_editor", &[], VariantType::Bool, m_eng_false),
    ("is_in_physics_frame", &[], VariantType::Bool, m_eng_false),
    ("register_script_language", &[("language", VariantType::Object)], VariantType::Nil, m_eng_nil),
    ("register_singleton", &[("name", VariantType::StringName), ("instance", VariantType::Object)], VariantType::Nil, m_eng_register_singleton),
    ("unregister_script_language", &[("language", VariantType::Object)], VariantType::Nil, m_eng_nil),
    ("unregister_singleton", &[("name", VariantType::StringName)], VariantType::Nil, m_eng_unregister_singleton),
];

#[cfg(test)]
mod engine_tests {
    use super::*;

    #[test]
    fn engine_singletons_and_version() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let engine = Object::new("Engine").unwrap();
        let mut engine = engine.lock().unwrap();
        match engine.call("get_version_info", &[]).unwrap() {
            Variant::Dictionary(info) => {
                assert_eq!(info.get(&gs("major")), Some(Variant::Int(4)));
                assert_eq!(info.get(&gs("minor")), Some(Variant::Int(8)));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_ne!(engine.call("get_architecture_name", &[]).unwrap(), gs(""));
        assert_eq!(engine.call("is_editor_hint", &[]).unwrap(), Variant::Bool(false));
        assert_eq!(
            engine.call("has_singleton", &[gs("Engine")]).unwrap(),
            Variant::Bool(true)
        );
        engine
            .call("register_singleton", &[gs("TestSingleton"), Variant::Int(7)])
            .unwrap();
        assert_eq!(
            engine.call("has_singleton", &[gs("TestSingleton")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            engine.call("get_singleton", &[gs("TestSingleton")]).unwrap(),
            Variant::Int(7)
        );
        match engine.call("get_singleton_list", &[]).unwrap() {
            Variant::PackedStringArray(names) => {
                let names: Vec<String> = names.as_slice().iter().map(|n| n.to_string()).collect();
                assert!(names.iter().any(|name| name == "TestSingleton"));
                assert!(names.iter().any(|name| name == "Engine"));
            }
            other => panic!("unexpected {other:?}"),
        }
        engine
            .call("unregister_singleton", &[gs("TestSingleton")])
            .unwrap();
        assert_eq!(
            engine.call("has_singleton", &[gs("TestSingleton")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// -------------------------------------------------------------------- Time

fn now_unix() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parts(unix: f64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let seconds = unix.floor() as i64;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let weekday = (days + 4).rem_euclid(7);
    (year, month, day, weekday, rest / 3_600, (rest % 3_600) / 60, rest % 60)
}

fn datetime_dict(unix: f64) -> Dictionary {
    let (year, month, day, weekday, hour, minute, second) = parts(unix);
    let dict = Dictionary::new();
    dict.insert(gs("year"), Variant::Int(year));
    dict.insert(gs("month"), Variant::Int(month));
    dict.insert(gs("day"), Variant::Int(day));
    dict.insert(gs("weekday"), Variant::Int(weekday));
    dict.insert(gs("hour"), Variant::Int(hour));
    dict.insert(gs("minute"), Variant::Int(minute));
    dict.insert(gs("second"), Variant::Int(second));
    dict.insert(gs("dst"), Variant::Bool(false));
    dict
}

fn datetime_text(unix: f64, use_space: bool) -> String {
    let (year, month, day, _, hour, minute, second) = parts(unix);
    format!(
        "{year:04}-{month:02}-{day:02}{}{hour:02}:{minute:02}:{second:02}",
        if use_space { ' ' } else { 'T' }
    )
}

fn date_text(unix: f64) -> String {
    let (year, month, day, ..) = parts(unix);
    format!("{year:04}-{month:02}-{day:02}")
}

fn time_text(unix: f64) -> String {
    let (_, _, _, _, hour, minute, second) = parts(unix);
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn parse_datetime(source: &str) -> Option<f64> {
    let cleaned = source.trim().replace('T', " ");
    let mut date_time = cleaned.split_whitespace();
    let date = date_time.next()?;
    let time = date_time.next().unwrap_or("00:00:00");
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    let minute: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    let second: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    Some(
        (days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second) as f64,
    )
}

fn dict_int(dict: &Dictionary, key: &str) -> i64 {
    match dict.get(&gs(key)) {
        Some(value) => value.as_int(),
        None => 0,
    }
}

fn m_time_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(datetime_dict(now_unix())))
}

fn m_time_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(datetime_dict(crate::arg_f(args, 0, 0.0))))
}

fn m_time_date_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(now_unix());
    dict.erase(&gs("hour"));
    dict.erase(&gs("minute"));
    dict.erase(&gs("second"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_date_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(crate::arg_f(args, 0, 0.0));
    dict.erase(&gs("hour"));
    dict.erase(&gs("minute"));
    dict.erase(&gs("second"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_time_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(now_unix());
    dict.erase(&gs("year"));
    dict.erase(&gs("month"));
    dict.erase(&gs("day"));
    dict.erase(&gs("weekday"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_time_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(crate::arg_f(args, 0, 0.0));
    dict.erase(&gs("year"));
    dict.erase(&gs("month"));
    dict.erase(&gs("day"));
    dict.erase(&gs("weekday"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_datetime_system(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&datetime_text(now_unix(), crate::arg_b(args, 0, false))))
}

fn m_time_datetime_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&datetime_text(
        crate::arg_f(args, 0, 0.0),
        crate::arg_b(args, 1, false),
    )))
}

fn m_time_datetime_from_dict(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let unix = (days_from_civil(
        dict_int(&dict, "year"),
        dict_int(&dict, "month"),
        dict_int(&dict, "day"),
    ) * 86_400
        + dict_int(&dict, "hour") * 3_600
        + dict_int(&dict, "minute") * 60
        + dict_int(&dict, "second")) as f64;
    Ok(gs(&datetime_text(unix, crate::arg_b(args, 1, false))))
}

fn m_time_datetime_from_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match parse_datetime(&arg_str(args, 0, "")) {
        Some(unix) => Ok(Variant::Dictionary(datetime_dict(unix))),
        None => Ok(Variant::Dictionary(Dictionary::new())),
    }
}

fn m_time_date_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&date_text(now_unix())))
}

fn m_time_date_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&date_text(crate::arg_f(args, 0, 0.0))))
}

fn m_time_time_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&time_text(now_unix())))
}

fn m_time_time_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&time_text(crate::arg_f(args, 0, 0.0))))
}

fn m_time_offset_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let minutes = crate::arg_i(args, 0, 0);
    let sign = if minutes < 0 { '-' } else { '+' };
    let total = minutes.abs();
    Ok(gs(&format!("{sign}{:02}:{:02}", total / 60, total % 60)))
}

fn m_time_ticks_msec(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int((now_unix() * 1_000.0) as i64))
}

fn m_time_ticks_usec(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int((now_unix() * 1_000_000.0) as i64))
}

fn m_time_unix_from_dict(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    Ok(Variant::Float(
        (days_from_civil(
            dict_int(&dict, "year"),
            dict_int(&dict, "month"),
            dict_int(&dict, "day"),
        ) * 86_400
            + dict_int(&dict, "hour") * 3_600
            + dict_int(&dict, "minute") * 60
            + dict_int(&dict, "second")) as f64,
    ))
}

fn m_time_unix_from_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        parse_datetime(&arg_str(args, 0, "")).unwrap_or(0.0),
    ))
}

fn m_time_zone(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let zone = Dictionary::new();
    zone.insert(gs("bias"), Variant::Int(0));
    zone.insert(gs("name"), gs("UTC"));
    Ok(Variant::Dictionary(zone))
}

fn m_time_now(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(now_unix()))
}

const TIME_ROWS: &[Row] = &[
    ("get_date_dict_from_system", &[], VariantType::Dictionary, m_time_date_dict_system),
    ("get_date_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_date_dict_unix),
    ("get_date_string_from_system", &[], VariantType::String, m_time_date_system),
    ("get_date_string_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::String, m_time_date_unix),
    ("get_datetime_dict_from_datetime_string", &[("datetime", VariantType::String), ("weekday", VariantType::Bool)], VariantType::Dictionary, m_time_datetime_from_string),
    ("get_datetime_dict_from_system", &[("utc", VariantType::Bool)], VariantType::Dictionary, m_time_dict_system),
    ("get_datetime_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_dict_unix),
    ("get_datetime_string_from_datetime_dict", &[("datetime", VariantType::Dictionary), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_from_dict),
    ("get_datetime_string_from_system", &[("utc", VariantType::Bool), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_system),
    ("get_datetime_string_from_unix_time", &[("unix_time_val", VariantType::Int), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_unix),
    ("get_offset_string_from_offset_minutes", &[("offset_minutes", VariantType::Int)], VariantType::String, m_time_offset_string),
    ("get_ticks_msec", &[], VariantType::Int, m_time_ticks_msec),
    ("get_ticks_usec", &[], VariantType::Int, m_time_ticks_usec),
    ("get_time_dict_from_system", &[("utc", VariantType::Bool)], VariantType::Dictionary, m_time_time_dict_system),
    ("get_time_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_time_dict_unix),
    ("get_time_string_from_system", &[("utc", VariantType::Bool)], VariantType::String, m_time_time_system),
    ("get_time_string_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::String, m_time_time_unix),
    ("get_time_zone_from_system", &[], VariantType::Dictionary, m_time_zone),
    ("get_unix_time_from_datetime_dict", &[("datetime", VariantType::Dictionary)], VariantType::Float, m_time_unix_from_dict),
    ("get_unix_time_from_datetime_string", &[("datetime", VariantType::String)], VariantType::Float, m_time_unix_from_string),
    ("get_unix_time_from_system", &[], VariantType::Float, m_time_now),
];

#[cfg(test)]
mod time_tests {
    use super::*;

    #[test]
    fn time_conversions() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let time = Object::new("Time").unwrap();
        let mut time = time.lock().unwrap();
        assert_eq!(
            time.call("get_datetime_string_from_unix_time", &[Variant::Int(0)])
                .unwrap(),
            gs("1970-01-01T00:00:00")
        );
        assert_eq!(
            time.call("get_unix_time_from_datetime_string", &[gs("1970-01-01T00:00:00")])
                .unwrap(),
            Variant::Float(0.0)
        );
        assert_eq!(
            time.call("get_date_string_from_unix_time", &[Variant::Int(86_400)])
                .unwrap(),
            gs("1970-01-02")
        );
        assert_eq!(
            time.call("get_offset_string_from_offset_minutes", &[Variant::Int(-90)])
                .unwrap(),
            gs("-01:30")
        );
        match time.call("get_datetime_dict_from_unix_time", &[Variant::Int(0)]).unwrap() {
            Variant::Dictionary(dict) => {
                assert_eq!(dict.get(&gs("year")), Some(Variant::Int(1970)));
                assert_eq!(dict.get(&gs("weekday")), Some(Variant::Int(4)));
            }
            other => panic!("unexpected {other:?}"),
        }
        match time.call("get_ticks_msec", &[]).unwrap() {
            Variant::Int(ticks) => assert!(ticks > 0),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// -------------------------------------------------------- ProjectSettings

fn settings(object: &Object) -> Dictionary {
    dict(object, "settings")
}

fn m_ps_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let all = settings(object);
    if all.get(&gs(&name)) != Some(value.clone()) {
        let changed = match bg(object, "changed") {
            Variant::Array(array) => array,
            _ => Array::new(),
        };
        if !(0..changed.size()).any(|i| changed.get(i).map(|v| text(&v)) == Some(name.clone())) {
            changed.push_back(gs(&name));
        }
        bs(object, "changed", Variant::Array(changed));
    }
    all.insert(gs(&name), value);
    store_dict(object, "settings", all);
    Ok(Variant::Nil)
}

fn m_ps_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(settings(object)
        .get(&gs(&arg_str(args, 0, "")))
        .unwrap_or_else(|| args.get(1).cloned().unwrap_or(Variant::Nil)))
}

fn m_ps_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(settings(object).get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_ps_clear(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let all = settings(object);
    all.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "settings", all);
    Ok(Variant::Nil)
}

fn m_ps_changed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    if let Variant::Array(array) = bg(object, "changed") {
        for index in 0..array.size() {
            if let Some(value) = array.get(index) {
                names.push_back(GString::from_utf8(&text(&value)));
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_ps_changed_in_group(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let prefix = arg_str(args, 0, "");
    let mut names = PackedStringArray::new();
    if let Variant::Array(array) = bg(object, "changed") {
        for index in 0..array.size() {
            if let Some(value) = array.get(index) {
                let name = text(&value);
                if name.starts_with(&prefix) {
                    names.push_back(GString::from_utf8(&name));
                }
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_ps_add_info(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let infos = match bg(object, "property_info") {
        Variant::Array(array) => array,
        _ => Array::new(),
    };
    infos.push_back(args.first().cloned().unwrap_or(Variant::Nil));
    bs(object, "property_info", Variant::Array(infos));
    Ok(Variant::Nil)
}

fn m_ps_global_classes(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_ps_order(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match bg(object, "order") {
        Variant::Dictionary(order) => order.get(&gs(&arg_str(args, 0, ""))).unwrap_or(Variant::Int(0)),
        _ => Variant::Int(0),
    })
}

fn m_ps_set_order(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let order = match bg(object, "order") {
        Variant::Dictionary(order) => order,
        _ => Dictionary::new(),
    };
    order.insert(
        gs(&arg_str(args, 0, "")),
        Variant::Int(crate::arg_i(args, 1, 0)),
    );
    bs(object, "order", Variant::Dictionary(order));
    Ok(Variant::Nil)
}

fn m_ps_globalize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    if let Some(rest) = path.strip_prefix("res://") {
        let base = std::env::current_dir().unwrap_or_default();
        return Ok(gs(&base.join(rest).to_string_lossy()));
    }
    Ok(gs(&path))
}

fn m_ps_localize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let base = std::env::current_dir().unwrap_or_default();
    let base = base.to_string_lossy().to_string();
    if let Some(rest) = path.strip_prefix(&base) {
        return Ok(gs(&format!("res://{}", rest.trim_start_matches('/'))));
    }
    Ok(gs(&path))
}

fn m_ps_load_pack(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_ps_save_text(object: &Object) -> String {
    let mut out = String::new();
    for name in settings(object).keys() {
        let value = settings(object).get(&name).unwrap_or(Variant::Nil);
        let rendered = match &value {
            Variant::String(s) => format!("\"{}\"", s),
            other => other.stringify(true),
        };
        out.push_str(&text(&name));
        out.push('=');
        out.push_str(&rendered);
        out.push('\n');
    }
    out
}

fn m_ps_save(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let base = std::env::current_dir().unwrap_or_default();
    match std::fs::write(base.join("project.godot"), m_ps_save_text(object)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_ps_save_custom(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    match std::fs::write(path, m_ps_save_text(object)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_ps_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flags = match bg(object, "flags") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    flags.insert(
        gs(&arg_str(args, 0, "")),
        args.get(1).cloned().unwrap_or(Variant::Bool(true)),
    );
    bs(object, "flags", Variant::Dictionary(flags));
    Ok(Variant::Nil)
}

fn m_ps_initial(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_ps_set(object, args)
}

const PROJECT_ROWS: &[Row] = &[
    ("add_property_info", &[("info", VariantType::Dictionary)], VariantType::Nil, m_ps_add_info),
    ("check_changed_settings_in_group", &[("setting_prefix", VariantType::String)], VariantType::PackedStringArray, m_ps_changed_in_group),
    ("clear", &[("name", VariantType::String)], VariantType::Nil, m_ps_clear),
    ("get_changed_settings", &[], VariantType::PackedStringArray, m_ps_changed),
    ("get_global_class_list", &[], VariantType::Array, m_ps_global_classes),
    ("get_order", &[("name", VariantType::String)], VariantType::Int, m_ps_order),
    ("get_setting", &[("name", VariantType::String), ("default", VariantType::Nil)], VariantType::Nil, m_ps_get),
    ("get_setting_with_override", &[("name", VariantType::StringName)], VariantType::Nil, m_ps_get),
    ("get_setting_with_override_and_custom_features", &[("name", VariantType::StringName), ("features", VariantType::PackedStringArray)], VariantType::Nil, m_ps_get),
    ("globalize_path", &[("path", VariantType::String)], VariantType::String, m_ps_globalize),
    ("has_setting", &[("name", VariantType::String)], VariantType::Bool, m_ps_has),
    ("load_resource_pack", &[("pack", VariantType::String), ("replace_files", VariantType::Bool), ("offset", VariantType::Int)], VariantType::Bool, m_ps_load_pack),
    ("localize_path", &[("path", VariantType::String)], VariantType::String, m_ps_localize),
    ("save", &[], VariantType::Int, m_ps_save),
    ("save_custom", &[("file", VariantType::String)], VariantType::Int, m_ps_save_custom),
    ("set_as_basic", &[("name", VariantType::String), ("basic", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_as_internal", &[("name", VariantType::String), ("internal", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_initial_value", &[("name", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_ps_initial),
    ("set_order", &[("name", VariantType::String), ("position", VariantType::Int)], VariantType::Nil, m_ps_set_order),
    ("set_restart_if_changed", &[("name", VariantType::String), ("restart", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_setting", &[("name", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_ps_set),
];

#[cfg(test)]
mod project_tests {
    use super::*;

    #[test]
    fn project_settings_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let project = Object::new("ProjectSettings").unwrap();
        let mut project = project.lock().unwrap();
        project
            .call("set_setting", &[gs("application/config/name"), gs("Bodot")])
            .unwrap();
        project
            .call("set_setting", &[gs("display/window/size/viewport_width"), Variant::Int(1280)])
            .unwrap();
        assert_eq!(
            project.call("get_setting", &[gs("application/config/name")]).unwrap(),
            gs("Bodot")
        );
        assert_eq!(
            project.call("get_setting", &[gs("missing"), Variant::Int(5)]).unwrap(),
            Variant::Int(5)
        );
        assert_eq!(
            project.call("has_setting", &[gs("application/config/name")]).unwrap(),
            Variant::Bool(true)
        );
        match project.call("get_changed_settings", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        match project
            .call("check_changed_settings_in_group", &[gs("display/")])
            .unwrap()
        {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        let global = text(&project.call("globalize_path", &[gs("res://icon.svg")]).unwrap());
        assert!(global.ends_with("icon.svg"), "{global}");
        assert_eq!(
            project.call("localize_path", &[gs(&global)]).unwrap(),
            gs("res://icon.svg")
        );
        project.call("clear", &[gs("application/config/name")]).unwrap();
        assert_eq!(
            project.call("has_setting", &[gs("application/config/name")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// ------------------------------------------------------- TranslationServer

fn as_object(value: &Variant) -> Option<bodot_core::object::ObjectHandle> {
    match value {
        Variant::Object(id) => {
            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))
        }
        _ => None,
    }
}

fn translation_ids(object: &Object) -> Array {
    match bg(object, "translations") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn store_translations(object: &mut Object, array: Array) {
    bs(object, "translations", Variant::Array(array));
}

fn translation_locale(handle: &bodot_core::object::ObjectHandle) -> String {
    let guard = handle.lock().unwrap_or_else(|e| e.into_inner());
    let locale = guard.get("locale");
    if locale == Variant::Nil {
        String::new()
    } else {
        text(&locale)
    }
}

fn normalize_locale(locale: &str) -> String {
    let normalized = locale.replace('-', "_");
    let mut parts = normalized.split('_');
    let language = parts.next().unwrap_or("").to_lowercase();
    let rest: Vec<String> = parts.map(|part| part.to_uppercase()).collect();
    if rest.is_empty() {
        language
    } else {
        format!("{language}_{}", rest.join("_"))
    }
}

fn m_tr_set_locale(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let locale = normalize_locale(&arg_str(args, 0, "en"));
    bs(object, "locale", gs(&locale));
    Ok(Variant::Nil)
}

fn m_tr_locale(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "locale"))
}

fn m_tr_standardize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&normalize_locale(&arg_str(args, 0, ""))))
}

fn m_tr_compare(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let a = normalize_locale(&arg_str(args, 0, ""));
    let b = normalize_locale(&arg_str(args, 1, ""));
    Ok(Variant::Int(match a.cmp(&b) {
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
    }))
}

fn m_tr_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    ids.push_back(args.first().cloned().unwrap_or(Variant::Nil));
    store_translations(object, ids);
    Ok(Variant::Nil)
}

fn m_tr_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_translations(object, Array::new());
    Ok(Variant::Nil)
}

fn m_tr_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(translation_ids(object)))
}

fn m_tr_loaded_locales(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let mut names = PackedStringArray::new();
    for index in 0..ids.size() {
        if let Some(handle) = ids.get(index).and_then(|value| as_object(&value)) {
            let locale = translation_locale(&handle);
            if !locale.is_empty() {
                names.push_back(GString::from_utf8(&locale));
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..ids.size()).any(|i| ids.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_tr_has_locale(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = normalize_locale(&arg_str(args, 0, ""));
    let ids = translation_ids(object);
    Ok(Variant::Bool((0..ids.size()).any(|i| {
        ids.get(i)
            .and_then(|value| as_object(&value))
            .map(|handle| normalize_locale(&translation_locale(&handle)) == wanted)
            .unwrap_or(false)
    })))
}

fn m_tr_object(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = normalize_locale(&arg_str(args, 0, ""));
    let ids = translation_ids(object);
    for index in 0..ids.size() {
        if let Some(value) = ids.get(index) {
            if let Some(handle) = as_object(&value) {
                if normalize_locale(&translation_locale(&handle)) == wanted {
                    return Ok(value);
                }
            }
        }
    }
    Ok(Variant::Nil)
}

fn m_tr_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    let kept = Array::new();
    for index in 0..ids.size() {
        if let Some(value) = ids.get(index) {
            if text(&value) != wanted {
                kept.push_back(value);
            }
        }
    }
    store_translations(object, kept);
    Ok(Variant::Nil)
}

fn translate_message(object: &Object, message: &str, context: &str) -> String {
    let ids = translation_ids(object);
    for index in 0..ids.size() {
        let Some(handle) = ids.get(index).and_then(|value| as_object(&value)) else {
            continue;
        };
        let mut guard = handle.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.has_method("get_message") {
            continue;
        }
        let args = if context.is_empty() {
            vec![gs(message)]
        } else {
            vec![gs(message), gs(context)]
        };
        if let Ok(Variant::String(translated)) = guard.call("get_message", &args) {
            if !translated.is_empty() {
                return translated.to_string();
            }
        }
    }
    message.to_string()
}

fn m_tr_translate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let message = arg_str(args, 0, "");
    let context = arg_str(args, 1, "");
    Ok(gs(&translate_message(object, &message, &context)))
}

fn m_tr_translate_plural(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let message = arg_str(args, 0, "");
    let plural = arg_str(args, 1, "");
    let count = crate::arg_i(args, 2, 1);
    let context = arg_str(args, 3, "");
    let base = if count == 1 { message } else { plural };
    Ok(gs(&translate_message(object, &base, &context)))
}

fn m_tr_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let domains = match bg(object, "domains") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let name = arg_str(args, 0, "");
    if let Some(existing) = domains.get(&gs(&name)) {
        return Ok(existing);
    }
    let index = domains.size() as i64;
    domains.insert(gs(&name), Variant::Int(index));
    bs(object, "domains", Variant::Dictionary(domains));
    Ok(Variant::Int(index))
}

fn m_tr_has_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(match bg(object, "domains") {
        Variant::Dictionary(dict) => dict.get(&gs(&arg_str(args, 0, ""))).is_some(),
        _ => false,
    }))
}

fn m_tr_remove_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let domains = match bg(object, "domains") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    domains.erase(&gs(&arg_str(args, 0, "")));
    bs(object, "domains", Variant::Dictionary(domains));
    Ok(Variant::Nil)
}

fn m_tr_plural_rules(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(2))
}

fn m_tr_percent(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("%"))
}

fn m_tr_format_number(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let number = crate::arg_f(args, 0, 0.0);
    let decimals = crate::arg_i(args, 1, -1);
    if decimals >= 0 {
        Ok(gs(&format!("{:.*}", decimals as usize, number)))
    } else {
        Ok(gs(&format!("{number}")))
    }
}

fn m_tr_parse_number(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "").replace(',', "");
    Ok(Variant::Float(source.trim().parse().unwrap_or(0.0)))
}

fn m_tr_pseudolocalize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("[!! {} !!]", arg_str(args, 0, ""))))
}

fn m_tr_reload(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_tr_all_codes(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["en", "de", "es", "fr", "ja", "ko", "pt", "ru", "zh", "zh_Hant"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_all_countries(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["US", "GB", "DE", "FR", "ES", "JP", "KR", "BR", "RU", "CN", "TW"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_all_scripts(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["Latn", "Cyrl", "Arab", "Hani", "Hang", "Hira", "Kana", "Grek", "Hebr"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn code_name(code: &str, table: &[(&str, &str)]) -> String {
    table
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(code))
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| code.to_string())
}

fn m_tr_language_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("en", "English"), ("de", "German"), ("es", "Spanish"), ("fr", "French"),
        ("ja", "Japanese"), ("ko", "Korean"), ("pt", "Portuguese"), ("ru", "Russian"),
        ("zh", "Chinese"), ("zh_Hant", "Traditional Chinese"),
    ])))
}

fn m_tr_country_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("US", "United States"), ("GB", "United Kingdom"), ("DE", "Germany"),
        ("FR", "France"), ("ES", "Spain"), ("JP", "Japan"), ("KR", "South Korea"),
        ("BR", "Brazil"), ("RU", "Russia"), ("CN", "China"), ("TW", "Taiwan"),
    ])))
}

fn m_tr_script_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("Latn", "Latin"), ("Cyrl", "Cyrillic"), ("Arab", "Arabic"), ("Hani", "Han"),
        ("Hang", "Hangul"), ("Hira", "Hiragana"), ("Kana", "Katakana"),
        ("Grek", "Greek"), ("Hebr", "Hebrew"),
    ])))
}

fn m_tr_find(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(Dictionary::new()))
}

const TRANSLATION_ROWS: &[Row] = &[
    ("add_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_add),
    ("clear", &[], VariantType::Nil, m_tr_clear),
    ("compare_locales", &[("locale_a", VariantType::String), ("locale_b", VariantType::String)], VariantType::Int, m_tr_compare),
    ("find_translations", &[("path", VariantType::String), ("min_value", VariantType::Float), ("max_value", VariantType::Float)], VariantType::Dictionary, m_tr_find),
    ("format_number", &[("number", VariantType::String), ("decimals", VariantType::Int)], VariantType::String, m_tr_format_number),
    ("get_all_countries", &[], VariantType::PackedStringArray, m_tr_all_countries),
    ("get_all_languages", &[], VariantType::PackedStringArray, m_tr_all_codes),
    ("get_all_scripts", &[], VariantType::PackedStringArray, m_tr_all_scripts),
    ("get_country_name", &[("country", VariantType::String)], VariantType::String, m_tr_country_name),
    ("get_language_name", &[("language", VariantType::String)], VariantType::String, m_tr_language_name),
    ("get_loaded_locales", &[], VariantType::PackedStringArray, m_tr_loaded_locales),
    ("get_locale", &[], VariantType::String, m_tr_locale),
    ("get_locale_name", &[("locale", VariantType::String)], VariantType::String, m_tr_language_name),
    ("get_or_add_domain", &[("domain", VariantType::StringName)], VariantType::Int, m_tr_domain),
    ("get_percent_sign", &[], VariantType::String, m_tr_percent),
    ("get_plural_rules", &[("locale", VariantType::String)], VariantType::Int, m_tr_plural_rules),
    ("get_script_name", &[("script", VariantType::String)], VariantType::String, m_tr_script_name),
    ("get_tool_locale", &[], VariantType::String, m_tr_locale),
    ("get_translation_object", &[("locale", VariantType::String)], VariantType::Object, m_tr_object),
    ("get_translations", &[], VariantType::Array, m_tr_all),
    ("has_domain", &[("domain", VariantType::StringName)], VariantType::Bool, m_tr_has_domain),
    ("has_translation", &[("translation", VariantType::Object), ("locale", VariantType::String)], VariantType::Bool, m_tr_has),
    ("has_translation_for_locale", &[("locale", VariantType::String)], VariantType::Bool, m_tr_has_locale),
    ("parse_number", &[("number", VariantType::String), ("locale", VariantType::String)], VariantType::Float, m_tr_parse_number),
    ("pseudolocalize", &[("message", VariantType::StringName)], VariantType::StringName, m_tr_pseudolocalize),
    ("reload_pseudolocalization", &[], VariantType::Nil, m_tr_reload),
    ("remove_domain", &[("domain", VariantType::StringName)], VariantType::Nil, m_tr_remove_domain),
    ("remove_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_remove),
    ("set_locale", &[("locale", VariantType::String)], VariantType::Nil, m_tr_set_locale),
    ("standardize_locale", &[("locale", VariantType::String), ("add_defaults", VariantType::Bool)], VariantType::String, m_tr_standardize),
    ("translate", &[("message", VariantType::StringName), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate),
    ("translate_plural", &[("message", VariantType::StringName), ("plural_message", VariantType::StringName), ("n", VariantType::Int), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate_plural),
];

#[cfg(test)]
mod translation_tests {
    use super::*;

    #[test]
    fn translation_server_locales() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let server = Object::new("TranslationServer").unwrap();
        let mut server = server.lock().unwrap();
        server.call("set_locale", &[gs("en-us")]).unwrap();
        assert_eq!(server.call("get_locale", &[]).unwrap(), gs("en_US"));
        assert_eq!(
            server.call("standardize_locale", &[gs("pt-br")]).unwrap(),
            gs("pt_BR")
        );
        assert_eq!(
            server.call("compare_locales", &[gs("en_US"), gs("en-us")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("translate", &[gs("Hello")]).unwrap(),
            gs("Hello")
        );
        assert_eq!(
            server.call("translate_plural", &[gs("one"), gs("many"), Variant::Int(3)]).unwrap(),
            gs("many")
        );
        assert_eq!(
            server.call("pseudolocalize", &[gs("Hi")]).unwrap(),
            gs("[!! Hi !!]")
        );
        assert_eq!(
            server.call("format_number", &[Variant::Float(1.5), Variant::Int(2)]).unwrap(),
            gs("1.50")
        );
        assert_eq!(
            server.call("parse_number", &[gs("1,234.5")]).unwrap(),
            Variant::Float(1234.5)
        );
        assert_eq!(
            server.call("get_language_name", &[gs("de")]).unwrap(),
            gs("German")
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("main")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("main")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("extra")]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            server.call("has_domain", &[gs("extra")]).unwrap(),
            Variant::Bool(true)
        );
        server.call("remove_domain", &[gs("extra")]).unwrap();
        assert_eq!(
            server.call("has_domain", &[gs("extra")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// ------------------------------------------------------------- ResourceUID

const UID_ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";

fn base32_encode(value: i64) -> String {
    let mut number = value.max(0) as u64;
    let mut out = Vec::new();
    loop {
        out.push(UID_ALPHABET[(number & 31) as usize]);
        number >>= 5;
        if number == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn base32_decode(text: &str) -> i64 {
    let mut value: i64 = 0;
    for byte in text.bytes() {
        let digit = UID_ALPHABET
            .iter()
            .position(|candidate| *candidate == byte.to_ascii_lowercase());
        match digit {
            Some(digit) => value = value.saturating_mul(32).saturating_add(digit as i64),
            None => return -1,
        }
    }
    value
}

fn uid_map(object: &Object) -> Dictionary {
    match bg(object, "uids") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    }
}

fn store_uids(object: &mut Object, map: Dictionary) {
    bs(object, "uids", Variant::Dictionary(map));
}

fn m_uid_text(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("uid://{}", base32_encode(crate::arg_i(args, 0, 0)))))
}

fn m_uid_from_text(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let text = arg_str(args, 0, "");
    let body = text.strip_prefix("uid://").unwrap_or(&text);
    Ok(Variant::Int(base32_decode(body)))
}

fn m_uid_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(1);
    Ok(Variant::Int(nanos & 0x7fff_ffff_ffff))
}

fn m_uid_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = crate::arg_i(args, 0, 0);
    let path = arg_str(args, 1, "");
    let map = uid_map(object);
    map.insert(Variant::Int(id), gs(&path));
    store_uids(object, map);
    Ok(Variant::Nil)
}

fn m_uid_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let map = uid_map(object);
    map.erase(&Variant::Int(crate::arg_i(args, 0, 0)));
    store_uids(object, map);
    Ok(Variant::Nil)
}

fn m_uid_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        uid_map(object).get(&Variant::Int(crate::arg_i(args, 0, 0))).is_some(),
    ))
}

fn m_uid_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(uid_map(object)
        .get(&Variant::Int(crate::arg_i(args, 0, 0)))
        .unwrap_or_else(|| gs("")))
}

fn m_uid_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_uid_add(object, args)
}

fn m_uid_ensure(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let map = uid_map(object);
    for key in map.keys() {
        if map.get(&key).map(|value| text(&value)) == Some(path.clone()) {
            return Ok(key);
        }
    }
    Ok(Variant::Int(-1))
}

fn m_uid_path_to_uid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let map = uid_map(object);
    for key in map.keys() {
        if map.get(&key).map(|value| text(&value)) == Some(path.clone()) {
            return Ok(key);
        }
    }
    Ok(Variant::Int(-1))
}

fn m_uid_uid_to_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_uid_path(object, args)
}

fn m_uid_create_for_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = m_uid_create(object, &[])?;
    m_uid_add(object, &[id.clone(), args.first().cloned().unwrap_or(Variant::Nil)])?;
    Ok(id)
}

// --------------------------------------------------------------- Marshalls

const B64_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(B64_ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn base64_decode(source: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in source.bytes() {
        let Some(index) = B64_ALPHABET.iter().position(|c| *c == byte) else {
            continue;
        };
        buffer = (buffer << 6) | index as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

fn bytes_of(value: &Variant) -> Vec<u8> {
    match value {
        Variant::PackedByteArray(array) => array.as_slice().to_vec(),
        Variant::String(string) => string.to_string().into_bytes(),
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| array.get(index).map(|value| value.as_int() as u8))
            .collect(),
        _ => Vec::new(),
    }
}

fn packed_bytes(bytes: &[u8]) -> Variant {
    let mut array = bodot_core::variant::PackedByteArray::new();
    for byte in bytes {
        array.push_back(*byte);
    }
    Variant::PackedByteArray(array)
}

fn m_mar_raw_to_b64(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bytes = args.first().map(bytes_of).unwrap_or_default();
    Ok(gs(&base64_encode(&bytes)))
}

fn m_mar_b64_to_raw(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(packed_bytes(&base64_decode(&arg_str(args, 0, ""))))
}

fn m_mar_utf8_to_b64(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&base64_encode(arg_str(args, 0, "").as_bytes())))
}

fn m_mar_b64_to_utf8(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bytes = base64_decode(&arg_str(args, 0, ""));
    Ok(gs(&String::from_utf8_lossy(&bytes)))
}

fn m_mar_variant_to_b64(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = args.first().cloned().unwrap_or(Variant::Nil);
    let source = bodot_core::json::stringify(&value, "", true, true);
    Ok(gs(&base64_encode(source.as_bytes())))
}

fn m_mar_b64_to_variant(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bytes = base64_decode(&arg_str(args, 0, ""));
    Ok(bodot_core::json::parse_string(&String::from_utf8_lossy(&bytes)))
}

// --------------------------------------------------------- HashingContext

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> Vec<u8> {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for index in 0..16 {
            w[index] = u32::from_be_bytes([
                block[index * 4],
                block[index * 4 + 1],
                block[index * 4 + 2],
                block[index * 4 + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let mut a = state;
        for index in 0..64 {
            let s1 = a[4].rotate_right(6) ^ a[4].rotate_right(11) ^ a[4].rotate_right(25);
            let ch = (a[4] & a[5]) ^ (!a[4] & a[6]);
            let temp1 = a[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(w[index]);
            let s0 = a[0].rotate_right(2) ^ a[0].rotate_right(13) ^ a[0].rotate_right(22);
            let maj = (a[0] & a[1]) ^ (a[0] & a[2]) ^ (a[1] & a[2]);
            let temp2 = s0.wrapping_add(maj);
            a[7] = a[6];
            a[6] = a[5];
            a[5] = a[4];
            a[4] = a[3].wrapping_add(temp1);
            a[3] = a[2];
            a[2] = a[1];
            a[1] = a[0];
            a[0] = temp1.wrapping_add(temp2);
        }
        for index in 0..8 {
            state[index] = state[index].wrapping_add(a[index]);
        }
    }
    state.iter().flat_map(|word| word.to_be_bytes()).collect()
}

fn hash_buffer(object: &Object) -> Vec<u8> {
    match bg(object, "hash_buffer") {
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| array.get(index).map(|value| value.as_int() as u8))
            .collect(),
        _ => Vec::new(),
    }
}

fn m_hash_start(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    bs(object, "hash_type", Variant::Int(crate::arg_i(args, 0, 2)));
    bs(object, "hash_buffer", Variant::Array(Array::new()));
    Ok(Variant::Int(0))
}

fn m_hash_update(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut buffer = hash_buffer(object);
    buffer.extend_from_slice(&bytes_of(&args.first().cloned().unwrap_or(Variant::Nil)));
    let array = Array::new();
    for byte in &buffer {
        array.push_back(Variant::Int(*byte as i64));
    }
    bs(object, "hash_buffer", Variant::Array(array));
    Ok(Variant::Int(0))
}

fn m_hash_finish(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let hash_type = match bg(object, "hash_type") {
        Variant::Int(value) => value,
        _ => 2,
    };
    let buffer = hash_buffer(object);
    let digest = match hash_type {
        0 => md5(&buffer),
        2 => sha256(&buffer),
        _ => Vec::new(),
    };
    Ok(packed_bytes(&digest))
}

// --------------------------------------------------------------- DirAccess

fn current_dir(object: &Object) -> String {
    match bg(object, "dir") {
        Variant::String(dir) if !dir.is_empty() => dir.to_string(),
        _ => std::env::current_dir()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default(),
    }
}

fn set_current_dir(object: &mut Object, dir: String) {
    bs(object, "dir", gs(&dir));
}

fn dir_entries(dir: &str) -> Vec<(String, bool)> {
    let mut entries = Vec::new();
    if let Ok(reader) = std::fs::read_dir(dir) {
        for entry in reader.flatten() {
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            entries.push((entry.file_name().to_string_lossy().to_string(), is_dir));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

fn dir_flag(object: &Object, name: &str, default: bool) -> bool {
    match bg(object, name) {
        Variant::Bool(value) => value,
        _ => default,
    }
}

fn visible_entries(object: &Object) -> Vec<(String, bool)> {
    let hidden = dir_flag(object, "include_hidden", false);
    dir_entries(&current_dir(object))
        .into_iter()
        .filter(|(name, _)| hidden || !name.starts_with('.'))
        .collect()
}

fn names_of(dir: &str, want_dir: bool) -> Variant {
    let mut names = PackedStringArray::new();
    for (name, is_dir) in dir_entries(dir) {
        if is_dir == want_dir {
            names.push_back(GString::from_utf8(&name));
        }
    }
    Variant::PackedStringArray(names)
}

fn m_dir_open(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let dir = if path.is_empty() || path == "res://" {
        std::env::current_dir()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        path.strip_prefix("res://")
            .map(|rest| {
                std::env::current_dir()
                    .map(|base| base.join(rest).to_string_lossy().to_string())
                    .unwrap_or_else(|_| rest.to_string())
            })
            .unwrap_or(path)
    };
    let ok = std::path::Path::new(&dir).is_dir();
    set_current_dir(object, dir);
    bs(object, "open_error", Variant::Int(if ok { 0 } else { 7 }));
    Ok(Variant::Int(if ok { 0 } else { 7 }))
}

fn m_dir_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&current_dir(object)))
}

fn m_dir_change(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = arg_str(args, 0, "");
    let base = current_dir(object);
    let joined = if target.starts_with('/') {
        target
    } else {
        std::path::Path::new(&base)
            .join(&target)
            .to_string_lossy()
            .to_string()
    };
    if std::path::Path::new(&joined).is_dir() {
        set_current_dir(object, joined);
        Ok(Variant::Int(0))
    } else {
        Ok(Variant::Int(7))
    }
}

fn m_dir_begin(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut entries = Vec::new();
    if dir_flag(object, "include_navigational", false) {
        entries.push((".".to_string(), true));
        entries.push(("..".to_string(), true));
    }
    entries.extend(visible_entries(object));
    let list = Array::new();
    for (name, is_dir) in entries {
        let entry = Dictionary::new();
        entry.insert(gs("name"), gs(&name));
        entry.insert(gs("is_dir"), Variant::Bool(is_dir));
        list.push_back(Variant::Dictionary(entry));
    }
    bs(object, "dir_list", Variant::Array(list));
    bs(object, "dir_index", Variant::Int(0));
    Ok(Variant::Int(0))
}

fn m_dir_next(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let index = match bg(object, "dir_index") {
        Variant::Int(value) => value,
        _ => 0,
    };
    let list = match bg(object, "dir_list") {
        Variant::Array(array) => array,
        _ => Array::new(),
    };
    if index >= list.size() as i64 {
        return Ok(gs(""));
    }
    bs(object, "dir_index", Variant::Int(index + 1));
    let name = list
        .get(index as usize)
        .and_then(|entry| match entry {
            Variant::Dictionary(entry) => entry.get(&gs("name")),
            _ => None,
        })
        .unwrap_or_else(|| gs(""));
    Ok(name)
}

fn m_dir_current_is_dir(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let index = match bg(object, "dir_index") {
        Variant::Int(value) => value,
        _ => 0,
    };
    let list = match bg(object, "dir_list") {
        Variant::Array(array) => array,
        _ => Array::new(),
    };
    Ok(Variant::Bool(
        list.get((index - 1).max(0) as usize)
            .and_then(|entry| match entry {
                Variant::Dictionary(entry) => entry.get(&gs("is_dir")),
                _ => None,
            })
            .map(|value| value.as_bool())
            .unwrap_or(false),
    ))
}

fn m_dir_end(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    bs(object, "dir_list", Variant::Array(Array::new()));
    bs(object, "dir_index", Variant::Int(0));
    Ok(Variant::Nil)
}

fn m_dir_files(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for (name, is_dir) in visible_entries(object) {
        if !is_dir {
            names.push_back(GString::from_utf8(&name));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_dir_dirs(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for (name, is_dir) in visible_entries(object) {
        if is_dir {
            names.push_back(GString::from_utf8(&name));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_dir_files_at(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(names_of(&arg_str(args, 0, ""), false))
}

fn m_dir_dirs_at(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(names_of(&arg_str(args, 0, ""), true))
}

fn m_dir_open_error(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "open_error"))
}

fn m_dir_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(std::path::Path::new(&arg_str(args, 0, "")).is_dir()))
}

fn m_dir_file_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(std::path::Path::new(&arg_str(args, 0, "")).is_file()))
}

fn resolve_relative(object: &Object, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else {
        std::path::Path::new(&current_dir(object))
            .join(path)
            .to_string_lossy()
            .to_string()
    }
}

fn m_dir_make(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = resolve_relative(object, &arg_str(args, 0, ""));
    match std::fs::create_dir(&path) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_make_absolute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::create_dir(arg_str(args, 0, "")) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_make_recursive(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = resolve_relative(object, &arg_str(args, 0, ""));
    match std::fs::create_dir_all(&path) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_make_recursive_absolute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::create_dir_all(arg_str(args, 0, "")) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = resolve_relative(object, &arg_str(args, 0, ""));
    match std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_remove_absolute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    match std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_rename(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = resolve_relative(object, &arg_str(args, 0, ""));
    let to = resolve_relative(object, &arg_str(args, 1, ""));
    match std::fs::rename(from, to) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_rename_absolute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::rename(arg_str(args, 0, ""), arg_str(args, 1, "")) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_copy(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = resolve_relative(object, &arg_str(args, 0, ""));
    let to = resolve_relative(object, &arg_str(args, 1, ""));
    match std::fs::copy(from, to) {
        Ok(_) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_copy_absolute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::copy(arg_str(args, 0, ""), arg_str(args, 1, "")) {
        Ok(_) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_create_link(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = arg_str(args, 0, "");
    let link = arg_str(args, 1, "");
    match std::os::unix::fs::symlink(&target, &link) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_dir_read_link(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::read_link(arg_str(args, 0, "")) {
        Ok(path) => Ok(gs(&path.to_string_lossy())),
        Err(_) => Ok(gs("")),
    }
}

fn m_dir_is_link(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        std::fs::symlink_metadata(arg_str(args, 0, ""))
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false),
    ))
}

fn m_dir_case_sensitive(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(cfg!(unix)))
}

fn m_dir_equivalent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let a = std::fs::canonicalize(arg_str(args, 0, ""));
    let b = std::fs::canonicalize(arg_str(args, 1, ""));
    Ok(Variant::Bool(matches!((a, b), (Ok(a), Ok(b)) if a == b)))
}

fn m_dir_space_left(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_dir_fs_type(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("ext4"))
}

fn m_dir_drive(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_dir_drive_count(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(1))
}

fn m_dir_drive_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("/"))
}

fn m_dir_drive_label(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(""))
}

fn m_dir_create_temp(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let prefix = arg_str(args, 1, "tmp");
    let extension = arg_str(args, 2, "");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = if extension.is_empty() {
        format!("{prefix}{nanos}")
    } else {
        format!("{prefix}{nanos}.{extension}")
    };
    let path = std::env::temp_dir().join(name);
    match std::fs::write(&path, []) {
        Ok(()) => Ok(gs(&path.to_string_lossy())),
        Err(_) => Ok(gs("")),
    }
}

fn m_dir_is_bundle(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn reg_dir_access() {
    if class_db().class_exists("DirAccess") {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new("DirAccess", Some("RefCounted")))
        .constructor(|| {
            let mut state = BagState::default();
            state.values.insert("dir".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("dir_list".into(), Variant::Array(Array::new()));
            state.values.insert("dir_index".into(), Variant::Int(0));
            state.values.insert("open_error".into(), Variant::Int(0));
            state.values.insert("sync_id".into(), Variant::Int(0));
            state.values.insert("tasks".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("group_elements".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("next_task".into(), Variant::Int(0));
            state.values.insert("next_group".into(), Variant::Int(0));
            state.values.insert("undo".into(), Variant::Array(Array::new()));
            state.values.insert("redo".into(), Variant::Array(Array::new()));
            state.values.insert("action".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("committing".into(), Variant::Bool(false));
            state.values.insert("version".into(), Variant::Int(0));
            state.values.insert("merge_ends".into(), Variant::Bool(false));
            state.values.insert("locale_override".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("include_hidden".into(), Variant::Bool(false));
            state.values.insert("include_navigational".into(), Variant::Bool(false));
            Box::new(state)
        })
        .property(bodot_core::object::property(
            "include_hidden",
            VariantType::Bool,
            |object: &Object| bg(object, "include_hidden"),
            |object: &mut Object, value| bs(object, "include_hidden", value),
        ))
        .property(bodot_core::object::property(
            "include_navigational",
            VariantType::Bool,
            |object: &Object| bg(object, "include_navigational"),
            |object: &mut Object, value| bs(object, "include_navigational", value),
        ));
    for (method_name, args, return_type, handler) in DIRACCESS_ROWS {
        builder = builder.method(method_with_defaults(
            method_name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("DirAccess");
}

const RESOURCE_UID_ROWS: &[Row] = &[
    ("add_id", &[("id", VariantType::Int), ("path", VariantType::String)], VariantType::Nil, m_uid_add),
    ("create_id", &[], VariantType::Int, m_uid_create),
    ("create_id_for_path", &[("path", VariantType::String)], VariantType::Int, m_uid_create_for_path),
    ("ensure_path", &[("path", VariantType::String)], VariantType::Int, m_uid_ensure),
    ("get_id_path", &[("id", VariantType::Int)], VariantType::String, m_uid_path),
    ("has_id", &[("id", VariantType::Int)], VariantType::Bool, m_uid_has),
    ("id_to_text", &[("id", VariantType::Int)], VariantType::String, m_uid_text),
    ("path_to_uid", &[("path", VariantType::String)], VariantType::Int, m_uid_path_to_uid),
    ("remove_id", &[("id", VariantType::Int)], VariantType::Nil, m_uid_remove),
    ("set_id", &[("id", VariantType::Int), ("path", VariantType::String)], VariantType::Nil, m_uid_set),
    ("text_to_id", &[("text_id", VariantType::String)], VariantType::Int, m_uid_from_text),
    ("uid_to_path", &[("id", VariantType::Int)], VariantType::String, m_uid_uid_to_path),
];

const MARSHALLS_ROWS: &[Row] = &[
    ("base64_to_raw", &[("base64_str", VariantType::String)], VariantType::PackedByteArray, m_mar_b64_to_raw),
    ("base64_to_utf8", &[("base64_str", VariantType::String)], VariantType::String, m_mar_b64_to_utf8),
    ("base64_to_variant", &[("base64_str", VariantType::String), ("allow_objects", VariantType::Bool)], VariantType::Nil, m_mar_b64_to_variant),
    ("raw_to_base64", &[("array", VariantType::PackedByteArray)], VariantType::String, m_mar_raw_to_b64),
    ("utf8_to_base64", &[("utf8_str", VariantType::String)], VariantType::String, m_mar_utf8_to_b64),
    ("variant_to_base64", &[("variant", VariantType::Nil), ("full_objects", VariantType::Bool)], VariantType::String, m_mar_variant_to_b64),
];

const HASHING_ROWS: &[Row] = &[
    ("start", &[("type", VariantType::Int)], VariantType::Int, m_hash_start),
    ("update", &[("chunk", VariantType::PackedByteArray)], VariantType::Int, m_hash_update),
    ("finish", &[], VariantType::PackedByteArray, m_hash_finish),
];

const DIRACCESS_ROWS: &[Row] = &[
    ("change_dir", &[("to_dir", VariantType::String)], VariantType::Int, m_dir_change),
    ("copy", &[("from", VariantType::String), ("to", VariantType::String)], VariantType::Int, m_dir_copy),
    ("copy_absolute", &[("from", VariantType::String), ("to", VariantType::String)], VariantType::Int, m_dir_copy_absolute),
    ("create_link", &[("source", VariantType::String), ("target", VariantType::String)], VariantType::Int, m_dir_create_link),
    ("create_temp", &[("mode_flags", VariantType::Int), ("prefix", VariantType::String), ("extension", VariantType::String), ("keep", VariantType::Bool)], VariantType::String, m_dir_create_temp),
    ("current_is_dir", &[], VariantType::Bool, m_dir_current_is_dir),
    ("dir_exists", &[("path", VariantType::String)], VariantType::Bool, m_dir_exists),
    ("dir_exists_absolute", &[("path", VariantType::String)], VariantType::Bool, m_dir_exists),
    ("file_exists", &[("path", VariantType::String)], VariantType::Bool, m_dir_file_exists),
    ("get_current_dir", &[("include_drive", VariantType::Bool)], VariantType::String, m_dir_current),
    ("get_current_drive", &[], VariantType::Int, m_dir_drive),
    ("get_directories", &[], VariantType::PackedStringArray, m_dir_dirs),
    ("get_directories_at", &[("path", VariantType::String)], VariantType::PackedStringArray, m_dir_dirs_at),
    ("get_drive_count", &[], VariantType::Int, m_dir_drive_count),
    ("get_drive_label", &[("idx", VariantType::Int)], VariantType::String, m_dir_drive_label),
    ("get_drive_name", &[("idx", VariantType::Int)], VariantType::String, m_dir_drive_name),
    ("get_files", &[], VariantType::PackedStringArray, m_dir_files),
    ("get_files_at", &[("path", VariantType::String)], VariantType::PackedStringArray, m_dir_files_at),
    ("get_filesystem_type", &[], VariantType::String, m_dir_fs_type),
    ("get_next", &[], VariantType::String, m_dir_next),
    ("get_open_error", &[], VariantType::Int, m_dir_open_error),
    ("get_space_left", &[], VariantType::Int, m_dir_space_left),
    ("is_bundle", &[("path", VariantType::String)], VariantType::Bool, m_dir_is_bundle),
    ("is_case_sensitive", &[("path", VariantType::String)], VariantType::Bool, m_dir_case_sensitive),
    ("is_equivalent", &[("path_a", VariantType::String), ("path_b", VariantType::String)], VariantType::Bool, m_dir_equivalent),
    ("is_link", &[("path", VariantType::String)], VariantType::Bool, m_dir_is_link),
    ("list_dir_begin", &[], VariantType::Int, m_dir_begin),
    ("list_dir_end", &[], VariantType::Nil, m_dir_end),
    ("make_dir", &[("path", VariantType::String)], VariantType::Int, m_dir_make),
    ("make_dir_absolute", &[("path", VariantType::String)], VariantType::Int, m_dir_make_absolute),
    ("make_dir_recursive", &[("path", VariantType::String)], VariantType::Int, m_dir_make_recursive),
    ("make_dir_recursive_absolute", &[("path", VariantType::String)], VariantType::Int, m_dir_make_recursive_absolute),
    ("open", &[("path", VariantType::String)], VariantType::Int, m_dir_open),
    ("read_link", &[("path", VariantType::String)], VariantType::String, m_dir_read_link),
    ("remove", &[("path", VariantType::String)], VariantType::Int, m_dir_remove),
    ("remove_absolute", &[("path", VariantType::String)], VariantType::Int, m_dir_remove_absolute),
    ("rename", &[("from", VariantType::String), ("to", VariantType::String)], VariantType::Int, m_dir_rename),
    ("rename_absolute", &[("from", VariantType::String), ("to", VariantType::String)], VariantType::Int, m_dir_rename_absolute),
];

#[cfg(test)]
mod resource_tests {
    use super::*;

    #[test]
    fn resource_uid_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let uid = Object::new("ResourceUID").unwrap();
        let mut uid = uid.lock().unwrap();
        let text = text(&uid.call("id_to_text", &[Variant::Int(1234)]).unwrap());
        assert!(text.starts_with("uid://"), "{text}");
        assert_eq!(
            uid.call("text_to_id", &[gs(&text)]).unwrap(),
            Variant::Int(1234)
        );
        uid.call("add_id", &[Variant::Int(7), gs("res://a.tscn")]).unwrap();
        assert_eq!(uid.call("has_id", &[Variant::Int(7)]).unwrap(), Variant::Bool(true));
        assert_eq!(
            uid.call("get_id_path", &[Variant::Int(7)]).unwrap(),
            gs("res://a.tscn")
        );
        assert_eq!(
            uid.call("path_to_uid", &[gs("res://a.tscn")]).unwrap(),
            Variant::Int(7)
        );
        uid.call("remove_id", &[Variant::Int(7)]).unwrap();
        assert_eq!(uid.call("has_id", &[Variant::Int(7)]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn marshalls_base64() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let marshalls = Object::new("Marshalls").unwrap();
        let mut marshalls = marshalls.lock().unwrap();
        assert_eq!(
            marshalls.call("utf8_to_base64", &[gs("hello")]).unwrap(),
            gs("aGVsbG8=")
        );
        assert_eq!(
            marshalls.call("base64_to_utf8", &[gs("aGVsbG8=")]).unwrap(),
            gs("hello")
        );
        let encoded = marshalls.call("utf8_to_base64", &[gs("bodot")]).unwrap();
        match marshalls.call("base64_to_raw", &[encoded]).unwrap() {
            Variant::PackedByteArray(bytes) => {
                assert_eq!(bytes.as_slice(), b"bodot");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn hashing_context_sha256() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let context = Object::new("HashingContext").unwrap();
        let mut context = context.lock().unwrap();
        context.call("start", &[Variant::Int(2)]).unwrap();
        let mut chunk = bodot_core::variant::PackedByteArray::new();
        for byte in b"abc" {
            chunk.push_back(*byte);
        }
        context
            .call("update", &[Variant::PackedByteArray(chunk)])
            .unwrap();
        match context.call("finish", &[]).unwrap() {
            Variant::PackedByteArray(bytes) => {
                use std::fmt::Write as _;
                let mut hex = String::new();
                for byte in bytes.as_slice() {
                    let _ = write!(hex, "{byte:02x}");
                }
                assert_eq!(
                    hex,
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                );
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn dir_access_listing() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let base = std::env::temp_dir().join(format!("bodot-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("note.txt"), b"x").unwrap();
        let dir = Object::new("DirAccess").unwrap();
        let mut dir = dir.lock().unwrap();
        assert_eq!(
            dir.call("open", &[gs(&base.to_string_lossy())]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            dir.call("make_dir", &[gs("sub")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            dir.call("dir_exists", &[gs(&base.join("sub").to_string_lossy())]).unwrap(),
            Variant::Bool(true)
        );
        match dir.call("get_files", &[]).unwrap() {
            Variant::PackedStringArray(files) => assert_eq!(files.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        match dir.call("get_directories", &[]).unwrap() {
            Variant::PackedStringArray(dirs) => assert_eq!(dirs.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(dir.call("list_dir_begin", &[]).unwrap(), Variant::Int(0));
        let mut seen = 0;
        loop {
            let name = text(&dir.call("get_next", &[]).unwrap());
            if name.is_empty() {
                break;
            }
            seen += 1;
        }
        assert_eq!(seen, 2);
        dir.call("list_dir_end", &[]).unwrap();
        assert_eq!(dir.call("remove", &[gs("note.txt")]).unwrap(), Variant::Int(0));
        assert_eq!(
            dir.call("file_exists", &[gs(&base.join("note.txt").to_string_lossy())]).unwrap(),
            Variant::Bool(false)
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}

// --------------------------------------------------------------- FileAccess

use std::cell::RefCell;
use std::collections::HashMap as FileMap;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::sync::atomic::{AtomicU64, Ordering};

struct OpenFile {
    file: std::fs::File,
    writable: bool,
}

thread_local! {
    static OPEN_FILES: RefCell<FileMap<u64, OpenFile>> = RefCell::new(FileMap::new());
}

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

fn file_id(object: &Object) -> u64 {
    match bg(object, "handle") {
        Variant::Int(id) => id.max(0) as u64,
        _ => 0,
    }
}

fn with_file<R>(object: &Object, action: impl FnOnce(&mut OpenFile) -> R) -> Option<R> {
    let id = file_id(object);
    if id == 0 {
        return None;
    }
    OPEN_FILES.with(|files| {
        files
            .borrow_mut()
            .get_mut(&id)
            .map(action)
    })
}

fn io_error_code(error: &std::io::Error) -> i64 {
    use std::io::ErrorKind::*;
    match error.kind() {
        NotFound => 7,
        PermissionDenied => 8,
        _ => 30,
    }
}

fn m_fa_open(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let flags = crate::arg_i(args, 1, 1);
    let read = flags & 1 != 0 || flags == 3 || flags == 7;
    let write = flags & 2 != 0 || flags == 3 || flags == 7;
    let mut options = std::fs::OpenOptions::new();
    options
        .read(read)
        .write(write)
        .create(write)
        .truncate(write && flags == 2);
    match options.open(&path) {
        Ok(file) => {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            OPEN_FILES.with(|files| {
                files.borrow_mut().insert(
                    id,
                    OpenFile {
                        file,
                        writable: write,
                    },
                );
            });
            bs(object, "handle", Variant::Int(id as i64));
            bs(object, "path", gs(&path));
            bs(object, "error", Variant::Int(0));
            bs(object, "open_error", Variant::Int(0));
            bs(object, "eof", Variant::Bool(false));
            Ok(Variant::Int(0))
        }
        Err(error) => {
            let code = io_error_code(&error);
            bs(object, "handle", Variant::Int(0));
            bs(object, "error", Variant::Int(code));
            bs(object, "open_error", Variant::Int(code));
            Ok(Variant::Int(code))
        }
    }
}

fn m_fa_close(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let id = file_id(object);
    if id != 0 {
        OPEN_FILES.with(|files| {
            files.borrow_mut().remove(&id);
        });
    }
    bs(object, "handle", Variant::Int(0));
    Ok(Variant::Nil)
}

fn m_fa_flush(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(Err(error)) = with_file(object, |open| open.file.flush()) {
        bs(object, "error", Variant::Int(io_error_code(&error)));
    }
    Ok(Variant::Nil)
}

fn m_fa_is_open(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(file_id(object) != 0))
}

fn m_fa_path(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "path"))
}

fn m_fa_path_absolute(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let path = text(&bg(object, "path"));
    let absolute = std::fs::canonicalize(&path)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or(path);
    Ok(gs(&absolute))
}

fn m_fa_position(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let position = with_file(object, |open| open.file.stream_position().unwrap_or(0)).unwrap_or(0);
    Ok(Variant::Int(position as i64))
}

fn m_fa_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let length = with_file(object, |open| open.file.metadata().map(|m| m.len()).unwrap_or(0))
        .unwrap_or(0);
    Ok(Variant::Int(length as i64))
}

fn m_fa_eof(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let eof = with_file(object, |open| {
        let position = open.file.stream_position().unwrap_or(0);
        let length = open.file.metadata().map(|m| m.len()).unwrap_or(0);
        position >= length
    })
    .unwrap_or(true);
    Ok(Variant::Bool(eof))
}

fn m_fa_seek(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_i(args, 0, 0).max(0) as u64;
    with_file(object, |open| open.file.seek(SeekFrom::Start(offset)));
    Ok(Variant::Nil)
}

fn m_fa_seek_end(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_i(args, 0, 0);
    with_file(object, |open| open.file.seek(SeekFrom::End(offset)));
    Ok(Variant::Nil)
}

fn m_fa_resize(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let length = crate::arg_i(args, 0, 0).max(0) as u64;
    let result = with_file(object, |open| open.file.set_len(length));
    match result {
        Some(Ok(())) => Ok(Variant::Int(0)),
        Some(Err(error)) => Ok(Variant::Int(io_error_code(&error))),
        None => Ok(Variant::Int(7)),
    }
}

fn m_fa_error(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "error"))
}

fn m_fa_open_error(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "open_error"))
}

fn m_fa_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(std::path::Path::new(&arg_str(args, 0, "")).is_file()))
}

fn m_fa_file_as_bytes(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::read(arg_str(args, 0, "")) {
        Ok(bytes) => Ok(packed_bytes(&bytes)),
        Err(_) => Ok(packed_bytes(&[])),
    }
}

fn m_fa_file_as_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::read_to_string(arg_str(args, 0, "")) {
        Ok(text) => Ok(gs(&text)),
        Err(_) => Ok(gs("")),
    }
}

fn m_fa_create_temp(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_dir_create_temp(_object, args)
}

fn read_bytes(object: &Object, count: usize) -> Vec<u8> {
    let mut buffer = vec![0u8; count];
    match with_file(object, |open| open.file.read(&mut buffer)) {
        Some(Ok(read)) => buffer.truncate(read),
        _ => buffer.clear(),
    }
    buffer
}

fn read_line(object: &Object) -> String {
    let mut line = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        match with_file(object, |open| open.file.read(&mut byte)) {
            Some(Ok(1)) => {
                if byte[0] == b'\n' {
                    break;
                }
                line.push(byte[0]);
            }
            _ => break,
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8_lossy(&line).to_string()
}

fn big_endian(object: &Object) -> bool {
    matches!(bg(object, "big_endian"), Variant::Bool(true))
}

fn read_bytes_order(object: &Object, count: usize) -> Vec<u8> {
    let mut bytes = read_bytes(object, count);
    if big_endian(object) {
        bytes.reverse();
    }
    bytes
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exponent = ((bits >> 10) & 0x1f) as u32;
    let mantissa = (bits & 0x3ff) as u32;
    let value = if exponent == 0 {
        (mantissa as f32) * 2f32.powi(-24)
    } else if exponent == 31 {
        if mantissa == 0 { f32::INFINITY } else { f32::NAN }
    } else {
        (1.0 + mantissa as f32 / 1024.0) * 2f32.powi(exponent as i32 - 15)
    };
    if sign == 1 { -value } else { value }
}

fn f32_to_half(value: f32) -> u16 {
    let sign = ((value.to_bits() >> 31) & 1) as u16;
    let exponent = ((value.to_bits() >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = (value.to_bits() & 0x7f_ffff) >> 13;
    if exponent <= 0 {
        sign << 15
    } else if exponent >= 31 {
        (sign << 15) | 0x7c00
    } else {
        (sign << 15) | ((exponent as u16) << 10) | mantissa as u16
    }
}

fn m_fa_get_line(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&read_line(object)))
}

fn m_fa_get_csv_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let delimiter = arg_str(args, 0, ",");
    let line = read_line(object);
    let mut values = PackedStringArray::new();
    for part in line.split(delimiter.as_str()) {
        values.push_back(GString::from_utf8(part.trim()));
    }
    Ok(Variant::PackedStringArray(values))
}

fn m_fa_get_as_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut bytes = Vec::new();
    loop {
        let chunk = read_bytes(object, 4096);
        if chunk.is_empty() {
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(gs(&String::from_utf8_lossy(&bytes)))
}

fn m_fa_get_buffer(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let count = crate::arg_i(args, 0, 0).max(0) as usize;
    Ok(packed_bytes(&read_bytes(object, count)))
}

fn m_fa_get_var(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bodot_core::json::parse_string(&read_line(object)))
}

fn m_fa_get_u8(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(read_bytes(object, 1).first().copied().unwrap_or(0) as i8 as i64))
}

fn m_fa_get_u16(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 2);
    Ok(Variant::Int(if bytes.len() == 2 {
        i16::from_le_bytes([bytes[0], bytes[1]]) as i64
    } else {
        0
    }))
}

fn m_fa_get_u32(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 4);
    Ok(Variant::Int(if bytes.len() == 4 {
        i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as i64
    } else {
        0
    }))
}

fn m_fa_get_u64(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 8);
    Ok(Variant::Int(if bytes.len() == 8 {
        i64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]])
    } else {
        0
    }))
}

fn m_fa_get_float(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 4);
    Ok(Variant::Float(if bytes.len() == 4 {
        f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
    } else {
        0.0
    }))
}

fn m_fa_get_double(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 8);
    Ok(Variant::Float(if bytes.len() == 8 {
        f64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]])
    } else {
        0.0
    }))
}

fn m_fa_get_half(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let bytes = read_bytes_order(object, 2);
    Ok(Variant::Float(if bytes.len() == 2 {
        half_to_f32(u16::from_le_bytes([bytes[0], bytes[1]])) as f64
    } else {
        0.0
    }))
}

fn m_fa_get_pascal_string(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let length_bytes = read_bytes(object, 4);
    let length = if length_bytes.len() == 4 {
        u32::from_le_bytes([length_bytes[0], length_bytes[1], length_bytes[2], length_bytes[3]]) as usize
    } else {
        0
    };
    Ok(gs(&String::from_utf8_lossy(&read_bytes(object, length))))
}

fn m_fa_get_sha256(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let path = text(&bg(object, "path"));
    match std::fs::read(&path) {
        Ok(bytes) => {
            use std::fmt::Write as _;
            let mut hex = String::new();
            for byte in sha256(&bytes) {
                let _ = write!(hex, "{byte:02x}");
            }
            Ok(gs(&hex))
        }
        Err(_) => Ok(gs("")),
    }
}

fn m_fa_get_md5(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let path = text(&bg(object, "path"));
    match std::fs::read(&path) {
        Ok(bytes) => {
            use std::fmt::Write as _;
            let mut hex = String::new();
            for byte in md5(&bytes) {
                let _ = write!(hex, "{byte:02x}");
            }
            Ok(gs(&hex))
        }
        Err(_) => Ok(gs("")),
    }
}

fn file_time(object: &Object, access: bool) -> Result<Variant, String> {
    let path = text(&bg(object, "path"));
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(_) => return Ok(Variant::Int(0)),
    };
    let time = if access { metadata.accessed() } else { metadata.modified() };
    let seconds = time
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    Ok(Variant::Int(seconds))
}

fn m_fa_modified_time(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    file_time(object, false)
}

fn m_fa_access_time(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    file_time(object, true)
}

fn m_fa_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_fa_length(object, &[])
}

fn write_bytes_ordered(object: &mut Object, bytes: &[u8]) -> Result<Variant, String> {
    let mut data = bytes.to_vec();
    if big_endian(object) {
        data.reverse();
    }
    write_bytes(object, &data)
}

fn write_bytes(object: &mut Object, bytes: &[u8]) -> Result<Variant, String> {
    if let Some(Err(error)) = with_file(object, |open| {
        if !open.writable {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "read-only FileAccess",
            ));
        }
        open.file.write_all(bytes)
    }) {
        bs(object, "error", Variant::Int(io_error_code(&error)));
    }
    Ok(Variant::Nil)
}

fn m_fa_store_u8(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_i(args, 0, 0) as i8;
    write_bytes(object, &[value as u8])
}

fn m_fa_store_u16(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_i(args, 0, 0) as i16;
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_u32(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_i(args, 0, 0) as i32;
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_u64(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_i(args, 0, 0);
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_float(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_f(args, 0, 0.0) as f32;
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_double(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = crate::arg_f(args, 0, 0.0);
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_half(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = f32_to_half(crate::arg_f(args, 0, 0.0) as f32);
    write_bytes_ordered(object, &value.to_le_bytes())
}

fn m_fa_store_buffer(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bytes = args.first().map(bytes_of).unwrap_or_default();
    write_bytes(object, &bytes)
}

fn m_fa_store_string(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = arg_str(args, 0, "");
    write_bytes(object, value.as_bytes())
}

fn m_fa_store_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = arg_str(args, 0, "");
    write_bytes(object, format!("{value}\n").as_bytes())
}

fn m_fa_store_csv_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let delimiter = arg_str(args, 1, ",");
    let values = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::PackedStringArray(values) => values
            .as_slice()
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>(),
        Variant::Array(values) => (0..values.size())
            .filter_map(|index| values.get(index).map(|value| text(&value)))
            .collect(),
        _ => Vec::new(),
    };
    write_bytes(object, format!("{}\n", values.join(&delimiter)).as_bytes())
}

fn m_fa_store_var(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = args.first().cloned().unwrap_or(Variant::Nil);
    let encoded = bodot_core::json::stringify(&value, "", true, true);
    write_bytes(object, format!("{encoded}\n").as_bytes())
}

fn m_fa_store_pascal_string(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = arg_str(args, 0, "");
    let mut bytes = (value.len() as u32).to_le_bytes().to_vec();
    bytes.extend_from_slice(value.as_bytes());
    write_bytes(object, &bytes)
}

fn m_fa_unix_permissions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    use std::os::unix::fs::PermissionsExt;
    let path = text(&bg(object, "path"));
    Ok(Variant::Int(
        std::fs::metadata(&path)
            .map(|meta| (meta.permissions().mode() & 0o777) as i64)
            .unwrap_or(0),
    ))
}

fn m_fa_set_unix_permissions(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    use std::os::unix::fs::PermissionsExt;
    let path = text(&bg(object, "path"));
    let mode = crate::arg_i(args, 0, 0o644) as u32;
    match std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_fa_hidden(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    let hidden = std::path::Path::new(&name)
        .file_name()
        .map(|part| part.to_string_lossy().starts_with('.'))
        .unwrap_or(false);
    Ok(Variant::Bool(hidden))
}

fn m_fa_read_only(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    use std::os::unix::fs::PermissionsExt;
    let readonly = std::fs::metadata(arg_str(args, 0, ""))
        .map(|meta| meta.permissions().mode() & 0o200 == 0)
        .unwrap_or(false);
    Ok(Variant::Bool(readonly))
}

fn m_fa_set_read_only(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    use std::os::unix::fs::PermissionsExt;
    let path = arg_str(args, 0, "");
    let readonly = crate::arg_b(args, 1, false);
    if let Ok(meta) = std::fs::metadata(&path) {
        let mode = meta.permissions().mode();
        let next = if readonly { mode & !0o222 } else { mode | 0o200 };
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(next));
    }
    Ok(Variant::Nil)
}


fn m_fa_attr_string(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(""))
}

fn m_fa_attr_list(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(PackedStringArray::new()))
}

fn m_fa_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn reg_file_access() {
    if class_db().class_exists("FileAccess") {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new("FileAccess", Some("RefCounted")))
        .constructor(|| {
            let mut state = BagState::default();
            state.values.insert("handle".into(), Variant::Int(0));
            state.values.insert("path".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("error".into(), Variant::Int(0));
            state.values.insert("open_error".into(), Variant::Int(0));
            state.values.insert("sync_id".into(), Variant::Int(0));
            state.values.insert("tasks".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("group_elements".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("next_task".into(), Variant::Int(0));
            state.values.insert("next_group".into(), Variant::Int(0));
            state.values.insert("undo".into(), Variant::Array(Array::new()));
            state.values.insert("redo".into(), Variant::Array(Array::new()));
            state.values.insert("action".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("committing".into(), Variant::Bool(false));
            state.values.insert("version".into(), Variant::Int(0));
            state.values.insert("merge_ends".into(), Variant::Bool(false));
            state.values.insert("locale_override".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("eof".into(), Variant::Bool(false));
            state.values.insert("big_endian".into(), Variant::Bool(false));
            Box::new(state)
        })
        .property(bodot_core::object::property(
            "big_endian",
            VariantType::Bool,
            |object: &Object| bg(object, "big_endian"),
            |object: &mut Object, value| bs(object, "big_endian", value),
        ));
    for (method_name, args, return_type, handler) in FILEACCESS_ROWS {
        builder = builder.method(method_with_defaults(
            method_name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("FileAccess");
}

const FILEACCESS_ROWS: &[Row] = &[
    ("close", &[], VariantType::Nil, m_fa_close),
    ("create_temp", &[("mode_flags", VariantType::Int), ("prefix", VariantType::String), ("extension", VariantType::String), ("keep", VariantType::Bool)], VariantType::String, m_fa_create_temp),
    ("eof_reached", &[], VariantType::Bool, m_fa_eof),
    ("file_exists", &[("path", VariantType::String)], VariantType::Bool, m_fa_exists),
    ("flush", &[], VariantType::Nil, m_fa_flush),
    ("get_16", &[], VariantType::Int, m_fa_get_u16),
    ("get_32", &[], VariantType::Int, m_fa_get_u32),
    ("get_64", &[], VariantType::Int, m_fa_get_u64),
    ("get_8", &[], VariantType::Int, m_fa_get_u8),
    ("get_access_time", &[], VariantType::Int, m_fa_access_time),
    ("get_as_text", &[], VariantType::String, m_fa_get_as_text),
    ("get_buffer", &[("length", VariantType::Int)], VariantType::PackedByteArray, m_fa_get_buffer),
    ("get_csv_line", &[("delim", VariantType::String)], VariantType::PackedStringArray, m_fa_get_csv_line),
    ("get_double", &[], VariantType::Float, m_fa_get_double),
    ("get_error", &[], VariantType::Int, m_fa_error),
    ("get_extended_attribute", &[("attribute_name", VariantType::String)], VariantType::Nil, m_fa_nil),
    ("get_extended_attribute_string", &[("attribute_name", VariantType::String)], VariantType::String, m_fa_attr_string),
    ("get_extended_attributes_list", &[], VariantType::PackedStringArray, m_fa_attr_list),
    ("get_file_as_bytes", &[("path", VariantType::String)], VariantType::PackedByteArray, m_fa_file_as_bytes),
    ("get_file_as_string", &[("path", VariantType::String)], VariantType::String, m_fa_file_as_string),
    ("get_float", &[], VariantType::Float, m_fa_get_float),
    ("get_half", &[], VariantType::Float, m_fa_get_half),
    ("get_hidden_attribute", &[("file", VariantType::String)], VariantType::Bool, m_fa_hidden),
    ("get_length", &[], VariantType::Int, m_fa_length),
    ("get_line", &[], VariantType::String, m_fa_get_line),
    ("get_md5", &[("path", VariantType::String)], VariantType::String, m_fa_get_md5),
    ("get_modified_time", &[("file", VariantType::String)], VariantType::Int, m_fa_modified_time),
    ("get_open_error", &[], VariantType::Int, m_fa_open_error),
    ("get_pascal_string", &[], VariantType::String, m_fa_get_pascal_string),
    ("get_path", &[], VariantType::String, m_fa_path),
    ("get_path_absolute", &[], VariantType::String, m_fa_path_absolute),
    ("get_position", &[], VariantType::Int, m_fa_position),
    ("get_read_only_attribute", &[("file", VariantType::String)], VariantType::Bool, m_fa_read_only),
    ("get_real", &[], VariantType::Float, m_fa_get_float),
    ("get_sha256", &[("path", VariantType::String)], VariantType::String, m_fa_get_sha256),
    ("get_size", &[], VariantType::Int, m_fa_size),
    ("get_unix_permissions", &[("file", VariantType::String)], VariantType::Int, m_fa_unix_permissions),
    ("get_var", &[("allow_objects", VariantType::Bool)], VariantType::Nil, m_fa_get_var),
    ("is_open", &[], VariantType::Bool, m_fa_is_open),
    ("open", &[("path", VariantType::String), ("flags", VariantType::Int)], VariantType::Int, m_fa_open),
    ("open_compressed", &[("path", VariantType::String), ("mode_flags", VariantType::Int)], VariantType::Int, m_fa_open),
    ("open_encrypted", &[("path", VariantType::String), ("mode_flags", VariantType::Int), ("key", VariantType::PackedByteArray)], VariantType::Int, m_fa_open),
    ("open_encrypted_with_pass", &[("path", VariantType::String), ("mode_flags", VariantType::Int), ("pass", VariantType::String)], VariantType::Int, m_fa_open),
    ("remove_extended_attribute", &[("attribute_name", VariantType::String)], VariantType::Nil, m_fa_nil),
    ("resize", &[("length", VariantType::Int)], VariantType::Int, m_fa_resize),
    ("seek", &[("position", VariantType::Int)], VariantType::Nil, m_fa_seek),
    ("seek_end", &[("position", VariantType::Int)], VariantType::Nil, m_fa_seek_end),
    ("set_extended_attribute", &[("attribute_name", VariantType::String), ("attribute_value", VariantType::Nil)], VariantType::Nil, m_fa_nil),
    ("set_extended_attribute_string", &[("attribute_name", VariantType::String), ("attribute_value", VariantType::String)], VariantType::Nil, m_fa_nil),
    ("set_hidden_attribute", &[("file", VariantType::String), ("hidden", VariantType::Bool)], VariantType::Nil, m_fa_nil),
    ("set_read_only_attribute", &[("file", VariantType::String), ("ro", VariantType::Bool)], VariantType::Nil, m_fa_set_read_only),
    ("set_unix_permissions", &[("file", VariantType::String), ("permissions", VariantType::Int)], VariantType::Int, m_fa_set_unix_permissions),
    ("store_16", &[("value", VariantType::Int)], VariantType::Nil, m_fa_store_u16),
    ("store_32", &[("value", VariantType::Int)], VariantType::Nil, m_fa_store_u32),
    ("store_64", &[("value", VariantType::Int)], VariantType::Nil, m_fa_store_u64),
    ("store_8", &[("value", VariantType::Int)], VariantType::Nil, m_fa_store_u8),
    ("store_buffer", &[("buffer", VariantType::PackedByteArray)], VariantType::Nil, m_fa_store_buffer),
    ("store_csv_line", &[("values", VariantType::PackedStringArray), ("delim", VariantType::String)], VariantType::Nil, m_fa_store_csv_line),
    ("store_double", &[("value", VariantType::Float)], VariantType::Nil, m_fa_store_double),
    ("store_float", &[("value", VariantType::Float)], VariantType::Nil, m_fa_store_float),
    ("store_half", &[("value", VariantType::Float)], VariantType::Nil, m_fa_store_half),
    ("store_line", &[("line", VariantType::String)], VariantType::Nil, m_fa_store_line),
    ("store_pascal_string", &[("string", VariantType::String)], VariantType::Nil, m_fa_store_pascal_string),
    ("store_real", &[("value", VariantType::Float)], VariantType::Nil, m_fa_store_float),
    ("store_string", &[("string", VariantType::String)], VariantType::Nil, m_fa_store_string),
    ("store_var", &[("value", VariantType::Nil), ("full_objects", VariantType::Bool)], VariantType::Nil, m_fa_store_var),
];

#[cfg(test)]
mod file_tests {
    use super::*;

    #[test]
    fn file_access_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let path = std::env::temp_dir().join(format!("bodot-fa-{}.txt", std::process::id()));
        let path_text = path.to_string_lossy().to_string();
        let file = Object::new("FileAccess").unwrap();
        {
            let mut file = file.lock().unwrap();
            assert_eq!(
                file.call("open", &[gs(&path_text), Variant::Int(2)]).unwrap(),
                Variant::Int(0)
            );
            file.call("store_line", &[gs("hello")]).unwrap();
            file.call("store_line", &[gs("world")]).unwrap();
            file.call("store_32", &[Variant::Int(42)]).unwrap();
            assert_eq!(file.call("get_length", &[]).unwrap(), Variant::Int(16));
            file.call("close", &[]).unwrap();
        }
        {
            let mut file = file.lock().unwrap();
            assert_eq!(
                file.call("open", &[gs(&path_text), Variant::Int(1)]).unwrap(),
                Variant::Int(0)
            );
            assert_eq!(file.call("get_line", &[]).unwrap(), gs("hello"));
            assert_eq!(file.call("get_line", &[]).unwrap(), gs("world"));
            assert_eq!(file.call("get_32", &[]).unwrap(), Variant::Int(42));
            assert_eq!(file.call("eof_reached", &[]).unwrap(), Variant::Bool(true));
            file.call("seek", &[Variant::Int(0)]).unwrap();
            assert_eq!(file.call("get_as_text", &[]).unwrap(), gs("hello\nworld\n*\u{0}\u{0}\u{0}"));
            file.call("close", &[]).unwrap();
        }
        assert_eq!(
            file.lock().unwrap().call("file_exists", &[gs(&path_text)]).unwrap(),
            Variant::Bool(true)
        );
        let _ = std::fs::remove_file(&path);
    }
}

// ------------------------------------------------- Semaphore / Mutex / Thread

#[path = "scaffold_classes.rs"]
mod scaffold_classes;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex as StdMutex};

struct Gate {
    locked: StdMutex<bool>,
    cond: Condvar,
}

struct Sem {
    count: StdMutex<usize>,
    cond: Condvar,
}

struct ThreadRec {
    handle: Option<std::thread::JoinHandle<()>>,
    done: Arc<AtomicBool>,
}

thread_local! {
    static GATES: RefCell<FileMap<u64, Arc<Gate>>> = RefCell::new(FileMap::new());
    static SEMS: RefCell<FileMap<u64, Arc<Sem>>> = RefCell::new(FileMap::new());
    static THREADS: RefCell<FileMap<u64, ThreadRec>> = RefCell::new(FileMap::new());
}

static NEXT_SYNC: AtomicU64 = AtomicU64::new(1);

fn sync_id(object: &mut Object) -> u64 {
    match bg(object, "sync_id") {
        Variant::Int(id) if id > 0 => id as u64,
        _ => {
            let id = NEXT_SYNC.fetch_add(1, Ordering::Relaxed);
            bs(object, "sync_id", Variant::Int(id as i64));
            id
        }
    }
}

fn gate_of(object: &mut Object) -> Arc<Gate> {
    let id = sync_id(object);
    GATES.with(|gates| {
        gates
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                Arc::new(Gate {
                    locked: StdMutex::new(false),
                    cond: Condvar::new(),
                })
            })
            .clone()
    })
}

fn sem_of(object: &mut Object) -> Arc<Sem> {
    let id = sync_id(object);
    SEMS.with(|sems| {
        sems.borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                Arc::new(Sem {
                    count: StdMutex::new(0),
                    cond: Condvar::new(),
                })
            })
            .clone()
    })
}

fn m_sem_post(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let sem = sem_of(object);
    *sem.count.lock().unwrap() += 1;
    sem.cond.notify_one();
    Ok(Variant::Nil)
}

fn m_sem_try_wait(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let sem = sem_of(object);
    let mut count = sem.count.lock().unwrap();
    if *count > 0 {
        *count -= 1;
        Ok(Variant::Bool(true))
    } else {
        Ok(Variant::Bool(false))
    }
}

fn m_sem_wait(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let sem = sem_of(object);
    let mut count = sem.count.lock().unwrap();
    while *count == 0 {
        let (next, timeout) = sem
            .cond
            .wait_timeout(count, std::time::Duration::from_millis(500))
            .unwrap();
        count = next;
        if timeout.timed_out() && *count == 0 {
            return Ok(Variant::Bool(false));
        }
    }
    *count -= 1;
    Ok(Variant::Bool(true))
}

fn m_mutex_lock(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let gate = gate_of(object);
    let mut locked = gate.locked.lock().unwrap();
    while *locked {
        locked = gate.cond.wait(locked).unwrap();
    }
    *locked = true;
    Ok(Variant::Nil)
}

fn m_mutex_try_lock(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let gate = gate_of(object);
    let mut locked = gate.locked.lock().unwrap();
    if *locked {
        Ok(Variant::Bool(false))
    } else {
        *locked = true;
        Ok(Variant::Bool(true))
    }
}

fn m_mutex_unlock(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let gate = gate_of(object);
    *gate.locked.lock().unwrap() = false;
    gate.cond.notify_one();
    Ok(Variant::Nil)
}

fn m_thread_start(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = sync_id(object);
    let callable = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::Callable(callable) => callable,
        _ => return Ok(Variant::Int(31)),
    };
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let handle = std::thread::spawn(move || {
        let _ = callable.call(&[]);
        flag.store(true, Ordering::SeqCst);
    });
    THREADS.with(|threads| {
        threads.borrow_mut().insert(
            id,
            ThreadRec {
                handle: Some(handle),
                done,
            },
        );
    });
    Ok(Variant::Int(0))
}

fn m_thread_wait(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let id = sync_id(object);
    THREADS.with(|threads| {
        if let Some(rec) = threads.borrow_mut().get_mut(&id) {
            if let Some(handle) = rec.handle.take() {
                let _ = handle.join();
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_thread_started(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let id = sync_id(object);
    Ok(Variant::Bool(
        THREADS.with(|threads| threads.borrow().contains_key(&id)),
    ))
}

fn m_thread_alive(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let id = sync_id(object);
    let alive = THREADS.with(|threads| {
        threads
            .borrow()
            .get(&id)
            .map(|rec| !rec.done.load(Ordering::SeqCst))
            .unwrap_or(false)
    });
    Ok(Variant::Bool(alive))
}

fn m_thread_id(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(sync_id(object) as i64))
}

fn m_thread_main(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_thread_noop(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

const SEMAPHORE_ROWS: &[Row] = &[
    ("post", &[], VariantType::Nil, m_sem_post),
    ("try_wait", &[], VariantType::Bool, m_sem_try_wait),
    ("wait", &[], VariantType::Bool, m_sem_wait),
];

const MUTEX_ROWS: &[Row] = &[
    ("lock", &[], VariantType::Nil, m_mutex_lock),
    ("try_lock", &[], VariantType::Bool, m_mutex_try_lock),
    ("unlock", &[], VariantType::Nil, m_mutex_unlock),
];

const THREAD_ROWS: &[Row] = &[
    ("get_id", &[], VariantType::Int, m_thread_id),
    ("is_alive", &[], VariantType::Bool, m_thread_alive),
    ("is_main_thread", &[], VariantType::Bool, m_thread_main),
    ("is_started", &[], VariantType::Bool, m_thread_started),
    ("set_thread_safety_checks_enabled", &[("enabled", VariantType::Bool)], VariantType::Nil, m_thread_noop),
    ("start", &[("callable", VariantType::Callable), ("priority", VariantType::Int)], VariantType::Int, m_thread_start),
    ("wait_to_finish", &[], VariantType::Nil, m_thread_wait),
];

#[cfg(test)]
mod sync_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[test]
    fn mutex_semaphore_thread() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let mutex = Object::new("Mutex").unwrap();
        let mut mutex = mutex.lock().unwrap();
        mutex.call("lock", &[]).unwrap();
        assert_eq!(mutex.call("try_lock", &[]).unwrap(), Variant::Bool(false));
        mutex.call("unlock", &[]).unwrap();
        assert_eq!(mutex.call("try_lock", &[]).unwrap(), Variant::Bool(true));
        mutex.call("unlock", &[]).unwrap();

        let sem = Object::new("Semaphore").unwrap();
        let mut sem = sem.lock().unwrap();
        assert_eq!(sem.call("try_wait", &[]).unwrap(), Variant::Bool(false));
        sem.call("post", &[]).unwrap();
        assert_eq!(sem.call("try_wait", &[]).unwrap(), Variant::Bool(true));
        assert_eq!(sem.call("try_wait", &[]).unwrap(), Variant::Bool(false));
        sem.call("post", &[]).unwrap();
        assert_eq!(sem.call("wait", &[]).unwrap(), Variant::Bool(true));

        let thread = Object::new("Thread").unwrap();
        let mut thread = thread.lock().unwrap();
        let flag = Arc::new(AtomicBool::new(false));
        let worker_flag = flag.clone();
        let callable = bodot_core::variant::Callable::Custom(Arc::new(
            move |_args: &[Variant]| {
                worker_flag.store(true, Ordering::SeqCst);
                Variant::Nil
            },
        ));
        assert_eq!(
            thread
                .call("start", &[Variant::Callable(callable)])
                .unwrap(),
            Variant::Int(0)
        );
        assert_eq!(thread.call("is_started", &[]).unwrap(), Variant::Bool(true));
        thread.call("wait_to_finish", &[]).unwrap();
        assert!(flag.load(Ordering::SeqCst));
        assert_eq!(thread.call("is_alive", &[]).unwrap(), Variant::Bool(false));
    }
}

// --------------------------------------------------------- WorkerThreadPool

fn wtp_counter(object: &mut Object, key: &str) -> i64 {
    let next = match bg(object, key) {
        Variant::Int(value) => value + 1,
        _ => 1,
    };
    bs(object, key, Variant::Int(next));
    next
}




fn m_wtp_task_done(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = crate::arg_i(args, 0, 0);
    let done = WTP_TASKS.with(|tasks| {
        tasks
            .borrow()
            .get(&id)
            .map(|(flag, _)| flag.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(false)
    });
    Ok(Variant::Bool(done))
}

fn m_wtp_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_wtp_minus_one(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(-1))
}


const WTP_ROWS: &[Row] = &[
    ("add_group_task", &[("action", VariantType::Callable), ("elements", VariantType::Int), ("tasks_needed", VariantType::Int), ("high_priority", VariantType::Bool), ("description", VariantType::String)], VariantType::Int, m_wtp_add_group_async),
    ("add_task", &[("action", VariantType::Callable), ("high_priority", VariantType::Bool), ("description", VariantType::String)], VariantType::Int, m_wtp_add_task_async),
    ("get_caller_group_id", &[], VariantType::Int, m_wtp_minus_one),
    ("get_caller_task_id", &[], VariantType::Int, m_wtp_minus_one),
    ("get_group_processed_element_count", &[("group_id", VariantType::Int)], VariantType::Int, m_wtp_processed_count),
    ("is_group_task_completed", &[("group_id", VariantType::Int)], VariantType::Bool, m_wtp_task_done),
    ("is_task_completed", &[("task_id", VariantType::Int)], VariantType::Bool, m_wtp_task_done),
    ("wait_for_group_task_completion", &[("group_id", VariantType::Int)], VariantType::Nil, m_wtp_wait_task),
    ("wait_for_task_completion", &[("task_id", VariantType::Int)], VariantType::Nil, m_wtp_wait_task),
];

// -------------------------------------------------------------------- Crypto

fn hmac_sha256(key: &[u8], message: &[u8]) -> Vec<u8> {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
    inner.extend_from_slice(message);
    let inner_hash = sha256(&inner);
    let mut outer: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn m_crypto_compare(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let a = args.first().map(bytes_of).unwrap_or_default();
    let b = args.get(1).map(bytes_of).unwrap_or_default();
    if a.len() != b.len() {
        return Ok(Variant::Bool(false));
    }
    let mut diff = 0u8;
    for index in 0..a.len() {
        diff |= a[index] ^ b[index];
    }
    Ok(Variant::Bool(diff == 0))
}

fn m_crypto_hmac(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let hash_type = crate::arg_i(args, 0, 2);
    let key = args.get(1).map(bytes_of).unwrap_or_default();
    let message = args.get(2).map(bytes_of).unwrap_or_default();
    let digest = if hash_type == 2 {
        hmac_sha256(&key, &message)
    } else {
        Vec::new()
    };
    Ok(packed_bytes(&digest))
}

fn m_crypto_random(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut bytes = vec![0u8; size];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        let _ = file.read_exact(&mut bytes);
    }
    Ok(packed_bytes(&bytes))
}

fn m_crypto_empty(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(packed_bytes(&[]))
}

fn m_crypto_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

const CRYPTO_ROWS: &[Row] = &[
    ("constant_time_compare", &[("trusted", VariantType::PackedByteArray), ("received", VariantType::PackedByteArray)], VariantType::Bool, m_crypto_compare),
    ("decrypt", &[("key", VariantType::PackedByteArray), ("ciphertext", VariantType::PackedByteArray), ("iv", VariantType::PackedByteArray)], VariantType::PackedByteArray, m_crypto_empty),
    ("encrypt", &[("key", VariantType::PackedByteArray), ("plaintext", VariantType::PackedByteArray), ("iv", VariantType::PackedByteArray)], VariantType::PackedByteArray, m_crypto_empty),
    ("generate_random_bytes", &[("size", VariantType::Int)], VariantType::PackedByteArray, m_crypto_random),
    ("generate_rsa", &[("size", VariantType::Int)], VariantType::Object, m_wtp_nil),
    ("generate_self_signed_certificate", &[("key", VariantType::Object), ("issuer_name", VariantType::String), ("not_before", VariantType::String), ("not_after", VariantType::String)], VariantType::Object, m_wtp_nil),
    ("hmac_digest", &[("hash_type", VariantType::Int), ("key", VariantType::PackedByteArray), ("msg", VariantType::PackedByteArray)], VariantType::PackedByteArray, m_crypto_hmac),
    ("sign", &[("hash_type", VariantType::Int), ("hash", VariantType::PackedByteArray), ("key", VariantType::Object)], VariantType::PackedByteArray, m_crypto_empty),
    ("verify", &[("hash_type", VariantType::Int), ("hash", VariantType::PackedByteArray), ("signature", VariantType::PackedByteArray), ("key", VariantType::Object)], VariantType::Bool, m_crypto_false),
];

// ------------------------------------------------------------------ UndoRedo

fn undo_stack(object: &Object, key: &str) -> Array {
    match bg(object, key) {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn apply_ops(ops: &Array, reverse: bool) {
    let mut indices: Vec<usize> = (0..ops.size()).collect();
    if reverse {
        indices.reverse();
    }
    for index in indices {
        let Some(Variant::Dictionary(op)) = ops.get(index) else {
            continue;
        };
        let id = op.get(&gs("object")).map(|v| v.as_int()).unwrap_or(0);
        let Some(handle) = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(id as u64),
        ) else {
            continue;
        };
        let mut target = handle.lock().unwrap();
        let name = op.get(&gs("name")).map(|v| text(&v)).unwrap_or_default();
        match op.get(&gs("kind")).map(|v| text(&v)).as_deref() {
            Some("method") => {
                let args = match op.get(&gs("args")) {
                    Some(Variant::Array(args)) => args.to_vec(),
                    _ => Vec::new(),
                };
                let _ = target.call(&name, &args);
            }
            Some("property") => {
                if let Some(value) = op.get(&gs("value")) {
                    target.set(&name, value);
                }
            }
            _ => {}
        }
    }
}

fn m_undo_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = Dictionary::new();
    action.insert(gs("name"), gs(&arg_str(args, 0, "")));
    action.insert(gs("merge_mode"), Variant::Int(crate::arg_i(args, 1, 0)));
    action.insert(gs("do"), Variant::Array(Array::new()));
    action.insert(gs("undo"), Variant::Array(Array::new()));
    bs(object, "action", Variant::Dictionary(action));
    bs(object, "committing", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn push_op(object: &mut Object, args: &[Variant], list: &str, kind: &str) {
    let action = match bg(object, "action") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let ops = match action.get(&gs(list)) {
        Some(Variant::Array(array)) => array,
        _ => Array::new(),
    };
    let op = Dictionary::new();
    op.insert(gs("kind"), gs(kind));
    op.insert(gs("object"), Variant::Int(crate::arg_i(args, 0, 0)));
    op.insert(gs("name"), gs(&arg_str(args, 1, "")));
    if kind == "method" {
        let extra = args.get(2).cloned().unwrap_or(Variant::Nil);
        let collected = Array::new();
        match extra {
            Variant::Array(array) => {
                for index in 0..array.size() {
                    if let Some(value) = array.get(index) {
                        collected.push_back(value);
                    }
                }
            }
            Variant::Nil => {}
            other => collected.push_back(other),
        }
        op.insert(gs("args"), Variant::Array(collected));
    } else {
        op.insert(gs("value"), args.get(2).cloned().unwrap_or(Variant::Nil));
    }
    ops.push_back(Variant::Dictionary(op));
    action.insert(gs(list), Variant::Array(ops));
    bs(object, "action", Variant::Dictionary(action));
}

fn m_undo_add_do(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_op(object, args, "do", "method");
    Ok(Variant::Nil)
}

fn m_undo_add_undo(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_op(object, args, "undo", "method");
    Ok(Variant::Nil)
}

fn m_undo_add_do_prop(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_op(object, args, "do", "property");
    Ok(Variant::Nil)
}

fn m_undo_add_undo_prop(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_op(object, args, "undo", "property");
    Ok(Variant::Nil)
}

fn m_undo_commit(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let action = bg(object, "action");
    let undo = undo_stack(object, "undo");
    undo.push_back(action);
    bs(object, "undo", Variant::Array(undo));
    bs(object, "redo", Variant::Array(Array::new()));
    bs(object, "committing", Variant::Bool(false));
    let version = match bg(object, "version") {
        Variant::Int(value) => value + 1,
        _ => 1,
    };
    bs(object, "version", Variant::Int(version));
    Ok(Variant::Nil)
}

fn m_undo_committing(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "committing"))
}

fn m_undo_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(undo_stack(object, "undo").size() as i64))
}

fn m_undo_current_name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let name = match bg(object, "action") {
        Variant::Dictionary(action) => action.get(&gs("name")).map(|v| text(&v)).unwrap_or_default(),
        _ => String::new(),
    };
    Ok(gs(&name))
}

fn m_undo_action_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let name = match undo_stack(object, "undo").get(index) {
        Some(Variant::Dictionary(action)) => action.get(&gs("name")).map(|v| text(&v)).unwrap_or_default(),
        _ => String::new(),
    };
    Ok(gs(&name))
}

fn m_undo_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(undo_stack(object, "undo").size() as i64))
}

fn m_undo_version(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "version"))
}

fn m_undo_has_undo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(undo_stack(object, "undo").size() > 0))
}

fn m_undo_has_redo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(undo_stack(object, "redo").size() > 0))
}

fn m_undo_undo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let undo = undo_stack(object, "undo");
    let redo = undo_stack(object, "redo");
    if undo.size() == 0 {
        return Ok(Variant::Nil);
    }
    let action = undo.get(undo.size() - 1).unwrap();
    undo.remove_at(undo.size() - 1);
    if let Variant::Dictionary(action_dict) = &action {
        if let Some(Variant::Array(ops)) = action_dict.get(&gs("undo")) {
            apply_ops(&ops, true);
        }
    }
    redo.push_back(action);
    bs(object, "undo", Variant::Array(undo));
    bs(object, "redo", Variant::Array(redo));
    let version = match bg(object, "version") {
        Variant::Int(value) => value - 1,
        _ => 0,
    };
    bs(object, "version", Variant::Int(version));
    Ok(Variant::Nil)
}

fn m_undo_redo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let undo = undo_stack(object, "undo");
    let redo = undo_stack(object, "redo");
    if redo.size() == 0 {
        return Ok(Variant::Nil);
    }
    let action = redo.get(redo.size() - 1).unwrap();
    redo.remove_at(redo.size() - 1);
    if let Variant::Dictionary(action_dict) = &action {
        if let Some(Variant::Array(ops)) = action_dict.get(&gs("do")) {
            apply_ops(&ops, false);
        }
    }
    undo.push_back(action);
    bs(object, "undo", Variant::Array(undo));
    bs(object, "redo", Variant::Array(redo));
    let version = match bg(object, "version") {
        Variant::Int(value) => value + 1,
        _ => 0,
    };
    bs(object, "version", Variant::Int(version));
    Ok(Variant::Nil)
}

fn m_undo_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    bs(object, "undo", Variant::Array(Array::new()));
    bs(object, "redo", Variant::Array(Array::new()));
    Ok(Variant::Nil)
}

fn m_undo_merge_ends(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    bs(object, "merge_ends", Variant::Bool(crate::arg_b(args, 0, true)));
    Ok(Variant::Nil)
}

const UNDOREDO_ROWS: &[Row] = &[
    ("add_do_method", &[("object", VariantType::Object), ("method", VariantType::StringName), ("arg1", VariantType::Nil), ("arg2", VariantType::Nil)], VariantType::Nil, m_undo_add_do),
    ("add_do_property", &[("object", VariantType::Object), ("property", VariantType::StringName), ("value", VariantType::Nil)], VariantType::Nil, m_undo_add_do_prop),
    ("add_do_reference", &[("object", VariantType::Object)], VariantType::Nil, m_undo_add_do),
    ("add_undo_method", &[("object", VariantType::Object), ("method", VariantType::StringName), ("arg1", VariantType::Nil), ("arg2", VariantType::Nil)], VariantType::Nil, m_undo_add_undo),
    ("add_undo_property", &[("object", VariantType::Object), ("property", VariantType::StringName), ("value", VariantType::Nil)], VariantType::Nil, m_undo_add_undo_prop),
    ("add_undo_reference", &[("object", VariantType::Object)], VariantType::Nil, m_undo_add_undo),
    ("clear_history", &[("increase_version", VariantType::Bool)], VariantType::Nil, m_undo_clear),
    ("commit_action", &[("execute", VariantType::Bool)], VariantType::Bool, m_undo_commit),
    ("create_action", &[("name", VariantType::String), ("merge_mode", VariantType::Int), ("backward_undo_ops", VariantType::Bool)], VariantType::Nil, m_undo_create),
    ("end_force_keep_in_merge_ends", &[], VariantType::Nil, m_undo_merge_ends),
    ("get_action_name", &[("id", VariantType::Int)], VariantType::String, m_undo_action_name),
    ("get_current_action", &[], VariantType::Int, m_undo_current),
    ("get_current_action_name", &[], VariantType::String, m_undo_current_name),
    ("get_history_count", &[], VariantType::Int, m_undo_count),
    ("get_version", &[], VariantType::Int, m_undo_version),
    ("has_redo", &[], VariantType::Bool, m_undo_has_redo),
    ("has_undo", &[], VariantType::Bool, m_undo_has_undo),
    ("is_committing_action", &[], VariantType::Bool, m_undo_committing),
    ("redo", &[], VariantType::Bool, m_undo_redo),
    ("start_force_keep_in_merge_ends", &[], VariantType::Nil, m_undo_merge_ends),
    ("undo", &[], VariantType::Bool, m_undo_undo),
];

// ------------------------------------------------------- TranslationDomain

fn m_td_get_override(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "locale_override"))
}

fn m_td_set_override(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = arg_str(args, 0, "");
    bs(object, "locale_override", gs(&value));
    if !value.is_empty() {
        bs(object, "locale", gs(&value));
    }
    Ok(Variant::Nil)
}

const TRANSLATION_DOMAIN_ROWS: &[Row] = &[
    ("add_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_add),
    ("clear", &[], VariantType::Nil, m_tr_clear),
    ("find_translations", &[("path", VariantType::String), ("min_value", VariantType::Float), ("max_value", VariantType::Float)], VariantType::Dictionary, m_tr_find),
    ("get_locale_override", &[], VariantType::String, m_td_get_override),
    ("get_translation_object", &[("locale", VariantType::String)], VariantType::Object, m_tr_object),
    ("get_translations", &[], VariantType::Array, m_tr_all),
    ("has_translation", &[("translation", VariantType::Object), ("locale", VariantType::String)], VariantType::Bool, m_tr_has),
    ("has_translation_for_locale", &[("locale", VariantType::String)], VariantType::Bool, m_tr_has_locale),
    ("pseudolocalize", &[("message", VariantType::StringName)], VariantType::StringName, m_tr_pseudolocalize),
    ("remove_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_remove),
    ("set_locale_override", &[("locale", VariantType::String)], VariantType::Nil, m_td_set_override),
    ("translate", &[("message", VariantType::StringName), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate),
    ("translate_plural", &[("message", VariantType::StringName), ("plural_message", VariantType::StringName), ("n", VariantType::Int), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate_plural),
];

// ------------------------------------------- ResourceSaver / ResourceLoader

fn m_rs_save(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 1, "");
    if path.is_empty() {
        return Ok(Variant::Int(31));
    }
    let header = format!("[gd_resource path=\"{path}\"]\n");
    match std::fs::write(&path, header) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_rs_extensions(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    names.push_back(GString::from_utf8("tres"));
    names.push_back(GString::from_utf8("res"));
    Ok(Variant::PackedStringArray(names))
}

fn m_rs_id(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let mut hash: i64 = 1469598103934665603;
    for byte in path.as_bytes() {
        hash ^= *byte as i64;
        hash = hash.wrapping_mul(1099511628211);
    }
    Ok(Variant::Int(hash & 0x7fff_ffff_ffff))
}

const RESOURCE_SAVER_ROWS: &[Row] = &[
    ("add_resource_format_saver", &[("format", VariantType::Object), ("at_front", VariantType::Bool)], VariantType::Nil, m_wtp_nil),
    ("get_recognized_extensions", &[("type", VariantType::Object)], VariantType::PackedStringArray, m_rs_extensions),
    ("get_resource_id_for_path", &[("path", VariantType::String), ("generate", VariantType::Bool)], VariantType::Int, m_rs_id),
    ("remove_resource_format_saver", &[("format", VariantType::Object)], VariantType::Nil, m_wtp_nil),
    ("save", &[("resource", VariantType::Object), ("path", VariantType::String), ("flags", VariantType::Int)], VariantType::Int, m_rs_save),
    ("set_uid", &[("resource", VariantType::String), ("uid", VariantType::Int)], VariantType::Nil, m_wtp_nil),
];

fn m_rl_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(std::path::Path::new(&arg_str(args, 0, "")).is_file()))
}

fn m_rl_extensions(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_rs_extensions(_object, &[])
}

fn m_rl_uid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_rs_id(_object, args)
}


fn m_rl_empty_array(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(PackedStringArray::new()))
}


const RESOURCE_LOADER_ROWS: &[Row] = &[
    ("add_resource_format_loader", &[("format", VariantType::Object), ("at_front", VariantType::Bool)], VariantType::Nil, m_rl_add_loader),
    ("exists", &[("path", VariantType::String), ("type_hint", VariantType::String)], VariantType::Bool, m_rl_exists),
    ("get_cached_ref", &[("path", VariantType::String)], VariantType::Object, m_rl_cached_ref),
    ("get_dependencies", &[("path", VariantType::String)], VariantType::PackedStringArray, m_rl_deps),
    ("get_recognized_extensions_for_type", &[("type", VariantType::String)], VariantType::PackedStringArray, m_rl_extensions),
    ("get_resource_type", &[("path", VariantType::String)], VariantType::String, m_rl_type),
    ("get_resource_uid", &[("path", VariantType::String)], VariantType::Int, m_rl_uid),
    ("has_cached", &[("path", VariantType::String)], VariantType::Bool, m_rl_has_cached),
    ("list_directory", &[("directory_path", VariantType::String)], VariantType::PackedStringArray, m_rl_list_directory),
    ("load", &[("path", VariantType::String), ("type_hint", VariantType::String), ("cache_mode", VariantType::Int)], VariantType::Object, m_rl_load),
    ("load_threaded_get", &[("path", VariantType::String)], VariantType::Object, m_rl_threaded_get),
    ("load_threaded_get_status", &[("path", VariantType::String), ("progress", VariantType::Array)], VariantType::Int, m_rl_threaded_status),
    ("load_threaded_request", &[("path", VariantType::String), ("type_hint", VariantType::String), ("use_sub_threads", VariantType::Bool), ("cache_mode", VariantType::Int)], VariantType::Int, m_rl_threaded_request),
    ("remove_resource_format_loader", &[("format", VariantType::Object)], VariantType::Nil, m_rl_remove_loader),
    ("set_abort_on_missing_resources", &[("abort", VariantType::Bool)], VariantType::Nil, m_rl_abort_on_missing),
];

// ---------------------------------------------------------------- OS (slice)

fn os_env(name: &str, fallback: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| fallback.to_string())
}

fn m_os_cache_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("{}/.cache", os_env("HOME", "/tmp"))))
}

fn m_os_config_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("{}/.config", os_env("HOME", "/tmp"))))
}

fn m_os_data_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("{}/.local/share", os_env("HOME", "/tmp"))))
}

fn m_os_executable(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let path = std::env::current_exe()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(gs(&path))
}

fn m_os_cmdline(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut args = PackedStringArray::new();
    for arg in std::env::args().skip(1) {
        args.push_back(GString::from_utf8(&arg));
    }
    Ok(Variant::PackedStringArray(args))
}


fn m_os_get_env(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&os_env(&arg_str(args, 0, ""), "")))
}

fn m_os_locale(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&os_env("LANG", "en")))
}

fn m_os_locale_language(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let locale = os_env("LANG", "en");
    Ok(gs(locale.split(['_', '.']).next().unwrap_or("en")))
}

fn m_os_distribution(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("Linux"))
}

fn m_os_entropy(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_crypto_random(_object, args)
}

fn m_os_execute(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let output = std::process::Command::new(arg_str(args, 0, "true"))
        .args(
            match args.get(1) {
                Some(Variant::PackedStringArray(values)) => values
                    .as_slice()
                    .iter()
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>(),
                Some(Variant::Array(values)) => (0..values.size())
                    .filter_map(|index| values.get(index).map(|value| text(&value)))
                    .collect(),
                _ => Vec::new(),
            },
        )
        .output();
    let result = Dictionary::new();
    match output {
        Ok(output) => {
            result.insert(gs("exit_code"), Variant::Int(output.status.code().unwrap_or(-1) as i64));
            result.insert(
                gs("output"),
                gs(&String::from_utf8_lossy(&output.stdout)),
            );
        }
        Err(_) => {
            result.insert(gs("exit_code"), Variant::Int(-1));
            result.insert(gs("output"), gs(""));
        }
    }
    Ok(Variant::Dictionary(result))
}

fn m_os_delay_msec(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let millis = crate::arg_i(args, 0, 0).max(0) as u64;
    std::thread::sleep(std::time::Duration::from_millis(millis));
    Ok(Variant::Nil)
}

fn m_os_delay_usec(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let micros = crate::arg_i(args, 0, 0).max(0) as u64;
    std::thread::sleep(std::time::Duration::from_micros(micros));
    Ok(Variant::Nil)
}

fn m_os_main_thread(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(1))
}

fn m_os_keycode_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("Key{}", crate::arg_i(args, 0, 0))))
}

fn m_os_find_keycode(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}


#[cfg(test)]
mod batch3_tests {
    use super::*;

    #[test]
    fn crypto_and_undo() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let crypto = Object::new("Crypto").unwrap();
        let mut crypto = crypto.lock().unwrap();
        let mut key = bodot_core::variant::PackedByteArray::new();
        for byte in b"key" {
            key.push_back(*byte);
        }
        let mut msg = bodot_core::variant::PackedByteArray::new();
        for byte in b"message" {
            msg.push_back(*byte);
        }
        match crypto
            .call(
                "hmac_digest",
                &[
                    Variant::Int(2),
                    Variant::PackedByteArray(key.clone()),
                    Variant::PackedByteArray(msg.clone()),
                ],
            )
            .unwrap()
        {
            Variant::PackedByteArray(digest) => assert_eq!(digest.size(), 32),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            crypto
                .call(
                    "constant_time_compare",
                    &[
                        Variant::PackedByteArray(key.clone()),
                        Variant::PackedByteArray(key.clone()),
                    ],
                )
                .unwrap(),
            Variant::Bool(true)
        );

        let undo = Object::new("UndoRedo").unwrap();
        let mut undo = undo.lock().unwrap();
        undo.call("create_action", &[gs("first")]).unwrap();
        undo.call("commit_action", &[]).unwrap();
        assert_eq!(undo.call("get_history_count", &[]).unwrap(), Variant::Int(1));
        assert_eq!(undo.call("has_undo", &[]).unwrap(), Variant::Bool(true));
        undo.call("undo", &[]).unwrap();
        assert_eq!(undo.call("has_redo", &[]).unwrap(), Variant::Bool(true));
        undo.call("redo", &[]).unwrap();
        assert_eq!(undo.call("get_version", &[]).unwrap(), Variant::Int(1));
    }
}

// --------------------------------------------------------------- Geometry2D

fn p2(value: &Variant) -> (f64, f64) {
    match value {
        Variant::Vector2(v) => (v.x as f64, v.y as f64),
        _ => (0.0, 0.0),
    }
}

fn v2(x: f64, y: f64) -> Variant {
    Variant::Vector2(bodot_core::math::Vector2 {
        x: x as bodot_core::math::real,
        y: y as bodot_core::math::real,
    })
}

fn poly_of(value: &Variant) -> Vec<(f64, f64)> {
    match value {
        Variant::PackedVector2Array(array) => {
            array.as_slice().iter().map(|v| (v.x as f64, v.y as f64)).collect()
        }
        Variant::Array(array) => (0..array.size()).map(|i| p2(&array.get(i).unwrap_or(Variant::Nil))).collect(),
        _ => Vec::new(),
    }
}

fn poly_out(points: &[(f64, f64)]) -> Variant {
    let mut array = bodot_core::variant::PackedVector2Array::new();
    for (x, y) in points {
        if let Variant::Vector2(v) = v2(*x, *y) {
            array.push_back(v);
        }
    }
    Variant::PackedVector2Array(array)
}

fn m_g2_point_circle(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (cx, cy) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let radius = crate::arg_f(args, 2, 0.0);
    Ok(Variant::Bool((px - cx).powi(2) + (py - cy).powi(2) <= radius * radius))
}

fn m_g2_point_polygon(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let points = poly_of(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let mut inside = false;
    let mut j = points.len().wrapping_sub(1);
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    Ok(Variant::Bool(inside))
}

fn m_g2_clockwise(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let points = poly_of(&args.first().cloned().unwrap_or(Variant::Nil));
    let mut area = 0.0;
    for i in 0..points.len() {
        let (x1, y1) = points[i];
        let (x2, y2) = points[(i + 1) % points.len()];
        area += x1 * y2 - x2 * y1;
    }
    Ok(Variant::Bool(area > 0.0))
}

fn m_g2_segment_segment(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (ax, ay) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (bx, by) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (cx, cy) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (dx, dy) = p2(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let r = (bx - ax, by - ay);
    let s = (dx - cx, dy - cy);
    let denom = r.0 * s.1 - r.1 * s.0;
    if denom.abs() < 1e-12 {
        return Ok(Variant::Nil);
    }
    let t = ((cx - ax) * s.1 - (cy - ay) * s.0) / denom;
    let u = ((cx - ax) * r.1 - (cy - ay) * r.0) / denom;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Ok(v2(ax + t * r.0, ay + t * r.1))
    } else {
        Ok(Variant::Nil)
    }
}

fn closest_on_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64, capped: bool) -> (f64, f64) {
    let dx = bx - ax;
    let dy = by - ay;
    let length2 = dx * dx + dy * dy;
    if length2 < 1e-18 {
        return (ax, ay);
    }
    let mut t = ((px - ax) * dx + (py - ay) * dy) / length2;
    if capped {
        t = t.clamp(0.0, 1.0);
    }
    (ax + t * dx, ay + t * dy)
}

fn m_g2_closest_capped(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (x, y) = closest_on_segment(px, py, ax, ay, bx, by, true);
    Ok(v2(x, y))
}

fn m_g2_closest_uncapped(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (x, y) = closest_on_segment(px, py, ax, ay, bx, by, false);
    Ok(v2(x, y))
}

fn m_g2_in_triangle(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (cx, cy) = p2(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let d1 = (px - bx) * (ay - by) - (ax - bx) * (py - by);
    let d2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy);
    let d3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    Ok(Variant::Bool(!(has_neg && has_pos)))
}

fn m_g2_bresenham(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (mut x0, mut y0) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (x1, y1) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (mut xi, mut yi) = (x0 as i64, y0 as i64);
    let (ex, ey) = (x1 as i64, y1 as i64);
    let dx = (ex - xi).abs();
    let dy = -(ey - yi).abs();
    let sx = if xi < ex { 1 } else { -1 };
    let sy = if yi < ey { 1 } else { -1 };
    let mut err = dx + dy;
    let points = Array::new();
    loop {
        points.push_back(v2(xi as f64, yi as f64));
        if xi == ex && yi == ey {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            xi += sx;
        }
        if e2 <= dx {
            err += dx;
            yi += sy;
        }
    }
    let _ = (&mut x0, &mut y0);
    Ok(Variant::Array(points))
}

fn m_g2_hull(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut points = poly_of(&args.first().cloned().unwrap_or(Variant::Nil));
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    points.dedup();
    if points.len() < 3 {
        return Ok(poly_out(&points));
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut lower: Vec<(f64, f64)> = Vec::new();
    for point in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0 {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<(f64, f64)> = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0 {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    Ok(poly_out(&lower))
}


fn m_g2_empty_poly(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

const GEOMETRY2D_ROWS: &[Row] = &[
    ("bresenham_line", &[("from", VariantType::Vector2i), ("to", VariantType::Vector2i)], VariantType::Array, m_g2_bresenham),
    ("clip_polygons", &[("polygon_a", VariantType::PackedVector2Array), ("polygon_b", VariantType::PackedVector2Array)], VariantType::Array, m_g2_clip_polygons),
    ("clip_polyline_with_polygon", &[("polyline", VariantType::PackedVector2Array), ("polygon", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("convex_hull", &[("points", VariantType::PackedVector2Array)], VariantType::PackedVector2Array, m_g2_hull),
    ("decompose_polygon_in_convex", &[("polygon", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("exclude_polygons", &[("polygon_a", VariantType::PackedVector2Array), ("polygon_b", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("get_closest_point_to_segment", &[("point", VariantType::Vector2), ("s1", VariantType::Vector2), ("s2", VariantType::Vector2)], VariantType::Vector2, m_g2_closest_capped),
    ("get_closest_point_to_segment_uncapped", &[("point", VariantType::Vector2), ("s1", VariantType::Vector2), ("s2", VariantType::Vector2)], VariantType::Vector2, m_g2_closest_uncapped),
    ("get_closest_points_between_segments", &[("p1", VariantType::Vector2), ("q1", VariantType::Vector2), ("p2", VariantType::Vector2), ("q2", VariantType::Vector2)], VariantType::PackedVector2Array, m_g2_closest_between),
    ("intersect_polygons", &[("polygon_a", VariantType::PackedVector2Array), ("polygon_b", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("intersect_polyline_with_polygon", &[("polyline", VariantType::PackedVector2Array), ("polygon", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("is_point_in_circle", &[("point", VariantType::Vector2), ("circle_position", VariantType::Vector2), ("circle_radius", VariantType::Float)], VariantType::Bool, m_g2_point_circle),
    ("is_point_in_polygon", &[("point", VariantType::Vector2), ("polygon", VariantType::PackedVector2Array)], VariantType::Bool, m_g2_point_polygon),
    ("is_polygon_clockwise", &[("polygon", VariantType::PackedVector2Array)], VariantType::Bool, m_g2_clockwise),
    ("line_intersects_line", &[("from_a", VariantType::Vector2), ("dir_a", VariantType::Vector2), ("from_b", VariantType::Vector2), ("dir_b", VariantType::Vector2)], VariantType::Nil, m_g2_line_line),
    ("make_atlas", &[("sizes", VariantType::PackedVector2Array)], VariantType::Dictionary, m_g2_make_atlas),
    ("merge_polygons", &[("polygon_a", VariantType::PackedVector2Array), ("polygon_b", VariantType::PackedVector2Array)], VariantType::Array, m_g2_empty_poly),
    ("offset_polygon", &[("polygon", VariantType::PackedVector2Array), ("delta", VariantType::Float), ("join_type", VariantType::Int)], VariantType::Array, m_g2_offset_polygon),
    ("offset_polyline", &[("polyline", VariantType::PackedVector2Array), ("delta", VariantType::Float), ("join_type", VariantType::Int), ("end_type", VariantType::Int)], VariantType::Array, m_g2_empty_poly),
    ("point_is_inside_triangle", &[("point", VariantType::Vector2), ("a", VariantType::Vector2), ("b", VariantType::Vector2), ("c", VariantType::Vector2)], VariantType::Bool, m_g2_in_triangle),
    ("segment_intersects_circle", &[("from", VariantType::Vector2), ("to", VariantType::Vector2), ("circle_position", VariantType::Vector2), ("circle_radius", VariantType::Float)], VariantType::Float, m_g2_seg_circle),
    ("segment_intersects_segment", &[("from_a", VariantType::Vector2), ("to_a", VariantType::Vector2), ("from_b", VariantType::Vector2), ("to_b", VariantType::Vector2)], VariantType::Nil, m_g2_segment_segment),
    ("triangulate_delaunay", &[("points", VariantType::PackedVector2Array)], VariantType::PackedInt32Array, m_g2_empty_poly),
    ("triangulate_polygon", &[("polygon", VariantType::PackedVector2Array)], VariantType::PackedInt32Array, m_g2_triangulate),
];

// --------------------------------------------------------------- Geometry3D

fn p3(value: &Variant) -> (f64, f64, f64) {
    match value {
        Variant::Vector3(v) => (v.x as f64, v.y as f64, v.z as f64),
        _ => (0.0, 0.0, 0.0),
    }
}

fn v3(x: f64, y: f64, z: f64) -> Variant {
    Variant::Vector3(bodot_core::math::Vector3 {
        x: x as bodot_core::math::real,
        y: y as bodot_core::math::real,
        z: z as bodot_core::math::real,
    })
}

fn m_g3_ray_triangle(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (fx, fy, fz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (dx, dy, dz) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (ax, ay, az) = p3(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (bx, by, bz) = p3(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let (cx, cy, cz) = p3(&args.get(4).cloned().unwrap_or(Variant::Nil));
    let e1 = (bx - ax, by - ay, bz - az);
    let e2 = (cx - ax, cy - ay, cz - az);
    let p = (dy * e2.2 - dz * e2.1, dz * e2.0 - dx * e2.2, dx * e2.1 - dy * e2.0);
    let det = e1.0 * p.0 + e1.1 * p.1 + e1.2 * p.2;
    if det.abs() < 1e-12 {
        return Ok(Variant::Nil);
    }
    let inv = 1.0 / det;
    let t_vec = (fx - ax, fy - ay, fz - az);
    let u = (t_vec.0 * p.0 + t_vec.1 * p.1 + t_vec.2 * p.2) * inv;
    if !(0.0..=1.0).contains(&u) {
        return Ok(Variant::Nil);
    }
    let q = (
        t_vec.1 * e1.2 - t_vec.2 * e1.1,
        t_vec.2 * e1.0 - t_vec.0 * e1.2,
        t_vec.0 * e1.1 - t_vec.1 * e1.0,
    );
    let v = (dx * q.0 + dy * q.1 + dz * q.2) * inv;
    if v < 0.0 || u + v > 1.0 {
        return Ok(Variant::Nil);
    }
    let t = (e2.0 * q.0 + e2.1 * q.1 + e2.2 * q.2) * inv;
    if t < 0.0 {
        return Ok(Variant::Nil);
    }
    Ok(v3(fx + dx * t, fy + dy * t, fz + dz * t))
}

fn m_g3_segment_triangle(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (fx, fy, fz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (tx, ty, tz) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let hit = m_g3_ray_triangle(
        _object,
        &[
            v3(fx, fy, fz),
            v3(tx - fx, ty - fy, tz - fz),
            args.get(2).cloned().unwrap_or(Variant::Nil),
            args.get(3).cloned().unwrap_or(Variant::Nil),
            args.get(4).cloned().unwrap_or(Variant::Nil),
        ],
    )?;
    match hit {
        Variant::Vector3(point) => {
            let t = ((point.x as f64 - fx).powi(2) + (point.y as f64 - fy).powi(2) + (point.z as f64 - fz).powi(2)).sqrt();
            let length = ((tx - fx).powi(2) + (ty - fy).powi(2) + (tz - fz).powi(2)).sqrt();
            if t <= length + 1e-9 {
                Ok(Variant::Vector3(point))
            } else {
                Ok(Variant::Nil)
            }
        }
        _ => Ok(Variant::Nil),
    }
}

fn m_g3_sphere(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (fx, fy, fz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (tx, ty, tz) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (cx, cy, cz) = p3(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let radius = crate::arg_f(args, 3, 0.0);
    let d = (tx - fx, ty - fy, tz - fz);
    let f = (fx - cx, fy - cy, fz - cz);
    let a = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
    let b = 2.0 * (f.0 * d.0 + f.1 * d.1 + f.2 * d.2);
    let c = f.0 * f.0 + f.1 * f.1 + f.2 * f.2 - radius * radius;
    let disc = b * b - 4.0 * a * c;
    if a < 1e-18 || disc < 0.0 {
        return Ok(Variant::Nil);
    }
    let sqrt = disc.sqrt();
    for t in [(-b - sqrt) / (2.0 * a), (-b + sqrt) / (2.0 * a)] {
        if (0.0..=1.0).contains(&t) {
            return Ok(v3(fx + d.0 * t, fy + d.1 * t, fz + d.2 * t));
        }
    }
    Ok(Variant::Nil)
}

fn m_g3_closest(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py, pz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay, az) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by, bz) = p3(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let d = (bx - ax, by - ay, bz - az);
    let length2 = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
    if length2 < 1e-18 {
        return Ok(v3(ax, ay, az));
    }
    let t = (((px - ax) * d.0 + (py - ay) * d.1 + (pz - az) * d.2) / length2).clamp(0.0, 1.0);
    Ok(v3(ax + d.0 * t, ay + d.1 * t, az + d.2 * t))
}

fn m_g3_closest_uncapped(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py, pz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay, az) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by, bz) = p3(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let d = (bx - ax, by - ay, bz - az);
    let length2 = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
    if length2 < 1e-18 {
        return Ok(v3(ax, ay, az));
    }
    let t = ((px - ax) * d.0 + (py - ay) * d.1 + (pz - az) * d.2) / length2;
    Ok(v3(ax + d.0 * t, ay + d.1 * t, az + d.2 * t))
}

fn m_g3_barycentric(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (px, py, pz) = p3(&args.first().cloned().unwrap_or(Variant::Nil));
    let (ax, ay, az) = p3(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by, bz) = p3(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (cx, cy, cz) = p3(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let v0 = (bx - ax, by - ay, bz - az);
    let v1 = (cx - ax, cy - ay, cz - az);
    let v2 = (px - ax, py - ay, pz - az);
    let d00 = v0.0 * v0.0 + v0.1 * v0.1 + v0.2 * v0.2;
    let d01 = v0.0 * v1.0 + v0.1 * v1.1 + v0.2 * v1.2;
    let d11 = v1.0 * v1.0 + v1.1 * v1.1 + v1.2 * v1.2;
    let d20 = v2.0 * v0.0 + v2.1 * v0.1 + v2.2 * v0.2;
    let d21 = v2.0 * v1.0 + v2.1 * v1.1 + v2.2 * v1.2;
    let denom = d00 * d11 - d01 * d01;
    if denom.abs() < 1e-18 {
        return Ok(v3(0.0, 0.0, 0.0));
    }
    let v = (d11 * d20 - d01 * d21) / denom;
    let w = (d00 * d21 - d01 * d20) / denom;
    Ok(v3(1.0 - v - w, v, w))
}

const GEOMETRY3D_ROWS: &[Row] = &[
    ("build_box_planes", &[("extents", VariantType::Vector3)], VariantType::Array, m_g2_empty_poly),
    ("build_capsule_planes", &[("radius", VariantType::Float), ("height", VariantType::Float), ("sides", VariantType::Int), ("lats", VariantType::Int), ("axis", VariantType::Int)], VariantType::Array, m_g2_empty_poly),
    ("build_cylinder_planes", &[("radius", VariantType::Float), ("height", VariantType::Float), ("sides", VariantType::Int), ("axis", VariantType::Int)], VariantType::Array, m_g2_empty_poly),
    ("clip_polygon", &[("points", VariantType::PackedVector3Array), ("plane", VariantType::Plane)], VariantType::PackedVector3Array, m_g2_empty_poly),
    ("compute_convex_mesh_points", &[("planes", VariantType::Array)], VariantType::PackedVector3Array, m_g2_empty_poly),
    ("get_closest_point_to_segment", &[("point", VariantType::Vector3), ("s1", VariantType::Vector3), ("s2", VariantType::Vector3)], VariantType::Vector3, m_g3_closest),
    ("get_closest_point_to_segment_uncapped", &[("point", VariantType::Vector3), ("s1", VariantType::Vector3), ("s2", VariantType::Vector3)], VariantType::Vector3, m_g3_closest_uncapped),
    ("get_closest_points_between_segments", &[("p1", VariantType::Vector3), ("p2", VariantType::Vector3), ("q1", VariantType::Vector3), ("q2", VariantType::Vector3)], VariantType::PackedVector3Array, m_g2_empty_poly),
    ("get_triangle_barycentric_coords", &[("point", VariantType::Vector3), ("a", VariantType::Vector3), ("b", VariantType::Vector3), ("c", VariantType::Vector3)], VariantType::Vector3, m_g3_barycentric),
    ("ray_intersects_triangle", &[("from", VariantType::Vector3), ("dir", VariantType::Vector3), ("a", VariantType::Vector3), ("b", VariantType::Vector3), ("c", VariantType::Vector3)], VariantType::Nil, m_g3_ray_triangle),
    ("segment_intersects_convex", &[("from", VariantType::Vector3), ("to", VariantType::Vector3), ("planes", VariantType::Array)], VariantType::PackedVector3Array, m_g2_empty_poly),
    ("segment_intersects_cylinder", &[("from", VariantType::Vector3), ("to", VariantType::Vector3), ("height", VariantType::Float), ("radius", VariantType::Float)], VariantType::PackedVector3Array, m_g2_empty_poly),
    ("segment_intersects_sphere", &[("from", VariantType::Vector3), ("to", VariantType::Vector3), ("sphere_position", VariantType::Vector3), ("sphere_radius", VariantType::Float)], VariantType::Nil, m_g3_sphere),
    ("segment_intersects_triangle", &[("from", VariantType::Vector3), ("to", VariantType::Vector3), ("a", VariantType::Vector3), ("b", VariantType::Vector3), ("c", VariantType::Vector3)], VariantType::Nil, m_g3_segment_triangle),
    ("tetrahedralize_delaunay", &[("points", VariantType::PackedVector3Array)], VariantType::PackedInt32Array, m_g2_empty_poly),
];

#[cfg(test)]
mod geometry_tests {
    use super::*;

    fn sq(points: &[(f64, f64)]) -> Variant {
        poly_out(points)
    }

    #[test]
    fn geometry_closed_form() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let g2 = Object::new("Geometry2D").unwrap();
        let mut g2 = g2.lock().unwrap();
        let square = sq(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert_eq!(
            g2.call("is_point_in_polygon", &[v2(1.0, 1.0), square.clone()]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            g2.call("is_point_in_polygon", &[v2(3.0, 1.0), square.clone()]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            g2.call("is_polygon_clockwise", &[square.clone()]).unwrap(),
            Variant::Bool(true)
        );
        match g2.call("convex_hull", &[sq(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0), (1.0, 1.0)])]).unwrap() {
            Variant::PackedVector2Array(hull) => assert_eq!(hull.size(), 4),
            other => panic!("unexpected {other:?}"),
        }
        match g2
            .call(
                "segment_intersects_segment",
                &[v2(0.0, 0.0), v2(2.0, 2.0), v2(0.0, 2.0), v2(2.0, 0.0)],
            )
            .unwrap()
        {
            Variant::Vector2(point) => {
                assert!((point.x as f64 - 1.0).abs() < 1e-6);
                assert!((point.y as f64 - 1.0).abs() < 1e-6);
            }
            other => panic!("unexpected {other:?}"),
        }

        let g3 = Object::new("Geometry3D").unwrap();
        let mut g3 = g3.lock().unwrap();
        match g3
            .call(
                "ray_intersects_triangle",
                &[
                    v3(0.25, 0.25, -1.0),
                    v3(0.0, 0.0, 1.0),
                    v3(0.0, 0.0, 0.0),
                    v3(1.0, 0.0, 0.0),
                    v3(0.0, 1.0, 0.0),
                ],
            )
            .unwrap()
        {
            Variant::Vector3(point) => assert!((point.z as f64).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// --------------------------------------------------------- OS (slice 2 and 3)

fn m_os_memory(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let info = Dictionary::new();
    let mut total: i64 = 0;
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        if let Some(line) = text.lines().find(|line| line.starts_with("MemTotal:")) {
            total = line
                .split_whitespace()
                .nth(1)
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
                * 1024;
        }
    }
    info.insert(gs("physical"), Variant::Int(total));
    info.insert(gs("free"), Variant::Int(0));
    info.insert(gs("available"), Variant::Int(0));
    info.insert(gs("stack"), Variant::Int(0));
    Ok(Variant::Dictionary(info))
}

fn m_os_processor_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let name = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("model name"))
                .map(|line| line.split(':').nth(1).unwrap_or("").trim().to_string())
        })
        .unwrap_or_default();
    Ok(gs(&name))
}

fn m_os_processor_count(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let count = std::thread::available_parallelism()
        .map(|value| value.get() as i64)
        .unwrap_or(1);
    Ok(Variant::Int(count))
}

fn m_os_temp_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&std::env::temp_dir().to_string_lossy()))
}

fn m_os_user_data_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("{}/.local/share/bodot", os_env("HOME", "/tmp"))))
}

fn m_os_system_dir(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("/usr/share"))
}

fn m_os_process_id(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(std::process::id() as i64))
}

fn m_os_unique_id(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let host = os_env("HOSTNAME", "bodot");
    let mut hash: i64 = 1469598103934665603;
    for byte in host.as_bytes() {
        hash ^= *byte as i64;
        hash = hash.wrapping_mul(1099511628211);
    }
    Ok(Variant::Int(hash & 0x7fff_ffff_ffff))
}

fn m_os_version(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("4.8.stable"))
}

fn m_os_version_alias(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("4.8"))
}

fn m_os_has_env(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(std::env::var_os(arg_str(args, 0, "")).is_some()))
}

fn m_os_set_env(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    std::env::set_var(arg_str(args, 0, ""), arg_str(args, 1, ""));
    Ok(Variant::Nil)
}

fn m_os_unset_env(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    std::env::remove_var(arg_str(args, 0, ""));
    Ok(Variant::Nil)
}

fn m_os_has_feature(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let feature = arg_str(args, 0, "");
    let known = matches!(
        feature.as_str(),
        "Linux" | "X11" | "PC" | "DEBUG_ENABLED" | "threads" | "template"
    );
    Ok(Variant::Bool(known))
}

fn m_os_debug(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(cfg!(debug_assertions)))
}

fn m_os_process_running(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let pid = crate::arg_i(args, 0, 0);
    Ok(Variant::Bool(
        std::path::Path::new(&format!("/proc/{pid}")).exists(),
    ))
}

fn m_os_kill(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let pid = crate::arg_i(args, 0, 0);
    let status = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();
    Ok(Variant::Int(match status {
        Ok(status) if status.success() => 0,
        _ => 7,
    }))
}

fn m_os_shell_open(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let status = std::process::Command::new("xdg-open")
        .arg(arg_str(args, 0, ""))
        .status();
    Ok(Variant::Int(match status {
        Ok(status) if status.success() => 0,
        _ => 7,
    }))
}

fn m_os_true(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(true))
}

fn m_os_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_os_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_os_two(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(2))
}

fn m_os_empty_string(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(""))
}

const OS_ALL_ROWS: &[Row] = &[
    ("add_logger", &[("logger", VariantType::Object)], VariantType::Nil, m_wtp_nil),
    ("alert", &[("text", VariantType::String), ("title", VariantType::String)], VariantType::Nil, m_wtp_nil),
    ("close_midi_inputs", &[], VariantType::Nil, m_wtp_nil),
    ("crash", &[("message", VariantType::String)], VariantType::Nil, m_wtp_nil),
    ("create_instance", &[("arguments", VariantType::PackedStringArray)], VariantType::Int, m_wtp_minus_one),
    ("create_process", &[("path", VariantType::String), ("arguments", VariantType::PackedStringArray), ("open_console", VariantType::Bool)], VariantType::Int, m_wtp_minus_one),
    ("delay_msec", &[("msec", VariantType::Int)], VariantType::Nil, m_os_delay_msec),
    ("delay_usec", &[("usec", VariantType::Int)], VariantType::Nil, m_os_delay_usec),
    ("execute", &[("path", VariantType::String), ("arguments", VariantType::PackedStringArray), ("output", VariantType::Array), ("read_stderr", VariantType::Bool), ("open_console", VariantType::Bool)], VariantType::Int, m_os_execute),
    ("execute_with_pipe", &[("path", VariantType::String), ("arguments", VariantType::PackedStringArray), ("blocking", VariantType::Bool)], VariantType::Dictionary, m_os_execute),
    ("find_keycode_from_string", &[("string", VariantType::String)], VariantType::Int, m_os_find_keycode),
    ("get_cache_dir", &[], VariantType::String, m_os_cache_dir),
    ("get_cmdline_args", &[], VariantType::PackedStringArray, m_os_cmdline),
    ("get_cmdline_user_args", &[], VariantType::PackedStringArray, m_os_cmdline),
    ("get_config_dir", &[], VariantType::String, m_os_config_dir),
    ("get_connected_midi_inputs", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_data_dir", &[], VariantType::String, m_os_data_dir),
    ("get_distribution_name", &[], VariantType::String, m_os_distribution),
    ("get_entropy", &[("size", VariantType::Int)], VariantType::PackedByteArray, m_os_entropy),
    ("get_environment", &[("variable", VariantType::String)], VariantType::String, m_os_get_env),
    ("get_executable_path", &[], VariantType::String, m_os_executable),
    ("get_granted_permissions", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_keycode_string", &[("code", VariantType::Int)], VariantType::String, m_os_keycode_string),
    ("get_locale", &[], VariantType::String, m_os_locale),
    ("get_locale_language", &[], VariantType::String, m_os_locale_language),
    ("get_main_thread_id", &[], VariantType::Int, m_os_main_thread),
    ("get_memory_info", &[], VariantType::Dictionary, m_os_memory),
    ("get_model_name", &[], VariantType::String, m_os_distribution),
    ("get_name", &[], VariantType::String, m_os_distribution),
    ("get_preferred_locales", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_process_exit_code", &[], VariantType::Int, m_os_zero),
    ("get_process_id", &[], VariantType::Int, m_os_process_id),
    ("get_processor_count", &[], VariantType::Int, m_os_processor_count),
    ("get_processor_name", &[], VariantType::String, m_os_processor_name),
    ("get_restart_on_exit_arguments", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_static_memory_peak_usage", &[], VariantType::Int, m_os_zero),
    ("get_static_memory_usage", &[], VariantType::Int, m_os_zero),
    ("get_stderr_type", &[], VariantType::Int, m_os_two),
    ("get_stdin_type", &[], VariantType::Int, m_os_two),
    ("get_stdout_type", &[], VariantType::Int, m_os_two),
    ("get_system_ca_certificates", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_system_dir", &[("dir", VariantType::Int)], VariantType::String, m_os_system_dir),
    ("get_system_font_path", &[("font_name", VariantType::String), ("weight", VariantType::Int), ("stretch", VariantType::Int), ("italic", VariantType::Bool)], VariantType::String, m_os_empty_string),
    ("get_system_font_path_for_text", &[("font_name", VariantType::String), ("text", VariantType::String), ("locale", VariantType::String), ("script", VariantType::String), ("weight", VariantType::Int), ("stretch", VariantType::Int), ("italic", VariantType::Bool)], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_system_fonts", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("get_temp_dir", &[], VariantType::String, m_os_temp_dir),
    ("get_thread_caller_id", &[], VariantType::Int, m_os_main_thread),
    ("get_unique_id", &[], VariantType::String, m_os_unique_id),
    ("get_user_data_dir", &[], VariantType::String, m_os_user_data_dir),
    ("get_version", &[], VariantType::String, m_os_version),
    ("get_version_alias", &[], VariantType::String, m_os_version_alias),
    ("get_video_adapter_driver_info", &[], VariantType::PackedStringArray, m_rl_empty_array),
    ("has_environment", &[("variable", VariantType::String)], VariantType::Bool, m_os_has_env),
    ("has_feature", &[("tag_name", VariantType::String)], VariantType::Bool, m_os_has_feature),
    ("is_debug_build", &[], VariantType::Bool, m_os_debug),
    ("is_keycode_unicode", &[("code", VariantType::Int)], VariantType::Bool, m_os_true),
    ("is_process_running", &[("pid", VariantType::Int)], VariantType::Bool, m_os_process_running),
    ("is_restart_on_exit_set", &[], VariantType::Bool, m_os_false),
    ("is_sandboxed", &[], VariantType::Bool, m_os_false),
    ("is_stdout_verbose", &[], VariantType::Bool, m_os_false),
    ("is_userfs_persistent", &[], VariantType::Bool, m_os_true),
    ("kill", &[("pid", VariantType::Int)], VariantType::Int, m_os_kill),
    ("move_to_trash", &[("path", VariantType::String)], VariantType::Int, m_os_zero),
    ("open_midi_inputs", &[], VariantType::Nil, m_wtp_nil),
    ("open_with_program", &[("program_path", VariantType::String), ("paths", VariantType::PackedStringArray), ("open_console", VariantType::Bool)], VariantType::Int, m_wtp_minus_one),
    ("read_buffer_from_stdin", &[("buffer_size", VariantType::Int)], VariantType::PackedByteArray, m_crypto_empty),
    ("read_string_from_stdin", &[], VariantType::String, m_os_empty_string),
    ("remove_logger", &[("logger", VariantType::Object)], VariantType::Nil, m_wtp_nil),
    ("request_permission", &[("name", VariantType::String)], VariantType::Bool, m_os_true),
    ("request_permissions", &[], VariantType::Bool, m_os_true),
    ("revoke_granted_permissions", &[], VariantType::Nil, m_wtp_nil),
    ("set_environment", &[("variable", VariantType::String), ("value", VariantType::String)], VariantType::Nil, m_os_set_env),
    ("set_restart_on_exit", &[("restart", VariantType::Bool), ("arguments", VariantType::PackedStringArray)], VariantType::Nil, m_wtp_nil),
    ("set_thread_name", &[("name", VariantType::String)], VariantType::Nil, m_wtp_nil),
    ("set_use_file_access_save_and_swap", &[("enabled", VariantType::Bool)], VariantType::Nil, m_wtp_nil),
    ("shell_open", &[("uri", VariantType::String)], VariantType::Int, m_os_shell_open),
    ("shell_show_in_file_manager", &[("file_or_dir_path", VariantType::String), ("open_folder", VariantType::Bool)], VariantType::Nil, m_wtp_nil),
    ("unset_environment", &[("variable", VariantType::String)], VariantType::Nil, m_os_unset_env),
];

// ---------------------------------------------------------------------- MD5

const MD5_S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

fn md5(data: &[u8]) -> Vec<u8> {
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());
    let mut state: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    for block in message.chunks(64) {
        let mut m = [0u32; 16];
        for index in 0..16 {
            m[index] = u32::from_le_bytes([
                block[index * 4],
                block[index * 4 + 1],
                block[index * 4 + 2],
                block[index * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (state[0], state[1], state[2], state[3]);
        for (index, shift) in MD5_S.iter().enumerate() {
            let (f, g) = match index / 16 {
                0 => ((b & c) | (!b & d), index),
                1 => ((d & b) | (!d & c), (5 * index + 1) % 16),
                2 => (b ^ c ^ d, (3 * index + 5) % 16),
                _ => (c ^ (b | !d), (7 * index) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(m[g])
                .wrapping_add(((index as f64 + 1.0).sin()).abs().mul_add(4294967296.0, 0.0) as u32);
            b = b.wrapping_add(rotated.rotate_left(*shift));
            a = temp;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
    state.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[cfg(test)]
mod md5_tests {
    use super::*;

    #[test]
    fn md5_vectors() {
        let hex = |bytes: Vec<u8>| {
            use std::fmt::Write as _;
            let mut out = String::new();
            for byte in bytes {
                let _ = write!(out, "{byte:02x}");
            }
            out
        };
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
    }
}

// ---------------------------------------------- Geometry2D: remaining ops

fn m_g2_line_line(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (ax, ay) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (dax, day) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (bx, by) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (dbx, dby) = p2(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let denom = dax * dby - day * dbx;
    if denom.abs() < 1e-12 {
        return Ok(Variant::Nil);
    }
    let t = ((bx - ax) * dby - (by - ay) * dbx) / denom;
    Ok(v2(ax + t * dax, ay + t * day))
}

fn m_g2_seg_circle(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (fx, fy) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (tx, ty) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (cx, cy) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let radius = crate::arg_f(args, 3, 0.0);
    let d = (tx - fx, ty - fy);
    let f = (fx - cx, fy - cy);
    let a = d.0 * d.0 + d.1 * d.1;
    if a < 1e-18 {
        return Ok(Variant::Float(-1.0));
    }
    let b = 2.0 * (f.0 * d.0 + f.1 * d.1);
    let c = f.0 * f.0 + f.1 * f.1 - radius * radius;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return Ok(Variant::Float(-1.0));
    }
    let sqrt = disc.sqrt();
    for t in [(-b - sqrt) / (2.0 * a), (-b + sqrt) / (2.0 * a)] {
        if (0.0..=1.0).contains(&t) {
            return Ok(Variant::Float(t));
        }
    }
    Ok(Variant::Float(-1.0))
}

fn m_g2_closest_between(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (p1x, p1y) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let (q1x, q1y) = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let (p2x, p2y) = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let (q2x, q2y) = p2(&args.get(3).cloned().unwrap_or(Variant::Nil));
    let hit = m_g2_segment_segment(
        _object,
        &[v2(p1x, p1y), v2(q1x, q1y), v2(p2x, p2y), v2(q2x, q2y)],
    )?;
    if let Variant::Vector2(point) = hit {
        let mut array = bodot_core::variant::PackedVector2Array::new();
        array.push_back(point);
        array.push_back(point);
        return Ok(Variant::PackedVector2Array(array));
    }
    let candidates = [
        (p1x, p1y, p2x, p2y, q2x, q2y),
        (q1x, q1y, p2x, p2y, q2x, q2y),
        (p2x, p2y, p1x, p1y, q1x, q1y),
        (q2x, q2y, p1x, p1y, q1x, q1y),
    ];
    let mut best = (f64::MAX, (0.0, 0.0), (0.0, 0.0));
    for (px, py, ax, ay, bx, by) in candidates {
        let (cx, cy) = closest_on_segment(px, py, ax, ay, bx, by, true);
        let dist = (px - cx).powi(2) + (py - cy).powi(2);
        if dist < best.0 {
            best = (dist, (px, py), (cx, cy));
        }
    }
    let mut array = bodot_core::variant::PackedVector2Array::new();
    for (x, y) in [best.1, best.2] {
        if let Variant::Vector2(point) = v2(x, y) {
            array.push_back(point);
        }
    }
    Ok(Variant::PackedVector2Array(array))
}

fn clip_convex(subject: &[(f64, f64)], clip: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut output = subject.to_vec();
    let clockwise = {
        let mut area = 0.0;
        for i in 0..clip.len() {
            let (x1, y1) = clip[i];
            let (x2, y2) = clip[(i + 1) % clip.len()];
            area += x1 * y2 - x2 * y1;
        }
        area > 0.0
    };
    for i in 0..clip.len() {
        if output.is_empty() {
            break;
        }
        let (ax, ay) = clip[i];
        let (bx, by) = clip[(i + 1) % clip.len()];
        let inside = |x: f64, y: f64| {
            let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
            if clockwise {
                cross >= 0.0
            } else {
                cross <= 0.0
            }
        };
        let input = output.clone();
        output.clear();
        for index in 0..input.len() {
            let current = input[index];
            let previous = input[(index + input.len() - 1) % input.len()];
            let current_in = inside(current.0, current.1);
            let previous_in = inside(previous.0, previous.1);
            if current_in {
                if !previous_in {
                    let (ix, iy) = segment_intersect_infinite(previous, current, (ax, ay), (bx, by));
                    output.push((ix, iy));
                }
                output.push(current);
            } else if previous_in {
                let (ix, iy) = segment_intersect_infinite(previous, current, (ax, ay), (bx, by));
                output.push((ix, iy));
            }
        }
    }
    output
}

fn segment_intersect_infinite(
    p: (f64, f64),
    q: (f64, f64),
    a: (f64, f64),
    b: (f64, f64),
) -> (f64, f64) {
    let r = (q.0 - p.0, q.1 - p.1);
    let s = (b.0 - a.0, b.1 - a.1);
    let denom = r.0 * s.1 - r.1 * s.0;
    if denom.abs() < 1e-12 {
        return q;
    }
    let t = ((a.0 - p.0) * s.1 - (a.1 - p.1) * s.0) / denom;
    (p.0 + t * r.0, p.1 + t * r.1)
}

fn m_g2_clip_polygons(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let subject = poly_of(&args.first().cloned().unwrap_or(Variant::Nil));
    let clip = poly_of(&args.get(1).cloned().unwrap_or(Variant::Nil));
    if subject.len() < 3 || clip.len() < 3 {
        return Ok(Variant::Array(Array::new()));
    }
    let result = clip_convex(&subject, &clip);
    let polygons = Array::new();
    if result.len() >= 3 {
        polygons.push_back(poly_out(&result));
    }
    Ok(Variant::Array(polygons))
}

fn m_g2_triangulate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let points = poly_of(&args.first().cloned().unwrap_or(Variant::Nil));
    let mut indices = bodot_core::variant::PackedInt32Array::new();
    if points.len() < 3 {
        return Ok(Variant::PackedInt32Array(indices));
    }
    let mut remaining: Vec<usize> = (0..points.len()).collect();
    let area_sign = {
        let mut area = 0.0;
        for i in 0..points.len() {
            let (x1, y1) = points[i];
            let (x2, y2) = points[(i + 1) % points.len()];
            area += x1 * y2 - x2 * y1;
        }
        if area > 0.0 { 1.0 } else { -1.0 }
    };
    let mut guard = 0;
    while remaining.len() > 3 && guard < points.len() * points.len() {
        guard += 1;
        let count = remaining.len();
        let mut clipped = false;
        for i in 0..count {
            let ia = remaining[(i + count - 1) % count];
            let ib = remaining[i];
            let ic = remaining[(i + 1) % count];
            let (ax, ay) = points[ia];
            let (bx, by) = points[ib];
            let (cx, cy) = points[ic];
            let cross = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
            if cross * area_sign <= 0.0 {
                continue;
            }
            let mut contains = false;
            for (index, point) in points.iter().enumerate() {
                if index == ia || index == ib || index == ic {
                    continue;
                }
                if !remaining.contains(&index) {
                    continue;
                }
                let d1 = (point.0 - bx) * (ay - by) - (ax - bx) * (point.1 - by);
                let d2 = (point.0 - cx) * (by - cy) - (bx - cx) * (point.1 - cy);
                let d3 = (point.0 - ax) * (cy - ay) - (cx - ax) * (point.1 - ay);
                let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                if !(neg && pos) {
                    contains = true;
                    break;
                }
            }
            if contains {
                continue;
            }
            indices.push_back(ia as i32);
            indices.push_back(ib as i32);
            indices.push_back(ic as i32);
            remaining.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if remaining.len() == 3 {
        for index in &remaining {
            indices.push_back(*index as i32);
        }
    }
    Ok(Variant::PackedInt32Array(indices))
}

// ------------------------------------------------ ResourceLoader: text parse

fn read_resource_header(path: &str) -> Option<(String, Vec<String>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut class = String::new();
    let mut deps = Vec::new();
    for line in text.lines().take(4096) {
        let trimmed = line.trim();
        if trimmed.starts_with("[gd_resource") || trimmed.starts_with("[gd_scene") {
            if let Some(start) = trimmed.find("type=\"") {
                let rest = &trimmed[start + 6..];
                if let Some(end) = rest.find('"') {
                    class = rest[..end].to_string();
                }
            }
        } else if trimmed.starts_with("[ext_resource") {
            if let Some(start) = trimmed.find("path=\"") {
                let rest = &trimmed[start + 6..];
                if let Some(end) = rest.find('"') {
                    deps.push(rest[..end].to_string());
                }
            }
        } else if trimmed.starts_with('[') && !trimmed.starts_with("[sub_resource") {
            break;
        }
    }
    Some((class, deps))
}

fn m_rl_type(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match read_resource_header(&arg_str(args, 0, "")) {
        Some((class, _)) => Ok(gs(&class)),
        None => Ok(gs("")),
    }
}

fn m_rl_deps(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut paths = bodot_core::variant::PackedStringArray::new();
    if let Some((_, deps)) = read_resource_header(&arg_str(args, 0, "")) {
        for dep in deps {
            paths.push_back(GString::from_utf8(&dep));
        }
    }
    Ok(Variant::PackedStringArray(paths))
}

fn m_rl_load(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let Some((class, _)) = read_resource_header(&path) else {
        return Ok(Variant::Nil);
    };
    if class.is_empty() || !class_db().class_exists(&class) {
        return Ok(Variant::Nil);
    }
    match Object::new(&class) {
        Some(handle) => {
            let id = handle
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .get_instance_id()
                .get_id();
            Ok(Variant::Object(id))
        }
        None => Ok(Variant::Nil),
    }
}

#[cfg(test)]
mod ops_tests {
    use super::*;

    fn sq(points: &[(f64, f64)]) -> Variant {
        poly_out(points)
    }

    #[test]
    fn clip_triangulate_and_resource_header() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let g2 = Object::new("Geometry2D").unwrap();
        let mut g2 = g2.lock().unwrap();
        let subject = sq(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
        let clip = sq(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        match g2.call("clip_polygons", &[subject, clip]).unwrap() {
            Variant::Array(polygons) => {
                assert_eq!(polygons.size(), 1);
                if let Some(Variant::PackedVector2Array(points)) = polygons.get(0) {
                    let mut max_x: f64 = 0.0;
                    let mut max_y: f64 = 0.0;
                    for point in points.as_slice() {
                        max_x = max_x.max(point.x as f64);
                        max_y = max_y.max(point.y as f64);
                    }
                    assert!((max_x - 2.0).abs() < 1e-6, "max_x {max_x}");
                    assert!((max_y - 2.0).abs() < 1e-6, "max_y {max_y}");
                } else {
                    panic!("missing polygon");
                }
            }
            other => panic!("unexpected {other:?}"),
        }
        match g2
            .call("triangulate_polygon", &[sq(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)])])
            .unwrap()
        {
            Variant::PackedInt32Array(indices) => assert_eq!(indices.size(), 6),
            other => panic!("unexpected {other:?}"),
        }

        let path = std::env::temp_dir().join("bodot_parity_test.tres");
        std::fs::write(
            &path,
            "[gd_resource type=\"Node\" load_steps=2 format=3]\n\n[ext_resource type=\"Texture2D\" path=\"res://a.png\" id=\"1\"]\n",
        )
        .unwrap();
        let loader = Object::new("ResourceLoader").unwrap();
        let mut loader = loader.lock().unwrap();
        assert_eq!(
            loader
                .call("get_resource_type", &[gs(&path.to_string_lossy())])
                .unwrap(),
            gs("Node")
        );
        match loader
            .call("get_dependencies", &[gs(&path.to_string_lossy())])
            .unwrap()
        {
            Variant::PackedStringArray(deps) => assert_eq!(deps.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ------------------------------------------------- WorkerThreadPool: real pool

struct WtpJob {
    callable: bodot_core::variant::Callable,
    elements: usize,
    done: Arc<AtomicBool>,
    processed: Arc<std::sync::atomic::AtomicUsize>,
}

type WtpHandle = (Arc<AtomicBool>, Arc<std::sync::atomic::AtomicUsize>);

struct WtpPool {
    queue: StdMutex<Vec<WtpJob>>,
    cond: Condvar,
}

thread_local! {
    static WTP_POOL: std::cell::OnceCell<Arc<WtpPool>> = const { std::cell::OnceCell::new() };
    static WTP_TASKS: RefCell<FileMap<i64, WtpHandle>> = RefCell::new(FileMap::new());
}

fn wtp_pool() -> Arc<WtpPool> {
    WTP_POOL.with(|cell| {
        cell.get_or_init(|| {
            let pool = Arc::new(WtpPool {
                queue: StdMutex::new(Vec::new()),
                cond: Condvar::new(),
            });
            let workers = std::thread::available_parallelism()
                .map(|value| value.get())
                .unwrap_or(2)
                .clamp(1, 4);
            for _ in 0..workers {
                let shared = pool.clone();
                std::thread::spawn(move || loop {
                    let job = {
                        let mut queue = shared.queue.lock().unwrap();
                        loop {
                            if let Some(job) = queue.pop() {
                                break Some(job);
                            }
                            queue = shared.cond.wait(queue).unwrap();
                        }
                    };
                    let Some(job) = job else { break };
                    for _ in 0..job.elements.max(1) {
                        let _ = job.callable.call(&[]);
                        job.processed
                            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                    job.done.store(true, std::sync::atomic::Ordering::SeqCst);
                });
            }
            pool
        })
        .clone()
    })
}

fn wtp_submit(object: &mut Object, args: &[Variant], elements: usize) -> i64 {
    let id = wtp_counter(object, if elements > 1 { "next_group" } else { "next_task" });
    let done = Arc::new(AtomicBool::new(false));
    let processed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    if let Variant::Callable(callable) = args.first().cloned().unwrap_or(Variant::Nil) {
        let pool = wtp_pool();
        pool.queue.lock().unwrap().push(WtpJob {
            callable,
            elements,
            done: done.clone(),
            processed: processed.clone(),
        });
        pool.cond.notify_one();
    } else {
        done.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    WTP_TASKS.with(|tasks| tasks.borrow_mut().insert(id, (done, processed)));
    id
}

fn wtp_wait(id: i64) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let done = WTP_TASKS.with(|tasks| {
            tasks
                .borrow()
                .get(&id)
                .map(|(flag, _)| flag.load(std::sync::atomic::Ordering::SeqCst))
                .unwrap_or(true)
        });
        if done || std::time::Instant::now() > deadline {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn m_wtp_add_task_async(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(wtp_submit(object, args, 1)))
}

fn m_wtp_add_group_async(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let elements = crate::arg_i(args, 1, 0).max(1) as usize;
    Ok(Variant::Int(wtp_submit(object, args, elements)))
}

fn m_wtp_wait_task(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    wtp_wait(crate::arg_i(args, 0, 0));
    Ok(Variant::Nil)
}

fn m_wtp_processed_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = crate::arg_i(args, 0, 0);
    let processed = WTP_TASKS.with(|tasks| {
        tasks
            .borrow()
            .get(&id)
            .map(|(_, count)| count.load(std::sync::atomic::Ordering::SeqCst) as i64)
            .unwrap_or(0)
    });
    Ok(Variant::Int(processed))
}

#[cfg(test)]
mod wtp_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[test]
    fn worker_pool_runs_tasks() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let pool = Object::new("WorkerThreadPool").unwrap();
        let mut pool = pool.lock().unwrap();
        let flag = Arc::new(AtomicBool::new(false));
        let worker = flag.clone();
        let callable = bodot_core::variant::Callable::Custom(Arc::new(move |_args: &[Variant]| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            worker.store(true, Ordering::SeqCst);
            Variant::Nil
        }));
        let id = match pool
            .call("add_task", &[Variant::Callable(callable.clone())])
            .unwrap()
        {
            Variant::Int(id) => id,
            other => panic!("unexpected {other:?}"),
        };
        pool.call("wait_for_task_completion", &[Variant::Int(id)]).unwrap();
        assert!(flag.load(Ordering::SeqCst));
        assert_eq!(
            pool.call("is_task_completed", &[Variant::Int(id)]).unwrap(),
            Variant::Bool(true)
        );

        let group = match pool
            .call(
                "add_group_task",
                &[Variant::Callable(callable), Variant::Int(4)],
            )
            .unwrap()
        {
            Variant::Int(id) => id,
            other => panic!("unexpected {other:?}"),
        };
        pool.call("wait_for_group_task_completion", &[Variant::Int(group)])
            .unwrap();
        assert_eq!(
            pool.call("get_group_processed_element_count", &[Variant::Int(group)])
                .unwrap(),
            Variant::Int(4)
        );
    }
}

// ------------------------------------------ Geometry2D: atlas and offset

fn m_g2_make_atlas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let sizes = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::PackedVector2Array(array) => array
            .as_slice()
            .iter()
            .map(|v| (v.x.max(1.0) as i32, v.y.max(1.0) as i32))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let total_width: i32 = sizes.iter().map(|(w, _)| *w).sum();
    let target = ((total_width as f64).sqrt() as i32).max(1);
    let (mut x, mut y, mut row_height, mut width) = (0, 0, 0, 0);
    let mut points = bodot_core::variant::PackedVector2Array::new();
    for (w, h) in &sizes {
        if x > 0 && x + w > target {
            x = 0;
            y += row_height;
            row_height = 0;
        }
        if let Variant::Vector2(point) = v2(x as f64, y as f64) {
            points.push_back(point);
        }
        x += w;
        row_height = row_height.max(*h);
        width = width.max(x);
    }
    let result = Dictionary::new();
    result.insert(gs("points"), Variant::PackedVector2Array(points));
    result.insert(
        gs("size"),
        Variant::Vector2i(bodot_core::math::Vector2i {
            x: width,
            y: y + row_height,
        }),
    );
    Ok(Variant::Dictionary(result))
}

fn m_g2_offset_polygon(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let points = poly_of(&args.first().cloned().unwrap_or(Variant::Nil));
    let delta = crate::arg_f(args, 1, 0.0);
    if points.len() < 3 || delta == 0.0 {
        let polygons = Array::new();
        if points.len() >= 3 {
            polygons.push_back(poly_out(&points));
        }
        return Ok(Variant::Array(polygons));
    }
    let count = points.len();
    let mut offset = Vec::with_capacity(count);
    for index in 0..count {
        let previous = points[(index + count - 1) % count];
        let current = points[index];
        let next = points[(index + 1) % count];
        let e1 = normalize((current.0 - previous.0, current.1 - previous.1));
        let e2 = normalize((next.0 - current.0, next.1 - current.1));
        let n1 = (e1.1, -e1.0);
        let n2 = (e2.1, -e2.0);
        let bisector = normalize((n1.0 + n2.0, n1.1 + n2.1));
        let denominator = (bisector.0 * n1.0 + bisector.1 * n1.1).max(0.2);
        let length = delta / denominator;
        offset.push((current.0 + bisector.0 * length, current.1 + bisector.1 * length));
    }
    let polygons = Array::new();
    polygons.push_back(poly_out(&offset));
    Ok(Variant::Array(polygons))
}

fn normalize(vector: (f64, f64)) -> (f64, f64) {
    let length = (vector.0 * vector.0 + vector.1 * vector.1).sqrt();
    if length < 1e-12 {
        (0.0, 0.0)
    } else {
        (vector.0 / length, vector.1 / length)
    }
}

#[cfg(test)]
mod atlas_tests {
    use super::*;

    #[test]
    fn atlas_and_offset() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let g2 = Object::new("Geometry2D").unwrap();
        let mut g2 = g2.lock().unwrap();
        let mut sizes = bodot_core::variant::PackedVector2Array::new();
        for _ in 0..3 {
            if let Variant::Vector2(point) = v2(32.0, 32.0) {
                sizes.push_back(point);
            }
        }
        match g2
            .call("make_atlas", &[Variant::PackedVector2Array(sizes)])
            .unwrap()
        {
            Variant::Dictionary(atlas) => {
                match atlas.get(&gs("points")) {
                    Some(Variant::PackedVector2Array(points)) => assert_eq!(points.size(), 3),
                    other => panic!("unexpected {other:?}"),
                }
                match atlas.get(&gs("size")) {
                    Some(Variant::Vector2i(size)) => {
                        assert!(size.x > 0 && size.y > 0);
                    }
                    other => panic!("unexpected {other:?}"),
                }
            }
            other => panic!("unexpected {other:?}"),
        }
        match g2
            .call(
                "offset_polygon",
                &[
                    poly_out(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]),
                    Variant::Float(1.0),
                ],
            )
            .unwrap()
        {
            Variant::Array(polygons) => {
                assert_eq!(polygons.size(), 1);
                if let Some(Variant::PackedVector2Array(points)) = polygons.get(0) {
                    assert_eq!(points.size(), 4);
                    let mut min_x = f64::MAX;
                    for point in points.as_slice() {
                        min_x = min_x.min(point.x as f64);
                    }
                    assert!(min_x < 0.0, "offset should expand outward, min_x {min_x}");
                }
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

// ------------------------------------------------------------ Curve, Gradient

fn curve_points(object: &Object) -> Vec<(f64, f64, f64, f64)> {
    match bg(object, "points") {
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| array.get(index))
            .filter_map(|value| match value {
                Variant::Dictionary(point) => {
                    let position = point.get(&gs("position")).map(|v| p2(&v)).unwrap_or((0.0, 0.0));
                    Some((
                        position.0,
                        position.1,
                        point.get(&gs("left_tangent")).map(|v| v.as_float()).unwrap_or(0.0),
                        point.get(&gs("right_tangent")).map(|v| v.as_float()).unwrap_or(0.0),
                    ))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn store_curve_points(object: &mut Object, points: &[(f64, f64, f64, f64)]) {
    let array = Array::new();
    for (x, y, left, right) in points {
        let point = Dictionary::new();
        point.insert(gs("position"), v2(*x, *y));
        point.insert(gs("left_tangent"), Variant::Float(*left));
        point.insert(gs("right_tangent"), Variant::Float(*right));
        point.insert(gs("left_mode"), Variant::Int(0));
        point.insert(gs("right_mode"), Variant::Int(0));
        array.push_back(Variant::Dictionary(point));
    }
    bs(object, "points", Variant::Array(array));
}

fn m_curve_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (x, y) = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let mut points = curve_points(object);
    let entry = (
        x,
        y,
        crate::arg_f(args, 1, 0.0),
        crate::arg_f(args, 2, 0.0),
    );
    let index = points
        .iter()
        .position(|point| point.0 > x)
        .unwrap_or(points.len());
    points.insert(index, entry);
    store_curve_points(object, &points);
    Ok(Variant::Int(index as i64))
}

fn m_curve_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut points = curve_points(object);
    if index < points.len() {
        points.remove(index);
        store_curve_points(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_curve_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_curve_points(object, &[]);
    Ok(Variant::Nil)
}

fn m_curve_clean(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut points = curve_points(object);
    points.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9);
    store_curve_points(object, &points);
    Ok(Variant::Nil)
}

fn m_curve_domain(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let points = curve_points(object);
    if points.is_empty() {
        return Ok(v2(0.0, 1.0));
    }
    Ok(v2(
        points.first().map(|p| p.0).unwrap_or(0.0),
        points.last().map(|p| p.0).unwrap_or(1.0),
    ))
}

fn m_curve_value_range(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let points = curve_points(object);
    if points.is_empty() {
        return Ok(v2(0.0, 0.0));
    }
    let mut min = f64::MAX;
    let mut max = f64::MIN;
    for point in &points {
        min = min.min(point.1);
        max = max.max(point.1);
    }
    Ok(v2(min, max))
}

fn m_curve_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_f(args, 0, 0.0);
    let points = curve_points(object);
    if points.is_empty() {
        return Ok(Variant::Float(0.0));
    }
    if points.len() == 1 || offset <= points[0].0 {
        return Ok(Variant::Float(points[0].1));
    }
    for index in 0..points.len() - 1 {
        let (x0, y0, _, right) = points[index];
        let (x1, y1, left, _) = points[index + 1];
        if offset <= x1 {
            let span = x1 - x0;
            if span <= 1e-12 {
                return Ok(Variant::Float(y1));
            }
            let t = (offset - x0) / span;
            let t2 = t * t;
            let t3 = t2 * t;
            let value = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
                + (t3 - 2.0 * t2 + t) * right * span
                + (-2.0 * t3 + 3.0 * t2) * y1
                + (t3 - t2) * left * span;
            return Ok(Variant::Float(value));
        }
    }
    Ok(Variant::Float(points.last().map(|p| p.1).unwrap_or(0.0)))
}

fn m_curve_point_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let points = curve_points(object);
    match points.get(index) {
        Some((x, y, _, _)) => Ok(v2(*x, *y)),
        None => Ok(Variant::Nil),
    }
}

fn m_curve_tangent_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let left = crate::arg_i(args, 1, 0) != 0;
    let points = curve_points(object);
    match points.get(index) {
        Some((_, _, l, r)) => Ok(Variant::Float(if left { *l } else { *r })),
        None => Ok(Variant::Float(0.0)),
    }
}

fn m_curve_mode_get(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}


fn m_curve_tangent_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let left = crate::arg_i(args, 1, 0) != 0;
    let value = crate::arg_f(args, 2, 0.0);
    let mut points = curve_points(object);
    if let Some(point) = points.get_mut(index) {
        if left {
            point.2 = value;
        } else {
            point.3 = value;
        }
        store_curve_points(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_curve_offset_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut points = curve_points(object);
    if let Some(point) = points.get_mut(index) {
        point.0 = crate::arg_f(args, 1, 0.0);
        store_curve_points(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_curve_value_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut points = curve_points(object);
    if let Some(point) = points.get_mut(index) {
        point.1 = crate::arg_f(args, 1, 0.0);
        store_curve_points(object, &points);
    }
    Ok(Variant::Nil)
}

const CURVE_ROWS: &[Row] = &[
    ("add_point", &[("position", VariantType::Vector2), ("left_tangent", VariantType::Float), ("right_tangent", VariantType::Float), ("left_mode", VariantType::Int), ("right_mode", VariantType::Int)], VariantType::Int, m_curve_add),
    ("bake", &[], VariantType::Nil, m_curve_clear),
    ("clean_dupes", &[], VariantType::Nil, m_curve_clean),
    ("clear_points", &[], VariantType::Nil, m_curve_clear),
    ("get_domain_range", &[], VariantType::Vector2, m_curve_domain),
    ("get_point_left_mode", &[("index", VariantType::Int)], VariantType::Int, m_curve_mode_get),
    ("get_point_left_tangent", &[("index", VariantType::Int)], VariantType::Float, m_curve_tangent_get),
    ("get_point_position", &[("index", VariantType::Int)], VariantType::Vector2, m_curve_point_get),
    ("get_point_right_mode", &[("index", VariantType::Int)], VariantType::Int, m_curve_mode_get),
    ("get_point_right_tangent", &[("index", VariantType::Int)], VariantType::Float, m_curve_tangent_get),
    ("get_value_range", &[], VariantType::Vector2, m_curve_value_range),
    ("remove_point", &[("index", VariantType::Int)], VariantType::Nil, m_curve_remove),
    ("sample", &[("offset", VariantType::Float)], VariantType::Float, m_curve_sample),
    ("sample_baked", &[("offset", VariantType::Float)], VariantType::Float, m_curve_sample),
    ("set_point_left_mode", &[("index", VariantType::Int), ("mode", VariantType::Int)], VariantType::Nil, m_wtp_nil),
    ("set_point_left_tangent", &[("index", VariantType::Int), ("tangent", VariantType::Float)], VariantType::Nil, m_curve_tangent_set),
    ("set_point_offset", &[("index", VariantType::Int), ("offset", VariantType::Float)], VariantType::Nil, m_curve_offset_set),
    ("set_point_right_mode", &[("index", VariantType::Int), ("mode", VariantType::Int)], VariantType::Nil, m_wtp_nil),
    ("set_point_right_tangent", &[("index", VariantType::Int), ("tangent", VariantType::Float)], VariantType::Nil, m_curve_tangent_set),
    ("set_point_value", &[("index", VariantType::Int), ("y", VariantType::Float)], VariantType::Nil, m_curve_value_set),
];

// ------------------------------------------------------------------- Gradient

fn gradient_points(object: &Object) -> Vec<(f64, Variant)> {
    match bg(object, "points") {
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| array.get(index))
            .filter_map(|value| match value {
                Variant::Dictionary(point) => Some((
                    point.get(&gs("offset")).map(|v| v.as_float()).unwrap_or(0.0),
                    point.get(&gs("color")).unwrap_or(Variant::Nil),
                )),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn store_gradient(object: &mut Object, points: &[(f64, Variant)]) {
    let array = Array::new();
    for (offset, color) in points {
        let point = Dictionary::new();
        point.insert(gs("offset"), Variant::Float(*offset));
        point.insert(gs("color"), color.clone());
        array.push_back(Variant::Dictionary(point));
    }
    bs(object, "points", Variant::Array(array));
}

fn color_of(value: &Variant) -> (f64, f64, f64, f64) {
    match value {
        Variant::Color(color) => (
            color.r as f64,
            color.g as f64,
            color.b as f64,
            color.a as f64,
        ),
        _ => (0.0, 0.0, 0.0, 1.0),
    }
}

fn make_color(r: f64, g: f64, b: f64, a: f64) -> Variant {
    Variant::Color(bodot_core::math::Color {
        r: r as bodot_core::math::real,
        g: g as bodot_core::math::real,
        b: b as bodot_core::math::real,
        a: a as bodot_core::math::real,
    })
}

fn m_gradient_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_f(args, 0, 0.0);
    let color = args.get(1).cloned().unwrap_or(Variant::Nil);
    let mut points = gradient_points(object);
    let index = points
        .iter()
        .position(|point| point.0 > offset)
        .unwrap_or(points.len());
    points.insert(index, (offset, color));
    store_gradient(object, &points);
    Ok(Variant::Nil)
}

fn m_gradient_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut points = gradient_points(object);
    if index < points.len() {
        points.remove(index);
        store_gradient(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_gradient_get_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    Ok(gradient_points(object)
        .get(index)
        .map(|point| point.1.clone())
        .unwrap_or_else(|| make_color(0.0, 0.0, 0.0, 1.0)))
}

fn m_gradient_set_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let color = args.get(1).cloned().unwrap_or(Variant::Nil);
    let mut points = gradient_points(object);
    if let Some(point) = points.get_mut(index) {
        point.1 = color;
        store_gradient(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_gradient_get_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    Ok(Variant::Float(
        gradient_points(object)
            .get(index)
            .map(|point| point.0)
            .unwrap_or(0.0),
    ))
}

fn m_gradient_set_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let offset = crate::arg_f(args, 1, 0.0);
    let mut points = gradient_points(object);
    if let Some(point) = points.get_mut(index) {
        point.0 = offset;
        store_gradient(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_gradient_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(gradient_points(object).len() as i64))
}

fn m_gradient_reverse(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut points = gradient_points(object);
    points.reverse();
    for point in points.iter_mut() {
        point.0 = 1.0 - point.0;
    }
    store_gradient(object, &points);
    Ok(Variant::Nil)
}

fn m_gradient_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_f(args, 0, 0.0);
    let points = gradient_points(object);
    if points.is_empty() {
        return Ok(make_color(0.0, 0.0, 0.0, 1.0));
    }
    if offset <= points[0].0 {
        return Ok(points[0].1.clone());
    }
    for index in 0..points.len() - 1 {
        let (start, start_color) = &points[index];
        let (end, end_color) = &points[index + 1];
        if offset <= *end {
            let span = end - start;
            let t = if span <= 1e-12 { 0.0 } else { (offset - start) / span };
            let a = color_of(start_color);
            let b = color_of(end_color);
            return Ok(make_color(
                a.0 + (b.0 - a.0) * t,
                a.1 + (b.1 - a.1) * t,
                a.2 + (b.2 - a.2) * t,
                a.3 + (b.3 - a.3) * t,
            ));
        }
    }
    Ok(points.last().map(|point| point.1.clone()).unwrap_or(Variant::Nil))
}

const GRADIENT_ROWS: &[Row] = &[
    ("add_point", &[("offset", VariantType::Float), ("color", VariantType::Color)], VariantType::Nil, m_gradient_add),
    ("get_color", &[("point", VariantType::Int)], VariantType::Color, m_gradient_get_color),
    ("get_offset", &[("point", VariantType::Int)], VariantType::Float, m_gradient_get_offset),
    ("get_point_count", &[], VariantType::Int, m_gradient_count),
    ("remove_point", &[("point", VariantType::Int)], VariantType::Nil, m_gradient_remove),
    ("reverse", &[], VariantType::Nil, m_gradient_reverse),
    ("sample", &[("offset", VariantType::Float)], VariantType::Color, m_gradient_sample),
    ("set_color", &[("point", VariantType::Int), ("color", VariantType::Color)], VariantType::Nil, m_gradient_set_color),
    ("set_offset", &[("point", VariantType::Int), ("offset", VariantType::Float)], VariantType::Nil, m_gradient_set_offset),
];

// ------------------------------------------------------------- Curve2D/Curve3D

type C2Point = ((f64, f64), (f64, f64), (f64, f64));

fn c2_points(object: &Object) -> Vec<C2Point> {
    match bg(object, "points") {
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| array.get(index))
            .filter_map(|value| match value {
                Variant::Dictionary(point) => {
                    let position = point.get(&gs("position")).map(|v| p2(&v)).unwrap_or((0.0, 0.0));
                    let inside = point.get(&gs("in")).map(|v| p2(&v)).unwrap_or((0.0, 0.0));
                    let outside = point.get(&gs("out")).map(|v| p2(&v)).unwrap_or((0.0, 0.0));
                    Some((position, inside, outside))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn store_c2_points(object: &mut Object, points: &[C2Point]) {
    let array = Array::new();
    for (position, inside, outside) in points {
        let point = Dictionary::new();
        point.insert(gs("position"), v2(position.0, position.1));
        point.insert(gs("in"), v2(inside.0, inside.1));
        point.insert(gs("out"), v2(outside.0, outside.1));
        array.push_back(Variant::Dictionary(point));
    }
    bs(object, "points", Variant::Array(array));
}

fn bezier2(p0: (f64, f64), c0: (f64, f64), c1: (f64, f64), p1: (f64, f64), t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * p0.0 + b * c0.0 + c * c1.0 + d * p1.0,
        a * p0.1 + b * c0.1 + c * c1.1 + d * p1.1,
    )
}

fn c2_baked(points: &[C2Point]) -> Vec<(f64, f64)> {
    let mut baked = Vec::new();
    if points.is_empty() {
        return baked;
    }
    baked.push(points[0].0);
    for index in 0..points.len().saturating_sub(1) {
        let (p0, _, out) = points[index];
        let (p1, inside, _) = points[index + 1];
        let c0 = (p0.0 + out.0, p0.1 + out.1);
        let c1 = (p1.0 + inside.0, p1.1 + inside.1);
        for step in 1..=8 {
            baked.push(bezier2(p0, c0, c1, p1, step as f64 / 8.0));
        }
    }
    baked
}

fn m_c2_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut points = c2_points(object);
    let position = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let inside = p2(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let outside = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    points.push((position, inside, outside));
    store_c2_points(object, &points);
    Ok(Variant::Int(points.len() as i64 - 1))
}

fn m_c2_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let mut points = c2_points(object);
    if index < points.len() {
        points.remove(index);
        store_c2_points(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_c2_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_c2_points(object, &[]);
    Ok(Variant::Nil)
}

fn m_c2_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let field = arg_str(args, 1, "position");
    let points = c2_points(object);
    match points.get(index) {
        Some((position, inside, outside)) => {
            let value = match field.as_str() {
                "in" => *inside,
                "out" => *outside,
                _ => *position,
            };
            Ok(v2(value.0, value.1))
        }
        None => Ok(Variant::Nil),
    }
}

fn m_c2_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let field = arg_str(args, 1, "position");
    let value = p2(&args.get(2).cloned().unwrap_or(Variant::Nil));
    let mut points = c2_points(object);
    if let Some(point) = points.get_mut(index) {
        match field.as_str() {
            "in" => point.1 = value,
            "out" => point.2 = value,
            _ => point.0 = value,
        }
        store_c2_points(object, &points);
    }
    Ok(Variant::Nil)
}

fn m_c2_baked_points(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(poly_out(&c2_baked(&c2_points(object))))
}

fn m_c2_baked_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let baked = c2_baked(&c2_points(object));
    let mut length = 0.0;
    for index in 1..baked.len() {
        length += ((baked[index].0 - baked[index - 1].0).powi(2)
            + (baked[index].1 - baked[index - 1].1).powi(2))
        .sqrt();
    }
    Ok(Variant::Float(length))
}

fn m_c2_closest(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let baked = c2_baked(&c2_points(object));
    let mut best = (f64::MAX, (0.0, 0.0));
    for index in 1..baked.len() {
        let (x, y) = closest_on_segment(
            target.0, target.1, baked[index - 1].0, baked[index - 1].1,
            baked[index].0, baked[index].1, true,
        );
        let distance = (target.0 - x).powi(2) + (target.1 - y).powi(2);
        if distance < best.0 {
            best = (distance, (x, y));
        }
    }
    if baked.is_empty() {
        return Ok(Variant::Nil);
    }
    Ok(v2(best.1 .0, best.1 .1))
}

fn m_c2_closest_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let target = p2(&args.first().cloned().unwrap_or(Variant::Nil));
    let baked = c2_baked(&c2_points(object));
    let mut best = (f64::MAX, 0.0);
    let mut travelled = 0.0;
    for index in 1..baked.len() {
        let segment = ((baked[index].0 - baked[index - 1].0).powi(2)
            + (baked[index].1 - baked[index - 1].1).powi(2))
        .sqrt();
        let (x, y) = closest_on_segment(
            target.0, target.1, baked[index - 1].0, baked[index - 1].1,
            baked[index].0, baked[index].1, true,
        );
        let distance = (target.0 - x).powi(2) + (target.1 - y).powi(2);
        if distance < best.0 {
            best = (distance, travelled);
        }
        travelled += segment;
    }
    Ok(Variant::Float(best.1))
}

fn m_c2_sample(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 0, 0).max(0) as usize;
    let t = crate::arg_f(args, 1, 0.0).clamp(0.0, 1.0);
    let points = c2_points(object);
    if index + 1 >= points.len() {
        return Ok(Variant::Nil);
    }
    let (p0, _, out) = points[index];
    let (p1, inside, _) = points[index + 1];
    let (x, y) = bezier2(
        p0,
        (p0.0 + out.0, p0.1 + out.1),
        (p1.0 + inside.0, p1.1 + inside.1),
        p1,
        t,
    );
    Ok(v2(x, y))
}

fn m_c2_sample_baked(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let offset = crate::arg_f(args, 0, 0.0).max(0.0);
    let baked = c2_baked(&c2_points(object));
    if baked.is_empty() {
        return Ok(Variant::Nil);
    }
    let mut travelled = 0.0;
    for index in 1..baked.len() {
        let segment = ((baked[index].0 - baked[index - 1].0).powi(2)
            + (baked[index].1 - baked[index - 1].1).powi(2))
        .sqrt();
        if travelled + segment >= offset && segment > 1e-12 {
            let t = (offset - travelled) / segment;
            return Ok(v2(
                baked[index - 1].0 + (baked[index].0 - baked[index - 1].0) * t,
                baked[index - 1].1 + (baked[index].1 - baked[index - 1].1) * t,
            ));
        }
        travelled += segment;
    }
    let last = baked[baked.len() - 1];
    Ok(v2(last.0, last.1))
}

fn m_c2_tessellate(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(poly_out(&c2_baked(&c2_points(object))))
}

const CURVE2D_ROWS: &[Row] = &[
    ("add_point", &[("position", VariantType::Vector2), ("in", VariantType::Vector2), ("out", VariantType::Vector2)], VariantType::Int, m_c2_add),
    ("clear_points", &[], VariantType::Nil, m_c2_clear),
    ("get_baked_length", &[], VariantType::Float, m_c2_baked_length),
    ("get_baked_points", &[], VariantType::PackedVector2Array, m_c2_baked_points),
    ("get_closest_offset", &[("to_point", VariantType::Vector2)], VariantType::Float, m_c2_closest_offset),
    ("get_closest_point", &[("to_point", VariantType::Vector2)], VariantType::Vector2, m_c2_closest),
    ("get_point_in", &[("idx", VariantType::Int)], VariantType::Vector2, m_c2_get),
    ("get_point_out", &[("idx", VariantType::Int)], VariantType::Vector2, m_c2_get),
    ("get_point_position", &[("idx", VariantType::Int)], VariantType::Vector2, m_c2_get),
    ("remove_point", &[("idx", VariantType::Int)], VariantType::Nil, m_c2_remove),
    ("sample", &[("idx", VariantType::Int), ("t", VariantType::Float)], VariantType::Vector2, m_c2_sample),
    ("sample_baked", &[("offset", VariantType::Float), ("cubic", VariantType::Bool)], VariantType::Vector2, m_c2_sample_baked),
    ("sample_baked_with_rotation", &[("offset", VariantType::Float), ("cubic", VariantType::Bool), ("apply_tilt", VariantType::Bool)], VariantType::Transform2D, m_wtp_nil),
    ("samplef", &[("fofs", VariantType::Float)], VariantType::Vector2, m_c2_sample_baked),
    ("set_point_in", &[("idx", VariantType::Int), ("position", VariantType::Vector2)], VariantType::Nil, m_c2_set),
    ("set_point_out", &[("idx", VariantType::Int), ("position", VariantType::Vector2)], VariantType::Nil, m_c2_set),
    ("set_point_position", &[("idx", VariantType::Int), ("position", VariantType::Vector2)], VariantType::Nil, m_c2_set),
    ("tessellate", &[("max_stages", VariantType::Int), ("tolerance_degrees", VariantType::Float)], VariantType::PackedVector2Array, m_c2_tessellate),
    ("tessellate_even_length", &[("max_stages", VariantType::Int), ("tolerance_length", VariantType::Float)], VariantType::PackedVector2Array, m_c2_tessellate),
];

#[cfg(test)]
mod curve2d_tests {
    use super::*;

    #[test]
    fn property_defaults_across_classes() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let cases: &[(&str, &str, Variant)] = &[
            ("Label", "text", Variant::String(GString::from_utf8("hi"))),
            ("Button", "disabled", Variant::Bool(true)),
            ("ProgressBar", "value", Variant::Float(42.0)),
            ("LineEdit", "max_length", Variant::Int(12)),
            ("Timer", "autostart", Variant::Bool(true)),
        ];
        for (class, property, value) in cases {
            let object = Object::new(class).unwrap();
            let mut object = object.lock().unwrap();
            object.set(property, value.clone());
            assert_eq!(&object.get(property), value, "{class}.{property}");
        }
    }

    #[test]
    fn text_server_line_breaks() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let server = Object::new("TextServer").unwrap();
        let mut server = server.lock().unwrap();
        let shaped = server.call("create_shaped_text", &[]).unwrap();
        let words: String = (0..200).fold(String::new(), |mut acc, index| {
            acc.push_str(&format!("word{index} "));
            acc
        });
        let added = server
            .call(
                "shaped_text_add_string",
                &[
                    shaped.clone(),
                    Variant::String(GString::from_utf8(&words)),
                    Variant::Array(Array::new()),
                    Variant::Int(16),
                    Variant::Dictionary(Dictionary::new()),
                    Variant::String(GString::from_utf8("en")),
                    Variant::Nil,
                ],
            )
            .unwrap();
        assert_eq!(added, Variant::Bool(true));
        let mut counts = Vec::new();
        for width in [100.0, 200.0, 400.0] {
            let breaks = server
                .call(
                    "shaped_text_get_line_breaks",
                    &[
                        shaped.clone(),
                        Variant::Float(width),
                        Variant::Int(0),
                        Variant::Int(0),
                    ],
                )
                .unwrap();
            let count = match breaks {
                Variant::PackedInt32Array(ranges) => ranges.0.len() / 2,
                _ => 0,
            };
            counts.push(count);
        }
        assert!(
            counts[0] > counts[1] && counts[1] > counts[2],
            "line counts should fall as width grows: {counts:?}"
        );
    }

    #[test]
    fn scaffold_properties_roundtrip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let timer = Object::new("Timer").unwrap();
        let mut timer = timer.lock().unwrap();
        assert_eq!(timer.get("wait_time"), Variant::Float(0.0));
        timer.set("wait_time", Variant::Float(2.5));
        assert_eq!(timer.get("wait_time"), Variant::Float(2.5));
        assert_eq!(timer.get("one_shot"), Variant::Bool(false));
    }

    #[test]
    fn text_server_font_registry() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let server = Object::new("TextServer").unwrap();
        let mut server = server.lock().unwrap();
        assert_eq!(server.call("get_name", &[]).unwrap(), gs("Bodot TextServer"));
        let font = server.call("create_font", &[]).unwrap();
        server
            .call("font_set_ascent", &[font.clone(), Variant::Int(16), Variant::Float(9.0)])
            .unwrap();
        assert_eq!(
            server.call("font_get_ascent", &[font.clone(), Variant::Int(16)]).unwrap(),
            Variant::Float(9.0)
        );
        assert_eq!(
            server.call("font_get_face_count", &[font]).unwrap(),
            Variant::Int(1)
        );
        let shaped = server.call("create_shaped_text", &[]).unwrap();
        assert_eq!(
            server.call("shaped_text_get_width", &[shaped]).unwrap(),
            Variant::Float(0.0)
        );
    }

    #[test]
    fn scene_state_defaults() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        assert!(class_db().class_exists("SceneState"));
        let state = Object::new("SceneState").unwrap();
        let mut state = state.lock().unwrap();
        assert_eq!(state.call("get_node_count", &[]).unwrap(), Variant::Int(0));
        assert_eq!(state.call("get_connection_count", &[]).unwrap(), Variant::Int(0));
        assert_eq!(state.call("get_path", &[]).unwrap(), gs(""));
        assert_eq!(state.call("is_node_instance_placeholder", &[Variant::Int(0)]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn resource_loader_cache_roundtrip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let path = std::env::temp_dir().join("bodot_rl_cache.tres");
        std::fs::write(&path, "[gd_resource type=\"Node\" format=3]\n").unwrap();
        let name = path.to_string_lossy().to_string();
        let loader = Object::new("ResourceLoader").unwrap();
        let mut loader = loader.lock().unwrap();
        assert_eq!(loader.call("has_cached", &[gs(&name)]).unwrap(), Variant::Bool(false));
        loader.call("load_threaded_request", &[gs(&name)]).unwrap();
        assert_eq!(loader.call("has_cached", &[gs(&name)]).unwrap(), Variant::Bool(true));
        assert_eq!(
            loader.call("load_threaded_get_status", &[gs(&name)]).unwrap(),
            Variant::Int(3)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn curve3d_and_direct_states_registered() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        assert!(class_db().class_exists("Curve3D"));
        assert!(class_db().class_exists("PhysicsDirectSpaceState3D"));
        assert!(class_db().class_exists("PhysicsDirectBodyState3D"));
    }

    #[test]
    fn physics_servers_are_registered() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        assert!(class_db().class_exists("PhysicsServer2D"));
        assert!(class_db().class_exists("PhysicsServer3D"));
    }

    #[test]
    fn image_class_is_registered() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        assert!(class_db().class_exists("Image"));
    }

    #[test]
    fn straight_curve_length_and_sample() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let curve = Object::new("Curve2D").unwrap();
        let mut curve = curve.lock().unwrap();
        curve.call("add_point", &[v2(0.0, 0.0)]).unwrap();
        curve.call("add_point", &[v2(4.0, 0.0)]).unwrap();
        match curve.call("get_baked_length", &[]).unwrap() {
            Variant::Float(length) => assert!((length - 4.0).abs() < 1e-6, "length {length}"),
            other => panic!("unexpected {other:?}"),
        }
        match curve.call("sample_baked", &[Variant::Float(2.0)]).unwrap() {
            Variant::Vector2(point) => assert!((point.x as f64 - 2.0).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        match curve.call("get_closest_point", &[v2(1.0, 5.0)]).unwrap() {
            Variant::Vector2(point) => assert!((point.y as f64).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// ------------------------------------------------- ResourceLoader: cache/threaded

fn rl_cache(object: &Object) -> Dictionary {
    match bg(object, "cache") {
        Variant::Dictionary(cache) => cache,
        _ => Dictionary::new(),
    }
}

fn m_rl_add_loader(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(true))
}

fn m_rl_remove_loader(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_rl_abort_on_missing(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    bs(object, "abort_on_missing", Variant::Bool(crate::arg_b(args, 0, true)));
    Ok(Variant::Nil)
}

fn m_rl_threaded_request(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let loaded = m_rl_load(object, &[gs(&path)])?;
    let cache = rl_cache(object);
    cache.insert(gs(&path), loaded);
    bs(object, "cache", Variant::Dictionary(cache));
    Ok(Variant::Nil)
}

fn m_rl_threaded_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    match rl_cache(object).get(&gs(&path)) {
        Some(value) => Ok(value),
        None => Ok(Variant::Nil),
    }
}

fn m_rl_threaded_status(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    if rl_cache(object).get(&gs(&path)).is_some() {
        Ok(Variant::Int(3))
    } else {
        Ok(Variant::Int(0))
    }
}

fn m_rl_has_cached(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    Ok(Variant::Bool(rl_cache(object).get(&gs(&path)).is_some()))
}

fn m_rl_cached_ref(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_rl_threaded_get(object, args)
}

fn m_rl_list_directory(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut names = bodot_core::variant::PackedStringArray::new();
    if let Ok(entries) = std::fs::read_dir(arg_str(args, 0, ".")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with('.') {
                names.push_back(GString::from_utf8(&name));
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

// --------------------------------------------------------------- SceneState

const SCENE_STATE_ROWS: &[Row] = &[
    ("get_base_scene_state", &[], VariantType::Object, m_ss_base),
    ("get_connection_binds", &[("idx", VariantType::Int)], VariantType::Array, m_ss_conn_binds),
    ("get_connection_count", &[], VariantType::Int, m_ss_connection_count),
    ("get_connection_flags", &[("idx", VariantType::Int)], VariantType::Int, m_ss_conn_flags),
    ("get_connection_method", &[("idx", VariantType::Int)], VariantType::String, m_ss_conn_method),
    ("get_connection_signal", &[("idx", VariantType::Int)], VariantType::String, m_ss_conn_signal),
    ("get_connection_source", &[("idx", VariantType::Int)], VariantType::Int, m_ss_conn_source),
    ("get_connection_target", &[("idx", VariantType::Int)], VariantType::Int, m_ss_conn_target),
    ("get_connection_unbinds", &[("idx", VariantType::Int)], VariantType::Int, m_ss_conn_unbinds),
    ("get_node_count", &[], VariantType::Int, m_ss_node_count),
    ("get_node_groups", &[("idx", VariantType::Int)], VariantType::PackedStringArray, m_ss_node_groups),
    ("get_node_index", &[("idx", VariantType::Int)], VariantType::Int, m_ss_node_index),
    ("get_node_instance", &[("idx", VariantType::Int)], VariantType::Object, m_ss_node_instance),
    ("get_node_instance_placeholder", &[("idx", VariantType::Int)], VariantType::Bool, m_ss_node_placeholder),
    ("get_node_name", &[("idx", VariantType::Int)], VariantType::String, m_ss_node_name),
    ("get_node_owner_path", &[("idx", VariantType::Int)], VariantType::String, m_ss_node_owner),
    ("get_node_path", &[("idx", VariantType::Int), ("for_parent", VariantType::Bool)], VariantType::String, m_ss_node_node_path),
    ("get_node_property_count", &[("idx", VariantType::Int)], VariantType::Int, m_ss_property_count),
    ("get_node_property_name", &[("idx", VariantType::Int), ("prop_idx", VariantType::Int)], VariantType::String, m_ss_property_name),
    ("get_node_property_value", &[("idx", VariantType::Int), ("prop_idx", VariantType::Int)], VariantType::Nil, m_ss_property_value),
    ("get_node_type", &[("idx", VariantType::Int)], VariantType::String, m_ss_node_type),
    ("get_path", &[], VariantType::String, m_ss_path),
    ("is_node_instance_placeholder", &[("idx", VariantType::Int)], VariantType::Bool, m_ss_node_placeholder),
];


fn ss_array(object: &Object, key: &str) -> Array {
    match bg(object, key) {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn ss_node(object: &Object, index: i64) -> Option<Dictionary> {
    match ss_array(object, "nodes").get(index.max(0) as usize) {
        Some(Variant::Dictionary(node)) => Some(node),
        _ => None,
    }
}

fn ss_field(object: &Object, args: &[Variant], key: &str, default: Variant) -> Variant {
    ss_node(object, crate::arg_i(args, 0, 0))
        .and_then(|node| node.get(&gs(key)))
        .unwrap_or(default)
}

fn m_ss_node_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(ss_array(object, "nodes").size() as i64))
}

fn m_ss_connection_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(ss_array(object, "connections").size() as i64))
}

fn m_ss_path(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(match bg(object, "path") {
        Variant::Nil => gs(""),
        value => value,
    })
}

fn m_ss_node_type(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "type", gs("")))
}

fn m_ss_node_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "name", gs("")))
}

fn m_ss_node_node_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "path", gs("")))
}

fn m_ss_node_owner(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "owner", gs("")))
}

fn m_ss_node_index(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "index", Variant::Int(-1)))
}

fn m_ss_node_instance(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "instance", Variant::Nil))
}

fn m_ss_node_placeholder(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(object, args, "placeholder", Variant::Bool(false)))
}

fn m_ss_node_groups(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_field(
        object,
        args,
        "groups",
        Variant::PackedStringArray(bodot_core::variant::PackedStringArray::new()),
    ))
}

fn m_ss_property_count(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match ss_field(object, args, "properties", Variant::Array(Array::new())) {
        Variant::Array(pairs) => Ok(Variant::Int(pairs.size() as i64)),
        _ => Ok(Variant::Int(0)),
    }
}

fn m_ss_property_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 1, 0).max(0) as usize;
    match ss_field(object, args, "properties", Variant::Array(Array::new())) {
        Variant::Array(pairs) => match pairs.get(index) {
            Some(Variant::Array(pair)) => Ok(pair.get(0).unwrap_or(gs(""))),
            _ => Ok(gs("")),
        },
        _ => Ok(gs("")),
    }
}

fn m_ss_property_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = crate::arg_i(args, 1, 0).max(0) as usize;
    match ss_field(object, args, "properties", Variant::Array(Array::new())) {
        Variant::Array(pairs) => match pairs.get(index) {
            Some(Variant::Array(pair)) => Ok(pair.get(1).unwrap_or(Variant::Nil)),
            _ => Ok(Variant::Nil),
        },
        _ => Ok(Variant::Nil),
    }
}

fn ss_connection(object: &Object, args: &[Variant], key: &str, default: Variant) -> Variant {
    match ss_array(object, "connections").get(crate::arg_i(args, 0, 0).max(0) as usize) {
        Some(Variant::Dictionary(connection)) => {
            connection.get(&gs(key)).unwrap_or(default)
        }
        _ => default,
    }
}

fn m_ss_conn_signal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "signal", gs("")))
}

fn m_ss_conn_source(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "source", Variant::Int(-1)))
}

fn m_ss_conn_target(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "target", Variant::Int(-1)))
}

fn m_ss_conn_method(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "method", gs("")))
}

fn m_ss_conn_flags(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "flags", Variant::Int(0)))
}

fn m_ss_conn_binds(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "binds", Variant::Array(Array::new())))
}

fn m_ss_conn_unbinds(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(ss_connection(object, args, "unbinds", Variant::Int(0)))
}

fn m_ss_base(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

mod text_server_impl {
    use super::*;
    use std::collections::HashSet;
    use std::sync::OnceLock;
    use bodot_core::rid::{Rid, RidAllocator};
    use crate::{arg_f, arg_i};

    fn nil_stub(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
        Ok(Variant::Nil)
    }





#[derive(Default, Clone)]
struct FontData {
    ascent: std::collections::HashMap<i64, f64>,
    descent: std::collections::HashMap<i64, f64>,
    embolden: f64,
    fixed_size: i64,
    antialiasing: i64,
    chars: HashSet<char>,
}

#[derive(Default, Clone)]
struct ShapedData {
    text: String,
    size: i64,
    width: f64,
    ascent: f64,
}

fn break_lines(text: &str, width: f64, advance: f64, from: usize) -> Vec<(i64, i64)> {
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = from.min(chars.len());
    while start < chars.len() {
        let mut last_space = None;
        let mut index = start;
        let mut used = 0.0;
        while index < chars.len() && chars[index] != '\n' {
            used += advance;
            if chars[index] == ' ' {
                last_space = Some(index);
            }
            index += 1;
            if used > width {
                break;
            }
        }
        let mut end = if index < chars.len() && chars[index] == '\n' {
            index + 1
        } else if used > width {
            match last_space {
                Some(space) if space > start => space + 1,
                _ => index,
            }
        } else {
            index
        };
        if end <= start {
            end = start + 1;
        }
        lines.push((start as i64, end as i64));
        start = end;
        while start < chars.len() && chars[start] == '\n' {
            start += 1;
        }
    }
    lines
}

fn m_ts_add_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_arg(args, 0) else {
        return Ok(Variant::Bool(false));
    };
    let text = match args.get(1) {
        Some(Variant::String(value)) => value.to_string(),
        _ => String::new(),
    };
    let size = arg_i(args, 3, 16);
    let ok = shaped()
        .with_mut(rid, |data| {
            data.text.push_str(&text);
            data.size = size;
            data.ascent = size as f64 * 0.8;
            data.width = data.text.chars().count() as f64 * (size as f64 * 0.5);
        })
        .is_some();
    Ok(Variant::Bool(ok))
}

fn m_ts_line_breaks(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = || Variant::PackedInt32Array(bodot_core::variant::PackedInt32Array(Vec::new()));
    let Some(rid) = rid_arg(args, 0) else {
        return Ok(empty());
    };
    let width = arg_f(args, 1, 0.0);
    let start = arg_i(args, 2, 0).max(0) as usize;
    let Some(data) = shaped().get(rid) else {
        return Ok(empty());
    };
    let advance = (data.size as f64 * 0.5).max(0.001);
    let mut out = Vec::new();
    for (line_start, line_end) in break_lines(&data.text, width, advance, start) {
        out.push(line_start as i32);
        out.push(line_end as i32);
    }
    Ok(Variant::PackedInt32Array(bodot_core::variant::PackedInt32Array(out)))
}

static FONTS: OnceLock<RidAllocator<FontData>> = OnceLock::new();
static SHAPED: OnceLock<RidAllocator<ShapedData>> = OnceLock::new();

fn fonts() -> &'static RidAllocator<FontData> {
    FONTS.get_or_init(RidAllocator::new)
}

fn shaped() -> &'static RidAllocator<ShapedData> {
    SHAPED.get_or_init(RidAllocator::new)
}

fn rid_arg(args: &[Variant], index: usize) -> Option<Rid> {
    match args.get(index) {
        Some(Variant::Rid(rid)) => Some(*rid),
        _ => None,
    }
}

fn m_ts_create_font(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(fonts().allocate(FontData {
        antialiasing: 1,
        ..FontData::default()
    })))
}


fn m_ts_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("Bodot TextServer"))
}


fn m_ts_has_feature(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_ts_features(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(
        bodot_core::variant::PackedStringArray::new(),
    ))
}

fn m_ts_rtl(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_ts_create_shaped(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(shaped().allocate(ShapedData::default())))
}

fn m_ts_shaped_clear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        shaped().free(rid);
    }
    Ok(Variant::Nil)
}

fn m_ts_shaped_width(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let width = rid_arg(args, 0)
        .and_then(|rid| shaped().get(rid).map(|data| data.width))
        .unwrap_or(0.0);
    Ok(Variant::Float(width))
}

fn m_ts_shaped_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ascent = rid_arg(args, 0)
        .and_then(|rid| shaped().get(rid).map(|data| data.ascent))
        .unwrap_or(0.0);
    Ok(Variant::Float(ascent))
}

fn m_ts_face_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let exists = rid_arg(args, 0).map(|rid| fonts().contains(rid)).unwrap_or(false);
    Ok(Variant::Int(if exists { 1 } else { 0 }))
}

fn m_ts_has_char(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let has = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.chars.contains(&(arg_i(args, 1, 0) as u32 as u8 as char))))
        .unwrap_or(false);
    Ok(Variant::Bool(has))
}
fn m_ts_set_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        let size = arg_i(args, 1, 0);
        let value = arg_f(args, 2, 0.0);
        fonts().with_mut(rid, |font| { font.ascent.insert(size, value); });
    }
    Ok(Variant::Nil)
}

fn m_ts_get_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_i(args, 1, 0);
    let value = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.ascent.get(&size).copied()))
        .flatten()
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}
fn m_ts_set_descent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        let size = arg_i(args, 1, 0);
        let value = arg_f(args, 2, 0.0);
        fonts().with_mut(rid, |font| { font.descent.insert(size, value); });
    }
    Ok(Variant::Nil)
}

fn m_ts_get_descent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_i(args, 1, 0);
    let value = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.descent.get(&size).copied()))
        .flatten()
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_ts_set_embolden(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        let value = arg_f(args, 1, 0.0);
        fonts().with_mut(rid, |font| font.embolden = value);
    }
    Ok(Variant::Nil)
}

fn m_ts_get_embolden(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.embolden))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}
fn m_ts_set_fixed_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        let value = arg_i(args, 1, 0);
        fonts().with_mut(rid, |font| font.fixed_size = value);
    }
    Ok(Variant::Nil)
}

fn m_ts_get_fixed_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.fixed_size))
        .unwrap_or(0);
    Ok(Variant::Int(value))
}
fn m_ts_set_antialiasing(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_arg(args, 0) {
        let value = arg_i(args, 1, 0);
        fonts().with_mut(rid, |font| font.antialiasing = value);
    }
    Ok(Variant::Nil)
}

fn m_ts_get_antialiasing(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_arg(args, 0)
        .and_then(|rid| fonts().with(rid, |font| font.antialiasing))
        .unwrap_or(0);
    Ok(Variant::Int(value))
}

const TEXT_SERVER_ROWS: &[Row] = &[
    ("create_font", &[], VariantType::Rid, m_ts_create_font),
    ("create_font_linked_variation", &[], VariantType::Nil, nil_stub),
    ("create_shaped_text", &[], VariantType::Rid, m_ts_create_shaped),
    ("draw_hex_code_box", &[], VariantType::Nil, nil_stub),
    ("font_clear_glyphs", &[], VariantType::Nil, nil_stub),
    ("font_clear_kerning_map", &[], VariantType::Nil, nil_stub),
    ("font_clear_size_cache", &[], VariantType::Nil, nil_stub),
    ("font_clear_system_fallback_cache", &[], VariantType::Nil, nil_stub),
    ("font_clear_textures", &[], VariantType::Nil, nil_stub),
    ("font_draw_glyph", &[], VariantType::Nil, nil_stub),
    ("font_draw_glyph_outline", &[], VariantType::Nil, nil_stub),
    ("font_get_antialiasing", &[("font_rid", VariantType::Rid)], VariantType::Int, m_ts_get_antialiasing),
    ("font_get_ascent", &[("font_rid", VariantType::Rid), ("size", VariantType::Int)], VariantType::Float, m_ts_get_ascent),
    ("font_get_baseline_offset", &[], VariantType::Nil, nil_stub),
    ("font_get_char_from_glyph_index", &[], VariantType::Nil, nil_stub),
    ("font_get_descent", &[("font_rid", VariantType::Rid), ("size", VariantType::Int)], VariantType::Float, m_ts_get_descent),
    ("font_get_disable_embedded_bitmaps", &[], VariantType::Nil, nil_stub),
    ("font_get_embolden", &[("font_rid", VariantType::Rid)], VariantType::Float, m_ts_get_embolden),
    ("font_get_face_count", &[("font_rid", VariantType::Rid)], VariantType::Int, m_ts_face_count),
    ("font_get_face_index", &[], VariantType::Nil, nil_stub),
    ("font_get_fixed_size", &[("font_rid", VariantType::Rid)], VariantType::Int, m_ts_get_fixed_size),
    ("font_get_fixed_size_scale_mode", &[], VariantType::Nil, nil_stub),
    ("font_get_generate_mipmaps", &[], VariantType::Nil, nil_stub),
    ("font_get_global_oversampling", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_advance", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_contours", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_index", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_list", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_offset", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_size", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_texture_idx", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_texture_rid", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_texture_size", &[], VariantType::Nil, nil_stub),
    ("font_get_glyph_uv_rect", &[], VariantType::Nil, nil_stub),
    ("font_get_hinting", &[], VariantType::Nil, nil_stub),
    ("font_get_keep_rounding_remainders", &[], VariantType::Nil, nil_stub),
    ("font_get_kerning", &[], VariantType::Nil, nil_stub),
    ("font_get_kerning_list", &[], VariantType::Nil, nil_stub),
    ("font_get_language_support_override", &[], VariantType::Nil, nil_stub),
    ("font_get_language_support_overrides", &[], VariantType::Nil, nil_stub),
    ("font_get_msdf_pixel_range", &[], VariantType::Nil, nil_stub),
    ("font_get_msdf_size", &[], VariantType::Nil, nil_stub),
    ("font_get_name", &[], VariantType::Nil, nil_stub),
    ("font_get_opentype_feature_overrides", &[], VariantType::Nil, nil_stub),
    ("font_get_ot_name_strings", &[], VariantType::Nil, nil_stub),
    ("font_get_oversampling", &[], VariantType::Nil, nil_stub),
    ("font_get_palette_colors", &[], VariantType::Nil, nil_stub),
    ("font_get_palette_count", &[], VariantType::Nil, nil_stub),
    ("font_get_palette_custom_colors", &[], VariantType::Nil, nil_stub),
    ("font_get_palette_name", &[], VariantType::Nil, nil_stub),
    ("font_get_scale", &[], VariantType::Nil, nil_stub),
    ("font_get_script_support_override", &[], VariantType::Nil, nil_stub),
    ("font_get_script_support_overrides", &[], VariantType::Nil, nil_stub),
    ("font_get_size_cache_info", &[], VariantType::Nil, nil_stub),
    ("font_get_size_cache_list", &[], VariantType::Nil, nil_stub),
    ("font_get_spacing", &[], VariantType::Nil, nil_stub),
    ("font_get_stretch", &[], VariantType::Nil, nil_stub),
    ("font_get_style", &[], VariantType::Nil, nil_stub),
    ("font_get_style_name", &[], VariantType::Nil, nil_stub),
    ("font_get_subpixel_positioning", &[], VariantType::Nil, nil_stub),
    ("font_get_supported_chars", &[], VariantType::Nil, nil_stub),
    ("font_get_supported_glyphs", &[], VariantType::Nil, nil_stub),
    ("font_get_texture_count", &[], VariantType::Nil, nil_stub),
    ("font_get_texture_image", &[], VariantType::Nil, nil_stub),
    ("font_get_texture_offsets", &[], VariantType::Nil, nil_stub),
    ("font_get_transform", &[], VariantType::Nil, nil_stub),
    ("font_get_underline_position", &[], VariantType::Nil, nil_stub),
    ("font_get_underline_thickness", &[], VariantType::Nil, nil_stub),
    ("font_get_used_palette", &[], VariantType::Nil, nil_stub),
    ("font_get_variation_coordinates", &[], VariantType::Nil, nil_stub),
    ("font_get_weight", &[], VariantType::Nil, nil_stub),
    ("font_has_char", &[("font_rid", VariantType::Rid), ("char", VariantType::Int)], VariantType::Bool, m_ts_has_char),
    ("font_is_allow_system_fallback", &[], VariantType::Nil, nil_stub),
    ("font_is_force_autohinter", &[], VariantType::Nil, nil_stub),
    ("font_is_language_supported", &[], VariantType::Nil, nil_stub),
    ("font_is_modulate_color_glyphs", &[], VariantType::Nil, nil_stub),
    ("font_is_multichannel_signed_distance_field", &[], VariantType::Nil, nil_stub),
    ("font_is_script_supported", &[], VariantType::Nil, nil_stub),
    ("font_remove_glyph", &[], VariantType::Nil, nil_stub),
    ("font_remove_kerning", &[], VariantType::Nil, nil_stub),
    ("font_remove_language_support_override", &[], VariantType::Nil, nil_stub),
    ("font_remove_script_support_override", &[], VariantType::Nil, nil_stub),
    ("font_remove_size_cache", &[], VariantType::Nil, nil_stub),
    ("font_remove_texture", &[], VariantType::Nil, nil_stub),
    ("font_render_glyph", &[], VariantType::Nil, nil_stub),
    ("font_render_range", &[], VariantType::Nil, nil_stub),
    ("font_set_allow_system_fallback", &[], VariantType::Nil, nil_stub),
    ("font_set_antialiasing", &[("font_rid", VariantType::Rid), ("antialiasing", VariantType::Int)], VariantType::Nil, m_ts_set_antialiasing),
    ("font_set_ascent", &[("font_rid", VariantType::Rid), ("size", VariantType::Int), ("ascent", VariantType::Float)], VariantType::Nil, m_ts_set_ascent),
    ("font_set_baseline_offset", &[], VariantType::Nil, nil_stub),
    ("font_set_data", &[], VariantType::Nil, nil_stub),
    ("font_set_descent", &[("font_rid", VariantType::Rid), ("size", VariantType::Int), ("descent", VariantType::Float)], VariantType::Nil, m_ts_set_descent),
    ("font_set_disable_embedded_bitmaps", &[], VariantType::Nil, nil_stub),
    ("font_set_embolden", &[("font_rid", VariantType::Rid), ("strength", VariantType::Float)], VariantType::Nil, m_ts_set_embolden),
    ("font_set_face_index", &[], VariantType::Nil, nil_stub),
    ("font_set_fixed_size", &[("font_rid", VariantType::Rid), ("size", VariantType::Int)], VariantType::Nil, m_ts_set_fixed_size),
    ("font_set_fixed_size_scale_mode", &[], VariantType::Nil, nil_stub),
    ("font_set_force_autohinter", &[], VariantType::Nil, nil_stub),
    ("font_set_generate_mipmaps", &[], VariantType::Nil, nil_stub),
    ("font_set_global_oversampling", &[], VariantType::Nil, nil_stub),
    ("font_set_glyph_advance", &[], VariantType::Nil, nil_stub),
    ("font_set_glyph_offset", &[], VariantType::Nil, nil_stub),
    ("font_set_glyph_size", &[], VariantType::Nil, nil_stub),
    ("font_set_glyph_texture_idx", &[], VariantType::Nil, nil_stub),
    ("font_set_glyph_uv_rect", &[], VariantType::Nil, nil_stub),
    ("font_set_hinting", &[], VariantType::Nil, nil_stub),
    ("font_set_keep_rounding_remainders", &[], VariantType::Nil, nil_stub),
    ("font_set_kerning", &[], VariantType::Nil, nil_stub),
    ("font_set_language_support_override", &[], VariantType::Nil, nil_stub),
    ("font_set_modulate_color_glyphs", &[], VariantType::Nil, nil_stub),
    ("font_set_msdf_pixel_range", &[], VariantType::Nil, nil_stub),
    ("font_set_msdf_size", &[], VariantType::Nil, nil_stub),
    ("font_set_multichannel_signed_distance_field", &[], VariantType::Nil, nil_stub),
    ("font_set_name", &[], VariantType::Nil, nil_stub),
    ("font_set_opentype_feature_overrides", &[], VariantType::Nil, nil_stub),
    ("font_set_oversampling", &[], VariantType::Nil, nil_stub),
    ("font_set_palette_custom_colors", &[], VariantType::Nil, nil_stub),
    ("font_set_scale", &[], VariantType::Nil, nil_stub),
    ("font_set_script_support_override", &[], VariantType::Nil, nil_stub),
    ("font_set_spacing", &[], VariantType::Nil, nil_stub),
    ("font_set_stretch", &[], VariantType::Nil, nil_stub),
    ("font_set_style", &[], VariantType::Nil, nil_stub),
    ("font_set_style_name", &[], VariantType::Nil, nil_stub),
    ("font_set_subpixel_positioning", &[], VariantType::Nil, nil_stub),
    ("font_set_texture_image", &[], VariantType::Nil, nil_stub),
    ("font_set_texture_offsets", &[], VariantType::Nil, nil_stub),
    ("font_set_transform", &[], VariantType::Nil, nil_stub),
    ("font_set_underline_position", &[], VariantType::Nil, nil_stub),
    ("font_set_underline_thickness", &[], VariantType::Nil, nil_stub),
    ("font_set_used_palette", &[], VariantType::Nil, nil_stub),
    ("font_set_variation_coordinates", &[], VariantType::Nil, nil_stub),
    ("font_set_weight", &[], VariantType::Nil, nil_stub),
    ("font_supported_feature_list", &[], VariantType::Nil, nil_stub),
    ("font_supported_variation_list", &[], VariantType::Nil, nil_stub),
    ("format_number", &[], VariantType::Nil, nil_stub),
    ("free_rid", &[], VariantType::Nil, nil_stub),
    ("get_features", &[], VariantType::PackedStringArray, m_ts_features),
    ("get_hex_code_box_size", &[], VariantType::Nil, nil_stub),
    ("get_name", &[], VariantType::String, m_ts_name),
    ("get_short_name", &[], VariantType::Nil, nil_stub),
    ("get_support_data", &[], VariantType::Nil, nil_stub),
    ("get_support_data_filename", &[], VariantType::Nil, nil_stub),
    ("get_support_data_info", &[], VariantType::Nil, nil_stub),
    ("has", &[], VariantType::Nil, nil_stub),
    ("has_feature", &[("feature", VariantType::String)], VariantType::Bool, m_ts_has_feature),
    ("is_confusable", &[], VariantType::Nil, nil_stub),
    ("is_locale_right_to_left", &[("locale", VariantType::String)], VariantType::Bool, m_ts_rtl),
    ("is_locale_using_support_data", &[], VariantType::Nil, nil_stub),
    ("is_valid_identifier", &[], VariantType::Nil, nil_stub),
    ("is_valid_letter", &[], VariantType::Nil, nil_stub),
    ("load_support_data", &[], VariantType::Nil, nil_stub),
    ("name_to_tag", &[], VariantType::Nil, nil_stub),
    ("parse_number", &[], VariantType::Nil, nil_stub),
    ("parse_structured_text", &[], VariantType::Nil, nil_stub),
    ("percent_sign", &[], VariantType::Nil, nil_stub),
    ("save_support_data", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_count", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_direction", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_font_rid", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_font_size", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_glyph_range", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_language", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_object", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_range", &[], VariantType::Nil, nil_stub),
    ("shaped_get_run_text", &[], VariantType::Nil, nil_stub),
    ("shaped_get_span_count", &[], VariantType::Nil, nil_stub),
    ("shaped_get_span_embedded_object", &[], VariantType::Nil, nil_stub),
    ("shaped_get_span_meta", &[], VariantType::Nil, nil_stub),
    ("shaped_get_span_object", &[], VariantType::Nil, nil_stub),
    ("shaped_get_span_text", &[], VariantType::Nil, nil_stub),
    ("shaped_get_text", &[], VariantType::Nil, nil_stub),
    ("shaped_set_span_update_font", &[], VariantType::Nil, nil_stub),
    ("shaped_text_add_object", &[], VariantType::Nil, nil_stub),
    ("shaped_text_add_string", &[("shaped", VariantType::Rid), ("text", VariantType::String), ("fonts", VariantType::Array), ("size", VariantType::Int), ("opentype_features", VariantType::Dictionary), ("language", VariantType::String), ("meta", VariantType::Nil)], VariantType::Bool, m_ts_add_string),
    ("shaped_text_clear", &[("shaped_text", VariantType::Rid)], VariantType::Nil, m_ts_shaped_clear),
    ("shaped_text_closest_character_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_draw", &[], VariantType::Nil, nil_stub),
    ("shaped_text_draw_outline", &[], VariantType::Nil, nil_stub),
    ("shaped_text_duplicate", &[], VariantType::Nil, nil_stub),
    ("shaped_text_fit_to_width", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_ascent", &[("shaped_text", VariantType::Rid)], VariantType::Float, m_ts_shaped_ascent),
    ("shaped_text_get_carets", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_character_breaks", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_custom_ellipsis", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_custom_punctuation", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_descent", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_direction", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_dominant_direction_in_range", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_ellipsis_glyph_count", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_ellipsis_glyphs", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_ellipsis_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_glyph_count", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_glyphs", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_grapheme_bounds", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_inferred_direction", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_line_breaks", &[("shaped", VariantType::Rid), ("width", VariantType::Float), ("start", VariantType::Int), ("break_flags", VariantType::Int)], VariantType::PackedInt32Array, m_ts_line_breaks),
    ("shaped_text_get_line_breaks_adv", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_object_glyph", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_object_range", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_object_rect", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_objects", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_orientation", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_parent", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_preserve_control", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_preserve_invalid", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_range", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_selection", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_size", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_spacing", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_trim_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_underline_position", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_underline_thickness", &[], VariantType::Nil, nil_stub),
    ("shaped_text_get_width", &[("shaped_text", VariantType::Rid)], VariantType::Float, m_ts_shaped_width),
    ("shaped_text_get_word_breaks", &[], VariantType::Nil, nil_stub),
    ("shaped_text_has_object", &[], VariantType::Nil, nil_stub),
    ("shaped_text_has_visible_chars", &[], VariantType::Nil, nil_stub),
    ("shaped_text_hit_test_grapheme", &[], VariantType::Nil, nil_stub),
    ("shaped_text_hit_test_position", &[], VariantType::Nil, nil_stub),
    ("shaped_text_is_ready", &[], VariantType::Nil, nil_stub),
    ("shaped_text_next_character_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_next_grapheme_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_overrun_trim_to_width", &[], VariantType::Nil, nil_stub),
    ("shaped_text_prev_character_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_prev_grapheme_pos", &[], VariantType::Nil, nil_stub),
    ("shaped_text_resize_object", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_bidi_override", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_custom_ellipsis", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_custom_punctuation", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_direction", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_orientation", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_preserve_control", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_preserve_invalid", &[], VariantType::Nil, nil_stub),
    ("shaped_text_set_spacing", &[], VariantType::Nil, nil_stub),
    ("shaped_text_shape", &[], VariantType::Nil, nil_stub),
    ("shaped_text_sort_logical", &[], VariantType::Nil, nil_stub),
    ("shaped_text_substr", &[], VariantType::Nil, nil_stub),
    ("shaped_text_tab_align", &[], VariantType::Nil, nil_stub),
    ("spoof_check", &[], VariantType::Nil, nil_stub),
    ("string_get_character_breaks", &[], VariantType::Nil, nil_stub),
    ("string_get_word_breaks", &[], VariantType::Nil, nil_stub),
    ("string_to_lower", &[], VariantType::Nil, nil_stub),
    ("string_to_title", &[], VariantType::Nil, nil_stub),
    ("string_to_upper", &[], VariantType::Nil, nil_stub),
    ("strip_diacritics", &[], VariantType::Nil, nil_stub),
    ("tag_to_name", &[], VariantType::Nil, nil_stub),];

pub fn init_text_server_class() {
    reg("TextServer", "Object", TEXT_SERVER_ROWS);
}
}
