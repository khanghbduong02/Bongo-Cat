# ADR-0077: Accept Physics Settings Without Outputs

Status: Accepted (2026-09-29)
Supplement: ADR-0060 (model package store boundary), ADR-0061 (Live2D playback boundary)

## Context

`bongocat-model`'s `validate_physics_resource_value` used to require every
`PhysicsSetting` to have inputs, outputs and at least two vertices; a missing output caused
the entire package to be rejected with `physics3 settings require input, output, and at
least two vertices`.

That rule was stricter than the format itself. The official Live2D `physics3.json` schema
(`FileFormats/physics3.json.md` in `Live2D/CubismSpecs`) lists `Output` as a required
**key**, but places no requirement on array length; models exported from Cubism Editor
normally contain settings that "simulate particles but write back to no parameter".

The model reported by the user is exactly this case. Of the 32 `PhysicsSettings` in
`cat.physics3.json`, 16 have `"Output": []`, with names such as "Hair Y-axis",
"Wing physics", "Earring" and "Ahoge 2" — settings built in the editor whose outputs were
later connected elsewhere. The standard/keyboard/gamepad versions of all three modes have
this shape (16/15/14), and this `cat.physics3.json` is byte-identical (`c6722ed4f8b815b4`)
to the one under the original MVer model's `img/standard/cat_model/`, showing that
conversion did not modify it and that the problem was always on the validation side. Old
versions could import it because they went through the official Cubism Framework parser,
which also does not require non-empty outputs.

The result: the package failed before validation passed, the user saw "invalid model
package", while the model itself was fully usable.

## Decision

### 1. Outputs may be empty; simulation still runs but writes nothing back

Remove the `setting.outputs.is_empty()` requirement, keeping non-empty inputs and at least
two vertices.

The reason is not "loosen it a little and see", but that the evaluator was already
implemented with this semantics. `bongocat-live2d`'s `PhysicsRuntime` allocates each
setting's output buffer with `setting.outputs.len()` (`reset` in
`crates/bongocat-live2d/src/physics.rs`); both `step` and `interpolate` iterate over the
output list. When the list is empty the loop body does not execute, particles simulate as
usual, and the result has nowhere to be written. This is exactly the official Framework
behavior — `csmUpdatePhysics` computes particles for each setting and writes them back per
`Output`; no output means no write-back.

So empty outputs are **inert**, not **invalid**: they describe "this setting cannot drive
any parameter", not "this setting is broken".

### 2. The two kept requirements still have teeth

- **Non-empty inputs**: a setting with no input cannot react and is equivalent to having no
  rigid body.
- **At least two vertices**: a single vertex cannot hang a pendulum, and `reset` also relies
  on the previous vertex to derive the initial position.

Both remain rejected, and each counterexample is pinned by tests.

### 3. Meta counts are still validated truthfully

`TotalOutputCount` of 0 is legal, and the count consistency check (the `Meta` declared value
must equal the actual array length) is unchanged. That check guards against contradictory
metadata and is unrelated to whether outputs are empty.

## Consequences

- The reported model and another model with the same issue (`Xiao II · Standard mode`) can
  now be imported, with behavior `Ready` and physics evaluated as usual.
- Consistency with Cubism Framework is improved: both paths now give the same answer for
  the same file, and the validation layer is no longer stricter than the reference
  implementation.
- Only outputs were relaxed. Field-level rules (weight range, `VertexIndex` bounds, Meta
  counts, Id uniqueness, etc.) are untouched, so this is a targeted correction, not a
  general "loosening".
- Regression tests are in two layers: `bongocat-model` pins "empty outputs are legal,
  missing input/missing pendulum are still rejected, mixed rigs work", and
  `bongocat-live2d` pins "settings with empty outputs are skipped while adjacent valid
  settings still drive parameters" — the latter prevents skip logic from degenerating into
  "the whole rig becomes a no-op" while tests still pass.
