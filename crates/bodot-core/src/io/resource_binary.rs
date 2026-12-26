//! Binary `.res` / `.scn` resource containers, mirroring
//! `core/io/resource_format_binary.cpp` (format version 6).
//!
//! The document model keeps object references symbolic (`InternalRef` /
//! `ExternalRef`) until the whole file is parsed, because internal resource
//! offsets are patched at the end of the file.

use crate::error::{Error, Result};
use crate::math::{
    Aabb, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use crate::node_path::NodePath;
use crate::object::{class_db, ObjectHandle};
use crate::rid::Rid;
use crate::string::GString;
use crate::string_name::StringName;
use crate::variant::{
    Array, Dictionary, PackedByteArray, PackedColorArray, PackedFloat32Array, PackedFloat64Array,
    PackedInt32Array, PackedInt64Array, PackedStringArray, PackedVector2Array, PackedVector3Array,
    PackedVector4Array, Variant,
};

pub const FORMAT_VERSION: u32 = 6;
const RESERVED_FIELDS: usize = 11;

const VARIANT_NIL: u32 = 1;
const VARIANT_BOOL: u32 = 2;
const VARIANT_INT: u32 = 3;
const VARIANT_FLOAT: u32 = 4;
const VARIANT_STRING: u32 = 5;
const VARIANT_VECTOR2: u32 = 10;
const VARIANT_RECT2: u32 = 11;
const VARIANT_VECTOR3: u32 = 12;
const VARIANT_PLANE: u32 = 13;
const VARIANT_QUATERNION: u32 = 14;
const VARIANT_AABB: u32 = 15;
const VARIANT_BASIS: u32 = 16;
const VARIANT_TRANSFORM3D: u32 = 17;
const VARIANT_TRANSFORM2D: u32 = 18;
const VARIANT_COLOR: u32 = 20;
const VARIANT_NODE_PATH: u32 = 22;
const VARIANT_RID: u32 = 23;
const VARIANT_OBJECT: u32 = 24;
const VARIANT_INPUT_EVENT: u32 = 25;
const VARIANT_DICTIONARY: u32 = 26;
const VARIANT_ARRAY: u32 = 30;
const VARIANT_PACKED_BYTE_ARRAY: u32 = 31;
const VARIANT_PACKED_INT32_ARRAY: u32 = 32;
const VARIANT_PACKED_FLOAT32_ARRAY: u32 = 33;
const VARIANT_PACKED_STRING_ARRAY: u32 = 34;
const VARIANT_PACKED_VECTOR3_ARRAY: u32 = 35;
const VARIANT_PACKED_COLOR_ARRAY: u32 = 36;
const VARIANT_PACKED_VECTOR2_ARRAY: u32 = 37;
const VARIANT_INT64: u32 = 40;
const VARIANT_DOUBLE: u32 = 41;
const VARIANT_CALLABLE: u32 = 42;
const VARIANT_SIGNAL: u32 = 43;
const VARIANT_STRING_NAME: u32 = 44;
const VARIANT_VECTOR2I: u32 = 45;
const VARIANT_RECT2I: u32 = 46;
const VARIANT_VECTOR3I: u32 = 47;
const VARIANT_PACKED_INT64_ARRAY: u32 = 48;
const VARIANT_PACKED_FLOAT64_ARRAY: u32 = 49;
const VARIANT_VECTOR4: u32 = 50;
const VARIANT_VECTOR4I: u32 = 51;
const VARIANT_PROJECTION: u32 = 52;
const VARIANT_PACKED_VECTOR4_ARRAY: u32 = 53;

const OBJECT_EMPTY: u32 = 0;
const OBJECT_EXTERNAL_RESOURCE: u32 = 1;
const OBJECT_INTERNAL_RESOURCE: u32 = 2;
const OBJECT_EXTERNAL_RESOURCE_INDEX: u32 = 3;

const FORMAT_FLAG_NAMED_SCENE_IDS: u32 = 1;
const FORMAT_FLAG_UIDS: u32 = 2;
const FORMAT_FLAG_REAL_T_IS_DOUBLE: u32 = 4;
const FORMAT_FLAG_HAS_SCRIPT_CLASS: u32 = 8;
const COMPRESSED_MAGIC: &[u8; 4] = b"RSCC";
const COMPRESSED_BLOCK_SIZE: u32 = 4096;
const COMPRESSION_MODE_ZSTD: u32 = 2;

/// A property value before object references are resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum RawValue {
    Variant(Variant),
    InternalRef(usize),
    ExternalRef(usize),
    /// Pre-format-4 files store the type and path inline.
    ExternalPath {
        type_name: String,
        path: String,
    },
    Array(Vec<RawValue>),
    Dictionary(Vec<(RawValue, RawValue)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExternalResource {
    pub type_name: String,
    pub path: String,
    pub uid: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InternalResource {
    pub path: String,
    pub type_name: String,
    pub properties: Vec<(String, RawValue)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BinaryResource {
    /// Main-resource path recorded in the internal resource table.
    pub path: String,
    pub type_name: String,
    pub uid: u64,
    pub script_class: Option<String>,
    pub properties: Vec<(String, RawValue)>,
    pub external: Vec<ExternalResource>,
    pub internal: Vec<InternalResource>,
}

impl BinaryResource {
    /// Parses a `.res` file (normal, compressed, or trailing-magic form).
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let compressed;
        let (bytes, body_start) = if bytes.starts_with(COMPRESSED_MAGIC) {
            compressed = decompress(bytes)?;
            (compressed.as_slice(), 0)
        } else if bytes.starts_with(b"RSRC") {
            (bytes, 4)
        } else {
            return Err(Error::FileUnrecognized);
        };
        let mut r = Reader::new(bytes);
        r.pos = body_start;
        let big_endian = r.u32()? != 0;
        let _use_real64 = r.u32()?;
        if big_endian {
            // Godot only writes little-endian files on little-endian hosts; a
            // big-endian file must still parse, so swap the reader.
            r.big_endian = true;
        }
        let ver_major = r.u32()?;
        let _ver_minor = r.u32()?;
        let ver_format = r.u32()?;
        if ver_major > 4 || ver_format > FORMAT_VERSION {
            return Err(Error::FileUnrecognized);
        }
        let type_name = r.unicode_string()?;
        let _importmd = r.u64()?;
        let flags = r.u32()?;
        r.real_is_double = flags & FORMAT_FLAG_REAL_T_IS_DOUBLE != 0;
        let using_uids = flags & FORMAT_FLAG_UIDS != 0;
        let uid = if using_uids { r.u64()? } else { 0 };
        let script_class = if flags & FORMAT_FLAG_HAS_SCRIPT_CLASS != 0 {
            Some(r.unicode_string()?)
        } else {
            None
        };
        for _ in 0..RESERVED_FIELDS {
            r.u32()?;
        }

        let string_count = r.u32()? as usize;
        let mut strings = Vec::with_capacity(string_count);
        for _ in 0..string_count {
            strings.push(StringName::new(&r.unicode_string()?));
        }

        let ext_count = r.u32()? as usize;
        let mut external = Vec::with_capacity(ext_count);
        for _ in 0..ext_count {
            let type_name = r.unicode_string()?;
            let path = r.unicode_string()?;
            let uid = if using_uids { r.u64()? } else { 0 };
            external.push(ExternalResource {
                type_name,
                path,
                uid,
            });
        }

        let int_count = r.u32()? as usize;
        let mut index = Vec::with_capacity(int_count);
        for _ in 0..int_count {
            let path = r.unicode_string()?;
            let offset = r.u64()? as usize;
            index.push((path, offset));
        }
        let main_path = index
            .first()
            .map(|(path, _)| path.clone())
            .unwrap_or_default();

        let mut internal = Vec::with_capacity(int_count);
        for (path, offset) in index {
            r.pos = body_start + offset;
            let type_name = r.unicode_string()?;
            let prop_count = r.u32()? as usize;
            let mut properties = Vec::with_capacity(prop_count);
            for _ in 0..prop_count {
                let name_idx = r.u32()? as usize;
                let name = strings.get(name_idx).ok_or(Error::FileCorrupt)?.to_string();
                let value = r.value(&strings, ver_format)?;
                properties.push((name, value));
            }
            internal.push(InternalResource {
                path,
                type_name,
                properties,
            });
        }

        // The first internal entry is the main resource; keep it out of the
        // subresource list so `to_object` and `from_object` agree.
        let (type_name, properties) = if internal.is_empty() {
            (type_name, Vec::new())
        } else {
            let main = internal.remove(0);
            (main.type_name, main.properties)
        };
        Ok(Self {
            path: main_path,
            type_name,
            uid,
            script_class,
            properties,
            external,
            internal,
        })
    }

    /// Serializes to the normal (non-compressed) `.res` layout.
    pub fn serialize(&self) -> Result<Vec<u8>> {
        self.serialize_with_flags(false)
    }

    /// Serializes with `ResourceSaver::FLAG_COMPRESS` semantics: the body is
    /// wrapped in the `RSCC` block container instead of a leading `RSRC`.
    pub fn serialize_with_flags(&self, compress: bool) -> Result<Vec<u8>> {
        let body = self.serialize_body()?;
        if compress {
            compress_body(&body)
        } else {
            let mut out = Vec::with_capacity(body.len() + 4);
            out.extend_from_slice(b"RSRC");
            out.extend_from_slice(&body);
            Ok(out)
        }
    }

    fn serialize_body(&self) -> Result<Vec<u8>> {
        let mut strings: Vec<StringName> = Vec::new();
        let mut out = Vec::new();
        out.extend_from_slice(&0u32.to_le_bytes()); // big endian
        out.extend_from_slice(&0u32.to_le_bytes()); // use_real64
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        write_unicode(&mut out, &self.type_name);
        out.extend_from_slice(&0u64.to_le_bytes()); // importmd offset
        let mut flags = FORMAT_FLAG_NAMED_SCENE_IDS | FORMAT_FLAG_UIDS;
        if self.script_class.is_some() {
            flags |= FORMAT_FLAG_HAS_SCRIPT_CLASS;
        }
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&self.uid.to_le_bytes());
        if let Some(class) = &self.script_class {
            write_unicode(&mut out, class);
        }
        for _ in 0..RESERVED_FIELDS {
            out.extend_from_slice(&0u32.to_le_bytes());
        }

        // Collect every property name first: the string table precedes bodies.
        let mut all_props: Vec<(&str, &RawValue)> = Vec::new();
        for (name, value) in &self.properties {
            all_props.push((name.as_str(), value));
        }
        for res in &self.internal {
            for (name, value) in &res.properties {
                all_props.push((name.as_str(), value));
            }
        }
        for (name, _) in &all_props {
            if !strings.iter().any(|s| s.as_str() == *name) {
                strings.push(StringName::new(name));
            }
        }

        out.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        for s in &strings {
            write_unicode(&mut out, s.as_str());
        }

        out.extend_from_slice(&(self.external.len() as u32).to_le_bytes());
        for ext in &self.external {
            write_unicode(&mut out, &ext.type_name);
            write_unicode(&mut out, &ext.path);
            out.extend_from_slice(&ext.uid.to_le_bytes());
        }

        let main = InternalResource {
            path: self.path.clone(),
            type_name: self.type_name.clone(),
            properties: self.properties.clone(),
        };
        let bodies: Vec<&InternalResource> =
            std::iter::once(&main).chain(self.internal.iter()).collect();

        out.extend_from_slice(&(bodies.len() as u32).to_le_bytes());
        let mut offset_slots = Vec::with_capacity(bodies.len());
        for res in &bodies {
            write_unicode(&mut out, &res.path);
            offset_slots.push(out.len());
            out.extend_from_slice(&0u64.to_le_bytes());
        }

        for (res, slot) in bodies.iter().zip(offset_slots.iter()) {
            let offset = out.len() as u64;
            write_unicode(&mut out, &res.type_name);
            out.extend_from_slice(&(res.properties.len() as u32).to_le_bytes());
            for (name, value) in &res.properties {
                let idx = strings
                    .iter()
                    .position(|s| s.as_str() == name)
                    .ok_or(Error::Bug)?;
                out.extend_from_slice(&(idx as u32).to_le_bytes());
                write_raw(&mut out, value)?;
            }
            out[*slot..*slot + 8].copy_from_slice(&offset.to_le_bytes());
        }
        out.extend_from_slice(b"RSRC");
        Ok(out)
    }

    /// Builds a document from a live `Object` graph (main resource + built-in
    /// subresources + external resource references).
    pub fn from_object(object: &ObjectHandle) -> Result<Self> {
        let main_id = object
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        let (main_class, main_path) = {
            let obj = object.lock().unwrap_or_else(|e| e.into_inner());
            (obj.get_class().to_string(), obj.get_path().to_string())
        };

        let mut internals: Vec<ObjectHandle> = vec![object.clone()];
        let mut externals: Vec<ExternalResource> = Vec::new();
        let mut refs: std::collections::HashMap<u64, RefKind> = std::collections::HashMap::new();
        refs.insert(main_id, RefKind::Internal(0));

        let mut queue = vec![main_id];
        while let Some(id) = queue.pop() {
            let Some(handle) = crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(id))
            else {
                continue;
            };
            let values = snapshot_values(&handle);
            let mut child_ids = Vec::new();
            for value in &values {
                collect_object_refs(value, &mut child_ids);
            }
            for child_id in child_ids {
                if refs.contains_key(&child_id) {
                    continue;
                }
                let Some(child) =
                    crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(child_id))
                else {
                    continue;
                };
                let (is_resource, built_in, class, path, unique_id) = {
                    let child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        child_obj.is_resource(),
                        child_obj.is_built_in(),
                        child_obj.get_class().to_string(),
                        child_obj.get_path().to_string(),
                        child_obj.resource().scene_unique_id.clone(),
                    )
                };
                if !is_resource {
                    continue;
                }
                if built_in || path.is_empty() {
                    let index = internals.len();
                    internals.push(child.clone());
                    refs.insert(child_id, RefKind::Internal(index));
                    queue.push(child_id);
                } else if !externals.iter().any(|e| e.path == path) {
                    let index = externals.len();
                    externals.push(ExternalResource {
                        type_name: class,
                        uid: crate::io::uid::get_path_id(&path).unwrap_or(0) as u64,
                        path,
                    });
                    refs.insert(child_id, RefKind::External(index));
                }
                let _ = unique_id;
            }
        }

        let mut internal_docs = Vec::new();
        for (index, handle) in internals.iter().skip(1).enumerate() {
            let (unique_id, class) = {
                let obj = handle.lock().unwrap_or_else(|e| e.into_inner());
                (
                    obj.resource().scene_unique_id.clone(),
                    obj.get_class().to_string(),
                )
            };
            let local_id = if unique_id.is_empty() {
                index.to_string()
            } else {
                unique_id
            };
            internal_docs.push(InternalResource {
                path: format!("local://{local_id}"),
                type_name: class,
                properties: encode_properties(handle, &refs)?,
            });
        }
        Ok(Self {
            path: main_path.clone(),
            type_name: main_class,
            uid: crate::io::uid::get_path_id(&main_path).unwrap_or(0) as u64,
            script_class: None,
            properties: encode_properties(object, &refs)?,
            external: externals,
            internal: internal_docs,
        })
    }

    /// Instantiates the document: internal resources first, then references.
    pub fn to_object(&self) -> Result<ObjectHandle> {
        crate::io::resource_loader::init_resource_classes();
        let mut objects: Vec<ObjectHandle> = Vec::with_capacity(self.internal.len() + 1);
        let mut types: Vec<String> = Vec::with_capacity(self.internal.len() + 1);
        types.push(self.type_name.clone());
        for res in &self.internal {
            types.push(res.type_name.clone());
        }
        for type_name in &types {
            if !class_db().can_instantiate(type_name) {
                return Err(Error::InvalidData);
            }
            objects.push(
                class_db()
                    .instantiate(type_name)
                    .ok_or(Error::InvalidData)?,
            );
        }
        // Mark built-in subresources so they are recognized on re-save.
        for (i, res) in self.internal.iter().enumerate() {
            if let Some(id) = res.path.strip_prefix("local://") {
                let mut obj = objects[i + 1].lock().unwrap_or_else(|e| e.into_inner());
                obj.resource_mut().scene_unique_id = id.to_string();
            }
        }

        for (i, res) in self.internal.iter().enumerate() {
            let props = resolve_properties(&res.properties, &objects, &self.external)?;
            let mut obj = objects[i + 1].lock().unwrap_or_else(|e| e.into_inner());
            for (name, value) in props {
                obj.set(&name, value);
            }
        }
        let props = resolve_properties(&self.properties, &objects, &self.external)?;
        let main = objects[0].clone();
        {
            let mut obj = main.lock().unwrap_or_else(|e| e.into_inner());
            for (name, value) in props {
                obj.set(&name, value);
            }
        }
        Ok(main)
    }
}

#[derive(Clone, Copy, Debug)]
enum RefKind {
    Internal(usize),
    External(usize),
}

fn collect_object_refs(value: &Variant, out: &mut Vec<u64>) {
    match value {
        Variant::Object(id) if *id != 0 => out.push(*id),
        Variant::Array(a) => {
            for v in a.to_vec() {
                collect_object_refs(&v, out);
            }
        }
        Variant::Dictionary(d) => {
            for (k, v) in d.entries() {
                collect_object_refs(&k, out);
                collect_object_refs(&v, out);
            }
        }
        _ => {}
    }
}

fn snapshot_values(object: &ObjectHandle) -> Vec<Variant> {
    let obj = object.lock().unwrap_or_else(|e| e.into_inner());
    obj.get_property_list()
        .into_iter()
        .filter(|p| p.usage.has(crate::object::PropertyUsage::STORAGE))
        .map(|p| obj.get(p.name.as_str()))
        .collect()
}

fn encode_properties(
    object: &ObjectHandle,
    refs: &std::collections::HashMap<u64, RefKind>,
) -> Result<Vec<(String, RawValue)>> {
    let obj = object.lock().unwrap_or_else(|e| e.into_inner());
    let class = obj.get_class().to_string();
    let defaults = class_db().instantiate(&class).map(|handle| {
        let default_object = handle.lock().unwrap_or_else(|e| e.into_inner());
        default_object
            .get_property_list()
            .into_iter()
            .map(|info| {
                (
                    info.name.to_string(),
                    default_object.get(info.name.as_str()),
                )
            })
            .collect::<std::collections::HashMap<_, _>>()
    });
    let mut out = Vec::new();
    for info in obj.get_property_list() {
        if !info.usage.has(crate::object::PropertyUsage::STORAGE) {
            continue;
        }
        let name = info.name.to_string();
        if name == "script" || name == "resource_scene_unique_id" {
            continue;
        }
        let value = obj.get(&name);
        let registered = class_db()
            .find_property(&class, &name)
            .and_then(|def| def.default.clone());
        let default = registered.or_else(|| {
            defaults
                .as_ref()
                .and_then(|values| values.get(&name).cloned())
        });
        if default.as_ref() == Some(&value) {
            continue;
        }
        out.push((name, encode_raw(&value, refs)?));
    }
    Ok(out)
}

fn encode_raw(value: &Variant, refs: &std::collections::HashMap<u64, RefKind>) -> Result<RawValue> {
    Ok(match value {
        Variant::Object(id) => {
            if *id == 0 {
                RawValue::Variant(Variant::Nil)
            } else {
                match refs.get(id) {
                    Some(RefKind::Internal(i)) => RawValue::InternalRef(*i),
                    Some(RefKind::External(i)) => RawValue::ExternalRef(*i),
                    None => RawValue::Variant(Variant::Nil),
                }
            }
        }
        Variant::Array(a) => {
            let mut values = Vec::new();
            for v in a.to_vec() {
                values.push(encode_raw(&v, refs)?);
            }
            RawValue::Array(values)
        }
        Variant::Dictionary(d) => {
            let mut entries = Vec::new();
            for (k, v) in d.entries() {
                entries.push((encode_raw(&k, refs)?, encode_raw(&v, refs)?));
            }
            RawValue::Dictionary(entries)
        }
        other => RawValue::Variant(other.clone()),
    })
}

fn resolve_properties(
    props: &[(String, RawValue)],
    objects: &[ObjectHandle],
    external: &[ExternalResource],
) -> Result<Vec<(String, Variant)>> {
    props
        .iter()
        .map(|(name, value)| Ok((name.clone(), resolve_raw(value, objects, external)?)))
        .collect()
}

fn resolve_raw(
    value: &RawValue,
    objects: &[ObjectHandle],
    external: &[ExternalResource],
) -> Result<Variant> {
    Ok(match value {
        RawValue::Variant(v) => v.clone(),
        RawValue::InternalRef(i) => {
            let handle = objects.get(*i).ok_or(Error::FileCorrupt)?;
            Variant::Object(
                handle
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get_instance_id()
                    .get_id(),
            )
        }
        RawValue::ExternalRef(i) => {
            let ext = external.get(*i).ok_or(Error::FileCorrupt)?;
            let handle = crate::io::resource_loader::ResourceLoader::load(&ext.path)?;
            let id = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_instance_id()
                .get_id();
            Variant::Object(id)
        }
        RawValue::ExternalPath { path, .. } => {
            let handle = crate::io::resource_loader::ResourceLoader::load(path)?;
            let id = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_instance_id()
                .get_id();
            Variant::Object(id)
        }
        RawValue::Array(values) => {
            let array = Array::new();
            for v in values {
                array.push_back(resolve_raw(v, objects, external)?);
            }
            Variant::Array(array)
        }
        RawValue::Dictionary(entries) => {
            let dict = Dictionary::new();
            for (k, v) in entries {
                dict.insert(
                    resolve_raw(k, objects, external)?,
                    resolve_raw(v, objects, external)?,
                );
            }
            Variant::Dictionary(dict)
        }
    })
}

fn write_unicode(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&((bytes.len() + 1) as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
}

fn write_raw(out: &mut Vec<u8>, value: &RawValue) -> Result<()> {
    match value {
        RawValue::InternalRef(index) => {
            out.extend_from_slice(&VARIANT_OBJECT.to_le_bytes());
            out.extend_from_slice(&OBJECT_INTERNAL_RESOURCE.to_le_bytes());
            out.extend_from_slice(&(*index as u32).to_le_bytes());
        }
        RawValue::ExternalRef(index) => {
            out.extend_from_slice(&VARIANT_OBJECT.to_le_bytes());
            out.extend_from_slice(&OBJECT_EXTERNAL_RESOURCE_INDEX.to_le_bytes());
            out.extend_from_slice(&(*index as u32).to_le_bytes());
        }
        RawValue::ExternalPath { type_name, path } => {
            out.extend_from_slice(&VARIANT_OBJECT.to_le_bytes());
            out.extend_from_slice(&OBJECT_EXTERNAL_RESOURCE.to_le_bytes());
            write_unicode(out, type_name);
            write_unicode(out, path);
        }
        RawValue::Array(values) => {
            out.extend_from_slice(&VARIANT_ARRAY.to_le_bytes());
            out.extend_from_slice(&(values.len() as u32).to_le_bytes());
            for v in values {
                write_raw(out, v)?;
            }
        }
        RawValue::Dictionary(entries) => {
            out.extend_from_slice(&VARIANT_DICTIONARY.to_le_bytes());
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for (k, v) in entries {
                write_raw(out, k)?;
                write_raw(out, v)?;
            }
        }
        RawValue::Variant(v) => write_variant(out, v)?,
    }
    Ok(())
}

fn write_real(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_variant(out: &mut Vec<u8>, value: &Variant) -> Result<()> {
    let tag = |out: &mut Vec<u8>, t: u32| out.extend_from_slice(&t.to_le_bytes());
    match value {
        Variant::Nil => tag(out, VARIANT_NIL),
        Variant::Bool(b) => {
            tag(out, VARIANT_BOOL);
            out.extend_from_slice(&(*b as u32).to_le_bytes());
        }
        Variant::Int(i) => {
            if *i > i32::MAX as i64 || *i < i32::MIN as i64 {
                tag(out, VARIANT_INT64);
                out.extend_from_slice(&(*i as u64).to_le_bytes());
            } else {
                tag(out, VARIANT_INT);
                out.extend_from_slice(&(*i as i32).to_le_bytes());
            }
        }
        Variant::Float(f) => {
            if (*f as f32) as f64 != *f {
                tag(out, VARIANT_DOUBLE);
                out.extend_from_slice(&f.to_le_bytes());
            } else {
                tag(out, VARIANT_FLOAT);
                write_real(out, *f as f32);
            }
        }
        Variant::String(s) => {
            tag(out, VARIANT_STRING);
            write_unicode(out, s.as_str());
        }
        Variant::StringName(s) => {
            tag(out, VARIANT_STRING_NAME);
            write_unicode(out, s.as_str());
        }
        Variant::Vector2(v) => {
            tag(out, VARIANT_VECTOR2);
            write_real(out, v.x);
            write_real(out, v.y);
        }
        Variant::Vector2i(v) => {
            tag(out, VARIANT_VECTOR2I);
            out.extend_from_slice(&v.x.to_le_bytes());
            out.extend_from_slice(&v.y.to_le_bytes());
        }
        Variant::Rect2(r) => {
            tag(out, VARIANT_RECT2);
            write_real(out, r.position.x);
            write_real(out, r.position.y);
            write_real(out, r.size.x);
            write_real(out, r.size.y);
        }
        Variant::Rect2i(r) => {
            tag(out, VARIANT_RECT2I);
            out.extend_from_slice(&r.position.x.to_le_bytes());
            out.extend_from_slice(&r.position.y.to_le_bytes());
            out.extend_from_slice(&r.size.x.to_le_bytes());
            out.extend_from_slice(&r.size.y.to_le_bytes());
        }
        Variant::Vector3(v) => {
            tag(out, VARIANT_VECTOR3);
            write_real(out, v.x);
            write_real(out, v.y);
            write_real(out, v.z);
        }
        Variant::Vector3i(v) => {
            tag(out, VARIANT_VECTOR3I);
            for c in [v.x, v.y, v.z] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        Variant::Vector4(v) => {
            tag(out, VARIANT_VECTOR4);
            for c in [v.x, v.y, v.z, v.w] {
                write_real(out, c);
            }
        }
        Variant::Vector4i(v) => {
            tag(out, VARIANT_VECTOR4I);
            for c in [v.x, v.y, v.z, v.w] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        Variant::Plane(p) => {
            tag(out, VARIANT_PLANE);
            for c in [p.normal.x, p.normal.y, p.normal.z, p.d] {
                write_real(out, c);
            }
        }
        Variant::Quaternion(q) => {
            tag(out, VARIANT_QUATERNION);
            for c in [q.x, q.y, q.z, q.w] {
                write_real(out, c);
            }
        }
        Variant::Aabb(a) => {
            tag(out, VARIANT_AABB);
            for c in [
                a.position.x,
                a.position.y,
                a.position.z,
                a.size.x,
                a.size.y,
                a.size.z,
            ] {
                write_real(out, c);
            }
        }
        Variant::Basis(b) => {
            tag(out, VARIANT_BASIS);
            for row in &b.rows {
                write_real(out, row.x);
                write_real(out, row.y);
                write_real(out, row.z);
            }
        }
        Variant::Transform3D(t) => {
            tag(out, VARIANT_TRANSFORM3D);
            for row in &t.basis.rows {
                write_real(out, row.x);
                write_real(out, row.y);
                write_real(out, row.z);
            }
            write_real(out, t.origin.x);
            write_real(out, t.origin.y);
            write_real(out, t.origin.z);
        }
        Variant::Transform2D(t) => {
            tag(out, VARIANT_TRANSFORM2D);
            for column in &t.columns {
                write_real(out, column.x);
                write_real(out, column.y);
            }
        }
        Variant::Projection(p) => {
            tag(out, VARIANT_PROJECTION);
            for column in &p.columns {
                for c in [column.x, column.y, column.z, column.w] {
                    write_real(out, c);
                }
            }
        }
        Variant::Color(c) => {
            tag(out, VARIANT_COLOR);
            for v in [c.r, c.g, c.b, c.a] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::NodePath(p) => {
            tag(out, VARIANT_NODE_PATH);
            let names = p.get_name_count();
            let subnames = p.get_subname_count();
            out.extend_from_slice(&(names as u16).to_le_bytes());
            let flags = (subnames as u16) | if p.is_absolute() { 0x8000 } else { 0 };
            out.extend_from_slice(&flags.to_le_bytes());
            for i in 0..names {
                write_node_path_string(out, p.get_name(i).as_str());
            }
            for i in 0..subnames {
                write_node_path_string(out, p.get_subname(i).as_str());
            }
        }
        Variant::Rid(r) => {
            tag(out, VARIANT_RID);
            out.extend_from_slice(&(r.get_id() as u32).to_le_bytes());
        }
        Variant::Object(_) => {
            // Object refs must be encoded through RawValue so indices resolve.
            return Err(Error::InvalidParameter);
        }
        Variant::Callable(_) => tag(out, VARIANT_CALLABLE),
        Variant::Signal(_) => tag(out, VARIANT_SIGNAL),
        Variant::Array(a) => {
            tag(out, VARIANT_ARRAY);
            let values = a.to_vec();
            out.extend_from_slice(&(values.len() as u32).to_le_bytes());
            for v in values {
                write_variant(out, &v)?;
            }
        }
        Variant::Dictionary(d) => {
            tag(out, VARIANT_DICTIONARY);
            let entries = d.entries();
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for (k, v) in entries {
                write_variant(out, &k)?;
                write_variant(out, &v)?;
            }
        }
        Variant::PackedByteArray(a) => {
            tag(out, VARIANT_PACKED_BYTE_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            out.extend_from_slice(&a.0);
            // `_pad_buffer` pads the buffer itself to a multiple of 4.
            let padded = (a.0.len() + 3) & !3;
            for _ in 0..padded - a.0.len() {
                out.push(0);
            }
        }
        Variant::PackedInt32Array(a) => {
            tag(out, VARIANT_PACKED_INT32_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedInt64Array(a) => {
            tag(out, VARIANT_PACKED_INT64_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedFloat32Array(a) => {
            tag(out, VARIANT_PACKED_FLOAT32_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedFloat64Array(a) => {
            tag(out, VARIANT_PACKED_FLOAT64_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedStringArray(a) => {
            tag(out, VARIANT_PACKED_STRING_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for s in &a.0 {
                write_unicode(out, s.as_str());
            }
        }
        Variant::PackedVector2Array(a) => {
            tag(out, VARIANT_PACKED_VECTOR2_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                write_real(out, v.x);
                write_real(out, v.y);
            }
        }
        Variant::PackedVector3Array(a) => {
            tag(out, VARIANT_PACKED_VECTOR3_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                write_real(out, v.x);
                write_real(out, v.y);
                write_real(out, v.z);
            }
        }
        Variant::PackedColorArray(a) => {
            tag(out, VARIANT_PACKED_COLOR_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for c in &a.0 {
                for v in [c.r, c.g, c.b, c.a] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        Variant::PackedVector4Array(a) => {
            tag(out, VARIANT_PACKED_VECTOR4_ARRAY);
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                for c in [v.x, v.y, v.z, v.w] {
                    write_real(out, c);
                }
            }
        }
    }
    Ok(())
}

fn compress_body(body: &[u8]) -> Result<Vec<u8>> {
    let block_size = COMPRESSED_BLOCK_SIZE;
    let block_count = (body.len() / block_size as usize) + 1;
    let mut out = Vec::with_capacity(body.len() / 2 + 32);
    out.extend_from_slice(COMPRESSED_MAGIC);
    out.extend_from_slice(&COMPRESSION_MODE_ZSTD.to_le_bytes());
    out.extend_from_slice(&block_size.to_le_bytes());
    let total = u32::try_from(body.len()).map_err(|_| Error::OutOfMemory)?;
    out.extend_from_slice(&total.to_le_bytes());
    let sizes_at = out.len();
    for _ in 0..block_count {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let mut sizes = Vec::with_capacity(block_count);
    for index in 0..block_count {
        let start = index * block_size as usize;
        let end = (start + block_size as usize).min(body.len());
        let compressed =
            zstd::bulk::compress(&body[start..end], 3).map_err(|_| Error::FileCorrupt)?;
        sizes.push(u32::try_from(compressed.len()).map_err(|_| Error::OutOfMemory)?);
        out.extend_from_slice(&compressed);
    }
    for (index, size) in sizes.into_iter().enumerate() {
        let at = sizes_at + index * 4;
        out[at..at + 4].copy_from_slice(&size.to_le_bytes());
    }
    out.extend_from_slice(COMPRESSED_MAGIC);
    Ok(out)
}

fn decompress(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() < 17 || !bytes.starts_with(COMPRESSED_MAGIC) {
        return Err(Error::FileUnrecognized);
    }
    let mode = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| Error::FileCorrupt)?);
    if mode != COMPRESSION_MODE_ZSTD {
        return Err(Error::Unavailable);
    }
    let block_size = u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| Error::FileCorrupt)?);
    if block_size == 0 {
        return Err(Error::FileCorrupt);
    }
    let total =
        u32::from_le_bytes(bytes[12..16].try_into().map_err(|_| Error::FileCorrupt)?) as usize;
    let block_count = total / block_size as usize + 1;
    let table_end = 16usize
        .checked_add(block_count * 4)
        .ok_or(Error::FileCorrupt)?;
    if table_end > bytes.len() {
        return Err(Error::FileCorrupt);
    }
    let mut data_at = table_end;
    let mut output = Vec::with_capacity(total);
    for index in 0..block_count {
        let at = 16 + index * 4;
        let size = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let end = data_at.checked_add(size).ok_or(Error::FileCorrupt)?;
        if end > bytes.len() {
            return Err(Error::FileCorrupt);
        }
        let expected = if block_count == 1 {
            total
        } else if index + 1 == block_count {
            total % block_size as usize
        } else {
            block_size as usize
        };
        let block = zstd::bulk::decompress(&bytes[data_at..end], expected)
            .map_err(|_| Error::FileCorrupt)?;
        output.extend_from_slice(&block);
        data_at = end;
    }
    if output.len() != total {
        return Err(Error::FileCorrupt);
    }
    Ok(output)
}

fn write_node_path_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    // Inline form: high bit set, length includes the NUL terminator.
    out.extend_from_slice(&(((bytes.len() + 1) as u32) | 0x8000_0000).to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    big_endian: bool,
    real_is_double: bool,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            big_endian: false,
            real_is_double: false,
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.buf.len() {
            return Err(Error::FileCorrupt);
        }
        let out = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(if self.big_endian {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(if self.big_endian {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        Ok(if self.big_endian {
            u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        } else {
            u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        })
    }

    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_bits(self.u64()?))
    }

    fn real(&mut self) -> Result<f32> {
        if self.real_is_double {
            Ok(self.f64()? as f32)
        } else {
            self.f32()
        }
    }

    fn unicode_string(&mut self) -> Result<String> {
        let len = self.u32()? as usize;
        if len == 0 {
            return Ok(String::new());
        }
        if self.pos > self.buf.len() || len > self.buf.len() - self.pos {
            return Err(Error::FileCorrupt);
        }
        let bytes = self.take(len)?;
        let text = &bytes[..bytes.len().saturating_sub(1)];
        Ok(String::from_utf8_lossy(text).into_owned())
    }

    fn node_path_string(&mut self, strings: &[StringName]) -> Result<String> {
        let id = self.u32()?;
        if id & 0x8000_0000 != 0 {
            let len = (id & 0x7FFF_FFFF) as usize;
            if len == 0 {
                return Ok(String::new());
            }
            let bytes = self.take(len)?;
            Ok(String::from_utf8_lossy(&bytes[..bytes.len().saturating_sub(1)]).into_owned())
        } else {
            strings
                .get(id as usize)
                .map(|s| s.to_string())
                .ok_or(Error::FileCorrupt)
        }
    }

    fn value(&mut self, strings: &[StringName], ver_format: u32) -> Result<RawValue> {
        let tag = self.u32()?;
        Ok(match tag {
            VARIANT_NIL => RawValue::Variant(Variant::Nil),
            VARIANT_BOOL => RawValue::Variant(Variant::Bool(self.u32()? != 0)),
            VARIANT_INT => RawValue::Variant(Variant::Int(self.i32()? as i64)),
            VARIANT_INT64 => RawValue::Variant(Variant::Int(self.u64()? as i64)),
            VARIANT_FLOAT => RawValue::Variant(Variant::Float(self.real()? as f64)),
            VARIANT_DOUBLE => RawValue::Variant(Variant::Float(self.f64()?)),
            VARIANT_STRING => {
                RawValue::Variant(Variant::String(GString::from_utf8(&self.unicode_string()?)))
            }
            VARIANT_STRING_NAME => RawValue::Variant(Variant::StringName(StringName::new(
                &self.unicode_string()?,
            ))),
            VARIANT_VECTOR2 => {
                RawValue::Variant(Variant::Vector2(Vector2::new(self.real()?, self.real()?)))
            }
            VARIANT_VECTOR2I => {
                RawValue::Variant(Variant::Vector2i(Vector2i::new(self.i32()?, self.i32()?)))
            }
            VARIANT_RECT2 => {
                let (px, py) = (self.real()?, self.real()?);
                let (sx, sy) = (self.real()?, self.real()?);
                RawValue::Variant(Variant::Rect2(Rect2::new(
                    Vector2::new(px, py),
                    Vector2::new(sx, sy),
                )))
            }
            VARIANT_RECT2I => {
                let (px, py) = (self.i32()?, self.i32()?);
                let (sx, sy) = (self.i32()?, self.i32()?);
                RawValue::Variant(Variant::Rect2i(Rect2i::new(
                    Vector2i::new(px, py),
                    Vector2i::new(sx, sy),
                )))
            }
            VARIANT_VECTOR3 => RawValue::Variant(Variant::Vector3(Vector3::new(
                self.real()?,
                self.real()?,
                self.real()?,
            ))),
            VARIANT_VECTOR3I => RawValue::Variant(Variant::Vector3i(Vector3i::new(
                self.i32()?,
                self.i32()?,
                self.i32()?,
            ))),
            VARIANT_VECTOR4 => RawValue::Variant(Variant::Vector4(Vector4::new(
                self.real()?,
                self.real()?,
                self.real()?,
                self.real()?,
            ))),
            VARIANT_VECTOR4I => RawValue::Variant(Variant::Vector4i(Vector4i::new(
                self.i32()?,
                self.i32()?,
                self.i32()?,
                self.i32()?,
            ))),
            VARIANT_PLANE => RawValue::Variant(Variant::Plane(Plane::new(
                Vector3::new(self.real()?, self.real()?, self.real()?),
                self.real()?,
            ))),
            VARIANT_QUATERNION => RawValue::Variant(Variant::Quaternion(Quaternion::new(
                self.real()?,
                self.real()?,
                self.real()?,
                self.real()?,
            ))),
            VARIANT_AABB => {
                let (px, py, pz) = (self.real()?, self.real()?, self.real()?);
                let (sx, sy, sz) = (self.real()?, self.real()?, self.real()?);
                RawValue::Variant(Variant::Aabb(Aabb::new(
                    Vector3::new(px, py, pz),
                    Vector3::new(sx, sy, sz),
                )))
            }
            VARIANT_BASIS => {
                let (a, b, c) = (self.real()?, self.real()?, self.real()?);
                let (d, e, f) = (self.real()?, self.real()?, self.real()?);
                let (g, h, i) = (self.real()?, self.real()?, self.real()?);
                RawValue::Variant(Variant::Basis(Basis::new(a, b, c, d, e, f, g, h, i)))
            }
            VARIANT_TRANSFORM3D => {
                let (a, b, c) = (self.real()?, self.real()?, self.real()?);
                let (d, e, f) = (self.real()?, self.real()?, self.real()?);
                let (g, h, i) = (self.real()?, self.real()?, self.real()?);
                let (ox, oy, oz) = (self.real()?, self.real()?, self.real()?);
                RawValue::Variant(Variant::Transform3D(Transform3D::new(
                    Basis::new(a, b, c, d, e, f, g, h, i),
                    Vector3::new(ox, oy, oz),
                )))
            }
            VARIANT_TRANSFORM2D => {
                let (x0, y0) = (self.real()?, self.real()?);
                let (x1, y1) = (self.real()?, self.real()?);
                let (x2, y2) = (self.real()?, self.real()?);
                RawValue::Variant(Variant::Transform2D(Transform2D::from_columns(
                    Vector2::new(x0, y0),
                    Vector2::new(x1, y1),
                    Vector2::new(x2, y2),
                )))
            }
            VARIANT_PROJECTION => {
                let mut p = Projection::IDENTITY;
                for column in p.columns.iter_mut() {
                    *column = Vector4::new(self.real()?, self.real()?, self.real()?, self.real()?);
                }
                RawValue::Variant(Variant::Projection(p))
            }
            VARIANT_COLOR => RawValue::Variant(Variant::Color(Color::new(
                self.f32()?,
                self.f32()?,
                self.f32()?,
                self.f32()?,
            ))),
            VARIANT_NODE_PATH => {
                let name_count = self.u16()? as usize;
                let mut subname_count = self.u16()? as usize;
                let absolute = subname_count & 0x8000 != 0;
                subname_count &= 0x7FFF;
                if ver_format < 3 {
                    subname_count += 1;
                }
                let mut names = Vec::with_capacity(name_count);
                let mut subnames = Vec::with_capacity(subname_count);
                for _ in 0..name_count {
                    names.push(self.node_path_string(strings)?);
                }
                for _ in 0..subname_count {
                    subnames.push(self.node_path_string(strings)?);
                }
                RawValue::Variant(Variant::NodePath(NodePath::from_parts(
                    names, subnames, absolute,
                )))
            }
            VARIANT_RID => RawValue::Variant(Variant::Rid(Rid::from(self.u32()? as u64))),
            VARIANT_OBJECT => {
                let kind = self.u32()?;
                match kind {
                    OBJECT_EMPTY => RawValue::Variant(Variant::Nil),
                    OBJECT_INTERNAL_RESOURCE => RawValue::InternalRef(self.u32()? as usize),
                    OBJECT_EXTERNAL_RESOURCE_INDEX => RawValue::ExternalRef(self.u32()? as usize),
                    OBJECT_EXTERNAL_RESOURCE => {
                        let type_name = self.unicode_string()?;
                        let path = self.unicode_string()?;
                        RawValue::ExternalPath { type_name, path }
                    }
                    _ => return Err(Error::FileCorrupt),
                }
            }
            VARIANT_INPUT_EVENT => return Err(Error::Unavailable),
            VARIANT_DICTIONARY => {
                let count = self.u32()? as usize;
                let mut entries = Vec::with_capacity(count);
                for _ in 0..count {
                    let k = self.value(strings, ver_format)?;
                    let v = self.value(strings, ver_format)?;
                    entries.push((k, v));
                }
                RawValue::Dictionary(entries)
            }
            VARIANT_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.value(strings, ver_format)?);
                }
                RawValue::Array(values)
            }
            VARIANT_PACKED_BYTE_ARRAY => {
                let count = self.u32()? as usize;
                let bytes = self.take(count)?.to_vec();
                let padded = (count + 3) & !3;
                self.take(padded - count)?;
                RawValue::Variant(Variant::PackedByteArray(PackedByteArray(bytes)))
            }
            VARIANT_PACKED_INT32_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.i32()?);
                }
                RawValue::Variant(Variant::PackedInt32Array(PackedInt32Array(values)))
            }
            VARIANT_PACKED_INT64_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.u64()? as i64);
                }
                RawValue::Variant(Variant::PackedInt64Array(PackedInt64Array(values)))
            }
            VARIANT_PACKED_FLOAT32_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.f32()?);
                }
                RawValue::Variant(Variant::PackedFloat32Array(PackedFloat32Array(values)))
            }
            VARIANT_PACKED_FLOAT64_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(self.f64()?);
                }
                RawValue::Variant(Variant::PackedFloat64Array(PackedFloat64Array(values)))
            }
            VARIANT_PACKED_STRING_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(GString::from_utf8(&self.unicode_string()?));
                }
                RawValue::Variant(Variant::PackedStringArray(PackedStringArray(values)))
            }
            VARIANT_PACKED_VECTOR2_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(Vector2::new(self.real()?, self.real()?));
                }
                RawValue::Variant(Variant::PackedVector2Array(PackedVector2Array(values)))
            }
            VARIANT_PACKED_VECTOR3_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(Vector3::new(self.real()?, self.real()?, self.real()?));
                }
                RawValue::Variant(Variant::PackedVector3Array(PackedVector3Array(values)))
            }
            VARIANT_PACKED_VECTOR4_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(Vector4::new(
                        self.real()?,
                        self.real()?,
                        self.real()?,
                        self.real()?,
                    ));
                }
                RawValue::Variant(Variant::PackedVector4Array(PackedVector4Array(values)))
            }
            VARIANT_PACKED_COLOR_ARRAY => {
                let count = self.u32()? as usize;
                let mut values = Vec::with_capacity(count);
                for _ in 0..count {
                    values.push(Color::new(
                        self.real()?,
                        self.real()?,
                        self.real()?,
                        self.real()?,
                    ));
                }
                RawValue::Variant(Variant::PackedColorArray(PackedColorArray(values)))
            }
            VARIANT_CALLABLE => {
                RawValue::Variant(Variant::Callable(crate::variant::Callable::Invalid))
            }
            VARIANT_SIGNAL => {
                RawValue::Variant(Variant::Signal(crate::variant::Signal::new(0, "")))
            }
            other => {
                let _ = other;
                return Err(Error::Unavailable);
            }
        })
    }
}
