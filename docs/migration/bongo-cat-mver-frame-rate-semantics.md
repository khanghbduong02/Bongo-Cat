# Bongo-Cat-Mver Frame Rate Semantics

Status: the reference implementation's frame-rate semantics are frozen; after comparison, 1 item was adopted (adding value range and semantics to the `overlay.maximum_fps` contract), 3 items were explicitly rejected
Recorded: 2026-09-23
Reviewed version: tag `v1.6.0` = commit `4da0b9468ad3b6ffaa096eba3f080501d6ab0b5c`, the baseline pinned by `docs/migration/bongo-cat-mver-reference.md`; upstream `SFML 2.5.1` and `CubismNativeSamples`

> This document records **behavior facts** of the reference implementation and does not authorize copying, translating or relicensing its source. All references are read-only comparisons.
> It expands `docs/migration/bongo-cat-mver-reference.md` on the single topic of frame rate: the pinned commit, documentation priority and usage rules follow that baseline; this file only adds frame-rate semantics and details of rejected items.

Purpose: freeze how `Bongo-Cat-Mver` handles "maximum frame rate" as a comparison source for this product. It answers two questions — where frame-rate limiting should take effect, and how model animation should consume time. This document records only **facts of the reference implementation and its upstream basis** and does not change any product behavior.

Basis: the tag above and the upstream implementation; **upstream code is cited because the key behavior is not in Mver's own code** — Mver does not hand-write any throttling loop; throttling semantics are decided entirely by SFML's window layer.

## 1. Configuration and application point

| Item | Location | Notes |
| --- | --- | --- |
| Configuration key | `BongoCatMver/src/data.cpp:24` | `decoration.framerateLimit`, integer, default `60` |
| User interface | `BongoCatMverUI/setting_cat.xaml:160` | Title "Frame rate limit"; `MaxLength=3`, `TextChanged` keeps only digits, `LostFocus` writes `0` back for an empty value and persists immediately (`setting_cat.xaml.cs:172`, `:190`) |
| Configuration document | `BongoCatMverUI/tutorial/Tutorial_ConfigComparisonTable.xaml:107` | Configuration comparison table shipped with the app; explicitly says `0` means unlimited and states its cost |
| Application point | `BongoCatMver/include/catmain.h:166` | `window.setFramerateLimit(data::cfg["decoration"]["framerateLimit"].asInt())`, the only one in the whole repository |
| When it takes effect | `setWindow()` in `catmain.h` | Called only on startup, on `UIWM_WRITECONFIG` (UI `PostMessage` after saving) and on `Ctrl+R`; that function changes only window style and position and **does not rebuild the window**, so the limit can change mid-session without restarting the process |

`0` is a legal third state: SFML folds it into "unlimited", not "0 frames per second".

## 2. Throttling semantics: sleep fills the remainder of the frame budget

`setFramerateLimit` only records the per-frame budget; the actual wait happens on every present:

```cpp
// SFML 2.5.1 src/SFML/Window/Window.cpp
void Window::setFramerateLimit(unsigned int limit)
{
    if (limit > 0)
        m_frameTimeLimit = seconds(1.f / limit);
    else
        m_frameTimeLimit = Time::Zero;          // 0 = unlimited
}

void Window::display()
{
    if (setActive())
        m_context->display();                   // swap buffers, present

    if (m_frameTimeLimit != Time::Zero)
    {
        sleep(m_frameTimeLimit - m_clock.getElapsedTime());
        m_clock.restart();
    }
}
```

What decides the outcome is when `m_clock` restarts: it restarts at the **end of the previous `display()`** (the other restart is in `initialize()`). So the next time `getElapsedTime()` is read, it equals exactly **the time already spent in this frame** — sleep only fills the difference, and **the present interval is always `1/limit`**, not `1/limit + work time`. Mver's loop order supports this too: `clearCatWindow()` → `drawCat()` (including model evaluation) → `window.display()` (`src/main.cpp:241`, `:262`).

When work exceeds the budget there is no avalanche and no catch-up: `sf::sleep` returns immediately for a non-positive duration.

```cpp
// SFML 2.5.1 src/SFML/System/Sleep.cpp
void sleep(Time duration)
{
    if (duration >= Time::Zero)
        priv::sleepImpl(duration);
}
```

That is, when work takes longer than one frame's budget it does not sleep, does not catch up, and does not burst extra frames; the present cadence degrades to "as fast as it can go". This is the same semantics as this product's `bongocat_runtime::FramePacer` (deadline grid, re-anchor on timeout without catch-up); the only difference is the anchor: SFML stores "the remainder relative to the last present", while `FramePacer` stores an absolute `deadline`; the steady-state period is identical.

## 3. Animation time source: fully decoupled from frame rate

The frame-rate limit decides only sampling density; animation progress is decided by the model's own time source. In Live2D mode, Mver updates time once at the start of each frame's `draw()`:

```cpp
// BongoCatMver/src/mode/mode98_live2d_standard.cpp:231
LAppPal::UpdateTime();
```

The model then reads it:

```cpp
// BongoCatMver/src/myUserModel.cpp:368
const csmFloat32 deltaTimeSeconds = LAppPal::GetDeltaTime();
_userTimeSeconds += deltaTimeSeconds;
_dragManager->Update(deltaTimeSeconds);     // then handed to Cubism's motion/expression manager
```

`LAppPal` comes from the official sample; it uses the high-precision performance counter to compute the difference between two readings, **saving an absolute timestamp instead of accumulating**:

```cpp
// CubismNativeSamples Samples/D3D11/Demo/proj.d3d11.cmake/src/LAppPal.cpp
void LAppPal::UpdateTime()
{
    if (s_frequency.QuadPart == 0) { StartTimer(); QueryPerformanceCounter(&s_lastFrame); s_deltaTime = 0.0f; return; }
    LARGE_INTEGER current;
    QueryPerformanceCounter(&current);
    const LONGLONG BASIS = 1000000;
    LONGLONG dwTime = ((current.QuadPart - s_lastFrame.QuadPart) * BASIS / s_frequency.QuadPart);
    s_deltaTime = (double)dwTime / (double)BASIS;
    s_lastFrame = current;
}
```

Therefore at 60 FPS and 30 FPS the model pose is identical at the same wall-clock instant: frame rate changes only sampling density, not animation progress. Note that it has **no step-size cap** (see 5.2).

Non-Live2D modes are not time animation: hand/keyboard textures in `mode 1/2` are selected directly by key state, and `sf::Clock` (`catfunc.cpp:286`) serves only as the ordering timestamp for "which key was pressed most recently" (`max_time()` at `catfunc.cpp:245`). So neither mode can have "frame rate changes animation speed".

## 4. Comparison with this product

| Dimension | Reference implementation (Mver + SFML) | This product (after the 2026-09-24 fix) |
| --- | --- | --- |
| Frame budget algorithm | `sleep(budget − elapsed)` | `wait(deadline − now)` |
| Steady-state present interval | `= 1/fps` | `= 1/fps` |
| Work over budget | No sleep, no catch-up | Re-anchor, no catch-up |
| Number of throttle points | 1 (`window.display()`) | 3 (runtime worker, product frame source, independent overlay loop), same semantics |
| Animation time source | `LAppPal` + `QueryPerformanceCounter` difference | Injected monotonic clock `Duration` difference (testable) |
| Setting takes effect | Requires a configuration reload message | Typed command, takes effect immediately with revision CAS |
| Value range | `0` (unlimited) or `1..999` | `15..=240` |

## 5. Explicitly not adopted

### 5.1 `0 = unlimited` and input filtering that blocks only the upper bound

`0` is a third state and would require `FramePacer` to express "no upper limit" (wait is always 0). This product currently uses the closed range `15..=240`, and the UI blocks only the upper bound (`MaxLength=3` allows `1`, where the motion barely moves) — a lower bound of 15 is more reasonable. Whether to introduce "unlimited" is a product-capability trade-off and is not added until confirmed.

### 5.2 Single-frame step cap for animation time (decided against after evaluation)

Animation time on both sides is "difference of absolute timestamps", so one long interval — system sleep, app suspension, or a model window hidden for a while and then shown again — arrives as **one huge step**: a one-shot motion directly enters completed and stays on the full end sample including natural fade weights, an expression fade-out ends instantly, and every motion UserData timestamp crossed is still emitted under the active playback mode (only when a single bounded batch exceeds its limit is it skipped and counted in `skipped_occurrences`). A natural idea is to cap the per-frame step (for example `100 ms`) so animation "keeps playing".

**The concrete blocker for rejecting it**: this would conflict with the contract frozen in the Technical Design. That contract evaluates fade-in/fade-out from "absolute elapsed time since the transition start", so **the same instant yields the same alpha at any frame rate**; if the animation timeline became accumulated time capped per step, alpha at the same wall-clock instant would differ depending on whether a stall occurred, and a 1 s clip could play for more than 1 s during a stall.

**The cost is measurable**: regressions in `bongocat-runtime/src/lib.rs` drive animation to a point in time using large steps via `clock.set(...)` — two one-shot motions complete at `from_secs(2)` and `from_secs(10)`, a 1 s fade-out completes with a 1.5 s jump, and 6 other cases sample intermediate frames between 400–1000 ms. With a step cap, all these cases would have to be rewritten as multi-step sequences, or the assertions lose their original meaning.

**The current behavior is not a defect but a corollary of that contract**: a huge step means "at that instant the animation is at its end state". A one-shot motion therefore enters completed directly, and after default values are restored on each later frame its end parameters, part opacity and model opacity continue to apply; it is not "skipped", and it is not cleared back to idle. An explicit stop fade can likewise complete within one large step. What is recorded here is **maintaining absolute-time semantics after evaluation**.

**Trigger conditions** (any one reopens the evaluation): a reproducible user-visible jump appears (requires real-device evidence, not inference); or the product explicitly requires that "animation time does not elapse while hidden". The choice then is to **clamp only the step and change the contract from "same instant, same alpha" to "same animation-time instant, same alpha"**; both cannot hold at once.

### 5.3 Other implementation details not copied

- **The self-measured FPS is wrong**: `FPStimeer.restart()` is at the top of the loop (`src/main.cpp:95`), the reading is at `src/main.cpp:246`, and the throttling sleep is inside `window.display()` at `src/main.cpp:262` — the measurement window excludes the very thing being measured, so it measures "the reciprocal of work time" (1 ms of work shows about 1000 FPS). Measuring frame rate must measure **the interval between two presents**. This product's regression uses "published frames / time window", which is correct.
- **Busy wait**: `while (!data::init());` (at startup in `src/main.cpp`) spins when configuration reading fails.
- **Settings only take effect through the reload path**: UI save → `PostMessage(UIWM_WRITECONFIG)` → re-read configuration → `setWindow()` to reapply frame rate; this product's typed command is stronger and does not adopt this "set it but wait for reload" path.

## 6. Adoption result

- **Adopted this round**: the `maximum_fps` configuration contract gained value-range and semantics notes (`shared/config/contract.md`), aligning with the reference implementation's practice of writing the meaning and cost of frame rate into the configuration document shipped with the product.
- **Already equivalent in the previous round**: remainder sleep / no catch-up on timeout / single throttle semantics / animation uses absolute time difference, see `bongocat_runtime::FramePacer`.
