//! `.tscn` / `.tres` text resource parsing and writing, mirroring
//! `scene/resources/resource_format_text.cpp`.
//!
//! The parser keeps the file's structure (sections, attribute order and
//! property order) so a load/save cycle produces the same file Godot would.

use super::variant_text::{format_value, parse_value, TextValue};
use crate::error::{Error, Result};
use crate::io::fs::FileAccess;
use crate::variant::Variant;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Header {
    /// `gd_scene` or `gd_resource`.
    pub tag: String,
    /// Legacy pre-4.4 field, accepted on load and no longer written.
    pub load_steps: i64,
    pub format: i64,
    pub uid: Option<String>,
    pub resource_type: Option<String>,
    pub script_class: Option<String>,
    /// Remaining attributes in file order.
    pub extra: Vec<(String, String)>,
}

impl PartialEq for Header {
    fn eq(&self, other: &Self) -> bool {
        // `load_steps` is a pre-4.4 preallocation hint and is not part of the
        // resource; the current writer no longer emits it.
        self.tag == other.tag
            && self.format == other.format
            && self.uid == other.uid
            && self.resource_type == other.resource_type
            && self.script_class == other.script_class
            && self.extra == other.extra
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtResource {
    pub type_name: String,
    pub path: String,
    pub uid: Option<String>,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubResource {
    pub type_name: String,
    pub id: String,
    pub properties: Vec<(String, TextValue)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeDef {
    pub name: String,
    pub type_name: Option<String>,
    pub parent: Option<String>,
    pub owner: Option<String>,
    pub instance: Option<TextValue>,
    pub instance_placeholder: Option<TextValue>,
    pub groups: Vec<String>,
    pub index: Option<i64>,
    pub properties: Vec<(String, TextValue)>,
    /// Attributes this version does not model, preserved for save.
    pub extra: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub signal: String,
    pub from: String,
    pub to: String,
    pub method: String,
    pub flags: Option<i64>,
    pub binds: Option<TextValue>,
    pub unbinds: Option<i64>,
    /// Attributes this version does not model, preserved for save.
    pub extra: Vec<(String, String)>,
}

/// A parsed scene or resource document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextDocument {
    pub header: Header,
    pub ext_resources: Vec<ExtResource>,
    pub sub_resources: Vec<SubResource>,
    pub nodes: Vec<NodeDef>,
    /// Properties of the `[resource]` section (`.tres`).
    pub resource_properties: Vec<(String, TextValue)>,
    pub connections: Vec<Connection>,
    pub editable: Vec<String>,
}

impl TextDocument {
    pub fn load(path: &str) -> Result<Self> {
        let text = FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
        Self::parse(&text)
    }

    pub fn save(&self, path: &str) -> Result<()> {
        use crate::io::fs::Mode;
        let mut f = FileAccess::open(path, Mode::Write)?;
        f.store_string(&self.serialize());
        f.close();
        Ok(())
    }

    pub fn parse(text: &str) -> Result<Self> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut doc = TextDocument::default();
        let mut current: Option<Section> = None;
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') {
                finish_section(&mut doc, &mut current);
                current = Some(parse_section(line).map_err(|_| Error::ParseError)?);
            } else {
                let (key, value) = split_assignment(line).ok_or(Error::ParseError)?;
                let key = decode_property_name(key);
                let parsed = parse_value(value).map_err(|_| Error::ParseError)?;
                match current.as_mut() {
                    Some(Section::Header(_)) => return Err(Error::ParseError),
                    Some(Section::Node(node)) => node.properties.push((key.to_string(), parsed)),
                    Some(Section::SubResource(sub)) => {
                        sub.properties.push((key.to_string(), parsed))
                    }
                    Some(Section::Resource) => {
                        doc.resource_properties.push((key.to_string(), parsed))
                    }
                    Some(Section::ExtResource(_))
                    | Some(Section::Connection(_))
                    | Some(Section::Editable(_))
                    | None => return Err(Error::ParseError),
                }
            }
        }
        finish_section(&mut doc, &mut current);
        if doc.header.tag.is_empty() {
            return Err(Error::FileUnrecognized);
        }
        if doc.header.format > 4 {
            return Err(Error::FileUnrecognized);
        }
        if doc.header.tag == "gd_resource" && doc.header.resource_type.is_none() {
            return Err(Error::ParseError);
        }
        if doc.header.tag == "gd_scene" && !doc.resource_properties.is_empty() {
            return Err(Error::ParseError);
        }
        Ok(doc)
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push('[');
        out.push_str(&self.header.tag);
        if let Some(t) = &self.header.resource_type {
            out.push_str(&format!(" type={}", quote(t)));
        }
        if let Some(script_class) = &self.header.script_class {
            out.push_str(&format!(" script_class={}", quote(script_class)));
        }
        let format = if self.header.format > 0 {
            self.header.format
        } else {
            3
        };
        out.push_str(&format!(" format={format}"));
        if let Some(uid) = &self.header.uid {
            out.push_str(&format!(" uid={}", quote(uid)));
        }
        for (k, v) in &self.header.extra {
            out.push_str(&format!(" {k}={}", quote_extra(v)));
        }
        out.push_str("]\n");

        if !self.ext_resources.is_empty() {
            out.push('\n');
            for ext in &self.ext_resources {
                out.push_str(&format!("[ext_resource type={}", quote(&ext.type_name)));
                if let Some(uid) = &ext.uid {
                    out.push_str(&format!(" uid={}", quote(uid)));
                }
                out.push_str(&format!(
                    " path={} id={}]\n",
                    quote(&ext.path),
                    quote(&ext.id)
                ));
            }
            out.push('\n');
        }

        for sub in &self.sub_resources {
            out.push_str(&format!(
                "[sub_resource type={} id={}]\n",
                quote(&sub.type_name),
                quote(&sub.id)
            ));
            for (k, v) in &sub.properties {
                out.push_str(&format!("{} = {}\n", property_name(k), format_value(v)));
            }
            out.push('\n');
        }

        for node in &self.nodes {
            out.push_str("[node");
            out.push_str(&format!(" name={}", quote(&node.name)));
            if let Some(t) = &node.type_name {
                out.push_str(&format!(" type={}", quote(t)));
            }
            if let Some(p) = &node.parent {
                out.push_str(&format!(" parent={}", quote(p)));
            }
            if let Some(owner) = &node.owner {
                out.push_str(&format!(" owner={}", quote(owner)));
            }
            if let Some(i) = node.index {
                out.push_str(&format!(" index={}", quote(&i.to_string())));
            }
            if !node.groups.is_empty() {
                let mut groups = node.groups.clone();
                groups.sort();
                let groups: Vec<String> = groups.iter().map(|g| quote(g)).collect();
                out.push_str(&format!(" groups=[{}]", groups.join(", ")));
            }
            for (k, v) in &node.extra {
                out.push_str(&format!(" {k}={}", quote_extra(v)));
            }
            if let Some(placeholder) = &node.instance_placeholder {
                out.push_str(&format!(
                    " instance_placeholder={}",
                    format_value(placeholder)
                ));
            }
            if let Some(inst) = &node.instance {
                out.push_str(&format!(" instance={}", format_value(inst)));
            }
            out.push_str("]\n");
            for (k, v) in &node.properties {
                out.push_str(&format!("{} = {}\n", property_name(k), format_value(v)));
            }
            out.push('\n');
        }

        if !self.resource_properties.is_empty() {
            out.push_str("[resource]\n");
            for (k, v) in &self.resource_properties {
                out.push_str(&format!("{} = {}\n", property_name(k), format_value(v)));
            }
            out.push('\n');
        }

        for c in &self.connections {
            out.push_str(&format!(
                "[connection signal={} from={} to={} method={}",
                quote(&c.signal),
                quote(&c.from),
                quote(&c.to),
                quote(&c.method)
            ));
            if let Some(flags) = c.flags {
                if flags != 1 {
                    out.push_str(&format!(" flags={flags}"));
                }
            }
            for (k, v) in &c.extra {
                out.push_str(&format!(" {k}={}", quote_extra(v)));
            }
            if let Some(unbinds) = c.unbinds {
                if unbinds > 0 {
                    out.push_str(&format!(" unbinds={unbinds}"));
                }
            }
            if let Some(binds) = &c.binds {
                let text = format_value(binds);
                if text != "[]" {
                    out.push_str(&format!(" binds= {text}"));
                }
            }
            out.push_str("]\n");
        }

        if !self.editable.is_empty() {
            out.push('\n');
            for e in &self.editable {
                out.push_str(&format!("[editable path={}]\n", quote(e)));
            }
        }

        out
    }

    /// Resolves an `ExtResource` id to its path.
    pub fn ext_resource_path(&self, id: &str) -> Option<&str> {
        self.ext_resources
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.path.as_str())
    }

    pub fn sub_resource(&self, id: &str) -> Option<&SubResource> {
        self.sub_resources.iter().find(|r| r.id == id)
    }

    pub fn node(&self, name: &str) -> Option<&NodeDef> {
        self.nodes.iter().find(|n| n.name == name)
    }
}

fn quote(value: &str) -> String {
    format!(
        "\"{}\"",
        crate::string::GString::from_utf8(value).c_escape()
    )
}

/// Text files quote names with punctuation and spaces but leave structural
/// values (arrays, dictionaries, constructors, numbers) untouched.
fn quote_extra(value: &str) -> String {
    let structural = value.starts_with('[')
        || value.starts_with('{')
        || value.starts_with('(')
        || matches!(value, "true" | "false" | "null")
        || value.parse::<f64>().is_ok();
    if structural {
        value.to_string()
    } else {
        quote(value)
    }
}

fn property_name(name: &str) -> String {
    let needs_quotes = name
        .chars()
        .any(|c| matches!(c, '=' | '"' | ';' | '[' | ']') || !(33..=126).contains(&(c as u32)));
    if needs_quotes {
        quote(name)
    } else {
        name.to_string()
    }
}

enum Section {
    Header(Header),
    Node(NodeDef),
    SubResource(SubResource),
    ExtResource(ExtResource),
    Resource,
    Connection(Connection),
    Editable(String),
}

fn finish_section(doc: &mut TextDocument, current: &mut Option<Section>) {
    match current.take() {
        Some(Section::Header(h)) => doc.header = h,
        Some(Section::Node(n)) => doc.nodes.push(n),
        Some(Section::SubResource(s)) => doc.sub_resources.push(s),
        Some(Section::ExtResource(e)) => doc.ext_resources.push(e),
        Some(Section::Resource) => {}
        Some(Section::Connection(c)) => doc.connections.push(c),
        Some(Section::Editable(path)) => doc.editable.push(path),
        None => {}
    }
}

fn split_assignment(line: &str) -> Option<(&str, &str)> {
    let eq = line.find('=')?;
    Some((line[..eq].trim(), line[eq + 1..].trim()))
}

fn parse_section(line: &str) -> std::result::Result<Section, String> {
    if !line.ends_with(']') {
        return Err("Section does not end with ']'".to_string());
    }
    let inner = &line[1..line.len() - 1];
    let (tag, rest) = match inner.find(char::is_whitespace) {
        Some(pos) => (&inner[..pos], inner[pos..].trim()),
        None => (inner, ""),
    };
    let attrs = parse_attributes(rest);

    match tag {
        "gd_scene" | "gd_resource" => Ok(Section::Header(Header {
            tag: tag.to_string(),
            load_steps: attrs
                .get("load_steps")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            // `format` was added in 4.0; files without it predate the current
            // writer, so treat them as the current format like upstream does.
            format: attrs
                .get("format")
                .and_then(|v| v.parse().ok())
                .unwrap_or(4),
            uid: attrs.get("uid").cloned(),
            resource_type: attrs.get("type").cloned(),
            script_class: attrs.get("script_class").cloned(),
            extra: attrs
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "load_steps" | "format" | "uid" | "type" | "script_class"
                    )
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        })),
        "ext_resource" => Ok(Section::ExtResource(ExtResource {
            type_name: attrs
                .get("type")
                .cloned()
                .ok_or("ext_resource is missing type")?,
            path: attrs
                .get("path")
                .cloned()
                .ok_or("ext_resource is missing path")?,
            uid: attrs.get("uid").cloned(),
            id: attrs
                .get("id")
                .cloned()
                .ok_or("ext_resource is missing id")?,
        })),
        "sub_resource" => Ok(Section::SubResource(SubResource {
            type_name: attrs
                .get("type")
                .cloned()
                .ok_or("sub_resource is missing type")?,
            id: attrs
                .get("id")
                .cloned()
                .ok_or("sub_resource is missing id")?,
            properties: Vec::new(),
        })),
        "node" => Ok(Section::Node(NodeDef {
            name: attrs.get("name").cloned().ok_or("node is missing name")?,
            type_name: attrs.get("type").cloned(),
            parent: attrs.get("parent").cloned(),
            owner: attrs.get("owner").cloned(),
            instance: attrs.get("instance").and_then(|v| parse_value(v).ok()),
            instance_placeholder: attrs
                .get("instance_placeholder")
                .and_then(|v| parse_value(v).ok()),
            groups: attrs
                .get("groups")
                .map(|g| parse_group_list(g))
                .unwrap_or_default(),
            index: attrs.get("index").and_then(|v| v.parse().ok()),
            properties: Vec::new(),
            extra: attrs
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "name"
                            | "type"
                            | "parent"
                            | "owner"
                            | "instance"
                            | "instance_placeholder"
                            | "groups"
                            | "index"
                    )
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        })),
        "resource" => Ok(Section::Resource),
        "connection" => Ok(Section::Connection(Connection {
            signal: attrs
                .get("signal")
                .cloned()
                .ok_or("connection is missing signal")?,
            from: attrs
                .get("from")
                .cloned()
                .ok_or("connection is missing from")?,
            to: attrs.get("to").cloned().ok_or("connection is missing to")?,
            method: attrs
                .get("method")
                .cloned()
                .ok_or("connection is missing method")?,
            flags: attrs.get("flags").and_then(|v| v.parse().ok()),
            binds: attrs.get("binds").and_then(|v| parse_value(v).ok()),
            unbinds: attrs.get("unbinds").and_then(|v| v.parse().ok()),
            extra: attrs
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "signal" | "from" | "to" | "method" | "flags" | "binds" | "unbinds"
                    )
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        })),
        "editable" => Ok(Section::Editable(
            attrs
                .get("path")
                .cloned()
                .ok_or("editable is missing path")?,
        )),
        other => Err(format!("Unknown section '{other}'")),
    }
}

/// Parses `key="value" key2=value` attributes. Values may contain spaces when
/// quoted, and parenthesized/bracketed values are kept together.
fn parse_attributes(input: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < chars.len() && chars[i] != '=' {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let key: String = chars[key_start..i]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        i += 1; // '='
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut depth = 0i32;
        let value_start = i;
        let mut in_string = false;
        while i < chars.len() {
            let c = chars[i];
            if in_string {
                if c == '"' && chars.get(i.wrapping_sub(1)) != Some(&'\\') {
                    in_string = false;
                }
            } else {
                match c {
                    '"' => in_string = true,
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    c if c.is_whitespace() && depth == 0 => break,
                    _ => {}
                }
            }
            i += 1;
        }
        let raw: String = chars[value_start..i].iter().collect();
        let value = raw.trim();
        let value = if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
            crate::string::GString::from_utf8(&value[1..value.len() - 1])
                .c_unescape()
                .to_string()
        } else {
            value.to_string()
        };
        map.insert(key, value);
    }
    map
}

fn parse_group_list(text: &str) -> Vec<String> {
    let Ok(value) = parse_value(text) else {
        return Vec::new();
    };
    let TextValue::Array(values) = value else {
        return Vec::new();
    };
    values
        .into_iter()
        .filter_map(|value| match value {
            TextValue::Variant(Variant::String(name)) => Some(name.to_string()),
            TextValue::Variant(Variant::StringName(name)) => Some(name.to_string()),
            _ => None,
        })
        .collect()
}

fn decode_property_name(name: &str) -> String {
    if name.starts_with('"') && name.ends_with('"') && name.len() >= 2 {
        crate::string::GString::from_utf8(&name[1..name.len() - 1])
            .c_unescape()
            .to_string()
    } else {
        name.to_string()
    }
}

/// Parses only the header line of a scene/resource file (used by the editor's
/// dependency scan without loading the full document).
pub fn read_header(path: &str) -> Result<Header> {
    let text = FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let first = text
        .lines()
        .find(|l| l.trim_start().starts_with('['))
        .ok_or(Error::FileUnrecognized)?;
    let inner = first.trim().trim_start_matches('[').trim_end_matches(']');
    let (tag, rest) = match inner.find(char::is_whitespace) {
        Some(pos) => (&inner[..pos], inner[pos..].trim()),
        None => (inner, ""),
    };
    if tag != "gd_scene" && tag != "gd_resource" {
        return Err(Error::FileUnrecognized);
    }
    let attrs = parse_attributes(rest);
    Ok(Header {
        tag: tag.to_string(),
        load_steps: attrs
            .get("load_steps")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        format: attrs
            .get("format")
            .and_then(|v| v.parse().ok())
            .unwrap_or(4),
        uid: attrs.get("uid").cloned(),
        resource_type: attrs.get("type").cloned(),
        script_class: attrs.get("script_class").cloned(),
        extra: attrs
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    k.as_str(),
                    "load_steps" | "format" | "uid" | "type" | "script_class"
                )
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Vector2, Vector3};
    use crate::string::GString;
    use crate::variant::Variant;

    const SCENE: &str = r#"[gd_scene load_steps=4 format=3 uid="uid://c4n4ub6itg400"]

[ext_resource type="Script" path="res://player.gd" id="1_abc"]

[sub_resource type="CircleShape2D" id="CircleShape2D_1"]
radius = 12.0

[sub_resource type="RectangleShape2D" id="RectangleShape2D_2"]
size = Vector2(16, 32)

[node name="Player" type="CharacterBody2D" groups=["actors", "player"]]
position = Vector2(10, 20)
script = ExtResource("1_abc")

[node name="Collision" type="CollisionShape2D" parent="."]
shape = SubResource("CircleShape2D_1")
metadata/_edit_lock_ = true

[connection signal="body_entered" from="." to="." method="_on_body_entered"]
"#;

    #[test]
    fn parses_scene_structure() {
        let doc = TextDocument::parse(SCENE).unwrap();
        assert_eq!(doc.header.tag, "gd_scene");
        assert_eq!(doc.header.load_steps, 4);
        assert_eq!(doc.header.format, 3);
        assert_eq!(doc.header.uid.as_deref(), Some("uid://c4n4ub6itg400"));
        assert_eq!(doc.ext_resources.len(), 1);
        assert_eq!(doc.ext_resources[0].type_name, "Script");
        assert_eq!(doc.ext_resources[0].path, "res://player.gd");
        assert_eq!(doc.ext_resources[0].id, "1_abc");
        assert_eq!(doc.sub_resources.len(), 2);
        assert_eq!(doc.sub_resources[1].properties[0].0, "size");
        assert_eq!(
            doc.sub_resources[1].properties[0].1,
            TextValue::Variant(Variant::Vector2(Vector2::new(16.0, 32.0)))
        );

        assert_eq!(doc.nodes.len(), 2);
        let player = doc.node("Player").unwrap();
        assert_eq!(player.type_name.as_deref(), Some("CharacterBody2D"));
        assert_eq!(player.groups, vec!["actors", "player"]);
        assert_eq!(
            player.properties[0],
            (
                "position".to_string(),
                TextValue::Variant(Variant::Vector2(Vector2::new(10.0, 20.0)))
            )
        );
        assert_eq!(
            player.properties[1],
            (
                "script".to_string(),
                TextValue::ExtResource("1_abc".to_string())
            )
        );

        let collision = doc.node("Collision").unwrap();
        assert_eq!(collision.parent.as_deref(), Some("."));
        assert_eq!(
            collision.properties[0],
            (
                "shape".to_string(),
                TextValue::SubResource("CircleShape2D_1".to_string())
            )
        );
        assert_eq!(collision.properties[1].0, "metadata/_edit_lock_");

        assert_eq!(doc.connections.len(), 1);
        assert_eq!(doc.connections[0].signal, "body_entered");
        assert_eq!(doc.connections[0].method, "_on_body_entered");
    }

    #[test]
    fn serializes_back_to_equivalent_text() {
        let doc = TextDocument::parse(SCENE).unwrap();
        let text = doc.serialize();
        let reparsed = TextDocument::parse(&text).unwrap();
        assert_eq!(doc, reparsed);
        assert!(text.contains("[gd_scene format=3 uid=\"uid://c4n4ub6itg400\"]"));
        assert!(text.contains("position = Vector2(10.0, 20.0)"));
        assert!(text.contains("groups=[\"actors\", \"player\"]"));
    }

    #[test]
    fn canonical_output_omits_load_steps_and_is_idempotent() {
        let text = r#"[gd_scene load_steps=4 format=3]

[ext_resource type="Script" path="res://player.gd" id="1_a"]

[node name="Player" type="Node2D"]
position = Vector2(1, 2)
"#;
        let doc = TextDocument::parse(text).unwrap();
        let once = doc.serialize();
        assert!(!once.contains("load_steps"));
        assert!(once.contains("[gd_scene format=3]"));
        let reparsed = TextDocument::parse(&once).unwrap();
        assert_eq!(reparsed, doc);
        assert_eq!(reparsed.serialize(), once);
    }

    #[test]
    fn typed_containers_and_quoted_names_roundtrip() {
        let text = r#"[gd_resource type="Resource" format=4]

[resource]
"name with space" = "value"
items = Array[String](["a", "b"])
lookup = Dictionary[String, Array[int]]({"k": Array[int]([1, 2])})
"#;
        let doc = TextDocument::parse(text).unwrap();
        assert_eq!(doc.resource_properties[0].0, "name with space");
        let items = &doc.resource_properties[1].1;
        assert!(matches!(items, TextValue::TypedArray { type_name, .. } if type_name == "String"));
        let lookup = &doc.resource_properties[2].1;
        assert!(matches!(
            lookup,
            TextValue::TypedDictionary { key_type, value_type, .. }
                if key_type == "String" && value_type == "Array[int]"
        ));
        let serialized = doc.serialize();
        assert!(serialized.contains("\"name with space\" = \"value\""));
        assert!(serialized.contains("Array[String]([\"a\", \"b\"])"));
        assert_eq!(TextDocument::parse(&serialized).unwrap(), doc);
    }

    #[test]
    fn connections_and_editable_sections_roundtrip() {
        let text = r#"[gd_scene format=3]

[node name="Root" type="Node"]

[connection signal="pressed" from="Root" to="Root" method="on_pressed" flags=3 unbinds=2 binds= [1, "two"] from_uid_path="uid://abc"]

[editable path="SubScene"]
"#;
        let doc = TextDocument::parse(text).unwrap();
        let connection = &doc.connections[0];
        assert_eq!(connection.flags, Some(3));
        assert_eq!(connection.unbinds, Some(2));
        assert_eq!(connection.extra.len(), 1);
        assert_eq!(doc.editable, vec!["SubScene"]);
        let serialized = doc.serialize();
        assert!(serialized.contains("binds= [1, \"two\"]"));
        assert_eq!(TextDocument::parse(&serialized).unwrap(), doc);
    }

    #[test]
    fn instance_and_index_attributes() {
        let text = r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_e"]

[node name="Enemy" parent="." instance=ExtResource("1_e")]
position = Vector3(0, 1, 2)
"#;
        let doc = TextDocument::parse(text).unwrap();
        let node = doc.node("Enemy").unwrap();
        assert_eq!(
            node.instance,
            Some(TextValue::ExtResource("1_e".to_string()))
        );
        assert_eq!(
            node.properties[0].1,
            TextValue::Variant(Variant::Vector3(Vector3::new(0.0, 1.0, 2.0)))
        );
    }

    #[test]
    fn resource_file_roundtrip() {
        let text = r#"[gd_resource type="Resource" load_steps=2 format=3]

[ext_resource type="Script" path="res://item.gd" id="1_s"]

[resource]
script = ExtResource("1_s")
display_name = "Sword"
damage = 5
"#;
        let doc = TextDocument::parse(text).unwrap();
        assert_eq!(doc.header.tag, "gd_resource");
        assert_eq!(doc.header.resource_type.as_deref(), Some("Resource"));
        assert_eq!(doc.resource_properties.len(), 3);
        assert_eq!(
            doc.resource_properties[2],
            ("damage".to_string(), TextValue::Variant(Variant::Int(5)))
        );
        let reparsed = TextDocument::parse(&doc.serialize()).unwrap();
        assert_eq!(doc, reparsed);
    }

    #[test]
    fn load_and_save_through_file_access() {
        let _guard = crate::io::test_serial();
        let dir = std::env::temp_dir().join(format!("bodot-tscn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::io::fs::set_project_dir(&dir);
        let mut f = crate::io::fs::FileAccess::open("res://scene.tscn", crate::io::fs::Mode::Write)
            .unwrap();
        f.store_string(SCENE);
        f.close();

        let doc = TextDocument::load("res://scene.tscn").unwrap();
        doc.save("res://copy.tscn").unwrap();
        let copy = TextDocument::load("res://copy.tscn").unwrap();
        assert_eq!(doc, copy);
        assert_eq!(read_header("res://scene.tscn").unwrap().format, 3);
        assert_eq!(doc.ext_resource_path("1_abc"), Some("res://player.gd"));
        let _ = GString::from_utf8("");
    }
}
