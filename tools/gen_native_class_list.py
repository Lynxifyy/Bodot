#!/usr/bin/env python3
"""Regenerates crates/bodot-modules/src/gdscript/native_classes.rs from
parity_manifest.json. The analyzer uses the upstream class list to tell an
unknown identifier from a native class that Bodot has not implemented yet.
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/bodot-modules/src/gdscript/native_classes.rs"


def main() -> None:
    manifest = json.loads((ROOT / "parity_manifest.json").read_text())
    names = sorted(n for n in manifest["classes"] if not n.startswith("@"))
    lines = [
        "//! Native class names from `parity_manifest.json` (generated).",
        "//!",
        "//! Regenerate with `python3 tools/gen_native_class_list.py`; do not edit.",
        "",
        "/// Every native class name in Godot 4.8, sorted.",
        "pub const NATIVE_CLASSES: &[&str] = &[",
    ]
    for i in range(0, len(names), 5):
        chunk = ", ".join(f'"{name}"' for name in names[i : i + 5])
        lines.append(f"    {chunk},")
    lines += [
        "];",
        "",
        "/// True when `name` is a native class known to Godot 4.8.",
        "pub fn is_native_class(name: &str) -> bool {",
        "    NATIVE_CLASSES.binary_search(&name).is_ok()",
        "}",
        "",
    ]
    OUT.write_text("\n".join(lines))
    print(f"wrote {OUT} ({len(names)} classes)")


if __name__ == "__main__":
    main()
