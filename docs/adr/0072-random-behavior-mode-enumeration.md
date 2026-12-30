# ADR-0072: Random Behavior Becomes a Mode Enumeration

Status: Accepted (2026-09-27)

## Context

ADR-0065 defined two fields for random idle playback on a model:
`model.random_behavior.enabled` as the gate and
`model.random_behavior.interval_seconds` as the interval, with the candidate set always the
combined list of motions and expressions the model declares. That only answered "whether to
randomize" and "how often", not "what to randomize".

User feedback showed that this combination could not serve two real needs: wanting only a
new expression (keeping the model's posture response to keys entirely user-controlled), or
wanting only movement (without changing the expression). The old implementation hard-coded
"motion or expression" behind one boolean gate, so users had to take both or neither.

## Decision

- `model.random_behavior.enabled` is replaced by `model.random_behavior.mode`. The mode is
  a single enumeration: `off` (default), `expressions`, `motions`,
  `motions_and_expressions`, persisted in `snake_case`. Off is one of its values rather than
  a separate boolean field.
- Off is a value of the enumeration rather than a retained boolean gate because "switch +
  mode dropdown" forces the user to answer two questions to understand one settings row,
  and it allows the "enabled but nothing playable" state nobody asked for. A single
  enumeration gives each configuration exactly one answer — the answer shown by that
  dropdown row on the settings page.
- The default is `off`: a fresh configuration was never asked to move on its own, and this
  is also the behavior the v1 documentation originally described, so this decision does not
  change the actual effect of any existing configuration.
- The mode narrows the candidate set before sampling rather than sampling first and
  discarding later. This guarantees the chosen item belongs to a category the user allows,
  and `motions_and_expressions` is one equal-weight pool rather than 50% per category.
- When the model declares no behavior of the selected category, the operation remains a
  no-op and does not fall back to the other category. The mode is the user's decision about
  "what to play", not a priority order between two available sets.
- The interval must still be valid when the mode is `off` (`1..=3600`, default `30`), so a
  configuration that stores an out-of-range value while switched off is rejected rather
  than only found when the user turns it on.
- The runtime and the settings protocol each own their own mode enumeration; as with log
  level, `bongocat-app`'s `config_projection` handles the conversions at the four
  boundaries. The runtime enumeration sits next to the `ModelBehaviorSnapshot` it filters,
  and the protocol enumeration is the complete catalog the window needs to render the
  dropdown.
- The settings page uses the unified gate rule (ADR-0053): the mode dropdown itself is
  disabled only by structural blocking, and the two dropdowns are greyed out with their
  selected values kept while the switch is off — here the mode dropdown plays the role of
  the gate control, so it follows `disables_switch()` semantics (never disabled by its own
  value), while the interval row follows `disables_controls()`. Otherwise, once the user
  turns it off, it could never be turned back on.
- Interval and mode remain one persisted object and one typed command. Two separate
  commands would let a fast click sequence of "change mode, then change interval" overwrite
  the first result with the second command's stale snapshot, silently undoing the user's
  first choice; therefore both controls start from the still in-flight value, and the
  debouncer coalesces the remaining changes into one subsequent commit.
- This field enters the current v1 directly, with no migration, old-field detection, or
  fallback. Per the repository's established policy, an old document still carrying
  `enabled` is treated as corrupt and goes through "latest valid backup → default
  configuration".

## Verification

- `bongocat-config` covers that all four values round-trip through the document, that the
  persisted spelling equals the documented `snake_case` name, that values outside the
  catalog are rejected rather than ignored, and that the interval is validated under `off`
  as well; the JSON Schema and all shared fixtures stay in sync.
- `bongocat-runtime` covers that `off` never selects a behavior across 24 seeds, that each
  single-category mode never crosses categories across 24 seeds, that the combined mode can
  actually select both categories, that a model declaring only one category leaves the
  other mode a no-op, and that turning the mode off and a model commit both clear the
  pending trigger deadline.
- `bongocat-app` covers that the mode persists through the full config → runtime →
  settings chain and is restored after restart, and that an out-of-range interval keeps both
  configuration and runtime unchanged.
- `bongocat-ui` covers that all four options are non-empty, unique, and reversible in every
  language, that the mode and pending interval combine into one patch, that `off` keeps the
  user's selected interval, that changing the interval while off does not reach the
  service, and that consecutive on/off choices line up as one typed command chain; the
  settings smoke test asserts the new bilingual keys are non-empty.
- Mutation verification: swapping the two categories in `admits`, letting `off` into the
  candidate filter, inverting the read of `is_active`, or removing the `off` guard from the
  interval mutator each makes the above tests fail.
- Not run: visual confirmation on real Windows 10 1903+ and macOS 12+ hardware of the
  dropdown layout at 125/150/200% and Retina, long random-sequence soak, and the dual-
  platform GPUI rendering gate. These remain completion gates of ADR-0065 and ADR-0066;
  this ADR's automated evidence does not replace them.

## Consequences

Users can choose among "expressions", "motions", and "both", or turn the feature off
entirely, with the default behavior unchanged from before. The configuration loses one
boolean field and gains one enumeration field; both are direct v1 changes. With `enabled`
gone, `RandomBehaviorSettings` holds only the mode and the interval, and the runtime no
longer needs two concepts — "gate" and "mode" — to describe the same thing.
