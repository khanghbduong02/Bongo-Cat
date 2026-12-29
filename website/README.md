# BongoCat download site

A static, single-page download site for the BongoCat desktop app. It has no
build step and no framework: plain HTML, CSS and a small JavaScript file. The
site loads nothing from other domains (no fonts, analytics or CDNs), so it
passes the Content-Security-Policy in `vercel.json` unchanged.

## Files

| Path | Purpose |
| --- | --- |
| `index.html` | The page: features, picture kits, OBS output, download, FAQ. |
| `styles.css` | All styles, including reduced-motion and small-screen layouts. |
| `app.js` | Reads `release.json` (version, size, SHA-256), wires the copy button. |
| `release.json` | Generated when a package is built; the page falls back to HTML text if missing. |
| `download/` | The downloadable Windows x64 zip, produced from a local build (see below). |
| `assets/` | App icon (`icon.png`, `favicon.ico`) copied from `resources/icons/`, and the real cat animations (`bongo-cat-demo.webp` / `bongo-cat-demo-idle.png` for the hero, `bongo-cat.webp` / `bongo-cat-idle.png` for the OBS illustration). |
| `vercel.json` | Security headers, CSP and cache rules for Vercel. |

## Real cat animations

The cat frames in all four files are rendered from the bundled `standard` Live2D
model, not drawn by hand. The 8 s timeline drives the model's breath and eye
blink and presses the model's own key images to type the account name
`khanghbduong02` after a fixed `github.com/` prefix. The cursor and the cat's
mouse paw then move back and forth, and the pointer clicks "Open GitHub". The
browser bar, text, button and cursor are drawn with Pillow in the same frames.

- `assets/bongo-cat-demo.webp` (612x414, hero): the cat under the browser bar.
  After the fixed `github.com/` prefix, the account name appears character by
  character in the address field with the matching key pressed on the keyboard,
  the cursor and the cat's mouse paw move back and forth, and the "Open GitHub"
  button changes to "Opened" on the click.
- `assets/bongo-cat-demo-idle.png`: the hero frame shown when the visitor sets
  `prefers-reduced-motion: reduce`, with the full account name and "Opened".
- `assets/bongo-cat.webp` (612x354, transparent) and `assets/bongo-cat-idle.png`:
  the same cat timeline without the browser bar, used by the OBS illustration.

`app.js` swaps an animation for the image named by its `data-still` attribute
when the visitor asks for reduced motion.

To regenerate the four files from the repository root:

```sh
python tools/render_bongo_cat_animation.py
```

The script needs Python 3 with `numpy` and `Pillow`. The browser bar uses
Consolas and Segoe UI on Windows, with a Pillow fallback on other systems. It
drives the model through the vendored Cubism Core DLL and rasterizes the
drawables on the CPU; a run takes a few minutes. The timeline (account name, key
times, cursor path, click, loop length) is at the top of the script.

## Deploy to Vercel

1. Install the Vercel CLI and sign in (one time):

   ```sh
   npm install -g vercel
   vercel login
   ```

2. From the repository root, deploy the `website` folder:

   ```sh
   vercel deploy ./website --prod
   ```

   The first run asks for the project name (for example `bongocat-download-site`)
   and links the folder. Later runs with the same folder update the same project.

No environment variables, server functions or build command are needed. The
site is served as static files.

## Updating the download

`download/` is generated, not edited by hand. On a Windows machine with the
Rust GNU toolchain and the Cubism Core DLL and library from `vendor/cubism`:

```sh
export PATH="$HOME/.cargo/bin:$PWD/vendor/cubism/5-r.5/Core/dll/windows/x86_64:$PATH"
RES=$(ls -t target/debug/build/gpui-pre-*/out/libgpui.a | head -1 | sed "s#^#$PWD/#")
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$PWD/vendor/cubism/5-r.5/Core/dll/windows/x86_64 -l dylib=Live2DCubismCore -C link-arg=$RES"
CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  cargo build -p bongocat-app --release --locked --offline \
  --config 'profile.release.package.gpui-pre-windows.debug-assertions=true'
```

The `--config` override exists only for machines without the Windows SDK
`fxc.exe` shader compiler, which `gpui-pre-windows` otherwise needs for
release builds; it makes that crate compile its shaders at runtime instead.
Use the normal `just build` (MSVC) for official artifacts.

Then package the executable with models, runtime DLL, licenses and a short
readme into `website/download/BongoCat-<version>-windows-x64-portable.zip`,
and write `website/release.json`:

```json
{
  "version": "2.4.1",
  "channel": "Windows x64 portable preview",
  "file": "download/BongoCat-2.4.1-windows-x64-portable.zip",
  "size": 0,
  "sha256": "<hex>",
  "built": "YYYY-MM-DD"
}
```

The page reads `version`, `size`, `sha256` and `file` from `release.json`;
unknown keys are ignored. Without the file, the page keeps its built-in
fallback text and the download link still points at the zip.

## Notes before a public release

- The portable zip contains `Live2DCubismCore.dll` and the Live2D sample
  models from `resources/models`. Before distributing it publicly, complete the
  Live2D Cubism attribution and redistribution review described in
  `AGENTS.md` §3.1 and §6, and keep the `licenses/` folder in the zip.
- This build is unsigned; the download section tells users what SmartScreen
  may show.
- Only the Windows x64 portable package is produced this way. macOS packages,
  signed installers and the updater payload come from the repository's release
  pipeline.
