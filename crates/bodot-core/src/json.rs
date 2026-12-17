//! JSON parsing and serialization, mirroring `core/variant/json.cpp`.
//!
//! `JSON.parse_string` returns `Nil` on malformed input, exactly like the
//! `JSON` singleton, while [`parse`] returns the error message.

use crate::string::GString;
use crate::variant::{Array, Dictionary, Variant};

/// Parses a JSON document. Integers stay integers; numbers with a fraction or
/// exponent become floats.
pub fn parse(text: &str) -> Result<Variant, String> {
    let mut p = Parser {
        chars: text.chars().collect(),
        pos: 0,
    };
    p.skip_ws();
    let value = p.value(0)?;
    p.skip_ws();
    if p.pos != p.chars.len() {
        return Err(format!("Expected end of data at position {}", p.pos));
    }
    Ok(value)
}

/// `JSON.parse_string`: `Nil` when the document is invalid.
pub fn parse_string(text: &str) -> Variant {
    parse(text).unwrap_or(Variant::Nil)
}

/// `JSON.stringify(data, indent, sort_keys, full_precision)`.
pub fn stringify(value: &Variant, indent: &str, sort_keys: bool, full_precision: bool) -> String {
    let mut out = String::new();
    write_value(value, &mut out, indent, 0, sort_keys, full_precision);
    out
}

fn write_value(
    value: &Variant,
    out: &mut String,
    indent: &str,
    depth: usize,
    sort_keys: bool,
    full_precision: bool,
) {
    match value {
        Variant::Nil => out.push_str("null"),
        Variant::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Variant::Int(i) => out.push_str(&i.to_string()),
        Variant::Float(f) => {
            if f.is_finite() {
                if *f == f.trunc() && f.abs() < 1e15 {
                    out.push_str(&format!("{f:.1}"));
                } else if full_precision {
                    out.push_str(&format!("{f:.17}"));
                } else {
                    out.push_str(&format!("{f}"));
                }
            } else {
                out.push_str("null");
            }
        }
        Variant::String(s) => write_string(s.as_str(), out),
        Variant::StringName(s) => write_string(s.as_str(), out),
        Variant::NodePath(p) => write_string(&p.to_string(), out),
        Variant::Array(a) => {
            let values = a.to_vec();
            if values.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, v) in values.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, indent, depth + 1);
                write_value(v, out, indent, depth + 1, sort_keys, full_precision);
            }
            newline(out, indent, depth);
            out.push(']');
        }
        Variant::Dictionary(d) => {
            let mut entries = d.entries();
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            if sort_keys {
                entries.sort_by(|(a, _), (b, _)| {
                    key_text(a).cmp(&key_text(b))
                });
            }
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, indent, depth + 1);
                write_string(&key_text(k), out);
                out.push(':');
                if !indent.is_empty() {
                    out.push(' ');
                }
                write_value(v, out, indent, depth + 1, sort_keys, full_precision);
            }
            newline(out, indent, depth);
            out.push('}');
        }
        other => write_string(&other.stringify(false), out),
    }
}

fn key_text(key: &Variant) -> String {
    match key {
        Variant::String(s) => s.to_string(),
        Variant::StringName(s) => s.to_string(),
        other => other.stringify(false),
    }
}

fn newline(out: &mut String, indent: &str, depth: usize) {
    if indent.is_empty() {
        return;
    }
    out.push('\n');
    for _ in 0..depth {
        out.push_str(indent);
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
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
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        self.skip_ws();
        match self.next() {
            Some(got) if got == c => Ok(()),
            Some(got) => Err(format!("Expected '{c}', got '{got}' at {}", self.pos)),
            None => Err(format!("Expected '{c}', got end of data")),
        }
    }

    fn value(&mut self, depth: usize) -> Result<Variant, String> {
        if depth > 512 {
            return Err("Maximum recursion depth exceeded".to_string());
        }
        self.skip_ws();
        match self.peek() {
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some('"') => Ok(Variant::String(GString::from_utf8(&self.string()?))),
            Some('t') => self.literal("true", Variant::Bool(true)),
            Some('f') => self.literal("false", Variant::Bool(false)),
            Some('n') => self.literal("null", Variant::Nil),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(format!("Unexpected character '{c}' at {}", self.pos)),
            None => Err("Unexpected end of data".to_string()),
        }
    }

    fn literal(&mut self, text: &str, value: Variant) -> Result<Variant, String> {
        for expected in text.chars() {
            if self.next() != Some(expected) {
                return Err(format!("Invalid literal at {}", self.pos));
            }
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<Variant, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(i) = text.parse::<i64>() {
                return Ok(Variant::Int(i));
            }
        }
        text.parse::<f64>()
            .map(Variant::Float)
            .map_err(|_| format!("Invalid number '{text}'"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.next() {
                Some('"') => return Ok(out),
                Some('\\') => match self.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{8}'),
                    Some('f') => out.push('\u{c}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let mut hex = String::new();
                        for _ in 0..4 {
                            hex.push(self.next().ok_or("Truncated \\u escape")?);
                        }
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| "Invalid \\u escape".to_string())?;
                        // Combine UTF-16 surrogate pairs.
                        if (0xD800..0xDC00).contains(&code) {
                            if self.next() != Some('\\') || self.next() != Some('u') {
                                return Err("Unpaired surrogate".to_string());
                            }
                            let mut low = String::new();
                            for _ in 0..4 {
                                low.push(self.next().ok_or("Truncated surrogate")?);
                            }
                            let low = u32::from_str_radix(&low, 16)
                                .map_err(|_| "Invalid surrogate".to_string())?;
                            let combined =
                                0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00));
                            out.push(char::from_u32(combined).unwrap_or('\u{FFFD}'));
                        } else {
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                    }
                    Some(other) => return Err(format!("Invalid escape '\\{other}'")),
                    None => return Err("Unterminated escape".to_string()),
                },
                Some(c) => out.push(c),
                None => return Err("Unterminated string".to_string()),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Variant, String> {
        self.expect('[')?;
        let array = Array::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Variant::Array(array));
        }
        loop {
            array.push_back(self.value(depth + 1)?);
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some(']') => break,
                Some(c) => return Err(format!("Expected ',' or ']', got '{c}'")),
                None => return Err("Unterminated array".to_string()),
            }
        }
        Ok(Variant::Array(array))
    }

    fn object(&mut self, depth: usize) -> Result<Variant, String> {
        self.expect('{')?;
        let dict = Dictionary::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Variant::Dictionary(dict));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.expect(':')?;
            let value = self.value(depth + 1)?;
            dict.insert(Variant::String(GString::from_utf8(&key)), value);
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some('}') => break,
                Some(c) => return Err(format!("Expected ',' or '}}', got '{c}'")),
                None => return Err("Unterminated object".to_string()),
            }
        }
        Ok(Variant::Dictionary(dict))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalars() {
        assert_eq!(parse("null").unwrap(), Variant::Nil);
        assert_eq!(parse("true").unwrap(), Variant::Bool(true));
        assert_eq!(parse("false").unwrap(), Variant::Bool(false));
        assert_eq!(parse("42").unwrap(), Variant::Int(42));
        assert_eq!(parse("-7").unwrap(), Variant::Int(-7));
        assert_eq!(parse("1.5").unwrap(), Variant::Float(1.5));
        assert_eq!(parse("1e3").unwrap(), Variant::Float(1000.0));
        assert_eq!(
            parse("\"hi\"").unwrap(),
            Variant::String(GString::from_utf8("hi"))
        );
    }

    #[test]
    fn parses_nested_structures() {
        let value = parse(r#"{"name": "Bodot", "items": [1, 2.5, true, null], "nested": {"a": []}}"#).unwrap();
        let Variant::Dictionary(dict) = value else {
            panic!("expected dictionary");
        };
        assert_eq!(
            dict.get(&Variant::String(GString::from_utf8("name"))),
            Some(Variant::String(GString::from_utf8("Bodot")))
        );
        let Variant::Array(items) = dict.get(&Variant::String(GString::from_utf8("items"))).unwrap() else {
            panic!("expected array");
        };
        assert_eq!(items.size(), 4);
        assert_eq!(items.get(0), Some(Variant::Int(1)));
        assert_eq!(items.get(1), Some(Variant::Float(2.5)));
        assert_eq!(items.get(3), Some(Variant::Nil));
    }

    #[test]
    fn escapes_and_unicode() {
        let value = parse(r#""a\"b\\c\nd\u0041\u00e9""#).unwrap();
        assert_eq!(
            value,
            Variant::String(GString::from_utf8("a\"b\\c\ndAé"))
        );
        let emoji = parse(r#""\ud83d\ude00""#).unwrap();
        assert_eq!(emoji, Variant::String(GString::from_utf8("😀")));
    }

    #[test]
    fn rejects_invalid_documents() {
        assert!(parse("{").is_err());
        assert!(parse("[1, 2").is_err());
        assert!(parse("{\"a\" 1}").is_err());
        assert!(parse("truex").is_err());
        assert!(parse("").is_err());
        assert_eq!(parse_string("nope"), Variant::Nil);
    }

    #[test]
    fn stringify_roundtrip() {
        let value = parse(r#"{"b": 2, "a": [1, 2.5, true, null]}"#).unwrap();
        let compact = stringify(&value, "", true, false);
        assert_eq!(compact, r#"{"a":[1,2.5,true,null],"b":2}"#);
        let reparsed = parse(&compact).unwrap();
        assert_eq!(reparsed, value);

        let pretty = stringify(&value, "  ", true, false);
        assert!(pretty.contains("\n  \"a\": ["));
        assert_eq!(parse(&pretty).unwrap(), value);
    }

    #[test]
    fn float_formatting() {
        assert_eq!(stringify(&Variant::Float(1.0), "", false, false), "1.0");
        assert_eq!(stringify(&Variant::Float(0.25), "", false, false), "0.25");
        assert_eq!(stringify(&Variant::Float(f64::NAN), "", false, false), "null");
        assert_eq!(stringify(&Variant::Int(3), "", false, false), "3");
    }

    #[test]
    fn string_escaping() {
        let value = Variant::String(GString::from_utf8("line\n\"quoted\"\\"));
        assert_eq!(stringify(&value, "", false, false), "\"line\\n\\\"quoted\\\"\\\\\"");
    }
}
