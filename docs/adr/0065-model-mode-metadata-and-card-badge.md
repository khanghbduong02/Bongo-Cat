# ADR-0065: Model mode metadata and the card badge

Status: Accepted (2026-09-25)
Depends on: ADR-0037 (in-app import of BongoCatMver models), ADR-0047 (model metadata editing boundary), ADR-0059 (UI protocol boundary)

## Context

The model management page needs to let the user see at a glance whether each model uses standard, keyboard, or gamepad mode. The mode must be stable across restarts, and must not be inferred ad hoc from the title or directory name.

Ordinary BongoCat model packages have no separate mode field, but the product's existing key-image resource conventions provide a verifiable shape:

- PNG key images in `resources/left-keys` are the basis of standard mode;
- PNG key images in `resources/right-keys` indicate extra right-hand input resources;
- gamepad mode uses gamepad-specific key names such as `DPad*`, `*Trigger*`, `South/East/West/North`, and `Start/Select`.

These are **classification rules applied at import time**, not a guess re-run on every render. Classification happens after the model staging passes full package validation and before the atomic commit; an ordinary package with no usable key images that does not fit any of the three resource shapes is rejected outright, is not written to the store, and is not written to config.

BongoCatMver is the exception: it has explicit legacy `standard`, `keyboard`, and `gamepad` source sections, and the chosen section is more authoritative than the converted directory shape. Built-in models identify their own mode by stable id `standard`, `keyboard`, or `gamepad`.

## Decision

### 1. Installed model metadata persists `input_mode`

Each record in the current v1 `model.imported_models[]` contains:

```json
{
  "id": "model-storage-id",
  "title": "User-facing title",
  "input_mode": "standard"
}
```

`input_mode` is a required `standard`, `keyboard`, or `gamepad`. It is written to `config.json` together with the title after the import transaction completes, and is read from config on restart. Renaming a model changes only `title` and must keep the original `input_mode`; deleting a model deletes the whole metadata record.

`model.built_in_models[]` continues to store only `id` and `title`. The built-in mode is derived from the stable id owned by the build and is not duplicated in user config.

`input_mode` is not part of the `{ id, source }` model identity, adds no mode-editing command, and is not reverse-parsed from the display title.

### 2. Ordinary package mode is decided at import

After copying an ordinary package, normalising key names, and running the second `PreparedModel` validation, `bongocat-model-store` scans the staging tree with the same direct `.png`/filename semantics the runtime uses when reading key images:

1. either hand has a gamepad-specific key name → `gamepad`;
2. otherwise either hand has `right-keys` → `keyboard`;
3. otherwise `left-keys` exists → `standard`;
4. neither exists → `InvalidPackage`, and the import transaction fails.

The result is returned from the store API together with the model, and Application writes the metadata in the same import loop. When mode classification fails, the user's source directory, the store destination, staging, and config all remain unchanged. A lone `right-keys` is enough to classify as keyboard; gamepad classification does not rely only on `East` but checks the full subset of the built-in/converted gamepad vocabulary.

Mver conversion does not re-apply the heuristics above over the source section; it passes the legacy mode chosen by the user into the same commit tail. Built-in models are not inferred from the resource directory either; they map directly from the stable preset id.

### 3. The settings snapshot projects a strongly typed mode

`bongocat-ui-protocol` owns `SettingsModelMode` independently. Application maps the config/model values exhaustively to that protocol type and puts it in `SettingsModelEntry.input_mode`. A normally imported model always has this value; only an abnormal directory placed in the store by hand that fails package validation can lack a mode badge.

The GPUI page consumes only the snapshot; it does not read config, scan model directories, or interpret ids or titles itself.

Config, model-store, and UI protocol each keep their own stable enum to avoid cross-layer dependencies or leaking third-party types. Application's mapping must cover every enum value.

### 4. The card's top-right corner uses an icon-free, neutral GPUI Kit badge

At the pinned GPUI Kit revision, `Badge` natively supports numbers, dots, and icons; it is not a text-label primitive. The Models page keeps `Badge` as the cover overlay container but no longer uses its icon/number overlay; the visible content becomes a compact `secondary` `Tag` matching the original implementation:

- standard, keyboard, and gamepad use the same neutral theme colour;
- the mode difference is expressed by localised text, without adding colourful background noise.

The badge sits at the top-right corner of the cover, adds no card row, and does not change the cover, the title edit surface, or the card height. The mode text is always visible, the badge is read-only, and it is not added to the Tab order.

### 5. This ADR does not change runtime input bindings

In this stage, `input_mode` is import-source/model-category metadata used for config integrity, the snapshot, and the model card display. It does not switch runtime key/gamepad bindings in this ADR; the existing default keyboard binding for installed models and the built-in gamepad special case remain maintained by their own tasks.

Thus "the card shows Gamepad" means the model comes from or is identified by the build as gamepad mode; it does not mean this ADR has completed runtime input wiring for installed Mver gamepad models. If a future change makes this field drive input behaviour, it must separately modify the runtime/overlay contract, migrate existing binding tests, and complete two-platform gamepad verification; it must not happen silently inside a pure UI change.

### 6. The current v1 adds a required field directly

The full v1 has not been released yet, so no schema version, migration, alias, or legacy-field fallback is added. Installed metadata missing `input_mode`, an unknown enum value, or any other old development structure is not the current full v1 and is handled by the existing strict config recovery boundary. Development and Production use the same structure under different storage roots.

## Consequences

- Ordinary models do not enter the store or config as "unclassified"; if the mode cannot be decided, the import fails.
- The three Mver conversion modes form a strongly typed chain across config, snapshot, and card.
- For ordinary packages, the title, directory name, and specific artwork files cannot change the saved mode; renaming, deleting images, directory changes, and restarts do not re-infer it.
- Built-in modes are not mixed with user-editable title or cover metadata.
- The UI uses official GPUI Kit components, theme colours, and visible localised copy, with no custom-drawn state; the mode badge has no icon, sits at the top-right of the cover, and keeps the neutral `secondary` colour.

## Unverified / follow-up

- The real look of the top-right mode badge in the Windows/macOS settings window, Retina/DPI, and long localised text still need platform smoke checks and screenshot review.
- Runtime input wiring for installed Mver gamepad models is outside this ADR; if the product wants the mode badge to also represent actual input behaviour, a separate task is needed.
