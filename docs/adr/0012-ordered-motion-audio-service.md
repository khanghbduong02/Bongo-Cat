# ADR-0012: Ordered Motion Audio Service

Status: Accepted
Date: 2026-08-31

> Later revision (2026-10-12): `rodio` was upgraded from `=0.22.2` to the exact crates.io
> pin `=0.23.0`. That release bumped `cpal` from `0.17.3` to `0.18.2` and unified the
> previously separate cpal error types (`StreamError`, `BuildStreamError`,
> `PlayStreamError`, `DevicesError`, `DefaultStreamConfigError`,
> `SupportedStreamConfigsError`) into `cpal::Error`, re-exported as
> `CpalError`/`CpalErrorKind`, and removed `rodio::DevicesError`. The project uses only
> `Decoder`, `SamplesBuffer`, `DeviceSinkBuilder`, `Player` and `rodio::cpal::BufferSize`,
> does not match those error types, and needs zero source changes. Only `playback` and
> `flac` remain enabled, and this ADR's replacement boundary is unchanged.

## Context

Motion in the bundled model3 references FLAC through relative paths. Sound effects are a
product side effect after an action is accepted; they must not enter `RenderSnapshot`,
block runtime/input, or make an action or frame fail because of file, decoding or output
device failure. The old product kept only one motion voice at a time; new actions,
explicit stop, disabling, successful model switching and exit all need clear stop
boundaries.

## Decision

- Use crates.io's latest stable version at the time, `rodio 0.23.0`, exactly pinned, with
  only `playback` and `flac` enabled. Do not enable recording, MP3, MP4, Vorbis, WAV,
  dither or other unused features.
- `bongocat-audio` is an independent Rust owner. It holds an ordered command queue with
  fixed capacity 16, a dedicated worker, decoder, output stream and single voice; runtime
  only publishes strongly typed `Play`/`Stop` non-blockingly and performs no file,
  decoding or device work.
- A motion request triggers sound only after both runtime priority and Live2D resource
  validation accept it. A new motion replaces the current voice; a new motion with no
  sound also stops the old voice. Explicit motion stop, disabling configuration, successful
  model commit and shutdown stop the voice immediately without waiting for the motion fade
  to end.
- After renderer prepare succeeds, model activation sends the model's deduplicated sound
  paths as `Prepare` to the audio worker. The worker decodes FLAC here into an immutable
  PCM cache; the model is committed only after both renderer prepare and PCM prepare
  complete. Warm-up failure only produces stable audio diagnostics and still allows model
  commit; a later play then fails with the existing degradation semantics and must not
  block actions or rendering. After a successful commit, `ActivatePrepared` keeps only the
  new active model's cache.
- For a motion of the already active model, the same runtime command first publishes a
  cached `Play` to the ordered queue, then starts the motion on the same monotonic tick.
  The action path performs no file I/O, decoding, device creation, `get_pos()` waiting or
  1 ms polling. The audio owner prefers opening the default device with a 512-frame
  buffer, falling back to rodio's default sink when the device refuses.
- Volume uses a validated strongly typed `[0, 1]` value; the current product trigger value
  is `1.0`. At most one motion voice exists at a time; no mixing and no queued delayed
  playback.
- Queue overflow must not block runtime: return the original command, increment an
  anonymous overflow counter, drop the backlog whose order cannot be proven, and force-stop
  the voice. File I/O, decoding and output failures produce stable error codes and
  aggregate diagnostics; later commands can recover the service. Diagnostics contain no
  user paths or audio content.
- The application first stops input and runtime, then stops and joins the audio worker;
  before returning `Stopped`, the worker stops the voice, drops pending commands and
  releases the rodio/CPAL output owner.

## Dependency Boundary

`rodio 0.23.0` declares `MIT OR Apache-2.0`, Rust 1.87+, and the repository was still
active on the audit date; underlying CPAL supports Windows/macOS system output. rodio
0.23.0 bumps `cpal` to `0.18.2`, so the lockfile resolves to `0.18.2`; the project does not
depend on or fork CPAL directly to fake a version upgrade.

rodio/CPAL types do not leave the private backend of `bongocat-audio`. Replacing the audio
library only requires keeping `MotionAudioClient`, strongly typed commands, diagnostics and
the shutdown contract, without changing runtime, model or UI public protocols. The
corresponding output target is enabled later when Linux is evaluated after release; the
current Linux contract build does not link ALSA, and Linux audio is not a Windows/macOS
first-release blocker.

## Consequences

Audio decoding cost moves to model activation; device opening remains lazy in the audio
owner, but runtime does not wait for it. `rodio::Player::get_pos()` reflects only the mixer
position and cannot confirm speaker playback start, so it is no longer used as an animation
clock. The current implementation supports FLAC as actually used by the existing bundled
models; a new format must first become a model compatibility requirement, then enable the
decoder feature and tests separately. Default device hot-switching, runtime stream error
callbacks, end-to-end audio/frame timing measurement, 100-cycle model/audio resource
measurement and 8-hour soak remain follow-up stability acceptance items and are not
replaced by this ADR's unit tests.
