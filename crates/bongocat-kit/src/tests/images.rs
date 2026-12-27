use crate::images::{image_warnings, inspect_png};
use crate::*;

#[test]
fn png_inspection_reports_size_alpha_and_transparency() {
    let transparent = super::encode_rgba(64, 48, true);
    let info = inspect_png(&transparent, 4096, "poses/idle.png").unwrap();
    assert_eq!(
        info,
        ImageInfo {
            width: 64,
            height: 48,
            has_alpha_channel: true,
            uses_transparency: true,
        }
    );
    let opaque_rgba = super::encode_rgba(32, 32, false);
    let info = inspect_png(&opaque_rgba, 4096, "poses/idle.png").unwrap();
    assert!(info.has_alpha_channel);
    assert!(!info.uses_transparency);
    let rgb = super::encode_rgb(32, 32);
    let info = inspect_png(&rgb, 4096, "poses/idle.png").unwrap();
    assert!(!info.has_alpha_channel);
    assert!(!info.uses_transparency);
}

#[test]
fn invalid_or_oversized_pngs_are_refused() {
    let png = super::encode_rgba(64, 64, true);
    let error = inspect_png(b"not a png", 4096, "poses/idle.png").unwrap_err();
    assert_eq!(error.code, KitDiagnostic::KitImageInvalidPng);
    assert_eq!(error.resource.as_deref(), Some("poses/idle.png"));
    let signature_only = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];
    assert_eq!(
        inspect_png(&signature_only, 4096, "poses/idle.png")
            .unwrap_err()
            .code,
        KitDiagnostic::KitImageInvalidPng
    );
    assert_eq!(
        inspect_png(&png, 32, "poses/idle.png").unwrap_err().code,
        KitDiagnostic::KitImageDimensionExceeded
    );
    inspect_png(&png, 64, "poses/idle.png").unwrap();
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(data);
    let mut crc_input = Vec::from(*kind);
    crc_input.extend_from_slice(data);
    chunk.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    chunk
}

#[test]
fn oversized_png_header_is_refused_before_decode() {
    let mut header = Vec::from([0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&100_000_u32.to_be_bytes());
    ihdr.extend_from_slice(&100_000_u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    header.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    header.extend_from_slice(&png_chunk(
        b"IDAT",
        &[0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01],
    ));
    header.extend_from_slice(&png_chunk(b"IEND", &[]));
    let error = inspect_png(&header, 4096, "poses/idle.png").unwrap_err();
    assert_eq!(
        error.code,
        KitDiagnostic::KitImageDimensionExceeded,
        "{}",
        error.detail
    );
    assert_eq!(error.resource.as_deref(), Some("poses/idle.png"));
}

#[test]
fn warnings_are_non_blocking_art_advice() {
    let small = inspect_png(&super::encode_rgba(300, 300, true), 4096, "poses/idle.png").unwrap();
    let warnings = image_warnings("poses/idle.png", &small, MINIMUM_RECOMMENDED_POSE_DIMENSION);
    assert_eq!(
        warnings,
        vec![KitWarning::LowResolution {
            file: "poses/idle.png".to_owned(),
            width: 300,
            height: 300,
        }]
    );
    assert_eq!(warnings[0].code(), "low_resolution");
    assert_eq!(warnings[0].file(), "poses/idle.png");

    let opaque_rgba =
        inspect_png(&super::encode_rgba(512, 512, false), 4096, "poses/idle.png").unwrap();
    let warnings = image_warnings(
        "poses/idle.png",
        &opaque_rgba,
        MINIMUM_RECOMMENDED_POSE_DIMENSION,
    );
    assert_eq!(
        warnings,
        vec![KitWarning::FullyOpaque {
            file: "poses/idle.png".to_owned(),
        }]
    );
    assert_eq!(warnings[0].code(), "fully_opaque");

    let rgb = inspect_png(&super::encode_rgb(512, 512), 4096, "poses/idle.png").unwrap();
    let warnings = image_warnings("poses/idle.png", &rgb, MINIMUM_RECOMMENDED_POSE_DIMENSION);
    assert_eq!(
        warnings,
        vec![KitWarning::MissingAlphaChannel {
            file: "poses/idle.png".to_owned(),
        }]
    );
    assert_eq!(warnings[0].code(), "missing_alpha_channel");

    let good = inspect_png(&super::encode_rgba(512, 512, true), 4096, "poses/idle.png").unwrap();
    assert!(image_warnings("poses/idle.png", &good, MINIMUM_RECOMMENDED_POSE_DIMENSION).is_empty());
    assert_eq!(RECOMMENDED_POSE_DIMENSION, 1024);
    assert_eq!(MINIMUM_RECOMMENDED_POSE_DIMENSION, 512);
    assert_eq!(MINIMUM_RECOMMENDED_INPUT_DIMENSION, 256);
}
