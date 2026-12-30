# Shared Behavior Fixtures

This directory stores platform-independent behavior inputs and normalized results. Fixtures are the product protocol; they are not tied to GPUI, system APIs or the renderer.

```text
fixtures/
  manifest.json
  input-sequences/
    schema.json
    *.json
  expected-state/
    schema.json
    *.json
  model-fixtures/
    README.md
    cases.json
    cases/
```

Accepted and rejected config schema samples live in `shared/config/fixtures/` and are checked by the same standard validator; they do not represent user data and do not enter release artifacts.

## Conventions

- `schemaVersion` starts at 1; breaking changes must increment it.
- `atMs` is monotonic relative time from the start of the sequence.
- Events with the same `atMs` are processed in array order.
- `key_down/up` use stable physical key names, not localized characters.
- All sets in an expected snapshot are sorted in UTF-8 lexicographic order.
- Floating-point values are normalized to the precision specified by the runner before comparison; v1 uses 6 decimal places.
- `model.parameters` is the sequence's complete normalized parameter projection: it includes the keyboard sides/gamepad buttons declared by `context.keySides` and the mouse buttons touched by the sequence; even when the current value is `0.0` it must not be omitted. The runner must not reverse-select the parameters to compute from the keys already present in the expected snapshot.
- Expected snapshots must declare `provenance`: `legacy_observation`, `product_decision` or `bug_fix`; a golden update must not be without a source.
- Fixtures do not contain absolute paths, user model ids, real shortcuts or personal data.
- `manifest.json` is the explicit registry of input and expected fixtures; `schemaVersion` is 1, `id` and file names must be unique, and every input fixture must have an expected fixture with the same name. Adding or removing a fixture requires updating the manifest in the same change.

## Runner responsibilities

The Rust fixture tests in `bongocat-runtime` must:

1. validate the input and expected schemas;
2. execute events in order with an injectable clock;
3. produce a normalized snapshot at each checkpoint;
4. output field-level differences;
5. give the same business result for the same fixture on Windows and macOS.

Platform adapter scan codes, system permissions and raw messages have separate platform fixtures and do not mix into this directory. For animation and model command priority, switch cleanup and sound order, see `shared/behavior/animation-semantics.md`.

Run these cross-file checks without third-party packages:

```text
python3 tools/validate-fixtures.py
python3 tools/validate-json-schema.py
python3 tools/run-input-fixtures.py
cargo test --locked -p bongocat-runtime --test shared_input_fixtures
```

`validate-fixtures.py` checks input/expected pairing, ids, event time order and checkpoint correspondence; it also copies synthetic model packages to a temporary directory and verifies package discovery, JSON parsing, reference paths and texture header limits. The fixture contract tests in `bongocat-model` / `bongocat-model-store` re-run the same abnormal-package contract with the product parser. `validate-json-schema.py` uses the pinned `jsonschema` version in `tools/requirements.txt`; it first checks the four schemas themselves, then validates input, expected, configuration and window-state fixtures.

`run-input-fixtures.py` is kept as a lightweight independent oracle; the `shared_input_fixtures` test in `bongocat-runtime` executes the same 9 sequences with product strongly-typed events and the state reducer, and compares the full normalized snapshot at each checkpoint. Neither is a platform capture test; real input on Windows and macOS is still covered by product smoke tests. Sound events are verified only as ordered, non-blocking protocol input; no fake audio device result is produced in the expected snapshots. Model package fixtures verify static resource boundaries, do not call Cubism Core, and do not replace drawable, motion evaluation or renderer compatibility tests.
