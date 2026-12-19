//! `uid://` resource identifiers, mirroring `core/io/resource_uid.*`.
//!
//! The alphabet is `a`-`z` followed by `0`-`8` (base 35), digits least
//! significant first, exactly like upstream `uuid_characters[]`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub type ResourceId = i64;
pub const INVALID_ID: ResourceId = -1;
pub const MAX_ID: ResourceId = 0x7FFF_FFFF_FFFF_FFFF;

const UUID_CHARACTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz012345678";
const BASE: u64 = UUID_CHARACTERS.len() as u64;

pub fn id_to_text(mut id: ResourceId) -> String {
    if id < 0 {
        return "uid://<invalid>".to_string();
    }
    let mut tmp = Vec::new();
    loop {
        let c = (id as u64 % BASE) as usize;
        tmp.push(UUID_CHARACTERS[c] as char);
        id /= BASE as i64;
        if id == 0 {
            break;
        }
    }
    tmp.reverse();
    format!("uid://{}", tmp.into_iter().collect::<String>())
}

pub fn text_to_id(text: &str) -> ResourceId {
    let Some(rest) = text.strip_prefix("uid://") else {
        return INVALID_ID;
    };
    if rest == "<invalid>" || rest.is_empty() {
        return INVALID_ID;
    }
    let mut uid: u64 = 0;
    for b in rest.bytes() {
        let digit = if b.is_ascii_lowercase() {
            (b - b'a') as u64
        } else if b.is_ascii_digit() {
            (b - b'0') as u64 + 26
        } else {
            return INVALID_ID;
        };
        if digit >= BASE {
            return INVALID_ID;
        }
        uid = uid.wrapping_mul(BASE).wrapping_add(digit);
    }
    (uid & MAX_ID as u64) as ResourceId
}

/// A UID → path / path → UID cache (`ResourceUID`).
#[derive(Default)]
pub struct ResourceUidCache {
    to_path: HashMap<ResourceId, String>,
    to_id: HashMap<String, ResourceId>,
}

impl ResourceUidCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_id(&mut self, id: ResourceId, path: &str) {
        self.to_path.insert(id, path.to_string());
        self.to_id.insert(path.to_string(), id);
    }

    pub fn get_id_path(&self, id: ResourceId) -> Option<&str> {
        self.to_path.get(&id).map(|s| s.as_str())
    }

    pub fn get_path_id(&self, path: &str) -> Option<ResourceId> {
        self.to_id.get(path).copied()
    }

    pub fn has_id(&self, id: ResourceId) -> bool {
        self.to_path.contains_key(&id)
    }

    pub fn remove_id(&mut self, id: ResourceId) {
        if let Some(path) = self.to_path.remove(&id) {
            self.to_id.remove(&path);
        }
    }

    pub fn set_id(&mut self, id: ResourceId, path: &str) {
        self.add_id(id, path);
    }

    /// Deterministic id derivation for newly imported resources: hash the path
    /// and reserve the value so two paths cannot collide.
    pub fn create_id_for_path(&mut self, path: &str) -> ResourceId {
        let mut id = (crate::crypto::md5(path.as_bytes())[0] as i64) << 40;
        let digest = crate::crypto::md5(path.as_bytes());
        for (i, b) in digest.iter().enumerate() {
            id |= (*b as i64) << (8 * i.min(4));
        }
        id &= MAX_ID;
        while id == INVALID_ID || self.has_id(id) {
            id = (id + 1) & MAX_ID;
        }
        self.add_id(id, path);
        id
    }
}

fn global_cache() -> &'static Mutex<ResourceUidCache> {
    static CACHE: OnceLock<Mutex<ResourceUidCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ResourceUidCache::new()))
}

pub fn add_id(id: ResourceId, path: &str) {
    global_cache().lock().unwrap_or_else(|e| e.into_inner()).add_id(id, path);
}

pub fn get_id_path(id: ResourceId) -> Option<String> {
    global_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_id_path(id)
        .map(|s| s.to_string())
}

pub fn get_path_id(path: &str) -> Option<ResourceId> {
    global_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_path_id(path)
}

pub fn create_id_for_path(path: &str) -> ResourceId {
    global_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .create_id_for_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_encoding_roundtrips_upstream_style_ids() {
        // A real-world UID from a Godot project; decode then re-encode must be
        // stable even though the upstream source comment's max-id example is
        // stale (it does not decode to 0x7FFFFFFFFFFFFFFF).
        assert_eq!(id_to_text(1), "uid://b");
        assert_eq!(text_to_id("uid://b"), 1);
        // Upstream masks decoded ids to 63 bits, so ids above MAX_ID lose the
        // top bit exactly as they do in Godot.
        let id = text_to_id("uid://d4n4ub6itg400");
        assert!(id > 0);
        assert_eq!(text_to_id(&id_to_text(id)), id);
        assert_eq!(id_to_text(MAX_ID), "uid://czstwsuo717zh");
    }

    #[test]
    fn roundtrip_small_ids() {
        for id in [0, 1, 34, 35, 36, 12345, 1 << 40] {
            assert_eq!(text_to_id(&id_to_text(id)), id, "id {id}");
        }
    }

    #[test]
    fn invalid_forms() {
        assert_eq!(text_to_id("res://x"), INVALID_ID);
        assert_eq!(text_to_id("uid://<invalid>"), INVALID_ID);
        assert_eq!(text_to_id("uid://ABC"), INVALID_ID);
        assert_eq!(id_to_text(INVALID_ID), "uid://<invalid>");
    }

    #[test]
    fn cache_tracks_both_directions() {
        let mut cache = ResourceUidCache::new();
        let id = cache.create_id_for_path("res://a.tscn");
        assert_eq!(cache.get_id_path(id), Some("res://a.tscn"));
        assert_eq!(cache.get_path_id("res://a.tscn"), Some(id));
        let other = cache.create_id_for_path("res://b.tscn");
        assert_ne!(id, other);
        cache.remove_id(id);
        assert!(!cache.has_id(id));
    }
}
