# ADR-0066: The settings sidebar uses a task-oriented information architecture

Status: Accepted (2026-09-25)
Depends on: ADR-0002 (GPUI settings UI), ADR-0019 (GPUI Kit design system), ADR-0047 (model library boundary), ADR-0052 (shortcut gates), ADR-0054 (visual-first settings UI), ADR-0056 (SettingGroup variant)

2026-09-25 revision: About stays the last ordinary page in the settings menu, but fills in software
information, project/feedback links and the log directory entry according to current capabilities;
it does not reuse old Tauri fields or old config.

## Context

The eight-page split of 2026-09-20 solved "all settings squeezed into General" and coarse
first-level menu granularity, but the current first-level pages still mix several classification
bases: objects, input devices, system modules and user tasks:

- `General` actually holds only theme and language; its name is wider than its content;
- model-specific mirroring, motion sounds and random behavior live in `Interaction`, while model
  selection lives in `Models`;
- `Interaction`'s mouse settings and `Input`'s keyboard and gamepad settings describe the same kind
  of continuous control input;
- `Application` contains desktop icon, start at login, automatic updates and logging all at once;
  the page name cannot express its scope;
- `About` is product information and a support entry point and should not be implemented as a
  special window outside the settings tree; it is still carried by the same Settings page and
  component contract.

Using different classification axes for first-level page count, naming and settings ownership
increases the cost of moving back and forth between "Models", "Model window", "Interaction" and
"Shortcuts". Groups inside a page can already be second-level navigation, but the category boundaries
themselves still need to converge.

## Decision

The settings sidebar uses seven business categories plus one final ordinary entry, in a fixed order:

1. **Appearance & language**: theme, language; the page title already states the scope, so no
   synonymous "Appearance" group is repeated.
2. **Model library**: import, select, rename, cover, open folder and delete; shows only model cards,
   and does not share the body scroll area with other model settings.
3. **Model behavior**: horizontal mirror, motion sounds, random play content dropdown (off /
   expressions only / motions only / expressions and motions, ADR-0072) and interval.
4. **Model window**: window behavior, window appearance, window performance.
5. **Input & interaction**: mouse, keyboard, gamepad.
6. **Shortcuts**: window shortcuts, model behavior shortcuts.
7. **App & system**: startup & desktop, updates, logging; inside "Startup & desktop", start at login
   appears first, followed by status icon and taskbar icon.
8. **About**: the last ordinary page in the settings menu; product information, copy software
   information, project home page, issue feedback, open log directory and manual update check are all
   rendered with standard `SettingItem` controls. About uses its own Info icon and is always the last
   item in the page list. Copied content contains only compile-time product/platform identity, with
   no paths, model names or user files.

"Model library", "Model behavior" and "Model window" remain three separate first-level entries: the
first manages model objects, the second manages global model presentation, and the third manages the
independent overlay window. Model behavior shortcuts still belong to "Shortcuts", because that page
owns discrete command bindings, conflict rules and ADR-0052's two gates; they are not duplicated just
because model behavior now has its own page.

The boundary from ADR-0047, "the model management page only does selection and metadata editing",
is narrowed to "the model library page only does selection and metadata editing". Model cards still
do not carry behavior previews, motion/expression catalogs or shortcut editing; those capabilities
continue to be owned by Model behavior, Shortcuts and runtime commands respectively.

"App & system > Updates" only stores the automatic check preference and interval; the one-shot
"Check for updates" action in About remains. About's software information, project/feedback links and
log directory are one-shot support actions for current capabilities, adding no persisted config and
not bringing old Tauri fields back into the new schema. The "Updates" and "Logging" group settings
retain only a title and controls, with no repeated description. This continues to separate
persistable preferences from immediate actions and lets the page title, setting titles and controls
themselves carry the visible semantics.

## Search

GPUI Kit search matches only setting titles, descriptions and explicit keywords, not page or group
titles. Each group of settings therefore carries search keywords for the current page name and group
name, ensuring the visible hierarchy itself is searchable. Names from before the reclassification
(General, Interaction, Input, Application, model management, etc.) remain search-only, never-shown
aliases.

The model library is a custom element, so besides page keywords it also indexes the current model's
display name; searching a model name can therefore open the model library page. A non-empty search
does not recreate settings, bypass typed commands or expose internal paths.

## Explicitly not doing

- Not adding a "Common settings" or "Advanced settings" page, and not duplicating switches from
  other pages.
- Not creating third-level navigation, in-page Tabs or a new navigation framework.
- Not duplicating model behavior shortcuts onto the model library page, and not moving mouse
  click-through out of the model window behavior page.
- Not silently moving theme, language or logging into other categories.
- Not changing config/schema, runtime commands, default values or persisted setting behavior; About's
  new support actions only call existing platform capabilities or the settings service, without
  creating new config fields.
- Not forking GPUI Kit and not using private renderer/component interfaces. About is rendered in
  order as the last item in the same scrollable menu by upstream `Settings`; the current public API
  provides no independent sidebar footer, so navigation is not duplicated just to pin it.

## Consequences

- First-level business categories converge from eight mixed domains across eight pages to seven user
  task domains, with About staying last.
- The model library takes one page on its own, model behavior takes another on its own; the model
  window remains the third separate entry.
- Keyboard, mouse, gamepad and model response are gathered into Input & interaction.
- System icon and start at login are merged into "Startup & desktop", with start at login before
  status/taskbar icon; automatic updates and logging each become directly searchable groups.
- Appearance and About drop action-group titles that repeat the page title; About keeps only product
  information and support actions, and no longer shows legal and privacy body text on the settings
  page.
- About's action rows use standard settings items and buttons; the settings service owns the path
  for opening the log directory, and the UI does not put storage paths into the revisioned snapshot.
  Row descriptions appear only when the title and button cannot explain it: the project home page row
  shows only a link, and the log directory row has no description.
- Model library is still a self-drawn card grid with `GroupBoxVariant::Normal`; Model behavior uses
  the window's default Outline. ADR-0056 applies only to the former.
- Page names, icons, order and old-name search aliases are owned uniformly by `bongocat-ui`'s
  navigation contract; each group's title is still defined where the corresponding page assembles
  its typed `SettingGroup`, and is consumed by the same page's search keywords and smoke
  verification, avoiding duplicated settings.

## Verification

- The navigation contract pins the order, icons and localized titles of the eight pages, and asserts
  titles are non-empty and mutually unique.
- The About contract pins the localized composition of product information, copy software
  information, project/feedback, logging and manual update rows; copied text contains no paths,
  model names or user files, and the settings-service log directory command covers success/failure
  paths.
- The search contract asserts page names, group names and old page names all enter keywords.
- The locale validator and `bongocat-i18n`'s two-way key gate keep the bilingual catalogs and source
  references consistent.
- Targeted `bongocat-ui` tests cover app/system copy and scope; release settings smoke covers the
  real window composition; final visual checks at 800×600, 125/150/200% and Retina on both platforms
  still run per the Phase 5/8 gate.
