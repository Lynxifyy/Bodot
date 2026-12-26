//! `GString` (Godot's `String`), mirroring `core/string/ustring.*`.
//!
//! Godot indexes strings by Unicode code point, not by byte; every index in
//! this API is a code point index, and `length()` returns code point count.

use crate::crypto;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Add, AddAssign};

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct GString(String);

impl GString {
    pub fn new() -> Self {
        Self(String::new())
    }

    pub fn from_utf8(s: &str) -> Self {
        Self(s.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn length(&self) -> usize {
        self.0.chars().count()
    }

    fn chars(&self) -> Vec<char> {
        self.0.chars().collect()
    }

    fn from_chars(chars: Vec<char>) -> Self {
        Self(chars.into_iter().collect())
    }

    pub fn substr(&self, from: i64, len: i64) -> Self {
        let chars = self.chars();
        let n = chars.len() as i64;
        let len = if len == -1 { n - from } else { len };
        if n == 0 || from < 0 || from >= n || len <= 0 {
            return Self::new();
        }
        let end = (from + len).min(n);
        Self::from_chars(chars[from as usize..end as usize].to_vec())
    }

    pub fn left(&self, len: i64) -> Self {
        let len = if len < 0 {
            self.length() as i64 + len
        } else {
            len
        };
        if len <= 0 {
            return Self::new();
        }
        self.substr(0, len)
    }

    pub fn right(&self, len: i64) -> Self {
        let n = self.length() as i64;
        let len = if len < 0 { n + len } else { len };
        if len <= 0 {
            return Self::new();
        }
        self.substr((n - len).max(0), len)
    }

    pub fn find(&self, what: &str, from: i64) -> i64 {
        self.search(what, from, false, false)
    }

    pub fn findn(&self, what: &str, from: i64) -> i64 {
        self.search(what, from, true, false)
    }

    pub fn rfind(&self, what: &str, from: i64) -> i64 {
        self.search(what, from, false, true)
    }

    pub fn rfindn(&self, what: &str, from: i64) -> i64 {
        self.search(what, from, true, true)
    }

    /// Shared `find`/`rfind` implementation. A negative `from` counts from the
    /// end (`len - needle_len + from + 1`), matching `String::find`.
    fn search(&self, what: &str, from: i64, nocase: bool, reverse: bool) -> i64 {
        if what.is_empty() {
            return -1;
        }
        let hay = if nocase {
            self.0.to_lowercase()
        } else {
            self.0.clone()
        };
        let needle = if nocase {
            what.to_lowercase()
        } else {
            what.to_string()
        };
        let hay_len = hay.chars().count() as i64;
        let needle_len = needle.chars().count() as i64;
        let from = if from < 0 {
            hay_len - needle_len + from + 1
        } else {
            from
        };
        if from < 0 || from > hay_len - needle_len {
            return -1;
        }
        let start = char_to_byte(&hay, from);
        let found = if reverse {
            let limit = char_to_byte(&hay, (from + needle_len).min(hay_len));
            hay[..limit].rfind(&needle)
        } else {
            hay[start..].find(&needle).map(|i| start + i)
        };
        match found {
            Some(byte) => hay[..byte].chars().count() as i64,
            None => -1,
        }
    }

    pub fn contains(&self, what: &str) -> bool {
        self.find(what, 0) >= 0
    }

    pub fn containsn(&self, what: &str) -> bool {
        self.findn(what, 0) >= 0
    }

    pub fn begins_with(&self, what: &str) -> bool {
        self.0.starts_with(what)
    }

    pub fn ends_with(&self, what: &str) -> bool {
        self.0.ends_with(what)
    }

    pub fn count(&self, what: &str, from: i64, to: i64) -> i64 {
        self.count_impl(what, from, to, false)
    }

    pub fn countn(&self, what: &str, from: i64, to: i64) -> i64 {
        self.count_impl(what, from, to, true)
    }

    fn count_impl(&self, what: &str, from: i64, to: i64, nocase: bool) -> i64 {
        if what.is_empty() || from < 0 || to < 0 {
            return 0;
        }
        let len = self.length() as i64;
        let needle_len = what.chars().count() as i64;
        if len < needle_len {
            return 0;
        }
        let to = if to == 0 { len } else { to };
        if from >= to {
            return 0;
        }
        let region = if from == 0 && to == len {
            self.clone()
        } else {
            self.substr(from, to - from)
        };
        let mut count = 0;
        let mut pos = 0;
        loop {
            let found = if nocase {
                region.findn(what, pos)
            } else {
                region.find(what, pos)
            };
            if found < 0 {
                break;
            }
            count += 1;
            pos = found + needle_len;
        }
        count
    }

    pub fn replace(&self, what: &str, to: &str) -> Self {
        Self(self.0.replace(what, to))
    }

    pub fn replacen(&self, what: &str, to: &str) -> Self {
        if what.is_empty() {
            return self.clone();
        }
        let mut out = String::new();
        let mut rest = self.0.as_str();
        while let Some(pos) = rest.to_lowercase().find(&what.to_lowercase()) {
            out.push_str(&rest[..pos]);
            out.push_str(to);
            rest = &rest[pos + what.len()..];
        }
        out.push_str(rest);
        Self(out)
    }

    /// Replace the first occurrence of `what`, as `String::replace_first`.
    pub fn replace_first(&self, what: &str, to: &str) -> Self {
        match self.0.find(what) {
            Some(pos) => Self(format!(
                "{}{}{}",
                &self.0[..pos],
                to,
                &self.0[pos + what.len()..]
            )),
            None => self.clone(),
        }
    }

    /// `String::format`. Placeholders are `{_}` by default; `_` is replaced by
    /// the array index or dictionary key. Only `Array`, `Dictionary` and
    /// `Object` values are supported, matching upstream.
    pub fn format(&self, values: &crate::variant::Variant, placeholder: &str) -> Self {
        use crate::variant::Variant;

        let mut out = self.clone();
        match values {
            Variant::Array(items) => {
                for (index, value) in items.to_vec().iter().enumerate() {
                    if let Variant::Array(pair) = value {
                        if pair.size() == 2 {
                            let key = pair.get(0).unwrap_or(Variant::Nil).as_string();
                            let val = pair.get(1).unwrap_or(Variant::Nil).as_string();
                            out =
                                out.replace(&placeholder.replace("_", key.as_str()), val.as_str());
                        }
                        continue;
                    }
                    let val = value.as_string();
                    if placeholder.contains('_') {
                        out = out
                            .replace(&placeholder.replace("_", &index.to_string()), val.as_str());
                    } else {
                        out = out.replace_first(placeholder, val.as_str());
                    }
                }
            }
            Variant::Dictionary(dictionary) => {
                for key in dictionary.keys() {
                    if let Some(value) = dictionary.get(&key) {
                        let key = key.as_string();
                        out = out.replace(
                            &placeholder.replace("_", key.as_str()),
                            value.as_string().as_str(),
                        );
                    }
                }
            }
            Variant::Object(id) => {
                let handle = crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(*id));
                if let Some(handle) = handle {
                    let object = handle.lock().unwrap_or_else(|error| error.into_inner());
                    for property in object.get_property_list() {
                        let name = property.name.to_string();
                        let token = placeholder.replace("_", &name);
                        if out.find(&token, 0) >= 0 {
                            out = out.replace(&token, object.get(&name).as_string().as_str());
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }

    pub fn replace_char(&self, what: char, to: char) -> Self {
        Self(self.0.replace(what, &to.to_string()))
    }

    pub fn remove_char(&self, what: char) -> Self {
        Self(self.0.chars().filter(|c| *c != what).collect())
    }

    pub fn remove_chars(&self, chars: &str) -> Self {
        Self(self.0.chars().filter(|c| !chars.contains(*c)).collect())
    }

    /// `String::replace_chars`: every character in `keys` becomes `with`.
    pub fn replace_chars(&self, keys: &str, with: char) -> Self {
        if with == '\0' {
            return self.clone();
        }
        let keys: Vec<char> = keys.chars().collect();
        match keys.len() {
            0 => self.clone(),
            1 => self.replace_char(keys[0], with),
            _ => Self(
                self.0
                    .chars()
                    .map(|c| if keys.contains(&c) { with } else { c })
                    .collect(),
            ),
        }
    }

    pub fn insert(&self, pos: i64, what: &str) -> Self {
        if what.is_empty() || pos < 0 {
            return self.clone();
        }
        let pos = pos.min(self.length() as i64) as usize;
        let chars = self.chars();
        let mut out: String = chars[..pos].iter().collect();
        out.push_str(what);
        out.extend(&chars[pos..]);
        Self(out)
    }

    pub fn erase(&self, from: i64, chars: i64) -> Self {
        if from < 0 || chars < 0 {
            return Self::new();
        }
        let n = self.length() as i64;
        if from >= n {
            return self.clone();
        }
        let count = chars.min(n - from);
        Self(format!(
            "{}{}",
            &self.left(from).0,
            &self.substr(from + count, -1).0
        ))
    }

    pub fn repeat(&self, count: i64) -> Self {
        Self(self.0.repeat(count.max(0) as usize))
    }

    pub fn reverse(&self) -> Self {
        Self(self.0.chars().rev().collect())
    }

    pub fn strip_edges(&self, left: bool, right: bool) -> Self {
        let chars = self.chars();
        let mut beg = 0;
        let mut end = chars.len();
        if left {
            while beg < end && (chars[beg] as u32) <= 32 {
                beg += 1;
            }
        }
        if right {
            while end > beg && (chars[end - 1] as u32) <= 32 {
                end -= 1;
            }
        }
        Self::from_chars(chars[beg..end].to_vec())
    }

    /// `String::strip_escapes`: remove control characters below U+0020.
    pub fn strip_escapes(&self) -> Self {
        Self(self.0.chars().filter(|c| (*c as u32) >= 32).collect())
    }

    pub fn lstrip(&self, chars: &str) -> Self {
        Self(self.0.trim_start_matches(|c| chars.contains(c)).to_string())
    }

    pub fn rstrip(&self, chars: &str) -> Self {
        Self(self.0.trim_end_matches(|c| chars.contains(c)).to_string())
    }

    pub fn split(&self, delimiter: &str, allow_empty: bool) -> Vec<GString> {
        self.split_max(delimiter, allow_empty, 0)
    }

    /// `String::split`, including `maxsplit`: 0 or less means "no limit".
    pub fn split_max(&self, delimiter: &str, allow_empty: bool, maxsplit: i64) -> Vec<GString> {
        let mut out = Vec::new();
        if self.is_empty() {
            if allow_empty {
                out.push(Self::new());
            }
            return out;
        }
        let len = self.length() as i64;
        let mut from = 0;
        loop {
            let mut end = if delimiter.is_empty() {
                from + 1
            } else {
                let found = self.find(delimiter, from);
                if found < 0 {
                    len
                } else {
                    found
                }
            };
            if end > len {
                end = len;
            }
            if allow_empty || end > from {
                if maxsplit > 0 && out.len() as i64 == maxsplit {
                    out.push(self.substr(from, len - from));
                    break;
                }
                out.push(self.substr(from, end - from));
            }
            if end == len {
                break;
            }
            from = end + delimiter.chars().count() as i64;
        }
        out
    }

    pub fn rsplit(&self, delimiter: &str, allow_empty: bool) -> Vec<GString> {
        self.rsplit_max(delimiter, allow_empty, 0)
    }

    /// `String::rsplit`: like `split`, but `maxsplit` limits the splits taken
    /// from the right and the rest of the string stays in the first slice.
    pub fn rsplit_max(&self, delimiter: &str, allow_empty: bool, maxsplit: i64) -> Vec<GString> {
        let mut out = Vec::new();
        let delimiter_len = delimiter.chars().count() as i64;
        let mut remaining = self.length() as i64;
        loop {
            if remaining < delimiter_len || (maxsplit > 0 && out.len() as i64 == maxsplit) {
                if allow_empty || remaining > 0 {
                    out.push(self.substr(0, remaining));
                }
                break;
            }
            let left_edge = if delimiter.is_empty() {
                if remaining == 1 {
                    -1
                } else {
                    remaining - 1
                }
            } else {
                self.rfind(delimiter, remaining - delimiter_len)
            };
            if left_edge < 0 {
                out.push(self.substr(0, remaining));
                break;
            }
            let start = left_edge + delimiter_len;
            if allow_empty || start < remaining {
                out.push(self.substr(start, remaining - start));
            }
            remaining = left_edge;
        }
        out.reverse();
        out
    }

    pub fn split_floats(&self, delimiter: &str, allow_empty: bool) -> Vec<f64> {
        if self.is_empty() {
            return Vec::new();
        }
        self.split(delimiter, allow_empty)
            .iter()
            .map(|s| s.to_float())
            .collect()
    }

    pub fn get_slice(&self, delimiter: &str, slice: i64) -> Self {
        if self.is_empty() || delimiter.is_empty() || slice < 0 {
            return Self::new();
        }
        let parts = self.split(delimiter, true);
        if parts.len() == 1 {
            return self.clone();
        }
        parts.get(slice as usize).cloned().unwrap_or_default()
    }

    pub fn get_slicec(&self, delimiter: char, slice: i64) -> Self {
        if self.is_empty() || slice < 0 {
            return Self::new();
        }
        let parts: Vec<GString> = self
            .0
            .split(delimiter)
            .map(|s| Self(s.to_string()))
            .collect();
        parts.get(slice as usize).cloned().unwrap_or_default()
    }

    pub fn get_slice_count(&self, delimiter: &str) -> i64 {
        if self.is_empty() || delimiter.is_empty() {
            return 0;
        }
        self.0.split(delimiter).count() as i64
    }

    pub fn join(&self, parts: &[GString]) -> Self {
        let joined: Vec<&str> = parts.iter().map(|p| p.as_str()).collect();
        Self(joined.join(self.as_str()))
    }

    pub fn to_upper(&self) -> Self {
        Self(self.0.to_uppercase())
    }

    pub fn to_lower(&self) -> Self {
        Self(self.0.to_lowercase())
    }

    pub fn capitalize(&self) -> Self {
        let mut chars = self.chars();
        if chars.is_empty() {
            return self.clone();
        }
        let first = chars.remove(0).to_uppercase().to_string();
        let rest: String = chars.into_iter().flat_map(|c| c.to_lowercase()).collect();
        Self(first + &rest)
    }

    fn words(&self) -> Vec<String> {
        self.0
            .split(['_', ' ', '-'])
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect()
    }

    pub fn to_camel_case(&self) -> Self {
        let words = self.words();
        let mut out = String::new();
        for (i, w) in words.iter().enumerate() {
            if i == 0 {
                out.push_str(w);
            } else {
                out.push_str(&capitalize_word(w));
            }
        }
        Self(out)
    }

    pub fn to_pascal_case(&self) -> Self {
        Self(self.words().iter().map(|w| capitalize_word(w)).collect())
    }

    pub fn to_snake_case(&self) -> Self {
        Self(words_to_delimited(&self.0, '_'))
    }

    pub fn to_kebab_case(&self) -> Self {
        Self(words_to_delimited(&self.0, '-'))
    }

    pub fn is_valid_int(&self) -> bool {
        let s = self.0.trim();
        let s = s.strip_prefix('-').unwrap_or(s);
        !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
    }

    pub fn is_valid_float(&self) -> bool {
        self.0.trim().parse::<f64>().is_ok()
    }

    pub fn is_valid_hex_number(&self, with_prefix: bool) -> bool {
        let mut s = self.0.trim();
        if let Some(stripped) = s.strip_prefix('-') {
            s = stripped;
        }
        if with_prefix {
            if let Some(stripped) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                s = stripped;
            } else {
                return false;
            }
        }
        !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
    }

    pub fn is_valid_html_color(&self) -> bool {
        crate::math::Color::html_is_valid(self.as_str())
    }

    pub fn is_valid_identifier(&self) -> bool {
        let mut chars = self.0.chars();
        match chars.next() {
            Some(c) if c == '_' || c.is_alphabetic() => {}
            _ => return false,
        }
        chars.all(|c| c == '_' || c.is_alphanumeric())
    }

    pub fn is_valid_ascii_identifier(&self) -> bool {
        let mut chars = self.0.chars();
        match chars.next() {
            Some(c) if c == '_' || c.is_ascii_alphabetic() => {}
            _ => return false,
        }
        chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
    }

    pub fn is_valid_unicode_identifier(&self) -> bool {
        self.is_valid_identifier()
    }

    pub fn is_valid_filename(&self) -> bool {
        if self.is_empty() || self.as_str() == "." || self.as_str() == ".." {
            return false;
        }
        if self.ends_with(" ") || self.ends_with(".") {
            return false;
        }
        !self.0.chars().any(|c| {
            matches!(
                c,
                ':' | '/' | '\\' | '?' | '*' | '"' | '|' | '%' | '<' | '>'
            )
        })
    }

    pub fn is_valid_ip_address(&self) -> bool {
        self.0.parse::<std::net::IpAddr>().is_ok()
    }

    pub fn to_int(&self) -> i64 {
        let s = self.0.trim();
        let (neg, digits) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let mut value: i64 = 0;
        let mut any = false;
        for c in digits.chars() {
            if let Some(d) = c.to_digit(10) {
                value = value.saturating_mul(10).saturating_add(d as i64);
                any = true;
            } else {
                break;
            }
        }
        if !any {
            return 0;
        }
        if neg {
            -value
        } else {
            value
        }
    }

    pub fn to_float(&self) -> f64 {
        let s = self.0.trim();
        // Godot accepts a leading dot and rejects trailing garbage.
        let candidate: String = s
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
            .collect();
        candidate.parse::<f64>().unwrap_or(0.0)
    }

    pub fn hex_to_int(&self) -> i64 {
        let s = self.0.trim();
        let (neg, s) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let s = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        let v = i64::from_str_radix(s, 16).unwrap_or(0);
        if neg {
            -v
        } else {
            v
        }
    }

    pub fn hex_decode(&self) -> Result<Vec<u8>, String> {
        let chars = self.chars();
        if chars.len() % 2 != 0 {
            return Err("Hexadecimal string of uneven length.".into());
        }
        let mut out = Vec::with_capacity(chars.len() / 2);
        for pair in chars.chunks(2) {
            let hi = hex_digit(pair[0])
                .ok_or_else(|| format!("Invalid hexadecimal character '{}'.", pair[0]))?;
            let lo = hex_digit(pair[1])
                .ok_or_else(|| format!("Invalid hexadecimal character '{}'.", pair[1]))?;
            out.push(hi * 16 + lo);
        }
        Ok(out)
    }

    pub fn bin_to_int(&self) -> i64 {
        let s = self.0.trim();
        let (neg, s) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let s = s
            .strip_prefix("0b")
            .or_else(|| s.strip_prefix("0B"))
            .unwrap_or(s);
        let v = i64::from_str_radix(s, 2).unwrap_or(0);
        if neg {
            -v
        } else {
            v
        }
    }

    pub fn uri_encode(&self) -> Self {
        let mut out = String::new();
        for byte in self.0.bytes() {
            let c = byte as char;
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '~') {
                out.push(c);
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        Self(out)
    }

    pub fn uri_decode(&self) -> Self {
        let bytes = self.0.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(v) = u8::from_str_radix(&self.0[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        Self(String::from_utf8_lossy(&out).into_owned())
    }

    pub fn uri_file_decode(&self) -> Self {
        self.replace_char('+', ' ').uri_decode()
    }

    pub fn xml_escape(&self, escape_quotes: bool) -> Self {
        let mut s = self
            .0
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        if escape_quotes {
            s = s.replace('"', "&quot;").replace('\'', "&apos;");
        }
        Self(s)
    }

    pub fn xml_unescape(&self) -> Self {
        Self(
            self.0
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&"),
        )
    }

    pub fn c_escape(&self) -> Self {
        let mut out = String::new();
        for c in self.0.chars() {
            match c {
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '\u{7}' => out.push_str("\\a"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                '\u{b}' => out.push_str("\\v"),
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
                c => out.push(c),
            }
        }
        Self(out)
    }

    pub fn c_unescape(&self) -> Self {
        let mut out = String::new();
        let mut chars = self.0.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('a') => out.push('\u{7}'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('v') => out.push('\u{b}'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(v) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(v) {
                            out.push(ch);
                        }
                    }
                }
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        }
        Self(out)
    }

    pub fn json_escape(&self) -> Self {
        let mut out = String::new();
        for c in self.0.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        Self(out)
    }

    pub fn simplify_path(&self) -> Self {
        let original = self.clone();
        let mut s = self.0.clone();
        let mut drive = String::new();

        if let Some(p) = s.find("://") {
            if p > 0 && s[..p].bytes().all(|b| b.is_ascii_alphanumeric()) {
                drive = s[..p + 3].to_string();
                s = s[p + 3..].to_string();
            }
        }
        if drive.is_empty() {
            if s.starts_with("//") || s.starts_with("\\\\") {
                drive = s[..2].to_string();
                s = s[2..].to_string();
            } else if s.starts_with('/') || s.starts_with('\\') {
                drive = s[..1].to_string();
                s = s[1..].to_string();
            } else if let Some(p) = s.find(":/").or_else(|| s.find(":\\")) {
                drive = s[..p + 2].to_string();
                s = s[p + 2..].to_string();
            }
        }

        s = s.replace('\\', "/");
        while s.contains("//") {
            s = s.replace("//", "/");
        }

        let mut dirs: Vec<String> = s
            .split('/')
            .filter(|d| !d.is_empty())
            .map(|d| d.to_string())
            .collect();
        let absolute_path = original.is_absolute_path() && !original.begins_with("res://");

        let mut i = 0;
        while i < dirs.len() {
            if dirs[i] == "." {
                dirs.remove(i);
            } else if dirs[i] == ".." {
                if i != 0 && dirs[i - 1] != ".." {
                    dirs.remove(i);
                    dirs.remove(i - 1);
                    i = i.saturating_sub(2);
                } else if absolute_path && i == 0 {
                    dirs.remove(i);
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }

        Self(format!("{}{}", drive, dirs.join("/")))
    }

    pub fn path_join(&self, file: &str) -> Self {
        if file.starts_with('/') {
            return Self(file.to_string());
        }
        if self.is_empty() {
            return Self(file.to_string());
        }
        if self.ends_with("/") {
            return Self(format!("{}{}", self.0, file));
        }
        Self(format!("{}/{}", self.0, file))
    }

    pub fn get_base_dir(&self) -> Self {
        let chars = self.chars();
        if chars.is_empty() {
            return Self(".".to_string());
        }
        if chars.len() == 1 && chars[0] == '/' {
            return Self("/".to_string());
        }
        let pos = self.rfind("/", -1);
        if pos < 0 {
            return Self(".".to_string());
        }
        let dir = self.substr(0, pos);
        if dir.is_empty() {
            Self("/".to_string())
        } else {
            dir
        }
    }

    pub fn get_file(&self) -> Self {
        let pos = self.rfind("/", -1);
        self.substr(pos + 1, -1)
    }

    pub fn get_basename(&self) -> Self {
        let file = self.get_file();
        let pos = file.rfind(".", -1);
        if pos < 0 {
            return self.clone();
        }
        let dir_len = self.length() as i64 - file.length() as i64;
        self.substr(0, dir_len + pos)
    }

    pub fn get_extension(&self) -> Self {
        let file = self.get_file();
        let pos = file.rfind(".", -1);
        if pos < 0 {
            return Self::new();
        }
        file.substr(pos + 1, -1)
    }

    pub fn is_absolute_path(&self) -> bool {
        self.begins_with("/")
            || self.begins_with("res://")
            || self.begins_with("user://")
            || (self.length() >= 3 && self.as_str().as_bytes().get(1) == Some(&b':'))
    }

    pub fn is_relative_path(&self) -> bool {
        !self.is_absolute_path()
    }

    pub fn trim_prefix(&self, prefix: &str) -> Self {
        match self.0.strip_prefix(prefix) {
            Some(rest) => Self(rest.to_string()),
            None => self.clone(),
        }
    }

    pub fn trim_suffix(&self, suffix: &str) -> Self {
        match self.0.strip_suffix(suffix) {
            Some(rest) => Self(rest.to_string()),
            None => self.clone(),
        }
    }

    pub fn validate_filename(&self) -> Self {
        Self(
            self.0
                .chars()
                .map(|c| {
                    if matches!(
                        c,
                        ':' | '/' | '\\' | '?' | '*' | '"' | '|' | '%' | '<' | '>'
                    ) {
                        '_'
                    } else {
                        c
                    }
                })
                .collect(),
        )
    }

    pub fn validate_node_name(&self) -> Self {
        Self(
            self.0
                .chars()
                .map(|c| {
                    if matches!(c, '.' | ':' | '@' | '/' | '\\' | '%') {
                        '_'
                    } else {
                        c
                    }
                })
                .collect(),
        )
    }

    pub fn indent(&self, prefix: &str) -> Self {
        let lines: Vec<String> = self.0.split('\n').map(|l| format!("{prefix}{l}")).collect();
        Self(lines.join("\n"))
    }

    pub fn dedent(&self) -> Self {
        let lines: Vec<&str> = self.0.split('\n').collect();
        let mut min_indent = usize::MAX;
        for line in &lines {
            if line.trim().is_empty() {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            min_indent = min_indent.min(indent);
        }
        if min_indent == usize::MAX {
            return self.clone();
        }
        let out: Vec<String> = lines
            .iter()
            .map(|l| {
                if l.len() >= min_indent {
                    l[min_indent..].to_string()
                } else {
                    l.trim_start().to_string()
                }
            })
            .collect();
        Self(out.join("\n"))
    }

    pub fn pad_zeros(&self, digits: i64) -> Self {
        let mut s = self.0.clone();
        if let Some(dot) = s.find('.') {
            let decimals = s.len() - dot - 1;
            for _ in decimals..digits.max(0) as usize {
                s.push('0');
            }
        }
        Self(s)
    }

    pub fn pad_decimals(&self, digits: i64) -> Self {
        let digits = digits.max(0) as usize;
        let mut s = self.0.clone();
        let dot = match s.find('.') {
            Some(dot) => {
                if digits == 0 {
                    return Self(s[..dot].to_string());
                }
                dot
            }
            None => {
                if digits == 0 {
                    return Self(s);
                }
                s.push('.');
                s.len() - 1
            }
        };
        let decimals = s.len() - dot - 1;
        if decimals > digits {
            s.truncate(dot + digits + 1);
        } else {
            for _ in decimals..digits {
                s.push('0');
            }
        }
        Self(s)
    }

    pub fn lpad(&self, min_length: i64, character: char) -> Self {
        let mut s = self.0.clone();
        while (s.chars().count() as i64) < min_length {
            s.insert(0, character);
        }
        Self(s)
    }

    pub fn rpad(&self, min_length: i64, character: char) -> Self {
        let mut s = self.0.clone();
        while (s.chars().count() as i64) < min_length {
            s.push(character);
        }
        Self(s)
    }

    pub fn num(value: f64, decimals: i64) -> Self {
        if value.is_nan() {
            return Self("nan".to_string());
        }
        if value.is_infinite() {
            return Self(if value < 0.0 { "-inf" } else { "inf" }.to_string());
        }
        let dec = if decimals < 0 { 5 } else { decimals.min(16) } as usize;
        let s = format!("{value:.dec$}");
        let s = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        };
        Self(if s == "-0" { "0".to_string() } else { s })
    }

    pub fn num_real(value: f64, trailing: bool) -> Self {
        let s = format!("{value}");
        if trailing {
            Self(s)
        } else if s.contains('.') {
            Self(s.trim_end_matches('0').trim_end_matches('.').to_string())
        } else {
            Self(s)
        }
    }

    pub fn num_scientific(value: f64) -> Self {
        let s = format!("{value:e}");
        // Godot prints exponents with an explicit sign ("1e+10").
        if let Some(pos) = s.find('e') {
            let (mantissa, exp) = s.split_at(pos);
            let exp = &exp[1..];
            if exp.starts_with('-') {
                Self(format!("{mantissa}e{exp}"))
            } else {
                Self(format!("{mantissa}e+{exp}"))
            }
        } else {
            Self(s)
        }
    }

    pub fn num_int64(value: i64, base: u32, capitalize_hex: bool) -> Self {
        let digits = match base {
            2 => format!("{value:b}"),
            8 => format!("{value:o}"),
            16 => {
                if capitalize_hex {
                    format!("{value:X}")
                } else {
                    format!("{value:x}")
                }
            }
            _ => format!("{value}"),
        };
        Self(digits)
    }

    pub fn num_uint64(value: u64, base: u32, capitalize_hex: bool) -> Self {
        let digits = match base {
            2 => format!("{value:b}"),
            8 => format!("{value:o}"),
            16 => {
                if capitalize_hex {
                    format!("{value:X}")
                } else {
                    format!("{value:x}")
                }
            }
            _ => format!("{value}"),
        };
        Self(digits)
    }

    /// `String::humanize_size`: 1024-based size with two decimals below 100,
    /// one below 1024, and none above.
    pub fn humanize_size(size: u64) -> Self {
        let mut magnitude = 0;
        let mut divisor = 1u64;
        while size > divisor.saturating_mul(1024) && magnitude < 6 {
            divisor *= 1024;
            magnitude += 1;
        }
        if magnitude == 0 {
            return Self(format!("{size} B"));
        }
        let suffix = match magnitude {
            1 => "KiB",
            2 => "MiB",
            3 => "GiB",
            4 => "TiB",
            5 => "PiB",
            _ => "EiB",
        };
        let digits = humanize_digits(size / divisor);
        let value = Self::num(size as f64 / divisor as f64, -1).pad_decimals(digits);
        Self(format!("{} {}", value.as_str(), suffix))
    }

    pub fn chr(code: i64) -> Self {
        match char::from_u32(code as u32) {
            Some(c) => Self(c.to_string()),
            None => Self::new(),
        }
    }

    pub fn unicode_at(&self, at: i64) -> i64 {
        self.chars()
            .get(at.max(0) as usize)
            .map(|c| *c as i64)
            .unwrap_or(0)
    }

    pub fn hash(&self) -> u32 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.0.hash(&mut hasher);
        hasher.finish() as u32
    }

    pub fn md5_text(&self) -> Self {
        Self(crypto::md5_hex(self.0.as_bytes()))
    }

    pub fn md5_buffer(&self) -> Vec<u8> {
        crypto::md5(self.0.as_bytes()).to_vec()
    }

    pub fn sha1_text(&self) -> Self {
        Self(crypto::sha1_hex(self.0.as_bytes()))
    }

    pub fn sha1_buffer(&self) -> Vec<u8> {
        crypto::sha1(self.0.as_bytes()).to_vec()
    }

    pub fn sha256_text(&self) -> Self {
        Self(crypto::sha256_hex(self.0.as_bytes()))
    }

    pub fn sha256_buffer(&self) -> Vec<u8> {
        crypto::sha256(self.0.as_bytes()).to_vec()
    }

    pub fn to_ascii_buffer(&self) -> Vec<u8> {
        self.0
            .chars()
            .map(|c| if (c as u32) < 128 { c as u8 } else { b'?' })
            .collect()
    }

    pub fn to_utf8_buffer(&self) -> Vec<u8> {
        self.0.as_bytes().to_vec()
    }

    pub fn to_utf16_buffer(&self) -> Vec<u16> {
        self.0.encode_utf16().collect()
    }

    pub fn to_utf32_buffer(&self) -> Vec<u32> {
        self.0.chars().map(|c| c as u32).collect()
    }

    pub fn to_wchar_buffer(&self) -> Vec<u32> {
        self.to_utf32_buffer()
    }

    pub fn to_multibyte_char_buffer(&self) -> Vec<u8> {
        self.to_utf8_buffer()
    }

    pub fn is_subsequence_of(&self, text: &str) -> bool {
        self.is_subsequence_impl(text, false)
    }

    pub fn is_subsequence_ofn(&self, text: &str) -> bool {
        self.is_subsequence_impl(text, true)
    }

    fn is_subsequence_impl(&self, text: &str, nocase: bool) -> bool {
        let hay: Vec<char> = if nocase {
            text.chars().flat_map(|c| c.to_lowercase()).collect()
        } else {
            text.chars().collect()
        };
        let needle: Vec<char> = if nocase {
            self.0.chars().flat_map(|c| c.to_lowercase()).collect()
        } else {
            self.0.chars().collect()
        };
        let mut it = hay.into_iter();
        needle.iter().all(|n| it.any(|h| h == *n))
    }

    pub fn match_pattern(&self, pattern: &str) -> bool {
        glob_match(&self.0, pattern, false)
    }

    pub fn matchn(&self, pattern: &str) -> bool {
        glob_match(&self.0, pattern, true)
    }

    pub fn nocasecmp_to(&self, other: &str) -> i64 {
        ordering_to_i64(self.0.to_lowercase().cmp(&other.to_lowercase()))
    }

    pub fn casecmp_to(&self, other: &str) -> i64 {
        ordering_to_i64(self.0.cmp(&other.to_string()))
    }

    pub fn filecasecmp_to(&self, other: &str) -> i64 {
        let a = self.0.replace('\\', "/").to_lowercase();
        let b = other.replace('\\', "/").to_lowercase();
        ordering_to_i64(a.cmp(&b))
    }

    pub fn filenocasecmp_to(&self, other: &str) -> i64 {
        self.filecasecmp_to(other)
    }

    pub fn naturalnocasecmp_to(&self, other: &str) -> i64 {
        natural_cmp(&self.0.to_lowercase(), &other.to_lowercase())
    }

    pub fn naturalcasecmp_to(&self, other: &str) -> i64 {
        natural_cmp(&self.0, other)
    }

    pub fn bigrams(&self) -> Vec<GString> {
        let chars = self.chars();
        if chars.len() < 2 {
            return Vec::new();
        }
        chars.windows(2).map(|w| Self(w.iter().collect())).collect()
    }

    pub fn similarity(&self, other: &str) -> f32 {
        if self.as_str() == other {
            return 1.0;
        }
        if self.length() < 2 || other.chars().count() < 2 {
            return 0.0;
        }
        let mut a = self.bigrams();
        let b = GString::from_utf8(other).bigrams();
        let mut intersection = 0usize;
        for bigram in &b {
            if let Some(pos) = a.iter().position(|x| x == bigram) {
                a.remove(pos);
                intersection += 1;
            }
        }
        (2.0 * intersection as f32) / (self.bigrams().len() + b.len()) as f32
    }
}

fn ordering_to_i64(o: std::cmp::Ordering) -> i64 {
    match o {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn capitalize_word(w: &str) -> String {
    let mut chars = w.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn words_to_delimited(s: &str, delimiter: char) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for (i, c) in s.chars().enumerate() {
        if c == '_' || c == '-' || c == ' ' {
            if !out.is_empty() && !out.ends_with(delimiter) {
                out.push(delimiter);
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && i > 0 && prev_lower {
            out.push(delimiter);
        }
        out.extend(c.to_lowercase());
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
    }
    out
}

fn glob_match(text: &str, pattern: &str, nocase: bool) -> bool {
    let t: Vec<char> = if nocase {
        text.chars().flat_map(|c| c.to_lowercase()).collect()
    } else {
        text.chars().collect()
    };
    let p: Vec<char> = if nocase {
        pattern.chars().flat_map(|c| c.to_lowercase()).collect()
    } else {
        pattern.chars().collect()
    };
    let (n, m) = (t.len(), p.len());
    let mut dp = vec![vec![false; m + 1]; n + 1];
    dp[0][0] = true;
    for j in 1..=m {
        if p[j - 1] == '*' {
            dp[0][j] = dp[0][j - 1];
        }
    }
    for i in 1..=n {
        for j in 1..=m {
            dp[i][j] = match p[j - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                c => dp[i - 1][j - 1] && t[i - 1] == c,
            };
        }
    }
    dp[n][m]
}

fn natural_cmp(a: &str, b: &str) -> i64 {
    // Compare digit runs numerically, everything else by code point.
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: u64 = ac[si..i].iter().collect::<String>().parse().unwrap_or(0);
            let nb: u64 = bc[sj..j].iter().collect::<String>().parse().unwrap_or(0);
            if na != nb {
                return if na < nb { -1 } else { 1 };
            }
        } else {
            if ac[i] != bc[j] {
                return if ac[i] < bc[j] { -1 } else { 1 };
            }
            i += 1;
            j += 1;
        }
    }
    match (ac.len() - i).cmp(&(bc.len() - j)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

impl Add<&str> for GString {
    type Output = GString;
    fn add(self, rhs: &str) -> GString {
        GString(self.0 + rhs)
    }
}

impl Add<&GString> for GString {
    type Output = GString;
    fn add(self, rhs: &GString) -> GString {
        GString(self.0 + &rhs.0)
    }
}

impl AddAssign<&str> for GString {
    fn add_assign(&mut self, rhs: &str) {
        self.0.push_str(rhs);
    }
}

impl From<&str> for GString {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for GString {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<char> for GString {
    fn from(c: char) -> Self {
        Self(c.to_string())
    }
}

impl From<i64> for GString {
    fn from(v: i64) -> Self {
        Self(v.to_string())
    }
}

impl From<f64> for GString {
    fn from(v: f64) -> Self {
        Self(v.to_string())
    }
}

impl PartialEq<str> for GString {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for GString {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl Hash for GString {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl fmt::Display for GString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for GString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

/// Byte offset of code point `index` in `text`.
fn char_to_byte(text: &str, index: i64) -> usize {
    text.char_indices()
        .nth(index.max(0) as usize)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn hex_digit(c: char) -> Option<u8> {
    c.to_digit(16).map(|digit| digit as u8)
}

fn humanize_digits(value: u64) -> i64 {
    match value {
        0..=99 => 2,
        100..=1023 => 1,
        _ => 0,
    }
}

/// Object state backing the reflection `String` pseudo-class.
#[derive(Clone, Debug, Default)]
pub struct StringState(pub GString);

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> GString {
        GString::from_utf8(v)
    }

    #[test]
    fn length_counts_codepoints() {
        assert_eq!(s("héllo").length(), 5);
        assert_eq!(s("日本語").length(), 3);
        assert_eq!(s("").length(), 0);
    }

    #[test]
    fn substring_and_slices() {
        assert_eq!(s("Hello World").substr(6, -1), s("World"));
        assert_eq!(s("Hello").left(3), s("Hel"));
        assert_eq!(s("Hello").left(-1), s("Hell"));
        assert_eq!(s("Hello").right(3), s("llo"));
        assert_eq!(s("Hello").right(-1), s("ello"));
        assert_eq!(s("Hello").substr(-1, 1), s(""));
        assert_eq!(s("Hello").substr(2, 0), s(""));
        assert_eq!(s("a,b,c").get_slice(",", 1), s("b"));
        assert_eq!(s("a,b,c").get_slice(",", 2), s("c"));
        assert_eq!(s("a,b,c").get_slice(",", -1), s(""));
        assert_eq!(s("a,b,c").get_slice_count(","), 3);
        assert_eq!(s("a|b").get_slicec('|', 1), s("b"));
    }

    #[test]
    fn search_operations() {
        assert_eq!(s("banana").find("na", 0), 2);
        assert_eq!(s("banana").find("na", 3), 4);
        assert_eq!(s("banana").find("na", -1), 4);
        assert_eq!(s("banana").find("na", -3), 2);
        assert_eq!(s("banana").rfind("na", -1), 4);
        assert_eq!(s("banana").find("NA", 0), -1);
        assert_eq!(s("banana").findn("NA", 0), 2);
        assert_eq!(s("banana").count("na", 0, 0), 2);
        assert_eq!(s("banana").count("na", 0, -1), 0);
        assert_eq!(s("café").find("é", 0), 3);
        assert_eq!(s("café").rfind("é", -1), 3);
        assert!(s("hello").contains("ell"));
        assert!(s("hello").begins_with("he"));
        assert!(s("hello").ends_with("lo"));
    }

    #[test]
    fn mutation_operations() {
        assert_eq!(s("hello").replace("l", "L"), s("heLLo"));
        assert_eq!(s("hello").replacen("L", "x"), s("hexxo"));
        assert_eq!(s("hello").replace_first("l", "L"), s("heLlo"));
        assert_eq!(s("hello").insert(2, "XX"), s("heXXllo"));
        assert_eq!(s("hello").insert(-1, "XX"), s("hello"));
        assert_eq!(s("hello").erase(1, 3), s("ho"));
        assert_eq!(s("hello").erase(-1, 3), s(""));
        assert_eq!(s("ab").repeat(3), s("ababab"));
        assert_eq!(s("abc").reverse(), s("cba"));
        assert_eq!(s("  hi  ").strip_edges(true, true), s("hi"));
        assert_eq!(s("  hi  ").strip_edges(true, false), s("hi  "));
        assert_eq!(s("\t hi \n").strip_edges(true, true), s("hi"));
        assert_eq!(s("xxhixx").lstrip("x"), s("hixx"));
        assert_eq!(s("xxhixx").rstrip("x"), s("xxhi"));
        assert_eq!(s("banana").replace_chars("an", 'o'), s("booooo"));
        assert_eq!(s("banana").replace_chars("a", '\0'), s("banana"));
        assert_eq!(s("a\nb\tc\0d").strip_escapes(), s("abcd"));
    }

    #[test]
    fn split_join() {
        assert_eq!(s("a,b,,c").split(",", true).len(), 4);
        assert_eq!(s("a,b,,c").split(",", false).len(), 3);
        assert_eq!(s("a,b,c").split_max(",", true, 1), vec![s("a"), s("b,c")]);
        assert_eq!(s("abc").split("", true), vec![s("a"), s("b"), s("c")]);
        assert_eq!(s("").split(",", true), vec![s("")]);
        assert_eq!(s("a,b,c").rsplit_max(",", true, 1), vec![s("a,b"), s("c")]);
        assert_eq!(s("-").join(&[s("a"), s("b")]), s("a-b"));
        assert_eq!(s("1 2.5 3").split_floats(" ", false), vec![1.0, 2.5, 3.0]);
        assert_eq!(s("").split_floats(" ", false), Vec::<f64>::new());
    }

    #[test]
    fn hex_and_humanized_sizes() {
        assert_eq!(s("48656c6c6f").hex_decode(), Ok(b"Hello".to_vec()));
        assert_eq!(s("").hex_decode(), Ok(Vec::new()));
        assert!(s("abc").hex_decode().is_err());
        assert!(s("zz").hex_decode().is_err());
        assert_eq!(GString::humanize_size(0), s("0 B"));
        assert_eq!(GString::humanize_size(1025), s("1.00 KiB"));
        assert_eq!(GString::humanize_size(1536), s("1.50 KiB"));
        assert_eq!(GString::humanize_size(5 * 1024 * 1024), s("5.00 MiB"));
    }

    #[test]
    fn format_placeholders() {
        use crate::variant::{Array, Variant};
        let values = Variant::Array(Array::from_vec(vec![
            Variant::String(s("Robot")),
            Variant::Int(42),
        ]));
        assert_eq!(s("{0} has {1}").format(&values, "{_}"), s("Robot has 42"));
        assert_eq!(
            s("{} {}").format(&values, "{}"),
            s("Robot 42"),
            "without '_' each placeholder consumes the next value"
        );
        let dictionary = crate::variant::Dictionary::new();
        dictionary.insert(Variant::String(s("name")), Variant::String(s("World")));
        assert_eq!(
            s("Hello {name}").format(&Variant::Dictionary(dictionary), "{_}"),
            s("Hello World")
        );
        assert_eq!(
            s("no placeholders").format(&values, "{_}"),
            s("no placeholders")
        );
    }

    #[test]
    fn case_conversions() {
        assert_eq!(s("hello world").to_upper(), s("HELLO WORLD"));
        assert_eq!(s("Hello World").to_lower(), s("hello world"));
        assert_eq!(s("hELLO").capitalize(), s("Hello"));
        assert_eq!(s("hello_world").to_camel_case(), s("helloWorld"));
        assert_eq!(s("hello_world").to_pascal_case(), s("HelloWorld"));
        assert_eq!(s("hello_world").to_pascal_case(), s("HelloWorld"));
        assert_eq!(s("HelloWorld").to_snake_case(), s("hello_world"));
        assert_eq!(s("HelloWorld").to_kebab_case(), s("hello-world"));
    }

    #[test]
    fn validation_helpers() {
        assert!(s("123").is_valid_int());
        assert!(!s("12a").is_valid_int());
        assert!(s("-1.5").is_valid_float());
        assert!(s("0xFF").is_valid_hex_number(true));
        assert!(s("#aabbcc").is_valid_html_color());
        assert!(s("_foo1").is_valid_identifier());
        assert!(!s("1foo").is_valid_identifier());
        assert!(s("my_file.txt").is_valid_filename());
        assert!(!s("my/file").is_valid_filename());
        assert!(s("127.0.0.1").is_valid_ip_address());
    }

    #[test]
    fn conversions() {
        assert_eq!(s("42").to_int(), 42);
        assert_eq!(s("-7").to_int(), -7);
        assert_eq!(s("3.5").to_float(), 3.5);
        assert_eq!(s("0x10").hex_to_int(), 16);
        assert_eq!(s("0b101").bin_to_int(), 5);
        assert_eq!(GString::chr(65), s("A"));
        assert_eq!(s("abc").unicode_at(1), 'b' as i64);
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn number_formatting() {
        assert_eq!(GString::num(3.141593, -1), s("3.14159"));
        assert_eq!(GString::num(3.141593, 3), s("3.142"));
        assert_eq!(GString::num(1.0, 3), s("1"));
        assert_eq!(GString::num_scientific(1.0e10), s("1e+10"));
        assert_eq!(GString::num_int64(255, 16, false), s("ff"));
        assert_eq!(GString::num_uint64(255, 16, true), s("FF"));
        assert_eq!(GString::num_int64(-5, 10, false), s("-5"));
    }

    #[test]
    fn paths() {
        assert_eq!(s("res://a/b/../c.txt").simplify_path(), s("res://a/c.txt"));
        assert_eq!(s("res://a/./b").simplify_path(), s("res://a/b"));
        assert_eq!(s("a//b").simplify_path(), s("a/b"));
        assert_eq!(s("res://a").path_join("b.txt"), s("res://a/b.txt"));
        assert_eq!(s("res://a").path_join("/abs"), s("/abs"));
        assert_eq!(s("res://dir/file.txt").get_base_dir(), s("res://dir"));
        assert_eq!(s("res://dir/file.txt").get_file(), s("file.txt"));
        assert_eq!(s("res://dir/file.txt").get_extension(), s("txt"));
        assert_eq!(s("res://dir/file.txt").get_basename(), s("res://dir/file"));
        assert!(s("res://x").is_absolute_path());
        assert!(s("x/y").is_relative_path());
        assert_eq!(s("res://x").trim_prefix("res://"), s("x"));
    }

    #[test]
    fn escaping() {
        assert_eq!(s("a b").uri_encode(), s("a%20b"));
        assert_eq!(s("a%20b").uri_decode(), s("a b"));
        assert_eq!(s("a+b").uri_file_decode(), s("a b"));
        assert_eq!(
            s("<a>&\"b\"").xml_escape(true),
            s("&lt;a&gt;&amp;&quot;b&quot;")
        );
        assert_eq!(s("&lt;a&gt;").xml_unescape(), s("<a>"));
        assert_eq!(s("a\nb").c_escape(), s("a\\nb"));
        assert_eq!(s("a\\nb").c_unescape(), s("a\nb"));
        assert_eq!(s("a\"b").json_escape(), s("a\\\"b"));
    }

    #[test]
    fn names_and_padding() {
        assert_eq!(s("a:b/c").validate_filename(), s("a_b_c"));
        assert_eq!(s("a:b@c").validate_node_name(), s("a_b_c"));
        assert_eq!(s("7").lpad(3, '0'), s("007"));
        assert_eq!(s("7").rpad(3, '0'), s("700"));
        assert_eq!(s("1.5").pad_decimals(3), s("1.500"));
        assert_eq!(s("1.23456").pad_decimals(2), s("1.23"));
        assert_eq!(s("1.5").pad_zeros(3), s("1.500"));
    }

    #[test]
    fn pattern_matching_and_similarity() {
        assert!(s("res://a.tscn").match_pattern("res://*.tscn"));
        assert!(!s("res://a.tres").match_pattern("res://*.tscn"));
        assert!(s("A.TSCN").matchn("a.*"));
        assert!(s("abc").is_subsequence_of("a1b2c3"));
        assert_eq!(s("abcd").similarity("abcd"), 1.0);
        assert!(s("abcd").similarity("abce") > 0.4);
    }

    #[test]
    fn hashes_match_known_vectors() {
        assert_eq!(s("abc").md5_text(), s("900150983cd24fb0d6963f7d28e17f72"));
        assert_eq!(
            s("abc").sha256_text(),
            s("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(s("abc").to_utf8_buffer(), b"abc".to_vec());
        assert_eq!(s("ab").to_utf16_buffer(), vec![97u16, 98]);
        assert_eq!(s("ab").to_utf32_buffer(), vec![97u32, 98]);
    }

    #[test]
    fn indent_dedent() {
        assert_eq!(s("a\nb").indent("  "), s("  a\n  b"));
        assert_eq!(s("  a\n  b").dedent(), s("a\nb"));
        assert_eq!(s("  a\n    b").dedent(), s("a\n  b"));
    }
}
