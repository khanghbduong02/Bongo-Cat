//! The picture kit page's picker, clear and test-box state machine.
//!
//! The page draws what the snapshot carries; this module owns the commands
//! behind the import, clear and test-box controls. The test box keeps its
//! desired pressed set locally while a preview command is in flight, so a
//! quick second press builds on the first instead of on the snapshot the first
//! reply has not yet replaced. Only one preview command is out at a time, and a
//! change that lands while it is out is flushed once it returns.

use super::*;

pub(super) fn kit_source_picker_error(_error: KitSourcePickerError) -> SettingsError {
    SettingsError::new(SettingsErrorCode::KitSourcePickerUnavailable)
}

fn snapshot_kit_inputs(snapshot: &SettingsSnapshot) -> BTreeSet<SettingsKitTestInput> {
    snapshot
        .kit
        .as_ref()
        .map(|kit| kit.preview.pressed.iter().copied().collect())
        .unwrap_or_default()
}

impl SettingsView {
    /// Pull the page-local preview image, test-box state and editor controls in
    /// line with the snapshot, except for a pressed set that is already being
    /// sent.
    pub(super) fn sync_kit_state(
        &mut self,
        snapshot: Option<&SettingsSnapshot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preview = snapshot
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| &kit.preview);
        match preview {
            Some(preview) => {
                let stale = self
                    .kit_preview_image
                    .as_ref()
                    .is_none_or(|(revision, _)| *revision != preview.revision);
                if stale {
                    self.kit_preview_image = Some((
                        preview.revision,
                        Arc::new(gpui_kit::Image::from_bytes(
                            gpui_kit::ImageFormat::Png,
                            preview.pose_image.to_vec(),
                        )),
                    ));
                }
            }
            None => self.kit_preview_image = None,
        }
        if !self.kit_preview_inflight && !self.kit_preview_dirty {
            self.sync_kit_test_inputs_from_snapshot();
        }
        self.sync_kit_editor_controls(window, cx);
    }

    /// Whether editor changes are accepted: a kit is loaded and no import,
    /// clear, export or picture pick is in flight. An editor command that is
    /// still out does not block another change; it is queued as the next patch.
    pub(super) fn kit_controls_ready(&self) -> bool {
        !self.kit_import_pending
            && !self.kit_clear_pending
            && !self.kit_export_pending
            && !self.kit_picture_pending
            && self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_some()
    }

    fn sync_kit_test_inputs_from_snapshot(&mut self) {
        self.kit_test_inputs = self
            .snapshot
            .as_ref()
            .map(snapshot_kit_inputs)
            .unwrap_or_default();
    }

    /// Replace the snapshot when it is not older than the one on screen.
    ///
    /// `reset_inputs` is true when the snapshot is authoritative for the test
    /// box (an import resets it to empty; a preview reply that no newer local
    /// click overtook carries the pressed set the worker accepted).
    pub(super) fn apply_kit_snapshot(
        &mut self,
        snapshot: SettingsSnapshot,
        reset_inputs: bool,
    ) -> bool {
        if !accepts_snapshot_revision(
            self.snapshot.as_ref().map(|current| current.revision),
            snapshot.revision,
        ) {
            return false;
        }
        if reset_inputs {
            self.kit_test_inputs = snapshot_kit_inputs(&snapshot);
        }
        self.snapshot = Some(snapshot);
        true
    }

    pub(super) fn choose_kit_folder(&mut self, cx: &mut Context<Self>) {
        self.begin_kit_pick(cx, pick_kit_folder);
    }

    pub(super) fn choose_kit_archive(&mut self, cx: &mut Context<Self>) {
        self.begin_kit_pick(cx, pick_kit_archive);
    }

    fn begin_kit_pick(
        &mut self,
        cx: &mut Context<Self>,
        launch: impl FnOnce(
            Box<dyn FnOnce(Result<KitSourcePickerOutcome, KitSourcePickerError>) + Send>,
        ) -> Result<(), KitSourcePickerError>,
    ) {
        if self.kit_import_pending
            || self.kit_clear_pending
            || self.kit_picture_pending
            || self.snapshot.is_none()
        {
            return;
        }
        let (sender, receiver) = async_channel::bounded(1);
        let picking = Box::new(move |result| {
            let _ = sender.try_send(result);
        });
        if let Err(error) = launch(picking) {
            self.pending_notification = Some(kit_source_picker_error(error));
            cx.notify();
            return;
        }
        self.kit_import_pending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = receiver
                .recv()
                .await
                .unwrap_or(Err(KitSourcePickerError::BackendUnavailable));
            let _ = this.update(cx, |view, cx| match result {
                Ok(KitSourcePickerOutcome::Selected(source)) => {
                    view.run_kit_import(source, cx);
                }
                Ok(KitSourcePickerOutcome::Cancelled) => view.cancel_kit_pick(None, cx),
                Err(error) => {
                    view.cancel_kit_pick(Some(kit_source_picker_error(error)), cx);
                }
            });
        })
        .detach();
    }

    /// End a folder, archive or picture picker that was cancelled or failed
    /// before a source was chosen: the import or picture slot is free again,
    /// and an editor change that waited behind it is flushed instead of
    /// staying queued.
    pub(super) fn cancel_kit_pick(
        &mut self,
        notification: Option<SettingsError>,
        cx: &mut Context<Self>,
    ) {
        self.kit_import_pending = false;
        self.kit_picture_pending = false;
        if let Some(error) = notification {
            self.pending_notification = Some(error);
        }
        self.flush_kit_edit(cx);
        cx.notify();
    }

    /// Let the user pick a PNG picture of their own keyboard or mouse.
    ///
    /// The picker runs like the import pickers; the chosen file goes to the
    /// worker, which validates it and stores it inside the active kit. The
    /// worker's snapshot reply turns the layer's custom-picture flag on or off.
    pub(super) fn choose_kit_picture(
        &mut self,
        layer: SettingsKitPictureLayer,
        cx: &mut Context<Self>,
    ) {
        if !self.kit_controls_ready() {
            return;
        }
        let (sender, receiver) = async_channel::bounded(1);
        let picking = Box::new(move |result| {
            let _ = sender.try_send(result);
        });
        if let Err(error) = pick_kit_picture(picking) {
            self.pending_notification = Some(kit_source_picker_error(error));
            cx.notify();
            return;
        }
        self.kit_picture_pending = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = receiver
                .recv()
                .await
                .unwrap_or(Err(KitSourcePickerError::BackendUnavailable));
            let _ = this.update(cx, |view, cx| match result {
                Ok(KitSourcePickerOutcome::Selected(source)) => {
                    view.run_kit_input_picture(layer, Some(source), cx);
                }
                Ok(KitSourcePickerOutcome::Cancelled) => view.cancel_kit_pick(None, cx),
                Err(error) => {
                    view.cancel_kit_pick(Some(kit_source_picker_error(error)), cx);
                }
            });
        })
        .detach();
    }

    /// Remove the custom picture of one input layer, returning it to the
    /// product-drawn template alone.
    pub(super) fn remove_kit_picture(
        &mut self,
        layer: SettingsKitPictureLayer,
        cx: &mut Context<Self>,
    ) {
        if !self.kit_controls_ready() {
            return;
        }
        self.run_kit_input_picture(layer, None, cx);
    }

    /// Send one custom-picture change to the worker and apply its reply.
    pub(super) fn run_kit_input_picture(
        &mut self,
        layer: SettingsKitPictureLayer,
        source: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if !self.kit_controls_ready() {
            return;
        }
        self.kit_picture_pending = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.set_kit_input_picture(layer, source).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_picture_pending = false;
                match result {
                    Ok(snapshot) => {
                        view.apply_kit_snapshot(snapshot, false);
                    }
                    Err(error) => view.pending_notification = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn run_kit_import(&mut self, source: PathBuf, cx: &mut Context<Self>) {
        self.kit_import_pending = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.import_kit(source).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_import_pending = false;
                view.apply_kit_import_result(result, cx);
            });
        })
        .detach();
    }

    /// Apply the worker's answer to an import command.
    ///
    /// A successful import installs the snapshot (whose pressed set is empty)
    /// and clears the local test box. A refused import keeps the previous
    /// snapshot and reports the error through the one error notification.
    pub(super) fn apply_kit_import_result(
        &mut self,
        result: Result<SettingsSnapshot, SettingsError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(snapshot) => {
                if self.apply_kit_snapshot(snapshot, true) {
                    self.reset_kit_editor_state();
                }
            }
            Err(error) => self.pending_notification = Some(error),
        }
        // A refused import keeps the old kit, so an editor change that waited
        // while the import was out is sent now instead of being stranded.
        self.flush_kit_edit(cx);
        cx.notify();
    }

    /// Ask the worker to clear the active kit. The model window returns to the
    /// Live2D model once the worker applies the command.
    pub(super) fn clear_kit(&mut self, cx: &mut Context<Self>) {
        if !self.kit_controls_ready() {
            return;
        }
        // A preview or editor change that was waiting for its in-flight reply
        // is dropped with the kit instead of being sent after the clear.
        self.kit_preview_dirty = false;
        self.reset_kit_editor_state();
        self.kit_clear_pending = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.clear_kit().await;
            let _ = this.update(cx, |view, cx| {
                view.kit_clear_pending = false;
                view.apply_kit_clear_result(result, cx);
            });
        })
        .detach();
    }

    /// Apply the worker's answer to a clear command.
    ///
    /// A successful clear installs the empty snapshot and drops the local test
    /// box and decoded preview image. A failed clear keeps the kit on screen
    /// and reports the error through the one error notification.
    pub(super) fn apply_kit_clear_result(
        &mut self,
        result: Result<SettingsSnapshot, SettingsError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(snapshot) => {
                self.kit_preview_dirty = false;
                if self.apply_kit_snapshot(snapshot, true) {
                    self.kit_preview_image = None;
                    self.reset_kit_editor_state();
                }
            }
            Err(error) => self.pending_notification = Some(error),
        }
        cx.notify();
    }

    pub(super) fn toggle_kit_test_input(
        &mut self,
        input: SettingsKitTestInput,
        cx: &mut Context<Self>,
    ) {
        if !self.kit_controls_ready() {
            return;
        }
        let mut next = self.kit_test_inputs.clone();
        if !next.remove(&input) {
            next.insert(input);
        }
        self.set_kit_test_inputs(next, cx);
    }

    pub(super) fn release_kit_test_inputs(&mut self, cx: &mut Context<Self>) {
        if !self.kit_controls_ready() || self.kit_test_inputs.is_empty() {
            return;
        }
        self.set_kit_test_inputs(BTreeSet::new(), cx);
    }

    fn set_kit_test_inputs(
        &mut self,
        inputs: BTreeSet<SettingsKitTestInput>,
        cx: &mut Context<Self>,
    ) {
        if self.kit_test_inputs == inputs {
            return;
        }
        self.kit_test_inputs = inputs;
        if self.kit_preview_inflight {
            self.kit_preview_dirty = true;
            cx.notify();
            return;
        }
        self.send_kit_preview_inputs(cx);
    }

    fn send_kit_preview_inputs(&mut self, cx: &mut Context<Self>) {
        self.kit_preview_inflight = true;
        let inputs = self.kit_test_inputs.iter().copied().collect::<Vec<_>>();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.set_kit_preview_inputs(inputs).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_preview_inflight = false;
                match result {
                    Ok(snapshot) => {
                        let reset_inputs = !view.kit_preview_dirty;
                        view.apply_kit_snapshot(snapshot, reset_inputs);
                    }
                    Err(error) => {
                        let kit_loaded = view
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| snapshot.kit.as_ref())
                            .is_some();
                        if kit_loaded || error.code() != SettingsErrorCode::KitUnavailable {
                            view.pending_notification = Some(error);
                        }
                        view.kit_preview_dirty = false;
                        view.sync_kit_test_inputs_from_snapshot();
                    }
                }
                if view.kit_preview_dirty {
                    view.kit_preview_dirty = false;
                    view.send_kit_preview_inputs(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Start or stop the local OBS browser-source stream output.
    ///
    /// The button asks for the opposite of the snapshot's current state and
    /// waits for the reply: only one stream command is out at a time, and the
    /// URL and toast follow the returned snapshot like an export does.
    pub(super) fn toggle_kit_stream(&mut self, cx: &mut Context<Self>) {
        if self.kit_stream_pending {
            return;
        }
        let Some(current) = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.kit_stream.enabled)
        else {
            return;
        };
        let requested = !current;
        self.kit_stream_pending = true;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = client.set_kit_stream_output(requested).await;
            let _ = this.update(cx, |view, cx| {
                view.kit_stream_pending = false;
                match result {
                    Ok(snapshot) => {
                        view.apply_kit_snapshot(snapshot, false);
                    }
                    Err(error) => view.pending_notification = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Put the running stream output URL on the clipboard.
    pub(super) fn copy_kit_stream_url(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit_stream.url.clone())
        else {
            return;
        };
        if bongocat_platform::write_clipboard_text(&url).is_ok() {
            self.kit_stream_copy_success_pending = true;
        } else {
            self.pending_notification =
                Some(SettingsError::new(SettingsErrorCode::KitStreamCopyFailed));
        }
        cx.notify();
    }
}
