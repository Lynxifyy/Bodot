//! Font faces and metrics, mirroring `modules/text_server_adv/text_server_adv.cpp`
//! (`FontAdvanced`, `_ensure_cache_for_size`, `_font_get_ascent`,
//! `_font_get_glyph_advance`) on top of `ttf-parser`.
//!
//! Godot caches metrics per requested size in 26.6 fixed point. Bodot keeps the
//! same public behavior but stores explicit per-size overrides and derives the
//! rest from the font's design units, which is exact for scalable faces.

use std::collections::HashMap;
use std::sync::OnceLock;

use bodot_core::math::{Vector2, Vector2i};
use bodot_core::rid::{Rid, RidAllocator};
use rustybuzz::ttf_parser::{fonts_in_collection, name_id, Face, GlyphId};

/// A font resource. `data` is the raw TTF/OTF (or collection) bytes.
#[derive(Clone, Debug)]
pub struct Font {
    pub data: Vec<u8>,
    pub face_index: u32,
    pub name: String,
    pub style_name: String,
    pub embolden: f64,
    pub fixed_size: i64,
    pub fixed_size_scale_mode: i64,
    pub antialiasing: i64,
    pub ascent: HashMap<i64, f64>,
    pub descent: HashMap<i64, f64>,
    pub kerning: HashMap<(i64, i64, i64), Vector2>,
    pub underline_position: HashMap<i64, f64>,
    pub underline_thickness: HashMap<i64, f64>,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            face_index: 0,
            name: String::new(),
            style_name: String::new(),
            embolden: 0.0,
            fixed_size: 0,
            fixed_size_scale_mode: 0,
            antialiasing: 1,
            ascent: HashMap::new(),
            descent: HashMap::new(),
            kerning: HashMap::new(),
            underline_position: HashMap::new(),
            underline_thickness: HashMap::new(),
        }
    }
}

impl Font {
    pub fn face(&self) -> Option<Face<'_>> {
        if self.data.is_empty() {
            return None;
        }
        Face::parse(&self.data, self.face_index).ok()
    }

    /// Number of faces in the source file. Empty or malformed data has none,
    /// matching upstream's invalid-font behavior.
    pub fn face_count(&self) -> i64 {
        if self.data.is_empty() {
            return 0;
        }
        fonts_in_collection(&self.data).unwrap_or(1) as i64
    }

    fn units_per_em(face: &Face<'_>) -> f64 {
        f64::from(face.units_per_em().max(1))
    }

    /// Requested size after applying Godot's integer-only fixed-size rounding.
    /// The other fixed-size modes keep scaling continuously from design units,
    /// so they need no special case in the metric formulas.
    fn effective_size(&self, size: i64) -> f64 {
        if self.fixed_size > 0 && self.fixed_size_scale_mode == 1 {
            let steps = (size as f64 / self.fixed_size as f64).round();
            (steps * self.fixed_size as f64).max(1.0)
        } else {
            size as f64
        }
    }

    pub fn ascent(&self, size: i64) -> f64 {
        if let Some(value) = self.ascent.get(&size) {
            return *value;
        }
        self.face()
            .map(|face| {
                f64::from(face.ascender()) * self.effective_size(size) / Self::units_per_em(&face)
            })
            .unwrap_or(0.0)
    }

    pub fn descent(&self, size: i64) -> f64 {
        if let Some(value) = self.descent.get(&size) {
            return *value;
        }
        self.face()
            .map(|face| {
                -f64::from(face.descender()) * self.effective_size(size) / Self::units_per_em(&face)
            })
            .unwrap_or(0.0)
    }

    pub fn line_gap(&self, size: i64) -> f64 {
        self.face()
            .map(|face| {
                f64::from(face.line_gap()) * self.effective_size(size) / Self::units_per_em(&face)
            })
            .unwrap_or(0.0)
    }

    pub fn underline_position(&self, size: i64) -> f64 {
        if let Some(value) = self.underline_position.get(&size) {
            return *value;
        }
        self.face()
            .and_then(|face| {
                face.underline_metrics().map(|metrics| {
                    f64::from(metrics.position) * self.effective_size(size)
                        / Self::units_per_em(&face)
                })
            })
            .unwrap_or(0.0)
    }

    pub fn underline_thickness(&self, size: i64) -> f64 {
        if let Some(value) = self.underline_thickness.get(&size) {
            return *value;
        }
        self.face()
            .and_then(|face| {
                face.underline_metrics().map(|metrics| {
                    f64::from(metrics.thickness) * self.effective_size(size)
                        / Self::units_per_em(&face)
                })
            })
            .unwrap_or(0.0)
    }

    pub fn glyph_index(&self, ch: char) -> i64 {
        self.face()
            .and_then(|face| face.glyph_index(ch))
            .map(|id| i64::from(id.0))
            .unwrap_or(0)
    }

    pub fn char_from_glyph_index(&self, glyph: i64) -> i64 {
        let Some(face) = self.face() else {
            return 0;
        };
        let target = GlyphId(glyph as u16);
        (0..=0xffffu32)
            .filter_map(char::from_u32)
            .find(|ch| face.glyph_index(*ch) == Some(target))
            .map(|ch| i64::from(ch as u32))
            .unwrap_or(0)
    }

    pub fn glyph_advance(&self, size: i64, glyph: i64) -> Vector2 {
        let Some(face) = self.face() else {
            return Vector2::ZERO;
        };
        let units = f64::from(face.glyph_hor_advance(GlyphId(glyph as u16)).unwrap_or(0));
        let size = self.effective_size(size);
        let mut advance = units * size / Self::units_per_em(&face);
        if self.embolden != 0.0 {
            advance += self.embolden * size / 4096.0;
        }
        Vector2::new(advance as f32, 0.0)
    }

    pub fn kerning(&self, size: i64, pair: Vector2i) -> Vector2 {
        if let Some(value) = self
            .kerning
            .get(&(size, i64::from(pair.x), i64::from(pair.y)))
        {
            return *value;
        }
        let Some(face) = self.face() else {
            return Vector2::ZERO;
        };
        let left = GlyphId(pair.x as u16);
        let right = GlyphId(pair.y as u16);
        let Some(kern) = face.tables().kern else {
            return Vector2::ZERO;
        };
        for subtable in kern.subtables {
            if !subtable.horizontal || subtable.has_state_machine {
                continue;
            }
            if let Some(value) = subtable.glyphs_kerning(left, right) {
                let kerning =
                    f64::from(value) * self.effective_size(size) / Self::units_per_em(&face);
                return Vector2::new(kerning as f32, 0.0);
            }
        }
        Vector2::ZERO
    }

    pub fn has_char(&self, ch: char) -> bool {
        self.face().and_then(|face| face.glyph_index(ch)).is_some()
    }

    pub fn set_data(&mut self, data: Vec<u8>) {
        self.data = data;
        // Parsing here validates the face selection and drops sizes that no
        // longer describe the loaded file.
        self.face_index = self
            .face_index
            .min(self.face_count().saturating_sub(1) as u32);
        self.ascent.clear();
        self.descent.clear();
        self.kerning.clear();
        let (name, style_name) = if let Some(face) = self.face() {
            (
                face.names()
                    .get(name_id::FAMILY)
                    .and_then(|name| name.to_string())
                    .unwrap_or_default(),
                face.names()
                    .get(name_id::SUBFAMILY)
                    .and_then(|name| name.to_string())
                    .unwrap_or_default(),
            )
        } else {
            (String::new(), String::new())
        };
        self.name = name;
        self.style_name = style_name;
    }
}

static FONTS: OnceLock<RidAllocator<Font>> = OnceLock::new();

pub fn fonts() -> &'static RidAllocator<Font> {
    FONTS.get_or_init(RidAllocator::new)
}

pub fn create_font() -> Rid {
    fonts().allocate(Font::default())
}

pub fn create_linked_variation(font: Rid) -> Rid {
    let copy = fonts().get(font).unwrap_or_default();
    fonts().allocate(copy)
}
