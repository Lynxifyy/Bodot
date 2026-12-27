//! `RichTextLabel`, formatted text with a compact item tree.
//!
//! Ported from `scene/gui/rich_text_label.cpp`. Upstream keeps a tree of style
//! and content items, parses BBCode into that tree, and lays out each paragraph
//! through `TextServer`. Bodot keeps the same item-tree shape and stack
//! semantics, but recomputes the line layout on demand from the current control
//! width instead of caching invalidated line buffers. That keeps the state
//! small and makes the result independent of a stale cache; the trade-off is
//! that repeated layout queries remeasure text.
//!
//! Textures, tables, custom effects and scrollbar widgets need the renderer and
//! theme layers. Their methods are absent from ClassDB and listed in the parity
//! manifest rather than returning values that claim support.

mod bbcode;
mod class;

pub use class::init_rich_text_label_class;

use bodot_core::math::Color;
use bodot_core::variant::Variant;
use bodot_servers::text::line_break::{
    BreakFlags, BREAK_ADAPTIVE, BREAK_MANDATORY, BREAK_TRIM_END_EDGE_SPACES,
    BREAK_TRIM_START_EDGE_SPACES, BREAK_WORD_BOUND,
};

use crate::gui_text;

pub const LIST_NUMBERS: i64 = 0;
pub const LIST_LETTERS: i64 = 1;
pub const LIST_ROMAN: i64 = 2;
pub const LIST_DOTS: i64 = 3;

pub const META_UNDERLINE_NEVER: i64 = 0;
pub const META_UNDERLINE_ALWAYS: i64 = 1;
pub const META_UNDERLINE_ON_HOVER: i64 = 2;

pub const MENU_COPY: i64 = 0;
pub const MENU_SELECT_ALL: i64 = 1;
pub const MENU_MAX: i64 = 2;

pub const UPDATE_TEXTURE: i64 = 1 << 0;
pub const UPDATE_SIZE: i64 = 1 << 1;
pub const UPDATE_COLOR: i64 = 1 << 2;
pub const UPDATE_ALIGNMENT: i64 = 1 << 3;
pub const UPDATE_REGION: i64 = 1 << 4;
pub const UPDATE_PAD: i64 = 1 << 5;
pub const UPDATE_TOOLTIP: i64 = 1 << 6;
pub const UPDATE_WIDTH_UNIT: i64 = 1 << 7;

pub const IMAGE_UNIT_PIXEL: i64 = 0;
pub const IMAGE_UNIT_PERCENT: i64 = 1;
pub const IMAGE_UNIT_EM: i64 = 2;

pub const RESOURCE_ACCESS_RESOURCES: i64 = 1 << 0;
pub const RESOURCE_ACCESS_USERDATA: i64 = 1 << 1;
pub const RESOURCE_ACCESS_FILESYSTEM: i64 = 1 << 2;
pub const RESOURCE_ACCESS_PIPE: i64 = 1 << 3;
pub const RESOURCE_ACCESS_NETWORK: i64 = 1 << 4;

pub const AUTOWRAP_OFF: i64 = 0;
pub const AUTOWRAP_ARBITRARY: i64 = 1;
pub const AUTOWRAP_WORD: i64 = 2;
pub const AUTOWRAP_WORD_SMART: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ItemKind {
    Root,
    Text(String),
    Newline,
    Image {
        alt: String,
    },
    Paragraph {
        alignment: i64,
    },
    Indent {
        level: i64,
    },
    List {
        level: i64,
        kind: i64,
        capitalize: bool,
        bullet: String,
    },
    Bold,
    BoldItalics,
    Italics,
    Mono,
    Normal,
    FontSize(i64),
    Color(Color),
    BgColor(Color),
    FgColor(Color),
    Underline(Color),
    Strikethrough(Color),
    OutlineColor(Color),
    OutlineSize(i64),
    Meta {
        data: Variant,
        underline: i64,
        tooltip: String,
    },
    Hint(String),
    Language(String),
    Context,
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub kind: ItemKind,
    pub parent: usize,
    pub children: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Style {
    pub bold: bool,
    pub italics: bool,
    pub mono: bool,
    pub font_size: i64,
    pub color: Color,
    pub bgcolor: Option<Color>,
    pub fgcolor: Option<Color>,
    pub underline: Option<Color>,
    pub strikethrough: Option<Color>,
    pub outline_color: Option<Color>,
    pub outline_size: i64,
    pub language: String,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            bold: false,
            italics: false,
            mono: false,
            font_size: gui_text::FONT_SIZE,
            color: Color::new(1.0, 1.0, 1.0, 1.0),
            bgcolor: None,
            fgcolor: None,
            underline: None,
            strikethrough: None,
            outline_color: None,
            outline_size: 0,
            language: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TextRun {
    pub text: String,
    pub style: Style,
}

#[derive(Clone, Debug)]
pub(crate) struct Paragraph {
    pub runs: Vec<TextRun>,
    pub alignment: i64,
    pub offset: usize,
}

impl Paragraph {
    fn text(&self) -> String {
        let mut text = String::new();
        for run in &self.runs {
            text.push_str(&run.text);
        }
        text
    }
}

#[derive(Clone, Debug)]
pub(crate) struct VisualLine {
    pub paragraph: usize,
    pub start: usize,
    pub end: usize,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct MetaSpan {
    pub start: usize,
    pub end: usize,
    pub data: Variant,
}

#[derive(Clone, Debug)]
pub struct RichTextLabelState {
    pub autowrap_mode: i64,
    pub autowrap_trim_flags: i64,
    pub bbcode_enabled: bool,
    pub clip_contents: bool,
    pub context_menu_enabled: bool,
    pub custom_effects: bodot_core::variant::Array,
    pub deselect_on_focus_loss: bool,
    pub drag_and_drop_selection: bool,
    pub fit_content: bool,
    pub focus_mode: i64,
    pub hint_underlined: bool,
    pub horizontal_alignment: i64,
    pub justification_flags: i64,
    pub language: String,
    pub maximum_font_size: i64,
    pub meta_underlined: bool,
    pub minimum_font_size: i64,
    pub progress_bar_delay: i64,
    pub resize_font_to_fit: bool,
    pub resource_access_flags: i64,
    pub scroll_active: bool,
    pub scroll_following: bool,
    pub scroll_following_visible_characters: bool,
    pub selection_enabled: bool,
    pub shortcut_keys_enabled: bool,
    pub structured_text_bidi_override: i64,
    pub structured_text_bidi_override_options: bodot_core::variant::Array,
    pub tab_size: i64,
    pub tab_stops: bodot_core::variant::PackedFloat32Array,
    pub text: String,
    pub text_direction: i64,
    pub threaded: bool,
    pub vertical_alignment: i64,
    pub visible_characters: i64,
    pub visible_characters_behavior: i64,
    pub visible_ratio: f64,
    pub selection_from: i64,
    pub selection_to: i64,
    pub hovered_meta: Option<Variant>,
    pub externally_modified: bool,
    pub(crate) items: Vec<Item>,
    pub(crate) current: usize,
    pub(crate) tag_stack: Vec<String>,
}

impl Default for RichTextLabelState {
    fn default() -> Self {
        Self {
            autowrap_mode: AUTOWRAP_WORD_SMART,
            autowrap_trim_flags: i64::from(
                BREAK_TRIM_START_EDGE_SPACES | BREAK_TRIM_END_EDGE_SPACES,
            ),
            bbcode_enabled: false,
            clip_contents: true,
            context_menu_enabled: false,
            custom_effects: bodot_core::variant::Array::new(),
            deselect_on_focus_loss: true,
            drag_and_drop_selection: true,
            fit_content: false,
            focus_mode: 3,
            hint_underlined: true,
            horizontal_alignment: 0,
            justification_flags: 163,
            language: String::new(),
            maximum_font_size: 60,
            meta_underlined: true,
            minimum_font_size: 10,
            progress_bar_delay: 1000,
            resize_font_to_fit: false,
            resource_access_flags: RESOURCE_ACCESS_RESOURCES | RESOURCE_ACCESS_USERDATA,
            scroll_active: true,
            scroll_following: false,
            scroll_following_visible_characters: false,
            selection_enabled: false,
            shortcut_keys_enabled: true,
            structured_text_bidi_override: 0,
            structured_text_bidi_override_options: bodot_core::variant::Array::new(),
            tab_size: 4,
            tab_stops: bodot_core::variant::PackedFloat32Array::new(),
            text: String::new(),
            text_direction: 0,
            threaded: false,
            vertical_alignment: 0,
            visible_characters: -1,
            visible_characters_behavior: 0,
            visible_ratio: 1.0,
            selection_from: -1,
            selection_to: -1,
            hovered_meta: None,
            externally_modified: false,
            items: vec![Item {
                kind: ItemKind::Root,
                parent: usize::MAX,
                children: Vec::new(),
            }],
            current: 0,
            tag_stack: Vec::new(),
        }
    }
}

impl RichTextLabelState {
    /// Replace the source text and rebuild the item tree.
    pub(crate) fn set_source(&mut self, source: String) {
        self.text = source;
        self.externally_modified = false;
        self.rebuild();
    }

    pub(crate) fn set_bbcode_enabled(&mut self, enabled: bool) {
        if self.bbcode_enabled == enabled {
            return;
        }
        self.bbcode_enabled = enabled;
        if !self.externally_modified {
            self.rebuild();
        }
    }

    fn rebuild(&mut self) {
        let source = self.text.clone();
        self.reset_tree();
        if self.bbcode_enabled {
            bbcode::parse_into(self, &source);
        } else {
            self.add_text_internal(&source);
        }
    }

    fn reset_tree(&mut self) {
        self.items.truncate(1);
        self.items[0].children.clear();
        self.current = 0;
        self.tag_stack.clear();
        self.selection_from = -1;
        self.selection_to = -1;
        self.hovered_meta = None;
    }

    /// Remove all content while keeping the source `text` property.
    pub(crate) fn clear(&mut self) {
        self.reset_tree();
        self.externally_modified = false;
    }

    pub(crate) fn add_text(&mut self, text: &str) {
        self.externally_modified = true;
        self.add_text_internal(text);
    }

    fn add_text_internal(&mut self, text: &str) {
        let normalized = text.replace("\r\n", "\n");
        let mut segment = String::new();
        for character in normalized.chars() {
            if character == '\n' {
                self.add_text_segment(&segment);
                segment.clear();
                self.add_newline();
            } else {
                segment.push(character);
            }
        }
        self.add_text_segment(&segment);
    }

    fn add_text_segment(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let current = self.current;
        if let Some(&last) = self.items[current].children.last() {
            if let ItemKind::Text(existing) = &mut self.items[last].kind {
                existing.push_str(text);
                return;
            }
        }
        self.append_item(ItemKind::Text(text.to_owned()));
    }

    pub(crate) fn newline(&mut self) {
        self.externally_modified = true;
        self.add_newline();
    }

    fn add_newline(&mut self) {
        self.append_item(ItemKind::Newline);
    }

    /// Insert a child under the current item without entering it.
    pub(crate) fn append_item(&mut self, kind: ItemKind) -> usize {
        let index = self.items.len();
        let parent = self.current;
        self.items.push(Item {
            kind,
            parent,
            children: Vec::new(),
        });
        self.items[parent].children.push(index);
        index
    }

    /// Insert a child under the current item and make it current.
    pub(crate) fn enter(&mut self, kind: ItemKind) -> usize {
        let index = self.append_item(kind);
        self.current = index;
        index
    }

    pub(crate) fn push_style(&mut self, kind: ItemKind) {
        self.externally_modified = true;
        self.enter(kind);
    }

    pub(crate) fn push_paragraph(&mut self, alignment: i64) {
        self.externally_modified = true;
        self.enter(ItemKind::Paragraph { alignment });
    }

    pub(crate) fn push_indent(&mut self, level: i64) {
        self.externally_modified = true;
        self.enter(ItemKind::Indent {
            level: level.max(0),
        });
    }

    pub(crate) fn push_list(&mut self, level: i64, kind: i64, capitalize: bool, bullet: String) {
        self.externally_modified = true;
        self.enter(ItemKind::List {
            level: level.max(0),
            kind,
            capitalize,
            bullet,
        });
    }

    pub(crate) fn push_context(&mut self) {
        self.externally_modified = true;
        self.enter(ItemKind::Context);
    }

    pub(crate) fn push_meta(&mut self, data: Variant, underline: i64, tooltip: String) {
        self.externally_modified = true;
        self.enter(ItemKind::Meta {
            data,
            underline,
            tooltip,
        });
    }

    pub(crate) fn push_hint(&mut self, description: String) {
        self.externally_modified = true;
        self.enter(ItemKind::Hint(description));
    }

    pub(crate) fn push_language(&mut self, language: String) {
        self.externally_modified = true;
        self.enter(ItemKind::Language(language));
    }

    /// Leave the current item. The root item cannot be left.
    pub(crate) fn pop(&mut self) {
        self.externally_modified = true;
        if self.current != 0 {
            self.current = self.items[self.current].parent;
        }
    }

    pub(crate) fn pop_all(&mut self) {
        self.externally_modified = true;
        self.current = 0;
    }

    pub(crate) fn pop_context(&mut self) {
        self.externally_modified = true;
        let mut index = self.current;
        while index != 0 {
            if matches!(self.items[index].kind, ItemKind::Context) {
                self.current = self.items[index].parent;
                return;
            }
            index = self.items[index].parent;
        }
        self.current = 0;
    }

    pub(crate) fn append_bbcode(&mut self, source: &str) {
        self.externally_modified = true;
        bbcode::parse_into(self, source);
    }

    pub(crate) fn parsed_text(&self) -> String {
        let mut text = String::new();
        self.collect_parsed_text(0, &mut text);
        text
    }

    fn collect_parsed_text(&self, index: usize, out: &mut String) {
        for &child in &self.items[index].children {
            match &self.items[child].kind {
                ItemKind::Text(text) => out.push_str(text),
                ItemKind::Newline => out.push('\n'),
                ItemKind::Image { .. } => out.push(' '),
                ItemKind::Indent { .. } | ItemKind::List { .. } => out.push('\t'),
                _ => self.collect_parsed_text(child, out),
            }
        }
    }

    pub(crate) fn total_character_count(&self) -> usize {
        let mut count = 0;
        self.collect_character_count(0, &mut count);
        count
    }

    fn collect_character_count(&self, index: usize, count: &mut usize) {
        for &child in &self.items[index].children {
            match &self.items[child].kind {
                ItemKind::Text(text) => *count += text.chars().count(),
                ItemKind::Newline | ItemKind::Image { .. } => *count += 1,
                ItemKind::Indent { .. } | ItemKind::List { .. } => {}
                _ => self.collect_character_count(child, count),
            }
        }
    }

    pub(crate) fn meta_spans(&self) -> Vec<MetaSpan> {
        let mut spans = Vec::new();
        let mut offset = 0;
        self.collect_meta_spans(0, &mut offset, &mut spans);
        spans
    }

    fn collect_meta_spans(&self, index: usize, offset: &mut usize, spans: &mut Vec<MetaSpan>) {
        for &child in &self.items[index].children {
            match &self.items[child].kind {
                ItemKind::Text(text) => *offset += text.chars().count(),
                ItemKind::Newline | ItemKind::Image { .. } => *offset += 1,
                ItemKind::Meta {
                    data,
                    underline: _,
                    tooltip: _,
                } => {
                    let start = *offset;
                    self.collect_meta_spans(child, offset, spans);
                    spans.push(MetaSpan {
                        start,
                        end: *offset,
                        data: data.clone(),
                    });
                }
                ItemKind::Indent { .. } | ItemKind::List { .. } => {}
                _ => self.collect_meta_spans(child, offset, spans),
            }
        }
    }

    fn break_flags(&self) -> BreakFlags {
        let mut flags = BREAK_MANDATORY;
        match self.autowrap_mode {
            AUTOWRAP_ARBITRARY => flags |= BREAK_ADAPTIVE,
            AUTOWRAP_WORD => flags |= BREAK_WORD_BOUND,
            AUTOWRAP_WORD_SMART => flags |= BREAK_WORD_BOUND | BREAK_ADAPTIVE,
            _ => {}
        }
        flags |= self.autowrap_trim_flags as u32;
        BreakFlags(flags)
    }

    pub(crate) fn paragraphs(&self) -> Vec<Paragraph> {
        let mut events = Vec::new();
        let style = Style::default();
        self.collect_layout_events(0, &style, &mut events);
        self.build_paragraphs(events)
    }

    fn collect_layout_events(&self, index: usize, style: &Style, events: &mut Vec<LayoutEvent>) {
        for &child in &self.items[index].children {
            match &self.items[child].kind {
                ItemKind::Text(text) => {
                    events.push(LayoutEvent::Text(text.clone(), style.clone()));
                }
                ItemKind::Newline => events.push(LayoutEvent::Break),
                ItemKind::Image { .. } => {
                    events.push(LayoutEvent::Text(" ".to_owned(), style.clone()));
                }
                ItemKind::Paragraph { alignment } => {
                    events.push(LayoutEvent::Paragraph(*alignment));
                    self.collect_layout_events(child, style, events);
                }
                ItemKind::Indent { .. } | ItemKind::List { .. } => {
                    events.push(LayoutEvent::Indent(style.clone()));
                }
                ItemKind::Bold => {
                    let mut nested = style.clone();
                    nested.bold = true;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::BoldItalics => {
                    let mut nested = style.clone();
                    nested.bold = true;
                    nested.italics = true;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Italics => {
                    let mut nested = style.clone();
                    nested.italics = true;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Mono => {
                    let mut nested = style.clone();
                    nested.mono = true;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Normal => {
                    self.collect_layout_events(child, &Style::default(), events);
                }
                ItemKind::FontSize(size) => {
                    let mut nested = style.clone();
                    nested.font_size = *size;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Color(color) | ItemKind::FgColor(color) => {
                    let mut nested = style.clone();
                    nested.color = *color;
                    nested.fgcolor = Some(*color);
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::BgColor(color) => {
                    let mut nested = style.clone();
                    nested.bgcolor = Some(*color);
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Underline(color) => {
                    let mut nested = style.clone();
                    nested.underline = Some(*color);
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Strikethrough(color) => {
                    let mut nested = style.clone();
                    nested.strikethrough = Some(*color);
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::OutlineColor(color) => {
                    let mut nested = style.clone();
                    nested.outline_color = Some(*color);
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::OutlineSize(size) => {
                    let mut nested = style.clone();
                    nested.outline_size = *size;
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Language(language) => {
                    let mut nested = style.clone();
                    nested.language = language.clone();
                    self.collect_layout_events(child, &nested, events);
                }
                ItemKind::Meta { .. } | ItemKind::Hint(_) | ItemKind::Context | ItemKind::Root => {
                    self.collect_layout_events(child, style, events);
                }
            }
        }
    }

    fn build_paragraphs(&self, events: Vec<LayoutEvent>) -> Vec<Paragraph> {
        let mut paragraphs = vec![Paragraph {
            runs: Vec::new(),
            alignment: self.horizontal_alignment,
            offset: 0,
        }];
        let mut content_offset = 0;
        let mut pending_alignment: Option<i64> = None;

        for event in events {
            match event {
                LayoutEvent::Paragraph(alignment) => pending_alignment = Some(alignment),
                LayoutEvent::Text(text, style) => {
                    self.resolve_pending(&mut paragraphs, &mut pending_alignment, content_offset);
                    content_offset += text.chars().count();
                    self.append_run(&mut paragraphs, text, style);
                }
                LayoutEvent::Indent(style) => {
                    self.resolve_pending(&mut paragraphs, &mut pending_alignment, content_offset);
                    self.append_run(&mut paragraphs, "\t".to_owned(), style);
                }
                LayoutEvent::Break => {
                    self.resolve_pending(&mut paragraphs, &mut pending_alignment, content_offset);
                    content_offset += 1;
                    let alignment = paragraphs
                        .last()
                        .map(|paragraph| paragraph.alignment)
                        .unwrap_or(self.horizontal_alignment);
                    paragraphs.push(Paragraph {
                        runs: Vec::new(),
                        alignment,
                        offset: content_offset,
                    });
                }
            }
        }
        paragraphs
    }

    fn resolve_pending(
        &self,
        paragraphs: &mut Vec<Paragraph>,
        pending: &mut Option<i64>,
        offset: usize,
    ) {
        let Some(alignment) = pending.take() else {
            return;
        };
        if paragraphs
            .last()
            .map(|paragraph| !paragraph.runs.is_empty())
            .unwrap_or(false)
        {
            paragraphs.push(Paragraph {
                runs: Vec::new(),
                alignment,
                offset,
            });
        } else if let Some(paragraph) = paragraphs.last_mut() {
            paragraph.alignment = alignment;
        }
    }

    fn append_run(&self, paragraphs: &mut [Paragraph], text: String, style: Style) {
        let Some(paragraph) = paragraphs.last_mut() else {
            return;
        };
        if let Some(last) = paragraph.runs.last_mut() {
            if last.style == style {
                last.text.push_str(&text);
                return;
            }
        }
        paragraph.runs.push(TextRun { text, style });
    }

    fn visible_limit(&self) -> Option<usize> {
        match self.visible_characters {
            amount if amount < 0 => None,
            amount => Some((amount as usize).min(self.total_character_count())),
        }
    }

    pub(crate) fn layout(&self, width: f32) -> Vec<VisualLine> {
        let limit = self.visible_limit();
        if limit == Some(0) {
            return Vec::new();
        }
        let paragraphs = self.paragraphs();
        let mut lines = Vec::new();
        let height = gui_text::line_height().max(1.0);
        let wrapped = self.autowrap_mode != AUTOWRAP_OFF && width > 0.0;
        let flags = self.break_flags();
        let mut remaining = limit;

        for (paragraph_index, paragraph) in paragraphs.iter().enumerate() {
            if remaining == Some(0) {
                break;
            }
            let full_text = paragraph.text();
            let length = full_text.chars().count();
            let take = remaining.map(|left| left.min(length)).unwrap_or(length);
            let text: String = full_text.chars().take(take).collect();
            let mut segment_start = 0;
            for segment in text.split('\r') {
                let segment_length = segment.chars().count();
                if wrapped && segment_length > 0 {
                    let ranges = gui_text::wrap_ranges(segment, width, flags);
                    if ranges.is_empty() {
                        lines.push(VisualLine {
                            paragraph: paragraph_index,
                            start: segment_start,
                            end: segment_start,
                            width: 0.0,
                            height,
                        });
                    } else {
                        for (start, end) in ranges {
                            let line_text = slice_chars(segment, start, end);
                            lines.push(VisualLine {
                                paragraph: paragraph_index,
                                start: segment_start + start,
                                end: segment_start + end,
                                width: gui_text::text_width(line_text),
                                height,
                            });
                        }
                    }
                } else {
                    lines.push(VisualLine {
                        paragraph: paragraph_index,
                        start: segment_start,
                        end: segment_start + segment_length,
                        width: gui_text::text_width(segment),
                        height,
                    });
                }
                segment_start += segment_length + 1;
            }
            if let Some(left) = remaining.as_mut() {
                *left = left.saturating_sub(take);
                if *left > 0 {
                    *left -= 1;
                }
            }
        }

        if lines.is_empty() && limit.is_none() {
            lines.push(VisualLine {
                paragraph: 0,
                start: 0,
                end: 0,
                width: 0.0,
                height,
            });
        }
        lines
    }

    pub(crate) fn content_width(&self, width: f32) -> f32 {
        self.layout(width)
            .iter()
            .map(|line| line.width)
            .fold(0.0, f32::max)
    }

    pub(crate) fn content_height(&self, width: f32) -> f32 {
        self.layout(width).iter().map(|line| line.height).sum()
    }

    pub(crate) fn line_at_char(&self, width: f32, character: usize) -> usize {
        let lines = self.layout(width);
        let paragraphs = self.paragraphs();
        for (index, line) in lines.iter().enumerate() {
            let paragraph_offset = paragraphs
                .get(line.paragraph)
                .map(|paragraph| paragraph.offset)
                .unwrap_or(0);
            if character <= paragraph_offset + line.end {
                return index;
            }
        }
        lines.len().saturating_sub(1)
    }

    pub(crate) fn paragraph_at_char(&self, character: usize) -> usize {
        let paragraphs = self.paragraphs();
        for (index, paragraph) in paragraphs.iter().enumerate() {
            let end = paragraph.offset + paragraph.text().chars().count();
            if character <= end {
                return index;
            }
        }
        paragraphs.len().saturating_sub(1)
    }

    pub(crate) fn line_offset(&self, width: f32, line: usize) -> f32 {
        let lines = self.layout(width);
        let height = lines.first().map(|line| line.height).unwrap_or(0.0);
        (line.min(lines.len().saturating_sub(1))) as f32 * height
    }

    pub(crate) fn paragraph_offset(&self, width: f32, paragraph: usize) -> f32 {
        let lines = self.layout(width);
        let height = lines.first().map(|line| line.height).unwrap_or(0.0);
        let before = lines
            .iter()
            .filter(|line| line.paragraph < paragraph)
            .count();
        before as f32 * height
    }

    pub(crate) fn char_at_position(&self, width: f32, x: f32, y: f32) -> Option<usize> {
        let lines = self.layout(width);
        let height = lines.first().map(|line| line.height).unwrap_or(1.0);
        let line_index = (y.max(0.0) / height).floor() as usize;
        let line = lines.get(line_index)?;
        let paragraphs = self.paragraphs();
        let paragraph = paragraphs.get(line.paragraph)?;
        let text = paragraph.text();
        let line_text = slice_chars(&text, line.start, line.end);
        let metrics = gui_text::measure(line_text);
        let mut column = 0;
        let mut accumulated = 0.0;
        for (index, char_width) in metrics.character_widths.iter().enumerate() {
            if accumulated + *char_width / 2.0 >= f64::from(x.max(0.0)) {
                column = index;
                break;
            }
            accumulated += *char_width;
            column = index + 1;
        }
        Some(paragraph.offset + line.start + column)
    }

    pub(crate) fn meta_at(&self, width: f32, x: f32, y: f32) -> Option<Variant> {
        let character = self.char_at_position(width, x, y)?;
        let spans = self.meta_spans();
        spans
            .iter()
            .rev()
            .find(|span| character >= span.start && character < span.end)
            .map(|span| span.data.clone())
    }

    pub(crate) fn selection_text(&self) -> String {
        let Some((from, to)) = self.selection_range() else {
            return String::new();
        };
        let text = self.parsed_text();
        slice_chars(&text, from, to).to_owned()
    }

    pub(crate) fn selection_range(&self) -> Option<(usize, usize)> {
        if self.selection_from < 0 || self.selection_to < 0 {
            return None;
        }
        let from = self.selection_from as usize;
        let to = self.selection_to as usize;
        Some((from.min(to), from.max(to)))
    }

    pub(crate) fn select_all(&mut self) {
        self.selection_from = 0;
        self.selection_to = self.total_character_count() as i64;
    }

    pub(crate) fn deselect(&mut self) {
        self.selection_from = -1;
        self.selection_to = -1;
    }
}

enum LayoutEvent {
    Text(String, Style),
    Indent(Style),
    Break,
    Paragraph(i64),
}

pub(crate) fn slice_chars(text: &str, start: usize, end: usize) -> &str {
    let start = char_to_byte(text, start);
    let end = char_to_byte(text, end);
    &text[start..end.max(start)]
}

pub(crate) fn char_to_byte(text: &str, column: usize) -> usize {
    text.char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}
