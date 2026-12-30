# ADR-0035: Update worker, update window, and release notes

Status: Accepted (2026-09-15; 2026-09-25 revised automatic check default and interval)
Depends on: ADR-0034 (detached minisign trust model), ADR-0029 (third-party library boundary), ADR-0016 (anonymous diagnostics export), ADR-0059 (UI protocol boundary)

## Context

ADR-0034 delivered the update path and trust model and explicitly excluded five things under "follow-up boundaries": endpoint configuration UI, public-key injection automation, the **update worker**, the **update UI**, and failed-startup recovery. OS package signing is out of product scope.

Before this, the product had only two update-related visible capabilities, and neither was complete:

- The settings page had an "Automatically check for updates" switch that only wrote `updates.check_automatically` into the configuration; **no code read it** — turning it on did nothing.
- The system menu had a "Check for updates" entry shown according to `bongocat_app::update_check_available()`, but its handler was `SystemMenuAction::CheckForUpdates => Ok(true)`, i.e. **clicking it did nothing**.

In other words: the update pipeline was complete and covered by tests, but **had no caller**. This ADR records the decisions taken to connect that path into a complete product feature.

## Decision

### 1. The update worker is separate from the settings worker, each on its own thread

Add `bongocat-app::ApplicationUpdateService`: a thread named `bongocat-update-service` owns `UpdateRuntime` exclusively and is the **only** component that touches the network, downloads, and installs.

Do not reuse the `ApplicationSettingsService` command loop. The settings loop is serially blocking: putting check/download/install into it would queue all settings reads and writes behind a transfer of a hundred MB or more. Their lifetimes also differ — the settings service ends before the overlay in the shutdown sequence, while the update service can still be running after installation completes.

### 2. The worker only publishes state; it does not push events

The worker writes the current phase into `UpdateStateHandle` (`Arc<Mutex<UpdateSnapshot>>` + revision), and the window reads it every `UPDATE_STATE_POLL_INTERVAL` (250 ms). Reasons:

- A closed, destroyed, or slowly rendering window never blocks or back-pressures the worker; download progress is an overwrite, not a queue.
- Revision advances only when the phase actually changes; republishing the same phase does not advance it, so polling does not cause pointless redraws.
- The command channel (`UpdateClient` → `UpdateCommand`) stays bounded and non-blocking (`try_send`), so the window never stalls because the worker is busy.

**Closing the window does not cancel any operation**, because operations do not belong to the window. This is deliberate: the library has no cancellation hook (see §9), so a "Cancel" button could only stop the UI from showing the transfer while it continued — that would be a lie. The window can therefore always be closed.

### 3. The UI protocol owns the cross-layer contract; the app adapts

`bongocat-ui-protocol` defines all update-surface types such as `UpdateSnapshot` / `UpdatePhase` / `UpdateClient`, and `bongocat-ui` only owns the GPUI view and presentation policy. Neither `bongocat-ui-protocol` nor `bongocat-ui` depends on `bongocat-update`. `bongocat-app` performs the mapping, and the mapping is an exhaustive `match`:

- `UpdateStage` → `UpdateFailureStage`
- 14 `UpdateErrorCode` values → the UI's same-named catalogue

Adding a stage or code makes `bongocat-app` fail to compile until it is given a user-visible meaning. This follows existing practice such as `SettingsRuntimeErrorCode`, and also keeps `cargo-packager-updater` types from crossing the application boundary. The cost is two string catalogues, locked in step item by item by `bongocat-app` tests.

### 4. Three phases are observable, achieved by splitting library calls

The window needs to distinguish "downloading / verifying / installing", but the library's `download_and_install()` combines all three into one call. The runtime therefore uses two calls, `Update::download_extended()` + `Update::install()`:

```text
download_extended(on_chunk, on_finish)   read all bytes → on_finish → verify signature → return verified bytes
install(bytes)                           write to the install location
```

`on_finish` fires **before** signature verification, and returning past it means verification passed. The three observable points therefore land exactly on `UpdateEvent::{Progress, DownloadFinished, Verified}`, and the window's `Downloading` / `Verifying` / `Installing` correspond to them instead of being guessed.

The failure phase is no longer inferred by the caller: `UpdateError` now carries a `stage` field set by the runtime at the failure point. The library folds download and verification into one error, so download-phase errors are split once more by code (`SignatureInvalid` → Verify, the rest → Download, unrecognized ones treated as Download — not claiming the payload was authenticated).

### 5. The restart requirement is a platform fact, not a runtime judgment

`restart_required_after_install()` returns `cfg!(target_os = "macos")`:

- **macOS**: the library replaces the whole `.app` bundle (`remove_dir_all` + `rename`), and the running process thereafter executes files that have been deleted. Although `preset_root()` is only read at startup, `PresetModelCatalog::list/load` performs **lazy disk reads**, so continuing to run would make preset model switches fail outright. macOS therefore **restarts automatically** after a successful install: it completes the product shutdown in the §5.3 order, then starts the new executable **as a new process**.

  The restart must be a new process; it cannot use `exec` to replace the process image. `exec` does not end the process and the PID stays the same, while the shutdown sequence has already removed the tray `NSStatusItem` before the restart; the `NSStatusItem` created afterward by the replaced image is created successfully and reports itself visible, but the window is never laid out and nothing appears in the menu bar — only a manual quit and relaunch by the user restores it. After switching to `spawn`, the new process gets a clean registration and the icon appears normally. The comment on `restart_current_process` records the full reason, and `the_restart_starts_the_updated_build_as_a_new_process` guards this invariant.
- **Windows**: after handing the payload to the NSIS installer, the library immediately calls `process::exit(0)`; `Installed` is not observable on this platform, and the installer's `/R` handles the restart. The window therefore has no restart button.

**The automatic restart is triggered by an application-side watchdog, not by the window.** The window can be closed at any time (closing does not cancel the operation), so if the restart were tied to the window, a user closing the window mid-transfer would leave behind a process executing deleted files. The application therefore observes the published phase every 25 ms: after seeing `Installed { restart_required: true }`, it waits `UPDATE_RESTART_DELAY` (1200 ms, only so the window can show the result) and restarts; the "Restart now" button in the window only shortens that wait, and both paths share one `update_restart_started` flag, so it restarts only once.

### 6. Automatic checks are driven by the GPUI side, and open the window when an update is found

The switch and interval value live in the user configuration, which only the settings service can read, so scheduling lives on the GPUI side in `main.rs`, not in the worker: after startup it waits 10 seconds (so it does not compete with startup for network and windows), then waits the configured whole number of hours until the next check. The automatic-check switch defaults to `false`, so a fresh configuration does not initiate checks; the schedule starts only after the user explicitly turns it on. The interval defaults to `24` hours and accepts `1..=8760`; the scheduler anchors its deadline to the most recent actual dispatch and reschedules the next check via a lightweight poll that only reads automatic-update settings, so changing the interval reschedules the deadline. Turning off automatic checks does not clear the value, and manual checks are unaffected by it. This supplement replaces the "fixed 24 hours and interval not persisted" state originally recorded in this ADR.

When an available update is found and the window is not open, **open the update window**. The alternative (doing nothing) would turn the switch into an unobservable setting, which is essentially no different from the old "switch exists but does nothing" state in §8.4. The window is a singleton; repeated checks do not stack windows.

### 7. Release notes travel with the manifest

`crates/bongocat-packaging`'s `--merge-manifests` gains `--release-notes <file>`, which writes the notes into the top-level `notes` of the shared `latest.json`; the runtime passes it through as `UpdateRelease.notes`, the window renders it in the "What's new" area, and also provides a link to `releases/tag/v<version>`.

- **No extra network request**: the notes, version, and payload URLs come from the same manifest, fetched in one go when checking for updates.
- **No new dependency**: the notes were generated by the release workflow with `gh api .../releases/generate-notes` (the workflow already used `--generate-notes`), changed only to generate first and then feed both the manifest and `gh release create --notes-file`, so the release page and the client never diverge.
  - Addendum (2026-09-16): **this item has been superseded.** `generate-notes` returns a summary of commits between two tags (a PR and commit list), whereas this project publishes a hand-written bilingual changelog; the two differ, and showing the commit summary on the release page would abandon `CHANGELOG.md` / `CHANGELOG.vi-VN.md` as the source of truth. Now `bongocat-packaging --extract-release-notes <file>` (`just release-notes`) takes the matching entry for the product version from each of the two changelogs and composes one file as "English body → `---` → Vietnamese body"; the same file is still fed to both the manifest and `gh release create --notes-file`. The conclusions "one request" and "release page and client do not diverge" are unchanged; only the source of the notes changed: it is no longer GitHub's commit summary but the changelog in the repository. This step therefore also no longer needs `GH_TOKEN`, and runs before the release artifacts are downloaded. When the version has no changelog entry, composition fails and the release stops — this is an intentional gate, with the reason in the next item.
- **Bounded**: the manifest is parsed on every check, so the notes have a 32 KiB cap; over-long notes are truncated at a character boundary with a visible marker instead of failing the release. An empty file is treated as "no notes" and does not write an empty string.
  - Addendum (2026-09-16): after bilingual composition the cap is still judged at 32 KiB, and **truncation happens at a character boundary, regardless of language**: when the notes are long enough to truncate, the part cut off is the Vietnamese half. The current changelog entries are about 6 KiB, far from the cap, so this is a recorded but unhandled boundary rather than a known behavior. Also note: the update window renders the whole notes document without language filtering, so Vietnamese users see the English section first and then the Vietnamese section — consistent with this project's release-page layout, deliberately kept, not a rendering defect.
  - Addendum (2026-09-28): the tool wraps each language block with a `## Changelog` / `## Lịch sử thay đổi` heading around the changelog entry, and appends a **generated** section at the end of the block for download links, the model gallery, and sponsors. The reason for the heading is hierarchy: the entry itself only uses `###`, while the three generated sections are `##`; without the heading, the entry would sit at the top of the document and the reader could not tell which half was written by hand. The "one request" conclusion therefore gains a constraint that must hold together with it: the generated block may only reference resources that `bongocat-update` does **not** need. So it links only artifacts for manual installation (the Windows installer and the two macOS disk images), not the signed update payload `*.app.tar.gz` — the updater gets that from the manifest, and to a reader it would be a second download of the same program. Links always target `https`, because the update window only renders `https` as clickable controls; the generated block contains no images or inline HTML, which `update_markdown` refuses to interpret anyway. These things are not in the changelog; see `docs/changelog-conventions.md` §1.3.
- `pub_date` is still not written: the library treats it as optional, freshness is determined by the version, and the packaging tool has no date formatting support.

### 8. Transport is bounded

`UpdaterBuilder::timeout(UPDATE_REQUEST_TIMEOUT)` = 30 minutes. The transport has no timeout of its own; without a bound, a stuck connection would block the worker forever. The value is deliberately generous (covering the whole payload transfer rather than one read) because it exists to escape a dead connection, not to constrain slow links; the window does not block on the transfer and can be closed at any time.

### 9. Three things explicitly not done

- **Cancel download**: the library reads the whole payload and verifies the signature inside `download_extended`, with no abort hook. True cancellation would require a hand-written download and verification layer — which is exactly what ADR-0029/0034 deleted. So there is no Cancel button, and the reason is documented in the runtime docs.
- **Pre-install quiescence**: see the next section.
- **OS package signature verification (Developer ID / Authenticode)**: not implemented and not a release gate; update payloads must still pass detached Minisign verification.

## One deviation that needs maintainer review

The `AGENTS.md` §10 and TODO §8.4 item is "coordinate runtime/renderer shutdown **before install**, rollback on failure". This implementation puts the coordination **after payload installation completes and before replacing the process**:

```text
check → download → verify → install → shutdown in §5.3 order → start the new build as a new process
```

The reason is three observations that hold together:

1. **Whole-bundle replacement on macOS is inode-safe for running processes**: after `rename`, the old inode is still held by the process, so replacement itself does not require the process to exit first.
2. **The Windows install path terminates the process anyway**: the library calls `exit(0)` after running the installer, so there is no window in which "the process is still writing files during install".
3. **Quiescing first would make install failure unrecoverable**: `Application::shutdown(self)` consumes `Application`, with no matching restart. If the runtime/overlay were stopped before install and installation then failed (disk full, permissions, `remove_dir_all` followed by a failing `rename` on macOS), the app would be left in a state where the overlay is destroyed, the runtime is stopped, and only a restart is possible. With the current order, the app is **intact** when installation fails and can retry directly.

Thus the current order is strictly safer on the failure path, and equally satisfies "shutdown completes before the new build starts" on the success path. **This is a trade-off inconsistent with the existing wording and needs maintainer confirmation**; if rejected, it should change to "shutdown first, then install", and at the same time add recoverable pause/resume capability to `Application` — that is separate work, out of scope for this ADR.

## Result of the first run against the real endpoint (2026-09-15)

The first time "Check for updates" ran on a real installed artifact, the window reported `update_release_fetch_failed` ("could not read release information"). The investigation result is recorded here because it explains two things at once.

`https://github.com/ayangweb/BongoCat/releases/latest/download/latest.json` **exists and returns 200**, but its content is the **updater manifest of the old Tauri version**, not the one produced by this project's packaging pipeline:

| Observation | Live document | This project's output |
| --- | --- | --- |
| Platform keys | `darwin-aarch64`, `windows-x86_64-nsis`, `linux-*` | `macos-aarch64`, `windows-x86_64` |
| Each entry | only `url` + `signature` | also requires `format` |
| `pub_date` | present | deliberately omitted |
| Signature | `trusted comment: signature from tauri secret key` | this project's minisign private key |

In the library, `ReleaseManifestPlatform::format` is a **non-optional** field, so when all 18 entries lack `format`, the whole document fails to deserialize before platform lookup → `Error::Serialization` → then mapped to `ReleaseFetchFailed`.

In other words: **the update feature itself has no defect; no release from the new pipeline has been published online yet.** This is also the first time ADR-0034 pending verification item 1 was actually exercised — it exposed "the endpoint is occupied by an old artifact", not "the client has a problem".

The investigation also exposed a diagnostics granularity problem, which was fixed:

- `ReleaseFetchFailed` used to mean both "could not fetch release information" and "fetched it but could not parse it". These two need different responses (the former is usually retryable or an operations omission; the latter means the published manifest is not this product's), and merging them into one code forced reading the source to investigate.
- They are now split into two stable codes: `update_release_fetch_failed` (`Error::ReleaseNotFound`: no release, no manifest asset, or a non-success response) and `update_release_manifest_invalid` (`Error::Serialization`, plus `Error::Semver` — this build's own version is parsed before any request, so a semver error returned by the library can only come from the manifest's `version` field). Per ADR-0034, adding codes is backward compatible.
- Two new capability tests pin this failure shape on loopback: `a_release_without_a_manifest_is_a_fetch_failure` and `a_manifest_from_another_pipeline_is_rejected_as_unreadable`. The latter not only asserts failure but runs a control experiment: adding **only `format`** to each entry of the same document changes the failure from `Serialization` to `TargetNotFound` — proving the missing `format` is the real cause of the parse failure, while the platform-key spelling is a second independent problem.

Operational implication (outside code scope, but must be written down): the live v1.1.0 is still the old Tauri version, and the workspace version is also `1.1.0`. Even if the manifest is replaced with the right shape, `release.version > current_version` does not hold for an installed old 1.1.0, so old users would be judged "up to date" and never migrate. The first release from the new pipeline needs a version number higher than the old line.

## Residual risks and pending verification items (must not be treated as confirmed)

1. **The real release path has not been exercised**: the manifest fetch step was executed against the real endpoint and diagnosed (see previous section), but no real GitHub Release has ever been **downloaded, verified, and installed** — there is no release from the new pipeline online. The other window states are covered by offline scripted engine tests; the real path still falls under ADR-0034 pending verification item 1.
2. **The Windows install path has not been verified on this machine**: this machine is macOS. That `Installed` is unobservable on Windows comes from reading the source, not measurement; the window's `installed_relaunching` copy on that platform has therefore also not been observed live.
3. **macOS automatic restart has not been verified end to end with a real install**: the restart was changed from `exec` to `spawn` (see §5, with the cause of the missing tray icon and the invariant test), but the full path "install succeeds → automatic restart → tray icon still there" still needs a real installation to confirm. When starting the new build fails, the process exits with code 1 and writes to stderr, and the user must launch it manually.
4. **Release-notes injection has not run in a real release**: the shape of `gh api .../generate-notes`, and consistency between `--notes-file` and manifest `notes`, are covered only by unit tests and workflow static checks, with no real tag-release evidence. The note source was changed to changelog extraction on 2026-09-16 (see §7 addendum); this item is still not eliminated: `just release-notes` → `just release-manifest` has run end to end on this machine, but there is no real tag-release evidence, nor has the composed Markdown rendering been verified on a GitHub release page.
5. **The manifest still has no downgrade protection**: the notes field does not change this; an attacker able to replace the manifest can still point the client at an old but validly signed payload.
6. **The library's memory behavior is unchanged**: the whole payload is read into memory before verification; peak memory with large artifacts is still unmeasured.

## Verification

Done (2026-09-15, this machine macOS 26.5 / aarch64):

- `cargo fmt --all --check` passes.
- `cargo clippy --locked --workspace --all-targets --all-features --exclude bongocat-app -- -D warnings` has zero warnings; `bongocat-app`'s `storage-test-injection` and `production` feature combinations each pass `--all-targets -D warnings`.
- `cargo test --locked --workspace` all pass.
- `bongocat-update`: 27 unit tests + 10 `release_manifest_capability` tests pass, adding stage assignment, `UpdateEvent`, `unavailability()`, the transport cap, release-page URLs, and targeted tests that split "could not fetch manifest" and "manifest unreadable" into two codes; capability tests also pin two failure shapes on loopback (no manifest → `ReleaseNotFound`; old Tauri document → `Serialization`, with a control experiment adding only `format` to prove the cause).
- `bongocat-app::update`: 26 tests pass, 11 of which drive the state machine on a **real worker thread** with a scripted engine, covering the three check outcomes, failure stage/code assignment, the four-step install order, install not changing state without a release, unavailable builds not entering the pipeline, the restart request being consumed only once, and drop stopping the thread.
- `bongocat-app` (bin): added boundary tests for `restart_delay_elapsed` (before the delay, exactly at it, and no early restart when the monotonic clock goes backwards).
- `bongocat-ui` **headless render tests** (`update_window::render_tests`, 7): these are the project's first tests that actually render the window. `bongocat-ui`'s dev-dependency enables `test-support` on `gpui-kit`, so GPUI uses the test platform and can open, lay out, and draw windows without a display, and query and click registered elements. Coverage: all 18 phases draw and the footer only offers actions allowed for that phase (whether `render` actually honors `offers_*` and whether every variant can paint through can only be seen here), the check button label differs by phase, the changelog area follows the manifest's `notes`, and the **full path** (shared state → the window's 250 ms poll → view snapshot → render). For querying, product code adds `.test_support()` to footer actions and the changelog area; with `test-support` off it is the identity function, so normal builds are unaffected.
- The temporary simulation panel (`update_simulation.rs`, added temporarily to inspect each state manually) was removed entirely on 2026-09-15: all `SIMULATION-HOOK` markers removed, the default window height restored to 460, its own 6 tests and 3 render tests depending on it removed, and `render_tests` keeps only the permanent cases that do not depend on the panel.
- `bongocat-ui::update` / `update_window`: 13 tests cover error-code catalogue uniqueness, stage round-trip, available actions per phase, revision semantics, client/shared-state consistency, and "every error code resolves to copy rather than its own key". The last was proven both ways by deleting keys: deleting from both languages fails it, while deleting only from `zh-CN` passes it and fails `bongocat-i18n`'s cross-language consistency test — `rust_i18n`'s `en-US` fallback means "one language missing copy" is guarded by that existing test; this test only covers "all languages missing".
- `bongocat-packaging`: 16 tests pass, adding release-note writing, empty notes not written, and over-long notes truncated at a character boundary.
- `python3 -m unittest discover -s tools/tests` all pass (57 items).
- End-to-end smoke: ran `just release-manifest` with three fragments; the resulting `latest.json` contains `version`, `notes`, and three `platforms` keys, with Windows entry `nsis` and macOS entries `app`.
- Product startup smoke: `target/release/bongocat-app --run-seconds 12` exits with code 0 and no stderr output. The 12 seconds cross the 10-second automatic-check start, so this also verifies that the update service starts, automatic checks are stopped by `unavailability()` on a Development build without sending requests, and the shutdown sequence joins the update worker without logging a failure.
- First run against the real endpoint (2026-09-15): clicking Check for updates on a real installed artifact, the window correctly shows the "current version", really issued the request, and honestly reported the failure; then `curl` fetched the live manifest for field-level diagnosis (see previous section). This is the first time the real path reached the network layer; the result was "endpoint occupied by an old artifact" rather than a client defect.
- **Not verified**: the update window's **visual appearance** (spacing, font sizes, overlap) has no live screenshot evidence, and keyboard navigation has not been checked live either; the headless render tests prove "every phase can paint, the right actions are present, and the copy is correct", not "it looks good". Checking against the 800x600 / 125-200% scaling conditions in §11 is still manual work. Download and install have not run end to end on a real release (no usable new-pipeline release is online yet).
- **Dependency-surface change**: this added one **dev-dependency** to `bongocat-ui` (`gpui-kit`'s `test-support` feature), affecting only test builds. It brings `proptest` and its transitive dependencies (`bit-set`, `bit-vec`, `rusty-fork`, `wait-timeout`, `quick-error`, `convert_case`, `proptest-macro`) into the lock; `proptest` was already a workspace dependency, so no new dependency family was introduced. Ran a full `cargo update` per §9, which only bumped two patch versions: `camino 1.2.5 → 1.2.6` and `rustls 0.23.44 → 0.23.45`.
- **Formal dependency change**: rendering changelog Markdown added one formal dependency, `pulldown-cmark =0.13.4` (latest stable on crates.io at the time, MIT, `default-features = false` removing `getopts` CLI parsing and the `html` renderer — notes render as GPUI elements, not markup). A pure parser, no I/O, no `unsafe`; the replacement boundary if maintenance stops is a self-written minimal parser limited to headings/lists/emphasis/links/code blocks; GitHub-style tables are deliberately unsupported.

Done (2026-09-16, note source changed to changelog extraction, this machine macOS / aarch64):

- `bongocat-packaging`: 23 tests pass (16 original + 7 new). New coverage: entries matched by level-two heading (versions mentioned in prose, `###` subheadings, and headings inside fenced code blocks do not participate), both heading spellings and "version must be a whole token" (`<version>-rc.1`, `<version>.1`, `11.1.0`, `##1.1.0` do not match), CRLF normalization, the missing-entry error message includes the versions the file actually documents, `--extract-release-notes` is mutually exclusive with build/merge options, and the two repository changelogs document the same non-empty version list.
- End-to-end: `just release-notes` → `just release-manifest` ran with three fragments; the resulting `latest.json` has `notes` of 6168 bytes, structured as "English entry → `---` → Vietnamese entry", without a version heading, far below the 32 KiB cap. The gate was also verified separately: when the version has no changelog entry, the command fails with exit code 1 and stderr `CHANGELOG.md has no release notes for <version>; it documents <list>`.
- `tools/tests/test_release_changelog_contract.py` gained 6 cases; `python3 -m unittest discover -s tools/tests` totals 63 items.
- **Existing failure (not introduced here)**: `test_product_version_contract.py`'s `test_runtime_and_ui_use_the_compiled_product_version` fails — that test requires the current workspace version literal not to appear in specified source files, while `crates/bongocat-update/src/runtime.rs` has three `v1.1.0` occurrences in test fixture URLs (lines 1144, 1149, 1172; that was already true at `HEAD`, and this change did not touch that file). Which version number the fixtures use does not affect the shape they pin, but whether to fix it is that test's own trade-off and was outside this change. New test data added here therefore uses synthetic version numbers (`9.9.9` and the like) to avoid hard-coding another "current version".
- **Not verified**: Markdown rendering of the composed notes on a GitHub release page has no live evidence; a real tag release still has not run (see residual risk 4).

Current revision verification (2026-09-25):

- Targeted/full unit tests for `bongocat-config`, `bongocat-ui-protocol`, `bongocat-ui`, the standalone `config-store` contract (including two recovery tests), the Draft 2020-12 schema, locale validation, targeted Clippy, and `cargo check --workspace --release` pass.
- Scheduler pure-function tests cover `1` hour, the default `24` hours, a custom `48` hours, the maximum `8760` hours, rescheduling from the actual dispatch anchor, and the lightweight poll cap; config-service tests cover `48`-hour persistence, keeping the value when the switch is off, stale revision, rejecting `0`/`8761`, and restart recovery.
- The full workspace test run in the current Windows environment still has one untouched model-cover path normalization failure; tool tests have separate symlink permission and path-separator environment failures. None of these change the evidence for this configuration/scheduling work.

## Addendum: update window sized to content (2026-09-26)

### Why change

The window was fixed at 560×460, shared by ten states. Per-state measurement (headless rendering, binary search for the smallest height where the content just fits) showed that four states contain only one line of text:

| State | Required content height | Original window | Empty space |
| --- | --- | --- | --- |
| `Idle` / `UpToDate` / `Available` (no notes) | 159px | 460px | 301px |
| `Checking` | 179px | 460px | 281px |
| `Failed` (no notes) | 187px | 460px | 273px |

None of the four states used even half the window, and the most common path — "Check for updates" — stays entirely within these states: the user sees a large 560×460 box with one line of text. This is the direct reason update dialogs like Sparkle use "size to content + cap + scroll when overflowing", and it is the only motivation for this change.

### What changed

Height is measured after layout and applied on the next frame, clamped between a minimum of 180 and a maximum of 460. 460 is the height used before the change, so the window never gets taller than before. Measured: single-line states converge to 187px; `Available` with 40 lines of notes converges to 411px, with the notes area taking its full `NOTES_MAX_HEIGHT` and then scrolling.

Four points are necessary conditions for the measurement to converge, not style choices:

- **The notes area sizes to content and is capped by a constant**. If it grew with the window, window taller → notes area taller → window taller, feeding each other forever without converging. `the_height_does_not_depend_on_which_height_the_window_opened_at` verifies the same result starting from both 180 and 460.
- **The content column does not shrink** (`flex_shrink_0`). Otherwise, when the window is too small the notes area gets silently compressed, the frame reports "fits", and the window never grows back.
- **Spacing and padding come from the frame's own bounds**, not hard-coded constants. Changing `p_4` or gap will not decouple window height from content. The only value unavailable this way is bottom padding (when the window is too small it gets squeezed out rather than pushing actions off screen), so top padding is used for both sides, and `the_window_pads_its_content_symmetrically` guards this assumption.
- **The window opens at the maximum and converges downward**. Content-based height is only known on the frame after opening; opening at the minimum would clip actions for one frame in every state above the minimum, and upward convergence is more noticeable than downward convergence.

After the user drags the window, the user's height takes over (`observe_window_bounds` compares against the last requested height), and the notes area gives up space and scrolls. Without this, the next state change would quietly undo the user's drag — which is what would make "size to content" look broken rather than useful.

> The last two points above (open at maximum, take over after user drag) were superseded by the "eliminate height flicker when opening and switching states" section at the end of this file: the window is now measured and painted while hidden before being shown, and dragging is no longer allowed. The original text is kept to record why that choice was made at the time.

### Verification (2026-09-26, this machine macOS 26.5 / aarch64)

- `cargo fmt --all -- --check`, `cargo clippy -p bongocat-ui --all-targets --all-features -D warnings`, `cargo test --workspace`, `cargo check --workspace --release`, `python3 -m unittest discover -s tools/tests` all pass.
- Headless render tests in `bongocat-ui::update_window` went from 7 to 13. The 6 new tests pin: window height stays within its own range, single-line states collapse and long notes expand, the same content converges to the same height from both top and bottom starting points, every state fits its actions, over-budget notes scroll instead of growing the window, and a user drag is no longer overridden by content changes. Plus 2 pure-function tests (frame height arithmetic and clamping rules) and 1 padding symmetry test.
- Live screenshot (macOS 26.5): the `Unavailable` window tightens to its content; title, version, status, and close button positions and spacing look normal, with no clipping.
- **Still not verified**: window resizing on Windows has no live evidence (`window.resize` goes through GPUI's cross-platform path, but per AGENTS.md §4 it must not be inferred from macOS); heights at 800x600 and 125/150/200% scaling still need manual checking. States with notes had no live screenshot before 2026-09-26; the reason is in the next section.

## Addendum: update-window state browser (removed 2026-09-26)

### Why it was needed at the time

After sizing to content, "does this state look right" could only be judged by looking, and most states **could not be seen**: the update service in Development builds is stopped by `unavailability()` before any request, so on the machine that builds it, `Available` / `Downloading` / `Verifying` / `Installing` / `Installed` and each `Failed` phase were unreachable. The only state visible before was `Unavailable` — exactly the one with the least content and the least need to look at.

Synthetic clicks were unreliable too: a synthetic click through `System Events` could land on another window, and someone who cannot reach the button should not be asked to press the real button.

### What it did, and why it is now removed

`bongocat-ui::update_state_browser` opened a development-only window where each button published a state into the **shared update state** and asked the app to bring up the update window. The 20 buttons were grouped by "compact / changelog / installed / failed" — grouping was the point: which states are tall cannot be told from the state name, and grouping turned "go through them" into a checklist. It drove the **real window**, not a copy: a copy would not be the code being shipped.

It was scaffolding for the height work, not part of the product. Once the height and flicker work was done and headless render tests covered each state, its only remaining use was a manual pass through ten states — something the headless tests already do, and do more of (asserting actions, height, and content for each state). Keeping a 700-line development window, a CLI switch, and 9 tests that existed only for it would make the release build carry an unmaintained interface. So it was removed, and `bongocat-ui` and `bongocat-app` returned to their state without it.

### Verification at the time (2026-09-26, this machine macOS 26.5 / aarch64)

- 9 tests: clicking a button publishes that button's own state and requests showing the window (rather than only marking itself selected); `Back to a real check` really returns to the real state; every state the window can render has a button; the two states with branches (`Unavailable` / `Installed`) and the four failure phases each have a button; group names are contiguous and stably ordered; the panel never opens off-screen (including when the screen is too narrow); the script entry publishes content consistent with the buttons; and the sample changelog is actually too long for the window.
- Live screenshots: compact states about 187px; `Installing` + full bilingual changelog is 431px, with the changelog taking its full budget and then scrolling, and both actions "View on GitHub" and "Close" stay inside the window. These screenshots are the live evidence for the content-sizing conclusion in the next section.

### What was lost with the removal

- **Not verified**: side-by-side placement of the browser and update window on Windows; keyboard navigation of the panel. These disappeared with the browser, leaving no conclusion.
- Content sizing itself is **unaffected** on Windows: it is covered by headless render tests and the trace below, independent of the browser.

## Addendum: eliminate height flicker when opening and switching states (2026-09-26)

### Symptom

User report: while the update window changes height, it first flashes to the maximum height, then quickly falls back to the height the content actually needs.

### The cause is not "wrong calculation" but "calculating too late"

The old implementation opened the window at the maximum height (460) and shrank it after the first frame measured content height. Content-based height is only known after layout, so starting from the maximum was the only safe guess available at the time — the maximum fits any content and never clips actions. The cost was that visible shrink.

What was actually unnecessary was **the middle step**. The old code returned `TooSmall` when the window was shorter than the content and set the target height directly to the maximum: meaning "grow to the maximum first, then converge back". That intermediate height was not necessary — the content column does not shrink and gaps collapse to 0, so even when the window cannot fit the content, the frame still reports the height it **needs**. The `Fit::TooSmall` branch was therefore deleted entirely, and measurement happens in one step.

### When to show: measure and paint while hidden, then show

With the target height computed in one step, the remaining question is "what height is the window when it appears". This is harder than it looks, and two platform facts stand in the way:

1. macOS `resize` is asynchronous — `PlatformWindow::resize` queues `setContentSize_` onto the foreground executor, and the new size is not available in the same turn.
2. A window that is not shown gets no frames. macOS only runs the display link for windows whose occlusion state says they are on screen, i.e. it only sends frames to those. So "wait for one correct frame then show" would wait forever — the first version did exactly that and the window never appeared.

The approach is three steps, none of which can be left to the frame loop: while hidden, manually `draw` once to measure the target height, `resize`, then **queue another foreground executor task** that syncs back the new height, redraws, and calls `activate_window`. Applying a resize is itself a task on the same executor, so a later-queued task always runs after it — the guarantee comes from ordering, not polling or timeouts.

Use `cx.update_window` (untyped handle) rather than `WindowHandle::update`: the latter leases the root view for the closure duration, and `draw` leases it again, causing a double-lease panic. The frame loop uses the untyped handle for the same reason.

### Also: the window is not resizable by dragging

`is_resizable: false`, one cross-platform line: remove `NSWindowStyleMaskResizable` on macOS and `WS_THICKFRAME`/`WS_MAXIMIZEBOX` on Windows. The reason is the same as content sizing — allowing dragging lets the user choose a height that the next state change will undo.

So the "take over height after user drag" branch (`observe_window_bounds` comparing against the last requested height, `pinned` state, `start_height_pinning`) and its test were deleted along with it: the window has no resize handle, so that branch was dead code.

### Platform rounding

In the trace, the platform turned the requested 410.5 into 411; the next frame measured 410.5 and asked again. The platform gave no size and therefore no callback, so the loop stopped by itself — but asking every frame for a height the platform cannot give makes no sense, so "already at the target height" allows half-pixel error (`HEIGHT_MATCH_TOLERANCE`).

### Verification (2026-09-26, this machine macOS 26.5 / aarch64)

- Live trace (temporary instrumentation, removed): window open `180 -> 187` and **shown only at 187**; switching to the full bilingual changelog `187 -> 410.5` in one step; switching to downloading `187 -> 257.5` in one step; switching to failed `187 -> 207` in one step. **The 460 maximum never became a target height.**
- Live accessibility reading: update window 560x219 (including title bar, i.e. content 187), `AXZoomButton` is `missing value` (control: other windows in the same run have a zoom button) — non-resizable really takes effect on macOS.
- Headless render tests in `bongocat-ui::update_window` went 13 -> 20. Deleted 1 (user drag takeover), added 3 pure-function assertions (measurement still accurate when too short, target height clamping, half-pixel tolerance), and added 1 render test pinning "the frame when the window is shown is painted at its final height" (verified from both maximum and minimum starting heights). That test does fail when `bounds_changed` is removed; it is not vacuous.
- 15-second long run: trace line count does not grow, no resize loop.
- `cargo fmt --all -- --check`, `cargo clippy` (workspace excluding `bongocat-app`, plus `bongocat-app` with `storage-test-injection` and `production` features), `cargo test --workspace` (44 targets), `cargo check --workspace --release`, 11 `tools/tests` scripts and `tools/validate-locales.py` all pass.

### Boundaries

- **Not verified**: window-open timing on Windows. Whether `resize` is equally asynchronous on Windows and whether hidden windows equally get no frames cannot be verified on this machine; the reasons above are macOS-specific, and if Windows behaves differently a per-platform branch is needed.
- **Not verified**: heights at 800x600 and 125/150/200% scaling.

## Addendum: show "checking" as soon as the window opens (2026-09-26)

### Symptom

User report: opening the update window first shows the previous check's result ("up to date", the previous changelog, or a failure reason), and only after a while shows "checking" and the progress bar.

### The cause is not "slow" but "the request is sent too late"

Both "Check for updates" entries (system menu and About page) go through `open_update_window_and_check`, whose order at the time was **open and show the window first, then request the check**. The two effects combine to cause this flicker:

1. When the window is constructed inside the `open_window` closure, it reads `client.snapshot()`; at that moment the worker has still published the phase of the previous check. The window's first frame — the frame the user sees — therefore paints the previous answer.
2. `view.check()` sends the `Check` command only afterward. The command is a message to the worker thread; the worker publishes `Checking` only after picking it up, and the window polls shared state every `UPDATE_STATE_POLL_INTERVAL` (250 ms). So from click until the progress bar appears, the screen keeps painting the old phase.

Moving the request earlier alone does not eliminate it: even if the command is sent before opening the window, the worker is still another thread, and `Checking` may not have been published when the window is constructed. For the first frame to show this check, the window has to render it itself.

### What changed

- **The window opens with "what opening should do"**: `UpdateWindowStart::{Current, Check}`. `Check` sends the request during view construction (before the first frame is painted); `Current` keeps its original meaning for the automatic-check "just show the result" path.
- **After the request, the window renders this check**: the view records the shared-state revision at request time (`PendingCheck`) and renders the phase as `Checking`; while the revision has not advanced, `poll_state` does **not** adopt the shared state's phase that still belongs to the previous check. Once revision advances, the worker has answered, and the phase published by the worker takes over. If the command cannot be sent (channel full or closed), no progress bar is rendered — a check with no worker running must not be painted as running.
- **That revision is read from shared state at the moment of the request**, not reused from the window's last poll. The worker publishes on its own schedule, and a result can easily land between two polls; if an old revision were used as the anchor, the next poll would see "revision advanced" and treat that result — which the window has not seen yet — as the answer to this request: the same flicker, just one poll later.
- **`asks_for_a_new_check` closes over three conditions**: no unfinished request, the current phase is not busy, and the current build is not `Unavailable`. The last one is not defensive code but a requirement: a worker in such a build only republishes its existing phase, revision does not advance, and rendering as before would spin the progress bar forever. The same condition makes "check on open" a no-op for an already-open window, so a view never has two checks in flight.
- **Call sites do not need to distinguish new from old windows**: the final `view.check` in `open_update_window_and_check` still serves an **already open** window (the user clicking "Check for updates" again while the window is idle), and is a no-op for a just-created window.

### Relationship to earlier decisions

§2 "The worker only publishes state; it does not push events" is unchanged: the worker is still the only writer of shared state, and the window still polls every 250 ms. What changes is the window's local rendering of **the request it just sent**, which has an explicit and verifiable termination condition (revision advances), not a timeout or a guess. "Closing the window does not cancel any operation" is also unchanged: the check rendered here is still completed by the worker after the window closes.

### Verification (2026-09-26, this machine Windows)

- `bongocat-ui::update_window` gained 5 tests: 2 pure-function tests (`a_requested_check_renders_instead_of_the_previous_result` pinning revision semantics, `a_check_is_only_asked_for_when_one_would_start` pinning the three admission conditions), and 3 headless render tests (`a_window_opened_for_a_check_paints_that_check_from_its_first_frame` pinning that neither the first frame nor polling puts the previous result back; `a_check_asked_over_an_unpolled_result_is_not_overwritten_by_it` pinning that the anchor is the revision at request time rather than the last poll; `a_window_opened_onto_the_published_state_offers_to_check` pinning that `Current` semantics were not bent by this change). Render test total 20 -> 23; `bongocat-ui` 170 items pass.
- Reverse verification: the new render tests fail when "send request during construction" is removed (reporting `a window opened for a check opened onto the result of the last one`), fail when "polling does not adopt an unadvanced revision" is removed (reporting `the result of the last check came back over the check being asked for`), and fail when the anchor is changed back to the window's last polled revision (reporting `a result this window had not polled replaced the check it just asked for`) — each of the three changes is load-bearing, not vacuous.
- `cargo fmt --all -- --check`, `cargo clippy` (workspace excluding `bongocat-app`, plus `bongocat-app` with `storage-test-injection` and `production` features), `cargo test --workspace` (44 targets), `cargo check --workspace --release` pass. Two `tools/tests` failures, symlink permission and path separator, are existing Windows environment failures unrelated to this change.

### Boundaries

- **Not verified**: how the first frame looks on a real machine. The logic is pinned by headless render tests, but "seeing the progress bar immediately on open" still needs a human to look; the product was not launched for manual checking here.
