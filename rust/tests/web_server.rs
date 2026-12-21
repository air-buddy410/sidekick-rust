//! Hermetic checks for the built-in login web server (wave C2c, port of `web/server.rb`): temp state,
//! fake dscl and fake sidekick CLI on 127.0.0.1 with a free port. No real dscl, Keychain, LaunchAgent,
//! config or outside network is touched.
use serde_json::{Value, json};
use std::cell::Cell;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");

const FAKE_DSCL: &str = r#"#!/bin/bash
printf '%s\n' "$*" >> "$DS_ROOT/dscl.log"
cat > "$DS_ROOT/dscl.got"
if [ -f "$DS_ROOT/dscl.sleep" ]; then sleep "$(cat "$DS_ROOT/dscl.sleep")"; fi
if [ -t 0 ] || [ -t 1 ] || [ -t 2 ]; then echo tty >> "$DS_ROOT/dscl.log"; fi
if [ "$(ps -o pgid= -p $$ | tr -d ' ')" = "$$" ]; then echo own-pgroup >> "$DS_ROOT/dscl.log"; fi
if cmp -s "$DS_ROOT/dscl.got" "$DS_ROOT/dscl.want"; then exit 0; fi
echo "DS Error: -14090 (eDSAuthFailed)" >&2
exit 10
"#;

const FAKE_CLI: &str = r#"#!/bin/bash
inp=$(cat)
if [ "$1" = "switch" ]; then
  printf 'switch %s %s\n' "$2" "$3" >> "$CLI_DIR/cli.log"
  printf 'VIA=%s\nACTOR=%s\nIN=%s\nEND\n' "${SIDEKICK_VIA-}" "${SIDEKICK_ACTOR-}" "$inp" >> "$CLI_DIR/cli.log"
  rc=$(cat "$CLI_DIR/switch_rc" 2>/dev/null || echo 0)
  echo '{"result":"switch"}'
  exit "$rc"
fi
if [ "$1" = "board" ]; then
  printf 'board %s %s %s\n' "$2" "$3" "$4" >> "$CLI_DIR/cli.log"
  printf 'VIA=%s\nACTOR=%s\nIN=%s\nEND\n' "${SIDEKICK_VIA-}" "${SIDEKICK_ACTOR-}" "$inp" >> "$CLI_DIR/cli.log"
  if [ -f "$CLI_DIR/order" ]; then
    echo start >> "$CLI_DIR/order"
    if [ -f "$CLI_DIR/sleep" ]; then sleep "$(cat "$CLI_DIR/sleep")"; fi
    echo end >> "$CLI_DIR/order"
  fi
  rc=$(cat "$CLI_DIR/board_rc" 2>/dev/null || echo 0)
  if [ -f "$CLI_DIR/board_out" ]; then cat "$CLI_DIR/board_out"; echo; else echo '{"result":"ready"}'; fi
  exit "$rc"
fi
exit 2
"#;

fn free_port() -> u16 {
    // Stay below the OS ephemeral range so a client socket cannot steal a reserved test port
    // between this probe and web-serve binding it.
    static NEXT: Mutex<u16> = Mutex::new(0);
    let mut slot = NEXT.lock().unwrap();
    if *slot == 0 {
        *slot = 20000 + (std::process::id() as u16 % 10000) * 2;
    }
    loop {
        let port = *slot;
        *slot = if port >= 40000 { 20000 } else { port + 1 };
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

/// One short request to `/`; true only when this Env's own web-serve answers with its index.
fn probe_index(port: u16, want: &[u8]) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(100)) else {
        return false;
    };
    if s.set_read_timeout(Some(Duration::from_millis(500)))
        .is_err()
    {
        return false;
    }
    let raw = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if s.write_all(raw.as_bytes()).is_err() {
        return false;
    }
    let mut buf = Vec::new();
    if s.read_to_end(&mut buf).is_err() {
        return false;
    }
    let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return false;
    };
    buf[pos + 4..] == *want
}

#[cfg(target_os = "macos")]
fn thread_count(pid: u32) -> usize {
    let out = Command::new("ps")
        .args(["-M", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .count()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn chmod_x(p: &Path) {
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}

/// One Env at a time: `free_port` releases its port before the server binds it, so parallel tests
/// could pick the same port (or take it during `lockout_survives_restart`'s restart) and talk to
/// each other's server. Held for the Env's lifetime, after its servers are dropped.
static SERIAL: Mutex<()> = Mutex::new(());

struct Env {
    _serial: MutexGuard<'static, ()>,
    root: PathBuf,
    state: PathBuf,
    index: PathBuf,
    cli: PathBuf,
    cli_dir: PathBuf,
    port: Cell<u16>,
}

impl Env {
    fn new(tag: &str) -> Env {
        // a failed test poisons the lock; the next Env starts clean all the same
        let serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("sk-websrv-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("state/watch")).unwrap();
        fs::create_dir_all(root.join("cli")).unwrap();
        fs::create_dir_all(root.join("home")).unwrap();
        let root = fs::canonicalize(&root).unwrap();
        let index = root.join("index.html");
        fs::write(
            &index,
            format!(
                "<!doctype html>\n<title>sidekick test</title>\n<p>page {}</p>\n",
                root.display()
            ),
        )
        .unwrap();
        let dscl = root.join("fake-dscl");
        fs::write(&dscl, FAKE_DSCL).unwrap();
        chmod_x(&dscl);
        let cli = root.join("fake-sk");
        fs::write(&cli, FAKE_CLI).unwrap();
        chmod_x(&cli);
        fs::write(root.join("dscl.want"), "pw\n").unwrap();
        Env {
            _serial: serial,
            state: root.join("state"),
            index,
            cli,
            cli_dir: root.join("cli"),
            port: Cell::new(free_port()),
            root,
        }
    }

    fn start(&self) -> Srv {
        self.start_with("30", Some("tester"))
    }

    fn start_with(&self, idle: &str, user: Option<&str>) -> Srv {
        let index_bytes = fs::read(&self.index).unwrap();
        let err_path = self.root.join("server.err");
        let state = self.state.to_string_lossy().into_owned();
        let cli = self.cli.to_string_lossy().into_owned();
        let index = self.index.to_string_lossy().into_owned();
        let mut last_err = String::new();
        for attempt in 0..10 {
            let port = if attempt == 0 {
                self.port.get()
            } else {
                let p = free_port();
                self.port.set(p);
                p
            };
            let port_s = port.to_string();
            let mut c = Command::new(BIN);
            c.args(["web-serve", &port_s, &state, &cli, &index])
                .env("SIDEKICK_DSCL", self.root.join("fake-dscl"))
                .env("SIDEKICK_WEB_IDLE", idle)
                .env("DS_ROOT", &self.root)
                .env("CLI_DIR", &self.cli_dir)
                .env("HOME", self.root.join("home"))
                .env("SIDEKICK_CONFIG", self.root.join("absent-config.json"))
                .env("SIDEKICK_HOME", self.root.join("absent-home"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(fs::File::create(&err_path).unwrap());
            match user {
                Some(u) => {
                    c.env("SIDEKICK_WEB_USER", u);
                }
                None => {
                    c.env_remove("SIDEKICK_WEB_USER");
                }
            }
            let mut child = c.spawn().expect("spawn sidekick web-serve");
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                if let Ok(Some(st)) = child.try_wait() {
                    last_err = format!(
                        "web-serve exited before listening on 127.0.0.1:{port}: {st}: {}",
                        fs::read_to_string(&err_path).unwrap_or_default()
                    );
                    break;
                }
                if probe_index(port, &index_bytes) {
                    return Srv { child, port };
                }
                if Instant::now() >= end {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!(
                        "web-serve did not listen on 127.0.0.1:{port}: {}",
                        fs::read_to_string(&err_path).unwrap_or_default()
                    );
                }
                thread::sleep(Duration::from_millis(20));
            }
            if !last_err.contains("Address already in use") {
                panic!("{last_err}");
            }
        }
        panic!("web-serve could not bind a free port: {last_err}");
    }

    fn dscl_want(&self, pw: &str) {
        fs::write(self.root.join("dscl.want"), format!("{pw}\n")).unwrap();
    }

    fn dscl_sleep(&self, secs: &str) {
        fs::write(self.root.join("dscl.sleep"), format!("{secs}\n")).unwrap();
    }

    fn dscl_log(&self) -> String {
        fs::read_to_string(self.root.join("dscl.log")).unwrap_or_default()
    }

    fn dscl_calls(&self) -> usize {
        self.dscl_log()
            .lines()
            .filter(|l| l.starts_with('.'))
            .count()
    }

    fn cli_log(&self) -> String {
        fs::read_to_string(self.cli_dir.join("cli.log")).unwrap_or_default()
    }

    fn cli_calls(&self) -> Vec<String> {
        self.cli_log()
            .lines()
            .filter(|l| l.starts_with("board ") || l.starts_with("switch "))
            .map(String::from)
            .collect()
    }

    fn set_switch_rc(&self, rc: i32) {
        fs::write(self.cli_dir.join("switch_rc"), format!("{rc}\n")).unwrap();
    }

    fn set_board(&self, rc: i32, out: &str) {
        fs::write(self.cli_dir.join("board_rc"), format!("{rc}\n")).unwrap();
        fs::write(self.cli_dir.join("board_out"), out).unwrap();
    }

    fn actions_text(&self) -> String {
        fs::read_to_string(self.state.join("actions.jsonl")).unwrap_or_default()
    }

    fn actions(&self) -> Vec<Value> {
        self.actions_text()
            .lines()
            .map(|l| serde_json::from_str(l).expect("actions.jsonl line is JSON"))
            .collect()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Srv {
    child: Child,
    port: u16,
}

impl Srv {
    fn term_and_wait(mut self) -> std::process::ExitStatus {
        // SAFETY: SIGTERM to the server child this test spawned; no memory is touched.
        unsafe {
            libc::kill(self.child.id() as libc::pid_t, libc::SIGTERM);
        }
        self.child.wait().unwrap()
    }
}

impl Drop for Srv {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Resp {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Resp {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn assert_security_headers(&self) {
        assert_eq!(self.header("cache-control"), Some("no-store"));
        assert_eq!(
            self.header("content-security-policy"),
            Some("frame-ancestors 'none'")
        );
        assert_eq!(self.header("x-content-type-options"), Some("nosniff"));
    }
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .expect("JSON object")
        .keys()
        .map(String::as_str)
        .collect()
}

fn parse_response(buf: &[u8]) -> Resp {
    let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        panic!(
            "no complete HTTP response: {:?}",
            String::from_utf8_lossy(buf)
        );
    };
    let head = String::from_utf8_lossy(&buf[..pos]);
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("bad status line: {head:?}"));
    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    Resp {
        status,
        headers,
        body: buf[pos + 4..].to_vec(),
    }
}

fn request(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Resp {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .unwrap_or_else(|e| panic!("connect 127.0.0.1:{port}: {e}"));
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut raw = format!("{method} {path} HTTP/1.1\r\n");
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        raw.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    }
    for (k, v) in headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = body
        && !headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-length"))
    {
        raw.push_str(&format!("Content-Length: {}\r\n", b.len()));
    }
    raw.push_str("Connection: close\r\n\r\n");
    s.write_all(raw.as_bytes()).unwrap();
    if let Some(b) = body {
        s.write_all(b).unwrap();
    }
    s.flush().unwrap();
    let mut buf = Vec::new();
    if let Err(e) = s.read_to_end(&mut buf) {
        panic!("read {method} {path} ({} bytes so far): {e}", buf.len());
    }
    parse_response(&buf)
}

fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> Resp {
    request(port, "GET", path, headers, None)
}

fn send_raw(port: u16, raw: &[u8], shutdown_write: bool) -> Resp {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .unwrap_or_else(|e| panic!("connect 127.0.0.1:{port}: {e}"));
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw).unwrap();
    s.flush().unwrap();
    if shutdown_write {
        s.shutdown(std::net::Shutdown::Write).unwrap();
    }
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset && !buf.is_empty() => {
                break;
            }
            Err(e) => panic!("read after raw request: {e}"),
        }
    }
    parse_response(&buf)
}

fn post(port: u16, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Resp {
    request(port, "POST", path, headers, Some(body))
}

fn login_json(user: &str, pw: &str) -> String {
    json!({ "user": user, "password": pw }).to_string()
}

fn login_post(port: u16, origin: &str, host: &str, user: &str, pw: &str) -> Resp {
    let body = login_json(user, pw);
    post(
        port,
        "/login",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", origin),
            ("Host", host),
            ("Content-Type", "application/json"),
        ],
        body.as_bytes(),
    )
}

fn login_ok(env: &Env, port: u16, pw: &str) -> (String, String) {
    env.dscl_want(pw);
    let origin = format!("http://127.0.0.1:{port}");
    let host = format!("127.0.0.1:{port}");
    let r = login_post(port, &origin, &host, "tester", pw);
    assert_eq!(r.status, 204, "login failed: {}", r.text());
    let sc = r.header("set-cookie").expect("set-cookie").to_string();
    let cookie = format!("__Host-sidekick={}", token_of(&sc));
    let s = get(port, "/session", &[("Cookie", cookie.as_str())]);
    assert_eq!(s.status, 200);
    let csrf = s.json()["csrf"].as_str().expect("csrf").to_string();
    (cookie, csrf)
}

fn token_of(set_cookie: &str) -> String {
    let tail = "; Path=/; Secure; HttpOnly; SameSite=Strict";
    set_cookie
        .strip_prefix("__Host-sidekick=")
        .and_then(|s| s.strip_suffix(tail))
        .unwrap_or_else(|| panic!("unexpected Set-Cookie: {set_cookie}"))
        .to_string()
}

#[test]
fn routes_and_headers() {
    let env = Env::new("routes");
    let srv = env.start();
    let p = srv.port;
    let index = fs::read(&env.index).unwrap();

    let r = get(p, "/", &[]);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("text/html; charset=utf-8"));
    assert_eq!(r.body, index);
    assert!(r.header("set-cookie").is_none());

    let r = get(p, "/index.html?x=1", &[]);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.body, index);

    for (m, path) in [
        ("POST", "/"),
        ("PUT", "/index.html"),
        ("HEAD", "/"),
        ("DELETE", "/index.html"),
    ] {
        let r = request(p, m, path, &[], Some(b""));
        assert_eq!(r.status, 405, "{m} {path}");
        r.assert_security_headers();
        assert!(r.header("content-type").is_none(), "{m} {path}");
        assert!(r.body.is_empty(), "{m} {path}");
    }

    for (m, path) in [("GET", "/nope"), ("POST", "/nope")] {
        let r = request(p, m, path, &[], Some(b"{}"));
        assert_eq!(r.status, 404, "{m} {path}");
        r.assert_security_headers();
        assert_eq!(r.header("content-type"), Some("application/json"));
        assert_eq!(r.text(), r#"{"error":"not found"}"#);
    }

    for (m, path) in [
        ("POST", "/session"),
        ("GET", "/login"),
        ("PUT", "/logout"),
        ("POST", "/board.json"),
        ("GET", "/action"),
    ] {
        let r = request(p, m, path, &[], Some(b"{}"));
        assert_eq!(r.status, 405, "{m} {path}");
        r.assert_security_headers();
        assert!(r.body.is_empty(), "{m} {path}");
    }

    let r = get(p, "/session", &[]);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"user":null}"#);

    let r = get(p, "/session", &[("Cookie", "__Host-sidekick=bogus")]);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"user":null}"#);

    let r = get(p, "/board.json", &[]);
    assert_eq!(r.status, 401);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"error":"login"}"#);

    let r = get(p, "/board.json", &[("Cookie", "__Host-sidekick=bogus")]);
    assert_eq!(r.status, 401);
}

#[test]
fn login_guards_body_and_password_rules() {
    let env = Env::new("guards");
    let srv = env.start();
    let p = srv.port;
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let body = login_json("tester", "");

    // tailnet header missing/empty -> 403 tailnet only, dscl never called
    let r = post(
        p,
        "/login",
        &[
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        body.as_bytes(),
    );
    assert_eq!(r.status, 403);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"error":"tailnet only"}"#);
    let r = post(
        p,
        "/login",
        &[
            ("Tailscale-User-Login", ""),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        body.as_bytes(),
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"tailnet only"}"#);
    assert_eq!(env.dscl_calls(), 0);
    let denied = env.actions();
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0]["action"], "login-denied");
    assert_eq!(denied[0]["actor"], "unknown");
    assert_eq!(denied[0]["via"], "web");
    assert_eq!(denied[0]["result"], Value::Null);
    assert_eq!(denied[0]["chars"], 0);
    assert_eq!(
        keys(&denied[0]),
        ["ts", "via", "actor", "result", "chars", "action"]
    );
    assert!(env.state.join("watch/denied-last").is_file());

    let bad = |headers: &[(&str, &str)]| {
        let r = post(p, "/login", headers, body.as_bytes());
        assert_eq!(r.status, 403, "{headers:?} {}", r.text());
        assert_eq!(r.text(), r#"{"error":"tailnet only"}"#);
    };
    let ts = "owner@example.com";
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", ""),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "null"),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "https://evil.example"),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", &format!("http://127.0.0.1:{}", p + 1)),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "http://127.0.0.1"),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", &origin),
        ("Host", "127.0.0.1"),
        ("Content-Type", "application/json"),
    ]);
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", &origin),
        ("Host", &host),
        ("X-Forwarded-Host", "evil.example"),
        ("Content-Type", "application/json"),
    ]);
    assert_eq!(
        env.actions()
            .iter()
            .filter(|a| a["action"] == "login-denied")
            .count(),
        1,
        "login-denied must be rate limited to one a minute"
    );

    // after a minute the next denial is logged, with the tailnet actor
    fs::write(
        env.state.join("watch/denied-last"),
        (now() - 61).to_string(),
    )
    .unwrap();
    bad(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "https://evil.example"),
        ("Host", &host),
        ("Content-Type", "application/json"),
    ]);
    let a = env.actions();
    assert_eq!(a.len(), 2);
    assert_eq!(a[1]["action"], "login-denied");
    assert_eq!(a[1]["actor"], "owner@example.com");

    // same origin with :80/:443 default ports, X-Forwarded-Host, mixed-case header names
    let pass = |headers: &[(&str, &str)]| {
        let r = post(p, "/login", headers, body.as_bytes());
        assert_eq!(r.status, 400, "{headers:?} {}", r.text());
        assert_eq!(r.text(), r#"{"error":"body"}"#);
    };
    pass(&[
        ("tailscale-user-login", ts),
        ("origin", &origin),
        ("host", &host),
        ("content-type", "application/json"),
    ]);
    pass(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "http://example.com"),
        ("Host", "example.com:80"),
        ("Content-Type", "application/json"),
    ]);
    pass(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "http://example.com:80"),
        ("Host", "example.com"),
        ("Content-Type", "application/json"),
    ]);
    pass(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "https://example.com"),
        ("Host", "example.com:443"),
        ("Content-Type", "application/json"),
    ]);
    pass(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "https://example.com:443"),
        ("Host", "example.com:443"),
        ("Content-Type", "application/json"),
    ]);
    pass(&[
        ("Tailscale-User-Login", ts),
        ("Origin", "http://example.com"),
        ("Host", "127.0.0.1:9"),
        ("X-Forwarded-Host", "example.com:80"),
        ("Content-Type", "application/json"),
    ]);

    let with_ct = |ct: &str, raw: &[u8]| -> Resp {
        match ct {
            "" => post(
                p,
                "/login",
                &[
                    ("Tailscale-User-Login", ts),
                    ("Origin", &origin),
                    ("Host", &host),
                ],
                raw,
            ),
            _ => post(
                p,
                "/login",
                &[
                    ("Tailscale-User-Login", ts),
                    ("Origin", &origin),
                    ("Host", &host),
                    ("Content-Type", ct),
                ],
                raw,
            ),
        }
    };
    for (ct, raw) in [
        ("", b"{}".as_slice()),
        ("text/plain", b"{}"),
        ("application/json", b"[]"),
        ("application/json", b"\"x\""),
        ("application/json", b"{"),
        ("application/json", b""),
        (
            "application/json",
            b"{\"user\":\"tester\",\"password\":\"pw\"} trailing",
        ),
    ] {
        let r = with_ct(ct, raw);
        assert_eq!(r.status, 400, "{ct} {raw:?}");
        assert_eq!(r.text(), r#"{"error":"body"}"#);
        r.assert_security_headers();
    }
    assert_eq!(env.dscl_calls(), 0);

    // 8192-byte JSON body is accepted, 8193 is refused as body
    let prefix = r#"{"user":"tester","password":"x","pad":""#;
    let suffix = r#""}"#;
    let body_of = |len: usize| {
        let mut raw = String::from(prefix);
        raw.push_str(&"p".repeat(len - prefix.len() - suffix.len()));
        raw.push_str(suffix);
        assert_eq!(raw.len(), len);
        raw
    };
    let raw = body_of(8192);
    let r = with_ct("application/json", raw.as_bytes());
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.text(), r#"{"error":"wrong"}"#);
    assert_eq!(env.dscl_calls(), 1);
    let big = body_of(8193);
    let r = with_ct("application/json", big.as_bytes());
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);
    assert_eq!(env.dscl_calls(), 1);

    // password rules: empty / >128 bytes / newline = 400; 128 bytes and \r reach dscl
    let calls = env.dscl_calls();
    for pw in [String::new(), "a".repeat(129), "line\nbreak".to_string()] {
        let r = login_post(p, &origin, &host, "tester", &pw);
        assert_eq!(r.status, 400, "pw len {}", pw.len());
        assert_eq!(r.text(), r#"{"error":"body"}"#);
    }
    for raw in [
        r#"{"user":"tester"}"#.to_string(),
        r#"{"user":"tester","password":null}"#.to_string(),
    ] {
        let r = with_ct("application/json", raw.as_bytes());
        assert_eq!(r.status, 400, "{raw}");
        assert_eq!(r.text(), r#"{"error":"body"}"#);
    }
    assert_eq!(env.dscl_calls(), calls);

    let r = login_post(p, &origin, &host, "tester", "line\rbreak");
    assert_eq!(r.status, 401);
    let r = login_post(p, &origin, &host, "tester", &"a".repeat(128));
    assert_eq!(r.status, 401);
    let r = with_ct("application/json", br#"{"user":"tester","password":123}"#);
    assert_eq!(r.status, 401);
    assert_eq!(
        fs::read_to_string(env.root.join("dscl.got")).unwrap(),
        "123\n"
    );

    // another account = 401 without calling dscl and counts as a failure
    let calls = env.dscl_calls();
    let r = login_post(p, &origin, &host, "root", "pw");
    assert_eq!(r.status, 401);
    assert_eq!(r.text(), r#"{"error":"wrong"}"#);
    assert_eq!(env.dscl_calls(), calls);

    // dscl invocation: argv only, own process group, no tty, stdin has password + newline
    let dlog = env.dscl_log();
    assert_eq!(
        dlog.lines().filter(|l| *l == ". -authonly tester").count(),
        calls
    );
    assert!(dlog.lines().any(|l| l == "own-pgroup"), "{dlog}");
    assert!(!dlog.lines().any(|l| l == "tty"), "{dlog}");
    assert!(!dlog.contains("123"), "{dlog}");
    assert!(!env.actions_text().contains("123"));

    let fails = env.state.join("watch/login-fails");
    let fail_text = fs::read_to_string(&fails).unwrap();
    assert_eq!(fail_text.lines().count(), 5, "{fail_text}");
    assert!(fail_text.lines().all(|l| l.parse::<i64>().is_ok()));
    assert_eq!(
        fs::metadata(&fails).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let a = env.actions();
    let failed: Vec<&Value> = a.iter().filter(|a| a["action"] == "login-failed").collect();
    assert_eq!(failed.len(), 5);
    assert!(
        failed
            .iter()
            .all(|a| a["actor"] == "owner@example.com" && a["via"] == "web")
    );
}

#[test]
fn login_session_board_logout_and_log_forms() {
    let env = Env::new("session");
    let srv = env.start();
    let p = srv.port;
    env.dscl_want("secret-pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");

    let r = login_post(p, &origin, &host, "tester", "wrong");
    assert_eq!(r.status, 401);
    assert_eq!(r.text(), r#"{"error":"wrong"}"#);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    let fails = env.state.join("watch/login-fails");
    assert_eq!(
        fs::metadata(&fails).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(&fails).unwrap().lines().count(), 1);
    assert_eq!(
        env.dscl_log()
            .lines()
            .filter(|l| *l == ". -authonly tester")
            .count(),
        1
    );
    assert!(env.dscl_log().lines().any(|l| l == "own-pgroup"));
    assert!(!env.dscl_log().lines().any(|l| l == "tty"));
    assert!(!env.dscl_log().contains("wrong"));
    assert_eq!(
        fs::read_to_string(env.root.join("dscl.got")).unwrap(),
        "wrong\n"
    );

    let r = login_post(p, &origin, &host, "root", "secret-pw");
    assert_eq!(r.status, 401);
    assert_eq!(env.dscl_calls(), 1);

    // right password with Content-Type parameters and mixed-case header names
    let body = login_json("tester", "secret-pw");
    let r = post(
        p,
        "/login",
        &[
            ("tAiLsCaLe-UsEr-LoGiN", "owner@example.com"),
            ("oRiGiN", &origin),
            ("hOsT", &host),
            ("cOnTeNt-TyPe", "application/json; charset=utf-8"),
        ],
        body.as_bytes(),
    );
    assert_eq!(r.status, 204);
    r.assert_security_headers();
    assert!(r.body.is_empty());
    assert!(r.header("content-type").is_none());
    let sc = r.header("set-cookie").expect("set-cookie");
    let token = token_of(sc);
    assert_eq!(token.len(), 64);
    assert!(
        token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "{token}"
    );
    assert!(!env.dscl_log().contains("secret-pw"));
    assert!(!env.actions_text().contains("secret-pw"));

    let cookie = format!("foo=1; __Host-sidekick={token}; bar=2");
    let s = get(p, "/session", &[("cOoKiE", &cookie)]);
    assert_eq!(s.status, 200);
    assert_eq!(s.header("content-type"), Some("application/json"));
    assert_eq!(keys(&s.json()), ["user", "csrf"]);
    assert_eq!(s.json()["user"], "tester");
    let csrf = s.json()["csrf"].as_str().unwrap().to_string();
    assert_eq!(csrf.len(), 64);
    assert!(
        csrf.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "{csrf}"
    );
    assert_ne!(csrf, token);
    let cookie_hdr = format!("__Host-sidekick={token}");
    let s2 = get(p, "/session", &[("Cookie", cookie_hdr.as_str())]);
    assert_eq!(s2.json()["csrf"], csrf.as_str());
    assert_eq!(s2.json()["user"], "tester");

    let board_raw = r#"{"cards":[{"id":"c1","title":"x"}],"ts":"2026-12-21T00:00:00+08:00"}"#;
    fs::write(env.state.join("board.json"), board_raw).unwrap();
    let r = get(p, "/board.json", &[("Cookie", cookie_hdr.as_str())]);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), board_raw);

    fs::remove_file(env.state.join("board.json")).unwrap();
    let r = get(p, "/board.json", &[("Cookie", cookie_hdr.as_str())]);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"cards":[]}"#);

    // logout guard order: tailnet/origin, then session+csrf, then JSON body
    let r = post(
        p,
        "/logout",
        &[
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        b"{}",
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"tailnet only"}"#);
    let r = post(
        p,
        "/logout",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        b"{}",
    );
    assert_eq!(r.status, 401);
    assert_eq!(r.text(), r#"{"error":"login"}"#);
    let r = post(
        p,
        "/logout",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", cookie_hdr.as_str()),
        ],
        b"{}",
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"csrf"}"#);
    let r = post(
        p,
        "/logout",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", cookie_hdr.as_str()),
            ("X-Sidekick-CSRF", &csrf),
        ],
        b"not json",
    );
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);
    let r = post(
        p,
        "/logout",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", cookie_hdr.as_str()),
            ("X-Sidekick-CSRF", &csrf),
        ],
        b"{}",
    );
    assert_eq!(r.status, 204);
    r.assert_security_headers();
    assert_eq!(
        r.header("set-cookie"),
        Some("__Host-sidekick=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0")
    );
    assert_eq!(
        get(p, "/board.json", &[("Cookie", cookie_hdr.as_str())]).status,
        401
    );
    let r = get(p, "/session", &[("Cookie", cookie_hdr.as_str())]);
    assert_eq!(r.text(), r#"{"user":null}"#);

    let a = env.actions();
    let acts: Vec<&str> = a.iter().map(|x| x["action"].as_str().unwrap()).collect();
    assert_eq!(
        acts,
        [
            "login-failed",
            "login-failed",
            "login",
            "login-denied",
            "logout"
        ]
    );
    for line in &a {
        assert_eq!(
            keys(line),
            ["ts", "via", "actor", "result", "chars", "action"]
        );
        assert_eq!(line["via"], "web");
        assert_eq!(
            line["actor"],
            if line["action"] == "login-denied" {
                "unknown"
            } else {
                "owner@example.com"
            }
        );
        assert_eq!(line["result"], Value::Null);
        assert_eq!(line["chars"], 0);
    }
    let ts = a[2]["ts"].as_str().unwrap();
    assert_eq!(ts.len(), 25, "{ts}");
    assert_eq!(&ts[10..11], "T");
    assert!(&ts[19..20] == "+" || &ts[19..20] == "-", "{ts}");
    let log_path = env.state.join("actions.jsonl");
    assert_eq!(
        fs::metadata(&log_path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!env.actions_text().contains("secret-pw"));
    drop(srv);
}

#[test]
fn lockout_survives_restart() {
    let env = Env::new("lock");
    let srv = env.start();
    let p = srv.port;
    env.dscl_want("pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");

    for _ in 0..4 {
        assert_eq!(login_post(p, &origin, &host, "tester", "bad").status, 401);
    }
    // four failures do not lock; success does not clear the list
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 204);
    let fails = env.state.join("watch/login-fails");
    assert_eq!(fs::read_to_string(&fails).unwrap().lines().count(), 4);
    fs::remove_file(&fails).unwrap();

    let calls = env.dscl_calls();
    for _ in 0..5 {
        let r = login_post(p, &origin, &host, "tester", "bad");
        assert_eq!(r.status, 401);
        assert_eq!(r.text(), r#"{"error":"wrong"}"#);
    }
    assert_eq!(env.dscl_calls(), calls + 5);
    assert_eq!(fs::read_to_string(&fails).unwrap().lines().count(), 5);
    assert_eq!(
        fs::metadata(&fails).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let calls = env.dscl_calls();
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 429);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"error":"locked"}"#);
    let ra: i64 = r
        .header("retry-after")
        .expect("Retry-After")
        .parse()
        .unwrap();
    assert!((890..=900).contains(&ra), "Retry-After {ra}");
    assert_eq!(env.dscl_calls(), calls, "locked login must not call dscl");

    // locked is checked before the password rules
    let r = login_post(p, &origin, &host, "tester", "");
    assert_eq!(r.status, 429);
    assert_eq!(r.text(), r#"{"error":"locked"}"#);
    let a = env.actions();
    let last = a.last().unwrap();
    assert_eq!(
        keys(last),
        ["ts", "via", "actor", "result", "chars", "action"]
    );
    assert_eq!(last["action"], "login-locked");
    assert_eq!(last["actor"], "owner@example.com");

    // the lock lives in state/watch/login-fails and survives a restart
    drop(srv);
    let srv = env.start();
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 429);
    assert_eq!(r.text(), r#"{"error":"locked"}"#);
    assert!(r.header("retry-after").is_some());

    fs::remove_file(&fails).unwrap();
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 204);
    drop(srv);
}

#[test]
fn action_switch_matrix() {
    let env = Env::new("switch");
    let srv = env.start();
    let p = srv.port;
    let (cookie, csrf) = login_ok(&env, p, "pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let sw = |body: &str| {
        post(
            p,
            "/action",
            &[
                ("Tailscale-User-Login", "owner@example.com"),
                ("Origin", &origin),
                ("Host", &host),
                ("Content-Type", "application/json"),
                ("Cookie", &cookie),
                ("X-Sidekick-CSRF", &csrf),
            ],
            body.as_bytes(),
        )
    };

    let r = post(
        p,
        "/action",
        &[
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        b"{}",
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"tailnet only"}"#);
    let r = post(
        p,
        "/action",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        b"{}",
    );
    assert_eq!(r.status, 401);
    assert_eq!(r.text(), r#"{"error":"login"}"#);
    let r = post(
        p,
        "/action",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", &cookie),
        ],
        b"{}",
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"csrf"}"#);
    let r = post(
        p,
        "/action",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", &cookie),
            ("X-Sidekick-CSRF", "nope"),
        ],
        b"{}",
    );
    assert_eq!(r.status, 403);
    assert_eq!(r.text(), r#"{"error":"csrf"}"#);
    let r = post(
        p,
        "/action",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
            ("Cookie", &cookie),
            ("X-Sidekick-CSRF", &csrf),
        ],
        b"not json",
    );
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);

    let bad_bodies = vec![
        r#"{"action":"switch","worker":"w1;rm","to":"off"}"#.to_string(),
        r#"{"action":"switch","worker":"W1","to":"off"}"#.to_string(),
        r#"{"action":"switch","worker":"","to":"off"}"#.to_string(),
        r#"{"action":"switch","worker":"w1","to":"maybe"}"#.to_string(),
        r#"{"action":"switch","worker":"w1"}"#.to_string(),
        r#"{"action":"switch","to":"off"}"#.to_string(),
        format!(
            r#"{{"action":"switch","worker":"{}","to":"off"}}"#,
            "a".repeat(41)
        ),
    ];
    for body in &bad_bodies {
        let r = sw(body);
        assert_eq!(r.status, 400, "{body}");
        assert_eq!(r.text(), r#"{"error":"worker"}"#, "{body}");
        r.assert_security_headers();
    }
    assert!(env.cli_calls().is_empty());
    drop(srv);
}

#[test]
fn action_switch_codes_and_log() {
    let env = Env::new("switch2");
    let srv = env.start();
    let p = srv.port;
    let (cookie, csrf) = login_ok(&env, p, "pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let sw = |body: &str| {
        post(
            p,
            "/action",
            &[
                ("Tailscale-User-Login", "owner@example.com"),
                ("Origin", &origin),
                ("Host", &host),
                ("Content-Type", "application/json"),
                ("Cookie", &cookie),
                ("X-Sidekick-CSRF", &csrf),
            ],
            body.as_bytes(),
        )
    };

    for body in [
        r#"{"action":"switch","worker":"w1;rm","to":"off"}"#,
        r#"{"action":"switch","worker":"W1","to":"off"}"#,
        r#"{"action":"switch","worker":"","to":"off"}"#,
        r#"{"action":"switch","worker":"w1","to":"maybe"}"#,
        r#"{"action":"switch","worker":"w1"}"#,
        r#"{"action":"switch","to":"off"}"#,
    ] {
        let r = sw(body);
        assert_eq!(r.status, 400, "{body}");
        assert_eq!(r.text(), r#"{"error":"worker"}"#, "{body}");
        r.assert_security_headers();
    }
    let long_worker = format!(
        r#"{{"action":"switch","worker":"{}","to":"off"}}"#,
        "a".repeat(41)
    );
    assert_eq!(sw(&long_worker).status, 400);
    assert!(env.cli_calls().is_empty());

    env.set_switch_rc(0);
    let r = sw(r#"{"action":"switch","worker":"w1","to":"off"}"#);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"result":"off"}"#);
    assert_eq!(env.cli_calls(), vec!["switch w1 off".to_string()]);
    let log = env.cli_log();
    assert!(log.contains("VIA=\nACTOR=\nIN=\nEND\n"), "{log}");
    let a = env.actions();
    let last = a.last().unwrap();
    assert_eq!(
        keys(last),
        ["ts", "via", "actor", "result", "chars", "action", "id"]
    );
    assert_eq!(last["action"], "switch");
    assert_eq!(last["actor"], "owner@example.com");
    assert_eq!(last["id"], "w1");
    assert_eq!(last["result"], "off");
    assert_eq!(last["chars"], 0);
    assert_eq!(last["via"], "web");

    for (rc, code) in [(1, 502), (2, 400), (4, 409), (5, 502)] {
        env.set_switch_rc(rc);
        let r = sw(r#"{"action":"switch","worker":"w2","to":"on"}"#);
        assert_eq!(r.status, code, "rc {rc}");
        r.assert_security_headers();
        assert_eq!(r.header("content-type"), Some("application/json"));
        assert_eq!(r.text(), r#"{"result":"failed"}"#);
        let a = env.actions();
        let last = a.last().unwrap();
        assert_eq!(last["action"], "switch");
        assert_eq!(last["id"], "w2");
        assert_eq!(last["result"], "failed");
    }
    env.set_switch_rc(0);
    let r = sw(r#"{"action":"switch","worker":"w2","to":"on"}"#);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"result":"on"}"#);
    drop(srv);
}

#[test]
fn action_board_matrix() {
    let env = Env::new("boardact");
    let srv = env.start();
    let p = srv.port;
    let (cookie, csrf) = login_ok(&env, p, "pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let act = |body: &str| {
        post(
            p,
            "/action",
            &[
                ("Tailscale-User-Login", "owner@example.com"),
                ("Origin", &origin),
                ("Host", &host),
                ("Content-Type", "application/json"),
                ("Cookie", &cookie),
                ("X-Sidekick-CSRF", &csrf),
            ],
            body.as_bytes(),
        )
    };

    let bad = vec![
        (r#"{"id":"hermes-kanban:t_a"}"#.to_string(), "action"),
        (
            r#"{"action":"delete","id":"hermes-kanban:t_a"}"#.to_string(),
            "action",
        ),
        (
            r#"{"action":"banana","id":"hermes-kanban:t_a"}"#.to_string(),
            "action",
        ),
        (r#"{"action":"answer","id":"t_a"}"#.to_string(), "id"),
        (
            r#"{"action":"answer","id":"hermes-kanban:T_a"}"#.to_string(),
            "id",
        ),
        (
            r#"{"action":"answer","id":"hermes-kanban:t_A"}"#.to_string(),
            "id",
        ),
        (
            r#"{"action":"answer","id":"hermes-kanban:t_"}"#.to_string(),
            "id",
        ),
        (
            r#"{"action":"answer","id":"hermes-kanban:t_a;rm"}"#.to_string(),
            "id",
        ),
        (
            r#"{"action":"answer","id":"hermes-kanban:t_a-b"}"#.to_string(),
            "id",
        ),
        (
            r#"{"action":"answer","id":"xhermes-kanban:t_a"}"#.to_string(),
            "id",
        ),
        (
            format!(
                r#"{{"action":"answer","id":"hermes-kanban:t_{}"}}"#,
                "a".repeat(33)
            ),
            "id",
        ),
        (
            r#"{"action":"resume","id":"hermes-kanban:t_a","text":"not empty"}"#.to_string(),
            "text",
        ),
        (
            json!({"action": "answer", "id": "hermes-kanban:t_a", "text": "x".repeat(2001)})
                .to_string(),
            "text",
        ),
    ];
    for (body, err) in bad {
        let r = act(&body);
        assert_eq!(r.status, 400, "{body}");
        assert_eq!(r.text(), format!(r#"{{"error":"{err}"}}"#), "{body}");
        r.assert_security_headers();
    }
    assert!(env.cli_calls().is_empty());
    drop(srv);
}

#[test]
fn action_board_results_env_stdin_and_mutex() {
    let env = Env::new("boardact2");
    let srv = env.start();
    let p = srv.port;
    let (cookie, csrf) = login_ok(&env, p, "pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let act = |body: &str| {
        post(
            p,
            "/action",
            &[
                ("Tailscale-User-Login", "owner@example.com"),
                ("Origin", &origin),
                ("Host", &host),
                ("Content-Type", "application/json"),
                ("Cookie", &cookie),
                ("X-Sidekick-CSRF", &csrf),
            ],
            body.as_bytes(),
        )
    };

    env.set_board(
        0,
        r#"{"id":"hermes-kanban:t_a","action":"answer","result":"ready"}"#,
    );
    let r = act(r#"{"action":"answer","id":"hermes-kanban:t_a","text":"hello world"}"#);
    assert_eq!(r.status, 200);
    r.assert_security_headers();
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.text(), r#"{"result":"ready"}"#);
    assert_eq!(
        env.cli_calls(),
        vec!["board answer hermes-kanban:t_a --json".to_string()]
    );
    let log = env.cli_log();
    assert!(log.contains("VIA=web\n"), "{log}");
    assert!(log.contains("ACTOR=owner@example.com\n"), "{log}");
    assert!(log.contains("IN=hello world\nEND\n"), "{log}");
    assert!(
        env.actions().iter().all(|a| a["action"] != "answer"),
        "the CLI logs board actions, not the server"
    );

    env.set_board(
        4,
        r#"{"id":"hermes-kanban:t_r","action":"resume","result":"changed"}"#,
    );
    let r = act(r#"{"action":"resume","id":"hermes-kanban:t_r"}"#);
    assert_eq!(r.status, 409);
    assert_eq!(r.text(), r#"{"result":"changed"}"#);
    assert_eq!(env.cli_log().matches("IN=\nEND\n").count(), 1);

    for (rc, out, code, body) in [
        (
            1,
            r#"{"result":"no-hermes"}"#,
            503,
            r#"{"result":"no-hermes"}"#,
        ),
        (
            0,
            r#"{"result":"no-hermes"}"#,
            503,
            r#"{"result":"no-hermes"}"#,
        ),
        (2, r#"{"result":"closed"}"#, 400, r#"{"result":"closed"}"#),
        (5, r#"{"result":"failed"}"#, 502, r#"{"result":"failed"}"#),
        (0, r#"not json"#, 200, r#"{"result":"failed"}"#),
        (0, r#"{}"#, 200, r#"{"result":null}"#),
        (0, r#"[]"#, 200, r#"{"result":"failed"}"#),
        (0, r#"{"result":5}"#, 200, r#"{"result":5}"#),
    ] {
        env.set_board(rc, out);
        let r = act(r#"{"action":"close","id":"hermes-kanban:t_a","text":"done"}"#);
        assert_eq!(r.status, code, "rc {rc} out {out}");
        assert_eq!(r.text(), body, "rc {rc} out {out}");
        r.assert_security_headers();
        assert_eq!(r.header("content-type"), Some("application/json"));
    }

    // 2000 characters allowed, 32-char suffix allowed, numeric text becomes a string
    env.set_board(0, r#"{"result":"ok"}"#);
    let id32 = format!("hermes-kanban:t_{}", "a".repeat(32));
    let body = json!({"action": "close", "id": id32, "text": "x".repeat(2000)}).to_string();
    let r = act(&body);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"result":"ok"}"#);
    let body = json!({"action": "answer", "id": "hermes-kanban:t_n", "text": 5}).to_string();
    let r = act(&body);
    assert_eq!(r.status, 200);
    assert!(env.cli_log().contains("IN=5\nEND\n"));

    // one board action at a time
    fs::write(env.cli_dir.join("order"), "").unwrap();
    fs::write(env.cli_dir.join("sleep"), "0.3").unwrap();
    env.set_board(0, r#"{"result":"ready"}"#);
    let mk = |p: u16, origin: String, host: String, cookie: String, csrf: String| {
        thread::spawn(move || {
            post(
                p,
                "/action",
                &[
                    ("Tailscale-User-Login", "owner@example.com"),
                    ("Origin", &origin),
                    ("Host", &host),
                    ("Content-Type", "application/json"),
                    ("Cookie", &cookie),
                    ("X-Sidekick-CSRF", &csrf),
                ],
                br#"{"action":"resume","id":"hermes-kanban:t_c"}"#,
            )
        })
    };
    let a = mk(
        p,
        origin.clone(),
        host.clone(),
        cookie.clone(),
        csrf.clone(),
    );
    let b = mk(p, origin, host, cookie, csrf);
    assert_eq!(a.join().unwrap().status, 200);
    assert_eq!(b.join().unwrap().status, 200);
    let order = fs::read_to_string(env.cli_dir.join("order")).unwrap();
    assert_eq!(
        order.lines().collect::<Vec<_>>(),
        ["start", "end", "start", "end"]
    );
    drop(srv);
}

#[test]
fn session_idle_zero_expires_and_os_user_is_the_default() {
    let env = Env::new("idle");
    let srv = env.start_with("0", Some("tester"));
    let p = srv.port;
    env.dscl_want("pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 204);
    let cookie = format!(
        "__Host-sidekick={}",
        token_of(r.header("set-cookie").unwrap())
    );
    thread::sleep(Duration::from_millis(1200));
    let r = get(p, "/session", &[("Cookie", &cookie)]);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"user":null}"#);
    let r = get(p, "/board.json", &[("Cookie", &cookie)]);
    assert_eq!(r.status, 401);
    drop(srv);
    drop(env);

    let env2 = Env::new("osuser");
    let srv2 = env2.start_with("30", None);
    let p = srv2.port;
    let os_user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout)
        .unwrap()
        .trim()
        .to_string();
    assert!(!os_user.is_empty());
    env2.dscl_want("pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let r = login_post(p, &origin, &host, &os_user, "wrong");
    assert_eq!(r.status, 401);
    assert!(
        env2.dscl_log()
            .lines()
            .any(|l| l == format!(". -authonly {os_user}")),
        "{}",
        env2.dscl_log()
    );
    drop(srv2);
}

#[test]
fn parallel_failed_logins_are_serialized_and_lock_after_five() {
    let env = Env::new("loginrace");
    let srv = env.start();
    let p = srv.port;
    env.dscl_want("pw");
    env.dscl_sleep("0.2");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let mut handles = Vec::new();
    for _ in 0..8 {
        let origin = origin.clone();
        let host = host.clone();
        handles.push(thread::spawn(move || {
            login_post(p, &origin, &host, "tester", "wrong")
        }));
    }
    let statuses: Vec<u16> = handles
        .into_iter()
        .map(|h| h.join().unwrap().status)
        .collect();
    let wrong = statuses.iter().filter(|s| **s == 401).count();
    let locked = statuses.iter().filter(|s| **s == 429).count();
    assert!(wrong <= 5, "{statuses:?}");
    assert_eq!(wrong + locked, 8, "{statuses:?}");
    let fails = fs::read_to_string(env.state.join("watch/login-fails")).unwrap();
    assert_eq!(fails.lines().count(), wrong, "{fails}");
    assert!(fails.lines().count() <= 5, "{fails}");
    assert_eq!(env.dscl_calls(), wrong);
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 429);
    assert_eq!(r.text(), r#"{"error":"locked"}"#);
    assert!(r.header("retry-after").is_some());
    drop(srv);
}

#[test]
fn strict_body_framing_and_content_length_required() {
    let env = Env::new("framing");
    let srv = env.start();
    let p = srv.port;
    env.dscl_want("pw");
    let origin = format!("http://127.0.0.1:{p}");
    let host = format!("127.0.0.1:{p}");
    let short_body = login_json("tester", "pw");
    let head = |extra: &str| {
        format!(
            "POST /login HTTP/1.1\r\nHost: {host}\r\nTailscale-User-Login: owner@example.com\r\nOrigin: {origin}\r\nContent-Type: application/json\r\n{extra}Connection: close\r\n\r\n"
        )
    };

    // Content-Length says 9000 but only a short body arrives before EOF.
    let raw = format!("{}{}", head("Content-Length: 9000\r\n"), short_body);
    let r = send_raw(p, raw.as_bytes(), true);
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);
    r.assert_security_headers();

    // Content-Length 9000 and no body at all; the reply must not wait for 9000 bytes.
    let r = send_raw(p, head("Content-Length: 9000\r\n").as_bytes(), false);
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);

    // No Content-Length on a POST body is refused rather than guessed.
    let raw = format!("{}{}", head(""), short_body);
    let r = send_raw(p, raw.as_bytes(), true);
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);

    for cl in ["-1", "abc", "12x", ""] {
        let raw = format!(
            "{}{}",
            head(&format!("Content-Length: {cl}\r\n")),
            short_body
        );
        let r = send_raw(p, raw.as_bytes(), true);
        assert_eq!(r.status, 400, "Content-Length {cl:?}");
        assert_eq!(r.text(), r#"{"error":"body"}"#, "Content-Length {cl:?}");
    }
    assert_eq!(env.dscl_calls(), 0, "framing errors must not reach dscl");

    // A correct Content-Length and body still succeeds.
    let r = login_post(p, &origin, &host, "tester", "pw");
    assert_eq!(r.status, 204);
    assert_eq!(env.dscl_calls(), 1);

    // A valid JSON body of 8193 bytes is refused before dscl.
    let mut big = short_body.clone().into_bytes();
    big.resize(8193, b' ');
    let r = post(
        p,
        "/login",
        &[
            ("Tailscale-User-Login", "owner@example.com"),
            ("Origin", &origin),
            ("Host", &host),
            ("Content-Type", "application/json"),
        ],
        &big,
    );
    assert_eq!(r.status, 400);
    assert_eq!(r.text(), r#"{"error":"body"}"#);
    assert_eq!(env.dscl_calls(), 1);
    drop(srv);
}

#[test]
fn head_size_limit_is_enforced_before_terminator_and_parsing() {
    let env = Env::new("headlimit");
    let srv = env.start();
    let p = srv.port;

    let r = get(p, "/session", &[("X-Pad", "small")]);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"user":null}"#);

    let head_of_len = |total: usize| -> Vec<u8> {
        let prefix = format!("GET /session HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nX-Pad: ");
        let suffix = "\r\n\r\n";
        let pad = total - prefix.len() - suffix.len();
        let mut raw = prefix.into_bytes();
        raw.resize(raw.len() + pad, b'a');
        raw.extend_from_slice(suffix.as_bytes());
        assert_eq!(raw.len(), total);
        raw
    };

    let r = send_raw(p, &head_of_len(65535), false);
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), r#"{"user":null}"#);

    for total in [65536, 65537] {
        let r = send_raw(p, &head_of_len(total), false);
        assert_eq!(r.status, 431, "head {total}");
        assert_eq!(r.text(), r#"{"error":"head"}"#, "head {total}");
        r.assert_security_headers();
    }

    let huge = format!(
        "GET /session HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nX-Pad: {}\r\n\r\n",
        "a".repeat(65536)
    );
    let r = send_raw(p, huge.as_bytes(), false);
    assert_eq!(r.status, 431);
    assert_eq!(r.text(), r#"{"error":"head"}"#);
    drop(srv);
}

#[test]
fn slow_drip_after_complete_body_is_cut_by_total_drain_deadline() {
    let env = Env::new("slowdrip");
    let srv = env.start();
    let p = srv.port;
    env.dscl_want("pw");
    let body = login_json("tester", "pw");
    let raw = format!(
        "POST /login HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nTailscale-User-Login: owner@example.com\r\nOrigin: http://127.0.0.1:{p}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let addr = SocketAddr::from(([127, 0, 0, 1], p));

    #[cfg(target_os = "macos")]
    let threads_before = {
        // Let the startup probe's own short drain expire before taking the idle baseline.
        thread::sleep(Duration::from_millis(400));
        thread_count(srv.child.id())
    };

    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    s.flush().unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    assert_eq!(parse_response(&buf).status, 204);

    // One byte every 0.6 s without FIN: a per-read timeout resets on every byte and holds the
    // server thread open; a total drain deadline must close the connection within 1.5 s.
    let start = Instant::now();
    let mut closed = false;
    while start.elapsed() < Duration::from_millis(1500) {
        thread::sleep(Duration::from_millis(600));
        if start.elapsed() > Duration::from_millis(1500) {
            break;
        }
        if s.write_all(b"x").is_err() || s.take_error().unwrap().is_some() {
            closed = true;
            break;
        }
    }
    let elapsed = start.elapsed();
    assert!(
        closed,
        "slow drip kept the server connection open for {elapsed:?}"
    );
    assert!(
        elapsed <= Duration::from_millis(1500),
        "closed after {elapsed:?}"
    );

    #[cfg(target_os = "macos")]
    {
        let until = Instant::now() + Duration::from_millis(200);
        while thread_count(srv.child.id()) > threads_before && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
        let after = thread_count(srv.child.id());
        assert!(
            after <= threads_before,
            "server thread still alive after drain closed ({after} > {threads_before})"
        );
    }

    // Normal drain: complete body plus trailing bytes then FIN still gets the reply intact.
    let mut s2 = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
    s2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s2.write_all(raw.as_bytes()).unwrap();
    s2.write_all(b"trailing").unwrap();
    s2.shutdown(std::net::Shutdown::Write).unwrap();
    let mut buf2 = Vec::new();
    s2.read_to_end(&mut buf2).unwrap();
    assert_eq!(parse_response(&buf2).status, 204);
    drop(srv);
}

#[test]
fn hidden_command_is_not_usage_and_sigterm_exits_cleanly() {
    let out = Command::new(BIN)
        .arg("frobnicate")
        .env("HOME", std::env::temp_dir())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("sidekick — run heavy jobs"), "{err}");
    assert!(
        !err.contains("web-serve"),
        "hidden command leaked into usage: {err}"
    );

    let out = Command::new(BIN)
        .arg("web-serve")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));

    let env = Env::new("signal");
    let srv = env.start();
    let r = get(srv.port, "/session", &[]);
    assert_eq!(r.status, 200);
    let st = srv.term_and_wait();
    assert!(st.success(), "SIGTERM exit: {st:?}");
}
