//! Bodot core: object model, Variant, math, IO and resource serialization.
//!
//! Each module names the upstream Godot 4.8 path it mirrors so parity can be
//! audited without guessing.

pub mod crypto;
pub mod engine;
pub mod json;
pub mod time;
pub mod error;
pub mod io;
pub mod memory;
pub mod object;
pub mod math;
pub mod node_path;
pub mod string;
pub mod rid;
pub mod string_name;
pub mod variant;

pub use error::{Error, Result};
