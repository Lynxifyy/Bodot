//! `XMLParser`, a byte-for-byte port of `core/io/xml_parser.cpp`.

use std::sync::OnceLock;

use crate::error::Error;
use crate::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object,
};
use crate::string::GString;
use crate::variant::{Variant, VariantType};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NodeType {
    #[default]
    None = 0,
    Element = 1,
    ElementEnd = 2,
    Text = 3,
    Comment = 4,
    Cdata = 5,
    Unknown = 6,
}

fn is_white_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// Port of `XMLParser`. The upstream parser walks a NUL-terminated `char*`; here the
/// buffer is owned and `at()` returns `0` past the end, which keeps the pointer
/// arithmetic of the original (`*(P + 1)`, `*(P - 2)`, ...) meaningful.
#[derive(Default)]
pub struct XmlParser {
    data: Vec<u8>,
    p: usize,
    current_line: i32,
    node_type: NodeType,
    node_name: GString,
    node_empty: bool,
    node_offset: u64,
    attributes: Vec<(GString, GString)>,
}

impl XmlParser {
    fn at(&self, index: usize) -> u8 {
        self.data.get(index).copied().unwrap_or(0)
    }

    fn next_char(&mut self) {
        if self.at(self.p) == b'\n' {
            self.current_line += 1;
        }
        self.p += 1;
    }

    /// `XMLParser::_set_text`: reports text nodes, dropping whitespace-only runs shorter
    /// than three bytes.
    fn set_text(&mut self, start: usize, end: usize) -> bool {
        if end - start < 3 && (start..end).all(|i| is_white_space(self.at(i))) {
            return false;
        }
        let text = String::from_utf8_lossy(&self.data[start..end]).into_owned();
        self.node_name = GString::from(text.as_str()).xml_unescape();
        self.node_type = NodeType::Text;
        true
    }

    fn parse_closing_xml_element(&mut self) {
        self.node_type = NodeType::ElementEnd;
        self.node_empty = false;
        self.attributes.clear();
        self.next_char();
        let begin = self.p;
        while self.at(self.p) != 0 && self.at(self.p) != b'>' {
            self.next_char();
        }
        let text = String::from_utf8_lossy(&self.data[begin..self.p.min(self.data.len())]).into_owned();
        self.node_name = GString::from(text.as_str());
        if self.at(self.p) != 0 {
            self.next_char();
        }
    }

    fn ignore_definition(&mut self) {
        self.node_type = NodeType::Unknown;
        let start = self.p;
        while self.at(self.p) != 0 && self.at(self.p) != b'>' {
            self.next_char();
        }
        let text = String::from_utf8_lossy(&self.data[start..self.p.min(self.data.len())]).into_owned();
        self.node_name = GString::from(text.as_str());
        if self.at(self.p) != 0 {
            self.next_char();
        }
    }

    fn parse_cdata(&mut self) -> bool {
        if self.at(self.p + 1) != b'[' {
            return false;
        }
        self.node_type = NodeType::Cdata;
        let mut count = 0;
        while self.at(self.p) != 0 && count < 8 {
            self.next_char();
            count += 1;
        }
        if self.at(self.p) == 0 {
            self.node_name = GString::new();
            return true;
        }
        let begin = self.p;
        let mut end: Option<usize> = None;
        while self.at(self.p) != 0 && end.is_none() {
            if self.at(self.p) == b'>'
                && self.at(self.p.wrapping_sub(1)) == b']'
                && self.at(self.p.wrapping_sub(2)) == b']'
            {
                end = Some(self.p - 2);
            }
            self.next_char();
        }
        let end = end.unwrap_or(self.p);
        let text = String::from_utf8_lossy(&self.data[begin..end.min(self.data.len())]).into_owned();
        self.node_name = GString::from(text.as_str());
        true
    }

    fn parse_comment(&mut self) {
        self.node_type = NodeType::Comment;
        self.p += 1;
        let length = self.data.len();
        let begin;
        let end;
        if self.p + 1 < length && self.at(self.p) == b'-' && self.at(self.p + 1) == b'-' {
            begin = self.p + 2;
            let mut cursor = begin;
            while cursor + 2 < length {
                if self.at(cursor) == b'-' && self.at(cursor + 1) == b'-' && self.at(cursor + 2) == b'>'
                {
                    break;
                }
                cursor += 1;
            }
            if cursor + 2 < length {
                self.p = cursor + 3;
                end = cursor;
            } else {
                self.p = length;
                end = length;
            }
        } else {
            begin = self.p;
            let mut count = 1;
            while self.at(self.p) != 0 && count != 0 {
                if self.at(self.p) == b'>' {
                    count -= 1;
                } else if self.at(self.p) == b'<' {
                    count += 1;
                }
                self.next_char();
            }
            end = if count != 0 { self.p } else { self.p - 1 };
        }
        let text = String::from_utf8_lossy(&self.data[begin.min(length)..end.min(length)]).into_owned();
        self.node_name = GString::from(text.as_str());
    }

    fn parse_opening_xml_element(&mut self) {
        self.node_type = NodeType::Element;
        self.node_empty = false;
        self.attributes.clear();

        let start_name = self.p;
        while self.at(self.p) != 0 && self.at(self.p) != b'>' && !is_white_space(self.at(self.p)) {
            self.next_char();
        }
        let mut end_name = self.p;

        while self.at(self.p) != 0 && self.at(self.p) != b'>' {
            if is_white_space(self.at(self.p)) {
                self.next_char();
            } else if self.at(self.p) != b'/' {
                let name_begin = self.p;
                while self.at(self.p) != 0 && !is_white_space(self.at(self.p)) && self.at(self.p) != b'='
                {
                    self.next_char();
                }
                if self.at(self.p) == 0 {
                    break;
                }
                let name_end = self.p;
                self.next_char();
                while self.at(self.p) != b'"' && self.at(self.p) != b'\'' && self.at(self.p) != 0 {
                    self.next_char();
                }
                if self.at(self.p) == 0 {
                    break;
                }
                let quote = self.at(self.p);
                self.next_char();
                let value_begin = self.p;
                while self.at(self.p) != quote && self.at(self.p) != 0 {
                    self.next_char();
                }
                let value_end = self.p;
                if self.at(self.p) != 0 {
                    self.next_char();
                }
                let name = String::from_utf8_lossy(&self.data[name_begin..name_end]).into_owned();
                let value = String::from_utf8_lossy(&self.data[value_begin..value_end]).into_owned();
                self.attributes.push((
                    GString::from(name.as_str()),
                    GString::from(value.as_str()).xml_unescape(),
                ));
            } else {
                self.next_char();
                self.node_empty = true;
                break;
            }
        }

        if end_name > start_name && self.at(end_name - 1) == b'/' {
            self.node_empty = true;
            end_name -= 1;
        }
        let name = String::from_utf8_lossy(&self.data[start_name..end_name]).into_owned();
        self.node_name = GString::from(name.as_str());
        if self.at(self.p) != 0 {
            self.next_char();
        }
    }

    fn parse_current_node(&mut self) {
        let start = self.p;
        self.node_offset = self.p as u64;
        while self.at(self.p) != b'<' && self.at(self.p) != 0 {
            self.next_char();
        }
        if self.p - start > 0 && self.set_text(start, self.p) {
            return;
        }
        if self.at(self.p) == 0 {
            return;
        }
        self.next_char();
        match self.at(self.p) {
            b'/' => self.parse_closing_xml_element(),
            b'?' => self.ignore_definition(),
            b'!' => {
                if !self.parse_cdata() {
                    self.parse_comment();
                }
            }
            _ => self.parse_opening_xml_element(),
        }
    }

    pub fn read(&mut self) -> Error {
        let length = self.data.len();
        if self.p < length.saturating_sub(1) && self.at(self.p) != 0 {
            self.parse_current_node();
            return Error::Ok;
        }
        Error::FileEof
    }

    pub fn open_buffer(&mut self, buffer: &[u8]) -> Error {
        if buffer.is_empty() {
            return Error::InvalidData;
        }
        self.data = buffer.to_vec();
        self.p = 0;
        self.current_line = 0;
        Error::Ok
    }

    pub fn open(&mut self, path: &GString) -> Error {
        let mut file = match crate::io::fs::FileAccess::open(path.as_str(), crate::io::fs::Mode::Read) {
            Ok(file) => file,
            Err(err) => return err,
        };
        let length = file.get_length() as usize;
        if length < 1 {
            return Error::FileCorrupt;
        }
        let buffer = file.get_buffer(length);
        self.open_buffer(&buffer)
    }

    pub fn seek(&mut self, position: u64) -> Error {
        if self.data.is_empty() || position >= self.data.len() as u64 {
            return Error::FileEof;
        }
        self.p = position as usize;
        self.read()
    }

    pub fn skip_section(&mut self) {
        if self.node_empty {
            return;
        }
        let mut tagcount = 1;
        while tagcount != 0 && self.read() == Error::Ok {
            if self.node_type == NodeType::Element && !self.node_empty {
                tagcount += 1;
            } else if self.node_type == NodeType::ElementEnd {
                tagcount -= 1;
            }
        }
    }

    pub fn node_type(&self) -> NodeType {
        self.node_type
    }

    pub fn node_name(&self) -> GString {
        if self.node_type == NodeType::Text {
            return GString::new();
        }
        self.node_name.clone()
    }

    pub fn node_data(&self) -> GString {
        if self.node_type != NodeType::Text {
            return GString::new();
        }
        self.node_name.clone()
    }

    pub fn node_offset(&self) -> u64 {
        self.node_offset
    }

    pub fn attribute_count(&self) -> usize {
        self.attributes.len()
    }

    pub fn attribute_name(&self, index: i64) -> GString {
        self.attributes
            .get(index as usize)
            .map(|(name, _)| name.clone())
            .unwrap_or_default()
    }

    pub fn attribute_value(&self, index: i64) -> GString {
        self.attributes
            .get(index as usize)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    }

    pub fn has_attribute(&self, name: &GString) -> bool {
        self.attributes.iter().any(|(key, _)| key == name)
    }

    pub fn get_named_attribute_value(&self, name: &GString) -> Result<GString, String> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| format!("Attribute not found: '{name}'."))
    }

    pub fn get_named_attribute_value_safe(&self, name: &GString) -> GString {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.node_empty
    }

    pub fn current_line(&self) -> i32 {
        self.current_line
    }
}

pub fn init_xml_parser_class() {
    crate::object::init_object_classes();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("XMLParser") {
            return;
        }
        let builder = ClassInfo::new("XMLParser", Some("RefCounted"))
            .constructor(|| Box::new(XmlParser::default()))
            .refcounted(true)
            .method(method("read", &[], VariantType::Int, m_read))
            .method(method("get_node_type", &[], VariantType::Int, m_node_type))
            .method(method("get_node_name", &[], VariantType::String, m_node_name))
            .method(method("get_node_data", &[], VariantType::String, m_node_data))
            .method(method("get_node_offset", &[], VariantType::Int, m_node_offset))
            .method(method("get_attribute_count", &[], VariantType::Int, m_attribute_count))
            .method(method(
                "get_attribute_name",
                &[("idx", VariantType::Int)],
                VariantType::String,
                m_attribute_name,
            ))
            .method(method(
                "get_attribute_value",
                &[("idx", VariantType::Int)],
                VariantType::String,
                m_attribute_value,
            ))
            .method(method(
                "has_attribute",
                &[("name", VariantType::String)],
                VariantType::Bool,
                m_has_attribute,
            ))
            .method(method(
                "get_named_attribute_value",
                &[("name", VariantType::String)],
                VariantType::String,
                m_named_attribute_value,
            ))
            .method(method(
                "get_named_attribute_value_safe",
                &[("name", VariantType::String)],
                VariantType::String,
                m_named_attribute_value_safe,
            ))
            .method(method("is_empty", &[], VariantType::Bool, m_is_empty))
            .method(method("get_current_line", &[], VariantType::Int, m_current_line))
            .method(method("skip_section", &[], VariantType::Nil, m_skip_section))
            .method(method(
                "seek",
                &[("position", VariantType::Int)],
                VariantType::Int,
                m_seek,
            ))
            .method(method("open", &[("file", VariantType::String)], VariantType::Int, m_open))
            .method(method(
                "open_buffer",
                &[("buffer", VariantType::PackedByteArray)],
                VariantType::Int,
                m_open_buffer,
            ))
            .constant("NODE_NONE", NodeType::None as i64)
            .constant("NODE_ELEMENT", NodeType::Element as i64)
            .constant("NODE_ELEMENT_END", NodeType::ElementEnd as i64)
            .constant("NODE_TEXT", NodeType::Text as i64)
            .constant("NODE_COMMENT", NodeType::Comment as i64)
            .constant("NODE_CDATA", NodeType::Cdata as i64)
            .constant("NODE_UNKNOWN", NodeType::Unknown as i64);
        let _ = method_with_defaults;
        register_class(builder).unwrap();
    });
}

fn parser<'a>(object: &'a mut Object) -> Result<&'a mut XmlParser, String> {
    object
        .state_mut::<XmlParser>()
        .ok_or_else(|| "XMLParser state missing".to_string())
}

fn string_arg(args: &[Variant], index: usize) -> GString {
    match args.get(index) {
        Some(Variant::String(value)) => value.clone(),
        Some(other) => GString::from(other.stringify(true).as_str()),
        None => GString::new(),
    }
}

fn m_read(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(parser(object)?.read() as i32 as i64))
}

fn m_node_type(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(parser(object)?.node_type() as i64))
}

fn m_node_name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(parser(object)?.node_name()))
}

fn m_node_data(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(parser(object)?.node_data()))
}

fn m_node_offset(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(parser(object)?.node_offset() as i64))
}

fn m_attribute_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(parser(object)?.attribute_count() as i64))
}

fn m_attribute_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|v| v.as_int()).unwrap_or(-1);
    Ok(Variant::String(parser(object)?.attribute_name(index)))
}

fn m_attribute_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|v| v.as_int()).unwrap_or(-1);
    Ok(Variant::String(parser(object)?.attribute_value(index)))
}

fn m_has_attribute(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = string_arg(args, 0);
    Ok(Variant::Bool(parser(object)?.has_attribute(&name)))
}

fn m_named_attribute_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = string_arg(args, 0);
    Ok(Variant::String(parser(object)?.get_named_attribute_value(&name)?))
}

fn m_named_attribute_value_safe(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = string_arg(args, 0);
    Ok(Variant::String(
        parser(object)?.get_named_attribute_value_safe(&name),
    ))
}

fn m_is_empty(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(parser(object)?.is_empty()))
}

fn m_current_line(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(parser(object)?.current_line() as i64))
}

fn m_skip_section(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    parser(object)?.skip_section();
    Ok(Variant::Nil)
}

fn m_seek(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = args.first().map(|v| v.as_int() as u64).unwrap_or(0);
    Ok(Variant::Int(parser(object)?.seek(position) as i32 as i64))
}

fn m_open(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = string_arg(args, 0);
    Ok(Variant::Int(parser(object)?.open(&path) as i32 as i64))
}

fn m_open_buffer(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::PackedByteArray(buffer)) = args.first() else {
        return Err("open_buffer: expected a PackedByteArray".to_string());
    };
    Ok(Variant::Int(parser(object)?.open_buffer(&buffer.0) as i32 as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- a comment -->\n<root a=\"1\" b=\"two\">\n  <child/>\n  <text>Hello &amp; bye</text>\n  <![CDATA[raw <stuff>]]>\n</root>\n";

    fn parser_for(source: &str) -> XmlParser {
        let mut parser = XmlParser::default();
        assert_eq!(parser.open_buffer(source.as_bytes()), Error::Ok);
        parser
    }

    fn name(value: GString) -> String {
        value.to_string()
    }

    #[test]
    fn walks_declaration_comment_elements_text_and_cdata() {
        let mut parser = parser_for(SAMPLE);
        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Unknown);
        assert!(name(parser.node_name()).starts_with("?xml"));

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Comment);
        assert_eq!(name(parser.node_name()), " a comment ");

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Element);
        assert_eq!(name(parser.node_name()), "root");
        assert!(!parser.is_empty());
        assert_eq!(parser.attribute_count(), 2);
        assert_eq!(name(parser.attribute_name(0)), "a");
        assert_eq!(name(parser.attribute_value(0)), "1");
        assert_eq!(name(parser.attribute_name(1)), "b");
        assert_eq!(name(parser.attribute_value(1)), "two");
        assert!(parser.has_attribute(&GString::from("a")));
        assert!(!parser.has_attribute(&GString::from("c")));
        assert_eq!(
            name(parser.get_named_attribute_value(&GString::from("b")).unwrap()),
            "two"
        );
        assert!(parser.get_named_attribute_value(&GString::from("c")).is_err());
        assert_eq!(
            name(parser.get_named_attribute_value_safe(&GString::from("c"))),
            ""
        );
        // `node_offset` is where the preceding text run began, not the '<'.
        assert_eq!(parser.node_offset(), SAMPLE.find("<root").unwrap() as u64 - 1);

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Text);
        assert_eq!(name(parser.node_data()), "\n  ");
        assert_eq!(name(parser.node_name()), "");

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Element);
        assert_eq!(name(parser.node_name()), "child");
        assert!(parser.is_empty());

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Text);

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(name(parser.node_name()), "text");
        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Text);
        assert_eq!(name(parser.node_data()), "Hello & bye");
        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::ElementEnd);
        assert_eq!(name(parser.node_name()), "text");

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Text);
        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Cdata);
        assert_eq!(name(parser.node_name()), "raw <stuff>");

        assert_eq!(parser.read(), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::ElementEnd);
        assert_eq!(name(parser.node_name()), "root");

        assert_eq!(parser.read(), Error::FileEof);
    }

    #[test]
    fn skip_section_stops_after_the_matching_end_tag() {
        let mut parser = parser_for(SAMPLE);
        while parser.node_type() != NodeType::Element {
            assert_eq!(parser.read(), Error::Ok);
        }
        assert_eq!(name(parser.node_name()), "root");
        parser.skip_section();
        assert_eq!(parser.node_type(), NodeType::ElementEnd);
        assert_eq!(name(parser.node_name()), "root");
        assert_eq!(parser.read(), Error::FileEof);
    }

    #[test]
    fn seek_reparses_from_the_requested_offset() {
        let mut parser = parser_for(SAMPLE);
        let offset = SAMPLE.find("<text>").unwrap() as u64;
        assert_eq!(parser.seek(offset), Error::Ok);
        assert_eq!(parser.node_type(), NodeType::Element);
        assert_eq!(name(parser.node_name()), "text");
        assert_eq!(parser.seek(SAMPLE.len() as u64), Error::FileEof);
    }

    #[test]
    fn current_line_tracks_newlines_and_empty_buffer_is_invalid() {
        let mut parser = parser_for(SAMPLE);
        for _ in 0..3 {
            parser.read();
        }
        assert!(parser.current_line() >= 2, "line {}", parser.current_line());
        let mut empty = XmlParser::default();
        assert_eq!(empty.open_buffer(&[]), Error::InvalidData);
    }
}
