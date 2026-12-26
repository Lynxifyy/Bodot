//! Bodot core: object model, Variant, math, IO and resource serialization.
//!
//! Each module names the upstream Godot 4.8 path it mirrors so parity can be
//! audited without guessing.

#![allow(clippy::too_many_arguments)]

pub mod crypto;
pub mod engine;
pub mod global_scope;
pub mod json;
pub mod time;
pub mod error;
pub mod io;
pub mod memory;
pub mod object;
pub mod math;
pub mod node_path;
pub mod node_path_methods;
pub mod regexp;
pub mod string;
pub mod string_methods;
pub mod rid;
pub mod string_name;
pub mod variant;

pub use error::{Error, Result};

/// Registers every `bodot-core` class, mirroring `register_core_types()`. Idempotent;
/// call it before touching `ClassDB` from application code.
pub fn init_core_classes() {
    object::init_object_classes();
    io::resource_loader::init_resource_classes();
    math::init_astar_classes();
    math::init_random_classes();
    math::init_expression_class();
    io::xml_parser::init_xml_parser_class();
    regexp::init_regex_classes();
}
