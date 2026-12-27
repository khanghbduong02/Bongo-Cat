//! The picture kit page: empty state, loaded preview, the test box and clear.

use super::*;
use crate::{SettingsKitInfo, SettingsKitKeyboardSize, SettingsKitPreview};
use image::ImageEncoder as _;

fn kit_png(red: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([red, 80, 120, 255]));
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(image.as_raw(), 4, 4, image::ExtendedColorType::Rgba8)
        .expect("encode test PNG");
    bytes
}

fn kit_snapshot(pose: SettingsKitPose, pressed: Vec<SettingsKitTestInput>) -> SettingsKitSnapshot {
    SettingsKitSnapshot {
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
