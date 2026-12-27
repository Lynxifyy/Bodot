//! BBCode parser for `RichTextLabel`.
//!
//! Mirrors the tag handling in `scene/gui/rich_text_label.cpp`: text between
//! tags is appended to the current item, opening tags enter a typed item and
//! push a matching tag name, and a closing tag only pops when it matches the
//! innermost name. Unknown or mismatched tags stay visible as literal text.

use bodot_core::math::Color;
use bodot_core::string::GString;
use bodot_core::variant::Variant;

use super::{
    ItemKind, RichTextLabelState, META_UNDERLINE_ALWAYS, META_UNDERLINE_NEVER,
    META_UNDERLINE_ON_HOVER,
};

pub(crate) fn parse_into(state: &mut RichTextLabelState, source: &str) {
    let bbcode = source.replace("\r\n", "\n");
    let mut pos = 0;

    while pos < bbcode.len() {
        let Some(relative) = bbcode[pos..].find('[') else {
            state.add_text_internal(&bbcode[pos..]);
            break;
        };
        let brk_pos = pos + relative;
        state.add_text_internal(&bbcode[pos..brk_pos]);

        let Some(close) = find_unquoted(&bbcode, ']', brk_pos + 1) else {
            state.add_text_internal(&bbcode[brk_pos..]);
            break;
        };
        let tag = &bbcode[brk_pos + 1..close];

        if let Some(name) = tag.strip_prefix('/') {
            close_tag(state, name.trim());
            pos = close + 1;
            continue;
        }

        if tag.is_empty() {
            state.add_text_internal("[");
            pos = brk_pos + 1;
            continue;
        }

        if tag == "lb" {
            state.add_text_internal("[");
        } else if tag == "rb" {
            state.add_text_internal("]");
        } else if tag == "br" {
            state.add_text_internal("\r");
        } else if tag == "b" {
            open(state, ItemKind::Bold, "b");
        } else if tag == "i" {
            open(state, ItemKind::Italics, "i");
        } else if tag == "code" {
            open(state, ItemKind::Mono, "code");
        } else if tag == "u" {
            open(state, ItemKind::Underline(transparent()), "u");
        } else if tag.starts_with("u ") {
            let options = options(tag);
            open(
                state,
                ItemKind::Underline(option_color(&options, "color", transparent())),
                "u",
            );
        } else if tag == "s" {
            open(state, ItemKind::Strikethrough(transparent()), "s");
        } else if tag.starts_with("s ") {
            let options = options(tag);
            open(
                state,
                ItemKind::Strikethrough(option_color(&options, "color", transparent())),
                "s",
            );
        } else if tag.starts_with("color=") {
            let color =
                Color::from_string(&unquote(&value_of(tag)), Color::new(1.0, 1.0, 1.0, 1.0));
            open(state, ItemKind::Color(color), "color");
        } else if tag.starts_with("bgcolor=") {
            let color =
                Color::from_string(&unquote(&value_of(tag)), Color::new(1.0, 1.0, 1.0, 1.0));
            open(state, ItemKind::BgColor(color), "bgcolor");
        } else if tag.starts_with("fgcolor=") {
            let color =
                Color::from_string(&unquote(&value_of(tag)), Color::new(1.0, 1.0, 1.0, 1.0));
            open(state, ItemKind::FgColor(color), "fgcolor");
        } else if tag.starts_with("font_size=") {
            open(
                state,
                ItemKind::FontSize(value_of(tag).parse().unwrap_or(16)),
                "font_size",
            );
        } else if tag.starts_with("outline_color=") {
            let color =
                Color::from_string(&unquote(&value_of(tag)), Color::new(1.0, 1.0, 1.0, 1.0));
            open(state, ItemKind::OutlineColor(color), "outline_color");
        } else if tag.starts_with("outline_size=") {
            open(
                state,
                ItemKind::OutlineSize(value_of(tag).parse().unwrap_or(0)),
                "outline_size",
            );
        } else if tag == "center" {
            open(state, ItemKind::Paragraph { alignment: 1 }, "center");
        } else if tag == "right" {
            open(state, ItemKind::Paragraph { alignment: 2 }, "right");
        } else if tag == "fill" {
            open(state, ItemKind::Paragraph { alignment: 3 }, "fill");
        } else if tag == "left" {
            open(state, ItemKind::Paragraph { alignment: 0 }, "left");
        } else if tag == "p" {
            open(state, ItemKind::Paragraph { alignment: 0 }, "p");
        } else if tag.starts_with("p ") {
            let options = options(tag);
            let alignment = match options
                .iter()
                .find(|(key, _)| key == "align")
                .map(|(_, value)| value.as_str())
            {
                Some("center") | Some("c") => 1,
                Some("right") | Some("r") => 2,
                Some("fill") | Some("f") => 3,
                _ => 0,
            };
            open(state, ItemKind::Paragraph { alignment }, "p");
        } else if tag == "ul" {
            open(
                state,
                ItemKind::List {
                    level: 1,
                    kind: super::LIST_DOTS,
                    capitalize: false,
                    bullet: "•".to_owned(),
                },
                "ul",
            );
        } else if tag.starts_with("ul bullet=") {
            let bullet = unquote(&value_of(tag));
            open(
                state,
                ItemKind::List {
                    level: 1,
                    kind: super::LIST_DOTS,
                    capitalize: false,
                    bullet,
                },
                "ul",
            );
        } else if tag == "ol" || tag == "ol type=1" || tag == "ol type=a" {
            open(state, list(1, false), "ol");
        } else if tag == "ol type=A" {
            open(state, list(1, true), "ol");
        } else if tag == "ol type=i" {
            open(state, list(2, false), "ol");
        } else if tag == "ol type=I" {
            open(state, list(2, true), "ol");
        } else if tag == "indent" {
            open(state, ItemKind::Indent { level: 1 }, "indent");
        } else if tag.starts_with("lang=") {
            open(state, ItemKind::Language(unquote(&value_of(tag))), "lang");
        } else if tag.starts_with("hint=") {
            open(state, ItemKind::Hint(unquote(&value_of(tag))), "hint");
        } else if tag == "url" {
            let end = bbcode[close + 1..]
                .find('[')
                .map(|index| close + 1 + index)
                .unwrap_or(bbcode.len());
            let url = unquote(bbcode[close + 1..end].trim());
            state.push_meta(
                Variant::String(GString::from_utf8(&url)),
                META_UNDERLINE_ALWAYS,
                String::new(),
            );
            state.tag_stack.push("url".to_owned());
            state.add_text_internal(&url);
            pos = end;
            continue;
        } else if tag.starts_with("url=") {
            let url = unquote(&value_of(tag));
            state.push_meta(
                Variant::String(GString::from_utf8(&url)),
                META_UNDERLINE_ALWAYS,
                String::new(),
            );
            state.tag_stack.push("url".to_owned());
        } else if tag.starts_with("url ") {
            let options = options(tag);
            let url = options
                .iter()
                .find(|(key, _)| key == "href")
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            let underline = options
                .iter()
                .find(|(key, _)| key == "underline")
                .map(|(_, value)| match value.as_str() {
                    "never" => META_UNDERLINE_NEVER,
                    "hover" => META_UNDERLINE_ON_HOVER,
                    _ => META_UNDERLINE_ALWAYS,
                })
                .unwrap_or(META_UNDERLINE_ALWAYS);
            let tooltip = options
                .iter()
                .find(|(key, _)| key == "tooltip")
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            state.push_meta(
                Variant::String(GString::from_utf8(&url)),
                underline,
                tooltip,
            );
            state.tag_stack.push("url".to_owned());
        } else if tag.starts_with("img") {
            let end = bbcode[close + 1..]
                .find("[/img]")
                .map(|index| close + 1 + index)
                .unwrap_or(bbcode.len());
            let alt = bbcode[close + 1..end].to_owned();
            state.append_item(ItemKind::Image { alt });
            pos = end
                + if end < bbcode.len() {
                    "[/img]".len()
                } else {
                    0
                };
            continue;
        } else if tag.starts_with("char=") {
            if let Some(character) = u32::from_str_radix(&value_of(tag), 16)
                .ok()
                .and_then(char::from_u32)
            {
                state.add_text_internal(&character.to_string());
            }
        } else if let Some(character) = unicode_tag(tag) {
            state.add_text_internal(&character.to_string());
        } else {
            // Upstream keeps the opening bracket and lets the rest of the tag
            // flow through as ordinary text.
            state.add_text_internal("[");
            pos = brk_pos + 1;
            continue;
        }

        pos = close + 1;
    }
}

fn close_tag(state: &mut RichTextLabelState, name: &str) {
    if state.tag_stack.last().map(String::as_str) == Some(name) {
        state.tag_stack.pop();
        state.pop();
    } else {
        state.add_text_internal(&format!("[/{name}]"));
    }
}

fn open(state: &mut RichTextLabelState, kind: ItemKind, name: &str) {
    state.enter(kind);
    state.tag_stack.push(name.to_owned());
}

fn list(kind: i64, capitalize: bool) -> ItemKind {
    ItemKind::List {
        level: 1,
        kind,
        capitalize,
        bullet: "•".to_owned(),
    }
}

fn transparent() -> Color {
    Color::new(0.0, 0.0, 0.0, 0.0)
}

fn value_of(tag: &str) -> String {
    tag.split_once('=')
        .map(|(_, value)| value.to_owned())
        .unwrap_or_default()
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').trim_matches('\'').to_owned()
}

fn option_color(options: &[(String, String)], name: &str, fallback: Color) -> Color {
    options
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| Color::from_string(&unquote(value), fallback))
        .unwrap_or(fallback)
}

fn options(tag: &str) -> Vec<(String, String)> {
    split_unquoted(tag, ' ')
        .into_iter()
        .skip(1)
        .filter_map(|part| {
            let (key, value) = part.split_once('=')?;
            Some((key.to_owned(), unquote(value)))
        })
        .collect()
}

fn unicode_tag(tag: &str) -> Option<char> {
    match tag {
        "lrm" => Some('\u{200e}'),
        "rlm" => Some('\u{200f}'),
        "lre" => Some('\u{202a}'),
        "rle" => Some('\u{202b}'),
        "lro" => Some('\u{202d}'),
        "rlo" => Some('\u{202e}'),
        "pdf" => Some('\u{202c}'),
        "alm" => Some('\u{061c}'),
        "lri" => Some('\u{2066}'),
        "rli" => Some('\u{2027}'),
        "fsi" => Some('\u{2068}'),
        "pdi" => Some('\u{2069}'),
        "zwj" => Some('\u{200d}'),
        "zwnj" => Some('\u{200c}'),
        "wj" => Some('\u{2060}'),
        "shy" => Some('\u{00ad}'),
        _ => None,
    }
}

fn find_unquoted(source: &str, needle: char, from: usize) -> Option<usize> {
    let mut single = false;
    let mut double = false;
    for (index, character) in source.char_indices().skip_while(|(index, _)| *index < from) {
        if double {
            if character == '"' {
                double = false;
            }
        } else if single {
            if character == '\'' {
                single = false;
            }
        } else if character == '"' {
            double = true;
        } else if character == '\'' {
            single = true;
        } else if character == needle {
            return Some(index);
        }
    }
    None
}

fn split_unquoted(source: &str, needle: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0;
    while let Some(end) = find_unquoted(source, needle, start) {
        if end > start {
            parts.push(source[start..end].to_owned());
        }
        start = end + 1;
    }
    if start < source.len() {
        parts.push(source[start..].to_owned());
    }
    parts
}
