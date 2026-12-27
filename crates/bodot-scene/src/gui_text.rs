//! Shared text measurement for GUI controls.
//!
//! `Label`, `LinkButton` and `TextEdit` need the same bundled fallback face and
//! the same UAX #14 line breaker until the theme system supplies per-control
//! fonts. Keeping the font registration here means the face is loaded once and
//! every control measures text with identical metrics.

use std::sync::OnceLock;

use bodot_core::rid::Rid;
use bodot_servers::text::font::{self, Font};
use bodot_servers::text::line_break::{break_lines, BreakFlags};
use bodot_servers::text::shaped;

const FONT_BYTES: &[u8] = include_bytes!("../assets/Inter_Regular.ttf");

pub(crate) const FONT_SIZE: i64 = 16;

static DEFAULT_FONT: OnceLock<Rid> = OnceLock::new();

pub(crate) fn default_font() -> Rid {
    *DEFAULT_FONT.get_or_init(|| {
        font::fonts().allocate(Font {
            data: FONT_BYTES.to_vec(),
            ..Font::default()
        })
    })
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Metrics {
    pub character_widths: Vec<f64>,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
}

impl Metrics {
    pub(crate) fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

pub(crate) fn measure(text: &str) -> Metrics {
    if text.is_empty() {
        let font = font::fonts().get(default_font());
        return Metrics {
            ascent: font.as_ref().map(|f| f.ascent(FONT_SIZE)).unwrap_or(0.0),
            descent: font.as_ref().map(|f| f.descent(FONT_SIZE)).unwrap_or(0.0),
            ..Metrics::default()
        };
    }
    let rid = shaped::create_shaped_text();
    let metrics = shaped::shaped_texts()
        .with_mut(rid, |state| {
            state.add_string(text, vec![default_font()], FONT_SIZE, "en");
            let widths = state.char_widths();
            Metrics {
                character_widths: widths,
                width: state.width,
                ascent: state.ascent,
                descent: state.descent,
            }
        })
        .unwrap_or_default();
    shaped::shaped_texts().free(rid);
    metrics
}

pub(crate) fn text_width(text: &str) -> f32 {
    measure(text).width as f32
}

pub(crate) fn line_height() -> f32 {
    let font = font::fonts().get(default_font());
    font.as_ref()
        .map(|f| (f.ascent(FONT_SIZE) + f.descent(FONT_SIZE)) as f32)
        .unwrap_or(0.0)
}

/// Split one paragraph into character ranges that fit `width`.
///
/// Returns one range for the whole paragraph when wrapping is disabled or the
/// available width is not positive. Empty text yields an empty range.
pub(crate) fn wrap_ranges(text: &str, width: f32, flags: BreakFlags) -> Vec<(usize, usize)> {
    let length = text.chars().count();
    if length == 0 {
        return Vec::new();
    }
    if width <= 0.0 {
        return vec![(0, length)];
    }
    let metrics = measure(text);
    let ranges = break_lines(text, &metrics.character_widths, f64::from(width), 0, flags);
    if ranges.is_empty() {
        vec![(0, length)]
    } else {
        ranges
    }
}
