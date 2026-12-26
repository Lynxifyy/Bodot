use std::sync::{Arc, Mutex};

use bodot_core::object::Object;
use bodot_core::rid::Rid;
use bodot_core::string::GString;
use bodot_core::variant::{Array, Dictionary, PackedByteArray, Variant};

use super::class::init_text_server_classes;

const INTER: &[u8] = include_bytes!("../../tests/fixtures/Inter_Regular.ttf");
const DEVANAGARI: &[u8] = include_bytes!("../../tests/fixtures/NotoSansDevanagari_Regular.ttf");

fn server() -> Arc<Mutex<Object>> {
    init_text_server_classes();
    Object::new("TextServer").unwrap()
}

fn load_font(server: &mut Object, data: &[u8]) -> Rid {
    let rid = match server.call("create_font", &[]).unwrap() {
        Variant::Rid(rid) => rid,
        other => panic!("create_font returned {other:?}"),
    };
    server
        .call(
            "font_set_data",
            &[
                Variant::Rid(rid),
                Variant::PackedByteArray(PackedByteArray(data.to_vec())),
            ],
        )
        .unwrap();
    rid
}

fn shaped(server: &mut Object, text: &str, font: Rid, size: i64) -> Rid {
    let rid = match server.call("create_shaped_text", &[]).unwrap() {
        Variant::Rid(rid) => rid,
        other => panic!("create_shaped_text returned {other:?}"),
    };
    let fonts = Array::new();
    fonts.push_back(Variant::Rid(font));
    let added = server
        .call(
            "shaped_text_add_string",
            &[
                Variant::Rid(rid),
                Variant::String(GString::from_utf8(text)),
                Variant::Array(fonts),
                Variant::Int(size),
                Variant::Dictionary(Dictionary::new()),
                Variant::String(GString::from_utf8("en")),
                Variant::Nil,
            ],
        )
        .unwrap();
    assert_eq!(added, Variant::Bool(true));
    rid
}

fn breaks(server: &mut Object, rid: Rid, width: f64, flags: i64) -> Vec<(i64, i64)> {
    match server
        .call(
            "shaped_text_get_line_breaks",
            &[
                Variant::Rid(rid),
                Variant::Float(width),
                Variant::Int(0),
                Variant::Int(flags),
            ],
        )
        .unwrap()
    {
        Variant::PackedInt32Array(ranges) => ranges
            .0
            .chunks_exact(2)
            .map(|pair| (i64::from(pair[0]), i64::from(pair[1])))
            .collect(),
        other => panic!("line breaks returned {other:?}"),
    }
}

fn width(server: &mut Object, rid: Rid) -> f64 {
    match server
        .call("shaped_text_get_width", &[Variant::Rid(rid)])
        .unwrap()
    {
        Variant::Float(value) => value,
        other => panic!("width returned {other:?}"),
    }
}

fn sample_200_words() -> String {
    (0..200)
        .map(|index| format!("word{index}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn wraps_two_hundred_words_at_three_widths() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);
    let text = sample_200_words();
    let rid = shaped(&mut server, &text, font, 16);

    let narrow = breaks(&mut server, rid, 220.0, 3);
    let medium = breaks(&mut server, rid, 440.0, 3);
    let wide = breaks(&mut server, rid, 880.0, 3);

    assert_eq!(narrow.len(), 66);
    assert_eq!(medium.len(), 31);
    assert_eq!(wide.len(), 16);
    assert_eq!(&narrow[..4], &[(0, 24), (24, 48), (48, 74), (74, 95)]);
    assert_eq!(
        &narrow[62..],
        &[(1402, 1426), (1426, 1450), (1450, 1474), (1474, 1489)]
    );
    assert_eq!(&medium[..4], &[(0, 48), (48, 95), (95, 144), (144, 193)]);
    assert_eq!(&wide[..4], &[(0, 102), (102, 200), (200, 298), (298, 396)]);
    for lines in [&narrow, &medium, &wide] {
        let mut previous = 0;
        for (start, end) in lines {
            assert_eq!(*start, previous);
            assert!(end > start);
            previous = *end;
        }
        assert_eq!(previous, text.chars().count() as i64);
    }
}

#[test]
fn keeps_hard_breaks_and_empty_lines() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);
    let rid = shaped(&mut server, "alpha beta\nGamma delta\n\nomega", font, 16);
    assert_eq!(
        breaks(&mut server, rid, 1000.0, 3),
        vec![(0, 11), (11, 23), (23, 24), (24, 29)]
    );
}

#[test]
fn empty_text_has_no_lines() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);
    let rid = shaped(&mut server, "", font, 16);
    assert!(breaks(&mut server, rid, 100.0, 3).is_empty());
    assert_eq!(width(&mut server, rid), 0.0);
}

#[test]
fn adaptive_breaks_an_unbreakable_word() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);
    let text = "supercalifragilisticexpialidocious";
    let rid = shaped(&mut server, text, font, 16);

    let unbounded = breaks(&mut server, rid, 80.0, 3);
    assert_eq!(unbounded, vec![(0, text.chars().count() as i64)]);

    let adaptive = breaks(&mut server, rid, 80.0, 3 | 8);
    assert_eq!(adaptive, vec![(0, 10), (10, 21), (21, 31), (31, 34)]);
}

#[test]
fn unicode_line_break_not_ascii_space_only() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);

    let em_dash = shaped(&mut server, "alpha—beta", font, 16);
    assert_eq!(breaks(&mut server, em_dash, 55.0, 3), vec![(0, 5), (5, 10)]);

    let nbsp = shaped(&mut server, "alpha\u{00a0}beta gamma", font, 16);
    let lines = breaks(&mut server, nbsp, 80.0, 3);
    assert_eq!(
        lines[0],
        (0, 11),
        "NBSP must not be treated as a break: {lines:?}"
    );
}

#[test]
fn font_metrics_scale_linearly() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);

    let ascent_16 = match server
        .call("font_get_ascent", &[Variant::Rid(font), Variant::Int(16)])
        .unwrap()
    {
        Variant::Float(value) => value,
        other => panic!("ascent returned {other:?}"),
    };
    let ascent_32 = match server
        .call("font_get_ascent", &[Variant::Rid(font), Variant::Int(32)])
        .unwrap()
    {
        Variant::Float(value) => value,
        other => panic!("ascent returned {other:?}"),
    };
    assert!((ascent_32 - ascent_16 * 2.0).abs() < 1e-6);
    assert!(ascent_16 > 10.0 && ascent_16 < 18.0);

    let glyph = match server
        .call(
            "font_get_glyph_index",
            &[
                Variant::Rid(font),
                Variant::Int(16),
                Variant::Int(i64::from('A' as u32)),
                Variant::Int(0),
            ],
        )
        .unwrap()
    {
        Variant::Int(value) => value,
        other => panic!("glyph index returned {other:?}"),
    };
    let advance_16 = match server
        .call(
            "font_get_glyph_advance",
            &[Variant::Rid(font), Variant::Int(16), Variant::Int(glyph)],
        )
        .unwrap()
    {
        Variant::Vector2(value) => f64::from(value.x),
        other => panic!("glyph advance returned {other:?}"),
    };
    let advance_32 = match server
        .call(
            "font_get_glyph_advance",
            &[Variant::Rid(font), Variant::Int(32), Variant::Int(glyph)],
        )
        .unwrap()
    {
        Variant::Vector2(value) => f64::from(value.x),
        other => panic!("glyph advance returned {other:?}"),
    };
    assert!((advance_32 - advance_16 * 2.0).abs() < 1e-6);
    assert!(advance_16 > 8.0 && advance_16 < 12.0);

    let text_16 = shaped(&mut server, "Hello world", font, 16);
    let text_32 = shaped(&mut server, "Hello world", font, 32);
    let width_16 = width(&mut server, text_16);
    let width_32 = width(&mut server, text_32);
    assert!((width_32 - width_16 * 2.0).abs() < 1e-6);
}

#[test]
fn shaped_glyphs_and_clearing() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);
    let rid = shaped(&mut server, "Hello", font, 16);

    let count = match server
        .call("shaped_text_get_glyph_count", &[Variant::Rid(rid)])
        .unwrap()
    {
        Variant::Int(value) => value,
        other => panic!("glyph count returned {other:?}"),
    };
    assert_eq!(count, 5);
    assert_eq!(
        server
            .call("shaped_text_get_range", &[Variant::Rid(rid)])
            .unwrap(),
        Variant::Vector2i(bodot_core::math::Vector2i { x: 0, y: 5 })
    );
    assert!(width(&mut server, rid) > 30.0);

    server
        .call("shaped_text_clear", &[Variant::Rid(rid)])
        .unwrap();
    assert_eq!(width(&mut server, rid), 0.0);
    assert_eq!(
        server.call("has", &[Variant::Rid(rid)]).unwrap(),
        Variant::Bool(true),
        "clear empties the buffer; it must not free the RID"
    );
}

#[test]
fn complex_script_uses_clusters_not_codepoints() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, DEVANAGARI);
    let rid = shaped(&mut server, "नमस्ते", font, 32);
    let count = match server
        .call("shaped_text_get_glyph_count", &[Variant::Rid(rid)])
        .unwrap()
    {
        Variant::Int(value) => value,
        other => panic!("glyph count returned {other:?}"),
    };
    println!(
        "devanagari glyphs={count} width={}",
        width(&mut server, rid)
    );
    assert!(count > 0 && count < 6);
    assert!(width(&mut server, rid) > 0.0);
}

#[test]
fn shaping_applies_gpos_kerning_and_overrides_round_trip() {
    let server = server();
    let mut server = server.lock().unwrap();
    let font = load_font(&mut server, INTER);

    let av = shaped(&mut server, "AV", font, 48);
    let a = shaped(&mut server, "A", font, 48);
    let v = shaped(&mut server, "V", font, 48);
    let av_width = width(&mut server, av);
    let pair_width = width(&mut server, a) + width(&mut server, v);
    assert!(
        av_width < pair_width - 0.5,
        "Inter's GPOS AV pair should kern: {av_width} vs {pair_width}"
    );

    let pair = bodot_core::math::Vector2i { x: 1, y: 2 };
    server
        .call(
            "font_set_kerning",
            &[
                Variant::Rid(font),
                Variant::Int(48),
                Variant::Vector2i(pair),
                Variant::Vector2(bodot_core::math::Vector2::new(-7.0, 0.0)),
            ],
        )
        .unwrap();
    assert_eq!(
        server
            .call(
                "font_get_kerning",
                &[
                    Variant::Rid(font),
                    Variant::Int(48),
                    Variant::Vector2i(pair)
                ],
            )
            .unwrap(),
        Variant::Vector2(bodot_core::math::Vector2::new(-7.0, 0.0))
    );
    let list = server
        .call(
            "font_get_kerning_list",
            &[Variant::Rid(font), Variant::Int(48)],
        )
        .unwrap();
    assert_eq!(
        list,
        Variant::Array({
            let array = Array::new();
            array.push_back(Variant::Vector2i(pair));
            array
        })
    );
    server
        .call(
            "font_clear_kerning_map",
            &[Variant::Rid(font), Variant::Int(48)],
        )
        .unwrap();
    assert_eq!(
        server
            .call(
                "font_get_kerning",
                &[
                    Variant::Rid(font),
                    Variant::Int(48),
                    Variant::Vector2i(pair)
                ],
            )
            .unwrap(),
        Variant::Vector2(bodot_core::math::Vector2::ZERO)
    );
}
