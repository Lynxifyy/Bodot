//! Shaped text buffers, mirroring `ShapedTextDataAdvanced` in
//! `modules/text_server_adv/text_server_adv.h` and `_shaped_text_add_string`
//! in `text_server_adv.cpp`.
//!
//! A buffer owns a sequence of spans. Each span keeps the font chain and size
//! that were current when `shaped_text_add_string` was called, so one buffer can
//! mix sizes and faces exactly like Godot's span list. Shaping is delegated to
//! `rustybuzz` (HarfBuzz's algorithm); advances and offsets are already scaled
//! to pixels here.

use std::sync::OnceLock;

use bodot_core::math::Vector2;
use bodot_core::object::Object;
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Dictionary, Variant};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use unicode_bidi::BidiInfo;

use super::font;

pub const DIRECTION_AUTO: i64 = 0;
pub const DIRECTION_LTR: i64 = 1;
pub const DIRECTION_RTL: i64 = 2;
pub const DIRECTION_INHERITED: i64 = 3;

/// One logical span added by `shaped_text_add_string`.
#[derive(Clone, Debug)]
pub struct Span {
    /// Character offsets into [`ShapedText::text`].
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub fonts: Vec<Rid>,
    pub font_size: i64,
    pub language: String,
}

/// One shaped glyph in visual order.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    /// Character range covered by the glyph's cluster.
    pub start: usize,
    pub end: usize,
    pub index: u32,
    pub advance: f64,
    pub offset: Vector2,
    pub font_rid: Rid,
    pub font_size: i64,
}

/// A mutable text buffer. All public getters call [`ShapedText::shape`] when the
/// span list changed, matching `ShapedTextDataAdvanced::valid`.
#[derive(Clone, Debug, Default)]
pub struct ShapedText {
    pub text: String,
    pub spans: Vec<Span>,
    pub glyphs: Vec<Glyph>,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub direction: i64,
    pub inferred_direction: i64,
    pub orientation: i64,
    pub dirty: bool,
}

impl ShapedText {
    pub fn clear(&mut self) {
        self.text.clear();
        self.spans.clear();
        self.glyphs.clear();
        self.width = 0.0;
        self.ascent = 0.0;
        self.descent = 0.0;
        self.dirty = false;
    }

    pub fn add_string(&mut self, text: &str, fonts: Vec<Rid>, font_size: i64, language: &str) {
        let start = self.text.chars().count();
        let end = start + text.chars().count();
        self.text.push_str(text);
        self.spans.push(Span {
            start,
            end,
            text: text.to_owned(),
            fonts,
            font_size,
            language: language.to_owned(),
        });
        self.dirty = true;
    }

    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    /// Shape every span and rebuild the glyph buffer. Safe to call repeatedly;
    /// only a dirty buffer does work.
    pub fn shape(&mut self) {
        if !self.dirty {
            return;
        }
        self.glyphs.clear();
        self.width = 0.0;
        self.ascent = 0.0;
        self.descent = 0.0;

        let inferred = infer_direction(&self.text);
        self.inferred_direction = inferred;
        let direction = match self.direction {
            DIRECTION_LTR => DIRECTION_LTR,
            DIRECTION_RTL => DIRECTION_RTL,
            DIRECTION_INHERITED => inferred,
            _ => inferred,
        };

        for span in &self.spans {
            if span.text.is_empty() {
                continue;
            }
            let Some(font_rid) = span
                .fonts
                .iter()
                .copied()
                .find(|rid| font::fonts().contains(*rid))
            else {
                continue;
            };
            let Some(font) = font::fonts().get(font_rid) else {
                continue;
            };
            let Some(face) = Face::from_slice(&font.data, font.face_index) else {
                continue;
            };

            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&span.text);
            buffer.set_direction(if direction == DIRECTION_RTL {
                Direction::RightToLeft
            } else {
                Direction::LeftToRight
            });
            let glyph_buffer = rustybuzz::shape(&face, &[], buffer);
            let infos = glyph_buffer.glyph_infos();
            let positions = glyph_buffer.glyph_positions();
            if infos.is_empty() {
                continue;
            }

            let mut clusters: Vec<u32> = infos.iter().map(|info| info.cluster).collect();
            clusters.sort_unstable();
            clusters.dedup();
            let scale = span.font_size as f64 / f64::from(face.units_per_em().max(1));
            let byte_to_char = byte_to_char_offsets(&span.text);

            for (info, position) in infos.iter().zip(positions) {
                let start = span.start + byte_to_char[info.cluster as usize];
                let logical = clusters.partition_point(|cluster| *cluster <= info.cluster);
                let end_byte = clusters
                    .get(logical)
                    .copied()
                    .unwrap_or(span.text.len() as u32);
                let end = span.start + byte_to_char[end_byte as usize];
                self.glyphs.push(Glyph {
                    start,
                    end: end.max(start + 1).min(span.end),
                    index: info.glyph_id,
                    advance: f64::from(position.x_advance) * scale,
                    offset: Vector2::new(
                        (f64::from(position.x_offset) * scale) as f32,
                        (f64::from(position.y_offset) * scale) as f32,
                    ),
                    font_rid,
                    font_size: span.font_size,
                });
                self.width += f64::from(position.x_advance) * scale;
            }

            self.ascent = self.ascent.max(font.ascent(span.font_size));
            self.descent = self.descent.max(font.descent(span.font_size));
        }

        self.dirty = false;
    }

    /// Width of each character, used by the line breaker. A glyph's advance is
    /// assigned to its first character; cluster boundaries are the only places
    /// where line breaking can occur.
    pub fn char_widths(&mut self) -> Vec<f64> {
        self.shape();
        let mut widths = vec![0.0; self.char_count()];
        for glyph in &self.glyphs {
            if let Some(width) = widths.get_mut(glyph.start) {
                *width += glyph.advance;
            }
        }
        widths
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    pub fn size(&mut self) -> Vector2 {
        self.shape();
        Vector2::new((self.width) as f32, (self.ascent + self.descent) as f32)
    }

    pub fn glyph_array(&mut self) -> Array {
        self.shape();
        let array = Array::new();
        for glyph in &self.glyphs {
            let dict = Dictionary::new();
            dict.insert(
                Variant::String(GString::from_utf8("start")),
                Variant::Int(glyph.start as i64),
            );
            dict.insert(
                Variant::String(GString::from_utf8("end")),
                Variant::Int(glyph.end as i64),
            );
            dict.insert(
                Variant::String(GString::from_utf8("repeat")),
                Variant::Int(1),
            );
            dict.insert(
                Variant::String(GString::from_utf8("count")),
                Variant::Int((glyph.end - glyph.start) as i64),
            );
            dict.insert(
                Variant::String(GString::from_utf8("flags")),
                Variant::Int(0),
            );
            dict.insert(
                Variant::String(GString::from_utf8("offset")),
                Variant::Vector2(glyph.offset),
            );
            dict.insert(
                Variant::String(GString::from_utf8("advance")),
                Variant::Float(glyph.advance),
            );
            dict.insert(
                Variant::String(GString::from_utf8("font_rid")),
                Variant::Rid(glyph.font_rid),
            );
            dict.insert(
                Variant::String(GString::from_utf8("font_size")),
                Variant::Int(glyph.font_size),
            );
            dict.insert(
                Variant::String(GString::from_utf8("index")),
                Variant::Int(i64::from(glyph.index)),
            );
            array.push_back(Variant::Dictionary(dict));
        }
        array
    }

    pub fn duplicate(&self) -> Self {
        self.clone()
    }

    pub fn set_direction(&mut self, direction: i64) {
        if self.direction != direction {
            self.direction = direction;
            self.dirty = true;
        }
    }

    pub fn set_orientation(&mut self, orientation: i64) {
        if self.orientation != orientation {
            self.orientation = orientation;
            self.dirty = true;
        }
    }
}

fn byte_to_char_offsets(text: &str) -> Vec<usize> {
    let mut offsets = vec![0; text.len() + 1];
    let mut chars = 0;
    for (byte, ch) in text.char_indices() {
        for slot in &mut offsets[byte..byte + ch.len_utf8()] {
            *slot = chars;
        }
        chars += 1;
        offsets[byte + ch.len_utf8()] = chars;
    }
    offsets
}

fn infer_direction(text: &str) -> i64 {
    let info = BidiInfo::new(text, None);
    match info.paragraphs.first() {
        Some(paragraph) if paragraph.level.is_rtl() => DIRECTION_RTL,
        _ => DIRECTION_LTR,
    }
}

/// Parse the fonts array passed to `shaped_text_add_string`.
pub fn font_rids(value: Option<&Variant>) -> Vec<Rid> {
    match value {
        Some(Variant::Array(array)) => (0..array.size())
            .filter_map(|index| array.get(index))
            .filter_map(|value| match value {
                Variant::Rid(rid) => Some(rid),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Register a shaped buffer in the global RID allocator.
static SHAPED: OnceLock<RidAllocator<ShapedText>> = OnceLock::new();

pub fn shaped_texts() -> &'static RidAllocator<ShapedText> {
    SHAPED.get_or_init(RidAllocator::new)
}

pub fn create_shaped_text() -> Rid {
    shaped_texts().allocate(ShapedText::default())
}

/// Helper used by tests and by callers that already hold an `Object` lock.
pub fn shaped_width(_object: &mut Object, rid: Rid) -> f64 {
    shaped_texts()
        .with_mut(rid, |text| {
            text.shape();
            text.width
        })
        .unwrap_or(0.0)
}
