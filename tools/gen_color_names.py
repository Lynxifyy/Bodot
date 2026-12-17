#!/usr/bin/env python3
"""Regenerate `crates/bodot-core/src/math/named_colors.rs` from upstream Godot."""
import pathlib
import re
import sys

src = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/workspace/godot-4.8-stable/core/math/color_names.inc")
entries = re.findall(r'\{\s*"([A-Z0-9_]+)"\s*,\s*Color::hex\((0x[0-9A-Fa-f]{8})\)\s*\}', src.read_text())
out = pathlib.Path(__file__).resolve().parent.parent / "crates/bodot-core/src/math/named_colors.rs"
lines = [
    "//! Named colors, generated from `core/math/color_names.inc` (Godot 4.8).",
    "//! Regenerate with `tools/gen_color_names.py`.",
    "",
    "/// `(NAME, 0xRRGGBBAA)` pairs in upstream order.",
    "pub const NAMED_COLORS: &[(&str, u32)] = &[",
]
lines += [f'    ("{name}", {val}),' for name, val in entries]
lines.append("];")
out.write_text("\n".join(lines) + "\n")
print(f"wrote {len(entries)} named colors to {out}")
