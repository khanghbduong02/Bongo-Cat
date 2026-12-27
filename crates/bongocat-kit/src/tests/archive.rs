use crate::*;
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, System, ZipArchive, ZipWriter};

fn archive_names(bytes: &[u8]) -> Vec<String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("open archive");
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("archive entry");
        let name = entry.name().expect("entry name").into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).expect("read entry");
        assert!(!data.is_empty());
        names.push(name);
    }
    names
}

fn replace_all(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut patched = bytes.to_vec();
    let mut replaced = 0;
    let mut index = 0;
    while index + from.len() <= patched.len() {
        if &patched[index..index + from.len()] == from {
            patched[index..index + to.len()].copy_from_slice(to);
            replaced += 1;
            index += from.len();
        } else {
            index += 1;
        }
    }
    assert!(
        replaced >= 2,
        "expected local and central names, got {replaced}"
    );
    patched
}

fn raw_archive(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data, mode) in entries {
        let mut options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .system(System::Unix);
        if let Some(mode) = mode {
            options = options.external_attributes(mode << 16);
        }
        writer.start_file(*name, options).expect("start entry");
        writer.write_all(data).expect("write entry");
    }
    writer.finish().expect("finish archive").into_inner()
}

#[test]
fn a_valid_folder_imports_and_saves_as_a_deterministic_archive() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let manifest = super::test_manifest();
    let pictures = super::pose_pictures(512, 512);
    super::write_kit_folder(&root, &manifest, &pictures);
    std::fs::write(root.join("notes.txt"), b"keep out").unwrap();

    let kit = Kit::from_folder(&root).unwrap();
    assert_eq!(kit.manifest(), &manifest);
    assert!(kit.warnings().is_empty());
    assert_eq!(kit.canvas_size(), (512, 512));
    assert_eq!(kit.canvas_aspect(), 1.0);
    assert_eq!(kit.file_count(), 5);
    assert_eq!(kit.file("notes.txt"), None);
    assert_eq!(kit.image_info("poses/idle.png").unwrap().width, 512);
    assert_eq!(kit.file("poses/idle.png"), Some(pictures[0].1.as_slice()));
    assert!(kit.file("kit.json").is_some());

    let geometry = kit.keyboard_geometry();
    assert_eq!(geometry.size, KeyboardSize::Sixty);
    assert_eq!(geometry.zones().len(), 61);
    let keyboard_rect = kit.keyboard_rect();
    assert!((keyboard_rect.x - 0.05).abs() < 1e-6);
    assert!((keyboard_rect.y - 0.48).abs() < 1e-6);
    assert!((keyboard_rect.width - 0.78).abs() < 1e-6);
    assert!((keyboard_rect.height - 0.26).abs() < 1e-6);
    let mouse_rect = kit.mouse_rect();
    assert!((mouse_rect.x - 0.84).abs() < 1e-6);
    assert!((mouse_rect.width - 0.13).abs() < 1e-6);
    assert!((mouse_rect.height - 0.13 * 1.4).abs() < 1e-4);

    let pressed: BTreeSet<KitInput> = [KitInput::Key(KeyCode::KeyW), KitInput::Key(KeyCode::KeyP)]
        .into_iter()
        .collect();
    assert_eq!(kit.resolve_pose(&pressed), Pose::BothPaws);
    assert_eq!(kit.resolve_pose(&BTreeSet::new()), Pose::Idle);

    let first = kit.to_archive().unwrap();
    let second = kit.to_archive().unwrap();
    assert_eq!(first, second);
    assert_eq!(
        archive_names(&first),
        vec![
            "kit.json",
            "poses/both-paws.png",
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
        ]
    );
    let reopened = Kit::from_archive(&first).unwrap();
    assert_eq!(reopened.manifest(), kit.manifest());
    assert_eq!(reopened.warnings(), kit.warnings());
    assert_eq!(
        reopened.image_info("poses/idle.png"),
        kit.image_info("poses/idle.png")
    );
    assert_eq!(reopened.file("poses/idle.png"), kit.file("poses/idle.png"));
    assert_eq!(reopened.to_archive().unwrap(), first);
    assert!(
        String::from_utf8_lossy(reopened.file("kit.json").unwrap())
            .contains("\"schema_version\": 1")
    );
}

#[test]
fn optional_poses_and_input_pictures_are_validated_archived_and_warned() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let mut manifest = super::test_manifest();
    manifest.poses.blink = Some("poses/blink.png".to_owned());
    manifest.input.keyboard.size = KeyboardSize::Full;
    manifest.input.keyboard.show_function_row = true;
    manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
    manifest.input.mouse.custom_picture = Some("input/mouse.png".to_owned());
    manifest.input.keyboard.visible = false;
    manifest.input.mouse.visible = false;
    assert!(manifest.input.hides_input_layer());
    let mut pictures = super::pose_pictures(512, 512);
    pictures.push(("poses/blink.png", super::encode_rgba(512, 512, true)));
    pictures.push(("input/keyboard.png", super::encode_rgba(120, 40, true)));
    pictures.push(("input/mouse.png", super::encode_rgb(40, 56)));
    super::write_kit_folder(&root, &manifest, &pictures);

    let kit = Kit::from_folder(&root).unwrap();
    assert_eq!(kit.file_count(), 8);
    let codes: Vec<(String, &str)> = kit
        .warnings()
        .iter()
        .map(|warning| (warning.file().to_owned(), warning.code()))
        .collect();
    assert_eq!(
        codes,
        vec![
            ("input/keyboard.png".to_owned(), "low_resolution"),
            ("input/mouse.png".to_owned(), "low_resolution"),
            ("input/mouse.png".to_owned(), "missing_alpha_channel"),
        ]
    );
    let archive = kit.to_archive().unwrap();
    let names = archive_names(&archive);
    assert_eq!(names.len(), 8);
    assert!(names.contains(&"input/keyboard.png".to_owned()));
    assert!(names.contains(&"poses/blink.png".to_owned()));
    let reopened = Kit::from_archive(&archive).unwrap();
    assert_eq!(reopened.manifest(), kit.manifest());
    assert_eq!(reopened.warnings(), kit.warnings());
    assert_eq!(reopened.keyboard_geometry().zones().len(), 104);
}

#[test]
fn art_warnings_do_not_block_import() {
    let directory = tempdir().unwrap();
    let manifest = super::test_manifest();

    let small_root = directory.path().join("small");
    let pictures = super::pose_pictures(64, 64);
    super::write_kit_folder(&small_root, &manifest, &pictures);
    let kit = Kit::from_folder(&small_root).unwrap();
    assert_eq!(kit.warnings().len(), 4);
    assert!(kit.warnings().iter().all(|w| w.code() == "low_resolution"));

    let opaque_root = directory.path().join("opaque");
    let opaque: Vec<(&str, Vec<u8>)> = vec![
        ("poses/idle.png", super::encode_rgb(600, 600)),
        ("poses/left-paw.png", super::encode_rgb(600, 600)),
        ("poses/right-paw.png", super::encode_rgb(600, 600)),
        ("poses/both-paws.png", super::encode_rgb(600, 600)),
    ];
    super::write_kit_folder(&opaque_root, &manifest, &opaque);
    let kit = Kit::from_folder(&opaque_root).unwrap();
    assert_eq!(kit.warnings().len(), 4);
    assert!(
        kit.warnings()
            .iter()
            .all(|w| w.code() == "missing_alpha_channel")
    );

    let opaque_rgba_root = directory.path().join("opaque-rgba");
    let opaque_rgba: Vec<(&str, Vec<u8>)> = vec![
        ("poses/idle.png", super::encode_rgba(600, 600, false)),
        ("poses/left-paw.png", super::encode_rgba(600, 600, false)),
        ("poses/right-paw.png", super::encode_rgba(600, 600, false)),
        ("poses/both-paws.png", super::encode_rgba(600, 600, false)),
    ];
    super::write_kit_folder(&opaque_rgba_root, &manifest, &opaque_rgba);
    let kit = Kit::from_folder(&opaque_rgba_root).unwrap();
    assert_eq!(kit.warnings().len(), 4);
    assert!(kit.warnings().iter().all(|w| w.code() == "fully_opaque"));
}

#[test]
fn folder_import_reports_missing_size_mismatch_and_limits() {
    let directory = tempdir().unwrap();
    let manifest = super::test_manifest();

    let missing_root = directory.path().join("missing");
    let mut pictures = super::pose_pictures(64, 64);
    pictures.retain(|(reference, _)| *reference != "poses/left-paw.png");
    super::write_kit_folder(&missing_root, &manifest, &pictures);
    let error = Kit::from_folder(&missing_root).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitReferenceMissing);
    assert_eq!(error.resource.as_deref(), Some("poses/left-paw.png"));

    let no_manifest = directory.path().join("no-manifest");
    std::fs::create_dir_all(&no_manifest).unwrap();
    let error = Kit::from_folder(&no_manifest).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitReferenceMissing);
    assert_eq!(error.resource.as_deref(), Some("kit.json"));

    assert_eq!(
        Kit::from_folder(&directory.path().join("absent"))
            .unwrap_err()
            .code,
        KitDiagnostic::KitIoError
    );

    let mismatch_root = directory.path().join("mismatch");
    let mut mismatch = super::pose_pictures(64, 64);
    mismatch[1].1 = super::encode_rgba(80, 64, true);
    super::write_kit_folder(&mismatch_root, &manifest, &mismatch);
    let error = Kit::from_folder(&mismatch_root).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitPoseSizeMismatch);
    assert_eq!(error.resource.as_deref(), Some("poses/left-paw.png"));

    let bad_png_root = directory.path().join("bad-png");
    let mut bad_png = super::pose_pictures(64, 64);
    bad_png[0].1 = b"not a png".to_vec();
    super::write_kit_folder(&bad_png_root, &manifest, &bad_png);
    assert_eq!(
        Kit::from_folder(&bad_png_root).unwrap_err().code,
        KitDiagnostic::KitImageInvalidPng
    );

    let future_root = directory.path().join("future");
    let mut future = manifest.clone();
    future.schema_version = 2;
    super::write_kit_folder(&future_root, &future, &super::pose_pictures(64, 64));
    assert_eq!(
        Kit::from_folder(&future_root).unwrap_err().code,
        KitDiagnostic::KitUnsupportedVersion
    );

    let valid_root = directory.path().join("valid");
    let valid_pictures = super::pose_pictures(64, 64);
    super::write_kit_folder(&valid_root, &manifest, &valid_pictures);
    let limits = KitLimits {
        maximum_file_bytes: 16,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_folder_with_limits(&valid_root, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitFileTooLarge
    );
    let limits = KitLimits {
        maximum_file_count: 3,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_folder_with_limits(&valid_root, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitFileCountExceeded
    );
    let limits = KitLimits {
        maximum_json_bytes: 10,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_folder_with_limits(&valid_root, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonTooLarge
    );
    let limits = KitLimits {
        maximum_image_dimension: 32,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_folder_with_limits(&valid_root, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitImageDimensionExceeded
    );
    let limits = KitLimits {
        maximum_package_bytes: 20,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_folder_with_limits(&valid_root, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitPackageSizeExceeded
    );
}

#[cfg(unix)]
#[test]
fn folder_import_rejects_symbolic_links() {
    use std::os::unix::fs::symlink;
    let directory = tempdir().unwrap();
    let manifest = super::test_manifest();
    let root = directory.path().join("linked");
    super::write_kit_folder(&root, &manifest, &super::pose_pictures(64, 64));
    let outside = directory.path().join("outside.png");
    std::fs::write(&outside, super::encode_rgba(64, 64, true)).unwrap();
    std::fs::remove_file(root.join("poses/left-paw.png")).unwrap();
    symlink(&outside, root.join("poses/left-paw.png")).unwrap();
    let error = Kit::from_folder(&root).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitReferenceSymlinkEscape);
    assert_eq!(error.resource.as_deref(), Some("poses/left-paw.png"));
}

#[test]
fn archive_import_rejects_unsafe_or_broken_archives() {
    let manifest = super::test_manifest();
    let manifest_json = serde_json::to_vec_pretty(&manifest).unwrap();
    let idle = super::encode_rgba(64, 64, true);

    assert_eq!(
        Kit::from_archive(b"not a zip at all").unwrap_err().code,
        KitDiagnostic::KitArchiveInvalid
    );

    let missing_manifest = raw_archive(&[("poses/idle.png", idle.as_slice(), None)]);
    let error = Kit::from_archive(&missing_manifest).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitReferenceMissing);
    assert_eq!(error.resource.as_deref(), Some("kit.json"));

    for bad_name in [
        "../evil.png",
        "/absolute.png",
        "poses\\idle.png",
        "poses/../idle.png",
        "C:/evil.png",
    ] {
        let bytes = raw_archive(&[
            ("kit.json", manifest_json.as_slice(), None),
            (bad_name, b"x".as_slice(), None),
        ]);
        let error = Kit::from_archive(&bytes).unwrap_err();
        assert_eq!(
            error.code,
            KitDiagnostic::KitArchivePathInvalid,
            "name {bad_name:?}"
        );
        assert_eq!(error.resource.as_deref(), Some(bad_name));
    }

    let symlink_archive = raw_archive(&[
        ("kit.json", manifest_json.as_slice(), None),
        ("poses/idle.png", idle.as_slice(), Some(0o120777)),
    ]);
    let error = Kit::from_archive(&symlink_archive).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitArchiveSymlinkUnsupported);
    assert_eq!(error.resource.as_deref(), Some("poses/idle.png"));

    let twin = raw_archive(&[
        ("kit.json", manifest_json.as_slice(), None),
        ("evil.txt", b"twin".as_slice(), None),
    ]);
    let patched = replace_all(&twin, b"evil.txt", b"kit.json");
    let error = Kit::from_archive(&patched).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitArchiveDuplicateEntry);
    assert_eq!(error.resource.as_deref(), Some("kit.json"));

    let mut zip64_marker = vec![0_u8; 22];
    zip64_marker[0..4].copy_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    zip64_marker[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
    assert_eq!(
        Kit::from_archive(&zip64_marker).unwrap_err().code,
        KitDiagnostic::KitArchiveInvalid
    );

    let only_manifest = raw_archive(&[("kit.json", manifest_json.as_slice(), None)]);
    let error = Kit::from_archive(&only_manifest).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitReferenceMissing);
    assert_eq!(error.resource.as_deref(), Some("poses/both-paws.png"));

    let mut future = manifest.clone();
    future.schema_version = 2;
    let future_json = serde_json::to_vec(&future).unwrap();
    let future_archive = raw_archive(&[("kit.json", future_json.as_slice(), None)]);
    assert_eq!(
        Kit::from_archive(&future_archive).unwrap_err().code,
        KitDiagnostic::KitUnsupportedVersion
    );
}

#[test]
fn layers_must_stay_inside_the_pose_canvas() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("wide");
    let manifest = super::test_manifest();
    let wide: Vec<(&str, Vec<u8>)> = vec![
        ("poses/idle.png", super::encode_rgba(1024, 400, true)),
        ("poses/left-paw.png", super::encode_rgba(1024, 400, true)),
        ("poses/right-paw.png", super::encode_rgba(1024, 400, true)),
        ("poses/both-paws.png", super::encode_rgba(1024, 400, true)),
    ];
    super::write_kit_folder(&root, &manifest, &wide);
    let error = Kit::from_folder(&root).unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitFieldOutOfRange);
    assert!(
        error.detail.contains("input.keyboard.placement"),
        "{}",
        error.detail
    );

    let mut adjusted = manifest.clone();
    adjusted.input.keyboard.placement = Placement::new(10, 20, 50);
    adjusted.input.mouse.placement = Placement::new(80, 30, 10);
    super::write_kit_folder(&root, &adjusted, &wide);
    let kit = Kit::from_folder(&root).unwrap();
    assert!(kit.keyboard_rect().bottom() <= 1.0);
    assert!(kit.mouse_rect().bottom() <= 1.0);

    let mut hidden = manifest;
    hidden.input.keyboard.visible = false;
    hidden.input.mouse.visible = false;
    super::write_kit_folder(&root, &hidden, &wide);
    Kit::from_folder(&root).unwrap();
}

#[test]
fn exported_archives_use_unix_regular_file_modes_on_every_host() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("kit");
    let manifest = super::test_manifest();
    super::write_kit_folder(&root, &manifest, &super::pose_pictures(64, 64));
    let archive = Kit::from_folder(&root).unwrap().to_archive().unwrap();
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    assert_eq!(zip.len(), 5);
    for index in 0..zip.len() {
        let entry = zip.by_index(index).unwrap();
        assert_eq!(
            entry.unix_mode(),
            Some(0o100644),
            "{}",
            entry.name().unwrap()
        );
    }
}

#[test]
fn archive_import_enforces_limits_and_ignores_extra_files_and_directories() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("kit");
    let manifest = super::test_manifest();
    let pictures = super::pose_pictures(64, 64);
    super::write_kit_folder(&root, &manifest, &pictures);
    let kit = Kit::from_folder(&root).unwrap();
    let archive = kit.to_archive().unwrap();

    let limits = KitLimits {
        maximum_file_count: 2,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitFileCountExceeded
    );
    let limits = KitLimits {
        maximum_json_bytes: 16,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitJsonTooLarge
    );
    let limits = KitLimits {
        maximum_file_bytes: 16,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitFileTooLarge
    );
    let limits = KitLimits {
        maximum_package_bytes: 64,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitPackageSizeExceeded
    );
    let limits = KitLimits {
        maximum_archive_bytes: 10,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitPackageSizeExceeded
    );
    let limits = KitLimits {
        maximum_image_dimension: 32,
        ..KitLimits::default()
    };
    assert_eq!(
        Kit::from_archive_with_limits(&archive, &limits)
            .unwrap_err()
            .code,
        KitDiagnostic::KitImageDimensionExceeded
    );

    let manifest_json = serde_json::to_vec_pretty(&manifest).unwrap();
    let extra = b"extra".to_vec();
    let mut entries: Vec<(&str, &[u8], Option<u32>)> = vec![
        ("kit.json", manifest_json.as_slice(), None),
        ("poses/", &[], Some(0o040755)),
        ("unused.txt", extra.as_slice(), None),
    ];
    for (reference, bytes) in &pictures {
        entries.push((reference, bytes.as_slice(), None));
    }
    let bytes = raw_archive(&entries);
    let reopened = Kit::from_archive(&bytes).unwrap();
    assert_eq!(reopened.manifest(), &manifest);
    assert_eq!(reopened.file_count(), 5);
    assert!(reopened.file("unused.txt").is_none());
    assert_eq!(reopened.warnings().len(), 4);
}

#[test]
fn opening_a_kit_chooses_the_folder_or_archive_reader_from_the_source() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("mochi");
    let manifest = super::test_manifest();
    let pictures = super::pose_pictures(512, 512);
    super::write_kit_folder(&root, &manifest, &pictures);

    let from_folder = Kit::open(&root).unwrap();
    assert_eq!(from_folder.manifest(), &manifest);
    assert!(
        from_folder.warnings().is_empty(),
        "a 512 px RGBA pose kit with transparent pixels has no art warnings"
    );

    let archive_path = directory.path().join("mochi.bckit");
    std::fs::write(&archive_path, from_folder.to_archive().unwrap()).unwrap();
    let from_archive = Kit::open(&archive_path).unwrap();
    assert_eq!(from_archive.manifest(), from_folder.manifest());
    assert_eq!(from_archive.warnings(), from_folder.warnings());
    assert_eq!(from_archive.file_count(), from_folder.file_count());
    for (reference, _) in &pictures {
        assert_eq!(
            from_archive.file(reference),
            from_folder.file(reference),
            "{reference} must survive the archive round trip"
        );
    }

    let missing = directory.path().join("missing");
    assert_eq!(
        Kit::open(&missing).unwrap_err().code,
        KitDiagnostic::KitIoError
    );
}

#[test]
fn opening_an_archive_refuses_a_file_larger_than_the_limit_before_reading() {
    let directory = tempdir().unwrap();
    let archive_path = directory.path().join("large.bckit");
    std::fs::write(&archive_path, vec![0_u8; 128]).unwrap();
    let limits = KitLimits {
        maximum_archive_bytes: 64,
        ..KitLimits::default()
    };
    let error = Kit::open_with_limits(&archive_path, &limits).expect_err("oversized archive");
    assert_eq!(error.code, KitDiagnostic::KitPackageSizeExceeded);
}
