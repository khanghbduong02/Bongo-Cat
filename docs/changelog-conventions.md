# Changelog Writing Conventions

> **Document type: normative convention.** This document defines the entry granularity,
> section headings, version headings and release commit format for `CHANGELOG.md` and
> `CHANGELOG.vi-VN.md`. When to edit an entry and how to decide follow `AGENTS.md` §9.5;
> the target architecture still follows `docs/technical-design.md` and `docs/adr/`.
>
> UI copy conventions are documented separately in `docs/localization-copy-conventions.md`;
> §1.2 of that document explicitly excludes `CHANGELOG` from its scope, so the two sets of
> rules do not overlap.

Scope: both application changelogs and both plugin changelogs. The fixed vocabulary in §1
only governs change section headings **inside a version entry**; version headings
(`## <version> - <date>`) are covered in §2.

## 0. An entry is a PR delivery summary, not a development log

**A PR contributes at most one entry per language.** Write only the main change finally
delivered to users, choose the single most fitting section, and do not add items per
commit, per sub-feature or per fix made during development. Card style adjustments,
interaction fixes, naming changes and test additions for a feature that is still
unreleased in the same PR are not written separately; rewrite the original entry only when
the core delivery changes, the summary becomes inaccurate, or a necessary upgrade notice
is missing. Purely internal or documentation PRs may skip the changelog. The complete
decision process, review scope and pre-commit/pre-push checks are in `AGENTS.md` §9.5.

For example, a plugin-system PR needs only one entry: "Added the plugin system and Plugin
Center, with plugin management and model-window extension, and shipped the Pomodoro and
Key Sounds plugins."; do not also write separate "Interface" or "Bug Fixes" entries for
button fixes, card layout or plugin renames within that PR. Keep related details in the
PR body, ADR or task report; do not rewrite released history or merge entries from other
PRs.

The automated checks in §1.5 cover format and bilingual consistency; they do not judge PR
ownership or whether development details are worth publishing. That must be reviewed by
the process above, and a green format check is not proof of content compliance.

## 1. Section headings may only come from the fixed vocabulary

**Rule: a section heading consists of one emoji plus one fixed label, and the English side
and the Vietnamese side may each only take labels from the vocabulary.**

The plugin changelog has one more level than the application changelog: plugin names are
plugin names, while change categories still use the same "emoji + label" vocabulary, for
example `#### ✨ Features` / `#### ✨ Tính năng`. Plugins therefore reuse every existing
application category directly; do not invent plugin-specific headings or translations.

At release time `just release-notes` **joins the same entry from the two changelogs into
one document** (the GitHub release body and the in-app update window read the same file),
so a reader sees English and Vietnamese next to each other in one text. If section
headings are made up on the spot, one language can have a section the other does not, or
the same section can have two names, and the reader cannot tell whether a translation is
missing or the sections are genuinely different.

Therefore **the vocabulary is indexed by emoji**: the emoji identifies the section, and
the two labels are its fixed spellings.

| Emoji | English | Tiếng Việt |
| --- | --- | --- |
| ⚠️ | Upgrade Notice | Thông báo nâng cấp |
| ✨ | Features | Tính năng |
| 🐛 | Bug Fixes | Sửa lỗi |
| ⚡️ | Performance | Hiệu năng |
| 🔐 | Security | Bảo mật |
| ⬆️ | Dependencies | Phụ thuộc |
| 🗑️ | Removals | Loại bỏ |
| 🎨 | Interface | Giao diện |
| 🌍 | Localization | Bản địa hóa |
| ⚙️ | Configuration | Cấu hình |
| 🧪 | Testing | Kiểm thử |
| ♻️ | Refactoring | Tái cấu trúc |
| 🔧 | Maintenance | Bảo trì |
| 📝 | Documentation | Tài liệu |
| ⏪ | Reverts | Hoàn tác |
| 💻 | Support Changes | Thay đổi hỗ trợ |

Omit a section entirely when it is not needed. Do not keep empty headings, and do not add
empty sections just to complete the vocabulary.

### 1.1 The emoji variation selector is not required

`⚠️` (U+26A0 U+FE0F) and `⚠` (U+26A0) are both produced by different editors. U+FE0F only
decides how the glyph is drawn, not which section it names. The check strips U+FE0F before
comparing, so both spellings are correct; **do not** batch-rewrite emoji on one side just
to "standardise" them.

## 1.2 Adding a section

When a section is needed that the vocabulary does not have, **add one row to the
vocabulary**, give both the English and Vietnamese labels, then use it in both changelogs.
Do not add it on one side only and rely on manual translation — that is exactly the
situation this convention removes.

### 1.3 Download links and sponsors do not go in the changelog

Release notes are more than the changelog entry. `bongocat-packaging` **generates** a
`## Changelog` / `## Lịch sử thay đổi` heading for each language block, and generates a
download-links section and a sponsors section at the end of the block (see §1.4), then
joins them with the entries from the two changelogs into one file.
**Do not write these contents into `CHANGELOG.md` or `CHANGELOG.vi-VN.md`**:

- Every fact in them is generated from values the packaging tool already holds — asset
  names come from `ReleaseTarget::download_asset`, download URLs come from
  `release_asset_url`, and the version comes from the same `CARGO_PKG_VERSION`; writing
  them by hand adds another place that must be checked manually on every release.
- They are the same for every version, so putting them in the changelog means editing two
  files on every release to repeat unchanging text.
- The vocabulary governs `###` sections **inside a changelog entry**. The generated block
  uses `##`, so it **does not need** a row in the vocabulary; adding one would make the
  gate check copy that no human writes.

To change the wording, replace a sponsor or add a sponsor, edit `APPENDIX_ENGLISH`,
`APPENDIX_VIETNAMESE` and `RELEASE_SPONSORS` in `crates/bongocat-packaging/src/main.rs`;
the two changelogs stay unchanged.

### 1.4 Shape of the generated block

The file produced by `--extract-release-notes` is "`## Changelog` → entry → generated block
→ `---` → `## Lịch sử thay đổi` → entry → generated block". Inside each language block,
the changelog entry comes first and the generated block second: the entry usually opens
with "⚠️ Thông báo nâng cấp", and a version such as 2.0.0 requires uninstalling the old
version before installing the new one, so the reader should reach that sentence before the
download links.

The entry itself writes only `###` sections, while every section in the generated block is
`##`. So **the tool must add a `## Changelog` / `## Lịch sử thay đổi` heading before the
entry**: without it the entry sits at the top of the document and its `###` headings look
like they belong to the previous block, and the reader cannot tell which half is written
by a human and which half was generated at release time. This `##` heading must also
**not** be written into the changelog file — the gate rejects that copy.

The generated block uses only Markdown the in-app update window can render safely:
ordinary links and list items, with no images and no inline HTML
(`crates/bongocat-ui/src/update_markdown` refuses to interpret both). Link targets are
always `https`, because the window renders only `https` as a clickable control and
downgrades every other scheme to plain text.

### 1.5 How it is enforced

`ChangelogSectionVocabularyTests` in `tools/tests/test_release_changelog_contract.py`
asserts item by item:

- every `###` heading's emoji on both sides is in the vocabulary, and its label matches
  the vocabulary verbatim;
- the emoji sequences on both sides are **identical and in the same order** (a missing
  translation on one side fails);
- the vocabulary itself has no duplicates.

`ReleaseNotesContractTests` additionally asserts that neither changelog contains the
generated block headings from §1.3 — pasting them into a changelog fails, because the
release would publish those lines twice.

```sh
python3 -m unittest tools.tests.test_release_changelog_contract
```

So this rule **does not depend on reviewer memory**: a wrong heading, a missing
translation or a section invented outside the vocabulary turns the gate red.
`python3 -m unittest discover -s tools/tests` runs it as part of the suite.

## 2. Version headings

A version heading is `## <version> - <date>`. `just release-notes` looks up the matching
entry in the changelog by `[workspace.package].version` (the value printed by
`just version`), and fails the release if it cannot find it. So on release, change
`## Unreleased` to `## <version> - <date>`. See
`docs/adr/0033-build-packaging-and-release-toolchain.md` for details.

## 3. Release commits: the title is fixed as `chore: release v<version>`

**Rule: the commit that is tagged must have the verbatim title
`chore: release v<version>`, where `${version}` is the tag without its leading `v`.**

```
chore: release v2.0.0
```

Reasons:

- **History reads the same as the release page.** `git log` shows which commit is a
  release point at a glance, without having to know the version first and then find the
  tag.
- **Version bumps are searchable.** `git log --grep='^chore: release'` lists every
  release point.
- **It separates "release" from "change code".** A release commit contains only
  version-related changes (the version number and changelog headings), while feature
  changes stay in their own `feat`/`fix` commits. The Conventional Commits `chore` type
  is exactly for this.

### 3.1 How it is enforced

The "Check the tag against the single product version source" step in
`.github/workflows/app-release.yml` asserts this **before the build**, so a wrong title
fails in seconds instead of after three platforms run for twenty minutes for nothing:

```text
::error::the commit tagged v2.0.0 is titled 'fix: a feature'; a release commit must be titled 'chore: release v2.0.0'
```

This assertion uses the same guard as the existing tag/version consistency assertion in
the same step: it applies only when `GITHUB_REF_TYPE == 'tag'`, so a manual
`workflow_dispatch` run is not affected.

### 3.2 Order of actions for a release

```sh
# 1. The version has one source; edit it: [workspace.package].version
# 2. Change `## Unreleased` in both changelogs to `## 2.0.0 - <date>`
# 3. Commit with the verbatim title `chore: release v2.0.0`
git commit -m "chore: release v2.0.0"
# 4. Tag and push; the pipeline triggers on the tag
git tag -a v2.0.0 -m "Release 2.0.0"
git push origin master && git push origin v2.0.0
```

After step 2, verify locally once so a missing release note is not discovered only after
the build has finished:

```sh
just release-notes release-notes.md
```

### 3.3 Plugin release commits

Plugins use the same release commit rule, but their tag namespace is
`plugins-v<version>`, and the title must be verbatim:

```text
chore: release plugins-v1.0.0
```

The release commit only updates the plugin version in `plugins/*/Cargo.toml` and
`plugins/*/plugin.json`, and the dates of the matching entries in `plugins/CHANGELOG.md`
and `plugins/CHANGELOG.vi-VN.md`; feature fixes must be committed separately first. Then
tag `plugins-v<version>` as an annotated tag on `master` and push; the pipeline verifies
the tag, versions, bilingual changelogs and commit title, then builds all three platforms
and publishes them as a non-Latest Release.

### 3.4 GitHub Release titles

**Rule: the Release title is "product name + bare version number", with no `v` prefix
from the tag.**

- Application: `BongoCat <version>`, for example `BongoCat 2.4.0`.
- Plugins: `BongoCat Plugins <version>`, for example `BongoCat Plugins 1.0.0`.

The version is the bare value printed by `just version`; `v` is only the tag namespace
and does not enter the user-facing title. Field source and presentation duties: the
artifact's `CFBundleShortVersionString`, the update manifest, the in-app About page and
the changelog version heading are all bare `x.y.z`, and the Release title matches them;
tag identity is shown separately by the Release page and the `gh release list` tag column
and does not need to be written into the title.

Titles are generated by the pipeline, not written by hand: the application's publish job
in `.github/workflows/app-release.yml` uses
`--title "BongoCat ${GITHUB_REF_NAME#v}"`, and plugins in
`.github/workflows/plugin-release.yml` use
`--title "BongoCat Plugins ${RELEASE_TAG#plugins-v}"`. When backfilling or correcting a
historical Release title, use the same "product name + bare version number" rule and do
not change the tag or the release commit title.

