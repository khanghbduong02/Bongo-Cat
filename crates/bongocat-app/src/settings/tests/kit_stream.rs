//! Starting and stopping the local OBS browser-source stream output.

use super::*;
use bongocat_ui_protocol::SettingsKitStream;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Send one plain HTTP/1.1 request to the local output and read the reply.
fn http_get(url: &str, path: &str) -> String {
    let authority = url
        .strip_prefix("http://")
        .and_then(|rest| rest.split('/').next())
        .expect("the stream output url is plain http");
    let mut stream = TcpStream::connect(authority).expect("connect to the stream output");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("read timeout");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n"
    )
    .expect("send request");
    let mut reply = String::new();
    stream.read_to_string(&mut reply).expect("read reply");
    reply
}

fn address_of(url: &str) -> SocketAddr {
    url.strip_prefix("http://")
        .and_then(|rest| rest.split('/').next())
        .and_then(|authority| authority.parse().ok())
        .expect("the stream output url names a socket address")
}

#[test]
fn service_starts_and_stops_the_local_stream_output() {
    let base = tempdir().expect("temporary storage");
    let layout = StorageLayout::under(base.path(), crate::BUILD_ENVIRONMENT);
    let application = Application::start_with_layout(layout).expect("application start");
    let service = ApplicationSettingsService::start(application).expect("service start");
    let client = service.client();
    let initial = client.read_snapshot_blocking().expect("initial snapshot");
    assert_eq!(initial.kit_stream, SettingsKitStream::default());

    let started = client
        .set_kit_stream_output_blocking(true)
        .expect("start stream output");
    assert!(started.kit_stream.enabled);
    let url = started
        .kit_stream
        .url
        .clone()
        .expect("a running output has a url");
    assert!(
        url.starts_with("http://127.0.0.1:"),
        "the output listens on localhost only: {url}"
    );
    assert!(
        started.revision > initial.revision,
        "starting the output moves the snapshot revision"
    );
    assert_eq!(
        started.config_revision, initial.config_revision,
        "the stream output writes no configuration"
    );
    let page = http_get(&url, "/");
    assert!(
        page.starts_with("HTTP/1.1 200"),
        "the browser source page is served: {page}"
    );
    assert!(
        page.contains("background: transparent"),
        "the served page keeps the browser source transparent"
    );
    let probed = client
        .read_snapshot_revision_blocking()
        .expect("probed revision");
    assert_eq!(
        probed, started.revision,
        "a probed revision matches the next snapshot revision"
    );

    let repeated = client
        .set_kit_stream_output_blocking(true)
        .expect("repeat start");
    assert_eq!(
        repeated.revision, started.revision,
        "enabling a running output changes nothing"
    );
    assert_eq!(repeated.kit_stream, started.kit_stream);

    let stopped = client
        .set_kit_stream_output_blocking(false)
        .expect("stop stream output");
    assert_eq!(stopped.kit_stream, SettingsKitStream::default());
    assert!(
        stopped.revision > repeated.revision,
        "stopping the output moves the snapshot revision"
    );
    assert!(
        TcpStream::connect_timeout(&address_of(&url), Duration::from_millis(500)).is_err(),
        "stopping the output closes its port"
    );
    let stopped_again = client
        .set_kit_stream_output_blocking(false)
        .expect("repeat stop");
    assert_eq!(
        stopped_again.revision, stopped.revision,
        "disabling a stopped output changes nothing"
    );

    // Starting again binds a fresh server after the previous one stopped.
    let restarted = client
        .set_kit_stream_output_blocking(true)
        .expect("restart stream output");
    assert!(restarted.kit_stream.enabled);
    let restarted_url = restarted
        .kit_stream
        .url
        .clone()
        .expect("the restarted output has a url");
    assert!(restarted.revision > stopped.revision);
    assert!(
        http_get(&restarted_url, "/revision").starts_with("HTTP/1.1 200"),
        "the restarted output answers requests"
    );

    client.shutdown_blocking().expect("service shutdown");
    service.join().expect("service join");
    assert!(
        TcpStream::connect_timeout(&address_of(&restarted_url), Duration::from_millis(500))
            .is_err(),
        "shutting down the service stops the output and closes its port"
    );
}
