//! Importing a picture kit and driving the test box through the settings worker.

use super::*;
use bongocat_kit::{KitManifest, PoseSet};
use bongocat_ui_protocol::{SettingsKitFailure, SettingsKitPose, SettingsKitTestInput};

fn write_kit_folder(root: &std::path::Path) -> Vec<u8> {
    let manifest = KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    );
    let picture = std::fs::read(model_fixture().join("resources/left-keys/KeyA.png"))
        .expect("fixture picture");
    std::fs::create_dir_all(root.join("poses")).expect("create kit folder");
    std::fs::write(
        root.join("kit.json"),
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write kit.json");
    for name in ["idle", "left-paw", "right-paw", "both-paws"] {
        std::fs::write(root.join("poses").join(format!("{name}.png")), &picture)
            .expect("write pose picture");
    }
    picture
}

#[test]
fn service_imports_a_kit_previews_poses_and_keeps_the_kit_on_refusal() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let application = Application::start_with_layout(layout).expect("application start");
    let overlay_kits = application.picture_kit_handle();
    assert!(overlay_kits.current().is_none());
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    let initial = client.read_snapshot_blocking().expect("initial snapshot");
    assert!(initial.kit.is_none());

    let source = base.path().join("mochi-kit");
    let picture = write_kit_folder(&source);
    let imported = client
        .import_kit_blocking(source.clone())
        .expect("import kit");
    assert_eq!(
        imported.config_revision, initial.config_revision,
        "a kit import writes no configuration"
    );
    assert!(imported.revision > initial.revision);
    let imported_kit = imported.kit.clone().expect("imported kit snapshot");
    assert_eq!(imported_kit.info.name, "Mochi");
    let published = overlay_kits
        .current()
        .expect("the overlay sees the imported kit");
    assert_eq!(published.manifest().name, "Mochi");
    assert_eq!(imported_kit.preview.pose, SettingsKitPose::Idle);
    assert!(imported_kit.preview.pressed.is_empty());
    assert_eq!(imported_kit.preview.pose_image.as_ref(), picture.as_slice());

    let pressed = client
        .set_kit_preview_inputs_blocking(vec![SettingsKitTestInput::KeyA])
        .expect("press key A");
    assert_eq!(pressed.config_revision, initial.config_revision);
    assert!(pressed.revision > imported.revision);
    let pressed_kit = pressed.kit.clone().expect("pressed kit snapshot");
    assert_eq!(pressed_kit.preview.pose, SettingsKitPose::LeftPaw);
    assert_eq!(
        pressed_kit.preview.pressed,
        vec![SettingsKitTestInput::KeyA]
    );
    assert!(pressed_kit.preview.revision > imported_kit.preview.revision);

    let repeated = client
        .set_kit_preview_inputs_blocking(vec![SettingsKitTestInput::KeyA])
        .expect("repeat key A");
    assert_eq!(
        repeated.revision, pressed.revision,
        "an unchanged pressed set does not move the snapshot revision"
    );
    assert_eq!(repeated.kit.as_ref(), Some(&pressed_kit));

    let settled = client.read_snapshot_blocking().expect("settled snapshot");
    let refused = client
        .import_kit_blocking(base.path().join("missing-kit"))
        .expect_err("missing kit is refused");
    assert_eq!(refused.code(), SettingsErrorCode::KitImportFailed);
    assert_eq!(
        refused.kit_failure(),
        Some(SettingsKitFailure::SourceUnreadable)
    );
    let unchanged = client
        .read_snapshot_blocking()
        .expect("snapshot after refusal");
    assert_eq!(unchanged.kit, settled.kit);
    assert_eq!(unchanged.revision, settled.revision);
    assert_eq!(unchanged.config_revision, settled.config_revision);
    assert!(
        std::sync::Arc::ptr_eq(
            &overlay_kits
                .current()
                .expect("the refused import keeps the kit"),
            &published
        ),
        "a refused import leaves the published kit in place"
    );

    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}

#[test]
fn service_clears_the_active_kit_so_the_overlay_returns_to_the_model() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let application = Application::start_with_layout(layout).expect("application start");
    let overlay_kits = application.picture_kit_handle();
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    let initial = client.read_snapshot_blocking().expect("initial snapshot");

    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let imported = client
        .import_kit_blocking(source.clone())
        .expect("import kit");
    assert!(imported.kit.is_some());
    assert!(overlay_kits.current().is_some());

    let cleared = client.clear_kit_blocking().expect("clear kit");
    assert!(
        cleared.kit.is_none(),
        "the cleared kit leaves the settings snapshot"
    );
    assert_eq!(
        cleared.config_revision, initial.config_revision,
        "clearing a kit writes no configuration"
    );
    assert!(cleared.revision > imported.revision);
    assert!(
        overlay_kits.current().is_none(),
        "the overlay drops the picture and returns to the Live2D model"
    );

    let repeated = client.clear_kit_blocking().expect("repeat clear");
    assert_eq!(
        repeated.revision, cleared.revision,
        "clearing an empty session changes nothing"
    );
    assert!(repeated.kit.is_none());

    let refused = client
        .set_kit_preview_inputs_blocking(vec![SettingsKitTestInput::KeyA])
        .expect_err("a cleared session has no kit to preview");
    assert_eq!(refused.code(), SettingsErrorCode::KitUnavailable);

    let reimported = client
        .import_kit_blocking(source)
        .expect("import kit after clear");
    assert!(reimported.kit.is_some());
    assert!(overlay_kits.current().is_some());
    assert!(reimported.revision > cleared.revision);

    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}
