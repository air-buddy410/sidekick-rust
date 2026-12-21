//! In-process static file server for `watch` when `web.login` is false: serves `state/web/` on
//! 127.0.0.1 with GET/HEAD only, no directory listing and no path/symlink escape out of the root.
use std::fs;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const REQUEST_LINE_MAX: usize = 8 * 1024;
const HEAD_MAX: usize = 16 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const DRAIN_LIMIT: Duration = Duration::from_millis(300);
const DRAIN_MAX: usize = 64 * 1024;

pub struct StaticServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl StaticServer {
    /// Bind 127.0.0.1:<port> and serve `root` from a background thread. The listener is nonblocking
    /// so the accept loop can poll the stop flag without libc/poll.
    pub fn start(root: &Path, port: u16) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "web root is not a directory",
            ));
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let root = Arc::new(root);
        let handle = thread::Builder::new()
            .name("sidekick-web".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let root = Arc::clone(&root);
                            let _ = thread::Builder::new()
                                .name("sidekick-web-conn".into())
                                .spawn(move || handle_connection(stream, &root));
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
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return Err(Reply::text(408, "request timeout\n"));
        }
        match stream.read(&mut tmp) {
            Ok(0) => return Err(Reply::text(400, "bad request\n")),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Reply::text(408, "request timeout\n")),
        }
    }
}

fn route(head: &[u8], root: &Path) -> (Reply, bool) {
    let line_end = head
        .windows(2)
        .position(|w| w == b"\r\n")
        .unwrap_or(head.len());
    let Ok(line) = std::str::from_utf8(&head[..line_end]) else {
        return (Reply::text(400, "bad request\n"), false);
    };
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return (Reply::text(400, "bad request\n"), false);
    };
    let head_only = method == "HEAD";
    if method != "GET" && !head_only {
        return (Reply::method_not_allowed(), false);
    }
    (serve_target(target, root), head_only)
}

fn serve_target(target: &str, root: &Path) -> Reply {
    let raw = target.split(['?', '#']).next().unwrap_or(target);
    if !raw.starts_with('/') {
        return Reply::text(400, "bad request\n");
    }
    let Some(decoded) = percent_decode(raw.as_bytes()) else {
        return Reply::text(400, "bad request\n");
    };
    let Some(rel) = rel_path(&decoded) else {
        return Reply::text(400, "bad request\n");
    };
    let candidate = if rel.as_os_str().is_empty() {
        root.join("index.html")
    } else {
        root.join(rel)
    };
    let Ok(path) = fs::canonicalize(&candidate) else {
        return Reply::text(404, "not found\n");
    };
    if !path.starts_with(root) {
        return Reply::text(404, "not found\n");
    }
    if !fs::metadata(&path).is_ok_and(|m| m.is_file()) {
        return Reply::text(404, "not found\n");
    }
    match fs::read(&path) {
        Ok(body) => Reply {
            status: 200,
            content_type: content_type(&path),
            body,
            allow: false,
        },
        Err(_) => Reply::text(404, "not found\n"),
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
            out.push(hi << 4 | lo);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    Some(out)
}

fn rel_path(decoded: &[u8]) -> Option<PathBuf> {
    if decoded.first() != Some(&b'/') || decoded.contains(&0) {
        return None;
    }
    let mut rel = PathBuf::new();
    for seg in decoded[1..].split(|&b| b == b'/') {
        if seg.is_empty() || seg == b"." {
            continue;
        }
        if seg == b".." || seg.contains(&b'\\') {
            return None;
        }
        let name = std::str::from_utf8(seg).ok()?;
        if name.contains(':') {
            return None;
        }
        rel.push(name);
    }
    Some(rel)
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

fn handle_connection(mut stream: TcpStream, root: &Path) {
    let (reply, head_only) = match read_head(&mut stream) {
        Ok(head) => route(&head, root),
        Err(reply) => (reply, false),
    };
    let _ = write_reply(&mut stream, &reply, head_only);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    // Total drain deadline: unread request bytes (a rejected POST body, trailing junk) do not turn
    // close() into a RST and a slow sender cannot keep the connection thread alive.
    let deadline = Instant::now() + DRAIN_LIMIT;
    let mut sink = [0u8; 4096];
    let mut drained = 0usize;
    while drained < DRAIN_MAX {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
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
    use std::sync::atomic::AtomicUsize;

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    struct Base(PathBuf);

    impl Drop for Base {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        srv: StaticServer,
        port: u16,
        _base: Base,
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
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let srv = StaticServer::start(&root, port).unwrap();
        Fixture {
            srv,
            port,
            _base: Base(base),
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
    fn rejects_traversal_nul_and_symlink_escape() {
        let f = fixture();
        for path in [
            "/../secret.txt",
            "/sub/../../secret.txt",
            "/%2e%2e/secret.txt",
            "/%2E%2E%2Fsecret.txt",
            "/..%2fsecret.txt",
            "/leak.txt",
            "/index.html%00",
            "/%00",
        ] {
            let (st, _, body) = req(f.port, "GET", path);
            assert!(st == 400 || st == 404, "{path}: {st}");
            assert!(
                !String::from_utf8_lossy(&body).contains("TOP-SECRET"),
                "{path}"
            );
        }
        let (st, _, body) = req(f.port, "GET", "/leak.txt");
        assert_eq!(st, 404);
        assert!(!String::from_utf8_lossy(&body).contains("TOP-SECRET"));
        let (st, _, body) = req(f.port, "GET", "/inside.html");
        assert_eq!((st, body.as_slice()), (200, b"<html>ok</html>".as_slice()));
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
}
