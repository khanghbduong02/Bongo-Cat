//! The picture-kit test-box vocabulary and its three typed commands.

use super::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The window keeps pressed controls in a `BTreeSet`, so the derived enum order
/// must stay the canonical order used for snapshots and lists.
#[test]
fn test_box_inputs_keep_canonical_order_when_sorted() {
    let unique = SettingsKitTestInput::ALL
        .into_iter()
        .collect::<BTreeSet<_>>();
    assert_eq!(unique.len(), SettingsKitTestInput::ALL.len());
    let mut sorted = SettingsKitTestInput::ALL.to_vec();
    sorted.sort();
    assert_eq!(sorted, SettingsKitTestInput::ALL.to_vec());
}

#[test]
fn kit_commands_carry_their_typed_requests_and_replies() {
    let (client, endpoint) = SettingsClient::bounded(2);
    let worker = thread::spawn(move || {
        let SettingsCommand::ImportKit { source, reply } =
            endpoint.recv_blocking().expect("import command")
        else {
            panic!("unexpected first kit command");
        };
        assert_eq!(source, PathBuf::from("kits/mochi"));
        reply
            .respond(Ok(snapshot(2, false, true)))
            .expect("import reply");

        let SettingsCommand::SetKitPreviewInputs { inputs, reply } =
            endpoint.recv_blocking().expect("preview inputs command")
        else {
            panic!("unexpected second kit command");
        };
        assert_eq!(
            inputs,
            vec![SettingsKitTestInput::KeyA, SettingsKitTestInput::KeyL]
        );
        reply
            .respond(Ok(snapshot(3, false, true)))
            .expect("preview inputs reply");

        let SettingsCommand::ClearKit { reply } = endpoint.recv_blocking().expect("clear command")
        else {
            panic!("unexpected third kit command");
        };
        reply
            .respond(Ok(snapshot(4, false, true)))
            .expect("clear reply");
    });

    let imported = client
        .import_kit_blocking(PathBuf::from("kits/mochi"))
        .expect("import snapshot");
    assert_eq!(imported.revision, 2);
    let previewed = client
        .set_kit_preview_inputs_blocking(vec![
            SettingsKitTestInput::KeyA,
            SettingsKitTestInput::KeyL,
        ])
        .expect("preview inputs snapshot");
    assert_eq!(previewed.revision, 3);
    let cleared = client.clear_kit_blocking().expect("clear snapshot");
    assert_eq!(cleared.revision, 4);
    worker.join().expect("worker join");
}

#[test]
fn update_and_export_kit_commands_carry_their_payloads() {
    let (client, endpoint) = SettingsClient::bounded(2);
    let worker = thread::spawn(move || {
        let SettingsCommand::UpdateKit { edit, reply } =
            endpoint.recv_blocking().expect("update command")
        else {
            panic!("unexpected first command");
        };
        assert_eq!(
            edit.style.theme,
            Some(SettingsKitTheme::Neon),
            "the patch carries the theme change"
        );
        assert_eq!(edit.style.glow_strength, None);
        assert_eq!(edit.split_x_percent, Some(65));
        assert_eq!(
            edit.keyboard.placement,
            Some(SettingsKitPlacement {
                x_percent: 10,
                y_percent: 20,
                width_percent: 50,
            })
        );
        reply
            .respond(Ok(snapshot(5, false, true)))
            .expect("update reply");

        let SettingsCommand::ExportKit { destination, reply } =
            endpoint.recv_blocking().expect("export command")
        else {
            panic!("unexpected second command");
        };
        assert_eq!(destination, PathBuf::from("exports/mochi.bckit"));
        reply
            .respond(Ok(snapshot(6, false, true)))
            .expect("export reply");
    });

    let edit = SettingsKitEdit {
        style: SettingsKitStyleEdit {
            theme: Some(SettingsKitTheme::Neon),
            ..Default::default()
        },
        keyboard: SettingsKitKeyboardEdit {
            placement: Some(SettingsKitPlacement {
                x_percent: 10,
                y_percent: 20,
                width_percent: 50,
            }),
            ..Default::default()
        },
        split_x_percent: Some(65),
        ..Default::default()
    };
    let updated = client.update_kit_blocking(edit).expect("update snapshot");
    assert_eq!(updated.revision, 5);
    let exported = client
        .export_kit_blocking(PathBuf::from("exports/mochi.bckit"))
        .expect("export snapshot");
    assert_eq!(exported.revision, 6);
    worker.join().expect("worker join");
}

#[test]
fn stream_output_command_carries_its_switch_and_answers_with_the_url() {
    let (client, endpoint) = SettingsClient::bounded(2);
    let worker = thread::spawn(move || {
        let SettingsCommand::SetKitStreamOutput { enabled, reply } =
            endpoint.recv_blocking().expect("start command")
        else {
            panic!("unexpected first stream command");
        };
        assert!(enabled, "the start command asks for the running output");
        let mut running = snapshot(7, false, true);
        running.kit_stream = SettingsKitStream {
            enabled: true,
            url: Some("http://127.0.0.1:40100/".to_owned()),
        };
        reply.respond(Ok(running)).expect("start reply");

        let SettingsCommand::SetKitStreamOutput { enabled, reply } =
            endpoint.recv_blocking().expect("stop command")
        else {
            panic!("unexpected second stream command");
        };
        assert!(!enabled, "the stop command asks for the stopped output");
        reply
            .respond(Ok(snapshot(8, false, true)))
            .expect("stop reply");
    });

    let started = client
        .set_kit_stream_output_blocking(true)
        .expect("start snapshot");
    assert!(started.kit_stream.enabled);
    assert_eq!(
        started.kit_stream.url.as_deref(),
        Some("http://127.0.0.1:40100/")
    );
    assert_eq!(started.revision, 7);
    let stopped = client
        .set_kit_stream_output_blocking(false)
        .expect("stop snapshot");
    assert_eq!(stopped.kit_stream, SettingsKitStream::default());
    assert_eq!(stopped.revision, 8);
    assert_eq!(
        crate::SettingsKitStream::default(),
        SettingsKitStream {
            enabled: false,
            url: None,
        }
    );
    worker.join().expect("worker join");
}

#[test]
fn kit_stream_failure_has_its_own_stable_code_and_message() {
    let error = SettingsError::new(SettingsErrorCode::KitStreamFailed);
    assert_eq!(error.code().as_str(), "kit_stream_failed");
    assert_eq!(
        error.to_string(),
        "The local stream output could not be started"
    );
}

#[test]
fn kit_edit_and_export_errors_have_their_own_messages() {
    for (code, expected) in [
        (
            SettingsErrorCode::KitEditFailed,
            "The kit change could not be applied",
        ),
        (
            SettingsErrorCode::KitExportFailed,
            "The kit could not be exported",
        ),
    ] {
        let error = SettingsError::new(code);
        assert_eq!(error.kit_failure(), None);
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn input_picture_command_carries_its_layer_and_optional_source() {
    let (client, endpoint) = SettingsClient::bounded(2);
    let worker = thread::spawn(move || {
        let SettingsCommand::SetKitInputPicture {
            layer,
            source,
            reply,
        } = endpoint.recv_blocking().expect("picture command")
        else {
            panic!("unexpected first picture command");
        };
        assert_eq!(layer, SettingsKitPictureLayer::Keyboard);
        assert_eq!(source, Some(PathBuf::from("pictures/keyboard.png")));
        reply
            .respond(Ok(snapshot(9, false, true)))
            .expect("picture reply");

        let SettingsCommand::SetKitInputPicture {
            layer,
            source,
            reply,
        } = endpoint.recv_blocking().expect("remove picture command")
        else {
            panic!("unexpected second picture command");
        };
        assert_eq!(layer, SettingsKitPictureLayer::Mouse);
        assert_eq!(source, None);
        reply
            .respond(Ok(snapshot(10, false, true)))
            .expect("remove reply");
    });

    let attached = client
        .set_kit_input_picture_blocking(
            SettingsKitPictureLayer::Keyboard,
            Some(PathBuf::from("pictures/keyboard.png")),
        )
        .expect("picture snapshot");
    assert_eq!(attached.revision, 9);
    let removed = client
        .set_kit_input_picture_blocking(SettingsKitPictureLayer::Mouse, None)
        .expect("remove snapshot");
    assert_eq!(removed.revision, 10);
    worker.join().expect("worker join");
}
