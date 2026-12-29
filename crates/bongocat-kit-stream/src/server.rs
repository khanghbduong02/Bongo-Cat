//! The localhost HTTP server for the OBS browser source.
//!
//! One accept loop runs on the server's worker thread. Each accepted
//! connection is handled on its own short-lived thread, and at most
//! [`MAX_CONNECTIONS`] connections are served at once; extra connections are
//! closed at once so the browser retries. A slow or stalled client therefore
//! never delays another request such as the page's `/revision` poll.
//!
//! Every connection gets a total request deadline for reading its request head
//! ([`REQUEST_DEADLINE`]), a request cap of [`MAXIMUM_REQUEST_BYTES`], and a
//! write timeout for its response, and responses always close the connection.
//! Dropping the server sets the stop flag, wakes the accept loop with one
//! loopback connection, joins the worker and then joins every connection
//! thread, which closes the listening socket and releases the port.

use crate::KitStreamError;
use crate::encode::encode_png;
use crate::frame::KitStreamFrameSlot;
use crate::page::PAGE_HTML;
use bongocat_kit_render::PictureBitmap;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAXIMUM_REQUEST_BYTES: usize = 8 * 1024;
/// The longest a connection may take to send its complete request head.
const REQUEST_DEADLINE: Duration = Duration::from_millis(1500);
/// The longest one read of the request head waits before it is retried; the
/// request deadline still caps the whole head.
const READ_TIMEOUT: Duration = Duration::from_millis(500);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const ACCEPT_POLL: Duration = Duration::from_millis(5);
const WAKE_TIMEOUT: Duration = Duration::from_millis(200);
/// The most connections served at the same time; extra connections are closed.
const MAX_CONNECTIONS: usize = 8;

/// The PNG encoded for one revision, reused until the revision moves.
type EncodedCache = Mutex<Option<(u64, Arc<Vec<u8>>)>>;

/// One reserved connection slot; dropping it frees the slot.
struct ConnectionSlot(Arc<AtomicUsize>);

impl ConnectionSlot {
    fn enter(counter: &Arc<AtomicUsize>) -> Option<Self> {
        counter
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |current| {
                (current < MAX_CONNECTIONS).then_some(current + 1)
            })
            .ok()?;
        Some(Self(Arc::clone(counter)))
    }
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A running localhost server that serves the active picture kit frame as a
/// transparent page for an OBS Studio browser source.
///
/// The server listens on `127.0.0.1` with an operating-system assigned port.
/// Each served frame carries the slot revision it came from, so a browser
/// source can poll for changes and skip unchanged frames. Dropping the server
/// stops the worker, joins the connection threads and releases the port.
pub struct KitStreamServer {
    addr: SocketAddr,
    url: String,
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl KitStreamServer {
    /// Bind a localhost port and start serving `frames`.
    pub fn start(frames: KitStreamFrameSlot) -> Result<Self, KitStreamError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|error| {
            KitStreamError::new(format!("stream output cannot listen on localhost: {error}"))
        })?;
        let addr = listener.local_addr().map_err(|error| {
            KitStreamError::new(format!("stream output address cannot be read: {error}"))
        })?;
        listener.set_nonblocking(true).map_err(|error| {
            KitStreamError::new(format!(
                "stream output listener cannot be prepared: {error}"
            ))
        })?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let cache = Arc::new(EncodedCache::default());
        let connections = Arc::new(AtomicUsize::new(0));
        let worker_shutdown = Arc::clone(&shutdown);
        let thread = thread::Builder::new()
            .name("bongocat-kit-stream".to_owned())
            .spawn(move || serve(&listener, &frames, &cache, &connections, &worker_shutdown))
            .map_err(|error| {
                KitStreamError::new(format!("stream output worker cannot start: {error}"))
            })?;
        Ok(Self {
            addr,
            url: format!("http://{addr}/"),
            shutdown,
            thread: Some(thread),
        })
    }

    /// The localhost address the server is bound to.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// The URL to add as an OBS Studio browser source.
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl fmt::Debug for KitStreamServer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KitStreamServer")
            .field("addr", &self.addr)
            .finish()
    }
}

impl Drop for KitStreamServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        // Wake the accept loop so it observes the stop flag at once.
        let _ = TcpStream::connect_timeout(&self.addr, WAKE_TIMEOUT);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(
    listener: &TcpListener,
    frames: &KitStreamFrameSlot,
    cache: &Arc<EncodedCache>,
    connections: &Arc<AtomicUsize>,
    shutdown: &AtomicBool,
) {
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    let port = listener.local_addr().map(|addr| addr.port()).unwrap_or(0);
    while !shutdown.load(Ordering::SeqCst) {
        // Join finished connection threads so the list never grows past the
        // connection cap and finished threads do not stay around.
        let mut index = 0;
        while index < handles.len() {
            if handles[index].is_finished() {
                let handle = handles.swap_remove(index);
                let _ = handle.join();
            } else {
                index += 1;
            }
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if shutdown.load(Ordering::SeqCst) {
                    break;
                }
                let Some(slot) = ConnectionSlot::enter(connections) else {
                    // At capacity: close the socket at once so the client
                    // retries later instead of waiting behind other clients.
                    drop(stream);
                    continue;
                };
                let frames = frames.clone();
                let cache = Arc::clone(cache);
                // A spawn failure drops the closure and with it the slot, so
                // the connection count stays correct.
                if let Ok(handle) = thread::Builder::new()
                    .name("bongocat-kit-stream-conn".to_owned())
                    .spawn(move || {
                        let _slot = slot;
                        let _ = handle_connection(stream, &frames, &cache, port);
                    })
                {
                    handles.push(handle);
                }
            }
            // A connection that the peer reset before accept surfaces as a
            // connection error on some platforms (Windows returns
            // `ConnectionAborted`); it must not end the accept loop. Sleep
            // briefly so a persistent error cannot spin the worker.
            Err(_) => thread::sleep(ACCEPT_POLL),
        }
    }
    // Every connection is bounded by the request deadline and the write
    // timeout, so joining them here finishes quickly.
    for handle in handles {
        let _ = handle.join();
    }
}

struct Request {
    method: String,
    path: String,
    host: Option<String>,
}

impl Request {
    /// True when the `Host` header names this loopback server: `127.0.0.1` or
    /// `localhost`, with the bound port when a port is given. A page on
    /// another domain whose name resolves to 127.0.0.1 sends that domain as
    /// `Host` and is refused, so it cannot read the frame bytes.
    fn host_is_local(&self, port: u16) -> bool {
        let Some(host) = self.host.as_deref() else {
            return false;
        };
        let (name, host_port) = match host.split_once(':') {
            Some((name, value)) => (name, Some(value)),
            None => (host, None),
        };
        let port_matches = host_port.is_none_or(|value| value.parse::<u16>() == Ok(port));
        port_matches && (name == "127.0.0.1" || name == "localhost")
    }
}

fn handle_connection(
    mut stream: TcpStream,
    frames: &KitStreamFrameSlot,
    cache: &EncodedCache,
    port: u16,
) -> io::Result<()> {
    // An accepted socket may inherit the listener's non-blocking mode on some
    // platforms; request handling relies on timeouts instead.
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let Some(request) = read_request(&mut stream, Instant::now() + REQUEST_DEADLINE) else {
        return write_response(
            &mut stream,
            400,
            "Bad Request",
            "text/plain; charset=utf-8",
            b"bad request",
            false,
            "",
        );
    };
    let head_only = request.method == "HEAD";
    if request.method != "GET" && !head_only {
        return write_response(
            &mut stream,
            405,
            "Method Not Allowed",
            "text/plain; charset=utf-8",
            b"method not allowed",
            false,
            "Allow: GET, HEAD\r\n",
        );
    }
    if !request.host_is_local(port) {
        return write_response(
            &mut stream,
            404,
            "Not Found",
            "text/plain; charset=utf-8",
            b"not found",
            head_only,
            "",
        );
    }
    match request.path.as_str() {
        "/" => write_response(
            &mut stream,
            200,
            "OK",
            "text/html; charset=utf-8",
            PAGE_HTML.as_bytes(),
            head_only,
            "",
        ),
        "/revision" => {
            let revision = frames.revision().to_string();
            write_response(
                &mut stream,
                200,
                "OK",
                "text/plain; charset=utf-8",
                revision.as_bytes(),
                head_only,
                "",
            )
        }
        "/frame.png" => {
            let snapshot = frames.snapshot();
            let Some(bitmap) = snapshot.bitmap else {
                return write_response(
                    &mut stream,
                    404,
                    "Not Found",
                    "text/plain; charset=utf-8",
                    b"no picture frame is active",
                    head_only,
                    "",
                );
            };
            match encode_frame(snapshot.revision, &bitmap, cache) {
                Ok(bytes) => write_response(
                    &mut stream,
                    200,
                    "OK",
                    "image/png",
                    bytes.as_slice(),
                    head_only,
                    "",
                ),
                Err(_) => write_response(
                    &mut stream,
                    500,
                    "Internal Server Error",
                    "text/plain; charset=utf-8",
                    b"picture frame cannot be encoded",
                    head_only,
                    "",
                ),
            }
        }
        _ => write_response(
            &mut stream,
            404,
            "Not Found",
            "text/plain; charset=utf-8",
            b"not found",
            head_only,
            "",
        ),
    }
}

fn encode_frame(
    revision: u64,
    bitmap: &Arc<PictureBitmap>,
    cache: &EncodedCache,
) -> Result<Arc<Vec<u8>>, KitStreamError> {
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((cached_revision, bytes)) = cache.as_ref()
        && *cached_revision == revision
    {
        return Ok(Arc::clone(bytes));
    }
    let encoded = Arc::new(encode_png(bitmap)?);
    *cache = Some((revision, Arc::clone(&encoded)));
    Ok(encoded)
}

/// Read one request head, or `None` when the client sends too much, closes
/// early, sends malformed data, or misses the `deadline`.
fn read_request(stream: &mut TcpStream, deadline: Instant) -> Option<Request> {
    let mut buffer = Vec::new();
    let mut scanned = 0_usize;
    let mut chunk = [0_u8; 1024];
    loop {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        if remaining.is_zero() {
            return None;
        }
        stream
            .set_read_timeout(Some(remaining.min(READ_TIMEOUT)))
            .ok()?;
        let read = match stream.read(&mut chunk) {
            Ok(0) => return None,
            Ok(read) => read,
            // A read timeout is only the per-read wait: the loop retries
            // until the total request deadline above runs out.
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(_) => return None,
        };
        buffer.extend_from_slice(&chunk[..read]);
        let search_from = scanned.saturating_sub(3);
        if buffer[search_from..]
            .windows(4)
            .any(|window| window == b"\r\n\r\n")
        {
            break;
        }
        scanned = buffer.len();
        if buffer.len() >= MAXIMUM_REQUEST_BYTES {
            return None;
        }
    }
    let text = std::str::from_utf8(&buffer).ok()?;
    let line = text.split("\r\n").next()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?;
    let version = parts.next()?;
    if !version.starts_with("HTTP/1.") {
        return None;
    }
    let path = target.split(['?', '#']).next().unwrap_or("").to_owned();
    let host = text.split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("host")
            .then(|| value.trim().to_ascii_lowercase())
    });
    Some(Request { method, path, host })
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
    extra_headers: &str,
) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{extra_headers}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}
