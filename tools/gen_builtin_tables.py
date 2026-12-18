#!/usr/bin/env python3
"""Generates `crates/bodot-modules/src/gdscript/builtins.rs` from the upstream
`doc/classes/@GlobalScope.xml` of a Godot checkout.

Usage: python3 tools/gen_builtin_tables.py [path/to/@GlobalScope.xml]
"""

import pathlib
import sys
import xml.etree.ElementTree as ET

DEFAULT_XML = "/workspace/godot-4.8-stable/doc/classes/@GlobalScope.xml"

TYPE_MAP = {
    "void": "Void",
    "Variant": "Variant",
    "bool": "Bool",
    "int": "Int",
    "float": "Float",
    "String": "String",
    "StringName": "StringName",
    "NodePath": "NodePath",
    "RID": "Rid",
    "Callable": "Callable",
    "Signal": "Signal",
    "Array": "Array(None)",
    "Dictionary": "Dictionary(None, None)",
    "PackedByteArray": "PackedByteArray",
    "PackedInt32Array": "PackedInt32Array",
    "PackedInt64Array": "PackedInt64Array",
    "PackedFloat32Array": "PackedFloat32Array",
    "PackedFloat64Array": "PackedFloat64Array",
    "PackedStringArray": "PackedStringArray",
    "PackedVector2Array": "PackedVector2Array",
    "PackedVector3Array": "PackedVector3Array",
    "PackedVector4Array": "PackedVector4Array",
    "PackedColorArray": "PackedColorArray",
    "Vector2": "Vector2",
    "Vector2i": "Vector2i",
    "Vector3": "Vector3",
    "Vector3i": "Vector3i",
    "Vector4": "Vector4",
    "Vector4i": "Vector4i",
    "Rect2": "Rect2",
    "Rect2i": "Rect2i",
    "Transform2D": "Transform2D",
    "Transform3D": "Transform3D",
    "Plane": "Plane",
    "Quaternion": "Quaternion",
    "AABB": "Aabb",
    "Basis": "Basis",
    "Projection": "Projection",
    "Color": "Color",
    "Object": 'Object("Object".to_string())',
}


def rust_type(name: str) -> str:
    return TYPE_MAP.get(name, f'Object("{name}".to_string())')


def rust_value(value: str) -> str:
    try:
        return f"Variant::Int({int(value)})"
    except ValueError:
        pass
    number = float(value)
    if number != number:
        return "Variant::Float(f64::NAN)"
    if number == float("inf"):
        return "Variant::Float(f64::INFINITY)"
    if number == float("-inf"):
        return "Variant::Float(f64::NEG_INFINITY)"
    return f"Variant::Float({value!r})"


def generate(xml_path: str) -> str:
    root = ET.parse(xml_path).getroot()

    methods = []
    for method in root.find("methods").findall("method"):
        name = method.get("name")
        ret = method.find("return")
        ret_type = rust_type(ret.get("type") if ret is not None else "Variant")
        count = len(method.findall("param"))
        if method.get("qualifiers") == "vararg":
            low, high = count, "usize::MAX"
        else:
            low = high = count
        methods.append((name, low, high, ret_type))
    methods.sort(key=lambda entry: entry[0])

    constants = []
    values = []
    for constant in root.find("constants").findall("constant"):
        name = constant.get("name")
        value = constant.get("value", "")
        if constant.get("enum") is not None:
            ty = "Int"
        else:
            try:
                int(value)
                ty = "Int"
            except ValueError:
                try:
                    float(value)
                    ty = "Float"
                except ValueError:
                    ty = "Variant"
        constants.append((name, ty))
        values.append((name, value))
    constants.sort(key=lambda entry: entry[0])
    values.sort(key=lambda entry: entry[0])

    members = root.find("members")
    singletons = [
        (member.get("name"), member.get("type"))
        for member in (members.findall("member") if members is not None else [])
    ]
    singletons.sort(key=lambda entry: entry[0])

    lines = [
        "//! Generated from `doc/classes/@GlobalScope.xml` (Godot 4.8-stable).",
        "//! Regenerate with `python3 tools/gen_builtin_tables.py`.",
        "",
        "use super::analyzer::GDScriptType;",
        "use bodot_core::variant::Variant;",
        "",
        "/// `@GlobalScope` utility functions: (min args, max args, return type).",
        "pub fn global_function(name: &str) -> Option<(usize, usize, GDScriptType)> {",
        "    use GDScriptType::*;",
        "    Some(match name {",
    ]
    lines += [f'        "{name}" => ({low}, {high}, {ret}),' for name, low, high, ret in methods]
    lines += [
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// `@GlobalScope` constants.",
        "pub fn global_constant(name: &str) -> Option<GDScriptType> {",
        "    use GDScriptType::*;",
        "    Some(match name {",
    ]
    lines += [f'        "{name}" => {ty},' for name, ty in constants]
    lines += [
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// `@GlobalScope` constants as runtime values.",
        "pub fn global_constant_value(name: &str) -> Option<Variant> {",
        "    use bodot_core::variant::Variant;",
        "    Some(match name {",
    ]
    lines += [f'        "{name}" => {rust_value(value)},' for name, value in values]
    lines += [
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// `@GlobalScope` singleton members.",
        "pub fn global_singleton(name: &str) -> Option<GDScriptType> {",
        "    Some(match name {",
    ]
    lines += [
        f'        "{name}" => GDScriptType::Object("{ty}".to_string()),'
        for name, ty in singletons
    ]
    lines += [
        "        _ => return None,",
        "    })",
        "}",
        "",
    ]
    return "\n".join(lines)


def main() -> None:
    source = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_XML
    target = (
        pathlib.Path(__file__).resolve().parent.parent
        / "crates/bodot-modules/src/gdscript/builtins.rs"
    )
    target.write_text(generate(source))
    print(f"wrote {target}")


if __name__ == "__main__":
    main()
