#!/usr/bin/env python3
"""Record which manifest classes already have a Rust backing type.

The manifest's `not_started` means "no row in the ClassDB bag table", not "no
implementation". This scans the crates for a matching struct or module and
stores `backed_by` on the manifest entry so stub counts can be split into
"implemented but unwired" and "genuinely absent".
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAN = ROOT / "parity_manifest.json"


def main() -> None:
    manifest = json.loads(MAN.read_text())
    texts = {}
    for path in (ROOT / "crates").rglob("*.rs"):
        texts[path] = path.read_text(encoding="utf-8", errors="replace")
    backed = unbacked = backed_stubs = unbacked_stubs = 0
    for name, entry in manifest["classes"].items():
        pattern = re.compile(
            rf"\bstruct\s+({name}|{name}State|{name}Server|{name}Data|{name}2D|{name}3D)\b"
        )
        hits = sorted(
            str(path.relative_to(ROOT)) for path, text in texts.items() if pattern.search(text)
        )
        if hits:
            entry["backed_by"] = hits[:4]
            backed += 1
            backed_stubs += len(entry.get("stub_methods", []))
        else:
            entry.pop("backed_by", None)
            unbacked += 1
            unbacked_stubs += len(entry.get("stub_methods", []))
    MAN.write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n")
    print(
        f"classes backed: {backed}  unbacked: {unbacked}\n"
        f"stub methods in backed classes: {backed_stubs}\n"
        f"stub methods in unbacked classes: {unbacked_stubs}"
    )


if __name__ == "__main__":
    main()
