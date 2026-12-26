# Phase ledger — hardest first

Each phase is one row with an entry criterion and an exit test. A phase is closed
only when its exit test exists and passes in CI; method counts alone do not close
a phase. Keep the current phase small enough to finish and verify in one sitting.

## Tier S — hard, self-contained, verifiable here

> Correction (2026-12-19): S1 and S2 were listed as unstarted. They are not —
> the module already ships a tokenizer, parser, analyzer, compiler, bytecode and
> VM with 165 passing tests. The frontier is S3 onward.

| # | Phase | Entry | Exit test |
|---|---|---|---|
| S1 | ~~GDScript: lexer, parser, bytecode compiler~~ **already present** (`tokenizer/parser/analyzer/compiler/bytecode`, 165 tests) | verify exit test | compile and run a 50-line script (classes, signals, for/while, match, arrays, lambdas); golden stdout |
| S2 | ~~GDScript: VM + object binding~~ **already present** (`vm.rs`, 2359 lines; match, lambdas, signals, await, super) | verify exit test | same script runs against a Node tree; signal emit reaches a connected Callable |
| S3 | Physics 3D: broadphase, solver, constraints | none | 100 boxes settle on a plane; positions match golden within 1e-3; no tunnelling at 60 Hz |
| S4 | Physics 2D: broadphase, solver | S3 patterns | 100 circles settle; deterministic across two runs |
| S5 | Image: RGBA8 buffer + PNG encode/decode | none | encode a gradient, decode it, byte-identical pixels; 1x1, 1024x1024, alpha |

## Tier A — hard, partially blocked by missing substrate

| # | Phase | Blocker | Exit test |
|---|---|---|---|
| A1 | Resource format: text + binary round trip | **closed 2026-12-26** — see `PARITY_LOG.md` | save/load a scene with sub-resources and ext refs; round trip is byte-identical |
| A2 | TextServer: line breaking, bidi stub, font metrics | none (no shaping) | wrap 200 words at 3 widths; line count matches golden |
| A3 | RenderingServer: scene graph, no GPU | none | 1000 nodes produce draw commands in a recorded command buffer |
| A4 | DisplayServer: headless + X11 | no display in CI | headless window reports size; X11 path only on a runner with Xvfb |
| A5 | RenderingDevice + Vulkan backend | no GPU; needs lavapipe | triangle renders to an offscreen image and matches a golden PNG |

## Tier B — medium, the 919 scaffolded classes

Ordered by method count descending. Each phase takes 10 classes with real
implementations for their methods, and removes them from `stub_methods`.

| # | Phase | Notes |
|---|---|---|
| B1 | `RenderingServer` (540) | excluded from B; belongs to A5 |
| B2 | `DisplayServer` (290) | excluded; belongs to A4 |
| B3 | `TextServer` (245) + `TextServerExtension` (251) | needs A2 first |
| B4 | `PhysicsServer3D` (198) + `PhysicsServer3DExtension` (140) | needs S3 |
| B5 | `NavigationServer2D` (137) | self-contained; A* on a navmesh |
| B6 | `TextEdit`/`LineEdit`/`RichTextLabel` (~400) | needs A2 |
| B7 | Resource/curve/gradient families | self-contained |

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
| A1 resource formats | 2026-12-26 | `.tscn` and `.scn` save/load/re-save are byte-identical with subresources and external refs; zstd compressed `.res` re-serializes byte-identically |

## Rules

1. A phase closes only when its exit test exists and passes; method presence
   does not close it.
2. A method that returns a plausible value with wrong semantics goes in
   `deviations`, never in `parity_verified`.
3. Every remaining stub is listed in `stub_methods`; unlisted no-ops are a
   defect.
