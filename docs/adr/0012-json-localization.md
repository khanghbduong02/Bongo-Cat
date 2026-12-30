# ADR-0012: JSON Localization

Status: Accepted (2026-09-10; revised 2026-10-06, 2026-10-26)

## Decision

BongoCat uses `rust-i18n = 4.2.4` to load compile-time embedded JSON language resources.
Application-level resources are managed by the separate `bongocat-i18n` crate; the default
language is `en-US`, and the shipped languages are `zh-CN`, `zh-TW`, `ar-SA`, `vi-VN`,
`pt-BR`, `ko-KR`, `fr-FR`, and `ru-RU`.

**Language naming uses a nominating style with a region subtag**, consistent with `en-US`:
one catalog ships per language, the region subtag nominates the primary variety the copy
was written in, and it does not claim a regional specialization the catalog does not carry.
`en-US` is itself this kind of name — it also serves `en-GB`.

**Resolution uses RFC 4647 language-subtag fallback** (the approach of browser `Intl`,
CLDR, and operating systems themselves): matching the primary subtag against the shipped
catalogs maps `ar`/`ar-EG`/`ar_MA`/`ar-SA` all to `ar-SA`, `vi` and `vi-VN` all to
`vi-VN`, `pt`/`pt-PT`/`pt-BR` all to `pt-BR`, `ko` and `ko-KR` all to `ko-KR`,
`fr`/`fr-CA`/`fr-BE`/`fr-CH` all to `fr-FR`, `ru` and all Russian region tags to `ru-RU`,
and `en`/`en-GB` all to `en-US`.
A machine's reported tag is therefore almost never the catalog's own name, and primary
subtag matching converges them onto the same copy rather than each falling back to English.
`pt-BR` illustrates why this is needed: Portuguese has no single spelling, the catalog ships
only one variety, and a machine reporting `pt-PT` reads it too.

**Variant names in the language enumeration are named after the language itself, without a
region**: `Arabic`, `Vietnamese`, `Portuguese`, `Korean`, `French`, and `Russian` each
serve the whole language; region subtags only nominate, and names like `PortugueseBrazil`
would claim a regional specialization the catalog does not carry.
Names in the language dropdown use endonym rules — the name local speakers call the
language, likewise without a region suffix: `Português` rather than `Português (Brasil)`,
`العربية` rather than `العربية (السعودية)`, `한국어` rather than `한국어(대한민국)`,
`Français` rather than `Français (France)`, `Русский` rather than `Русский (Россия)`, and
the corresponding i18n keys are only `portuguese`, `arabic`, `korean`, `french`, `russian`.
`ChineseSimplified` is the only name that keeps a qualifier, because it really does hit a
script split: Simplified and Traditional under `zh` are two different writing systems.

`zh` is the one case that cannot be decided by the primary subtag alone: Simplified and
Traditional are different writing systems rather than regional variants, so each writing
system ships its own catalog (`zh-CN` Simplified, `zh-TW` Traditional) and is routed inside
the `zh` branch by script subtag directly, without entering the subtag loop below. `hant`
and `TW`/`HK`/`MO` are judged Traditional; `hans` and the remaining `zh` tags are judged
Simplified — both spellings must be covered because `TW`/`HK`/`MO` are the only available
clue when a platform reports only the region subtag.
`bongocat-config`'s `Language::from_system_locale` and `bongocat-i18n::locale_code` each
make the same determination: there is no dependency direction between the two crates, so
they cannot share one helper, and tests must keep their behavior aligned.

Language files live in `crates/bongocat-i18n/locales/`, one JSON file per language, using
`_version: 1` and a genuinely nested domain structure. `rust-i18n` resolves nested paths
into lookup keys at compile time; the JSON source files themselves must not use dot-
separated flat keys. Rust UI code refers directly to stable domain paths where the copy is
used, neither embedding translated text nor maintaining a central enum-to-key map.

Adding a language is a **data plus registration** change that does not alter any structural
decision of this ADR: write a JSON file with the same keys and placeholders as `en-US`, then
add one entry in `CATALOGS` in `build.rs`, in the `Language`/`SettingsLanguage` enums and
their `code`/`catalog_locale`/`from_system_locale`/`resolve`,
`settings_language_display_name`, and `EXPECTED_LOCALES` in `tools/validate-locales.py`.
Each language in the language dropdown is written in its own script (endonym), not in the
name used by the current window language.

## Constraints

- Translation keys use lower-case `snake_case` and are layered by domain:
  `navigation`, `settings`, `models`, `shortcuts`, `diagnostics`, `about`, `actions`,
  `status`, and `errors`; field names must express the specific context.
- Interpolation uses `rust-i18n`'s `%{name}` syntax; every language must keep the same set
  of placeholders.
- A missing language or key falls back to `en-US`; `system` is first resolved to a
  supported language at the configuration/platform layer.
- GPUI language switching triggers a redraw through the existing revisioned settings
  snapshot; localization lookups do not enter the overlay frame loop.
- New copy must first be added to JSON and then used by Rust through its key; adding new
  natural-language translation text in `.rs` files is forbidden.
- `bongocat-i18n` is the only catalog owner calling `rust_i18n::i18n!`. The UI uses its
  `text(locale, key)` facade and writes the key at the use site; a UI crate must not
  initialize the same catalog again or depend on a global locale.
- Tests/CI must check that the JSON is parseable, that language key sets are equal, that
  values are non-empty strings, and that placeholder sets match. The language list is
  enumerated in only one place, `LOCALES` in `crates/bongocat-i18n/src/tests/mod.rs`, and
  every comparison test iterates it, so adding a language cannot silently leave a
  comparison covering one language fewer.
- UI copy writing conventions are in `docs/localization-copy-conventions.md`. One rule
  currently in place: **write the ellipsis as a single `…` (U+2026, visually three dots)**;
  the Chinese typographic habit `……` (six dots) and the Latin ASCII `...` are forbidden —
  one key is shared by all languages, so the spelling must be language-independent. The
  rule is mechanically enforced by `tools/validate-locales.py`, not left to review.

## Trade-offs

`gpui-component` underneath `gpui-kit` also uses `rust-i18n`, so the dependency ecosystem
is consistent. `rust-i18n` and its transitive `rust-i18n-macro`/`rust-i18n-support` must
stay on the same patch series: the 4.2.4 macro expansion calls
`rust_i18n::replace_patterns_cow`, which exists only in the 4.2.4 runtime crate, and mixing
versions makes both `gpui-component` and `bongocat-i18n` fail to compile. JSON fits the
existing front-end resources, translation tools, and cross-language validation better than
YAML/TOML; this approach does not introduce Fluent's plural/select syntax. If the product
later needs complex ICU/Fluent messages, a separate ADR should be submitted rather than
mixing a second format into business code.
