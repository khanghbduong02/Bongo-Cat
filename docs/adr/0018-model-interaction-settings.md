# ADR-0018: Typed Model Interaction Settings

Status: Accepted (2026-09-01; keyboard/gamepad model input gates added 2026-09-25; pointer tracking split by axis 2026-09-27)

## Background

BongoCat's configuration already contained horizontal mirror, mirrored pointer tracking and ignore pointer fields, but these fields did not cross the runtime boundary before. Letting the renderer read configuration directly would violate the ownership rule that the renderer only consumes immutable `RenderSnapshot`, and would also let model evaluation and display transformation hold inconsistent settings on different threads.

## Decision

- `bongocat-runtime::ModelSettings` is the single runtime type for the six model interaction settings, written through `RuntimeCommand::SetModelSettings` and read back through `RuntimeSnapshot::model_settings`.
- `mirror` is written by the runtime into `RenderSnapshot::mirror_horizontal`; Windows D3D11 and macOS Metal only apply a horizontal transform around the model center based on that immutable field, without reading configuration or UI state.
- Pointer tracking is split by axis into `mirror_pointer_tracking_horizontal` and `mirror_pointer_tracking_vertical`; the two are independent and both default to `false`. The horizontal option reverses the pointer's X/Z values during product parameter override (Z and X are the two directions of the same horizontal sweep), while the vertical option reverses only the Y value. Two booleans are used instead of a direction enum because "left/right reversed" and "up/down reversed" can appear separately or together, and an enum cannot express all four combinations without adding a third value. `ignore_pointer` still skips every pointer parameter override, keeping Core defaults or prior animation values effective.
- `ignore_keyboard` and `ignore_gamepad` are model input projection gates: they respectively mask keyboard key-image/hand contributions and gamepad button/hand/stick/trigger contributions. They do not stop platform capture, pressed-state reconciliation and reset, anonymous diagnostics or independent shortcut registration; raw pressed state is always kept, and releases are still handled correctly after the gate is turned off. The three model input ignore switches each have an optional application shortcut target; triggering it still goes through the settings service's typed command and atomic persistence against the configuration revision.
- Application startup sends one typed settings command after configuration validation. Dynamic settings-page editing, revision-checked persistence commands and full multi-monitor/real-device input evidence continue to be tracked by later TODOs.

## Verification

Runtime tests verify settings command revision, snapshot and shutdown retention; they separately verify that the keyboard/gamepad input gates only change the model projection without losing the other source or raw pressed state, and that the two pointer flip switches each affect only their own axis: with only the horizontal option on, X/Z change sign while Y stays unchanged; with only the vertical option on, only Y changes sign; enabling both equals the combined result of enabling each alone. App service tests verify that the three input gate shortcuts toggle and persist the corresponding settings, and that the two flip fields written to the configuration file through typed commands are restored after restart. macOS Cubism tests verify pointer mirror/ignore rules and the render snapshot mirror field; overlay transform tests verify that normal and horizontal mirroring keep the same center point with opposite X scale signs. Windows uses the same pure Rust transform logic; its real GPU/DPI matrix remains a platform gate.

## Follow-up boundaries

This ADR does not change the licensed physics/pose fixtures or behavior evaluation gates and does not claim full Live2D compatibility; it also does not define shortcut conflicts, user editing or a platform global hotkey registration protocol.
