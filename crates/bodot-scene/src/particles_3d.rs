//! `CPUParticles3D` and `GPUParticles3D` (`scene/3d/cpu_particles_3d.cpp`,
//! `scene/3d/gpu_particles_3d.cpp`).
//!
//! Both are configuration surfaces: emission, the parameter triplets
//! (`*_min`/`*_max`/`*_curve`), draw passes and flags. No particle simulation or
//! draw pass runs yet — the renderer owns that step — so `restart`,
//! `request_particles_process` and `emit_particle` only update state.

use crate::node_3d::init_node3d_class;
use crate::visual_instance_3d::init_visual_instance_3d_classes;
use bodot_core::math::{Aabb, Color, Transform3D, Vector3};
use bodot_core::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::variant::{Variant, VariantType};

crate::prop_class! {
    CPUParticles3DState,
    "amount", Int, Variant::Int(8);
    "angle_curve", Object, Variant::Nil;
    "angle_max", Float, Variant::Float(0.0);
    "angle_min", Float, Variant::Float(0.0);
    "angular_velocity_curve", Object, Variant::Nil;
    "angular_velocity_max", Float, Variant::Float(0.0);
    "angular_velocity_min", Float, Variant::Float(0.0);
    "anim_offset_curve", Object, Variant::Nil;
    "anim_offset_max", Float, Variant::Float(1.0);
    "anim_offset_min", Float, Variant::Float(1.0);
    "anim_speed_curve", Object, Variant::Nil;
    "anim_speed_max", Float, Variant::Float(1.0);
    "anim_speed_min", Float, Variant::Float(1.0);
    "color", Color, Variant::Color(Color::WHITE);
    "color_initial_ramp", Object, Variant::Nil;
    "color_ramp", Object, Variant::Nil;
    "damping_curve", Object, Variant::Nil;
    "damping_max", Float, Variant::Float(0.0);
    "damping_min", Float, Variant::Float(0.0);
    "direction", Vector3, Variant::Vector3(Vector3::new(1.0, 0.0, 0.0));
    "draw_order", Int, Variant::Int(0);
    "emission_box_extents", Vector3, Variant::Vector3(Vector3::new(1.0, 1.0, 1.0));
    "emission_colors", Array, Variant::Array(bodot_core::variant::Array::new());
    "emission_normals", Array, Variant::Array(bodot_core::variant::Array::new());
    "emission_points", Array, Variant::Array(bodot_core::variant::Array::new());
    "emission_ring_axis", Vector3, Variant::Vector3(Vector3::new(0.0, 1.0, 0.0));
    "emission_ring_cone_angle", Float, Variant::Float(45.0);
    "emission_ring_height", Float, Variant::Float(1.0);
    "emission_ring_inner_radius", Float, Variant::Float(0.0);
    "emission_ring_radius", Float, Variant::Float(1.0);
    "emission_shape", Int, Variant::Int(0);
    "emission_sphere_radius", Float, Variant::Float(1.0);
    "emitting", Bool, Variant::Bool(true);
    "explosiveness", Float, Variant::Float(0.0);
    "fixed_fps", Int, Variant::Int(30);
    "flatness", Float, Variant::Float(0.0);
    "fract_delta", Bool, Variant::Bool(true);
    "gravity", Vector3, Variant::Vector3(Vector3::new(0.0, -9.8, 0.0));
    "hue_variation_curve", Object, Variant::Nil;
    "hue_variation_max", Float, Variant::Float(0.0);
    "hue_variation_min", Float, Variant::Float(0.0);
    "initial_velocity_max", Float, Variant::Float(1.0);
    "initial_velocity_min", Float, Variant::Float(1.0);
    "lifetime", Float, Variant::Float(1.0);
    "lifetime_randomness", Float, Variant::Float(0.0);
    "linear_accel_curve", Object, Variant::Nil;
    "linear_accel_max", Float, Variant::Float(0.0);
    "linear_accel_min", Float, Variant::Float(0.0);
    "local_coords", Bool, Variant::Bool(false);
    "mesh", Object, Variant::Nil;
    "one_shot", Bool, Variant::Bool(false);
    "orbit_velocity_curve", Object, Variant::Nil;
    "orbit_velocity_max", Float, Variant::Float(0.0);
    "orbit_velocity_min", Float, Variant::Float(0.0);
    "particle_flag_align_y", Bool, Variant::Bool(false);
    "particle_flag_disable_z", Bool, Variant::Bool(false);
    "particle_flag_rotate_y", Bool, Variant::Bool(false);
    "preprocess", Float, Variant::Float(0.0);
    "radial_accel_curve", Object, Variant::Nil;
    "radial_accel_max", Float, Variant::Float(0.0);
    "radial_accel_min", Float, Variant::Float(0.0);
    "randomness", Float, Variant::Float(0.0);
    "scale_amount_curve", Object, Variant::Nil;
    "scale_amount_max", Float, Variant::Float(1.0);
    "scale_amount_min", Float, Variant::Float(1.0);
    "scale_curve_x", Object, Variant::Nil;
    "scale_curve_y", Object, Variant::Nil;
    "scale_curve_z", Object, Variant::Nil;
    "seed", Int, Variant::Int(0);
    "speed_scale", Float, Variant::Float(1.0);
    "split_scale", Bool, Variant::Bool(true);
    "spread", Float, Variant::Float(45.0);
    "tangential_accel_curve", Object, Variant::Nil;
    "tangential_accel_max", Float, Variant::Float(0.0);
    "tangential_accel_min", Float, Variant::Float(0.0);
    "use_fixed_seed", Bool, Variant::Bool(false);
    "visibility_aabb", Aabb, Variant::Aabb(Aabb::new(Vector3::new(-4.0, -4.0, -4.0), Vector3::new(8.0, 8.0, 8.0)));
}

crate::prop_class! {
    GPUParticles3DState,
    "amount", Int, Variant::Int(8);
    "amount_ratio", Float, Variant::Float(1.0);
    "collision_base_size", Float, Variant::Float(0.1);
    "draw_order", Int, Variant::Int(0);
    "draw_pass_1", Object, Variant::Nil;
    "draw_pass_2", Object, Variant::Nil;
    "draw_pass_3", Object, Variant::Nil;
    "draw_pass_4", Object, Variant::Nil;
    "draw_passes", Int, Variant::Int(1);
    "draw_skin", Object, Variant::Nil;
    "emitting", Bool, Variant::Bool(true);
    "explosiveness", Float, Variant::Float(0.0);
    "fixed_fps", Int, Variant::Int(30);
    "fract_delta", Bool, Variant::Bool(true);
    "interp_to_end", Float, Variant::Float(0.0);
    "interpolate", Bool, Variant::Bool(true);
    "lifetime", Float, Variant::Float(1.0);
    "local_coords", Bool, Variant::Bool(false);
    "one_shot", Bool, Variant::Bool(false);
    "preprocess", Float, Variant::Float(0.0);
    "process_material", Object, Variant::Nil;
    "randomness", Float, Variant::Float(0.0);
    "seed", Int, Variant::Int(0);
    "speed_scale", Float, Variant::Float(1.0);
    "sub_emitter", Object, Variant::Nil;
    "trail_enabled", Bool, Variant::Bool(false);
    "trail_lifetime", Float, Variant::Float(0.3);
    "transform_align", Int, Variant::Int(0);
    "transform_align_axis", Vector3, Variant::Vector3(Vector3::new(0.0, 1.0, 0.0));
    "transform_align_channel_filter", Int, Variant::Int(0);
    "use_fixed_seed", Bool, Variant::Bool(false);
    "visibility_aabb", Aabb, Variant::Aabb(Aabb::new(Vector3::new(-4.0, -4.0, -4.0), Vector3::new(8.0, 8.0, 8.0)));
}

/// `CPUParticles3D` parameter ids and their property prefixes.
const PARAMS: [&str; 12] = [
    "initial_velocity",
    "angular_velocity",
    "orbit_velocity",
    "linear_accel",
    "radial_accel",
    "tangential_accel",
    "damping",
    "angle",
    "scale_amount",
    "hue_variation",
    "anim_speed",
    "anim_offset",
];

const FLAGS: [&str; 3] = [
    "particle_flag_align_y",
    "particle_flag_rotate_y",
    "particle_flag_disable_z",
];

fn cpu_value(object: &Object, name: &str) -> Variant {
    object
        .state::<CPUParticles3DState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_cpu_value(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<CPUParticles3DState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn gpu_value(object: &Object, name: &str) -> Variant {
    object
        .state::<GPUParticles3DState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_gpu_value(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<GPUParticles3DState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn param_name(param: i64, suffix: &str) -> Option<String> {
    let base = PARAMS.get(usize::try_from(param).ok()?)?;
    Some(format!("{base}{suffix}"))
}

fn m_cpu_get_param_min(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(param_name(param, "_min")
        .map(|name| cpu_value(object, &name))
        .unwrap_or(Variant::Nil))
}

fn m_cpu_get_param_max(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(param_name(param, "_max")
        .map(|name| cpu_value(object, &name))
        .unwrap_or(Variant::Nil))
}

fn m_cpu_get_param_curve(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(param_name(param, "_curve")
        .map(|name| cpu_value(object, &name))
        .unwrap_or(Variant::Nil))
}

fn m_cpu_set_param_min(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    if let Some(name) = param_name(param, "_min") {
        set_cpu_value(object, &name, value);
    }
    Ok(Variant::Nil)
}

fn m_cpu_set_param_max(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    if let Some(name) = param_name(param, "_max") {
        set_cpu_value(object, &name, value);
    }
    Ok(Variant::Nil)
}

fn m_cpu_set_param_curve(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    if let Some(name) = param_name(param, "_curve") {
        set_cpu_value(object, &name, value);
    }
    Ok(Variant::Nil)
}

fn m_cpu_get_particle_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(FLAGS
        .get(usize::try_from(flag).unwrap_or(usize::MAX))
        .map(|name| cpu_value(object, name))
        .unwrap_or(Variant::Bool(false)))
}

fn m_cpu_set_particle_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if let Some(name) = FLAGS.get(usize::try_from(flag).unwrap_or(usize::MAX)) {
        set_cpu_value(object, name, Variant::Bool(enabled));
    }
    Ok(Variant::Nil)
}

fn m_cpu_restart(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<CPUParticles3DState>() {
        state.values.insert("restart_requested".to_string(), Variant::Bool(true));
    }
    Ok(Variant::Nil)
}

fn m_cpu_request_process(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<CPUParticles3DState>() {
        state
            .values
            .insert("process_requested".to_string(), Variant::Bool(true));
    }
    Ok(Variant::Nil)
}

fn m_cpu_capture_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(cpu_value(object, "visibility_aabb"))
}

fn m_cpu_convert_from_particles(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Object(source_id)) = args.first() else {
        return Ok(Variant::Nil);
    };
    let Some(handle) = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*source_id)) else {
        return Ok(Variant::Nil);
    };
    let source = handle.lock().unwrap_or_else(|error| error.into_inner());
    let copies: [(&str, &str); 12] = [
        ("amount", "amount"),
        ("lifetime", "lifetime"),
        ("one_shot", "one_shot"),
        ("explosiveness", "explosiveness"),
        ("randomness", "randomness"),
        ("local_coords", "local_coords"),
        ("fixed_fps", "fixed_fps"),
        ("emitting", "emitting"),
        ("speed_scale", "speed_scale"),
        ("preprocess", "preprocess"),
        ("use_fixed_seed", "use_fixed_seed"),
        ("visibility_aabb", "visibility_aabb"),
    ];
    let mut copied = Vec::new();
    for (target, source_name) in copies {
        let value = source.get(source_name);
        if !matches!(value, Variant::Nil) {
            copied.push((target, value));
        }
    }
    drop(source);
    for (target, value) in copied {
        set_cpu_value(object, target, value);
    }
    Ok(Variant::Nil)
}

fn m_gpu_restart(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<GPUParticles3DState>() {
        state.values.insert("restart_requested".to_string(), Variant::Bool(true));
    }
    Ok(Variant::Nil)
}

fn m_gpu_request_process(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<GPUParticles3DState>() {
        state
            .values
            .insert("process_requested".to_string(), Variant::Bool(true));
    }
    Ok(Variant::Nil)
}

fn m_gpu_capture_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gpu_value(object, "visibility_aabb"))
}

fn m_gpu_set_draw_pass_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let pass = args.first().map(|value| value.as_int()).unwrap_or(0);
    let mesh = args.get(1).cloned().unwrap_or(Variant::Nil);
    if (0..4).contains(&pass) {
        let name = format!("draw_pass_{}", pass + 1);
        set_gpu_value(object, &name, mesh);
    }
    Ok(Variant::Nil)
}

fn m_gpu_get_draw_pass_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let pass = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(0..4).contains(&pass) {
        return Ok(Variant::Nil);
    }
    let name = format!("draw_pass_{}", pass + 1);
    Ok(gpu_value(object, &name))
}

fn m_gpu_emit_particle(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let _transform = match args.first() {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    };
    let _velocity = args.get(1).cloned().unwrap_or(Variant::Nil);
    let _color = args.get(2).cloned().unwrap_or(Variant::Nil);
    let _custom = args.get(3).cloned().unwrap_or(Variant::Nil);
    let _flags = args.get(4).map(|value| value.as_int()).unwrap_or(0);
    if let Some(state) = object.state_mut::<GPUParticles3DState>() {
        let emitted = state
            .values
            .get("emitted")
            .map(|value| value.as_int())
            .unwrap_or(0);
        state
            .values
            .insert("emitted".to_string(), Variant::Int(emitted + 1));
    }
    Ok(Variant::Nil)
}

fn m_gpu_convert_from_particles(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Object(source_id)) = args.first() else {
        return Ok(Variant::Nil);
    };
    let Some(handle) = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*source_id)) else {
        return Ok(Variant::Nil);
    };
    let source = handle.lock().unwrap_or_else(|error| error.into_inner());
    let mut copied = Vec::new();
    for name in [
        "amount",
        "lifetime",
        "one_shot",
        "explosiveness",
        "randomness",
        "local_coords",
        "fixed_fps",
        "emitting",
        "speed_scale",
        "preprocess",
        "use_fixed_seed",
        "visibility_aabb",
    ] {
        let value = source.get(name);
        if !matches!(value, Variant::Nil) {
            copied.push((name, value));
        }
    }
    drop(source);
    for (name, value) in copied {
        set_gpu_value(object, name, value);
    }
    Ok(Variant::Nil)
}

/// Registers the particle nodes.
pub fn init_particles_3d_classes() {
    init_node3d_class();
    init_visual_instance_3d_classes();
    if class_db().class_exists("CPUParticles3D") {
        return;
    }
    let info = CPUParticles3DState::register(ClassInfo::new("CPUParticles3D", Some("GeometryInstance3D")))
        .constructor(|| Box::new(CPUParticles3DState::default()))
        .method(method(
            "get_param_min",
            &[("param", VariantType::Int)],
            VariantType::Float,
            m_cpu_get_param_min,
        ))
        .method(method(
            "get_param_max",
            &[("param", VariantType::Int)],
            VariantType::Float,
            m_cpu_get_param_max,
        ))
        .method(method(
            "get_param_curve",
            &[("param", VariantType::Int)],
            VariantType::Object,
            m_cpu_get_param_curve,
        ))
        .method(method(
            "set_param_min",
            &[("param", VariantType::Int), ("value", VariantType::Float)],
            VariantType::Nil,
            m_cpu_set_param_min,
        ))
        .method(method(
            "set_param_max",
            &[("param", VariantType::Int), ("value", VariantType::Float)],
            VariantType::Nil,
            m_cpu_set_param_max,
        ))
        .method(method(
            "set_param_curve",
            &[("param", VariantType::Int), ("curve", VariantType::Object)],
            VariantType::Nil,
            m_cpu_set_param_curve,
        ))
        .method(method(
            "get_particle_flag",
            &[("particle_flag", VariantType::Int)],
            VariantType::Bool,
            m_cpu_get_particle_flag,
        ))
        .method(method(
            "set_particle_flag",
            &[("particle_flag", VariantType::Int), ("enable", VariantType::Bool)],
            VariantType::Nil,
            m_cpu_set_particle_flag,
        ))
        .method(method("restart", &[], VariantType::Nil, m_cpu_restart))
        .method(method(
            "request_particles_process",
            &[("process_time", VariantType::Float)],
            VariantType::Nil,
            m_cpu_request_process,
        ))
        .method(method(
            "capture_aabb",
            &[],
            VariantType::Aabb,
            m_cpu_capture_aabb,
        ))
        .method(method(
            "convert_from_particles",
            &[("particles", VariantType::Object)],
            VariantType::Nil,
            m_cpu_convert_from_particles,
        ));
    register_class(info).expect("CPUParticles3D");

    let info = GPUParticles3DState::register(ClassInfo::new("GPUParticles3D", Some("GeometryInstance3D")))
        .constructor(|| Box::new(GPUParticles3DState::default()))
        .method(method("restart", &[], VariantType::Nil, m_gpu_restart))
        .method(method(
            "request_particles_process",
            &[("process_time", VariantType::Float)],
            VariantType::Nil,
            m_gpu_request_process,
        ))
        .method(method(
            "capture_aabb",
            &[],
            VariantType::Aabb,
            m_gpu_capture_aabb,
        ))
        .method(method(
            "set_draw_pass_mesh",
            &[("pass", VariantType::Int), ("mesh", VariantType::Object)],
            VariantType::Nil,
            m_gpu_set_draw_pass_mesh,
        ))
        .method(method(
            "get_draw_pass_mesh",
            &[("pass", VariantType::Int)],
            VariantType::Object,
            m_gpu_get_draw_pass_mesh,
        ))
        .method(method_with_defaults(
            "emit_particle",
            &[
                ("xform", VariantType::Transform3D),
                ("velocity", VariantType::Vector3),
                ("color", VariantType::Color),
                ("custom", VariantType::Color),
                ("flags", VariantType::Int),
            ],
            &[
                Variant::Transform3D(Transform3D::IDENTITY),
                Variant::Vector3(Vector3::ZERO),
                Variant::Color(Color::WHITE),
                Variant::Color(Color::WHITE),
                Variant::Int(0),
            ],
            VariantType::Nil,
            m_gpu_emit_particle,
        ))
        .method(method(
            "convert_from_particles",
            &[("particles", VariantType::Object)],
            VariantType::Nil,
            m_gpu_convert_from_particles,
        ));
    register_class(info).expect("GPUParticles3D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_particles_3d_classes();
        crate::mesh_3d::init_mesh_3d_classes();
        guard
    }

    #[test]
    fn cpu_particles_defaults_and_params() {
        let _guard = setup();
        let node = Object::new("CPUParticles3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("amount"), Variant::Int(8));
        assert_eq!(object.get("lifetime"), Variant::Float(1.0));
        assert_eq!(object.get("fixed_fps"), Variant::Int(30));
        assert_eq!(object.get("spread"), Variant::Float(45.0));
        assert_eq!(
            object.call("get_param_max", &[Variant::Int(0)]).unwrap(),
            Variant::Float(1.0)
        );
        object
            .call(
                "set_param_min",
                &[Variant::Int(0), Variant::Float(2.5)],
            )
            .unwrap();
        assert_eq!(object.get("initial_velocity_min"), Variant::Float(2.5));
        assert_eq!(
            object.call("get_param_min", &[Variant::Int(0)]).unwrap(),
            Variant::Float(2.5)
        );
        object
            .call("set_param_max", &[Variant::Int(7), Variant::Float(180.0)])
            .unwrap();
        assert_eq!(object.get("angle_max"), Variant::Float(180.0));
        assert_eq!(
            object.call("get_param_min", &[Variant::Int(99)]).unwrap(),
            Variant::Nil
        );
    }

    #[test]
    fn cpu_particle_flags_and_restart() {
        let _guard = setup();
        let node = Object::new("CPUParticles3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(
            object
                .call("get_particle_flag", &[Variant::Int(0)])
                .unwrap(),
            Variant::Bool(false)
        );
        object
            .call(
                "set_particle_flag",
                &[Variant::Int(1), Variant::Bool(true)],
            )
            .unwrap();
        assert_eq!(object.get("particle_flag_rotate_y"), Variant::Bool(true));
        object.call("restart", &[]).unwrap();
        object.call("request_particles_process", &[Variant::Float(0.5)]).unwrap();
        assert_eq!(
            object.call("capture_aabb", &[]).unwrap(),
            object.get("visibility_aabb")
        );
    }

    #[test]
    fn gpu_draw_passes_and_emission() {
        let _guard = setup();
        let mesh = Object::new("ArrayMesh").unwrap();
        let mesh_id = {
            let handle = mesh.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("GPUParticles3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("amount"), Variant::Int(8));
        assert_eq!(object.get("interpolate"), Variant::Bool(true));
        assert_eq!(object.get("trail_lifetime"), Variant::Float(0.3));
        object
            .call(
                "set_draw_pass_mesh",
                &[Variant::Int(1), Variant::Object(mesh_id)],
            )
            .unwrap();
        assert_eq!(object.get("draw_pass_2"), Variant::Object(mesh_id));
        assert_eq!(
            object
                .call("get_draw_pass_mesh", &[Variant::Int(1)])
                .unwrap(),
            Variant::Object(mesh_id)
        );
        object
            .call(
                "emit_particle",
                &[
                    Variant::Transform3D(Transform3D::IDENTITY),
                    Variant::Vector3(Vector3::ZERO),
                    Variant::Color(Color::WHITE),
                    Variant::Color(Color::WHITE),
                    Variant::Int(0),
                ],
            )
            .unwrap();
        object.call("restart", &[]).unwrap();
        object.call("request_particles_process", &[Variant::Float(0.5)]).unwrap();
        assert_eq!(
            object.call("capture_aabb", &[]).unwrap(),
            object.get("visibility_aabb")
        );
    }
}
