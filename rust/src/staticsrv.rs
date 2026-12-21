//! In-process static file server for `watch` when `web.login` is false: serves `state/web/` on
//! 127.0.0.1 with GET/HEAD only, no directory listing and no path/symlink escape out of the root.
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const REQUEST_LINE_MAX: usize = 8 * 1024;
const HEAD_MAX: usize = 16 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const DRAIN_LIMIT: Duration = Duration::from_millis(300);
const DRAIN_MAX: usize = 64 * 1024;
const MAX_CONNECTIONS: usize = 64;

pub struct StaticServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl StaticServer {
    /// Bind 127.0.0.1:<port> and serve `root` from a background thread. The listener is nonblocking
    /// so the accept loop can poll the stop flag without libc/poll; accepted streams are switched
    /// back to blocking with explicit read/write timeouts.
    pub fn start(root: &Path, port: u16) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "web root is not a directory",
            ));
        }
        // Anchor every lookup to this directory fd so a later rename or symlink swap cannot move the root.
        let root: Arc<OwnedFd> = Arc::new(File::open(&root)?.into());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let active = Arc::new(AtomicUsize::new(0));
        let handle = thread::Builder::new()
            .name("sidekick-web".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let Some(guard) = acquire(&active) else {
                                // Over the connection cap: close immediately and spawn nothing.
                                continue;
                            };
                            let root = Arc::clone(&root);
                            let _ = thread::Builder::new()
                                .name("sidekick-web-conn".into())
                                .spawn(move || {
                                    let _guard = guard;
                                    handle_connection(stream, &root);
                                });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => thread::sleep(Duration::from_millis(10)),
                    }
                }
            })?;
        Ok(Self {
            stop,
            handle: Some(handle),
        })
    }

    pub fn is_running(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for StaticServer {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Active(Arc<AtomicUsize>);

impl Drop for Active {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn acquire(active: &Arc<AtomicUsize>) -> Option<Active> {
    let mut cur = active.load(Ordering::Acquire);
    loop {
        if cur >= MAX_CONNECTIONS {
            return None;
        }
        match active.compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(Active(Arc::clone(active))),
            Err(n) => cur = n,
        }
    }
}

struct Reply {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    allow: bool,
}

impl Reply {
    fn text(status: u16, msg: &str) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            body: msg.as_bytes().to_vec(),
            allow: false,
        }
    }

    fn method_not_allowed() -> Self {
        Self {
            status: 405,
            content_type: "text/plain; charset=utf-8",
            body: b"method not allowed\n".to_vec(),
            allow: true,
        }
    }
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        414 => "URI Too Long",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    }
}

fn find_head_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn read_head(stream: &mut TcpStream) -> Result<Vec<u8>, Reply> {
    let deadline = Instant::now() + READ_TIMEOUT;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        if let Some(end) = find_head_end(&buf) {
            let line_end = buf[..end]
                .windows(2)
                .position(|w| w == b"\r\n")
                .unwrap_or(end);
            if line_end > REQUEST_LINE_MAX {
                return Err(Reply::text(414, "request line too long\n"));
            }
            if end + 4 > HEAD_MAX {
                return Err(Reply::text(431, "request headers too large\n"));
            }
            return Ok(buf[..end].to_vec());
        }
        if let Some(line_end) = buf.windows(2).position(|w| w == b"\r\n") {
            if line_end > REQUEST_LINE_MAX {
                return Err(Reply::text(414, "request line too long\n"));
            }
        } else if buf.len() > REQUEST_LINE_MAX {
            return Err(Reply::text(414, "request line too long\n"));
        }
        if buf.len() >= HEAD_MAX {
            return Err(Reply::text(431, "request headers too large\n"));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero()
            || stream
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .is_err()
        {
            return Err(Reply::text(408, "request timeout\n"));
        }
        match stream.read(&mut tmp) {
            Ok(0) => return Err(Reply::text(400, "bad request\n")),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                if Instant::now() >= deadline {
                    return Err(Reply::text(408, "request timeout\n"));
                }
            }
            Err(_) => return Err(Reply::text(400, "bad request\n")),
        }
    }
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn headers_valid(mut rest: &[u8]) -> bool {
    let mut host = false;
    let mut length = false;
    while !rest.is_empty() {
        let (line, after) = match rest.windows(2).position(|w| w == b"\r\n") {
            Some(i) => (&rest[..i], &rest[i + 2..]),
            None => (rest, &[][..]),
        };
        if line.is_empty() || line.iter().any(|&b| b == b'\r' || b == b'\n') {
            return false;
        }
        let Some(colon) = line.iter().position(|&b| b == b':') else {
            return false;
        };
        let (name, value) = (&line[..colon], &line[colon + 1..]);
        if name.is_empty() || !name.iter().all(|&b| is_tchar(b)) {
            return false;
        }
        if !value
            .iter()
            .all(|&b| b == b'\t' || (b >= 0x20 && b != 0x7f))
        {
            return false;
        }
        if name.eq_ignore_ascii_case(b"host") {
            if host {
                return false;
            }
            host = true;
        } else if name.eq_ignore_ascii_case(b"content-length") {
            if length {
                return false;
            }
            length = true;
            let v = std::str::from_utf8(value)
                .ok()
                .map(|v| v.trim_matches([' ', '\t']))
                .unwrap_or("");
            if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
        }
        rest = after;
    }
    true
}

fn route(head: &[u8], root: RawFd) -> (Reply, bool) {
    let (line_bytes, headers) = match head.windows(2).position(|w| w == b"\r\n") {
        Some(i) => (&head[..i], &head[i + 2..]),
        None => (head, &[][..]),
    };
    let Ok(line) = std::str::from_utf8(line_bytes) else {
        return (Reply::text(400, "bad request\n"), false);
    };
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return (Reply::text(400, "bad request\n"), false);
    };
    if method.is_empty()
        || target.is_empty()
        || !method.bytes().all(is_tchar)
        || (version != "HTTP/1.0" && version != "HTTP/1.1")
        || !headers_valid(headers)
    {
        return (Reply::text(400, "bad request\n"), false);
    }
    let head_only = method == "HEAD";
    if method != "GET" && !head_only {
        return (Reply::method_not_allowed(), false);
    }
    (serve_target(target, root), head_only)
}

fn open_at(dir: RawFd, name: &[u8], dir_only: bool) -> Option<OwnedFd> {
    let c = CString::new(name).ok()?;
    let mut flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    if dir_only {
        flags |= libc::O_DIRECTORY;
    } else {
        // Do not block opening a FIFO/device before fstat can reject it as non-regular.
        flags |= libc::O_NONBLOCK;
    }
    // SAFETY: `dir` is an open directory fd owned by the caller and `c` is a valid NUL-terminated
    // name without '/' for the duration of the call; openat does not retain either pointer.
    let fd = unsafe { libc::openat(dir, c.as_ptr(), flags) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` is a fresh non-negative descriptor returned by openat and not owned elsewhere.
    Some(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn serve_target(target: &str, root: RawFd) -> Reply {
    let raw = target.split(['?', '#']).next().unwrap_or(target);
    if !raw.starts_with('/') || raw.contains("//") || raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Reply::text(400, "bad request\n");
    }
    let Some(decoded) = percent_decode(raw.as_bytes()) else {
        return Reply::text(400, "bad request\n");
    };
    let Some(mut segs) = rel_path(&decoded) else {
        return Reply::text(400, "bad request\n");
    };
    if segs.is_empty() {
        segs.push(&b"index.html"[..]);
    }
    let Some((&last, dirs)) = segs.split_last() else {
        return Reply::text(400, "bad request\n");
    };
    let mut parent: Option<OwnedFd> = None;
    for &seg in dirs {
        let at = parent.as_ref().map_or(root, |d| d.as_raw_fd());
        let Some(fd) = open_at(at, seg, true) else {
            return Reply::text(404, "not found\n");
        };
        parent = Some(fd);
    }
    let at = parent.as_ref().map_or(root, |d| d.as_raw_fd());
    let Some(fd) = open_at(at, last, false) else {
        return Reply::text(404, "not found\n");
    };
    let mut file = File::from(fd);
    let Ok(meta) = file.metadata() else {
        return Reply::text(404, "not found\n");
    };
    if !meta.is_file() {
        return Reply::text(404, "not found\n");
    }
    let mut body = Vec::new();
    if file.read_to_end(&mut body).is_err() {
        return Reply::text(404, "not found\n");
    }
    let name = std::str::from_utf8(last).unwrap_or("");
    Reply {
        status: 200,
        content_type: content_type(Path::new(name)),
        body,
        allow: false,
    }
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' {
            let hi = hex(*raw.get(i + 1)?)?;
            let lo = hex(*raw.get(i + 2)?)?;
            let b = hi << 4 | lo;
            if b == b'/' || b == b'\\' || b == 0 {
                return None;
            }
            out.push(b);
            i += 3;
        } else {
            if raw[i] == b'\\' || raw[i] == 0 {
                return None;
            }
            out.push(raw[i]);
            i += 1;
        }
    }
    Some(out)
}

fn rel_path(decoded: &[u8]) -> Option<Vec<&[u8]>> {
    if decoded.first() != Some(&b'/') {
        return None;
    }
    let body = &decoded[1..];
    if body.is_empty() {
        return Some(Vec::new());
    }
    let mut parts: Vec<&[u8]> = body.split(|&b| b == b'/').collect();
    if parts.last().is_some_and(|s| s.is_empty()) {
        parts.pop();
    }
    for &seg in &parts {
        if seg.is_empty()
            || seg == b"."
            || seg == b".."
            || seg.contains(&b'\\')
            || seg.contains(&0)
            || seg.contains(&b':')
            || std::str::from_utf8(seg).is_err()
        {
            return None;
        }
    }
    Some(parts)
}

fn content_type(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm") {
        "text/html; charset=utf-8"
    } else if ext.eq_ignore_ascii_case("css") {
        "text/css; charset=utf-8"
    } else if ext.eq_ignore_ascii_case("js") || ext.eq_ignore_ascii_case("mjs") {
        "text/javascript; charset=utf-8"
    } else if ext.eq_ignore_ascii_case("json") {
        "application/json"
    } else if ext.eq_ignore_ascii_case("txt") {
        "text/plain; charset=utf-8"
    } else if ext.eq_ignore_ascii_case("svg") {
        "image/svg+xml"
    } else if ext.eq_ignore_ascii_case("png") {
        "image/png"
    } else if ext.eq_ignore_ascii_case("ico") {
        "image/x-icon"
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        "image/jpeg"
    } else if ext.eq_ignore_ascii_case("webp") {
        "image/webp"
    } else if ext.eq_ignore_ascii_case("woff2") {
        "font/woff2"
    } else {
        "application/octet-stream"
    }
}

fn write_reply(stream: &mut TcpStream, reply: &Reply, head_only: bool) -> io::Result<()> {
    let mut out = Vec::with_capacity(192);
    write!(
        out,
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\n",
        reply.status,
        reason(reply.status),
        reply.content_type,
        reply.body.len()
    )?;
    if reply.allow {
        out.extend_from_slice(b"Allow: GET, HEAD\r\n");
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    stream.write_all(&out)?;
    if !head_only {
        stream.write_all(&reply.body)?;
    }
    stream.flush()
}

fn handle_connection(mut stream: TcpStream, root: &OwnedFd) {
    // macOS accepts sockets in nonblocking mode from a nonblocking listener; force blocking so a
    // fragmented request waits on SO_RCVTIMEO instead of returning WouldBlock as a bogus 408.
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let (reply, head_only) = match read_head(&mut stream) {
        Ok(head) => route(&head, root.as_raw_fd()),
        Err(reply) => (reply, false),
    };
    let _ = write_reply(&mut stream, &reply, head_only);
    let _ = stream.shutdown(Shutdown::Write);
    // Total drain deadline: unread request bytes (a rejected POST body, trailing junk) do not turn
    // close() into a RST and a slow sender cannot keep the connection thread alive.
    let deadline = Instant::now() + DRAIN_LIMIT;
    let mut sink = [0u8; 4096];
    let mut drained = 0usize;
    while drained < DRAIN_MAX {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero()
            || stream
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .is_err()
        {
            break;
        }
        match stream.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(n) => drained += n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    static SEQ: AtomicUsize = AtomicUsize::new(0);
    static NEXT_PORT: Mutex<u16> = Mutex::new(0);

    fn free_port() -> u16 {
        let mut slot = NEXT_PORT.lock().unwrap_or_else(|e| e.into_inner());
        if *slot == 0 {
            *slot = 20000 + (std::process::id() as u16 % 10000) * 2;
        }
        loop {
            let port = *slot;
            *slot = if port >= 40000 { 20000 } else { port + 1 };
            if TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok() {
                return port;
            }
        }
    }

    fn start_server(root: &Path) -> (StaticServer, u16) {
        loop {
            let port = free_port();
            match StaticServer::start(root, port) {
                Ok(srv) => return (srv, port),
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => continue,
                Err(e) => panic!("start static server: {e}"),
            }
        }
    }

    struct Base(PathBuf);

    impl Drop for Base {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        srv: StaticServer,
        port: u16,
        base: Base,
    }

    fn fixture() -> Fixture {
        let base = std::env::temp_dir().join(format!(
            "sk-static-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let root = base.join("web");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("index.html"), "<html>ok</html>").unwrap();
        fs::write(root.join("board.json"), r#"{"cards":[]}"#).unwrap();
        fs::write(root.join("style.css"), "body{}").unwrap();
        fs::write(root.join("app.js"), "let x=1;").unwrap();
        fs::write(root.join("icon.svg"), "<svg/>").unwrap();
        fs::write(root.join("pic.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(root.join("fav.ico"), b"ico").unwrap();
        fs::write(root.join("note.txt"), "hi").unwrap();
        fs::write(root.join("sub/data.json"), "{}").unwrap();
        fs::write(base.join("secret.txt"), "TOP-SECRET").unwrap();
        symlink(base.join("secret.txt"), root.join("leak.txt")).unwrap();
        symlink(root.join("index.html"), root.join("inside.html")).unwrap();
        symlink(&base, root.join("outdir")).unwrap();
        symlink(root.join("sub"), root.join("indir")).unwrap();
        let (srv, port) = start_server(&root);
        Fixture {
            srv,
            port,
            base: Base(base),
        }
    }

    fn parse_response(buf: &[u8]) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let pos = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("response headers");
        let head = std::str::from_utf8(&buf[..pos]).unwrap();
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string()))
            .collect();
        (status, headers, buf[pos + 4..].to_vec())
    }

    fn raw(port: u16, data: &[u8]) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(data).unwrap();
        let mut buf = Vec::new();
        let _ = s.read_to_end(&mut buf);
        parse_response(&buf)
    }

    fn req(port: u16, method: &str, path: &str) -> (u16, Vec<(String, String)>, Vec<u8>) {
        raw(
            port,
            format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
    }

    fn header<'a>(headers: &'a [(String, String)], name: &str) -> &'a str {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    }

    #[test]
    fn serves_index_assets_types_and_head() {
        let f = fixture();
        let (st, h, body) = req(f.port, "GET", "/");
        assert_eq!(st, 200);
        assert_eq!(body, b"<html>ok</html>");
        assert_eq!(header(&h, "Content-Type"), "text/html; charset=utf-8");
        assert_eq!(header(&h, "X-Content-Type-Options"), "nosniff");
        assert_eq!(header(&h, "Connection"), "close");

        let (st, _, body) = req(f.port, "GET", "/index.html");
        assert_eq!((st, body.as_slice()), (200, b"<html>ok</html>".as_slice()));
        let (st, _, body) = req(f.port, "GET", "/board.json");
        assert_eq!((st, body.as_slice()), (200, br#"{"cards":[]}"#.as_slice()));
        let (st, _, body) = req(f.port, "GET", "/app.js?v=1");
        assert_eq!((st, body.as_slice()), (200, b"let x=1;".as_slice()));

        for (path, ct) in [
            ("/board.json", "application/json"),
            ("/style.css", "text/css; charset=utf-8"),
            ("/app.js", "text/javascript; charset=utf-8"),
            ("/icon.svg", "image/svg+xml"),
            ("/pic.png", "image/png"),
            ("/fav.ico", "image/x-icon"),
            ("/note.txt", "text/plain; charset=utf-8"),
            ("/sub/data.json", "application/json"),
        ] {
            let (st, h, _) = req(f.port, "GET", path);
            assert_eq!(st, 200, "{path}");
            assert_eq!(header(&h, "Content-Type"), ct, "{path}");
        }

        let (st, h, body) = req(f.port, "HEAD", "/");
        assert_eq!(st, 200);
        assert!(body.is_empty());
        assert_eq!(header(&h, "Content-Type"), "text/html; charset=utf-8");
        assert_eq!(
            header(&h, "Content-Length").parse::<usize>().unwrap(),
            "<html>ok</html>".len()
        );
    }

    #[test]
    fn method_404_and_no_directory_listing() {
        let f = fixture();
        for method in ["POST", "PUT", "DELETE"] {
            let (st, h, body) = req(f.port, method, "/");
            assert_eq!(st, 405, "{method}");
            assert!(header(&h, "Allow").contains("GET"));
            assert!(!body.is_empty());
        }
        assert_eq!(req(f.port, "GET", "/missing.txt").0, 404);
        assert_eq!(req(f.port, "HEAD", "/missing").0, 404);
        for dir in ["/sub", "/sub/"] {
            let (st, _, body) = req(f.port, "GET", dir);
            assert_eq!(st, 404, "{dir}");
            assert!(!String::from_utf8_lossy(&body).contains("data.json"));
        }
    }

    #[test]
    fn rejects_traversal_nul_bad_paths_and_symlinks() {
        let f = fixture();
        for path in [
            "/../secret.txt",
            "/sub/../../secret.txt",
            "/%2e%2e/secret.txt",
            "/%2E%2E%2Fsecret.txt",
            "/..%2fsecret.txt",
            "/index.html%00",
            "/%00",
            "/index.html\0",
            "/./index.html",
            "/%2e/index.html",
            "/sub/./data.json",
            "/sub%2fdata.json",
            "/%2findex.html",
            "/%2Findex.html",
            "//index.html",
            "///index.html",
            "/sub//data.json",
            "/sub%5cdata.json",
            "/sub%5Cdata.json",
            "/sub\\data.json",
            "http://127.0.0.1/index.html",
            "https://127.0.0.1/index.html",
            "index.html",
        ] {
            let (st, _, body) = req(f.port, "GET", path);
            assert_eq!(st, 400, "{path}");
            assert!(
                !String::from_utf8_lossy(&body).contains("TOP-SECRET"),
                "{path}"
            );
        }
        for path in [
            "/leak.txt",
            "/inside.html",
            "/outdir",
            "/outdir/secret.txt",
            "/indir",
            "/indir/data.json",
        ] {
            let (st, _, body) = req(f.port, "GET", path);
            assert_eq!(st, 404, "{path}");
            assert!(
                !String::from_utf8_lossy(&body).contains("TOP-SECRET"),
                "{path}"
            );
        }
        let (st, _, body) = req(f.port, "GET", "/sub/data.json");
        assert_eq!((st, body.as_slice()), (200, b"{}".as_slice()));
    }

    #[test]
    fn request_line_limit_and_stop_releases_port() {
        let mut f = fixture();
        let long = "x".repeat(REQUEST_LINE_MAX + 10);
        let (st, _, _) = raw(
            f.port,
            format!("GET /{long} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        );
        assert_eq!(st, 414);
        let (st, _, _) = raw(f.port, format!("GET /{long}").as_bytes());
        assert_eq!(st, 414);
        assert!(f.srv.is_running());
        let port = f.port;
        f.srv.stop();
        assert!(!f.srv.is_running());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        assert!(
            listener.is_ok(),
            "port {port} not released after stop: {listener:?}"
        );
    }

    #[test]
    fn fragmented_get_with_gaps_succeeds() {
        let f = fixture();
        for gap in [20u64, 100, 500] {
            let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let parts: [&[u8]; 3] = [
                b"GET /index.html HT",
                b"TP/1.1\r\nHost: 127.0.0",
                b".1\r\n\r\n",
            ];
            for (i, part) in parts.iter().enumerate() {
                s.write_all(part).unwrap();
                if i + 1 < parts.len() {
                    std::thread::sleep(Duration::from_millis(gap));
                }
            }
            let mut buf = Vec::new();
            s.read_to_end(&mut buf).unwrap();
            let (st, _, body) = parse_response(&buf);
            assert_eq!(st, 200, "gap {gap}ms");
            assert_eq!(body, b"<html>ok</html>");
        }
    }

    #[test]
    fn idle_connection_gets_408_at_total_deadline() {
        let f = fixture();
        let start = Instant::now();
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(7))).unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).unwrap();
        let elapsed = start.elapsed();
        let (st, _, _) = parse_response(&buf);
        assert_eq!(st, 408);
        assert!(
            elapsed >= Duration::from_secs(4),
            "timeout was early: {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(7),
            "timeout was late: {elapsed:?}"
        );
    }

    #[test]
    fn strict_request_validation_rejects_malformed_heads() {
        let f = fixture();
        for raw_req in [
            &b"GET / HTTP/1.1\r\nBadHeader\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\nContent-Length: 0\r\nContent-Length: 0\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\nContent-Length: nope\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\n Host: a\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\n: value\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\nX: a\x01b\r\n\r\n"[..],
            &b"GET / HTTP/9.9\r\nHost: a\r\n\r\n"[..],
            &b"GET / HTTP/2.0\r\nHost: a\r\n\r\n"[..],
            &b"GET / http/1.1\r\nHost: a\r\n\r\n"[..],
            &b"GET / HTTP/1.1 extra\r\nHost: a\r\n\r\n"[..],
            &b"GET  / HTTP/1.1\r\nHost: a\r\n\r\n"[..],
            &b"G(ET / HTTP/1.1\r\nHost: a\r\n\r\n"[..],
        ] {
            let (st, _, _) = raw(f.port, raw_req);
            assert_eq!(st, 400, "{}", String::from_utf8_lossy(raw_req));
        }
        for raw_req in [
            &b"GET / HTTP/1.0\r\n\r\n"[..],
            &b"GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 0\r\n\r\n"[..],
        ] {
            assert_eq!(raw(f.port, raw_req).0, 200);
        }
    }

    #[test]
    fn head_limit_boundaries_and_one_request_per_connection() {
        let f = fixture();
        let head_of = |total: usize| -> Vec<u8> {
            let prefix = b"GET / HTTP/1.1\r\nHost: x\r\nX-Pad: ";
            let suffix = b"\r\n\r\n";
            let pad = total - prefix.len() - suffix.len();
            let mut v = Vec::with_capacity(total);
            v.extend_from_slice(prefix);
            v.extend(std::iter::repeat_n(b'a', pad));
            v.extend_from_slice(suffix);
            v
        };
        let (st, _, body) = raw(f.port, &head_of(HEAD_MAX));
        assert_eq!((st, body.as_slice()), (200, b"<html>ok</html>".as_slice()));
        let (st, _, _) = raw(f.port, &head_of(HEAD_MAX + 1));
        assert_eq!(st, 431);

        // Terminator arrives in a read that pushes the buffer past HEAD_MAX.
        let split = head_of(HEAD_MAX + 2);
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(&split[..16000]).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(&split[16000..]).unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).unwrap();
        assert_eq!(parse_response(&buf).0, 431);

        // Pipelining: one response per connection; the second request is not served.
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(
            b"GET / HTTP/1.1\r\nHost: a\r\n\r\nGET /board.json HTTP/1.1\r\nHost: a\r\n\r\n",
        )
        .unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).unwrap();
        let text = String::from_utf8_lossy(&buf);
        assert_eq!(text.matches("HTTP/1.1 ").count(), 1, "{text}");
        assert!(!text.contains("cards"), "{text}");
    }

    #[test]
    fn symlink_swap_never_serves_outside_content() {
        let f = fixture();
        let root = f.base.0.join("web");
        let outside = f.base.0.join("secret.txt");
        let target = root.join("swap.txt");
        let safe = b"SAFE-CONTENT";
        fs::write(&target, safe).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let writer = {
            let root = root.clone();
            let outside = outside.clone();
            let target = target.clone();
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let tmp_file = root.join(".swap_file");
                let tmp_link = root.join(".swap_link");
                let mut swaps = 0usize;
                while !stop.load(Ordering::Relaxed) {
                    let _ = fs::write(&tmp_file, safe);
                    let _ = fs::remove_file(&tmp_link);
                    let _ = symlink(&outside, &tmp_link);
                    if fs::rename(&tmp_file, &target).is_ok() {
                        swaps += 1;
                    }
                    if fs::rename(&tmp_link, &target).is_ok() {
                        swaps += 1;
                    }
                }
                swaps
            })
        };
        let mut outside_hits = 0;
        let mut served = 0;
        for _ in 0..200 {
            let (st, _, body) = req(f.port, "GET", "/swap.txt");
            assert!(st == 200 || st == 404, "unexpected status {st}");
            if String::from_utf8_lossy(&body).contains("TOP-SECRET") {
                outside_hits += 1;
            }
            if st == 200 {
                assert_eq!(body, safe);
                served += 1;
            }
        }
        stop.store(true, Ordering::Relaxed);
        let swaps = writer.join().unwrap();
        assert_eq!(outside_hits, 0, "outside content after {swaps} swaps");
        assert!(served > 0, "no regular-file response seen during swaps");
    }

    #[test]
    fn connection_cap_closes_excess_connections() {
        let f = fixture();
        let mut held = Vec::with_capacity(MAX_CONNECTIONS);
        for _ in 0..MAX_CONNECTIONS {
            held.push(TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap());
        }
        std::thread::sleep(Duration::from_millis(300));
        let mut extra = TcpStream::connect((Ipv4Addr::LOCALHOST, f.port)).unwrap();
        extra
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let _ = extra.write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n");
        let mut buf = Vec::new();
        let _ = extra.read_to_end(&mut buf);
        assert!(
            buf.is_empty(),
            "excess connection was served: {}",
            String::from_utf8_lossy(&buf)
        );
        drop(held);
    }
}
