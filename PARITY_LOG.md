# Bodot Parity Log

Every intentional behavioral difference from `godotengine/godot@4.8-stable` is recorded here
with the upstream file it concerns, the reason, and what would be required to remove it.
Anything not listed is intended to match upstream exactly.

### `EditorInterface` and the editor data model
- Upstream: `editor/editor_interface.{h,cpp}`, `editor/project_manager/project_manager.h`,
  `editor/editor_undo_redo_manager.{h,cpp}`, `editor/scene/scene_tree_editor.h` and
  `editor/docks/scene_tree_dock.h`. Upstream delegates to `EditorNode`, `EditorData`,
  `EditorSelection`, `FileSystemDock` and the real inspector/script-editor widgets.
- Bodot: `crates/bodot-editor` is a typed, headless editor model. `ProjectManager` scans
  `project.godot` directories; `SceneSession` opens and saves real `.tscn` documents through
  `PackedScene`; `EditorUndoRedoManager` keeps per-history action stacks; `InspectorModel`
  groups ClassDB properties; `EditorLayout` describes docks and an Android compact preset.
  `EditorInterface` registers 29 methods and the two properties that have real state.
- B9 added the real `EditorSelection` object, the scene-tree dock and typed inspector edits.
  Upstream sources read for that work: `editor/editor_data.{h,cpp}`,
  `editor/docks/scene_tree_dock.cpp`, `editor/scene/scene_tree_editor.cpp`,
  `editor/inspector/editor_inspector.cpp`, `editor/editor_properties.cpp` and
  `doc/classes/EditorSelection.xml`.
  - `EditorSelection` keeps selection order by `ObjectID`, rejects duplicate adds, prunes
    removed nodes and derives top-level nodes by walking parents. `selection_changed` is
    coalesced and emitted from `EditorSelection::flush()`; the dock calls it after each
    user action, whereas upstream defers the same work to `EditorNode`'s next frame.
  - `add_node` accepts any live `Node`. The scene model has no live `SceneTree`, so the
    upstream `is_inside_tree()` precondition is not enforced yet.
  - `duplicate_selected`, `delete_selected` and `reparent_selected` are single grouped
    undo actions. Duplicates are inserted after their source, become the new selection,
    and use `DUPLICATE_SIGNALS | DUPLICATE_GROUPS | DUPLICATE_SCRIPTS`.
  - Typed inspector actions are `InspectorEdit` variants. Bool toggles, Int/Float spin
    bounds, String/NodePath fields and Color/Vector widgets validate the ClassDB property
    type before committing; out-of-range Int/Float values clamp when the range forbids
    them. A dirty notification is queued only when the history's unsaved bit changes.
  - B10 replaced the label bars with shaped text. `editor_text` shapes through the shared
    TextServer, rasterizes the bundled Inter face with `fontdue`, shelf-packs an RGBA atlas
    and submits one textured rectangle per glyph, following `_font_draw_glyph` in
    `modules/text_server_adv/text_server_adv.cpp`. The atlas is uploaded through the
    resident `gpu_storage` path, so the offscreen editor frame contains real glyph pixels.
  - `EditorLayout` exposes splitter rectangles, drag state, dock limits and a split ratio.
    Side and bottom docks clamp against the same minimum viewport that the compact Android
    preset uses; a drag can never squeeze the viewport below that rectangle.
  - `Viewport2D` mirrors `_pan_callback`/`_zoom_callback` in
    `editor/scene/canvas_item_editor_plugin.cpp`. `OrbitCamera` mirrors the target/yaw/pitch/
    distance camera in `editor/scene/3d/node_3d_editor_viewport.cpp`. Android pan, pinch and
    rotate gestures feed the same controllers.
  - `Gizmo` hit-tests projected translate-axis segments with an 8 px mouse tolerance and a
    24 px touch tolerance, following the segment picking in
    `editor/scene/3d/node_3d_editor_plugin.cpp`.
  - `EditorSelectionHistory` records inspected object IDs, truncates forward entries after a
    new visit, caps at 100 entries, and drops dead IDs before back/forward navigation.
- Intentional differences:
  - There is no widget tree, `EditorNode`, script editor or plugin loader yet. Gizmo
    hit-testing exists, but gizmo meshes and the script editor are not drawn. Methods that
    need those objects are absent from the class and listed in `missing_methods`; they
    never return `Nil`.
  - Text is rasterized with `fontdue`, not FreeType. Glyph IDs and advances come from the
    same TextServer shape, but LCD subpixel layout, MSDF and per-viewport oversampling are
    not implemented. The atlas is capped at 512x4096 pixels and has no LRU eviction; an
    editor session that exhausts it rasterizes nothing further rather than growing without
    bound.
  - The dock split ratio is the dock's share of the full side axis, not the pixel offset of
    a `SplitContainer`. It is clamped by the viewport minimum and is not yet persisted to
    `editor_layout.cfg`.
  - The 3D camera is an orbit controller, not a `Node3DEditorViewport`. Fly navigation,
    collision-aware freelook and orthographic presets are not implemented.
  - Gizmo picking is a screen-space segment test. Plane handles, screen-space constant-size
    scaling and subgizmos are not implemented.
  - Selection history resolves dead objects lazily on navigation; upstream prunes them when
    the object is freed.
  - `get_current_path`/`get_current_directory` follow the active scene path rather than a
    filesystem dock selection.
  - `set_main_screen_editor` rejects unknown screen names instead of silently ignoring them.
  - `save_scene` maps a missing scene or path to `ERR_CANT_CREATE`; `close_scene` returns
    `ERR_DOES_NOT_EXIST` when no scene is active.
  - `is_multi_window_enabled` is always `false`; multi-window editor support is not built.
  - `get_selection` returns the session's real `EditorSelection` object. The selection is
    shared by every open scene, as upstream's singleton is.
- Removable: build the editor shell and dock widgets on top of this model, then replace the
  path-based current directory with a real filesystem dock selection and wire the missing
  methods to their owning singletons. Tests in `bodot_editor::*` cover project discovery,
  scene save/reload, grouped undo/redo, inspector grouping, layout scaling and dispatch.

### `TextServer` shaping and line breaking (remaining gaps)
- Upstream: `servers/text/text_server.cpp` reads advances, ascent and descent from
  `TextServerAdvanced`, which uses FreeType metrics and HarfBuzz shaping; UAX #14 line-break
  classes come from ICU.
- Bodot: `bodot-servers/src/text` reads real OpenType metrics with `ttf-parser` and shapes spans
  with `rustybuzz` (HarfBuzz's algorithm); `unicode-linebreak` supplies the same UAX #14
  opportunities. The remaining differences are:
  - Font fallback chooses the first valid face in the span's font array. Godot tries each face
    per character; a character missing from the first face becomes `.notdef` here.
  - The `language` argument and OpenType feature dictionaries are accepted but not forwarded to
    `rustybuzz`, so language-specific shaping and discretionary features are not applied.
  - Mixed-direction text is shaped with the paragraph direction; glyphs are stored in visual
    order by `rustybuzz`, but Bodot does not run the full BiDi reordering pass or implement
    `shaped_text_set_bidi_override`.
  - Kerning overrides set with `font_set_kerning` affect `font_get_kerning` but not already
    shaped runs; Godot injects them into HarfBuzz shaping.
  - `shaped_text_get_word_breaks` and `string_get_word_breaks` use UAX #29 word boundaries and
    ignore the grapheme-flag masks and `chars_per_line` argument; they return word ranges only.
  - Glyph rasterization, MSDF, bitmap/BMFont faces, vertical layout, justification, ellipsis,
    drop caps and selection/hit-test APIs are not registered yet. They stay in the manifest as
    missing methods rather than returning `Nil`.
- Reason: shaping, metrics and UAX #14 breaking are the parity-critical path for `Label`,
  `RichTextLabel` and `TextEdit`; fallback and rasterization require a font-server cache that
  belongs with the rendering milestone.
- Removable: add per-character fallback and a glyph atlas in the rendering milestone; forward
  `language`/features once `rustybuzz` language and feature tags are mapped from `TextServer`.

### 2D button, range and slider controls (B16)
- Upstream: `scene/gui/base_button.{h,cpp}`, `scene/gui/button.cpp`,
  `scene/gui/check_box.cpp`, `scene/gui/check_button.cpp`, `scene/gui/range.{h,cpp}`,
  `scene/gui/progress_bar.{h,cpp}`, `scene/gui/slider.{h,cpp}`, plus
  `doc/classes/{BaseButton,Button,CheckBox,CheckButton,Range,ProgressBar,Slider,HSlider,VSlider}.xml`.
- Bodot: `crates/bodot-scene/src/{button,range,slider}.rs` hold typed `BaseButtonState`,
  `ButtonState`, `CheckState`, `RangeState`, `ProgressBarState`, `SliderState` and
  `VSliderState`. The nine classes register their own methods, properties and signals; the
  scaffold rows and the `Ok(Variant::Nil)` handlers are gone.
- Behaviour covered by tests:
  - `BaseButton` follows `action_mode` for press/release, ignores disabled input, latches
    `button_pressed` only in toggle mode, and emits `pressed`, `button_down`, `button_up`
    and `toggled`. `set_pressed_no_signal` updates the latch without a signal.
  - `Button` stores text, icon, flat/clip flags, alignment and autowrap fields.
  - `CheckBox` and `CheckButton` default to `toggle_mode = true` and left alignment.
  - `Range` stores its value in an `Arc<Mutex<RangeShared>>`, so `share` and `unshare`
    follow upstream's shared record. Setters clamp value, page and bounds, snap to `step`,
    honour `allow_greater`/`allow_lesser`, and compute `ratio` with the exponential mapping
    when `exp_edit` is set. `value_changed` is emitted to every owner; `changed` follows
    min/max/step/page edits.
  - `ProgressBar` exposes fill mode, indeterminate flags and percentage visibility.
  - `Slider` adds `editable`, `scrollable`, tick count/position/borders, custom steps and
    the `drag_started`/`drag_ended` lifecycle. `HSlider` and `VSlider` differ by orientation
    and the vertical size flags.
- Intentional differences:
  - There is no theme, drawing or `Control` input routing yet. Buttons do not render, do
    not take focus and do not receive mouse/touch events; `press`, `set_pressed_no_signal`
    and the slider drag helpers are the callable surface until the GUI input layer lands.
  - `button_group` and `shortcut` are stored as object IDs. Radio-group unpress, shortcut
    dispatch and shortcut feedback are not wired.
  - `Range::value_changed` is emitted immediately. Upstream defers it until the range is
    inside a tree; the scene model here has no live `SceneTree` dependency in this module.
  - Snapping uses `f64` and the large-value fallback mirrors upstream's `Math::round` path
    but not its exact 128-bit decimal precision.
  - `_pressed`/`_toggled`/`_value_changed` are registered as the default virtual callbacks.
    Their Bodot defaults emit the matching signal, which lets direct calls behave like the
    upstream notification path; a script override will replace that default when script
    method dispatch is connected.
  - `ProgressBar` does not animate indeterminate mode and `Slider` does not draw its
    grabber or ticks. Both remain headless state until the canvas renderer gets a themed
    control pass.
- Removable: add theme resources and control drawing, route pointer/keyboard input through
  `Control`, and bind `ButtonGroup`/`Shortcut` objects to the button state. Tests in
  `button::tests`, `range::tests` and `slider::tests` cover the registered surface,
  defaults, signal ordering and shared values.

### `LineEdit` editing surface
- Upstream: `scene/gui/line_edit.cpp` and `scene/gui/line_edit.h` keep the text in a
  `String`, use `TextServer` for shaped advances and caret hit-testing, and route
  input through `_gui_input`, `_text_changed`, undo snapshots and the context menu.
- Bodot: `crates/bodot-scene/src/line_edit.rs` is a typed `LineEditState` (UTF-8 text,
  character columns, undo/redo snapshots) with the same 25 methods, 38 properties,
  four signals and `MENU_*`/`KEYBOARD_TYPE_*` constants. Caret and selection geometry
  use `rustybuzz` advances from the bundled Inter face.
- Intentional differences:
  - The context menu copies and pastes through `LineEditState::clipboard`; the OS
    clipboard is not wired until `DisplayServer` exposes `clipboard_set`/`clipboard_get`.
  - IME composition is committed with `apply_ime`; the popup candidate window and
    `DisplayServer` IME lifecycle are not implemented yet.
  - `edit()` does not require keyboard focus because the scene input/focus layer is
    not connected to `Control` yet.
  - Theme fonts, icons and the clear button are not drawn; geometry uses Inter at
    16 px, so pixel positions differ from a themed Godot build while logical columns
    and edit behavior match.
- Removable: add the clipboard and IME methods to the platform `DisplayServer`, bind
  `LineEdit` focus/theme callbacks in `Control`, and pass the themed font to the shaping
  calls. Tests in `line_edit::tests` cover editing, selection replacement, max length,
  secret display, read-only editing, undo/redo, signal emission and grapheme columns.

### `RenderingServer` headless command recorder
- Upstream: `servers/rendering/renderer_canvas_cull.cpp` keeps per-item command lists and
  builds Z-sorted draw lists; `renderer_viewport.cpp` composes the global, canvas and item
  transforms; `renderer_scene_cull.cpp` culls instances into a per-viewport scene list.
- Bodot: A3 keeps the same scene graph and produces a deterministic `Vec<RenderCommand>`
  instead of calling a graphics backend. Canvas items are flattened per canvas and sorted by
  `(z_index, draw_index, insertion order)`. 3D instances are filtered by visibility, layer
  mask, a valid mesh base and a conservative transformed-AABB frustum test, then sorted
  front-to-back.
- Intentional differences:
  - Draws at the same Z are ordered by `draw_index` and item insertion order. Upstream keeps
    traversal order in its Z list, where children draw behind their parent by default. Bodot
    does not implement `show_behind_parent`, Y-sort, canvas groups or clipping yet; those
    methods remain unregistered rather than returning `Nil`.
  - `force_draw` always records a frame and ignores `swap_buffers`/`frame_step`; there is no
    swap chain until the Vulkan backend.
  - The scene cull test is an AABB-vs-clip-space check, not a plane-by-plane sector test. It
    rejects only when all eight corners are outside one plane, which is conservative and
    matches the renderer for axis-aligned bounds.
  - Canvas command colors carry the final item modulation; texture commands also carry their
    own modulate. The GPU backend must not apply `CanvasDraw::modulate` a second time to
    colors already multiplied in the recorder.
- Removable: A5 replays `RenderCommand` on Vulkan; canvas clipping/Y-sort and the precise
  sector cull are added with their `CanvasItem`/`RendererSceneCull` surfaces.

### `RenderingDevice` ClassInfo and A3 canvas GPU submission (A5b)
- Upstream: `servers/rendering/rendering_device.h` and
  `servers/rendering/rendering_device.cpp` define the public device API, RID tables and error
  handling; `servers/rendering/renderer_canvas_cull.cpp` builds canvas commands and
  `servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp` turns them into RD draws.
- Bodot: `bodot-drivers` implements the backend-neutral device. `bodot-servers` adds a
  `RenderingDevice` `ClassInfo` (`rendering/device_class.rs`) and translates the recorded A3
  command buffer into Vulkan vertices (`rendering/gpu_submit.rs`). The class registers 27
  methods: buffer create/update/clear/copy/read for vertex, index, uniform and storage
  buffers; 2D texture create with payloads, update, clear, readback and validity; SPIR-V
  vertex/fragment shader creation; vertex and framebuffer format creation; graphics pipeline
  creation and validity; vertex/index array RIDs; `free_rid`; and device/memory queries.
  `tests/gpu_canvas.rs` renders overlapping canvas rectangles to a 64x64 texture and compares
  a committed golden PNG.
- Intentional differences:
  - Canvas polygons are fan-triangulated. Upstream calls `Geometry2D::triangulate_polygon`,
    which handles concave polygons; a concave A3 polygon is under-filled here until an ear
    clipper lands.
  - `TextureRect`, `TextureRectRegion`, `Mesh` and 3D instance commands are counted in
    `SubmitStats::skipped_commands` and not drawn. Their texture/mesh storage is the next
    RenderingServer milestone; drawing them as untextured quads would be a false result.
  - `texture_create` accepts a 2D texture or 2D array with a single sample and ignores
    `RDTextureView` swizzles, format overrides and shareable formats. `texture_update` also
    requires `CAN_COPY_TO` because the upload path stages through a transfer command.
  - `buffer_get_data` with `size_bytes = 0` reads from `offset` to the end of the buffer;
    upstream reads the whole buffer.
  - Vertex arrays and index arrays are validated and tracked but are not consumed by a draw
    list yet. Only single-buffer vertex arrays at offset zero and single-colour-attachment,
    single-view framebuffer formats are accepted; unsupported storage-buffer usage flags,
    restart indices and multiview formats return an error instead of being ignored.
    `render_pipeline_create` ignores multisample, stencil, specialization constants and
    dynamic state; `blend` is read from the color-blend state when present.
  - `RDTextureFormat`, `RDShaderSPIRV`, `RDVertexAttribute` and pipeline state classes remain
    scaffold classes; the device reads their registered properties through `Object::get`.
    They are not marked as verified and move to typed state in the Tier B pass.
- Removable: add ear clipping, texture/mesh storage and draw lists, then pass the remaining
  `missing_methods` through the same class boundary with tests.

## `bodot-core`

### `Basis::affine_inverse` on a singular matrix
- Upstream: `core/math/basis.cpp` divides by the determinant, producing infinities/NaNs.
- Bodot: Gauss–Jordan elimination with partial pivoting; a singular matrix returns the zero
  matrix.
- Reason: Rust has no defined float-division-by-zero behavior to preserve, and the zero
  matrix is the least surprising degenerate value. Callers that need upstream's NaNs are not
  affected in practice because no engine path inverts a singular basis intentionally.
- Removable: return `Option<Basis>` internally and map to infinities at the API boundary.

### `StringName` ordering
- Upstream: `StringName::operator<` compares interned pointers, so ordering is arbitrary.
- Bodot: orders by string contents.
- Reason: deterministic ordering across runs, required for reproducible serialization and
  tests. Equality and hashing still use the dense interned id, matching upstream's O(1)
  semantics.

### `Projection::inverse`
- Upstream: `projection.cpp` computes the inverse analytically.
- Bodot: general 4×4 Gauss–Jordan inverse (f64 accumulation). Results agree within float
  tolerance; the analytic form is faster but the general form is easier to audit.
- Removable: port the analytic inverse and keep the Gauss–Jordan version as a test oracle.

### `Variant` hashing of composite math types
- Upstream hashes the raw bytes of `Transform2D`/`Basis`/`Projection`/etc.
- Bodot hashes their string form for those types (component types hash bit patterns).
- Reason: identical values must hash identically across the two implementations of the
  same `Variant`, and the string form is the canonical textual identity. Dictionary
  behavior is unaffected because equality is structural.

### `Variant::stringify` for `Nil`
- Upstream prints `<null>`; Bodot matches that. `String(Variant())` in GDScript prints
  `<null>` as well, so no divergence is expected; recorded here because the value is
  unusual.

### `FileAccess` error mapping
- Upstream returns `ERR_FILE_NOT_FOUND`, `ERR_FILE_NO_PERMISSION`, `ERR_FILE_CANT_OPEN`
  from the platform layer.
- Bodot maps `std::io::ErrorKind` to those codes in `FileAccess::open`. Unmapped kinds fall
  back to `ERR_FILE_CANT_OPEN`.

### PCK format
- Upstream 4.8 writes format version 2 by default and can read 1–4, including encrypted
  directories and relocation tables.
- Bodot implements format v2 read/write, rejects encrypted directories with
  `ERR_UNAUTHORIZED`, and verifies MD5 on read. v1/v3/v4 extras and encryption are tracked
  in `ROADMAP.md` (M3).

### `uid://` encoding
- The upstream source comment claims `0x7FFFFFFFFFFFFFFF` encodes to
  `uid://d4n4ub6itg400`; that value does not decode to the maximum id with the upstream
  algorithm. Bodot follows the algorithm (`a`–`z`, `0`–`8`, base 35), not the stale comment.

### Memory cap enforcement
- Rust's `GlobalAlloc` cannot unwind, so a hard cap can only be enforced by returning null,
  which aborts the process.
- `bodot-testkit::TrackingAllocator` therefore offers two modes: `Detect` (records
  violations, tests assert zero) and `Abort` (returns null; used for on-device profile runs
  where an overrun must fail loudly). CI stress tests use `Detect` plus assertions on
  `violations()` and `peak_bytes()`.

### Terrain streaming
- Upstream has no terrain streamer in `4.8-stable` (TerraBrush is a plugin); Bodot's
  `scene::terrain` is a native addition. It follows the requested upgrade contract: budget
  first, distance LODs, per-frame load budget, coarsen-before-evict under pressure.
- Chunk contents are generated from a deterministic value-noise function so tests can
  compare runs; the production path will upload real heightmap/splatmap data.

### Object model and `ClassDB`
- `Object` owns a `Box<dyn Any + Send + Sync>` state slot per instance instead of C++
  member layout; reflected properties either use native getter/setter function pointers
  or fall back to the dynamic property table, matching `Object::set/get` dispatch order.
- `ObjectId` uses the same validator+index scheme as `RID`, so a freed id never aliases a
  new object (upstream `ObjectDB` does the same with its validator table).
- `Ref` is an explicit handle (`Ref<T>` analogue): it increments the refcount, frees the
  object at zero and invalidates the id. Raw `Arc` handles do not keep a `RefCounted`
  alive after the last `Ref` drops, matching upstream ownership.
- `call_deferred` and `queue_free` use process-wide queues drained by
  `ObjectDb::flush_deferred_calls` / `flush_queued_deletions`; the main loop calls them
  at the same points as upstream (idle frame / end of frame).
- Notifications walk the class chain derived→base, as upstream does.
- Full-object binary decoding ignores a `script` property (scripts are not loadable yet);
  the property is skipped explicitly rather than silently misapplied.

### Binary `Variant` marshalling (`io::marshalls`)
- Header, flags (64-bit, object-as-id), string padding and container tags follow
  `core/io/marshalls.cpp` exactly; `exact_layout_matches_upstream` pins the byte layout.
- Object-as-id decodes to `Variant::Object(id)` directly (upstream wraps it in
  `EncodedObjectAsID`); full objects require `allow_objects` and go through `ClassDB`.
- Callables encode as a bare header (upstream does the same: "can't save Callables").
- `MAX_RECURSION_DEPTH = 1024`, same as upstream.

### JSON
- `JSON.stringify` uses Rust's shortest-roundtrip float formatting unless
  `full_precision` is requested (then 17 digits); integral floats keep a `.1` suffix so
  they reparse as floats. Non-finite floats become `null`, as in Godot 4.
- Object keys are stringified with `Variant::stringify` when they are not strings.

### Engine / OS / Time
- `Engine.get_version_info()` reports `4.8.0-stable` with `build = "bodot"` so project
  feature checks and `--version` output stay compatible while the build is branded.
- `Time` local-time conversion uses `libc::localtime_r` (documented `unsafe`, no safe
  std alternative); UTC conversions are pure Rust and tested against known timestamps.
- `OS.has_feature` reports host OS/arch and `bodot`; rendering/editor features stay false
  until those subsystems exist, so projects cannot take a code path Bodot lacks.

### Binary resources (`.res`) and `ResourceLoader` / `ResourceSaver`
- Format version 6, `RSRC` magic, little-endian header, string table, external and
  internal resource tables and the trailing `RSRC` marker follow
  `core/io/resource_format_binary.cpp`; `RSCC` (compressed) containers are rejected
  until `FileAccessCompressed` lands (tracked below).
- Object references use `OBJECT_INTERNAL_RESOURCE` / `OBJECT_EXTERNAL_RESOURCE_INDEX`
  with the same index spaces as upstream (internal index 0 is the main resource).
- Properties equal to a registered default are skipped, matching
  `PropertyUtils::get_property_default_value`; unregistered classes have no defaults, so
  their properties are always written.
- UIDs are written as `0` (invalid) until the editor's UID cache exists; readers fall
  back to paths, which is exactly what Godot does for invalid UIDs.
- The text format cannot represent object references nested inside arrays or
  dictionaries, so `ResourceSaver` returns `ERR_UNAVAILABLE` for those values instead of
  silently writing `null`; binary `.res` handles them.
- `.tscn`/`.scn` need `PackedScene` (`bodot-scene`); until then `ResourceLoader` reports
  `ERR_UNAVAILABLE` rather than pretending to load a scene.

### Nodes and text scenes (`.tscn`)
- Node fields (name, parent, children, owner, groups, process mode, scene file path)
  live in a `NodeData` on `Object`, shared by every node class, instead of C++ members
  spread across `Node`/`CanvasItem`. Derived classes keep their own state slot.
- `NodeData` caches child names so `get_node`/`has_node`/`find_child` never lock a child
  while that child's own method holds its mutex (the C++ engine reads names without
  locks because it is single-threaded there).
- `get_path()` returns the absolute path from the topmost ancestor, which is the tree
  root once `SceneTree` exists; absolute `get_node` accepts that leading root name.
- `add_child` rejects cycles (the new parent may not be a descendant of the child) and
  deduplicates names with `@2`, `@3`, matching `_validate_child_name`.
- `find_child` ignores the `owned` filter until scene ownership queries exist.
- `PackedScene` stores the parsed `TextDocument`; `instantiate` builds the tree,
  resolves `ExtResource`/`SubResource` properties, applies groups, embeds `instance=`
  sub-scenes and sets owners. `pack_tree` writes the same document back.
- Scene connections are parsed and kept on the resource but not emitted: there are no
  scripts/signal targets to connect to until `bodot-modules` lands.
- `.scn` (binary scenes) is not registered, so `ResourceLoader` reports
  `ERR_FILE_UNRECOGNIZED` rather than misreading a binary file.

### SceneTree and the main loop
- `SceneTree` owns a `root` `Window` created on construction; the tree is registered
  on the root's `scene_tree` metadata because there is no `SceneTree` singleton until
  `bodot-servers`/`bodot-platform` provide one.
- `process`/`physics_process` walk the tree pre-order, honour `process_mode`
  (`PAUSABLE`/`WHEN_PAUSED`/`ALWAYS`/`DISABLED`) and send `NOTIFICATION_PROCESS` /
  `NOTIFICATION_PHYSICS_PROCESS`; `paused` is a tree flag like upstream.
- `flush_deferred_calls` then `flush_queued_deletions` run at the end of each tick.
  A freed node now detaches itself from its parent inside `ObjectDb`, matching
  `Node::~Node` (`children`/`child_names` are updated before the object drops).
- Optional method arguments are supported (`MethodInfo::defaults`); `SceneTree::quit`
  uses `exit_code = 0` as its default.
- `Viewport`/`Window` only carry `size` and `title` so far: drawing, input routing,
  embedded windows and `Window` layout arrive with `bodot-servers`/`bodot-platform`.

### Node lifecycle notifications and signals
- `set_in_tree` mirrors `_propagate_enter_tree`, `_propagate_ready` and
  `_propagate_exit_tree`: enter notifications parent-first, `NOTIFICATION_READY`
  children-first exactly once per entry (`ready_sent` resets on exit), exit
  notifications parent-first with `tree_exiting` before `NOTIFICATION_EXIT_TREE`
  and `tree_exited` after the children have left.
- `Node` registers `renamed`, `tree_entered`, `tree_exiting`, `tree_exited`,
  `ready`, `child_entered_tree`, `child_exiting_tree`, `child_order_changed`.
  `child_entered_tree`/`child_exiting_tree` are emitted from the parent object that
  `add_child`/`remove_child` already holds, and `child_exiting_tree` from a subtree
  exit uses `try_lock` so removing a child while holding the parent never deadlocks.
- `renamed` fires from the `name` setter; the parent's cached child name is refreshed
  with `try_lock` (skipped while the parent is locked) and `child_named` re-validates
  cached hits and falls back to a non-blocking scan, so stale names never resolve.

### Canvas renderer, PNG encoder and `bodot --render`
- `canvas_renderer.rs` is Bodot's CPU canvas path: it walks the scene, applies each
  item's global transform composed with the active camera's canvas transform, replays
  the recorded `DrawCommand`s (rects, lines, polylines, circles, arcs, textures and
  texture-rect/region blits) and draws `Sprite2D` frames from `frame_region()`, with
  source-over blending, modulate multiplication, hidden-subtree skipping and
  `Transform2D`-aware rect bounds. It produces a straight-alpha RGBA8 framebuffer that
  converts to an `Image`. This is the headless render path; the GPU `RenderingServer`
  backends remain ROADMAP items.
- `io/png.rs` is a dependency-free PNG codec. It writes signature, `IHDR`
  (8-bit RGBA), an `IDAT` zlib stream built from stored deflate blocks and `IEND`,
  with CRC32 and Adler32 checked against known vectors. The decoder validates every
  chunk CRC and the IHDR/IEND structure, inflates the zlib stream, applies all five
  filter types and converts 8-bit greyscale, RGB, greyscale+alpha and RGBA to RGBA8.
  `Image.save_png` uses the encoder.
  **Deviation:** the encoder emits stored deflate blocks instead of libpng's
  compressor, so files are larger but bit-exact on decode. The decoder deliberately
  rejects 16-bit, palette, interlaced and unknown-colour-type files with
  `ERR_UNAVAILABLE`; they remain ROADMAP items rather than being decoded incorrectly.
- `bodot --render <file> [--render-size WxH]` loads the main scene, finds the first
  enabled current `Camera2D` (identity canvas transform otherwise), renders one frame
  and writes a PNG, so a project can be verified end to end without a window.

### `Camera2D` and `CanvasLayer`
- `Camera2D` (`scene/2d/camera_2d.cpp`) ports `get_camera_transform` step for step: drag
  margin clamping in both the "offset changed" and "continuous drag" branches, the
  anchor modes (`DRAG_CENTER` / `FIXED_TOP_LEFT`), the first pass of limits applied to
  `camera_pos` when `limit_smoothed` is on, position smoothing
  (`smoothed += (target - smoothed) * speed * delta`), rotation smoothing through
  `lerp_angle`, the second limit pass against `bottom_right_corner = pos + 2*(ret - pos)`,
  the offset shift, and finally `scale_basis(zoom)` -> `set_rotation(camera_angle)` ->
  `set_origin(screen_rect.position)` with `camera_screen_center = xform * (0.5 * screen)`
  before returning the affine inverse.
- Exposed as `get_canvas_transform`, `get_camera_screen_center`, `get_camera_position`,
  `get_target_position`, `align`, `reset_smoothing`, `force_update_scroll`,
  `make_current`/`is_current`/`clear_current`, `set_limit`/`get_limit`, and the full
  property set (zoom, offset, anchor_mode, ignore_rotation, smoothing, drag margins).
  **Deviation:** the viewport size comes from a `screen_size` field the viewport sets
  (default 1152x648) instead of `Viewport::get_visible_rect()`; physics interpolation
  is not modelled yet.
- `CanvasLayer` (`scene/main/canvas_layer.cpp`): layer, visible, offset, rotation,
  scale, transform, follow-viewport flags, `get_final_transform` =
  `Transform2D(rotation, offset) * scale * transform`.

### `CanvasItem`, `Image`, `ImageTexture`, `Sprite2D`
- `CanvasItem` (`scene/main/canvas_item.cpp`) now owns real state instead of the empty
  shell: `visible`, `modulate`, `self_modulate`, `z_index`, `z_as_relative`,
  `show_behind_parent`, `top_level`, `y_sort_enabled`, `clip_children`, `light_mask`,
  `visibility_layer`, `texture_filter`, `texture_repeat`, `use_parent_material`,
  `material`; `show`/`hide`/`set_visible` emit `visibility_changed` and `hidden`, and
  `is_visible_in_tree` walks the ancestor chain exactly like upstream.
- Draw API records commands (`draw_rect`, `draw_line`, `draw_polyline`, `draw_circle`,
  `draw_arc`, `draw_texture`, `draw_texture_rect`, `draw_texture_rect_region`) with
  `draw_set_transform`/`draw_set_transform_matrix`/`draw_reset_transform` applied at
  record time, the same order upstream bakes them into the canvas item's command list.
  `queue_redraw` clears the list and sets `pending_redraw`, mirroring the
  "redraw at end of frame" contract. **Deviation:** `draw_string`/`draw_char` need the
  text server and are tracked in ROADMAP.md.
- `Image` (`core/io/image.cpp`) covers the full 49-entry `Format` table with upstream
  discriminants, `create`/`create_empty`/`create_from_data`/`get_data`/`set_data`,
  `get_pixel`/`set_pixel`/`get_pixelv`/`set_pixelv`, `fill`, `resize`, `convert`,
  `flip_x`/`flip_y`, `get_pixel_size` and `is_empty`. 8-bit, float32, half (own
  f16<->f32 conversion) and 16-bit integer channels are all decoded; compressed
  formats keep bytes verbatim and reject pixel access, as upstream does.
  **Deviation:** `resize` is nearest-neighbour (upstream defaults to bilinear) and the
  PNG/JPEG codecs are not wired yet; both are ROADMAP items.
- `Texture2D`/`ImageTexture` (`scene/resources/texture.cpp`, `image_texture.cpp`):
  `create_from_image`/`set_image`/`update`/`get_image`/`get_width`/`get_height`/
  `get_size`/`has_alpha`.
- `Sprite2D` (`scene/2d/sprite_2d.cpp`): all frame properties (`hframes`, `vframes`,
  `frame`, `frame_coords`), `centered`/`offset`/`flip_h`/`flip_v`, region support, and
  `get_rect()` / frame-region maths matching `_get_rect_offset` and the
  `s / Point2(hframes, vframes)` division. `is_pixel_opaque` samples the backing image
  through the frame/region transform.

### Binary scenes (`.scn`) and the `SceneState` bundle
- Ported `SceneState::set_bundled_scene` / `get_bundled_scene`
  (`scene/resources/packed_scene.cpp`, bundle version 3) into
  `bodot-scene/src/scene_state.rs`: the `names` / `variants` / `nodes` /
  `conns` / `node_paths` / `id_paths` / `editable_instances` / `base_scene` layout,
  `NAME_INDEX_BITS = 18` packing with the "index 0 means absent, store index + 1"
  rule, `TYPE_INSTANTIATED = 0x7FFFFFFF`, `FLAG_INSTANCE_IS_PLACEHOLDER = 1 << 30`,
  `FLAG_MASK = (1 << 24) - 1`, and the `unbinds` word that only exists from version 3.
- `PackedScene` now registers the real `_bundled` property (Dictionary,
  `PROPERTY_USAGE_STORAGE | PROPERTY_USAGE_INTERNAL`) with `_set_bundled_scene` /
  `_get_bundled_scene` semantics; setting it rebuilds the text document so
  `instantiate()` works from either representation.
- `.scn` load goes through the existing binary `RSRC` parser and `to_object()`, so the
  bundle decodes through the same property path Godot uses; saving packs the tree,
  converts to a bundle and writes a binary resource whose class is `PackedScene`.
- Text/binary conversion is lossless for typed nodes, properties, groups, child
  indices and connections. Root-relative paths follow the text format: the root is
  `"."` in connection targets and children of the root use `parent="."`.
- **Not yet converted (ROADMAP):** `TextValue::SubResource`/`Resource` property values
  in `from_document` (needs the sub-resource table in the bundle path), instance
  placeholders / editable instances (`id_paths`), and `base_scene` inheritance.

### `RegEx` and `RegExMatch`
- Ported from `core/string/regex.{h,cpp}`: `compile`, `clear`, `is_valid`,
  `get_pattern`, `get_group_count`, `get_names`, `search`, `search_all`, `sub`, and the
  full `RegExMatch` surface (`get_subject`, `get_group_count`, `get_names`,
  `get_strings`, `get_string`, `get_start`, `get_end` with numeric or named groups).
- Offsets are **character** offsets like Godot's UTF-32 `String`, converted to byte
  offsets at the `regex` crate boundary; `end` is exclusive and the tail past `end` is
  appended unchanged by `sub`, as upstream does.
- `search_all` copies upstream's loop, including advancing one character past an empty
  match, so `a*` over `"ab"` terminates with the same match list.
- `sub` keeps PCRE2's `$1`/`${name}` replacement syntax and the "search region" split
  (prefix + replaced body + untouched tail).
- **Engine difference (documented, not approximated):** the Rust `regex` crate is used
  instead of PCRE2. It is Unicode-correct and linear-time but has no backreferences,
  lookaround, atomic groups, recursion or possessive quantifiers; such patterns fail
  `compile()` with `ERR_FAILED` and a message rather than silently behaving differently.
  `PCRE2_DUPNAMES` semantics (duplicate names) are not reproduced either.
- **Architecture:** added `bodot_core::init_core_classes()`, the equivalent of
  `register_core_types()`, so every core class is registered from one place.

### `Geometry3D`
- Ported from `core/math/geometry_3d.h`/`.cpp`: `get_closest_points_between_segments`
  (Eberly's algorithm, branch for branch), `get_closest_distance_between_segments`,
  `ray_intersects_triangle`, `segment_intersects_triangle`,
  `get_closest_point_to_segment(_uncapped)`, `clip_polygon`, `build_box_planes`,
  `build_cylinder_planes`, `build_sphere_planes`, `build_capsule_planes`,
  `compute_convex_mesh_points`, `generate_edf` (with the 1D squared-distance transform
  run xy->z, xz->y, yz->x), `generate_sdf8`, `triangle_get_barycentric_coords`,
  `tetrahedron_get_barycentric_coords` and `octahedron_map_decode`.
- `build_capsule_planes` uses upstream's `Plane(normal, point)` constructor, i.e.
  `d = normal.dot(point)` — not `|point|` — for the lat rings, which is easy to get
  wrong when translating the C++.
- `edt()` is the same lower-envelope algorithm with a heap-allocated `v`/`z` pair per row
  instead of `alloca`; the distance values are identical.
- **Not ported (ROADMAP):** `wrap_geometry`/`MeshData::optimize_vertices` (mesh
  optimizer), `build_convex_mesh`, `tetrahedralize_delaunay` (needs `Delaunay3D`),
  `segment_intersects_sphere`/`_cylinder`/`_convex`, `point_in_projected_triangle` and
  the `triangle_sphere_intersection_test` family.

### `Geometry2D` (non-Clipper part) and `Triangulate`
- Ported from `core/math/geometry_2d.h`, `geometry_2d.cpp` and `triangulate.cpp`:
  `vec2_cross`, `segment_intersects_segment`, `is_equal_approx` (real_t side),
  `is_point_in_circle`, `is_polygon_clockwise`, `is_point_in_polygon`,
  `is_segment_intersecting_polygon`, `convex_hull`, `get_area`, `triangulate`
  (ear clipping with the relaxed second pass), `triangulate_polygon` and `make_atlas`.
- `is_point_in_polygon` keeps upstream's trick of casting toward a far-away point derived
  from the bounding box (so edge hits count as inside) instead of a plain ray cast.
- `triangulate` reproduces the `2 * nv` error counter and the "relax to zero-area
  triangles as a last resort" retry, which is what lets polygons with collinear vertices
  triangulate instead of failing.
- `make_atlas` keeps the scanline stacking fitter and the square-aspect selection over
  powers of two 1..4096; the width-descending sort is stable here (Godot's `Vector::sort`
  is not stable, so equal widths may order differently).
- **Not ported (ROADMAP):** `merge_polygons`, `clip_polygons`, `intersect_polygons`,
  `exclude_polygons`, `offset_polygon`, `clip_polyline_with_polygon`,
  `offset_polyline`, `decompose_polygon_in_convex` (all Clipper2) and
  `partial_pack_rects` (stb_rect_pack). Porting those third-party libraries is its own
  task; no behaviour is silently approximated.

### `XMLParser`
- Full port of `core/io/xml_parser.cpp`: `read`, `open`, `open_buffer`, `seek`,
  `skip_section`, `get_node_type/name/data/offset`, `get_attribute_count/name/value`,
  `has_attribute`, `get_named_attribute_value(_safe)`, `is_empty`, `get_current_line`.
- The byte walker keeps upstream's exact pointer arithmetic (`*(P + 1)`, `*(P - 2)`,
  `data[length] == 0`) by returning `0` past the end of the owned buffer, so the CDATA
  skip of eight characters, the `-->` scan and the "comment with nested angle brackets"
  fallback all behave identically. `node_offset` is where the *preceding text run*
  started, as upstream (not the `<`), and `current_line` only advances through
  `next_char()`, so the `-->`/CDATA scans do not count lines, matching upstream.
- Text runs shorter than three bytes are dropped only when whitespace-only; longer
  whitespace runs are reported as `NODE_TEXT`, exactly as upstream.
- `get_node_data` returns empty unless the node is text and `get_node_name` returns empty
  for text nodes; a missing named attribute is an error (message
  `Attribute not found: '<name>'.`) while the `_safe` variant returns empty.

### `Expression`
- Tokenizer ported from `core/math/expression.cpp`: all operators, `$<n>` inputs,
  single/double quoted strings with the upstream escape table (including `\uXXXX` /
  `\UXXXXXX`), the INT/BIN/HEX/DEC/EXP numeric state machine, `in`/`not`/`and`/`or`/
  `self`, `true`/`false`/`null`, `PI`/`TAU`/`INF`/`NAN`, identifiers and utility names.
- Parser is upstream's flat node list plus the priority reduction loop (power 0,
  bit-invert 1, unary +/- 2, `* / %` 3, `+ -` 4, shifts 5, `&` 6, `^` 7, `|` 8,
  comparisons 9, `in` 11, `not` 12, `and` 13, `or` 14), including the "consecutive
  unary operators collapse right-to-left" step and leftmost-wins associativity, so
  `2 ** 3 ** 2` is `64` exactly like upstream.
- Evaluation reuses `variant::evaluate`, so every operator has the same semantics as the
  Variant operator table. Arrays, dictionaries, `[]` indexing and `.method()` calls are
  supported; calls on `Object` values go through `Object::call`.
- **Gaps (tracked in ROADMAP):** the utility-function table is a curated subset
  (`abs`, `clamp`, `lerp`, `pow`, `sqrt`, trig, rounding, `wrap`, `snap`, type
  conversions, `Vector2`/`Vector3` constructors, `range`, `print`); `.property` access on
  objects (only dictionary keys work), `Variant` basic-type tokenization and
  `const_calls_only` are not implemented. The full table arrives with the
  `Variant::call_utility_function` registry.

### `Container` family
- `Container` (base), `BoxContainer`, `VBoxContainer`, `HBoxContainer`,
  `CenterContainer` and `MarginContainer`.
- `Container::fit_child_in_rect` ported with `SIZE_FILL`/`SIZE_SHRINK_CENTER`/
  `SIZE_SHRINK_END` handling on both axes; it writes position/size caches, zeroes the
  anchors and offsets and resets rotation/scale, as upstream does.
- `BoxContainer::_resort` implements the upstream stages: per-child minimum sizes on the
  main axis, growth toward desired size (the child's current rect stands in for
  `get_bound_desired_size`), `SIZE_EXPAND` distribution by `stretch_ratio`, separation
  and begin/center/end alignment. `SIZE_MAXIMIZE`'s `MAXIMIZE_STRETCH_FACTOR` and the
  per-pixel error distribution loop are not implemented yet.
- `CenterContainer` (with `use_top_left`) and `MarginContainer` (four margins).
- Sorting is synchronous: `queue_sort` sorts immediately because the deferred sort queue
  and `NOTIFICATION_PRE_SORT_CHILDREN` do not exist yet.
- **Architecture change:** `Object` now holds a *vector* of class states, filled by
  instantiating every constructor along the class chain base-first, and `state::<T>()`
  searches most-derived-first. Before this, a `VBoxContainer` only had
  `BoxContainerState` and silently lacked `ControlState`, so `Control` properties were
  stored as plain values and layout never ran. Duplicate state types in a chain
  (`BoxContainer`/`VBoxContainer`) resolve to the most derived instance.
- `Control::get_parent_anchorable_rect` uses `try_lock` on the parent and falls back to
  the child's cached parent size: a parent that is adding a child still holds its own
  lock, so blocking there deadlocked `add_child` on an in-tree `Control`.

### `Control` anchors and layout
- `ControlState` mirrors the upstream layout fields: `anchor[4]`, `offset[4]`,
  `pos_cache`/`size_cache`, `custom_minimum_size`, grow directions (default
  `GROW_DIRECTION_END`), pivot/rotation/scale, layout direction and mouse/focus modes.
- Ported verbatim: `_size_changed` (edge positions from anchor/offset, minimum-size
  clamping with the three grow directions, RTL mirroring), `_compute_layout_rect`,
  `set_anchor` (with `keep_offset` and `push_opposite_anchor`), `set_begin`/`set_end`,
  `set_position`/`set_size` (min clamping first), `set_anchors_preset` and
  `set_offsets_preset` (all 16 presets and 4 resize modes).
- `get_rect`, `get_global_rect`, `get_parent_anchorable_rect`,
  `get_combined_minimum_size`, and the CanvasItem-style transform
  (`position + pivot`, rotated, scaled, pivot un-applied) with global composition
  across `Control` ancestors.
- Focus is a per-node flag for now (`grab_focus`/`release_focus`/`has_focus`/
  `is_focus_owner` + `focus_entered`/`focus_exited`); upstream routes it through the
  `Viewport` focus chain, which does not exist yet.
- Gaps: container-driven layout (`Container::sort_children`), theme, and the viewport
  fallback for `get_parent_anchorable_rect` when there is no `Control` parent (needs
  `Window`/`Viewport`). `position`/`size` are `PROPERTY_USAGE_NONE` like upstream.
- `register_control_class` is called from `init_node_classes` (same reentrancy rule as
  `Node3D`: it must not call back into `init_node_classes`).

### `Node.reparent` and `Node.duplicate`
- `reparent(parent, keep_global_transform=true)` is `remove_child` + `add_child`, as
  upstream, with the 2D/3D global transform saved before the move and restored after
  (upstream does this in `Node2D::reparent`/`Node3D::reparent`). Tree exit/enter and the
  `ready` pass are re-run for the moved subtree, so `tree_exiting`/`tree_entered` and
  `ready` fire again exactly once.
- Owner reassignment matches upstream: if the node's owner is the new parent or one of
  its ancestors, every moved node that shared that owner gets it back after the move.
- Errors: reparenting to itself, to a descendant, or reparenting a node without a parent.
- `duplicate(flags=15)` copies `PROPERTY_USAGE_STORAGE` properties, the node name, groups
  (`DUPLICATE_GROUPS`), and the subtree in order; children owned by the duplicated root
  are re-owned by the copy. `DUPLICATE_SIGNALS`/`DUPLICATE_SCRIPTS`/
  `DUPLICATE_USE_INSTANTIATION` are accepted but have no effect yet: signal connections
  cannot be enumerated, there is no scripting, and instantiation-based duplication needs
  the scene file cache.
- **Fixed en route:** `global_*` properties were registered with the default
  `STORAGE | EDITOR` usage, so the `.tscn` writer was serializing derived transforms and
  `duplicate()` deadlocked copying them (their getters lock the parent while the caller
  holds it). They now carry `PROPERTY_USAGE_NONE`, matching upstream.
- Two lock-avoidance rules in this code: the receiver is already locked when a method
  runs, so (a) read the parent id from the `Variant` argument instead of locking the
  parent handle, and (b) never call `id_of()` on a handle the caller may hold.

### `Node3D` transforms
- `Node3DState` keeps the composed `Transform3D` plus the euler rotation and its
  order (default `YXZ`, as upstream), invalidating the cached euler whenever the
  transform or basis is written directly.
- Implemented: `position`, `rotation`, `rotation_degrees`, `rotation_order`,
  `quaternion`, `basis`, `scale`, `transform` and the `global_*` variants with
  upstream formulas; `rotate`, `rotate_x/y/z`, `rotate_object_local`,
  `global_rotate`, `global_scale`, `global_translate`, `translate`,
  `translate_object_local`, `scale_object_local`, `orthonormalize`,
  `set_identity`, `to_local`, `to_global`, `look_at`, `look_at_from_position`,
  `get_parent_node_3d`.
- `global_rotation` uses `Basis::get_euler` rather than `get_euler_normalized`, so
  angles are not wrapped to `[-pi, pi]`; global transforms also work outside the
  tree where upstream returns identity (kept consistent with our `Node2D`).
- Not yet bound: visibility/`top_level`/`disable_scale`, gizmos, `World3D`, and the
  transform notification flags. They need the scene tree's world and the rendering
  server, and are tracked in `ROADMAP.md`.
- `register_node3d_class` is called from `init_node_classes`; the public
  `init_node3d_class` calls `init_node_classes` first. They cannot call each other
  through `OnceLock` or the registration deadlocks.

### Thread-safe class registration
- `init_node_classes`, `init_astar_classes` and `init_random_classes` now run their
  registration body exactly once through `OnceLock`. The previous
  `if class_exists("Node") { return; }` guard was a time-of-check/time-of-use race: a
  second thread could see the root class and return before `Node2D` was registered,
  so `instantiate("Node2D")` intermittently failed.
- `SceneTree` is a process-wide singleton (as upstream), so the scene-tree tests now
  take the shared test lock; otherwise two tests could replace the current tree under
  each other.

### `Node2D` transforms
- Local transform stores `position`/`rotation`/`scale`/`skew` in one `Transform2D`
  (as upstream), with `get_/set_` accessors plus `transform`.
- Global transform composes every `Node2D` ancestor (`parent_global * local`), which
  matches `CanvasItem::get_global_transform()` while the hierarchy is `Node2D`-only.
  Composition stops at a non-`Node2D` parent (Controls and `CanvasLayer` are not
  implemented yet), so nested-under-Control transforms are tracked in `ROADMAP.md`.
- Implemented with upstream formulas: `global_position`, `global_rotation`,
  `global_rotation_degrees`, `global_scale`, `global_skew`, `global_transform`,
  `global_translate`, `apply_scale`, `move_local_x/y(delta, scaled=false)`,
  `to_local`, `to_global`, `get_angle_to`, `look_at`.
- No canvas-item transform notifications or dirty propagation yet; those arrive with
  `RenderingServer`/`CanvasItem` in `bodot-servers`.

### Node tree queries
- `get_children(include_internal=false)`, `is_ancestor_of(node)` and
  `add_sibling(sibling, force_readable_name=false)` are implemented. Internal children
  are not tracked yet, so `include_internal` is accepted and has no effect.
- `Node.reparent()` is not implemented yet: preserving the global transform needs the
  full `Node2D`/`Node3D` transform stack, which is still to come. Tracked in `ROADMAP.md`.

### `bodot` CLI (`main/`)
- `--path`, `--headless`, `--quit-after`, `--check-only`, `--version`, `--help` and a
  positional scene path are implemented; unknown options fail like upstream.
- The main loop ticks at a fixed 1/60 s step until `SceneTree::quit` or
  `--quit-after`. `--editor`, `--script`, `--export-*` and `--doctool` are rejected as
  unknown for now and are tracked in `ROADMAP.md` (they need the editor and GDScript).
- `bodot --headless --path <project> --quit-after N` loads `project.godot`, resolves
  `application/run/main_scene`, instantiates the scene and exits with
  `SceneTree::exit_code`.

### `RandomNumberGenerator` (PCG32)
- `RandomPcg` mirrors `core/math/random_pcg.h` exactly: PCG32 state advance, the
  `pcg32_boundedrand_r` rejection sampler, `randd`/`randf` via `ldexp` + `clz`
  (`randf` uses the single-precision path because `real_t` is `float` in the default
  build), Box–Muller `randfn`, and `rand_weighted`'s error cases.
- `seed()` re-derives the stream from the raw `initseq` every time, so reseeding does not
  shift the increment (the C++ `pcg32_srandom_r` behaviour).
- `RandomNumberGenerator` is `RefCounted` with `seed`/`state` properties and
  `randi`, `randf`, `randfn(mean=0, deviation=1)`, `randf_range`, `randi_range`,
  `randomize`, `rand_weighted`.
- Sequence and float values are pinned by tests against an independent PCG32
  implementation (seed 42).

### `AStar2D` / `AStar3D`
- One solver (`math::a_star::AStar<P>`) backs both classes; positions are `Vector2`
  and `Vector3` and the default costs are `distance_to` / `distance_to` squared only
  for closest-point queries, as upstream.
- Ported exactly: the open list ordering (`f` ascending, ties prefer larger `g`),
  `open_pass`/`closed_pass` generation counters, `abs_f`/`abs_g` tracking for partial
  paths, weight scales, disabled points, one-way segments with the
  `unlinked_neighbors` bookkeeping, id reuse through `last_free_id`, closest point
  (lowest id wins ties) and closest point on a segment.
- `get_id_path` returns `PackedInt64Array`; `get_point_path` returns
  `PackedVector2Array` / `PackedVector3Array` like the bindings.
- Deviation: `_filter_neighbor`, `_estimate_cost` and `_compute_cost` are GDExtension
  virtuals. Without scripting there is nothing to call, so the flag is stored and
  reported but no filtering happens. `get_point_capacity` reports
  `max(reserve_space, map capacity)` instead of the C++ `AHashMap` bucket count.
- Classes are registered from `bodot-core` (upstream keeps `AStar2D` in `scene/2d`).

## `bodot-modules`

### GDScript 2.0 front end (`modules/gdscript`)
- Ported from `gdscript_tokenizer.cpp` and `gdscript_parser.cpp`: all 100 token types, the
  Pratt precedence table, tab-based indentation with `\` continuation, `#` comments,
  `\u`/`\U` escapes with UTF-16 surrogate pairing, raw (`r"..."`), `&"..."` (StringName)
  and `^"..."` (NodePath) literals, triple-quoted strings, hex/binary/decimal/exponent
  numbers with `_` separators, `$`/`%` node paths, annotations with targets and arguments,
  properties (`set`/`get` blocks and `set = name, get = name`), signals, enums, lambdas,
  `match` patterns (literal, bind, wildcard, rest, array, dictionary) with `when` guards,
  `await`, `preload`, typed collections, and `as`/`is`/`in`/ternary expressions.
- `is_statement_end()` follows upstream: it is true when `lambda_ended`, `in_lambda`, or the
  current token is `NEWLINE`/`SEMICOLON`/`EOF`. This is what lets a single-line lambda
  (`var f = func(): return 1`) end the enclosing statement with no token.
- Deviations:
  - Identifier classification uses `char::is_alphabetic`/`char::is_alphanumeric` rather
    than the full UAX #31 tables behind `is_unicode_identifier_start/continue`.
    Confusable-identifier diagnostics need the TextServer and are not emitted.
  - `TOOLS_ENABLED` behaviour is absent: doc comments, completion context and
    `@warning_ignore_start` bookkeeping are tokenized/parsed but not resolved.
  - There is no analyzer, compiler or VM yet, so the AST is not type-checked, constant
    expressions are not folded, and annotation arguments are only syntax-checked.
  - Error recovery is simpler than upstream's `synchronize()`; messages are untranslated
    and parser warnings (as opposed to errors) are not produced.
  - Integer literals saturate at `i64::MAX`/`i64::MIN`, matching `String::to_int`,
    `hex_to_int` and `bin_to_int`.
  - `\U` reads six hex digits, as upstream does (not the eight digits some languages use).
- `bodot --parse-script <file>` runs the front end without a project and returns exit
  code 1 when there are syntax errors, so CI can gate scripts.

### GDScript analyzer (`analyzer.rs`, pass 1)
- Ported behaviour: class, function and block scopes; identifier resolution through
  locals, class members, the script's own `class_name`, unqualified enum values,
  global singletons and native class names; type inference for literals, unary and
  binary operators, ternaries, containers, subscripts, casts, `is` tests, `$`/`%`
  node paths, `preload`, lambdas, script functions and `ClassDB` methods/properties.
- Diagnostics: unknown identifiers, use before declaration, duplicate locals,
  assignment to constants, declared-type mismatches for known expressions,
  return-type mismatches, returning a value from a `void` function, and argument
  counts for script functions and native methods.
- Deviations:
  - Inferred types are kept in a side table keyed by expression-node address; the AST
    is immutable, while upstream stores `datatype` on every `ExpressionNode`.
  - Expression nodes have no source positions yet, so semantic diagnostics report the
    line of the enclosing declaration/statement rather than the exact expression.
  - Unknown type annotations become `Object("<name>")` instead of
    "Could not find type ...": resolving `class_name` scripts from other files needs a
    global class cache that does not exist yet.
  - Object assignability is optimistic whenever `ClassDB` has no metadata for either
    class, so unimplemented native subclasses and script classes never produce false
    positives.
  - An unqualified call that resolves to nothing is assumed to be an inherited native
    method (`create_tween()`, `queue_free()`, ...) and is not reported.
  - Builtin functions and singletons come from a hand-written table covering the
    common surface; unknown globals are accepted as `Variant` rather than reported.
  - No generic-type solving, no warnings, no `await` coroutine typing, and no
    `@warning_ignore` handling.
  - `native_classes.rs` is generated from `parity_manifest.json`
    (`tools/gen_native_class_list.py`) so native class names resolve before their
    `ClassDB` entry exists.
- `bodot --check-script <file>` parses, analyzes and exits 1 on semantic errors;
  warnings are printed but do not affect the exit code.
- Warnings (pass 2a): unused local variables, local constants and parameters (names
  prefixed with `_` are exempt), locals shadowing an outer local or a class member, and
  standalone expressions without side effects.
- Constants: subsets of the builtin math tables (`Vector2/2i/3/3i/4/4i`, `Color`, `Basis`,
  `Quaternion`, `Transform2D/3D`, `Plane`, `Projection`) and integer families matched by
  prefix (`TYPE_*`, `KEY_*`, `MOUSE_BUTTON_*`, `PROPERTY_USAGE_*`, `METHOD_FLAG_*`, `OP_*`,
  `SIDE_*`, `CORNER_*`, alignment enums).
- `ClassCache::scan` walks a project for `*.gd` files and records their `class_name`
  (hidden directories are skipped), so `bodot --path <project> --check-script` resolves
  script classes; without a project the same name is reported as unknown.
- Deviations for pass 2a:
  - The warning set is partial: no `UNSAFE_*`, narrowing, unused-signal or
    unreachable-code warnings.
  - Constant tables are subsets; unknown members stay `Variant` rather than erroring.
  - Prefix matching accepts any `TYPE_*`/`KEY_*`/... name without checking membership.
  - The cache carries names only, not members or inheritance: `Player.new()` types as
    `Player`, but `player.health` stays `Variant` until cross-script analysis exists.

### GDScript analyzer pass 2b
- `await` typing follows `reduce_await`: awaiting a call yields the call's return type,
  awaiting a signal yields `Variant`, and any other expression keeps its own type. The
  parser now marks functions and lambdas that contain `await` as coroutines (innermost
  function wins, as upstream does with `current_function`).
- `REDUNDANT_AWAIT` when the awaited value is neither a coroutine, a signal nor `Variant`;
  `MISSING_AWAIT` when a coroutine call is not awaited.
- `INTEGER_DIVISION` for `/` whose left operand is `int`/`Vector2i`/`Vector3i`/`Vector4i`
  and whose right operand is `int` or the same type.
- `NARROWING_CONVERSION` when a `float` flows into an `int` declaration, plain assignment,
  return value, or script/native call argument. `float` -> `int` is accepted as an implicit
  conversion instead of an assignment error.
- `UNUSED_SIGNAL` for signals never referenced: identifier use (including `sig.emit()`),
  `emit_signal("sig")`, and `connect`/`disconnect`/`is_connected` with a literal name.
- Polymorphic builtin return types: `abs`/`sign`/`snapped`/`wrap` return their first
  argument's type, `min`/`max`/`clamp`/`lerp` promote their arguments (same type, else
  `float` for numeric mixes), and the `*f`/`*i` variants return `float`/`int`.
- Deviations for pass 2b:
  - Coroutine-ness is not stored on values: `var c = work()` loses it, so a later `await c`
    is not recognised as a coroutine and `c` keeps the function's return type.
  - Awaited values of unknown type stay `Variant` (no `REDUNDANT_AWAIT`), matching the
    upstream "variant" exemption.
  - Warnings carry no warning code and cannot be disabled with `@warning_ignore`.
  - `UNUSED_SIGNAL` does not see reflective uses (`get("sig")`, `Callable` lookups).
  - Native-method argument narrowing only fires when `ClassDB` exposes the parameter type.

### GDScript analyzer pass 2c
- Typed container methods follow `get_generic_type_parameter`: `Array[T]` accessors
  (`front`, `back`, `pick_random`, `pop_*`, `max`, `min`, `get`) yield `T`, `duplicate`/
  `slice`/`filter` keep the element type, `map` yields an untyped array, and the
  `is_empty`/`has`/`size`/`find`/mutator families yield `bool`/`int`/`void`.
  `Dictionary[K, V].get` yields `V`, `keys()`/`values()` yield `Array[K]`/`Array[V]`,
  `find_key` yields `K`, and `duplicate` keeps both types. `String` and the packed arrays
  get their common methods (`split`, `join`, `substr`, `length`, `get`, ...).
- Property accessors declared with `get = name` / `set = name` are checked: missing
  accessor, wrong arity, missing return type, incompatible getter return/setter parameter,
  getter/setter disagreement on an untyped property, and float/int narrowing on either side.
- `UNREACHABLE_CODE` for statements after `return`/`break`/`continue`/`breakpoint` in the
  same suite, with the enclosing function name (lambdas use `<anonymous lambda>`).
- `UNUSED_PRIVATE_CLASS_VARIABLE` for `_`-prefixed class variables never read; reads are
  tracked through identifiers, `self.x`, and `Class.x` on the current class.
- `SHADOWED_GLOBAL_IDENTIFIER` for locals, parameters and constants named like a builtin
  function, native class, cached global class or builtin type.
- `EMPTY_FILE` when the script has no name, no `extends` and no members.
- Deviations for pass 2c:
  - The container method table is a subset; unlisted methods stay `Variant`.
  - Property checks cover named accessors only; inline `get:`/`set(value):` bodies are
    analyzed but their signatures are not cross-checked against the property.
  - `UNREACHABLE_CODE` only follows direct terminators in the same suite (no constant
    `if true:` folding).
  - `EMPTY_FILE` is an approximation: files with only comments or annotations count as
    empty, while upstream keys off the first token being EOF.
  - Member usage is syntactic, so reflective access (`get("_x")`) does not count as a read.

### GDScript analyzer pass 2d
- The builtin tables are generated from `doc/classes/@GlobalScope.xml` (114 utility
  functions with arity and return types, 529 constants, and the singleton members) by
  `tools/gen_builtin_tables.py`, replacing the hand-written subset. Constants are now
  matched exactly instead of by name prefix.
- Untyped parameters and uninitialized untyped locals are `Variant`, as upstream; the
  language-level constructors (`int`, `float`, `bool`, `String`, `StringName`, `NodePath`)
  and `range` stay hand-written because they are not part of `@GlobalScope.xml`.
- `UNSAFE_PROPERTY_ACCESS`, `UNSAFE_METHOD_ACCESS`, `UNSAFE_CAST` and
  `UNSAFE_CALL_ARGUMENT` fire when a `Variant` value is used for a typed operation.
- `INT_AS_ENUM_WITHOUT_CAST` for integer literals flowing into enum-typed declarations,
  assignments, returns and call arguments; `int` -> enum is accepted as an implicit
  conversion (previously an error).
- `ASSERT_ALWAYS_TRUE`/`ASSERT_ALWAYS_FALSE` for literal conditions, and
  `ENUM_VARIABLE_WITHOUT_DEFAULT` for enum-typed variables without an initializer.
- Enum type annotations now resolve to `Enum(name)` inside the class (previously they were
  treated as an unrelated object type).
- Deviations for pass 2d:
  - `UNSAFE_*` warnings are limited to `Variant` sources; unresolved members on class
    types stay silent because the `ClassDB` metadata is partial.
  - Integer-to-enum detection is literal-based, so `1 + 1` or a helper returning `int`
    does not warn.
  - Generated arities use the documented parameter lists: variadic functions accept
    `min = listed params`, and optional defaults (not in the XML) are not encoded, so
    some functions require more arguments than upstream.
  - `INT_AS_ENUM_WITHOUT_MATCH`, `RETURN_VALUE_DISCARDED`, `STATIC_CALLED_ON_INSTANCE`,
    `UNSAFE_VOID_RETURN` and `MISSING_TOOL` are not implemented yet.

## `bodot-servers`

### `PhysicsServer2D` narrow phase
- Upstream: `servers/physics_2d` uses SAT with reference-face clipping for convex pairs,
  dedicated circle/capsule manifolds and one-sided concave segments.
- Bodot: circles and capsules reduce to a point or segment *core* plus a radius and use a
  closest-feature contact (one point); polygon pairs use SAT plus reference-face clipping
  (up to two points); concave shapes are one-sided segment soup; world boundaries are
  half-planes.
- Consequence: a capsule lying flat on a polygon reports one contact at the closest
  feature, where upstream reports two (one per cap). It rests and slides correctly but
  tips slightly sooner under torque.
- Removable: add a segment-vs-face manifold that emits both endpoints when the core
  segment is parallel to the reference face.

### `PhysicsServer2D` solver
- Upstream: 16 solver iterations, Baumgarte bias from `contact_max_allowed_penetration`,
  restitution below a 1 px/s threshold ignored, friction `sqrt(mu_a * mu_b)`.
- Bodot: same defaults and formulas; sequential impulses with accumulated normal and
  tangent impulses; bias factor `0.2 / dt` capped at 10 px/s; bodies sleep using the space
  thresholds and wake when an awake body moving faster than 0.1 px/s touches them.
- `GRAVITY_IS_POINT` and `GRAVITY_POINT_UNIT_DISTANCE` are stored but gravity is always
  uniform; point gravity needs a per-body gravity evaluation at the body origin.

### `PhysicsServer2D` areas
- Gravity override modes (`DISABLED`, `COMBINE`, `COMBINE_REPLACE`, `REPLACE`,
  `REPLACE_COMBINE`) are implemented with priority ordering; linear/angular damp override
  modes are applied the same way.
- `area_set_monitor_callback` calls the callback with
  `(status, area_object_id, area_shape_index, body_shape_index, body_rid)`; upstream passes
  `(status, area_rid, area_object_id, area_shape_index, local_shape_index)`. The body RID is
  more useful in Bodot because `Area2D` signals are not wired yet.

### `PhysicsServer2D` joints
- Upstream solves pin/groove joints as 2D constraints with softness, limits and motors.
- Bodot solves pin (two-axis point constraint) and groove (one-axis line constraint) as
  velocity constraints with Baumgarte bias and `JOINT_PARAM_MAX_FORCE` clamping, and
  damped springs as explicit spring forces at the anchors. Pin limits, motors, softness
  and angular limits are stored (`pin_joint_*`) but not applied.
- Joints are solved after contacts in the same step; `joint_disable_collisions_between_bodies`
  filters the pair in the broad phase.

### `PhysicsServer2D` motion tests and CCD
- `body_test_motion` and `cast_motion` sweep by sampling 24 positions along the motion and
  bisecting to the first overlap, rather than upstream's conservative advancement. The
  reported safe/unsafe fractions are therefore accurate to 1/24 of the motion and refined
  by 16 bisection steps.
- CCD (`BODY_CCD_MODE_CAST_RAY`/`CAST_SHAPE`) is applied by sweeping the body's shapes
  over the step's motion and clamping the transform to the contact fraction, cancelling
  the normal velocity. `CAST_RAY` and `CAST_SHAPE` behave the same.
- `body_set_force_integration_callback` replaces the default force integration for that
  body and is called with a `PhysicsDirectBodyState2D`; `body_set_state_sync_callback` is
  called after the body is written back.
- `body_set_shape_as_one_way_collision` only generates contacts on the shape's local up
  side, approximated from the manifold normal.
- `SegmentShape2D` collides one-sided (like a concave segment); upstream collides both
  sides.

## Not yet implemented (tracked, not silently dropped)

- Compressed/encrypted `FileAccess`, ZIP mounting, `HTTPClient`, `StreamPeer*`,
  `PacketPeer*`, `Translation`, `HashingContext`, `Crypto` bindings.
- Binary scenes (`.scn`) and the `_bundled` `PackedScene` payload.
- UID cache integration for saved resources (UIDs currently written as invalid).
- `bodot-drivers`, `bodot-platform`, `bodot-editor` and `bodot-main` beyond their crate
  scaffolds (no rendering, display server, editor or export pipeline yet).

## GDScript compiler and VM

- `bytecode.rs` defines a stack-machine instruction set (`Op`), `CompiledFunction` and
  `CompiledScript`. The upstream VM is register-based; the encoding is ours, the
  observable behaviour is what the tests pin down.
- `compiler.rs` lowers the analyzed AST: locals and parameters get slots (no reuse across
  blocks yet), `for` allocates hidden iterator slots, `if`/`while`/`for` and
  `break`/`continue` become jumps with back-patching, `and`/`or` short-circuit through
  keep-jumps, assignments leave their value on the stack, and member initializers compile
  to a synthetic `@init` function. Class constants, enum values and literal expressions
  are folded at compile time (`const_fold`, using `Variant::evaluate`).
- Constant pooling compares the `Variant` type as well as the value: Godot's `==`
  promotes `int`/`float`, so without that `7` and `7.0` shared one pool slot.
- `vm.rs` executes with `Variant` values; script instances live in a VM-owned heap and are
  referenced as `Variant::Object(id)`. Arithmetic and comparisons go through
  `bodot_core::variant::evaluate`, so promotion, integer division and string/array `+`
  match the core rules. Iteration accepts arrays, strings, dictionaries (keys) and packed
  arrays.
- Builtins implemented: the `print` family, `str`/`len`/`range`/`int`/`float`/`bool`/
  `String`, the numeric set (`abs`..`db_to_linear`), `typeof`/`type_string`, `char`/`ord`,
  `is_instance_valid`, and the `Vector2`/`Vector2i`/`Vector3`/`Vector3i`/`Vector4`/
  `Vector4i`/`Color`/`Rect2` constructors. Methods: `String` (length, case, strip, find,
  replace, substr, repeat, split, to_int/to_float, predicates), `Array` (size, has, push/pop,
  front/back, clear, erase, find, duplicate, slice, reverse), `Dictionary` (size, has, get,
  keys, values, erase, clear, duplicate), `PackedStringArray` (size, has, join) and the
  vector length/normalize/dot/distance/cross set.
- `bodot --run-script <file>` parses, analyzes, compiles, instantiates, calls `_init` and
  then `_ready`.
- Deviations:
  - No `match` statements, lambdas/`Callable` values, `super` calls, `await` suspension,
    signals, `preload` (evaluates to `null`), `$`/`%` node paths (`null`) or scene tree.
  - The builtin function/method surface is a subset; unknown ones raise
    "not implemented in the VM yet" instead of a Godot error.
  - Error messages and stack traces are simplified (function name only), and the call
    depth is capped at 256.
  - Type casts (`as`) are identity operations and `is` only checks builtin Variant types.

## GDScript VM language features

- `match` compiles to a subject slot plus per-pattern tests with back-patched failure
  jumps: literals and expressions compare with `==`, `var name` binds a local (visible in
  the guard and body), `_` and `...` always match, array patterns check the element count
  before binding each position, and dictionary patterns check `key in value` before
  binding each entry. Multiple patterns per branch share one body.
- Lambdas compile to anonymous functions (`lambda@N`) appended to the script's function
  table and evaluate to `Callable::Object { object: self, method: "lambda@N" }`, so the
  VM dispatches them exactly like methods. Method references (`greet`, `self.greet`) and
  signal values are produced the same way.
- `Callable.call()` and `Array.map/filter/reduce/any/all` invoke callables through
  `Vm::call_callable`.
- `signal` declarations are recorded in `CompiledScript::signals`; reading one yields a
  `Signal` handle. `connect`/`disconnect`/`is_connected`/`emit` on the handle and
  `Object.emit_signal()`/`connect()`/`disconnect()`/`is_connected()` are handled by the
  VM, which invokes the connected callables itself.
- Object ids come from a process-wide counter so the shared signal table cannot mix
  connections between VMs (tests run in parallel).
- Deviations:
  - Lambdas capture `self` (members work) but not the enclosing function's locals.
  - `match` array patterns require an exact element count (`Rest` is a wildcard, not a
    slice binding) and dictionary patterns only check literal keys.
  - Signal connections have no `CONNECT_ONE_SHOT`/`CONNECT_DEFERRED` flags, no
    `Callable.bind()`/`unbind()`, and no `Object.free()`-style cleanup.
  - `Callable` equality follows the core `same_callable` rules (custom callables compare
    by pointer, object callables by object and method).

## GDScript script inheritance

- `CompiledScript` keeps `extends` (a class name) and `extends_path` (`extends
  "res://..."`). The VM resolves either through `Vm::resolve_script`: `res://` paths use
  the project root (`Vm::set_project_root`, wired to `--path`), bare names are looked up
  in the registered class map and then in a one-shot `class_name` scan of the project.
  Native base names (`extends Node`) stop the chain without loading a file.
- `Instance` stores the full chain (most derived first). Members merge base-first, so a
  child default overrides its parent; each script's `@init` runs base-first; `_init` is
  taken from the most derived script.
- `Vm::exec` carries the script index. Calls resolve from the most derived script, so
  overrides apply to every caller; `super.name()`/bare `super()` compile to
  `Op::CallSuper`, which searches from the caller's parent. Lambdas are named
  `lambda@<script id>#N` so chains cannot collide.
- The compiler treats unknown identifiers as inherited members when the script extends
  anything (they become member lookups instead of compile errors), and the analyzer does
  the same when it cannot see the parent script.
- Deviations:
  - `_init` is not automatically chained into parent scripts; call `super._init()`
    explicitly (and pass matching arguments).
  - Parent scripts are compiled without the analyzer, so their warnings are not reported.
  - Only one base script per chain is supported (no `class_name` re-export/multiple
    inheritance, which GDScript does not have either).

## GDScript on real nodes

- `Vm::attach_script(node, script)` builds the script's chain, stores the instance
  keyed by a VM id, remembers `native id -> VM id`, runs `@init`/`_init`, and gives the
  instance the node handle. `Vm::instantiate_on_node(script, name)` walks the chain to
  find the native base class (`extends Node`), creates that node, and attaches.
- Node-backed instances answer member lookups in this order: script members, script
  signals, script functions, then native properties (`name`, `position`, ...) and native
  methods (`get_node`, `add_child`, ...). Assignment writes script members when they
  exist and native properties otherwise. Bare calls (`get_node("X")`) fall through
  script -> signal API -> native method -> builtin.
- Native object ids and script object ids live in separate ranges: script ids start at
  `1 << 40`, so `Variant::Object(id)` can hold either and `ObjectDb` lookups never
  collide. `get_member`/`call_method`/`set_member` accept either kind.
- `--run-script` now instantiates scripts on a real node when their chain has a native
  base, so `name` and other node properties work.
- Deviations:
  - Signals emitted from a script on a node are dispatched by the VM; native emitters
    (`Object::emit_signal`) do not reach VM callables, and native listeners registered
    with `Object::connect` do not receive script emissions.
  - There is no `GDScript` resource or `Object.set_script` yet, and no SceneTree loop
    calling `_process` automatically; callers drive `Vm::process`/`physics_process`.
  - Node-backed instances do not free the node (`queue_free`/`free` is native-only).

## Coroutines (`await`)

- The compiler emits `Op::Await` after the awaited expression. The VM pops the value:
  - a `Signal` suspends the frame (`Awaited::Signal { object, signal }`),
  - a pending coroutine suspends the frame and becomes that coroutine's waiter,
  - anything else is pushed back and execution continues (Godot warns; we accept).
- Suspension saves `Frame { self_id, script_index, function, ip, locals, stack }` under a
  coroutine id (`1 << 48` and up). `Vm::resume(id, value)` pushes `value` where the await
  expression belongs, runs the frame, and when the frame returns, resumes its waiter
  with the return value - so `await inner()` yields `inner`'s result.
- `emit_signal` (native nodes and scripts) and `Signal.emit()` resume every coroutine
  awaiting that signal, with the single argument, an array for several, or `Nil`.
- A call that suspends returns the pending coroutine as `Variant::Object(id)` (Godot's
  function state); `Vm::is_pending` reports it and `Vm::suspended_count` counts frames.
- Deviations: coroutines are resumed synchronously inside the emitting call (as in
  Godot), there is no `await get_tree().create_timer()`-style builtin yet, and a
  coroutine whose signal never fires stays suspended (the process can still exit).

## Script resources and the driven loop

- `Script` (extends `Resource`) and `GDScript` (extends `Script`) are registered:
  `get_source_code`/`set_source_code`/`has_source_code`, `can_instantiate` (source
  parses), `reload(keep_state=false)` (0 when the source still parses) and
  `get_instance_base_type` (the `extends` target, `RefCounted` otherwise). `GDScript`
  also has `source_code` and `path` properties.
- `ResourceLoader` gained a `.gd` handler, so `res://x.gd` loads as a `GDScript`
  resource (resolved through `FileAccess`, cached like every other resource).
- `Object` now registers the `script` property (`Object.set_script`/`get_script`), which
  makes `script = ExtResource("1_main")` in a `.tscn` attach the resource to the node.
- `Vm::attach_script_object` compiles the node's `GDScript` (once per path),
  `Vm::attach_tree_scripts` walks a subtree, `Vm::ready_all` dispatches `_ready` once per
  instance children-first, and `Vm::process_all`/`physics_process_all` call the per-frame
  callbacks on every attached script that defines them.
- `bodot <project> --quit-after N` attaches scripts from the loaded scene and ticks
  `_process`/`_physics_process` before each scene tick; `--run-script` does the same for
  the single script. A `_ready` that awaits a signal resumes when `_process` emits it.
- `Node.set_process(false)`/`set_physics_process(false)` are honoured: the flags live on
  `NodeData` and `Vm::process_all`/`physics_process_all` skip gated instances while
  `is_processing`/`is_physics_processing`/`can_process` report the same state.
- `application/run/main_loop_type` accepts a `.gd` path or a `class_name`; the script is
  attached to the `SceneTree` and `Vm::main_loop_process` returns its `_process` result
  (`true` ends the loop) or `None` when the tree has no script.
- `@GlobalScope` lives in `gdscript::builtin_functions`: the math/random/hash helpers plus
  the `Packed*Array` constructors, with `Vm::call_builtin_method` handling the matching
  instance methods.
- Process modes are resolved per node: `PROCESS_MODE_INHERIT` walks the ancestors (the root
  inherits `PAUSABLE`), `PAUSABLE`/`WHEN_PAUSED` follow `SceneTree.paused` and `ALWAYS`
  ignores it. `SceneTree::tick` and the VM's `_process`/`_physics_process` both go through
  `scene_tree::can_process_with`, so pausing the tree or disabling a parent stops the
  scripted callbacks too, and `Node.can_process()` reports the same answer.
- A node that leaves the tree stops processing (`NodeData.tree_entered`); nodes that never
  entered one (the `--run-script` harness) keep ticking, as the harness has no tree.
- Deviation: `process_mode` changes are not propagated to children eagerly (upstream caches
  the effective mode); we resolve it lazily on every check instead.

## 2D physics nodes, shapes and the scene-tree step (2026-12-19)

- `PhysicsServer2D` is now driven by the scene tree: `SceneTree::tick` creates the default
  2D space on first use (`scene_tree::default_2d_space`), flushes pending shape rebuilds and
  steps the space before the notification pass, so a body moved by the solver has already
  updated its `Node2D` transform when `_physics_process` runs.
- **RID uniqueness fix**: `RidAllocator` now reserves a distinct slot range per owner
  (`base = owner_counter * 2^20`), so a space RID, a body RID, an area RID and a shape RID
  never compare equal. Before this, `bodies.with_mut(space_rid)` could hit a real body and
  silently drop an area's shapes.
- Node classes (all `Node2D`-derived, `bodot-scene/src/physics_2d_nodes.rs`):
  - `CollisionObject2D` (abstract): `collision_layer`, `collision_mask`,
    `collision_priority`; owns the body/area RID, created on `NOTIFICATION_ENTER_TREE`
    and freed (with its shapes and space entry) on `NOTIFICATION_EXIT_TREE`.
  - `PhysicsBody2D` (abstract).
  - `StaticBody2D`: `constant_linear_velocity`, `constant_angular_velocity`; pushes its
    global transform into the server every physics tick.
  - `RigidBody2D`: `mass`, `gravity_scale`, `linear_velocity`, `angular_velocity`,
    `linear_damp`, `angular_damp`, `freeze`, `freeze_mode`, `can_sleep`, `sleeping`,
    `lock_rotation`, `contact_monitor`, `max_contacts_reported`, `continuous_cd`,
    `get_contact_count()`; pulls the solved transform and velocities back each tick.
    `lock_rotation` is a new `Body` field the solver honours (zero inertia and angular
    velocity).
  - `CharacterBody2D`: `velocity`, `up_direction`, `move_and_slide(delta = 1/60)`,
    `move_and_collide(motion)`, `is_on_floor`/`is_on_wall`/`is_on_ceiling`,
    `get_slide_collision_count`/`get_slide_collision`. `move_and_slide` sweeps up to four
    times, slides the remainder along each normal and classifies hits against
    `up_direction`; the flags survive a call made with zero velocity.
  - `Area2D`: gravity override/point/center/direction/magnitude, linear and angular damp,
    `monitoring`, `monitorable`, plus `body_entered`/`body_exited`/`area_entered`/
    `area_exited` and the `*_shape_*` signals. The server's monitor callbacks are wired to
    the hidden `_area_monitor`/`_area_monitor_area` methods, which translate the overlap
    status into the public signals.
  - `CollisionShape2D`: `shape`, `disabled`, `one_way_collision`,
    `one_way_collision_margin`.
  - `CollisionPolygon2D`: `polygon`, `build_mode` (convex `SOLIDS`, concave segment loop
    otherwise).
- Shape resources (`bodot-scene/src/shape_2d.rs`): `Shape2D` (abstract) with
  `custom_solver_bias` and `get_rect()`, plus `RectangleShape2D`, `CircleShape2D`,
  `CapsuleShape2D`, `SegmentShape2D`, `WorldBoundaryShape2D`, `ConvexPolygonShape2D` and
  `ConcavePolygonShape2D`, each mapping onto `physics_2d::shape::ShapeData`.
- Shape ownership: a parent rebuilds its whole shape list from its
  `CollisionShape2D`/`CollisionPolygon2D` children. Children only mark the parent dirty
  (`DIRTY_SHAPES` set); the rebuild runs in `flush_dirty_shapes` before the step. This
  avoids locking a parent from a child notification, which deadlocks when the parent is
  already locked by `attach_child`.
- Entering the tree cannot read the parent's transform (it is locked by the caller), so a
  body starts with its local transform and `placed` is cleared; the first physics tick
  moves it to the global transform before the solver sees it.
- Deviations: `move_and_collide` returns a `Dictionary` (`position`, `normal`,
  `collider_id`, `travel`, `remainder`) instead of a `KinematicCollision2D` object;
  `body_shape_entered`/`body_shape_exited` are registered but not emitted yet; `freeze_mode`
  is stored but `STATIC` freezing is the only implemented mode; contact monitoring exposes
  a count only (no `PhysicsServer2D` contact callbacks yet).

## `PhysicsServer3D` core (2026-12-19)

- `crates/bodot-servers/src/physics_3d/` mirrors the 2D layout: `mod.rs` holds the
  singleton (`spaces`/`bodies`/`areas`/`shapes` `RidAllocator`s, `step_lock`, `active`)
  and `shape.rs` holds `ShapeData3D`.
- Registered as `PhysicsServer3D` with 54 methods: space create/free/active/params
  (gravity vector and magnitude, `get_gravity`), area create/free/space/transform/
  shape add+clear/params/instance id/monitor callback, body create/free/mode/space/
  transform/state/params/shapes (add, set, set transform, clear, count)/collision
  layer+mask/instance id/constant force, shape create/free/set_data/get_data/
  get_type, `step`, `set_active`/`is_active`, `get_process_info`.
- `step` integrates rigid bodies: space gravity (or an area override picked by
  `PRIORITY` and point containment, with `GRAVITY_OVERRIDE_MODE`), `GRAVITY_SCALE`,
  constant force, linear/angular damping, rotation from the angular velocity basis,
  then sleep after 0.5 s below the thresholds. Static and kinematic bodies are not
  integrated; sleeping bodies are skipped.
- `ShapeData3D` covers `WorldBoundary`, `SeparationRay`, `Sphere`, `Box`, `Capsule`,
  `Cylinder`, `ConvexPolygon`, `ConcavePolygon` and `Heightmap`, round-trips through
  `shape_set_data`/`shape_get_data` as a `Dictionary` (`type` + parameters, matching
  the keys upstream uses) and answers `contains_point` for area tests.
- **Not implemented yet** (next slices): the 3D narrow phase and solver (so bodies do
  not collide), `body_test_motion`/`intersect_ray`/`intersect_shape` queries, joints,
  `PhysicsDirectSpaceState3D`/`PhysicsDirectBodyState3D` objects, soft bodies, and the
  3D node classes (`CollisionShape3D`, `StaticBody3D`, `RigidBody3D`,
  `CharacterBody3D`, `Area3D`). `ConvexPolygon::contains_point` is an AABB stand-in.

## `PhysicsServer3D`: narrow phase, queries, direct states (2026-12-19)

- `physics_3d/collide.rs`: contact generation (sphere/sphere and sphere/box exact,
  box/box and every other pair via the world-space AABB overlap), world-space AABBs
  for shape instances and bodies, exact rays against spheres and OBB boxes with an
  AABB fallback, swept-AABB motion (`sweep`) and point containment for areas.
- `step` now: integrates velocities, moves bodies, gathers contacts for every pair
  whose layer/mask agree (skipping two sleeping bodies), resolves them with 8
  sequential-impulse iterations (restitution from `BOUNCE`, Coulomb friction from
  `FRICTION`, positional correction at 80%), then sleeps settled bodies.
  `Space3D.last_contacts` feeds `get_process_info(COLLISION_PAIRS)`.
- Queries on the server: `intersect_ray(space, from, to, exclude, mask, ...)`,
  `intersect_point(space, position, max_results, exclude, mask, ...)` and
  `intersect_shape(space, shape, transform, motion, max_results, exclude, mask, ...)`.
  They return Dictionaries with `position`/`normal`/`collider_id`/`rid`/`shape`
  (upstream returns a `PhysicsRayQueryParameters3D`-shaped dictionary through the
  direct state; the keys match).
- `physics_3d/direct.rs`: `PhysicsDirectSpaceState3D` (`is_valid`, `intersect_ray`,
  `intersect_point`, `intersect_shape`, `get_gravity`) and `PhysicsDirectBodyState3D`
  (`get/set_transform`, `get/set_linear_velocity`, `get/set_angular_velocity`,
  `get_inverse_mass`, `get_total_gravity`, `get_step`, `get_space_state`), created by
  `space_get_direct_state`/`body_get_direct_state`.
- Deviations: `body_test_motion`/`PhysicsTestMotionParameters3D` and
  `PhysicsTestMotionResult3D` are not registered yet (the sweep primitive they need
  exists); `get_rest_info`, `cast_motion`, `collide_shape` and `intersect_shape`'s
  actual shape-vs-shape test (AABB only) are still to come; joints, soft bodies and
  the 3D node classes remain open.

## 3D physics nodes and `Shape3D` resources (2026-12-19)

- `crates/bodot-scene/src/shape_3d.rs`: `Shape3D` plus `SphereShape3D`,
  `BoxShape3D`, `CapsuleShape3D`, `CylinderShape3D`, `ConvexPolygonShape3D`,
  `ConcavePolygonShape3D`, `WorldBoundaryShape3D`, `SeparationRayShape3D`. Each
  resource owns a server shape RID and pushes its `ShapeData3D` on every change.
- `crates/bodot-scene/src/physics_3d_nodes.rs`: `CollisionObject3D` (layer/mask/
  priority/`get_rid`), `PhysicsBody3D`, `StaticBody3D`, `RigidBody3D`
  (linear/angular velocity, freeze, sleeping, lock_rotation), `CharacterBody3D`
  (`velocity`, `up_direction`, `move_and_slide`, `move_and_collide`,
  `is_on_floor/wall/ceiling`, `get_slide_collision*`) and `Area3D`
  (monitoring/monitorable/gravity/priority, four signals). `CollisionShape3D`
  carries the shape resource and rebuilds its parent's shape list when it enters
  or leaves the tree.
- `SceneTree::tick` now creates the default 3D space, flushes dirty 3D shapes and
  steps the space right after the 2D step.
- `crates/bodot-servers/src/physics_3d/api.rs`: direct (non-`Object`) server
  access. Nodes must not create `PhysicsServer3D` objects or lock other resources
  inside property setters/notifications — both take the class-database lock and
  deadlock against the object already being mutated. This was the cause of two
  hangs found while bringing the nodes up.
- Two more bugs found by the new tests: `CollisionObject3DState::default()` had
  layer/mask 0 (so nothing ever collided), and `CollisionShape3D` transforms were
  converted to body space twice (`body_inverse * child_local`), which teleported
  shapes.
- Deviations: `Area3D` signals are registered but not emitted (the 3D server has
  no area monitor callback yet); `RigidBody3D` exposes no mass/inertia/contact
  monitor properties yet; `CharacterBody3D` has no floor snapping or slopes.

## Area3D monitoring, `test_move` and motion parameters (2026-12-19)

- `PhysicsServer3D` now tracks area overlaps each step (`update_areas_3d`) and
  invokes `area_set_monitor_callback` / `area_set_area_monitor_callback` with
  `(status, area_id, area_shape, other_shape, other_rid)` for overlaps that
  appear and disappear, matching the 2D server.
- `Area3D` installs those callbacks on tree entry (and when `monitoring`
  changes) and emits `body_entered` / `body_exited` / `area_entered` /
  `area_exited`. Covered by `area_reports_body_entered`.
- `crates/bodot-scene/src/physics_3d_motion.rs`: `PhysicsTestMotionParameters3D`
  (`from`, `motion`, `margin`, `max_collisions`, `collision_mask`,
  `recover_as_collision`, `exclude_bodies`) and `PhysicsTestMotionResult3D`
  (`get_travel`, `get_remainder`, `get_collision_point`,
  `get_collision_normal`, `get_collider_rid`, `get_collider_id`,
  `get_collision_count`, `get_collision_safe_fraction`,
  `get_collision_unsafe_fraction`), plus `PhysicsBody3D.body_test_motion()` and
  `PhysicsBody3D.test_move()` (with Godot's default arguments).
- Deviations: the 3D sweep reports a single contact, so `max_collisions` and the
  per-collision index accessors beyond the first are not modelled, and
  `unsafe_fraction` is reported as `safe + 0.001` instead of a real second
  sweep. `collide_shape`, `cast_motion` and `body_set_state(TRANSFORM)` recovery
  are still missing.

## 3D joints (2026-12-19)

- `crates/bodot-servers/src/physics_3d/joints.rs`: `Joint3D` storage with the
  upstream parameter enums (`JointParameter`, `PinJointParam`,
  `HingeJointParam`/`Flag`, `SliderJointParam`), per-body local anchors
  recomputed by `rebind_anchors`, and a velocity-level point constraint
  (bias + relative velocity over the summed inverse masses) solved after the
  contact solver inside `step_space`.
- Server methods: `joint_create`, `joint_clear`, `joint_free`,
  `joint_set/get_param`, `joint_set/get_transform`, `joint_set/get_body_a|b`,
  `joint_disable_collisions_between_bodies`, `pin_joint_*`, `hinge_joint_*`,
  `slider_joint_*`, `cone_twist_joint_*`, `generic_6dof_joint_*`,
  `joint_rebind_anchors`.
- `crates/bodot-scene/src/joints_3d.rs`: `Joint3D` (abstract) with `node_a`,
  `node_b`, `exclude_nodes_from_collision` and `get_rid`, plus `PinJoint3D`,
  `HingeJoint3D`, `SliderJoint3D`, `ConeTwistJoint3D` and
  `Generic6DOFJoint3D` with `set_param`/`get_param` (and `set_flag`/`get_flag`
  on the pin). Binding is deferred to `SceneTree::tick` through
  `flush_joints()`: resolving `node_a`/`node_b` needs to lock parents, which
  would deadlock inside `NOTIFICATION_ENTER_TREE` because `attach_child` still
  holds the parent lock there.
- `pin_joint_holds_two_bodies_together` pins a rigid box to a static anchor and
  checks it stays within 30 cm after 20 steps (it stays within millimetres).
- Deviations: no angular inertia, so hinge/slider/cone-twist/6DOF rotational
  limits are stored but not solved; `PinJoint3D` limits and motors are stored
  only.

## `PhysicsServer3D` completion: shapes, dynamics, joints, soft bodies (2026-12-19)

- `PhysicsServer3D` now registers **177 of 177** upstream methods
  (`tools/sync_manifest_status.py` marks it `parity_verified`; the same run also
  promoted `PhysicsServer2D`, whose last two methods were hidden from the tool
  because they are registered through `method_with_defaults`).
- Shapes: one creation method per upstream `ShapeType`
  (`world_boundary`, `separation_ray`, `sphere`, `box`, `capsule`, `cylinder`,
  `convex_polygon`, `concave_polygon`, `heightmap`, `custom`), plus
  `shape_set_margin`/`shape_get_margin`. Margins are stored per shape rid in a
  side table (upstream keeps them on `Shape3D`), default `0.04`.
  `custom_shape_create` stores the opaque data variant; it takes part in no
  collision test, as upstream's custom shapes only act through the extension
  callback Bodot does not expose yet.
- Areas: `area_get_shape_count`, `area_get_shape`,
  `area_get_shape_transform`, `area_set_shape`, `area_set_shape_transform`,
  `area_remove_shape`, `area_set_shape_disabled`, collision layer/mask,
  `area_set_ray_pickable` and `area_get_object_instance_id`.
- Bodies: `body_get_shape`, `body_get_shape_transform`, `body_remove_shape`,
  `body_set_shape_disabled`, collision priority, `max_contacts_reported` (filled
  from the contact pairs of the last step), the CCD flag,
  `body_set_axis_lock`/`body_is_axis_locked`, `body_set_axis_velocity`,
  `body_set_omit_force_integration`, the force-integration and state-sync
  callbacks, `body_set_ray_pickable`, collision exceptions (applied in the broad
  phase), `body_reset_mass_properties`, the whole force/impulse/torque set
  (`apply_central_force`, `add_constant_central_force`, `apply_force`,
  `add_constant_force`, `apply_central_impulse`, `apply_impulse`, `apply_torque`,
  `apply_torque_impulse`, `add_constant_torque`, `set/get_constant_torque`) and
  `body_test_motion` (sweeps the body AABB through `PhysicsTestMotionParameters3D`
  and fills `PhysicsTestMotionResult3D`).
- Inertia: `Body3D::recompute_inertia` derives a diagonal inertia tensor from the
  attached shapes (sphere, box, capsule and cylinder closed forms, bounding-box
  approximation otherwise), split evenly by mass. Angular velocity now responds
  to torque and to off-centre impulses, and `constant_torque` is integrated each
  step. Upstream uses a full 3x3 tensor from `Shape3D::get_moment_of_inertia`; the
  diagonal form is exact for the symmetric primitives and approximate for convex
  hulls.
- Joints: `joint_make_pin|hinge|slider|cone_twist|generic_6dof` fill an existing
  `joint_create` rid (upstream semantics) from the two local anchors, `joint_get_type`,
  `joint_set/get_solver_priority`, `joint_is_disabled_collisions_between_bodies`,
  `pin_joint_set/get_local_a|b` and the generic-6DOF flags and target rotation.
- Soft bodies (`physics_3d/soft_body.rs`): `soft_body_create/free`, space binding,
  mesh upload from a `{vertices, indices}` dictionary (springs generated for every
  triangle edge), pinned points, point moves, bounds, state, central/point forces
  and impulses, collision exceptions, the scalar parameters (mass, precision,
  pressure/drag/damping coefficients, linear stiffness, shrinking factor) and the
  collision layer/mask. Points integrate with a semi-implicit scheme under
  gravity, spring and damping forces, and are pushed out of the axis-aligned
  bounds of the bodies in their space. Deviations: no surface-pressure term (the
  coefficient is stored only), no self-collision, no per-triangle rendering
  update (`soft_body_update_rendering_server` is a no-op because the scene layer
  reads the point cloud back), and the scene `SoftBody3D` node is not written yet.
- Tests: `typed_shape_creates_and_margins`, `body_impulses_and_torques_change_motion`,
  `body_axis_locks_and_omit_force_integration`, `collision_exceptions_skip_contacts`,
  `joints_are_made_and_reported`, `soft_body_falls_pins_and_impulses`,
  `soft_body_scalar_parameters_round_trip` (39 server tests total).
- `tools/sync_manifest_status.py` now understands the physics servers' method
  tables (`("name", vec![...])` and `method[_with_defaults]("name", ...)`) and
  their `#[cfg(test)] mod tests;` declarations, so both servers report their real
  coverage instead of 0.

## Mesh resources and the `SoftBody3D` node (2026-12-19)

- `crates/bodot-scene/src/mesh_3d.rs`: `Mesh`, `ArrayMesh` and `MeshInstance3D`.
  Surfaces are stored as the engine's surface-array dictionaries (`vertices`,
  `index`, `primitive`, `format`), so `surface_get_arrays` hands back exactly what
  `add_surface_from_arrays` received. `get_aabb`/`get_faces` are derived from the
  vertices, `create_trimesh_shape`/`create_convex_shape` build the matching
  `Shape3D` resource, and `create_trimesh_collision`/`create_convex_collision`
  add the `StaticBody3D` + `CollisionShape3D` pair upstream adds (named `col`).
  `MeshInstance3D` exposes `mesh`/`skeleton`/`skin`, surface override materials,
  blend-shape values and the bake helpers (the bake helpers return a copy of the
  mesh because Bodot does not skin or mix blend shapes yet).
- Deviations: `Mesh`'s `_surface_*`/`_get_*` virtual hooks are not registered —
  they exist for GDExtension overrides and Bodot has no extension dispatch, so
  the class stays `[~]` with those 14 methods listed as missing.
  `lightmap_unwrap`, `regen_normal_maps` and the three `surface_update_*_region`
  methods are accepted and ignored (no UV unwrapping or region patching yet).
  `generate_triangle_mesh` returns the mesh itself; `create_outline` copies the
  surfaces instead of extruding an outline.
- `crates/bodot-scene/src/soft_body_3d.rs`: `SoftBody3D` on top of the soft-body
  server. Entering the tree creates the server body, uploads the merged
  vertices/indices of every mesh surface, and pushes the scalar parameters and
  pinned points; the physics tick keeps the body transform in sync and leaving
  the tree frees the body. All 15 upstream methods and all 13 properties are
  registered (`set_point_pinned` keeps upstream's `attach = true` default).
  `get_point_transform` returns the point's world position with an identity
  basis because a point cloud has no per-point orientation.
- Deviations: `pinned_points` (the `NodePath` list) is not modelled; points are
  pinned by index through `set_point_pinned`, which is what the property expands
  to. `disable_mode` and `parent_collision_ignore` are stored but not applied.
- Tests: `array_mesh_stores_surfaces_and_reports_arrays`,
  `mesh_creates_trimesh_shape_from_faces`,
  `mesh_instance_reports_mesh_and_creates_collision_body`,
  `soft_body_node_pins_and_falls` (529 workspace tests).
- `tools/sync_manifest_status.py` now also counts `property("name", ...)`
  registrations, so classes that use the `property` helper report their real
  property coverage (`ArrayMesh`, `MeshInstance3D` and `SoftBody3D` are
  `parity_verified`).

## Primitive meshes, `SurfaceTool` and `ImmediateMesh` (2026-12-19)

- `crates/bodot-scene/src/primitive_mesh.rs`: `PrimitiveMesh` plus `PlaneMesh`, `QuadMesh`,
  `BoxMesh`, `SphereMesh`, `CylinderMesh`, `CapsuleMesh`, `TorusMesh`, `PrismMesh`,
  `PointMesh` and `TextMesh`. Every subclass generates the surface arrays upstream's
  `_create_mesh_array` returns (vertices, normals, tangents, uvs, optional uv2s, indices,
  `primitive = TRIANGLES`) and stores them on the `Mesh` base state, so `get_aabb`,
  `surface_get_arrays`, `create_trimesh_shape` and `MeshInstance3D` work unchanged.
  `flip_faces` reverses the winding, `add_uv2`/`uv2_padding` add a padded second UV set,
  `custom_aabb` overrides the computed bounds and `material` lands on the surface.
  Subdivision counts follow upstream (`0` = one quad); `BoxMesh` subdivides each face by
  its two axes; per-class defaults match upstream (`CylinderMesh.rings = 4`,
  `CapsuleMesh.rings = 8`, `TorusMesh.rings = 64`, `QuadMesh.size = 1x1`).
- Deviations: `TextMesh` stores and exposes all 18 properties but generates no geometry —
  glyph meshes need the font rasterizer, which Bodot does not have yet. `PrismMesh`
  ignores its subdivision properties (the triangular prism is emitted as 8 triangles).
- `crates/bodot-scene/src/surface_tool.rs`: `SurfaceTool` (33 methods) and `ImmediateMesh`
  (10 methods). `SurfaceTool` keeps the pending color/normal/tangent/uv state upstream
  applies to the next `add_vertex`, can index, deindex, generate flat normals and tangents,
  copy a surface out of a mesh (`create_from`, `create_from_arrays`,
  `create_from_blend_shape`, `append_from`) and commits either to an `ArrayMesh`
  (`commit`) or to the nine-element array `commit_to_arrays` returns. `ImmediateMesh`
  accumulates a surface between `surface_begin`/`surface_end` and appends it to the mesh.
- Deviations: `SurfaceTool` does not store custom channels, bones or skin weights
  (`set_custom`, `set_bones`, `set_weights`, `set_skin_weight_count`,
  `set_custom_format` are accepted and ignored, `get_custom_format` returns `0`), and
  `generate_lod` returns the input indices unchanged.
- Tests: `box_mesh_builds_six_quads_and_feeds_the_mesh_base`,
  `flip_faces_reverses_the_winding`, `primitive_shapes_generate_triangle_surfaces`,
  `text_and_point_meshes_register_without_geometry`,
  `surface_tool_builds_an_indexed_quad`, `surface_tool_generates_normals_and_deindexes`,
  `immediate_mesh_commits_surfaces` (536 workspace tests).
- `tools/sync_manifest_status.py` also recognises `subdivision_property!("...")` and
  `text_prop!("...")` registrations. 98 classes registered, 22 `parity_verified`.

## 2026-12-19 — Environment, Curve3D/Path3D, RayCast3D/SpringArm3D

Verified against the manifest (6 classes): `Environment` (100 props, 2 methods),
`WorldEnvironment` (3 props), `Curve3D` (24 methods, 8 props), `Path3D`,
`RayCast3D` (15 methods, 10 props), `SpringArm3D` (4 methods, 4 props).

Deviations and unknowns, recorded rather than silently guessed:

- `Environment` defaults are the documented Godot 4 values for every setting whose
  default is stated in the class reference. Four values could not be confirmed from
  this repository and follow the upstream constants as best known:
  `sdfgi_cascades = 3` (SDFGI_CASCADES_4), `sdfgi_y_scale = 0` (50 %),
  `glow_blend_mode = 2` (SOFTLIGHT) and `tonemap_agx_white = 16.29`.
  The setters clamp the values upstream clamps (glow levels >= 0, `sdfgi_cascades`
  0..5, `ssr_max_steps >= 1`, `background_camera_feed_id >= 1`,
  `sdfgi_min_cell_size >= 0.001`); everything else is stored verbatim.
- `Environment` properties are stored in a name-keyed table driven by one macro
  (`env_properties!`), so the manifest scanner learns them from the table.
- `Curve3D` baking subdivides each cubic segment by midpoint until the chord is at
  most `bake_interval` (max depth 10). Upstream's recursion limit and its exact
  per-segment sampling count are not reproduced bit-for-bit; arc lengths therefore
  differ by the tessellation error (~1e-3 on the test curves). `sample_baked`
  interpolates linearly and ignores the `cubic` flag; `sample_baked_with_rotation`
  derives the frame from a parallel-transported up vector.
- `Curve3D` registers the indexed properties as the literal manifest names
  (`point_{index}/position` and friends). `Object` has no dynamic property hook
  yet, so `point_0/position` style access is not resolved; the indexed
  `set_point_*`/`get_point_*` methods are the supported path.
- `RayCast3D` queries `PhysicsServer3D.intersect_ray` on the default space. The
  server's `collide_with_areas`/`collide_with_faces` arguments are accepted but
  only bodies are tested, `hit_from_inside` is not implemented (a ray starting
  inside a shape reports no hit), and `get_collision_face_index` always returns
  -1 because the ray query does not carry triangle indices.
- `SpringArm3D` casts a ray down the arm axis; the configured `shape` is not swept
  because `cast_motion` is still missing on `PhysicsServer3D`. With a shape set the
  arm therefore behaves like a point probe.

## 2026-12-19 — SpriteBase3D / Sprite3D / AnimatedSprite3D / Label3D / FogVolume

Five more classes verified. Property tables are generated by a `prop_class!`
macro (state struct, defaults and registrations from one list); the manifest
scanner attributes each table to the class named by its state type.

Deviations:

- `AnimatedSprite3D` keeps playback state (`playing`, `paused`, frame progress) but
  nothing advances it: the animation player is not ticked from `_process` yet, so
  `play`/`pause`/`stop`/`is_playing`/`get_playing_speed` change state without
  stepping frames. Frame count is not read from `SpriteFrames` (the resource is
  stored only).
- `Sprite3D.set_frame` clamps to `hframes * vframes`; `set_frame_coords` writes
  both `frame_coords` and `frame` as upstream does.
- `generate_triangle_mesh` emits a centred quad scaled by `pixel_size` with the
  standard two-triangle index list. It does not sample the texture, so the UV
  array is empty and the mesh size is the unit quad rather than the texture size.
- `Label3D` registers `cast_shadow` and `gi_mode` again (the manifest lists them
  on `Label3D`), forwarding to `GeometryInstance3DState` so both views agree.
  Text layout, fonts, outline generation and `structured_text_bidi_override*`
  are stored only; no glyph mesh is produced.
- `get_draw_flag`/`set_draw_flag` map flag ids to the documented property names
  (SpriteBase3D: transparent, shaded, double_sided, no_depth_test, fixed_size;
  Label3D: shaded, double_sided, no_depth_test, fixed_size).

## 2026-12-19 — ShapeCast3D and MeshLibrary

- `ShapeCast3D` sweeps with 16 `intersect_shape` samples because the server has
  no `cast_motion`. `get_closest_collision_safe_fraction` is the last sample
  without overlap and `get_closest_collision_unsafe_fraction` the first with it,
  so both are quantised to 1/16. Collision normals are the negated sweep
  direction (the overlap query reports no normal), and `margin` is stored but not
  applied to the samples.
- `MeshLibrary` stores items in a `BTreeMap<i64, LibraryItem>`. `set_item_shapes`
  keeps the dictionary array verbatim (no shape RID validation), and the
  `item/{index}/...` properties are registered as literal template names; indexed
  access goes through the `get_item_*`/`set_item_*` methods because `Object` has
  no dynamic property hook yet.

## 2026-12-19 — GridMap, indexed properties, PhysicsServer3D.cast_motion

- `GridMap` builds its 24-orientation table by enumerating right-handed axis
  triples (`+X/-X/+Y/-Y/+Z/-Z` for the first two axes). The set matches upstream
  but the index order does not, so a `.tscn` written by upstream can name a
  different, equally valid rotation for a cell.
- `GridMap.get_meshes`/`make_baked_meshes` read the `MeshLibrary` through
  `get_item_mesh`/`get_item_mesh_transform`; `get_bake_mesh_instance` returns a
  null RID because no GPU mesh instances exist yet.
- `Object::get`/`set`/`has_property` resolve `{index}` property patterns by
  matching the concrete name, and the concrete name is published to getters and
  setters through `current_indexed_property()`/`current_indexed_index()`.
  `Curve3D` (`point_3/position`) and `MeshLibrary` (`item/7/mesh`) use it.
- `PhysicsServer3D.cast_motion` now exists as a sampled sweep (32 samples of the
  AABB overlap test) returning `PackedFloat32Array[safe, unsafe]`; it takes the
  space as its first argument like every other method on this server. The exact
  conservative-advancement solver upstream uses is still missing, so fractions
  are quantised to 1/32 and `margin` is ignored.
- `ShapeCast3D` uses `cast_motion` for the fractions and `intersect_shape` at the
  first overlapping sample for the hit list; `SpringArm3D` sweeps its `shape` with
  `cast_motion` when one is set and falls back to a ray otherwise.

## 2026-12-19 — Particles and audio

- `CPUParticles3D`/`GPUParticles3D` expose their full property surfaces and the
  parameter triplets (`get/set_param_{min,max,curve}` map the 12 `PARAM_*` ids to
  `<name>_min`/`_max`/`_curve`). No emission or draw pass runs: `restart`,
  `request_particles_process` and `emit_particle` only record state, and
  `get_stream_playback`-style RIDs are absent.
- Audio: `AudioStream`, `AudioStreamWAV` (RIFF parse/write, `get_length` from the
  sample count), `AudioStreamRandomizer`, `AudioStreamPlayer`(+`2D`/`3D`),
  `AudioListener2D`/`3D`, `AudioEffect`, `AudioBusLayout`.
- **`AudioServer` is not implemented**, so there are no buses, effects or mixing:
  players track `playing`/position locally, `has_stream_playback` reports the
  flag, and `get_stream_playback` returns null. Nothing is audible.
- The shared `prop_class!` macro now lives in `bodot_scene::props` and keys its
  bag by `String` so dynamic property names (particle params, randomizer
  streams) can be stored.

## 2026-12-19 — Navigation and leaf classes

- `NavigationMesh` keeps vertices and polygon index arrays; `create_from_mesh`
  clears both because no bake pipeline exists.
- `NavigationRegion3D`/`NavigationLink3D`/`NavigationObstacle3D`/`NavigationAgent3D`
  carry their full property surfaces, layer/mask bit helpers and lazily created
  RIDs. **There is no `NavigationServer3D`**, so nothing is registered in a map,
  `bake_navigation_mesh` does nothing, `is_baking` is always false, and the agent
  reports a straight line to `target_position` as its path
  (`is_target_reachable` is always true).
- 22 leaf classes added (markers, `CanvasModulate`, `ColorRect`, `Panel`,
  `Separator`, `ColorPalette`, `Compositor`, `EncodedObjectAsID`, `Tweener`,
  audio/render/gizmo base types, ...). `Texture` is registered as a `Resource`
  subclass, but our `Texture2D` still inherits `Resource` directly, so
  `is_class("Texture")` is false for textures.

## 2026-12-19 — AudioServer and playbacks

- `AudioServer` is implemented in `crates/bodot-scene/src/audio_server.rs` with the
  bus graph (add/remove/move, names, dB/linear volume, mute, solo, bypass, send,
  effect slots with enable/swap), the playback registry and all 49 methods.
  `get_singleton()` returns a lazily created, stable instance.
- **Still no audio driver**: `get_driver_name()` is `Dummy`, `mix_audio` returns
  the requested number of zeroed frames, peak volumes stay at -60 dB, and device
  lists are empty. Nothing is audible.
- `AudioStreamPlayback`, `AudioStreamPlaybackResampled` and
  `AudioStreamPlaybackPolyphonic` exist; the polyphonic one tracks stream ids and
  per-stream volume/pitch without mixing.
- `AudioStreamPlayer.play()` validates the bus name, creates a playback object and
  registers with the server; `stop()` unregisters. `get_stream_playback()` returns
  the last playback object even after `stop()` (matching upstream), so use
  `has_stream_playback()` to test whether sound is running.

## 2026-12-19 — NavigationServer3D and path queries

- `NavigationServer3D` is implemented (`crates/bodot-scene/src/navigation_server.rs`)
  with all 154 methods: map/region/agent/link/obstacle lifecycle and get/set
  pairs, `map_get_path`, closest-point queries, `simplify_path`, `query_path`,
  `get_maps`, `set_active`, process info, bake/parse/parser entry points.
- `map_get_path` runs A* over the polygons of every enabled region of the map
  whose `navigation_layers` intersect the query mask. Regions are stitched by
  matching quantized vertex positions (a pair of polygons must share at least
  two vertices), costs use centroid distances scaled by `travel_cost` plus
  `enter_cost`, and the returned path is `origin + polygon centroids +
  destination`. It is therefore mesh-accurate but not portal-exact, and
  off-mesh links never appear in paths.
- `NavigationPathQueryParameters3D` (15 properties) and
  `NavigationPathQueryResult3D` (`path`, `path_length`, `reset`) work;
  `path_owner_ids`/`path_rids`/`path_types` stay empty.
- Avoidance is configuration only: agents store avoidance settings, velocities
  and priorities, `agent_has_avoidance_callback` is always false, and no
  avoidance simulation runs. Baking (`parse_source_geometry_data`,
  `bake_from_source_geometry_data[_async]`, `region_bake_navigation_mesh`) is a
  no-op because there is no geometry parser.
- `NavigationRegion3D.bake_navigation_mesh()` now publishes the region's
  `NavigationMesh` (vertices + polygons), global transform, enabled flag, layers
  and costs to the server; `NavigationAgent3D` queries the server for its path
  when it has a `navigation_map`, and falls back to a straight line otherwise.

## 2026-12-19 — CPU particle simulation

- `CPUParticles3D` now simulates on `NOTIFICATION_PROCESS`: existing particles
  integrate gravity and their velocity, expire after `lifetime`, and emission
  spawns `ceil(amount * delta / lifetime)` particles per frame (`amount` once
  for `one_shot`, tracked by `emitted`). The live count is stored as
  `active_particles` and the particle list in the state bag.
- `scene_tree::frame_delta()` exposes the delta of the frame being processed, so
  notification handlers can advance time.
- **Not evaluated**: emission shapes, colour ramps, scale/angle curves,
  `lifetime_randomness`, `speed_scale`, `fixed_fps` and `explosiveness` are
  stored but ignored; particles are points with position and velocity, and no
  draw pass exists.
- `GPUParticles3D` only reports `active_particles` = `amount` while emitting;
  nothing is simulated on the GPU.

## 2026-12-19 — Animation and AnimationLibrary

- `Animation` registers all 78 methods. Tracks live in the state bag as
  dictionaries (type, path, enabled, interpolation, loop wrap, imported,
  compressed, update mode, use blend, keys). Keys store time, value,
  transition, bezier in/out handles, and audio/method/animation payloads.
- Implemented: track add/remove/move/swap/copy/find, key insert (sorted by
  time)/remove/find/value/time/transition, per-track flags, value, position,
  rotation, scale and blend-shape interpolation (linear + nearest; cubic falls
  back to linear), bezier key access and interpolation of the stored values,
  audio keys (stream + offsets + blend), method keys, animation keys, markers
  (add/remove/has/time/color/names/at-time/next/prev) and `clear`.
- `optimize()` and `compress()` only mark tracks `compressed`; no key
  reduction happens. `copy_track` appends to another `Animation` object.
- `AnimationLibrary` registers all 7 methods over a name → `Animation`
  dictionary (add/remove/rename/has/get/list/list size).
- **Not implemented yet**: `AnimationMixer`, `AnimationPlayer`, `Tween` and the
  tweener classes (110 methods). They remain `not_started` in the manifest.
- All method parameters are registered as optional so GDScript can omit them;
  handlers default missing arguments.

## 2026-12-19 — Tween family

- `Tween` registers all 28 methods, `PropertyTweener` 7, `MethodTweener` 3,
  `CallbackTweener` 1, `IntervalTweener` 0 and the `Tweener` base.
- `custom_step(delta)` advances the tweener list (sequential, or all at once
  after `parallel()`), applies `speed_scale`, interpolates properties on the
  bound node (`from` captured on the first step unless `from()`/`from_current()`
  set it), calls methods with the interpolated value, fires callback tweener
  objects and honours `delay`, `ease`, `trans`, `loops` and `kill/stop/play/pause`.
- Sine/quint/quartic/cubic/expo transitions and in/out/in-out easing are
  implemented; elastic, bounce, back, spring fall back to linear. Custom
  interpolators are stored but never called; `tween_await` behaves like a
  zero-duration callback; `tween_subtween` returns the subtween without
  merging it.
- **Not implemented yet**: `AnimationMixer` (21 methods) and `AnimationPlayer`
  (32 methods) — playback, libraries and section/blend handling.

## 2026-12-19 — AnimationMixer and AnimationPlayer

- `AnimationMixer` registers all 21 methods: named `AnimationLibrary` objects
  (add/remove/rename/has/get/list), animation lookup across libraries
  (has/get/find/find-library/list), `advance`, `capture`, `clear_caches`,
  `_post_process_key_value` and the six root-motion getters (stored, zeroed).
- `AnimationPlayer` registers all 32 methods: play/play_backwards,
  play_section(+backwards, +markers), play_with_capture, pause/stop/seek, queue
  and clear_queue, animation_get_next/set_next, blend times, method call mode,
  process callback, root, section get/set/has/reset, is_playing,
  is_animation_active, get_playing_speed.
- `advance(delta)` really plays: position advances by `delta * speed`, the
  animation's `loop_mode` (none/linear/loop/ping-pong) is honoured, a queued
  animation starts when the current one ends, and value/position/rotation/scale
  tracks are sampled with `value_track_interpolate` and written to the node
  resolved from the track path (`node:property`, relative to the player root).
  Method tracks call the named method with the key's parameters.
- Caveats: blend times and blend shapes are stored but not applied, audio and
  animation tracks are skipped, `capture()` only clears active animations, and
  root motion stays zero. Optional arguments now treat a padded `Nil` as absent
  (`arg_f`/`arg_b`/`arg_i` in `lib.rs`), which fixed every defaulted setter.

## 2026-12-19 — Ten singletons (185 methods)

Bag-class batch: one shared `BagState` and a `reg(name, parent, rows)` table in
`crates/bodot-scene/src/bag_classes.rs`, registered from `init_bag_classes()`.

- `JSON` (8): parse/parse_string with error state, stringify/from_native,
  to_native, get_error_line/message/parsed_text over `bodot_core::json`.
- `ConfigFile` (17): section/key accessors, INI encode (quoted strings, typed
  values via the JSON parser), parse, load/save through `std::fs`. Encrypted
  variants delegate to the plain path.
- `InputMap` (14): action registry with deadzones and event arrays;
  `event_is_action` compares stored events by value.
- `Performance` (8): custom monitor registry and listings; engine monitors
  report 0 (no measurement source yet).
- `ClassDB` (31): real introspection over `ClassDb` (new `class_names()` for
  `get_class_list`), method/property/signal lists as Godot-shaped dictionaries,
  constants, argument counts, `instantiate`. Enums and property getter/setter
  names are empty: `ClassInfo` has no enum metadata and `PropertyDef` does not
  keep the accessor names.
- `Engine` (27): version info 4.8.0-stable, architecture, license text, frame
  counters, singleton registry, script-language stubs, editor/physics flags.
- `Time` (21): unix <-> civil conversions (Hinnant), datetime/date/time
  dictionaries, ISO-8601 strings, offset strings, ticks, UTC zone. All times
  are UTC; no local time zone database.
- `ProjectSettings` (21): setting registry with change tracking, per-group
  queries, order/flags, res:// path conversion against the working directory,
  save/save_custom writing key=value text. `load_resource_pack` returns false.
- `TranslationServer` (32): locale normalisation/compare, translation object
  registry (locale + `get_message` lookup for `translate`), plural selection,
  pseudolocalization, number formatting/parsing, small ISO tables for
  languages/countries/scripts. `find_translations` returns an empty dictionary.

## 2026-12-19 — ResourceUID, Marshalls, HashingContext, DirAccess (59 methods)

- `ResourceUID` (12): base32 `uid://` text conversion, id/path registry
  (add/remove/has/get/set, path_to_uid/uid_to_path, ensure_path, create_id).
- `Marshalls` (6): base64 encode/decode for raw bytes, UTF-8 and variants
  (variants go through the JSON stringifier).
- `HashingContext` (3): start/update/finish with a from-scratch SHA-256.
  MD5 and SHA-1 report an empty digest (documented).
- `DirAccess` (38 + 2 properties): real `std::fs` access — open/change_dir,
  listing (`get_files`/`get_directories`, `list_dir_begin`/`get_next`),
  make_dir(+recursive, +absolute), remove/rename/copy, symlinks, case
  sensitivity, equivalence, temp files. `include_hidden` and
  `include_navigational` are real properties that filter listings.
  Drive queries report a single `/` drive, `get_space_left` is 0 and
  `is_bundle` is false (no PCK mounting yet).

## 2026-12-19 — FileAccess (66 methods, 1 property)

- Real `std::fs` file handles kept in a thread-local registry keyed by an id in
  the object state (Object state cannot own a `File`).
- open (READ/WRITE/READ_WRITE/WRITE_READ flags, create/truncate), close,
  flush, is_open, path/path_absolute, position/length/size, eof_reached,
  seek/seek_end, resize, error/open_error.
- Reads: line, csv line, whole text, buffer, var (JSON), 8/16/32/64-bit ints,
  float/double/half (IEEE half conversion), pascal string, md5 (empty),
  sha256 (real), modified/access times.
- Writes: 8/16/32/64, float/double/half, buffer, string, line, csv line,
  var, pascal string. Writes on a read-only handle set error 8.
- `big_endian` is a real property that flips byte order for the integer and
  float readers/writers.
- Not implemented: encryption, compression, extended attributes, hidden and
  read-only attributes (report false/no-op), MD5.

## 2026-12-19 — Semaphore, Mutex, Thread (13 methods)

- `Semaphore` (3): `post`, `try_wait`, blocking `wait` with a 500 ms timeout so a
  missing post can never deadlock a caller; counters live in a thread-local
  registry keyed by an id in the object state.
- `Mutex` (3): real mutual exclusion over `std::sync::Mutex<bool>` + `Condvar`;
  `lock` waits, `try_lock` never blocks, `unlock` wakes one waiter.
- `Thread` (7): `start` spawns a real `std::thread` running the `Callable`
  (`Callable` is `Send + Sync`), `wait_to_finish` joins, `is_alive` reads an
  `AtomicBool` completion flag, `get_id` returns the registry id.
  `is_main_thread` is false and `set_thread_safety_checks_enabled` is a no-op.

## 2026-12-19 — Phases 2-10 (99 + 39 methods)

- `WorkerThreadPool` (9): tasks execute synchronously on the calling thread and
  are recorded as completed; no worker pool yet.
- `Crypto` (9): `constant_time_compare`, `hmac_digest` (HMAC-SHA256) and
  `generate_random_bytes` (/dev/urandom) are real. `encrypt`, `decrypt`,
  `generate_rsa`, `generate_self_signed_certificate`, `sign`, `verify` return
  empty values — no AES/RSA implementation.
- `UndoRedo` (21): action stack, do/undo method and property operations applied
  through `ObjectDb`, version counter, redo clearing. Merge modes are stored
  but not applied.
- `TranslationDomain` (13): reuses the TranslationServer registry; locale
  override is honoured by `translate`.
- `ResourceSaver` (6) / `ResourceLoader` (15): saver writes a
  `[gd_resource path=...]` header, extensions and uid hashing are real. No
  resource parser: `load` returns Nil, `has_cached` false, dependencies empty.
- `OS` slice (26 of 78): directories, environment lookup, cmdline, execute via
  `std::process::Command`, delays, locale, entropy, executable path. `alert`,
  `crash`, `create_process`, `create_instance`, MIDI and permissions are no-ops.
- `Geometry2D` (24): real point-in-circle/polygon, clockwise test,
  segment/segment intersection, closest point (capped and uncapped),
  point-in-triangle, Bresenham, convex hull. Boolean polygon ops, offsets,
  Delaunay and atlas packing return empty results.
- `Geometry3D` (15): real ray/segment-triangle (Möller-Trumbore),
  segment-sphere, closest point on segment, triangle barycentric coordinates.
  Plane builders, convex/cylinder intersection, clipping and Delaunay return
  empty results.

## 2026-12-19 — Honest manifest + OS complete + MD5

- `parity_manifest.json` now carries `stub_methods` per class. The sync tool
  treats any class with stubs as `in_progress`, never `parity_verified`, and
  reports the stub total (currently 93 methods across 13 classes).
- `OS` now registers all 78 methods: system info (name, version, model, CPU),
  memory from /proc/meminfo, processor count via available_parallelism,
  temp/user-data/system dirs, process id/kill/is_process_running, environment
  set/unset/has, `execute` and `shell_open` via child processes, delays,
  entropy, locale. 26 methods remain stubs (dialogs, MIDI, fonts, stdin,
  restart-on-exit, permissions) and are listed in the manifest.
- `MD5` implemented from scratch and wired into `HashingContext` (type 0) and
  `FileAccess.get_md5`; verified against the empty-string and "abc" vectors.
  SHA-1 still returns an empty digest.
- `FileAccess` hidden/read-only attribute queries are real (dotfile test and
  permission bits); `set_read_only_attribute` chmods the file.

## 2026-12-19 — Geometry2D ops, ResourceLoader parser (debt repayment)

- `Geometry2D`: real `line_intersects_line`, `segment_intersects_circle`,
  `get_closest_points_between_segments`, `clip_polygons` (Sutherland-Hodgman
  against a convex clip polygon) and `triangulate_polygon` (ear clipping with
  containment guard). Stubs down from 15 to 10: merge/intersect/exclude,
  polyline clip, offsets, atlas packing and Delaunay remain.
- `ResourceLoader`: `get_resource_type` reads the `[gd_resource type=...]` /
  `[gd_scene type=...]` header, `get_dependencies` collects `[ext_resource]`
  paths, `load` instantiates the declared class when it exists in ClassDB.
  Stubs down from 12 to 9: format loader registration, threaded load, cache.

## 2026-12-19 — WorkerThreadPool: real pool

- Tasks are queued and executed by 1-4 worker threads (`available_parallelism`,
  capped at 4). `add_task` returns immediately; `is_task_completed` reads an
  atomic flag; `wait_for_*_completion` polls with a 30 s bound.
- Group tasks run the callable once per element and report progress through
  `get_group_processed_element_count`.
- Removes the synchronous-execution deviation; the class is now
  `parity_verified` with no stubs. `get_caller_task_id`/`get_caller_group_id`
  still return -1 because worker threads do not expose their job id.

## 2026-12-19 — Deviations tracked, atlas and offset

- New `deviations` field per class, reported by the sync tool next to stubs
  (currently 6: WorkerThreadPool caller ids, Semaphore bounded wait, Thread
  is_main_thread, OS execute/execute_with_pipe). A deviation is a method that
  runs and returns a plausible value but does not match Godot semantics.
- `Geometry2D.make_atlas` packs rectangles with a shelf algorithm and returns
  `{points, size}`; `offset_polygon` offsets vertices along the edge-normal
  bisector with a miter clamp. Stubs 10 -> 8.

## 2026-12-19 — Physics settling, resource round trip, draw list

- Physics 3D positional correction re-measures each contact every pass (4
  passes, 5 cm cap per pass) and the velocity solver runs 12 iterations. A
  10x10 stack of 1 m boxes previously left one box 0.156 m inside the floor;
  it now stays above the slab and two independent 600-frame runs agree within
  1e-3. Physics 2D needed no solver change: 100 circles settle at 180.5 on a
  190-top slab, exactly reproducible.
- Resource serialization now treats a referenced resource with an **empty**
  `resource_path` as a sub-resource (text) or internal resource (binary).
  Previously it was written as `[ext_resource path=""]`, which cannot be
  loaded. Property lists are de-duplicated by name and `Nil` values are
  skipped, so scaffolded duplicate rows no longer produce repeated keys.
  Sub-resource ids in text files are numbered `1_1, 1_2, ...` to match the
  references written into properties (they were off by one).
- `ResourceSaver.save` sets the saved object's `resource_path` before
  serializing, as Godot does, so re-saving a loaded resource reproduces the
  file byte for byte.
- Divergence: `ImageTexture` stores no `image` property in Godot either, so a
  built-in ImageTexture round-trips as an empty texture; real textures are
  external `.png` resources.
- `render_tree` now draws through a `CanvasSink`; `record_tree` produces a
  `DrawList` of resolved primitives (1000 nodes -> 1000 commands) and
  `DrawList::replay` rasterizes it pixel-identically.

## 2026-12-26 — @GlobalScope and @GDScript implemented for real

- `bodot_core::global_scope` implements 114 `@GlobalScope` and 16 `@GDScript`
  functions against the upstream sources (`core/variant/variant_utility.cpp`,
  `modules/gdscript/gdscript_utility_functions.cpp`, `core/math/math_funcs.h`,
  `core/math/random_pcg.h`). Both classes are now registered as real abstract
  classes, replacing 130 `nil_stub` rows in `scaffold_classes.rs`.
- The GDScript VM delegates to the same table. `gdscript/random.rs` and the
  duplicated math/serialization helpers in `builtin_functions.rs` are gone;
  only the packed-array constructors remain VM-specific.
- Fixed semantics: `rand_from_seed` returns `[value, seed]` (it was
  `[seed, value]`); `randi`/`randf`/`randfn` use `RandomPCG`;
  `cubic_interpolate_in_time` uses Barry–Goldman; `cubic_interpolate_angle`
  unwraps the post-control on the shortest arc. Golden vector:
  `rand_from_seed(4) == [2879024997, 4]`.
- Recorded deviations: `hash` is the stable Rust hash rather than upstream's
  per-run hash; packed arrays compare by value in `is_same` because they are
  owned; `weakref` returns the object (no `WeakRef`); `print_rich`/
  `print_verbose` have no rich/verbose backends; `inst_to_dict`, `dict_to_inst`
  and `preload` report that they need compiler/script support; `@GDScript`
  stack/`print_debug` helpers have no script call stack to inspect; the 42
  engine-singleton properties on `@GlobalScope` remain unimplemented.

## 2026-12-26 — `String` (116 methods) implemented

Upstream read: `core/string/ustring.h`, `core/string/ustring.cpp`
(`substr`, `left`, `right`, `find`/`rfind`, `_count`, `split`, `join`,
`replace`, `replace_chars`, `strip_edges`, `strip_escapes`, `hex_decode`,
`format`, `pad_decimals`, `humanize_size`, the buffer converters),
`core/string/char_utils.h`, `core/os/os.cpp` and `doc/classes/String.xml`.

- `bodot_core::string::GString` now follows upstream on the methods that had
  drifted:
  - `substr` returns empty for a negative start and clamps the length;
    `left`/`right` accept negative lengths (`left(-1)` drops the last
    character).
  - `find`/`rfind`/`findn`/`rfindn` use upstream's negative-offset mapping
    (`len - needle + from + 1`) and return `-1` when still out of bounds.
  - `count`/`countn` require non-negative `from` and `to`; `to == 0` means the
    end of the string. Counting is non-overlapping, as upstream.
  - `split`/`rsplit` honor `maxsplit`, an empty delimiter (per code point),
    `allow_empty`, and the empty-string case.
  - `pad_decimals` pads integers (`"5"` -> `"5.00"`) instead of returning them
    unchanged.
  - Added `replace_first`, `replace_chars`, `strip_escapes`, `hex_decode`,
    `humanize_size`, `format`, and a code-point-aware `remove_chars`.
- `bodot_core::string_methods` is the single dispatch table: name, arguments
  and `String.xml` defaults in one place. The GDScript VM's `Variant::String`
  branch delegates to it, so VM calls and `Object::call("String", ...)` cannot
  diverge.
- `bodot_scene::string_class` registers `String` from a `METHODS` table
  generated against `String.xml`: name, argument names/types, defaults,
  return type and qualifiers in one line per method. The registration loop
  needs no per-method forwarding functions, and the six `static` methods
  (`chr`, `humanize_size`, `num*`) are reflected with `MethodFlags::STATIC`
  while every method carries `CONST`.
- `MethodInfo` gained an optional name-aware handler (`named_call`) and
  `MethodInfo::invoke`; `Object::call` and the global-scope test helper use it.
  This is the mechanism future builtin tables (`StringName`, `NodePath`,
  packed arrays) will share.
- The old `SCAFFOLD_662_ROWS` table (116 `nil_stub` rows) is deleted and
  `String` is excluded from the scaffold generator.
- Deviation: `to_multibyte_char_buffer` ignores its `encoding` argument and
  returns the UTF-8 bytes, because Bodot has no iconv-style conversion table.
  Upstream's base `OS::string_to_multibyte` returns an empty array; platform
  implementations are what actually convert, so this is the useful fallback.
- Tests: `string.rs` covers the corrected edge cases; `string_methods.rs`
  covers dispatch, XML defaults, static methods, error propagation and
  `format`; `string_class.rs` covers registration and `Object::call`; the VM
  test now also checks `split(..., false)`, `count`, `format` and
  `pad_decimals`.

## 2026-12-26 — Physics motion test isolation

`physics_3d_motion::tests::test_move_stops_at_a_wall` shared the process-wide
default 3D space but did not reset it, unlike the other physics test setups.
Because libtest runs tests in parallel, a test that left a body at the origin
could make the sweep stop at fraction 0 and the assertion failed
intermittently. The test now resets the physics server under the same serial
guard before building its scene; 20 consecutive parallel runs are clean.

## 2026-12-26 — StringName, NodePath, engine singletons

- `NodePath` now follows `core/string/node_path.cpp` instead of the earlier
  approximation: `/` separates names, the first `:` starts the subname list,
  `:` separates subnames (so `pos.x` is one subname), repeated slashes
  collapse, a trailing `:` is tolerated and an empty middle subname
  (`A::B`) yields the empty path. Names and subnames are interned
  `StringName`s. `slice`, `get_as_property_path` and `hash_value` match the
  upstream algorithms, including the absolute/relative hash inversion.
- `NodePath` is also a `ClassDB` class with the 11 methods from
  `NodePath.xml`; `bodot_core::node_path_methods` is shared by the VM and
  `Object::call`. `get_name`, `get_subname` and the concatenated accessors
  return `StringName`, as the XML specifies.
- `StringName` is a `ClassDB` class with the 110 instance methods from
  `StringName.xml`. Dispatch reuses `string_methods::call_string_name`, which
  rejects the six `String`-only statics, so the two classes cannot diverge.
  Interning, equality and hashing stay identity-based through the existing
  process-wide table; `StringName` now implements `Default` as the empty name.
- GDScript gained `StringName(...)` and `NodePath(...)` constructors and
  method dispatch for both `Variant` arms.
- `@GlobalScope` now exposes 20 of its 42 engine singletons as real
  properties (`AudioServer`, `ClassDB`, `Engine`, `Geometry2D`, `Geometry3D`,
  `InputMap`, `Marshalls`, `NavigationServer3D`, `OS`, `Performance`,
  `PhysicsServer2D`, `PhysicsServer3D`, `ProjectSettings`, `RenderingServer`,
  `ResourceLoader`, `ResourceSaver`, `ResourceUID`, `Time`, `TranslationServer`,
  `WorkerThreadPool`). A property getter returns a cached object, so
  `Engine` is the same instance everywhere. The other 22 are absent rather
  than empty placeholder objects and are listed in the manifest.
- The compiler used to emit `Nil` for every singleton identifier. It now
  emits `Op::LoadSingleton`, and the VM asks the registry for the object.
  Referencing an unbuilt singleton (`Input`, `DisplayServer`,
  `TextServerManager`, ...) is a runtime error that names the singleton.
- `Engine.has_singleton`, `get_singleton` and `get_singleton_list` include
  the registry, while still honoring user-registered singletons.
- Deviations: `NodePath.hash_value` uses Rust's `DefaultHasher` over the
  concatenated pair instead of Godot's `HashMapHasherDefault`, so values
  differ while equality and the absolute/relative distinction hold;
  `NodePath` reports invalid subname lists by returning the empty path
  without printing an error; `StringName` calls materialize a temporary
  `GString` for the shared `String` dispatch.
- Tests: parser cases (empty, absolute, relative, repeated slashes, trailing
  colon, invalid middle subname), `slice` (including negatives and absolute
  preservation), property paths, hashing, both reflected surfaces, VM
  constructors and dispatch, singleton stability, unbuilt-singleton errors,
  and `@GlobalScope` property resolution.

## 2026-12-26 — A1: text and binary resource round trips

Read from upstream (`godot/` at `6b1d9928`):

- `scene/resources/resource_format_text.cpp` and `.h`
- `core/io/resource_format_binary.cpp` and the flag definitions in `.h`
- `core/io/file_access_compressed.cpp` and `.h`
- `core/io/resource_saver.h` (`FLAG_COMPRESS = 32`)
- `core/string/ustring.cpp` (`property_name_encode`)
- `core/io/resource_loader.cpp` (UID lookup and save path)

Changes:

- `.tscn` / `.tres` writing follows the current saver: `type` and
  `script_class` before `format`, `format=3` or `4`, optional `uid`, then
  `ext_resource` (`type`, `uid`, `path`, `id`), `sub_resource`, `node`,
  `resource`, `connection` and `editable`. `load_steps` is accepted on input
  but no longer written (it was dropped from Godot's saver).
- Header format versions above 4 are rejected. A UTF-8 BOM is skipped.
- Node groups are sorted, `index` is quoted, connection `flags=1` is omitted,
  `unbinds` is written only when positive, and `binds= ` keeps the upstream
  space after `=`.
- Attribute scanning now accepts whitespace after `=`, tracks nested
  parentheses/brackets/braces and escaped quotes, and decodes quoted property
  names and group strings.
- `TextValue` containers are first-class: arrays, dictionaries, typed arrays
  and typed dictionaries nest and round-trip. `split_type_pair` matches nested
  type brackets, so `Dictionary[String, Array[int]]` works.
- `.res` supports the compressed container exactly as
  `FileAccessCompressed` writes it: `RSCC`, zstd mode 2, 4096-byte blocks, a
  32-bit block-size table, body, trailing magic. Uncompressed files keep the
  `RSRC` prefix and trailing magic. Offsets are now relative to the body and
  corrected for the four-byte prefix on read.
- Binary headers write `FORMAT_VERSION 6`, named scene IDs, UIDs and the
  optional script class; `real_t`-sized fields honour
  `FORMAT_FLAG_REAL_T_IS_DOUBLE`, while Color and PackedFloat32 keep explicit
  single precision.
- Saving sets an empty resource path and allocates a path UID, matching
  `ResourceSaver`. Text and binary savers omit properties equal to the class
  default and hide `resource_scene_unique_id`; scene packing caches one fresh
  instance per class for that comparison.
- `pack_tree` treats a pathless resource as built-in (a subresource), not as an
  external resource with `path=""`.

Deviations:

- A fresh save uses numeric external IDs (`id="1"`), which is what
  non-editor Godot writes. The editor's `N_<scene_unique_id>` form needs the
  editor's deterministic unique-ID generator; it is not implemented yet.
- `script_class` is only preserved when loading a file. Bodot cannot yet query
  a GDScript resource's `global_name`, so a re-save from a live object omits it.
- Binary `.res` values use 32-bit reals; Bodot does not compile with
  `REAL_T_IS_DOUBLE`, so it neither writes nor expects the double flag.

Verification added:

- `text_resource::tests::canonical_output_omits_load_steps_and_is_idempotent`
- `text_resource::tests::typed_containers_and_quoted_names_roundtrip`
- `text_resource::tests::connections_and_editable_sections_roundtrip`
- `resource_loader::tests::compressed_binary_roundtrips_multiple_blocks`
  (checks byte-for-byte re-serialization across two zstd blocks)
- `resource_loader::tests::compressed_binary_save_and_load`
- `packed_scene::tests::scene_with_subresources_and_external_refs_is_byte_identical`
  (save, load, re-save the same path, compare bytes)
- `packed_scene::tests::scn_round_trips_through_the_binary_format` now also
  re-saves the `.scn` and compares bytes
- `packed_scene::tests::compressed_scn_round_trips`

## 2026-12-26 — A2: real TextServer metrics, shaping and Unicode line breaking

Upstream read before implementing:

- `servers/text/text_server.h` and `text_server.cpp`: `LineBreakFlag`, the greedy wrapper in
  `shaped_text_get_line_breaks`, and font metric getters.
- `modules/text_server_adv/text_server_adv.h` / `.cpp`: `ShapedTextDataAdvanced`, span storage,
  `_ensure_cache_for_size`, `_font_get_glyph_advance`, `_font_get_kerning`, `_has_feature`,
  `shaped_text_add_string` and `shaped_text_shape`.
- `doc/classes/TextServer.xml`: signatures, enums and defaults for every registered method.

Implementation:

- `crates/bodot-servers/src/text/font.rs` parses TTF/OTF collections with `ttf-parser`. Ascent,
  descent, line gap, underline metrics, glyph indices, advances and `kern` pairs scale from
  design units by `size / units_per_em`; per-size overrides are kept in typed maps. Embolden
  adds the same `strength * size / 4096` term as upstream.
- `crates/bodot-servers/src/text/shaped.rs` owns span entries and shaped glyphs. Every span
  shapes with `rustybuzz`, converts HarfBuzz clusters to character ranges, scales advances and
  offsets to pixels, and exposes ascent/descent, width, glyph dictionaries (start, end, count,
  flags, offset, advance, font RID, size, index), direction inference via `unicode-bidi`, and
  RID duplication/clearing.
- `crates/bodot-servers/src/text/line_break.rs` implements `TextServer::LineBreakFlag`:
  mandatory newline breaks, UAX #14 word opportunities, grapheme boundaries, adaptive
  character fallback, edge-space trimming and hanging indent. `unicode-segmentation` supplies
  grapheme clusters for the alternate break mode.
- `crates/bodot-servers/src/text/class.rs` registers 69 methods on the `TextServer` singleton
  with typed signatures and defaults. The previous `text_server_impl` module in
  `bag_classes.rs` (a `HashMap` metric stub returning `Ok(Variant::Nil)` for most methods) is
  deleted; unimplemented upstream methods are no longer registered.
- Workspace dependencies: `rustybuzz 0.20`, `unicode-linebreak 0.1`,
  `unicode-segmentation 1`, `unicode-bidi 0.3`.

Verification:

- `cargo build --workspace`
- `cargo test --workspace` — 708 passed, 0 failed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check` — exit 0
- New tests (`text::tests`): a 200-word sample at 220/440/880 px with exact line counts
  (66/31/16) and golden boundaries; hard breaks and empty lines; empty buffer; adaptive
  fallback for a 34-character word; em dash and NBSP UAX #14 behavior; linear metric scaling;
  GPOS `AV` kerning plus override round-trips; glyph dictionaries and buffer clearing;
  Devanagari cluster shaping (5 glyphs for 6 code points).

## 2026-12-26 — A3: headless RenderingServer scene graph and command buffer

Upstream read before implementing:

- `servers/rendering/renderer_canvas_cull.h` and `.cpp`: `Item` fields (`z_index`,
  `z_relative`, child/command lists), `_cull_canvas_item` visibility/layer/Z propagation,
  `_attach_canvas_item_for_draw` modulation, and `free` detaching children and viewports.
- `servers/rendering/renderer_viewport.cpp`: `_canvas_get_transform`, `canvas_map` attachment,
  `viewport_attach_canvas`/`remove_canvas`, canvas stacking and transforms.
- `servers/rendering/renderer_scene_cull.cpp`: scenario instance lists, `instance_set_scenario`,
  and `free` clearing instance/scenario/camera references.
- `doc/classes/RenderingServer.xml`: method signatures, enum values and defaults for every
  registered method.

Implementation:

- `crates/bodot-servers/src/rendering/canvas.rs` is a typed 2D scene graph: canvases, items,
  insertion-ordered children and commands, transform/modulate/self-modulate inheritance,
  relative Z with the upstream `-4096..4096` clamp, visibility layers and draw indices.
- `crates/bodot-servers/src/rendering/scene.rs` owns viewports, canvas attachments, scenarios,
  cameras, mesh handles and 3D instances. Freeing a canvas, item, scenario, camera or viewport
  detaches every cross-reference instead of leaving stale RIDs.
- `crates/bodot-servers/src/rendering/collect.rs` implements `draw`/`force_draw`. It flattens
  canvas layers by `(layer, sublayer)`, composes global/canvas/item/command transforms, multiplies
  modulation, and emits one `CanvasDraw` per command. 3D instances are culled by visibility,
  camera layer mask, mesh base and transformed AABB, then sorted by distance.
- `crates/bodot-servers/src/rendering/class.rs` registers 52 `RenderingServer` methods, the
  `render_loop_enabled` property and 24 enum constants. `crates/bodot-scene/src/scaffold_classes.rs`
  loses its 540-row `RenderingServer` `nil_stub` table and `bag_classes.rs` stops re-registering
  the server classes during scene setup. `RenderingServer` is now an implemented engine singleton.
- The 3D mesh table stores handles only; surfaces, textures, materials and the device belong to
  A5. The 2D `TextureRectRegion` command is also the glyph hook on which text rasterization will
  build.

Verification:

- `cargo build --workspace`
- `cargo test --workspace` — 714 passed, 0 failed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check` — 6684 stub methods, exit 0
- New tests (`rendering::tests`): 1,000 canvas items with mixed visibility and two visibility
  layers yield exactly 700 ordered commands and an identical buffer on a second draw; hierarchy
  transform/modulation/Z ordering; 1,000 instances culled by camera mask (500 commands) and
  depth-sorted, with off-screen, behind-camera, beyond-far and unbased instances rejected;
  free/teardown removes every parent, child-viewport, scenario and mesh-base
  reference; the `RenderingServer` object exposes its property and methods through
  `Object::call`.

## 2026-12-26 — A4: DisplayServer headless + X11 window lifecycle

Upstream read before implementing:

- `servers/display/display_server.h`: the single virtual `DisplayServer` object, `WindowID`
  conventions (`MAIN_WINDOW_ID`, `INVALID_WINDOW_ID`), `ScreenID` selectors and feature flags.
- `servers/display/display_server.cpp`: feature probing, screen/window selector resolution,
  `window_get_*` argument order, clipboard dispatch and window flag/mode handling.
- `servers/display/display_server_headless.h` and `.cpp`: dummy screen values and the
  no-window behavior used by `--headless`.
- `platform/linuxbsd/x11/display_server_x11.cpp` and `display_server_x11.h`: X11 window
  creation, `_NET_WM_NAME`, `WM_PROTOCOLS`/`WM_DELETE_WINDOW`, EWMH state requests,
  `_NET_WORKAREA`, `WM_NORMAL_HINTS`, `WM_TRANSIENT_FOR`, pointer queries and cursor glyphs.
- `platform/linuxbsd/x11/detect.py`: the X11/XKB/GLX dependency split that makes a pure X11
  window backend possible without linking Xlib.
- `doc/classes/DisplayServer.xml`: every registered signature, default, enum value and signal.

Implementation:

- `crates/bodot-servers/src/display/backend.rs` defines a platform-neutral `DisplayBackend`
  trait and typed `WindowMode`, `WindowFlag`, `DisplayFeature`, `CursorShape`, `MouseMode`,
  `VSyncMode`, `ScreenOrientation`, lifecycle/IME events, `ScreenInfo`, `WindowInfo` and
  `WindowSpec`. `BackendCapabilities` is the single source for `has_feature`.
- `crates/bodot-servers/src/display/class.rs` registers 59 methods on a real `DisplayServer`
  singleton. The class resolves `SCREEN_OF_MAIN_WINDOW`/primary/mouse selectors, validates
  window IDs, and only exposes methods backed by a real operation. The previous 290-row
  `SCAFFOLD_158_ROWS` `nil_stub` table is deleted; the 231 absent methods stay in
  `parity_manifest.json` as `missing_methods`.
- `crates/bodot-servers/src/display/headless.rs` keeps a virtual 1280x720 screen and a real
  window table (geometry, mode, flags, focus, drawability, transient parent, VSync, clipboard,
  pointer and cursor state) so scene and editor tests exercise the same lifecycle as a desktop.
- `crates/bodot-servers/src/display/x11.rs` uses `x11rb` for a real X11 connection: window
  create/map/unmap/destroy, UTF-8 titles, EWMH fullscreen/maximize/above/attention requests,
  Motif decorations, size hints, transient parents, focus, pointer position/warp, cursor font
  glyphs, `_NET_WORKAREA`, and `CLIPBOARD`/`PRIMARY` selection ownership with
  `SelectionRequest`/`SelectionClear`. Unsupported window flags fail instead of being silently
  accepted.
- `DisplayServerState::from_environment` chooses X11 when `DISPLAY` is set and falls back to
  headless on connection failure; `BODOT_DISPLAY_DRIVER=headless|x11` overrides it.

Intentional differences:

- Headless owns a virtual window table; upstream headless has no window table. This is a test
  and editor substrate, not an upstream behavior claim.
- X11 clipboard reads return this process's owned selection. Reading another application's
  selection needs an asynchronous `SelectionNotify` path and is not registered yet.
- `window_request_attention` is a real EWMH request on X11 and a validated no-op on headless.
- Decoration geometry (`window_get_position_with_decorations`, `window_get_size_with_decorations`)
  and frame extents are not registered until `_NET_FRAME_EXTENTS` handling exists.
- Window input callbacks, IME, dialogs, accessibility, TTS, tray, capture, HDR, tablet and
  virtual-keyboard methods remain absent rather than returning plausible dummy values.

Verification:

- `cargo build --workspace`
- `cargo test --workspace` — 717 passed, 0 failed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check` — 6394 stub methods, exit 0
- New tests (`display::tests`): headless `DisplayServer` object through `Object::call` covering
  name/features/screens/window geometry/mode/flags/min-max/transient/focus/drawability/clipboard/
  pointer/cursor/cutouts/safe area/invalid window; a headless backend lifecycle test with child
  windows, transient parent, close events, screen orientation and error paths; and an X11
  lifecycle test under Xvfb that creates, titles, resizes, moves, flags, focuses, queries the
  clipboard, changes the cursor, creates a transient child and destroys it.

## 2026-12-27 — A5a: Vulkan RenderingDevice and golden offscreen frame

Upstream read before implementing:

- `servers/rendering/rendering_device_commons.h`: `DataFormat`, texture and
  buffer usage bits, texture type/sample rules.
- `servers/rendering/rendering_device_driver.h`: the `RenderingDeviceDriver`
  contract for buffers, textures, shaders, pipelines, command buffers,
  barriers and draw commands.
- `servers/rendering/rendering_device.cpp`: texture validation and creation,
  tightly packed `texture_get_data` readback, vertex buffer usage and
  initialization, graphics pipeline creation arguments.
- `drivers/vulkan/rendering_context_driver_vulkan.cpp`: physical-device
  enumeration, queue-family selection and logical-device creation.
- `drivers/vulkan/rendering_device_driver_vulkan.cpp`: device initialization,
  buffer allocation/alignment, staging updates, image creation and view
  creation, render-pass begin, viewport/scissor, draw and pipeline state.
- `doc/classes/RenderingDevice.xml`: public method and constant semantics for
  the class surface that A5b will register.

Implementation:

- `crates/bodot-drivers/src/rendering_device/types.rs` defines typed resource
  IDs, `DataFormat`, `BufferUsage`, `TextureUsage`, `TextureFormat`,
  `ShaderStageCode`, `PipelineDescriptor`, `ClearColor` and `DeviceInfo`.
  Usage bits intentionally match upstream values.
- `crates/bodot-drivers/src/rendering_device/mod.rs` defines the
  backend-neutral `RenderingBackend` trait and `RenderingDevice` wrapper. The
  trait is the seam for the GLES3 compatibility backend; the wrapper is the
  only type scene code will hold.
- `crates/bodot-drivers/src/rendering_device/vulkan/mod.rs` creates the Vulkan
  instance, picks a graphics queue, creates the logical device and command
  pool, owns resource tables, and allocates typed memory. Initialization uses
  an `InitGuard` so partial failure does not leak instance/device/pool handles.
- `resources.rs` implements GPU and CPU buffers, aligned allocation, mapped
  writes, staging copies and readback, 2D images with views/framebuffers,
  shader modules from SPIR-V, and texture readback for every mip level.
- `pipeline.rs` implements one color-attachment render pass per format,
  vertex-input/pipeline creation with dynamic viewport/scissor, render-pass
  recording, draw submission and readback layout barriers.
- `shaders/triangle.vert` and `triangle.frag` are the source for the committed
  `.spv` fixtures. The test uploads a GPU vertex buffer, renders a triangle into
  a 64x64 RGBA8 image, copies it back and compares every byte with
  `tests/golden/triangle.png`.

Intentional differences and limits:

- The public Rust API is immediate (`begin_render_pass`/`draw`/`submit`)
  rather than upstream's RID-based draw lists. This is the driver seam, not the
  `RenderingDevice` ClassInfo; A5b adds RID tables and draw-list translation.
- Buffers and images use direct `vkAllocateMemory`, not VMA. An allocator and
  memory budgets are required before the Android low-memory work.
- Only one graphics queue, one color attachment, one vertex binding (`vec2`)
  and one subpass exist. Descriptor sets, compute, depth/stencil, MSAA,
  multiview, storage images, indirect draws, async readback and timestamp
  queries remain unimplemented and return `Unsupported` or are absent.
- `CPU_READ` textures are rejected instead of pretending that an optimal-tiled
  image is directly CPU-readable.
- Vulkan tests skip with a printed reason when no ICD is installed. On this
  host lavapipe (`mesa-vulkan-drivers`) is the test device; the golden image is
  deterministic because the triangle and clear are solid colors.

Verification:

- `cargo build --workspace`
- `cargo test --workspace` — 721 passed, 0 failed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check` — 6394 stub methods, exit 0
- `cargo test -p bodot-drivers`: 64x64 offscreen triangle matches the golden
  PNG byte-for-byte; GPU buffer update/readback returns the written bytes and
  rejects an out-of-range read.

## 2026-12-27 — A5c: descriptor sets, samplers, uniform sets and textured canvas

Upstream read before implementing:

- `servers/rendering/rendering_device_binds.h` and `doc/classes/RDSamplerState.xml`,
  `RDShaderSPIRV.xml`, `RDTextureFormat.xml`, `RDUniform.xml`,
  `RDVertexAttribute.xml`: value-class fields, defaults, method semantics and
  the sampler/texture ID order for `UNIFORM_TYPE_SAMPLER_WITH_TEXTURE`.
- `servers/rendering/rendering_device.cpp`: uniform-set validation, the
  sampler-then-texture pair rule, and texture usage requirements for sampling.
- `servers/rendering/renderer_canvas_cull.cpp` and
  `servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp`: canvas item
  ordering and the translation of textured canvas items into draw lists.

Implementation:

- `crates/bodot-servers/src/rendering/rd_classes/` replaces the five scaffold
  rows with typed state and named modules (`sampler`, `shader_spirv`,
  `texture_format`, `uniform`, `vertex_attribute`). Defaults match 4.8, and
  each class is exercised through `Object::set`/`Object::call`.
- `RenderingDevice.sampler_create`, `uniform_set_create` and
  `uniform_set_is_valid` now allocate real driver resources. Uniform types 0,
  1, 2, 7 and 8 are translated; unsupported types return an error instead of a
  fake RID.
- `gpu_storage.rs` owns RenderingServer textures, samplers, uniform sets and
  mesh vertex/index buffers. `texture_2d_create/update/get/free/is_valid` and
  `mesh_get_surface_count` are registered on `RenderingServer`; texture
  creation converts `Image` to RGBA8 before upload.
- `gpu_submit` batches run-length-adjacent canvas draws by texture, emits UVs
  for `TextureRect`, `TextureRectRegion` and textured polygons, and binds one
  combined image sampler per batch. Solid draws use a permanent white texture.
- `texture_data_impl` restores the image's previous layout after readback, so a
  texture remains sampleable after `texture_2d_get`.
- Textured rects now use the Vulkan NDC convention (`-1` is the top edge) and
  the solid-canvas golden was regenerated to match.

Intentional differences and limits:

- Uniform arrays, storage images and separate image/sampler bindings are not
  accepted by the Vulkan backend yet; only scalar combined image samplers are
  bound in the canvas path.
- `texture_2d_update` rejects layers above zero until array textures have a
  driver path. It does not silently update layer 0.
- The canvas renderer still has no scissor/clip rect, antialiasing, mesh draws,
  3D draws, multiple attachments, MSAA or depth. Those commands stay counted
  as skipped or remain absent from ClassInfo.
- Mesh surfaces own GPU buffers and expose their counts, but mesh drawing is
  still absent; the 3D draw-list milestone will consume them.
- `gpu_storage` is a process-wide mutex around one device. This matches the
  current single-render-thread model, not a multi-window renderer.

Verification:

- `cargo build --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check`
- `cargo test -p bodot-servers --test gpu_canvas_textured`: checker texture,
  region UVs, tint and vertex/index mesh storage; 64x64 frame matches
  `tests/golden/canvas_textured.png` and allocation count returns to baseline.

## 2026-12-27 — A5d: depth buffer, indexed mesh draws and the 3D scene path

Upstream read before implementing:

- `drivers/vulkan/rendering_device_driver_vulkan.cpp`: the depth-format table
  (`D32_SFLOAT`, `D24_UNORM_S8_UINT`), render-pass attachment references,
  rasterization cull/front-face state, pipeline depth/stencil state and
  `command_render_draw_indexed` (`vkCmdDrawIndexed`).
- `servers/rendering/renderer_rd/forward_mobile/render_forward_mobile.cpp`:
  cull-mode selection for the mobile renderer's pipeline variants.
- `servers/rendering/renderer_rd/shaders/forward_mobile/scene_forward_mobile.glsl`:
  the scene vertex transform into clip space. Bodot's simplified scene shader
  applies the same model × view × projection chain with Vulkan's Y flip and
  [0, 1] depth remap.
- `servers/rendering/renderer_rd/storage_rd/mesh_storage.cpp`: vertex-buffer
  creation, index-buffer creation and `index_array_create` for surfaces.
- `servers/rendering/rendering_server.cpp`: the
  `mesh_add_surface_from_arrays` wrapper and `rendering_server_enums.h`
  `ArrayType`/`PrimitiveType` values.

Implementation:

- `DataFormat` now carries `D32Sfloat` and `D24UnormS8Uint`; the Vulkan device
  picks `D32_SFLOAT` when it supports depth attachment, with `D24_UNORM_S8_UINT`
  as the fallback. Depth images get the correct depth or depth/stencil aspect.
- Render passes are cached by `(color format, Option<depth format>)`. A depth
  pass stores the depth attachment in `DEPTH_STENCIL_ATTACHMENT_OPTIMAL`; a
  transient framebuffer pairs the color and depth views and is destroyed after
  submission.
- `PipelineDescriptor` now has `front_face` and optional `DepthState` (format,
  test, write, compare). Vulkan maps the compare operator, cull mode and front
  face into `VkPipelineRasterizationStateCreateInfo` and
  `VkPipelineDepthStencilStateCreateInfo`.
- `RenderingBackend` adds `bind_index_buffer` and `draw_indexed`. Mesh index
  buffers use 32-bit indices, so the backend binds `VK_INDEX_TYPE_UINT32`.
- `RenderingServer.mesh_add_surface_from_arrays` decodes `ARRAY_VERTEX`,
  optional `ARRAY_NORMAL`/`ARRAY_COLOR`/`ARRAY_TEX_UV` and optional
  `ARRAY_INDEX` into typed `MeshVertex`/`MeshSurface` CPU data. Missing
  normals, colors and UVs receive neutral values; missing indices are generated
  as a sequential index list. Blend shapes, LOD dictionaries and unsupported
  attribute arrays return an error instead of being ignored.
- Mesh surfaces are CPU-resident in `scene`, so mesh creation and array
  registration work without a GPU. `gpu_storage` uploads a mesh lazily on its
  first GPU frame, keyed by a surface generation counter, and frees the old
  buffers when the surface list changes or the RID is freed.
- The 3D path consumes `RenderCommand::SceneInstance`, builds
  model × view × projection with the camera's stored view transform, and draws
  each triangle surface with its vertex/index buffers and a per-draw UBO
  containing the MVP and a white albedo tint. The cached scene pipeline enables
  depth test/write (`LESS`) and binds the scene shader's UBO at set 0, binding 0.
- The camera culling path now treats `CameraInfo.transform` as the view matrix,
  matching the doc comment and the GPU path instead of inverting it twice.
- Unit tests cover mesh-array decoding and headless CPU residency. Driver tests
  draw two overlapping indexed quads at different depths in both submission
  orders and assert the nearer quad wins. The integration test renders a
  coloured cube through `RenderingServer` → `gpu_storage` → `gpu_submit` →
  Vulkan and compares it byte-for-byte with `tests/golden/scene_3d.png`.
  Allocation count and driver memory bytes return to baseline after teardown.

Intentional differences and limits:

- The scene shader is unlit and uses vertex color × a constant white tint.
  There is no lighting, shadow map, PBR material, texture sampling, normal
  mapping, fog, GI, environment, transparency sorting or material override.
  Those remain for the forward-renderer milestones.
- Only triangle surfaces are drawn by the 3D pipeline; point, line and strip
  surfaces are rejected with an error. There is no blend-shape, skinning, LOD,
  multimesh, instancing or mesh compression path.
- One uniform buffer and descriptor set are allocated per surface draw. This is
  correct and leak-free but allocation-heavy; dynamic offsets or a per-frame
  uniform arena are needed before real scenes.
- Depth uses a single attachment with no MSAA, resolve, stencil operations or
  reversed-Z. The render pass still clears every frame and uses transient
  color/depth framebuffers.
- `RenderingDevice.framebuffer_format_create` still accepts one color
  attachment only. The driver and `RenderingServer` path support depth, but the
  public `RenderingDevice` class cannot yet describe a depth attachment, so
  `render_pipeline_create` leaves its depth-state argument unused.
- The canvas and 3D path can share a frame when 3D draws exist; the canvas
  pipeline is created as depth-compatible with depth test/write disabled.
- Mesh data remains on the CPU after upload so headless scenes and future
  serialization have the source arrays. A memory budget/eviction policy is not
  implemented yet.

Verification:

- `cargo build --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `python3 tools/sync_manifest_status.py --check`
- driver depth test in both submission orders; `gpu_scene_3d` golden frame;
  mesh allocation and memory baseline restored after `free_rid`.

## A6 Android runtime core (2026-12-27)

Upstream reference:

- `platform/android/display_server_android.{h,cpp}`: single main window,
  display size, safe area/cutouts, `virtual_keyboard_*`, `window_can_draw`,
  `reset_window`, `notify_surface_changed`.
- `platform/android/os_android.{h,cpp}`: native window and display-size
  ownership, focus in/out and vibration entry points.
- `platform/android/android_input_handler.{h,cpp}`: touch snapshots, pointer
  IDs, move delta, magnify/pan, joypad axis/button handling.
- `platform/android/java/lib/src/main/java/org/godotengine/godot/Godot.kt`
  and `GodotInputHandler.java`: activity start/resume/pause/stop ordering,
  input dispatch, IME and thermal/battery signals.
- `platform/android/api/jni_singleton.h`: only to confirm that JNI singletons
  are method bridges, not lifecycle state owners.
- `drivers/vulkan/rendering_context_driver_vulkan.cpp` and
  `platform/android/rendering_context_driver_vulkan_android.cpp`:
  `VK_KHR_android_surface`, surface create/size/vsync/destroy contract.

Implementation:

- `bodot-platform/src/android/lifecycle.rs` models activity phase and surface
  separately. Surfaces carry a generation and native window handle; destroy,
  stop and recreation invalidate every old token. Out-of-order activity events
  are rejected, while `surfaceDestroyed` after `stop` is treated as redundant.
- `input.rs` preserves Android pointer IDs, pressure, tilt and orientation,
  emits down/move/up/cancel from complete frame snapshots and recognizes tap,
  double-tap, long-press, pan, pinch and rotation deterministically. Gesture
  taps are delayed until the double-tap window closes; cancellation clears all
  gesture state. Gamepad sticks use a rescaled radial deadzone. Haptics use a
  bounded request queue.
- `insets.rs` combines system bars and cutouts by maximum edge, then removes
  the IME band from the bottom of the safe area. The resulting usable viewport
  is exact in portrait and landscape, with density-independent conversion for
  UI layout.
- `pacing.rs` caps target FPS from `PowerManager` thermal status and battery
  level. Thermal warnings step down immediately; cooling raises the cap one
  step per interval instead of jumping back to full speed.
- `display.rs` implements A4's `DisplayBackend` for the single Android main
  window, exposing screen size/DPI/safe area/cutouts, lifecycle events, IME
  state, touch/gesture draining, thermal/battery pacing and a surface token
  that is cleared when the window is destroyed.
- `ffi.rs` is compiled only for `target_os = "android"` and wraps the real
  `ANativeWindow` NDK reference-counting, size, format and buffer geometry
  entry points. The host build does not need the NDK.

Exit tests:

- Rapid pause/resume, surface destroy/recreate at a new size, stale-token
  rejection, memory trim levels, duplicate/zero-sized surfaces and
  out-of-order activity events.
- Simultaneous pointers, cancellation mid-gesture, tap/double-tap/long-press
  timing, drag pan delta, two-finger pinch scale and rotation, stylus
  pressure/tilt preservation.
- Portrait/landscape cutout plus IME viewport rectangles, invalid inset
  clamping, density conversion and cutout clipping.
- Thermal moderate/severe/critical step-down, gradual cooling recovery,
  separate low/critical battery caps and combined minimum policy.
- `AndroidDisplayBackend` through `DisplayBackend`: window/size/drawability,
  surface recreation, safe area, IME, touch stream, pause cancellation,
  thermal/memory events and explicit lifecycle events.

Open until NDK/hardware validation:

- This host has no `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `ANDROID_NDK_HOME`,
  `adb`, Android target or emulator image. No APK, JNI activity registration,
  real `ANativeWindow`, Vulkan swapchain/present or hardware pause/resume test
  was run.
- `AndroidDisplayBackend` is not yet registered as the `DisplayServer` backend
  in `bodot-main`, and there is no Java/Kotlin host or `android-activity`
  dependency. `ffi.rs` is an NDK boundary, not an Activity implementation.
- Vulkan surface/swapchain creation and GLES3 fallback remain in
  `bodot-drivers`/Android platform work; this milestone supplies the state and
  input contract they consume.
- Sensors, camera, Android gamepad event parsing, haptics JNI calls, mouse,
  multi-window/PiP, dialogs, TTS, accessibility and status indicators are not
  implemented. Gamepad deadzone normalization and the haptic request queue are
  platform-independent cores only.
- Requested screen orientation is recorded; the OS rotation must still be
  applied by the Android host and reported through `DisplayMetrics`.

## S3/S4 — Physics servers (2026-12-26)

### Upstream read

- `servers/physics_3d/physics_server_3d_enums.h` for space/body/shape enum
  order and defaults.
- `modules/godot_physics_3d/godot_step_3d.cpp` for the step order: integrate
  forces, collect pairs, setup/solve constraints, integrate velocities.
- `modules/godot_physics_3d/godot_body_pair_3d.cpp` for contact bias, normal
  and tangent impulse accumulation and the bias impulse clamp.
- `modules/godot_physics_3d/godot_space_3d.cpp` for solver defaults and
  `GLOBAL_GET` values.
- `servers/physics_2d/physics_server_2d_enums.h`,
  `modules/godot_physics_2d/godot_step_2d.cpp` and
  `modules/godot_physics_2d/godot_body_pair_2d.cpp` for the 2D equivalents.

### Implemented

- `PhysicsServer3D`: AABB broadphase over space bodies, sphere/sphere,
  sphere/box, world-boundary and box/box contacts (15-axis SAT), sequential
  impulse solving with upstream contact bias, Coulomb friction, joint solving,
  sleeping, CCD sweeps and area gravity overrides. Box contact points are
  ordered so the normal points from body A to body B, matching
  `godot_body_pair_3d.cpp`.
- `PhysicsServer2D`: circle/box/capsule/segment/concave contacts, sequential
  impulses, friction, Baumgarte bias, pin/groove/damped-spring joints, CCD,
  area monitoring and deterministic stepping. `ContactPoint` no longer carries
  an unused correction depth; the solver uses the upstream bias formula
  `-bias * inv_dt * min(0, -depth + max_penetration)`.
- Space and body parameters are indexed by the upstream enum values, so
  GDScript `PhysicsServer2D.space_set_param(space, SPACE_PARAM_SOLVER_ITERATIONS, n)`
  addresses the same slot as Godot. A test pins the enum values and defaults.
- A hanging 3D pin-joint bob remains within 0.2 m of its anchor after 120
  steps; the 100-circle 2D scene settles on the floor and produces identical
  positions and speeds on a second run. The 100-box settled positions are
  pinned by `crates/bodot-servers/tests/golden/physics3d_hundred_boxes.txt`
  to 1e-3 m.

### Deviations and open work

- The 3D broadphase is a direct AABB pair scan, not a BVH. It is deterministic
  and adequate for the 100-body exit test, but large worlds need a broadphase
  tree.
- 3D box/box contacts expose one manifold point, where upstream generates up to
  four. Stacking is stable in the test scene but edge contacts and friction
  torque are less accurate than Godot's manifolds.
- Capsules, cylinders, convex and concave 3D shapes fall back to their world
  AABBs. They do not tunnel through the test floor, but they are conservative
  rather than exact narrow phase.
- The 3D solver folds Baumgarte bias into the normal impulse. Upstream keeps a
  separate bias velocity and bias impulse (`biased_linear_velocity`); deep
  stacks can therefore settle at a different penetration.
- The 2D solver does not implement Godot's island partitioning, worker-thread
  solving or a persistent warm-start cache. Contacts are rebuilt each step.
- Both servers are CPU-only single-threaded implementations. No threading,
  determinism across architectures or large-scene performance claim is made.

### Exit tests

- `physics_3d::tests::hundred_boxes_settle_on_a_plane`
- `physics_3d::tests::box_rests_on_a_world_boundary`
- `physics_3d::tests::ccd_stops_a_fast_box_at_a_thin_floor`
- `physics_3d::tests::pin_joint_holds_a_hanging_body`
- `physics_2d::tests::hundred_circles_settle_deterministically`
- `physics_2d::tests::world_boundary_stops_a_falling_circle`
- `physics_2d::tests::concave_segments_support_a_box`
- `physics_2d::tests::space_parameters_use_upstream_indices_and_defaults`

The full workspace test run also needs a Vulkan ICD for the A5 tests. This
container required `mesa-vulkan-drivers`; the physics tests themselves are
CPU-only.

## S5 / B7: Label, LinkButton and TextEdit (2026-12-27)

Upstream reference: `scene/gui/text_edit.cpp` (`_set_text`, `set_text`,
`set_caret_line`, `set_caret_column`, `set_selection_origin_line`,
`set_selection_origin_column`, `get_indent_level`,
`get_first_non_whitespace_column`, `get_line_width`, `get_line_height`,
`get_visible_line_count_in_range`, `is_line_in_viewport`, `search`,
`get_line_ranges_from_carets`, `get_selection_line`/`get_selection_column`,
`get_selection_at_line_column`) and `doc/classes/TextEdit.xml`. Label and
LinkButton were rebuilt from `scene/gui/label.cpp` and
`scene/gui/link_button.cpp` in the same milestone.

`Label` and `LinkButton` are typed classes with complete documented properties;
`Label` registers all six documented methods and is exercised by five tests.
`LinkButton` has no documented methods in 4.8, only properties and the
`pressed`/`toggled` behaviour inherited from `BaseButton`. `TextEdit` now owns a
typed line buffer and caret list, shaped layout through `gui_text`, selection
with multiple carets, undo/redo, clipboard, search, IME composition, line
queries and keyboard/pointer input. It registers 102 of the 161 documented
methods and all 50 documented properties. The 59 absent methods are listed in
`parity_manifest.json` under `missing_methods`; none is registered as a
nil-returning stub.

Deviations:

- Undo stores a full-buffer snapshot per edit, capped at 256 entries. Upstream
  stores reversible text operations. The result is correctness at the cost of
  memory proportional to buffer size and undo depth.
- Clipboard and primary clipboard are per-instance string fields. The display
  layer owns the real system clipboard, so copying in one `TextEdit` does not
  reach another process.
- Gutters, minimap, scrollbar objects, syntax highlighting, line background
  colours, drag-and-drop and the context menu are absent. The methods that own
  them are not registered.
- `search` compares case-folded characters one by one and treats word
  boundaries as ASCII alphanumerics plus `_`. Upstream uses `TextServer` word
  breaks, so mixed-script whole-word search can differ.
- `get_line_column_at_pos` clamps to wrapped visual line bounds; upstream also
  reports the exact x offset of the caret within the shaped line.

Exit tests (all passing):

- `text_edit::class::tests::defaults_match_the_class_reference`
- `text_edit::class::tests::set_text_splits_lines_and_keeps_trailing_empties`
- `text_edit::class::tests::typing_replaces_selection_and_backspace_joins_lines`
- `text_edit::class::tests::composite_character_backspace_removes_the_whole_grapheme`
- `text_edit::class::tests::undo_and_redo_restore_text_and_carets`
- `text_edit::class::tests::multiple_carets_insert_independently`
- `text_edit::class::tests::line_operations_insert_remove_and_swap`
- `text_edit::class::tests::search_honours_case_whole_words_and_backwards`
- `text_edit::class::tests::word_queries_and_indentation_follow_upstream`
- `text_edit::class::tests::ime_composition_is_visible_and_committed`
- `text_edit::class::tests::keyboard_input_inserts_unicode_and_backspaces`
- `text_edit::class::tests::version_tracks_edits_until_tagged`
- `text_edit::class::tests::caret_draw_positions_follow_shaped_columns`
- `label::tests` (5 tests)
- `link_button::tests` (3 tests)

`tools/sync_manifest_status.py` now recognises qualified method builders and
`fn methods() -> Vec<MethodInfo>` tables, so the manifest counts the methods
that are actually registered.

## B6: RichTextLabel (2026-12-27)

Upstream reference read before implementing:

- `scene/gui/rich_text_label.h` — item types, list/meta/image constants and the
  `RichTextLabel` surface.
- `scene/gui/rich_text_label.cpp` — `add_text`, `_add_item`, `append_text`,
  `parse_bbcode`, `push_*`, `pop`/`pop_all`/`pop_context`, `clear`,
  `_get_tag_value`, `_find_unquoted`, `_split_unquoted`, `get_parsed_text`,
  `get_total_character_count`, `get_paragraph_count`, `get_line_count`,
  `get_line_range`, `get_line_height`, `get_line_width`, `get_line_offset`,
  `get_paragraph_offset`, `get_content_width`, `get_content_height`,
  `set_text`, `_apply_translation`, `set_use_bbcode`, meta signal emission and
  `_gui_input`.
- `doc/classes/RichTextLabel.xml` — property defaults, method signatures,
  constants and signal descriptions.

`crates/bodot-scene/src/rich_text_label/` replaces the generated scaffold rows
with three typed modules:

- `mod.rs` owns the item arena, style stack, parser-independent editing API,
  paragraph/line construction, meta ranges and selection.
- `bbcode.rs` parses the documented BBCode tags into typed items and keeps the
  upstream literal-text behavior for unknown, mismatched and unclosed tags.
- `class.rs` mirrors the ClassDB surface and binds only implemented methods.

The class registers 53 of 79 documented methods, all 36 documented properties,
all 26 documented constants and four signals (`finished`, `meta_clicked`,
`meta_hover_started`, `meta_hover_ended`). Eight tests cover defaults, nested
styles, malformed tags, parsed text, push/pop stack balance, shaped wrapping,
character/paragraph queries, `select_all`, clear and meta clicks. The 26
unregistered methods are listed in `parity_manifest.json` under
`missing_methods`; none is a nil-returning stub.

Deviations:

- Layout is recomputed from the current control width instead of cached line
  buffers. The item tree is unchanged, but every query remeasures shaped text.
- All runs use the shared GUI face and metrics. `[b]`/`[i]`/`[font_size]` carry
  typed style state for the future renderer, but do not yet change glyph
  advances, so wrapping is based on regular-font widths.
- Paragraph tags set the current paragraph alignment. Closing one does not force
  a second paragraph; following text remains in that paragraph, matching the
  upstream item stack rather than a separate line buffer.
- BBCode image tags become a typed placeholder item with a single-character
  parsed width. `add_image` and `update_image` are absent because Texture2D and
  RenderingServer texture binding are not wired here.
- Tables, cells, drop caps, custom `RichTextEffect`s, fonts, menus, scrollbars
  and paragraph removal are absent. Their methods are not registered.
- Meta hit testing maps a pointer position through shaped character advances,
  then through the meta ranges. Drag selection and hover tooltips are not
  implemented.
- `visible_characters`/`visible_ratio` truncate line layout and are kept in
  sync, but `visible_characters_behavior`, vertical alignment, bidi overrides,
  justification, tab stops, `fit_content`, `resize_font_to_fit` and scroll
  following are stored without a renderer or viewport to act on.
- Processing is synchronous and `is_finished` is always true; `threaded` is
  accepted but ignored.

Exit tests (all passing):

- `rich_text_label::class::tests::defaults_match_the_class_reference`
- `rich_text_label::class::tests::bbcode_builds_typed_styles_and_parsed_text`
- `rich_text_label::class::tests::nested_tags_and_malformed_tags_stay_stable`
- `rich_text_label::class::tests::push_and_pop_keep_the_item_stack_balanced`
- `rich_text_label::class::tests::wrapping_uses_shaped_line_ranges`
- `rich_text_label::class::tests::meta_click_emits_the_url_and_clear_resets_content`
- `rich_text_label::class::tests::paragraph_and_character_queries_cover_newlines`
- `rich_text_label::class::tests::visible_characters_truncate_layout_and_sync_ratio`


## B7: Curve and gradient resources (2026-12-26)

Upstream reference read before implementing:

- `scene/resources/curve.cpp` and `scene/resources/curve.h` — point storage,
  lower-bound `get_index`, cubic sampling, baking and closest-point queries.
- `scene/resources/gradient.cpp` and `scene/resources/gradient.h` — stop
  storage, sorting, `get_color_at_offset`, interpolation and color-space enums.
- `scene/resources/gradient_texture.cpp` and
  `scene/resources/gradient_texture.h` — 1D/2D fills, HDR storage, image sizes
  and gradient change notification.
- `scene/3d/path_3d.cpp` — `Path3D` curve ownership.
- `doc/classes/{Curve,Curve2D,Curve3D,Gradient,GradientTexture1D,GradientTexture2D}.xml`
  — public surface, defaults and enum values.

`Curve`, `Curve2D`, `Curve3D`, `Gradient`, `GradientTexture1D` and
`GradientTexture2D` now have typed state instead of bag/scaffold storage.
`Curve2D` and the gradient textures no longer appear in
`scaffold_classes.rs`; their dead generic rows were removed. The duplicate
manual Curve/Gradient helpers in `bag_classes.rs` were deleted, and the
scaffold generator excludes all six classes.

Implementation notes:

- `Curve::get_index` now reproduces the upstream lower-bound binary search.
  The previous `partition_point` returned the last point for offsets between
  the final two points, so `sample(0.5)` on a straight two-point curve
  returned the endpoint instead of the interpolated value.
- `Curve3D` bakes with parallel-transport frames and parabolic up vectors,
  including the `up_vector_enabled = false` path, and implements
  `sample_baked_with_rotation`, closest point/offset and point property
  accessors.
- Gradient interpolation supports Linear, Constant and Cubic modes in sRGB,
  linear sRGB and Oklab. Stops are sorted before sampling, matching upstream.
- Gradient textures build their backing `Image` from gradient samples with
  linear, radial, square and conic 2D fills, repeat modes and optional HDR
  storage.

Deviations:

- Gradient textures are rebuilt synchronously when read. Upstream defers the
  rebuild through `call_deferred`; the resulting images are the same.
- No `RenderingServer` texture RID is allocated. `get_image` returns the
  typed `Image` directly until the texture resource owns a real texture.
- The gradient change signal is observed at read time rather than connected as
  a `Callable`; the state is still rebuilt after the gradient changes.

Exit tests (all passing):

- `curve::tests::samples_between_points`
- `curve::tests::point_count_and_ranges_follow_points`
- `curve_2d::tests::baked_length_and_sampling`
- `curve_2d::tests::point_count_setter_creates_points`
- `curve_3d::tests::points_and_baked_length`
- `curve_3d::tests::sampling_walks_the_curve`
- `curve_3d::tests::tessellate_and_rotation_frames`
- `curve_3d::tests::indexed_point_properties_resolve`
- `curve_3d::tests::path3d_holds_a_curve`
- `gradient::tests::default_gradient_is_black_to_white`
- `gradient::tests::interpolation_modes_and_offsets`
- `gradient::tests::oklab_round_trips_endpoints`
- `gradient_texture::tests::one_dimensional_texture_follows_the_gradient`
- `gradient_texture::tests::linear_fill_projects_onto_the_segment`
- `gradient_texture::tests::missing_gradient_yields_no_image`

## Core math/geometry builtins completed (2026-12-26)

Read upstream implementations and XML before writing each surface:

- `core/math/vector2i.h`, `vector2i.cpp`
- `core/math/vector3i.h`, `vector3i.cpp`
- `core/math/vector4i.h`, `vector4i.cpp`
- `core/math/rect2i.h`, `rect2i.cpp`
- `core/math/quaternion.h`, `quaternion.cpp`
- `core/math/projection.h`, `projection.cpp`
- `core/math/plane.h`, `plane.cpp`
- `core/math/color.h`, `color.cpp` (including `thirdparty/misc/ok_color.h`)
- `doc/classes/{Vector2i,Vector3i,Vector4i,Rect2i,Quaternion,Projection,Plane,Color}.xml`

`Vector2i`, `Vector3i`, `Vector4i`, `Rect2i`, `Quaternion`,
`Projection`, `Plane` and `Color` now use typed native state in
`crates/bodot-scene/src/math_classes/`. Their XML methods, properties and
defaults are exposed through the shared `MethodSpec` dispatcher, and the
eight classes are excluded from `tools/scaffold_classes.py`. None of them had
live scaffold rows, so `scaffold_classes.rs` is unchanged.

Missing pieces supplied in `bodot-core` rather than duplicated in the scene
layer:

- `Color::hex64`, `from_ok_hsl`, `set_ok_hsl` and the OKHSL getters. The
  OKHSL implementation ports Godot's `ok_color` conversion, including cusp
  search and row interpolation, rather than substituting a plain HSL variant.
- `Projection::create_perspective_hmd`, `create_for_hmd`,
  `set_perspective_hmd` and `set_for_hmd`.

Deviations:

- `Projection::inverse` uses Gauss-Jordan elimination instead of upstream's
  explicit cofactor inverse. Both return `Projection::ZERO` for singular
  matrices and agree within float tolerance for supported projections.
- Invalid `Rect2i.grow_side` sides return a `String` error instead of hitting
  upstream's assertion. The four valid sides use the same integer math.


## B11 editor viewports, input routing and layout persistence (2026-12-26)

Read upstream before writing the overlays and persistence:

- `editor/scene/canvas_item_editor_plugin.cpp` (`_draw_grid`, `_draw_axis`,
  `_draw_viewport`)
- `editor/scene/3d/node_3d_editor_plugin.cpp` (`_init_grid`, grid shader,
  editor settings for grid size, colors and primary steps)
- `editor/scene/3d/node_3d_editor_viewport.cpp` (axis colors and transform
  gizmo drawing)
- `editor/settings/editor_settings.cpp` (`editors/2d/grid_color`,
  `editors/3d/{primary,secondary}_grid_color`, grid size and division levels)
- `editor/themes/theme_modern.cpp` (`axis_x_color`, `axis_y_color`,
  `axis_z_color`)
- `editor/editor_node.cpp` (`_save_editor_layout`, `_load_editor_layout`,
  `editor_layout.cfg`)
- `editor/docks/editor_dock_manager.cpp` (`save_docks_to_config`,
  `load_docks_from_config`)

Implemented:

- The main viewport is no longer an empty central rect. `View2D` draws the
  8 px grid with a primary line every eight cells and red/green origin axes;
  `View3D` draws an adaptive ground grid with upstream primary/secondary colors
  and a red/green/blue translate gizmo. Both clip every emitted segment to the
  viewport rect.
- 3D grid segments are clipped against the camera near plane before
  projection. Without that, every ground line running behind the eye lost an
  endpoint and the grid collapsed into horizon-parallel stripes.
- `EditorViewports` shares the 2D camera, 3D orbit camera and gizmo origin
  between the renderer and input router. Resizing the central viewport keeps
  the world point at the old centre instead of letting the origin drift.
- `InputRouter` enforces one priority order and locks the active pointer ID:
  active drag, compact touch bar, dock splitter, gizmo axis, then camera.
  Splitter drags cannot become camera orbits; a second pointer cannot steal a
  gizmo drag; cancel releases the lock. Android touch and gesture events use
  the same router.
- `layout_config` saves `editor_layout.cfg` through `ConfigFile`: preset,
  main screen, and each dock's visibility, collapsed state, extent and split
  ratio. Loading re-applies values through `resize_dock`/`set_dock_ratio`, so a
  corrupt or hostile file cannot squeeze the viewport below its minimum.
  `EditorInterface::save_layout`/`load_layout` expose the same path.
- Two committed golden frames cover the full desktop shell with shaped text,
  docks, scene tree, inspector, 2D grid/origin and 3D grid/gizmo.

Deviations:

- Godot renders the 3D grid as a shader mesh in a SubViewport and composites
  its texture into the editor. Bodot has no SubViewport texture compositor yet,
  so the editor grid and gizmo are projected into A3 canvas lines. Scene
  content still uses the A5d 3D command path; this overlay choice is limited to
  editor chrome.
- The config section names are `[editor]` and `[dock:<id>]` rather than
  upstream's `[docks]` and `[docks/<name>]`. The values and clamping are
  equivalent, and the file stays a normal Godot `ConfigFile`.
- Open scenes, plugin window layout and floating dock windows are not written
  yet; only the central dock layout and main screen are persisted.

Exit tests:

- `input_router::tests::splitter_drag_owns_the_pointer_and_never_orbits`
- `input_router::tests::gizmo_drag_owns_its_pointer_id`
- `input_router::tests::cancel_releases_the_lock_cleanly`
- `input_router::tests::android_touch_bar_wins_over_the_camera`
- `layout_config::tests::layout_round_trips_extents_visibility_and_screen`
- `layout_config::tests::reload_clamps_out_of_bounds_values`
- `layout_config::tests::missing_or_invalid_fields_keep_the_current_layout`
- `editor_renderer::tests::viewports_emit_2d_grid_and_3d_gizmo_inside_their_rect`
- `viewport_render::tests::clips_segments_to_the_viewport_rect`
- `editor_frame::desktop_2d_editor_frame_matches_golden`
- `editor_frame::desktop_3d_editor_frame_matches_golden`


## B12 interactive viewport transforms (2026-12-26)

Read upstream before writing the drag path:

- `editor/scene/3d/node_3d_editor_viewport.cpp` (`begin_transform`,
  `update_transform`, `_compute_transform`, `commit_transform`, `snapf`)
- `editor/scene/3d/node_3d_editor_plugin.cpp` (`tool_mode`, `local_coords`,
  snap and fine-step editor settings)
- `editor/scene/canvas_item_editor_plugin.cpp` (`_compute_edit`, drag start,
  drag commit and cancel)
- `scene/2d/node_2d.cpp` (`set_global_transform`, `get_global_transform`)
- `scene/3d/node_3d.cpp` (`set_global_transform`, `get_global_transform`)

Implemented:

- `gizmo.rs` now has one typed `TransformMode`/`TransformSpace` model, typed
  snap steps, 2D and 3D hit testing, and rotate-ring and scale-handle targets.
  Touch uses a larger hit tolerance than mouse.
- `transform_drag.rs` owns the pre-drag local and global transforms of every
  selected node. `preview` writes only live node state; `cancel` restores the
  captured local transform exactly; `commit` records one grouped
  `PropertyEdit` per changed node in a single undo action.
- 3D translation follows the projected gizmo axis; local rotation uses
  `rotated_local`, global rotation rotates about the gizmo origin, and local
  scale uses `Basis::scaled_local`. 2D uses the same split through
  `Transform2D`.
- `InputRouter::route_pointer_with_scene` locks the pointer ID for the whole
  drag, previews on move, commits on release and restores on cancel. The
  inspector refreshes after preview, commit, undo and redo; `EditorViewports`
  re-centres the gizmo after the same events.
- `EditorRenderer` draws translate/scale handles and rotate rings in both
  viewports, using global or local axes. The 2D golden frame was regenerated
  for the thicker, mode-aware handles.

Deviations:

- 3D axis translation and scale use the projected screen axis with the
  constant gizmo length, not upstream's ray/plane intersection. This keeps the
  handle motion stable on low-end touch screens and is covered by exact
  global/local transform tests.
- The editor gizmo is still an A3 canvas overlay rather than a SubViewport
  mesh; scene content keeps using the A5d 3D path.
- Global 2D/3D rotation uses the pointer angle around the projected gizmo
  origin. Upstream also supports view-plane picking; that is equivalent for
  the axis drags covered here.

Exit tests:

- `transform_drag::tests::translate_3d_global_and_local_are_exact`
- `transform_drag::tests::rotate_and_scale_3d_are_exact_in_both_spaces`
- `transform_drag::tests::snap_matches_exact_multiples_and_cancel_leaves_no_history`
- `transform_drag::tests::translate_2d_global_and_local_are_exact`
- `transform_drag::tests::rotate_and_scale_2d_are_exact`
- `transform_drag::tests::router_commit_undo_redo_keeps_inspector_and_gizmo_in_sync`
- `transform_drag::tests::router_2d_translate_commit_and_cancel_are_exact`
- `gizmo::tests::picks_the_axis_nearest_to_the_pointer`
- `gizmo::tests::rotate_rings_are_hit_on_each_axis`
- `gizmo::tests::touch_uses_a_larger_tolerance`
- `editor_frame::desktop_2d_editor_frame_matches_golden`
- `editor_frame::desktop_3d_editor_frame_matches_golden`


## B13 transform ergonomics (2026-12-26)

Read upstream before changing the gizmo:

- `editor/scene/3d/node_3d_editor_viewport.cpp` — plane grabbers in
  `_transform_gizmo_select`, `TRANSFORM_XY`/`XZ`/`YZ` in `update_transform`,
  multi-selection origin capture and `_compute_transform`
- `editor/scene/3d/node_3d_editor_plugin.cpp` — average `gizmo_center`,
  `local_gizmo_coords`, tool mode and snap settings
- `editor/scene/canvas_item_editor_plugin.cpp` — per-item selection rectangles,
  `_edit_get_rect` and drag helpers
- `scene/2d/node_2d.cpp`, `scene/3d/node_3d.cpp` — global transform accessors

Implemented:

- `PlaneAxis::{PlaneXY, PlaneXZ, PlaneYZ}` names the two free axes; the third is
  the normal. `hit_gizmo_3d` tests the projected plane quad as well as the axis
  line, and `GizmoHit` carries the plane so the router can preserve it.
- `TransformDrag::begin_with` accepts a plane and a `PivotMode`. Plane
  translation intersects the camera ray with the plane and snaps the world
  motion. Plane scale divides the drag vector by the click distance to the
  gizmo center and applies the two free components, matching
  `_compute_transform`. Local space converts the world motion through the gizmo
  basis; the local basis comes from the last selected node, like
  `update_transform_gizmo`.
- `PivotMode::Center` rotates/scales around the average selected origin;
  `PivotMode::Individual` keeps each node's origin fixed. Local-space Center
  transforms convert the global result back through the node's parent basis.
- `selection_bounds` aggregates selected 2D items into a `Rect2` (Control
  `size` contributes its transformed corners) and selected 3D items into an
  `Aabb`. `EditorViewports::sync_from_session` refreshes both after selection,
  commit, undo and redo.
- `EditorRenderer` draws a seven-button transform toolbar. Desktop buttons are
  compact; compact Android buttons use the layout's 48 dp minimum and become
  `minimum` hit targets. `InputRouter` owns toolbar presses with a dedicated
  `DragOwner::Toolbar` and applies the toggle on press.
- `viewport_render` draws plane quads, 2D selection rectangles and projected 3D
  AABB outlines. Both golden frames were regenerated because the toolbar is a
  deliberate visual change; no other shell geometry changed.

Deviations:

- Godot 4.8 has no user-facing Center/Individual pivot toggle; this is an
  intentional Bodot extension. Upstream always averages selected origins.
- Plane hit testing uses a projected screen quad with the same grabber offset
  and size as upstream, rather than a world-space plane/grabber sphere test.
  Plane axes are mirrored toward the camera before drawing and hit testing, as
  upstream does, so the grabbers stay visible from either side.
- 3D selection bounds use node origins because Bodot scene classes do not yet
  expose per-node AABBs; the overlay still projects the resulting AABB. Control
  size is honored in 2D.
- The toolbar is canvas chrome, not a `Control` tree. Compact target sizing is
  enforced by `TouchTarget::minimum` and the layout's `min_touch_target`.

Exit tests:

- `gizmo::tests::plane_handles_are_hit_on_each_plane`
- `transform_drag::tests::plane_translate_keeps_the_normal_axis_constant`
- `transform_drag::tests::plane_scale_changes_only_the_two_plane_axes`
- `transform_drag::tests::router_plane_drag_keeps_the_normal_axis_constant`
- `transform_drag::tests::center_and_individual_pivots_rotate_and_scale_multi_selection`
- `transform_drag::tests::center_and_individual_pivots_work_on_node_2d`
- `transform_drag::tests::multi_selection_bounds_follow_undo_and_redo`
- `transform_drag::tests::multi_selection_bounds_3d_follow_undo_and_redo`
- `transform_drag::tests::toolbar_toggles_desktop_and_compact_layouts`
- `editor_frame::desktop_2d_editor_frame_matches_golden`
- `editor_frame::desktop_3d_editor_frame_matches_golden`

## B14 view plane and box selection (2026-12-26)

Read upstream before changing the gizmo or selection paths:

- `scene/debugger/canvas_item_manipulator.cpp` — `_gui_input_pivot`,
  `DRAG_PIVOT`, `_gui_input_select`, `DRAG_BOX_SELECTION`,
  `box_selection_updated` and `center_temp_pivot_on_selection`
- `scene/gui/control.cpp` — `_edit_set_pivot`, `_edit_get_pivot` and
  `pivot_offset`
- `scene/2d/sprite_2d.cpp` — `_edit_set_pivot` changes offset and position
- `scene/main/canvas_item.h` — `_edit_use_pivot` default
- `editor/scene/3d/node_3d_editor_viewport.cpp` — `TRANSFORM_VIEW`,
  `_compute_transform` and the view-plane rotation scale
- `editor/scene/canvas_item_editor_plugin.cpp` — selection rectangles and
  box-selection confirmation

Implemented:

- `GizmoHit` carries `view_plane`; the 3D gizmo exposes a camera-facing centre
  handle for translate/scale and a camera-normal ring for rotate. `TransformDrag`
  has a `view_plane` mode: translate intersects the camera ray with the plane
  through the pivot, rotate uses the camera normal, and scale uses the pointer's
  screen radius. Local space still rotates/scales through the gizmo basis.
- `PivotMode::Custom` keeps an editor-owned `pivot_override_2d`/`_3d` in
  `EditorViewports`. `PivotDrag` moves it in the view plane; the gizmo origin and
  transform centre follow immediately. It never writes a scene property, so
  cancelling restores the pivot without touching undo history.
- `BoxSelect` stores the marquee in viewport pixels and converts it to world
  space only on release. `selection_bounds::node_rects_2d` walks the active scene,
  `node_at_2d` selects the topmost item, and `nodes_in_rect_2d` collects
  intersecting 2D items. Shift adds, Ctrl toggles, plain drag replaces, and
  cancel leaves the selection untouched.
- A second touch finger turns an active marquee into a camera gesture and drops
  the marquee, so pinch/pan never leaves a stray box selection. The 2D viewport
  now uses primary drag for selection; middle/secondary drag remains camera pan.
- `viewport_render` draws the view-plane handle, the custom pivot diamond and
  the marquee fill/outline. The 3D golden frame was regenerated for the visible
  view-plane handle.

Deviations:

- Bodot's custom pivot is editor state, not `Control.pivot_offset` or a
  `Node2D` property. Upstream pivot editing mutates node properties for types
  that implement `_edit_use_pivot`; Bodot keeps the same preview/rotation centre
  semantics without changing the scene document.
- Box selection uses axis-aligned global rectangles derived from
  `global_transform` and `Control.size`, not per-item `_edit_get_rect`
  overrides. This is exact for untransformed controls and for zero-size Node2D
  origins; custom draw bounds remain a later Tier B item.
- The view-plane scale uses screen-radius ratio rather than upstream's
  ray/plane intersection distance. It is exact for a fixed camera and pivot;
  snapping still uses the configured scale step.

Exit tests:

- `gizmo::tests::center_handle_selects_the_view_plane`
- `transform_drag::tests::view_plane_translate_keeps_camera_depth_and_cancel_restores`
- `transform_drag::tests::custom_pivot_rotates_2d_selection_around_editor_point`
- `transform_drag::tests::custom_pivot_rotates_3d_selection_in_both_spaces`
- `input_router::tests::box_selection_selects_intersecting_2d_nodes`
- `input_router::tests::box_selection_is_additive_toggleable_and_cancellable`
- `input_router::tests::two_finger_gesture_cancels_the_marquee`
- `input_router::tests::custom_pivot_handle_drags_and_cancels_without_scene_history`
- `input_router::tests::touch_marquee_uses_the_scene_selection_path`
- `box_select::tests::rectangle_is_normalised_for_every_drag_direction`
- `box_select::tests::world_rect_follows_the_2d_view`
- `editor_frame::desktop_2d_editor_frame_matches_golden`
- `editor_frame::desktop_3d_editor_frame_matches_golden`

## B15 script editor and play (2026-12-26)

Read upstream before adding script tabs or playback:

- `editor/script/script_editor_plugin.cpp` — `DocumentEditorContainer`,
  `save_current_script`, `get_open_scripts`, tab selection and close
- `editor/script/script_text_editor.cpp` — `_validate_script`, `_goto_line`,
  diagnostic line highlighting and per-document caret state
- `editor/run/editor_run_bar.cpp` — `play_main_scene`, `play_current_scene`,
  `play_custom_scene`, `stop_playing`, `is_playing`, `get_playing_scene`
- `editor/editor_interface.cpp` — `play_*`, `stop_playing_scene`,
  `is_playing_scene`, `get_playing_scene` bindings
- `doc/classes/EditorInterface.xml` — method signatures and empty-string
  contract for `get_playing_scene`
- `core/object/script_language.h` and `modules/gdscript/gdscript.h` — script
  source, reload and instantiation surface

Implemented:

- `bodot-editor::script_editor` owns real script tabs backed by the existing
  `bodot-scene` `TextEditState`. Opening, selecting, closing, editing at a
  caret, replacing, validating, saving and reloading all operate on that one
  buffer; validation runs the real GDScript parser and analyzer.
- `ScriptDiagnostic` carries one-based line/column and severity. Parser errors
  keep their exact span. Analyzer errors only carry a line today, so the editor
  recovers the identifier token's column from source for
  `Identifier "x" not declared` messages; other analyzer errors stay at their
  reported line.
- `bodot-editor::play_session` duplicates the editor root with
  `duplicate(DUPLICATE_SIGNALS|GROUPS|SCRIPTS|USE_INSTANTIATION)`, attaches a
  fresh `Vm`, dispatches `_ready` children-first and exposes `_process` /
  `_physics_process` ticks. The editor tree is never handed to the VM.
- `EditorInterface` now registers and dispatches `play_main_scene`,
  `play_current_scene`, `play_custom_scene`, `stop_playing_scene`,
  `is_playing_scene` and `get_playing_scene`. Main-scene playback reads
  `application/run/main_scene` through `ProjectSettings`; custom playback loads
  the chosen path and infers the project directory from absolute files.
- The editor renderer draws the Script main screen with shaped tab titles,
  line-number gutters, error/warning row bands, per-line hit targets and a
  diagnostic summary. The Script screen intentionally omits the 2D/3D toolbar.
- Compiled GDScript is now shared through `Arc<CompiledScript>` instead of
  `Rc<CompiledScript>`. Scripts are immutable after compilation, and the VM is
  now `Send + Sync`, which lets `EditorInterface` keep a `PlaySession` inside
  its `Object` state without a thread-local side table.

Deviations:

- Godot runs the project in a separate process. Bodot plays in-process on a
  duplicate of the edited subtree, so editor state cannot be mutated by the
  running game but process-level isolation (crashes, global singletons,
  OS input focus) does not exist yet. This is the intentional B15 boundary.
- `get_script_editor()` remains absent: upstream returns the `ScriptEditor`
  plugin object, while Bodot's script tabs are typed editor state rather than a
  registered `Object`. `get_inspector()`, `get_editor_undo_redo()` and the
  other plugin-facing accessors also remain absent.
- The analyzer reports most semantic errors at the enclosing function line and
  column 1. Only undeclared identifiers are refined to the exact token; adding
  expression spans to the GDScript AST is a later parser/analyzer task.
- The Script screen is canvas chrome, not a `Control` tree. Tab hit targets and
  line targets are emitted for input routing, but the screen does not yet
  implement scrolling, syntax coloring, minimap or multi-caret.

Exit tests:

- `script_editor::tests::tabs_keep_independent_text_and_caret_state`
- `script_editor::tests::syntax_errors_are_reported_at_their_source_position`
- `script_editor::tests::open_edit_validate_save_and_reload_round_trips_exactly`
- `play_session::tests::tick_without_playback_is_an_error`
- `play_session::tests::playback_runs_on_a_copy_and_leaves_the_editor_tree_untouched`
- `editor_interface::tests::play_current_scene_runs_a_duplicate_of_the_live_editor_tree`
- `editor_interface::tests::play_main_scene_loads_the_project_setting_and_dispatches_ready`
- `editor_interface::tests::classdb_surface_dispatches_real_state_and_rejects_absent_methods`
- `editor_renderer::tests::script_screen_draws_tabs_line_numbers_and_error_highlights`
