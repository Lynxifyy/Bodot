# Bodot Engine Roadmap

Bodot is a Rust rewrite of Godot Engine `4.8-stable` (upstream commit
`6b1d9928daae3867beddb1110a99468b4b09cf34`) that keeps project, scene, resource and
GDExtension compatibility while adding a mobile-first input path, a hard memory budget and
streaming terrain.

Authoritative work list: [`PARITY_MANIFEST.md`](PARITY_MANIFEST.md) (1112 classes, 10941
methods, 1270 upstream test cases). This roadmap tracks the ordered plan; the manifest tracks
per-class status. `PARITY_LOG.md` records semantic differences and their justification.

## Ground rules

1. Upstream first. No module is designed before reading the C++ it replaces; the source path is
   recorded in the module docs and in `PARITY_LOG.md` when behavior differs.
2. No stubs. A function either implements Godot's behavior or does not exist. Functions that
   exist must be covered by tests.
3. Every phase ends green: `cargo build --workspace`, `cargo test --workspace`,
   `cargo clippy --workspace --all-targets -- -D warnings`,
   `python3 tools/sync_manifest_status.py --check` and a scan for
   `todo!`/`unimplemented!`.
4. Status changes are written to `PARITY_MANIFEST.md`/`parity_manifest.json` in the same commit
   as the code. `tools/sync_manifest_status.py` derives them from the `ClassInfo`
   registrations, so a class that is registered but incomplete shows up as `[~]` with its
   missing methods listed; never hand-edit the status column.

## Workspace map

| Crate | Upstream | Contents |
| --- | --- | --- |
| `bodot-core` | `core/` | Object/RefCounted, ClassDB, Variant, containers, math, String/StringName/NodePath, RID allocators, FileAccess/DirAccess/ConfigFile, resource + PCK serialization, project settings, UID, worker pool, memory budget |
| `bodot-drivers` | `drivers/` | Vulkan (`ash`) rendering device, GLES3 fallback, audio drivers, text shaping, image codecs, compression |
| `bodot-servers` | `servers/` | RenderingServer, PhysicsServer2D/3D, AudioServer, NavigationServer, DisplayServer, TextServer, XRServer, CameraServer |
| `bodot-scene` | `scene/` | SceneTree/Node/Node2D/Node3D/Control/Window/Viewport, animation, physics bodies, tilemaps, particles, themes |
| `bodot-modules` | `modules/` | GDScript 2.0, GDExtension ABI, glTF, regex, JSON, WebSocket, ENet, navigation, multiplayer, CSG, GridMap, text servers |
| `bodot-platform` | `platform/` | Linux/Windows/macOS windowing, Android/iOS/Web runtime and export scaffolding |
| `bodot-editor` | `editor/` | Project manager, docks, Inspector (ClassDB-driven), import/export pipeline, mobile 3D viewport controller |
| `bodot-main` | `main/` | `bodot` CLI, startup/main loop/shutdown |
| `bodot-testkit` | `tests/` | Capped `GlobalAlloc` harness, 3 GB mobile profile, stress scenes |

## Milestones

### M0 — Inventory and workspace (done)
- [x] Shallow clone of `godotengine/godot@4.8-stable`.
- [x] `tools/gen_parity_manifest.py` derives class ownership from upstream
      `register_*_types.cpp` and docs from `doc/classes` + `modules/*/doc_classes` +
      `platform/*/doc_classes`.
- [x] Cargo workspace with the nine crates above, building clean.

### M1 — `bodot-core` value layer
- [x] `Error` enum with all 49 upstream codes and names.
- [x] Math types: `Vector2/2i/3/3i/4/4i`, `Rect2/2i`, `Transform2D`, `Basis`, `Quaternion`,
      `Transform3D`, `AABB`, `Plane`, `Projection`, `Color`, plus `Math` helpers.
- [x] `StringName` interner, `String` (codepoint-indexed) with the path/case/format/search
      surface, `NodePath`.
- [x] `RID` + generation-checked, thread-safe `RidAllocator`.
- [x] Crypto primitives used by the engine: MD5, SHA-1, SHA-256 (RFC/FIPS vectors tested).
- [x] `AStar2D/3D`, `Expression`, `RandomNumberGenerator`/`PCG`, `XMLParser`, `RegEx`,
      `Time`, `OS`/`Engine` (headless surface), `Geometry2D/3D`, `JSON`, `Marshalls`,
      `ResourceLoader/ResourceSaver` registry, `WorkerThreadPool`, memory budget.
- [ ] Remaining `core/` classes, one tracked item each: `AStarGrid2D`,
      `Semaphore`/`Mutex`/`Thread` wrappers, `ZIPReader/Writer`, `HTTPClient`,
      `StreamPeer*`, `PacketPeer*`, `Translation`, `HashingContext`, `Crypto`,
      `ResourceUID` cache persistence, `UndoRedo`.

### M2 — `bodot-core` variant/container layer
- [x] `Variant` with the full 38-type enum, truthiness, conversion, comparison, hashing,
      arithmetic operator table, indexing.
- [x] `Array`, `Dictionary`, all ten `Packed*Array` types, `Callable`, `Signal`.
- [x] Variant binary encoding matching `core/variant/variant_parser` + `marshalls` byte-for-byte.

### M3 — `bodot-core` IO and resource layer
- [x] `FileAccess` (endian-aware integer/float readers and writers, text lines, whole-file
      helpers), `DirAccess`, `ConfigFile` (multiline values), `project.godot` /
      `project.bodot` parsing and saving.
- [x] `.tscn`/`.tres` text parser and writer (sections, attributes, sub/ext resources,
      connections, editable, groups, typed property values).
- [x] `PCK` reader/writer, format v2 (MD5-verified file data, alignment, file base).
- [x] UID codec (`uid://`, base 35) and UID cache.
- [x] `.res` binary resource parser and writer, format version 6 (`core/io/resource_format_binary.cpp`).
- [x] `.scn` binary scene reader/writer.
- [x] `Variant` binary encoding used by `.res` (`variant_parser` binary mode) and `Marshalls`.
- [ ] PCK v1/v3/v4 extras (encryption, directory encryption, relocation table).
- [ ] Compressed/encrypted `FileAccess`, ZIP mounting, import remaps.

### M4 — Object model and reflection
- [x] `Object`, `RefCounted`, `ObjectId`, `ClassDB` registration with properties, methods,
      signals, constants, inheritance, runtime binding, deferred calls, metadata.
- [x] Optional trailing method arguments (`MethodInfo::defaults`) and node self-detach on free.
- [x] `ScriptInstance` bridge for GDScript (`Vm::attach_script`/`notification` dispatch).
- [ ] Class metadata for `Object` and `Node`: most of their Rust methods are not yet
      registered in `ClassDB`, so GDScript, the Inspector and `has_method` cannot see them.
      `tools/sync_manifest_status.py` reports the exact gap (0/62 and 29/106).
- [ ] `ScriptLanguage` bridges for GDExtension.

### M5 — Drivers (in progress)
- [x] Vulkan `RenderingDevice`: instance/device selection, buffers, 2D textures with mip and
      layer uploads, SPIR-V shaders, graphics pipelines, offscreen render pass and readback.
- [x] `RenderingDevice` `ClassInfo` and A3 command translation: canvas rectangles, lines and
      polygons render through the real device (A5b).
- [ ] Swapchain and window presentation, uniform sets, compute and draw lists, samplers.
- [ ] GLES3/WebGL2 compatibility backend for older Android GPUs.
- [ ] Audio drivers (CoreAudio/WASAPI/ALSA/AAudio), text shaping (FreeType/HarfBuzz ports via
      `bodot-modules`), image codecs.

### M6 — Servers (in progress)
- [x] `PhysicsServer2D` (`bodot-servers/src/physics_2d`): spaces, static/kinematic/rigid
      bodies, areas with gravity and damp overrides, all 2D shape types, the contact solver
      with restitution/friction/sleeping, body and area state, direct space and body state
      objects, ray/point/shape/rest queries, monitor callbacks. 99 of 119 upstream methods.
- [x] `PhysicsServer2D` joints (pin/groove/damped spring), `body_test_motion`, CCD,
      `cast_motion`/`collide_shape`, `*_into` query variants, direct-body contact
      accessors and properties, one-way collision and force/state callbacks. 119/119
      methods registered.
- [ ] Joint limits/motors/softness and `body_set_shape_as_one_way_collision` margins are
      stored but not applied (see `PARITY_LOG.md`).
- [x] `PhysicsServer3D`: spaces, static/kinematic/rigid bodies, areas with gravity and
      damp overrides, all ten shape types with margins, the contact solver, direct space and
      body state, body/area shape bookkeeping, forces/impulses/torques with a diagonal
      inertia tensor, axis locks, CCD flag, collision exceptions, `body_test_motion`, the
      joint surface (pin/hinge/slider/cone-twist/generic-6DOF) and soft bodies. 177/177
      methods registered.
- [ ] `PhysicsServer3D` physics quality: rotational joint limits/motors, soft-body pressure
      and self-collision, `collide_shape`/`cast_motion` for 3D, one-way collision.
- [x] `RenderingServer` headless scene graph: canvases, canvas items and draw commands,
      viewports, canvas layers, scenarios, cameras, 3D instances with visibility/layer/AABB
      culling, and a deterministic `RenderCommand` buffer (`bodot-servers/src/rendering`).
      52 of 540 methods; GPU resources, lighting, shadows, GI, particles and the device remain.
- [x] `TextServer` shaping: real OpenType metrics, `rustybuzz` shaping and UAX #14 line
      breaking; 68 of 245 methods. Glyph rasterization, MSDF, bitmap/BMFont faces and text
      drawing remain.
- [ ] `RenderingServer` GPU storage (Forward+/Mobile/Compatibility, shadows, GI, particles,
      multimesh, compositor effects), `AudioServer`, `NavigationServer2D/3D`, `DisplayServer`,
      `XRServer`.

### M7 — Scene (in progress)
- [x] `Node`/`CanvasItem`/`Node2D` lifecycle, names (`@N` dedup), groups, ownership,
      `get_node`/`get_path`/`find_child`, `queue_free` detachment, process modes.
- [x] `PackedScene` text (`.tscn`) load/instantiate/pack, sub-scenes, external resources.
- [x] `SceneTree` with `root` `Window`, process/physics ticks, pause modes, `change_scene_to_file`,
      `quit`/`exit_code`.
- [x] `bodot` CLI headless runner (`--path`, `--headless`, `--quit-after`, `--check-only`).
- [x] `get_children`, `is_ancestor_of`, `add_sibling`.
- [x] `Node3D` transforms (`Transform3D`, global variants, rotate/translate/look_at).
- [x] `reparent(keep_global_transform)` with owner reassignment and tree re-entry.
- [x] `duplicate(flags)` with storage properties, groups, ordered children and owner remap.
- [x] `Control` anchors/offsets/minimum size, `Container`/`BoxContainer`/`MarginContainer`/
      `CenterContainer` layout.
- [x] `Camera2D` (zoom, limits, smoothing, drag margins, anchor modes), `CanvasLayer`
      (offset/rotation/scale/transform/follow), `Sprite2D` (frames, region), `ImageTexture`.
- [x] Signals wiring to scripts (`Object.emit_signal` reaches VM callables, `Signal.emit`
      resumes `await`), `Node` signals (`tree_entered`/`tree_exited`/`ready`).
- [ ] `Control` themes/focus/theme overrides and the full `Range`/`Button`/`Label` widget set;
      `Window`/`Viewport`/`SubViewport` drawing and viewport textures.
- [x] `RigidBody2D`/`StaticBody2D`/`CharacterBody2D`/`Area2D`/`CollisionShape2D` nodes on top
      of `PhysicsServer2D` (shapes, collision layers, `move_and_slide`, `body_entered`).
- [x] 3D physics nodes: `CollisionObject3D`, `StaticBody3D`, `RigidBody3D`,
      `CharacterBody3D`, `Area3D` (monitoring callbacks), `CollisionShape3D`, the four joint
      nodes, `PhysicsTestMotionParameters3D`/`Result3D` and `body_test_motion`.
- [x] `Mesh`/`ArrayMesh`/`MeshInstance3D` resources and nodes, plus `SoftBody3D` on top of
      the soft-body server (mesh upload, pinned points, body lifetime, forces/impulses).
- [x] `PrimitiveMesh` and its procedural subclasses (plane, quad, box, sphere, cylinder,
      capsule, torus, prism, point, text), plus `SurfaceTool` and `ImmediateMesh`.
- [x] 3D render nodes: `VisualInstance3D` (layers, sorting), `GeometryInstance3D` (shadows,
      GI, visibility ranges, shader parameters), `Camera3D` (perspective/orthogonal/frustum
      modes, frustum planes, screen/world projection, cull mask), `Light3D`/`DirectionalLight3D`/
      `OmniLight3D`/`SpotLight3D` (all parameters, correlated colour), `MultiMesh` and
      `MultiMeshInstance3D` (transform/color/custom-data buffers, merged AABB). Camera
      projection and view transforms are pushed to `bodot-servers::rendering`.
- [x] `Environment` (all 100 render settings incl. glow levels, SDFGI, SSAO/SSIL/SSR,
      volumetric fog; `get/set_glow_level`) and `WorldEnvironment` (environment,
      camera attributes, compositor slots).
- [x] `Curve3D` (cubic control points, adaptive baking by `bake_interval`, arc-length
      sampling, tilt/up-vector frames, `tessellate`/`tessellate_even_length`, closest
      point/offset) and `Path3D`.
- [x] `RayCast3D` (cached ray queries against the default 3D space, exceptions, mask
      bits) and `SpringArm3D` (ray cast down +Z, children placed at the hit length).
- [x] `SpriteBase3D` (draw flags, pixel size, billboard/axis, alpha cut modes),
      `Sprite3D` (frames, h/v frames, region), `AnimatedSprite3D` (playback state),
      `Label3D` (all 35 text/render settings, inherited `cast_shadow`/`gi_mode`),
      `FogVolume`; `generate_triangle_mesh` builds a real `ArrayMesh` quad.
- [x] `ShapeCast3D` (sweep by sampled `intersect_shape`, safe/unsafe fractions,
      exceptions, mask bits) and `MeshLibrary` (item meshes, shapes, navigation
      meshes, previews, categories, indexed item properties).
- [x] `GridMap` (cells, 24 orientations, octants, mesh/bake lists, collision bits).
- [x] Indexed (`{index}`) property resolution in `Object::get/set/has_property`.
- [x] `PhysicsServer3D.cast_motion` (sampled) used by `ShapeCast3D`/`SpringArm3D`.
- [x] `Decal`, `ReflectionProbe`, `VoxelGI`, `LightmapGI`, `LightmapGIData`.
- [x] `CPUParticles3D`, `GPUParticles3D` (configuration only, no simulation).
- [x] Audio resources/players/listeners (no `AudioServer`, nothing audible).
- [x] Navigation nodes and `NavigationMesh` (configuration; no `NavigationServer3D`).
- [x] 22 leaf classes (markers, palette, compositor, base types).
- [x] `AudioServer` bus graph, playbacks, `AudioStreamPlayback*`.
- [x] `NavigationServer3D` (all 154 methods) with A* `map_get_path`,
      `NavigationPathQueryParameters3D`/`Result3D`, node wiring.
- [x] `CPUParticles3D` simulation (gravity/velocity/lifetime/emission).
- [ ] Remaining infrastructure: animation stack (`Animation`, `AnimationPlayer`,
      `Tween`), audio driver/mixing, avoidance simulation, particle draw pass,
      Vulkan backend, GDScript VM, editor and export pipelines.
- [ ] `RenderingServer` camera/viewport notifications: `Camera3D` pushes its transform when
      its projection changes or it enters the tree; movement updates arrive with the
      transform-changed notification plumbing the Vulkan pass needs.
- [ ] `SoftBody3D.pinned_points` node paths, `TextMesh` glyph generation (needs the font
      stack) and `PrimitiveMesh` UV2/LOD parity.
- [ ] AnimationPlayer/AnimationTree/Tween; all node types in `scene/2d|3d|gui|animation`.

### M8 — Modules
- [x] GDScript 2.0 tokenizer and parser (`modules/gdscript`): all 100 token types,
      tab indentation, `\` continuation, raw/`&`/`^`/multiline strings with `\u`/`\U`
      escapes and surrogate pairs, hex/binary/exponent numbers, node paths, annotations,
      properties (`set`/`get` blocks and `set = name, get = name`), lambdas, `match`
      patterns with guards, `await`, `preload`, typed collections.
- [x] GDScript analyzer pass 1: class/function symbol tables, block scopes, identifier
      resolution, type inference for literals, operators, containers and calls, and the
      semantic checks (unknown identifiers, use before declaration, duplicate locals,
      assignment to constants, declared-type and return-type mismatches, argument counts).
- [x] GDScript analyzer pass 2a: warnings (unused locals/constants/parameters, shadowed
      locals and members, standalone expressions), builtin math constants
      (`Vector2.ZERO`, `Color.WHITE`, ...), global `TYPE_*`/`KEY_*` constants, and the
      project-wide `class_name` cache used by `bodot --path <project> --check-script`.
- [x] GDScript analyzer pass 2b: `await` typing with `REDUNDANT_AWAIT`/`MISSING_AWAIT`
      (the parser now marks functions containing `await` as coroutines), `INTEGER_DIVISION`,
      `NARROWING_CONVERSION` (declarations, assignments, returns, arguments), `UNUSED_SIGNAL`,
      and polymorphic return types for `abs`/`min`/`max`/`clamp`/`lerp`/`snapped`/`wrap`.
- [x] GDScript analyzer pass 2c: element typing for typed containers and packed arrays
      (`Array[T].front()`, `Dictionary[K, V].keys()`, `String.split`, ...), property
      getter/setter signature checks with narrowing warnings, `UNREACHABLE_CODE`,
      `UNUSED_PRIVATE_CLASS_VARIABLE`, `SHADOWED_GLOBAL_IDENTIFIER` and `EMPTY_FILE`.
- [x] GDScript analyzer pass 2d: `UNSAFE_PROPERTY_ACCESS`/`UNSAFE_METHOD_ACCESS`/
      `UNSAFE_CAST`/`UNSAFE_CALL_ARGUMENT`, `INT_AS_ENUM_WITHOUT_CAST`,
      `ASSERT_ALWAYS_TRUE`/`ASSERT_ALWAYS_FALSE`, `ENUM_VARIABLE_WITHOUT_DEFAULT`, and
      complete `@GlobalScope` function/constant/singleton tables generated from the
      upstream class reference (`tools/gen_builtin_tables.py`).
- [ ] GDScript analyzer pass 2e (polish): `INT_AS_ENUM_WITHOUT_MATCH`,
      `RETURN_VALUE_DISCARDED`, `STATIC_CALLED_ON_INSTANCE`, `MISSING_TOOL`, doc comments.
- [x] GDScript compiler and VM: stack-machine bytecode (`bytecode.rs`), AST lowering
      (`compiler.rs`) and an interpreter (`vm.rs`) with functions, recursion, locals,
      class members and methods, `if`/`while`/`for`/`break`/`continue`/`return`, arrays,
      dictionaries, string/array/dictionary methods, the `@GlobalScope` math set, and
      `bodot --run-script` (runs `_init` then `_ready`).
- [x] GDScript VM language features: `match` (literal/expression/bind/wildcard/array/
      dictionary patterns, guards, multiple patterns), lambdas compiled to anonymous
      functions and exposed as `Callable` values, method references, `Callable.call`,
      `Array.map`/`filter`/`reduce`/`any`/`all`, and signals (`signal` members as `Signal`
      values with `connect`/`disconnect`/`is_connected`/`emit`, plus
      `Object.emit_signal`).
- [x] GDScript script inheritance: `extends "res://path.gd"` and `extends ClassName`
      resolve through a VM script loader (`--path` project root, `class_name` scan),
      instances carry their whole chain, members/functions/signals are inherited and
      overridden, `super.method()` and bare `super()` dispatch to the parent
      implementation, and inherited member initializers run base-first.
- [x] Core `String % value` formatting (`%s`, `%d`/`%i`, `%f`, `%x`, `%X`, `%o`, `%c`,
      `%v`, `%%`, width/precision like `%05d`/`%.2f`, array arguments).
- [x] GDScript on real nodes: `Vm::attach_script` binds a script chain to a native
      object, `instantiate_on_node` picks the native base class of the chain,
      `notification`/`process`/`physics_process` dispatch `_enter_tree`/`_exit_tree`/
      `_ready`/`_process`/`_physics_process`, and scripts read and write native
      properties and call native methods (`name`, `get_node`, ...).
- [x] GDScript coroutines: `await` saves the frame (locals, operand stack, ip, function)
      into a coroutine; awaiting a signal resumes it from `emit_signal`/`Signal.emit` with
      the signal's arguments, awaiting a suspended coroutine links the frames so the
      caller resumes with the callee's return value, and awaiting a plain value
      continues immediately.
- [x] Script resources: `Script`/`GDScript` classes with `source_code`, `path`,
      `can_instantiate`, `reload`, `has_source_code` and `get_instance_base_type`; a
      `ResourceLoader` handler for `.gd`; and the `Object.script` property, so
      `script = ExtResource(...)` in a `.tscn` attaches the script to its node.
- [x] Driven loop: `Vm::attach_tree_scripts`, `ready_all` (children first, once per
      node), `process_all` and `physics_process_all`; the main-scene loop and
      `--run-script --quit-after N` tick them every frame.
- [~] GDScript VM completion: `set_process`/`set_physics_process` gating, scripted
      `SceneTree` main loops and process modes are done; the packed-array/container method
      surface and scripted `Node` overrides are still growing.
- [ ] GDScript language server (`GDScriptLanguageProtocol`, `GDScriptTextDocument`).
- GDExtension C ABI compatibility layer; glTF/FBX/OBJ import; regex, JSON, WebSocket, ENet,
  multiplayer, CSG, GridMap, navigation, text servers.

### M9 — Platform and main
- Windowing/input for Linux/Windows/macOS; Android/iOS/Web runtime and export templates.
- [x] `bodot` CLI: `--headless`, `--path`, `--quit-after`, `--check-only`, `--render`,
      `--parse-script`, `--check-script`, `--version`, `--help`.
- [ ] `--editor`, `--script`, `--export-*`, `--doctool`, `--test`; windowed startup and shutdown.

### M10 — Editor
- Project manager, 2D/3D/Script/Shader workspaces, Scene Tree, ClassDB-driven Inspector,
  FileSystem/Import/Signals/Groups docks, Output/Debugger/Profiler, animation and theme
  editors, UndoRedo, export pipeline.

### M11 — Mobile 3D viewport controller (required upgrade)
- One-finger orbit/pan/select, two-finger pan+dolly+twist with inertia, double-tap
  fly-to-focus, compact speed pill (Orbit/Fly/Pan/Focus/axis snaps), single-thumb fly,
  pointer/stylus/gamepad fallback.
- Dedicated high-priority input thread decoupled from UI redraw; target ≤1 frame of latency
  at 90–120 Hz. Acceptance: automated latency test in `bodot-editor` measuring
  event-to-camera-matrix delay under a simulated 120 Hz frame budget and a 16 ms UI stall.

### M12 — 3 GB mobile memory profile (required upgrade)
- [x] `EngineMemoryBudget` with a first-class 3 GB preset, device-RAM profile selection,
      per-subsystem accounting (textures, meshes, terrain chunks, shaders, undo), pressure
      levels and RAII allocations.
- [x] Budget-first terrain streamer (`bodot-scene::terrain`): quadtree-style ring selection,
      distance LODs, per-frame load budget, pressure-driven LOD coarsening before eviction,
      deterministic chunk content.
- [x] Graceful degradation: under pressure the streamer coarsens far LODs before evicting,
      so the whole visible world stays rendered.
- [x] Acceptance harness: `bodot-testkit` runs multi-chunk terrain stress scenes under a
      hard 3 GB `GlobalAlloc` cap (OS/driver headroom reserved) with zero allocation
      failures, full chunk visibility and frame pacing within budget.
- [ ] GPU clipmap upload, frustum/occlusion culling and async disk→VRAM streaming.
- [ ] ASTC/ETC2 transcode, mip streaming, zero CPU mirrors of VRAM.
- [ ] Sparse/delta UndoRedo and off-main-thread brush application.
- [ ] Arena/pool allocators in RenderingServer and traversal; worker-threaded meshing.

### M13 — On-device verification
- All mobile milestones verified with the Statica phone skill
  (`https://github.com/Lynxifyy/Statica-phones-skill`): build, install, launch, capture
  frame times, peak RAM/VRAM, visible chunk counts and touch-camera latency.
- Results appended to `PARITY_LOG.md`.

### M14 — Project validation
- Load `godotengine/godot-demo-projects` unmodified (`.godot`, `.tscn`, `.tres`, `.gd`),
  headless first, then windowed; diff behavior against upstream Godot 4.8 where feasible.

## Execution cadence

For each subsystem: read the upstream headers and sources → design the Rust equivalent →
implement completely → port the matching upstream tests → run parity, capped-memory and
on-device tests → update the manifest and this roadmap → next item.

## Current position

Baseline is green: `cargo build`, 550 tests, `cargo clippy --workspace --all-targets --
-D warnings` and `tools/sync_manifest_status.py --check` all pass. The toolchain used is
Debian's `rustc 1.85.1`; install `cargo`, `rustc` and `rust-clippy` from apt on a fresh
container.

Landed: the `bodot-core` value/variant/container/IO layers, `Object`/`ClassDB`, binary
`.res`/`.scn`, the GDScript 2.0 front end and VM, the node/2D/GUI scene subset above, the
M12 budget + terrain streamer, and the CLI.

107 of 1112 classes are registered in `ClassDB` (31 verified, 76 in progress).
`PhysicsServer2D` (119/119) and `PhysicsServer3D` (177/177) are method-complete and verified
by their own test modules; the 2D and 3D scene physics nodes sit on top of them.

The next phases are ordered as: the rest of the 3D node set (`Environment`/`WorldEnvironment`,
`Curve3D`/`Path3D`, `RayCast3D`/`SpringArm3D`, particles, `GridMap`), the 2D/GUI node set
(`Sprite3D`, `Label3D`, `TileMap`, `AnimationPlayer`, widgets), the rendering/driver layer
(M5/M6: Vulkan scene pass on the `rendering` server tables), `DisplayServer` (M9), the
editor/export pipeline (M10), GDScript completion (M8), and finally the mobile controller
(M11) with on-device verification (M13) and demo-project validation (M14).
