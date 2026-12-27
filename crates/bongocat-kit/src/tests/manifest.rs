use crate::schema::parse_manifest_json;
use crate::*;

fn manifest_json(manifest: &KitManifest) -> serde_json::Value {
    serde_json::to_value(manifest).unwrap()
}

#[test]
fn manifest_round_trips_and_reports_references() {
    let mut manifest = super::test_manifest();
    manifest.author = Some("Sugar".to_owned());
    manifest.description = Some("Orange cat with a white chest".to_owned());
    manifest.poses.blink = Some("poses/blink.png".to_owned());
    manifest.input.keyboard.size = KeyboardSize::Full;
    manifest.input.keyboard.show_function_row = true;
    manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/mouse.png".to_owned());
    manifest.input.style = InputStyle::from_theme(InputTheme::Retro);
    manifest
        .input
        .mapping
        .overrides
        .insert(KeyCode::KeyL, PawSide::Left);
    manifest.validate().unwrap();
    let json = serde_json::to_string_pretty(&manifest).unwrap();
    let parsed: KitManifest = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, manifest);
    let references: Vec<String> = manifest.referenced_files().into_iter().collect();
    assert_eq!(
        references,
        vec![
            "input/keyboard.png",
            "input/mouse.png",
            "poses/blink.png",
            "poses/both-paws.png",
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
        ]
    );
    let roles: Vec<PoseRole> = manifest.pose_references().map(|(role, _)| role).collect();
    assert_eq!(
        roles,
        vec![
            PoseRole::Idle,
            PoseRole::LeftPaw,
            PoseRole::RightPaw,
            PoseRole::BothPaws,
            PoseRole::Blink,
        ]
    );
    assert!(!manifest.input.hides_input_layer());
    assert_eq!(manifest.schema_version, KIT_SCHEMA_VERSION);
    assert_eq!(PoseRole::Blink.name(), "blink");
    assert_eq!(PoseRole::MouthOpen.name(), "mouth_open");
    assert!(!PoseRole::Blink.is_required());
    assert!(PoseRole::Idle.is_required());
}

#[test]
fn manifest_name_metadata_and_version_are_validated() {
    for name in ["", " padded", "padded ", "tab\tname", "line\nname"] {
        let error = KitManifest::new(name, super::test_manifest().poses)
            .validate()
            .unwrap_err();
        assert_eq!(error.code, KitDiagnostic::KitNameInvalid, "name {name:?}");
    }
    for name in [
        "a".repeat(MAXIMUM_KIT_NAME_CHARS + 1),
        "😀".repeat(MAXIMUM_KIT_NAME_CHARS + 1),
    ] {
        let error = KitManifest::new(name, super::test_manifest().poses)
            .validate()
            .unwrap_err();
        assert_eq!(error.code, KitDiagnostic::KitNameInvalid);
    }
    KitManifest::new(
        "a".repeat(MAXIMUM_KIT_NAME_CHARS),
        super::test_manifest().poses,
    )
    .validate()
    .unwrap();

    let mut manifest = super::test_manifest();
    manifest.author = Some(String::new());
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitManifestInvalid
    );
    manifest.author = Some("x".repeat(MAXIMUM_AUTHOR_CHARS + 1));
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitManifestInvalid
    );
    manifest.author = Some("Sugar".to_owned());
    manifest.validate().unwrap();
    manifest.description = Some("d".repeat(MAXIMUM_DESCRIPTION_CHARS + 1));
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitManifestInvalid
    );
    manifest.description = Some("d".repeat(MAXIMUM_DESCRIPTION_CHARS));
    manifest.validate().unwrap();
    manifest.description = Some("line\nbreak".to_owned());
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitManifestInvalid
    );
    manifest.description = None;
    manifest.schema_version = 2;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitUnsupportedVersion
    );
}

#[test]
fn pose_and_picture_references_must_be_safe_png_paths() {
    let bad_paths = [
        "../escape.png",
        "/absolute.png",
        "C:/drive.png",
        "poses\\idle.png",
        "poses//idle.png",
        "./idle.png",
        "poses/./idle.png",
        "poses/../idle.png",
        "poses/CON.png",
        "poses/com1.png",
        ".hidden.png",
        "poses/idle.png.",
        "poses/id le.png",
        "",
    ];
    for bad in bad_paths {
        let mut manifest = super::test_manifest();
        manifest.poses.left_paw = bad.to_owned();
        assert_eq!(
            manifest.validate().unwrap_err().code,
            KitDiagnostic::KitReferenceInvalid,
            "path {bad:?}"
        );
    }
    for bad in ["poses/idle.jpg", "poses/idle", "poses/idle.webp"] {
        let mut manifest = super::test_manifest();
        manifest.poses.blink = Some(bad.to_owned());
        assert_eq!(
            manifest.validate().unwrap_err().code,
            KitDiagnostic::KitUnsupportedFormat,
            "path {bad:?}"
        );
    }
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.custom_picture = Some("input/keyboard.bmp".to_owned());
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitUnsupportedFormat
    );
    manifest.input.keyboard.custom_picture = Some("../keyboard.png".to_owned());
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitReferenceInvalid
    );
    manifest.input.keyboard.custom_picture = None;
    manifest.input.mouse.custom_picture = Some("input/mouse.PNG".to_owned());
    manifest.validate().unwrap();
    manifest.input.keyboard.visible = false;
    manifest.input.mouse.visible = false;
    assert!(manifest.input.hides_input_layer());
}

#[test]
fn out_of_range_input_fields_are_refused() {
    let mut manifest = super::test_manifest();
    manifest.input.style.glow_strength = 101;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitFieldOutOfRange
    );
    let mut manifest = super::test_manifest();
    manifest.input.mapping.split_x_percent = 5;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitFieldOutOfRange
    );
    let mut manifest = super::test_manifest();
    manifest.input.keyboard.placement.width_percent = 2;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitFieldOutOfRange
    );
    let mut manifest = super::test_manifest();
    manifest.input.mouse.placement.y_percent = 101;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitFieldOutOfRange
    );
    let mut manifest = super::test_manifest();
    manifest.input.style.opacity_percent = 0;
    assert_eq!(
        manifest.validate().unwrap_err().code,
        KitDiagnostic::KitFieldOutOfRange
    );
}

#[test]
fn json_parsing_reports_version_schema_and_size_errors() {
    let limits = KitLimits::default();
    let manifest = super::test_manifest();
    let bytes = serde_json::to_vec(&manifest).unwrap();
    assert_eq!(parse_manifest_json(&bytes, &limits).unwrap(), manifest);

    let mut value = manifest_json(&manifest);
    value["schema_version"] = serde_json::json!(2);
    value["future_field"] = serde_json::json!(true);
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitUnsupportedVersion
    );

    let mut value = manifest_json(&manifest);
    value.as_object_mut().unwrap().remove("schema_version");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["unknown"] = serde_json::json!(1);
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["input"]["style"]["theme"] = serde_json::json!("plaid");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["input"]["style"]["key_color"] = serde_json::json!("not-a-color");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["input"]["keyboard"]["size"] = serde_json::json!("100");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["poses"].as_object_mut().unwrap().remove("both_paws");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut value = manifest_json(&manifest);
    value["name"] = serde_json::json!(" ");
    assert_eq!(
        parse_manifest_json(&serde_json::to_vec(&value).unwrap(), &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitNameInvalid
    );

    assert_eq!(
        parse_manifest_json(b"{ not json", &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonInvalid
    );
    assert_eq!(
        parse_manifest_json(b"[]", &limits).unwrap_err().code,
        KitDiagnostic::KitJsonInvalid
    );

    let mut tiny = limits.clone();
    tiny.maximum_json_bytes = 16;
    assert_eq!(
        parse_manifest_json(&bytes, &tiny).unwrap_err().code,
        KitDiagnostic::KitJsonTooLarge
    );
}

#[test]
fn format_guide_example_parses() {
    let guide = include_str!("../../../../docs/kit-format.md");
    let start = guide.find("```json\n").expect("guide has a json block") + "```json\n".len();
    let rest = &guide[start..];
    let end = rest.find("\n```").expect("guide json block ends");
    let manifest = parse_manifest_json(&rest.as_bytes()[..end], &KitLimits::default())
        .expect("the example in docs/kit-format.md is valid");
    assert_eq!(manifest.name, "Mochi");
    assert_eq!(manifest.poses.blink.as_deref(), Some("poses/blink.png"));
    assert_eq!(manifest.input.keyboard.size, KeyboardSize::Sixty);
    assert_eq!(manifest.input.style.theme, InputTheme::Classic);
    assert_eq!(manifest.input.style.key_color, Rgba::rgb(0xf4, 0xf4, 0xf5));
    assert_eq!(manifest.input.style.background_color, Rgba::TRANSPARENT);
}
