# ADR-0028: Rust i18n catalog structure

Status: Accepted (2026-09-10)

## Context

BongoCat originally placed all copy under flat `ui.*` keys. As the settings, models,
shortcuts and diagnostics pages grew, that naming could not express page context and also
let the same word be reused incorrectly under different meanings. `rust-i18n` flattens
nested JSON into lookup paths at compile time, so we can get both a readable source file
hierarchy and stable runtime keys.

## Research Findings

- [Zed](https://github.com/zed-industries/zed) organizes desktop UI resources by product
  domain and page area; state and actions are not one meaningless `common` object.
- [Joplin](https://github.com/laurent22/joplin) locale resources emphasize stable
  semantic identifiers and parameter contracts; plural/parameter messages are separated
  from page structure, making them easier for translation tools and validation scripts to
  handle.
- [Nextcloud](https://github.com/nextcloud/server/tree/master/core/l10n)'s large
  desktop/server UI maintains messages by functional context and avoids using visual
  component names as keys; the same copy is reused only when the meaning is truly the
  same.
- [KeePassXC](https://github.com/keepassx/keepassx/tree/master/share/translations)'s
  desktop dialogs and menu actions are organized by interaction context, showing that
  buttons, menu items and error messages need stable domain ownership rather than generic
  `label`/`text`.

These projects were not copied directly; BongoCat builds its own catalog based on its
pages and runtime states.

## Decision

Locale files keep a root-level `_version: 1`, all leaf keys use `snake_case`, and are
organized into the following top-level domains:

| Domain        | Content                                                              |
| ------------- | -------------------------------------------------------------------- |
| `navigation`  | Settings window navigation items and page summaries                  |
| `settings`    | Appearance, overlay, model interaction, input, application and runtime settings |
| `models`      | Catalog, identity, import flow, behavior and validation              |
| `shortcuts`   | Shortcut scopes, capture, actions and conflicts                      |
| `diagnostics` | Reserved runtime, input metrics, configuration recovery and export (currently no leaves) |
| `about`       | Product information and user support actions                         |
| `actions`     | Cross-page, semantically stable actions such as confirm, cancel and refresh |
| `status`      | Cross-page lifecycle states                                          |
| `errors`      | Error messages owned by settings/models/runtime                      |

Page areas use bounded, context-bearing fields such as `title` and `description`; entities
or states keep specific names, for example `models.identity.source.built_in` and
`settings.overlay.maximum_fps.description`, instead of context-free `common.name`.
Messages that need parameters keep `%{name}` placeholders; keys, hierarchy and placeholder
sets must be identical across all locales.

Rust queries stable paths directly through `bongocat-i18n` where the copy is actually
used, for example `"models.catalog.load_failed"`. `bongocat-i18n` remains the only
`rust_i18n::i18n!` catalog owner: the UI does not embed JSON again and does not use a
global locale that would share state across concurrent windows. Dynamic summaries, errors,
shortcut conflicts and diagnostic metrics query through the same facade in the function
that owns their presentation semantics, without branching on language to write natural
language.

## Platform Override

A small number of strings need different wording on the two first-release platforms
(macOS / Windows) — for example "menu bar" and "system tray" are the same concept under
different operating-system names. The catalog handles this difference instead of the call
site:

- In the catalog, split the base key into a nested object, for example
  `settings.application.status_icon.label.macos` and
  `settings.application.status_icon.label.windows`, carried by both locales.
- The UI does not write `cfg(target_os = ...)`; it uniformly calls
  `bongocat_i18n::platform_text(locale, base_key)`.
- The `platform_text` lookup order is: `<base_key>.<current_platform_id>` →
  `<base_key>`. `current_platform_id()` takes `target_os` at compile time and returns
  `"macos"` / `"windows"` / `"unsupported"`.

Extension method: when another item later needs per-platform text, add only
`<base_key>.macos` and `<base_key>.windows` to both locale files and leave the call site
unchanged. Items that still do not need per-platform text continue using
`bongocat_i18n::text`. Unknown platforms (Linux, CI hosts) fall back to the base key,
avoiding exposing key strings in the production UI.

## Verification

`bongocat-i18n` tests recursively flatten JSON and compare the language key sets and
placeholder sets; `rust-i18n` fallback continues to use `en-US`. A new language must first
copy the complete structure and then submit translations, without adding or removing
fields.

Platform override coverage runs with the `bongocat-i18n` unit tests: `platform_text`
returns the copy for the corresponding platform on every supported `current_platform_id`,
and falls back to the base key when there is no override.
