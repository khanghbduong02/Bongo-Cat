use crate::*;
use tempfile::tempdir;

fn base_kit() -> Kit {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let manifest = super::test_manifest();
    let pictures = super::pose_pictures(512, 512);
    super::write_kit_folder(&root, &manifest, &pictures);
    Kit::from_folder(&root).unwrap()
}

fn is_custom(reference: &str) -> bool {
    reference == "input/keyboard.png" || reference == "input/mouse.png"
}

#[test]
fn attaching_a_keyboard_picture_stores_it_and_survives_the_archive() {
    let kit = base_kit();
    let picture = super::encode_rgba(120, 40, true);
    let edited = kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(&picture))
        .unwrap();
    assert_eq!(
        edited.manifest().input.keyboard.custom_picture.as_deref(),
        Some("input/keyboard.png")
    );
    assert!(edited.manifest().input.mouse.custom_picture.is_none());
    assert_eq!(edited.file("input/keyboard.png"), Some(picture.as_slice()));
    let info = edited
        .image_info("input/keyboard.png")
        .expect("picture info");
    assert_eq!((info.width, info.height), (120, 40));
    assert_eq!(edited.file_count(), kit.file_count() + 1);
    assert_eq!(edited.canvas_size(), kit.canvas_size());
    for (reference, _) in super::pose_pictures(512, 512) {
        assert_eq!(edited.file(reference), kit.file(reference));
        assert!(is_custom(reference) || !reference.starts_with("input/"));
    }
    let pressed: std::collections::BTreeSet<KitInput> =
        [KitInput::Key(KeyCode::KeyW)].into_iter().collect();
    assert_eq!(edited.resolve_pose(&pressed), Pose::LeftPaw);

    let archive = edited.to_archive().unwrap();
    let reopened = Kit::from_archive(&archive).unwrap();
    assert_eq!(reopened.manifest(), edited.manifest());
    assert_eq!(
        reopened.file("input/keyboard.png"),
        Some(picture.as_slice())
    );
    assert_eq!(reopened.to_archive().unwrap(), archive);

    let mouse = super::encode_rgba(40, 56, true);
    let both = edited
        .with_input_picture(InputPictureLayer::Mouse, Some(&mouse))
        .unwrap();
    assert_eq!(
        both.manifest().input.mouse.custom_picture.as_deref(),
        Some("input/mouse.png")
    );
    assert_eq!(both.file("input/mouse.png"), Some(mouse.as_slice()));
    assert_eq!(both.file("input/keyboard.png"), Some(picture.as_slice()));
}

#[test]
fn replacing_reuses_the_reference_unless_the_other_layer_shares_it() {
    let kit = base_kit();
    let first = super::encode_rgba(120, 40, true);
    let second = super::encode_rgba(90, 30, false);
    let once = kit
        .with_input_picture(InputPictureLayer::Mouse, Some(&first))
        .unwrap();
    let twice = once
        .with_input_picture(InputPictureLayer::Mouse, Some(&second))
        .unwrap();
    assert_eq!(
        twice.manifest().input.mouse.custom_picture.as_deref(),
        Some("input/mouse.png")
    );
    assert_eq!(twice.file("input/mouse.png"), Some(second.as_slice()));
    assert_eq!(twice.file_count(), once.file_count());

    // A folder kit where both layers point at one picture: replacing the
    // keyboard picture must not change the mouse picture's bytes.
    let directory = tempdir().unwrap();
    let root = directory.path().join("shared");
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.custom_picture = Some("input/shared.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/shared.png".to_owned());
    let mut pictures = super::pose_pictures(512, 512);
    let shared = super::encode_rgba(64, 64, true);
    pictures.push(("input/shared.png", shared.clone()));
    super::write_kit_folder(&root, &manifest, &pictures);
    let shared_kit = Kit::from_folder(&root).unwrap();
    let replaced = shared_kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(&second))
        .unwrap();
    let keyboard = replaced
        .manifest()
        .input
        .keyboard
        .custom_picture
        .clone()
        .expect("keyboard reference");
    assert_ne!(keyboard, "input/shared.png");
    assert_eq!(replaced.file(&keyboard), Some(second.as_slice()));
    assert_eq!(
        replaced.manifest().input.mouse.custom_picture.as_deref(),
        Some("input/shared.png")
    );
    assert_eq!(
        replaced.file("input/shared.png"),
        Some(shared.as_slice()),
        "the mouse picture stays untouched"
    );
}

#[test]
fn replacing_a_picture_that_is_also_a_pose_reference_keeps_the_pose() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("alias");
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.custom_picture = Some("poses/idle.png".to_owned());
    let pictures = super::pose_pictures(512, 512);
    let idle = pictures[0].1.clone();
    super::write_kit_folder(&root, &manifest, &pictures);
    let kit = Kit::from_folder(&root).unwrap();
    let replacement = super::encode_rgba(40, 20, true);
    let edited = kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(&replacement))
        .unwrap();
    assert_eq!(
        edited.manifest().input.keyboard.custom_picture.as_deref(),
        Some("input/keyboard.png")
    );
    assert_eq!(
        edited.file("poses/idle.png"),
        Some(idle.as_slice()),
        "the pose picture bytes stay"
    );
    assert_eq!(
        edited.file("input/keyboard.png"),
        Some(replacement.as_slice())
    );
}

#[test]
fn removing_a_custom_picture_drops_its_file_and_keeps_the_kit_valid() {
    let kit = base_kit();
    let picture = super::encode_rgba(120, 40, true);
    let attached = kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(&picture))
        .unwrap();
    let removed = attached
        .with_input_picture(InputPictureLayer::Keyboard, None)
        .unwrap();
    assert!(removed.manifest().input.keyboard.custom_picture.is_none());
    assert!(removed.file("input/keyboard.png").is_none());
    assert_eq!(removed.file_count(), kit.file_count());
    assert_eq!(removed.manifest(), kit.manifest());
    let archive = removed.to_archive().unwrap();
    let reopened = Kit::from_archive(&archive).unwrap();
    assert!(reopened.manifest().input.keyboard.custom_picture.is_none());

    // Removing from a kit without a custom picture changes nothing.
    let untouched = kit
        .with_input_picture(InputPictureLayer::Mouse, None)
        .unwrap();
    assert_eq!(untouched, kit);
}

#[test]
fn a_shared_picture_stays_while_the_other_layer_still_references_it() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("shared");
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.custom_picture = Some("input/shared.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/shared.png".to_owned());
    let mut pictures = super::pose_pictures(512, 512);
    pictures.push(("input/shared.png", super::encode_rgba(64, 64, true)));
    super::write_kit_folder(&root, &manifest, &pictures);
    let kit = Kit::from_folder(&root).unwrap();
    let removed = kit
        .with_input_picture(InputPictureLayer::Keyboard, None)
        .unwrap();
    assert!(removed.manifest().input.keyboard.custom_picture.is_none());
    assert!(removed.file("input/shared.png").is_some());
    let both_removed = removed
        .with_input_picture(InputPictureLayer::Mouse, None)
        .unwrap();
    assert!(both_removed.file("input/shared.png").is_none());
    assert_eq!(both_removed.file_count(), 5);
}

#[test]
fn invalid_pictures_are_refused_and_leave_the_kit_untouched() {
    let kit = base_kit();
    let not_a_png = kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(b"not a png"))
        .unwrap_err();
    assert_eq!(not_a_png.code, KitDiagnostic::KitImageInvalidPng);

    let too_wide = super::encode_rgba(KitLimits::default().maximum_image_dimension + 1, 1, true);
    let refused = kit
        .with_input_picture(InputPictureLayer::Mouse, Some(&too_wide))
        .unwrap_err();
    assert_eq!(refused.code, KitDiagnostic::KitImageDimensionExceeded);

    // Truncated PNG bytes fail the same way as garbage.
    let mut truncated = super::encode_rgba(16, 16, true);
    truncated.truncate(truncated.len() / 2);
    let broken = kit
        .with_input_picture(InputPictureLayer::Keyboard, Some(&truncated))
        .unwrap_err();
    assert_eq!(broken.code, KitDiagnostic::KitImageInvalidPng);

    assert!(kit.manifest().input.keyboard.custom_picture.is_none());
    assert!(kit.manifest().input.mouse.custom_picture.is_none());
    assert_eq!(kit.file_count(), 5);
}
