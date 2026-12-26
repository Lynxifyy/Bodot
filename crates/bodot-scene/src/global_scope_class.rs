//! `@GlobalScope` and `@GDScript` virtual classes.
//!
//! The method bodies live in `bodot_core::global_scope`; this module only
//! maps the two classes onto those functions. Upstream registers the same
//! tables in `core/variant/variant_utility.cpp` and
//! `modules/gdscript/gdscript_utility_functions.cpp`.

use bodot_core::object::{
    class_db, method_vararg, method_with_defaults, register_class, ClassInfo, Object,
};
use bodot_core::variant::{Variant, VariantType};

fn dispatch(name: &'static str, args: &[Variant]) -> Result<Variant, String> {
    bodot_core::global_scope::call(name, args)
        .unwrap_or_else(|| Err(format!("builtin '{name}' has no implementation")))
}

macro_rules! handlers {
    ($( $fn_name:ident => $name:literal, )*) => {
        $(
            fn $fn_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
                dispatch($name, args)
            }
        )*
    };
}

handlers! {
    h_abs => "abs",
    h_absf => "absf",
    h_absi => "absi",
    h_acos => "acos",
    h_acosh => "acosh",
    h_angle_difference => "angle_difference",
    h_asin => "asin",
    h_asinh => "asinh",
    h_atan => "atan",
    h_atan2 => "atan2",
    h_atanh => "atanh",
    h_bezier_derivative => "bezier_derivative",
    h_bezier_interpolate => "bezier_interpolate",
    h_bytes_to_var => "bytes_to_var",
    h_bytes_to_var_with_objects => "bytes_to_var_with_objects",
    h_ceil => "ceil",
    h_ceilf => "ceilf",
    h_ceili => "ceili",
    h_clamp => "clamp",
    h_clampf => "clampf",
    h_clampi => "clampi",
    h_cos => "cos",
    h_cosh => "cosh",
    h_cubic_interpolate => "cubic_interpolate",
    h_cubic_interpolate_angle => "cubic_interpolate_angle",
    h_cubic_interpolate_angle_in_time => "cubic_interpolate_angle_in_time",
    h_cubic_interpolate_in_time => "cubic_interpolate_in_time",
    h_db_to_linear => "db_to_linear",
    h_deg_to_rad => "deg_to_rad",
    h_ease => "ease",
    h_error_string => "error_string",
    h_exp => "exp",
    h_floor => "floor",
    h_floorf => "floorf",
    h_floori => "floori",
    h_fmod => "fmod",
    h_fposmod => "fposmod",
    h_hash => "hash",
    h_instance_from_id => "instance_from_id",
    h_inverse_lerp => "inverse_lerp",
    h_is_equal_approx => "is_equal_approx",
    h_is_finite => "is_finite",
    h_is_inf => "is_inf",
    h_is_instance_id_valid => "is_instance_id_valid",
    h_is_instance_valid => "is_instance_valid",
    h_is_nan => "is_nan",
    h_is_same => "is_same",
    h_is_zero_approx => "is_zero_approx",
    h_lerp => "lerp",
    h_lerp_angle => "lerp_angle",
    h_lerpf => "lerpf",
    h_linear_to_db => "linear_to_db",
    h_log => "log",
    h_max => "max",
    h_maxf => "maxf",
    h_maxi => "maxi",
    h_min => "min",
    h_minf => "minf",
    h_mini => "mini",
    h_move_toward => "move_toward",
    h_nearest_po2 => "nearest_po2",
    h_pingpong => "pingpong",
    h_posmod => "posmod",
    h_pow => "pow",
    h_print => "print",
    h_print_rich => "print_rich",
    h_print_verbose => "print_verbose",
    h_printerr => "printerr",
    h_printraw => "printraw",
    h_prints => "prints",
    h_printt => "printt",
    h_push_error => "push_error",
    h_push_warning => "push_warning",
    h_rad_to_deg => "rad_to_deg",
    h_rand_from_seed => "rand_from_seed",
    h_randf => "randf",
    h_randf_range => "randf_range",
    h_randfn => "randfn",
    h_randi => "randi",
    h_randi_range => "randi_range",
    h_randomize => "randomize",
    h_remap => "remap",
    h_rid_allocate_id => "rid_allocate_id",
    h_rid_from_int64 => "rid_from_int64",
    h_rotate_toward => "rotate_toward",
    h_round => "round",
    h_roundf => "roundf",
    h_roundi => "roundi",
    h_seed => "seed",
    h_sign => "sign",
    h_signf => "signf",
    h_signi => "signi",
    h_sin => "sin",
    h_sinh => "sinh",
    h_smoothstep => "smoothstep",
    h_snapped => "snapped",
    h_snappedf => "snappedf",
    h_snappedi => "snappedi",
    h_sqrt => "sqrt",
    h_step_decimals => "step_decimals",
    h_str => "str",
    h_str_to_var => "str_to_var",
    h_tan => "tan",
    h_tanh => "tanh",
    h_type_convert => "type_convert",
    h_type_string => "type_string",
    h_typeof => "typeof",
    h_var_to_bytes => "var_to_bytes",
    h_var_to_bytes_with_objects => "var_to_bytes_with_objects",
    h_var_to_str => "var_to_str",
    h_weakref => "weakref",
    h_wrap => "wrap",
    h_wrapf => "wrapf",
    h_wrapi => "wrapi",
    h_color8 => "Color8",
    h_assert => "assert",
    h_char => "char",
    h_convert => "convert",
    h_dict_to_inst => "dict_to_inst",
    h_get_stack => "get_stack",
    h_inst_to_dict => "inst_to_dict",
    h_is_instance_of => "is_instance_of",
    h_len => "len",
    h_load => "load",
    h_ord => "ord",
    h_preload => "preload",
    h_print_debug => "print_debug",
    h_print_stack => "print_stack",
    h_range => "range",
    h_type_exists => "type_exists",
}

/// `@GlobalScope` engine-singleton property getter.
fn singleton_property(_object: &Object, name: &str) -> Variant {
    crate::singletons::get(name).expect("only implemented singletons are registered")
}

/// Registers both virtual classes. Idempotent: a second call is a no-op.
pub fn register() {
    // These classes derive from `Object`, so make sure the base exists even when
    // the caller has not initialized the core classes yet.
    bodot_core::object::init_object_classes();
    if class_db().class_exists("@GlobalScope") {
        return;
    }

    let builder = ClassInfo::new("@GlobalScope", Some("Object"))
        .abstract_class()
        .method(method_with_defaults(
            "abs",
            &[("x", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_abs,
        ))
        .method(method_with_defaults(
            "absf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_absf,
        ))
        .method(method_with_defaults(
            "absi",
            &[("x", VariantType::Int)],
            &[],
            VariantType::Int,
            h_absi,
        ))
        .method(method_with_defaults(
            "acos",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_acos,
        ))
        .method(method_with_defaults(
            "acosh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_acosh,
        ))
        .method(method_with_defaults(
            "angle_difference",
            &[("from", VariantType::Float), ("to", VariantType::Float)],
            &[],
            VariantType::Float,
            h_angle_difference,
        ))
        .method(method_with_defaults(
            "asin",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_asin,
        ))
        .method(method_with_defaults(
            "asinh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_asinh,
        ))
        .method(method_with_defaults(
            "atan",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_atan,
        ))
        .method(method_with_defaults(
            "atan2",
            &[("y", VariantType::Float), ("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_atan2,
        ))
        .method(method_with_defaults(
            "atanh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_atanh,
        ))
        .method(method_with_defaults(
            "bezier_derivative",
            &[
                ("start", VariantType::Float),
                ("control_1", VariantType::Float),
                ("control_2", VariantType::Float),
                ("end", VariantType::Float),
                ("t", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_bezier_derivative,
        ))
        .method(method_with_defaults(
            "bezier_interpolate",
            &[
                ("start", VariantType::Float),
                ("control_1", VariantType::Float),
                ("control_2", VariantType::Float),
                ("end", VariantType::Float),
                ("t", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_bezier_interpolate,
        ))
        .method(method_with_defaults(
            "bytes_to_var",
            &[("bytes", VariantType::PackedByteArray)],
            &[],
            VariantType::Nil,
            h_bytes_to_var,
        ))
        .method(method_with_defaults(
            "bytes_to_var_with_objects",
            &[("bytes", VariantType::PackedByteArray)],
            &[],
            VariantType::Nil,
            h_bytes_to_var_with_objects,
        ))
        .method(method_with_defaults(
            "ceil",
            &[("x", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_ceil,
        ))
        .method(method_with_defaults(
            "ceilf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_ceilf,
        ))
        .method(method_with_defaults(
            "ceili",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Int,
            h_ceili,
        ))
        .method(method_with_defaults(
            "clamp",
            &[
                ("value", VariantType::Nil),
                ("min", VariantType::Nil),
                ("max", VariantType::Nil),
            ],
            &[],
            VariantType::Nil,
            h_clamp,
        ))
        .method(method_with_defaults(
            "clampf",
            &[
                ("value", VariantType::Float),
                ("min", VariantType::Float),
                ("max", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_clampf,
        ))
        .method(method_with_defaults(
            "clampi",
            &[
                ("value", VariantType::Int),
                ("min", VariantType::Int),
                ("max", VariantType::Int),
            ],
            &[],
            VariantType::Int,
            h_clampi,
        ))
        .method(method_with_defaults(
            "cos",
            &[("angle_rad", VariantType::Float)],
            &[],
            VariantType::Float,
            h_cos,
        ))
        .method(method_with_defaults(
            "cosh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_cosh,
        ))
        .method(method_with_defaults(
            "cubic_interpolate",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("pre", VariantType::Float),
                ("post", VariantType::Float),
                ("weight", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_cubic_interpolate,
        ))
        .method(method_with_defaults(
            "cubic_interpolate_angle",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("pre", VariantType::Float),
                ("post", VariantType::Float),
                ("weight", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_cubic_interpolate_angle,
        ))
        .method(method_with_defaults(
            "cubic_interpolate_angle_in_time",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("pre", VariantType::Float),
                ("post", VariantType::Float),
                ("weight", VariantType::Float),
                ("to_t", VariantType::Float),
                ("pre_t", VariantType::Float),
                ("post_t", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_cubic_interpolate_angle_in_time,
        ))
        .method(method_with_defaults(
            "cubic_interpolate_in_time",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("pre", VariantType::Float),
                ("post", VariantType::Float),
                ("weight", VariantType::Float),
                ("to_t", VariantType::Float),
                ("pre_t", VariantType::Float),
                ("post_t", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_cubic_interpolate_in_time,
        ))
        .method(method_with_defaults(
            "db_to_linear",
            &[("db", VariantType::Float)],
            &[],
            VariantType::Float,
            h_db_to_linear,
        ))
        .method(method_with_defaults(
            "deg_to_rad",
            &[("deg", VariantType::Float)],
            &[],
            VariantType::Float,
            h_deg_to_rad,
        ))
        .method(method_with_defaults(
            "ease",
            &[("x", VariantType::Float), ("curve", VariantType::Float)],
            &[],
            VariantType::Float,
            h_ease,
        ))
        .method(method_with_defaults(
            "error_string",
            &[("error", VariantType::Int)],
            &[],
            VariantType::String,
            h_error_string,
        ))
        .method(method_with_defaults(
            "exp",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_exp,
        ))
        .method(method_with_defaults(
            "floor",
            &[("x", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_floor,
        ))
        .method(method_with_defaults(
            "floorf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_floorf,
        ))
        .method(method_with_defaults(
            "floori",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Int,
            h_floori,
        ))
        .method(method_with_defaults(
            "fmod",
            &[("x", VariantType::Float), ("y", VariantType::Float)],
            &[],
            VariantType::Float,
            h_fmod,
        ))
        .method(method_with_defaults(
            "fposmod",
            &[("x", VariantType::Float), ("y", VariantType::Float)],
            &[],
            VariantType::Float,
            h_fposmod,
        ))
        .method(method_with_defaults(
            "hash",
            &[("variable", VariantType::Nil)],
            &[],
            VariantType::Int,
            h_hash,
        ))
        .method(method_with_defaults(
            "instance_from_id",
            &[("instance_id", VariantType::Int)],
            &[],
            VariantType::Object,
            h_instance_from_id,
        ))
        .method(method_with_defaults(
            "inverse_lerp",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("weight", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_inverse_lerp,
        ))
        .method(method_with_defaults(
            "is_equal_approx",
            &[("a", VariantType::Float), ("b", VariantType::Float)],
            &[],
            VariantType::Bool,
            h_is_equal_approx,
        ))
        .method(method_with_defaults(
            "is_finite",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Bool,
            h_is_finite,
        ))
        .method(method_with_defaults(
            "is_inf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Bool,
            h_is_inf,
        ))
        .method(method_with_defaults(
            "is_instance_id_valid",
            &[("id", VariantType::Int)],
            &[],
            VariantType::Bool,
            h_is_instance_id_valid,
        ))
        .method(method_with_defaults(
            "is_instance_valid",
            &[("instance", VariantType::Nil)],
            &[],
            VariantType::Bool,
            h_is_instance_valid,
        ))
        .method(method_with_defaults(
            "is_nan",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Bool,
            h_is_nan,
        ))
        .method(method_with_defaults(
            "is_same",
            &[("a", VariantType::Nil), ("b", VariantType::Nil)],
            &[],
            VariantType::Bool,
            h_is_same,
        ))
        .method(method_with_defaults(
            "is_zero_approx",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Bool,
            h_is_zero_approx,
        ))
        .method(method_with_defaults(
            "lerp",
            &[
                ("from", VariantType::Nil),
                ("to", VariantType::Nil),
                ("weight", VariantType::Nil),
            ],
            &[],
            VariantType::Nil,
            h_lerp,
        ))
        .method(method_with_defaults(
            "lerp_angle",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("weight", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_lerp_angle,
        ))
        .method(method_with_defaults(
            "lerpf",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("weight", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_lerpf,
        ))
        .method(method_with_defaults(
            "linear_to_db",
            &[("lin", VariantType::Float)],
            &[],
            VariantType::Float,
            h_linear_to_db,
        ))
        .method(method_with_defaults(
            "log",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_log,
        ))
        .method(method_vararg("max", &[], VariantType::Nil, h_max))
        .method(method_with_defaults(
            "maxf",
            &[("a", VariantType::Float), ("b", VariantType::Float)],
            &[],
            VariantType::Float,
            h_maxf,
        ))
        .method(method_with_defaults(
            "maxi",
            &[("a", VariantType::Int), ("b", VariantType::Int)],
            &[],
            VariantType::Int,
            h_maxi,
        ))
        .method(method_vararg("min", &[], VariantType::Nil, h_min))
        .method(method_with_defaults(
            "minf",
            &[("a", VariantType::Float), ("b", VariantType::Float)],
            &[],
            VariantType::Float,
            h_minf,
        ))
        .method(method_with_defaults(
            "mini",
            &[("a", VariantType::Int), ("b", VariantType::Int)],
            &[],
            VariantType::Int,
            h_mini,
        ))
        .method(method_with_defaults(
            "move_toward",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("delta", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_move_toward,
        ))
        .method(method_with_defaults(
            "nearest_po2",
            &[("value", VariantType::Int)],
            &[],
            VariantType::Int,
            h_nearest_po2,
        ))
        .method(method_with_defaults(
            "pingpong",
            &[
                ("value", VariantType::Float),
                ("length", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_pingpong,
        ))
        .method(method_with_defaults(
            "posmod",
            &[("x", VariantType::Int), ("y", VariantType::Int)],
            &[],
            VariantType::Int,
            h_posmod,
        ))
        .method(method_with_defaults(
            "pow",
            &[("base", VariantType::Float), ("exp", VariantType::Float)],
            &[],
            VariantType::Float,
            h_pow,
        ))
        .method(method_vararg("print", &[], VariantType::Nil, h_print))
        .method(method_vararg(
            "print_rich",
            &[],
            VariantType::Nil,
            h_print_rich,
        ))
        .method(method_vararg(
            "print_verbose",
            &[],
            VariantType::Nil,
            h_print_verbose,
        ))
        .method(method_vararg("printerr", &[], VariantType::Nil, h_printerr))
        .method(method_vararg("printraw", &[], VariantType::Nil, h_printraw))
        .method(method_vararg("prints", &[], VariantType::Nil, h_prints))
        .method(method_vararg("printt", &[], VariantType::Nil, h_printt))
        .method(method_vararg(
            "push_error",
            &[],
            VariantType::Nil,
            h_push_error,
        ))
        .method(method_vararg(
            "push_warning",
            &[],
            VariantType::Nil,
            h_push_warning,
        ))
        .method(method_with_defaults(
            "rad_to_deg",
            &[("rad", VariantType::Float)],
            &[],
            VariantType::Float,
            h_rad_to_deg,
        ))
        .method(method_with_defaults(
            "rand_from_seed",
            &[("seed", VariantType::Int)],
            &[],
            VariantType::PackedInt64Array,
            h_rand_from_seed,
        ))
        .method(method_with_defaults(
            "randf",
            &[],
            &[],
            VariantType::Float,
            h_randf,
        ))
        .method(method_with_defaults(
            "randf_range",
            &[("from", VariantType::Float), ("to", VariantType::Float)],
            &[],
            VariantType::Float,
            h_randf_range,
        ))
        .method(method_with_defaults(
            "randfn",
            &[
                ("mean", VariantType::Float),
                ("deviation", VariantType::Float),
            ],
            &[Variant::Float(0.0), Variant::Float(1.0)],
            VariantType::Float,
            h_randfn,
        ))
        .method(method_with_defaults(
            "randi",
            &[],
            &[],
            VariantType::Int,
            h_randi,
        ))
        .method(method_with_defaults(
            "randi_range",
            &[("from", VariantType::Int), ("to", VariantType::Int)],
            &[],
            VariantType::Int,
            h_randi_range,
        ))
        .method(method_with_defaults(
            "randomize",
            &[],
            &[],
            VariantType::Nil,
            h_randomize,
        ))
        .method(method_with_defaults(
            "remap",
            &[
                ("value", VariantType::Float),
                ("istart", VariantType::Float),
                ("istop", VariantType::Float),
                ("ostart", VariantType::Float),
                ("ostop", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_remap,
        ))
        .method(method_with_defaults(
            "rid_allocate_id",
            &[],
            &[],
            VariantType::Int,
            h_rid_allocate_id,
        ))
        .method(method_with_defaults(
            "rid_from_int64",
            &[("base", VariantType::Int)],
            &[],
            VariantType::Rid,
            h_rid_from_int64,
        ))
        .method(method_with_defaults(
            "rotate_toward",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("delta", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_rotate_toward,
        ))
        .method(method_with_defaults(
            "round",
            &[("x", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_round,
        ))
        .method(method_with_defaults(
            "roundf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_roundf,
        ))
        .method(method_with_defaults(
            "roundi",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Int,
            h_roundi,
        ))
        .method(method_with_defaults(
            "seed",
            &[("base", VariantType::Int)],
            &[],
            VariantType::Nil,
            h_seed,
        ))
        .method(method_with_defaults(
            "sign",
            &[("x", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_sign,
        ))
        .method(method_with_defaults(
            "signf",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_signf,
        ))
        .method(method_with_defaults(
            "signi",
            &[("x", VariantType::Int)],
            &[],
            VariantType::Int,
            h_signi,
        ))
        .method(method_with_defaults(
            "sin",
            &[("angle_rad", VariantType::Float)],
            &[],
            VariantType::Float,
            h_sin,
        ))
        .method(method_with_defaults(
            "sinh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_sinh,
        ))
        .method(method_with_defaults(
            "smoothstep",
            &[
                ("from", VariantType::Float),
                ("to", VariantType::Float),
                ("x", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_smoothstep,
        ))
        .method(method_with_defaults(
            "snapped",
            &[("x", VariantType::Nil), ("step", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_snapped,
        ))
        .method(method_with_defaults(
            "snappedf",
            &[("x", VariantType::Float), ("step", VariantType::Float)],
            &[],
            VariantType::Float,
            h_snappedf,
        ))
        .method(method_with_defaults(
            "snappedi",
            &[("x", VariantType::Float), ("step", VariantType::Int)],
            &[],
            VariantType::Int,
            h_snappedi,
        ))
        .method(method_with_defaults(
            "sqrt",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_sqrt,
        ))
        .method(method_with_defaults(
            "step_decimals",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Int,
            h_step_decimals,
        ))
        .method(method_vararg("str", &[], VariantType::String, h_str))
        .method(method_with_defaults(
            "str_to_var",
            &[("string", VariantType::String)],
            &[],
            VariantType::Nil,
            h_str_to_var,
        ))
        .method(method_with_defaults(
            "tan",
            &[("angle_rad", VariantType::Float)],
            &[],
            VariantType::Float,
            h_tan,
        ))
        .method(method_with_defaults(
            "tanh",
            &[("x", VariantType::Float)],
            &[],
            VariantType::Float,
            h_tanh,
        ))
        .method(method_with_defaults(
            "type_convert",
            &[("variant", VariantType::Nil), ("type", VariantType::Int)],
            &[],
            VariantType::Nil,
            h_type_convert,
        ))
        .method(method_with_defaults(
            "type_string",
            &[("type", VariantType::Int)],
            &[],
            VariantType::String,
            h_type_string,
        ))
        .method(method_with_defaults(
            "typeof",
            &[("variable", VariantType::Nil)],
            &[],
            VariantType::Int,
            h_typeof,
        ))
        .method(method_with_defaults(
            "var_to_bytes",
            &[("variable", VariantType::Nil)],
            &[],
            VariantType::PackedByteArray,
            h_var_to_bytes,
        ))
        .method(method_with_defaults(
            "var_to_bytes_with_objects",
            &[("variable", VariantType::Nil)],
            &[],
            VariantType::PackedByteArray,
            h_var_to_bytes_with_objects,
        ))
        .method(method_with_defaults(
            "var_to_str",
            &[("variable", VariantType::Nil)],
            &[],
            VariantType::String,
            h_var_to_str,
        ))
        .method(method_with_defaults(
            "weakref",
            &[("obj", VariantType::Nil)],
            &[],
            VariantType::Nil,
            h_weakref,
        ))
        .method(method_with_defaults(
            "wrap",
            &[
                ("value", VariantType::Nil),
                ("min", VariantType::Nil),
                ("max", VariantType::Nil),
            ],
            &[],
            VariantType::Nil,
            h_wrap,
        ))
        .method(method_with_defaults(
            "wrapf",
            &[
                ("value", VariantType::Float),
                ("min", VariantType::Float),
                ("max", VariantType::Float),
            ],
            &[],
            VariantType::Float,
            h_wrapf,
        ))
        .method(method_with_defaults(
            "wrapi",
            &[
                ("value", VariantType::Int),
                ("min", VariantType::Int),
                ("max", VariantType::Int),
            ],
            &[],
            VariantType::Int,
            h_wrapi,
        ));
    let mut builder = builder;
    for name in crate::singletons::IMPLEMENTED {
        builder = builder.named_property(name, VariantType::Object, singleton_property);
    }
    register_class(builder).expect("register @GlobalScope");

    let builder = ClassInfo::new("@GDScript", Some("Object"))
        .abstract_class()
        .method(method_with_defaults(
            "Color8",
            &[
                ("r8", VariantType::Int),
                ("g8", VariantType::Int),
                ("b8", VariantType::Int),
                ("a8", VariantType::Int),
            ],
            &[Variant::Int(255)],
            VariantType::Color,
            h_color8,
        ))
        .method(method_with_defaults(
            "assert",
            &[
                ("condition", VariantType::Bool),
                ("message", VariantType::String),
            ],
            &[Variant::Nil],
            VariantType::Nil,
            h_assert,
        ))
        .method(method_with_defaults(
            "char",
            &[("code", VariantType::Int)],
            &[],
            VariantType::String,
            h_char,
        ))
        .method(method_with_defaults(
            "convert",
            &[("what", VariantType::Nil), ("type", VariantType::Int)],
            &[],
            VariantType::Nil,
            h_convert,
        ))
        .method(method_with_defaults(
            "dict_to_inst",
            &[("dictionary", VariantType::Dictionary)],
            &[],
            VariantType::Object,
            h_dict_to_inst,
        ))
        .method(method_with_defaults(
            "get_stack",
            &[],
            &[],
            VariantType::Array,
            h_get_stack,
        ))
        .method(method_with_defaults(
            "inst_to_dict",
            &[("instance", VariantType::Object)],
            &[],
            VariantType::Dictionary,
            h_inst_to_dict,
        ))
        .method(method_with_defaults(
            "is_instance_of",
            &[("value", VariantType::Nil), ("type", VariantType::Nil)],
            &[],
            VariantType::Bool,
            h_is_instance_of,
        ))
        .method(method_with_defaults(
            "len",
            &[("var", VariantType::Nil)],
            &[],
            VariantType::Int,
            h_len,
        ))
        .method(method_with_defaults(
            "load",
            &[("path", VariantType::String)],
            &[],
            VariantType::Object,
            h_load,
        ))
        .method(method_with_defaults(
            "ord",
            &[("char", VariantType::String)],
            &[],
            VariantType::Int,
            h_ord,
        ))
        .method(method_with_defaults(
            "preload",
            &[("path", VariantType::String)],
            &[],
            VariantType::Object,
            h_preload,
        ))
        .method(method_vararg(
            "print_debug",
            &[],
            VariantType::Nil,
            h_print_debug,
        ))
        .method(method_with_defaults(
            "print_stack",
            &[],
            &[],
            VariantType::Nil,
            h_print_stack,
        ))
        .method(method_vararg("range", &[], VariantType::Array, h_range))
        .method(method_with_defaults(
            "type_exists",
            &[("type", VariantType::StringName)],
            &[],
            VariantType::Bool,
            h_type_exists,
        ));
    register_class(builder).expect("register @GDScript");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::class_db;
    use bodot_core::string::GString;
    use bodot_core::variant::Array;

    fn ready() {
        bodot_core::init_core_classes();
        crate::bag_classes::init_bag_classes();
    }

    /// Invokes a registered method as `Object::call` would, including padding
    /// trailing defaults, but without needing an instantiable virtual class.
    fn call_registered(class: &str, method: &str, args: &[Variant]) -> Result<Variant, String> {
        let info = class_db()
            .find_method(class, method)
            .unwrap_or_else(|| panic!("{class}.{method} is not registered"));
        let handle = Object::new("Object").expect("Object is instantiable");
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let mut call_args = args.to_vec();
        let missing = info.args.len().saturating_sub(call_args.len());
        if missing > 0 {
            let skip = info.defaults.len() - missing;
            call_args.extend(info.defaults[skip..].iter().cloned());
        }
        info.invoke(&mut object, &call_args)
    }

    #[test]
    fn registers_both_virtual_classes() {
        ready();
        for method in [
            "abs",
            "max",
            "rand_from_seed",
            "var_to_bytes",
            "typeof",
            "print",
            "str",
        ] {
            assert!(
                class_db().find_method("@GlobalScope", method).is_some(),
                "@GlobalScope.{method} missing"
            );
        }
        for method in ["range", "len", "Color8", "is_instance_of", "type_exists"] {
            assert!(
                class_db().find_method("@GDScript", method).is_some(),
                "@GDScript.{method} missing"
            );
        }
        assert!(class_db()
            .find_method("@GlobalScope", "not_a_godot_function")
            .is_none());
    }

    #[test]
    fn methods_dispatch_through_classdb() {
        ready();
        assert_eq!(
            call_registered("@GlobalScope", "abs", &[Variant::Int(-4)]).unwrap(),
            Variant::Int(4)
        );
        // Vararg `max` must accept more arguments than it declares.
        assert_eq!(
            call_registered(
                "@GlobalScope",
                "max",
                &[Variant::Int(1), Variant::Int(5), Variant::Int(3)]
            )
            .unwrap(),
            Variant::Int(5)
        );
        let packed = call_registered("@GlobalScope", "rand_from_seed", &[Variant::Int(4)]).unwrap();
        let Variant::PackedInt64Array(values) = packed else {
            panic!("expected PackedInt64Array");
        };
        assert_eq!(values.0, vec![2_879_024_997, 4]);

        assert_eq!(
            call_registered(
                "@GDScript",
                "len",
                &[Variant::String(GString::from_utf8("abc"))]
            )
            .unwrap(),
            Variant::Int(3)
        );
        assert_eq!(
            call_registered("@GDScript", "range", &[Variant::Int(2)]).unwrap(),
            Variant::Array(Array::from_vec(vec![Variant::Int(0), Variant::Int(1)]))
        );
        assert!(matches!(
            call_registered(
                "@GDScript",
                "Color8",
                &[Variant::Int(255), Variant::Int(0), Variant::Int(0)]
            )
            .unwrap(),
            Variant::Color(_)
        ));
    }

    #[test]
    fn singleton_properties_resolve_to_real_objects() {
        crate::init_bag_classes();
        crate::singletons::reset();
        assert!(class_db().find_property("@GlobalScope", "Engine").is_some());
        assert!(class_db().find_property("@GlobalScope", "Input").is_none());
        assert_eq!(
            class_db()
                .get_property_list("@GlobalScope")
                .iter()
                .filter(
                    |property| property.name == bodot_core::string_name::StringName::new("Engine")
                )
                .count(),
            1
        );
        let getter = class_db()
            .find_named_property("@GlobalScope", "Engine")
            .expect("Engine property getter");
        let receiver = Object::new("Object").expect("Object");
        let receiver = receiver.lock().unwrap_or_else(|error| error.into_inner());
        let first = getter(&receiver, "Engine");
        let second = getter(&receiver, "Engine");
        assert!(matches!(first, Variant::Object(id) if id != 0));
        assert_eq!(first, second);
        assert_eq!(crate::singletons::SINGLETONS.len(), 42);
        assert_eq!(crate::singletons::IMPLEMENTED.len(), 20);
    }
}
