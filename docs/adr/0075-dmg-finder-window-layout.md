# ADR-0075: Finder window layout and volume icon for the disk image

Status: Accepted (2026-09-29)
Supplements: ADR-0033 item 4 (`.dmg` is produced by the operating system's disk image tool)

## Background

ADR-0033 moved `.dmg` building from `cargo-packager` back into `crates/bongocat-packaging`, producing the image with `ditto` + `hdiutil` + `codesign`. At that point the image contained only the bundle and a symlink to `/Applications`, with no Finder metadata, so the mounted window was entirely decided by Finder's defaults: a content-fitted size, 48 px icons, entries arranged by name, toolbar and status bar present, and a generic disk image icon in the title bar and path bar.

Tauri v2's default `.dmg` is not like that. Its `bundle.macOS.dmg` defaults are

| Setting | Default value |
| --- | --- |
| `windowSize` | `660 × 400` |
| `appPosition` | `180, 170` |
| `applicationFolderPosition` | `480, 170` |
| `background` | `null` |
| `windowPosition` | `null` |

> 2026-09-29 revision: the installer window gained a repair-command entry and became an inverted-triangle arrangement of three entries, so the window and icons changed to 660×420, 96 px icons and 13 pt labels (ADR-0076). The width and origin are unchanged.

And it hands the window arrangement to the `create-dmg` script (`--icon <app> 180 170 --app-drop-link 480 170 --window-size 660 400 --volicon <icns> --hide-extension <app>`). The `--window-pos`, `--icon-size` and `--text-size` options Tauri does not pass fall back to `create-dmg`'s own defaults (`WINX=10`, `WINY=60`, `ICON_SIZE=128`, `TEXT_SIZE=16`), so its default image is actually a 660×400 window, 128 px icons, 16 pt labels, app on the left and `Applications` on the right, no toolbar and status bar, path bar kept, and a volume that has the application icon.

None of these numbers came from this repository, so there must also be one explicit source on the packaging side.

## Decision

### 1. The layout is described by a `.DS_Store` written at build time, without going through Finder

The window layout is not in the image's filesystem. When Finder opens the volume it reads `.DS_Store` at the volume root and takes the window size, icon positions and icon view settings from it; without that file it uses its own defaults. `create-dmg` (and Tauri) mounts the image and then drives Finder with AppleScript to arrange the window, and Finder happens to write `.DS_Store` out.

This project does not take that path, because it does not work in unattended environments:

- Controlling Finder with AppleScript requires a graphical login session and a one-time "control Finder automatically" permission; `create-dmg` itself provides `--skip-jenkins` for this, and Tauri passes it when `CI=true` — meaning Tauri's CI artifacts do not have this layout in the first place.
- When the permission is denied, the script fails midway and leaves a half-arranged image.
- Incidentally, ADR-0033 already recorded that `create-dmg` cannot even complete mount parsing on current macOS.

Therefore `crates/bongocat-packaging` writes `.DS_Store` at the volume root directly, with exactly the content `create-dmg`'s `template.applescript` would make Finder record: `bwsp` (window bounds and the Finder chrome parts to hide), `icvp` (icon view settings, including icon and label sizes), `vSrn` (view settings version), and one `Iloc` (icon coordinate) per entry at the volume root. The entries and coordinates are supplied by the packaging tool — an entry name must really exist at the volume root, otherwise the coordinate is meaningless — and the window's own values (width, origin, icon and label sizes) live in `finder_store::WindowLayout::default()`, while the entry coordinates live in `build_disk_image`.

The path bar is deliberately not hidden: it shows the volume name and volume icon at the bottom of the window, Tauri does not hide it either, and `template.applescript` has no statement for it.

### 2. The `.DS_Store` encoder is implemented in this repository

`crates/bongocat-packaging/src/finder_store.rs` writes this file. The format is a buddy-allocator B-tree: a 4-byte file header, a 32-byte `Bud1` prelude, and three blocks (the directory block pointing at the tree root, the tree whose records all live in a single 4096-byte leaf page, and the allocator's block table). The `bwsp` and `icvp` values are binary plists, written by `plist`.

Neither of the two third-party options investigated was adopted:

- **`ds_parser =0.4.0`** (`.DS_Store` parsing and writing, typed, with HFS+ round-trip tests): its license is BlueOak-1.0.0, which is not on the `deny.toml` allowlist and would require opening a non-OSI license; the parser would also bring in 10 new crates, among them `alias_record` (Alias records, i.e. background image aliases), none of which this project uses.
- **`cargo-codesign`'s `ds_store` module** (MIT OR Apache-2.0, no license exception needed): it belongs to a cross-platform signing CLI and would bring in `ed25519-dalek`, `dialoguer`, `clap`, `toml` and more, while this project only needs the byte layout of one module.

Only two dependencies are actually added, and both are already in `Cargo.lock` (already depended on by `cargo-packager` and other crates); the net change to `Cargo.lock` is two extra dependency lines under `bongocat-packaging`:

| Dependency | Purpose | Replacement boundary |
| --- | --- | --- |
| `plist =1.10.1` | Writes the binary plists for `bwsp` / `icvp` | Used only inside `finder_store`; plist types do not appear on the packaging tool's public surface |
| `tempfile =3.27.0` | Temporary mount point for the volume | Only provides a directory that gets deleted |

The in-house encoder's failure mode is bounded: `.DS_Store` only affects what Finder reads, not the files in the image, so a formatting mistake makes the installer window fall back to Finder's default layout instead of failing the installation.

### 3. The volume icon needs a writable mount, so the image is created writable and then converted

Finder's volume icon is `.VolumeIcon.icns` at the volume root plus a file attribute on the volume root. The attribute can only be written on a mounted writable volume, while a `ULMO`-compressed image is read-only once mounted, so the sequence becomes:

```text
hdiutil create -srcfolder <staging> -format UDRW   # writable
hdiutil attach -nobrowse -noverify -noautoopen -mountpoint <temp directory>
SetFile -a C <mount point>                          # volume uses .VolumeIcon.icns
hdiutil detach
hdiutil convert -format ULMO -o <image>             # compression format chosen in ADR-0033
codesign
```

`SetFile` is provided by macOS itself at `/usr/bin` (`create-dmg` uses the same tool) and does not depend on Command Line Tools; when it is missing the build fails outright instead of silently losing an icon. `.VolumeIcon.icns` is `resources/icons/logo-macos.icns` itself, marked as an icon file with `SetFile -c icnC`, consistent with `create-dmg`.

The mount point is placed in the system temporary directory rather than the output directory: measurements showed that mounting a writable volume inside the build tree makes macOS write `.fseventsd` (the filesystem-events log) into the volume, adding a hidden file to the artifact that changes with "who happened to be looking at the checkout"; mounting under the temporary directory produced none in three measurements. The mount is held by a guard object that unmounts on any early return or panic, so a failed build never leaves a mounted volume on a developer's machine.

### 4. The `icvp` key set must match exactly what Finder itself writes

This was found by measurement: when only a few keys such as `iconSize`, `textSize` and `arrangeBy` were written, Finder still opened the window with 48 px icons; only after completing the full key set Finder writes itself (including `backgroundType`, the three `backgroundColor*` keys, `gridOffsetX/Y` and `gridSpacing`) did 128 px take effect. Icon view defaults clearly do not mean "keep existing values for missing keys"; the whole record is judged together.

Therefore the key set is a contract with Finder rather than a preference, and the unit tests in `finder_store` assert on the entire list of key names.

### 5. The compression format, filesystem and filesystem events are no longer changed

`ULMO` stays consistent with ADR-0033's measured conclusion; the filesystem remains `hdiutil`'s default (APFS); `.fseventsd` is no longer explicitly removed from the image because item 3 already removed its source.

## Alternatives

- **Adopting a third-party `.DS_Store` crate**: see decision 2 for the reasoning on `ds_parser` and `cargo-codesign`. Both would expand the dependency surface for a fixed record set of about 200 lines, while this project can read and test this layout from the source.
- **Committing a pre-generated `.DS_Store` binary**: projects such as `node-appdmg` do this, but filenames and coordinates then become invisible constants inside a binary, renaming the product or moving coordinates silently breaks it, and contract tests cannot assert on its contents.
- **Layout only, no volume icon**: one fewer mount, but the title bar and path bar keep showing the generic disk image icon, leaving a visible difference from Tauri's default artifact.
- **Build the image as HFS+** (`create-dmg`'s default filesystem): HFS+ volumes have no filesystem-events log, so the item 3 problem disappears naturally; the cost is writing a deprecated filesystem into new artifacts.
- **Switch to `diskutil`**: macOS 27 prints deprecation notices for `hdiutil create` / `attach` / `convert` / `detach` and recommends `diskutil image create` / `image attach` / `image create from`. This change does not switch toolchains; see residual risk 3.

## Impact

- **User-visible**: the macOS installer window becomes the Tauri default look — 660×400, 128 px icons, 16 pt labels, app on the left and `Applications` on the right, no toolbar and status bar, application icon in the title bar and path bar.
- The image volume root carries two extra hidden files: `.DS_Store` (3,140 B) and `.VolumeIcon.icns` (the application icon). Finder does not show them by default.
- The build gets one extra writable image and one conversion: about 38 MB of extra uncompressed image on disk briefly, and `hdiutil convert` measured at 1.6 s.
- The size does not grow. The same x64 bundle measured 11,952,090 B, 0.32% smaller than the 11,990,768 B produced in one shot before the change — the difference between the two compression calls comes from the conversion path itself.
- The encoder compiles only on macOS (`#[cfg(target_os = "macos")] mod finder_store;`): disk images and `.DS_Store` are macOS-only artifacts, packaging on other platforms neither reads nor writes them, and the workspace's `-D warnings` gate does not accept an uncalled module. A macOS condition rather than `#[cfg(unix)]` is used because Linux also has no disk image or Finder; allowing it under Unix would misjudge this macOS implementation as cross-platform reusable.
- The volume root changed from two entries to three (the repair command was added, ADR-0076): the three icons form an inverted triangle (`BongoCat.app` and `Applications` on top, the repair command centered below), the window is 660×420 with 96 px icons and 13 pt labels (Tauri's default of 660×400, 128 px and 16 pt suited two entries better), and the volume carries one more executable command file.

## Accepted residual risks

1. **`.DS_Store` is an undocumented Apple format**, and Apple can change it at any time. The consequence is limited to the installer window's appearance: if written badly, Finder ignores the file and uses its own defaults, and installing itself (dragging `.app` to `Applications`) is unaffected. ADR-0033's exit condition is unchanged — after `cargo-packager` switches to a `create-dmg` revision that works on current macOS, this code is deleted together with items 1 and 3 of this ADR.
2. **The unit tests prove bytes, not Finder compatibility.** `finder_store` tests read back their own output with a reader symmetric to the writer, and binary plists are decoded by `plist` itself; the Finder side is measured (see Verification), and the two cannot substitute for each other.
3. **macOS 27 prints deprecation warnings for these `hdiutil` calls**, as well as for `hdiutil imageinfo`. They still work, but switching to `diskutil` is a separate toolchain decision and is not bundled into this appearance change.
4. **`SetFile` must exist on the host macOS.** It ships with the system at `/usr/bin`, and both GitHub's `macos-latest` runner and developer machines have it; when missing, the build fails and names the tool.
5. **Two machines running `just build` at the same time corrupt each other** (shared `target/package/dmg-stage`). That is an existing property of this repository's packaging entry point, unchanged here and not authorized to be fixed by this ADR.

## Verification

- `just check`: fmt, clippy (`--all-targets --all-features`, `-D warnings`), workspace tests and `cargo check --release` all green; `python3 -m unittest discover -s tools/tests` 85 passed.
- The image produced by `just build --target x86_64-apple-darwin`, mounted, and read back via AppleScript to see the settings Finder actually adopted: window `218, 569, 878, 969` (660×400), `BongoCat.app` at `180, 170`, `Applications` at `480, 170`, icons 128 px, labels 16 pt, arrangement `not arranged`, toolbar and status bar hidden.
- Independent cross-check: `ds_parser 0.4.0` parses the `.DS_Store` inside the image with `warnings: []`, and the five records' key values match the written values item by item.
- `hdiutil imageinfo` → `Format: ULMO`; `codesign --verify --deep --strict` passes.
- `GetFileInfo -a <mount point>` → `avbstClinmedz` (`C` means the volume uses a custom icon).
- After mounting, the volume root contains only `.DS_Store`, `.VolumeIcon.icns`, `Applications` and `BongoCat.app`.
- `tools/tests/test_packaging_contract.py` asserts the five window values, the three entries and inverted-triangle coordinates, that `osascript` does not appear in the image build path, and that `SetFile`, the volume icon and the conversion step are still present. The three entries are read back via AppleScript after mounting: `175, 110`, `485, 110`, `330, 255`, with a 660×420 window.
