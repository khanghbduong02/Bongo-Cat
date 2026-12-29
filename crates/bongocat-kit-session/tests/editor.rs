//! Editing the active kit's input configuration through the kit session.
//!
//! The editor patch changes style, keyboard layout, mouse visibility, placement
//! and paw split on the active kit while the pose pictures stay the same. These
//! tests cover the patched snapshot, the preview pose that can follow a layout
//! or split change, and the refusals that keep the active kit.

use bongocat_kit::{Kit, KitManifest, PoseSet};
use bongocat_kit_session::{KitCommandOutcome, KitSession};
use bongocat_ui_protocol::{
    SettingsError, SettingsErrorCode, SettingsKitEdit, SettingsKitFailure, SettingsKitKeyShape,
    SettingsKitKeyboardEdit, SettingsKitKeyboardSize, SettingsKitMouseEdit,
    SettingsKitPictureLayer, SettingsKitPlacement, SettingsKitPose, SettingsKitStyleEdit,
    SettingsKitTestInput, SettingsKitTheme,
};
use image::ImageEncoder;
use std::path::Path;
use tempfile::tempdir;

const CLEAN_CANVAS: u32 = 512;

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

fn encode_picture(width: u32, height: u32, red: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut image = image::RgbaImage::from_pixel(width, height, image::Rgba([red, 120, 80, 255]));
    image.put_pixel(0, 0, image::Rgba([red, 120, 80, 0]));
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .expect("encode RGBA PNG");
    bytes
}

fn write_kit_folder(root: &Path) {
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
                CLEAN_CANVAS,
                CLEAN_CANVAS,
                u8::try_from(index * 40).expect("index fits"),
            ),
        )
        .expect("write pose picture");
    }
}

fn picture_bytes(root: &Path, name: &str) -> Vec<u8> {
    std::fs::read(root.join("poses").join(format!("{name}.png"))).expect("read pose picture")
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

fn placement(x: u8, y: u8, width: u8) -> SettingsKitPlacement {
    SettingsKitPlacement {
        x_percent: x,
        y_percent: y,
        width_percent: width,
    }
}

#[test]
fn editing_the_active_kit_updates_the_snapshot_and_keeps_the_pictures() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let mut session = KitSession::default();

    let no_kit = session.update_input(&glow_edit(80));
    let (error, log_reason) = expect_refusal(no_kit);
    assert_eq!(error.code(), SettingsErrorCode::KitUnavailable);
    assert_eq!(log_reason, "kit_not_loaded");

    assert!(expect_applied(session.import(&source)));
    let imported = session.snapshot().expect("imported snapshot");
    let active = session.active_kit().expect("active kit");
    assert_eq!(imported.editor.style.theme, SettingsKitTheme::Classic);
    assert_eq!(imported.editor.style.key_color, [0xf4, 0xf4, 0xf5, 255]);
    assert_eq!(
        imported.editor.style.key_shape,
        SettingsKitKeyShape::Rounded
    );
    assert_eq!(imported.editor.style.glow_strength, 60);
    assert_eq!(imported.editor.style.size_percent, 100);
    assert_eq!(
        imported.editor.keyboard.size,
        SettingsKitKeyboardSize::Sixty
    );
    assert_eq!(imported.editor.keyboard.placement, placement(5, 48, 78));
    assert_eq!(imported.editor.mouse.placement, placement(84, 56, 13));
    assert!(imported.editor.keyboard.visible);
    assert!(imported.editor.mouse.visible);
    assert!(imported.editor.show_key_labels);
    assert_eq!(imported.editor.split_x_percent, 50);
    assert!(imported.editor.pin_wasd_left);

    // A style change replaces the kit Arc the overlay reads and keeps the
    // pose pictures and preview revision where they were.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        style: SettingsKitStyleEdit {
            glow_strength: Some(80),
            key_shape: Some(SettingsKitKeyShape::Pill),
            ..Default::default()
        },
        ..Default::default()
    })));
    let styled = session.snapshot().expect("styled snapshot");
    assert_eq!(styled.editor.style.glow_strength, 80);
    assert_eq!(styled.editor.style.key_shape, SettingsKitKeyShape::Pill);
    assert_eq!(styled.preview, imported.preview);
    assert_eq!(styled.info, imported.info);
    let styled_kit = session.active_kit().expect("styled kit");
    assert!(!std::sync::Arc::ptr_eq(&active, &styled_kit));
    assert_eq!(
        styled_kit.file("poses/idle.png"),
        active.file("poses/idle.png")
    );
    assert_eq!(styled_kit.manifest().input.style.glow_strength, 80);

    // A patch that changes nothing reports no change.
    assert!(
        !expect_applied(session.update_input(&SettingsKitEdit {
            style: SettingsKitStyleEdit {
                glow_strength: Some(80),
                ..Default::default()
            },
            ..Default::default()
        })),
        "a patch equal to the active input is not a change"
    );

    // A theme change applies that theme's whole preset.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        style: SettingsKitStyleEdit {
            theme: Some(SettingsKitTheme::Neon),
            ..Default::default()
        },
        ..Default::default()
    })));
    let themed = session.snapshot().expect("themed snapshot");
    let neon = bongocat_kit::InputStyle::from_theme(bongocat_kit::InputTheme::Neon);
    assert_eq!(themed.editor.style.theme, SettingsKitTheme::Neon);
    assert_eq!(themed.editor.style.glow_strength, neon.glow_strength);
    assert_eq!(themed.editor.style.key_shape, SettingsKitKeyShape::Pill);
    assert_eq!(themed.editor.style.key_color, [0x14, 0x12, 0x1f, 255]);

    // A custom color after the theme keeps the theme and overrides that field.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        style: SettingsKitStyleEdit {
            glow_color: Some([0x11, 0x22, 0x33, 0xff]),
            ..Default::default()
        },
        ..Default::default()
    })));
    let colored = session.snapshot().expect("colored snapshot");
    assert_eq!(colored.editor.style.theme, SettingsKitTheme::Neon);
    assert_eq!(colored.editor.style.glow_color, [0x11, 0x22, 0x33, 0xff]);
    assert_eq!(colored.editor.style.key_color, [0x14, 0x12, 0x1f, 255]);
}

#[test]
fn editing_the_split_line_and_layout_can_change_the_preview_pose() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let mut session = KitSession::default();
    assert!(expect_applied(session.import(&source)));
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyL])
    ));
    let right = session.snapshot().expect("right paw snapshot");
    assert_eq!(right.preview.pose, SettingsKitPose::RightPaw);
    assert_eq!(
        right.preview.pose_image.as_ref(),
        picture_bytes(&source, "right-paw").as_slice()
    );

    // L sits at about 68% of the 60% template; moving the split line to 80%
    // puts it on the left paw.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        split_x_percent: Some(80),
        ..Default::default()
    })));
    let left = session.snapshot().expect("left paw snapshot");
    assert_eq!(left.editor.split_x_percent, 80);
    assert_eq!(left.preview.pose, SettingsKitPose::LeftPaw);
    assert_eq!(
        left.preview.pressed,
        vec![SettingsKitTestInput::KeyL],
        "an edit keeps the test box pressed set"
    );
    assert_eq!(
        left.preview.pose_image.as_ref(),
        picture_bytes(&source, "left-paw").as_slice()
    );
    assert!(left.preview.revision > right.preview.revision);

    // D sits at about 28% of the 60% template. Unpinned, a 20% split line puts
    // it on the right paw; pinning WASD to the left paw moves it back.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        pin_wasd_left: Some(false),
        split_x_percent: Some(20),
        ..Default::default()
    })));
    assert!(expect_applied(
        session.set_preview_inputs(vec![SettingsKitTestInput::KeyD])
    ));
    let d_right_side = session.snapshot().expect("d snapshot");
    assert!(!d_right_side.editor.pin_wasd_left);
    assert_eq!(d_right_side.preview.pose, SettingsKitPose::RightPaw);
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        pin_wasd_left: Some(true),
        ..Default::default()
    })));
    let pinned = session.snapshot().expect("pinned snapshot");
    assert!(pinned.editor.pin_wasd_left);
    assert_eq!(pinned.preview.pose, SettingsKitPose::LeftPaw);

    // Keyboard layout changes show in the info and editor.
    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        keyboard: SettingsKitKeyboardEdit {
            visible: Some(false),
            size: Some(SettingsKitKeyboardSize::Full),
            show_function_row: Some(true),
            show_number_row: Some(false),
            gaming_cluster: Some(false),
            placement: Some(placement(2, 70, 60)),
        },
        mouse: SettingsKitMouseEdit {
            visible: Some(false),
            ..Default::default()
        },
        show_key_labels: Some(false),
        ..Default::default()
    })));
    let layout = session.snapshot().expect("layout snapshot");
    assert!(!layout.editor.keyboard.visible);
    assert!(!layout.info.keyboard_visible);
    assert!(!layout.editor.mouse.visible);
    assert!(!layout.info.mouse_visible);
    assert!(!layout.editor.show_key_labels);
    assert_eq!(layout.editor.keyboard.size, SettingsKitKeyboardSize::Full);
    assert!(layout.editor.keyboard.show_function_row);
    assert!(!layout.editor.keyboard.show_number_row);
    assert_eq!(layout.editor.keyboard.placement, placement(2, 70, 60));
    assert_eq!(
        layout.info.keyboard_size,
        bongocat_ui_protocol::SettingsKitKeyboardSize::Full
    );
    assert_eq!(
        layout.preview.pose,
        SettingsKitPose::LeftPaw,
        "a hidden keyboard still lets the pressed set select a pose"
    );
}

#[test]
fn edits_that_leave_the_canvas_or_break_a_range_are_refused_and_keep_the_kit() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let mut session = KitSession::default();
    assert!(expect_applied(session.import(&source)));
    let imported = session.snapshot().expect("imported snapshot");
    let kit = session.active_kit().expect("active kit");

    let overflow = SettingsKitEdit {
        keyboard: SettingsKitKeyboardEdit {
            placement: Some(placement(40, 90, 60)),
            ..Default::default()
        },
        ..Default::default()
    };
    let (error, log_reason) = expect_refusal(session.update_input(&overflow));
    assert_eq!(error.code(), SettingsErrorCode::KitEditFailed);
    assert_eq!(error.kit_failure(), None);
    assert_eq!(log_reason, "kit_field_out_of_range");
    assert_eq!(session.snapshot(), Some(imported.clone()));
    assert!(std::sync::Arc::ptr_eq(
        &session.active_kit().expect("active kit"),
        &kit
    ));

    let invalid_edits = [
        glow_edit(101),
        SettingsKitEdit {
            style: SettingsKitStyleEdit {
                opacity_percent: Some(0),
                ..Default::default()
            },
            ..Default::default()
        },
        SettingsKitEdit {
            style: SettingsKitStyleEdit {
                size_percent: Some(24),
                ..Default::default()
            },
            ..Default::default()
        },
        SettingsKitEdit {
            split_x_percent: Some(9),
            ..Default::default()
        },
        SettingsKitEdit {
            mouse: SettingsKitMouseEdit {
                placement: Some(placement(95, 90, 20)),
                ..Default::default()
            },
            ..Default::default()
        },
    ];
    for invalid in invalid_edits {
        let (error, log_reason) = expect_refusal(session.update_input(&invalid));
        assert_eq!(error.code(), SettingsErrorCode::KitEditFailed);
        assert_eq!(log_reason, "kit_field_out_of_range");
        assert_eq!(session.snapshot(), Some(imported.clone()));
    }
}

#[test]
fn edits_stay_inside_a_kit_with_custom_pictures_and_mapping_overrides() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("custom-kit");
    let mut manifest = KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    );
    manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/mouse.png".to_owned());
    manifest
        .input
        .mapping
        .overrides
        .insert(bongocat_kit::KeyCode::KeyL, bongocat_kit::PawSide::Left);
    std::fs::create_dir_all(source.join("poses")).expect("create poses");
    std::fs::create_dir_all(source.join("input")).expect("create input");
    std::fs::write(
        source.join("kit.json"),
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write kit.json");
    for (index, name) in ["idle", "left-paw", "right-paw", "both-paws"]
        .into_iter()
        .enumerate()
    {
        std::fs::write(
            source.join("poses").join(format!("{name}.png")),
            encode_picture(
                CLEAN_CANVAS,
                CLEAN_CANVAS,
                u8::try_from(index).expect("index fits") * 40,
            ),
        )
        .expect("write pose");
    }
    std::fs::write(
        source.join("input/keyboard.png"),
        encode_picture(512, 171, 10),
    )
    .expect("write keyboard picture");
    std::fs::write(source.join("input/mouse.png"), encode_picture(100, 140, 20))
        .expect("write mouse picture");

    let mut session = KitSession::default();
    assert!(expect_applied(session.import(&source)));
    let before = session.active_kit().expect("active kit");
    assert_eq!(
        before.manifest().input.keyboard.custom_picture.as_deref(),
        Some("input/keyboard.png")
    );
    assert_eq!(
        before
            .manifest()
            .input
            .mapping
            .overrides
            .get(&bongocat_kit::KeyCode::KeyL),
        Some(&bongocat_kit::PawSide::Left)
    );

    assert!(expect_applied(session.update_input(&SettingsKitEdit {
        style: SettingsKitStyleEdit {
            theme: Some(SettingsKitTheme::Retro),
            background_color: Some([0x10, 0x20, 0x30, 0x40]),
            ..Default::default()
        },
        keyboard: SettingsKitKeyboardEdit {
            placement: Some(placement(10, 40, 60)),
            ..Default::default()
        },
        ..Default::default()
    })));
    let after = session.active_kit().expect("edited kit");
    assert_eq!(
        after.manifest().input.keyboard.custom_picture.as_deref(),
        Some("input/keyboard.png")
    );
    assert_eq!(
        after.manifest().input.mouse.custom_picture.as_deref(),
        Some("input/mouse.png")
    );
    assert_eq!(
        after
            .manifest()
            .input
            .mapping
            .overrides
            .get(&bongocat_kit::KeyCode::KeyL),
        Some(&bongocat_kit::PawSide::Left)
    );
    assert_eq!(
        after.manifest().input.style.theme,
        bongocat_kit::InputTheme::Retro
    );
    assert_eq!(
        after.manifest().input.style.background_color,
        bongocat_kit::Rgba::with_alpha(0x10, 0x20, 0x30, 0x40)
    );
    assert_eq!(after.file_count(), before.file_count());
    assert_eq!(
        after.file("input/keyboard.png"),
        before.file("input/keyboard.png")
    );
    assert_eq!(
        after.file("input/mouse.png"),
        before.file("input/mouse.png")
    );
    let snapshot = session.snapshot().expect("edited snapshot");
    assert_eq!(
        snapshot.editor.style.background_color,
        [0x10, 0x20, 0x30, 0x40]
    );
    assert_eq!(snapshot.editor.keyboard.placement, placement(10, 40, 60));
    let _ = Kit::from_folder(&source).expect("source folder still valid");
}

#[test]
fn custom_input_pictures_attach_replace_and_remove_through_the_session() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let mut session = KitSession::default();
    let picture = encode_picture(96, 32, 200);
    let picture_file = base.path().join("keyboard.png");
    std::fs::write(&picture_file, &picture).expect("write picture");
    let mouse_picture = encode_picture(40, 56, 120);
    let mouse_file = base.path().join("mouse.png");
    std::fs::write(&mouse_file, &mouse_picture).expect("write mouse picture");

    let no_kit = session.set_input_picture(SettingsKitPictureLayer::Keyboard, Some(&picture_file));
    let (error, reason) = expect_refusal(no_kit);
    assert_eq!(error.code(), SettingsErrorCode::KitUnavailable);
    assert_eq!(reason, "kit_not_loaded");

    session.import(&source);
    let before = session.snapshot().expect("snapshot");
    assert!(!before.editor.keyboard_custom_picture);
    assert!(!before.editor.mouse_custom_picture);
    let revision = before.preview.revision;

    assert!(expect_applied(session.set_input_picture(
        SettingsKitPictureLayer::Keyboard,
        Some(&picture_file)
    )));
    let after = session.snapshot().expect("snapshot");
    assert!(after.editor.keyboard_custom_picture);
    assert!(!after.editor.mouse_custom_picture);
    assert_eq!(
        after.preview.revision, revision,
        "the pose preview stays when only an input picture changes"
    );
    let kit = session.active_kit().expect("active kit");
    assert_eq!(kit.file("input/keyboard.png"), Some(picture.as_slice()));

    // The same picture again changes nothing.
    assert!(!expect_applied(session.set_input_picture(
        SettingsKitPictureLayer::Keyboard,
        Some(&picture_file)
    )));

    // Replace the keyboard picture and attach the mouse picture.
    let replacement = encode_picture(64, 24, 10);
    let replacement_file = base.path().join("keyboard-2.png");
    std::fs::write(&replacement_file, &replacement).expect("write replacement");
    assert!(expect_applied(session.set_input_picture(
        SettingsKitPictureLayer::Keyboard,
        Some(&replacement_file)
    )));
    assert!(expect_applied(session.set_input_picture(
        SettingsKitPictureLayer::Mouse,
        Some(&mouse_file)
    )));
    let kit = session.active_kit().expect("active kit");
    assert_eq!(kit.file("input/keyboard.png"), Some(replacement.as_slice()));
    assert_eq!(kit.file("input/mouse.png"), Some(mouse_picture.as_slice()));
    assert_eq!(kit.file_count(), 7);

    // Removing both drops the stored pictures and clears the flags.
    assert!(expect_applied(
        session.set_input_picture(SettingsKitPictureLayer::Keyboard, None)
    ));
    assert!(expect_applied(
        session.set_input_picture(SettingsKitPictureLayer::Mouse, None)
    ));
    assert!(!expect_applied(
        session.set_input_picture(SettingsKitPictureLayer::Mouse, None)
    ));
    let snapshot = session.snapshot().expect("snapshot");
    assert!(!snapshot.editor.keyboard_custom_picture);
    assert!(!snapshot.editor.mouse_custom_picture);
    let kit = session.active_kit().expect("active kit");
    assert!(kit.file("input/keyboard.png").is_none());
    assert!(kit.file("input/mouse.png").is_none());
    assert_eq!(kit.file_count(), 5);
}

#[test]
fn refused_input_pictures_keep_the_active_kit() {
    let base = tempdir().expect("temporary storage");
    let source = base.path().join("mochi-kit");
    write_kit_folder(&source);
    let mut session = KitSession::default();
    session.import(&source);
    let before = session.active_kit().expect("active kit");

    let not_png = base.path().join("notes.png");
    std::fs::write(&not_png, b"not a png").expect("write bad picture");
    let (error, reason) = expect_refusal(
        session.set_input_picture(SettingsKitPictureLayer::Keyboard, Some(&not_png)),
    );
    assert_eq!(error.code(), SettingsErrorCode::KitImportFailed);
    assert_eq!(
        error.kit_failure(),
        Some(SettingsKitFailure::PictureInvalid)
    );
    assert_eq!(reason, "kit_image_invalid_png");

    let missing = base.path().join("missing.png");
    let (error, reason) =
        expect_refusal(session.set_input_picture(SettingsKitPictureLayer::Mouse, Some(&missing)));
    assert_eq!(
        error.kit_failure(),
        Some(SettingsKitFailure::SourceUnreadable)
    );
    assert_eq!(reason, "kit_io_error");

    let folder = base.path().join("folder.png");
    std::fs::create_dir_all(&folder).expect("create folder");
    let (error, _) =
        expect_refusal(session.set_input_picture(SettingsKitPictureLayer::Mouse, Some(&folder)));
    assert_eq!(
        error.kit_failure(),
        Some(SettingsKitFailure::PictureInvalid)
    );

    let after = session.active_kit().expect("active kit");
    assert_eq!(after.as_ref(), before.as_ref());
    let snapshot = session.snapshot().expect("snapshot");
    assert!(!snapshot.editor.keyboard_custom_picture);
    assert!(!snapshot.editor.mouse_custom_picture);
}
