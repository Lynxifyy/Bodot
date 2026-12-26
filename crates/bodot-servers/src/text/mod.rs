//! Text server: font metrics, shaping and Unicode line breaking.
//!
//! Upstream splits this work between `servers/text/text_server.cpp` (line
//! breaking over shaped glyphs) and `modules/text_server_adv/text_server_adv.cpp`
//! (FreeType metrics plus HarfBuzz shaping). Bodot keeps the same split in typed
//! Rust modules: [`font`] owns faces and metrics, [`shaped`] owns spans and glyph
//! runs, [`line_break`] owns UAX #14 opportunities and the greedy wrapper, and
//! [`class`] exposes the `TextServer` singleton.
//!
//! Current deviations are recorded in `PARITY_LOG.md`: font fallback across a
//! chain picks the first valid face instead of retrying per character, OpenType
//! feature dictionaries are accepted but not applied, and mixed-direction text
//! is shaped in paragraph direction without visual BiDi reordering.

pub mod class;
pub mod font;
pub mod line_break;
pub mod shaped;

pub use class::init_text_server_classes;

#[cfg(test)]
mod tests;
