//! Text serialization of `Variant` values, as used by `.tscn`/`.tres`,
//! `project.godot` and `ConfigFile`. Mirrors `core/variant/variant_parser.*`
//! (`VariantParser::parse_value` / `VariantWriter::write`).

use crate::math::{
    Aabb, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use crate::node_path::NodePath;
use crate::string::GString;
use crate::string_name::StringName;
use crate::variant::{
    Array, Callable, Dictionary, PackedByteArray, PackedColorArray, PackedFloat32Array,
    PackedFloat64Array, PackedInt32Array, PackedInt64Array, PackedStringArray, PackedVector2Array,
    PackedVector3Array, PackedVector4Array, Variant,
};

/// A value as it appears in a text resource: either a plain `Variant` or a
/// reference to an external/sub resource.
#[derive(Clone, Debug, PartialEq)]
pub enum TextValue {
    Variant(Variant),
    ExtResource(String),
    SubResource(String),
    Resource(String),
    /// An untyped array whose elements may themselves be resource references.
    Array(Vec<TextValue>),
    Dictionary(Vec<(TextValue, TextValue)>),
    /// `Array[Type]([...])`; the element type is text-only metadata.
    TypedArray {
        type_name: String,
        values: Vec<TextValue>,
    },
    /// `Dictionary[Key, Value]({...})`; both types are text-only metadata.
    TypedDictionary {
        key_type: String,
        value_type: String,
        entries: Vec<(TextValue, TextValue)>,
    },
}

impl TextValue {
    /// Best-effort conversion for contexts that cannot carry references.
    /// Resource-bearing values become their textual constructor form.
    pub fn as_variant(&self) -> Variant {
        match self {
            TextValue::Variant(v) => v.clone(),
            TextValue::ExtResource(id) => {
                Variant::String(GString::from_utf8(&format!("ExtResource(\"{id}\")")))
            }
            TextValue::SubResource(id) => {
                Variant::String(GString::from_utf8(&format!("SubResource(\"{id}\")")))
            }
            TextValue::Resource(id) => {
                Variant::String(GString::from_utf8(&format!("Resource(\"{id}\")")))
            }
            TextValue::Array(values) => Variant::Array(Array::from_vec(
                values.iter().map(TextValue::as_variant).collect(),
            )),
            TextValue::Dictionary(entries) => {
                let dict = Dictionary::new();
                for (key, value) in entries {
                    dict.insert(key.as_variant(), value.as_variant());
                }
                Variant::Dictionary(dict)
            }
            TextValue::TypedArray { values, .. } => Variant::Array(Array::from_vec(
                values.iter().map(TextValue::as_variant).collect(),
            )),
            TextValue::TypedDictionary { entries, .. } => {
                let dict = Dictionary::new();
                for (key, value) in entries {
                    dict.insert(key.as_variant(), value.as_variant());
                }
                Variant::Dictionary(dict)
            }
        }
    }
}

pub fn parse_value(input: &str) -> Result<TextValue, String> {
    let mut p = Parser {
        chars: input.chars().collect(),
        pos: 0,
    };
    let value = p.value()?;
    p.skip_ws();
    Ok(value)
}

pub fn format_value(value: &TextValue) -> String {
    match value {
        TextValue::Variant(v) => format_variant(v),
        TextValue::ExtResource(id) => format!("ExtResource(\"{id}\")"),
        TextValue::SubResource(id) => format!("SubResource(\"{id}\")"),
        TextValue::Resource(id) => format!("Resource(\"{id}\")"),
        TextValue::Array(values) => format_array(values),
        TextValue::Dictionary(entries) => format_dictionary(entries),
        TextValue::TypedArray { type_name, values } => {
            format!("Array[{type_name}]({})", format_array(values))
        }
        TextValue::TypedDictionary {
            key_type,
            value_type,
            entries,
        } => format!(
            "Dictionary[{key_type}, {value_type}]({})",
            format_dictionary(entries)
        ),
    }
}

fn format_array(values: &[TextValue]) -> String {
    let items: Vec<String> = values.iter().map(format_value).collect();
    format!("[{}]", items.join(", "))
}

fn format_dictionary(entries: &[(TextValue, TextValue)]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|(key, value)| format!("{}: {}", format_value(key), format_value(value)))
        .collect();
    format!("{{{}}}", items.join(", "))
}

fn format_variant(v: &Variant) -> String {
    match v {
        Variant::Nil => "null".to_string(),
        Variant::Bool(b) => b.to_string(),
        Variant::Int(i) => i.to_string(),
        Variant::Float(f) => {
            if f.is_nan() {
                "nan".to_string()
            } else if f.is_infinite() {
                if *f < 0.0 {
                    "-inf".to_string()
                } else {
                    "inf".to_string()
                }
            } else {
                // Godot writes floats with a trailing ".0" when integral so the
                // type survives a round trip.
                let s = format!("{f}");
                if s.contains('.') || s.contains('e') || s.contains('E') {
                    s
                } else {
                    format!("{s}.0")
                }
            }
        }
        Variant::String(s) => format!("\"{}\"", s.c_escape()),
        Variant::StringName(s) => format!("&\"{}\"", GString::from_utf8(s.as_str()).c_escape()),
        Variant::NodePath(p) => format!(
            "NodePath(\"{}\")",
            GString::from_utf8(&p.to_string()).c_escape()
        ),
        Variant::Vector2(v) => format!("Vector2({}, {})", num(v.x), num(v.y)),
        Variant::Vector2i(v) => format!("Vector2i({}, {})", v.x, v.y),
        Variant::Rect2(r) => format!(
            "Rect2({}, {}, {}, {})",
            num(r.position.x),
            num(r.position.y),
            num(r.size.x),
            num(r.size.y)
        ),
        Variant::Rect2i(r) => format!(
            "Rect2i({}, {}, {}, {})",
            r.position.x, r.position.y, r.size.x, r.size.y
        ),
        Variant::Vector3(v) => format!("Vector3({}, {}, {})", num(v.x), num(v.y), num(v.z)),
        Variant::Vector3i(v) => format!("Vector3i({}, {}, {})", v.x, v.y, v.z),
        Variant::Vector4(v) => format!(
            "Vector4({}, {}, {}, {})",
            num(v.x),
            num(v.y),
            num(v.z),
            num(v.w)
        ),
        Variant::Vector4i(v) => format!("Vector4i({}, {}, {}, {})", v.x, v.y, v.z, v.w),
        Variant::Transform2D(t) => format!(
            "Transform2D({}, {}, {}, {}, {}, {})",
            num(t.columns[0].x),
            num(t.columns[0].y),
            num(t.columns[1].x),
            num(t.columns[1].y),
            num(t.columns[2].x),
            num(t.columns[2].y)
        ),
        Variant::Transform3D(t) => {
            let b = t.basis;
            format!(
                "Transform3D({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
                num(b.rows[0].x),
                num(b.rows[0].y),
                num(b.rows[0].z),
                num(b.rows[1].x),
                num(b.rows[1].y),
                num(b.rows[1].z),
                num(b.rows[2].x),
                num(b.rows[2].y),
                num(b.rows[2].z),
                num(t.origin.x),
                num(t.origin.y),
                num(t.origin.z)
            )
        }
        Variant::Basis(b) => format!(
            "Basis({}, {}, {}, {}, {}, {}, {}, {}, {})",
            num(b.rows[0].x),
            num(b.rows[0].y),
            num(b.rows[0].z),
            num(b.rows[1].x),
            num(b.rows[1].y),
            num(b.rows[1].z),
            num(b.rows[2].x),
            num(b.rows[2].y),
            num(b.rows[2].z)
        ),
        Variant::Quaternion(q) => format!(
            "Quaternion({}, {}, {}, {})",
            num(q.x),
            num(q.y),
            num(q.z),
            num(q.w)
        ),
        Variant::Plane(p) => format!(
            "Plane({}, {}, {}, {})",
            num(p.normal.x),
            num(p.normal.y),
            num(p.normal.z),
            num(p.d)
        ),
        Variant::Aabb(a) => format!(
            "AABB({}, {}, {}, {}, {}, {})",
            num(a.position.x),
            num(a.position.y),
            num(a.position.z),
            num(a.size.x),
            num(a.size.y),
            num(a.size.z)
        ),
        Variant::Projection(p) => {
            let mut parts = Vec::new();
            for c in &p.columns {
                parts.push(num(c.x));
                parts.push(num(c.y));
                parts.push(num(c.z));
                parts.push(num(c.w));
            }
            format!("Projection({})", parts.join(", "))
        }
        Variant::Color(c) => format!(
            "Color({}, {}, {}, {})",
            num(c.r),
            num(c.g),
            num(c.b),
            num(c.a)
        ),
        Variant::Rid(r) => format!("RID({})", r.get_id()),
        Variant::Object(id) => format!("Object(Object, \"{id}\")"),
        Variant::Callable(_) | Variant::Signal(_) => "null".to_string(),
        Variant::Dictionary(d) => {
            let entries: Vec<String> = d
                .entries()
                .iter()
                .map(|(k, v)| format!("{}: {}", format_variant(k), format_variant(v)))
                .collect();
            format!("{{{}}}", entries.join(", "))
        }
        Variant::Array(a) => {
            let items: Vec<String> = a.to_vec().iter().map(format_variant).collect();
            format!("[{}]", items.join(", "))
        }
        Variant::PackedByteArray(a) => format!("PackedByteArray({})", join_ints(&a.0)),
        Variant::PackedInt32Array(a) => format!("PackedInt32Array({})", join_ints(&a.0)),
        Variant::PackedInt64Array(a) => format!("PackedInt64Array({})", join_ints(&a.0)),
        Variant::PackedFloat32Array(a) => {
            format!(
                "PackedFloat32Array({})",
                a.0.iter()
                    .map(|f| num(*f as f64))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Variant::PackedFloat64Array(a) => {
            format!(
                "PackedFloat64Array({})",
                a.0.iter().map(|f| num(*f)).collect::<Vec<_>>().join(", ")
            )
        }
        Variant::PackedStringArray(a) => format!(
            "PackedStringArray({})",
            a.0.iter()
                .map(|s| format!("\"{}\"", s.c_escape()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Variant::PackedVector2Array(a) => format!(
            "PackedVector2Array({})",
            a.0.iter()
                .map(|v| format!("{}, {}", num(v.x), num(v.y)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Variant::PackedVector3Array(a) => format!(
            "PackedVector3Array({})",
            a.0.iter()
                .map(|v| format!("{}, {}, {}", num(v.x), num(v.y), num(v.z)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Variant::PackedColorArray(a) => format!(
            "PackedColorArray({})",
            a.0.iter()
                .map(|c| format!("{}, {}, {}, {}", num(c.r), num(c.g), num(c.b), num(c.a)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Variant::PackedVector4Array(a) => format!(
            "PackedVector4Array({})",
            a.0.iter()
                .map(|v| format!("{}, {}, {}, {}", num(v.x), num(v.y), num(v.z), num(v.w)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn join_ints<T: ToString>(values: &[T]) -> String {
    values
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn num(v: impl Into<f64>) -> String {
    let v: f64 = v.into();
    if v.is_nan() {
        "nan".to_string()
    } else if v.is_infinite() {
        if v < 0.0 {
            "-inf".to_string()
        } else {
            "inf".to_string()
        }
    } else {
        let s = format!("{v}");
        if s.contains('.') || s.contains('e') || s.contains('E') {
            s
        } else {
            format!("{s}.0")
        }
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        self.skip_ws();
        match self.next() {
            Some(got) if got == c => Ok(()),
            Some(got) => Err(format!("Expected '{c}', got '{got}' at {}", self.pos)),
            None => Err(format!("Expected '{c}', reached end of input")),
        }
    }

    fn ident(&mut self) -> String {
        self.skip_ws();
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.chars[start..self.pos].iter().collect()
    }

    fn value(&mut self) -> Result<TextValue, String> {
        self.skip_ws();
        match self.peek() {
            Some('"') => Ok(TextValue::Variant(Variant::String(self.string()?))),
            Some('&') => {
                self.pos += 1;
                self.expect('"')?;
                let s = self.string_body()?;
                Ok(TextValue::Variant(Variant::StringName(StringName::new(&s))))
            }
            Some('^') => {
                self.pos += 1;
                self.expect('"')?;
                let s = self.string_body()?;
                Ok(TextValue::Variant(Variant::NodePath(NodePath::new(&s))))
            }
            Some('[') => self.array(),
            Some('{') => self.dictionary(),
            Some('(') => self.paren_array(),
            Some(c) if c == '-' || c == '+' || c == '.' || c.is_ascii_digit() => self.number(),
            Some('A') if self.remaining_starts_with("Array[") => self.typed_array(),
            Some('D') if self.remaining_starts_with("Dictionary[") => self.typed_dictionary(),
            Some(_) => self.keyword_or_constructor(),
            None => Err("Unexpected end of value".to_string()),
        }
    }

    fn string(&mut self) -> Result<GString, String> {
        self.expect('"')?;
        Ok(GString::from_utf8(&self.string_body()?))
    }

    fn string_body(&mut self) -> Result<String, String> {
        let mut out = String::new();
        loop {
            match self.next() {
                Some('"') => return Ok(out),
                Some('\\') => match self.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('b') => out.push('\u{8}'),
                    Some('f') => out.push('\u{c}'),
                    Some('u') => {
                        let mut hex = String::new();
                        for _ in 0..4 {
                            if let Some(c) = self.next() {
                                hex.push(c);
                            }
                        }
                        if let Ok(v) = u32::from_str_radix(&hex, 16) {
                            if let Some(c) = char::from_u32(v) {
                                out.push(c);
                            }
                        }
                    }
                    Some(c) => out.push(c),
                    None => return Err("Unterminated escape".to_string()),
                },
                Some(c) => out.push(c),
                None => return Err("Unterminated string".to_string()),
            }
        }
    }

    fn number(&mut self) -> Result<TextValue, String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if let Ok(i) = text.parse::<i64>() {
            if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                return Ok(TextValue::Variant(Variant::Int(i)));
            }
        }
        text.parse::<f64>()
            .map(|f| TextValue::Variant(Variant::Float(f)))
            .map_err(|_| format!("Invalid number '{text}'"))
    }

    fn array(&mut self) -> Result<TextValue, String> {
        self.expect('[')?;
        let mut values = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(']') {
                self.pos += 1;
                break;
            }
            values.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or ']' in array".to_string()),
            }
        }
        Ok(TextValue::Array(values))
    }

    fn typed_array(&mut self) -> Result<TextValue, String> {
        self.expect_word("Array[")?;
        let type_name = self.bracketed_type()?;
        self.expect('(')?;
        let value = self.value()?;
        self.expect(')')?;
        match value {
            TextValue::Array(values) => Ok(TextValue::TypedArray { type_name, values }),
            _ => Err("Array[...] must contain an array literal".to_string()),
        }
    }

    fn typed_dictionary(&mut self) -> Result<TextValue, String> {
        self.expect_word("Dictionary[")?;
        let types = self.bracketed_type()?;
        let (key_type, value_type) = split_type_pair(&types)?;
        self.expect('(')?;
        let value = self.value()?;
        self.expect(')')?;
        match value {
            TextValue::Dictionary(entries) => Ok(TextValue::TypedDictionary {
                key_type,
                value_type,
                entries,
            }),
            _ => Err("Dictionary[...] must contain a dictionary literal".to_string()),
        }
    }

    /// Reads a type expression up to its closing `]`, allowing nested brackets
    /// such as `Array[Array[int]]`.
    fn bracketed_type(&mut self) -> Result<String, String> {
        let start = self.pos;
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '[' => depth += 1,
                ']' => {
                    if depth == 0 {
                        let text: String = self.chars[start..self.pos].iter().collect();
                        let text = text.trim().to_string();
                        if text.is_empty() {
                            return Err("Empty container type".to_string());
                        }
                        self.pos += 1;
                        return Ok(text);
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.pos += 1;
        }
        Err("Unterminated container type".to_string())
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        if !self.remaining_starts_with(word) {
            return Err(format!("Expected '{word}'"));
        }
        self.pos += word.chars().count();
        Ok(())
    }

    fn remaining_starts_with(&self, word: &str) -> bool {
        let mut pos = self.pos;
        for expected in word.chars() {
            if self.chars.get(pos).copied() != Some(expected) {
                return false;
            }
            pos += 1;
        }
        true
    }

    fn paren_array(&mut self) -> Result<TextValue, String> {
        // A parenthesized list used by constructors that take vector arguments.
        self.expect('(')?;
        let mut values = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(')') {
                self.pos += 1;
                break;
            }
            values.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(')') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or ')' in list".to_string()),
            }
        }
        Ok(TextValue::Variant(Variant::Array(Array::from_vec(
            values.into_iter().map(|v| v.as_variant()).collect(),
        ))))
    }

    fn dictionary(&mut self) -> Result<TextValue, String> {
        self.expect('{')?;
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some('}') {
                self.pos += 1;
                break;
            }
            let key = self.value()?;
            self.expect(':')?;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or '}' in dictionary".to_string()),
            }
        }
        Ok(TextValue::Dictionary(entries))
    }

    fn keyword_or_constructor(&mut self) -> Result<TextValue, String> {
        let name = self.ident();
        match name.as_str() {
            "true" => return Ok(TextValue::Variant(Variant::Bool(true))),
            "false" => return Ok(TextValue::Variant(Variant::Bool(false))),
            "null" | "nil" => return Ok(TextValue::Variant(Variant::Nil)),
            "inf" => return Ok(TextValue::Variant(Variant::Float(f64::INFINITY))),
            "nan" => return Ok(TextValue::Variant(Variant::Float(f64::NAN))),
            "ExtResource" => return Ok(TextValue::ExtResource(self.call_args()?.0)),
            "SubResource" => return Ok(TextValue::SubResource(self.call_args()?.0)),
            "Resource" => return Ok(TextValue::Resource(self.call_args()?.0)),
            _ => {}
        }
        let args = self.call_args()?;
        let vals = &args.1;
        let f = |i: usize| -> f64 {
            match vals.get(i) {
                Some(TextValue::Variant(Variant::Float(f))) => *f,
                Some(TextValue::Variant(Variant::Int(n))) => *n as f64,
                _ => 0.0,
            }
        };
        let iv = |i: usize| -> i32 {
            match vals.get(i) {
                Some(TextValue::Variant(Variant::Int(n))) => *n as i32,
                Some(TextValue::Variant(Variant::Float(f))) => *f as i32,
                _ => 0,
            }
        };
        let vec2 = |i: usize| -> Vector2 { Vector2::new(f(i) as f32, f(i + 1) as f32) };
        let vec3 =
            |i: usize| -> Vector3 { Vector3::new(f(i) as f32, f(i + 1) as f32, f(i + 2) as f32) };

        let v = match name.as_str() {
            "Vector2" => Variant::Vector2(vec2(0)),
            "Vector2i" => Variant::Vector2i(Vector2i::new(iv(0), iv(1))),
            "Rect2" => Variant::Rect2(Rect2::new(vec2(0), vec2(2))),
            "Rect2i" => Variant::Rect2i(Rect2i::new(
                Vector2i::new(iv(0), iv(1)),
                Vector2i::new(iv(2), iv(3)),
            )),
            "Vector3" => Variant::Vector3(vec3(0)),
            "Vector3i" => Variant::Vector3i(Vector3i::new(iv(0), iv(1), iv(2))),
            "Vector4" => Variant::Vector4(Vector4::new(
                f(0) as f32,
                f(1) as f32,
                f(2) as f32,
                f(3) as f32,
            )),
            "Vector4i" => Variant::Vector4i(Vector4i::new(iv(0), iv(1), iv(2), iv(3))),
            "Color" => {
                if vals.len() >= 4 {
                    Variant::Color(Color::new(
                        f(0) as f32,
                        f(1) as f32,
                        f(2) as f32,
                        f(3) as f32,
                    ))
                } else {
                    Variant::Color(Color::new(f(0) as f32, f(1) as f32, f(2) as f32, 1.0))
                }
            }
            "Quaternion" => Variant::Quaternion(Quaternion::new(
                f(0) as f32,
                f(1) as f32,
                f(2) as f32,
                f(3) as f32,
            )),
            "Plane" => Variant::Plane(Plane::new(vec3(0), f(3) as f32)),
            "AABB" => Variant::Aabb(Aabb::new(vec3(0), vec3(3))),
            "Transform2D" => {
                if vals.len() == 6 {
                    Variant::Transform2D(Transform2D::from_columns(vec2(0), vec2(2), vec2(4)))
                } else {
                    Variant::Transform2D(Transform2D::IDENTITY)
                }
            }
            "Basis" => {
                if vals.len() == 9 {
                    Variant::Basis(Basis::new(
                        f(0) as f32,
                        f(1) as f32,
                        f(2) as f32,
                        f(3) as f32,
                        f(4) as f32,
                        f(5) as f32,
                        f(6) as f32,
                        f(7) as f32,
                        f(8) as f32,
                    ))
                } else {
                    Variant::Basis(Basis::IDENTITY)
                }
            }
            "Transform3D" => {
                if vals.len() == 12 {
                    Variant::Transform3D(Transform3D::new(
                        Basis::new(
                            f(0) as f32,
                            f(1) as f32,
                            f(2) as f32,
                            f(3) as f32,
                            f(4) as f32,
                            f(5) as f32,
                            f(6) as f32,
                            f(7) as f32,
                            f(8) as f32,
                        ),
                        vec3(9),
                    ))
                } else {
                    Variant::Transform3D(Transform3D::IDENTITY)
                }
            }
            "Projection" => {
                if vals.len() == 16 {
                    let mut p = Projection::IDENTITY;
                    for (i, col) in p.columns.iter_mut().enumerate() {
                        *col = Vector4::new(
                            f(i * 4) as f32,
                            f(i * 4 + 1) as f32,
                            f(i * 4 + 2) as f32,
                            f(i * 4 + 3) as f32,
                        );
                    }
                    Variant::Projection(p)
                } else {
                    Variant::Projection(Projection::IDENTITY)
                }
            }
            "NodePath" => match vals.first() {
                Some(TextValue::Variant(Variant::String(s))) => {
                    Variant::NodePath(NodePath::new(s.as_str()))
                }
                _ => Variant::NodePath(NodePath::default()),
            },
            "StringName" => match vals.first() {
                Some(TextValue::Variant(Variant::String(s))) => {
                    Variant::StringName(StringName::new(s.as_str()))
                }
                _ => Variant::StringName(StringName::new("")),
            },
            "PackedByteArray" => Variant::PackedByteArray(PackedByteArray(
                vals.iter().map(|v| int_of(v) as u8).collect(),
            )),
            "PackedInt32Array" => Variant::PackedInt32Array(PackedInt32Array(
                vals.iter().map(|v| int_of(v) as i32).collect(),
            )),
            "PackedInt64Array" => {
                Variant::PackedInt64Array(PackedInt64Array(vals.iter().map(int_of).collect()))
            }
            "PackedFloat32Array" => Variant::PackedFloat32Array(PackedFloat32Array(
                vals.iter().map(|v| float_of(v) as f32).collect(),
            )),
            "PackedFloat64Array" => {
                Variant::PackedFloat64Array(PackedFloat64Array(vals.iter().map(float_of).collect()))
            }
            "PackedStringArray" => Variant::PackedStringArray(PackedStringArray(
                vals.iter()
                    .map(|v| match v {
                        TextValue::Variant(Variant::String(s)) => s.clone(),
                        other => GString::from_utf8(&other.as_variant().stringify(false)),
                    })
                    .collect(),
            )),
            "PackedVector2Array" => {
                let mut out = Vec::new();
                let mut i = 0;
                while i + 1 < vals.len() {
                    out.push(Vector2::new(
                        float_of(&vals[i]) as f32,
                        float_of(&vals[i + 1]) as f32,
                    ));
                    i += 2;
                }
                Variant::PackedVector2Array(PackedVector2Array(out))
            }
            "PackedVector3Array" => {
                let mut out = Vec::new();
                let mut i = 0;
                while i + 2 < vals.len() {
                    out.push(Vector3::new(
                        float_of(&vals[i]) as f32,
                        float_of(&vals[i + 1]) as f32,
                        float_of(&vals[i + 2]) as f32,
                    ));
                    i += 3;
                }
                Variant::PackedVector3Array(PackedVector3Array(out))
            }
            "PackedColorArray" => {
                let mut out = Vec::new();
                let mut i = 0;
                while i + 3 < vals.len() {
                    out.push(Color::new(
                        float_of(&vals[i]) as f32,
                        float_of(&vals[i + 1]) as f32,
                        float_of(&vals[i + 2]) as f32,
                        float_of(&vals[i + 3]) as f32,
                    ));
                    i += 4;
                }
                Variant::PackedColorArray(PackedColorArray(out))
            }
            "PackedVector4Array" => {
                let mut out = Vec::new();
                let mut i = 0;
                while i + 3 < vals.len() {
                    out.push(Vector4::new(
                        float_of(&vals[i]) as f32,
                        float_of(&vals[i + 1]) as f32,
                        float_of(&vals[i + 2]) as f32,
                        float_of(&vals[i + 3]) as f32,
                    ));
                    i += 4;
                }
                Variant::PackedVector4Array(PackedVector4Array(out))
            }
            other => return Err(format!("Unknown constructor '{other}'")),
        };
        Ok(TextValue::Variant(v))
    }

    /// Parses `("arg", ...)`, returning the first string argument plus the list.
    fn call_args(&mut self) -> Result<(String, Vec<TextValue>), String> {
        self.expect('(')?;
        let mut values = Vec::new();
        let mut first_string = String::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(')') {
                self.pos += 1;
                break;
            }
            let v = self.value()?;
            if let TextValue::Variant(Variant::String(s)) = &v {
                if values.is_empty() {
                    first_string = s.to_string();
                }
            }
            values.push(v);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(')') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or ')' in constructor".to_string()),
            }
        }
        Ok((first_string, values))
    }
}

fn split_type_pair(types: &str) -> Result<(String, String), String> {
    let mut depth = 0i32;
    for (index, c) in types.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ',' if depth == 0 => {
                let key = types[..index].trim();
                let value = types[index + 1..].trim();
                if key.is_empty() || value.is_empty() {
                    return Err("Dictionary[...] requires two types".to_string());
                }
                return Ok((key.to_string(), value.to_string()));
            }
            _ => {}
        }
    }
    Err("Dictionary[...] requires two types".to_string())
}

fn int_of(v: &TextValue) -> i64 {
    match v {
        TextValue::Variant(Variant::Int(i)) => *i,
        TextValue::Variant(Variant::Float(f)) => *f as i64,
        _ => 0,
    }
}

fn float_of(v: &TextValue) -> f64 {
    match v {
        TextValue::Variant(Variant::Int(i)) => *i as f64,
        TextValue::Variant(Variant::Float(f)) => *f,
        _ => 0.0,
    }
}

/// Parses a `Callable` written as `Callable(Object, "method")` or `null`.
pub fn parse_callable(input: &str) -> Option<Callable> {
    match parse_value(input) {
        Ok(TextValue::Variant(Variant::Callable(c))) => Some(c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(v: Variant) {
        let text = format_variant(&v);
        let parsed = parse_value(&text).unwrap();
        assert_eq!(parsed.as_variant(), v, "text was {text}");
    }

    #[test]
    fn primitives_roundtrip() {
        roundtrip(Variant::Nil);
        roundtrip(Variant::Bool(true));
        roundtrip(Variant::Int(-42));
        roundtrip(Variant::Float(1.5));
        roundtrip(Variant::Float(2.0));
        roundtrip(Variant::String(GString::from_utf8("a \"quoted\" line\n")));
        roundtrip(Variant::StringName(StringName::new("position")));
        roundtrip(Variant::NodePath(NodePath::new("A/B:pos.x")));
    }

    #[test]
    fn math_types_roundtrip() {
        roundtrip(Variant::Vector2(Vector2::new(1.0, -2.5)));
        roundtrip(Variant::Vector2i(Vector2i::new(3, 4)));
        roundtrip(Variant::Vector3(Vector3::new(1.0, 2.0, 3.0)));
        roundtrip(Variant::Vector4(Vector4::new(1.0, 2.0, 3.0, 4.0)));
        roundtrip(Variant::Rect2(Rect2::from_xywh(1.0, 2.0, 3.0, 4.0)));
        roundtrip(Variant::Color(Color::new(1.0, 0.5, 0.25, 1.0)));
        roundtrip(Variant::Transform2D(Transform2D::new(
            0.5,
            Vector2::new(1.0, 2.0),
        )));
        roundtrip(Variant::Transform3D(Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, 0.5),
            Vector3::new(1.0, 2.0, 3.0),
        )));
        roundtrip(Variant::Quaternion(Quaternion::new(0.0, 0.0, 0.0, 1.0)));
        roundtrip(Variant::Plane(Plane::new(Vector3::UP, 2.0)));
        roundtrip(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ONE)));
        roundtrip(Variant::Basis(Basis::IDENTITY));
        roundtrip(Variant::Projection(Projection::IDENTITY));
    }

    #[test]
    fn containers_roundtrip() {
        let arr = Variant::Array(Array::from_vec(vec![
            Variant::Int(1),
            Variant::String(GString::from_utf8("two")),
            Variant::Vector2(Vector2::new(3.0, 4.0)),
        ]));
        roundtrip(arr);

        let dict = Dictionary::new();
        dict.insert(
            Variant::String(GString::from_utf8("name")),
            Variant::String(GString::from_utf8("Bodot")),
        );
        dict.insert(Variant::Int(2), Variant::Bool(false));
        roundtrip(Variant::Dictionary(dict));
    }

    #[test]
    fn packed_arrays_roundtrip() {
        roundtrip(Variant::PackedByteArray(PackedByteArray(vec![1, 2, 255])));
        roundtrip(Variant::PackedInt32Array(PackedInt32Array(vec![-1, 0, 1])));
        roundtrip(Variant::PackedFloat64Array(PackedFloat64Array(vec![
            1.5, -2.0,
        ])));
        roundtrip(Variant::PackedStringArray(PackedStringArray(vec![
            GString::from_utf8("a"),
            GString::from_utf8("b"),
        ])));
        roundtrip(Variant::PackedVector3Array(PackedVector3Array(vec![
            Vector3::new(1.0, 2.0, 3.0),
            Vector3::new(-1.0, 0.0, 0.5),
        ])));
        roundtrip(Variant::PackedColorArray(PackedColorArray(vec![
            Color::new(1.0, 0.0, 0.0, 1.0),
        ])));
    }

    #[test]
    fn resource_references_parse() {
        assert_eq!(
            parse_value("ExtResource(\"1_abc\")").unwrap(),
            TextValue::ExtResource("1_abc".to_string())
        );
        assert_eq!(
            parse_value("SubResource(\"2_def\")").unwrap(),
            TextValue::SubResource("2_def".to_string())
        );
        assert_eq!(
            format_value(&TextValue::ExtResource("1_abc".to_string())),
            "ExtResource(\"1_abc\")"
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_value("NotAType(1)").is_err());
        assert!(parse_value("[1, 2").is_err());
        assert!(parse_value("\"unterminated").is_err());
    }
}
