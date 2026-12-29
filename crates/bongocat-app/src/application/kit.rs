//! The application's handle on the picture kit: in-memory session state, the
//! persisted active kit archive, and the overlay handle it publishes to.
//!
//! The kit archive lives in the environment's own `kits` folder, so
//! Development and Production never read each other's kit and the active kit
//! survives a restart. A failure to write the archive is logged and never
//! undoes the change the user already sees in memory.

use crate::Application;
use crate::app_log::{ApplicationLogCode, ApplicationLogContext, ApplicationLogEvent};
use bongocat_kit_session::KitCommandOutcome;
use bongocat_kit_stream::KitStreamServer;
use bongocat_storage::{create_private_dir_all, write_private_atomic};
use bongocat_ui_protocol::{
    SettingsError, SettingsErrorCode, SettingsKitEdit, SettingsKitPictureLayer,
    SettingsKitSnapshot, SettingsKitStream, SettingsKitTestInput,
};
use std::path::{Path, PathBuf};

/// File name of the active kit archive inside the environment's `kits` folder.
const ACTIVE_KIT_FILE: &str = "active.bckit";

impl Application {
    fn active_kit_path(&self) -> PathBuf {
        self.config_store.layout().kits.join(ACTIVE_KIT_FILE)
    }

    /// Validate a kit folder or `.bckit` archive and make it the active preview.
    ///
    /// The overlay sees a kit only after a successful import. The active kit is
    /// written to the environment's kit store so the next start restores it. A
    /// refused import leaves both the previous kit and its stored archive alone.
    pub fn import_kit(&mut self, source: &Path) -> KitCommandOutcome {
        let outcome = self.kit_session.import(source);
        if matches!(outcome, KitCommandOutcome::Applied { .. }) {
            self.persist_active_kit();
            self.picture_kits.publish(self.kit_session.active_kit());
        }
        outcome
    }

    /// Apply one editor patch to the active kit.
    ///
    /// A successful change replaces the overlay's kit and the stored archive;
    /// a refused patch keeps the kit, the archive and the handle as they were.
    pub fn update_kit(&mut self, edit: &SettingsKitEdit) -> KitCommandOutcome {
        let outcome = self.kit_session.update_input(edit);
        if matches!(outcome, KitCommandOutcome::Applied { changed: true }) {
            self.persist_active_kit();
            self.picture_kits.publish(self.kit_session.active_kit());
        }
        outcome
    }

    /// Attach, replace or remove a custom picture for the active kit's
    /// keyboard or mouse input layer.
    ///
    /// A successful change replaces the overlay's kit and the stored archive
    /// (so the picture survives a restart and is part of every export); a
    /// refused picture keeps the kit, the archive and the handle as they were.
    pub fn set_kit_input_picture(
        &mut self,
        layer: SettingsKitPictureLayer,
        source: Option<&Path>,
    ) -> KitCommandOutcome {
        let outcome = self.kit_session.set_input_picture(layer, source);
        if matches!(outcome, KitCommandOutcome::Applied { changed: true }) {
            self.persist_active_kit();
            self.picture_kits.publish(self.kit_session.active_kit());
        }
        outcome
    }

    /// Clear the active kit so the model window returns to the Live2D model.
    ///
    /// The stored archive is removed with the kit, so a later start stays on
    /// the Live2D model too.
    pub fn clear_kit(&mut self) -> KitCommandOutcome {
        let outcome = self.kit_session.clear();
        if matches!(outcome, KitCommandOutcome::Applied { .. }) {
            self.remove_persisted_kit();
            self.picture_kits.publish(self.kit_session.active_kit());
        }
        outcome
    }

    /// Replace the pressed set of the test box with a protocol input list.
    pub fn set_kit_preview_inputs(
        &mut self,
        inputs: impl IntoIterator<Item = SettingsKitTestInput>,
    ) -> KitCommandOutcome {
        self.kit_session.set_preview_inputs(inputs)
    }

    /// Write the active kit to a user-chosen `.bckit` destination.
    ///
    /// The destination must be an absolute path with a file name inside an
    /// existing folder; the archive is the same deterministic file the active
    /// kit is persisted as. Exporting without an active kit is `KitUnavailable`.
    pub fn export_kit(&self, destination: &Path) -> Result<(), SettingsError> {
        let Some(kit) = self.kit_session.active_kit() else {
            return Err(SettingsError::new(SettingsErrorCode::KitUnavailable));
        };
        validate_export_destination(destination)
            .map_err(|()| SettingsError::new(SettingsErrorCode::KitExportFailed))?;
        let archive = kit
            .to_archive()
            .map_err(|_| SettingsError::new(SettingsErrorCode::KitExportFailed))?;
        write_private_atomic(destination, &archive)
            .map_err(|_| SettingsError::new(SettingsErrorCode::KitExportFailed))
    }

    /// Start or stop the local OBS browser-source stream output.
    ///
    /// Enabling binds a fresh localhost port and serves the frames the overlay
    /// publishes into the shared slot; disabling drops the server and releases
    /// the port. The state is session-only, so a later start never reuses an
    /// old address. Returns whether the output changed state; a request that
    /// matches the current state changes nothing. A port that cannot be bound
    /// is logged and reported as `KitStreamFailed`, leaving the output stopped.
    pub fn set_kit_stream_output(&mut self, enabled: bool) -> Result<bool, SettingsError> {
        match (enabled, self.stream_server.is_some()) {
            (true, false) => {
                let server = match KitStreamServer::start(self.stream_frames.clone()) {
                    Ok(server) => server,
                    Err(_) => {
                        self.record_log_once(
                            ApplicationLogEvent::new(ApplicationLogCode::SettingsCommandFailed)
                                .with_context(ApplicationLogContext::Operation("kit_stream"))
                                .with_context(ApplicationLogContext::Reason(
                                    "kit_stream_start_failed",
                                )),
                        );
                        return Err(SettingsError::new(SettingsErrorCode::KitStreamFailed));
                    }
                };
                self.stream_server = Some(server);
                Ok(true)
            }
            (false, true) => {
                self.stream_server = None;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// The local OBS browser-source output as the settings snapshot describes it.
    pub(crate) fn kit_stream_snapshot(&self) -> SettingsKitStream {
        SettingsKitStream {
            enabled: self.stream_server.is_some(),
            url: self
                .stream_server
                .as_ref()
                .map(|server| server.url().to_owned()),
        }
    }

    /// Restore the kit saved by an earlier run, if there is one.
    ///
    /// A missing archive is the normal Live2D start. A saved archive that no
    /// longer validates never blocks startup: it is logged and ignored, so the
    /// model window stays on the Live2D model.
    pub(crate) fn restore_saved_kit(&mut self) {
        let path = self.active_kit_path();
        if !path.is_file() {
            return;
        }
        match self.kit_session.import(&path) {
            KitCommandOutcome::Applied { .. } => {
                self.picture_kits.publish(self.kit_session.active_kit());
            }
            KitCommandOutcome::Refused { log_reason, .. } => {
                self.record_log_once(
                    ApplicationLogEvent::new(ApplicationLogCode::ParsingFailed)
                        .with_context(ApplicationLogContext::State("kit"))
                        .with_context(ApplicationLogContext::Operation("kit_restore"))
                        .with_context(ApplicationLogContext::Reason(log_reason)),
                );
            }
        }
    }

    /// Persist the active kit archive.
    ///
    /// A failure is logged and does not undo the in-memory change the user
    /// already sees; the previous archive stays on disk for the next start.
    fn persist_active_kit(&self) {
        let Some(kit) = self.kit_session.active_kit() else {
            return;
        };
        let archive = match kit.to_archive() {
            Ok(archive) => archive,
            Err(_) => {
                self.record_kit_persist_failure();
                return;
            }
        };
        let kits = &self.config_store.layout().kits;
        if create_private_dir_all(kits)
            .and_then(|()| write_private_atomic(&kits.join(ACTIVE_KIT_FILE), &archive))
            .is_err()
        {
            self.record_kit_persist_failure();
        }
    }

    fn remove_persisted_kit(&self) {
        match std::fs::remove_file(self.active_kit_path()) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => self.record_kit_persist_failure(),
        }
    }

    fn record_kit_persist_failure(&self) {
        self.record_log_once(
            ApplicationLogEvent::new(ApplicationLogCode::StatePersistFailed)
                .with_context(ApplicationLogContext::State("kit"))
                .with_context(ApplicationLogContext::Operation("kit_persist"))
                .with_context(ApplicationLogContext::Reason("kit_persist_failed")),
        );
    }

    pub(crate) fn kit_snapshot(&self) -> Option<SettingsKitSnapshot> {
        self.kit_session.snapshot()
    }
}

/// The export destination must name a file inside an existing folder.
///
/// The save dialog already checks the selection, but the command is a settings
/// protocol entry point, so the application re-checks instead of trusting the
/// window.
fn validate_export_destination(destination: &Path) -> Result<(), ()> {
    if !destination.is_absolute() || destination.file_name().is_none() {
        return Err(());
    }
    let Some(parent) = destination.parent() else {
        return Err(());
    };
    if !parent.is_dir() || destination.is_dir() {
        return Err(());
    }
    Ok(())
}
