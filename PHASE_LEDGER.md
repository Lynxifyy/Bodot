# Phase ledger — hardest first

Each phase is one row with an entry criterion and an exit test. A phase is closed
only when its exit test exists and passes in CI; method counts alone do not close
a phase. Keep the current phase small enough to finish and verify in one sitting.

## Tier S — hard, self-contained, verifiable here

> Correction (2026-12-19): S1 and S2 were listed as unstarted. They are not —
> the module already ships a tokenizer, parser, analyzer, compiler, bytecode and
> VM with 165 passing tests. S3 and S4 closed on 2026-12-26. The next Tier S
> item is S5 (image/PNG); B4 extends `PhysicsServer` binding coverage.

| # | Phase | Entry | Exit test |
|---|---|---|---|
| S1 | ~~GDScript: lexer, parser, bytecode compiler~~ **already present** (`tokenizer/parser/analyzer/compiler/bytecode`, 165 tests) | verify exit test | compile and run a 50-line script (classes, signals, for/while, match, arrays, lambdas); golden stdout |
| S2 | ~~GDScript: VM + object binding~~ **already present** (`vm.rs`, 2359 lines; match, lambdas, signals, await, super) | verify exit test | same script runs against a Node tree; signal emit reaches a connected Callable |
| S3 | ~~Physics 3D: broadphase, solver, constraints~~ **closed 2026-12-26** — see `PARITY_LOG.md` | — | 100 boxes settle on a plane; positions match golden within 1e-3; no tunnelling at 60 Hz |
| S4 | ~~Physics 2D: broadphase, solver~~ **closed 2026-12-26** — see `PARITY_LOG.md` | — | 100 circles settle; deterministic across two runs |
| S5 | ~~Image: RGBA8 buffer + PNG encode/decode~~ **closed 2026-12-27** — see `PARITY_LOG.md` | — | encode a gradient, decode it, byte-identical pixels; 1x1, 1024x1024, alpha |

## Tier A — hard, partially blocked by missing substrate

| # | Phase | Blocker | Exit test |
|---|---|---|---|
| A1 | Resource format: text + binary round trip | **closed 2026-12-26** — see `PARITY_LOG.md` | save/load a scene with sub-resources and ext refs; round trip is byte-identical |
| A2 | ~~TextServer: line breaking, font metrics~~ **closed 2026-12-26** — see `PARITY_LOG.md` | — | wrap 200 words at 3 widths; line counts 66/31/16; shaping and metric tests |
| A3 | ~~RenderingServer: scene graph, no GPU~~ **closed 2026-12-26** — see `PARITY_LOG.md` | — | 1000 canvas items and 1000 instances produce deterministic recorded draw commands with culling |
| A4 | ~~DisplayServer: headless + X11~~ **closed 2026-12-26** — see `PARITY_LOG.md` | — | headless window reports size; X11 window lifecycle runs under Xvfb |
| A5a | ~~RenderingDevice + Vulkan backend~~ **closed 2026-12-27** — see `PARITY_LOG.md` | — | triangle renders to an offscreen image and matches a golden PNG |
| A5b | ~~`RenderingDevice` ClassInfo + RenderingServer GPU storage~~ **closed 2026-12-27** — see `PARITY_LOG.md` | — | `RenderingDevice` class round-trips buffers and textures; A3 rectangles/lines/polygons render through the device and match `tests/golden/canvas.png` |
| A5c | ~~Descriptor sets, samplers, uniform sets, textured canvas~~ **closed 2026-12-27** — see `PARITY_LOG.md` | — | typed RD value classes; checker texture with region UVs and tint matches `tests/golden/canvas_textured.png`; mesh surface buffers allocate and free cleanly |
| A5d | ~~Depth buffer, indexed mesh draws, 3D scene command translation~~ **closed 2026-12-27** — see `PARITY_LOG.md` | — | depth test wins regardless of submission order; coloured indexed cube matches `tests/golden/scene_3d.png`; mesh GPU allocations return to baseline |
| A6 | Android runtime, lifecycle and input core — **core closed 2026-12-27; device/JNI/swapchain validation open** | NDK, Android device and Vulkan present path | rapid pause/resume and surface recreation keep tokens valid; touch/gesture/inset/pacing tests pass; a real APK presents the 3D frame and survives background/foreground on hardware |

## Tier B — medium, the scaffolded classes

Ordered by method count descending. Each phase takes 10 classes with real
implementations for their methods, and removes them from `stub_methods`.

| # | Phase | Notes |
|---|---|---|
| B1 | `RenderingServer` (540) | A3–A5d cover the CPU scene graph, canvas GPU path, lazy mesh storage and a depth-tested unlit 3D path; materials, lights, shadows and most 3D resource methods remain |
| B2 | `DisplayServer` (290) | A4 registered 59 window/screen/clipboard/pointer methods; dialogs, accessibility, TTS, tray and capture remain |
| B3 | `TextServer` (245) + `TextServerExtension` (251) | A2 covers shaping, metrics and line breaking; rasterization and the extension split remain |
| B4 | `PhysicsServer3D` (198) + `PhysicsServer3DExtension` (140) | S3 solver and server types are in place; binding coverage remains |
| B5 | `NavigationServer2D` (137) | self-contained; A* on a navmesh |
| B6 | ~~`TextEdit`/`LineEdit`/`Label`/`LinkButton`/`RichTextLabel` core~~ **closed 2026-12-27** — see `PARITY_LOG.md` | A2 shaping and metrics drive every control. Gutters, minimap, tables, custom effects, image textures and scrollbar widgets remain explicitly absent |
| B7 | Resource/curve/gradient families | self-contained |
| B8 | Editor foundation: projects, scenes, undo/redo, inspector, docks, `EditorInterface` | Typed headless model in `bodot-editor`; 28 of 70 `EditorInterface` methods and both properties are real. Widget rendering, gizmos, script editor, plugin lifecycle and editor popups remain absent |
| B9 | Editor selection, scene-tree dock, typed inspector edits, shell rendering | `EditorSelection` is a real `Object` with ordered multi-selection and a `selection_changed` signal. The scene-tree dock filters, expands, selects, duplicates, deletes and reparents through grouped undo. The inspector applies typed Bool/Int/Float/String/NodePath/Color/Vector edits with range clamping and dirty notifications. The shell emits deterministic canvas commands for docks, rows, inspector controls and an Android touch bar. B10 replaced the label bars with shaped glyphs |
| B10 | Editor text, dock resizing, 2D/3D camera and gizmo hit testing | `editor_text` shapes with TextServer, rasterizes the bundled face with `fontdue` and draws glyph quads from a shelf-packed atlas through the resident GPU path. Dock splitters drag with clamped limits and a split ratio. `Viewport2D`, `OrbitCamera` and translate-gizmo picking cover mouse and touch. `EditorSelectionHistory` walks inspected objects back and forward |
| B11 | Editor viewports, priority input routing and layout persistence | The central viewport renders a 2D grid/origin and a 3D ground grid/RGB translate gizmo, clipped to its rect. `InputRouter` locks one pointer through splitter, gizmo and camera drags, including Android touch and gestures. `layout_config` saves and clamps dock extents, ratios, visibility and the main screen in `editor_layout.cfg`. Two committed desktop golden frames cover the shell |
| B12 | Interactive viewport transforms | Translate, rotate and scale gizmos work on selected `Node2D`/`Node3D` nodes in global or local space, with mouse and touch hit targets, snap and fine override. Drags preview live, cancel restores the exact pre-drag transform, and release commits one grouped property action. The inspector and gizmo origin follow commit, undo and redo |
| B13 | Transform ergonomics | 3D translate/scale add XY, XZ and YZ plane handles that move or scale along two axes in global and local space. Multi-selection can rotate and scale around a shared centroid or each node's own origin. Viewport overlays draw 2D selection rectangles and projected 3D AABBs. A visible toolbar toggles Move/Rotate/Scale, Global/Local, Snap, Fine and Pivot; compact Android buttons meet the 48 dp minimum |
| B16 | Typed 2D controls | `BaseButton`, `Button`, `CheckBox`, `CheckButton`, `Range`, `ProgressBar`, `Slider`, `HSlider` and `VSlider` replace their scaffold tables with typed state. Button action modes, toggle/disabled behavior, group and shortcut IDs, and `pressed`/`button_down`/`button_up`/`toggled` signals are real. Range owns a shared value record for `share`/`unshare`, snapping, `allow_greater`/`allow_lesser`, page/step/rounded, exponential ratio and `value_changed`/`changed`. Slider adds drag lifecycle, ticks and custom steps. Drawing, theme, focus and input wiring remain absent |

## Tier C — easy, mechanical

| # | Phase | Notes |
|---|---|---|
| C1 | Remaining `stub_methods` in small classes | Ten classes at a time, each with a test |
| C2 | Properties with no accessors | `reg_props` tables |
| C3 | Upstream test port (1,270 cases) | only where the class is verified |

## Closed

| Item | Closed | Exit test |
|---|---|---|
| `@GlobalScope`, `@GDScript` | 2026-12-26 | 130 functions in `bodot_core::global_scope`; ClassDB and VM share the table; unit tests in `global_scope.rs` |
| `String` | 2026-12-26 | 116 methods in `bodot_core::string_methods`; registration in `bodot_scene::string_class`; dispatcher, registration and VM tests |
| `StringName` | 2026-12-26 | 110 methods in `bodot_core::string_methods`; registration in `bodot_scene::string_name_class`; dispatch, registration and VM tests |
| `NodePath` | 2026-12-26 | 11 methods in `bodot_core::node_path_methods`; parser, slice, hash and registration tests |
| S5 Image/PNG | 2026-12-27 | RGBA8 encode/decode is byte-identical at 1x1, 16x9 and 1024x1024; per-pixel alpha survives; foreign, truncated, bad-CRC and missing-IEND files are rejected |
| A1 resource formats | 2026-12-26 | `.tscn` and `.scn` save/load/re-save are byte-identical with subresources and external refs; zstd compressed `.res` re-serializes byte-identically |
| A2 TextServer | 2026-12-26 | real OpenType metrics, `rustybuzz` shaping, UAX #14 breaks; 200-word golden line counts and glyph tests |
| A3 RenderingServer scene graph | 2026-12-26 | 1000 canvas items yield 700 ordered commands; 1000 instances yield 500 depth-sorted commands after camera-mask culling |
| A4 DisplayServer headless + X11 | 2026-12-26 | headless lifecycle test and a real X11 window under Xvfb; 59 methods registered, 231 absent methods remain in `missing_methods` |
| A5a RenderingDevice + Vulkan | 2026-12-27 | real Vulkan device, GPU buffers, shaders, pipeline, offscreen pass and readback; 64x64 triangle matches a committed golden PNG |
| A5b RenderingDevice ClassInfo + A3 GPU frame | 2026-12-27 | 27 real `RenderingDevice` methods, buffer/texture/pipeline class tests, A3 canvas frame in `tests/golden/canvas.png` |
| A5c Samplers and textured canvas | 2026-12-27 | typed `RDSamplerState`/`RDShaderSPIRV`/`RDTextureFormat`/`RDUniform`/`RDVertexAttribute`, real sampler/uniform-set RIDs, run-length canvas batching, textured golden frame and GPU mesh buffers |
| A5d Depth, indexed meshes and 3D path | 2026-12-27 | D32/D24 depth attachment with cull/front-face state, indexed draws, mesh array decoding, lazy GPU mesh upload, MVP/tint UBO and `tests/golden/scene_3d.png`; lighting, shadows, PBR and materials remain open |
| A6 Android runtime core | 2026-12-27 | typed lifecycle with generation-tagged surfaces, multi-touch/stylus/gestures, gamepad deadzone, haptic queue, insets/cutouts/IME viewport, thermal/battery pacing and `AndroidDisplayBackend`; device APK, JNI activity hook and Vulkan swapchain remain open |
| `LineEdit` (Tier B) | 2026-12-27 | typed state; 25 methods, 38 properties and 4 signals; shaped caret/selection; editing, selection, max length, secret mode, undo/redo and signal tests |
| `Label` (Tier B) | 2026-12-27 | typed label state; all 27 properties and 6 methods; shaped wrapping, visible characters and character bounds covered by tests |
| `LinkButton` (Tier B) | 2026-12-27 | typed link state; 11 properties, URI and underlined text; 3 tests |
| `TextEdit` editing core (Tier B) | 2026-12-27 | typed line buffer and carets; 50 properties, 102 methods; selection, multi-caret, undo/redo, clipboard, search, IME and shaped caret layout; 13 tests. Gutters, minimap and scrollbars remain absent |
| B6 core text controls | 2026-12-27 | `Label`, `LinkButton`, `LineEdit`, `TextEdit` and `RichTextLabel` register typed state; `RichTextLabel` adds a typed BBCode item tree, 53 methods, 36 properties, 4 signals and 8 tests. Advanced table/effect/image/scrollbar methods remain absent |
| `RichTextLabel` (Tier B) | 2026-12-27 | typed item tree and BBCode parser; 53 of 79 methods, all 36 properties and 4 signals; parsed text, push/pop, shaped wrapping, selection and meta click/hover tests |
| Editor foundation (Tier B) | 2026-12-26 | `bodot-editor` adds filesystem project discovery, real `.tscn` scene sessions, grouped undo/redo, a ClassDB-driven inspector model, dock layout with an Android compact preset, and a 28-method `EditorInterface`; 12 crate tests |
| B9 editor selection and shell | 2026-12-26 | `EditorSelection` implements all 6 upstream methods and its signal, verified by ClassDB dispatch, order/top-selection and signal tests. The scene-tree dock covers filtering, multi-select, duplicate/delete/reparent undo, rename and add-child. Typed inspector edits cover Bool/Int/Float/String/NodePath/Color/Vector2/Vector3 with clamp, dirty events and exact undo. `EditorRenderer` emits non-empty deterministic canvas commands and keeps every compact touch target at least 48 dp |
| B10 editor text, docks and cameras | 2026-12-26 | Shaped text runs expose glyph IDs, advances and measured widths; the offscreen frame contains rasterized title pixels. Dock resize clamps at the viewport minimum on desktop and compact presets, splitter drags and ratio changes stay inside the same bounds. 2D pan/zoom preserves the pointer anchor; 3D orbit/pan/zoom and projected-axis gizmo picks work for mouse and touch; selection history truncates forward entries and survives dead objects; 42 crate tests |
| B11 editor viewports and input | 2026-12-26 | 2D grid/origin and 3D ground grid/gizmo commands stay inside the viewport rect; splitter, gizmo and camera drags are mutually exclusive under one pointer lock; touch-bar priority wins over the camera; `editor_layout.cfg` round-trips and clamps out-of-bounds values; `editor_2d.png` and `editor_3d.png` match through the Vulkan offscreen path; 53 crate unit tests and 2 golden tests |
| B12 interactive transforms | 2026-12-26 | 3D translate/rotate/scale match exact expected transforms in global and local space; 2D translate/rotate/scale do the same on `Node2D`; snap and fine override use upstream step units; cancel restores byte-exact local transforms with no history entry; commit is one grouped action; undo/redo keep inspector values and gizmo origins in sync; 63 crate unit tests and 2 golden tests |
| B14 view plane and box selection | 2026-12-26 | 3D view-plane translate keeps camera depth constant; rotate and scale use the camera normal/basis; custom pivot drag moves the gizmo without scene history and cancel restores it; marquee selects only intersecting 2D items, supports Shift/Ctrl and cancel, and a second finger cancels the marquee; 83 crate unit tests and 2 golden tests |
| B15 script editor and play | 2026-12-26 | Real GDScript tabs backed by `TextEditState`; parser/analyzer diagnostics with exact parser spans and refined identifier columns; save/reload round-trips; in-process playback on a duplicated scene with a fresh VM, `_ready` and `_process` ticks; `play_main_scene`, `play_current_scene`, `play_custom_scene`, `stop_playing_scene`, `is_playing_scene` and `get_playing_scene`; Script main screen with tabs, gutters, error bands and line targets; 91 crate unit tests and 2 existing golden frames |
| B16 typed 2D controls | 2026-12-26 | Nine scaffold classes become typed `Object` states. Button covers action modes, toggle/disabled behavior and all four signals; Range covers shared values, snapping, bounds, page/step/rounded, exponential ratio and both signals; Slider covers drag lifecycle, ticks and custom steps; CheckBox/CheckButton default to toggle mode; ProgressBar exposes fill mode and percentage flags; VSlider owns its size flags. 9 classes move to `parity_verified`; 328 `bodot-scene` tests and 1,004 workspace tests |
| B13 transform ergonomics | 2026-12-26 | PlaneXY/PlaneXZ/PlaneYZ translate keeps the third axis strictly constant in global and local space; plane scale changes only the two plane axes; Center vs Individual pivots produce exact 2D/3D rotation and scale results; 2D rectangles and 3D AABBs track 2+ selected nodes through undo/redo; toolbar hit targets toggle every control on desktop and Android compact layouts; 72 crate unit tests and 2 golden tests |
| S3 Physics 3D solver | 2026-12-26 | 100 boxes settle on a world boundary; sphere/box and box/box narrow phase; sequential impulses with upstream bias and friction; pin/hinge/slider/cone/generic joints; CCD sweep; a hanging pin-joint bob stays within 0.2 m of its anchor |
| S4 Physics 2D solver | 2026-12-26 | 100 circles settle on a floor deterministically across two runs; contact bias and friction use upstream defaults and impulse units; CCD, pin/groove/spring joints and area monitoring covered by tests |

## Rules

1. A phase closes only when its exit test exists and passes; method presence
   does not close it.
2. A method that returns a plausible value with wrong semantics goes in
   `deviations`, never in `parity_verified`.
3. A method either has a working implementation or is absent. Absent methods
   appear in `missing_methods`; the only `stub_methods` allowed are generated
   classes explicitly waiting for their subsystem, never a silent no-op.
