//! `RegEx` and `RegExMatch`, mirroring `core/string/regex.{h,cpp}`.
//!
//! Upstream binds PCRE2 (compiled with UTF + UCP and `PCRE2_DUPNAMES`). Bodot uses the
//! Rust `regex` crate, which is Unicode-correct and linear-time but **not** PCRE2: there
//! are no backreferences, lookaround assertions, atomic groups, recursion or
//! possessive quantifiers. Patterns using those features fail to compile with an error
//! instead of silently behaving differently. Replacement strings use the same `$1` /
//! `${name}` syntax PCRE2 accepts.
//!
//! Offsets are **character** offsets, like Godot's `String` (UTF-32), not byte offsets.

use std::sync::OnceLock;

use ::regex::Regex as CompiledRegex;

use crate::error::Error;
use crate::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object,
};
use crate::string::GString;
use crate::variant::{Array, Dictionary, PackedStringArray, Variant, VariantType};

#[derive(Clone, Debug, Default)]
pub struct RegExMatch {
    subject: String,
    /// One `(start, end)` char range per group; `(-1, -1)` when the group did not match.
    ranges: Vec<(i64, i64)>,
    /// Named groups that matched, as `(name, group index)` in pattern order.
    names: Vec<(String, usize)>,
}

impl RegExMatch {
    fn find(&self, name: &Variant) -> i64 {
        match name {
            Variant::Int(index) => {
                if *index < 0 || *index as usize >= self.ranges.len() {
                    -1
                } else {
                    *index
                }
            }
            Variant::String(name) => self
                .names
                .iter()
                .find(|(key, _)| key == &name.to_string())
                .map(|(_, index)| *index as i64)
                .unwrap_or(-1),
            Variant::StringName(name) => self
                .names
                .iter()
                .find(|(key, _)| key == &name.to_string())
                .map(|(_, index)| *index as i64)
                .unwrap_or(-1),
            _ => -1,
        }
    }

    fn group_text(&self, index: usize) -> String {
        let (start, end) = self.ranges[index];
        if start < 0 {
            return String::new();
        }
        self.subject
            .chars()
            .skip(start as usize)
            .take((end - start) as usize)
            .collect()
    }

    pub fn subject(&self) -> &str {
        &self.subject
    }

    pub fn group_count(&self) -> i64 {
        if self.ranges.is_empty() {
            0
        } else {
            self.ranges.len() as i64 - 1
        }
    }

    pub fn names(&self) -> Dictionary {
        let dict = Dictionary::new();
        for (name, index) in &self.names {
            dict.insert(
                Variant::String(GString::from(name.as_str())),
                Variant::Int(*index as i64),
            );
        }
        dict
    }

    pub fn strings(&self) -> PackedStringArray {
        let values = (0..self.ranges.len())
            .map(|index| GString::from(self.group_text(index).as_str()))
            .collect();
        PackedStringArray(values)
    }

    pub fn get_string(&self, name: &Variant) -> String {
        let index = self.find(name);
        if index < 0 {
            return String::new();
        }
        self.group_text(index as usize)
    }

    pub fn get_start(&self, name: &Variant) -> i64 {
        let index = self.find(name);
        if index < 0 {
            return -1;
        }
        self.ranges[index as usize].0
    }

    pub fn get_end(&self, name: &Variant) -> i64 {
        let index = self.find(name);
        if index < 0 {
            return -1;
        }
        self.ranges[index as usize].1
    }
}

#[derive(Default)]
pub struct RegEx {
    pattern: String,
    compiled: Option<CompiledRegex>,
    error: String,
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn byte_to_char(text: &str, byte_index: usize) -> usize {
    text[..byte_index.min(text.len())].chars().count()
}

impl RegEx {
    pub fn compile(&mut self, pattern: &str) -> Error {
        self.pattern = pattern.to_string();
        self.compiled = None;
        self.error.clear();
        match CompiledRegex::new(pattern) {
            Ok(regex) => {
                self.compiled = Some(regex);
                Error::Ok
            }
            Err(err) => {
                self.error = err.to_string();
                Error::Failed
            }
        }
    }

    pub fn clear(&mut self) {
        self.compiled = None;
    }

    pub fn is_valid(&self) -> bool {
        self.compiled.is_some()
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn error(&self) -> &str {
        &self.error
    }

    pub fn group_count(&self) -> i64 {
        self.compiled
            .as_ref()
            .map(|regex| regex.captures_len() as i64 - 1)
            .unwrap_or(0)
    }

    pub fn names(&self) -> PackedStringArray {
        let Some(regex) = &self.compiled else {
            return PackedStringArray::new();
        };
        let values = regex
            .capture_names()
            .flatten()
            .map(|name| GString::from(name))
            .collect();
        PackedStringArray(values)
    }

    fn match_at(&self, subject: &str, haystack: &str, byte_start: usize) -> Option<RegExMatch> {
        let regex = self.compiled.as_ref()?;
        let caps = regex.captures_at(haystack, byte_start)?;
        let mut ranges = Vec::with_capacity(regex.captures_len());
        for index in 0..regex.captures_len() {
            match caps.get(index) {
                Some(found) => ranges.push((
                    byte_to_char(haystack, found.start()) as i64,
                    byte_to_char(haystack, found.end()) as i64,
                )),
                None => ranges.push((-1, -1)),
            }
        }
        let mut names = Vec::new();
        for (index, name) in regex.capture_names().enumerate() {
            let Some(name) = name else { continue };
            if ranges[index].0 == -1 {
                continue;
            }
            names.push((name.to_string(), index));
        }
        Some(RegExMatch {
            subject: subject.to_string(),
            ranges,
            names,
        })
    }

    pub fn search(&self, subject: &str, offset: i64, end: i64) -> Option<RegExMatch> {
        if self.compiled.is_none() || offset < 0 {
            return None;
        }
        let char_len = subject.chars().count();
        let length = if end >= 0 && (end as usize) < char_len {
            end as usize
        } else {
            char_len
        };
        if offset as usize > length {
            return None;
        }
        let byte_end = char_to_byte(subject, length);
        let byte_start = char_to_byte(subject, offset as usize);
        self.match_at(subject, &subject[..byte_end], byte_start)
    }

    pub fn search_all(&self, subject: &str, offset: i64, end: i64) -> Vec<RegExMatch> {
        if offset < 0 {
            return Vec::new();
        }
        let mut results = Vec::new();
        let mut last_end = 0i64;
        let mut next = self.search(subject, offset, end);
        while let Some(found) = next {
            last_end = found.get_end(&Variant::Int(0));
            if found.get_start(&Variant::Int(0)) == last_end {
                last_end += 1;
            }
            results.push(found);
            next = self.search(subject, last_end, end);
        }
        results
    }

    pub fn sub(&self, subject: &str, replacement: &str, all: bool, offset: i64, end: i64) -> String {
        if self.compiled.is_none() || offset < 0 {
            return String::new();
        }
        let Some(regex) = &self.compiled else {
            return String::new();
        };
        let char_len = subject.chars().count();
        let length = if end >= 0 && (end as usize) < char_len {
            end as usize
        } else {
            char_len
        };
        if offset as usize > length {
            return subject.to_string();
        }
        let byte_start = char_to_byte(subject, offset as usize);
        let byte_end = char_to_byte(subject, length);
        let prefix = &subject[..byte_start];
        let body = &subject[byte_start..byte_end];
        let tail = &subject[byte_end..];
        let replaced = if all {
            regex.replace_all(body, replacement)
        } else {
            regex.replace(body, replacement)
        };
        format!("{prefix}{replaced}{tail}")
    }
}

pub fn init_regex_classes() {
    crate::object::init_object_classes();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("RegEx") {
            return;
        }
        let match_builder = ClassInfo::new("RegExMatch", Some("RefCounted"))
            .constructor(|| Box::new(RegExMatch::default()))
            .refcounted(true)
            .method(method("get_subject", &[], VariantType::String, m_match_subject))
            .method(method(
                "get_group_count",
                &[],
                VariantType::Int,
                m_match_group_count,
            ))
            .method(method("get_names", &[], VariantType::Dictionary, m_match_names))
            .method(method(
                "get_strings",
                &[],
                VariantType::PackedStringArray,
                m_match_strings,
            ))
            .method(method_with_defaults(
                "get_string",
                &[("name", VariantType::Nil)],
                &[Variant::Int(0)],
                VariantType::String,
                m_match_get_string,
            ))
            .method(method_with_defaults(
                "get_start",
                &[("name", VariantType::Nil)],
                &[Variant::Int(0)],
                VariantType::Int,
                m_match_get_start,
            ))
            .method(method_with_defaults(
                "get_end",
                &[("name", VariantType::Nil)],
                &[Variant::Int(0)],
                VariantType::Int,
                m_match_get_end,
            ));
        register_class(match_builder).unwrap();

        let regex_builder = ClassInfo::new("RegEx", Some("RefCounted"))
            .constructor(|| Box::new(RegEx::default()))
            .refcounted(true)
            .method(method_with_defaults(
                "compile",
                &[("pattern", VariantType::String), ("show_error", VariantType::Bool)],
                &[Variant::Bool(true)],
                VariantType::Int,
                m_compile,
            ))
            .method(method("clear", &[], VariantType::Nil, m_clear))
            .method(method_with_defaults(
                "search",
                &[
                    ("subject", VariantType::String),
                    ("offset", VariantType::Int),
                    ("end", VariantType::Int),
                ],
                &[Variant::Int(0), Variant::Int(-1)],
                VariantType::Object,
                m_search,
            ))
            .method(method_with_defaults(
                "search_all",
                &[
                    ("subject", VariantType::String),
                    ("offset", VariantType::Int),
                    ("end", VariantType::Int),
                ],
                &[Variant::Int(0), Variant::Int(-1)],
                VariantType::Array,
                m_search_all,
            ))
            .method(method_with_defaults(
                "sub",
                &[
                    ("subject", VariantType::String),
                    ("replacement", VariantType::String),
                    ("all", VariantType::Bool),
                    ("offset", VariantType::Int),
                    ("end", VariantType::Int),
                ],
                &[
                    Variant::Bool(false),
                    Variant::Int(0),
                    Variant::Int(-1),
                ],
                VariantType::String,
                m_sub,
            ))
            .method(method("is_valid", &[], VariantType::Bool, m_is_valid))
            .method(method("get_pattern", &[], VariantType::String, m_pattern))
            .method(method(
                "get_group_count",
                &[],
                VariantType::Int,
                m_group_count,
            ))
            .method(method("get_names", &[], VariantType::PackedStringArray, m_names));
        register_class(regex_builder).unwrap();
    });
}

fn regex<'a>(object: &'a mut Object) -> Result<&'a mut RegEx, String> {
    object
        .state_mut::<RegEx>()
        .ok_or_else(|| "RegEx state missing".to_string())
}

fn regex_match<'a>(object: &'a mut Object) -> Result<&'a mut RegExMatch, String> {
    object
        .state_mut::<RegExMatch>()
        .ok_or_else(|| "RegExMatch state missing".to_string())
}

fn string_arg(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        Some(other) => other.stringify(true),
        None => String::new(),
    }
}

fn int_arg(args: &[Variant], index: usize, default: i64) -> i64 {
    match args.get(index) {
        Some(value) => value.as_int(),
        None => default,
    }
}

fn m_compile(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let pattern = string_arg(args, 0);
    Ok(Variant::Int(regex(object)?.compile(&pattern) as i32 as i64))
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    regex(object)?.clear();
    Ok(Variant::Nil)
}

/// Wraps a match in a live `RegExMatch` object, as upstream returns a `Ref<RegExMatch>`.
fn make_match_object(found: RegExMatch) -> Option<Variant> {
    let handle = class_db().instantiate("RegExMatch")?;
    let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(state) = object.state_mut::<RegExMatch>() {
        *state = found;
    }
    Some(Variant::Object(object.get_instance_id().get_id()))
}

fn m_search(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let subject = string_arg(args, 0);
    let offset = int_arg(args, 1, 0);
    let end = int_arg(args, 2, -1);
    let found = regex(object)?.search(&subject, offset, end);
    Ok(found.and_then(make_match_object).unwrap_or(Variant::Nil))
}

fn m_search_all(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let subject = string_arg(args, 0);
    let offset = int_arg(args, 1, 0);
    let end = int_arg(args, 2, -1);
    let results = regex(object)?.search_all(&subject, offset, end);
    let array = Array::new();
    for found in results {
        if let Some(value) = make_match_object(found) {
            array.push_back(value);
        }
    }
    Ok(Variant::Array(array))
}

fn m_sub(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let subject = string_arg(args, 0);
    let replacement = string_arg(args, 1);
    let all = args.get(2).map(|v| v.as_bool()).unwrap_or(false);
    let offset = int_arg(args, 3, 0);
    let end = int_arg(args, 4, -1);
    let output = regex(object)?.sub(&subject, &replacement, all, offset, end);
    Ok(Variant::String(GString::from(output.as_str())))
}

fn m_is_valid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(regex(object)?.is_valid()))
}

fn m_pattern(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from(regex(object)?.pattern())))
}

fn m_group_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(regex(object)?.group_count()))
}

fn m_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(regex(object)?.names()))
}

fn m_match_subject(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let subject = regex_match(object)?.subject().to_string();
    Ok(Variant::String(GString::from(subject.as_str())))
}

fn m_match_group_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(regex_match(object)?.group_count()))
}

fn m_match_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(regex_match(object)?.names()))
}

fn m_match_strings(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(regex_match(object)?.strings()))
}

fn m_match_get_string(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().cloned().unwrap_or(Variant::Int(0));
    let value = regex_match(object)?.get_string(&name);
    Ok(Variant::String(GString::from(value.as_str())))
}

fn m_match_get_start(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().cloned().unwrap_or(Variant::Int(0));
    Ok(Variant::Int(regex_match(object)?.get_start(&name)))
}

fn m_match_get_end(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().cloned().unwrap_or(Variant::Int(0));
    Ok(Variant::Int(regex_match(object)?.get_end(&name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compile(pattern: &str) -> RegEx {
        let mut regex = RegEx::default();
        assert_eq!(regex.compile(pattern), Error::Ok, "pattern {pattern}");
        regex
    }

    #[test]
    fn captures_groups_and_names() {
        let regex = compile(r"(?<word>\w+)-(\d+)");
        assert!(regex.is_valid());
        assert_eq!(regex.group_count(), 2);
        assert_eq!(regex.names().0, vec![GString::from("word")]);

        let found = regex.search("abc-123 def-456", 0, -1).expect("match");
        assert_eq!(found.subject(), "abc-123 def-456");
        assert_eq!(found.group_count(), 2);
        assert_eq!(found.get_string(&Variant::Int(0)), "abc-123");
        assert_eq!(found.get_string(&Variant::Int(1)), "abc");
        assert_eq!(found.get_string(&Variant::Int(2)), "123");
        assert_eq!(
            found.get_string(&Variant::String(GString::from("word"))),
            "abc"
        );
        assert_eq!(found.get_start(&Variant::Int(0)), 0);
        assert_eq!(found.get_end(&Variant::Int(0)), 7);
        assert_eq!(found.get_start(&Variant::Int(2)), 4);
        assert_eq!(found.get_end(&Variant::Int(2)), 7);
        assert_eq!(found.get_start(&Variant::Int(9)), -1);
        assert_eq!(found.get_string(&Variant::Int(9)), "");
        assert_eq!(found.strings().0.len(), 3);
        let names = found.names();
        assert_eq!(names.get(&Variant::String(GString::from("word"))), Some(Variant::Int(1)));
    }

    #[test]
    fn search_honours_offset_and_end() {
        let regex = compile(r"\d+");
        assert!(regex.search("abc", 0, -1).is_none());
        let found = regex.search("a1b22", 2, -1).expect("match after offset");
        assert_eq!(found.get_string(&Variant::Int(0)), "22");
        assert!(regex.search("a1b22", -1, -1).is_none());
        // `end` is exclusive: the haystack is "a1".
        let found = regex.search("a1b22", 0, 2).expect("end includes index 1");
        assert_eq!(found.get_string(&Variant::Int(0)), "1");
    }

    #[test]
    fn search_all_advances_past_empty_matches() {
        let regex = compile(r"\d+");
        let all = regex.search_all("1 22 333", 0, -1);
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].get_string(&Variant::Int(0)), "333");

        let empty = compile(r"a*");
        let all = empty.search_all("ab", 0, -1);
        assert!(!all.is_empty());
        assert_eq!(all[0].get_start(&Variant::Int(0)), 0);
    }

    #[test]
    fn substitution_matches_pcre2_replacement_syntax() {
        let regex = compile(r"(\w+)-(\d+)");
        assert_eq!(regex.sub("abc-123 def-456", "$2:$1", false, 0, -1), "123:abc def-456");
        assert_eq!(
            regex.sub("abc-123 def-456", "$2:$1", true, 0, -1),
            "123:abc 456:def"
        );
        // `end` truncates the searched region but the tail is preserved.
        assert_eq!(regex.sub("abc-123 def-456", "X", false, 0, 7), "X def-456");
        // Nothing matches inside the tail starting at offset 3, so the subject is intact.
        assert_eq!(regex.sub("abc-123", "X", false, 3, -1), "abc-123");
    }

    #[test]
    fn unmatched_optional_group_reports_minus_one() {
        let regex = compile(r"(a)?(b)");
        let found = regex.search("b", 0, -1).expect("match");
        assert_eq!(found.get_start(&Variant::Int(1)), -1);
        assert_eq!(found.get_end(&Variant::Int(1)), -1);
        assert_eq!(found.get_string(&Variant::Int(1)), "");
        assert_eq!(found.get_string(&Variant::Int(2)), "b");
    }

    #[test]
    fn character_offsets_and_unsupported_patterns() {
        let regex = compile("llo");
        let found = regex.search("héllo", 0, -1).expect("match");
        assert_eq!(found.get_start(&Variant::Int(0)), 2);
        assert_eq!(found.get_end(&Variant::Int(0)), 5);

        // PCRE2-only syntax is rejected instead of being approximated.
        let mut unsupported = RegEx::default();
        assert_eq!(unsupported.compile(r"(a)\1"), Error::Failed);
        assert!(!unsupported.is_valid());
        assert!(!unsupported.error().is_empty());
        assert_eq!(unsupported.group_count(), 0);
        assert!(unsupported.names().0.is_empty());
    }

    #[test]
    fn classes_register_with_classdb() {
        init_regex_classes();
        assert!(class_db().class_exists("RegEx"));
        assert!(class_db().class_exists("RegExMatch"));
        let handle = class_db().instantiate("RegEx").expect("RegEx instantiates");
        let mut object = handle.lock().unwrap();
        let result = object
            .call("compile", &[Variant::String(GString::from("a+"))])
            .expect("compile call");
        assert_eq!(result, Variant::Int(Error::Ok as i32 as i64));
        let valid = object.call("is_valid", &[]).expect("is_valid call");
        assert_eq!(valid, Variant::Bool(true));
    }
}
