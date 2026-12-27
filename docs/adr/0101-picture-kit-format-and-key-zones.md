# ADR-0101: Picture kit format, input templates and paw mapping

## Status

Accepted (2026-12-25).

## Context

Stage B of the product plan adds custom picture characters: a creator supplies
pose pictures, and the product draws a styled keyboard and mouse on top. The
existing runtime is model-centric and Live2D-based. It has no format for a
portable kit, no picture validation, no key-zone template that matches arbitrary
character art, and no rule for turning pressed keys, mouse buttons or gamepad
buttons into one of four paw poses.

Three constraints shape the design:

- Per-key feedback must stay exact. The creator may show a picture of their own
  keyboard or mouse, but the product must keep drawing the zones, glow and
  labels, so the kit only supplies placement and art, never hit boxes.
- Kit files arrive from other people. Import must reject path traversal,
  symbolic links, absolute paths, encrypted entries, zip bombs and duplicate
  entries, and it must not run untrusted code or decode anything except PNG.
- Decisions that need no window belong in a platform-neutral crate so the kit
  editor, the picture renderer and the future AI helper share one validator.

`docs/technical-design.md` does not yet describe picture kits, so this ADR
records the format and rules before the renderer or UI consumes them.

## Decision

Add the platform-neutral crate `crates/bongocat-kit`. It owns the kit schema,
PNG inspection, input themes, keyboard and mouse templates, paw mapping, pose
selection and kit import/export. It has no GPU, window or UI code.

### Kit format

- A kit is a folder or a `.bckit` archive with `kit.json` at the root and PNG
  pictures. `schema_version` is `1`; any other version is rejected without
  conversion, matching the strict version rule for `config.json`.
- JSON parsing is strict: unknown fields, missing required fields, bad enum
  values and bad colors are errors. Names use `snake_case`.
- Required poses: `idle`, `left_paw`, `right_paw`, `both_paws`. Optional poses:
  `blink`, `mouth_open`. Every pose picture must decode as PNG and all provided
  pose pictures must share one canvas size.
- Optional `input.keyboard.custom_picture` and `input.mouse.custom_picture`
  replace the drawn backplate only. The product still draws the zones, glow and
  labels over the fixed template, so a custom picture cannot move a key zone.
- References are relative, forward-slash paths that stay inside the kit. `.png`
  is required; hidden names, `.`/`..` segments, absolute paths, drive letters,
  backslashes and Windows reserved device names are rejected.
- Import limits default to 4096 px images, 256 KiB JSON, 16 MiB per file,
  64 MiB total content, 64 files and 96 MiB archive size.
- Export writes a deterministic archive: sorted paths, `kit.json` first, fixed
  timestamps, Deflate, Unix system and mode `0644`, so two exports of the same
  kit are byte equal on Windows and macOS. Kit archives never use ZIP64.
- Import scans the ZIP central directory before reading entries, because the
  ZIP reader folds repeated names into one map entry. Repeated names are
  refused with `kit_archive_duplicate_entry`; ZIP64 archives are refused as
  unreadable kit archives.
- Art warnings (`low_resolution`, `missing_alpha_channel`, `fully_opaque`) are
  returned with the validated kit and never block import.

### Input layer

- Six built-in themes (`classic`, `dark`, `light`, `neon`, `retro`, `minimal`)
  set key, glow, label, mouse and background colors plus key shape. Any color
  can be overridden with `#rrggbb` or `#rrggbbaa`. Glow strength, key gap,
  corner roundness, opacity and size are bounded and validated.
- Keyboard templates exist for 60%, 65%, 75%, TKL and full ANSI layouts. A
  layout selects its size, which rows are visible, whether it uses the
  WASD-plus-Space/Shift/Ctrl gaming cluster, its optional custom picture and
  its placement. The function-row toggle only affects sizes that have a function
  row; the number-row toggle hides only the main number row and never the
  navigation cluster or numpad.
- Key zones are normalized to the keyboard board rectangle. The board keeps
  its template box (for example 15 by 5 key units for 60%) whatever rows are
  hidden, so toggling a row removes zones without moving other keys or changing
  the aspect ratio under a custom keyboard picture. Only the gaming cluster
  frames its visible keys. The mouse template has five fixed, disjoint zones:
  left, right, wheel, back, forward.
- Placement uses percent of canvas width for x and width and percent of canvas
  height for y; layer height is derived from the template aspect ratio and the
  canvas aspect ratio so art is never stretched. Import refuses a visible layer
  whose derived rectangle leaves the pose canvas; hidden layers are ignored.

### Paw mapping and poses

- The default split line is at 50% of the active template width. Keys left of
  the line move the left paw; keys right of it or on it move the right paw.
  `W`, `A`, `S`, `D` are pinned to the left paw by default. The split line is
  limited to 10–90%, and per-key overrides win over both the line and the pin.
- Keys the active template does not draw fall back to their center on the full
  keyboard template, then to the left half. A kit's mapping never leaves a key
  without a paw.
- Mouse: left button moves the left paw; right button, middle click, wheel and
  thumb buttons move the right paw. Gamepad: d-pad, left shoulder/trigger/stick
  and Select move the left paw; face buttons, right shoulder/trigger/stick and
  Start move the right paw.
- Pressed inputs resolve to `idle`, `left_paw`, `right_paw` or `both_paws`.
  Inputs with no defined paw (for example unknown mouse buttons) do not count as
  a press.

### Deferred

The picture renderer, kit editor UI, OBS output and AI helper consume this
crate later. Per-key custom hit zones and user-defined keyboard templates are
out of scope; new sizes or keys extend the built-in templates through a new
ADR or a backward-compatible schema addition.

## Consequences

- Kit validation, themes, layouts and paw rules are testable without a window
  or GPU, and every later consumer shares one source of truth.
- The loaded `Kit` owns `kit.json` and every referenced picture in memory; the
  limits keep that bounded, and the editor can preview warnings before saving.
- A kit saved today stays readable while `schema_version` stays `1`. A future
  incompatible change must bump the version and be rejected by older builds.
- Nothing in the running overlay uses this crate yet, so this change is not a
  user-visible release note; the CHANGELOG entry belongs to the PR that wires
  the editor and picture renderer.

## Verification

- `cargo test -p bongocat-kit --locked` covers colors, themes, all five
  keyboard templates and the gaming cluster, normalized zones, mouse zones,
  the mapping and pose tables, manifest validation, JSON errors, PNG
  inspection, warnings, folder/archive import, limits and deterministic export
  (37 tests), including a check that the example in `docs/kit-format.md` parses.
- PNG dimensions are read from the header and checked against the limit before
  pixels are decoded.
- `cargo clippy -p bongocat-kit --all-targets --locked -- -D warnings` is clean.
- The full application was not built for this change because the app crate
  targets `x86_64-pc-windows-msvc` only and this machine has the GNU Rust
  toolchain without the MSVC resource compiler.
