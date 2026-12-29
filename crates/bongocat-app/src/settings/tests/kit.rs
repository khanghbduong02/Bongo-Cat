//! Importing a picture kit and driving the test box through the settings worker.

use super::*;
use bongocat_kit::{Kit, KitManifest, PoseSet};
use bongocat_ui_protocol::{
    SettingsKitEdit, SettingsKitFailure, SettingsKitKeyShape, SettingsKitKeyboardEdit,
    SettingsKitPictureLayer, SettingsKitPlacement, SettingsKitPose, SettingsKitStyleEdit,
    SettingsKitTestInput, SettingsKitTheme,
};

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

fn glow_edit(value: u8) -> SettingsKitEdit {
    SettingsKitEdit {
        style: SettingsKitStyleEdit {
            glow_strength: Some(value),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn service_persists_edits_restores_the_kit_and_exports_it() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let stored = layout.kits.join("active.bckit");
    let source = base.path().join("mochi-kit");
    let picture = write_kit_folder(&source);

    let application = Application::start_with_layout(layout.clone()).expect("application start");
    let overlay_kits = application.picture_kit_handle();
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    assert!(!stored.exists(), "a fresh storage has no saved kit");

    let imported = client
        .import_kit_blocking(source.clone())
        .expect("import kit");
    assert!(imported.kit.is_some());
    assert!(
        stored.is_file(),
        "a successful import writes the active kit archive"
    );
    let saved = Kit::open(&stored).expect("saved kit archive");
    assert_eq!(saved.manifest().name, "Mochi");
    assert_eq!(saved.file("poses/idle.png"), Some(picture.as_slice()));
    assert!(overlay_kits.current().is_some());

    // An editor change replaces the overlay kit and rewrites the saved archive.
    let edited = client
        .update_kit_blocking(glow_edit(80))
        .expect("update kit");
    assert!(edited.revision > imported.revision);
    let edited_kit = edited.kit.clone().expect("edited kit snapshot");
    assert_eq!(edited_kit.editor.style.glow_strength, 80);
    let saved = Kit::open(&stored).expect("saved kit archive");
    assert_eq!(saved.manifest().input.style.glow_strength, 80);
    let published = overlay_kits.current().expect("overlay kit");
    assert_eq!(published.manifest().input.style.glow_strength, 80);

    // A refused edit keeps the kit, its snapshot and the saved archive.
    let overflow = SettingsKitEdit {
        keyboard: SettingsKitKeyboardEdit {
            placement: Some(SettingsKitPlacement {
                x_percent: 40,
                y_percent: 95,
                width_percent: 60,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let refused = client
        .update_kit_blocking(overflow)
        .expect_err("out-of-canvas placement is refused");
    assert_eq!(refused.code(), SettingsErrorCode::KitEditFailed);
    let after_refusal = client.read_snapshot_blocking().expect("snapshot");
    assert_eq!(after_refusal.kit, Some(edited_kit));
    assert_eq!(
        Kit::open(&stored)
            .expect("saved kit archive")
            .manifest()
            .input
            .style
            .glow_strength,
        80
    );

    // Export writes the same deterministic archive to the chosen destination.
    let exports = base.path().join("exports");
    std::fs::create_dir_all(&exports).expect("create export folder");
    let destination = exports.join("mochi.bckit");
    let exported = client
        .export_kit_blocking(destination.clone())
        .expect("export kit");
    assert_eq!(exported.revision, after_refusal.revision);
    let stored_kit = Kit::open(&stored).expect("saved kit archive");
    let exported_kit = Kit::open(&destination).expect("exported kit");
    assert_eq!(exported_kit.manifest(), stored_kit.manifest());
    assert_eq!(
        exported_kit.to_archive().expect("archive"),
        std::fs::read(&stored).expect("stored")
    );
    let missing_parent = client
        .export_kit_blocking(exports.join("missing").join("mochi.bckit"))
        .expect_err("missing export folder is refused");
    assert_eq!(missing_parent.code(), SettingsErrorCode::KitExportFailed);

    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");

    // A new start restores the saved kit before the settings service answers.
    let application = Application::start_with_layout(layout.clone()).expect("restart application");
    let overlay_kits = application.picture_kit_handle();
    let restored = overlay_kits.current().expect("restored kit in the overlay");
    assert_eq!(restored.manifest().input.style.glow_strength, 80);
    let service = ApplicationSettingsService::start(application).expect("restart service");
    let client = service.client();
    let snapshot = client.read_snapshot_blocking().expect("restored snapshot");
    let kit = snapshot.kit.expect("restored kit snapshot");
    assert_eq!(kit.editor.style.glow_strength, 80);
    assert_eq!(kit.info.name, "Mochi");

    // Clearing removes the saved archive too, so the next start stays Live2D.
    client.clear_kit_blocking().expect("clear kit");
    assert!(!stored.exists(), "clearing removes the saved archive");
    assert!(overlay_kits.current().is_none());
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");

    let application = Application::start_with_layout(layout).expect("third start");
    assert!(application.picture_kit_handle().current().is_none());
    let service = ApplicationSettingsService::start(application).expect("third service");
    let client = service.client();
    assert!(
        client
            .read_snapshot_blocking()
            .expect("empty snapshot")
            .kit
            .is_none()
    );
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}

#[test]
fn a_corrupt_saved_kit_does_not_block_startup() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    std::fs::create_dir_all(&layout.kits).expect("create kits folder");
    std::fs::write(layout.kits.join("active.bckit"), b"not a kit archive").expect("write bad kit");

    let application = Application::start_with_layout(layout).expect("startup ignores a bad kit");
    assert!(
        application.picture_kit_handle().current().is_none(),
        "a corrupt saved kit leaves the model window on Live2D"
    );
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    let snapshot = client.read_snapshot_blocking().expect("initial snapshot");
    assert!(snapshot.kit.is_none());
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}

#[test]
fn a_theme_change_through_the_worker_resolves_the_theme_preset_and_publishes_it() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let application = Application::start_with_layout(layout.clone()).expect("application start");
    let overlay_kits = application.picture_kit_handle();
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    client.import_kit_blocking(source).expect("import kit");

    let updated = client
        .update_kit_blocking(SettingsKitEdit {
            style: SettingsKitStyleEdit {
                theme: Some(SettingsKitTheme::Retro),
                ..Default::default()
            },
            ..Default::default()
        })
        .expect("theme update");
    let kit = updated.kit.expect("updated kit snapshot");
    assert_eq!(kit.editor.style.theme, SettingsKitTheme::Retro);
    assert_eq!(kit.editor.style.key_shape, SettingsKitKeyShape::Square);
    let published = overlay_kits.current().expect("overlay kit");
    assert_eq!(
        published.manifest().input.style.theme,
        bongocat_kit::InputTheme::Retro
    );
    assert!(layout.kits.join("active.bckit").is_file());
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}

#[test]
fn service_stores_custom_input_pictures_persists_them_and_exports_them() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let stored = layout.kits.join("active.bckit");
    let application = Application::start_with_layout(layout.clone()).expect("application start");
    let overlay_kits = application.picture_kit_handle();
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    client.import_kit_blocking(source).expect("import kit");

    let picture = std::fs::read(model_fixture().join("resources/left-keys/KeyA.png"))
        .expect("fixture picture");
    let keyboard_picture = base.path().join("keyboard.png");
    std::fs::write(&keyboard_picture, &picture).expect("write keyboard picture");
    let attached = client
        .set_kit_input_picture_blocking(SettingsKitPictureLayer::Keyboard, Some(keyboard_picture))
        .expect("attach keyboard picture");
    let kit = attached.kit.expect("kit snapshot");
    assert!(kit.editor.keyboard_custom_picture);
    assert!(!kit.editor.mouse_custom_picture);
    let published = overlay_kits.current().expect("overlay kit");
    assert_eq!(
        published
            .manifest()
            .input
            .keyboard
            .custom_picture
            .as_deref(),
        Some("input/keyboard.png")
    );
    assert_eq!(
        published.file("input/keyboard.png"),
        Some(picture.as_slice())
    );
    let saved = Kit::open(&stored).expect("saved kit archive");
    assert_eq!(saved.file("input/keyboard.png"), Some(picture.as_slice()));

    // Export carries the stored picture in the same deterministic archive.
    let exports = base.path().join("exports");
    std::fs::create_dir_all(&exports).expect("create export folder");
    let destination = exports.join("mochi.bckit");
    client
        .export_kit_blocking(destination.clone())
        .expect("export kit");
    assert_eq!(
        std::fs::read(&destination).expect("exported kit"),
        std::fs::read(&stored).expect("stored kit")
    );
    let exported = Kit::open(&destination).expect("open exported kit");
    assert_eq!(
        exported.file("input/keyboard.png"),
        Some(picture.as_slice())
    );

    // A bad picture is refused and leaves the kit, archive and handle alone.
    let bad = base.path().join("bad.png");
    std::fs::write(&bad, b"not a png").expect("write bad picture");
    let refused = client
        .set_kit_input_picture_blocking(SettingsKitPictureLayer::Mouse, Some(bad))
        .expect_err("bad picture is refused");
    assert_eq!(refused.code(), SettingsErrorCode::KitImportFailed);
    assert_eq!(
        refused.kit_failure(),
        Some(SettingsKitFailure::PictureInvalid)
    );
    assert!(
        overlay_kits
            .current()
            .expect("overlay kit")
            .file("input/mouse.png")
            .is_none()
    );

    // A fresh start restores the kit with its stored picture; removing the
    // picture clears it from the snapshot, handle and archive.
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
    let application = Application::start_with_layout(layout.clone()).expect("restart application");
    let overlay_kits = application.picture_kit_handle();
    assert_eq!(
        overlay_kits
            .current()
            .expect("restored kit")
            .file("input/keyboard.png"),
        Some(picture.as_slice())
    );
    let service = ApplicationSettingsService::start(application).expect("restart service");
    let client = service.client();
    let snapshot = client.read_snapshot_blocking().expect("restored snapshot");
    assert!(
        snapshot
            .kit
            .expect("restored kit snapshot")
            .editor
            .keyboard_custom_picture
    );
    let removed = client
        .set_kit_input_picture_blocking(SettingsKitPictureLayer::Keyboard, None)
        .expect("remove keyboard picture");
    assert!(
        !removed
            .kit
            .expect("kit snapshot")
            .editor
            .keyboard_custom_picture
    );
    assert!(
        overlay_kits
            .current()
            .expect("overlay kit")
            .file("input/keyboard.png")
            .is_none()
    );
    assert!(
        Kit::open(&stored)
            .expect("saved kit archive")
            .file("input/keyboard.png")
            .is_none()
    );
    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
}
