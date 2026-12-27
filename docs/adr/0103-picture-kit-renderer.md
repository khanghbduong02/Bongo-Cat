# ADR-0103: Picture kit renderer and overlay picture layer

## Status

Accepted (2026-12-26). The platform-neutral renderer and state wiring are
tested on this host; the Windows overlay path is compile-checked and its
existing unit tests pass, while the picture drawing itself has not been run on a
GPU here and the macOS path has not been compiled on this host.

## Context

ADR-0101 and ADR-0102 define picture kits and let the user import one and
preview its four poses in the settings test box. The plan's next item is to
draw a validated `Kit` in the overlay from a render snapshot and read the active
kit from application state, without Live2D.

Three constraints shape the design:

- The two native overlay backends only know how to upload a premultiplied RGBA
  texture and draw one quad. Keyboard zones, glow, labels and the pose picture
  must look identical on D3D11 and Metal, so the drawing decision belongs in a
  platform-neutral crate, not in either backend.
- The overlay already consumes `RenderSnapshot` for Live2D models. A kit is not
  a model: it has no Cubism drawables, masks or motions, and forcing it through
  the Live2D resource contract would add a second texture source to
  `RenderResources` without any benefit.
- The overlay must keep working while a kit is being imported, while the model
  is switched, and while settings window recreation happens. Kit state stays
  session-only and the settings test box is only a preview, not the real input
  path.

## Decision

### Shared picture renderer crate

A platform-neutral crate `crates/bongocat-kit-render` depends on `bongocat-kit`,
`bongocat-input`, `image`, `fontdue` and `thiserror`; it holds no GPU, window or
overlay types.

- `PreparedPicture::new(&Kit)` decodes the four required pose pictures and any
  custom keyboard or mouse picture once, stores them as premultiplied RGBA
  `PictureImage`s, and copies the kit's style, mapping, keyboard geometry and
  mouse template. Rendering resolution is the kit canvas capped at
  `MAXIMUM_RENDER_WIDTH = 1024` while preserving aspect. Decoded pictures are
  downscaled once during prepare to the rendered size (poses to the capped
  canvas, custom input pictures to their placed rectangle), so a 4096-px source
  kit does not keep 4096-px pixels in overlay memory.
- `PreparedPicture::snapshot(&pressed)` resolves the pose with
  `KeyMapping::resolve_pose` and returns a `PictureSnapshot { width, height,
  pose, layers }`. Layers are back to front, following PLAN §7: the input base
  (custom picture, or board and key caps/mouse zones drawn from `key_shape`,
  `key_gap_percent`, `corner_roundness_percent`, `opacity_percent`,
  `size_percent`), the pose picture over the full canvas, translucent zone
  tints when a custom input picture is present, pressed glow for held keys and
  mouse zones, and key labels as the topmost layer when `show_key_labels` is on.
  The cat's pose art therefore sits over the keyboard so its paws show on the
  keys, and `opacity_percent` scales custom input pictures as well as the
  product-drawn layers. Hidden keyboard and mouse layers produce no layers; pose
  selection still sees every held input. This order is written down in
  `docs/kit-format.md`.
- `render_picture(&snapshot, font)` rasterizes the list into a premultiplied
  RGBA8 `PictureBitmap`: rounded rectangles use one coverage sample per pixel
  like the plugin panel, and pictures are sampled bilinearly in premultiplied
  space. Labels use a platform text face loaded lazily through `PictureFont`
  (the same candidate list as `bongocat-plugin-hud`, no bundled font); without
  a face the picture is drawn without labels.
- `PictureRenderer` is the overlay's frame cache: it prepares a new kit once,
  redraws only when the pose or pressed set changes, and remembers a kit that
  failed to prepare so a bad file cannot force a decode per frame.
- `PictureKitHandle` is a cloneable `Arc<RwLock<Option<Arc<Kit>>>>` slot: the
  application publishes an imported kit, the overlay reads it each tick, and
  `Arc::ptr_eq` tells a new import apart from the same kit.
- `pressed_kit_inputs(&controls, ignore_keyboard, ignore_gamepad)` maps runtime
  held controls onto `KitInput`. `KeyCode::from_hid_usage` resolves HID usages
  in the 104-key vocabulary; keys outside it (media keys, the globe key) are
  dropped for zone lighting and poses. The ignore switches follow the model's
  own keyboard and gamepad filters. Mouse wheel steps are momentary events with
  no held state in the snapshot, so they are not mapped yet.

### Runtime and application state

- `InputSnapshot` gains `pressed_controls: Vec<InputControl>`, collected from
  `InputState::snapshot()` alongside the counts and modifiers. It is internal
  runtime state; the model projection and the settings snapshot projection are
  unchanged.
- `KitSession` keeps `ActiveKit.kit` as `Arc<Kit>` and exposes `active_kit()`.
- `Application` owns a `PictureKitHandle`. `Application::import_kit` publishes
  the session's active kit only after `KitSession::import` applies; a refused
  import leaves both the session and the published kit unchanged. Preview
  inputs from the test box never reach the handle.
- `main.rs` clones the handle before moving `Application` into the settings
  worker and passes it to `ProductOverlaySession::start_with_interaction_sinks`.
  `ProductOverlaySession::start` uses an empty handle so previews and tests
  without a kit stay Live2D-only.

### Overlay picture layer

- Each backend's renderer/overlay gains `picture_layer: Option<PictureLayer>`
  holding one premultiplied RGBA texture and a model-space quad sized from the
  bitmap's aspect. The layer lives on the renderer, not on `GpuModel`, so a
  model-generation sync does not drop it.
- While a picture layer is present, the draw path skips masks, background,
  Live2D meshes and key overlays and draws the picture quad with the model
  shader (so aspect fit and the window corner radius apply). The plugin layer is
  still drawn topmost. Clearing the picture layer returns to the Live2D draw.
- Each tick the session builds the pressed kit inputs from the runtime snapshot,
  calls `PictureRenderer::update` with the handle's current kit, and uploads the
  bitmap only when it changed. Replacement windows re-upload the current
  bitmap. While a picture is active the window is resized to the pose canvas
  aspect; clearing the picture returns the window to the model canvas aspect.
- A picture kit is drawn in the product's own window, so hide-on-hover,
  hide-on-idle, opacity, click-through, always-on-top and plugin panels continue
  to work unchanged.

## Consequences

- Kit drawing is implemented once and unit-tested on any host
  (`cargo test -p bongocat-kit-render`), and both backends only add one texture
  upload and one quad draw.
- A full frame is rasterized on the CPU on each kit import, pose change or
  pressed-set change, not per video frame; the frame cache keeps idle ticks
  free of rasterization. Pose canvases up to 4096 on a side render at no more
  than 1024 pixels wide.
- Not wired yet: mouse wheel pulses in the overlay, per-connection gamepad
  identity (buttons collapse to their button), kit persistence, the kit editor,
  and any OBS-specific output. A picture stays active for the session until the
  user clears it from Settings (ADR-0104), which returns the model window to
  Live2D and the model canvas aspect. Switching the Live2D model in window mode
  while a picture is active no longer resizes the window to the model canvas;
  the window keeps the picture canvas until the picture clears.
- Verified on this machine: `cargo test -p bongocat-kit-render --locked` (12
  tests), `cargo test -p bongocat-kit-session --locked`,
  `cargo test -p bongocat-kit --locked`,
  `cargo test -p bongocat-runtime --locked --lib input_state` (with the Cubism
  link workaround), `cargo check -p bongocat-overlay --locked`, clippy on
  `bongocat-kit-render` and `bongocat-overlay` with `-D warnings`, and the
  overlay unit tests with the Cubism link workaround. The overlay suite
  includes a Windows capture test that uploads a solid picture bitmap to a real
  `NativeOverlay`, reads the back buffer (the picture fills the aspect-fitted
  quad with transparent side columns in place of the model), and clears the
  layer back to the Live2D frame. One unrelated window z-order test
  (`a_demoted_model_window_returns_to_the_topmost_band`) flakes in parallel
  desktop runs and passes alone. The app check and the settings worker kit test
  pass with temporary `build = false` and link workarounds.
- Not verified: a visible on-screen session of the full product with a real
  imported kit, the macOS compile and Metal path, and real global input driving
  the overlay frame cache end to end.
