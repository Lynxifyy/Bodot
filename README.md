# Bodot

Bodot is a from-scratch Rust rebuild of Godot Engine 4.8, aimed at low-end
hardware with Android as a first-class target. It is not a binding or a wrapper:
the object model, Variant, GDScript VM, physics, resource formats, renderer and
editor are reimplemented in Rust, with upstream C++ as the specification.

The parity target is Godot commit `6b1d9928daae3867beddb1110a99468b4b09cf34`
(`4.8-stable`).

## Status

This is an in-progress engine, not a usable editor yet. What exists today:

| Crate | Contents |
|---|---|
| `bodot-core` | Object/ClassDB model, `Variant`, `GString`, math, RID allocator, JSON, XML, crypto hashes, image/PNG, resource text/binary formats |
| `bodot-modules` | GDScript tokenizer, parser, analyzer, bytecode compiler and VM |
| `bodot-servers` | 2D/3D physics, navigation, camera/viewport, recorded canvas drawing and A3→Vulkan frame submission |
| `bodot-scene` | Scene tree and the registered class surface (builtin types, nodes, resources, typed text and 2D button/range/slider controls) |
| `bodot-drivers` | Vulkan `RenderingDevice` (buffers, textures, shaders, pipelines, offscreen readback) |
| `bodot-platform` | Android lifecycle, display insets, multi-touch/stylus input, haptics and frame pacing |
| `bodot-editor` | Editor model and shell: project discovery, scene sessions, `EditorSelection`, scene-tree dock, grouped undo/redo, typed inspector edits, resizable docks, shaped text and glyph atlas, 2D/3D viewport grids, translate/rotate/scale gizmos with plane handles, center/individual pivots, selection bounds and visible transform toggles, live preview, exact cancel and grouped undo, a priority-locked input router, `ConfigFile` layout persistence, canvas-command rendering and `EditorInterface` |

`PARITY_MANIFEST.md` is the authoritative list of the 1,112 upstream classes and
their status. `[x]` means every method and property is registered **and** the
class is exercised by tests; `[~]` means the surface is incomplete; `[ ]` means
not started. Run `python3 tools/sync_manifest_status.py --check` in CI.

## Build

Rust 1.85 or newer. The workspace needs a C toolchain for the `ring`-backed
crypto paths. The GPU tests open a real Vulkan device; on a headless Debian
host install a software ICD first:

```sh
sudo apt-get install mesa-vulkan-drivers   # lavapipe
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The editor has two committed golden frames (`editor_2d.png`, `editor_3d.png`)
rendered through the real Vulkan offscreen path. Regenerate them only after
reviewing the new frame:

```sh
BODOT_UPDATE_GOLDEN=1 cargo test -p bodot-editor --test editor_frame
```

Run the engine binary:

```sh
cargo run -p bodot-main --bin bodot -- --help
cargo run -p bodot-main --bin bodot -- --headless --path /path/to/project
cargo run -p bodot-main --bin bodot -- --run-script script.gd
cargo run -p bodot-main --bin bodot -- --render frame.png --render-size 640x360
```

## Parity workflow

The upstream source tree is expected at `../godot` (a clone of the tag above).
Before implementing a subsystem, read the corresponding C++ and XML:

- `core/string/ustring.{h,cpp}` and `doc/classes/*.xml` for classes and defaults.
- `scene/`, `servers/`, `drivers/`, `platform/android/`, `editor/` for the rest.

Every Rust module names the upstream path it mirrors in its doc comment.
Intentional differences are recorded in `PARITY_LOG.md` and in the class's
`deviations` list in `parity_manifest.json`.

The manifest tools are intentionally dependency-free:

```sh
python3 tools/sync_manifest_status.py           # rewrite JSON + status marks
python3 tools/sync_manifest_status.py --check   # CI drift check
python3 tools/scaffold_classes.py               # regenerate unstarted classes
```

## Commits

All commits are authored by `Lynxifyy <Lynxifyy@proton.me>`. Work happens on
feature branches; `main` is never used as a scratch branch.

## License

MIT. Godot Engine is MIT-licensed; its documentation and headers are used as
reference, not copied into the Rust sources.

