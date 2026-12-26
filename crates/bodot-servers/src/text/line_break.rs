//! Line breaking over shaped character widths.
//!
//! The flag semantics and greedy loop follow `TextServer::shaped_text_get_line_breaks`
//! in `servers/text/text_server.cpp`; the break opportunities themselves come from
//! the Unicode Line Breaking Algorithm (`unicode-linebreak`), which is the same
//! data UAX #14 asks ICU for in `TextServerAdvanced::_shaped_text_update_breaks`.

use unicode_linebreak::{linebreaks, BreakOpportunity};
use unicode_segmentation::UnicodeSegmentation;

pub const BREAK_MANDATORY: u32 = 1 << 0;
pub const BREAK_WORD_BOUND: u32 = 1 << 1;
pub const BREAK_GRAPHEME_BOUND: u32 = 1 << 2;
pub const BREAK_ADAPTIVE: u32 = 1 << 3;
pub const BREAK_TRIM_EDGE_SPACES: u32 = 1 << 4;
pub const BREAK_TRIM_INDENT: u32 = 1 << 5;
pub const BREAK_TRIM_START_EDGE_SPACES: u32 = 1 << 6;
pub const BREAK_TRIM_END_EDGE_SPACES: u32 = 1 << 7;

/// `TextServer::LineBreakFlag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakFlags(pub u32);

impl BreakFlags {
    pub const DEFAULT: BreakFlags = BreakFlags(BREAK_MANDATORY | BREAK_WORD_BOUND);

    pub fn has(self, flag: u32) -> bool {
        self.0 & flag != 0
    }

    fn trims_start(self) -> bool {
        self.has(BREAK_TRIM_START_EDGE_SPACES) || self.has(BREAK_TRIM_EDGE_SPACES)
    }

    fn trims_end(self) -> bool {
        self.has(BREAK_TRIM_END_EDGE_SPACES) || self.has(BREAK_TRIM_EDGE_SPACES)
    }
}

impl Default for BreakFlags {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Greedily split `text` into character ranges no wider than `width`.
///
/// `widths` has one entry per character. `start` is a character offset, and the
/// returned ranges use the same unit, matching `PackedInt32Array` from Godot's
/// API.
pub fn break_lines(
    text: &str,
    widths: &[f64],
    width: f64,
    start: usize,
    flags: BreakFlags,
) -> Vec<(usize, usize)> {
    let n = widths.len();
    if n == 0 {
        return Vec::new();
    }
    let mut cursor = start.min(n);
    if cursor == n {
        return Vec::new();
    }

    let mut hard = vec![false; n + 1];
    let mut allowed = vec![false; n + 1];
    for (byte, opportunity) in linebreaks(text) {
        let char_index = text[..byte].chars().count();
        match opportunity {
            BreakOpportunity::Mandatory => {
                if byte > 0 && text[..byte].chars().next_back().is_some_and(is_hard_break) {
                    hard[char_index] = true;
                }
            }
            BreakOpportunity::Allowed => allowed[char_index] = true,
        }
    }

    let mut grapheme = vec![false; n + 1];
    if flags.has(BREAK_GRAPHEME_BOUND) {
        let mut chars = 0;
        for (_, cluster) in text.grapheme_indices(true) {
            chars += cluster.chars().count();
            grapheme[chars] = true;
        }
    }

    let mut prefix = Vec::with_capacity(n + 1);
    prefix.push(0.0);
    for value in widths {
        prefix.push(prefix.last().copied().unwrap_or(0.0) + value);
    }

    let (indent, indent_end) = if flags.has(BREAK_TRIM_INDENT) {
        let mut end = 0;
        let mut value = 0.0;
        for (index, ch) in text.chars().enumerate() {
            if !ch.is_whitespace() {
                break;
            }
            value += widths[index];
            end = index + 1;
        }
        (value.min(0.6 * width.max(0.0)), end)
    } else {
        (0.0, 0)
    };

    let mut lines = Vec::new();
    while cursor < n {
        let line_width = if cursor > indent_end {
            (width - indent).max(0.0)
        } else {
            width
        };
        let mut last_safe = None;
        let mut p = cursor;
        let mut end = None;
        while p < n {
            p += 1;
            if flags.has(BREAK_MANDATORY) && hard[p] {
                end = Some(p);
                break;
            }

            let used = prefix[p] - prefix[cursor];
            let overflow = line_width > 0.0 && used > line_width + f64::EPSILON;
            if overflow {
                if let Some(safe) = last_safe.filter(|safe| *safe > cursor) {
                    end = Some(safe);
                    break;
                }
                if flags.has(BREAK_ADAPTIVE) || flags.has(BREAK_GRAPHEME_BOUND) {
                    let mut q = p;
                    while q > cursor + 1 && prefix[q] - prefix[cursor] > line_width {
                        q -= 1;
                    }
                    if flags.has(BREAK_GRAPHEME_BOUND) {
                        while q > cursor + 1 && !grapheme[q] {
                            q -= 1;
                        }
                    }
                    end = Some(q);
                    break;
                }
            }

            if p < n {
                let safe = (flags.has(BREAK_WORD_BOUND) && allowed[p])
                    || (flags.has(BREAK_GRAPHEME_BOUND) && grapheme[p])
                    || (flags.has(BREAK_ADAPTIVE) && !flags.has(BREAK_WORD_BOUND));
                if safe {
                    last_safe = Some(p);
                }
            }
        }

        let mut line_end = end.unwrap_or(p).max(cursor + 1).min(n);
        let mut line_start = cursor;
        if flags.trims_start() {
            line_start = trim_start(text, line_start, line_end);
        }
        if flags.trims_end() {
            line_end = trim_end(text, line_start, line_end);
        }
        if line_start < line_end {
            lines.push((line_start, line_end));
        }
        cursor = end.unwrap_or(p).max(cursor + 1).min(n);
    }
    lines
}

fn is_hard_break(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}')
}

fn is_break_whitespace(ch: char) -> bool {
    ch.is_whitespace() || is_hard_break(ch)
}

fn trim_start(text: &str, mut start: usize, end: usize) -> usize {
    while start < end {
        let Some(ch) = text.chars().nth(start) else {
            break;
        };
        if !is_break_whitespace(ch) || ch == '\u{00ad}' {
            break;
        }
        start += 1;
    }
    start
}

fn trim_end(text: &str, start: usize, mut end: usize) -> usize {
    while end > start {
        let Some(ch) = text.chars().nth(end - 1) else {
            break;
        };
        if !is_break_whitespace(ch) || ch == '\u{00ad}' {
            break;
        }
        end -= 1;
    }
    end
}
