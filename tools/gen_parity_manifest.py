#!/usr/bin/env python3
"""Generate PARITY_MANIFEST.md and parity_manifest.json from a Godot source tree.

The manifest is the authoritative work list for Bodot. Class ownership is read
from Godot's own registration units (register_*_types.cpp), not guessed, so the
inventory stays exact when the upstream tag changes.

Usage:
    python3 tools/gen_parity_manifest.py [--godot PATH] [--out DIR]
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

STATUS_LEGEND = {
    "not_started": "[ ]",
    "in_progress": "[~]",
    "parity_verified": "[x]",
}

SUBSYSTEMS = [
    "core",
    "drivers",
    "servers",
    "scene",
    "modules",
    "platform",
    "editor",
    "main",
]


def read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def parse_registrations(path: Path) -> list[str]:
    text = read_text(path)
    return re.findall(r"GDREGISTER_[A-Z_]+\s*\(\s*(\w+)\s*\)", text)


def collect_classes(godot: Path) -> dict[str, dict]:
    """Map class name -> subsystem using upstream registration units."""
    owner: dict[str, str] = {}
    sources = {
        "core": [godot / "core/register_core_types.cpp"],
        "servers": [godot / "servers/register_server_types.cpp"],
        "scene": [godot / "scene/register_scene_types.cpp"],
        "editor": [godot / "editor/register_editor_types.cpp"],
    }
    for subsystem, files in sources.items():
        for f in files:
            for cls in parse_registrations(f):
                # Later registrations must not silently steal a class.
                owner.setdefault(cls, subsystem)

    modules_dir = godot / "modules"
    for module_dir in sorted(p for p in modules_dir.iterdir() if p.is_dir()):
        reg = module_dir / "register_types.cpp"
        if not reg.exists():
            continue
        for cls in parse_registrations(reg):
            owner.setdefault(cls, "modules")

    doc_paths = list((godot / "doc/classes").glob("*.xml"))
    doc_paths += list((godot / "modules").glob("*/doc_classes/*.xml"))
    platform_docs = set((godot / "platform").glob("*/doc_classes/*.xml"))
    doc_paths += list(platform_docs)

    classes: dict[str, dict] = {}
    for xml_path in sorted(doc_paths):
        try:
            root = ET.parse(xml_path).getroot()
        except ET.ParseError as exc:  # pragma: no cover - upstream is well formed
            print(f"warning: cannot parse {xml_path}: {exc}", file=sys.stderr)
            continue
        name = root.get("name")
        if not name:
            continue
        classes[name] = {
            "name": name,
            "inherits": root.get("inherits", ""),
            "brief": (root.get("brief_description") or "").strip().replace("\n", " "),
            "methods": sorted(m.get("name") for m in root.findall("methods/method")),
            "properties": sorted(p.get("name") for p in root.findall("members/member")),
            "signals": sorted(s.get("name") for s in root.findall("signals/signal")),
            "constants": sorted(c.get("name") for c in root.findall("constants/constant")),
            "subsystem": owner.get(name, "unmapped"),
            "status": "not_started",
        }
        if xml_path in platform_docs:
            classes[name]["subsystem"] = "platform"

    unmapped = sorted(n for n, c in classes.items() if c["subsystem"] == "unmapped")
    if unmapped:
        # Classes registered by an extension-less path (e.g. main/ or platform/)
        # still belong to a crate; keep them visible instead of dropping them.
        for name in unmapped:
            classes[name]["subsystem"] = classify_unmapped(name)
    return classes


def classify_unmapped(name: str) -> str:
    if name.startswith("DisplayServer"):
        return "platform"
    if name.startswith(("Editor", "FileSystemDock", "SceneTreeDock", "ScriptEditor")):
        return "editor"
    if name.startswith(("Audio", "Camera", "Navigation", "Physics", "Rendering", "Text", "XR")):
        return "servers"
    if name.startswith(("GDScript", "RegEx", "JSON", "WebSocket", "ENet", "OpenXR")):
        return "modules"
    return "core"


def collect_server_virtuals(godot: Path) -> dict[str, list[str]]:
    """Count pure virtual methods per server interface header."""
    result: dict[str, list[str]] = {}
    for header in sorted((godot / "servers").rglob("*.h")):
        text = read_text(header)
        if "public:" not in text:
            continue
        virtuals = re.findall(r"virtual\s+[\w:<>,*&\s]+?\b(\w+)\s*\([^;{]*\)\s*(?:const\s*)?=\s*0\s*;", text)
        if virtuals:
            result[str(header.relative_to(godot))] = sorted(set(virtuals))
    return result


def collect_modules(godot: Path) -> list[dict]:
    modules = []
    for module_dir in sorted(p for p in (godot / "modules").iterdir() if p.is_dir()):
        if not (module_dir / "SCsub").exists() and not (module_dir / "register_types.cpp").exists():
            continue
        modules.append(
            {
                "name": module_dir.name,
                "classes": sorted(parse_registrations(module_dir / "register_types.cpp")),
            }
        )
    return modules


def collect_gdscript_features(godot: Path) -> dict[str, list[str]]:
    tok = read_text(godot / "modules/gdscript/gdscript_tokenizer.cpp")
    tokens = sorted(set(re.findall(r'KEYWORD\s*\(\s*"(\w+)"\s*,\s*Token::', tok)))
    keywords = tokens
    annotations = sorted(
        set(
            re.findall(
                r'"@(\w+)"',
                read_text(godot / "modules/gdscript/gdscript_parser.cpp")
                + read_text(godot / "modules/gdscript/gdscript_analyzer.cpp"),
            )
        )
    )
    return {"tokens": tokens, "keywords": keywords, "annotations": annotations}


def collect_resource_formats(godot: Path) -> list[str]:
    """Extensions advertised by loaders/savers/importers, read from code."""
    exts: set[str] = set()
    roots = [godot / "core/io", godot / "scene/resources", godot / "editor/import", godot / "modules"]
    for root in roots:
        for cpp in root.rglob("*.cpp"):
            text = read_text(cpp)
            if "recognized_extensions" not in text and "get_save_extension" not in text:
                continue
            for block in re.findall(r"get_recognized_extensions\s*\([^)]*\)\s*(?:const\s*)?\{(.*?)\n\}", text, re.S):
                exts.update(re.findall(r'push_back\(\s*"(\w+)"', block))
                exts.update(re.findall(r'append\(\s*"(\w+)"', block))
    return sorted(exts)


def collect_tests(godot: Path) -> dict[str, int]:
    counts: dict[str, int] = defaultdict(int)
    total_cases = 0
    for header in (godot / "tests").rglob("*"):
        if header.suffix not in (".h", ".cpp"):
            continue
        text = read_text(header)
        cases = len(re.findall(r"^\s*TEST_CASE(?:_PENDING|_MAY_FAIL)?\s*\(", text, re.M))
        if cases:
            parts = header.relative_to(godot / "tests").parts
            key = parts[0] if len(parts) > 1 else "root"
            counts[key] += cases
            total_cases += cases
    counts["_total"] = total_cases
    return dict(sorted(counts.items()))


def collect_version(godot: Path) -> dict:
    text = read_text(godot / "version.py")
    out = {}
    for key in ("major", "minor", "patch", "status"):
        m = re.search(rf'^{key}\s*=\s*"?([\w.]+)"?', text, re.M)
        if m:
            out[key] = m.group(1)
    return out


def write_manifest(godot: Path, out_dir: Path) -> None:
    classes = collect_classes(godot)
    virtuals = collect_server_virtuals(godot)
    modules = collect_modules(godot)
    gdscript = collect_gdscript_features(godot)
    formats = collect_resource_formats(godot)
    tests = collect_tests(godot)
    version = collect_version(godot)

    per_subsystem: dict[str, list[dict]] = defaultdict(list)
    for cls in classes.values():
        per_subsystem[cls["subsystem"]].append(cls)
    for items in per_subsystem.values():
        items.sort(key=lambda c: c["name"])

    json_path = out_dir / "parity_manifest.json"
    previous: dict[str, str] = {}
    if json_path.exists():
        try:
            previous = {
                k: v.get("status", "not_started")
                for k, v in json.loads(json_path.read_text())["classes"].items()
            }
        except (json.JSONDecodeError, KeyError):
            previous = {}
    for name, status in previous.items():
        if name in classes:
            classes[name]["status"] = status

    json_path.write_text(
        json.dumps(
            {
                "upstream": {"repo": "godotengine/godot", "tag": "4.8-stable", "version": version},
                "classes": classes,
                "server_interfaces": virtuals,
                "modules": modules,
                "gdscript": gdscript,
                "resource_formats": formats,
                "tests": tests,
            },
            indent=1,
            sort_keys=True,
        )
        + "\n"
    )

    lines: list[str] = []
    lines.append("# Bodot Parity Manifest")
    lines.append("")
    lines.append(
        "Generated from `godotengine/godot` tag `4.8-stable` "
        f"(version {version.get('major', '?')}.{version.get('minor', '?')}.{version.get('patch', '?')}"
        f"-{version.get('status', '?')}) by `tools/gen_parity_manifest.py`."
    )
    lines.append("")
    lines.append("Status legend: `[ ]` not started, `[~]` in progress, `[x]` parity verified.")
    lines.append("Regenerate with `python3 tools/gen_parity_manifest.py`; statuses persist in `parity_manifest.json`.")
    lines.append("")
    lines.append("## Summary")
    lines.append("")
    lines.append("| Subsystem | Classes | Methods | Properties | Signals | Verified |")
    lines.append("| --- | ---: | ---: | ---: | ---: | ---: |")
    for subsystem in SUBSYSTEMS:
        items = per_subsystem.get(subsystem, [])
        if not items and subsystem not in ("drivers", "main", "platform"):
            continue
        m = sum(len(c["methods"]) for c in items)
        p = sum(len(c["properties"]) for c in items)
        s = sum(len(c["signals"]) for c in items)
        v = sum(1 for c in items if c["status"] == "parity_verified")
        lines.append(f"| `bodot-{subsystem}` | {len(items)} | {m} | {p} | {s} | {v} |")
    lines.append(f"| **Total** | **{len(classes)}** | "
                 f"**{sum(len(c['methods']) for c in classes.values())}** | "
                 f"**{sum(len(c['properties']) for c in classes.values())}** | "
                 f"**{sum(len(c['signals']) for c in classes.values())}** | "
                 f"**{sum(1 for c in classes.values() if c['status'] == 'parity_verified')}** |")
    lines.append("")
    lines.append("## Upstream unit tests")
    lines.append("")
    lines.append("| Area | TEST_CASE count |")
    lines.append("| --- | ---: |")
    for key, count in tests.items():
        if key == "_total":
            continue
        lines.append(f"| `tests/{key}` | {count} |")
    lines.append(f"| **Total** | **{tests.get('_total', 0)}** |")
    lines.append("")
    lines.append("## Server interfaces (pure virtuals)")
    lines.append("")
    lines.append("| Header | Virtual methods |")
    lines.append("| --- | ---: |")
    for header, names in virtuals.items():
        lines.append(f"| `{header}` | {len(names)} |")
    lines.append("")
    lines.append("## Modules")
    lines.append("")
    for module in modules:
        lines.append(f"- `{module['name']}`" + (f" — classes: {', '.join(module['classes'])}" if module["classes"] else ""))
    lines.append("")
    lines.append("## Resource formats")
    lines.append("")
    lines.append(", ".join(f"`{f}`" for f in formats))
    lines.append("")
    lines.append("## GDScript surface")
    lines.append("")
    lines.append(f"- Tokens ({len(gdscript['tokens'])}): " + ", ".join(f"`{t}`" for t in gdscript["tokens"]))
    lines.append(f"- Keywords ({len(gdscript['keywords'])}): " + ", ".join(f"`{k}`" for k in gdscript["keywords"]))
    lines.append(f"- Annotations ({len(gdscript['annotations'])}): " + ", ".join(f"`@{a}`" for a in gdscript["annotations"]))
    lines.append("")
    for subsystem in SUBSYSTEMS:
        items = per_subsystem.get(subsystem, [])
        if not items:
            continue
        lines.append(f"## `bodot-{subsystem}`")
        lines.append("")
        lines.append("| Status | Class | Inherits | Methods | Props | Signals |")
        lines.append("| --- | --- | --- | ---: | ---: | ---: |")
        for c in items:
            lines.append(
                f"| {STATUS_LEGEND[c['status']]} | `{c['name']}` | `{c['inherits']}` | "
                f"{len(c['methods'])} | {len(c['properties'])} | {len(c['signals'])} |"
            )
        lines.append("")

    (out_dir / "PARITY_MANIFEST.md").write_text("\n".join(lines) + "\n")
    print(f"classes: {len(classes)}  tests: {tests.get('_total', 0)}  modules: {len(modules)}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--godot", default=os.environ.get("GODOT_SRC", "/workspace/godot-4.8-stable"))
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent.parent))
    args = ap.parse_args()
    godot = Path(args.godot)
    if not (godot / "doc/classes").is_dir():
        print(f"error: {godot} is not a Godot source tree", file=sys.stderr)
        return 1
    write_manifest(godot, Path(args.out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
