//! A1: saving and loading a resource with a built-in sub-resource must be a
//! byte-identical round trip in both the text (`.tres`) and binary (`.res`)
//! formats.

use bodot_core::io::image::{make_image, ImageFormat};
use bodot_core::io::resource_loader::{ResourceLoader, ResourceSaver};
use bodot_core::object::{class_db, ObjectHandle};
use bodot_core::variant::Variant;
use bodot_core::math::Color;
use bodot_scene::sprite_2d::make_image_texture;

fn atlas_with_texture() -> ObjectHandle {
    bodot_scene::bag_classes::init_bag_classes();
    bodot_scene::sprite_2d::init_texture_classes();
    let image = make_image(2, 2, ImageFormat::Rgba8);
    image
        .lock()
        .unwrap()
        .call(
            "fill",
            &[Variant::Color(Color::new(1.0, 0.0, 0.0, 1.0))],
        )
        .unwrap();
    let texture = make_image_texture(&image);
    let texture_id = texture.lock().unwrap().get_instance_id().get_id();
    let atlas = class_db().instantiate("AtlasTexture").expect("AtlasTexture");
    atlas
        .lock()
        .unwrap()
        .set("atlas", Variant::Object(texture_id));
    atlas
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("bodt-resource-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn round_trip(extension: &str) {
    let atlas = atlas_with_texture();
    let first_path = temp(&format!("atlas-first.{extension}"));
    ResourceSaver::save(&atlas, first_path.to_str().unwrap()).expect("save");
    let first = std::fs::read(&first_path).unwrap();
    assert!(
        first.len() > 32,
        "{extension}: the saved file must carry the resource data, got {} bytes",
        first.len()
    );

    let loaded = ResourceLoader::load(first_path.to_str().unwrap()).expect("load");
    let reference = loaded.lock().unwrap().get("atlas");
    let Variant::Object(id) = reference else {
        panic!("{extension}: the atlas reference did not survive the round trip: {reference:?}");
    };
    let texture = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
        .expect("referenced texture");
    assert_eq!(texture.lock().unwrap().get_class().to_string(), "ImageTexture");

    // Saving the loaded object back to its own path must reproduce the file
    // byte for byte; the path is part of the serialized state, so a different
    // destination would legitimately change `resource_path`.
    ResourceSaver::save(&loaded, first_path.to_str().unwrap()).expect("re-save");
    let second = std::fs::read(&first_path).unwrap();
    assert_eq!(
        first,
        second,
        "{extension}: loading and saving again must reproduce the same bytes"
    );
}

#[test]
fn tres_round_trip_is_byte_identical() {
    round_trip("tres");
}

#[test]
fn res_round_trip_is_byte_identical() {
    round_trip("res");
}

#[test]
fn external_references_survive_the_round_trip() {
    let atlas = atlas_with_texture();
    let texture_id = match atlas.lock().unwrap().get("atlas") {
        Variant::Object(id) => id,
        other => panic!("expected a texture reference, got {other:?}"),
    };
    let texture = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(texture_id))
        .expect("texture");
    let texture_path = temp("texture.tres");
    ResourceSaver::save(&texture, texture_path.to_str().unwrap()).expect("save texture");
    let atlas_path = temp("atlas-external.tres");
    ResourceSaver::save(&atlas, atlas_path.to_str().unwrap()).expect("save atlas");

    let text = std::fs::read_to_string(&atlas_path).unwrap();
    assert!(text.contains("ext_resource"), "a saved texture is an external reference:\n{text}");
    assert!(
        text.contains(texture_path.to_str().unwrap()),
        "the external path must be recorded:\n{text}"
    );

    let loaded = ResourceLoader::load(atlas_path.to_str().unwrap()).expect("load atlas");
    let Variant::Object(id) = loaded.lock().unwrap().get("atlas") else {
        panic!("the external reference was lost");
    };
    let restored = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
        .expect("restored texture");
    assert_eq!(
        restored.lock().unwrap().get_path(),
        texture_path.to_str().unwrap(),
        "the reference must resolve to the saved file"
    );
}
