//! `SceneState`, the packed-scene bundle, mirroring `SceneState::set_bundled_scene` /
//! `get_bundled_scene` in `scene/resources/packed_scene.cpp` (bundle version 3).
//!
//! This is the payload a `.scn` stores inside the `PackedScene` `_bundled` property, so
//! the array layout here is what makes binary scenes readable by Godot and vice versa.

use bodot_core::error::{Error, Result};
use bodot_core::io::text_resource::{Connection, Header, NodeDef, TextDocument};
use bodot_core::io::variant_text::TextValue;
use bodot_core::string::GString;
use bodot_core::variant::{Array, Dictionary, PackedInt32Array, PackedStringArray, Variant};

pub const PACKED_SCENE_VERSION: i64 = 3;
pub const TYPE_INSTANTIATED: i32 = 0x7FFF_FFFF;
pub const FLAG_INSTANCE_IS_PLACEHOLDER: i32 = 1 << 30;
pub const FLAG_MASK: i32 = (1 << 24) - 1;
pub const NO_PARENT_SAVED: i32 = 0x7FFF_FFFF;
const NAME_INDEX_BITS: u32 = 18;
const NAME_MASK: u32 = (1 << NAME_INDEX_BITS) - 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeData {
    pub parent: i32,
    pub owner: i32,
    pub type_index: i32,
    pub name_index: i32,
    pub instance: i32,
    pub index: i32,
    pub properties: Vec<(i32, i32)>,
    pub groups: Vec<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectionData {
    pub from: i32,
    pub to: i32,
    pub signal: i32,
    pub method: i32,
    pub flags: i32,
    pub binds: Vec<i32>,
    pub unbinds: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneState {
    pub names: Vec<String>,
    pub variants: Vec<Variant>,
    pub nodes: Vec<NodeData>,
    pub connections: Vec<ConnectionData>,
    pub node_paths: Vec<Variant>,
    pub id_paths: Vec<Variant>,
    pub editable_instances: Vec<Variant>,
    pub base_scene: i32,
    pub version: i64,
}

impl SceneState {
    pub fn new() -> Self {
        Self {
            base_scene: -1,
            version: PACKED_SCENE_VERSION,
            ..Default::default()
        }
    }

    fn intern(names: &mut Vec<String>, name: &str) -> i32 {
        if let Some(index) = names.iter().position(|existing| existing == name) {
            return index as i32;
        }
        names.push(name.to_string());
        names.len() as i32 - 1
    }

    fn intern_variant(variants: &mut Vec<Variant>, value: &Variant) -> i32 {
        if let Some(index) = variants.iter().position(|existing| existing == value) {
            return index as i32;
        }
        variants.push(value.clone());
        variants.len() as i32 - 1
    }

    /// `SceneState::set_bundled_scene`.
    pub fn from_bundle(bundle: &Dictionary) -> Result<Self> {
        for key in [
            "names",
            "variants",
            "node_count",
            "nodes",
            "conn_count",
            "conns",
        ] {
            if bundle.get(&Variant::String(GString::from(key))).is_none() {
                return Err(Error::InvalidData);
            }
        }
        let version = bundle
            .get(&Variant::String(GString::from("version")))
            .map(|v| v.as_int())
            .unwrap_or(1);
        if version > PACKED_SCENE_VERSION {
            return Err(Error::InvalidData);
        }

        let names: Vec<String> = match bundle.get(&Variant::String(GString::from("names"))) {
            Some(Variant::PackedStringArray(values)) => {
                values.0.iter().map(|s| s.to_string()).collect()
            }
            Some(Variant::Array(values)) => {
                values.to_vec().iter().map(|v| v.stringify(false)).collect()
            }
            _ => Vec::new(),
        };
        let variants = match bundle.get(&Variant::String(GString::from("variants"))) {
            Some(Variant::Array(values)) => values.to_vec(),
            _ => Vec::new(),
        };
        let node_count = bundle
            .get(&Variant::String(GString::from("node_count")))
            .map(|v| v.as_int())
            .unwrap_or(0) as usize;
        let node_words = int_words(bundle.get(&Variant::String(GString::from("nodes"))))?;
        let conn_count = bundle
            .get(&Variant::String(GString::from("conn_count")))
            .map(|v| v.as_int())
            .unwrap_or(0) as usize;
        let conn_words = int_words(bundle.get(&Variant::String(GString::from("conns"))))?;
        if node_words.len() < node_count || conn_words.len() < conn_count {
            return Err(Error::InvalidData);
        }

        let mut state = Self::new();
        state.version = version;
        state.names = names;
        state.variants = variants;

        let mut cursor = 0usize;
        for _ in 0..node_count {
            let mut take = |count: usize| -> Result<Vec<i32>> {
                let slice = node_words
                    .get(cursor..cursor + count)
                    .ok_or(Error::FileCorrupt)?;
                cursor += count;
                Ok(slice.to_vec())
            };
            let mut node = NodeData {
                parent: take(1)?[0],
                owner: take(1)?[0],
                type_index: take(1)?[0],
                ..Default::default()
            };
            let packed_name = take(1)?[0] as u32;
            node.name_index = (packed_name & NAME_MASK) as i32;
            node.index = (packed_name >> NAME_INDEX_BITS) as i32 - 1;
            node.instance = take(1)?[0];
            let property_count = take(1)?[0].max(0) as usize;
            for _ in 0..property_count {
                let pair = take(2)?;
                node.properties.push((pair[0], pair[1]));
            }
            let group_count = take(1)?[0].max(0) as usize;
            for group in take(group_count)? {
                node.groups.push(group);
            }
            state.nodes.push(node);
        }

        let mut cursor = 0usize;
        for _ in 0..conn_count {
            let mut take = |count: usize| -> Result<Vec<i32>> {
                let slice = conn_words
                    .get(cursor..cursor + count)
                    .ok_or(Error::FileCorrupt)?;
                cursor += count;
                Ok(slice.to_vec())
            };
            let head = take(5)?;
            let mut connection = ConnectionData {
                from: head[0],
                to: head[1],
                signal: head[2],
                method: head[3],
                flags: head[4],
                ..Default::default()
            };
            let bind_count = take(1)?[0].max(0) as usize;
            connection.binds = take(bind_count)?;
            if version >= 3 {
                connection.unbinds = take(1)?[0];
            }
            state.connections.push(connection);
        }

        state.node_paths = variant_list(bundle.get(&Variant::String(GString::from("node_paths"))));
        state.id_paths = variant_list(bundle.get(&Variant::String(GString::from("id_paths"))));
        state.editable_instances =
            variant_list(bundle.get(&Variant::String(GString::from("editable_instances"))));
        state.base_scene = bundle
            .get(&Variant::String(GString::from("base_scene")))
            .map(|v| v.as_int() as i32)
            .unwrap_or(-1);
        Ok(state)
    }

    /// `SceneState::get_bundled_scene`.
    pub fn to_bundle(&self) -> Dictionary {
        let bundle = Dictionary::new();
        let names: Vec<GString> = self
            .names
            .iter()
            .map(|n| GString::from(n.as_str()))
            .collect();
        bundle.insert(
            Variant::String(GString::from("names")),
            Variant::PackedStringArray(PackedStringArray(names)),
        );
        bundle.insert(
            Variant::String(GString::from("variants")),
            Variant::Array(Array::from_vec(self.variants.clone())),
        );
        bundle.insert(
            Variant::String(GString::from("node_count")),
            Variant::Int(self.nodes.len() as i64),
        );

        let mut node_words: Vec<i32> = Vec::new();
        for node in &self.nodes {
            node_words.push(node.parent);
            node_words.push(node.owner);
            node_words.push(node.type_index);
            let mut packed_name = node.name_index as u32;
            // Upstream stores `index + 1` so 0 means "no explicit index".
            if node.index < (1 << (32 - NAME_INDEX_BITS)) - 1 {
                packed_name |= ((node.index + 1) as u32) << NAME_INDEX_BITS;
            }
            node_words.push(packed_name as i32);
            node_words.push(node.instance);
            node_words.push(node.properties.len() as i32);
            for (name, value) in &node.properties {
                node_words.push(*name);
                node_words.push(*value);
            }
            node_words.push(node.groups.len() as i32);
            node_words.extend_from_slice(&node.groups);
        }
        bundle.insert(
            Variant::String(GString::from("nodes")),
            Variant::PackedInt32Array(PackedInt32Array(node_words)),
        );

        let mut conn_words: Vec<i32> = Vec::new();
        for connection in &self.connections {
            conn_words.push(connection.from);
            conn_words.push(connection.to);
            conn_words.push(connection.signal);
            conn_words.push(connection.method);
            conn_words.push(connection.flags);
            conn_words.push(connection.binds.len() as i32);
            conn_words.extend_from_slice(&connection.binds);
            conn_words.push(connection.unbinds);
        }
        bundle.insert(
            Variant::String(GString::from("conn_count")),
            Variant::Int(self.connections.len() as i64),
        );
        bundle.insert(
            Variant::String(GString::from("conns")),
            Variant::PackedInt32Array(PackedInt32Array(conn_words)),
        );

        bundle.insert(
            Variant::String(GString::from("node_paths")),
            Variant::Array(Array::from_vec(self.node_paths.clone())),
        );
        bundle.insert(
            Variant::String(GString::from("id_paths")),
            Variant::Array(Array::from_vec(self.id_paths.clone())),
        );
        bundle.insert(
            Variant::String(GString::from("editable_instances")),
            Variant::Array(Array::from_vec(self.editable_instances.clone())),
        );
        if self.base_scene >= 0 {
            bundle.insert(
                Variant::String(GString::from("base_scene")),
                Variant::Int(self.base_scene as i64),
            );
        }
        bundle.insert(
            Variant::String(GString::from("version")),
            Variant::Int(PACKED_SCENE_VERSION),
        );
        bundle
    }

    /// Builds the state from a parsed `.tscn` document, interning names and variants the
    /// way `SceneState::pack` does.
    pub fn from_document(document: &TextDocument) -> Result<Self> {
        let mut state = Self::new();
        let mut paths: Vec<String> = Vec::new();

        for (position, node) in document.nodes.iter().enumerate() {
            // Root-relative path: the root is "" and children join with "/".
            let path = match node.parent.as_deref() {
                None => String::new(),
                Some(".") => node.name.clone(),
                Some(parent) => format!("{parent}/{}", node.name),
            };
            let parent_index = match &node.parent {
                // "." is the root node itself, which is always index 0.
                Some(parent) if parent == "." => 0,
                Some(parent) => paths
                    .iter()
                    .position(|existing| existing == parent)
                    .map(|index| index as i32)
                    .ok_or(Error::InvalidData)?,
                None => -1,
            };
            let type_index = match &node.type_name {
                Some(type_name) => Self::intern(&mut state.names, type_name),
                None => TYPE_INSTANTIATED,
            };
            let name_index = Self::intern(&mut state.names, &node.name);
            let instance = match &node.instance {
                Some(TextValue::ExtResource(id)) => {
                    let resource = document
                        .ext_resources
                        .iter()
                        .find(|ext| &ext.id == id)
                        .ok_or(Error::InvalidData)?;
                    let loaded =
                        bodot_core::io::resource_loader::ResourceLoader::load(&resource.path)?;
                    let loaded_id = loaded
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_instance_id()
                        .get_id();
                    let value = Variant::Object(loaded_id);
                    Self::intern_variant(&mut state.variants, &value)
                }
                Some(TextValue::SubResource(_)) | Some(TextValue::Resource(_)) => {
                    return Err(Error::Unavailable);
                }
                _ => -1,
            };
            let mut properties = Vec::new();
            for (name, value) in &node.properties {
                let resolved = resolve_text_value(document, value)?;
                let name_index = Self::intern(&mut state.names, name);
                let value_index = Self::intern_variant(&mut state.variants, &resolved);
                properties.push((name_index, value_index));
            }
            let groups = node
                .groups
                .iter()
                .map(|group| Self::intern(&mut state.names, group))
                .collect();
            state.nodes.push(NodeData {
                parent: parent_index,
                owner: if position == 0 { -1 } else { 0 },
                type_index,
                name_index,
                instance,
                index: node.index.map(|index| index as i32).unwrap_or(-1),
                properties,
                groups,
            });
            paths.push(path);
        }

        for connection in &document.connections {
            let from_path = if connection.from == "." {
                ""
            } else {
                connection.from.as_str()
            };
            let to_path = if connection.to == "." {
                ""
            } else {
                connection.to.as_str()
            };
            let from = paths
                .iter()
                .position(|path| path == from_path)
                .ok_or(Error::InvalidData)? as i32;
            let to = paths
                .iter()
                .position(|path| path == to_path)
                .ok_or(Error::InvalidData)? as i32;
            let signal = Self::intern(&mut state.names, &connection.signal);
            let method = Self::intern(&mut state.names, &connection.method);
            let mut binds = Vec::new();
            if let Some(value) = &connection.binds {
                match resolve_text_value(document, value)? {
                    Variant::Array(values) => {
                        for value in values.to_vec() {
                            binds.push(Self::intern_variant(&mut state.variants, &value));
                        }
                    }
                    other => binds.push(Self::intern_variant(&mut state.variants, &other)),
                }
            }
            state.connections.push(ConnectionData {
                from,
                to,
                signal,
                method,
                flags: connection.flags.unwrap_or(0) as i32,
                binds,
                unbinds: connection.unbinds.unwrap_or(0) as i32,
            });
        }

        state.editable_instances = document
            .editable
            .iter()
            .map(|path| Variant::String(GString::from(path.as_str())))
            .collect();
        Ok(state)
    }

    /// Rebuilds a text document from the bundle so the existing `.tscn` instantiation
    /// path can build the scene.
    pub fn to_document(&self) -> Result<TextDocument> {
        let name_at = |index: i32| -> Result<String> {
            if index < 0 {
                return Err(Error::InvalidData);
            }
            self.names
                .get(index as usize)
                .cloned()
                .ok_or(Error::FileCorrupt)
        };

        let mut paths: Vec<String> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let name = name_at(node.name_index)?;
            let path = if node.parent < 0 || node.parent == NO_PARENT_SAVED {
                String::new()
            } else if node.parent == 0 {
                name
            } else {
                let parent = paths.get(node.parent as usize).ok_or(Error::FileCorrupt)?;
                format!("{parent}/{name}")
            };
            paths.push(path);
        }

        let mut document = TextDocument {
            header: Header {
                tag: "gd_scene".to_string(),
                load_steps: 1,
                format: 3,
                uid: None,
                resource_type: None,
                script_class: None,
                extra: Vec::new(),
            },
            ..Default::default()
        };
        let mut ext_ids: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();

        for (position, node) in self.nodes.iter().enumerate() {
            let type_name = if node.type_index == TYPE_INSTANTIATED {
                None
            } else {
                Some(name_at(node.type_index)?)
            };
            let instance =
                if node.instance >= 0 && (node.instance & FLAG_INSTANCE_IS_PLACEHOLDER) == 0 {
                    match self.variants.get((node.instance & FLAG_MASK) as usize) {
                        Some(Variant::Object(id)) => {
                            let handle = bodot_core::object::ObjectDb::get(
                                bodot_core::object::ObjectId::from_raw(*id),
                            )
                            .ok_or(Error::FileCorrupt)?;
                            let path = handle
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .get_path()
                                .to_string();
                            if path.is_empty() {
                                return Err(Error::InvalidData);
                            }
                            let next_id = ext_ids.len() + 1;
                            let ext_id = ext_ids
                                .entry(path.clone())
                                .or_insert_with(|| format!("{next_id}_instance"));
                            if !document.ext_resources.iter().any(|ext| &ext.id == ext_id) {
                                document.ext_resources.push(
                                    bodot_core::io::text_resource::ExtResource {
                                        type_name: "PackedScene".to_string(),
                                        path: path.clone(),
                                        uid: None,
                                        id: ext_id.clone(),
                                    },
                                );
                            }
                            Some(TextValue::ExtResource(ext_id.clone()))
                        }
                        _ => None,
                    }
                } else {
                    None
                };

            let mut properties = Vec::new();
            for (name_index, value_index) in &node.properties {
                let name = name_at(*name_index)?;
                let value = self
                    .variants
                    .get(*value_index as usize)
                    .ok_or(Error::FileCorrupt)?
                    .clone();
                properties.push((name, object_value_to_text(value, &mut document)));
            }
            let groups = node
                .groups
                .iter()
                .map(|index| name_at(*index))
                .collect::<Result<Vec<_>>>()?;

            document.nodes.push(NodeDef {
                name: name_at(node.name_index)?,
                type_name,
                parent: if position == 0 || node.parent < 0 || node.parent == NO_PARENT_SAVED {
                    None
                } else if node.parent == 0 {
                    // Direct children of the root use "." in the text format.
                    Some(".".to_string())
                } else {
                    Some(paths[node.parent as usize].clone())
                },
                owner: None,
                instance,
                instance_placeholder: None,
                groups,
                index: if node.index >= 0 {
                    Some(node.index as i64)
                } else {
                    None
                },
                properties,
                extra: Vec::new(),
            });
        }

        for connection in &self.connections {
            let mut binds = Vec::new();
            for bind in &connection.binds {
                binds.push(
                    self.variants
                        .get(*bind as usize)
                        .ok_or(Error::FileCorrupt)?
                        .clone(),
                );
            }
            let from = paths
                .get(connection.from as usize)
                .ok_or(Error::FileCorrupt)?
                .clone();
            let to = paths
                .get(connection.to as usize)
                .ok_or(Error::FileCorrupt)?
                .clone();
            document.connections.push(Connection {
                signal: name_at(connection.signal)?,
                from: if from.is_empty() {
                    ".".to_string()
                } else {
                    from
                },
                to: if to.is_empty() { ".".to_string() } else { to },
                method: name_at(connection.method)?,
                flags: Some(connection.flags as i64),
                binds: if binds.is_empty() {
                    None
                } else {
                    Some(TextValue::Variant(Variant::Array(Array::from_vec(binds))))
                },
                unbinds: if connection.unbinds != 0 {
                    Some(connection.unbinds as i64)
                } else {
                    None
                },
                extra: Vec::new(),
            });
        }

        document.editable = self
            .editable_instances
            .iter()
            .map(|value| value.stringify(false))
            .collect();
        Ok(document)
    }
}

fn int_words(value: Option<Variant>) -> Result<Vec<i32>> {
    match value.as_ref() {
        Some(Variant::PackedInt32Array(values)) => Ok(values.0.clone()),
        Some(Variant::Array(values)) => {
            Ok(values.to_vec().iter().map(|v| v.as_int() as i32).collect())
        }
        None => Err(Error::InvalidData),
        _ => Err(Error::InvalidData),
    }
}

fn variant_list(value: Option<Variant>) -> Vec<Variant> {
    match value.as_ref() {
        Some(Variant::Array(values)) => values.to_vec(),
        Some(Variant::PackedInt32Array(values)) => {
            values.0.iter().map(|v| Variant::Int(*v as i64)).collect()
        }
        _ => Vec::new(),
    }
}

fn resolve_text_value(document: &TextDocument, value: &TextValue) -> Result<Variant> {
    Ok(match value {
        TextValue::Variant(v) => v.clone(),
        TextValue::ExtResource(id) => {
            let resource = document
                .ext_resources
                .iter()
                .find(|ext| &ext.id == id)
                .ok_or(Error::InvalidData)?;
            let loaded = bodot_core::io::resource_loader::ResourceLoader::load(&resource.path)?;
            let id = loaded
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_instance_id()
                .get_id();
            Variant::Object(id)
        }
        TextValue::SubResource(_) | TextValue::Resource(_) => return Err(Error::Unavailable),
        TextValue::Array(values) | TextValue::TypedArray { values, .. } => {
            let values = values
                .iter()
                .map(|value| resolve_text_value(document, value))
                .collect::<Result<Vec<_>>>()?;
            Variant::Array(Array::from_vec(values))
        }
        TextValue::Dictionary(entries) | TextValue::TypedDictionary { entries, .. } => {
            let dict = bodot_core::variant::Dictionary::new();
            for (key, value) in entries {
                dict.insert(
                    resolve_text_value(document, key)?,
                    resolve_text_value(document, value)?,
                );
            }
            Variant::Dictionary(dict)
        }
    })
}

/// Inline object values become `ExtResource` entries, as the text writer does.
fn object_value_to_text(value: Variant, document: &mut TextDocument) -> TextValue {
    match value {
        Variant::Object(id) if id != 0 => {
            let Some(handle) =
                bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
            else {
                return TextValue::Variant(Variant::Object(id));
            };
            let (path, class) = {
                let object = handle.lock().unwrap_or_else(|e| e.into_inner());
                (
                    object.get_path().to_string(),
                    object.get_class().to_string(),
                )
            };
            if path.is_empty() {
                return TextValue::Variant(Variant::Object(id));
            }
            let existing = document
                .ext_resources
                .iter()
                .find(|ext| ext.path == path)
                .map(|ext| ext.id.clone());
            let ext_id = match existing {
                Some(id) => id,
                None => {
                    let id = format!("{}_ref", document.ext_resources.len() + 1);
                    document
                        .ext_resources
                        .push(bodot_core::io::text_resource::ExtResource {
                            type_name: class,
                            path,
                            uid: None,
                            id: id.clone(),
                        });
                    id
                }
            };
            TextValue::ExtResource(ext_id)
        }
        other => TextValue::Variant(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::io::text_resource::TextDocument;

    fn sample_state() -> SceneState {
        let mut state = SceneState::new();
        let type_index = SceneState::intern(&mut state.names, "Node2D");
        let name_index = SceneState::intern(&mut state.names, "Root");
        let property_name = SceneState::intern(&mut state.names, "position");
        let value = Variant::Vector2(bodot_core::math::Vector2::new(3.0, 4.0));
        let value_index = SceneState::intern_variant(&mut state.variants, &value);
        let group = SceneState::intern(&mut state.names, "enemies");
        state.nodes.push(NodeData {
            parent: -1,
            owner: -1,
            type_index,
            name_index,
            instance: -1,
            index: 2,
            properties: vec![(property_name, value_index)],
            groups: vec![group],
        });
        let child_type = SceneState::intern(&mut state.names, "Sprite2D");
        let child_name = SceneState::intern(&mut state.names, "Sprite");
        let parent_index = 0;
        state.nodes.push(NodeData {
            parent: parent_index,
            owner: 0,
            type_index: child_type,
            name_index: child_name,
            instance: -1,
            index: -1,
            properties: Vec::new(),
            groups: Vec::new(),
        });
        let signal = SceneState::intern(&mut state.names, "ready");
        let method = SceneState::intern(&mut state.names, "_on_ready");
        state.connections.push(ConnectionData {
            from: 0,
            to: 1,
            signal,
            method,
            flags: 1,
            binds: vec![value_index],
            unbinds: 2,
        });
        state
    }

    #[test]
    fn bundle_round_trips_every_field() {
        let state = sample_state();
        let bundle = state.to_bundle();
        assert_eq!(
            bundle.get(&Variant::String(GString::from("node_count"))),
            Some(Variant::Int(2))
        );
        assert_eq!(
            bundle.get(&Variant::String(GString::from("version"))),
            Some(Variant::Int(PACKED_SCENE_VERSION))
        );

        let decoded = SceneState::from_bundle(&bundle).expect("decodes");
        assert_eq!(decoded.names, state.names);
        assert_eq!(decoded.variants, state.variants);
        assert_eq!(decoded.nodes, state.nodes);
        assert_eq!(decoded.connections, state.connections);
        assert_eq!(decoded.version, PACKED_SCENE_VERSION);
        assert_eq!(decoded.base_scene, -1);
    }

    #[test]
    fn name_index_packing_preserves_child_index() {
        let state = sample_state();
        let bundle = state.to_bundle();
        let words = match bundle.get(&Variant::String(GString::from("nodes"))) {
            Some(Variant::PackedInt32Array(values)) => values.0.clone(),
            other => panic!("unexpected nodes value: {other:?}"),
        };
        // Root record: parent, owner, type, name|index<<18, instance, prop count.
        let packed = words[3] as u32;
        assert_eq!(packed & NAME_MASK, 1, "root is names[1]");
        assert_eq!(packed >> NAME_INDEX_BITS, 3, "index 2 is stored as 3");

        let decoded = SceneState::from_bundle(&bundle).unwrap();
        assert_eq!(decoded.nodes[0].index, 2);
        assert_eq!(decoded.nodes[1].index, -1);
    }

    #[test]
    fn rejects_newer_versions_and_missing_keys() {
        let bundle = sample_state().to_bundle();
        bundle.insert(
            Variant::String(GString::from("version")),
            Variant::Int(PACKED_SCENE_VERSION + 1),
        );
        assert_eq!(SceneState::from_bundle(&bundle), Err(Error::InvalidData));

        let empty = Dictionary::new();
        assert_eq!(SceneState::from_bundle(&empty), Err(Error::InvalidData));
    }

    #[test]
    fn document_round_trip_keeps_nodes_and_connections() {
        let text = r#"
[gd_scene load_steps=2 format=3]

[node name="Root" type="Node2D"]

[node name="Sprite" type="Sprite2D" parent="." groups=["enemies"]]
position = Vector2(3, 4)

[connection signal="ready" from="." to="Sprite" method="_on_ready" binds=[1]]
"#;
        let document = TextDocument::parse(text).expect("parses");
        let state = SceneState::from_document(&document).expect("converts");
        assert_eq!(state.nodes.len(), 2);
        assert_eq!(state.connections.len(), 1);
        assert_eq!(state.nodes[0].parent, -1);
        assert_eq!(state.nodes[1].parent, 0);
        assert_eq!(state.nodes[1].index, -1);
        assert_eq!(state.nodes[1].groups.len(), 1);

        let rebuilt = state.to_document().expect("rebuilds");
        assert_eq!(rebuilt.nodes.len(), 2);
        assert_eq!(rebuilt.nodes[0].name, "Root");
        assert_eq!(rebuilt.nodes[0].type_name.as_deref(), Some("Node2D"));
        assert_eq!(rebuilt.nodes[1].name, "Sprite");
        assert_eq!(rebuilt.nodes[1].parent.as_deref(), Some("."));
        assert_eq!(rebuilt.nodes[1].groups, vec!["enemies".to_string()]);
        assert!(rebuilt.nodes[1]
            .properties
            .iter()
            .any(|(name, _)| name == "position"));
        assert_eq!(rebuilt.connections.len(), 1);
        assert_eq!(rebuilt.connections[0].from, ".");
        assert_eq!(rebuilt.connections[0].to, "Sprite");
        assert_eq!(rebuilt.connections[0].method, "_on_ready");

        let reparsed = TextDocument::parse(&rebuilt.serialize()).expect("reparses");
        assert_eq!(reparsed.nodes.len(), 2);
    }
}
