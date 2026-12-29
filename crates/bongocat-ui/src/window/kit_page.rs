//! The picture kit page: import a validated kit, edit its input style and
//! layout, export it, clear it, and test its poses.
//!
//! The page never reads or writes a kit itself. It asks the settings worker to
//! import a folder or `.bckit` archive, apply one editor patch, export the kit
//! or clear the active kit, and draws only what the snapshot carries: kit
//! summary, non-blocking art warnings, the pose that matches the test box and
//! that pose's PNG bytes, decoded once per preview revision, and the editor
//! controls. The page's picker, clear, export, editor and test-box state
//! machines live in `kit_actions.rs`, `kit_editor.rs` and this file's
//! `loaded_sections` layout.

use super::*;
use gpui_kit::AnyElement;
use gpui_kit::base::TestSupportExt as _;

pub(super) fn content(
    view: &mut SettingsView,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
    snapshot: Option<&SettingsSnapshot>,
    tokens: Tokens,
) -> Stateful<Div> {
    let language = snapshot.map_or(SettingsLanguage::English, |snapshot| {
        snapshot.resolved_language
    });
    let locale = language.catalog_locale();
    view.sync_kit_state(snapshot, window, cx);
    let busy = view.kit_import_pending
        || view.kit_clear_pending
        || view.kit_export_pending
        || view.kit_picture_pending;
    let edit_unsettled = view.kit_edit_pending.is_some() || view.kit_edit_inflight;
    let has_kit = snapshot
        .and_then(|snapshot| snapshot.kit.as_ref())
        .is_some();
    let folder_view = cx.entity();
    let import_folder = Button::new("kit-import-folder")
        .primary()
        .label(bongocat_i18n::text(locale, "kit.import.folder"))
        .disabled(busy)
        .on_click(move |_, _, cx| {
            folder_view.update(cx, |view, cx| view.choose_kit_folder(cx));
        });
    let archive_view = cx.entity();
    let import_archive = Button::new("kit-import-archive")
        .label(bongocat_i18n::text(locale, "kit.import.archive"))
        .with_variant(ButtonVariant::Default)
        .disabled(busy)
        .on_click(move |_, _, cx| {
            archive_view.update(cx, |view, cx| view.choose_kit_archive(cx));
        });
    let export_view = cx.entity();
    let export_kit = Button::new("kit-export")
        .label(bongocat_i18n::text(locale, "kit.export.action"))
        .with_variant(ButtonVariant::Default)
        .disabled(busy || edit_unsettled)
        .on_click(move |_, _, cx| {
            export_view.update(cx, |view, cx| view.export_kit(cx));
        });
    let clear_view = cx.entity();
    let clear_kit = Button::new("kit-clear")
        .label(bongocat_i18n::text(locale, "kit.clear"))
        .with_variant(ButtonVariant::Default)
        .disabled(busy)
        .on_click(move |_, _, cx| {
            clear_view.update(cx, |view, cx| view.clear_kit(cx));
        });
    let header = div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .text_sm()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "kit.description")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(import_folder)
                .child(import_archive)
                .when(has_kit, |el| el.child(export_kit))
                .when(has_kit, |el| el.child(clear_kit)),
        );
    let editor = view.kit_edit_state();
    let stream_state = snapshot.map(|snapshot| &snapshot.kit_stream);
    let stream_pending = view.kit_stream_pending;
    let handle = cx.entity();
    let body = match snapshot.and_then(|snapshot| snapshot.kit.as_ref()) {
        Some(kit) => loaded_sections(
            kit,
            &view.kit_test_inputs,
            view.kit_preview_image.as_ref(),
            editor.as_ref(),
            &handle,
            &view.kit_sliders,
            &view.kit_colors,
            busy,
            locale,
            cx,
            tokens,
        ),
        None => empty_state(locale, tokens),
    };
    let stream = stream_section(
        &handle,
        stream_state.is_some_and(|stream| stream.enabled),
        stream_state.and_then(|stream| stream.url.as_deref()),
        stream_pending,
        locale,
        tokens,
    );
    div()
        .id("kit-content")
        .min_w_0()
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .text_color(tokens.text)
        .child(
            div()
                .id("kit-scroll")
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .pb_4()
                        .child(header)
                        .child(stream)
                        .child(body),
                ),
        )
}

fn empty_state(locale: &'static str, tokens: Tokens) -> AnyElement {
    div()
        .id("kit-empty")
        .test_support()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .child(
            div()
                .font_semibold()
                .child(bongocat_i18n::text(locale, "kit.empty.title")),
        )
        .child(
            div()
                .text_sm()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "kit.empty.body")),
        )
        .child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "kit.size_guide")),
        )
        .into_any_element()
}

pub(super) fn section(tokens: Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
}

/// The local OBS browser-source section: start or stop the localhost output
/// and, while it runs, show and copy the URL OBS should load.
fn stream_section(
    handle: &Entity<SettingsView>,
    running: bool,
    url: Option<&str>,
    pending: bool,
    locale: &'static str,
    tokens: Tokens,
) -> AnyElement {
    let toggle_handle = handle.clone();
    let toggle_label = if running {
        bongocat_i18n::text(locale, "kit.stream.stop")
    } else {
        bongocat_i18n::text(locale, "kit.stream.start")
    };
    let toggle = if running {
        Button::new("kit-stream-toggle")
            .label(toggle_label)
            .with_variant(ButtonVariant::Default)
    } else {
        Button::new("kit-stream-toggle")
            .label(toggle_label)
            .primary()
    }
    .disabled(pending)
    .on_click(move |_, _, cx| {
        toggle_handle.update(cx, |view, cx| view.toggle_kit_stream(cx));
    });
    let mut section = section(tokens)
        .id("kit-stream-section")
        .test_support()
        .child(
            div()
                .font_semibold()
                .child(bongocat_i18n::text(locale, "kit.stream.title")),
        )
        .child(
            div()
                .text_sm()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "kit.stream.description")),
        )
        .child(div().flex().items_center().gap_2().child(toggle));
    if let Some(url) = url {
        let copy_handle = handle.clone();
        let copy = Button::new("kit-stream-copy")
            .label(bongocat_i18n::text(locale, "kit.stream.copy"))
            .with_variant(ButtonVariant::Default)
            .on_click(move |_, _, cx| {
                copy_handle.update(cx, |view, cx| view.copy_kit_stream_url(cx));
            });
        section = section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(tokens.muted)
                            .child(bongocat_i18n::text(locale, "kit.stream.url_label")),
                    )
                    .child(
                        div()
                            .id("kit-stream-url")
                            .test_support()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(tokens.border)
                                    .bg(tokens.overlay)
                                    .text_sm()
                                    .child(url.to_owned()),
                            )
                            .child(copy),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(tokens.muted)
                    .child(bongocat_i18n::text(locale, "kit.stream.url_hint")),
            );
    }
    section.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn loaded_sections(
    kit: &SettingsKitSnapshot,
    pressed: &BTreeSet<SettingsKitTestInput>,
    image: Option<&(u64, Arc<gpui_kit::Image>)>,
    editor: Option<&SettingsKitEditor>,
    handle: &Entity<SettingsView>,
    sliders: &BTreeMap<KitSliderKind, Entity<gpui_kit::component::slider::SliderState>>,
    colors: &BTreeMap<KitColorKind, Entity<gpui_kit::component::color_picker::ColorPickerState>>,
    busy: bool,
    locale: &'static str,
    cx: &mut Context<SettingsView>,
    tokens: Tokens,
) -> AnyElement {
    let info = &kit.info;
    let preview = &kit.preview;
    let mut summary = section(tokens).id("kit-summary").test_support().child(
        div()
            .font_semibold()
            .text_size(px(16.0))
            .child(info.name.clone()),
    );
    if let Some(author) = info
        .author
        .as_ref()
        .filter(|author| !author.trim().is_empty())
    {
        summary = summary.child(div().text_sm().text_color(tokens.muted).child(
            bongocat_i18n::format_text(locale, "kit.summary.author", &[("author", author.clone())]),
        ));
    }
    if let Some(description) = info
        .description
        .as_ref()
        .filter(|description| !description.trim().is_empty())
    {
        summary = summary.child(div().text_sm().child(description.clone()));
    }
    let meta = vec![
        div()
            .text_sm()
            .text_color(tokens.muted)
            .child(bongocat_i18n::format_text(
                locale,
                "kit.summary.canvas",
                &[
                    ("width", info.canvas_width.to_string()),
                    ("height", info.canvas_height.to_string()),
                ],
            ))
            .into_any_element(),
        div()
            .text_sm()
            .text_color(tokens.muted)
            .child(bongocat_i18n::format_text(
                locale,
                "kit.summary.files",
                &[("count", info.file_count.to_string())],
            ))
            .into_any_element(),
        div()
            .text_sm()
            .text_color(tokens.muted)
            .child(bongocat_i18n::format_text(
                locale,
                "kit.summary.keyboard",
                &[("keys", info.keyboard_key_count.to_string())],
            ))
            .into_any_element(),
    ];
    summary = summary
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .children(meta),
        )
        .child(
            div()
                .text_sm()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "kit.active_hint")),
        );

    let mut column = div().w_full().flex().flex_col().gap_4().child(summary);

    if !info.warnings.is_empty() {
        let warnings = info
            .warnings
            .iter()
            .map(|warning| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .text_sm()
                    .text_color(tokens.muted)
                    .child(
                        div()
                            .mt(px(6.0))
                            .flex_none()
                            .size(px(4.0))
                            .rounded_full()
                            .bg(tokens.muted),
                    )
                    .child(warning_text(locale, warning))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        column = column.child(
            section(tokens)
                .id("kit-warnings")
                .test_support()
                .child(
                    div()
                        .font_semibold()
                        .child(bongocat_i18n::text(locale, "kit.warnings.title")),
                )
                .children(warnings),
        );
    }

    let mut preview_section = section(tokens).id("kit-preview").test_support().child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .font_semibold()
                    .child(bongocat_i18n::text(locale, "kit.preview.title")),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(tokens.accent)
                    .child(bongocat_i18n::text(locale, pose_label_key(preview.pose))),
            ),
    );
    let frame = div()
        .id("kit-preview-frame")
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .max_w(px(420.0))
        .h(px(260.0))
        .overflow_hidden()
        .rounded_md()
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.overlay);
    preview_section = match image {
        Some((_, image)) => preview_section.child(
            frame.child(
                img(Arc::clone(image))
                    .max_w_full()
                    .max_h_full()
                    .object_fit(ObjectFit::Contain),
            ),
        ),
        None => preview_section.child(frame),
    };
    column = column.child(preview_section);

    if let Some(editor) = editor {
        for section in
            kit_editor::editor_sections(handle, sliders, colors, editor, busy, locale, tokens)
        {
            column = column.child(section);
        }
    }

    let mut controls = Vec::new();
    for (index, input) in SettingsKitTestInput::ALL.into_iter().enumerate() {
        let selected = pressed.contains(&input);
        let handle = cx.entity();
        controls.push(
            div()
                .id(("kit-test-input", index))
                .test_support()
                .child(
                    Button::new(SharedString::from(format!("kit-test-input-{index}")))
                        .label(bongocat_i18n::text(locale, test_input_label_key(input)))
                        .toggled(selected)
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            handle.update(cx, |view, cx| view.toggle_kit_test_input(input, cx));
                        }),
                )
                .into_any_element(),
        );
    }
    let release_view = cx.entity();
    let release_all = Button::new("kit-release-all")
        .label(bongocat_i18n::text(locale, "kit.test_box.release_all"))
        .with_variant(ButtonVariant::Default)
        .disabled(pressed.is_empty() || busy)
        .on_click(move |_, _, cx| {
            release_view.update(cx, |view, cx| view.release_kit_test_inputs(cx));
        });
    let test_box = section(tokens)
        .id("kit-test-box")
        .test_support()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .font_semibold()
                        .child(bongocat_i18n::text(locale, "kit.test_box.title")),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(tokens.muted)
                        .child(bongocat_i18n::text(locale, "kit.test_box.hint")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(controls),
        )
        .child(release_all);
    column.child(test_box).into_any_element()
}

fn warning_text(locale: &'static str, warning: &SettingsKitWarning) -> String {
    match warning {
        SettingsKitWarning::LowResolution {
            file,
            width,
            height,
        } => bongocat_i18n::format_text(
            locale,
            "kit.warnings.low_resolution",
            &[
                ("file", file.clone()),
                ("width", width.to_string()),
                ("height", height.to_string()),
            ],
        ),
        SettingsKitWarning::MissingAlphaChannel { file } => bongocat_i18n::format_text(
            locale,
            "kit.warnings.missing_alpha_channel",
            &[("file", file.clone())],
        ),
        SettingsKitWarning::FullyOpaque { file } => bongocat_i18n::format_text(
            locale,
            "kit.warnings.fully_opaque",
            &[("file", file.clone())],
        ),
    }
}

const fn pose_label_key(pose: SettingsKitPose) -> &'static str {
    match pose {
        SettingsKitPose::Idle => "kit.pose.idle",
        SettingsKitPose::LeftPaw => "kit.pose.left_paw",
        SettingsKitPose::RightPaw => "kit.pose.right_paw",
        SettingsKitPose::BothPaws => "kit.pose.both_paws",
    }
}

const fn test_input_label_key(input: SettingsKitTestInput) -> &'static str {
    match input {
        SettingsKitTestInput::KeyW => "kit.test_box.key_w",
        SettingsKitTestInput::KeyA => "kit.test_box.key_a",
        SettingsKitTestInput::KeyS => "kit.test_box.key_s",
        SettingsKitTestInput::KeyD => "kit.test_box.key_d",
        SettingsKitTestInput::KeyL => "kit.test_box.key_l",
        SettingsKitTestInput::Enter => "kit.test_box.key_enter",
        SettingsKitTestInput::LeftShift => "kit.test_box.key_shift",
        SettingsKitTestInput::LeftControl => "kit.test_box.key_control",
        SettingsKitTestInput::Space => "kit.test_box.key_space",
        SettingsKitTestInput::MouseLeft => "kit.test_box.mouse_left",
        SettingsKitTestInput::MouseRight => "kit.test_box.mouse_right",
        SettingsKitTestInput::WheelUp => "kit.test_box.wheel_up",
        SettingsKitTestInput::WheelDown => "kit.test_box.wheel_down",
    }
}
