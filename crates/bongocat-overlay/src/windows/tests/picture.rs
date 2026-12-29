//! Drawing a picture kit in the model window and keeping it across replacement windows.

use super::*;
use crate::cover::CapturedFrame;
use bongocat_kit::{Kit, KitManifest, PoseSet};
use bongocat_kit_render::PictureBitmap;
use image::ImageEncoder as _;
use std::path::PathBuf;

const PICTURE_COLOR: [u8; 4] = [7, 199, 73, 255];
const SECONDARY_COLOR: [u8; 4] = [61, 33, 207, 255];
/// The default window-mode background colour as an opaque captured pixel.
const WINDOW_BACKGROUND_COLOR: [u8; 4] = [0, 255, 0, 255];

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
    // A second visible colour and the transparent corner let the frame smoke
    // check accept the picture when a replacement window is drawn verified.
    let mut picture = image::RgbaImage::from_fn(64, 32, |x, _| {
        image::Rgba(if x < 32 {
            PICTURE_COLOR
        } else {
            SECONDARY_COLOR
        })
    });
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

fn temporary_kit_folder(prefix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ))
}

fn hidden_picture_session() -> (RuntimeOwner, PresetModelCatalog, ProductOverlaySession) {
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
    let session = ProductOverlaySession {
        overlay,
        runtime_client: client,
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
        picture_kits: PictureKitHandle::default(),
        picture_renderer: PictureRenderer::with_font(None),
        stream_frames: KitStreamFrameSlot::default(),
        applied_picture_canvas: None,
        hover: PointerHoverHide::default(),
        idle: IdleHide::default(),
        placement: OverlayPlacementConstraint::default(),
        session_started: Instant::now(),
    };
    (runtime, catalog, session)
}

fn count_color(frame: &CapturedFrame, color: [u8; 4]) -> usize {
    frame
        .pixels()
        .chunks_exact(4)
        .filter(|pixel| *pixel == color)
        .count()
}

fn activate_picture_kit(session: &mut ProductOverlaySession, prefix: &str) -> PathBuf {
    let base = temporary_kit_folder(prefix);
    write_kit_folder(&base);
    let kit = Kit::from_folder(&base).expect("valid kit");
    session.picture_kits.publish(Some(Arc::new(kit)));
    session.tick().unwrap();
    base
}

/// Check that a replacement window kept the active picture's aspect and layer,
/// and that the next tick keeps both.
///
/// `background` is the opaque window-mode background colour the frame must
/// draw, or `None` when the replacement is a transparent popup window.
fn assert_keeps_picture_replacement(
    session: &mut ProductOverlaySession,
    picture_bounds: OverlayWindowBounds,
    background: Option<[u8; 4]>,
) {
    assert_eq!(
        session.window_bounds().unwrap(),
        picture_bounds,
        "the replacement window keeps the picture canvas aspect"
    );
    assert_eq!(session.applied_picture_canvas, Some((64, 32)));
    assert!(
        session.overlay.renderer.picture_layer.is_some(),
        "the replacement window keeps the picture layer uploaded"
    );
    let captured = session.overlay.draw_capturing(true).unwrap();
    if let Some(background) = background {
        assert!(
            captured
                .pixels()
                .chunks_exact(4)
                .all(|pixel| pixel[3] == u8::MAX),
            "the window-mode replacement draws an opaque frame"
        );
        assert!(
            count_color(&captured, background) > 0,
            "the window-mode replacement draws the opaque background colour"
        );
    } else {
        assert_eq!(
            count_color(&captured, WINDOW_BACKGROUND_COLOR),
            0,
            "a popup replacement does not draw the window-mode background"
        );
    }
    assert!(
        count_color(&captured, PICTURE_COLOR) > 0,
        "the replacement window draws the picture"
    );
    assert!(
        count_color(&captured, SECONDARY_COLOR) > 0,
        "the replacement window draws the whole picture"
    );

    session.tick().unwrap();
    assert_eq!(
        session.window_bounds().unwrap(),
        picture_bounds,
        "the next tick keeps the picture canvas aspect"
    );
    assert!(
        session.overlay.renderer.picture_layer.is_some(),
        "the next tick keeps the picture layer uploaded"
    );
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
    let (runtime, _, mut session) = hidden_picture_session();
    let model_bounds = session.window_bounds().unwrap();

    let base = activate_picture_kit(&mut session, "bongocat-overlay-kit");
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

    session.picture_kits.publish(None);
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

/// The local OBS browser source reads the same frames the window draws: a new
/// picture publishes its bitmap, a pose change publishes the next one, and a
/// cleared kit publishes `None` so the browser page hides the image.
#[test]
fn picture_frames_are_published_for_the_local_stream_output() {
    let (runtime, _, mut session) = hidden_picture_session();
    let frames = session.stream_frames.clone();
    assert_eq!(frames.revision(), 0);
    assert!(frames.latest().is_none());

    let base = activate_picture_kit(&mut session, "bongocat-overlay-stream-kit");
    let first = frames.latest().expect("an active kit publishes its frame");
    assert_eq!(frames.revision(), 1);
    assert_eq!((first.width, first.height), (64, 32));
    // The kit's top-left pose pixel is transparent; the rest of the pose fills
    // the frame with the picture colour.
    assert_eq!(&first.pixels[..4], &[0, 0, 0, 0]);
    let index = ((16 * first.width + 8) * 4) as usize;
    assert_eq!(&first.pixels[index..index + 4], &PICTURE_COLOR);

    // A tick with the same kit and pressed set keeps the same revision.
    session.tick().unwrap();
    assert_eq!(frames.revision(), 1);

    session.picture_kits.publish(None);
    session.tick().unwrap();
    assert!(frames.latest().is_none());
    assert_eq!(frames.revision(), 2);

    runtime.shutdown(RUNTIME_TIMEOUT).unwrap();
    session.finish_after_runtime_shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn switching_the_model_keeps_the_picture_canvas_and_layer_on_the_replacement_window() {
    let (runtime, catalog, mut session) = hidden_picture_session();
    let base = activate_picture_kit(&mut session, "bongocat-overlay-model-switch-kit");
    let picture_bounds = session.window_bounds().unwrap();
    assert_eq!(session.applied_picture_canvas, Some((64, 32)));
    assert_eq!(
        (picture_bounds.width, picture_bounds.height),
        (720, 360),
        "the window starts at the 2:1 picture canvas aspect"
    );
    let picture_hwnd = session.overlay.window.hwnd;
    let picture_generation = session.overlay.renderer.model_generation;

    let next_model = catalog.load(&ModelId::parse("keyboard").unwrap()).unwrap();
    let client = session.runtime_client.clone();
    let sequence = client
        .send(RuntimeCommand::ActivateModelWithBindings {
            model: Arc::new(next_model),
            input_bindings: Arc::new(preview_input_bindings("keyboard")),
        })
        .unwrap();
    let prepared = client
        .wait_for_model_preparation(sequence, RUNTIME_TIMEOUT)
        .unwrap();
    assert!(
        prepared
            .pending_model
            .as_ref()
            .is_some_and(|pending| pending.token.command_sequence == sequence),
        "the runtime prepared the next model"
    );
    session.tick().unwrap();
    client.wait_for_command(sequence, RUNTIME_TIMEOUT).unwrap();
    assert_ne!(
        session.overlay.window.hwnd, picture_hwnd,
        "the model switch replaces the window"
    );
    assert!(
        session.overlay.renderer.model_generation > picture_generation,
        "the replacement window carries the new model generation"
    );
    assert_ne!(
        crate::model_window_height_for_width(session.last_frame.snapshot.canvas, 720),
        picture_bounds.height,
        "the new model has a different canvas aspect than the picture"
    );
    assert_keeps_picture_replacement(&mut session, picture_bounds, None);

    runtime.shutdown(RUNTIME_TIMEOUT).unwrap();
    session.finish_after_runtime_shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn toggling_window_mode_keeps_the_picture_canvas_and_layer_on_the_replacement_window() {
    let (runtime, _, mut session) = hidden_picture_session();
    let base = activate_picture_kit(&mut session, "bongocat-overlay-window-mode-kit");
    let picture_bounds = session.window_bounds().unwrap();
    assert_eq!(session.applied_picture_canvas, Some((64, 32)));
    assert_eq!(
        (picture_bounds.width, picture_bounds.height),
        (720, 360),
        "the window starts at the 2:1 picture canvas aspect"
    );
    assert_ne!(
        crate::model_window_height_for_width(session.last_frame.snapshot.canvas, 720),
        picture_bounds.height,
        "the model has a different canvas aspect than the picture"
    );
    let client = session.runtime_client.clone();

    for window_mode in [true, false] {
        let settings = bongocat_runtime::OverlaySettings {
            window_mode,
            ..Default::default()
        };
        let next_options = session.options.with_runtime_settings(settings);
        let candidate = session
            .create_overlay(
                &session.last_frame,
                next_options,
                Some(picture_bounds),
                None,
                None,
            )
            .expect("window mode replacement window");
        assert_eq!(
            candidate.window.bounds().unwrap(),
            picture_bounds,
            "the new window is created with the picture canvas aspect"
        );
        assert!(
            candidate.renderer.picture_layer.is_some(),
            "the new window gets the picture layer on creation"
        );
        drop(candidate);

        let previous_hwnd = session.overlay.window.hwnd;
        let sequence = client
            .send(RuntimeCommand::SetOverlaySettings(settings))
            .unwrap();
        client.wait_for_command(sequence, RUNTIME_TIMEOUT).unwrap();
        session.tick().unwrap();
        assert_ne!(
            session.overlay.window.hwnd, previous_hwnd,
            "the window mode change replaces the window"
        );
        assert_eq!(
            session.options.window_mode, window_mode,
            "the session applies the new window mode"
        );
        assert_keeps_picture_replacement(
            &mut session,
            picture_bounds,
            window_mode.then_some(WINDOW_BACKGROUND_COLOR),
        );
    }

    runtime.shutdown(RUNTIME_TIMEOUT).unwrap();
    session.finish_after_runtime_shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&base);
}
