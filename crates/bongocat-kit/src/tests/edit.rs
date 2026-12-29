use crate::*;
use tempfile::tempdir;

fn edited_input() -> InputConfig {
    InputConfig {
        style: InputStyle::from_theme(InputTheme::Neon),
        keyboard: KeyboardLayout {
            visible: true,
            size: KeyboardSize::Tenkeyless,
            show_function_row: true,
            show_number_row: true,
            gaming_cluster: false,
            custom_picture: None,
            placement: Placement::new(10, 20, 50),
        },
        mouse: MouseLayout {
            visible: true,
            custom_picture: None,
            placement: Placement::new(80, 30, 12),
        },
        mapping: KeyMapping {
            split_x_percent: 65,
            pin_wasd_left: false,
            overrides: std::collections::BTreeMap::new(),
        },
        show_key_labels: false,
    }
}

#[test]
fn an_edited_input_config_updates_the_kit_and_reopens_from_archive() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let manifest = super::test_manifest();
    let pictures = super::pose_pictures(512, 512);
    super::write_kit_folder(&root, &manifest, &pictures);
    let kit = Kit::from_folder(&root).unwrap();

    let input = edited_input();
    let edited = kit.with_input(input.clone()).unwrap();
    assert_eq!(edited.manifest().input, input);
    assert_eq!(edited.manifest().name, kit.manifest().name);
    assert_eq!(edited.manifest().poses, kit.manifest().poses);
    assert_eq!(edited.canvas_size(), kit.canvas_size());
    assert_eq!(edited.warnings(), kit.warnings());
    assert_eq!(edited.file_count(), kit.file_count());
    for (reference, _) in &pictures {
        assert_eq!(edited.file(reference), kit.file(reference));
        assert_eq!(
            edited.image_info(reference),
            kit.image_info(reference),
            "{reference}"
        );
    }
    assert_eq!(
        edited.keyboard_geometry().zones(),
        KeyboardGeometry::from_layout(&input.keyboard).zones()
    );
    assert!(edited.keyboard_geometry().zones().len() > 61);
    let pressed: std::collections::BTreeSet<KitInput> =
        [KitInput::Key(KeyCode::KeyW)].into_iter().collect();
    assert_eq!(edited.resolve_pose(&pressed), Pose::LeftPaw);

    let archive = edited.to_archive().unwrap();
    let reopened = Kit::from_archive(&archive).unwrap();
    assert_eq!(reopened.manifest(), edited.manifest());
    assert_eq!(reopened.to_archive().unwrap(), archive);
}

#[test]
fn editing_preserves_custom_input_pictures_and_stored_files() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/mouse.png".to_owned());
    let mut pictures = super::pose_pictures(512, 512);
    pictures.push(("input/keyboard.png", super::encode_rgba(120, 40, true)));
    pictures.push(("input/mouse.png", super::encode_rgba(40, 56, true)));
    super::write_kit_folder(&root, &manifest, &pictures);
    let kit = Kit::from_folder(&root).unwrap();

    let mut input = edited_input();
    input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
    input.mouse.custom_picture = Some("input/mouse.png".to_owned());
    let edited = kit.with_input(input).unwrap();
    assert_eq!(edited.file_count(), kit.file_count());
    assert_eq!(
        edited.file("input/keyboard.png"),
        kit.file("input/keyboard.png")
    );
    assert_eq!(edited.file("input/mouse.png"), kit.file("input/mouse.png"));
    let archive = edited.to_archive().unwrap();
    let reopened = Kit::from_archive(&archive).unwrap();
    assert_eq!(reopened.manifest(), edited.manifest());
    assert!(
        reopened
            .manifest()
            .referenced_files()
            .contains("input/keyboard.png")
    );
    assert!(
        reopened
            .manifest()
            .referenced_files()
            .contains("input/mouse.png")
    );
}

#[test]
fn an_edit_that_leaves_the_canvas_or_is_out_of_range_is_refused() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("wide");
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.placement = Placement::new(10, 20, 50);
    manifest.input.mouse.placement = Placement::new(80, 30, 10);
    let wide: Vec<(&str, Vec<u8>)> = vec![
        ("poses/idle.png", super::encode_rgba(1024, 400, true)),
        ("poses/left-paw.png", super::encode_rgba(1024, 400, true)),
        ("poses/right-paw.png", super::encode_rgba(1024, 400, true)),
        ("poses/both-paws.png", super::encode_rgba(1024, 400, true)),
    ];
    super::write_kit_folder(&root, &manifest, &wide);
    let kit = Kit::from_folder(&root).unwrap();

    let mut keyboard_overflow = kit.manifest().input.clone();
    keyboard_overflow.keyboard.placement = Placement::new(50, 70, 60);
    let error = kit.with_input(keyboard_overflow).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
    assert!(
        error.detail.contains("input.keyboard.placement"),
        "{}",
        error.detail
    );

    let mut mouse_overflow = kit.manifest().input.clone();
    mouse_overflow.mouse.placement = Placement::new(90, 60, 30);
    let error = kit.with_input(mouse_overflow).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
    assert!(
        error.detail.contains("input.mouse.placement"),
        "{}",
        error.detail
    );

    // Hidden layers are not drawn, so their placement does not have to fit.
    let mut hidden = kit.manifest().input.clone();
    hidden.keyboard.visible = false;
    hidden.mouse.visible = false;
    hidden.keyboard.placement = Placement::new(90, 90, 90);
    hidden.mouse.placement = Placement::new(90, 90, 90);
    let hidden_kit = kit.with_input(hidden).unwrap();
    assert!(hidden_kit.manifest().input.hides_input_layer());

    let mutations: [fn(&mut InputConfig); 7] = [
        |input| input.style.glow_strength = 101,
        |input| input.style.key_gap_percent = 51,
        |input| input.style.corner_roundness_percent = 51,
        |input| input.style.opacity_percent = 0,
        |input| input.style.size_percent = 24,
        |input| input.mapping.split_x_percent = 9,
        |input| input.keyboard.placement.width_percent = 4,
    ];
    for mutate in mutations {
        let mut input = kit.manifest().input.clone();
        mutate(&mut input);
        let error = kit.with_input(input).unwrap_err();
        assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
    }

    // Refused edits leave the original kit unchanged.
    assert_eq!(kit.manifest().input, manifest.input);
}
