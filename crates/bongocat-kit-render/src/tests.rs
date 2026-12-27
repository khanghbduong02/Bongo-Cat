use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use bongocat_input::{
    GamepadButton, GamepadButtonKey, GamepadConnection, InputControl, MouseButton, PhysicalKey,
};
use bongocat_kit::{KeyCode, Kit, KitInput, KitManifest, Pose, PoseSet, Rgba};
use image::{ImageFormat, RgbaImage};

use crate::snapshot::render_size;
use crate::{
    PictureBitmap, PictureKitHandle, PictureLayer, PictureRenderer, PictureSnapshot, PixelRect,
    PreparedPicture, pressed_kit_inputs, render_picture,
};

fn pose_png_sized(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let mut image = RgbaImage::from_pixel(width, height, image::Rgba([0, 0, 0, 0]));
    for y in height * 3 / 8..height * 5 / 8 {
        for x in width * 3 / 8..width * 5 / 8 {
            image.put_pixel(x, y, image::Rgba(color));
        }
    }
    let mut bytes = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
        .expect("encode pose picture");
    bytes
}

fn write_png(path: &Path, image: &RgbaImage) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create picture folder");
    }
    image
        .save_with_format(path, ImageFormat::Png)
        .expect("write picture");
}

fn write_kit(root: &Path, customize: impl FnOnce(&mut KitManifest, &Path)) -> Kit {
    write_kit_sized(root, 128, 128, customize)
}

fn write_kit_sized(
    root: &Path,
    pose_width: u32,
    pose_height: u32,
    customize: impl FnOnce(&mut KitManifest, &Path),
) -> Kit {
    let mut manifest = KitManifest::new(
        "Mochi",
        PoseSet::required(
            "poses/idle.png",
            "poses/left-paw.png",
            "poses/right-paw.png",
            "poses/both-paws.png",
        ),
    );
    customize(&mut manifest, root);
    fs::create_dir_all(root.join("poses")).expect("create kit folder");
    fs::write(
        root.join("kit.json"),
        serde_json::to_vec_pretty(&manifest).expect("encode manifest"),
    )
    .expect("write manifest");
    for (name, color) in [
        ("idle", [240, 30, 30, 255]),
        ("left-paw", [30, 200, 30, 255]),
        ("right-paw", [30, 30, 220, 255]),
        ("both-paws", [230, 200, 20, 255]),
    ] {
        fs::write(
            root.join("poses").join(format!("{name}.png")),
            pose_png_sized(pose_width, pose_height, color),
        )
        .expect("write pose picture");
    }
    Kit::from_folder(root).expect("valid kit")
}

fn pixel(bitmap: &PictureBitmap, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * bitmap.width + x) * 4) as usize;
    [
        bitmap.pixels[index],
        bitmap.pixels[index + 1],
        bitmap.pixels[index + 2],
        bitmap.pixels[index + 3],
    ]
}

#[test]
fn held_controls_map_to_kit_inputs_and_respect_the_ignore_switches() {
    let controls = [
        InputControl::Key(PhysicalKey::from_hid_usage(0x04)),
        InputControl::Key(PhysicalKey::from_hid_usage(0x99)),
        InputControl::Mouse(MouseButton::Left),
        InputControl::Gamepad(GamepadButtonKey {
            connection: GamepadConnection {
                device_id: 1,
                generation: 2,
            },
            button: GamepadButton::South,
        }),
    ];
    let mapped = pressed_kit_inputs(&controls, false, false);
    assert_eq!(
        mapped,
        BTreeSet::from([
            KitInput::Key(KeyCode::KeyA),
            KitInput::Mouse(MouseButton::Left),
            KitInput::Gamepad(GamepadButton::South),
        ])
    );
    let ignoring = pressed_kit_inputs(&controls, true, true);
    assert_eq!(
        ignoring,
        BTreeSet::from([KitInput::Mouse(MouseButton::Left)])
    );
}

#[test]
fn the_shared_handle_publishes_and_clears_the_active_kit() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = Arc::new(write_kit(&base.path().join("kit"), |_, _| {}));
    let handle = PictureKitHandle::default();
    assert!(handle.current().is_none());
    handle.publish(Some(Arc::clone(&kit)));
    assert!(
        Arc::ptr_eq(&handle.current().expect("published kit"), &kit),
        "the overlay reads the same kit without cloning it"
    );
    let clone = handle.clone();
    handle.publish(None);
    assert!(clone.current().is_none());
}

#[test]
fn the_renderer_rebuilds_only_when_kit_pose_or_pressed_set_changes() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = Arc::new(write_kit(&base.path().join("kit"), |_, _| {}));
    let mut renderer = PictureRenderer::with_font(None);
    let empty = BTreeSet::new();
    assert!(!renderer.update(None, &empty));
    assert!(renderer.update(Some(Arc::clone(&kit)), &empty));
    assert_eq!(renderer.pose(), Some(Pose::Idle));
    assert_eq!(renderer.canvas_size(), Some((128, 128)));
    let idle = renderer.bitmap().expect("idle bitmap").clone();
    assert!(!renderer.update(Some(Arc::clone(&kit)), &empty));

    let pressed = BTreeSet::from([KitInput::Key(KeyCode::KeyA)]);
    assert!(renderer.update(Some(Arc::clone(&kit)), &pressed));
    assert_eq!(renderer.pose(), Some(Pose::LeftPaw));
    assert_ne!(*renderer.bitmap().expect("pressed bitmap"), idle);
    assert!(!renderer.update(Some(Arc::clone(&kit)), &pressed));

    assert!(renderer.update(None, &empty));
    assert!(renderer.bitmap().is_none());
    assert_eq!(renderer.pose(), None);
}

fn is_glow(layer: &PictureLayer) -> bool {
    matches!(
        layer,
        PictureLayer::RoundedRect { color, .. }
            if *color == Rgba::with_alpha(0xff, 0x7a, 0xa8, color.a) && color.a > 0
    )
}

#[test]
fn a_mouse_button_lights_its_zone_and_resolves_a_paw() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("kit"), |_, _| {});
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let idle = prepared.snapshot(&BTreeSet::new());
    let pressed = prepared.snapshot(&BTreeSet::from([KitInput::Mouse(MouseButton::Left)]));
    assert_eq!(idle.pose, Pose::Idle);
    assert_eq!(pressed.pose, Pose::LeftPaw);
    assert_eq!(idle.layers.iter().filter(|layer| is_glow(layer)).count(), 0);
    assert_eq!(
        pressed.layers.iter().filter(|layer| is_glow(layer)).count(),
        1,
        "one mouse zone glows for a held left button"
    );
}

#[test]
fn the_snapshot_orders_input_base_pose_then_feedback() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("kit"), |_, _| {});
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let pressed = BTreeSet::from([KitInput::Key(KeyCode::KeyA)]);
    let snapshot = prepared.snapshot(&pressed);
    assert_eq!((snapshot.width, snapshot.height), (128, 128));
    assert_eq!(snapshot.pose, Pose::LeftPaw);

    let pose_index = snapshot
        .layers
        .iter()
        .position(|layer| {
            matches!(layer, PictureLayer::Image { rect, .. } if *rect == PixelRect::new(0.0, 0.0, 128.0, 128.0))
        })
        .expect("the pose picture fills the canvas");
    let first_keycap = snapshot
        .layers
        .iter()
        .position(|layer| {
            matches!(layer, PictureLayer::RoundedRect { rect, .. } if rect.y > 60.0 && rect.y < 95.0)
        })
        .expect("a key cap sits on the keyboard");
    assert!(
        first_keycap < pose_index,
        "key caps sit under the pose picture"
    );
    assert!(
        snapshot.layers[pose_index + 1..].iter().any(is_glow),
        "the pressed key glow sits above the pose"
    );
    let labels: Vec<&'static str> = snapshot
        .layers
        .iter()
        .filter_map(|layer| match layer {
            PictureLayer::Label { text, .. } => Some(*text),
            _ => None,
        })
        .collect();
    let expected = kit.keyboard_geometry().zones().len();
    assert_eq!(labels.len(), expected, "every visible key zone has a label");
    assert!(labels.contains(&"A"));
    assert_eq!(
        snapshot
            .layers
            .last()
            .map(|layer| matches!(layer, PictureLayer::Label { .. })),
        Some(true),
        "labels are the topmost layer"
    );
}

#[test]
fn a_custom_keyboard_picture_replaces_key_caps_and_gets_zone_tints() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("custom-kit"), |manifest, root| {
        manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
        write_png(
            &root.join("input/keyboard.png"),
            &RgbaImage::from_pixel(64, 64, image::Rgba([10, 20, 30, 255])),
        );
    });
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let snapshot = prepared.snapshot(&BTreeSet::new());
    let first = snapshot.layers.first().expect("a base layer");
    let PictureLayer::Image { rect, .. } = first else {
        panic!("the custom picture is the input base");
    };
    assert!(
        rect.width < 128.0 && rect.height > 0.0,
        "the keyboard picture fills its layer, not the canvas"
    );
    let tint = Rgba::with_alpha(0xf4, 0xf4, 0xf5, 82);
    assert_eq!(
        snapshot
            .layers
            .iter()
            .filter(
                |layer| matches!(layer, PictureLayer::RoundedRect { color, .. } if *color == tint)
            )
            .count(),
        kit.keyboard_geometry().zones().len(),
        "translucent key zone tints sit over the custom picture"
    );
}

#[test]
fn rendering_puts_the_pose_over_the_input_base_with_premultiplied_pixels() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("kit"), |_, _| {});
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let idle = render_picture(&prepared.snapshot(&BTreeSet::new()), None);
    assert_eq!((idle.width, idle.height), (128, 128));
    assert_eq!(idle.pixels.len(), 128 * 128 * 4);
    for value in idle.pixels.chunks_exact(4) {
        for channel in &value[..3] {
            assert!(
                *channel <= value[3],
                "premultiplied RGB never exceeds alpha"
            );
        }
    }
    let center = pixel(&idle, 64, 64);
    assert_eq!(
        &center[..3],
        &[240, 30, 30],
        "the idle pose covers the keyboard at the center"
    );

    let pressed = render_picture(
        &prepared.snapshot(&BTreeSet::from([KitInput::Key(KeyCode::KeyA)])),
        None,
    );
    assert_eq!(
        &pixel(&pressed, 64, 64)[..3],
        &[30, 200, 30],
        "the left-paw pose replaces the idle picture"
    );
    assert_ne!(idle, pressed);
}

#[test]
fn key_labels_rasterize_when_a_platform_font_is_available() {
    let Some(font) = crate::PictureFont::platform() else {
        return;
    };
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("kit"), |_, _| {});
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let snapshot: PictureSnapshot = prepared.snapshot(&BTreeSet::new());
    let with_labels = render_picture(&snapshot, Some(&font));
    let without_labels = render_picture(&snapshot, None);
    assert_ne!(
        with_labels, without_labels,
        "labels add ink to the picture when a font is loaded"
    );
}

#[test]
fn render_size_caps_the_width_and_keeps_the_aspect() {
    let _ = 128_u32; // keep the pose helper size visible for readers
    assert_eq!(render_size((128, 128)), (128, 128));
    assert_eq!(render_size((1024, 512)), (1024, 512));
    assert_eq!(render_size((4096, 2048)), (1024, 512));
    assert_eq!(render_size((2048, 4096)), (1024, 2048));
    assert_eq!(render_size((0, 0)), (1, 1));
}

#[test]
fn oversized_pose_pictures_are_downscaled_to_the_capped_render_size() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit_sized(&base.path().join("kit"), 1280, 640, |_, _| {});
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    assert_eq!(prepared.render_size(), (1024, 512));
    let snapshot = prepared.snapshot(&BTreeSet::new());
    assert_eq!((snapshot.width, snapshot.height), (1024, 512));
    let bitmap = render_picture(&snapshot, None);
    assert_eq!((bitmap.width, bitmap.height), (1024, 512));
    assert_eq!(
        &pixel(&bitmap, 512, 256)[..3],
        &[240, 30, 30],
        "the downscaled idle pose keeps its colour"
    );
}

#[test]
fn hidden_input_layers_leave_only_the_pose_and_still_resolve_paws() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("kit"), |manifest, _| {
        manifest.input.keyboard.visible = false;
        manifest.input.mouse.visible = false;
    });
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let snapshot = prepared.snapshot(&BTreeSet::from([KitInput::Key(KeyCode::KeyA)]));
    assert_eq!(snapshot.pose, Pose::LeftPaw);
    assert_eq!(snapshot.layers.len(), 1, "only the pose picture remains");
    let PictureLayer::Image { rect, opacity, .. } = snapshot.layers[0] else {
        panic!("the remaining layer is the pose picture");
    };
    assert_eq!(rect, PixelRect::new(0.0, 0.0, 128.0, 128.0));
    assert_eq!(opacity, 1.0);
}

#[test]
fn style_opacity_scales_a_custom_input_picture() {
    let base = tempfile::tempdir().expect("temporary kit");
    let kit = write_kit(&base.path().join("custom-kit"), |manifest, root| {
        manifest.input.style.opacity_percent = 50;
        manifest.input.keyboard.custom_picture = Some("input/keyboard.png".to_owned());
        write_png(
            &root.join("input/keyboard.png"),
            &RgbaImage::from_pixel(64, 64, image::Rgba([10, 20, 30, 255])),
        );
    });
    let prepared = PreparedPicture::new(&kit).expect("prepare kit");
    let snapshot = prepared.snapshot(&BTreeSet::new());
    let PictureLayer::Image { opacity, .. } = snapshot.layers[0] else {
        panic!("the custom picture is the input base");
    };
    assert!(
        (opacity - 0.5).abs() < f32::EPSILON,
        "style opacity applies to a creator's own input picture"
    );
}
