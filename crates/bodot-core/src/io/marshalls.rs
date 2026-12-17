//! Binary `Variant` encoding (`core/io/marshalls.cpp`), used by `.res` files,
//! `Marshalls.variant_to_base64` and RPC.
//!
//! Layout: a little-endian `u32` header (type in the low byte, flags from bit
//! 16), followed by the payload. Strings and packed arrays are padded to a
//! 4-byte boundary so every variant starts aligned.

use crate::error::{Error, Result};
use crate::math::{
    Aabb, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use crate::node_path::NodePath;
use crate::object::{class_db, ObjectDb, PropertyUsage};
use crate::rid::Rid;
use crate::string::GString;
use crate::string_name::StringName;
use crate::variant::{
    Array, Callable, Dictionary, PackedByteArray, PackedColorArray, PackedFloat32Array,
    PackedFloat64Array, PackedInt32Array, PackedInt64Array, PackedStringArray, PackedVector2Array,
    PackedVector3Array, PackedVector4Array, Signal, Variant, VariantType,
};

pub const MAX_RECURSION_DEPTH: usize = 1024;

const HEADER_TYPE_MASK: u32 = 0xFF;
const HEADER_DATA_FLAG_64: u32 = 1 << 16;
const HEADER_DATA_FLAG_OBJECT_AS_ID: u32 = 1 << 16;
const HEADER_DATA_FIELD_TYPED_ARRAY_MASK: u32 = 0b11 << 16;
const HEADER_DATA_FIELD_TYPED_DICTIONARY_KEY_MASK: u32 = 0b11 << 16;
const HEADER_DATA_FIELD_TYPED_DICTIONARY_VALUE_MASK: u32 = 0b11 << 18;

const CONTAINER_KIND_NIL: u32 = 0;
const CONTAINER_KIND_BUILTIN: u32 = 1;
const CONTAINER_KIND_CLASS_NAME: u32 = 2;
const CONTAINER_KIND_SCRIPT: u32 = 3;

pub fn encode_variant(value: &Variant, full_objects: bool) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    encode_variant_to(value, &mut out, full_objects)?;
    Ok(out)
}

pub fn encode_variant_to(value: &Variant, out: &mut Vec<u8>, full_objects: bool) -> Result<()> {
    encode_depth(value, out, full_objects, 0)
}

fn encode_depth(value: &Variant, out: &mut Vec<u8>, full_objects: bool, depth: usize) -> Result<()> {
    if depth > MAX_RECURSION_DEPTH {
        return Err(Error::OutOfMemory);
    }
    let type_ = value.type_();
    let mut header = type_ as u32;
    match value {
        Variant::Int(i) => {
            if *i > i32::MAX as i64 || *i < i32::MIN as i64 {
                header |= HEADER_DATA_FLAG_64;
            }
        }
        Variant::Float(f) => {
            if (*f as f32) as f64 != *f {
                header |= HEADER_DATA_FLAG_64;
            }
        }
        Variant::Object(_) => {
            if !full_objects {
                header |= HEADER_DATA_FLAG_OBJECT_AS_ID;
            }
        }
        Variant::Array(_) => header |= CONTAINER_KIND_NIL << 16,
        Variant::Dictionary(_) => {
            header |= (CONTAINER_KIND_NIL << 16) | (CONTAINER_KIND_NIL << 18)
        }
        _ => {}
    }
    out.extend_from_slice(&header.to_le_bytes());

    match value {
        Variant::Nil => {}
        Variant::Bool(b) => out.extend_from_slice(&(*b as u32).to_le_bytes()),
        Variant::Int(i) => {
            if header & HEADER_DATA_FLAG_64 != 0 {
                out.extend_from_slice(&(*i as u64).to_le_bytes());
            } else {
                out.extend_from_slice(&(*i as i32).to_le_bytes());
            }
        }
        Variant::Float(f) => {
            if header & HEADER_DATA_FLAG_64 != 0 {
                out.extend_from_slice(&f.to_le_bytes());
            } else {
                out.extend_from_slice(&(*f as f32).to_le_bytes());
            }
        }
        Variant::String(s) => write_string(out, s.as_str()),
        Variant::StringName(s) => write_string(out, s.as_str()),
        Variant::Vector2(v) => write_f32x2(out, v.x, v.y),
        Variant::Vector2i(v) => write_i32x2(out, v.x, v.y),
        Variant::Rect2(r) => {
            write_f32x2(out, r.position.x, r.position.y);
            write_f32x2(out, r.size.x, r.size.y);
        }
        Variant::Rect2i(r) => {
            write_i32x2(out, r.position.x, r.position.y);
            write_i32x2(out, r.size.x, r.size.y);
        }
        Variant::Vector3(v) => write_f32x3(out, v.x, v.y, v.z),
        Variant::Vector3i(v) => write_i32x3(out, v.x, v.y, v.z),
        Variant::Transform2D(t) => {
            for column in &t.columns {
                write_f32x2(out, column.x, column.y);
            }
        }
        Variant::Vector4(v) => write_f32x4(out, v.x, v.y, v.z, v.w),
        Variant::Vector4i(v) => {
            for c in [v.x, v.y, v.z, v.w] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        Variant::Plane(p) => write_f32x4(out, p.normal.x, p.normal.y, p.normal.z, p.d),
        Variant::Quaternion(q) => write_f32x4(out, q.x, q.y, q.z, q.w),
        Variant::Aabb(a) => {
            write_f32x3(out, a.position.x, a.position.y, a.position.z);
            write_f32x3(out, a.size.x, a.size.y, a.size.z);
        }
        Variant::Basis(b) => {
            for row in &b.rows {
                write_f32x3(out, row.x, row.y, row.z);
            }
        }
        Variant::Transform3D(t) => {
            for row in &t.basis.rows {
                write_f32x3(out, row.x, row.y, row.z);
            }
            write_f32x3(out, t.origin.x, t.origin.y, t.origin.z);
        }
        Variant::Projection(p) => {
            for column in &p.columns {
                write_f32x4(out, column.x, column.y, column.z, column.w);
            }
        }
        Variant::Color(c) => write_f32x4(out, c.r, c.g, c.b, c.a),
        Variant::NodePath(p) => {
            let name_count = p.get_name_count();
            let subname_count = p.get_subname_count();
            out.extend_from_slice(&((name_count as u32) | 0x8000_0000).to_le_bytes());
            out.extend_from_slice(&(subname_count as u32).to_le_bytes());
            out.extend_from_slice(&(p.is_absolute() as u32).to_le_bytes());
            for i in 0..name_count {
                write_string(out, p.get_name(i).as_str());
            }
            for i in 0..subname_count {
                write_string(out, p.get_subname(i).as_str());
            }
        }
        Variant::Rid(r) => out.extend_from_slice(&r.get_id().to_le_bytes()),
        Variant::Object(id) => {
            if full_objects {
                encode_full_object(*id, out, depth)?;
            } else {
                out.extend_from_slice(&id.to_le_bytes());
            }
        }
        Variant::Callable(_) => {}
        Variant::Signal(s) => {
            write_string(out, s.name.as_str());
            out.extend_from_slice(&s.object.to_le_bytes());
        }
        Variant::Dictionary(d) => {
            // Untyped container: no extra type payload.
            let entries = d.entries();
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for (k, v) in entries {
                encode_depth(&k, out, full_objects, depth + 1)?;
                encode_depth(&v, out, full_objects, depth + 1)?;
            }
        }
        Variant::Array(a) => {
            let values = a.to_vec();
            out.extend_from_slice(&(values.len() as u32).to_le_bytes());
            for v in values {
                encode_depth(&v, out, full_objects, depth + 1)?;
            }
        }
        Variant::PackedByteArray(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            out.extend_from_slice(&a.0);
            pad_to_4(out);
        }
        Variant::PackedInt32Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedInt64Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedFloat32Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedFloat64Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        Variant::PackedStringArray(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for s in &a.0 {
                write_string(out, s.as_str());
            }
        }
        Variant::PackedVector2Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                write_f32x2(out, v.x, v.y);
            }
        }
        Variant::PackedVector3Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                write_f32x3(out, v.x, v.y, v.z);
            }
        }
        Variant::PackedColorArray(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for c in &a.0 {
                write_f32x4(out, c.r, c.g, c.b, c.a);
            }
        }
        Variant::PackedVector4Array(a) => {
            out.extend_from_slice(&(a.0.len() as u32).to_le_bytes());
            for v in &a.0 {
                write_f32x4(out, v.x, v.y, v.z, v.w);
            }
        }
    }
    debug_assert_eq!(out.len() % 4, 0, "variant payload must stay aligned");
    Ok(())
}

fn encode_full_object(id: u64, out: &mut Vec<u8>, depth: usize) -> Result<()> {
    let Some(handle) = ObjectDb::get(crate::object::ObjectId::from_raw(id)) else {
        out.extend_from_slice(&0u32.to_le_bytes());
        return Ok(());
    };
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    let class = object.get_class().to_string();
    if !class_db().can_instantiate(&class) {
        return Err(Error::InvalidParameter);
    }
    write_string(out, &class);
    let props: Vec<_> = object
        .get_property_list()
        .into_iter()
        .filter(|p| p.usage.has(PropertyUsage::STORAGE))
        .collect();
    out.extend_from_slice(&(props.len() as u32).to_le_bytes());
    for info in props {
        write_string(out, info.name.as_str());
        let value = object.get(info.name.as_str());
        encode_depth(&value, out, true, depth + 1)?;
    }
    Ok(())
}

fn write_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    pad_to_4(out);
}

fn pad_to_4(out: &mut Vec<u8>) {
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn write_f32x2(out: &mut Vec<u8>, x: f32, y: f32) {
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
}

fn write_f32x3(out: &mut Vec<u8>, x: f32, y: f32, z: f32) {
    write_f32x2(out, x, y);
    out.extend_from_slice(&z.to_le_bytes());
}

fn write_f32x4(out: &mut Vec<u8>, x: f32, y: f32, z: f32, w: f32) {
    write_f32x3(out, x, y, z);
    out.extend_from_slice(&w.to_le_bytes());
}

fn write_i32x2(out: &mut Vec<u8>, x: i32, y: i32) {
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
}

fn write_i32x3(out: &mut Vec<u8>, x: i32, y: i32, z: i32) {
    write_i32x2(out, x, y);
    out.extend_from_slice(&z.to_le_bytes());
}

/// Decodes one variant, returning it and the number of bytes consumed.
pub fn decode_variant(buf: &[u8], allow_objects: bool) -> Result<(Variant, usize)> {
    let mut pos = 0usize;
    let value = decode_depth(buf, &mut pos, allow_objects, 0)?;
    Ok((value, pos))
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.buf.len() {
            return Err(Error::InvalidData);
        }
        let out = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_bits(self.u64()?))
    }

    fn string(&mut self) -> Result<String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        let s = String::from_utf8_lossy(bytes).into_owned();
        let padded = (len + 3) & !3;
        self.take(padded - len)?;
        Ok(s)
    }

    fn f32x2(&mut self) -> Result<(f32, f32)> {
        Ok((self.f32()?, self.f32()?))
    }

    fn f32x3(&mut self) -> Result<(f32, f32, f32)> {
        let (x, y) = self.f32x2()?;
        Ok((x, y, self.f32()?))
    }

    fn f32x4(&mut self) -> Result<(f32, f32, f32, f32)> {
        let (x, y, z) = self.f32x3()?;
        Ok((x, y, z, self.f32()?))
    }

    fn i32x2(&mut self) -> Result<(i32, i32)> {
        Ok((self.i32()?, self.i32()?))
    }

    fn i32x3(&mut self) -> Result<(i32, i32, i32)> {
        let (x, y) = self.i32x2()?;
        Ok((x, y, self.i32()?))
    }
}

fn decode_depth(buf: &[u8], pos: &mut usize, allow_objects: bool, depth: usize) -> Result<Variant> {
    if depth > MAX_RECURSION_DEPTH {
        return Err(Error::OutOfMemory);
    }
    let mut reader = Reader { buf, pos: *pos };
    let header = reader.u32()?;
    let type_index = header & HEADER_TYPE_MASK;
    if type_index >= VariantType::PackedVector4Array as u32 + 1 {
        return Err(Error::InvalidData);
    }
    let type_ = unsafe { std::mem::transmute::<u8, VariantType>(type_index as u8) };
    let is_64 = header & HEADER_DATA_FLAG_64 != 0;

    let value = match type_ {
        VariantType::Nil => Variant::Nil,
        VariantType::Bool => Variant::Bool(reader.u32()? != 0),
        VariantType::Int => {
            if is_64 {
                Variant::Int(reader.u64()? as i64)
            } else {
                Variant::Int(reader.i32()? as i64)
            }
        }
        VariantType::Float => {
            if is_64 {
                Variant::Float(reader.f64()?)
            } else {
                Variant::Float(reader.f32()? as f64)
            }
        }
        VariantType::String => Variant::String(GString::from_utf8(&reader.string()?)),
        VariantType::Vector2 => {
            let (x, y) = reader.f32x2()?;
            Variant::Vector2(Vector2::new(x, y))
        }
        VariantType::Vector2i => {
            let (x, y) = reader.i32x2()?;
            Variant::Vector2i(Vector2i::new(x, y))
        }
        VariantType::Rect2 => {
            let (px, py) = reader.f32x2()?;
            let (sx, sy) = reader.f32x2()?;
            Variant::Rect2(Rect2::new(Vector2::new(px, py), Vector2::new(sx, sy)))
        }
        VariantType::Rect2i => {
            let (px, py) = reader.i32x2()?;
            let (sx, sy) = reader.i32x2()?;
            Variant::Rect2i(Rect2i::new(Vector2i::new(px, py), Vector2i::new(sx, sy)))
        }
        VariantType::Vector3 => {
            let (x, y, z) = reader.f32x3()?;
            Variant::Vector3(Vector3::new(x, y, z))
        }
        VariantType::Vector3i => {
            let (x, y, z) = reader.i32x3()?;
            Variant::Vector3i(Vector3i::new(x, y, z))
        }
        VariantType::Transform2D => {
            let (x0, y0) = reader.f32x2()?;
            let (x1, y1) = reader.f32x2()?;
            let (x2, y2) = reader.f32x2()?;
            Variant::Transform2D(Transform2D::from_columns(
                Vector2::new(x0, y0),
                Vector2::new(x1, y1),
                Vector2::new(x2, y2),
            ))
        }
        VariantType::Vector4 => {
            let (x, y, z, w) = reader.f32x4()?;
            Variant::Vector4(Vector4::new(x, y, z, w))
        }
        VariantType::Vector4i => {
            let (x, y, z) = reader.i32x3()?;
            Variant::Vector4i(Vector4i::new(x, y, z, reader.i32()?))
        }
        VariantType::Plane => {
            let (x, y, z, d) = reader.f32x4()?;
            Variant::Plane(Plane::new(Vector3::new(x, y, z), d))
        }
        VariantType::Quaternion => {
            let (x, y, z, w) = reader.f32x4()?;
            Variant::Quaternion(Quaternion::new(x, y, z, w))
        }
        VariantType::Aabb => {
            let (px, py, pz) = reader.f32x3()?;
            let (sx, sy, sz) = reader.f32x3()?;
            Variant::Aabb(Aabb::new(
                Vector3::new(px, py, pz),
                Vector3::new(sx, sy, sz),
            ))
        }
        VariantType::Basis => {
            let (a, b, c) = reader.f32x3()?;
            let (d, e, f) = reader.f32x3()?;
            let (g, h, i) = reader.f32x3()?;
            Variant::Basis(Basis::new(a, b, c, d, e, f, g, h, i))
        }
        VariantType::Transform3D => {
            let (a, b, c) = reader.f32x3()?;
            let (d, e, f) = reader.f32x3()?;
            let (g, h, i) = reader.f32x3()?;
            let (ox, oy, oz) = reader.f32x3()?;
            Variant::Transform3D(Transform3D::new(
                Basis::new(a, b, c, d, e, f, g, h, i),
                Vector3::new(ox, oy, oz),
            ))
        }
        VariantType::Projection => {
            let mut p = Projection::IDENTITY;
            for column in p.columns.iter_mut() {
                let (x, y, z, w) = reader.f32x4()?;
                *column = Vector4::new(x, y, z, w);
            }
            Variant::Projection(p)
        }
        VariantType::Color => {
            let (r, g, b, a) = reader.f32x4()?;
            Variant::Color(Color::new(r, g, b, a))
        }
        VariantType::StringName => Variant::StringName(StringName::new(&reader.string()?)),
        VariantType::NodePath => decode_node_path(&mut reader)?,
        VariantType::Rid => Variant::Rid(Rid::from(reader.u64()?)),
        VariantType::Object => {
            if header & HEADER_DATA_FLAG_OBJECT_AS_ID != 0 {
                Variant::Object(reader.u64()?)
            } else {
                if !allow_objects {
                    return Err(Error::Unauthorized);
                }
                decode_full_object(&mut reader, allow_objects, depth)?
            }
        }
        VariantType::Callable => Variant::Callable(Callable::Invalid),
        VariantType::Signal => {
            let name = reader.string()?;
            let id = reader.u64()?;
            Variant::Signal(Signal::new(id, &name))
        }
        VariantType::Dictionary => {
            decode_container_type(&mut reader, (header & HEADER_DATA_FIELD_TYPED_DICTIONARY_KEY_MASK) >> 16)?;
            decode_container_type(&mut reader, (header & HEADER_DATA_FIELD_TYPED_DICTIONARY_VALUE_MASK) >> 18)?;
            let count = reader.u32()? as usize;
            let dict = Dictionary::new();
            for _ in 0..count {
                let key = decode_depth(buf, &mut reader.pos, allow_objects, depth + 1)?;
                let value = decode_depth(buf, &mut reader.pos, allow_objects, depth + 1)?;
                dict.insert(key, value);
            }
            Variant::Dictionary(dict)
        }
        VariantType::Array => {
            decode_container_type(&mut reader, (header & HEADER_DATA_FIELD_TYPED_ARRAY_MASK) >> 16)?;
            let count = reader.u32()? as usize;
            let array = Array::new();
            for _ in 0..count {
                array.push_back(decode_depth(buf, &mut reader.pos, allow_objects, depth + 1)?);
            }
            Variant::Array(array)
        }
        VariantType::PackedByteArray => {
            let count = reader.u32()? as usize;
            let bytes = reader.take(count)?.to_vec();
            let padded = (count + 3) & !3;
            reader.take(padded - count)?;
            Variant::PackedByteArray(PackedByteArray(bytes))
        }
        VariantType::PackedInt32Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(reader.i32()?);
            }
            Variant::PackedInt32Array(PackedInt32Array(values))
        }
        VariantType::PackedInt64Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(reader.u64()? as i64);
            }
            Variant::PackedInt64Array(PackedInt64Array(values))
        }
        VariantType::PackedFloat32Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(reader.f32()?);
            }
            Variant::PackedFloat32Array(PackedFloat32Array(values))
        }
        VariantType::PackedFloat64Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(reader.f64()?);
            }
            Variant::PackedFloat64Array(PackedFloat64Array(values))
        }
        VariantType::PackedStringArray => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(GString::from_utf8(&reader.string()?));
            }
            Variant::PackedStringArray(PackedStringArray(values))
        }
        VariantType::PackedVector2Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let (x, y) = reader.f32x2()?;
                values.push(Vector2::new(x, y));
            }
            Variant::PackedVector2Array(PackedVector2Array(values))
        }
        VariantType::PackedVector3Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let (x, y, z) = reader.f32x3()?;
                values.push(Vector3::new(x, y, z));
            }
            Variant::PackedVector3Array(PackedVector3Array(values))
        }
        VariantType::PackedColorArray => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let (r, g, b, a) = reader.f32x4()?;
                values.push(Color::new(r, g, b, a));
            }
            Variant::PackedColorArray(PackedColorArray(values))
        }
        VariantType::PackedVector4Array => {
            let count = reader.u32()? as usize;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                let (x, y, z, w) = reader.f32x4()?;
                values.push(Vector4::new(x, y, z, w));
            }
            Variant::PackedVector4Array(PackedVector4Array(values))
        }
    };
    *pos = reader.pos;
    Ok(value)
}

fn decode_node_path(reader: &mut Reader<'_>) -> Result<Variant> {
    let mut strlen = reader.u32()?;
    if strlen & 0x8000_0000 == 0 {
        // Old format (a plain path string) is not produced by 4.8.
        return Err(Error::InvalidData);
    }
    strlen &= 0x7FFF_FFFF;
    let name_count = strlen as usize;
    let subname_count = reader.u32()? as usize;
    let flags = reader.u32()?;
    let absolute = flags & 1 != 0;
    let mut names = Vec::with_capacity(name_count);
    let mut subnames = Vec::with_capacity(subname_count);
    for i in 0..name_count + subname_count {
        let s = reader.string()?;
        if i < name_count {
            names.push(s);
        } else {
            subnames.push(s);
        }
    }
    let path = NodePath::from_parts(names, subnames, absolute);
    Ok(Variant::NodePath(path))
}

fn decode_container_type(reader: &mut Reader<'_>, kind: u32) -> Result<()> {
    match kind {
        CONTAINER_KIND_NIL => Ok(()),
        CONTAINER_KIND_BUILTIN => {
            let type_index = reader.u32()?;
            if type_index > VariantType::PackedVector4Array as u32 {
                return Err(Error::InvalidData);
            }
            Ok(())
        }
        CONTAINER_KIND_CLASS_NAME | CONTAINER_KIND_SCRIPT => {
            reader.string()?;
            Ok(())
        }
        _ => Err(Error::InvalidData),
    }
}

fn decode_full_object(reader: &mut Reader<'_>, allow_objects: bool, depth: usize) -> Result<Variant> {
    let class = reader.string()?;
    if class.is_empty() {
        return Ok(Variant::Object(0));
    }
    if !allow_objects {
        return Err(Error::Unauthorized);
    }
    if !class_db().can_instantiate(&class) {
        return Err(Error::InvalidData);
    }
    let handle = class_db()
        .instantiate(&class)
        .ok_or(Error::Unavailable)?;
    let count = reader.u32()? as usize;
    for _ in 0..count {
        let name = reader.string()?;
        let value = decode_depth(reader.buf, &mut reader.pos, allow_objects, depth + 1)?;
        if name == "script" {
            continue;
        }
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.set(&name, value);
    }
    let id = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id();
    Ok(Variant::Object(id))
}

/// `Marshalls.variant_to_base64`.
pub fn variant_to_base64(value: &Variant, full_objects: bool) -> Result<String> {
    Ok(base64_encode(&encode_variant(value, full_objects)?))
}

/// `Marshalls.base64_to_variant`.
pub fn base64_to_variant(text: &str, allow_objects: bool) -> Result<Variant> {
    let bytes = base64_decode(text)?;
    Ok(decode_variant(&bytes, allow_objects)?.0)
}

const BASE64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(BASE64_CHARS[(n >> 18) as usize & 63] as char);
        out.push(BASE64_CHARS[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64_CHARS[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64_CHARS[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for c in text.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(Error::InvalidData),
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{class_db, method, property, register_class, ClassInfo, PropertyDef, PropertyInfo};
    use crate::variant::VariantType;

    fn roundtrip(value: Variant) {
        let bytes = encode_variant(&value, false).unwrap();
        assert_eq!(bytes.len() % 4, 0, "encoded payload must be aligned");
        let (decoded, used) = decode_variant(&bytes, true).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(decoded, value, "roundtrip failed for {value:?}");
    }

    #[test]
    fn primitives_roundtrip() {
        roundtrip(Variant::Nil);
        roundtrip(Variant::Bool(true));
        roundtrip(Variant::Bool(false));
        roundtrip(Variant::Int(0));
        roundtrip(Variant::Int(-1));
        roundtrip(Variant::Int(i32::MAX as i64));
        roundtrip(Variant::Int(i32::MAX as i64 + 1));
        roundtrip(Variant::Int(i64::MIN));
        roundtrip(Variant::Float(0.5));
        roundtrip(Variant::Float(1.0 / 3.0));
        roundtrip(Variant::Float(f64::MAX));
        roundtrip(Variant::String(GString::from_utf8("hello")));
        roundtrip(Variant::String(GString::from_utf8("a longer string with ünïcode")));
        roundtrip(Variant::StringName(StringName::new("position")));
        roundtrip(Variant::NodePath(NodePath::new("A/B:pos.x")));
        roundtrip(Variant::NodePath(NodePath::new("/root/Main:position")));
    }

    #[test]
    fn exact_layout_matches_upstream() {
        // Int(1): header 2 (Variant::INT), then a 32-bit 1.
        assert_eq!(encode_variant(&Variant::Int(1), false).unwrap(), vec![2, 0, 0, 0, 1, 0, 0, 0]);
        // Float(0.5): header 3 (Variant::FLOAT), then f32 0.5.
        assert_eq!(
            encode_variant(&Variant::Float(0.5), false).unwrap(),
            vec![3, 0, 0, 0, 0x00, 0x00, 0x00, 0x3F]
        );
        // Int beyond 32 bits sets the 64-bit flag (bit 16).
        let big = encode_variant(&Variant::Int(1 << 40), false).unwrap();
        assert_eq!(u32::from_le_bytes(big[0..4].try_into().unwrap()), 2 | (1 << 16));
        // String "ab" -> header 4, length 2, bytes, 2 padding bytes.
        assert_eq!(
            encode_variant(&Variant::String(GString::from_utf8("ab")), false).unwrap(),
            vec![4, 0, 0, 0, 2, 0, 0, 0, b'a', b'b', 0, 0]
        );
        // Vector2 is Variant::VECTOR2 == 5.
        let v = encode_variant(&Variant::Vector2(Vector2::new(1.0, 2.0)), false).unwrap();
        assert_eq!(u32::from_le_bytes(v[0..4].try_into().unwrap()), 5);
        assert_eq!(v.len(), 4 + 8);
    }

    #[test]
    fn math_and_misc_roundtrip() {
        roundtrip(Variant::Vector2(Vector2::new(1.0, -2.5)));
        roundtrip(Variant::Vector2i(Vector2i::new(3, -4)));
        roundtrip(Variant::Rect2(Rect2::from_xywh(1.0, 2.0, 3.0, 4.0)));
        roundtrip(Variant::Rect2i(Rect2i::from_xywh(1, 2, 3, 4)));
        roundtrip(Variant::Vector3(Vector3::new(1.0, 2.0, 3.0)));
        roundtrip(Variant::Vector3i(Vector3i::new(1, 2, 3)));
        roundtrip(Variant::Vector4(Vector4::new(1.0, 2.0, 3.0, 4.0)));
        roundtrip(Variant::Vector4i(Vector4i::new(1, 2, 3, 4)));
        roundtrip(Variant::Transform2D(Transform2D::new(0.5, Vector2::new(1.0, 2.0))));
        roundtrip(Variant::Transform3D(Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, 0.25),
            Vector3::new(1.0, 2.0, 3.0),
        )));
        roundtrip(Variant::Basis(Basis::from_axis_angle(Vector3::RIGHT, 0.5)));
        roundtrip(Variant::Quaternion(Quaternion::new(0.0, 0.0, 0.0, 1.0)));
        roundtrip(Variant::Plane(Plane::new(Vector3::UP, 2.0)));
        roundtrip(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ONE)));
        roundtrip(Variant::Projection(Projection::IDENTITY));
        roundtrip(Variant::Color(Color::new(1.0, 0.5, 0.25, 1.0)));
        roundtrip(Variant::Rid(Rid::from(42)));
    }

    #[test]
    fn containers_roundtrip() {
        roundtrip(Variant::Array(Array::from_vec(vec![
            Variant::Int(1),
            Variant::String(GString::from_utf8("two")),
            Variant::Array(Array::from_vec(vec![Variant::Bool(true)])),
        ])));
        let dict = Dictionary::new();
        dict.insert(Variant::String(GString::from_utf8("a")), Variant::Int(1));
        dict.insert(Variant::Int(2), Variant::Vector2(Vector2::new(0.5, 1.5)));
        roundtrip(Variant::Dictionary(dict));
    }

    #[test]
    fn packed_arrays_roundtrip() {
        roundtrip(Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3])));
        roundtrip(Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3, 4])));
        roundtrip(Variant::PackedInt32Array(PackedInt32Array(vec![-1, 0, 1])));
        roundtrip(Variant::PackedInt64Array(PackedInt64Array(vec![i64::MIN, 0, i64::MAX])));
        roundtrip(Variant::PackedFloat32Array(PackedFloat32Array(vec![0.5, -1.5])));
        roundtrip(Variant::PackedFloat64Array(PackedFloat64Array(vec![f64::MAX, 0.0])));
        roundtrip(Variant::PackedStringArray(PackedStringArray(vec![
            GString::from_utf8("a"),
            GString::from_utf8("bb"),
        ])));
        roundtrip(Variant::PackedVector2Array(PackedVector2Array(vec![Vector2::new(1.0, 2.0)])));
        roundtrip(Variant::PackedVector3Array(PackedVector3Array(vec![Vector3::new(1.0, 2.0, 3.0)])));
        roundtrip(Variant::PackedColorArray(PackedColorArray(vec![Color::new(1.0, 0.0, 0.0, 1.0)])));
        roundtrip(Variant::PackedVector4Array(PackedVector4Array(vec![Vector4::new(1.0, 2.0, 3.0, 4.0)])));
    }

    #[test]
    fn invalid_payloads_are_rejected() {
        assert!(decode_variant(&[], true).is_err());
        assert!(decode_variant(&[0xFF, 0, 0, 0], true).is_err(), "unknown type");
        // String claiming 100 bytes with none present.
        assert!(decode_variant(&[5, 0, 0, 0, 100, 0, 0, 0], true).is_err());
        // Old node path format (no high bit).
        assert!(decode_variant(&[22, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0], true).is_err());
    }

    #[derive(Default)]
    struct SavedState {
        value: i64,
        label: String,
    }

    fn saved_get_value(o: &crate::object::Object) -> Variant {
        Variant::Int(o.state::<SavedState>().map(|s| s.value).unwrap_or(0))
    }
    fn saved_set_value(o: &mut crate::object::Object, v: Variant) {
        if let Some(s) = o.state_mut::<SavedState>() {
            s.value = v.as_int();
        }
    }
    fn saved_get_label(o: &crate::object::Object) -> Variant {
        Variant::String(GString::from_utf8(
            &o.state::<SavedState>().map(|s| s.label.clone()).unwrap_or_default(),
        ))
    }
    fn saved_set_label(o: &mut crate::object::Object, v: Variant) {
        if let Some(s) = o.state_mut::<SavedState>() {
            s.label = v.as_string().to_string();
        }
    }

    fn register_saved_class() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            register_class(
                ClassInfo::new("SavedThing", None)
                    .constructor(|| Box::new(SavedState::default()))
                    .property(property(
                        "value",
                        VariantType::Int,
                        saved_get_value,
                        saved_set_value,
                    ))
                    .property(PropertyDef {
                        info: PropertyInfo::new("label", VariantType::String),
                        getter: Some(saved_get_label),
                        setter: Some(saved_set_label),
                        default: None,
                    })
                    .method(method("noop", &[], VariantType::Nil, |_, _| Ok(Variant::Nil))),
            )
            .unwrap();
        });
    }

    #[test]
    fn full_object_roundtrip_uses_classdb() {
        register_saved_class();
        let handle = class_db().instantiate("SavedThing").unwrap();
        {
            let mut object = handle.lock().unwrap();
            object.set("value", Variant::Int(11));
            object.set("label", Variant::String(GString::from_utf8("saved")));
        }
        let id = handle.lock().unwrap().get_instance_id().get_id();

        let bytes = encode_variant(&Variant::Object(id), true).unwrap();
        // The class name must be embedded so a reader can instantiate it.
        assert!(String::from_utf8_lossy(&bytes).contains("SavedThing"));

        let (decoded, _) = decode_variant(&bytes, true).unwrap();
        match decoded {
            Variant::Object(new_id) => {
                assert_ne!(new_id, id);
                let restored = ObjectDb::get(crate::object::ObjectId::from_raw(new_id)).unwrap();
                let object = restored.lock().unwrap();
                assert_eq!(object.get("value"), Variant::Int(11));
                assert_eq!(
                    object.get("label"),
                    Variant::String(GString::from_utf8("saved"))
                );
            }
            other => panic!("expected an object, got {other:?}"),
        }
        // Without allow_objects the payload must be refused.
        assert!(matches!(decode_variant(&bytes, false), Err(Error::Unauthorized)));
    }

    #[test]
    fn object_as_id_encoding() {
        let bytes = encode_variant(&Variant::Object(77), false).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 24 | (1 << 16));
        let (decoded, _) = decode_variant(&bytes, false).unwrap();
        assert_eq!(decoded, Variant::Object(77));
    }

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
        let value = Variant::Array(Array::from_vec(vec![
            Variant::Int(1),
            Variant::String(GString::from_utf8("two")),
        ]));
        let text = variant_to_base64(&value, false).unwrap();
        assert_eq!(base64_to_variant(&text, false).unwrap(), value);
        assert!(base64_decode("!!!").is_err());
    }
}
