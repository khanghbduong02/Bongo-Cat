//! The picture kit page: empty state, loaded preview, the test box and clear.

use super::*;
use crate::{
    SettingsKitEditor, SettingsKitInfo, SettingsKitKeyShape, SettingsKitKeyboard,
    SettingsKitKeyboardSize, SettingsKitMouse, SettingsKitPlacement, SettingsKitPreview,
    SettingsKitStream, SettingsKitStyle, SettingsKitTheme,
};
use image::ImageEncoder as _;

fn kit_png(red: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([red, 80, 120, 255]));
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(image.as_raw(), 4, 4, image::ExtendedColorType::Rgba8)
        .expect("encode test PNG");
    bytes
}

pub(super) fn kit_editor() -> SettingsKitEditor {
    SettingsKitEditor {
        style: SettingsKitStyle {
            theme: SettingsKitTheme::Classic,
            key_color: [0xf4, 0xf4, 0xf5, 255],
            glow_color: [0xff, 0x7a, 0xa8, 255],
            label_color: [0x2b, 0x2b, 0x31, 255],
            mouse_color: [0xf4, 0xf4, 0xf5, 255],
            background_color: [0, 0, 0, 0],
            key_shape: SettingsKitKeyShape::Rounded,
            glow_strength: 60,
            key_gap_percent: 8,
            corner_roundness_percent: 18,
            opacity_percent: 100,
            size_percent: 100,
        },
        keyboard: SettingsKitKeyboard {
            visible: true,
            size: SettingsKitKeyboardSize::Sixty,
            show_function_row: false,
            show_number_row: true,
            gaming_cluster: false,
            placement: SettingsKitPlacement {
                x_percent: 5,
                y_percent: 48,
                width_percent: 78,
            },
        },
        mouse: SettingsKitMouse {
            visible: true,
            placement: SettingsKitPlacement {
                x_percent: 84,
                y_percent: 56,
                width_percent: 13,
            },
        },
        keyboard_custom_picture: false,
        mouse_custom_picture: false,
        show_key_labels: true,
        split_x_percent: 50,
        pin_wasd_left: true,
    }
}

fn kit_snapshot(pose: SettingsKitPose, pressed: Vec<SettingsKitTestInput>) -> SettingsKitSnapshot {
    SettingsKitSnapshot {
        editor: kit_editor(),
        info: SettingsKitInfo {
            name: "Mochi".to_owned(),
            author: Some("Rin".to_owned()),
            description: Some("A test kit".to_owned()),
            canvas_width: 512,
            canvas_height: 512,
            file_count: 5,
            keyboard_size: SettingsKitKeyboardSize::SixtyFive,
            keyboard_key_count: 68,
            keyboard_visible: true,
            mouse_visible: false,
            warnings: vec![
                SettingsKitWarning::LowResolution {
                    file: "poses/idle.png".to_owned(),
                    width: 256,
                    height: 256,
                },
                SettingsKitWarning::MissingAlphaChannel {
                    file: "poses/left-paw.png".to_owned(),
                },
                SettingsKitWarning::FullyOpaque {
                    file: "poses/right-paw.png".to_owned(),
                },
            ],
        },
        preview: SettingsKitPreview {
            revision: 3,
            pose,
            pose_image: Arc::from(kit_png(90)),
            pressed,
        },
    }
}

struct KitPageHarness {
    view: Entity<SettingsView>,
}

impl Render for KitPageHarness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.view.read(cx).snapshot.clone();
        let tokens = Tokens::from_theme(cx);
        self.view
            .clone()
            .update(cx, move |view, cx| {
                kit_page::content(view, window, cx, snapshot.as_ref(), tokens)
            })
            .into_any_element()
    }
}

fn rendered_kit_page(
    cx: &mut TestAppContext,
    snapshot: SettingsSnapshot,
) -> (
    Entity<SettingsView>,
    &mut VisualTestContext,
    crate::SettingsServiceEndpoint,
) {
    cx.update(gpui_kit::init);
    let (client, endpoint) = crate::SettingsClient::bounded(4);
    let built: Rc<RefCell<Option<Entity<SettingsView>>>> = Rc::new(RefCell::new(None));
    let capture = Rc::clone(&built);
    let (_, visual) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| {
            let mut view = SettingsView::new(
                client,
                SettingsWindowSeed {
                    language: SettingsLanguage::English,
                    appearance_theme: SettingsTheme::System,
                },
                Rc::new(|_| {}),
                Rc::new(|_| {}),
                window,
                cx,
            );
            view.snapshot = Some(snapshot);
            view
        });
        capture.borrow_mut().replace(view.clone());
        Root::new(cx.new(|_| KitPageHarness { view }), window, cx)
    });
    let view = built
        .borrow_mut()
        .take()
        .expect("the window builder must hand the page out");
    (view, visual, endpoint)
}

#[gpui_kit::test]
fn the_kit_page_shows_the_empty_state_then_the_loaded_preview(cx: &mut TestAppContext) {
    let empty = crate::tests::snapshot(1, false, true);
    let (view, visual, _endpoint) = rendered_kit_page(cx, empty);

    visual.update(|window, cx| window.render_frame(cx));
    let empty_bounds = rendered_bounds(visual, ElementId::from("kit-empty"));
    assert!(empty_bounds.size.height > px(0.0));
    assert!(
        rendered_bounds(visual, ElementId::from("kit-import-folder"))
            .size
            .width
            > px(0.0)
    );
    assert!(
        visual.update(|window, _| window.try_find(ElementId::from("kit-clear")).is_none()),
        "the clear button is offered only while a kit is loaded"
    );

    let loaded = crate::tests::snapshot(2, false, true);
    let mut loaded = loaded;
    loaded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    view.update(visual, |view, _| view.snapshot = Some(loaded));
    visual.update(|window, cx| window.render_frame(cx));

    assert!(visual.update(|window, _| { window.try_find(ElementId::from("kit-empty")).is_none() }));
    for id in [
        "kit-summary",
        "kit-warnings",
        "kit-preview",
        "kit-test-box",
        "kit-release-all",
        "kit-clear",
    ] {
        let bounds = rendered_bounds(visual, ElementId::from(id));
        assert!(
            bounds.size.width > px(0.0),
            "{id} must be drawn with a width"
        );
        assert!(
            bounds.size.height > px(0.0),
            "{id} must be drawn with a height"
        );
    }
    let cached = view.read_with(visual, |view, _| {
        view.kit_preview_image
            .as_ref()
            .map(|(revision, _)| *revision)
    });
    assert_eq!(cached, Some(3), "the decoded preview is cached by revision");
}

#[gpui_kit::test]
fn toggling_a_test_box_input_sends_the_whole_pressed_set(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyW, cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("first preview command");
    let crate::SettingsCommand::SetKitPreviewInputs { inputs, reply } = command else {
        panic!("toggling a test-box control must send the preview-input command");
    };
    assert_eq!(inputs, vec![SettingsKitTestInput::KeyW]);
    assert_eq!(
        view.read_with(visual, |view, _| view.kit_test_inputs.clone()),
        BTreeSet::from([SettingsKitTestInput::KeyW]),
        "the local pressed set moves before the worker answers"
    );

    // A second press lands while the first command is still out. It is kept
    // locally, not sent in parallel, and flushed as one whole set afterwards.
    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyA, cx);
    });
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "a second change waits for the in-flight preview command"
    );

    let mut answered = seeded.clone();
    answered.revision = 2;
    let kit = answered.kit.as_mut().expect("seeded kit");
    kit.preview.revision = 4;
    kit.preview.pose = SettingsKitPose::LeftPaw;
    kit.preview.pressed = vec![SettingsKitTestInput::KeyW];
    reply.respond(Ok(answered)).expect("first reply");
    visual.run_until_parked();

    let command = endpoint
        .try_recv()
        .expect("the held-back change is flushed after the first reply");
    let crate::SettingsCommand::SetKitPreviewInputs { inputs, reply } = command else {
        panic!("the flush must use the preview-input command");
    };
    assert_eq!(
        inputs,
        vec![SettingsKitTestInput::KeyW, SettingsKitTestInput::KeyA]
    );

    let mut answered = seeded;
    answered.revision = 3;
    let kit = answered.kit.as_mut().expect("seeded kit");
    kit.preview.revision = 5;
    kit.preview.pose = SettingsKitPose::LeftPaw;
    kit.preview.pressed = vec![SettingsKitTestInput::KeyW, SettingsKitTestInput::KeyA];
    reply.respond(Ok(answered)).expect("second reply");
    visual.run_until_parked();
    let pose = view.read_with(visual, |view, _| {
        view.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.preview.pose)
    });
    assert_eq!(pose, Some(SettingsKitPose::LeftPaw));

    view.update(visual, |view, cx| view.release_kit_test_inputs(cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("release command");
    let crate::SettingsCommand::SetKitPreviewInputs { inputs, .. } = command else {
        panic!("releasing must use the preview-input command");
    };
    assert!(inputs.is_empty(), "releasing sends the empty pressed set");
}

/// The real `Settings -> SettingGroup -> SettingItem` wrapper around the kit
/// page must keep the sections visible: a page rendered straight into a `Root`
/// does not exercise that list layout.
struct WrappedKitPageHarness {
    view: Entity<SettingsView>,
}

impl Render for WrappedKitPageHarness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view.clone();
        let page = SettingPage::new("Picture kits").group(
            SettingGroup::new()
                .variant(GroupBoxVariant::Normal)
                .item(SettingItem::render(move |_, window, app| {
                    let snapshot = view.read(app).snapshot.clone();
                    let tokens = Tokens::from_theme(app);
                    view.clone().update(app, move |view, cx| {
                        kit_page::content(view, window, cx, snapshot.as_ref(), tokens)
                            .into_any_element()
                    })
                })),
        );

        div().size_full().child(
            Settings::new("wrapped-kit-page")
                .sidebar_width(px(220.0))
                .with_group_variant(GroupBoxVariant::Outline)
                .page(page),
        )
    }
}

#[gpui_kit::test]
fn the_kit_page_stays_visible_inside_the_settings_item_wrapper(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (client, _endpoint) = crate::SettingsClient::bounded(4);
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(
        SettingsKitPose::LeftPaw,
        vec![SettingsKitTestInput::KeyA],
    ));
    let (_, visual) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| {
            let mut view = SettingsView::new(
                client,
                SettingsWindowSeed {
                    language: SettingsLanguage::English,
                    appearance_theme: SettingsTheme::System,
                },
                Rc::new(|_| {}),
                Rc::new(|_| {}),
                window,
                cx,
            );
            view.snapshot = Some(seeded);
            view
        });
        let page = cx.new(|_| WrappedKitPageHarness { view });
        Root::new(page, window, cx)
    });

    visual.update(|window, cx| window.render_frame(cx));
    for id in ["kit-summary", "kit-preview", "kit-test-box"] {
        let bounds = rendered_bounds(visual, ElementId::from(id));
        assert!(bounds.size.width > px(0.0), "{id} must keep a width");
        assert!(bounds.size.height > px(0.0), "{id} must keep a height");
    }
}

#[gpui_kit::test]
fn running_a_kit_import_applies_the_snapshot_and_keeps_the_kit_on_refusal(cx: &mut TestAppContext) {
    let seeded = crate::tests::snapshot(1, false, true);
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());
    let source = PathBuf::from("kits/mochi");
    view.update(visual, |view, cx| view.run_kit_import(source.clone(), cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("import command");
    let crate::SettingsCommand::ImportKit {
        source: requested,
        reply,
    } = command
    else {
        panic!("starting an import must send the import command");
    };
    assert_eq!(requested, source);
    assert!(
        view.read_with(visual, |view, _| view.kit_import_pending),
        "the import buttons stay disabled while the import is out"
    );

    let mut imported = seeded.clone();
    imported.revision = 2;
    imported.kit = Some(kit_snapshot(SettingsKitPose::LeftPaw, Vec::new()));
    reply.respond(Ok(imported)).expect("import reply");
    visual.run_until_parked();
    assert!(!view.read_with(visual, |view, _| view.kit_import_pending));
    let pose = view.read_with(visual, |view, _| {
        view.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.preview.pose)
    });
    assert_eq!(pose, Some(SettingsKitPose::LeftPaw));

    view.update(visual, |view, cx| {
        view.run_kit_import(PathBuf::from("kits/broken"), cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("second import command");
    let crate::SettingsCommand::ImportKit { reply, .. } = command else {
        panic!("the retry must send the import command");
    };
    let refused = SettingsError::kit(SettingsKitFailure::PictureMissing);
    reply.respond(Err(refused)).expect("refusal reply");
    visual.run_until_parked();
    let (notification, pose) = view.read_with(visual, |view, _| {
        (
            view.pending_notification,
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .map(|kit| kit.preview.pose),
        )
    });
    assert_eq!(notification, Some(refused));
    assert_eq!(
        pose,
        Some(SettingsKitPose::LeftPaw),
        "a refused import must keep the kit already on screen"
    );
}

#[gpui_kit::test]
fn clearing_a_kit_sends_the_clear_command_and_returns_to_the_empty_state(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(
        SettingsKitPose::LeftPaw,
        vec![SettingsKitTestInput::KeyA],
    ));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    // A test-box preview that is still in flight when the clear lands must not
    // bring the kit back on screen when its older snapshot arrives.
    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyW, cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("preview command");
    let crate::SettingsCommand::SetKitPreviewInputs {
        reply: preview_reply,
        ..
    } = command
    else {
        panic!("toggling the test box must send the preview-input command");
    };
    visual.update(|window, cx| window.render_frame(cx));

    view.update(visual, |view, cx| view.clear_kit(cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("clear command");
    let crate::SettingsCommand::ClearKit { reply } = command else {
        panic!("clearing the kit must send the clear command");
    };
    assert!(
        view.read_with(visual, |view, _| view.kit_clear_pending),
        "the kit buttons stay disabled while the clear is out"
    );

    let mut cleared = seeded.clone();
    cleared.revision = 3;
    cleared.kit = None;
    reply.respond(Ok(cleared)).expect("clear reply");
    visual.run_until_parked();
    let (kit, inputs, image, pending) = view.read_with(visual, |view, _| {
        (
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.clone()),
            view.kit_test_inputs.clone(),
            view.kit_preview_image.clone(),
            view.kit_clear_pending,
        )
    });
    assert!(kit.is_none(), "the cleared kit leaves the page");
    assert!(inputs.is_empty(), "the test box returns to empty");
    assert!(image.is_none(), "the decoded preview image is dropped");
    assert!(!pending);

    preview_reply
        .respond(Ok(seeded.clone()))
        .expect("late preview reply");
    visual.run_until_parked();
    let kit = view.read_with(visual, |view, _| {
        view.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.clone())
    });
    assert!(
        kit.is_none(),
        "a stale preview reply cannot restore the cleared kit"
    );

    visual.update(|window, cx| window.render_frame(cx));
    assert!(visual.update(|window, _| window.try_find(ElementId::from("kit-empty")).is_some()));
    assert!(visual.update(|window, _| window.try_find(ElementId::from("kit-clear")).is_none()));

    // A failed clear keeps the kit that is on screen and reports the error.
    let mut reseeded = seeded.clone();
    reseeded.revision = 4;
    view.update(visual, |view, _| view.snapshot = Some(reseeded.clone()));
    view.update(visual, |view, cx| view.clear_kit(cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("second clear command");
    let crate::SettingsCommand::ClearKit { reply } = command else {
        panic!("retrying the clear must send the clear command");
    };
    let refused = SettingsError::new(SettingsErrorCode::ServiceUnavailable);
    reply.respond(Err(refused)).expect("clear failure reply");
    visual.run_until_parked();
    let (notification, kit, pending) = view.read_with(visual, |view, _| {
        (
            view.pending_notification,
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.clone()),
            view.kit_clear_pending,
        )
    });
    assert_eq!(notification, Some(refused));
    assert!(kit.is_some(), "a failed clear keeps the kit on screen");
    assert!(!pending);
}

#[gpui_kit::test]
fn clearing_a_kit_while_a_second_test_box_change_waits_sends_no_extra_preview(
    cx: &mut TestAppContext,
) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyW, cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("first preview command");
    let crate::SettingsCommand::SetKitPreviewInputs {
        inputs,
        reply: preview_reply,
    } = command
    else {
        panic!("toggling the test box must send the preview-input command");
    };
    assert_eq!(inputs, vec![SettingsKitTestInput::KeyW]);

    // A second change waits for the first preview command to answer.
    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyA, cx);
    });
    visual.run_until_parked();
    assert!(endpoint.try_recv().is_err());

    view.update(visual, |view, cx| view.clear_kit(cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("clear command");
    let crate::SettingsCommand::ClearKit { reply: clear_reply } = command else {
        panic!("clearing the kit must send the clear command");
    };
    view.update(visual, |view, cx| {
        view.toggle_kit_test_input(SettingsKitTestInput::KeyS, cx);
        view.release_kit_test_inputs(cx);
    });
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "test-box changes wait while the clear is out"
    );

    // The worker answers the preview first, then the clear. The held-back
    // second preview change is dropped, not sent after the clear.
    let mut previewed = seeded.clone();
    previewed.revision = 2;
    let preview_kit = previewed.kit.as_mut().expect("seeded kit");
    preview_kit.preview.pose = SettingsKitPose::LeftPaw;
    preview_kit.preview.pressed = vec![SettingsKitTestInput::KeyW];
    preview_reply.respond(Ok(previewed)).expect("preview reply");
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "no preview command goes out after the clear was requested"
    );

    let mut cleared = seeded;
    cleared.revision = 3;
    cleared.kit = None;
    clear_reply.respond(Ok(cleared)).expect("clear reply");
    visual.run_until_parked();
    let (kit, notification, pending) = view.read_with(visual, |view, _| {
        (
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.clone()),
            view.pending_notification,
            view.kit_clear_pending,
        )
    });
    assert!(kit.is_none());
    assert_eq!(
        notification, None,
        "a cleared kit must not report a stale preview refusal"
    );
    assert!(!pending);
}

#[test]
fn every_kit_failure_has_its_own_localized_message() {
    let failures = [
        SettingsKitFailure::SourceUnreadable,
        SettingsKitFailure::ManifestInvalid,
        SettingsKitFailure::ManifestUnsupportedVersion,
        SettingsKitFailure::FieldInvalid,
        SettingsKitFailure::PictureMissing,
        SettingsKitFailure::PictureInvalid,
        SettingsKitFailure::PictureTooLarge,
        SettingsKitFailure::PictureSizeMismatch,
        SettingsKitFailure::PackageTooLarge,
        SettingsKitFailure::UnsafePath,
        SettingsKitFailure::LinkUnsupported,
        SettingsKitFailure::ArchiveInvalid,
        SettingsKitFailure::ArchiveDuplicateEntry,
        SettingsKitFailure::UnsupportedFormat,
    ];
    let mut messages = BTreeSet::new();
    for failure in failures {
        let error = SettingsError::kit(failure);
        assert_eq!(error.code(), SettingsErrorCode::KitImportFailed);
        assert_eq!(error.kit_failure(), Some(failure));
        let message = settings_error(SettingsLanguage::English, error);
        assert!(!message.is_empty());
        assert!(
            messages.insert(message),
            "two kit failures must not share one message: {message}"
        );
        for language in SettingsLanguage::ALL {
            assert!(!settings_error(language, error).is_empty());
        }
    }
}

#[gpui_kit::test]
fn the_kit_page_draws_the_editor_controls_beside_the_preview(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (_view, visual, _endpoint) = rendered_kit_page(cx, seeded);
    visual.update(|window, cx| window.render_frame(cx));
    for id in [
        "kit-export",
        "kit-editor-style",
        "kit-editor-layout",
        "kit-editor-mapping",
        "kit-editor-pictures",
        "kit-custom-picture-keyboard",
        "kit-choose-keyboard-picture",
        "kit-choose-mouse-picture",
        "kit-option-row-theme",
        "kit-option-row-key-shape",
        "kit-option-row-keyboard-size",
        "kit-color-key",
        "kit-color-background",
        "kit-slider-glow-strength",
        "kit-slider-split-x",
        "kit-slider-mouse-width",
        "kit-switch-item-keyboard-visible",
        "kit-switch-item-pin-wasd-left",
    ] {
        let bounds = rendered_bounds(visual, ElementId::from(id));
        assert!(
            bounds.size.width > px(0.0),
            "{id} must be drawn with a width"
        );
        assert!(
            bounds.size.height > px(0.0),
            "{id} must be drawn with a height"
        );
    }

    // Without a kit the editor sections and the export button are not offered.
    let mut empty = crate::tests::snapshot(2, false, true);
    empty.kit = None;
    let (_view, visual, _endpoint) = rendered_kit_page(cx, empty);
    visual.update(|window, cx| window.render_frame(cx));
    for id in [
        "kit-editor-style",
        "kit-editor-layout",
        "kit-editor-mapping",
        "kit-export",
    ] {
        assert!(
            visual.update(|window, _| window.try_find(ElementId::from(id)).is_none()),
            "{id} must not be drawn without an active kit"
        );
    }
    assert!(visual.update(|window, _| window.try_find(ElementId::from("kit-empty")).is_some()));
}

#[gpui_kit::test]
fn a_theme_button_sends_an_update_patch_and_applies_the_reply(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());
    visual.update(|window, cx| window.render_frame(cx));

    visual.update(|window, cx| window.click(ElementId::from("kit-theme-neon"), cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("theme update command");
    let crate::SettingsCommand::UpdateKit { edit, reply } = command else {
        panic!("a theme click must send the update command");
    };
    assert_eq!(edit.style.theme, Some(SettingsKitTheme::Neon));
    assert_eq!(
        edit.style.key_color, None,
        "a theme change sends only the theme; the worker resolves the preset colors"
    );
    assert!(view.read_with(visual, |view, _| view.kit_edit_inflight));
    let draft_theme = view.read_with(visual, |view, _| {
        view.kit_edit_draft.as_ref().map(|draft| draft.style.theme)
    });
    assert_eq!(
        draft_theme,
        Some(SettingsKitTheme::Neon),
        "the theme button shows the chosen theme before the reply"
    );

    let mut answered = seeded;
    answered.revision = 2;
    let kit = answered.kit.as_mut().expect("seeded kit");
    kit.preview.revision = 4;
    kit.editor.style.theme = SettingsKitTheme::Neon;
    kit.editor.style.key_color = [0x14, 0x12, 0x1f, 255];
    kit.editor.style.key_shape = SettingsKitKeyShape::Pill;
    reply.respond(Ok(answered)).expect("update reply");
    visual.run_until_parked();
    let (inflight, draft, snapshot_theme) = view.read_with(visual, |view, _| {
        (
            view.kit_edit_inflight,
            view.kit_edit_draft.clone(),
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .map(|kit| kit.editor.style.theme),
        )
    });
    assert!(!inflight);
    assert!(draft.is_none(), "the confirmed draft is dropped");
    assert_eq!(snapshot_theme, Some(SettingsKitTheme::Neon));

    visual.update(|window, cx| window.render_frame(cx));
    let picker = view.read_with(visual, |view, cx| {
        view.kit_colors
            .values()
            .next()
            .and_then(|state| state.read(cx).value())
            .map(kit_editor::kit_color_from_hsla)
    });
    assert_eq!(
        picker,
        Some([0x14, 0x12, 0x1f, 255]),
        "the color picker follows the resolved theme preset"
    );
}

#[test]
fn kit_export_file_names_are_safe_and_keep_the_archive_extension() {
    assert_eq!(kit_editor::kit_export_file_name("Mochi"), "Mochi.bckit");
    assert_eq!(
        kit_editor::kit_export_file_name("My/Cat: Mochi?"),
        "My_Cat_ Mochi_.bckit"
    );
    assert_eq!(kit_editor::kit_export_file_name("  ..  "), "kit.bckit");
}

#[gpui_kit::test]
fn exporting_a_kit_sends_the_export_command_and_reports_success(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    view.update(visual, |view, cx| {
        view.run_kit_export(PathBuf::from("exports/mochi.bckit"), cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("export command");
    let crate::SettingsCommand::ExportKit { destination, reply } = command else {
        panic!("exporting must send the export command");
    };
    assert_eq!(destination, PathBuf::from("exports/mochi.bckit"));
    assert!(view.read_with(visual, |view, _| view.kit_export_pending));

    let mut exported = seeded;
    exported.revision = 2;
    reply.respond(Ok(exported)).expect("export reply");
    visual.run_until_parked();
    let (pending, success, notification) = view.read_with(visual, |view, _| {
        (
            view.kit_export_pending,
            view.kit_export_success_pending,
            view.pending_notification,
        )
    });
    assert!(!pending);
    assert!(success);
    assert_eq!(notification, None);

    view.update(visual, |view, cx| {
        view.run_kit_export(PathBuf::from("exports/mochi.bckit"), cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("second export command");
    let crate::SettingsCommand::ExportKit { reply, .. } = command else {
        panic!("retrying the export must send the export command");
    };
    let refused = SettingsError::new(SettingsErrorCode::KitExportFailed);
    reply.respond(Err(refused)).expect("export failure reply");
    visual.run_until_parked();
    let (pending, notification) = view.read_with(visual, |view, _| {
        (view.kit_export_pending, view.pending_notification)
    });
    assert!(!pending);
    assert_eq!(notification, Some(refused));
}

#[gpui_kit::test]
fn editor_edits_are_debounced_queued_and_reverted_on_refusal(cx: &mut TestAppContext) {
    use gpui_kit::component::slider::{SliderEvent, SliderValue};

    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    // Two quick slider moves wait for the quiet period and travel as one patch.
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::GlowStrength,
            &SliderEvent::Change(SliderValue::Single(75.0)),
            cx,
        );
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::KeyGap,
            &SliderEvent::Change(SliderValue::Single(12.0)),
            cx,
        );
    });
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "a slider change waits for the debounce before sending"
    );
    let (draft, pending) = view.read_with(visual, |view, _| {
        (view.kit_edit_draft.clone(), view.kit_edit_pending.clone())
    });
    assert_eq!(draft.expect("draft").style.glow_strength, 75);
    let pending = pending.expect("queued patch");
    assert_eq!(pending.style.glow_strength, Some(75));
    assert_eq!(pending.style.key_gap_percent, Some(12));

    // Releasing the slider flushes the merged patch at once.
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::GlowStrength,
            &SliderEvent::Release(SliderValue::Single(75.0)),
            cx,
        );
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("released edit command");
    let crate::SettingsCommand::UpdateKit { edit, reply } = command else {
        panic!("an editor change must send the update command");
    };
    assert_eq!(edit.style.glow_strength, Some(75));
    assert_eq!(edit.style.key_gap_percent, Some(12));
    assert!(view.read_with(visual, |view, _| view.kit_edit_inflight));

    // A change that lands while the first update is out is kept and sent when
    // the reply returns.
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::SplitX,
            &SliderEvent::Release(SliderValue::Single(70.0)),
            cx,
        );
    });
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "a second edit waits for the in-flight update"
    );

    let mut answered = seeded.clone();
    answered.revision = 2;
    let kit = answered.kit.as_mut().expect("seeded kit");
    kit.editor.style.glow_strength = 75;
    kit.editor.style.key_gap_percent = 12;
    reply.respond(Ok(answered)).expect("first update reply");
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("queued split edit");
    let crate::SettingsCommand::UpdateKit { edit, reply } = command else {
        panic!("the queued change must use the update command");
    };
    assert_eq!(edit.split_x_percent, Some(70));
    assert_eq!(
        edit.style.glow_strength, None,
        "the queued patch does not repeat the confirmed fields"
    );
    let draft_split = view.read_with(visual, |view, _| {
        view.kit_edit_draft
            .as_ref()
            .map(|draft| draft.split_x_percent)
    });
    assert_eq!(draft_split, Some(70), "the draft keeps the queued change");

    let mut answered = seeded.clone();
    answered.revision = 3;
    let kit = answered.kit.as_mut().expect("seeded kit");
    kit.editor.style.glow_strength = 75;
    kit.editor.style.key_gap_percent = 12;
    kit.editor.split_x_percent = 70;
    reply.respond(Ok(answered)).expect("second update reply");
    visual.run_until_parked();
    assert!(view.read_with(visual, |view, _| view.kit_edit_draft.is_none()));

    // A refused edit reverts the slider to the accepted value and notifies.
    visual.update(|window, cx| window.render_frame(cx));
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::KeyboardY,
            &SliderEvent::Change(SliderValue::Single(95.0)),
            cx,
        );
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::KeyboardY,
            &SliderEvent::Release(SliderValue::Single(95.0)),
            cx,
        );
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("refused candidate command");
    let crate::SettingsCommand::UpdateKit { edit, reply } = command else {
        panic!("the change must use the update command");
    };
    assert_eq!(
        edit.keyboard.placement,
        Some(SettingsKitPlacement {
            x_percent: 5,
            y_percent: 95,
            width_percent: 78,
        })
    );
    let refused = SettingsError::new(SettingsErrorCode::KitEditFailed);
    reply.respond(Err(refused)).expect("refusal reply");
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));
    let (notification, draft, slider) = view.read_with(visual, |view, cx| {
        (
            view.pending_notification,
            view.kit_edit_draft.clone(),
            view.kit_sliders
                .get(&kit_editor::KitSliderKind::KeyboardY)
                .map(|state| state.read(cx).value())
                .and_then(|value| match value {
                    SliderValue::Single(value) => Some(value),
                    SliderValue::Range(..) => None,
                }),
        )
    });
    assert_eq!(notification, Some(refused));
    assert!(draft.is_none());
    assert_eq!(
        slider,
        Some(48.0),
        "the refused slider returns to the accepted placement"
    );
    let accepted_y = view.read_with(visual, |view, _| {
        view.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.kit.as_ref())
            .map(|kit| kit.editor.keyboard.placement.y_percent)
    });
    assert_eq!(accepted_y, Some(48));
}

#[gpui_kit::test]
fn the_stream_section_starts_stops_and_reports_a_failed_start(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());
    visual.update(|window, cx| window.render_frame(cx));

    let section = rendered_bounds(visual, ElementId::from("kit-stream-section"));
    assert!(
        section.size.width > px(0.0) && section.size.height > px(0.0),
        "the OBS browser source section is drawn on the Picture kits page"
    );
    assert!(
        visual.update(|window, _| window
            .try_find(ElementId::from("kit-stream-copy"))
            .is_none()),
        "the URL and copy button are offered only while the output is running"
    );

    // A stopped output is started; the reply installs the running snapshot.
    visual.update(|window, cx| window.click(ElementId::from("kit-stream-toggle"), cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("stream output command");
    let crate::SettingsCommand::SetKitStreamOutput { enabled, reply } = command else {
        panic!("the stream button must send the stream-output command");
    };
    assert!(enabled, "a stopped output is started");
    assert!(view.read_with(visual, |view, _| view.kit_stream_pending));

    let url = "http://127.0.0.1:40123/";
    let mut running = seeded.clone();
    running.revision = 2;
    running.kit_stream = SettingsKitStream {
        enabled: true,
        url: Some(url.to_owned()),
    };
    reply.respond(Ok(running)).expect("stream start reply");
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));
    let (pending, state, notification) = view.read_with(visual, |view, _| {
        (
            view.kit_stream_pending,
            view.snapshot
                .as_ref()
                .map(|snapshot| snapshot.kit_stream.clone()),
            view.pending_notification,
        )
    });
    assert!(!pending);
    assert_eq!(
        state,
        Some(SettingsKitStream {
            enabled: true,
            url: Some(url.to_owned()),
        })
    );
    assert_eq!(notification, None);
    assert!(
        rendered_bounds(visual, ElementId::from("kit-stream-url"))
            .size
            .width
            > px(0.0),
        "the running output shows its URL"
    );
    assert!(visual.update(|window, _| {
        window
            .try_find(ElementId::from("kit-stream-copy"))
            .is_some()
    }));

    // A running output is stopped; the reply hides the URL again.
    visual.update(|window, cx| window.click(ElementId::from("kit-stream-toggle"), cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("stream stop command");
    let crate::SettingsCommand::SetKitStreamOutput { enabled, reply } = command else {
        panic!("the stream button must send the stream-output command");
    };
    assert!(!enabled, "a running output is stopped");
    assert!(view.read_with(visual, |view, _| view.kit_stream_pending));
    let mut stopped = seeded.clone();
    stopped.revision = 3;
    reply.respond(Ok(stopped)).expect("stream stop reply");
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));
    assert_eq!(
        view.read_with(visual, |view, _| view
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.kit_stream.clone())),
        Some(SettingsKitStream::default())
    );
    assert!(visual.update(|window, _| {
        window
            .try_find(ElementId::from("kit-stream-copy"))
            .is_none()
    }));

    // A failed start is reported through the global error notification and
    // leaves the controls usable.
    visual.update(|window, cx| window.click(ElementId::from("kit-stream-toggle"), cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("failed stream command");
    let crate::SettingsCommand::SetKitStreamOutput { enabled, reply } = command else {
        panic!("the stream button must send the stream-output command");
    };
    assert!(enabled);
    let failed = SettingsError::new(SettingsErrorCode::KitStreamFailed);
    reply.respond(Err(failed)).expect("stream failure reply");
    visual.run_until_parked();
    let (pending, notification) = view.read_with(visual, |view, _| {
        (view.kit_stream_pending, view.pending_notification)
    });
    assert!(!pending);
    assert_eq!(notification, Some(failed));
}

#[gpui_kit::test]
fn copying_the_stream_url_without_a_running_output_does_nothing(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, _endpoint) = rendered_kit_page(cx, seeded);
    view.update(visual, |view, cx| view.copy_kit_stream_url(cx));
    let (copied, notification) = view.read_with(visual, |view, _| {
        (
            view.kit_stream_copy_success_pending,
            view.pending_notification,
        )
    });
    assert!(!copied);
    assert_eq!(notification, None);
}

#[test]
fn stream_output_errors_have_their_own_localized_messages() {
    for (code, expected) in [
        (
            SettingsErrorCode::KitStreamFailed,
            "The local stream output could not be started",
        ),
        (
            SettingsErrorCode::KitStreamCopyFailed,
            "The URL could not be copied",
        ),
    ] {
        let error = SettingsError::new(code);
        for language in SettingsLanguage::ALL {
            let message = settings_error(language, error);
            assert!(!message.is_empty());
            if language == SettingsLanguage::English {
                assert_eq!(message, expected);
            }
        }
    }
}

#[gpui_kit::test]
fn custom_picture_buttons_send_the_picture_command_and_follow_the_flags(cx: &mut TestAppContext) {
    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());
    visual.update(|window, cx| window.render_frame(cx));
    for id in ["kit-choose-keyboard-picture", "kit-choose-mouse-picture"] {
        let bounds = rendered_bounds(visual, ElementId::from(id));
        assert!(bounds.size.width > px(0.0), "{id} must be drawn");
    }
    for id in ["kit-remove-keyboard-picture", "kit-remove-mouse-picture"] {
        assert!(
            visual.update(|window, _| window.try_find(ElementId::from(id)).is_none()),
            "{id} must stay hidden while the layer has no custom picture"
        );
    }

    view.update(visual, |view, cx| {
        view.run_kit_input_picture(
            crate::SettingsKitPictureLayer::Keyboard,
            Some(PathBuf::from("pictures/keyboard.png")),
            cx,
        );
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("picture command");
    let crate::SettingsCommand::SetKitInputPicture {
        layer,
        source,
        reply,
    } = command
    else {
        panic!("choosing a picture must send the input picture command");
    };
    assert_eq!(layer, crate::SettingsKitPictureLayer::Keyboard);
    assert_eq!(source, Some(PathBuf::from("pictures/keyboard.png")));
    assert!(view.read_with(visual, |view, _| view.kit_picture_pending));

    let mut answered = seeded.clone();
    answered.revision = 2;
    answered
        .kit
        .as_mut()
        .expect("seeded kit")
        .editor
        .keyboard_custom_picture = true;
    reply.respond(Ok(answered)).expect("picture reply");
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));
    let (pending, flagged) = view.read_with(visual, |view, _| {
        (
            view.kit_picture_pending,
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_some_and(|kit| kit.editor.keyboard_custom_picture),
        )
    });
    assert!(!pending);
    assert!(flagged);
    let bounds = rendered_bounds(visual, ElementId::from("kit-remove-keyboard-picture"));
    assert!(
        bounds.size.width > px(0.0),
        "remove must be shown once the keyboard has a picture"
    );
    assert!(visual.update(|window, _| {
        window
            .try_find(ElementId::from("kit-remove-mouse-picture"))
            .is_none()
    }));

    // Removing sends a `None` source and hides the remove button on the reply.
    view.update(visual, |view, cx| {
        view.remove_kit_picture(crate::SettingsKitPictureLayer::Keyboard, cx);
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("remove command");
    let crate::SettingsCommand::SetKitInputPicture {
        layer,
        source,
        reply,
    } = command
    else {
        panic!("removing a picture must send the input picture command");
    };
    assert_eq!(layer, crate::SettingsKitPictureLayer::Keyboard);
    assert_eq!(source, None);
    let mut removed = seeded.clone();
    removed.revision = 3;
    reply.respond(Ok(removed)).expect("remove reply");
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));
    assert!(
        visual.update(|window, _| window
            .try_find(ElementId::from("kit-remove-keyboard-picture"))
            .is_none()),
        "the remove button must disappear after the picture is removed"
    );

    // A refused picture reports the error and leaves the snapshot alone.
    view.update(visual, |view, cx| {
        view.run_kit_input_picture(
            crate::SettingsKitPictureLayer::Mouse,
            Some(PathBuf::from("pictures/bad.png")),
            cx,
        );
    });
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("refused picture command");
    let crate::SettingsCommand::SetKitInputPicture { reply, .. } = command else {
        panic!("a picture attempt must send the input picture command");
    };
    let refused = SettingsError::kit(SettingsKitFailure::PictureInvalid);
    reply.respond(Err(refused)).expect("picture refusal");
    visual.run_until_parked();
    let (pending, notification, mouse_flag) = view.read_with(visual, |view, _| {
        (
            view.kit_picture_pending,
            view.pending_notification,
            view.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.kit.as_ref())
                .is_some_and(|kit| kit.editor.mouse_custom_picture),
        )
    });
    assert!(!pending);
    assert_eq!(notification, Some(refused));
    assert!(!mouse_flag);
}

#[gpui_kit::test]
fn export_waits_for_an_unsettled_edit_and_import_cancel_flushes_it(cx: &mut TestAppContext) {
    use gpui_kit::component::slider::{SliderEvent, SliderValue};

    let mut seeded = crate::tests::snapshot(1, false, true);
    seeded.kit = Some(kit_snapshot(SettingsKitPose::Idle, Vec::new()));
    let (view, visual, endpoint) = rendered_kit_page(cx, seeded.clone());

    // A debounced slider change leaves an edit pending.
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::GlowStrength,
            &SliderEvent::Change(SliderValue::Single(80.0)),
            cx,
        );
    });
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "the edit waits for its debounce"
    );

    // Export does nothing while the edit is pending: no dialog, no command.
    view.update(visual, |view, cx| view.export_kit(cx));
    visual.run_until_parked();
    assert!(
        endpoint.try_recv().is_err(),
        "export must wait until the pending edit is applied"
    );
    assert!(view.read_with(visual, |view, _| !view.kit_export_pending));

    // An import picker that gets cancelled releases the gate and flushes the
    // queued edit instead of leaving it stranded.
    view.update(visual, |view, _| view.kit_import_pending = true);
    view.update(visual, |view, cx| view.cancel_kit_pick(None, cx));
    visual.run_until_parked();
    let command = endpoint.try_recv().expect("flushed edit after cancel");
    let crate::SettingsCommand::UpdateKit { edit, reply } = command else {
        panic!("the queued change must use the update command");
    };
    assert_eq!(edit.style.glow_strength, Some(80));
    assert!(view.read_with(visual, |view, _| {
        !view.kit_import_pending && view.kit_edit_inflight
    }));
    let mut answered = seeded.clone();
    answered.revision = 2;
    answered
        .kit
        .as_mut()
        .expect("seeded kit")
        .editor
        .style
        .glow_strength = 80;
    reply.respond(Ok(answered)).expect("edit reply");
    visual.run_until_parked();
    assert!(view.read_with(visual, |view, _| {
        view.kit_edit_draft.is_none() && !view.kit_edit_inflight && view.kit_edit_pending.is_none()
    }));

    // A refused import keeps the old kit, so a queued edit is flushed after it.
    view.update(visual, |view, cx| {
        view.on_kit_slider_event(
            kit_editor::KitSliderKind::KeyGap,
            &SliderEvent::Change(SliderValue::Single(14.0)),
            cx,
        );
    });
    visual.run_until_parked();
    view.update(visual, |view, _| {
        view.kit_import_pending = true;
    });
    view.update(visual, |view, cx| {
        view.kit_import_pending = false;
        view.apply_kit_import_result(
            Err(SettingsError::kit(SettingsKitFailure::ManifestInvalid)),
            cx,
        );
    });
    visual.run_until_parked();
    let command = endpoint
        .try_recv()
        .expect("flushed edit after refused import");
    let crate::SettingsCommand::UpdateKit { edit, .. } = command else {
        panic!("the queued change must use the update command");
    };
    assert_eq!(edit.style.key_gap_percent, Some(14));
}
