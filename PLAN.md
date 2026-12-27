# Plan: Custom Bongo Cat for game streamers and YouTubers

## 1. The idea

A light desktop overlay for streamers. First, it does what the open-source BongoCat does: a cat that reacts to the keyboard, mouse and gamepad in real time, with exact per-key presses and precise mouse movement. Then it adds the main difference: the creator can make the cat use their own character, by upload or with a built-in AI helper, and can style the keyboard and mouse to match it.

The app must stay very light while it runs over a game. The AI helper is separate and does not run during the stream.

## 2. Who it is for

- Small and medium game streamers on Twitch, YouTube and Kick.
- YouTubers who record gameplay and want a fun corner overlay.
- They already know Bongo Cat. They want a custom look without art tools or setup work.

## 3. Base project

We start from the open-source project https://github.com/ayangweb/BongoCat.

| Item | Detail |
|---|---|
| Licence | Apache-2.0. We may change it and sell it, if we keep the notices. |
| Stack | Tauri 2 (desktop app frame), Rust core, Vue 3 web interface, PixiJS and Live2D for drawing |
| Platforms | Windows and macOS. No official Linux build. |
| Input | Global keyboard, mouse and gamepad capture. Under 50 ms delay. |
| Strength | Every key, mouse button and gamepad button maps to the right motion. Key overlays are shown. |
| Model system | Live2D models. Import custom models. Built-in models for keyboard, keyboard-only and gamepad layouts. |
| Window | Transparent, on top, click-through, move, resize, opacity, hide on hover. |
| Privacy | Works offline. Collects no data. |

Rule for this project: **reuse the base for input capture, window control, key mapping, packaging and model import.** Build on it; do not rewrite it.

## 4. Language and stack

- **Core overlay: Rust.** Low memory, fast key reaction, one code base for Windows and macOS. It is the same core as the base project.
- **Screens and editor: Vue.** Settings, kit editor and AI wizard. Memory use is small and a window is open only when needed.
- **AI helper: TypeScript in the app frame, cloud API first.** No AI library goes into the overlay program.
- **Local generator (optional, later):** a separate download, or an outside tool on `localhost`.
- **Storage:** plain files and one folder per kit. No database.
- **First platform:** Windows. macOS comes next.

## 5. What "low usage" means

- **No account and no server.** The overlay runs fully on the user's computer.
- **Low computer load.** It draws a small window and must not lower game frame rate.
- **Low support load.** Few settings, offline use, simple installer.
- **Low cost to run.** No monthly hosting. A download page is enough.

### Targets for the overlay while running

| Measure | Target |
|---|---|
| RAM | Under 60 MB |
| CPU | Under 1% when no input. No polling loop; redraw on input events only. |
| VRAM | 0 in picture mode. Live2D mode only in the base mode. |
| Frame drop in game | No visible drop in a 60 fps game |
| Key to screen delay | Under 50 ms, same as the base |

A transparent window on top of the game still costs a small amount from the system. That part cannot be zero.

## 6. Stage A: Regular Bongo Cat, exact input, no custom characters

**Goal:** ship the base experience with our branding, checking that key detail and mouse detail are good enough to keep. No new drawing engine in this stage.

### Work

1. **Run the base from source.** Clone it, build it on Windows, and confirm it starts with a model. Read the licence file and keep the notices.
2. **Check per-key presses.** Press single keys, held keys, and key combos (W + Shift + Space). Confirm each key shows its own overlay and the right motion. Confirm key repeat does not flicker.
3. **Tune key overlay.** Key labels readable on stream, clear pressed color, size and position settings. Support full keyboard and compact views, plus the gamepad view.
4. **Check precise mouse movement.** Cursor tracking drives eye and head movement. Confirm the cat follows the mouse with low delay on one and two monitors. Check mouse buttons 1–5 and the wheel. Check gamepad sticks, triggers and dead zones.
5. **Check window controls.** Click-through, on top, move, resize, opacity, hide on hover, shortcut keys to ignore keyboard, mouse or gamepad one by one.
6. **Rebrand and package.** Own icon, name and installer. Do not use the original Bongo Cat name or logo.
7. **Make the installer light.** Keep the default model download separate if it is large. First start must be clear and fast.
8. **Measure.** Record RAM, CPU, VRAM and in-game frame rate with the overlay on and off. Store the numbers.

### Exit check

- Key, mouse and gamepad reactions pass on Windows.
- The figures meet the targets in section 5.
- A new user can start the overlay and add it to OBS in under 5 minutes, using a short guide inside the app.

### Later work on base input

- Fix any key overlay gaps found in the check.
- ISO keyboard layout and more keyboard sizes.
- A "gaming cluster" view: WASD area plus Space, Shift, Ctrl and mouse.

## 7. Stage B: Custom characters without AI

**Goal:** a creator can use their own character with no art tools.

### Design

- The kit has **two parts**:
  1. **Cat part** — made by the user, or by the AI helper later. Poses: idle, left paw down, right paw down, both paws down. Optional: blink, mouth open. Transparent background.
  2. **Input part** — built in, and customizable (see below). Keyboard layouts, mouse, key glow, labels, colors and styles. AI must not draw key labels or text.
- **Layer order, back to front:** keyboard and mouse, cat, key labels and glow.
- The pose template places the cat behind the keyboard, with the paws on it.
- A picture layer replaces Live2D for custom kits: simple 2D pictures, no 3D and no browser graphics engine.

### Kit import and editor

1. Upload a folder or ZIP with the pose pictures. Check size, format and names, and give clear error messages.
2. Default key map: left half of the keyboard to the left paw, right half to the right paw. A movable split line lets the user change the zones. WASD goes left by default.
3. Test box: press keys and click the mouse inside the app to see the cat react before going live.
4. Save the kit as one file to back up or send to a friend.
5. Show a short image size guide. Warn about bad art; do not block it.

### Keyboard and mouse customization

The input part is a style, not a fixed look. The user can change it to match the cat.

1. **Built-in styles.** A few ready themes: classic, dark, light, neon, retro and minimal. Each theme sets key color, pressed glow, label color, key shape, mouse color and background.
2. **Colors and size.** The user picks any color for keys, glow, labels and mouse. Change the glow strength, key gap, corner roundness, opacity and overall size. Move or hide the mouse or the keyboard on its own.
3. **Show or hide parts.** Show only the keys used in a game (for example WASD area), hide key labels, hide the mouse, or hide the whole input layer and keep only the cat's paws.
4. **Own keyboard layout.** Pick a size (60%, 65%, 75%, TKL, full), then switch keys on or off, such as the number row or the function row. The app shows only the keys the user wants.
5. **Own keyboard and mouse pictures.** The user can import a picture of their real keyboard or mouse. The app gives a fixed template with key zones on top. The user places their picture under the template. The app still draws the key glow and labels, so every key lights up in the right place.
6. **Saved look.** A keyboard and mouse style saves with the kit, so a user can share the whole look as one file.

Rule: users can change the look of keys and mouse, but the app always draws the key glow and the key zones. This keeps per-key presses exact, even with a custom picture.

### Stream output

- One-click output for OBS Studio: a local address like `localhost:PORT` used as a Browser Source with a transparent background. No internet needed.
- Also allow normal window capture.

### Exit check

- A new user makes a working custom cat in under 5 minutes.
- A user can change the keyboard and mouse style in under 2 minutes, and the key glow still fits every key.
- The overlay still meets the targets in section 5 in picture mode.
- 5 to 10 real streamers test it and give feedback.

## 8. Stage C: Built-in AI helper

**Goal:** make the kit from one to five reference pictures plus a text description. For example: "my cat Mochi, orange with a white chest".

### The main problem and the fix

AI must make all poses look like the same character. If we ask AI to draw each pose alone, the character changes between pictures. Fix:

1. **The app holds a fixed pose template.** It is the character shape with the paws in each position.
2. **The user adds reference pictures and a text description.**
3. **AI fills the template for each pose**, keeping the character the same as the references.
4. **The app checks and shows the kit.** The user previews it, can retry one pose, and saves it.
5. **Optional matching input style.** The AI helper can also suggest a keyboard and mouse theme from the cat's colors. It fills the same template, so key zones and glow stay exact.
6. **The overlay reads only the saved kit files.** The AI helper can close.

Current models can output a transparent background directly, so the cat drops onto the game with no cutting step.

### Cloud first, local later

| | Cloud API (default) | Local AI (optional, power users) |
|---|---|---|
| Load on the user's PC | Almost none | Very high during generation |
| Setup | Sign in or use a key | Big download, strong GPU |
| Speed per kit | Seconds | Tens of seconds to minutes |
| Cost | A few cents per picture | Free after download |
| Privacy | User pictures go to the provider | Pictures stay on the PC |

Current local image-edit models are heavy. FLUX.1 Kontext is a 12-billion-parameter model and needs about 12 GB of VRAM at FP8, or about 7 GB at FP4 on newer cards. Qwen-Image 2.1 is a 7-billion-parameter model and needs about 6–9 GB of VRAM at lower settings, more at full quality. Most streamers do not have this. So local AI must not be in the normal installer.

Rules:

- **First release: cloud API only.** One key screen. Clear notice that the pictures are sent to the provider. A price hint before each kit. Never send key names or typed text; the app reads no typed characters.
- **Later: an optional "local generator" download.** Check the GPU first. Say clearly when the PC is too weak.
- **Also accept an outside tool.** Advanced users can run their own generator (for example ComfyUI) on the same PC. The app connects on `localhost`. Then we ship no AI engine at all.

### Separate process

- The AI wizard runs as a separate helper program or a separate window with its own process.
- It starts on "Make a cat" and closes when done.
- The overlay program never links AI libraries.
- The two parts talk only through kit folders on disk.
- Warn the user that the game may slow down during generation. Ask them to generate between streams, not while live.

## 9. Later features (after Stage C)

- More input themes: animated key glow, sound-matched themes, and a theme gallery shared with kits.
- Sound effects for paw taps.
- "Bongo mode" for rhythm games.
- A community gallery of kits as a simple page on GitHub, with no server.
- Extra reactions: combo paw, sleep after idle time, hype mode for big plays.

## 10. What we do not build

- No login, cloud sync, payments or database.
- No video recording or editing.
- No mobile app.
- No marketplace at the start.

## 11. Time plan

| Stage | Work | Time |
|---|---|---|
| A | Run base, check and tune key and mouse detail, rebrand, package | 2–3 weeks |
| B | Picture layer, kit import, editor, key zones, OBS output, tester round | 5–6 weeks |
| C | AI wizard with cloud API, pose template, checks | 3–4 weeks |
| Later | Local generator option, extra views and layouts | After C |

Total to first full release with AI: about 11–13 weeks for one developer.

## 12. Cost to run

- **Hosting:** about zero. Only a download page, for example GitHub Releases.
- **Code signing:** the main real cost, so Windows does not warn users. Budget for a certificate, or accept the warning at first.
- **AI:** paid per kit by the user, or a small markup on our own proxy. No cost when nobody generates.
- **Support:** a short FAQ and one feedback form. No live chat.

## 13. How we know it works

- A new user makes a working cat in under 5 minutes.
- Overlay under 60 MB RAM and under 1% CPU when idle, with no visible frame drop.
- Half or more of users who install it set up OBS with it.
- Fewer than 1 in 20 users ask for help.

## 14. Main risks

| Risk | What to do |
|---|---|
| Art quality from users or AI | Size guide, preview, retry one pose. Warn, do not block. |
| Custom keyboard picture does not fit key zones | Fixed template with key zones on top. The app draws glow and labels; the picture is only the base. |
| Pose mismatch from AI | Fixed template and reference pictures. Retry per pose. |
| Game anti-cheat blocks key reading | Read input only, do not touch the game. Test with a few popular games. State this clearly. |
| Overlap with the free BongoCat app | Main message: "your own character, no Live2D skill needed". |
| Licence rules | Keep Apache-2.0 notices. Do not use the original name or logo as our brand. |
| AI pictures go to a provider | Clear notice, no typed text, optional local mode later. |
| Local AI too heavy | Never in the normal installer. GPU check first. |

## 15. Sources

- Base project and licence: https://github.com/ayangweb/BongoCat
- Base architecture notes: https://deepwiki.com/ayangweb/BongoCat/2-architecture-overview
- Local image-edit model hardware and licences: https://forgepc.co.uk/versus/flux-1-kontext-vs-qwen-image-edit
- Qwen-Image 2.1 local memory needs: https://unsloth.ai/docs/models/qwen-image-2.1

## 16. Implementation status

### Base architecture note (2026-12-25)

The base repository `ayangweb/BongoCat` v2.4.1 is now a pure-Rust application:
GPUI settings UI, native overlay renderers (D3D11 on Windows, Metal on macOS),
and shared Rust crates. It does not use Tauri, Vue or PixiJS as written in
sections 3 and 4. The work follows the real repository architecture and the
repository rules in `AGENTS.md`.

Because the product is pure Rust, the kit editor UI is a GPUI screen, not a Vue
screen. AI helper isolation (separate process, files on disk, overlay never
links AI code) stays as planned in section 8.

### Completed: kit format and input rules

- New crate `crates/bongocat-kit` (platform-neutral, no GPU or UI): `kit.json`
  schema v1, PNG validation and non-blocking art warnings, six input themes,
  keyboard templates for 60/65/75/TKL/full, gaming cluster, fixed mouse
  template, split-line and WASD paw mapping, pose selection, folder import and
  deterministic `.bckit` export with safe-path and size limits.
- Decision record: `docs/adr/0101-picture-kit-format-and-key-zones.md`.
- Creator format guide: `docs/kit-format.md`.
- Tests: 39 unit tests and clippy clean for `bongocat-kit`.

### Completed: kit import and pose preview

- `bongocat-kit` adds `Kit::open` / `Kit::open_with_limits`, which choose the
  folder or archive reader from the source metadata and bound archive reads.
- New crate `crates/bongocat-kit-session` (no Live2D dependency): session-only
  `KitSession` with folder/archive import, test-box input translation, pose
  selection, cached pose PNG as `Arc<[u8]>`, settings snapshot projection, and
  kit command outcomes carrying the change flag, stable error, problem family
  and internal log reason.
- Application: holds `KitSession`; `import_kit` and `set_kit_preview_inputs`
  delegate to it, keeping the previous kit on a refused import. The settings
  worker moves its snapshot clock, logs the refusal reason and answers with the
  mapped error from the command outcome.
- Protocol: `SettingsKitSnapshot` in `SettingsSnapshot::kit`, `ImportKit` and
  `SetKitPreviewInputs` commands with blocking and async client methods, a
  13-control test-box vocabulary, 14 problem families on `KitImportFailed`, and
  three new stable error codes.
- Platform: `pick_kit_folder` and `pick_kit_archive` native pickers.
- Settings UI: new `Picture kits` navigation page with empty state, kit summary,
  non-blocking art warnings, pose preview and test box; localized in all nine
  catalogs.
- Tests: 4 tests in `bongocat-kit-session` cover folder and archive import,
  replacement import, pose preview, all 13 test-box inputs, every pose revision
  move, refusals and command outcomes, including all 22 diagnostic-to-family and
  log-reason mappings; an app settings-service kit test covers the worker path
  on MSVC; 39 unit tests in `bongocat-kit`; UI kit page render/test-box tests.
- Decision record: `docs/adr/0102-kit-import-and-preview-in-settings.md`.

Not built here: the full app crate targets `x86_64-pc-windows-msvc`; this
machine has the GNU Rust toolchain and no MSVC resource compiler. The app
crate's `cargo check` passes when its Windows product resource build script is
bypassed temporarily, and its test binary still cannot link here because
`bongocat-live2d` links the Cubism Core native library only for MSVC and Apple
targets. The kit session crate has no Live2D dependency, so its tests run on
this machine with plain `cargo test -p bongocat-kit-session --locked`. The
app-level settings worker test (`crates/bongocat-app/src/settings/tests/kit.rs`)
also ran here with a temporary local link workaround (the vendor Cubism Core
import library, the `gpui-pre` resource object and `build = false`); normal app test commands still need an MSVC host. Kit state is session-only.

### Completed: picture renderer

- New crate `crates/bongocat-kit-render` (platform-neutral): `PreparedPicture`
  decodes a validated kit once into premultiplied RGBA pictures and layout,
  `PictureSnapshot` resolves the pose from pressed `KitInput`s and builds the
  back-to-front layer list (input base with custom picture or styled board and
  key/mouse zones, pose picture, zone tints, pressed glow, key labels),
  `render_picture` rasterizes it to a premultiplied RGBA8 `PictureBitmap` capped
  at 1024 pixels wide, and `PictureRenderer` caches the frame so it redraws only
  on a kit import, pose change or pressed-set change. Labels use a lazily loaded
  platform font; without one the picture renders without labels.
- Runtime: `InputSnapshot::pressed_controls` lists every held control for the
  picture layer; the model and settings projections are unchanged.
- Application state: `KitSession::active_kit` returns the active `Kit` as
  `Arc<Kit>`; `Application` owns a `PictureKitHandle` and publishes the active
  kit only after a successful import, so a refused import never changes what the
  overlay draws. `main.rs` hands the handle to the overlay session.
- Overlay: Windows and macOS both gain a renderer picture layer (one
  premultiplied texture and one model-space quad). When a kit is active the
  Live2D masks, background, meshes and key overlays are skipped, the picture is
  drawn with the model shader (aspect fit and corner radius) below the plugin
  layer, and the window takes the kit canvas aspect; clearing the picture
  returns to Live2D and the model canvas aspect.
- Clear path: `KitSession::clear` drops the active kit and moves the preview
  revision; `Application::clear_kit` publishes the empty `PictureKitHandle`, so
  the overlay clears its picture layer and resizes the window back to the model
  canvas aspect. The `ClearKit` session-only settings command reaches the
  worker, and the Picture kits page offers a Clear kit button while a kit is
  loaded.
- Decision record: `docs/adr/0103-picture-kit-renderer.md`; the clear control
  is recorded in `docs/adr/0104-clear-active-kit-from-settings.md`.
- Tests: 12 unit tests in `bongocat-kit-render` cover input mapping and ignore
  switches, the shared kit handle, renderer rebuild rules, mouse zone glow and
  pose, layer order, custom input pictures and zone tints, style opacity on
  custom pictures, hidden input layers, the 1024-wide render cap and pose
  downscaling, premultiplied pose rendering and label rasterization;
  `bongocat-kit-session` adds an active-kit sharing and refusal test; a runtime
  input-state test covers `pressed_controls`; the app settings-service kit test
  asserts the published kit and its survival across a refused import; a Windows
  overlay capture test uploads a solid picture bitmap, reads it back over the
  Live2D frame (aspect-fitting, transparent side columns) and clears it back to
  the model; a kit-session test covers clearing an active kit and re-importing,
  a protocol test covers the ClearKit command, an app settings-service test
  covers the cleared snapshot, the empty overlay handle and re-import, a Windows
  overlay session test drives the handle clear back to the model canvas and
  Live2D frame, and UI page tests cover the clear command, a stale preview
  reply, a queued preview change dropped on clear, and the error path.

Not built/verified here: the overlay picture path is compile-checked on Windows
and the overlay unit tests pass with the Cubism link workaround, including the
picture capture test; one unrelated window z-order test
(`a_demoted_model_window_returns_to_the_topmost_band`) flakes in parallel runs
on this desktop and passes alone. The macOS overlay changes were not compiled
here. Mouse wheel pulses and per-gamepad identity are not wired to the overlay
picture inputs yet; kit state stays session-only, and the Settings clear
control or a restart returns the model window to Live2D.

### Next

1. Kit editor screen in GPUI: persistence and restore of the selected kit,
   style and layout controls, split line, save/export.
2. OBS output and real streamer test round (section 7 exit check).
3. Stage C AI helper.
