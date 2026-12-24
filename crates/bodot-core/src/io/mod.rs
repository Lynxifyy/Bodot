//! IO layer: `core/io` equivalents.

pub mod config_file;
pub mod fs;
pub mod image;
pub mod inflate;
pub mod resource_loader;
pub mod resource_binary;
pub mod marshalls;
pub mod pck;
pub mod png;
pub mod project;
pub mod text_resource;
pub mod uid;
pub mod xml_parser;
pub mod variant_text;

pub use config_file::ConfigFile;
pub use fs::{DirAccess, FileAccess, Mode};
pub use pck::{PckPacker, PckReader};
pub use project::ProjectSettings;
pub use text_resource::TextDocument;

#[cfg(test)]
pub(crate) fn test_serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}
