//! The application's handle on the session-only picture kit.

use crate::Application;
use bongocat_kit_session::KitCommandOutcome;
use bongocat_ui_protocol::{SettingsKitSnapshot, SettingsKitTestInput};
use std::path::Path;

impl Application {
    /// Validate a kit folder or `.bckit` archive and make it the active preview.
    ///
    /// The overlay sees a kit only after a successful import. A refused import
    /// leaves the previously published kit in the handle, exactly as it leaves
    /// the previous kit in the session.
    pub fn import_kit(&mut self, source: &Path) -> KitCommandOutcome {
        let outcome = self.kit_session.import(source);
        if matches!(outcome, KitCommandOutcome::Applied { .. }) {
            self.picture_kits.publish(self.kit_session.active_kit());
        }
        outcome
    }

    /// Clear the active kit so the model window returns to the Live2D model.
    ///
    /// The overlay sees the empty handle only after the session clears; clearing
    /// an empty session leaves the published handle unchanged.
    pub fn clear_kit(&mut self) -> KitCommandOutcome {
        let outcome = self.kit_session.clear();
        if matches!(outcome, KitCommandOutcome::Applied { .. }) {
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

    pub(crate) fn kit_snapshot(&self) -> Option<SettingsKitSnapshot> {
        self.kit_session.snapshot()
    }
}
