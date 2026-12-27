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
