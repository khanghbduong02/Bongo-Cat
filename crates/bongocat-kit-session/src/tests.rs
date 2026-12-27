use super::{KitCommandOutcome, KitSession, kit_input, refusal};
use bongocat_input::MouseButton;
use bongocat_kit::{KeyCode, KitDiagnostic, KitInput, KitManifest, PoseSet, WheelDirection};
use bongocat_ui_protocol::{SettingsErrorCode, SettingsKitFailure, SettingsKitTestInput};

#[test]
fn every_test_box_control_maps_to_its_kit_input() {
    use SettingsKitTestInput as T;

    for control in SettingsKitTestInput::ALL {
        let expected = match control {
            T::KeyW => KitInput::Key(KeyCode::KeyW),
            T::KeyA => KitInput::Key(KeyCode::KeyA),
            T::KeyS => KitInput::Key(KeyCode::KeyS),
            T::KeyD => KitInput::Key(KeyCode::KeyD),
            T::KeyL => KitInput::Key(KeyCode::KeyL),
            T::Enter => KitInput::Key(KeyCode::Enter),
            T::LeftShift => KitInput::Key(KeyCode::ShiftLeft),
            T::LeftControl => KitInput::Key(KeyCode::ControlLeft),
            T::Space => KitInput::Key(KeyCode::Space),
            T::MouseLeft => KitInput::Mouse(MouseButton::Left),
            T::MouseRight => KitInput::Mouse(MouseButton::Right),
            T::WheelUp => KitInput::Wheel(WheelDirection::Up),
            T::WheelDown => KitInput::Wheel(WheelDirection::Down),
        };
        assert_eq!(kit_input(control), expected);
    }
}

#[test]
fn the_active_kit_is_shared_and_survives_a_refused_import() {
    let base = tempfile::tempdir().expect("temporary kit");
    let root = base.path().join("kit");
    std::fs::create_dir_all(root.join("poses")).expect("create kit folder");
    let manifest = KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    );
    std::fs::write(
        root.join("kit.json"),
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write manifest");
    let mut picture = image::RgbaImage::from_pixel(64, 64, image::Rgba([20, 40, 60, 255]));
    picture.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    for name in ["idle", "left-paw", "right-paw", "both-paws"] {
        picture
            .save(root.join("poses").join(format!("{name}.png")))
            .expect("write pose picture");
    }

    let mut session = KitSession::default();
    assert!(session.active_kit().is_none());
    assert!(matches!(
        session.import(&root),
        KitCommandOutcome::Applied { changed: true }
    ));
    let active = session.active_kit().expect("active kit after import");
    assert_eq!(active.manifest().name, "Mochi");
    assert!(std::sync::Arc::ptr_eq(
        &session.active_kit().expect("still active"),
        &active
    ));
    assert!(matches!(
        session.import(&base.path().join("missing")),
        KitCommandOutcome::Refused { .. }
    ));
    assert!(std::sync::Arc::ptr_eq(
        &session.active_kit().expect("refusal keeps the kit"),
        &active
    ));
}

#[test]
fn every_kit_diagnostic_refusal_carries_its_family_and_log_reason() {
    use KitDiagnostic::{
        KitArchiveDuplicateEntry, KitArchiveInvalid, KitArchivePathInvalid,
        KitArchiveSymlinkUnsupported, KitFieldOutOfRange, KitFileCountExceeded, KitFileTooLarge,
        KitImageDimensionExceeded, KitImageInvalidPng, KitIoError, KitJsonInvalid, KitJsonTooLarge,
        KitManifestInvalid, KitNameInvalid, KitPackageSizeExceeded, KitPoseSizeMismatch,
        KitReferenceInvalid, KitReferenceMissing, KitReferenceNotFile, KitReferenceSymlinkEscape,
        KitUnsupportedFormat, KitUnsupportedVersion,
    };
    use SettingsKitFailure::{
        ArchiveDuplicateEntry, ArchiveInvalid, FieldInvalid, LinkUnsupported, ManifestInvalid,
        ManifestUnsupportedVersion, PackageTooLarge, PictureInvalid, PictureMissing,
        PictureSizeMismatch, PictureTooLarge, SourceUnreadable, UnsafePath, UnsupportedFormat,
    };

    let cases = [
        (KitArchiveDuplicateEntry, ArchiveDuplicateEntry),
        (KitArchiveInvalid, ArchiveInvalid),
        (KitArchivePathInvalid, UnsafePath),
        (KitArchiveSymlinkUnsupported, LinkUnsupported),
        (KitFieldOutOfRange, FieldInvalid),
        (KitFileCountExceeded, PackageTooLarge),
        (KitFileTooLarge, PackageTooLarge),
        (KitImageDimensionExceeded, PictureTooLarge),
        (KitImageInvalidPng, PictureInvalid),
        (KitIoError, SourceUnreadable),
        (KitJsonInvalid, ManifestInvalid),
        (KitJsonTooLarge, PackageTooLarge),
        (KitManifestInvalid, ManifestInvalid),
        (KitNameInvalid, FieldInvalid),
        (KitPackageSizeExceeded, PackageTooLarge),
        (KitPoseSizeMismatch, PictureSizeMismatch),
        (KitReferenceInvalid, UnsafePath),
        (KitReferenceMissing, PictureMissing),
        (KitReferenceNotFile, PictureInvalid),
        (KitReferenceSymlinkEscape, UnsafePath),
        (KitUnsupportedFormat, UnsupportedFormat),
        (KitUnsupportedVersion, ManifestUnsupportedVersion),
    ];
    for (diagnostic, expected) in cases {
        let KitCommandOutcome::Refused { error, log_reason } = refusal(diagnostic) else {
            panic!("a kit diagnostic must be refused");
        };
        assert_eq!(
            error.code(),
            SettingsErrorCode::KitImportFailed,
            "{}",
            diagnostic.as_str()
        );
        assert_eq!(
            error.kit_failure(),
            Some(expected),
            "{}",
            diagnostic.as_str()
        );
        assert_eq!(log_reason, diagnostic.as_str());
    }
}
