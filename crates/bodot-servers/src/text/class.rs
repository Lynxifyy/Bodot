//! `TextServer` exposed to `ClassDB`, following the public surface of
//! `servers/text/text_server.cpp` and the shaping behavior of
//! `modules/text_server_adv/text_server_adv.cpp`.
//!
//! Only methods whose behavior is implemented are registered. The remaining
//! upstream surface stays visible in `parity_manifest.json` as unfinished work
//! instead of being registered as a `nil`-returning stub.

use std::sync::OnceLock;

use bodot_core::math::{Vector2, Vector2i};
use bodot_core::object::{method, register_class, ClassInfo, MethodFn, Object};
use bodot_core::rid::Rid;
use bodot_core::string::GString;
use bodot_core::variant::{PackedInt32Array, Variant, VariantType};

use super::font;
use super::line_break::{self, BreakFlags};
use super::shaped::{self, ShapedText};

fn arg_rid(args: &[Variant], index: usize) -> Option<Rid> {
    match args.get(index) {
        Some(Variant::Rid(rid)) => Some(*rid),
        _ => None,
    }
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

fn arg_float(args: &[Variant], index: usize, fallback: f64) -> f64 {
    match args.get(index) {
        Some(Variant::Float(value)) => *value,
        Some(Variant::Int(value)) => *value as f64,
        _ => fallback,
    }
}

fn arg_string(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn arg_vector2i(args: &[Variant], index: usize) -> Vector2i {
    match args.get(index) {
        Some(Variant::Vector2i(value)) => *value,
        _ => Vector2i::ZERO,
    }
}

fn arg_vector2(args: &[Variant], index: usize) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    }
}

fn rid_of(args: &[Variant]) -> Option<Rid> {
    arg_rid(args, 0)
}

fn m_create_font(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(font::create_font()))
}

fn m_create_font_linked_variation(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = rid_of(args).ok_or("font_rid is required")?;
    Ok(Variant::Rid(font::create_linked_variation(rid)))
}

fn m_create_shaped_text(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(shaped::create_shaped_text()))
}

fn m_free_rid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        if font::fonts().free(rid).is_none() {
            shaped::shaped_texts().free(rid);
        }
    }
    Ok(Variant::Nil)
}

fn m_has(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let exists = rid_of(args)
        .is_some_and(|rid| font::fonts().contains(rid) || shaped::shaped_texts().contains(rid));
    Ok(Variant::Bool(exists))
}

fn m_get_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from_utf8("Bodot TextServer")))
}

fn m_get_short_name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from_utf8("rustybuzz")))
}

fn m_get_features(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(i64::from(
        feature::SIMPLE_LAYOUT
            | feature::SHAPING
            | feature::BREAK_ITERATORS
            | feature::FONT_DYNAMIC,
    )))
}

fn m_has_feature(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flags = arg_int(args, 0, 0) as u32;
    let supported = feature::SIMPLE_LAYOUT
        | feature::SHAPING
        | feature::BREAK_ITERATORS
        | feature::FONT_DYNAMIC;
    Ok(Variant::Bool(flags & !supported == 0))
}

fn m_is_locale_right_to_left(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let language = arg_string(args, 0).to_ascii_lowercase();
    let base = language.split(['_', '-']).next().unwrap_or("");
    let rtl = matches!(
        base,
        "ar" | "arc" | "ckb" | "dv" | "fa" | "he" | "ks" | "ku" | "ps" | "sd" | "ug" | "ur" | "yi"
    );
    Ok(Variant::Bool(rtl))
}

fn m_font_set_data(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Nil);
    };
    let data = match args.get(1) {
        Some(Variant::PackedByteArray(value)) => value.as_slice().to_vec(),
        _ => Vec::new(),
    };
    font::fonts().with_mut(rid, |face| face.set_data(data));
    Ok(Variant::Nil)
}

fn m_font_get_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.ascent(size)))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_font_get_descent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.descent(size)))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_font_set_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (Some(rid), size, value) = (rid_of(args), arg_int(args, 1, 16), arg_float(args, 2, 0.0))
    else {
        return Ok(Variant::Nil);
    };
    font::fonts().with_mut(rid, |face| {
        face.ascent.insert(size, value);
    });
    Ok(Variant::Nil)
}

fn m_font_set_descent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (Some(rid), size, value) = (rid_of(args), arg_int(args, 1, 16), arg_float(args, 2, 0.0))
    else {
        return Ok(Variant::Nil);
    };
    font::fonts().with_mut(rid, |face| {
        face.descent.insert(size, value);
    });
    Ok(Variant::Nil)
}

fn m_font_get_face_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let count = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.face_count()))
        .unwrap_or(0);
    Ok(Variant::Int(count))
}

fn m_font_get_face_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| i64::from(face.face_index)))
        .unwrap_or(0);
    Ok(Variant::Int(index))
}

fn m_font_set_face_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let (Some(rid), index) = (rid_of(args), arg_int(args, 1, 0)) else {
        return Ok(Variant::Nil);
    };
    font::fonts().with_mut(rid, |face| {
        face.face_index = index.max(0) as u32;
        face.ascent.clear();
        face.descent.clear();
    });
    Ok(Variant::Nil)
}

fn m_font_get_glyph_advance(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let glyph = arg_int(args, 2, 0);
    let advance = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.glyph_advance(size, glyph)))
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(advance))
}

fn m_font_get_glyph_index(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ch = char::from_u32(arg_int(args, 2, 0) as u32).unwrap_or('\0');
    let index = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.glyph_index(ch)))
        .unwrap_or(0);
    Ok(Variant::Int(index))
}

fn m_font_get_char_from_glyph_index(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let glyph = arg_int(args, 2, 0);
    let ch = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.char_from_glyph_index(glyph)))
        .unwrap_or(0);
    Ok(Variant::Int(ch))
}

fn m_font_get_kerning(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let pair = arg_vector2i(args, 2);
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.kerning(size, pair)))
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_font_set_kerning(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Nil);
    };
    let size = arg_int(args, 1, 16);
    let pair = arg_vector2i(args, 2);
    let value = arg_vector2(args, 3);
    font::fonts().with_mut(rid, |face| {
        face.kerning
            .insert((size, i64::from(pair.x), i64::from(pair.y)), value);
    });
    Ok(Variant::Nil)
}

fn m_font_remove_kerning(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Nil);
    };
    let size = arg_int(args, 1, 16);
    let pair = arg_vector2i(args, 2);
    font::fonts().with_mut(rid, |face| {
        face.kerning
            .remove(&(size, i64::from(pair.x), i64::from(pair.y)));
    });
    Ok(Variant::Nil)
}

fn m_font_clear_kerning_map(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Nil);
    };
    let size = arg_int(args, 1, 16);
    font::fonts().with_mut(rid, |face| {
        face.kerning.retain(|(key_size, _, _), _| *key_size != size);
    });
    Ok(Variant::Nil)
}

fn m_font_get_kerning_list(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Array(bodot_core::variant::Array::new()));
    };
    let size = arg_int(args, 1, 16);
    let list = bodot_core::variant::Array::new();
    if let Some(face) = font::fonts().get(rid) {
        for (key, _) in face
            .kerning
            .iter()
            .filter(|((key_size, _, _), _)| *key_size == size)
        {
            list.push_back(Variant::Vector2i(Vector2i {
                x: key.1 as i32,
                y: key.2 as i32,
            }));
        }
    }
    Ok(Variant::Array(list))
}

fn m_font_has_char(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ch = char::from_u32(arg_int(args, 1, 0) as u32).unwrap_or('\0');
    let has = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.has_char(ch)))
        .unwrap_or(false);
    Ok(Variant::Bool(has))
}

fn m_font_get_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.name.clone()))
        .unwrap_or_default();
    Ok(Variant::String(GString::from_utf8(&name)))
}

fn m_font_set_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let name = arg_string(args, 1);
        font::fonts().with_mut(rid, |face| face.name = name);
    }
    Ok(Variant::Nil)
}

fn m_font_get_style_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.style_name.clone()))
        .unwrap_or_default();
    Ok(Variant::String(GString::from_utf8(&name)))
}

fn m_font_set_style_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let name = arg_string(args, 1);
        font::fonts().with_mut(rid, |face| face.style_name = name);
    }
    Ok(Variant::Nil)
}

fn m_font_get_embolden(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.embolden))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_font_set_embolden(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let value = arg_float(args, 1, 0.0);
        font::fonts().with_mut(rid, |face| face.embolden = value);
    }
    Ok(Variant::Nil)
}

fn m_font_get_fixed_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.fixed_size))
        .unwrap_or(0);
    Ok(Variant::Int(value))
}

fn m_font_set_fixed_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let value = arg_int(args, 1, 0);
        font::fonts().with_mut(rid, |face| face.fixed_size = value);
    }
    Ok(Variant::Nil)
}

fn m_font_get_fixed_size_scale_mode(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.fixed_size_scale_mode))
        .unwrap_or(0);
    Ok(Variant::Int(value))
}

fn m_font_set_fixed_size_scale_mode(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let value = arg_int(args, 1, 0);
        font::fonts().with_mut(rid, |face| face.fixed_size_scale_mode = value);
    }
    Ok(Variant::Nil)
}

fn m_font_get_antialiasing(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.antialiasing))
        .unwrap_or(0);
    Ok(Variant::Int(value))
}

fn m_font_set_antialiasing(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let value = arg_int(args, 1, 0);
        font::fonts().with_mut(rid, |face| face.antialiasing = value);
    }
    Ok(Variant::Nil)
}

fn m_font_get_underline_position(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.underline_position(size)))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_font_set_underline_position(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let (Some(rid), size, value) = (rid_of(args), arg_int(args, 1, 16), arg_float(args, 2, 0.0))
    else {
        return Ok(Variant::Nil);
    };
    font::fonts().with_mut(rid, |face| {
        face.underline_position.insert(size, value);
    });
    Ok(Variant::Nil)
}

fn m_font_get_underline_thickness(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let size = arg_int(args, 1, 16);
    let value = rid_of(args)
        .and_then(|rid| font::fonts().with(rid, |face| face.underline_thickness(size)))
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_font_set_underline_thickness(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let (Some(rid), size, value) = (rid_of(args), arg_int(args, 1, 16), arg_float(args, 2, 0.0))
    else {
        return Ok(Variant::Nil);
    };
    font::fonts().with_mut(rid, |face| {
        face.underline_thickness.insert(size, value);
    });
    Ok(Variant::Nil)
}

fn m_shaped_add_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Bool(false));
    };
    let text = arg_string(args, 1);
    let fonts = shaped::font_rids(args.get(2));
    let size = arg_int(args, 3, 16);
    let language = arg_string(args, 5);
    let ok = shaped::shaped_texts()
        .with_mut(rid, |buffer| {
            buffer.add_string(&text, fonts, size, &language)
        })
        .is_some();
    Ok(Variant::Bool(ok))
}

fn m_shaped_clear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        shaped::shaped_texts().with_mut(rid, ShapedText::clear);
    }
    Ok(Variant::Nil)
}

fn m_shaped_width(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let width = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.width
            })
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(width))
}

fn m_shaped_ascent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.ascent
            })
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_shaped_descent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.descent
            })
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value))
}

fn m_shaped_size(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| shaped::shaped_texts().with_mut(rid, ShapedText::size))
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(value))
}

fn m_shaped_range(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with(rid, |buffer| Vector2i {
                x: 0,
                y: buffer.char_count() as i32,
            })
        })
        .unwrap_or(Vector2i::ZERO);
    Ok(Variant::Vector2i(value))
}

fn m_shaped_glyph_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.glyph_count() as i64
            })
        })
        .unwrap_or(0);
    Ok(Variant::Int(value))
}

fn m_shaped_glyphs(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| shaped::shaped_texts().with_mut(rid, ShapedText::glyph_array))
        .unwrap_or_default();
    Ok(Variant::Array(value))
}

fn m_shaped_is_ready(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                !buffer.dirty
            })
        })
        .unwrap_or(false);
    Ok(Variant::Bool(value))
}

fn m_shaped_has_visible_chars(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer
                    .text
                    .chars()
                    .any(|ch| !ch.is_whitespace() && !ch.is_control())
            })
        })
        .unwrap_or(false);
    Ok(Variant::Bool(value))
}

fn m_shaped_line_breaks(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = || Variant::PackedInt32Array(PackedInt32Array(Vec::new()));
    let Some(rid) = rid_of(args) else {
        return Ok(empty());
    };
    let width = arg_float(args, 1, 0.0);
    let start = arg_int(args, 2, 0).max(0) as usize;
    let flags = BreakFlags(arg_int(args, 3, BreakFlags::DEFAULT.0 as i64) as u32);
    let Some((text, widths)) = shaped::shaped_texts().with_mut(rid, |buffer| {
        let widths = buffer.char_widths();
        (buffer.text.clone(), widths)
    }) else {
        return Ok(empty());
    };
    let mut out = Vec::new();
    for (line_start, line_end) in line_break::break_lines(&text, &widths, width, start, flags) {
        out.push(line_start as i32);
        out.push(line_end as i32);
    }
    Ok(Variant::PackedInt32Array(PackedInt32Array(out)))
}

fn m_shaped_duplicate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Rid(Rid::none()));
    };
    let copy = shaped::shaped_texts()
        .with(rid, ShapedText::duplicate)
        .unwrap_or_default();
    Ok(Variant::Rid(shaped::shaped_texts().allocate(copy)))
}

fn m_shaped_set_direction(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let direction = arg_int(args, 1, 0);
        shaped::shaped_texts().with_mut(rid, |buffer| buffer.set_direction(direction));
    }
    Ok(Variant::Nil)
}

fn m_shaped_get_direction(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let direction = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.direction
            })
        })
        .unwrap_or(shaped::DIRECTION_AUTO);
    Ok(Variant::Int(direction))
}

fn m_shaped_get_inferred_direction(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let direction = rid_of(args)
        .and_then(|rid| {
            shaped::shaped_texts().with_mut(rid, |buffer| {
                buffer.shape();
                buffer.inferred_direction
            })
        })
        .unwrap_or(shaped::DIRECTION_LTR);
    Ok(Variant::Int(direction))
}

fn m_shaped_set_orientation(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        let orientation = arg_int(args, 1, 0);
        shaped::shaped_texts().with_mut(rid, |buffer| buffer.set_orientation(orientation));
    }
    Ok(Variant::Nil)
}

fn m_shaped_get_orientation(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let orientation = rid_of(args)
        .and_then(|rid| shaped::shaped_texts().with(rid, |buffer| buffer.orientation))
        .unwrap_or(0);
    Ok(Variant::Int(orientation))
}

fn m_shaped_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        shaped::shaped_texts().with_mut(rid, ShapedText::shape);
    }
    Ok(Variant::Nil)
}

fn m_shaped_sort_logical(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(rid) = rid_of(args) {
        shaped::shaped_texts().with_mut(rid, |buffer| {
            buffer.shape();
            buffer.glyphs.sort_by_key(|glyph| glyph.start);
        });
    }
    Ok(Variant::Nil)
}

fn m_shaped_character_breaks(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = || Variant::PackedInt32Array(PackedInt32Array(Vec::new()));
    let Some(text) =
        rid_of(args).and_then(|rid| shaped::shaped_texts().with(rid, |buffer| buffer.text.clone()))
    else {
        return Ok(empty());
    };
    use unicode_segmentation::UnicodeSegmentation;
    let mut out = Vec::new();
    let mut chars = 0;
    for (_, cluster) in text.grapheme_indices(true) {
        chars += cluster.chars().count();
        out.push(chars as i32);
    }
    Ok(Variant::PackedInt32Array(PackedInt32Array(out)))
}

fn m_shaped_word_breaks(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = || Variant::PackedInt32Array(PackedInt32Array(Vec::new()));
    let Some(text) =
        rid_of(args).and_then(|rid| shaped::shaped_texts().with(rid, |buffer| buffer.text.clone()))
    else {
        return Ok(empty());
    };
    use unicode_segmentation::UnicodeSegmentation;
    let mut out = Vec::new();
    for (byte, word) in text.split_word_bound_indices() {
        if word.chars().all(char::is_whitespace) {
            continue;
        }
        let start = text[..byte].chars().count();
        out.push(start as i32);
        out.push((start + word.chars().count()) as i32);
    }
    Ok(Variant::PackedInt32Array(PackedInt32Array(out)))
}

fn m_shaped_grapheme_bounds(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = rid_of(args) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let pos = arg_int(args, 1, 0).max(0) as usize;
    let bounds = shaped::shaped_texts()
        .with_mut(rid, |buffer| {
            buffer.shape();
            let mut before = 0.0;
            let mut after = 0.0;
            for glyph in &buffer.glyphs {
                if glyph.end <= pos {
                    before += glyph.advance;
                }
                if glyph.start <= pos {
                    after += glyph.advance;
                }
            }
            Vector2::new(before as f32, after as f32)
        })
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(bounds))
}

fn m_string_get_character_breaks(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let text = arg_string(args, 0);
    use unicode_segmentation::UnicodeSegmentation;
    let mut out = Vec::new();
    let mut chars = 0;
    for (_, cluster) in text.grapheme_indices(true) {
        chars += cluster.chars().count();
        out.push(chars as i32);
    }
    Ok(Variant::PackedInt32Array(PackedInt32Array(out)))
}

fn m_string_get_word_breaks(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let text = arg_string(args, 0);
    use unicode_segmentation::UnicodeSegmentation;
    let mut out = Vec::new();
    for (byte, word) in text.split_word_bound_indices() {
        if word.chars().all(char::is_whitespace) {
            continue;
        }
        let start = text[..byte].chars().count();
        out.push(start as i32);
        out.push((start + word.chars().count()) as i32);
    }
    Ok(Variant::PackedInt32Array(PackedInt32Array(out)))
}

mod feature {
    pub const SIMPLE_LAYOUT: u32 = 1 << 0;
    pub const SHAPING: u32 = 1 << 3;
    pub const BREAK_ITERATORS: u32 = 1 << 5;
    pub const FONT_DYNAMIC: u32 = 1 << 7;
}

mod constant {
    pub const BREAK_MANDATORY: i64 = 1 << 0;
    pub const BREAK_WORD_BOUND: i64 = 1 << 1;
    pub const BREAK_GRAPHEME_BOUND: i64 = 1 << 2;
    pub const BREAK_ADAPTIVE: i64 = 1 << 3;
    pub const BREAK_TRIM_EDGE_SPACES: i64 = 1 << 4;
    pub const BREAK_TRIM_INDENT: i64 = 1 << 5;
    pub const BREAK_TRIM_START_EDGE_SPACES: i64 = 1 << 6;
    pub const BREAK_TRIM_END_EDGE_SPACES: i64 = 1 << 7;

    pub const DIRECTION_AUTO: i64 = 0;
    pub const DIRECTION_LTR: i64 = 1;
    pub const DIRECTION_RTL: i64 = 2;
    pub const DIRECTION_INHERITED: i64 = 3;

    pub const ORIENTATION_HORIZONTAL: i64 = 0;
    pub const ORIENTATION_VERTICAL: i64 = 1;

    pub const FONT_ANTIALIASING_NONE: i64 = 0;
    pub const FONT_ANTIALIASING_GRAY: i64 = 1;
    pub const FONT_ANTIALIASING_LCD: i64 = 2;
}

struct MethodDef {
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
}

fn def(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults: Vec::new(),
        ret,
        call,
    }
}

fn with_defaults(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults,
        ret,
        call,
    }
}

fn rows() -> Vec<MethodDef> {
    use VariantType::*;
    vec![
        def("create_font", &[], Rid, m_create_font),
        def(
            "create_font_linked_variation",
            &[("font_rid", Rid)],
            Rid,
            m_create_font_linked_variation,
        ),
        def("create_shaped_text", &[], Rid, m_create_shaped_text),
        def("free_rid", &[("rid", Rid)], Nil, m_free_rid),
        def("has", &[("rid", Rid)], Bool, m_has),
        def("get_name", &[], String, m_get_name),
        def("get_short_name", &[], String, m_get_short_name),
        def("get_features", &[], Int, m_get_features),
        def("has_feature", &[("feature", Int)], Bool, m_has_feature),
        def(
            "is_locale_right_to_left",
            &[("locale", String)],
            Bool,
            m_is_locale_right_to_left,
        ),
        def(
            "font_set_data",
            &[("font_rid", Rid), ("data", PackedByteArray)],
            Nil,
            m_font_set_data,
        ),
        def(
            "font_get_ascent",
            &[("font_rid", Rid), ("size", Int)],
            Float,
            m_font_get_ascent,
        ),
        def(
            "font_get_descent",
            &[("font_rid", Rid), ("size", Int)],
            Float,
            m_font_get_descent,
        ),
        def(
            "font_set_ascent",
            &[("font_rid", Rid), ("size", Int), ("ascent", Float)],
            Nil,
            m_font_set_ascent,
        ),
        def(
            "font_set_descent",
            &[("font_rid", Rid), ("size", Int), ("descent", Float)],
            Nil,
            m_font_set_descent,
        ),
        def(
            "font_get_face_count",
            &[("font_rid", Rid)],
            Int,
            m_font_get_face_count,
        ),
        def(
            "font_get_face_index",
            &[("font_rid", Rid)],
            Int,
            m_font_get_face_index,
        ),
        def(
            "font_set_face_index",
            &[("font_rid", Rid), ("face_index", Int)],
            Nil,
            m_font_set_face_index,
        ),
        def(
            "font_get_glyph_advance",
            &[("font_rid", Rid), ("size", Int), ("glyph", Int)],
            Vector2,
            m_font_get_glyph_advance,
        ),
        def(
            "font_get_glyph_index",
            &[
                ("font_rid", Rid),
                ("size", Int),
                ("char", Int),
                ("variation_selector", Int),
            ],
            Int,
            m_font_get_glyph_index,
        ),
        def(
            "font_get_char_from_glyph_index",
            &[("font_rid", Rid), ("size", Int), ("glyph_index", Int)],
            Int,
            m_font_get_char_from_glyph_index,
        ),
        def(
            "font_get_kerning",
            &[("font_rid", Rid), ("size", Int), ("glyph_pair", Vector2i)],
            Vector2,
            m_font_get_kerning,
        ),
        def(
            "font_set_kerning",
            &[
                ("font_rid", Rid),
                ("size", Int),
                ("glyph_pair", Vector2i),
                ("kerning", Vector2),
            ],
            Nil,
            m_font_set_kerning,
        ),
        def(
            "font_remove_kerning",
            &[("font_rid", Rid), ("size", Int), ("glyph_pair", Vector2i)],
            Nil,
            m_font_remove_kerning,
        ),
        def(
            "font_clear_kerning_map",
            &[("font_rid", Rid), ("size", Int)],
            Nil,
            m_font_clear_kerning_map,
        ),
        def(
            "font_get_kerning_list",
            &[("font_rid", Rid), ("size", Int)],
            Array,
            m_font_get_kerning_list,
        ),
        def(
            "font_has_char",
            &[("font_rid", Rid), ("char", Int)],
            Bool,
            m_font_has_char,
        ),
        def(
            "font_get_name",
            &[("font_rid", Rid)],
            String,
            m_font_get_name,
        ),
        def(
            "font_set_name",
            &[("font_rid", Rid), ("name", String)],
            Nil,
            m_font_set_name,
        ),
        def(
            "font_get_style_name",
            &[("font_rid", Rid)],
            String,
            m_font_get_style_name,
        ),
        def(
            "font_set_style_name",
            &[("font_rid", Rid), ("name", String)],
            Nil,
            m_font_set_style_name,
        ),
        def(
            "font_get_embolden",
            &[("font_rid", Rid)],
            Float,
            m_font_get_embolden,
        ),
        def(
            "font_set_embolden",
            &[("font_rid", Rid), ("strength", Float)],
            Nil,
            m_font_set_embolden,
        ),
        def(
            "font_get_fixed_size",
            &[("font_rid", Rid)],
            Int,
            m_font_get_fixed_size,
        ),
        def(
            "font_set_fixed_size",
            &[("font_rid", Rid), ("size", Int)],
            Nil,
            m_font_set_fixed_size,
        ),
        def(
            "font_get_fixed_size_scale_mode",
            &[("font_rid", Rid)],
            Int,
            m_font_get_fixed_size_scale_mode,
        ),
        def(
            "font_set_fixed_size_scale_mode",
            &[("font_rid", Rid), ("fixed_size_scale_mode", Int)],
            Nil,
            m_font_set_fixed_size_scale_mode,
        ),
        def(
            "font_get_antialiasing",
            &[("font_rid", Rid)],
            Int,
            m_font_get_antialiasing,
        ),
        def(
            "font_set_antialiasing",
            &[("font_rid", Rid), ("antialiasing", Int)],
            Nil,
            m_font_set_antialiasing,
        ),
        def(
            "font_get_underline_position",
            &[("font_rid", Rid), ("size", Int)],
            Float,
            m_font_get_underline_position,
        ),
        def(
            "font_set_underline_position",
            &[
                ("font_rid", Rid),
                ("size", Int),
                ("underline_position", Float),
            ],
            Nil,
            m_font_set_underline_position,
        ),
        def(
            "font_get_underline_thickness",
            &[("font_rid", Rid), ("size", Int)],
            Float,
            m_font_get_underline_thickness,
        ),
        def(
            "font_set_underline_thickness",
            &[
                ("font_rid", Rid),
                ("size", Int),
                ("underline_thickness", Float),
            ],
            Nil,
            m_font_set_underline_thickness,
        ),
        with_defaults(
            "shaped_text_add_string",
            &[
                ("shaped", Rid),
                ("text", String),
                ("fonts", Array),
                ("size", Int),
                ("opentype_features", Dictionary),
                ("language", String),
                ("meta", Nil),
            ],
            vec![
                Variant::Int(16),
                Variant::Dictionary(bodot_core::variant::Dictionary::new()),
                Variant::String(GString::from_utf8("")),
                Variant::Nil,
            ],
            Bool,
            m_shaped_add_string,
        ),
        def(
            "shaped_text_clear",
            &[("shaped_text", Rid)],
            Nil,
            m_shaped_clear,
        ),
        def(
            "shaped_text_get_width",
            &[("shaped_text", Rid)],
            Float,
            m_shaped_width,
        ),
        def(
            "shaped_text_get_ascent",
            &[("shaped_text", Rid)],
            Float,
            m_shaped_ascent,
        ),
        def(
            "shaped_text_get_descent",
            &[("shaped_text", Rid)],
            Float,
            m_shaped_descent,
        ),
        def(
            "shaped_text_get_size",
            &[("shaped_text", Rid)],
            Vector2,
            m_shaped_size,
        ),
        def(
            "shaped_text_get_range",
            &[("shaped_text", Rid)],
            Vector2i,
            m_shaped_range,
        ),
        def(
            "shaped_text_get_glyph_count",
            &[("shaped_text", Rid)],
            Int,
            m_shaped_glyph_count,
        ),
        def(
            "shaped_text_get_glyphs",
            &[("shaped_text", Rid)],
            Array,
            m_shaped_glyphs,
        ),
        def(
            "shaped_text_is_ready",
            &[("shaped_text", Rid)],
            Bool,
            m_shaped_is_ready,
        ),
        def(
            "shaped_text_has_visible_chars",
            &[("shaped_text", Rid)],
            Bool,
            m_shaped_has_visible_chars,
        ),
        with_defaults(
            "shaped_text_get_line_breaks",
            &[
                ("shaped", Rid),
                ("width", Float),
                ("start", Int),
                ("break_flags", Int),
            ],
            vec![Variant::Int(0), Variant::Int(3)],
            PackedInt32Array,
            m_shaped_line_breaks,
        ),
        def(
            "shaped_text_duplicate",
            &[("rid", Rid)],
            Rid,
            m_shaped_duplicate,
        ),
        with_defaults(
            "shaped_text_set_direction",
            &[("shaped", Rid), ("direction", Int)],
            vec![Variant::Int(0)],
            Nil,
            m_shaped_set_direction,
        ),
        def(
            "shaped_text_get_direction",
            &[("shaped", Rid)],
            Int,
            m_shaped_get_direction,
        ),
        def(
            "shaped_text_get_inferred_direction",
            &[("shaped", Rid)],
            Int,
            m_shaped_get_inferred_direction,
        ),
        with_defaults(
            "shaped_text_set_orientation",
            &[("shaped", Rid), ("orientation", Int)],
            vec![Variant::Int(0)],
            Nil,
            m_shaped_set_orientation,
        ),
        def(
            "shaped_text_get_orientation",
            &[("shaped", Rid)],
            Int,
            m_shaped_get_orientation,
        ),
        def("shaped_text_shape", &[("shaped", Rid)], Nil, m_shaped_shape),
        def(
            "shaped_text_sort_logical",
            &[("shaped", Rid)],
            Nil,
            m_shaped_sort_logical,
        ),
        def(
            "shaped_text_get_character_breaks",
            &[("shaped", Rid)],
            PackedInt32Array,
            m_shaped_character_breaks,
        ),
        with_defaults(
            "shaped_text_get_word_breaks",
            &[
                ("shaped", Rid),
                ("grapheme_flags", Int),
                ("skip_grapheme_flags", Int),
            ],
            vec![Variant::Int(264), Variant::Int(4)],
            PackedInt32Array,
            m_shaped_word_breaks,
        ),
        def(
            "shaped_text_get_grapheme_bounds",
            &[("shaped", Rid), ("pos", Int)],
            Vector2,
            m_shaped_grapheme_bounds,
        ),
        with_defaults(
            "string_get_character_breaks",
            &[("string", String), ("language", String)],
            vec![Variant::String(GString::from_utf8(""))],
            PackedInt32Array,
            m_string_get_character_breaks,
        ),
        with_defaults(
            "string_get_word_breaks",
            &[
                ("string", String),
                ("language", String),
                ("chars_per_line", Int),
            ],
            vec![Variant::String(GString::from_utf8("")), Variant::Int(0)],
            PackedInt32Array,
            m_string_get_word_breaks,
        ),
    ]
}

/// Register `TextServer`. Safe to call from every scene initializer.
pub fn init_text_server_classes() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        bodot_core::object::init_object_classes();
        let mut builder = ClassInfo::new("TextServer", Some("Object")).constructor(|| Box::new(()));
        for (name, value) in [
            ("BREAK_MANDATORY", constant::BREAK_MANDATORY),
            ("BREAK_WORD_BOUND", constant::BREAK_WORD_BOUND),
            ("BREAK_GRAPHEME_BOUND", constant::BREAK_GRAPHEME_BOUND),
            ("BREAK_ADAPTIVE", constant::BREAK_ADAPTIVE),
            ("BREAK_TRIM_EDGE_SPACES", constant::BREAK_TRIM_EDGE_SPACES),
            ("BREAK_TRIM_INDENT", constant::BREAK_TRIM_INDENT),
            (
                "BREAK_TRIM_START_EDGE_SPACES",
                constant::BREAK_TRIM_START_EDGE_SPACES,
            ),
            (
                "BREAK_TRIM_END_EDGE_SPACES",
                constant::BREAK_TRIM_END_EDGE_SPACES,
            ),
            ("DIRECTION_AUTO", constant::DIRECTION_AUTO),
            ("DIRECTION_LTR", constant::DIRECTION_LTR),
            ("DIRECTION_RTL", constant::DIRECTION_RTL),
            ("DIRECTION_INHERITED", constant::DIRECTION_INHERITED),
            ("ORIENTATION_HORIZONTAL", constant::ORIENTATION_HORIZONTAL),
            ("ORIENTATION_VERTICAL", constant::ORIENTATION_VERTICAL),
            ("FONT_ANTIALIASING_NONE", constant::FONT_ANTIALIASING_NONE),
            ("FONT_ANTIALIASING_GRAY", constant::FONT_ANTIALIASING_GRAY),
            ("FONT_ANTIALIASING_LCD", constant::FONT_ANTIALIASING_LCD),
        ] {
            builder = builder.constant(name, value);
        }
        for method_def in rows() {
            let info = if method_def.defaults.is_empty() {
                method(
                    method_def.name,
                    method_def.args,
                    method_def.ret,
                    method_def.call,
                )
            } else {
                bodot_core::object::method_with_defaults(
                    method_def.name,
                    method_def.args,
                    &method_def.defaults,
                    method_def.ret,
                    method_def.call,
                )
            };
            builder = builder.method(info);
        }
        register_class(builder).unwrap();
    });
}
