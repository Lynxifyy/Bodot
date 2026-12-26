//! `ConfigFile`, mirroring `core/io/config_file.*` (`key=value` sections).

use super::fs::{FileAccess, Mode};
use super::variant_text::{format_value, parse_value, TextValue};
use crate::error::{Error, Result};
use crate::variant::Variant;
use std::collections::HashMap;

#[derive(Default)]
pub struct ConfigFile {
    /// Section name -> ordered (key, value) pairs. `None` is the global scope.
    sections: HashMap<Option<String>, Vec<(String, Variant)>>,
    order: Vec<Option<String>>,
}

impl ConfigFile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(path: &str) -> Result<Self> {
        let text = FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut config = ConfigFile::new();
        let mut section: Option<String> = None;
        let mut lines = text.lines();
        while let Some(raw) = lines.next() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = Some(line[1..line.len() - 1].to_string());
                config.ensure_section(section.clone());
                continue;
            }
            let Some(eq) = line.find('=') else {
                return Err(Error::ParseError);
            };
            let key = line[..eq].trim().to_string();
            let mut value_text = line[eq + 1..].trim().to_string();
            // Dictionary and array values may span several lines.
            while !balanced(&value_text) {
                match lines.next() {
                    Some(next) => {
                        value_text.push('\n');
                        value_text.push_str(next);
                    }
                    None => return Err(Error::ParseError),
                }
            }
            let value = match parse_value(&value_text).map_err(|_| Error::ParseError)? {
                TextValue::ExtResource(_) | TextValue::SubResource(_) | TextValue::Resource(_) => {
                    return Err(Error::ParseError);
                }
                value => value.as_variant(),
            };
            config.set_value(section.clone(), &key, value);
        }
        Ok(config)
    }

    fn ensure_section(&mut self, section: Option<String>) {
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.sections.entry(section.clone())
        {
            self.order.push(section);
            entry.insert(Vec::new());
        }
    }

    pub fn set_value(&mut self, section: Option<String>, key: &str, value: Variant) {
        self.ensure_section(section.clone());
        let list = self.sections.get_mut(&section).unwrap();
        if let Some(entry) = list.iter_mut().find(|(k, _)| k == key) {
            entry.1 = value;
        } else {
            list.push((key.to_string(), value));
        }
    }

    pub fn get_value(&self, section: Option<&str>, key: &str) -> Option<Variant> {
        let section = section.map(|s| s.to_string());
        self.sections
            .get(&section)?
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.sections.contains_key(&Some(section.to_string()))
    }

    pub fn has_section_key(&self, section: &str, key: &str) -> bool {
        self.sections
            .get(&Some(section.to_string()))
            .map(|list| list.iter().any(|(k, _)| k == key))
            .unwrap_or(false)
    }

    pub fn get_sections(&self) -> Vec<String> {
        self.order.iter().filter_map(|s| s.clone()).collect()
    }

    pub fn get_section_keys(&self, section: &str) -> Vec<String> {
        self.sections
            .get(&Some(section.to_string()))
            .map(|list| list.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default()
    }

    pub fn erase_section(&mut self, section: &str) {
        self.sections.remove(&Some(section.to_string()));
        self.order.retain(|s| s.as_deref() != Some(section));
    }

    pub fn erase_section_key(&mut self, section: &str, key: &str) {
        if let Some(list) = self.sections.get_mut(&Some(section.to_string())) {
            list.retain(|(k, _)| k != key);
        }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for section in &self.order {
            if let Some(name) = section {
                out.push_str(&format!("[{name}]\n"));
            }
            if let Some(list) = self.sections.get(section) {
                for (key, value) in list {
                    out.push_str(&format!(
                        "{key}={}\n",
                        format_value(&TextValue::Variant(value.clone()))
                    ));
                }
            }
            if section.is_some() {
                out.push('\n');
            }
        }
        out
    }

    pub fn save(&self, path: &str) -> Result<()> {
        let mut f = FileAccess::open(path, Mode::Write)?;
        f.store_string(&self.serialize());
        f.close();
        Ok(())
    }
}

/// True when all brackets are closed and no string is left open.
fn balanced(text: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0 && !in_string
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector2;
    use crate::string::GString;

    const CONFIG: &str = r#"; engine config
config_version=5

[application]

config/name="Bodot Demo"
run/main_scene="res://main.tscn"
config/features=PackedStringArray("4.8", "Forward Plus")

[display]

window/size/viewport_width=1920
window/size/scale=Vector2(1, 1)

[input]

jump={
"deadzone": 0.5,
"events": []
}
"#;

    #[test]
    fn parses_sections_and_typed_values() {
        let config = ConfigFile::parse(CONFIG).unwrap();
        assert_eq!(
            config.get_sections(),
            vec!["application", "display", "input"]
        );
        assert_eq!(
            config.get_value(Some("application"), "config/name"),
            Some(Variant::String(GString::from_utf8("Bodot Demo")))
        );
        assert_eq!(
            config.get_value(Some("display"), "window/size/viewport_width"),
            Some(Variant::Int(1920))
        );
        assert_eq!(
            config.get_value(Some("display"), "window/size/scale"),
            Some(Variant::Vector2(Vector2::new(1.0, 1.0)))
        );
        assert!(config.has_section("input"));
        assert!(config.has_section_key("input", "jump"));
        assert_eq!(config.get_section_keys("application").len(), 3);
    }

    #[test]
    fn roundtrip_preserves_values() {
        let config = ConfigFile::parse(CONFIG).unwrap();
        let text = config.serialize();
        let again = ConfigFile::parse(&text).unwrap();
        for section in config.get_sections() {
            assert_eq!(
                config.get_section_keys(&section),
                again.get_section_keys(&section)
            );
            for key in config.get_section_keys(&section) {
                assert_eq!(
                    config.get_value(Some(&section), &key),
                    again.get_value(Some(&section), &key),
                    "{section}/{key}"
                );
            }
        }
    }

    #[test]
    fn mutation_operations() {
        let mut config = ConfigFile::parse(CONFIG).unwrap();
        config.set_value(
            Some("display".to_string()),
            "window/size/viewport_width",
            Variant::Int(1280),
        );
        assert_eq!(
            config.get_value(Some("display"), "window/size/viewport_width"),
            Some(Variant::Int(1280))
        );
        config.erase_section_key("display", "window/size/scale");
        assert!(!config.has_section_key("display", "window/size/scale"));
        config.erase_section("input");
        assert!(!config.has_section("input"));
    }
}
