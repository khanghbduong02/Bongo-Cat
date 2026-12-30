# ADR-0087: Nested model folder discovery and ordered import

Status: Accepted (issue #1105)
Date: 2026-10-08
Depends on: ADR-0037, ADR-0047, ADR-0055, ADR-0059

## Decision

- The settings worker calls the model store to scan the selected folder read-only. Ordinary packages are still validated by `PreparedModel` and the existing input-mode classification, and Mver sources are still detected by the existing content detection. Once a model root is recognized, scanning stops looking inside it for other models, so Mver's mode resources are not mistaken for independent models.
- The scan reuses the package's directory-depth and file-count limits (directories also count toward the scan entry budget) and sorts by relative path. Symlinks, non-regular files/directories, path escapes and sources containing the target store are rejected; nothing is written to the source and no staging is created. When there are no candidates, the original ordinary-package error path is kept; a direct model root keeps the original import behavior.
- A single nested model enters the existing flow automatically; multiple models are selected with a GPUI Kit Dialog + Checkbox showing the selected folder name and candidate relative paths, all checked by default, with confirmation disabled when nothing is selected. Model selection and mode selection share the dialog builder; the list height is constrained by the window and supports scrolling.
- Selected models are queued in display order; each model re-checks its source and completes mode selection, import and cover capture in turn before the next one. Cancelling the current import or closing the selection dialog stops the remaining queue; failures are reported with a notification and later independent models continue, while successful results are not rolled back. Cancelling mode selection stops the remaining queue.
- The queue is only temporary UI draft state and is not persisted. All copying, validation, conversion and committing still happen in the settings worker, using the existing single-model command and a random UUID; no configuration field, dependency, platform API or second import source is introduced.

## Verification and gates

Automation covers nested depth, single and multiple models, not splitting Mver, invalid candidate filtering, the scan budget, rejecting links and the store, as well as the selection gate, sequential progress, cancel and failure paths. Real import on both platforms and visual DPI/Retina acceptance still need evidence from each platform; macOS results do not replace Windows.
