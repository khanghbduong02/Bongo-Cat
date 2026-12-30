# ADR-0074: Split the verification pipeline by cache scope and build artifacts

Status: Accepted (2026-09-28)

> Later revision (2026-10-27): ADR-0100 retired `spikes/` and the `contract-spikes`, `model-package-platforms`, `macos-spikes`, `windows-input-spike` and `windows-gpui-spikes` jobs; the spike trade-offs in items 6 and 7 of this document are historical records only.

> Later revision (2026-10-27): PR verification no longer runs `packaging-smoke`. End-to-end verification of the bundle, DMG, LaunchServices and installer happens on the real release build in `app-release.yml`, triggered by a tag or manually; PRs keep the static packaging-entry contract tests. The release workflow reruns `just build`, so what the PR removes is a duplicate build that would never enter a release artifact.

## Context

`.github/workflows/verify.yml` previously had a single `Test workspace (${{ matrix.os }})` job carrying all verification for both platforms: static gates, release build, all smoke tests, macOS packaging. In the measurements (PR #1055, Windows 53.6 minutes, macOS 44.9 minutes) there were two purely structural wastes:

1. **Every new PR compiles from scratch.** The pipeline triggers only on `pull_request`. GitHub cache scopes are split by ref: a PR can read only caches created by the base branch, while the caches it writes land in `refs/pull/<n>/merge`, which no later run can read. The repository's cache list confirms all 20 records sat under `refs/pull/*/merge`, none on `master`. So the first run of every new branch hit `Cache not found`, and clippy / test / release check / release build all ran cold.
2. **The same release dependency graph was compiled twice.** The storage-injection smoke built separately with `--target-dir target/storage-test-injection`, while `storage-test-injection` is a leaf feature of `bongocat-app` that activates no dependency features. The second target directory therefore shared nothing with the earlier release build: measured on Windows it compiled 538 extra crates in 14.2 minutes, and on macOS 575 extra crates in 8.4 minutes.

Neither item is a gate cost: the set of gates `just check` requires has not changed; what is reduced is duplicate compilation and serial waiting.

## Decision

### 1. Run only on `pull_request`; keep neither master push nor manual trigger

This item was **added first, measured as ineffective, then removed**; the process itself is part of the conclusion.

The original reason for adding `push: master` was not verifying master (a PR must pass before merge, so that is redundant for verification) but caching: GitHub cache is scoped by ref, a PR can read only entries from the base branch (`refs/heads/master`) and itself (`refs/pull/<n>/merge`), and once merged that PR's entries stay in a scope nobody reads afterwards. Reuse inside the same PR did work — over the three consecutive runs of `docs/refresh-readme-status-bar`, run 1 hit `Cache not found` and `macos-spikes` took 16.9 minutes, while run 3 hit `Cache restored from key` and took 2.9 minutes — but reuse **across PRs did not work**, and what developers wait on is the first run of every new PR.

**But it did not deliver.** After adding the master trigger, the measurements were:

| Run | `Test workspace (windows)` | Reason |
| --- | --- | --- |
| Second run of a PR (cache in the same PR scope) | 6.4 minutes | Warm |
| master push | 19.0 minutes | master scope lacked that entry |
| First run of the next new PR | 19.0 minutes | Cold |

The repository cache budget is 10 GB, actual usage was **10.69 GB (26 entries)**, already over. GitHub evicts entries by LRU when writing new ones, and exactly the two largest were pushed out — `Windows-workspace` at 1.88 GB and `macOS-workspace` at 1.72 GB — which **did not exist in the master scope at all**. And every open PR stores a whole copy of master's set in its own scope, costing ≈ `(1 + number of PRs) × one set`, so opening two PRs at once necessarily exceeds the budget again. The `product-smoke` log for PR #1061 literally says `Cache not found`, even though the `Windows-product` entry existed in the master scope: the two runs were concurrent and master had not finished writing it.

In other words, the master trigger **never actually delivered warm caches**; it only added a puzzling extra round of verification after every merge. The maintainer decided to remove it and accept about 20 minutes of cold runs for PRs. `workflow_dispatch` was removed along with it.

Kept: `concurrency` + `cancel-in-progress`, so runs superseded by later pushes on the same PR do not burn minutes.

`tools/tests/test_verify_documentation_filter.py` asserts the parsed trigger events are **exactly `pull_request`** — it reads the YAML parse result, not the file text, so a comment recording this history can still mention `push`. Re-adding it in the future must be a deliberate decision.

### 2. Split `Test workspace` into three jobs, by artifact rather than by platform

| Job | Platform | Content |
| --- | --- | --- |
| `workspace` | Windows + macOS | fmt, clippy, `cargo test --workspace`, `cargo check --workspace --release`, production feature check, provenance |
| `product-smoke` | Windows + macOS | `bongocat-app` release build and product/storage smoke on default features |
| `windows-platform-smoke` | Windows | startup item, missing-release recovery, D3D11 model switching |

The split is by **whether artifacts are shared**, not by step count: `just build` builds for an explicit target triple and shares no artifact with `product-smoke`; storage smoke must run after the default-feature build, so it stays in the same job. `packaging-smoke` was later moved out of PRs entirely: its real release build duplicated the release workflow, while the static packaging contract it kept is still run by `fixtures`.

### 3. The storage-injection build shares the target directory with the default build

`storage-test-injection` affects only `bongocat-app` itself, so building in the same target directory only relinks that crate (measured locally: 8 workspace crates, zero third-party dependencies); after building, the binary is copied to `target/storage-smoke/` and storage smoke keeps running its own copy of the artifact. Every step in `product-smoke` that reads the default-feature binary (single-instance, product icon, system menu) therefore comes before the storage build.

### 4. Cache keys are per job, with as little path overlap as possible

The repository cache budget is 10 GB, while a merged single `target/` is already 3.2 GB; storing the same `target/` under two keys would immediately blow the budget and trigger LRU eviction. So each job stores only the profiles it produces:

| Job | Cache paths | Action |
| --- | --- | --- |
| `toolchain` | `target/toolchain-stable/`, `target/toolchain-minimum/` | read/write |
| `workspace` | `target/debug/`, `target/release/` (only metadata from `cargo check`) | read/write |
| `product-smoke` | `target/release/` (including codegen) | read/write |
| `windows-platform-smoke` | `target/release/` | **read-only** (`actions/cache/restore`) |

The `workspace` `target/release/` holds only metadata from two `cargo check --release` runs, a few hundred MB, and none of the code the smoke jobs link; it is kept so release check does not recompile 189 crates every time.

`windows-platform-smoke` adds only two test harnesses and one overlay binary, which are a subset of `product-smoke`'s cache contents, so it reads without writing — otherwise the same release tree would be stored again in the repository budget. Removing the second target directory also brings the Windows cache entry down from 3.2 GB to around 1.9 GB (estimated from directory composition, not measured in CI).

Each job's `~/.cargo/registry` cache still duplicates (about 0.3–0.6 GB × number of entries). Converging on one shared registry key is a clear optimization item, but it is left unchanged until the entry count and budget are stable, to avoid introducing a second variable at once.

### 5. The toolchain job's stable canary becomes a real check

`rust-toolchain.toml` pins the toolchain at 1.97.1, so a bare `cargo check` in the job always resolved to the pinned version — "Build workspace with current stable" and the following minimum check ran the same compiler, and the second was a no-op (measured: 0 seconds). The stable check now explicitly uses `cargo +stable` and is kept in `target/toolchain-stable` separately, so this gate that had silently stopped working actually works. It is off the critical path, so the extra cold workspace compile does not enter any PR's wait time. The minimum half was later removed per item 7, so this job now does only the stable canary.

### 6. `spikes/model-package` no longer runs again on Linux

`model-package-platforms` already runs its fmt, clippy, test and release check on both release platforms; the Linux copy is a strict subset and was removed from the `contract-spikes` matrix.

### 7. Three steps with only duplicate cost and no coverage were removed

After examining the measured step times of PR #1059 and PR #1055 one by one, three things were removed:

1. **The minimum half of the toolchain job.** `rust-toolchain.toml` pins the toolchain, so this half ran the same compiler as the stable canary; meanwhile the `workspace` job already compiled the whole workspace with clippy `--all-targets`, test and release check on both platforms. Strict subset; removed.
2. **`cargo check --release` in the four spike jobs.** Their smoke tests run the **debug** executable built by their own `cargo build`; nothing ever executed a release-profile artifact: 4.95 minutes for the macOS job and about 3 minutes each for the two Windows GPUI jobs. The product's own release profile is covered by `workspace`'s `cargo check --workspace --release` and product smoke's real release build. The release check for `spikes/model-package` is kept: it has no smoke, so that check is its only release signal. The two `--release` stress runs of `spikes/input-windows` are also kept; they are the evidence for issue #47.
3. **The second `just build` in the packaging job.** First the duplicate Development bundle build was merged into the Production bundle; later the whole PR packaging job was moved out. The two bundles differ only in the compiled-in `BUILD_ENVIRONMENT` constant and the `environment` field of the provenance inside the bundle; the environment-to-feature mapping is already statically asserted by `tools/tests/test_packaging_contract.py`. The release workflow still builds and verifies the bundle, DMG and installer for real tags.

Removing 1 and 2 is off the critical path and only saves minutes; removing 3 first shortened the packaging job and then removed the whole PR packaging flow, dropping one duplicate full build.

### 8. The failure-evidence contract changes from a fixed number to per-job derivation

`tools/tests/test_failure_evidence_workflow.py` used to assert that `verify.yml` had exactly 10 `Collect redacted failure evidence` steps. After the split that number would go stale immediately, and a stale number cannot tell "a job lost its evidence step" from "a job never had one". The test now parses the `jobs:` block and asserts every job holds its own pair of evidence steps.

### 9. Documentation-only changes skip compile jobs, but only `fixtures` always runs

The compiler takes about 93% of the pipeline time, while changes to README, ADRs or issue templates touch not one line of code. A new `filter-paths` job decides whether "this change touched **only** documentation"; when `true`, all other jobs are skipped, bringing the critical path from about 9 minutes to 16 seconds.

Three constraints keep it from silently failing open:

1. **One-way decision.** The filter can skip only when it can *prove* the change is unrelated to code: unrecognized paths, an unreadable diff, or an empty change set all judge `false` (run everything). The reverse style, "run only when a job's inputs changed", is **open-ended** — a future top-level directory matching no input table would skip all jobs, and an unverified change would merge with an all-green run. This direction is the easiest step to get wrong in this decision.
2. **Gates at job level, not workflow level.** Skipped jobs report as *skipped*, which satisfies required checks without blocking; a workflow-level `paths:` that matches nothing **does not run the workflow at all**, the required check never reports, and the PR waits forever. `workflow_dispatch` is the manual full-run entry for "I suspect it skipped too much".
3. **`fixtures` always runs.** The contract tests it executes read `verify.yml`, `app-release.yml`, both changelogs, `justfile`, `macos/Info.plist`, `deny.toml` and `docs/product-runtime.md` — so "changed docs" does not mean "no verification needed". `.github/workflows/` is therefore not in the documentation allowlist either: changing the pipeline must be verified by that pipeline itself.

`tools/changed-paths.py` makes the decision, and `tools/tests/` guards it with two contract tests: one covers the classification itself (including "empty change set is not documentation" as the failure direction), the other asserts **every job in `verify.yml` must either be in the always-run allowlist or carry an explicit `if:`** — so adding a job cannot turn off the gate by "forgetting to decide whether it can be skipped".

## Alternatives

- **Delete steps without changing structure**: removing `cargo check --workspace --release` or a smoke test would save time immediately, but that weakens the gate. Nothing in the accepted residual-risk list authorizes that.
- **Keep the macOS packaging smoke in the original job**: saves one job, but puts the 13-minute `just build` serially after two chains, and macOS is still in the 40-minute range.
- **A third-party cache action such as `Swatinem/rust-cache`**: underneath it is the same GitHub cache backend, with the same 10 GB budget and the same ref-scope limits; it cannot fix the root cause.
- **Put storage smoke and default smoke in two jobs**: they could run in parallel, but both jobs would hold their own release tree, doubling cache usage; keeping them in one job sharing the target directory saves both time and space.

## Impact

- PR wall-clock time goes from "cold compile + fully serial" to "cold compile + parallel", about 50 minutes down to about 20 minutes. **The first run of every new PR is cold**; caching only helps later pushes within the same PR.
- The split jobs each `checkout` and restore their caches separately, so runner minutes rise; in exchange you get wall-clock time and faster feedback per PR.
- Documentation-only changes run only `fixtures`, about 16 seconds (see decision item 9).
- Every retained job holds its own failure-evidence upload; `retention-days: 7` and the redaction tool are unchanged.
- This ADR changes only how CI executes. `just check`, `just build` and local development flow are unchanged.

## Accepted residual risks

1. **Cold PR runs are the norm, critical path about 20 minutes**. A master push trigger was tried for cache warming and measured as not delivering (decision item 1); the maintainer accepts this time. Further pushes within the same PR hit that PR's own scope; `Test workspace (windows)` measured 19.0 minutes down to 6.4 minutes.
2. **The 10 GB cache budget is already exceeded** (measured 10.69 GB / 26 entries), entries are LRU-evicted as new ones are written, and the two largest `*-workspace-*` are pushed out repeatedly. This is the direct reason the master trigger failed, and it also means **caching cannot be the basis of a time promise**. To try warming again in the future, the single-set size must first shrink: converging the `~/.cargo/registry` copies that repeat a dozen times into one shared key per OS is the first priority, followed by dropping `target/release` from the `workspace` key (the metadata from those two release checks, worth 3.3 minutes).
3. **master has no independent verification**: only PRs trigger, and master has no branch protection either. Pushing to master directly, bypassing a PR, is not verified. This is the direct cost of "keep only the PR trigger".
4. **PRs no longer verify the macOS bundle, DMG and LaunchServices end to end**: the real release build runs only in `app-release.yml`, and the PR residual risk is covered by the static packaging contract and the actual build before release. If the release workflow fails, it should be handled separately in the corresponding release task, not by restoring full packaging for every PR.

## Verification

- The pipeline structure is guarded by contract tests in `tools/tests/`: every job must hold exactly one pair of failure-evidence steps, and `retention-days: 7`, the redaction entry point of `collect-failure-evidence.py` and the `x86_64-pc-windows-msvc` assertion in `verify.yml` stay unchanged.
- Locally measured, the storage-injection build after sharing the target directory recompiled only 8 workspace crates with zero third-party dependencies (compared with 538 crates and 14.2 minutes on Windows CI before the change).
- After the split, each job's verification set corresponds one-to-one with before the split: every smoke step for Windows and macOS is still in the workflow, and every step that reads the default-feature binary comes before the storage build.
- `python3 -m unittest discover -s tools/tests -p 'test_*.py'`: 73 passed.

### Critical path (measured)

| | Before the change | After the change |
| --- | --- | --- |
| Cold run (first run of each new PR) | `Test workspace (windows-latest)` 53.6 minutes | About 20–28 minutes, critical path `Smoke product (windows-latest)` |
| Later pushes on the same PR | 53.6 minutes | About 20 minutes (cache in that PR's scope) |
| Documentation-only change | 53.6 minutes | About 16 seconds, only `fixtures` runs |

The before-change numbers come from step-by-step measurements in PR #1055. The after-change cold range comes from two real runs after merging (20.1 and 28.6 minutes); the difference comes from which entries survived under the 10 GB cache budget — which is residual risk item 2. **Do not treat cache hits as a time promise again**: only later pushes within the same PR are predictable, and that scenario measured `Test workspace (windows)` at 6.4 minutes.
