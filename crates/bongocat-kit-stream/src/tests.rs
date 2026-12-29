use super::{KitStreamFrameSlot, KitStreamServer};
use bongocat_kit_render::PictureBitmap;
use image::{DynamicImage, ImageFormat, Rgba};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

fn frame(width: u32, height: u32, pixels: &[[u8; 4]]) -> Arc<PictureBitmap> {
    let mut bytes = Vec::with_capacity(pixels.len() * 4);
    for pixel in pixels {
        bytes.extend_from_slice(pixel);
    }
    Arc::new(PictureBitmap {
        width,
        height,
        pixels: bytes,
    })
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("text response body")
    }

    fn decode_png(&self) -> DynamicImage {
        image::load_from_memory_with_format(&self.body, ImageFormat::Png)
            .expect("frame.png decodes as PNG")
    }
}

fn request(addr: SocketAddr, method: &str, target: &str) -> io::Result<Response> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let text =
        format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(text.as_bytes())?;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    parse_response(&bytes)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "malformed HTTP response"))
}

fn parse_response(bytes: &[u8]) -> Option<Response> {
    let split = bytes.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&bytes[..split]).ok()?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let headers = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_owned(), value.trim().to_owned()))
        })
        .collect();
    Some(Response {
        status,
        headers,
        body: bytes[split + 4..].to_vec(),
    })
}

#[test]
fn the_browser_source_page_is_transparent_and_polls_the_local_revision() {
    let slot = KitStreamFrameSlot::new();
    let server = KitStreamServer::start(slot).expect("start stream server");
    assert_eq!(server.url(), format!("http://{}/", server.local_addr()));

    let page = request(server.local_addr(), "GET", "/").expect("GET /");
    assert_eq!(page.status, 200);
    assert_eq!(
        page.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(page.header("cache-control"), Some("no-store"));
    let body = page.text();
    assert!(body.contains("background: transparent"));
    assert!(body.contains("object-fit: contain"));
    assert!(body.contains("fetch('/revision'"));
    assert!(body.contains("'/frame.png?rev='"));
    assert!(!body.contains("http://"));
    assert!(!body.contains("https://"));
}

fn request_with_host(addr: SocketAddr, host: &str) -> io::Result<Response> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let text = format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(text.as_bytes())?;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    parse_response(&bytes)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "malformed HTTP response"))
}

#[test]
fn requests_for_another_host_are_refused() {
    let slot = KitStreamFrameSlot::new();
    let server = KitStreamServer::start(slot).expect("start stream server");
    let addr = server.local_addr();
    let port = addr.port();
    for host in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        "127.0.0.1".to_owned(),
    ] {
        let response = request_with_host(addr, &host).expect("local host request");
        assert_eq!(response.status, 200, "host {host}");
    }
    for host in [
        "evil.example".to_owned(),
        format!("evil.example:{port}"),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
    ] {
        let response = request_with_host(addr, &host).expect("foreign host request");
        assert_eq!(response.status, 404, "host {host}");
    }
}

#[test]
fn revision_and_png_frame_follow_published_bitmaps() {
    let slot = KitStreamFrameSlot::new();
    let server = KitStreamServer::start(slot.clone()).expect("start stream server");
    let addr = server.local_addr();

    let revision = request(addr, "GET", "/revision").expect("GET /revision");
    assert_eq!(revision.status, 200);
    assert_eq!(revision.text(), "0");
    let missing = request(addr, "GET", "/frame.png").expect("GET /frame.png without a frame");
    assert_eq!(missing.status, 404);
    assert_eq!(missing.header("cache-control"), Some("no-store"));

    // Premultiplied RGBA8: transparent, opaque red, half-alpha, opaque white.
    let first = frame(
        2,
        2,
        &[
            [0, 0, 0, 0],
            [255, 0, 0, 255],
            [64, 32, 16, 128],
            [0, 0, 0, 255],
        ],
    );
    slot.publish(Some(Arc::clone(&first)));
    assert_eq!(slot.revision(), 1);
    assert!(Arc::ptr_eq(&slot.latest().expect("latest frame"), &first));
    assert_eq!(
        request(addr, "GET", "/revision")
            .expect("GET /revision")
            .text(),
        "1"
    );

    let png = request(addr, "GET", "/frame.png?rev=1").expect("GET /frame.png");
    assert_eq!(png.status, 200);
    assert_eq!(png.header("content-type"), Some("image/png"));
    assert_eq!(
        png.header("content-length"),
        Some(png.body.len().to_string().as_str())
    );
    let decoded = png.decode_png().to_rgba8();
    assert_eq!(decoded.dimensions(), (2, 2));
    assert_eq!(*decoded.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
    assert_eq!(*decoded.get_pixel(1, 0), Rgba([255, 0, 0, 255]));
    // 64/128 * 255 rounds to 128, 32/128 * 255 rounds to 64, 16/128 * 255 to 32.
    assert_eq!(*decoded.get_pixel(0, 1), Rgba([128, 64, 32, 128]));
    assert_eq!(*decoded.get_pixel(1, 1), Rgba([0, 0, 0, 255]));

    // Publishing the same frame again is not a change.
    slot.publish(Some(Arc::clone(&first)));
    assert_eq!(slot.revision(), 1);
    let repeated = request(addr, "GET", "/frame.png?rev=1").expect("GET repeated frame");
    assert_eq!(repeated.body, png.body);
    assert_eq!(
        slot.latest().map(|latest| (*latest).clone()),
        Some((*first).clone())
    );

    // A new frame moves the revision and is served with the next request.
    let second = frame(1, 1, &[[0, 0, 255, 255]]);
    slot.publish(Some(second));
    assert_eq!(
        request(addr, "GET", "/revision")
            .expect("GET /revision")
            .text(),
        "2"
    );
    let updated = request(addr, "GET", "/frame.png?rev=2").expect("GET updated frame");
    assert_eq!(updated.status, 200);
    let updated = updated.decode_png().to_rgba8();
    assert_eq!(updated.dimensions(), (1, 1));
    assert_eq!(*updated.get_pixel(0, 0), Rgba([0, 0, 255, 255]));

    // Clearing the picture hides it and moves the revision once.
    slot.publish(None);
    assert_eq!(slot.revision(), 3);
    assert!(slot.latest().is_none());
    slot.publish(None);
    assert_eq!(slot.revision(), 3);
    assert_eq!(
        request(addr, "GET", "/revision")
            .expect("GET /revision")
            .text(),
        "3"
    );
    let cleared = request(addr, "GET", "/frame.png?rev=3").expect("GET cleared frame");
    assert_eq!(cleared.status, 404);
}

#[test]
fn head_non_get_and_unknown_routes_are_bounded() {
    let slot = KitStreamFrameSlot::new();
    slot.publish(Some(frame(1, 1, &[[10, 20, 30, 255]])));
    let server = KitStreamServer::start(slot).expect("start stream server");
    let addr = server.local_addr();

    let get_page = request(addr, "GET", "/").expect("GET /");
    let head_page = request(addr, "HEAD", "/").expect("HEAD /");
    assert_eq!(head_page.status, 200);
    assert!(head_page.body.is_empty());
    assert_eq!(
        head_page.header("content-length"),
        Some(get_page.body.len().to_string().as_str())
    );

    let post = request(addr, "POST", "/").expect("POST /");
    assert_eq!(post.status, 405);
    assert_eq!(post.header("allow"), Some("GET, HEAD"));

    let missing = request(addr, "GET", "/nope").expect("GET /nope");
    assert_eq!(missing.status, 404);
    let no_frame = request(addr, "HEAD", "/frame.png").expect("HEAD /frame.png");
    assert_eq!(no_frame.status, 200);
    assert!(no_frame.body.is_empty());
}

#[test]
fn oversized_and_stalled_clients_do_not_stop_the_server() {
    let slot = KitStreamFrameSlot::new();
    let server = KitStreamServer::start(slot).expect("start stream server");
    let addr = server.local_addr();

    // A header larger than the request cap is refused and closes the socket.
    let mut oversized = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    oversized
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    oversized
        .write_all(b"GET / HTTP/1.1\r\nX-Pad: ")
        .expect("write request head");
    let pad = vec![b'a'; 12 * 1024];
    let _ = oversized.write_all(&pad);
    let mut response = Vec::new();
    let _ = oversized.read_to_end(&mut response);
    assert_eq!(
        parse_response(&response).map(|response| response.status),
        Some(400)
    );

    // A client that connects and never sends a request must not delay other
    // requests: `/revision` is served while the stalled socket is still open.
    let mut stalled = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    stalled
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    let started = Instant::now();
    let revision =
        request(addr, "GET", "/revision").expect("GET /revision behind a stalled client");
    assert_eq!(revision.status, 200);
    assert_eq!(revision.text(), "0");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "a stalled client must not delay the revision poll: {:?}",
        started.elapsed()
    );
    // The server closes the stalled request after the request deadline.
    let mut response = Vec::new();
    let _ = stalled.read_to_end(&mut response);
    assert_eq!(
        parse_response(&response).map(|response| response.status),
        Some(400)
    );
    assert!(started.elapsed() < Duration::from_secs(4));
    assert_eq!(
        request(addr, "GET", "/revision")
            .expect("GET /revision")
            .status,
        200
    );
}

#[test]
fn a_slow_drip_request_is_cut_at_the_deadline_without_blocking_polls() {
    let slot = KitStreamFrameSlot::new();
    let server = KitStreamServer::start(slot).expect("start stream server");
    let addr = server.local_addr();

    // The client sends one request byte every 200 ms and never finishes the
    // request head. Every `/revision` poll in between must still answer fast.
    let mut drip = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    drip.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    drip.set_write_timeout(Some(Duration::from_secs(2)))
        .expect("write timeout");
    drip.write_all(b"G").expect("write first request byte");
    let started = Instant::now();
    for _ in 0..12 {
        let poll = Instant::now();
        let revision = request(addr, "GET", "/revision").expect("GET /revision");
        assert_eq!(revision.status, 200);
        assert_eq!(revision.text(), "0");
        assert!(
            poll.elapsed() < Duration::from_millis(500),
            "a poll must not wait for the slow request: {:?}",
            poll.elapsed()
        );
        if drip.write_all(b"E").is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    // The server cuts the slow request at the request deadline (1.5 s) and
    // closes it; it does not hold a connection slot until the client leaves.
    let mut response = Vec::new();
    let _ = drip.read_to_end(&mut response);
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the slow request must be cut at the deadline: {:?}",
        started.elapsed()
    );
    assert!(
        parse_response(&response)
            .map(|response| response.status)
            .is_none_or(|status| status == 400),
        "a cut request is refused or the socket is reset"
    );
    assert_eq!(
        request(addr, "GET", "/revision")
            .expect("GET /revision after the slow request")
            .status,
        200
    );
}

#[test]
fn servers_use_distinct_ports_and_dropping_the_server_releases_its_port() {
    let slot = KitStreamFrameSlot::new();
    let first = KitStreamServer::start(slot.clone()).expect("start first stream server");
    let second = KitStreamServer::start(slot).expect("start second stream server");
    let first_addr = first.local_addr();
    let second_addr = second.local_addr();
    assert_ne!(first_addr, second_addr);
    assert_eq!(first_addr.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert_eq!(second_addr.ip(), std::net::Ipv4Addr::LOCALHOST);

    drop(first);
    assert!(TcpStream::connect_timeout(&first_addr, Duration::from_secs(1)).is_err());
    assert_eq!(
        request(second_addr, "GET", "/revision")
            .expect("second server still serves")
            .status,
        200
    );
    drop(second);
    assert!(TcpStream::connect_timeout(&second_addr, Duration::from_secs(1)).is_err());
}
