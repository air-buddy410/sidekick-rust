//! Hidden `web-serve <port> <state> <cli> <index>`: the login web server `watch` runs when
//! `web.login` is true (BSD 8.4, TRD 14.3/14.4), ported from `web/server.rb` with the same routes,
//! status codes, headers, state files and actions.jsonl lines. Runs before the config is read.
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ffi::CStr;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use uuid::Uuid;

const WINDOW: i64 = 15 * 60;
const LIMIT: usize = 5;
const ABS: i64 = 12 * 3600;
const BODY_MAX: usize = 8192;
const HEAD_MAX: usize = 64 * 1024;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn obj(fields: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in fields {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

fn err(msg: &str) -> Value {
    obj(vec![("error", Value::String(msg.into()))])
}

fn ruby_to_s(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => other.to_string(),
    }
}

/// Ruby `String#to_i` for the few numbers this server reads (env, Content-Length-like args).
fn ruby_to_i(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut val: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        val = val
            .saturating_mul(10)
            .saturating_add(i64::from(b[i] - b'0'));
        i += 1;
    }
    if i == start {
        return 0;
    }
    if neg { -val } else { val }
}

fn expired(now: i64, born: i64, seen: i64, idle: i64) -> bool {
    now - seen > idle || now - born > ABS
}

struct Session {
    user: String,
    csrf: String,
    born: i64,
    seen: i64,
}

struct Active {
    user: String,
    csrf: String,
    token: String,
}

struct Req {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Req {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn cookie(&self, name: &str) -> Option<String> {
        for (k, v) in &self.headers {
            if k != "cookie" {
                continue;
            }
            for part in v.split(';') {
                if let Some((n, val)) = part.split_once('=')
                    && n.trim() == name
                {
                    let val = val.trim();
                    let val = val
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or(val);
                    return Some(val.to_string());
                }
            }
        }
        None
    }
}

struct Reply {
    code: u16,
    content_type: Option<&'static str>,
    body: Vec<u8>,
    extra: Vec<(String, String)>,
}

impl Reply {
    fn empty(code: u16) -> Reply {
        Reply {
            code,
            content_type: None,
            body: Vec::new(),
            extra: Vec::new(),
        }
    }

    fn json(code: u16, v: &Value) -> Reply {
        Reply {
            code,
            content_type: Some("application/json"),
            body: v.to_string().into_bytes(),
            extra: Vec::new(),
        }
    }

    fn html(code: u16, body: Vec<u8>) -> Reply {
        Reply {
            code,
            content_type: Some("text/html; charset=utf-8"),
            body,
            extra: Vec::new(),
        }
    }

    fn header(mut self, k: &str, v: impl Into<String>) -> Reply {
        self.extra.push((k.into(), v.into()));
        self
    }
}

struct Server {
    st: PathBuf,
    sk: String,
    index: PathBuf,
    user: String,
    dscl: String,
    idle: i64,
    sessions: Mutex<HashMap<String, Session>>,
    files: Mutex<()>,
    act: Mutex<()>,
    login: Mutex<()>,
}

fn tailnet(req: &Req) -> String {
    req.header("tailscale-user-login").unwrap_or("").to_string()
}

/// Ruby's strict check: `URI(origin)` host/port (80/443 omitted) equals Host (or X-Forwarded-Host,
/// 80/443 suffix stripped).
fn same_origin(req: &Req) -> bool {
    let Some(o) = req.header("origin") else {
        return false;
    };
    let host = req
        .header("x-forwarded-host")
        .or_else(|| req.header("host"))
        .unwrap_or("");
    let Some((ohost, oport)) = origin_host_port(o) else {
        return false;
    };
    let opart = if oport == Some(80) || oport == Some(443) {
        ohost.to_string()
    } else {
        match oport {
            Some(p) => format!("{ohost}:{p}"),
            None => format!("{ohost}:"),
        }
    };
    let h = host
        .strip_suffix(":80")
        .or_else(|| host.strip_suffix(":443"))
        .unwrap_or(host);
    opart == h
}

fn origin_host_port(o: &str) -> Option<(&str, Option<u32>)> {
    let idx = o.find("://")?;
    let scheme = &o[..idx];
    if scheme.is_empty()
        || !scheme.as_bytes()[0].is_ascii_alphabetic()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return None;
    }
    let rest = &o[idx + 3..];
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut auth = &rest[..auth_end];
    if let Some(at) = auth.rfind('@') {
        auth = &auth[at + 1..];
    }
    let default = match scheme.to_ascii_lowercase().as_str() {
        "http" => Some(80),
        "https" => Some(443),
        "ftp" => Some(21),
        _ => None,
    };
    let (host, port_str) = if let Some(after_bracket) = auth.strip_prefix('[') {
        let end = after_bracket.find(']')?;
        let host = &auth[..end + 2];
        let after = &auth[end + 2..];
        let port_str = if after.is_empty() {
            None
        } else {
            Some(after.strip_prefix(':')?)
        };
        (host, port_str)
    } else if let Some((h, p)) = auth.rsplit_once(':') {
        (h, Some(p))
    } else {
        (auth, None)
    };
    if host.is_empty() {
        return None;
    }
    let port = match port_str {
        None | Some("") => default,
        Some(p) => Some(p.parse::<u32>().ok()?),
    };
    Some((host, port))
}

fn json_body(req: &Req) -> Option<Map<String, Value>> {
    let ct = req.header("content-type").unwrap_or("");
    if !ct.starts_with("application/json") {
        return None;
    }
    if req.body.len() > BODY_MAX {
        return None;
    }
    match serde_json::from_slice::<Value>(&req.body).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn valid_worker(w: &str) -> bool {
    let n = w.chars().count();
    (1..=40).contains(&n)
        && w.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn valid_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("hermes-kanban:t_") else {
        return false;
    };
    let n = rest.chars().count();
    (1..=32).contains(&n)
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn random_hex64() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

impl Server {
    fn append_action(&self, actor: Option<&str>, fields: Vec<(&str, Value)>) {
        let mut m = Map::new();
        m.insert("ts".into(), Value::String(crate::iso(crate::now_s())));
        m.insert("via".into(), Value::String("web".into()));
        m.insert(
            "actor".into(),
            Value::String(actor.unwrap_or("unknown").into()),
        );
        m.insert("result".into(), Value::Null);
        m.insert("chars".into(), Value::from(0));
        for (k, v) in fields {
            m.insert(k.into(), v);
        }
        let line = Value::Object(m).to_string();
        let path = self.st.join("actions.jsonl");
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&path)
        {
            let _ = f.write_all(line.as_bytes());
            let _ = f.write_all(b"\n");
        }
    }

    fn log_action(&self, actor: Option<&str>, fields: Vec<(&str, Value)>) {
        let _g = lock(&self.files);
        self.append_action(actor, fields);
    }

    /// BSD 8.5: at most one login-denied line a minute, so a flood cannot push older lines out.
    fn log_denied(&self, who: &str) {
        let _g = lock(&self.files);
        let now = crate::now_s();
        let last = fs::read_to_string(self.st.join("watch/denied-last"))
            .map(|s| ruby_to_i(&s))
            .unwrap_or(0);
        if last > now - 60 {
            return;
        }
        let _ = fs::write(self.st.join("watch/denied-last"), now.to_string());
        let actor = if who.is_empty() { None } else { Some(who) };
        self.append_action(
            actor,
            vec![("action", Value::String("login-denied".into()))],
        );
    }

    fn fails_recent_at(&self, now: i64) -> Vec<i64> {
        fs::read_to_string(self.st.join("watch/login-fails"))
            .map(|s| {
                s.split_whitespace()
                    .map(ruby_to_i)
                    .filter(|t| now - t < WINDOW)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn locked_for(&self) -> i64 {
        let _g = lock(&self.files);
        let now = crate::now_s();
        let f = self.fails_recent_at(now);
        if f.len() >= LIMIT {
            let min = *f.iter().min().unwrap_or(&now);
            WINDOW - (crate::now_s() - min)
        } else {
            0
        }
    }

    fn add_fail(&self) {
        let _g = lock(&self.files);
        let now = crate::now_s();
        let mut f = self.fails_recent_at(now);
        f.push(now);
        let mut text = f.iter().map(i64::to_string).collect::<Vec<_>>().join("\n");
        text.push('\n');
        let path = self.st.join("watch/login-fails");
        if fs::write(&path, text).is_ok() {
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
    }

    fn session_of(&self, token: Option<&str>) -> Option<Active> {
        let token = token?;
        let mut map = lock(&self.sessions);
        let now = crate::now_s();
        let is_expired = {
            let s = map.get(token)?;
            expired(now, s.born, s.seen, self.idle)
        };
        if is_expired {
            map.remove(token);
            return None;
        }
        let s = map.get_mut(token)?;
        s.seen = now;
        Some(Active {
            user: s.user.clone(),
            csrf: s.csrf.clone(),
            token: token.to_string(),
        })
    }

    /// nil = already answered with an error
    fn post_guard(
        &self,
        req: &Req,
        need_session: bool,
    ) -> Result<(Option<Active>, Map<String, Value>), Reply> {
        let who = tailnet(req);
        if who.is_empty() || !same_origin(req) {
            self.log_denied(&who);
            return Err(Reply::json(403, &err("tailnet only")));
        }
        let session = if need_session {
            let Some(s) = self.session_of(req.cookie("__Host-sidekick").as_deref()) else {
                return Err(Reply::json(401, &err("login")));
            };
            if req.header("x-sidekick-csrf") != Some(s.csrf.as_str()) {
                return Err(Reply::json(403, &err("csrf")));
            }
            Some(s)
        } else {
            None
        };
        let Some(b) = json_body(req) else {
            return Err(Reply::json(400, &err("body")));
        };
        Ok((session, b))
    }

    fn dscl_auth(&self, user: &str, pw: &str) -> bool {
        let mut cmd = Command::new(&self.dscl);
        cmd.arg(".")
            .arg("-authonly")
            .arg(user)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: pre_exec runs only the async-signal-safe setsid call in the forked child; setsid gives it
        // its own session/process group and no controlling terminal; no memory is touched.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let Ok(mut child) = cmd.spawn() else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(pw.as_bytes());
            let _ = stdin.write_all(b"\n");
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    fn route_login(&self, req: &Req) -> Reply {
        if req.method != "POST" {
            return Reply::empty(405);
        }
        let (_, b) = match self.post_guard(req, false) {
            Ok(x) => x,
            Err(r) => return r,
        };
        let who = tailnet(req);
        let _login = lock(&self.login);
        let wait = self.locked_for();
        if wait > 0 {
            self.log_action(
                Some(&who),
                vec![("action", Value::String("login-locked".into()))],
            );
            return Reply::json(429, &err("locked")).header("Retry-After", wait.to_string());
        }
        let u = ruby_to_s(b.get("user"));
        let pw = ruby_to_s(b.get("password"));
        if pw.is_empty() || pw.len() > 128 || pw.contains('\n') {
            return Reply::json(400, &err("body"));
        }
        let ok = u == self.user && self.dscl_auth(&u, &pw);
        if !ok {
            self.add_fail();
            self.log_action(
                Some(&who),
                vec![("action", Value::String("login-failed".into()))],
            );
            return Reply::json(401, &err("wrong"));
        }
        let tok = random_hex64();
        let csrf = random_hex64();
        let now = crate::now_s();
        {
            let mut map = lock(&self.sessions);
            map.insert(
                tok.clone(),
                Session {
                    user: u,
                    csrf,
                    born: now,
                    seen: now,
                },
            );
        }
        self.log_action(Some(&who), vec![("action", Value::String("login".into()))]);
        Reply::empty(204).header(
            "Set-Cookie",
            format!("__Host-sidekick={tok}; Path=/; Secure; HttpOnly; SameSite=Strict"),
        )
    }

    fn route_logout(&self, req: &Req) -> Reply {
        if req.method != "POST" {
            return Reply::empty(405);
        }
        let (session, _) = match self.post_guard(req, true) {
            Ok(x) => x,
            Err(r) => return r,
        };
        let Some(s) = session else {
            return Reply::empty(500);
        };
        lock(&self.sessions).remove(&s.token);
        let who = tailnet(req);
        self.log_action(Some(&who), vec![("action", Value::String("logout".into()))]);
        Reply::empty(204).header(
            "Set-Cookie",
            "__Host-sidekick=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0",
        )
    }

    fn route_board(&self, req: &Req) -> Reply {
        if req.method != "GET" {
            return Reply::empty(405);
        }
        if self
            .session_of(req.cookie("__Host-sidekick").as_deref())
            .is_none()
        {
            return Reply::json(401, &err("login"));
        }
        let body =
            fs::read(self.st.join("board.json")).unwrap_or_else(|_| b"{\"cards\":[]}".to_vec());
        Reply {
            code: 200,
            content_type: Some("application/json"),
            body,
            extra: Vec::new(),
        }
    }

    fn run_switch(&self, w: &str, to: &str) -> Option<i32> {
        Command::new(&self.sk)
            .args(["switch", w, to])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()
            .and_then(|s| s.code())
    }

    fn run_board(&self, action: &str, id: &str, text: &str, actor: &str) -> (Vec<u8>, Option<i32>) {
        let mut cmd = Command::new(&self.sk);
        cmd.args(["board", action, id, "--json"])
            .env("SIDEKICK_VIA", "web")
            .env("SIDEKICK_ACTOR", actor)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut child) = cmd.spawn() else {
            return (Vec::new(), None);
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        match child.wait_with_output() {
            Ok(o) => (o.stdout, o.status.code()),
            Err(_) => (Vec::new(), None),
        }
    }

    fn route_action(&self, req: &Req) -> Reply {
        if req.method != "POST" {
            return Reply::empty(405);
        }
        let (_, b) = match self.post_guard(req, true) {
            Ok(x) => x,
            Err(r) => return r,
        };
        let a = ruby_to_s(b.get("action"));
        let who = tailnet(req);
        if a == "switch" {
            let w = ruby_to_s(b.get("worker"));
            let to = ruby_to_s(b.get("to"));
            if !valid_worker(&w) || !(to == "on" || to == "off") {
                return Reply::json(400, &err("worker"));
            }
            let status = {
                let _g = lock(&self.act);
                self.run_switch(&w, &to)
            };
            let ok = status == Some(0);
            let r = if ok { to } else { "failed".to_string() };
            let code = match status {
                Some(0) => 200,
                Some(1) => 502,
                Some(2) => 400,
                Some(4) => 409,
                _ => 502,
            };
            self.log_action(
                Some(&who),
                vec![
                    ("action", Value::String("switch".into())),
                    ("id", Value::String(w)),
                    ("result", Value::String(r.clone())),
                ],
            );
            return Reply::json(code, &obj(vec![("result", Value::String(r))]));
        }
        let id = ruby_to_s(b.get("id"));
        if !(a == "answer" || a == "resume" || a == "close") {
            return Reply::json(400, &err("action"));
        }
        if !valid_id(&id) {
            return Reply::json(400, &err("id"));
        }
        let text = ruby_to_s(b.get("text"));
        if (a == "resume" && !text.is_empty()) || text.chars().count() > 2000 {
            return Reply::json(400, &err("text"));
        }
        let (out, status) = {
            let _g = lock(&self.act);
            self.run_board(&a, &id, &text, &who)
        };
        let r = match serde_json::from_slice::<Value>(&out) {
            Ok(Value::Object(m)) => m.get("result").cloned().unwrap_or(Value::Null),
            _ => Value::String("failed".into()),
        };
        let code = if r == Value::String("no-hermes".into()) {
            503
        } else {
            match status {
                Some(0) => 200,
                Some(1) => 502,
                Some(2) => 400,
                Some(4) => 409,
                _ => 502,
            }
        };
        Reply::json(code, &obj(vec![("result", r)]))
    }

    fn handle(&self, req: &Req) -> Reply {
        match req.path.as_str() {
            "/" | "/index.html" => {
                if req.method != "GET" {
                    return Reply::empty(405);
                }
                match fs::read(&self.index) {
                    Ok(b) => Reply::html(200, b),
                    Err(_) => Reply::empty(500),
                }
            }
            "/session" => {
                if req.method != "GET" {
                    return Reply::empty(405);
                }
                match self.session_of(req.cookie("__Host-sidekick").as_deref()) {
                    Some(s) => Reply::json(
                        200,
                        &obj(vec![
                            ("user", Value::String(s.user)),
                            ("csrf", Value::String(s.csrf)),
                        ]),
                    ),
                    None => Reply::json(200, &obj(vec![("user", Value::Null)])),
                }
            }
            "/login" => self.route_login(req),
            "/logout" => self.route_logout(req),
            "/board.json" => self.route_board(req),
            "/action" => self.route_action(req),
            _ => Reply::json(404, &err("not found")),
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Result<Req, Reply> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            if i + 4 >= HEAD_MAX {
                return Err(Reply::json(431, &err("head")));
            }
            break i;
        }
        if buf.len() >= HEAD_MAX {
            return Err(Reply::json(431, &err("head")));
        }
        let n = match stream.read(&mut tmp) {
            Ok(0) | Err(_) => return Err(Reply::json(400, &err("head"))),
            Ok(n) => n,
        };
        buf.extend_from_slice(&tmp[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]);
    let mut lines = head.split("\r\n");
    let Some(first_line) = lines.next() else {
        return Err(Reply::json(400, &err("head")));
    };
    let mut first = first_line.split_whitespace();
    let (Some(method), Some(target)) = (first.next(), first.next()) else {
        return Err(Reply::json(400, &err("head")));
    };
    let method = method.to_string();
    let path = target
        .split(['?', '#'])
        .next()
        .unwrap_or(target)
        .to_string();
    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let cl_headers: Vec<&str> = headers
        .iter()
        .filter(|(k, _)| k == "content-length")
        .map(|(_, v)| v.trim())
        .collect();
    let cl = match cl_headers.as_slice() {
        [] => None,
        [v] if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => match v.parse::<usize>() {
            Ok(n) => Some(n),
            Err(_) => return Err(Reply::json(400, &err("body"))),
        },
        _ => return Err(Reply::json(400, &err("body"))),
    };
    let want = match cl {
        Some(n) if n > BODY_MAX => return Err(Reply::json(400, &err("body"))),
        Some(n) => n,
        None if method == "POST" => {
            return Err(Reply::json(400, &err("body")));
        }
        None => 0,
    };
    let mut body = buf[head_end + 4..].to_vec();
    if body.len() > want {
        body.truncate(want);
    }
    while body.len() < want {
        let n = match stream.read(&mut tmp) {
            Ok(0) | Err(_) => return Err(Reply::json(400, &err("body"))),
            Ok(n) => n,
        };
        body.extend_from_slice(&tmp[..n]);
        if body.len() > want {
            body.truncate(want);
        }
    }
    Ok(Req {
        method,
        path,
        headers,
        body,
    })
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "OK",
    }
}

fn write_reply(stream: &mut TcpStream, r: &Reply) -> std::io::Result<()> {
    let mut out = Vec::with_capacity(256 + r.body.len());
    write!(
        out,
        "HTTP/1.1 {} {}\r\nCache-Control: no-store\r\nContent-Security-Policy: frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\n",
        r.code,
        reason(r.code)
    )?;
    if let Some(ct) = r.content_type {
        write!(out, "Content-Type: {ct}\r\n")?;
    }
    for (k, v) in &r.extra {
        write!(out, "{k}: {v}\r\n")?;
    }
    write!(
        out,
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        r.body.len()
    )?;
    out.extend_from_slice(&r.body);
    stream.write_all(&out)?;
    stream.flush()
}

fn install_signals() {
    use signal_hook::consts::{SIGINT, SIGTERM};
    if let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGINT, SIGTERM]) {
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                std::process::exit(0);
            }
        });
    }
}

fn os_user() -> String {
    // SAFETY: getpwuid returns a pointer to static passwd data; the name is copied immediately.
    let name = unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_name.is_null() {
            None
        } else {
            Some(CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned())
        }
    };
    name.or_else(|| std::env::var("USER").ok())
        .unwrap_or_default()
}

pub fn serve(args: &[String]) -> i32 {
    if args.len() < 4 {
        crate::die(2, "web-serve needs <port> <state> <cli> <index>");
    }
    let Ok(port) = u16::try_from(ruby_to_i(&args[0])) else {
        crate::die(2, "web-serve: bad port");
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("sidekick: web-serve: {e}");
            return 1;
        }
    };
    install_signals();
    let idle_min = match std::env::var("SIDEKICK_WEB_IDLE") {
        Ok(s) => ruby_to_i(&s),
        Err(_) => 30,
    };
    let user = std::env::var("SIDEKICK_WEB_USER").unwrap_or_else(|_| os_user());
    let dscl = std::env::var("SIDEKICK_DSCL").unwrap_or_else(|_| "/usr/bin/dscl".into());
    let srv = Arc::new(Server {
        st: PathBuf::from(&args[1]),
        sk: args[2].clone(),
        index: PathBuf::from(&args[3]),
        user,
        dscl,
        idle: idle_min.saturating_mul(60),
        sessions: Mutex::new(HashMap::new()),
        files: Mutex::new(()),
        act: Mutex::new(()),
        login: Mutex::new(()),
    });
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let srv = Arc::clone(&srv);
        std::thread::spawn(move || {
            let mut stream = stream;
            let reply = match read_request(&mut stream) {
                Ok(req) => srv.handle(&req),
                Err(reply) => reply,
            };
            let _ = write_reply(&mut stream, &reply);
            // Send FIN, then drain briefly so unread request bytes do not turn close() into a RST.
            // One total deadline, not per read: a slow sender must not keep this thread alive.
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let deadline = Instant::now() + Duration::from_millis(300);
            let mut sink = [0u8; 4096];
            let mut drained = 0usize;
            while drained < 64 * 1024 {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
                    break;
                }
                match stream.read(&mut sink) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => drained += n,
                }
            }
        });
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_expiry_uses_strict_idle_and_abs_boundaries() {
        assert!(!expired(1000, 1000, 1000, 1800));
        assert!(!expired(2800, 1000, 1000, 1800));
        assert!(expired(2801, 1000, 1000, 1800));
        assert!(!expired(1000 + ABS, 1000, 1000 + ABS, 999_999));
        assert!(expired(1000 + ABS + 1, 1000, 1000 + ABS + 1, 999_999));
        assert!(!expired(1000, 1000, 1000, 0));
        assert!(expired(1001, 1000, 1000, 0));
        assert!(expired(1000, 1000, 1000, -60));
    }

    #[test]
    fn ruby_to_i_and_origin_host_port() {
        assert_eq!(ruby_to_i(" 30x"), 30);
        assert_eq!(ruby_to_i(""), 0);
        assert_eq!(ruby_to_i("-5"), -5);
        assert_eq!(
            origin_host_port("http://example.com"),
            Some(("example.com", Some(80)))
        );
        assert_eq!(
            origin_host_port("https://u:p@host:8443/x"),
            Some(("host", Some(8443)))
        );
        assert_eq!(
            origin_host_port("http://[::1]:3000"),
            Some(("[::1]", Some(3000)))
        );
        assert_eq!(origin_host_port("null"), None);
        assert_eq!(origin_host_port("http://x:abc"), None);
    }
}
