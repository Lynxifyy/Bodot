//! `LineEdit`, a single-line text field.
//!
//! The public surface follows `scene/gui/line_edit.cpp` and
//! `scene/gui/line_edit.h`: edit mode, selection, undo/redo, grapheme-aware
//! caret movement, IME composition, password masking and the context-menu
//! actions. Text is stored as UTF-8, while every public column is a character
//! index, matching Godot's `String` columns.
//!
//! Font metrics come from the same shaping stack as `TextServer`
//! (`bodot_servers::text`). There is no theme system yet, so the default face is
//! the bundled Inter Regular at 16 px; caret and selection geometry use real
//! shaped advances rather than a synthetic character width.

use std::sync::OnceLock;

use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, signal, ClassInfo, Object, ObjectDb,
    ObjectId, PropertyDef, PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Variant, VariantType};
use bodot_servers::text::font::{self, Font};
use bodot_servers::text::shaped;
use unicode_segmentation::UnicodeSegmentation;

use crate::control::ControlState;

const FONT_BYTES: &[u8] = include_bytes!("../assets/Inter_Regular.ttf");
const FONT_SIZE: i64 = 16;

pub const MENU_CUT: i64 = 0;
pub const MENU_COPY: i64 = 1;
pub const MENU_PASTE: i64 = 2;
pub const MENU_CLEAR: i64 = 3;
pub const MENU_SELECT_ALL: i64 = 4;
pub const MENU_UNDO: i64 = 5;
pub const MENU_REDO: i64 = 6;
pub const MENU_SUBMENU_TEXT_DIR: i64 = 7;
pub const MENU_DIR_INHERITED: i64 = 8;
pub const MENU_DIR_AUTO: i64 = 9;
pub const MENU_DIR_LTR: i64 = 10;
pub const MENU_DIR_RTL: i64 = 11;
pub const MENU_DISPLAY_UCC: i64 = 12;
pub const MENU_SUBMENU_INSERT_UCC: i64 = 13;
pub const MENU_INSERT_LRM: i64 = 14;
pub const MENU_INSERT_RLM: i64 = 15;
pub const MENU_INSERT_LRE: i64 = 16;
pub const MENU_INSERT_RLE: i64 = 17;
pub const MENU_INSERT_LRO: i64 = 18;
pub const MENU_INSERT_RLO: i64 = 19;
pub const MENU_INSERT_PDF: i64 = 20;
pub const MENU_INSERT_ALM: i64 = 21;
pub const MENU_INSERT_LRI: i64 = 22;
pub const MENU_INSERT_RLI: i64 = 23;
pub const MENU_INSERT_FSI: i64 = 24;
pub const MENU_INSERT_PDI: i64 = 25;
pub const MENU_INSERT_ZWJ: i64 = 26;
pub const MENU_INSERT_ZWNJ: i64 = 27;
pub const MENU_INSERT_WJ: i64 = 28;
pub const MENU_INSERT_SHY: i64 = 29;
pub const MENU_EMOJI_AND_SYMBOL: i64 = 30;
pub const MENU_MAX: i64 = 31;

pub const KEYBOARD_TYPE_DEFAULT: i64 = 0;
pub const KEYBOARD_TYPE_MULTILINE: i64 = 1;
pub const KEYBOARD_TYPE_NUMBER: i64 = 2;
pub const KEYBOARD_TYPE_NUMBER_DECIMAL: i64 = 3;
pub const KEYBOARD_TYPE_PHONE: i64 = 4;
pub const KEYBOARD_TYPE_EMAIL_ADDRESS: i64 = 5;
pub const KEYBOARD_TYPE_PASSWORD: i64 = 6;
pub const KEYBOARD_TYPE_URL: i64 = 7;

pub const EXPAND_MODE_ORIGINAL_SIZE: i64 = 0;
pub const EXPAND_MODE_FIT_TO_TEXT: i64 = 1;
pub const EXPAND_MODE_FIT_TO_LINE_EDIT: i64 = 2;

#[derive(Clone, Debug, Default)]
struct EditSnapshot {
    text: String,
    caret: usize,
    selection: (usize, usize, bool),
    scroll_offset: f64,
}

#[derive(Clone, Debug)]
pub struct LineEditState {
    pub text: String,
    pub placeholder: String,
    pub caret: usize,
    pub selection_begin: usize,
    pub selection_end: usize,
    pub selection_enabled: bool,
    pub max_length: usize,
    pub editable: bool,
    pub editing: bool,
    pub secret: bool,
    pub secret_character: String,
    pub ime_text: String,
    pub scroll_offset: f64,
    pub alignment: i64,
    pub text_direction: i64,
    pub language: String,
    pub placeholder_alignment: i64,
    pub backspace_deletes_composite: bool,
    pub caret_blink: bool,
    pub caret_blink_interval: f64,
    pub caret_force_displayed: bool,
    pub caret_mid_grapheme: bool,
    pub clear_button_enabled: bool,
    pub context_menu_enabled: bool,
    pub deselect_on_focus_loss: bool,
    pub drag_and_drop_selection: bool,
    pub draw_control_chars: bool,
    pub emoji_menu_enabled: bool,
    pub expand_to_text_length: bool,
    pub flat: bool,
    pub focus_mode: i64,
    pub mouse_default_cursor_shape: i64,
    pub icon_expand_mode: i64,
    pub keep_editing_on_text_submit: bool,
    pub middle_mouse_paste: bool,
    pub right_icon: Option<u64>,
    pub right_icon_scale: f64,
    pub select_all_on_focus: bool,
    pub selecting_enabled: bool,
    pub shortcut_keys_enabled: bool,
    pub structured_text_bidi_override: i64,
    pub structured_text_bidi_override_options: Array,
    pub virtual_keyboard_enabled: bool,
    pub virtual_keyboard_show_on_focus: bool,
    pub virtual_keyboard_type: i64,
    pub clipboard: String,
    pub menu: Option<u64>,
    undo: Vec<EditSnapshot>,
    redo: Vec<EditSnapshot>,
}

impl Default for LineEditState {
    fn default() -> Self {
        Self {
            text: String::new(),
            placeholder: String::new(),
            caret: 0,
            selection_begin: 0,
            selection_end: 0,
            selection_enabled: false,
            max_length: 0,
            editable: true,
            editing: false,
            secret: false,
            secret_character: "•".to_owned(),
            ime_text: String::new(),
            scroll_offset: 0.0,
            alignment: 0,
            text_direction: 0,
            language: String::new(),
            placeholder_alignment: 0,
            backspace_deletes_composite: false,
            caret_blink: false,
            caret_blink_interval: 0.65,
            caret_force_displayed: false,
            caret_mid_grapheme: false,
            clear_button_enabled: false,
            context_menu_enabled: true,
            deselect_on_focus_loss: true,
            drag_and_drop_selection: true,
            draw_control_chars: false,
            emoji_menu_enabled: true,
            expand_to_text_length: false,
            flat: false,
            focus_mode: 2,
            mouse_default_cursor_shape: 1,
            icon_expand_mode: 0,
            keep_editing_on_text_submit: false,
            middle_mouse_paste: true,
            right_icon: None,
            right_icon_scale: 1.0,
            select_all_on_focus: false,
            selecting_enabled: true,
            shortcut_keys_enabled: true,
            structured_text_bidi_override: 0,
            structured_text_bidi_override_options: Array::new(),
            virtual_keyboard_enabled: true,
            virtual_keyboard_show_on_focus: true,
            virtual_keyboard_type: 0,
            clipboard: String::new(),
            menu: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl LineEditState {
    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    pub fn display_text(&self) -> String {
        if self.secret {
            let mask = self.secret_character.chars().next().unwrap_or(' ');
            std::iter::repeat_n(mask, self.char_count()).collect()
        } else {
            self.text.clone()
        }
    }

    /// Shaped caret position in pixels.
    pub fn caret_x(&self) -> f32 {
        let display = self.display_text();
        let prefix: String = display.chars().take(self.caret).collect();
        text_width(&prefix)
    }

    /// Shaped selection edges in pixels, `None` when nothing is selected.
    pub fn selection_bounds(&self) -> Option<(f32, f32)> {
        if !self.selection_enabled || self.selection_begin == self.selection_end {
            return None;
        }
        let display = self.display_text();
        let begin: String = display.chars().take(self.selection_begin).collect();
        let end: String = display.chars().take(self.selection_end).collect();
        Some((text_width(&begin), text_width(&end)))
    }

    fn selected_range(&self) -> Option<(usize, usize)> {
        (self.selection_enabled && self.selection_begin < self.selection_end)
            .then_some((self.selection_begin, self.selection_end))
    }

    fn snapshot(&self) -> EditSnapshot {
        EditSnapshot {
            text: self.text.clone(),
            caret: self.caret,
            selection: (
                self.selection_begin,
                self.selection_end,
                self.selection_enabled,
            ),
            scroll_offset: self.scroll_offset,
        }
    }

    fn restore(&mut self, snapshot: EditSnapshot) {
        self.text = snapshot.text;
        self.caret = snapshot.caret;
        (
            self.selection_begin,
            self.selection_end,
            self.selection_enabled,
        ) = snapshot.selection;
        self.scroll_offset = snapshot.scroll_offset;
    }

    fn push_undo(&mut self) {
        self.undo.push(self.snapshot());
        self.redo.clear();
    }

    fn clear_selection(&mut self) {
        self.selection_begin = 0;
        self.selection_end = 0;
        self.selection_enabled = false;
    }
}

static DEFAULT_FONT: OnceLock<bodot_core::rid::Rid> = OnceLock::new();

fn default_font() -> bodot_core::rid::Rid {
    *DEFAULT_FONT.get_or_init(|| {
        font::fonts().allocate(Font {
            data: FONT_BYTES.to_vec(),
            ..Font::default()
        })
    })
}

pub(crate) fn text_width(text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let rid = shaped::create_shaped_text();
    let width = shaped::shaped_texts()
        .with_mut(rid, |state| {
            state.add_string(text, vec![default_font()], FONT_SIZE, "en");
            state.shape();
            state.width as f32
        })
        .unwrap_or(0.0);
    shaped::shaped_texts().free(rid);
    width
}

fn byte_index(text: &str, column: usize) -> usize {
    text.char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn grapheme_start(text: &str, column: usize) -> usize {
    let mut offset = 0;
    for grapheme in text.graphemes(true) {
        if offset + grapheme.chars().count() >= column {
            return offset;
        }
        offset += grapheme.chars().count();
    }
    text.chars().count()
}

fn insert_at(state: &mut LineEditState, insertion: &str) -> (bool, Option<String>) {
    if !state.editable {
        return (false, None);
    }

    let (start, end) = state.selected_range().unwrap_or((state.caret, state.caret));
    let retained = state.char_count().saturating_sub(end - start);
    let available = state.max_length.checked_sub(retained).unwrap_or(usize::MAX);
    let mut accepted = insertion.to_owned();
    let mut rejected = None;
    if state.max_length > 0 && insertion.chars().count() > available {
        rejected = Some(insertion.chars().skip(available).collect());
        accepted = insertion.chars().take(available).collect();
    }

    let prefix = &state.text[..byte_index(&state.text, start)];
    let suffix = &state.text[byte_index(&state.text, end)..];
    let updated = format!("{prefix}{accepted}{suffix}");
    if updated == state.text && !state.selection_enabled {
        return (false, rejected);
    }

    state.push_undo();
    state.text = updated;
    state.caret = start + accepted.chars().count();
    state.clear_selection();
    (true, rejected)
}

fn delete_range(state: &mut LineEditState, from: usize, to: usize) -> bool {
    if !state.editable {
        return false;
    }
    let limit = state.char_count();
    let from = from.min(limit);
    let to = to.min(limit);
    if from >= to {
        return false;
    }

    state.push_undo();
    let start_bytes = byte_index(&state.text, from);
    let end_bytes = byte_index(&state.text, to);
    state.text.replace_range(start_bytes..end_bytes, "");
    state.caret = match state.caret {
        caret if caret <= from => caret,
        caret if caret < to => from,
        caret => caret - (to - from),
    };
    state.clear_selection();
    true
}

fn reset_text(state: &mut LineEditState, text: String) {
    state.text = text;
    state.caret = 0;
    state.scroll_offset = 0.0;
    state.clear_selection();
    state.undo.clear();
    state.redo.clear();
}

fn refresh_scroll(object: &mut Object) {
    let width = object
        .state::<ControlState>()
        .map(|control| control.size_cache.x)
        .unwrap_or(0.0);
    let Some(state) = object.state::<LineEditState>() else {
        return;
    };
    let display = state.display_text();
    let total = text_width(&display);
    let caret = state.caret_x();
    let average = total / display.chars().count().max(1) as f32;
    let offset = if width > 0.0 && caret > width {
        f64::from((caret - width) / average.max(1.0))
    } else {
        0.0
    };
    if let Some(state) = object.state_mut::<LineEditState>() {
        state.scroll_offset = offset;
    }
}

fn state_of(object: &Object) -> Result<&LineEditState, String> {
    object
        .state::<LineEditState>()
        .ok_or_else(|| "LineEdit is missing its state".to_owned())
}

fn state_mut(object: &mut Object) -> Result<&mut LineEditState, String> {
    object
        .state_mut::<LineEditState>()
        .ok_or_else(|| "LineEdit is missing its state".to_owned())
}

fn arg_string(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        Some(Variant::StringName(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

fn emit_text_changed(object: &mut Object, changed: bool, rejected: Option<String>) {
    if let Some(substring) = rejected {
        let _ = object.emit_signal(
            "text_change_rejected",
            &[Variant::String(GString::from_utf8(&substring))],
        );
    }
    if changed {
        let text = state_of(object)
            .map(|state| state.text.clone())
            .unwrap_or_default();
        let _ = object.emit_signal(
            "text_changed",
            &[Variant::String(GString::from_utf8(&text))],
        );
    }
}

fn value_string(value: &Variant) -> String {
    match value {
        Variant::String(text) => text.to_string(),
        Variant::StringName(name) => name.to_string(),
        _ => String::new(),
    }
}

fn g_text(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &state_of(object).map(|s| s.text.clone()).unwrap_or_default(),
    ))
}

fn s_text(object: &mut Object, value: Variant) {
    let requested = value_string(&value);
    let (text, rejected) = {
        let state = state_of(object).map(|state| state.max_length).unwrap_or(0);
        if state > 0 && requested.chars().count() > state {
            (
                requested.chars().take(state).collect::<String>(),
                Some(requested.chars().skip(state).collect::<String>()),
            )
        } else {
            (requested, None)
        }
    };
    if let Ok(state) = state_mut(object) {
        reset_text(state, text);
    }
    refresh_scroll(object);
    emit_text_changed(object, false, rejected);
}

fn g_placeholder(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &state_of(object)
            .map(|s| s.placeholder.clone())
            .unwrap_or_default(),
    ))
}

fn s_placeholder(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.placeholder = value_string(&value);
    }
}

fn g_caret_column(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.caret as i64).unwrap_or(0))
}

fn s_caret_column(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.caret = value.as_int().max(0) as usize;
        state.caret = state.caret.min(state.char_count());
    }
    refresh_scroll(object);
}

fn g_max_length(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.max_length as i64).unwrap_or(0))
}

fn s_max_length(object: &mut Object, value: Variant) {
    let requested = value.as_int();
    if requested < 0 {
        return;
    }
    let rejected = {
        let Ok(state) = state_mut(object) else {
            return;
        };
        state.max_length = requested as usize;
        if state.max_length > 0 && state.char_count() > state.max_length {
            let accepted: String = state.text.chars().take(state.max_length).collect();
            let rejected: String = state.text.chars().skip(state.max_length).collect();
            reset_text(state, accepted);
            Some(rejected)
        } else {
            None
        }
    };
    refresh_scroll(object);
    emit_text_changed(object, false, rejected);
}

fn g_editable(object: &Object) -> Variant {
    Variant::Bool(state_of(object).map(|s| s.editable).unwrap_or(true))
}

fn s_editable(object: &mut Object, value: Variant) {
    let editable = value.as_bool();
    let toggled = {
        let Ok(state) = state_mut(object) else {
            return;
        };
        state.editable = editable;
        if !editable && state.editing {
            state.editing = false;
            true
        } else {
            false
        }
    };
    if toggled {
        let _ = object.emit_signal("editing_toggled", &[Variant::Bool(false)]);
    }
}

fn g_secret(object: &Object) -> Variant {
    Variant::Bool(state_of(object).map(|s| s.secret).unwrap_or(false))
}

fn s_secret(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.secret = value.as_bool();
    }
}

fn g_secret_character(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &state_of(object)
            .map(|s| s.secret_character.clone())
            .unwrap_or_default(),
    ))
}

fn s_secret_character(object: &mut Object, value: Variant) {
    let text = value_string(&value);
    let character = text.chars().next().unwrap_or(' ');
    if let Ok(state) = state_mut(object) {
        state.secret_character = character.to_string();
    }
}

fn g_alignment(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.alignment).unwrap_or(0))
}

fn s_alignment(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.alignment = value.as_int();
    }
}

fn g_text_direction(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.text_direction).unwrap_or(0))
}

fn s_text_direction(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.text_direction = value.as_int();
    }
}

fn g_language(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &state_of(object)
            .map(|s| s.language.clone())
            .unwrap_or_default(),
    ))
}

fn s_language(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.language = value_string(&value);
    }
}

fn g_right_icon(object: &Object) -> Variant {
    match state_of(object).ok().and_then(|state| state.right_icon) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_right_icon(object: &mut Object, value: Variant) {
    let icon = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Ok(state) = state_mut(object) {
        state.right_icon = icon;
    }
}

fn g_bidi_options(object: &Object) -> Variant {
    Variant::Array(
        state_of(object)
            .map(|state| state.structured_text_bidi_override_options.clone())
            .unwrap_or_default(),
    )
}

fn s_bidi_options(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::Array(options)) = (state_mut(object), value) {
        state.structured_text_bidi_override_options = options;
    }
}

fn g_backspace_composite(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.backspace_deletes_composite)
            .unwrap_or(false),
    )
}
fn s_backspace_composite(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.backspace_deletes_composite = value.as_bool();
    }
}
fn g_caret_blink(object: &Object) -> Variant {
    Variant::Bool(state_of(object).map(|s| s.caret_blink).unwrap_or(false))
}
fn s_caret_blink(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.caret_blink = value.as_bool();
    }
}
fn g_caret_blink_interval(object: &Object) -> Variant {
    Variant::Float(
        state_of(object)
            .map(|s| s.caret_blink_interval)
            .unwrap_or(0.65),
    )
}
fn s_caret_blink_interval(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.caret_blink_interval = value.as_float();
    }
}
fn g_caret_force_displayed(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.caret_force_displayed)
            .unwrap_or(false),
    )
}
fn s_caret_force_displayed(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.caret_force_displayed = value.as_bool();
    }
}
fn g_caret_mid_grapheme(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.caret_mid_grapheme)
            .unwrap_or(false),
    )
}
fn s_caret_mid_grapheme(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.caret_mid_grapheme = value.as_bool();
    }
}
fn g_clear_button(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.clear_button_enabled)
            .unwrap_or(false),
    )
}
fn s_clear_button(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.clear_button_enabled = value.as_bool();
    }
}
fn g_context_menu(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.context_menu_enabled)
            .unwrap_or(true),
    )
}
fn s_context_menu(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.context_menu_enabled = value.as_bool();
    }
}
fn g_deselect_on_focus_loss(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.deselect_on_focus_loss)
            .unwrap_or(true),
    )
}
fn s_deselect_on_focus_loss(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.deselect_on_focus_loss = value.as_bool();
    }
}
fn g_drag_and_drop(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.drag_and_drop_selection)
            .unwrap_or(true),
    )
}
fn s_drag_and_drop(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.drag_and_drop_selection = value.as_bool();
    }
}
fn g_draw_control_chars(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.draw_control_chars)
            .unwrap_or(false),
    )
}
fn s_draw_control_chars(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.draw_control_chars = value.as_bool();
    }
}
fn g_emoji_menu(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.emoji_menu_enabled)
            .unwrap_or(true),
    )
}
fn s_emoji_menu(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.emoji_menu_enabled = value.as_bool();
    }
}
fn g_expand_to_text(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.expand_to_text_length)
            .unwrap_or(false),
    )
}
fn s_expand_to_text(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.expand_to_text_length = value.as_bool();
    }
}
fn g_flat(object: &Object) -> Variant {
    Variant::Bool(state_of(object).map(|s| s.flat).unwrap_or(false))
}
fn s_flat(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.flat = value.as_bool();
    }
}
fn g_focus_mode(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.focus_mode).unwrap_or(2))
}
fn s_focus_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.focus_mode = value.as_int();
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.focus_mode = value.as_int();
    }
}
fn g_cursor_shape(object: &Object) -> Variant {
    Variant::Int(
        state_of(object)
            .map(|s| s.mouse_default_cursor_shape)
            .unwrap_or(1),
    )
}
fn s_cursor_shape(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.mouse_default_cursor_shape = value.as_int();
    }
}
fn g_icon_expand_mode(object: &Object) -> Variant {
    Variant::Int(state_of(object).map(|s| s.icon_expand_mode).unwrap_or(0))
}
fn s_icon_expand_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.icon_expand_mode = value.as_int();
    }
}
fn g_keep_editing(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.keep_editing_on_text_submit)
            .unwrap_or(false),
    )
}
fn s_keep_editing(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.keep_editing_on_text_submit = value.as_bool();
    }
}
fn g_middle_mouse(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.middle_mouse_paste)
            .unwrap_or(true),
    )
}
fn s_middle_mouse(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.middle_mouse_paste = value.as_bool();
    }
}
fn g_right_icon_scale(object: &Object) -> Variant {
    Variant::Float(state_of(object).map(|s| s.right_icon_scale).unwrap_or(1.0))
}
fn s_right_icon_scale(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.right_icon_scale = value.as_float();
    }
}
fn g_select_all_on_focus(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.select_all_on_focus)
            .unwrap_or(false),
    )
}
fn s_select_all_on_focus(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.select_all_on_focus = value.as_bool();
    }
}
fn g_selecting(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.selecting_enabled)
            .unwrap_or(true),
    )
}
fn s_selecting(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.selecting_enabled = value.as_bool();
    }
}
fn g_shortcut(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.shortcut_keys_enabled)
            .unwrap_or(true),
    )
}
fn s_shortcut(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.shortcut_keys_enabled = value.as_bool();
    }
}
fn g_bidi_override(object: &Object) -> Variant {
    Variant::Int(
        state_of(object)
            .map(|s| s.structured_text_bidi_override)
            .unwrap_or(0),
    )
}
fn s_bidi_override(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.structured_text_bidi_override = value.as_int();
    }
}
fn g_vk_enabled(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.virtual_keyboard_enabled)
            .unwrap_or(true),
    )
}
fn s_vk_enabled(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.virtual_keyboard_enabled = value.as_bool();
    }
}
fn g_vk_on_focus(object: &Object) -> Variant {
    Variant::Bool(
        state_of(object)
            .map(|s| s.virtual_keyboard_show_on_focus)
            .unwrap_or(true),
    )
}
fn s_vk_on_focus(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.virtual_keyboard_show_on_focus = value.as_bool();
    }
}
fn g_vk_type(object: &Object) -> Variant {
    Variant::Int(
        state_of(object)
            .map(|s| s.virtual_keyboard_type)
            .unwrap_or(0),
    )
}
fn s_vk_type(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.virtual_keyboard_type = value.as_int();
    }
}

fn prop(
    name: &str,
    kind: VariantType,
    getter: fn(&Object) -> Variant,
    setter: fn(&mut Object, Variant),
    default: Variant,
) -> PropertyDef {
    PropertyDef {
        info: PropertyInfo::new(name, kind),
        getter: Some(getter),
        setter: Some(setter),
        default: Some(default),
    }
}

fn m_get_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_text(object))
}

fn m_set_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_text(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_placeholder(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_placeholder(object))
}

fn m_set_placeholder(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_placeholder(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_caret_column(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_caret_column(object))
}

fn m_set_caret_column(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_caret_column(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_max_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_max_length(object))
}

fn m_set_max_length(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_max_length(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_is_editable(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_editable(object))
}

fn m_set_editable(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_editable(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_is_secret(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_secret(object))
}

fn m_set_secret(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_secret(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_secret_character(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_secret_character(object))
}

fn m_set_secret_character(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_secret_character(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_alignment(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_alignment(object))
}

fn m_set_alignment(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s_alignment(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

/// Registers `LineEdit` and its typed state. Safe to call repeatedly.
pub fn init_line_edit_class() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("LineEdit") {
            return;
        }
        let mut builder = ClassInfo::new("LineEdit", Some("Control"))
            .constructor(|| Box::new(LineEditState::default()))
            .signal(signal(
                "editing_toggled",
                &[("toggled_on", VariantType::Bool)],
            ))
            .signal(signal(
                "text_change_rejected",
                &[("rejected_substring", VariantType::String)],
            ))
            .signal(signal("text_changed", &[("new_text", VariantType::String)]))
            .signal(signal(
                "text_submitted",
                &[("new_text", VariantType::String)],
            ))
            .property(prop(
                "alignment",
                VariantType::Int,
                g_alignment,
                s_alignment,
                Variant::Int(0),
            ))
            .property(prop(
                "backspace_deletes_composite_character_enabled",
                VariantType::Bool,
                g_backspace_composite,
                s_backspace_composite,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_blink",
                VariantType::Bool,
                g_caret_blink,
                s_caret_blink,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_blink_interval",
                VariantType::Float,
                g_caret_blink_interval,
                s_caret_blink_interval,
                Variant::Float(0.65),
            ))
            .property(prop(
                "caret_column",
                VariantType::Int,
                g_caret_column,
                s_caret_column,
                Variant::Int(0),
            ))
            .property(prop(
                "caret_force_displayed",
                VariantType::Bool,
                g_caret_force_displayed,
                s_caret_force_displayed,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_mid_grapheme",
                VariantType::Bool,
                g_caret_mid_grapheme,
                s_caret_mid_grapheme,
                Variant::Bool(false),
            ))
            .property(prop(
                "clear_button_enabled",
                VariantType::Bool,
                g_clear_button,
                s_clear_button,
                Variant::Bool(false),
            ))
            .property(prop(
                "context_menu_enabled",
                VariantType::Bool,
                g_context_menu,
                s_context_menu,
                Variant::Bool(true),
            ))
            .property(prop(
                "deselect_on_focus_loss_enabled",
                VariantType::Bool,
                g_deselect_on_focus_loss,
                s_deselect_on_focus_loss,
                Variant::Bool(true),
            ))
            .property(prop(
                "drag_and_drop_selection_enabled",
                VariantType::Bool,
                g_drag_and_drop,
                s_drag_and_drop,
                Variant::Bool(true),
            ))
            .property(prop(
                "draw_control_chars",
                VariantType::Bool,
                g_draw_control_chars,
                s_draw_control_chars,
                Variant::Bool(false),
            ))
            .property(prop(
                "editable",
                VariantType::Bool,
                g_editable,
                s_editable,
                Variant::Bool(true),
            ))
            .property(prop(
                "emoji_menu_enabled",
                VariantType::Bool,
                g_emoji_menu,
                s_emoji_menu,
                Variant::Bool(true),
            ))
            .property(prop(
                "expand_to_text_length",
                VariantType::Bool,
                g_expand_to_text,
                s_expand_to_text,
                Variant::Bool(false),
            ))
            .property(prop(
                "flat",
                VariantType::Bool,
                g_flat,
                s_flat,
                Variant::Bool(false),
            ))
            .property(prop(
                "focus_mode",
                VariantType::Int,
                g_focus_mode,
                s_focus_mode,
                Variant::Int(2),
            ))
            .property(prop(
                "icon_expand_mode",
                VariantType::Int,
                g_icon_expand_mode,
                s_icon_expand_mode,
                Variant::Int(0),
            ))
            .property(prop(
                "keep_editing_on_text_submit",
                VariantType::Bool,
                g_keep_editing,
                s_keep_editing,
                Variant::Bool(false),
            ))
            .property(prop(
                "language",
                VariantType::String,
                g_language,
                s_language,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "max_length",
                VariantType::Int,
                g_max_length,
                s_max_length,
                Variant::Int(0),
            ))
            .property(prop(
                "middle_mouse_paste_enabled",
                VariantType::Bool,
                g_middle_mouse,
                s_middle_mouse,
                Variant::Bool(true),
            ))
            .property(prop(
                "mouse_default_cursor_shape",
                VariantType::Int,
                g_cursor_shape,
                s_cursor_shape,
                Variant::Int(1),
            ))
            .property(prop(
                "placeholder_text",
                VariantType::String,
                g_placeholder,
                s_placeholder,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "right_icon",
                VariantType::Object,
                g_right_icon,
                s_right_icon,
                Variant::Nil,
            ))
            .property(prop(
                "right_icon_scale",
                VariantType::Float,
                g_right_icon_scale,
                s_right_icon_scale,
                Variant::Float(1.0),
            ))
            .property(prop(
                "secret",
                VariantType::Bool,
                g_secret,
                s_secret,
                Variant::Bool(false),
            ))
            .property(prop(
                "secret_character",
                VariantType::String,
                g_secret_character,
                s_secret_character,
                Variant::String(GString::from_utf8("•")),
            ))
            .property(prop(
                "select_all_on_focus",
                VariantType::Bool,
                g_select_all_on_focus,
                s_select_all_on_focus,
                Variant::Bool(false),
            ))
            .property(prop(
                "selecting_enabled",
                VariantType::Bool,
                g_selecting,
                s_selecting,
                Variant::Bool(true),
            ))
            .property(prop(
                "shortcut_keys_enabled",
                VariantType::Bool,
                g_shortcut,
                s_shortcut,
                Variant::Bool(true),
            ))
            .property(prop(
                "structured_text_bidi_override",
                VariantType::Int,
                g_bidi_override,
                s_bidi_override,
                Variant::Int(0),
            ))
            .property(prop(
                "structured_text_bidi_override_options",
                VariantType::Array,
                g_bidi_options,
                s_bidi_options,
                Variant::Array(Array::new()),
            ))
            .property(prop(
                "text",
                VariantType::String,
                g_text,
                s_text,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "text_direction",
                VariantType::Int,
                g_text_direction,
                s_text_direction,
                Variant::Int(0),
            ))
            .property(prop(
                "virtual_keyboard_enabled",
                VariantType::Bool,
                g_vk_enabled,
                s_vk_enabled,
                Variant::Bool(true),
            ))
            .property(prop(
                "virtual_keyboard_show_on_focus",
                VariantType::Bool,
                g_vk_on_focus,
                s_vk_on_focus,
                Variant::Bool(true),
            ))
            .property(prop(
                "virtual_keyboard_type",
                VariantType::Int,
                g_vk_type,
                s_vk_type,
                Variant::Int(0),
            ))
            .method(method("apply_ime", &[], VariantType::Nil, m_apply_ime))
            .method(method("cancel_ime", &[], VariantType::Nil, m_cancel_ime))
            .method(method("clear", &[], VariantType::Nil, m_clear))
            .method(method(
                "delete_char_at_caret",
                &[],
                VariantType::Nil,
                m_delete_char_at_caret,
            ))
            .method(method(
                "delete_text",
                &[
                    ("from_column", VariantType::Int),
                    ("to_column", VariantType::Int),
                ],
                VariantType::Nil,
                m_delete_text,
            ))
            .method(method("deselect", &[], VariantType::Nil, m_deselect))
            .method(method_with_defaults(
                "edit",
                &[("hide_focus", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_edit,
            ))
            .method(method("get_menu", &[], VariantType::Object, m_get_menu))
            .method(method(
                "get_next_composite_character_column",
                &[("column", VariantType::Int)],
                VariantType::Int,
                m_next_composite,
            ))
            .method(method(
                "get_previous_composite_character_column",
                &[("column", VariantType::Int)],
                VariantType::Int,
                m_previous_composite,
            ))
            .method(method(
                "get_scroll_offset",
                &[],
                VariantType::Float,
                m_get_scroll_offset,
            ))
            .method(method(
                "get_selected_text",
                &[],
                VariantType::String,
                m_get_selected_text,
            ))
            .method(method(
                "get_selection_from_column",
                &[],
                VariantType::Int,
                m_selection_from,
            ))
            .method(method(
                "get_selection_to_column",
                &[],
                VariantType::Int,
                m_selection_to,
            ))
            .method(method(
                "has_ime_text",
                &[],
                VariantType::Bool,
                m_has_ime_text,
            ))
            .method(method("has_redo", &[], VariantType::Bool, m_has_redo))
            .method(method(
                "has_selection",
                &[],
                VariantType::Bool,
                m_has_selection,
            ))
            .method(method("has_undo", &[], VariantType::Bool, m_has_undo))
            .method(method(
                "insert_text_at_caret",
                &[("text", VariantType::String)],
                VariantType::Nil,
                m_insert_text_at_caret,
            ))
            .method(method("is_editing", &[], VariantType::Bool, m_is_editing))
            .method(method(
                "is_menu_visible",
                &[],
                VariantType::Bool,
                m_is_menu_visible,
            ))
            .method(method(
                "menu_option",
                &[("option", VariantType::Int)],
                VariantType::Nil,
                m_menu_option,
            ))
            .method(method_with_defaults(
                "select",
                &[("from", VariantType::Int), ("to", VariantType::Int)],
                &[Variant::Int(0), Variant::Int(-1)],
                VariantType::Nil,
                m_select,
            ))
            .method(method("select_all", &[], VariantType::Nil, m_select_all))
            .method(method("unedit", &[], VariantType::Nil, m_unedit))
            .method(method(
                "_gui_input",
                &[("event", VariantType::Object)],
                VariantType::Nil,
                m_gui_input,
            ))
            .method(method("get_text", &[], VariantType::String, m_get_text))
            .method(method(
                "set_text",
                &[("text", VariantType::String)],
                VariantType::Nil,
                m_set_text,
            ))
            .method(method(
                "get_placeholder",
                &[],
                VariantType::String,
                m_get_placeholder,
            ))
            .method(method(
                "set_placeholder",
                &[("text", VariantType::String)],
                VariantType::Nil,
                m_set_placeholder,
            ))
            .method(method(
                "get_caret_column",
                &[],
                VariantType::Int,
                m_get_caret_column,
            ))
            .method(method(
                "set_caret_column",
                &[("position", VariantType::Int)],
                VariantType::Nil,
                m_set_caret_column,
            ))
            .method(method(
                "get_max_length",
                &[],
                VariantType::Int,
                m_get_max_length,
            ))
            .method(method(
                "set_max_length",
                &[("max_length", VariantType::Int)],
                VariantType::Nil,
                m_set_max_length,
            ))
            .method(method("is_editable", &[], VariantType::Bool, m_is_editable))
            .method(method(
                "set_editable",
                &[("enabled", VariantType::Bool)],
                VariantType::Nil,
                m_set_editable,
            ))
            .method(method("is_secret", &[], VariantType::Bool, m_is_secret))
            .method(method(
                "set_secret",
                &[("enabled", VariantType::Bool)],
                VariantType::Nil,
                m_set_secret,
            ))
            .method(method(
                "get_secret_character",
                &[],
                VariantType::String,
                m_get_secret_character,
            ))
            .method(method(
                "set_secret_character",
                &[("character", VariantType::String)],
                VariantType::Nil,
                m_set_secret_character,
            ))
            .method(method(
                "get_horizontal_alignment",
                &[],
                VariantType::Int,
                m_get_alignment,
            ))
            .method(method(
                "set_horizontal_alignment",
                &[("alignment", VariantType::Int)],
                VariantType::Nil,
                m_set_alignment,
            ));
        for (name, value) in [
            ("MENU_CUT", MENU_CUT),
            ("MENU_COPY", MENU_COPY),
            ("MENU_PASTE", MENU_PASTE),
            ("MENU_CLEAR", MENU_CLEAR),
            ("MENU_SELECT_ALL", MENU_SELECT_ALL),
            ("MENU_UNDO", MENU_UNDO),
            ("MENU_REDO", MENU_REDO),
            ("MENU_SUBMENU_TEXT_DIR", MENU_SUBMENU_TEXT_DIR),
            ("MENU_DIR_INHERITED", MENU_DIR_INHERITED),
            ("MENU_DIR_AUTO", MENU_DIR_AUTO),
            ("MENU_DIR_LTR", MENU_DIR_LTR),
            ("MENU_DIR_RTL", MENU_DIR_RTL),
            ("MENU_DISPLAY_UCC", MENU_DISPLAY_UCC),
            ("MENU_SUBMENU_INSERT_UCC", MENU_SUBMENU_INSERT_UCC),
            ("MENU_INSERT_LRM", MENU_INSERT_LRM),
            ("MENU_INSERT_RLM", MENU_INSERT_RLM),
            ("MENU_INSERT_LRE", MENU_INSERT_LRE),
            ("MENU_INSERT_RLE", MENU_INSERT_RLE),
            ("MENU_INSERT_LRO", MENU_INSERT_LRO),
            ("MENU_INSERT_RLO", MENU_INSERT_RLO),
            ("MENU_INSERT_PDF", MENU_INSERT_PDF),
            ("MENU_INSERT_ALM", MENU_INSERT_ALM),
            ("MENU_INSERT_LRI", MENU_INSERT_LRI),
            ("MENU_INSERT_RLI", MENU_INSERT_RLI),
            ("MENU_INSERT_FSI", MENU_INSERT_FSI),
            ("MENU_INSERT_PDI", MENU_INSERT_PDI),
            ("MENU_INSERT_ZWJ", MENU_INSERT_ZWJ),
            ("MENU_INSERT_ZWNJ", MENU_INSERT_ZWNJ),
            ("MENU_INSERT_WJ", MENU_INSERT_WJ),
            ("MENU_INSERT_SHY", MENU_INSERT_SHY),
            ("MENU_EMOJI_AND_SYMBOL", MENU_EMOJI_AND_SYMBOL),
            ("MENU_MAX", MENU_MAX),
            ("KEYBOARD_TYPE_DEFAULT", KEYBOARD_TYPE_DEFAULT),
            ("KEYBOARD_TYPE_MULTILINE", KEYBOARD_TYPE_MULTILINE),
            ("KEYBOARD_TYPE_NUMBER", KEYBOARD_TYPE_NUMBER),
            ("KEYBOARD_TYPE_NUMBER_DECIMAL", KEYBOARD_TYPE_NUMBER_DECIMAL),
            ("KEYBOARD_TYPE_PHONE", KEYBOARD_TYPE_PHONE),
            ("KEYBOARD_TYPE_EMAIL_ADDRESS", KEYBOARD_TYPE_EMAIL_ADDRESS),
            ("KEYBOARD_TYPE_PASSWORD", KEYBOARD_TYPE_PASSWORD),
            ("KEYBOARD_TYPE_URL", KEYBOARD_TYPE_URL),
            ("EXPAND_MODE_ORIGINAL_SIZE", EXPAND_MODE_ORIGINAL_SIZE),
            ("EXPAND_MODE_FIT_TO_TEXT", EXPAND_MODE_FIT_TO_TEXT),
            ("EXPAND_MODE_FIT_TO_LINE_EDIT", EXPAND_MODE_FIT_TO_LINE_EDIT),
        ] {
            builder = builder.constant(name, value);
        }
        register_class(builder).expect("LineEdit registration");
    });
}

fn m_apply_ime(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let composition = {
        let state = state_mut(object)?;
        std::mem::take(&mut state.ime_text)
    };
    if composition.is_empty() {
        return Ok(Variant::Nil);
    }
    let (changed, rejected) = insert_at(state_mut(object)?, &composition);
    refresh_scroll(object);
    emit_text_changed(object, changed, rejected);
    Ok(Variant::Nil)
}

fn m_cancel_ime(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.ime_text.clear();
    Ok(Variant::Nil)
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let changed = {
        let state = state_mut(object)?;
        if !state.editable {
            return Ok(Variant::Nil);
        }
        let changed = !state.text.is_empty();
        reset_text(state, String::new());
        changed
    };
    refresh_scroll(object);
    emit_text_changed(object, changed, None);
    Ok(Variant::Nil)
}

fn m_delete_char_at_caret(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let changed = {
        let state = state_mut(object)?;
        if let Some((from, to)) = state.selected_range() {
            delete_range(state, from, to)
        } else if state.caret == 0 {
            false
        } else {
            let from = if state.backspace_deletes_composite && !state.caret_mid_grapheme {
                grapheme_start(&state.text, state.caret.saturating_sub(1))
            } else {
                state.caret - 1
            };
            delete_range(state, from, state.caret)
        }
    };
    refresh_scroll(object);
    emit_text_changed(object, changed, None);
    Ok(Variant::Nil)
}

fn m_delete_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_int(args, 0, 0);
    let to = arg_int(args, 1, 0);
    if from < 0 || to < from {
        return Ok(Variant::Nil);
    }
    let changed = delete_range(state_mut(object)?, from as usize, to as usize);
    refresh_scroll(object);
    emit_text_changed(object, changed, None);
    Ok(Variant::Nil)
}

fn m_deselect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.clear_selection();
    Ok(Variant::Nil)
}

fn m_edit(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let _hide_focus = args.first().map(Variant::as_bool).unwrap_or(false);
    let toggled = {
        let state = state_mut(object)?;
        if !state.editable || state.editing {
            false
        } else {
            state.editing = true;
            true
        }
    };
    if toggled {
        let _ = object.emit_signal("editing_toggled", &[Variant::Bool(true)]);
    }
    Ok(Variant::Nil)
}

fn m_get_menu(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(menu) = state_of(object)?.menu {
        return Ok(Variant::Object(menu));
    }
    let menu = Object::new("PopupMenu").ok_or_else(|| "PopupMenu is not registered".to_owned())?;
    let id = menu
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_instance_id()
        .get_id();
    state_mut(object)?.menu = Some(id);
    Ok(Variant::Object(id))
}

fn m_next_composite(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    let column = arg_int(args, 0, 0).max(0) as usize;
    let mut offset = 0;
    for grapheme in state.text.graphemes(true) {
        let end = offset + grapheme.chars().count();
        if column < end {
            return Ok(Variant::Int(end as i64));
        }
        offset = end;
    }
    Ok(Variant::Int(state.char_count() as i64))
}

fn m_previous_composite(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    let column = (arg_int(args, 0, 0).max(0) as usize).min(state.char_count());
    Ok(Variant::Int(grapheme_start(&state.text, column) as i64))
}

fn m_get_scroll_offset(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(state_of(object)?.scroll_offset))
}

fn m_get_selected_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    let text = state
        .selected_range()
        .map(|(from, to)| {
            let start = byte_index(&state.text, from);
            let end = byte_index(&state.text, to);
            state.text[start..end].to_owned()
        })
        .unwrap_or_default();
    Ok(Variant::String(GString::from_utf8(&text)))
}

fn m_selection_from(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    Ok(Variant::Int(if state.selection_enabled {
        state.selection_begin as i64
    } else {
        -1
    }))
}

fn m_selection_to(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    Ok(Variant::Int(if state.selection_enabled {
        state.selection_end as i64
    } else {
        -1
    }))
}

fn m_has_ime_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(!state_of(object)?.ime_text.is_empty()))
}

fn m_has_redo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(!state_of(object)?.redo.is_empty()))
}

fn m_has_selection(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(state_of(object)?.selected_range().is_some()))
}

fn m_has_undo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(!state_of(object)?.undo.is_empty()))
}

fn m_insert_text_at_caret(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let insertion = arg_string(args, 0);
    let (changed, rejected) = insert_at(state_mut(object)?, &insertion);
    refresh_scroll(object);
    emit_text_changed(object, changed, rejected);
    Ok(Variant::Nil)
}

fn m_is_editing(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(state_of(object)?.editing))
}

fn m_is_menu_visible(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let visible = state_of(object)?
        .menu
        .and_then(|id| ObjectDb::get(ObjectId::from_raw(id)))
        .map(|menu| {
            matches!(
                menu.lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .get("visible"),
                Variant::Bool(true)
            )
        })
        .unwrap_or(false);
    Ok(Variant::Bool(visible))
}

fn menu_insert(object: &mut Object, text: &str) -> (bool, Option<String>) {
    match state_mut(object) {
        Ok(state) => insert_at(state, text),
        Err(_) => (false, None),
    }
}

fn m_menu_option(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let option = arg_int(args, 0, -1);
    let (changed, rejected) = match option {
        MENU_CUT => {
            let selection = m_get_selected_text(object, &[])?;
            if let Variant::String(text) = selection {
                state_mut(object)?.clipboard = text.to_string();
            }
            let deleted = {
                let state = state_mut(object)?;
                state
                    .selected_range()
                    .map(|(from, to)| delete_range(state, from, to))
                    .unwrap_or(false)
            };
            (deleted, None)
        }
        MENU_COPY => {
            let selection = m_get_selected_text(object, &[])?;
            if let Variant::String(text) = selection {
                state_mut(object)?.clipboard = text.to_string();
            }
            (false, None)
        }
        MENU_PASTE => {
            let clipboard = state_of(object)?.clipboard.clone();
            menu_insert(object, &clipboard)
        }
        MENU_CLEAR => {
            let state = state_mut(object)?;
            if !state.editable {
                (false, None)
            } else {
                let changed = !state.text.is_empty();
                reset_text(state, String::new());
                (changed, None)
            }
        }
        MENU_SELECT_ALL => {
            select_all(object)?;
            (false, None)
        }
        MENU_UNDO => (undo(object)?, None),
        MENU_REDO => (redo(object)?, None),
        MENU_DISPLAY_UCC => {
            let state = state_mut(object)?;
            state.draw_control_chars = !state.draw_control_chars;
            (false, None)
        }
        MENU_DIR_INHERITED => {
            state_mut(object)?.text_direction = -1;
            (false, None)
        }
        MENU_DIR_AUTO => {
            state_mut(object)?.text_direction = 0;
            (false, None)
        }
        MENU_DIR_LTR => {
            state_mut(object)?.text_direction = 1;
            (false, None)
        }
        MENU_DIR_RTL => {
            state_mut(object)?.text_direction = 2;
            (false, None)
        }
        MENU_INSERT_LRM => menu_insert(object, "\u{200e}"),
        MENU_INSERT_RLM => menu_insert(object, "\u{200f}"),
        MENU_INSERT_LRE => menu_insert(object, "\u{202a}"),
        MENU_INSERT_RLE => menu_insert(object, "\u{202b}"),
        MENU_INSERT_LRO => menu_insert(object, "\u{202d}"),
        MENU_INSERT_RLO => menu_insert(object, "\u{202e}"),
        MENU_INSERT_PDF => menu_insert(object, "\u{202c}"),
        MENU_INSERT_ALM => menu_insert(object, "\u{061c}"),
        MENU_INSERT_LRI => menu_insert(object, "\u{2066}"),
        MENU_INSERT_RLI => menu_insert(object, "\u{2067}"),
        MENU_INSERT_FSI => menu_insert(object, "\u{2068}"),
        MENU_INSERT_PDI => menu_insert(object, "\u{2069}"),
        MENU_INSERT_ZWJ => menu_insert(object, "\u{200d}"),
        MENU_INSERT_ZWNJ => menu_insert(object, "\u{200c}"),
        MENU_INSERT_WJ => menu_insert(object, "\u{2060}"),
        MENU_INSERT_SHY => menu_insert(object, "\u{00ad}"),
        _ => (false, None),
    };
    refresh_scroll(object);
    emit_text_changed(object, changed, rejected);
    Ok(Variant::Nil)
}

fn m_select(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_int(args, 0, 0);
    let to = arg_int(args, 1, -1);
    let state = state_mut(object)?;
    if !state.selecting_enabled {
        return Ok(Variant::Nil);
    }
    if from == 0 && to == 0 {
        state.clear_selection();
        return Ok(Variant::Nil);
    }
    let limit = state.char_count();
    let from = from.clamp(0, limit as i64) as usize;
    let to = if to < 0 {
        limit
    } else {
        to.clamp(0, limit as i64) as usize
    };
    if from >= to {
        return Ok(Variant::Nil);
    }
    state.selection_begin = from;
    state.selection_end = to;
    state.selection_enabled = true;
    Ok(Variant::Nil)
}

fn select_all(object: &mut Object) -> Result<bool, String> {
    let state = state_mut(object)?;
    if !state.selecting_enabled {
        return Ok(false);
    }
    if state.text.is_empty() {
        state.caret = 0;
        return Ok(false);
    }
    state.selection_begin = 0;
    state.selection_end = state.char_count();
    state.selection_enabled = true;
    Ok(false)
}

fn m_select_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    select_all(object)?;
    Ok(Variant::Nil)
}

fn undo(object: &mut Object) -> Result<bool, String> {
    let state = state_mut(object)?;
    if !state.editable || state.undo.is_empty() {
        return Ok(false);
    }
    let current = state.snapshot();
    let previous = state.undo.pop().expect("checked above");
    state.redo.push(current);
    state.restore(previous);
    Ok(true)
}

fn redo(object: &mut Object) -> Result<bool, String> {
    let state = state_mut(object)?;
    if !state.editable || state.redo.is_empty() {
        return Ok(false);
    }
    let current = state.snapshot();
    let next = state.redo.pop().expect("checked above");
    state.undo.push(current);
    state.restore(next);
    Ok(true)
}

fn m_unedit(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (toggled, deselect) = {
        let state = state_mut(object)?;
        if !state.editing {
            (false, false)
        } else {
            state.editing = false;
            (true, state.deselect_on_focus_loss)
        }
    };
    if deselect {
        state_mut(object)?.clear_selection();
    }
    refresh_scroll(object);
    if toggled {
        let _ = object.emit_signal("editing_toggled", &[Variant::Bool(false)]);
    }
    Ok(Variant::Nil)
}

fn event_property(event: &Variant, name: &str) -> Option<Variant> {
    let Variant::Object(id) = event else {
        return None;
    };
    let handle = ObjectDb::get(ObjectId::from_raw(*id))?;
    let value = handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(name);
    Some(value)
}

fn m_gui_input(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(event) = args.first() else {
        return Ok(Variant::Nil);
    };
    let pressed = event_property(event, "pressed")
        .map(|value| value.as_bool())
        .unwrap_or(true);
    if !pressed {
        return Ok(Variant::Nil);
    }

    let action = event_property(event, "action").and_then(|value| match value {
        Variant::StringName(name) => Some(name.to_string()),
        Variant::String(name) => Some(name.to_string()),
        _ => None,
    });
    match action.as_deref() {
        Some("ui_text_submit") => {
            let (text, editing, keep_editing) = {
                let state = state_of(object)?;
                (
                    state.text.clone(),
                    state.editing,
                    state.keep_editing_on_text_submit,
                )
            };
            let _ = object.emit_signal(
                "text_submitted",
                &[Variant::String(GString::from_utf8(&text))],
            );
            if editing && !keep_editing {
                state_mut(object)?.editing = false;
                let _ = object.emit_signal("editing_toggled", &[Variant::Bool(false)]);
            }
        }
        Some("ui_cancel") => {
            let editing = state_of(object)?.editing;
            if editing {
                state_mut(object)?.editing = false;
                let _ = object.emit_signal("editing_toggled", &[Variant::Bool(false)]);
            }
        }
        Some("ui_text_backspace") => {
            m_delete_char_at_caret(object, &[])?;
        }
        Some("ui_text_delete") => {
            let changed = {
                let state = state_mut(object)?;
                if let Some((from, to)) = state.selected_range() {
                    delete_range(state, from, to)
                } else {
                    delete_range(state, state.caret, state.caret + 1)
                }
            };
            refresh_scroll(object);
            emit_text_changed(object, changed, None);
        }
        Some("ui_text_left") => {
            {
                let state = state_mut(object)?;
                state.caret = state.caret.saturating_sub(1);
            }
            refresh_scroll(object);
        }
        Some("ui_text_right") => {
            {
                let state = state_mut(object)?;
                state.caret = (state.caret + 1).min(state.char_count());
            }
            refresh_scroll(object);
        }
        Some("ui_text_home") => {
            state_mut(object)?.caret = 0;
            refresh_scroll(object);
        }
        Some("ui_text_end") => {
            {
                let state = state_mut(object)?;
                state.caret = state.char_count();
            }
            refresh_scroll(object);
        }
        Some("ui_select_all") => {
            select_all(object)?;
        }
        _ => {
            let unicode = event_property(event, "unicode")
                .map(|value| value.as_int())
                .unwrap_or(0);
            if unicode > 0 {
                if let Some(character) = char::from_u32(unicode as u32) {
                    let (changed, rejected) = insert_at(state_mut(object)?, &character.to_string());
                    refresh_scroll(object);
                    emit_text_changed(object, changed, rejected);
                }
            }
        }
    }
    Ok(Variant::Nil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::string_name::StringName;
    use bodot_core::variant::Callable;
    use std::sync::{Arc, Mutex};

    fn new_line() -> Arc<Mutex<Object>> {
        crate::init_bag_classes();
        Object::new("LineEdit").expect("LineEdit is registered")
    }

    fn text(line: &Arc<Mutex<Object>>) -> String {
        match line.lock().unwrap().get("text") {
            Variant::String(value) => value.to_string(),
            other => panic!("text property returned {other:?}"),
        }
    }

    fn set(line: &Arc<Mutex<Object>>, name: &str, value: Variant) {
        line.lock().unwrap().set(name, value);
    }

    fn call(line: &Arc<Mutex<Object>>, name: &str, args: &[Variant]) -> Variant {
        line.lock().unwrap().call(name, args).unwrap()
    }

    fn input_event(line: &Arc<Mutex<Object>>, action: &str) {
        let event = Object::new("InputEventAction").unwrap();
        {
            let mut event = event.lock().unwrap();
            event.set("action", Variant::StringName(StringName::new(action)));
            event.set("pressed", Variant::Bool(true));
        }
        let id = event.lock().unwrap().get_instance_id().get_id();
        call(line, "_gui_input", &[Variant::Object(id)]);
    }

    #[test]
    fn typing_and_backspace_follow_the_caret() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("abc")));
        call(&line, "set_caret_column", &[Variant::Int(1)]);
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("X"))],
        );
        assert_eq!(text(&line), "aXbc");
        assert_eq!(call(&line, "get_caret_column", &[]), Variant::Int(2));
        call(&line, "delete_char_at_caret", &[]);
        assert_eq!(text(&line), "abc");
        assert_eq!(call(&line, "get_caret_column", &[]), Variant::Int(1));
        call(&line, "set_caret_column", &[Variant::Int(99)]);
        assert_eq!(call(&line, "get_caret_column", &[]), Variant::Int(3));
    }

    #[test]
    fn selection_replaces_text_and_reports_columns() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("hello")));
        call(&line, "select", &[Variant::Int(1), Variant::Int(4)]);
        assert_eq!(call(&line, "has_selection", &[]), Variant::Bool(true));
        assert_eq!(
            call(&line, "get_selection_from_column", &[]),
            Variant::Int(1)
        );
        assert_eq!(call(&line, "get_selection_to_column", &[]), Variant::Int(4));
        assert_eq!(
            call(&line, "get_selected_text", &[]),
            Variant::String(GString::from_utf8("ell"))
        );
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("a"))],
        );
        assert_eq!(text(&line), "hao");
        assert_eq!(call(&line, "has_selection", &[]), Variant::Bool(false));
        call(&line, "select_all", &[]);
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("x"))],
        );
        assert_eq!(text(&line), "x");
    }

    #[test]
    fn max_length_truncates_and_emits_rejected_text() {
        let _guard = crate::test_serial();
        let line = new_line();
        let rejected = Arc::new(Mutex::new(Vec::new()));
        let sink = rejected.clone();
        let callable = Callable::custom(move |args| {
            if let Some(Variant::String(value)) = args.first() {
                sink.lock().unwrap().push(value.to_string());
            }
            Variant::Nil
        });
        line.lock()
            .unwrap()
            .connect("text_change_rejected", callable)
            .unwrap();
        set(&line, "max_length", Variant::Int(3));
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("abcdef"))],
        );
        assert_eq!(text(&line), "abc");
        assert_eq!(&*rejected.lock().unwrap(), &["def".to_owned()]);

        set(&line, "text", Variant::String(GString::from_utf8("abcdef")));
        assert_eq!(text(&line), "abc");
    }

    #[test]
    fn secret_mode_masks_display_but_keeps_the_value() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("abc")));
        set(&line, "secret", Variant::Bool(true));
        set(
            &line,
            "secret_character",
            Variant::String(GString::from_utf8("*")),
        );
        call(&line, "set_caret_column", &[Variant::Int(3)]);
        {
            let guard = line.lock().unwrap();
            let state = guard.state::<LineEditState>().unwrap();
            assert_eq!(state.display_text(), "***");
            assert!(state.caret_x() > 0.0);
        }
        assert_eq!(text(&line), "abc");
        assert_eq!(
            call(&line, "get_secret_character", &[]),
            Variant::String(GString::from_utf8("*"))
        );
    }

    #[test]
    fn read_only_ignores_edits_but_allows_selection() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("abc")));
        set(&line, "editable", Variant::Bool(false));
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("x"))],
        );
        call(&line, "delete_char_at_caret", &[]);
        call(&line, "clear", &[]);
        assert_eq!(text(&line), "abc");
        call(&line, "select_all", &[]);
        assert_eq!(call(&line, "has_selection", &[]), Variant::Bool(true));
    }

    #[test]
    fn undo_and_redo_restore_text_and_caret() {
        let _guard = crate::test_serial();
        let line = new_line();
        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("abc"))],
        );
        assert_eq!(call(&line, "has_undo", &[]), Variant::Bool(true));
        assert_eq!(call(&line, "has_redo", &[]), Variant::Bool(false));
        call(&line, "menu_option", &[Variant::Int(MENU_UNDO)]);
        assert_eq!(text(&line), "");
        assert_eq!(call(&line, "has_redo", &[]), Variant::Bool(true));
        call(&line, "menu_option", &[Variant::Int(MENU_REDO)]);
        assert_eq!(text(&line), "abc");
        assert_eq!(call(&line, "get_caret_column", &[]), Variant::Int(3));
    }

    #[test]
    fn calls_emit_text_changed_and_text_submitted() {
        let _guard = crate::test_serial();
        let line = new_line();
        let changed = Arc::new(Mutex::new(Vec::new()));
        let changed_sink = changed.clone();
        line.lock()
            .unwrap()
            .connect(
                "text_changed",
                Callable::custom(move |args| {
                    if let Some(Variant::String(value)) = args.first() {
                        changed_sink.lock().unwrap().push(value.to_string());
                    }
                    Variant::Nil
                }),
            )
            .unwrap();
        let submitted = Arc::new(Mutex::new(Vec::new()));
        let submitted_sink = submitted.clone();
        line.lock()
            .unwrap()
            .connect(
                "text_submitted",
                Callable::custom(move |args| {
                    if let Some(Variant::String(value)) = args.first() {
                        submitted_sink.lock().unwrap().push(value.to_string());
                    }
                    Variant::Nil
                }),
            )
            .unwrap();

        call(
            &line,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("abc"))],
        );
        assert_eq!(&*changed.lock().unwrap(), &["abc".to_owned()]);
        input_event(&line, "ui_text_submit");
        assert_eq!(&*submitted.lock().unwrap(), &["abc".to_owned()]);
    }

    #[test]
    fn caret_and_selection_use_shaped_advances() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("iiii")));
        set(&line, "caret_column", Variant::Int(4));
        let narrow = {
            let guard = line.lock().unwrap();
            guard.state::<LineEditState>().unwrap().caret_x()
        };
        set(&line, "text", Variant::String(GString::from_utf8("WWWW")));
        set(&line, "caret_column", Variant::Int(4));
        let wide = {
            let guard = line.lock().unwrap();
            guard.state::<LineEditState>().unwrap().caret_x()
        };
        assert!(
            wide > narrow,
            "W advances ({wide}) should exceed i ({narrow})"
        );

        set(&line, "text", Variant::String(GString::from_utf8("hello")));
        call(&line, "select", &[Variant::Int(1), Variant::Int(4)]);
        let (from, to) = {
            let guard = line.lock().unwrap();
            guard
                .state::<LineEditState>()
                .unwrap()
                .selection_bounds()
                .expect("selection exists")
        };
        assert!(to > from);
    }

    #[test]
    fn composite_character_columns_follow_graphemes() {
        let _guard = crate::test_serial();
        let line = new_line();
        set(&line, "text", Variant::String(GString::from_utf8("❤️‍🩹a")));
        assert_eq!(
            call(
                &line,
                "get_next_composite_character_column",
                &[Variant::Int(0)]
            ),
            Variant::Int(4)
        );
        assert_eq!(
            call(
                &line,
                "get_previous_composite_character_column",
                &[Variant::Int(4)]
            ),
            Variant::Int(0)
        );
    }
    #[test]
    fn ime_composition_is_committed_or_cancelled() {
        let _guard = crate::test_serial();
        let line = new_line();
        {
            let mut guard = line.lock().unwrap();
            let state = guard.state_mut::<LineEditState>().unwrap();
            state.ime_text = "に".to_owned();
        }
        assert_eq!(call(&line, "has_ime_text", &[]), Variant::Bool(true));
        call(&line, "apply_ime", &[]);
        assert_eq!(text(&line), "に");
        assert_eq!(call(&line, "has_ime_text", &[]), Variant::Bool(false));

        {
            let mut guard = line.lock().unwrap();
            let state = guard.state_mut::<LineEditState>().unwrap();
            state.ime_text = "ほ".to_owned();
        }
        call(&line, "cancel_ime", &[]);
        assert_eq!(text(&line), "に");
        assert_eq!(call(&line, "has_ime_text", &[]), Variant::Bool(false));
    }
}
