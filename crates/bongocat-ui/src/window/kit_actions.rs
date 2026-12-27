//! The picture kit page's picker, clear and test-box state machine.
//!
//! The page draws what the snapshot carries; this module owns the commands
//! behind the import, clear and test-box controls. The test box keeps its
//! desired pressed set locally while a preview command is in flight, so a
//! quick second press builds on the first instead of on the snapshot the first
//! reply has not yet replaced. Only one preview command is out at a time, and a
//! change that lands while it is out is flushed once it returns.

use super::*;

fn kit_source_picker_error(_error: KitSourcePickerError) -> SettingsError {
    SettingsError::new(SettingsErrorCode::KitSourcePickerUnavailable)
}

impl SettingsView {
    /// Pull the page-local preview image and test-box state in line with the
    /// snapshot, except for a pressed set that is already being sent.
    pub(super) fn sync_kit_state(&mut self, snapshot: Option<&SettingsSnapshot>) {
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
    }

    fn sync_kit_test_inputs_from_snapshot(&mut self) {
        self.kit_test_inputs = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.preview.pressed.iter().copied().collect())
            .unwrap_or_default();
    }

    /// Replace the snapshot when it is not older than the one on screen.
    ///
    /// `reset_inputs` is true when the snapshot is authoritative for the test
    /// box (an import resets it to empty; a preview reply that no newer local
    /// click overtook carries the pressed set the worker accepted).
    fn apply_kit_snapshot(&mut self, snapshot: SettingsSnapshot, reset_inputs: bool) -> bool {
        if !accepts_snapshot_revision(
            self.snapshot.as_ref().map(|current| current.revision),
            snapshot.revision,
        ) {
            return false;
        }
        if reset_inputs {
            self.kit_test_inputs = snapshot
                .kit
                .as_ref()
                .map(|kit| kit.preview.pressed.iter().copied().collect())
                .unwrap_or_default();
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
        if self.kit_import_pending || self.kit_clear_pending || self.snapshot.is_none() {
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
                Ok(KitSourcePickerOutcome::Cancelled) => {
                    view.kit_import_pending = false;
                    cx.notify();
                }
                Err(error) => {
                    view.kit_import_pending = false;
                    view.pending_notification = Some(kit_source_picker_error(error));
                    cx.notify();
                }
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
                self.apply_kit_snapshot(snapshot, true);
            }
            Err(error) => self.pending_notification = Some(error),
        }
        cx.notify();
    }

    /// Ask the worker to clear the active kit. The model window returns to the
    /// Live2D model once the worker applies the command.
    pub(super) fn clear_kit(&mut self, cx: &mut Context<Self>) {
        if self.kit_clear_pending
            || self.kit_import_pending
            || self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_none()
        {
            return;
        }
        // A preview change that was waiting for the in-flight preview reply is
        // dropped with the kit instead of being sent after the clear.
        self.kit_preview_dirty = false;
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
        if self.kit_import_pending
            || self.kit_clear_pending
            || self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_none()
        {
            return;
        }
        let mut next = self.kit_test_inputs.clone();
        if !next.remove(&input) {
            next.insert(input);
        }
        self.set_kit_test_inputs(next, cx);
    }

    pub(super) fn release_kit_test_inputs(&mut self, cx: &mut Context<Self>) {
        if self.kit_import_pending
            || self.kit_clear_pending
            || self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_none()
            || self.kit_test_inputs.is_empty()
        {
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
}
