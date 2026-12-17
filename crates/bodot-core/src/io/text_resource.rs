//! `.tscn` / `.tres` text resource parsing and writing, mirroring
//! `scene/resources/resource_format_text.cpp`.
//!
//! The parser keeps the file's structure (sections, attribute order and
//! property order) so a load/save cycle produces the same file Godot would.

use super::variant_text::{format_value, parse_value, TextValue};
use crate::error::{Error, Result};
use crate::io::fs::FileAccess;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    /// `gd_scene` or `gd_resource`.
    pub tag: String,
    pub load_steps: i64,
    pub format: i64,
    pub uid: Option<String>,
    pub resource_type: Option<String>,
    /// Remaining attributes in file order.
    pub extra: Vec<(String, String)>,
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
    pub instance: Option<TextValue>,
    pub groups: Vec<String>,
    pub index: Option<i64>,
    pub properties: Vec<(String, TextValue)>,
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
                let parsed = parse_value(value).map_err(|_| Error::ParseError)?;
                match current.as_mut() {
                    Some(Section::Header(_)) => return Err(Error::ParseError),
                    Some(Section::Node(node)) => node.properties.push((key.to_string(), parsed)),
                    Some(Section::SubResource(sub)) => sub.properties.push((key.to_string(), parsed)),
                    Some(Section::Resource) => doc.resource_properties.push((key.to_string(), parsed)),
                    Some(Section::ExtResource(_)) | Some(Section::Connection(_)) | None => {
                        return Err(Error::ParseError);
                    }
                }
            }
        }
        finish_section(&mut doc, &mut current);
        if doc.header.tag.is_empty() {
            return Err(Error::FileUnrecognized);
        }
        Ok(doc)
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push('[');
        out.push_str(&self.header.tag);
        // Upstream writes `type` first, then `load_steps`, `format` and `uid`.
        if let Some(t) = &self.header.resource_type {
            out.push_str(&format!(" type=\"{t}\""));
        }
        if self.header.load_steps > 0 {
            out.push_str(&format!(" load_steps={}", self.header.load_steps));
        }
        if self.header.format > 0 {
            out.push_str(&format!(" format={}", self.header.format));
        }
        if let Some(uid) = &self.header.uid {
            out.push_str(&format!(" uid=\"{uid}\""));
        }
        for (k, v) in &self.header.extra {
            out.push_str(&format!(" {k}={v}"));
        }
        out.push_str("]\n");

        for ext in &self.ext_resources {
            out.push_str(&format!(
                "\n[ext_resource type=\"{}\" path=\"{}\"",
                ext.type_name, ext.path
            ));
            if let Some(uid) = &ext.uid {
                out.push_str(&format!(" uid=\"{uid}\""));
            }
            out.push_str(&format!(" id=\"{}\"]\n", ext.id));
        }

        for sub in &self.sub_resources {
            out.push_str(&format!("\n[sub_resource type=\"{}\" id=\"{}\"]\n", sub.type_name, sub.id));
            for (k, v) in &sub.properties {
                out.push_str(&format!("{k} = {}\n", format_value(v)));
            }
        }

        for node in &self.nodes {
            out.push_str("\n[node");
            out.push_str(&format!(" name=\"{}\"", node.name));
            if let Some(t) = &node.type_name {
                out.push_str(&format!(" type=\"{t}\""));
            }
            if let Some(p) = &node.parent {
                out.push_str(&format!(" parent=\"{p}\""));
            }
            if let Some(i) = node.index {
                out.push_str(&format!(" index=\"{i}\""));
            }
            if let Some(inst) = &node.instance {
                out.push_str(&format!(" instance={}", format_value(inst)));
            }
            if !node.groups.is_empty() {
                let groups: Vec<String> = node.groups.iter().map(|g| format!("\"{g}\"")).collect();
                out.push_str(&format!(" groups=[{}]", groups.join(", ")));
            }
            out.push_str("]\n");
            for (k, v) in &node.properties {
                out.push_str(&format!("{k} = {}\n", format_value(v)));
            }
        }

        if !self.resource_properties.is_empty() {
            out.push_str("\n[resource]\n");
            for (k, v) in &self.resource_properties {
                out.push_str(&format!("{k} = {}\n", format_value(v)));
            }
        }

        for c in &self.connections {
            out.push_str(&format!(
                "\n[connection signal=\"{}\" from=\"{}\" to=\"{}\" method=\"{}\"",
                c.signal, c.from, c.to, c.method
            ));
            if let Some(flags) = c.flags {
                out.push_str(&format!(" flags={flags}"));
            }
            if let Some(binds) = &c.binds {
                out.push_str(&format!(" binds={}", format_value(binds)));
            }
            if let Some(unbinds) = c.unbinds {
                out.push_str(&format!(" unbinds={unbinds}"));
            }
            out.push_str("]\n");
        }

        for e in &self.editable {
            out.push_str(&format!("\n[editable path=\"{e}\"]\n"));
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

enum Section {
    Header(Header),
    Node(NodeDef),
    SubResource(SubResource),
    ExtResource(ExtResource),
    Resource,
    Connection(Connection),
}

fn finish_section(doc: &mut TextDocument, current: &mut Option<Section>) {
    match current.take() {
        Some(Section::Header(h)) => doc.header = h,
        Some(Section::Node(n)) => doc.nodes.push(n),
        Some(Section::SubResource(s)) => doc.sub_resources.push(s),
        Some(Section::ExtResource(e)) => doc.ext_resources.push(e),
        Some(Section::Resource) => {}
        Some(Section::Connection(c)) => doc.connections.push(c),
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
            load_steps: attrs.get("load_steps").and_then(|v| v.parse().ok()).unwrap_or(0),
            format: attrs.get("format").and_then(|v| v.parse().ok()).unwrap_or(0),
            uid: attrs.get("uid").cloned(),
            resource_type: attrs.get("type").cloned(),
            extra: attrs
                .iter()
                .filter(|(k, _)| !matches!(k.as_str(), "load_steps" | "format" | "uid" | "type"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        })),
        "ext_resource" => Ok(Section::ExtResource(ExtResource {
            type_name: attrs.get("type").cloned().unwrap_or_default(),
            path: attrs.get("path").cloned().unwrap_or_default(),
            uid: attrs.get("uid").cloned(),
            id: attrs.get("id").cloned().unwrap_or_default(),
        })),
        "sub_resource" => Ok(Section::SubResource(SubResource {
            type_name: attrs.get("type").cloned().unwrap_or_default(),
            id: attrs.get("id").cloned().unwrap_or_default(),
            properties: Vec::new(),
        })),
        "node" => Ok(Section::Node(NodeDef {
            name: attrs.get("name").cloned().unwrap_or_default(),
            type_name: attrs.get("type").cloned(),
            parent: attrs.get("parent").cloned(),
            instance: attrs
                .get("instance")
                .and_then(|v| parse_value(v).ok()),
            groups: attrs
                .get("groups")
                .map(|g| parse_group_list(g))
                .unwrap_or_default(),
            index: attrs.get("index").and_then(|v| v.parse().ok()),
            properties: Vec::new(),
        })),
        "resource" => Ok(Section::Resource),
        "connection" => Ok(Section::Connection(Connection {
            signal: attrs.get("signal").cloned().unwrap_or_default(),
            from: attrs.get("from").cloned().unwrap_or_default(),
            to: attrs.get("to").cloned().unwrap_or_default(),
            method: attrs.get("method").cloned().unwrap_or_default(),
            flags: attrs.get("flags").and_then(|v| v.parse().ok()),
            binds: attrs.get("binds").and_then(|v| parse_value(v).ok()),
            unbinds: attrs.get("unbinds").and_then(|v| v.parse().ok()),
        })),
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
        let key: String = chars[key_start..i].iter().collect::<String>().trim().to_string();
        i += 1; // '='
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
            value[1..value.len() - 1].to_string()
        } else {
            value.to_string()
        };
        map.insert(key, value);
    }
    map
}

fn parse_group_list(text: &str) -> Vec<String> {
    let inner = text.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|g| g.trim().trim_matches('"').to_string())
        .filter(|g| !g.is_empty())
        .collect()
}

/// Parses only the header line of a scene/resource file (used by the editor's
/// dependency scan without loading the full document).
pub fn read_header(path: &str) -> Result<Header> {
    let text = FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
    let first = text.lines().find(|l| l.trim_start().starts_with('[')).ok_or(Error::FileUnrecognized)?;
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
        load_steps: attrs.get("load_steps").and_then(|v| v.parse().ok()).unwrap_or(0),
        format: attrs.get("format").and_then(|v| v.parse().ok()).unwrap_or(0),
        uid: attrs.get("uid").cloned(),
        resource_type: attrs.get("type").cloned(),
        extra: attrs
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "load_steps" | "format" | "uid" | "type"))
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
            ("position".to_string(), TextValue::Variant(Variant::Vector2(Vector2::new(10.0, 20.0))))
        );
        assert_eq!(
            player.properties[1],
            ("script".to_string(), TextValue::ExtResource("1_abc".to_string()))
        );

        let collision = doc.node("Collision").unwrap();
        assert_eq!(collision.parent.as_deref(), Some("."));
        assert_eq!(
            collision.properties[0],
            ("shape".to_string(), TextValue::SubResource("CircleShape2D_1".to_string()))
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
        assert!(text.contains("[gd_scene load_steps=4 format=3 uid=\"uid://c4n4ub6itg400\"]"));
        assert!(text.contains("position = Vector2(10.0, 20.0)"));
        assert!(text.contains("groups=[\"actors\", \"player\"]"));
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
        assert_eq!(node.instance, Some(TextValue::ExtResource("1_e".to_string())));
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
        let mut f = crate::io::fs::FileAccess::open("res://scene.tscn", crate::io::fs::Mode::Write).unwrap();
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
