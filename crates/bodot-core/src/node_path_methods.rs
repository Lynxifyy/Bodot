//! Builtin `NodePath` method dispatch.
//!
//! Upstream: `core/string/node_path.cpp` and `doc/classes/NodePath.xml`. The
//! GDScript VM and the reflected `NodePath` class share this table.

use crate::node_path::NodePath;
use crate::variant::Variant;

enum Failure {
    Unknown,
    Message(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Message(message)
    }
}

/// Dispatches `name` on `path`. `None` means the name is not a `NodePath` method.
pub fn call(path: &NodePath, name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    let result = (|| -> Result<Variant, Failure> {
        Ok(match name {
            "get_as_property_path" => Variant::NodePath(path.get_as_property_path()),
            "get_concatenated_names" => Variant::StringName(path.get_concatenated_names()),
            "get_concatenated_subnames" => Variant::StringName(path.get_concatenated_subnames()),
            "get_name" => Variant::StringName(path.get_name(index(args, 0)?)),
            "get_name_count" => Variant::Int(path.get_name_count() as i64),
            "get_subname" => Variant::StringName(path.get_subname(index(args, 0)?)),
            "get_subname_count" => Variant::Int(path.get_subname_count() as i64),
            "hash" => Variant::Int(path.hash_value() as i64),
            "is_absolute" => Variant::Bool(path.is_absolute()),
            "is_empty" => Variant::Bool(path.is_empty()),
            "slice" => {
                Variant::NodePath(path.slice(int_arg(args, 0)?, int_or(args, 1, i32::MAX as i64)))
            }
            _ => return Err(Failure::Unknown),
        })
    })();

    match result {
        Ok(value) => Some(Ok(value)),
        Err(Failure::Unknown) => None,
        Err(Failure::Message(message)) => Some(Err(message)),
    }
}

fn int_arg(args: &[Variant], index: usize) -> Result<i64, String> {
    args.get(index)
        .map(Variant::as_int)
        .ok_or_else(|| format!("Too few arguments: need at least {}.", index + 1))
}

fn int_or(args: &[Variant], index: usize, default: i64) -> i64 {
    args.get(index).map(Variant::as_int).unwrap_or(default)
}

/// Out-of-range and negative indexes resolve to the empty name, matching the
/// `ERR_FAIL_INDEX_V` guards upstream.
fn index(args: &[Variant], position: usize) -> Result<usize, String> {
    let value = int_arg(args, position)?;
    Ok(usize::try_from(value).unwrap_or(usize::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_path_queries() {
        let path = NodePath::new("A/B:pos.x");
        assert_eq!(
            call(&path, "get_name_count", &[]),
            Some(Ok(Variant::Int(2)))
        );
        assert_eq!(
            call(&path, "get_name", &[Variant::Int(1)]),
            Some(Ok(Variant::StringName(
                crate::string_name::StringName::new("B")
            )))
        );
        assert_eq!(
            call(&path, "get_concatenated_subnames", &[]),
            Some(Ok(Variant::StringName(
                crate::string_name::StringName::new("pos.x")
            )))
        );
        assert_eq!(
            call(&path, "is_absolute", &[]),
            Some(Ok(Variant::Bool(false)))
        );
        assert_eq!(call(&path, "hash", &[]).map(|r| r.is_ok()), Some(true));
        assert!(call(&path, "nope", &[]).is_none());
    }

    #[test]
    fn default_slice_end_is_the_whole_path() {
        let path = NodePath::new("A/B:pos");
        assert_eq!(
            call(&path, "slice", &[Variant::Int(1)]),
            Some(Ok(Variant::NodePath(NodePath::new("B:pos"))))
        );
    }
}
