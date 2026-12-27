//! Drawing a picture kit bitmap in the model's place and clearing it back.

use super::*;
use crate::cover::CapturedFrame;
use bongocat_kit::{Kit, KitManifest, PoseSet};
use bongocat_kit_render::PictureBitmap;
use image::ImageEncoder as _;

const PICTURE_COLOR: [u8; 4] = [7, 199, 73, 255];

fn solid_bitmap(width: u32, height: u32, color: [u8; 4]) -> PictureBitmap {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        pixels.extend_from_slice(&color);
    }
    PictureBitmap {
        width,
        height,
        pixels,
    }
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
    let poses = root.join("poses");
    std::fs::create_dir_all(poses.as_path()).expect("create kit folder");
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).expect("encode manifest");
    std::fs::write(root.join("kit.json").as_path(), manifest_bytes.as_slice())
        .expect("write kit.json");
    let mut picture = image::RgbaImage::from_pixel(64, 32, image::Rgba(PICTURE_COLOR));
    picture.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(picture.as_raw(), 64, 32, image::ExtendedColorType::Rgba8)
        .expect("encode RGBA PNG");
    for name in ["idle", "left-paw", "right-paw", "both-paws"] {
        let file = poses.join(format!("{name}.png"));
        std::fs::write(file.as_path(), bytes.as_slice()).expect("write pose picture");
    }
}

fn count_color(frame: &CapturedFrame, color: [u8; 4]) -> usize {
    frame
        .pixels()
        .chunks_exact(4)
        .filter(|pixel| *pixel == color)
        .count()
}

#[test]
fn a_picture_bitmap_is_drawn_in_place_of_the_model_and_cleared_back() {
    let catalog = PresetModelCatalog::open(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models"),
        ModelPackageLimits::default(),
    )
    .unwrap();
    let (runtime, consumer) = RuntimeOwner::start_with_rendering(false, 64);
    let client = runtime.client();
    client.wait_for_revision(1, RUNTIME_TIMEOUT).unwrap();
    let model = catalog.load(&ModelId::parse("standard").unwrap()).unwrap();
    let (token, frame) = prepare_switch_frame(
        &client,
        &consumer,
        Arc::new(model),
        Arc::new(preview_input_bindings("standard")),
    )
    .unwrap();
    let _apartment = ComApartment::initialize().unwrap();
    let mut overlay = NativeOverlay::create(
        &frame,
        OverlaySessionOptions::default(),
        Some(OverlayWindowBounds::new(100, 100, 720, 308)),
        None,
        None,
    )
    .unwrap();
    let model_frame = overlay.draw_capturing(true).unwrap();
    report_model_commit(&client, &consumer, token, ModelCommitOutcome::Prepared).unwrap();
    assert_eq!(
        count_color(&model_frame, PICTURE_COLOR),
        0,
        "the Live2D frame has none of the picture colour"
    );

    // A 2:1 picture in the 720-wide window leaves transparent side columns and
    // fills the height, which shows the quad comes from the bitmap's aspect.
    let bitmap = solid_bitmap(64, 32, PICTURE_COLOR);
    // SAFETY: the renderer's device and context are used on its owner thread
    // and the bitmap is copied into a device texture before the borrow ends.
    unsafe { overlay.renderer.set_picture(Some(&bitmap)) }.unwrap();
    // A flat test picture has no colour variation to verify, so skip readback
    // verification for this deliberately plain frame.
    let picture_frame = overlay.draw_capturing(false).unwrap();
    let width = overlay.renderer.width;
    let height = overlay.renderer.height;
    assert!(
        count_color(&picture_frame, PICTURE_COLOR) > (width * height / 2) as usize,
        "the picture fills most of the window in place of the model"
    );
    assert_eq!(
        picture_frame.pixels()[3],
        0,
        "the letterboxed side column stays transparent"
    );
    let center = (((height / 2) * width + width / 2) * 4) as usize;
    assert_eq!(
        &picture_frame.pixels()[center..center + 4],
        &PICTURE_COLOR,
        "the window centre shows the uploaded picture"
    );

    // SAFETY: same device and owner thread; clearing swaps only the layer field.
    unsafe { overlay.renderer.set_picture(None) }.unwrap();
    let restored = overlay.draw_capturing(true).unwrap();
    assert_eq!(
        count_color(&restored, PICTURE_COLOR),
        0,
        "clearing the picture returns to the Live2D model"
    );

    overlay.draw(false).unwrap();
}

#[test]
fn clearing_the_active_kit_handle_returns_the_session_to_the_model() {
    let catalog = PresetModelCatalog::open(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models"),
        ModelPackageLimits::default(),
    )
    .unwrap();
    let (runtime, consumer) = RuntimeOwner::start_with_rendering(false, 64);
    let client = runtime.client();
    client.wait_for_revision(1, RUNTIME_TIMEOUT).unwrap();
    let sequence = client
        .send(RuntimeCommand::SetOverlayVisible(false))
        .unwrap();
    client.wait_for_command(sequence, RUNTIME_TIMEOUT).unwrap();
    let model = catalog.load(&ModelId::parse("standard").unwrap()).unwrap();
    let (token, frame) = prepare_switch_frame(
        &client,
        &consumer,
        Arc::new(model),
        Arc::new(preview_input_bindings("standard")),
    )
    .unwrap();
    let apartment = ComApartment::initialize().unwrap();
    let options = OverlaySessionOptions::default();
    let mut overlay = NativeOverlay::create(
        &frame,
        options,
        Some(OverlayWindowBounds::new(100, 100, 720, 308)),
        None,
        None,
    )
    .unwrap();
    overlay.draw_capturing(true).unwrap();
    report_model_commit(&client, &consumer, token, ModelCommitOutcome::Prepared).unwrap();
    let picture_kits = PictureKitHandle::default();
    let mut session = ProductOverlaySession {
        overlay,
        runtime_client: client.clone(),
        render_consumer: consumer,
        _com_apartment: apartment,
        input_service: None,
        input_start_error: None,
        input_diagnostics: None,
        input_stopped: true,
        frames_presented: 0,
        dynamic_snapshots: 0,
        model_commit_rejections: 0,
        previous_snapshot: Arc::clone(&frame.snapshot),
        options,
        last_frame: frame,
        retry_backoff: FrameRetryBackoff::default(),
        context_menu_sender: None,
        resize_sender: None,
        hud_consumer: None,
        hud_interaction_sender: None,
        hud_viewport_reporter: None,
        hud_layer: OverlayPluginLayer::default(),
        picture_kits: picture_kits.clone(),
        picture_renderer: PictureRenderer::with_font(None),
        applied_picture_canvas: None,
        hover: PointerHoverHide::default(),
        idle: IdleHide::default(),
        placement: OverlayPlacementConstraint::default(),
        session_started: Instant::now(),
    };
    let model_bounds = session.window_bounds().unwrap();

    let base = std::env::temp_dir().join(format!(
        "bongocat-overlay-kit-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ));
    write_kit_folder(&base);
    let kit = Kit::from_folder(&base).expect("valid kit");
    picture_kits.publish(Some(Arc::new(kit)));
    session.tick().unwrap();
    assert_eq!(session.applied_picture_canvas, Some((64, 32)));
    assert!(
        session.overlay.renderer.picture_layer.is_some(),
        "an active kit uploads the picture layer"
    );
    let picture_bounds = session.window_bounds().unwrap();
    assert_ne!(
        picture_bounds.height, model_bounds.height,
        "the window takes the picture canvas aspect"
    );

    picture_kits.publish(None);
    session.tick().unwrap();
    assert_eq!(session.applied_picture_canvas, None);
    assert!(
        session.overlay.renderer.picture_layer.is_none(),
        "clearing the handle drops the picture layer"
    );
    let restored_bounds = session.window_bounds().unwrap();
    assert_eq!(
        (restored_bounds.width, restored_bounds.height),
        (model_bounds.width, model_bounds.height),
        "the window returns to the model canvas aspect"
    );
    let restored = session.overlay.draw_capturing(true).unwrap();
    assert_eq!(
        count_color(&restored, PICTURE_COLOR),
        0,
        "the cleared handle draws the Live2D model again"
    );

    runtime.shutdown(RUNTIME_TIMEOUT).unwrap();
    session.finish_after_runtime_shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&base);
}
