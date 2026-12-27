//! Picture kit import and test-box preview through the kit session.
//!
//! These are the scenarios the settings worker's `ImportKit`,
//! `SetKitPreviewInputs` and `ClearKit` arms drive: folder import, archive
//! import with art warnings, pose preview from the canonical test box, refused
//! imports that keep the kit already loaded, clearing the active kit, and
//! replacement by a later import.

use bongocat_kit::{Kit, KitManifest, PoseSet};
use bongocat_kit_session::{KitCommandOutcome, KitSession};
use bongocat_ui_protocol::{
    SettingsError, SettingsErrorCode, SettingsKitFailure, SettingsKitKeyboardSize, SettingsKitPose,
    SettingsKitSnapshot, SettingsKitTestInput, SettingsKitWarning,
};
use image::ImageEncoder;
use std::path::Path;
use tempfile::tempdir;

const CLEAN_CANVAS: u32 = 512;
const SMALL_CANVAS: u32 = 64;

fn expect_applied(outcome: KitCommandOutcome) -> bool {
    match outcome {
        KitCommandOutcome::Applied { changed } => changed,
        KitCommandOutcome::Refused { error, log_reason } => {
            panic!("kit command was refused: {error:?} ({log_reason})");
        }
    }
}

fn expect_refusal(outcome: KitCommandOutcome) -> (SettingsError, &'static str) {
    match outcome {
        KitCommandOutcome::Applied { changed } => {
            panic!("kit command was unexpectedly applied: changed={changed}");
        }
        KitCommandOutcome::Refused { error, log_reason } => (error, log_reason),
    }
}

fn import_refusal(
    session: &mut KitSession,
    source: &Path,
    failure: SettingsKitFailure,
    log_reason: &'static str,
) {
    let (error, reason) = expect_refusal(session.import(source));
    assert_eq!(error.code(), SettingsErrorCode::KitImportFailed);
    assert_eq!(error.kit_failure(), Some(failure));
    assert_eq!(reason, log_reason);
}

fn expect_pose_change(
    session: &KitSession,
    pose: SettingsKitPose,
    previous_revision: u64,
) -> SettingsKitSnapshot {
    let snapshot = session.snapshot().expect("kit snapshot");
    assert_eq!(snapshot.preview.pose, pose);
    assert!(
        snapshot.preview.revision > previous_revision,
        "a pose change must move the preview revision"
    );
    snapshot
}

fn encode_picture(width: u32, height: u32, red: u8, alpha: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    if alpha {
        let mut image =
            image::RgbaImage::from_pixel(width, height, image::Rgba([red, 120, 80, 255]));
        image.put_pixel(0, 0, image::Rgba([red, 120, 80, 0]));
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .expect("encode RGBA PNG");
    } else {
        let image = image::RgbImage::from_pixel(width, height, image::Rgb([red, 120, 80]));
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgb8,
            )
            .expect("encode RGB PNG");
    }
    bytes
}

fn write_kit_folder(root: &Path, canvas: u32, transparent: bool) {
    let manifest = KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    );
    std::fs::create_dir_all(root.join("poses")).expect("create kit folder");
    std::fs::write(
        root.join("kit.json"),
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write kit.json");
    for (index, name) in ["idle", "left-paw", "right-paw", "both-paws"]
        .into_iter()
        .enumerate()
    {
        std::fs::write(
            root.join("poses").join(format!("{name}.png")),
            encode_picture(
                canvas,
                canvas,
                u8::try_from(index * 40).expect("index fits"),
                transparent,
            ),
        )
        .expect("write pose picture");
    }
}

fn picture_bytes(root: &Path, name: &str) -> Vec<u8> {
    std::fs::read(root.join("poses").join(format!("{name}.png"))).expect("read pose picture")
}

#[test]
fn kit_import_and_test_box_preview_use_the_validated_kit() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source, CLEAN_CANVAS, true);
    let mut session = KitSession::default();

    assert!(session.snapshot().is_none(), "a fresh session has no kit");
    let no_kit = session.set_preview_inputs(vec![SettingsKitTestInput::KeyA]);
    let (error, log_reason) = expect_refusal(no_kit);
    assert_eq!(error.code(), SettingsErrorCode::KitUnavailable);
    assert_eq!(error.kit_failure(), None);
    assert_eq!(log_reason, "kit_not_loaded");

    assert!(
        expect_applied(session.import(&source)),
        "an import replaces the preview"
    );
    let imported = session.snapshot().expect("imported kit snapshot");
    assert_eq!(imported.info.name, "Mochi");
    assert_eq!(imported.info.author, None);
    assert_eq!(imported.info.description, None);
    assert_eq!(
        (imported.info.canvas_width, imported.info.canvas_height),
        (CLEAN_CANVAS, CLEAN_CANVAS)
    );
    assert_eq!(imported.info.file_count, 5);
    assert_eq!(imported.info.keyboard_size, SettingsKitKeyboardSize::Sixty);
    assert_eq!(imported.info.keyboard_key_count, 61);
    assert!(imported.info.keyboard_visible && imported.info.mouse_visible);
    assert!(
        imported.info.warnings.is_empty(),
        "a clean kit has no warnings"
    );
    assert_eq!(imported.preview.pose, SettingsKitPose::Idle);
    assert!(imported.preview.pressed.is_empty());
    assert_eq!(
        imported.preview.pose_image.as_ref(),
        picture_bytes(&source, "idle").as_slice()
    );
    let idle_preview_revision = imported.preview.revision;

    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyA])
    ));
    let left = session.snapshot().expect("kit snapshot");
    assert_eq!(left.preview.pose, SettingsKitPose::LeftPaw);
    assert_eq!(left.preview.pressed, vec![SettingsKitTestInput::KeyA]);
    assert_eq!(
        left.preview.pose_image.as_ref(),
        picture_bytes(&source, "left-paw").as_slice()
    );
    assert_ne!(left.preview.revision, idle_preview_revision);
    let left_preview_revision = left.preview.revision;
    assert!(
        !expect_applied(session.set_preview_inputs(vec![SettingsKitTestInput::KeyA])),
        "the same pressed set does not mark another change"
    );

    // W, A, S and D are pinned to the left paw even though D is far left of the
    // split line on a 60% board.
    assert!(expect_applied(session.set_preview_inputs(vec![
        SettingsKitTestInput::KeyW,
        SettingsKitTestInput::KeyA,
        SettingsKitTestInput::KeyS,
        SettingsKitTestInput::KeyD,
    ])));
    let wasd = session.snapshot().expect("kit");
    assert_eq!(wasd.preview.pose, SettingsKitPose::LeftPaw);
    assert_eq!(
        wasd.preview.pressed,
        vec![
            SettingsKitTestInput::KeyW,
            SettingsKitTestInput::KeyA,
            SettingsKitTestInput::KeyS,
            SettingsKitTestInput::KeyD,
        ],
        "the pressed list keeps the canonical test-box order"
    );
    assert_eq!(
        wasd.preview.revision, left_preview_revision,
        "keys that keep the pose keep the cached picture revision"
    );

    // L sits right of the 7.5-unit split line on the 60% template and moves the
    // right paw; mouse left is left, and the right button and wheel are right.
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyL])
    ));
    let right_revision =
        expect_pose_change(&session, SettingsKitPose::RightPaw, left_preview_revision)
            .preview
            .revision;
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::MouseLeft])
    ));
    let mouse_left_revision =
        expect_pose_change(&session, SettingsKitPose::LeftPaw, right_revision)
            .preview
            .revision;
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::WheelUp])
    ));
    let wheel_up_revision =
        expect_pose_change(&session, SettingsKitPose::RightPaw, mouse_left_revision)
            .preview
            .revision;

    assert!(expect_applied(session.set_preview_inputs(vec![
        SettingsKitTestInput::KeyL,
        SettingsKitTestInput::KeyA,
    ])));
    let both = expect_pose_change(&session, SettingsKitPose::BothPaws, wheel_up_revision);
    assert_eq!(
        both.preview.pressed,
        vec![SettingsKitTestInput::KeyA, SettingsKitTestInput::KeyL],
        "order of the request does not change the canonical pressed list"
    );
    assert_eq!(
        both.preview.pose_image.as_ref(),
        picture_bytes(&source, "both-paws").as_slice()
    );

    // Every test-box control reaches the kit as its own input and comes back
    // in canonical order.
    assert!(expect_applied(
        session.set_preview_inputs(SettingsKitTestInput::ALL)
    ));
    let all = session.snapshot().expect("kit snapshot");
    assert_eq!(all.preview.pose, SettingsKitPose::BothPaws);
    assert_eq!(
        all.preview.pressed,
        SettingsKitTestInput::ALL.to_vec(),
        "every test-box control survives the round trip"
    );
    assert_eq!(all.preview.revision, both.preview.revision);

    assert!(expect_applied(session.set_preview_inputs(Vec::new())));
    let released = expect_pose_change(&session, SettingsKitPose::Idle, both.preview.revision);
    assert!(released.preview.pressed.is_empty());
    assert_eq!(
        released.preview.pose_image.as_ref(),
        picture_bytes(&source, "idle").as_slice()
    );

    // A second successful import replaces the kit: the pressed set clears and
    // the preview image key moves even when the pose returns to idle.
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyL])
    ));
    let before_reimport = session.snapshot().expect("kit snapshot").preview.revision;
    assert!(expect_applied(session.import(&source)));
    let reimported = session.snapshot().expect("kit snapshot");
    assert_eq!(reimported.preview.pose, SettingsKitPose::Idle);
    assert!(reimported.preview.pressed.is_empty());
    assert_ne!(
        reimported.preview.revision, before_reimport,
        "a new import never reuses the previous image key"
    );
    assert_eq!(
        reimported.preview.pose_image.as_ref(),
        picture_bytes(&source, "idle").as_slice()
    );
}

#[test]
fn kit_archive_import_reports_art_warnings_and_a_refused_import_keeps_the_kit() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source, SMALL_CANVAS, false);
    let archive = base.path().join("mochi.bckit");
    let folder_kit = Kit::from_folder(&source).expect("valid kit folder");
    std::fs::write(&archive, folder_kit.to_archive().expect("kit archive"))
        .expect("write kit archive");
    let mut session = KitSession::default();

    assert!(expect_applied(session.import(&archive)));
    let imported = session.snapshot().expect("imported kit snapshot");
    assert!(
        imported.info.warnings.iter().any(|warning| matches!(
            warning,
            SettingsKitWarning::LowResolution {
                width: SMALL_CANVAS,
                height: SMALL_CANVAS,
                ..
            }
        )),
        "64 px pictures warn about resolution"
    );
    assert!(
        imported
            .info
            .warnings
            .iter()
            .any(|warning| matches!(warning, SettingsKitWarning::MissingAlphaChannel { .. })),
        "RGB pictures warn about the missing alpha channel"
    );
    assert_eq!(imported.info.warnings.len(), 8);
    assert_eq!(
        imported.preview.pose_image.as_ref(),
        picture_bytes(&source, "idle").as_slice()
    );

    import_refusal(
        &mut session,
        &base.path().join("missing-kit"),
        SettingsKitFailure::SourceUnreadable,
        "kit_io_error",
    );

    let incomplete = base.path().join("incomplete-kit");
    std::fs::create_dir_all(incomplete.join("poses")).expect("create incomplete kit");
    std::fs::copy(source.join("kit.json"), incomplete.join("kit.json")).expect("copy manifest");
    import_refusal(
        &mut session,
        &incomplete,
        SettingsKitFailure::PictureMissing,
        "kit_reference_missing",
    );

    let garbage = base.path().join("garbage.bckit");
    std::fs::write(&garbage, b"not an archive").expect("write garbage");
    import_refusal(
        &mut session,
        &garbage,
        SettingsKitFailure::ArchiveInvalid,
        "kit_archive_invalid",
    );

    let bad_manifest = base.path().join("bad-manifest-kit");
    std::fs::create_dir_all(&bad_manifest).expect("create bad kit");
    std::fs::write(bad_manifest.join("kit.json"), b"{ not json").expect("write bad manifest");
    import_refusal(
        &mut session,
        &bad_manifest,
        SettingsKitFailure::ManifestInvalid,
        "kit_json_invalid",
    );

    assert_eq!(
        session.snapshot(),
        Some(imported),
        "a refused import must keep the kit the user can still preview"
    );
}

#[test]
fn clearing_the_active_kit_returns_the_session_to_no_kit() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source, CLEAN_CANVAS, true);
    let mut session = KitSession::default();

    assert!(
        !expect_applied(session.clear()),
        "clearing an empty session changes nothing"
    );
    assert!(session.active_kit().is_none());
    assert!(session.snapshot().is_none());

    assert!(expect_applied(session.import(&source)));
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyA])
    ));
    let before_clear = session.snapshot().expect("kit snapshot").preview.revision;

    assert!(
        expect_applied(session.clear()),
        "clear removes the active kit"
    );
    assert!(session.active_kit().is_none());
    assert!(session.snapshot().is_none());
    let (error, log_reason) =
        expect_refusal(session.set_preview_inputs(vec![SettingsKitTestInput::KeyW]));
    assert_eq!(error.code(), SettingsErrorCode::KitUnavailable);
    assert_eq!(error.kit_failure(), None);
    assert_eq!(log_reason, "kit_not_loaded");

    assert!(
        !expect_applied(session.clear()),
        "a second clear has nothing left to clear"
    );

    assert!(expect_applied(session.import(&source)));
    let reimported = session.snapshot().expect("reimported kit snapshot");
    assert_eq!(reimported.info.name, "Mochi");
    assert_eq!(reimported.preview.pose, SettingsKitPose::Idle);
    assert!(reimported.preview.pressed.is_empty());
    assert!(
        reimported.preview.revision > before_clear,
        "a new import after a clear never reuses the previous image key"
    );
}
