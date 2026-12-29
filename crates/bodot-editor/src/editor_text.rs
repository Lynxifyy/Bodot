//! Shaped editor text and a compact glyph atlas.
//!
//! Upstream reference: `modules/text_server_adv/text_server_adv.cpp`
//! (`_font_draw_glyph`) and `scene/resources/font.cpp` (`Font::draw_char`).
//! Godot shapes with HarfBuzz, rasterizes glyphs into shelf-packed textures and
//! submits one `canvas_item_add_texture_rect_region` per visible glyph. Bodot
//! keeps the same stages: TextServer supplies shaped glyph indices and
//! advances, `fontdue` rasterizes coverage into an RGBA atlas, and
//! [`TextRun`] carries both the shaped metrics and the atlas pixels needed to
//! draw the run. The atlas is cached for the lifetime of the editor.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use bodot_core::math::{Color, Rect2, Vector2};
use bodot_core::rid::Rid;
use bodot_scene::gui_text;
use bodot_servers::rendering::gpu_storage;
use bodot_servers::text::shaped;

const ATLAS_WIDTH: u32 = 512;
const ATLAS_INITIAL_HEIGHT: u32 = 64;
const ATLAS_PADDING: u32 = 1;
const MAX_ATLAS_HEIGHT: u32 = 4096;

/// One placed glyph in a shaped run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextGlyph {
    pub glyph_index: u32,
    /// Quad in viewport pixels, relative to the run origin.
    pub rect: Rect2,
    /// Source rectangle in atlas pixels.
    pub uv: Rect2,
    pub advance: f32,
}

/// A shaped line with both layout metrics and drawable glyph quads.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub font_size: i64,
    pub color: Color,
    pub width: f32,
    pub height: f32,
    pub ascent: f32,
    pub glyphs: Vec<TextGlyph>,
}

impl TextRun {
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Moves the run to its final origin after it was shaped at `Vector2::ZERO`
    /// so callers can centre it using its measured width and height.
    pub fn translated(mut self, delta: Vector2) -> Self {
        for glyph in &mut self.glyphs {
            glyph.rect.position += delta;
        }
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct AtlasGlyph {
    uv: Rect2,
    xmin: i32,
    ymin: i32,
    width: f32,
    height: f32,
}

struct GlyphAtlas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    glyphs: HashMap<(u16, i64), AtlasGlyph>,
    shelf_x: u32,
    shelf_y: u32,
    shelf_height: u32,
    texture: Option<Rid>,
    dirty: bool,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self {
            width: ATLAS_WIDTH,
            height: ATLAS_INITIAL_HEIGHT,
            pixels: vec![0; (ATLAS_WIDTH * ATLAS_INITIAL_HEIGHT * 4) as usize],
            glyphs: HashMap::new(),
            shelf_x: ATLAS_PADDING,
            shelf_y: ATLAS_PADDING,
            shelf_height: 0,
            texture: None,
            dirty: true,
        }
    }
}

impl GlyphAtlas {
    fn glyph(&mut self, font: &fontdue::Font, glyph_index: u32, size: i64) -> Option<AtlasGlyph> {
        let index = u16::try_from(glyph_index).ok()?;
        if index >= font.glyph_count() {
            return None;
        }
        let key = (index, size);
        if let Some(glyph) = self.glyphs.get(&key) {
            return Some(*glyph);
        }
        let (metrics, bitmap) = font.rasterize_indexed(index, size as f32);
        let width = metrics.width as u32;
        let height = metrics.height as u32;
        let mut uv = Rect2::from_xywh(0.0, 0.0, 0.0, 0.0);
        if width > 0 && height > 0 {
            if self.shelf_x + width + ATLAS_PADDING > self.width {
                self.shelf_y += self.shelf_height + ATLAS_PADDING;
                self.shelf_x = ATLAS_PADDING;
                self.shelf_height = 0;
            }
            if self.shelf_y + height + ATLAS_PADDING > self.height {
                let required = self.shelf_y + height + ATLAS_PADDING;
                if required > MAX_ATLAS_HEIGHT {
                    return None;
                }
                self.grow(required.next_power_of_two().min(MAX_ATLAS_HEIGHT));
            }
            let x = self.shelf_x;
            let y = self.shelf_y;
            self.blit(x, y, width, height, &bitmap);
            uv = Rect2::from_xywh(x as f32, y as f32, width as f32, height as f32);
            self.shelf_x += width + ATLAS_PADDING;
            self.shelf_height = self.shelf_height.max(height);
            self.dirty = true;
        }
        let glyph = AtlasGlyph {
            uv,
            xmin: metrics.xmin,
            ymin: metrics.ymin,
            width: metrics.width as f32,
            height: metrics.height as f32,
        };
        self.glyphs.insert(key, glyph);
        Some(glyph)
    }

    fn blit(&mut self, x: u32, y: u32, width: u32, height: u32, coverage: &[u8]) {
        for row in 0..height {
            for column in 0..width {
                let source = (row * width + column) as usize;
                let target = (((y + row) * self.width + x + column) * 4) as usize;
                let alpha = coverage.get(source).copied().unwrap_or(0);
                self.pixels[target..target + 4].copy_from_slice(&[255, 255, 255, alpha]);
            }
        }
    }

    fn grow(&mut self, height: u32) {
        if height <= self.height {
            return;
        }
        if let Some(texture) = self.texture.take() {
            gpu_storage::texture_2d_free(texture);
        }
        let mut pixels = vec![0; (self.width * height * 4) as usize];
        let old_bytes = (self.height * 4) as usize;
        pixels[..old_bytes].copy_from_slice(&self.pixels[..old_bytes]);
        self.pixels = pixels;
        self.height = height;
        self.dirty = true;
    }

    fn ensure_texture(&mut self) -> Option<Rid> {
        if !self.dirty {
            return self.texture;
        }
        let uploaded = match self.texture {
            Some(texture) => {
                gpu_storage::texture_2d_update(texture, self.width, self.height, &self.pixels)
                    .map(|_| texture)
            }
            None => gpu_storage::texture_2d_create(self.width, self.height, &self.pixels),
        };
        match uploaded {
            Ok(texture) => {
                self.texture = Some(texture);
                self.dirty = false;
                Some(texture)
            }
            Err(_) => None,
        }
    }
}

fn atlas() -> &'static Mutex<GlyphAtlas> {
    static ATLAS: OnceLock<Mutex<GlyphAtlas>> = OnceLock::new();
    ATLAS.get_or_init(|| Mutex::new(GlyphAtlas::default()))
}

fn raster_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        let settings = fontdue::FontSettings {
            collection_index: 0,
            scale: 40.0,
            load_substitutions: false,
        };
        fontdue::Font::from_bytes(gui_text::default_font_data(), settings).ok()
    })
    .as_ref()
}

/// Shapes `text` at `font_size` and returns glyphs positioned relative to
/// `origin`. Glyph rasterization happens lazily in the shared atlas, so two
/// runs with the same characters reuse the same pixels.
pub fn shape_text(text: &str, origin: Vector2, font_size: i64, color: Color) -> TextRun {
    let Some(font) = raster_font() else {
        return TextRun {
            text: text.to_owned(),
            font_size,
            color,
            width: 0.0,
            height: 0.0,
            ascent: 0.0,
            glyphs: Vec::new(),
        };
    };
    let rid = shaped::create_shaped_text();
    let shaped_run = shaped::shaped_texts().with_mut(rid, |state| {
        state.add_string(text, vec![gui_text::default_font()], font_size, "en");
        state.shape();
        (
            state.glyphs.clone(),
            state.width as f32,
            state.ascent as f32,
            state.descent as f32,
        )
    });
    shaped::shaped_texts().free(rid);
    let Some((shaped_glyphs, width, ascent, descent)) = shaped_run else {
        return TextRun {
            text: text.to_owned(),
            font_size,
            color,
            width: 0.0,
            height: 0.0,
            ascent: 0.0,
            glyphs: Vec::new(),
        };
    };

    let baseline = origin.y + ascent;
    let mut pen_x = origin.x;
    let mut glyphs = Vec::new();
    {
        let mut atlas = atlas().lock().unwrap_or_else(|e| e.into_inner());
        for glyph in shaped_glyphs {
            let advance = glyph.advance as f32;
            if let Some(placed) = atlas.glyph(font, glyph.index, font_size) {
                if placed.width > 0.0 && placed.height > 0.0 {
                    let x = pen_x + glyph.offset.x + placed.xmin as f32;
                    let y = baseline - (placed.ymin as f32 + placed.height);
                    glyphs.push(TextGlyph {
                        glyph_index: glyph.index,
                        rect: Rect2::from_xywh(x, y, placed.width, placed.height),
                        uv: placed.uv,
                        advance,
                    });
                }
            }
            pen_x += advance;
        }
    }
    TextRun {
        text: text.to_owned(),
        font_size,
        color,
        width,
        height: ascent + descent,
        ascent,
        glyphs,
    }
}

/// Returns the atlas texture, uploading or updating it when new glyphs were
/// rasterized. `None` means no Vulkan device is available; shaped metadata is
/// still valid and is what headless tests assert.
pub fn atlas_texture() -> Option<Rid> {
    atlas()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .ensure_texture()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaped_run_has_real_glyphs_and_measurements() {
        let run = shape_text("Inspector", Vector2::new(10.0, 20.0), 16, Color::WHITE);
        assert_eq!(run.text, "Inspector");
        assert!(run.width > 30.0);
        assert!(run.height > 10.0);
        assert_eq!(run.glyph_count(), 9);
        assert!(run.glyphs.iter().all(|glyph| glyph.advance > 0.0));
        assert!(run
            .glyphs
            .windows(2)
            .all(|pair| { pair[0].rect.position.x <= pair[1].rect.position.x }));
    }

    #[test]
    fn growing_the_atlas_preserves_existing_pixels() {
        let mut atlas = GlyphAtlas::default();
        atlas.pixels[..4].copy_from_slice(&[1, 2, 3, 4]);
        let old_width = atlas.width;
        atlas.grow(256);
        assert_eq!(atlas.height, 256);
        assert_eq!(&atlas.pixels[..4], &[1, 2, 3, 4]);
        assert_eq!(atlas.pixels.len(), (old_width * 256 * 4) as usize);
    }

    #[test]
    fn atlas_reuses_glyphs_for_repeated_runs() {
        let _guard = crate::test_serial();
        let first = shape_text("RenderingServer", Vector2::ZERO, 16, Color::WHITE);
        let second = shape_text("RenderingServer", Vector2::ZERO, 16, Color::WHITE);
        assert_eq!(first.glyphs, second.glyphs);
        assert!(first.glyph_count() > 8);
    }
}
