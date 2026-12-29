# ADR-0106: Local OBS browser-source stream for picture kits

## Status

Accepted (2026-12-29). The stream crate and the Windows overlay publishing are
tested on this host; the macOS publishing change is not compiled here, and OBS
Studio itself was not run against the server.

## Context

PLAN.md section 7 asks for one-click output for OBS Studio: a local address such
as `localhost:PORT` used as a Browser Source with a transparent background and
no internet needed. Window capture already works for the Live2D model (window
mode on Windows, ADR-0089), but a transparent browser source needs pixels that
can be sent over HTTP.

The overlay already rasterizes an active picture kit on the CPU through
`bongocat_kit_render::PictureRenderer`: it holds the current `PictureBitmap`
(premultiplied RGBA8) and reports exactly when the frame changes (kit import or
edit, pose change, pressed-set change, clear). A second renderer or a web
graphics engine in the page would duplicate that work and still have to agree
with the window pixel for pixel.

## Decision

### Shared frame slot and localhost server

Add the platform-neutral crate `crates/bongocat-kit-stream` (no `unsafe`,
dependencies `bongocat-kit-render`, `image` and `std`):

- `KitStreamFrameSlot` is a cloneable `Arc<Mutex<...>>` holding the newest
  `Option<Arc<PictureBitmap>>` and a revision. `publish` changes the slot and
  moves the revision only for a different picture: the same `Arc` again, or
  `None` while no frame is active, is a no-op. `revision` starts at `0`.
  `latest` and `revision` let callers and tests read the state.
- `KitStreamServer::start(slot)` binds `TcpListener` on `127.0.0.1:0` (the
  operating system assigns a free port on localhost only), starts one accept
  worker thread and returns the server with `local_addr()` and `url()` (for
  example `http://127.0.0.1:53124/`). The worker hands each accepted connection
  to its own short-lived thread; at most 8 connections are served at once and
  extra connections are closed at once so the browser retries. `Drop` sets the
  stop flag, wakes the accept loop with one loopback connection, joins the
  worker (which closes the listening socket) and joins the connection threads.
- Routes: `GET /` serves a self-contained HTML page (no external fonts,
  scripts or styles) with a transparent `html`/`body`, margin `0` and a
  full-viewport `<img>` using `object-fit: contain`. Its script polls
  `/revision` every 60 ms and only fetches `/frame.png?rev=<rev>` when the
  revision moves; a `404` hides and clears the image (the picture was cleared),
  and a network error makes the next poll retry the revision instead of waiting
  for a change. `GET /revision` returns the plain revision with
  `Cache-Control: no-store`. `GET /frame.png` returns a PNG of the current
  frame, encoded once per revision and cached by revision.
- PNG stores straight alpha while the overlay bitmap is premultiplied, so
  `encode_png` divides each colour channel by its alpha (alpha `0` becomes
  transparent black, alpha `255` is copied unchanged). The page's transparent
  background then shows through the pose and any transparent input areas.
- Everything is localhost-only and bounded: at most 8 connection threads at
  once, a request cap of 8 KiB, a 1.5 s total deadline for reading the request
  head (with 500 ms per-read waits), a 2 s write timeout on responses,
  `Connection: close` on every response and no request logging. A stalled or
  slow client only holds its own connection thread until the deadline, so it
  never delays another request such as the `/revision` poll. No CORS header is
  sent, so another web page cannot read the frame bytes with `fetch`, and a
  request whose `Host` header does not name `127.0.0.1` or `localhost` on the
  bound port gets `404`, so a rebound domain cannot read them either. The page
  and its requests are same-origin. The server has no external resources and no
  telemetry.

### Overlay publishing

- `bongocat-overlay` depends on `bongocat-kit-stream`. The Windows and macOS
  product sessions carry a `KitStreamFrameSlot` and publish the renderer's
  current bitmap (`Some(Arc::clone(bitmap))`) on the same trigger as the
  picture texture upload in `update_picture_layer`, and `None` when the picture
  layer is cleared or the kit could not be prepared. Replacement windows reuse
  the slot contents, so no extra publication is needed there.
- `ProductOverlaySession::start(..., picture_kits, stream_frames)` takes the
  active picture kit handle and a caller-provided frame slot, so the
  application can start `KitStreamServer` on the same slot and stop both
  together. Pass `KitStreamFrameSlot::default()` when no output reads frames.

### Application and UI wiring

- `bongocat-app` owns the shared `KitStreamFrameSlot` and an optional
  `KitStreamServer`. `main.rs` hands the slot to `ProductOverlaySession::start`,
  so the overlay publishes and a server started later serves the same frames.
- `SettingsCommand::SetKitStreamOutput { enabled }` starts a server on the
  shared slot or drops it; `SettingsSnapshot::kit_stream`
  (`SettingsKitStream { enabled, url }`) carries the state and the
  `http://127.0.0.1:PORT/` URL only while running. Starting or stopping moves the
  snapshot revision once; a repeated request is a no-op. Nothing is persisted:
  closing the app stops the output (Application::shutdown drops the server), and
  a later start binds a new port.
- A start failure is logged once (`kit_stream` / `kit_stream_start_failed`) and
  answered with `KitStreamFailed` (`kit_stream_failed`). The clipboard refusal
  for the copy action is `KitStreamCopyFailed` (`kit_stream_copy_failed`).
- The Picture kits page has an "OBS browser source" section: a start/stop
  button and, while running, the URL with a copy button that uses the platform
  clipboard and shows a success toast. The button is disabled while a command is
  in flight; errors use the shared error notification. The section is session
  state, shown with or without an active kit; with no active kit the served page
  stays transparent until a kit is imported.

## Consequences

- A transparent OBS browser source needs no key colour, no window-mode
  background and no internet: add the printed `http://127.0.0.1:PORT/` URL (and
  the OBS default transparent body CSS) as a Browser Source.
- The served frame is the same bitmap the window draws, at the same 1024-pixel
  cap, without a second rasterizer or GPU readback.
- Cost is one small `/revision` poll per 60 ms per open browser source and one
  PNG encode per actual frame change; an idle cat encodes nothing.
- The server stops with the overlay session because both live in the process
  and the slot stops receiving frames; `Drop` joins the worker and the bounded
  connection threads so a shutdown cannot leave a listener behind.
- The browser source shows picture kits only. Live2D models keep OBS window
  capture, which is unchanged.
- A local process can still connect to the loopback port and read the frames;
  the output is the overlay image the user chooses to show, not private data.

## Verification and limits

- `cargo test -p bongocat-kit-stream --offline --locked`: 6 tests over real
  loopback sockets cover the served page markers, the revision sequence, PNG
  decode with transparent and half-transparent pixels preserved, repeated and
  cleared frames, `HEAD`/`405`/`404` routes, oversized, stalled and slow-drip
  clients (a stalled or dripping client does not delay `/revision`, and the
  server cuts a slow request at the request deadline), and server drop
  releasing the port with distinct ports for two servers.
- `cargo clippy -p bongocat-kit-stream --all-targets --offline --locked -- -D
  warnings` is clean.
- `cargo check -p bongocat-overlay --offline --locked` and clippy on the
  overlay library are clean. The Windows picture tests (`cargo test -p
  bongocat-overlay --offline --locked --lib picture`, with the Cubism link
  workaround) pass, including a new test that the session publishes a frame
  for an active kit, keeps the revision on an unchanged tick and publishes
  `None` after the kit handle clears.
- Not verified: OBS Studio's browser source itself (transparency, default
  custom CSS and polling behaviour in its Chromium build), a visible on-screen
  session driven by real global input, and the macOS overlay path, which was
  edited to mirror Windows but cannot be compiled on this Windows host.
