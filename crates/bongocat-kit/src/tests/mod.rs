mod archive;
mod edit;
mod images;
mod layout;
mod manifest;
mod mapping;
mod pictures;
mod style;

use crate::{KitManifest, PoseSet};
use image::ImageEncoder;
use std::fs;
use std::path::Path;

pub(super) fn encode_rgba(width: u32, height: u32, transparent: bool) -> Vec<u8> {
    let mut image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 120, 80, 255]));
    if transparent {
        image.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    }
    let mut bytes = Vec::new();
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

pub(super) fn encode_rgb(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(width, height, image::Rgb([200, 120, 80]));
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .expect("encode RGB PNG");
    bytes
}

pub(super) fn test_manifest() -> KitManifest {
    KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    )
}

pub(super) fn pose_pictures(width: u32, height: u32) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("poses/idle.png", encode_rgba(width, height, true)),
        ("poses/left-paw.png", encode_rgba(width, height, true)),
        ("poses/right-paw.png", encode_rgba(width, height, true)),
        ("poses/both-paws.png", encode_rgba(width, height, true)),
    ]
}

pub(super) fn write_kit_folder(root: &Path, manifest: &KitManifest, pictures: &[(&str, Vec<u8>)]) {
    fs::create_dir_all(root).expect("create kit folder");
    fs::write(
        root.join("kit.json"),
        serde_json::to_vec_pretty(manifest).expect("encode manifest"),
    )
    .expect("write kit.json");
    for (reference, bytes) in pictures {
        let path = root.join(reference);
        fs::create_dir_all(path.parent().expect("picture parent")).expect("create picture folder");
        fs::write(path, bytes).expect("write picture");
    }
}
