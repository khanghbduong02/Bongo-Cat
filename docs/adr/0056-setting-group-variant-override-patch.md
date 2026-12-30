# ADR-0056: SettingGroup variant and a pinned upstream GPUI Kit revision

Status: Accepted (2026-09-23; revised 2026-09-24, 2026-09-25, 2026-09-28, 2026-10-06, 2026-10-12)

## Context

The Model library page content is a self-drawn card grid. The settings window's group container uses the official `Settings::with_group_variant(GroupBoxVariant::Outline)`, so that page gets an extra card container on the outside: border, padding and corner radius wrap around the self-drawn grid. `SettingGroup::variant(GroupBoxVariant::Normal)` can remove that container layer without changing other pages.

The `gpui-kit 0.6.6` documentation already promised that the group variant could be overridden individually, but the implementation had no matching API. The maintainer filed issue #3202 and PR #3203 with `longbridge/gpui-kit`; the PR merged on 2026-09-23 with merge commit `500852f449c05dc01920ec82f3ae2656a61d0387`. The same upstream revision also contains `Popover::arrow(bool)`, which the project's `PopConfirm` can forward. The corresponding capability had not yet been published to crates.io.

Revision (2026-09-25): ADR-0066 splits the model object into two independent pages, Model library and Model behavior. `SettingGroup::variant(GroupBoxVariant::Normal)` is used only on the former — it hosts the self-drawn card grid; the latter is an independent page and uses the window's default Outline. This variant boundary does not expand because model behavior became its own page.

Revision (2026-09-28): the above capability has been published to crates.io as `gpui-kit v0.7.0`, so the temporary git source condition declared in this ADR is lifted.

## Decision

- The root workspace depends directly on an exact crates.io pin of `gpui-kit`. Since 2026-09-28 that pin is `=0.7.0`; on 2026-10-06 it moved to `=0.7.1` with the v0.7.1 patch release, and on 2026-10-12 to `=0.7.3`. `[patch.crates-io]`, the maintainer fork dependency and the `longbridge/gpui-kit` git source have all been removed; switching to an unpinned `main` branch is still forbidden.
- In the lockfile, `gpui-kit`, `gpui-component`, `gpui-base`, `gpui-component-macros` and `gpui-kit-assets` all resolve from the same registry version; GPUI itself still comes from the crates.io `gpui-pre` synchronized package (`=0.7.3` requires `0.3.9`), and no second set of GPUI types is introduced.
- The Model library page continues to call `SettingGroup::variant(GroupBoxVariant::Normal)`; the independent Model behavior page does not override the variant, and the call site and test harness do not change because of the dependency source or the page split.
- `PopConfirm` gains forwarding for `arrow(bool)`; the model delete confirmation displays above the button and enables an anchor-aligned arrow. Upstream also changed `Root` to mount the dialog, sheet and notification layers automatically, so business root views remove the old `Root::render_*_layer` calls.
- Since 2026-09-28 `deny.toml` allows only `https://github.com/ayangweb/gilrs`; other git sources are still rejected.

## Consequences

- The dependency source eventually moved from the maintainer fork patch to a pinned upstream commit, and then to an exact upstream crates.io pin; neither fork branch is maintained or trusted anymore.
- The `Root` layer API migration only removes duplicate mounts; windows still use `gpui_kit::component::Root`, and GPUI Kit remains the owner of dialog, sheet and notification layers.
- `PopConfirm::arrow` is off by default so callers opt in explicitly; the current model delete confirmation displays upward with `BottomRight` and explicitly enables the arrow. Component geometry tests pin that the arrow reserves extra spacing for the trigger and surface.
