#!/usr/bin/env python3
"""Sync `parity_manifest.json` class statuses with the Rust sources.

The manifest is the authoritative work list, but its status column is only
useful if it follows the code. This tool reads every `ClassInfo::new("Name")`
registration in `crates/`, counts the methods and properties registered on the
same builder chain, and derives a status per class:

    not_started      no `ClassInfo::new` registration
    in_progress      registered, public surface still incomplete
    parity_verified  every upstream method and property registered, and the
                     class is exercised from a `#[cfg(test)] mod tests` block

`--apply` (default) writes the JSON and the status marks in PARITY_MANIFEST.md.
`--check` reports drift and exits 1, for CI.

Usage:
    python3 tools/sync_manifest_status.py [--check] [--root PATH]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

CLASS_RE = re.compile(r'ClassInfo::new\(\s*"([^"]+)"|register_joint_class\(\s*"([^"]+)"')
METHOD_RE = re.compile(
    r'\.method\(\s*(?:(?:[A-Za-z_][\w:]*::)?method|method_with_defaults)\(\s*"([^"]+)"'
)
PROPERTY_TABLE_RE = re.compile(r"\w+_properties!\s*\{([^}]*)\}", re.S)
PROP_CLASS_TABLE_RE = re.compile(r"prop_class!\s*\{\s*(\w+)\s*,([^}]*)\}", re.S)
PROPERTY_ROW_RE = re.compile(r'^\s*"([^"]+)"\s*,', re.M)

PROPERTY_RE = re.compile(
    r'(?:(?:PropertyInfo::new\(|prop\(|property\(|subdivision_property!\(|text_prop!\(|'
    r'\w*property!\(\s*(?:[A-Za-z_][\w:<>]*,\s*)?))\s*"([^"]+)"'
)
TEST_MOD_RE = re.compile(r"#\[cfg\(test\)\]\s*mod\s+\w+\s*\{")
# `reg("Name", "Parent", NAME_ROWS)` tables in bag_classes.rs.
METHODDEF_RE = re.compile(
    r'\.method\(\s*(?:(?:[A-Za-z_][\w:]*::)?method|method_with_defaults|method_vararg)\(\s*"([^"]+)"'
)
# Server classes with a `rows() -> Vec<MethodDef>` table use `def("name", ...)`.
METHODDEF_ROW_RE = re.compile(r'\b(?:def|with_defaults)\(\s*"([a-z0-9_]+)"')
CLASSINFO_RE = re.compile(r'ClassInfo::new\(\s*"([^"]+)"')
BAG_REG_RE = re.compile(r'(?:reg|reg_props)\(\s*"([^"]+)"\s*,\s*"[^"]+"\s*,\s*([A-Z0-9_]+_ROWS)')
BAG_ROW_RE = re.compile(r'\(\s*"([A-Za-z0-9_]+)",\s*&\[')
# `reg_props("Name", "Parent", NAME_ROWS, NAME_PROPS)` with a `const` name list.
BAG_PROPS_RE = re.compile(
    r'reg_props\(\s*"([^"]+)"\s*,\s*"[^"]+"\s*,\s*[A-Z0-9_]+_ROWS\s*,\s*([A-Za-z0-9_:]+)',
    re.S,
)
STR_LIST_RE = re.compile(r'"([^"]+)"')
# `fn reg_name() { ... ClassInfo::new("X" ...) ... for ... in X_ROWS ... }`
BAG_FN_RE = re.compile(r"fn reg_\w+\(\)\s*\{(.*?)\n\}", re.S)
BAG_FN_CLASS_RE = re.compile(r'ClassInfo::new\("([^"]+)"')
BAG_FN_ROWS_RE = re.compile(r'in ([A-Z0-9_]+_ROWS)')
TABLE_METHOD_RE = re.compile(
    r'(?:"([a-z0-9_]+)", vec!\[|method(?:_with_defaults)?\(\s*"([a-z0-9_]+)")'
)
# Builtin classes dispatch through a `METHODS: &[MethodSpec]` table.
SPEC_RE = re.compile(r'\bspec(?:_factory|_static)?\(\s*"([^"]+)"')
# The physics servers register their surface in a method table instead of a
# `ClassInfo` builder chain.
SERVER_TABLES = {
    "PhysicsServer2D": "physics_2d",
    "PhysicsServer3D": "physics_3d",
}
TABLE_ROW_RE = re.compile(r"^\| (\[[ x~]\]) \| `([^`]+)` \|(.*)$", re.MULTILINE)

STATUS_MARK = {
    "not_started": "[ ]",
    "in_progress": "[~]",
    "parity_verified": "[x]",
}


def scan_sources(crates: Path) -> tuple[dict[str, dict], set[str]]:
    """Map class name -> registered methods/properties, plus classes used in tests."""
    registered: dict[str, dict] = {}
    tested: set[str] = set()
    for path in sorted(crates.rglob("*.rs")):
        text = path.read_text(encoding="utf-8", errors="replace")
        table_props = set()
        for table in PROPERTY_TABLE_RE.findall(text):
            table_props.update(PROPERTY_ROW_RE.findall(table))
        per_class_tables = {}
        for state, table in PROP_CLASS_TABLE_RE.findall(text):
            class_name = state.removesuffix("State")
            per_class_tables.setdefault(class_name, set()).update(
                PROPERTY_ROW_RE.findall(table)
            )
        sections = CLASSINFO_RE.split(text)
        for index in range(1, len(sections) - 1, 2):
            class_name = sections[index]
            body = sections[index + 1]
            entry = registered.setdefault(
                class_name, {"methods": set(), "properties": set(), "files": set()}
            )
            entry["methods"].update(METHODDEF_RE.findall(body))
            entry["files"].add(str(path))
        for class_name in CLASSINFO_RE.findall(text):
            registered.setdefault(
                class_name, {"methods": set(), "properties": set(), "files": set()}
            )["files"].add(str(path))
        if "fn rows() -> Vec<MethodDef>" in text:
            row_methods = METHODDEF_ROW_RE.findall(text)
            for class_name in CLASSINFO_RE.findall(text):
                registered[class_name]["methods"].update(row_methods)
        for body in re.findall(
            r"fn methods\(\)\s*->\s*Vec<[^>]+>\s*\{(.*?)\n\}", text, re.S
        ):
            builder_methods = re.findall(
                r"\b(?:method|method_with_defaults)\(\s*\"([^\"]+)\"", body
            )
            for class_name in CLASSINFO_RE.findall(text):
                registered[class_name]["methods"].update(builder_methods)
        if "pub const IMPLEMENTED: &[&str]" in text:
            block = re.search(
                r"pub const IMPLEMENTED: &\[&str\] = &\[(.*?)\n\];", text, re.S
            )
            if block:
                entry = registered.setdefault(
                    "@GlobalScope",
                    {"methods": set(), "properties": set(), "files": set()},
                )
                entry["properties"].update(STR_LIST_RE.findall(block.group(1)))
                entry["files"].add(path.name)
        if "const METHODS: &[MethodSpec]" in text:
            for class_name in CLASSINFO_RE.findall(text):
                registered.setdefault(
                    class_name, {"methods": set(), "properties": set(), "files": set()}
                )["methods"].update(SPEC_RE.findall(text))
        if path.name in ("bag_classes.rs", "scaffold_classes.rs"):
            for class_name, rows_name in BAG_REG_RE.findall(text):
                entry = registered.setdefault(
                    class_name, {"methods": set(), "properties": set(), "files": set()}
                )
                table = re.search(
                    r"const %s: &\[Row\] = &\[(.*?)\n\];" % rows_name, text, re.S
                )
                if table:
                    entry["methods"].update(BAG_ROW_RE.findall(table.group(1)))
                entry["files"].add(path.name)
            for body in BAG_FN_RE.findall(text):
                class_match = BAG_FN_CLASS_RE.search(body)
                rows_match = BAG_FN_ROWS_RE.search(body)
                if not (class_match and rows_match):
                    continue
                entry = registered.setdefault(
                    class_match.group(1),
                    {"methods": set(), "properties": set(), "files": set()},
                )
                table = re.search(
                    r"const %s: &\[Row\] = &\[(.*?)\n\];" % rows_match.group(1),
                    text,
                    re.S,
                )
                if table:
                    entry["methods"].update(BAG_ROW_RE.findall(table.group(1)))
                entry["properties"].update(
                    re.findall(r'property\(\s*"([^"]+)"', body)
                )
                entry["files"].add(path.name)
            generated = crates / "bodot-scene" / "src" / "project_settings_props.rs"
            for class_name, const_name in BAG_PROPS_RE.findall(text):
                entry = registered.setdefault(
                    class_name, {"methods": set(), "properties": set(), "files": set()}
                )
                const_name = const_name.split("::")[-1]
                if const_name == "PROJECT_SETTING_NAMES" and generated.exists():
                    source = generated.read_text(encoding="utf-8")
                else:
                    found = re.search(
                        r"const %s: &\[&str\] = &\[(.*?)\];" % const_name, text, re.S
                    )
                    source = found.group(1) if found else ""
                entry["properties"].update(STR_LIST_RE.findall(source))
                entry["files"].add(path.name)
        starts = [
            (m.start(), next(g for g in m.groups() if g))
            for m in CLASS_RE.finditer(text)
        ]
        for index, (start, name) in enumerate(starts):
            end = starts[index + 1][0] if index + 1 < len(starts) else len(text)
            region = text[start:end]
            entry = registered.setdefault(
                name, {"methods": set(), "properties": set(), "files": set()}
            )
            entry["methods"].update(METHOD_RE.findall(region))
            entry["properties"].update(PROPERTY_RE.findall(region))
            if "register_properties(" in region:
                entry["properties"].update(table_props)
            entry["properties"].update(per_class_tables.get(name, set()))
            entry["files"].add(path.name)
        for match in TEST_MOD_RE.finditer(text):
            tail = text[match.end():]
            for name in registered:
                if name in tail:
                    tested.add(name)
            # Classes registered only in this file are still discovered above;
            # rescan the tail for names that appear before any registration.
            for match in CLASS_RE.finditer(text):
                name = next(g for g in match.groups() if g)
                if name in tail:
                    tested.add(name)
    for class_name, directory in SERVER_TABLES.items():
        entry = registered.setdefault(
            class_name, {"methods": set(), "properties": set(), "files": set()}
        )
        for path in sorted((crates / "bodot-servers" / "src" / directory).glob("*.rs")):
            text = path.read_text(encoding="utf-8", errors="replace")
            for groups in TABLE_METHOD_RE.findall(text):
                name = next(group for group in groups if group)
                entry["methods"].add(name)
            entry["files"].add(path.name)
            if TEST_MOD_RE.search(text) or "#[cfg(test)]\nmod tests;" in text:
                tested.add(class_name)
    return registered, tested


def derive_status(
    class_name: str, entry: dict, registered: dict[str, dict], tested: set[str]
) -> tuple[str, dict]:
    impl = registered.get(class_name)
    if impl is None:
        return "not_started", {
            "implemented_methods": 0,
            "implemented_properties": 0,
        }
    methods = set(entry["methods"])
    properties = set(entry["properties"])
    done_methods = sorted(methods & impl["methods"])
    missing_methods = sorted(methods - impl["methods"])
    missing_properties = sorted(properties - impl["properties"])
    complete = not missing_methods and not missing_properties
    stubs = sorted(set(entry.get("stub_methods", [])))
    status = (
        "parity_verified"
        if complete and class_name in tested and not stubs
        else "in_progress"
    )
    stats = {
        "implemented_methods": len(done_methods),
        "implemented_properties": len(properties) - len(missing_properties),
    }
    if missing_methods:
        stats["missing_methods"] = missing_methods
    if missing_properties:
        stats["missing_properties"] = missing_properties
    deviations = sorted(set(entry.get("deviations", [])))
    if deviations:
        stats["deviations"] = len(deviations)
    if stubs:
        stats["stub_methods"] = len(stubs)
        stats["faithful_methods"] = max(0, len(done_methods) - len(stubs))
    return status, stats


def rewrite_markdown(path: Path, classes: dict) -> bool:
    text = path.read_text(encoding="utf-8")

    def replace_row(match: re.Match) -> str:
        name = match.group(2)
        entry = classes.get(name)
        if entry is None:
            return match.group(0)
        return f"| {STATUS_MARK[entry['status']]} | `{name}` |{match.group(3)}"

    updated = TABLE_ROW_RE.sub(replace_row, text)
    # Refresh the Verified column of the summary table.
    verified = {}
    for entry in classes.values():
        verified.setdefault(entry["subsystem"], 0)
        if entry["status"] == "parity_verified":
            verified[entry["subsystem"]] += 1
    total_verified = sum(verified.values())

    lines = []
    for line in updated.splitlines():
        if line.startswith("| `bodot-") and line.rstrip().endswith("|"):
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            if len(cells) == 6 and cells[1].isdigit():
                subsystem = cells[0].strip("`").removeprefix("bodot-")
                cells[5] = str(verified.get(subsystem, 0))
                line = "| " + " | ".join(cells) + " |"
        elif line.startswith("| **Total** |") and line.rstrip().endswith("|"):
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            if len(cells) == 6:
                cells[5] = f"**{total_verified}**"
                line = "| " + " | ".join(cells) + " |"
        lines.append(line)
    updated = "\n".join(lines) + "\n"
    if updated != text:
        path.write_text(updated, encoding="utf-8")
        return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", default=str(Path(__file__).resolve().parent.parent))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    root = Path(args.root)
    manifest_path = root / "parity_manifest.json"
    markdown_path = root / "PARITY_MANIFEST.md"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    registered, tested = scan_sources(root / "crates")

    changed = 0
    counts = {"not_started": 0, "in_progress": 0, "parity_verified": 0}
    for name, entry in manifest["classes"].items():
        status, stats = derive_status(name, entry, registered, tested)
        counts[status] += 1
        if entry.get("status") != status:
            changed += 1
            entry["status"] = status
        entry["implemented"] = stats

    stubbed = sum(
        len(entry.get("stub_methods", [])) for entry in manifest["classes"].values()
    )
    deviating = sum(
        len(entry.get("deviations", [])) for entry in manifest["classes"].values()
    )
    builtins = sum(1 for entry in manifest["classes"].values() if entry.get("builtin"))
    summary = (
        f"registered classes: {len(registered)}  "
        f"not started: {counts['not_started'] - builtins}  builtins: {builtins}  "
        f"in progress: {counts['in_progress']}  "
        f"verified: {counts['parity_verified']}  "
        f"stub methods: {stubbed}  deviations: {deviating}"
    )
    if args.check:
        markdown_text = markdown_path.read_text(encoding="utf-8")
        stale_rows = []
        for match in TABLE_ROW_RE.finditer(markdown_text):
            name = match.group(2)
            entry = manifest["classes"].get(name)
            if entry and match.group(1) != STATUS_MARK[entry["status"]]:
                stale_rows.append(name)
        if changed or stale_rows:
            print(f"manifest drift: {changed} JSON status changes, "
                  f"{len(stale_rows)} stale markdown rows")
            return 1
        print(summary)
        return 0

    manifest_path.write_text(
        json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    markdown_changed = rewrite_markdown(markdown_path, manifest["classes"])
    print(summary)
    print(f"json status changes: {changed}  markdown rewritten: {markdown_changed}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
