//! `update --check|sync|back|--force`: GitHub releases, bundle checks, swap with Sidekick.app.old
//! (BSD 10.2-10.5, U81-U90, U129).
use crate::node::{Ctx, entries, json_file};
use crate::run::cap;
use crate::{bash, bash_ok, bash_out, die, iso, js, now_s, qnow, sq, usage};
use serde_json::{Map, Value};
use std::ffi::CString;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const UREPO: &str = "air-buddy410/sidekick-rust";
const WATCH_ID: &str = "io.github.sidekick.watch";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// bash 1.4.5's VERSION: `update.json.current` when no Sidekick.app is installed.
const COMPAT_VERSION: &str = "1.4.5";

fn env_nonempty(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|s| !s.is_empty())
}

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub(crate) fn self_path() -> PathBuf {
    let e = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sidekick"));
    fs::canonicalize(&e).unwrap_or(e)
}

fn uapp() -> String {
    env_nonempty("SIDEKICK_APP").unwrap_or_else(|| "/Applications/Sidekick.app".into())
}

fn uapi() -> String {
    env_nonempty("SIDEKICK_UPDATE_API")
        .unwrap_or_else(|| format!("https://api.github.com/repos/{UREPO}/releases/latest"))
}

fn udl_base() -> String {
    env_nonempty("SIDEKICK_UPDATE_DL")
        .unwrap_or_else(|| format!("https://github.com/{UREPO}/releases/download"))
}

fn umanual() -> String {
    format!("https://github.com/{UREPO}/releases/latest")
}

fn remove_any(p: &Path) {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => {
            let _ = fs::remove_dir_all(p);
        }
        Ok(_) => {
            let _ = fs::remove_file(p);
        }
        Err(_) => {}
    }
}

fn dirname(p: &str) -> String {
    let s = Path::new(p)
        .parent()
        .map(|x| x.display().to_string())
        .unwrap_or_default();
    if s.is_empty() { ".".into() } else { s }
}

fn basename(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn plutil_extract(path: &Path, key: &str) -> Option<String> {
    let o = Command::new("plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if o.status.success() {
        Some(
            String::from_utf8_lossy(&o.stdout)
                .trim_end_matches('\n')
                .to_string(),
        )
    } else {
        None
    }
}

fn uappver(app: &str) -> Option<String> {
    plutil_extract(
        &Path::new(app).join("Contents/Info.plist"),
        "CFBundleShortVersionString",
    )
}

/// The bundled CLI matches `v`: the 1.4.5 CLI is a bash script with a `VERSION=` line; this Rust CLI
/// is a binary and answers `version` ("sidekick <v>").
fn bundle_cli_matches(bdl: &Path, v: &str) -> bool {
    let cli = bdl.join("Contents/Resources/sidekick");
    if let Ok(text) = fs::read_to_string(&cli) {
        let lines = text
            .lines()
            .filter_map(|l| l.strip_prefix("VERSION="))
            .collect::<Vec<_>>()
            .join("\n");
        if !lines.is_empty() {
            return lines == v;
        }
    }
    Command::new(&cli)
        .arg("version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout).trim() == format!("sidekick {v}")
        })
}

fn raw_value(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Array(a) => Some(a.len().to_string()),
        Value::Object(_) => None,
    }
}

/// plutil raw of key `k` in JSON object v (empty when missing/null).
fn jget_raw(v: &Value, k: &str) -> String {
    v.get(k).and_then(raw_value).unwrap_or_default()
}

fn cq(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn uallowed(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    matches!(
        host,
        "api.github.com"
            | "github.com"
            | "release-assets.githubusercontent.com"
            | "objects.githubusercontent.com"
    )
}

fn uvalid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn vparts(s: &str) -> [u64; 3] {
    if !uvalid(s) {
        return [0; 3];
    }
    let mut it = s.split('.').map(|x| x.parse::<u64>().unwrap_or(0));
    [
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    ]
}

/// a newer than b, number by number; invalid versions count as 0.0.0.
fn unewer(a: &str, b: &str) -> bool {
    let (x, y) = (vparts(a), vparts(b));
    for i in 0..3 {
        if x[i] > y[i] {
            return true;
        }
        if x[i] < y[i] {
            return false;
        }
    }
    false
}

/// "14.0" -> "14.0.0".
fn v3(m: &str) -> String {
    let p: Vec<&str> = m.split('.').collect();
    (0..3)
        .map(|i| match p.get(i) {
            Some(x) if !x.is_empty() => *x,
            _ => "0",
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn valid_tag(t: &str) -> bool {
    t.strip_prefix('v').is_some_and(uvalid)
}

fn ingit(p: &Path) -> bool {
    let resolved = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut d = resolved
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"));
    while d != Path::new("/") && !d.as_os_str().is_empty() {
        if d.join(".git").exists() {
            return true;
        }
        match d.parent() {
            Some(x) if x != d => d = x.to_path_buf(),
            _ => break,
        }
    }
    false
}

fn udevcli() -> bool {
    let home = home_dir();
    let mut paths: Vec<String> = vec![
        self_path().display().to_string(),
        home.join(".local/bin/sidekick").display().to_string(),
        "/opt/homebrew/bin/sidekick".into(),
        "/usr/local/bin/sidekick".into(),
    ];
    paths.push(
        plutil_extract(
            &home.join(format!("Library/LaunchAgents/{WATCH_ID}.plist")),
            "ProgramArguments.0",
        )
        .unwrap_or_default(),
    );
    paths
        .iter()
        .any(|p| !p.is_empty() && Path::new(p).exists() && ingit(Path::new(p)))
}

fn ublocked() -> String {
    if ingit(&self_path()) {
        return "git".into();
    }
    let app = uapp();
    if !Path::new(&app).join("Contents/Info.plist").is_file() {
        return "no-app".into();
    }
    let d = dirname(&app);
    if !bash_ok(&format!("[ -w {} ] && [ -O {} ]", sq(&d), sq(&app))) {
        return "not-writable".into();
    }
    String::new()
}

fn usay(log: &Path, msg: &str) {
    {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{msg}");
        let _ = out.flush();
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(f, "{} {msg}", iso(now_s()));
    }
}

fn pgrep_pids() -> Vec<String> {
    bash_out("pgrep -x Sidekick 2>/dev/null")
        .lines()
        .map(str::to_string)
        .collect()
}

fn sleep_bash(secs: &str) {
    let _ = bash(&format!("sleep {}", sq(secs)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn mv_cmd(a: &str, b: &str) -> bool {
    bash_ok(&format!("mv {} {}", sq(a), sq(b)))
}

fn ruby_swap(ruby: &str, a: &str, b: &str) -> bool {
    let script = r#"require "fiddle"; f = Fiddle::Function.new(Fiddle.dlopen(nil)["renamex_np"], [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP, Fiddle::TYPE_INT], Fiddle::TYPE_INT); exit(f.call(ARGV[0], ARGV[1], 2) == 0 ? 0 : 1)"#;
    Command::new(ruby)
        .args(["-e", script, a, b])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn native_swap(a: &str, b: &str) -> bool {
    let (Ok(a), Ok(b)) = (CString::new(a), CString::new(b)) else {
        return false;
    };
    // SAFETY: renamex_np only reads the two NUL-terminated path strings during the call and
    // RENAME_SWAP exchanges them atomically.
    unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) == 0 }
}

fn uswap_with(a: &str, b: &str, ruby_override: Option<&str>) -> bool {
    match ruby_override {
        Some(ruby) => ruby_swap(ruby, a, b),
        None => native_swap(a, b),
    }
}

fn uswap(a: &str, b: &str) -> bool {
    let ruby = env_nonempty("SIDEKICK_RUBY");
    uswap_with(a, b, ruby.as_deref())
}

fn queue_info(ctx: &Ctx, msg: &str) -> bool {
    let dir = ctx.st.join("watch/outbox");
    let _ = fs::create_dir_all(&dir);
    let name = format!("{:010}-{:05}-000.info", now_s(), std::process::id());
    let tmp = dir.join(format!("{name}.tmp"));
    let path = dir.join(name);
    fs::write(&tmp, msg.replace('\x1e', "\n")).is_ok() && fs::rename(&tmp, &path).is_ok()
}

#[derive(Default)]
struct Upd {
    chk: String,
    ok: String,
    err: String,
    latest: String,
    pub_at: String,
    url: String,
    notes: String,
    dig: String,
}

fn load_state(st: &Path) -> Upd {
    let v = fs::read_to_string(st.join("update.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);
    let f = |k: &str| v.get(k).and_then(raw_value).unwrap_or_default();
    Upd {
        chk: f("checkedAt"),
        ok: f("okAt"),
        err: f("error"),
        latest: f("latest"),
        pub_at: f("publishedAt"),
        url: f("url"),
        notes: f("notes"),
        dig: f("digest"),
    }
}

fn qget(url: &str, headers: &[String]) -> (i32, String, String) {
    let mut input = format!("url = {}\n", cq(url));
    for h in headers {
        input.push_str(&format!("header = {}\n", cq(h)));
    }
    input.push_str("write-out = \"\\n%{http_code}\"\n");
    let mut c = cap(Some(10), "curl");
    c.args(["-sS", "-m", "10", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(_) => return (127, String::new(), String::new()),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    match child.wait_with_output() {
        Ok(o) => {
            let rc = o
                .status
                .code()
                .unwrap_or_else(|| 128 + o.status.signal().unwrap_or(0));
            let raw = String::from_utf8_lossy(&o.stdout);
            let s = raw.trim_end_matches('\n');
            let (body, code) = match s.rfind('\n') {
                Some(i) => (s[..i].to_string(), s[i + 1..].to_string()),
                None => (s.to_string(), s.to_string()),
            };
            (rc, code, body)
        }
        Err(_) => (1, String::new(), String::new()),
    }
}

/// One check round. Returns false on network/API failure (UERR holds the cause); die 2 on a refused API address.
fn ucheck(ctx: &Ctx, u: &mut Upd, auto: bool) -> bool {
    let _ = fs::create_dir_all(ctx.st.join("update"));
    *u = load_state(&ctx.st);
    if auto {
        if ctx.conf.get("update.auto").as_deref() == Some("false") {
            return true;
        }
        let t = qnow();
        let at = fs::read_to_string(ctx.st.join("update/at")).unwrap_or_default();
        let mut parts = at.split_whitespace();
        let last: i64 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let stt = parts.next().unwrap_or("");
        let window = if stt == "fail" { 3600 } else { 86400 };
        if t - last < window {
            return u.err.is_empty();
        }
    }
    let api = uapi();
    if !uallowed(&api) {
        die(
            2,
            "SIDEKICK_UPDATE_API must be https on api.github.com, github.com or a githubusercontent.com host",
        );
    }
    let (qrc, qcode, qbody) = qget(
        &api,
        &[
            "Accept: application/vnd.github+json".into(),
            format!("User-Agent: sidekick/{VERSION}"),
        ],
    );
    u.chk = iso(now_s());
    u.err.clear();
    if matches!(qrc, 28 | 124 | 142) {
        u.err = "timeout".into();
    } else if qrc != 0 {
        u.err = "network".into();
    } else if qcode != "200" {
        u.err = format!("http {qcode}");
    } else {
        let body: Value = serde_json::from_str(&qbody).unwrap_or(Value::Null);
        let tag = if body.is_object() {
            jget_raw(&body, "tag_name")
        } else {
            String::new()
        };
        if !valid_tag(&tag) {
            u.err = "shape".into();
        } else {
            let draft = jget_raw(&body, "draft") == "true";
            let prerelease = jget_raw(&body, "prerelease") == "true";
            let api_set = env_nonempty("SIDEKICK_UPDATE_API").is_some();
            if !(draft || (prerelease && !api_set)) {
                u.latest = tag[1..].to_string();
                u.ok = u.chk.clone();
                u.url = format!("https://github.com/{UREPO}/releases/tag/{tag}");
                u.dig.clear();
                let pub_at = jget_raw(&body, "published_at");
                u.pub_at = if (10..=32).contains(&pub_at.chars().count())
                    && pub_at
                        .chars()
                        .all(|c| c.is_ascii_digit() || "T:.Z+-".contains(c))
                {
                    pub_at
                } else {
                    String::new()
                };
                u.notes = jget_raw(&body, "body")
                    .chars()
                    .filter(|&c| {
                        let x = c as u32;
                        !(x <= 8 || (11..=31).contains(&x) || x == 127)
                    })
                    .take(2000)
                    .collect();
                let assets = body.get("assets");
                let n = assets.and_then(Value::as_array).map_or(0, Vec::len);
                for i in 0..n {
                    let Some(a) = assets.and_then(|x| x.get(i)) else {
                        continue;
                    };
                    if jget_raw(a, "name") == format!("Sidekick-{}.zip", u.latest) {
                        let p = jget_raw(a, "digest");
                        if let Some(hex) = p.strip_prefix("sha256:")
                            && hex.len() == 64
                            && hex
                                .bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        {
                            u.dig = hex.to_string();
                        }
                    }
                }
            }
        }
    }
    let at = format!(
        "{} {}\n",
        qnow(),
        if u.err.is_empty() { "ok" } else { "fail" }
    );
    let _ = fs::write(ctx.st.join("update/at"), at);
    u.err.is_empty()
}

/// Writes state/update.json; returns (json text, installed current version, available).
fn uwrite(ctx: &Ctx, u: &mut Upd) -> (String, String, bool) {
    let app = uapp();
    let cur = uappver(&app).unwrap_or_else(|| COMPAT_VERSION.to_string());
    let dev = udevcli();
    let blocked = ublocked();
    let avail = uvalid(&u.latest) && unewer(&u.latest, &cur);
    let jsv = |s: &str| {
        if s.is_empty() {
            Value::Null
        } else {
            Value::String(s.to_string())
        }
    };
    let mut m = Map::new();
    m.insert("checkedAt".into(), jsv(&u.chk));
    m.insert("okAt".into(), jsv(&u.ok));
    m.insert("error".into(), jsv(&u.err));
    m.insert("current".into(), Value::String(cur.clone()));
    m.insert("cli".into(), Value::String(VERSION.into()));
    m.insert("latest".into(), jsv(&u.latest));
    m.insert("available".into(), Value::Bool(avail));
    m.insert("publishedAt".into(), jsv(&u.pub_at));
    m.insert("url".into(), jsv(&u.url));
    m.insert("notes".into(), jsv(&u.notes));
    m.insert("digest".into(), jsv(&u.dig));
    m.insert("blocked".into(), jsv(&blocked));
    m.insert("devCli".into(), Value::Bool(dev));
    let json = Value::Object(m).to_string();
    let _ = fs::create_dir_all(ctx.st.join("update"));
    let tmp = ctx.st.join("update.json.tmp");
    if fs::write(&tmp, format!("{json}\n")).is_ok() {
        let _ = fs::rename(&tmp, ctx.st.join("update.json"));
    }
    (json, cur, avail)
}

fn udl(base: &str, latest: &str, name: &str, out: &str) -> Result<(), String> {
    let mut u = format!("{base}/v{latest}/{name}");
    for k in 1..=2 {
        if !uallowed(&u) {
            return Err(format!("refused address {u} (only https to GitHub hosts)"));
        }
        let cfg = format!(
            "url = {}\noutput = {}\nwrite-out = \"%{{http_code}} %{{redirect_url}}\"\nproto = \"=https\"\nmax-filesize = 104857600\nuser-agent = \"sidekick/{VERSION}\"\n",
            cq(&u),
            cq(out)
        );
        let mut c = cap(Some(300), "curl");
        c.args(["-sS", "-m", "300", "-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = match c.spawn() {
            Ok(c) => c,
            Err(_) => return Err(format!("download of {name} failed or was cut off")),
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes());
        }
        let o = match child.wait_with_output() {
            Ok(o) if o.status.success() => o,
            _ => return Err(format!("download of {name} failed or was cut off")),
        };
        let raw = String::from_utf8_lossy(&o.stdout);
        let r = raw.trim_end_matches('\n');
        if r.starts_with("200 ") {
            return Ok(());
        }
        if ["301 ", "302 ", "307 ", "308 "]
            .iter()
            .any(|p| r.starts_with(p))
        {
            if k == 2 {
                return Err(format!("second redirect for {name}"));
            }
            u = r.split_once(' ').map(|x| x.1).unwrap_or("").to_string();
            continue;
        }
        let code = r.split(' ').next().unwrap_or("");
        return Err(format!("download of {name}: HTTP {code}"));
    }
    Err(format!("download of {name} failed or was cut off"))
}

fn ujobs(ctx: &Ctx) -> usize {
    let mut n = 0;
    for f in entries(&ctx.st.join("running")) {
        if !f.is_file() {
            continue;
        }
        let Some(v) = json_file(&f) else {
            continue;
        };
        let kind = v.get("kind").and_then(raw_value).unwrap_or_default();
        let pid = v
            .get("pid")
            .and_then(raw_value)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        if kind == "run" && crate::alive(pid) {
            n += 1;
        }
    }
    ctx.qsweep();
    for f in entries(&ctx.st.join("queue")) {
        if f.is_file()
            && fs::read_to_string(&f)
                .map(|s| s.contains("\"kind\":\"run\""))
                .unwrap_or(false)
        {
            n += 1;
        }
    }
    n
}

fn health_app(st: &Path, name: &str) -> String {
    json_file(&st.join("health").join(format!("{name}.json")))
        .as_ref()
        .and_then(|v| v.get("app"))
        .and_then(raw_value)
        .unwrap_or_default()
}

fn update_sync(ctx: &Ctx, args: &[String]) -> i32 {
    let mut json = false;
    for a in args {
        if a == "--json" {
            json = true;
        } else {
            usage();
        }
    }
    let app = uapp();
    let hv = match uappver(&app) {
        Some(v) => v,
        None => die(1, &format!("no Sidekick app at {app} on this Mac")),
    };
    let updir = ctx.st.join("update");
    let _ = fs::create_dir_all(&updir);
    let pidfile = updir.join("sync.pid");
    let me = std::process::id().to_string();
    let mut locked = false;
    if std::os::unix::fs::symlink(&me, &pidfile).is_ok() {
        locked = true;
    } else {
        let alive = fs::read_link(&pidfile)
            .ok()
            .and_then(|p| p.to_str().and_then(|s| s.parse::<i64>().ok()))
            .is_some_and(crate::alive);
        if alive {
            die(1, "update sync is already running");
        }
        let _ = fs::remove_file(&pidfile);
        if std::os::unix::fs::symlink(&me, &pidfile).is_ok() {
            locked = true;
        }
    }
    struct Guard<'a> {
        p: &'a Path,
        on: bool,
    }
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            if self.on {
                let _ = fs::remove_file(self.p);
            }
        }
    }
    let _guard = Guard {
        p: &pidfile,
        on: locked,
    };
    let prev: Value = fs::read_to_string(updir.join("sync.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let mut out: Vec<String> = vec![];
    let (mut hold, mut moved) = (false, false);
    let (mut names, mut behind, mut newer) = (String::new(), String::new(), String::new());
    let mut rc = 0;
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sidekick"));
    for i in 0..ctx.conf.workers.len() {
        let n = ctx.name(i).to_string();
        let mut wv = health_app(&ctx.st, &n);
        let mut st: &str;
        let mut reason: Option<&str> = None;
        if !uvalid(&wv) {
            st = "unknown";
        } else if !unewer(&hv, &wv) {
            st = "same";
            if unewer(&wv, &hv) {
                st = "newer";
                if !newer.is_empty() {
                    newer.push_str(", ");
                }
                newer.push_str(&format!("{n} {wv}"));
            }
        } else if let Err(e) = ctx.wstate(i) {
            st = "pending";
            reason = Some(if e.starts_with("off locked") {
                "locked"
            } else {
                "off"
            });
        } else if ctx.used(&n) != 0 || ctx.qwaiting(&n) != 0 {
            st = "pending";
            reason = Some("busy");
        } else {
            let code = Command::new(&exe)
                .arg("app")
                .arg("push")
                .arg(&n)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .ok()
                .and_then(|s| s.code())
                .unwrap_or(1);
            match code {
                0 => {
                    st = "pushed";
                    wv = hv.clone();
                }
                4 => {
                    st = "pending";
                    reason = Some("busy");
                }
                _ => {
                    st = "failed";
                    rc = 1;
                }
            }
        }
        let (reason_json, since_json) = if let Some(r) = reason {
            let since = prev
                .get("workers")
                .and_then(Value::as_array)
                .and_then(|ws| {
                    ws.iter().find(|w| {
                        w.get("name").and_then(Value::as_str) == Some(n.as_str())
                            && w.get("state").and_then(Value::as_str) == Some("pending")
                    })
                })
                .map(|w| w.get("since").cloned().unwrap_or(Value::Null));
            let s = match since {
                Some(v) => v.to_string(),
                None => js(&iso(now_s())),
            };
            (format!("\"{r}\""), s)
        } else {
            ("null".into(), "null".into())
        };
        out.push(format!(
            "{{\"name\":{},\"app\":{},\"state\":\"{st}\",\"reason\":{reason_json},\"since\":{since_json}}}",
            js(&n),
            crate::jsn(&wv)
        ));
        if (st == "pending" && reason == Some("busy")) || st == "failed" || st == "unknown" {
            hold = true;
        } else if st == "pending" {
            if !behind.is_empty() {
                behind.push_str(", ");
            }
            behind.push_str(&n);
        } else {
            names.push_str(", ");
            names.push_str(&n);
        }
        if matches!(st, "pushed" | "pending" | "failed") {
            moved = true;
        }
        if !json {
            let mut line = format!("{n}: {st}");
            if let Some(r) = reason {
                line.push('"');
                line.push_str(r);
                line.push('"');
            }
            if !wv.is_empty() {
                line.push_str(&format!(" (app {wv})"));
            }
            println!("{}", line.replace('"', ""));
        }
    }
    let body = format!(
        "{{\"ts\":{},\"target\":{},\"workers\":[{}]}}\n",
        js(&iso(now_s())),
        js(&hv),
        out.join(",")
    );
    let tmp = updir.join("sync.json.tmp");
    if fs::write(&tmp, body).is_ok() {
        let _ = fs::rename(&tmp, updir.join("sync.json"));
    }
    let toldp = updir.join("told");
    if !toldp.exists() {
        let t = if moved {
            String::new()
        } else {
            format!("{hv}\n")
        };
        let _ = fs::write(&toldp, t);
    }
    let told = fs::read_to_string(&toldp)
        .unwrap_or_default()
        .trim_end_matches('\n')
        .to_string();
    if !hold && told != hv {
        let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
        let (l1, l3, l4) = if lang == "id" {
            (
                format!("Sidekick {hv} terpasang di semua mesin"),
                "Tertinggal (mati atau terkunci): ",
                "Lebih baru dari host: ",
            )
        } else {
            (
                format!("Sidekick {hv} installed on every machine"),
                "Behind (off or locked): ",
                "Newer than the host: ",
            )
        };
        let mut lines = vec![l1, format!("Host{names}")];
        if !behind.is_empty() {
            lines.push(format!("{l3}{behind}"));
        }
        if !newer.is_empty() {
            lines.push(format!("{l4}{newer}"));
        }
        if queue_info(ctx, &lines.join("\x1e")) {
            let _ = fs::write(&toldp, format!("{hv}\n"));
        }
    }
    if json && let Ok(s) = fs::read_to_string(updir.join("sync.json")) {
        let _ = std::io::stdout().write_all(s.as_bytes());
    }
    rc
}

fn update_check(ctx: &Ctx, args: &[String]) -> i32 {
    let (mut json, mut auto) = (false, false);
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "--auto" => auto = true,
            _ => usage(),
        }
    }
    let mut u = Upd::default();
    let ok = ucheck(ctx, &mut u, auto);
    let rc = if ok { 0 } else { 1 };
    let (js_text, cur, avail) = uwrite(ctx, &mut u);
    if json {
        println!("{js_text}");
    } else if rc == 0 && avail {
        println!(
            "Sidekick {} is available (installed {cur}): sidekick update",
            u.latest
        );
    } else if rc == 0 {
        let latest = if u.latest.is_empty() { "?" } else { &u.latest };
        println!("Sidekick {cur} is up to date (latest {latest})");
    }
    if rc != 0 {
        eprintln!("sidekick: update check failed: {}", u.err);
        return 1;
    }
    if avail { 10 } else { 0 }
}

struct Install<'a> {
    ctx: &'a Ctx,
    u: &'a mut Upd,
    v: String,
    d: PathBuf,
    app: String,
    app_new: String,
    force: bool,
    log: PathBuf,
}

struct Cleanup {
    d: PathBuf,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        remove_any(&self.d);
    }
}

fn err1(msg: String) -> (i32, Option<String>) {
    (1, Some(msg))
}

impl Install<'_> {
    fn run(&mut self) -> Result<(), (i32, Option<String>)> {
        let v = self.v.clone();
        let z = self.d.join(format!("Sidekick-{v}.zip"));
        let sums = self.d.join("SHA256SUMS");
        usay(&self.log, &format!("downloading Sidekick {v}"));
        if crate::intr() > 0 {
            return Err((130, None));
        }
        let base = udl_base();
        let mut r = udl(
            &base,
            &v,
            &format!("Sidekick-{v}.zip"),
            &z.display().to_string(),
        );
        if r.is_ok() {
            r = udl(&base, &v, "SHA256SUMS", &sums.display().to_string());
        }
        if let Err(m) = r {
            return Err(err1(format!("{m}; nothing was changed")));
        }
        if crate::intr() > 0 {
            return Err((130, None));
        }
        let sums_text = fs::read_to_string(&sums).unwrap_or_default();
        let suffix = format!("  Sidekick-{v}.zip");
        let a = sums_text.lines().find_map(|l| {
            if l.len() == 64 + suffix.len()
                && l.as_bytes()[..64]
                    .iter()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
                && l[64..] == suffix
            {
                Some(l[..64].to_string())
            } else {
                None
            }
        });
        let Some(a) = a else {
            return Err(err1(format!(
                "SHA256SUMS has no line for Sidekick-{v}.zip; nothing was changed"
            )));
        };
        let b = bash_out(&format!(
            "shasum -a 256 {} | cut -c1-64",
            sq(&z.display().to_string())
        ))
        .trim_end_matches('\n')
        .to_string();
        if !(a == b && (self.u.dig.is_empty() || self.u.dig == b)) {
            return Err(err1(format!(
                "sha256 of Sidekick-{v}.zip does not match; nothing was changed"
            )));
        }
        usay(&self.log, "sha256 matches");
        let zs = z.display().to_string();
        let list = Command::new("zipinfo")
            .args(["-1", &zs])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if list.lines().any(|l| !l.starts_with("Sidekick.app/")) {
            return Err(err1(
                "the zip holds something besides Sidekick.app; nothing was changed".into(),
            ));
        }
        if list.lines().any(|l| l.split('/').any(|p| p == "..")) {
            return Err(err1("the zip has a .. path; nothing was changed".into()));
        }
        let full = Command::new("zipinfo")
            .arg(&zs)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if full.lines().any(|l| l.starts_with('l')) {
            return Err(err1("the zip has a symlink; nothing was changed".into()));
        }
        let xdir = self.d.join("x");
        if !Command::new("ditto")
            .args(["-x", "-k", &zs])
            .arg(&xdir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Err(err1("cannot unpack the zip; nothing was changed".into()));
        }
        let bdl = xdir.join("Sidekick.app");
        let info = bdl.join("Contents/Info.plist");
        let mut why = String::new();
        if !bash_ok(&format!(
            "codesign --verify --deep --strict {} >/dev/null 2>&1",
            sq(&bdl.display().to_string())
        )) {
            why = "signature check failed".into();
        }
        if why.is_empty()
            && plutil_extract(&info, "CFBundleIdentifier").as_deref() != Some("io.github.sidekick")
        {
            why = "not a Sidekick bundle".into();
        }
        if why.is_empty()
            && (uappver(&bdl.display().to_string()).as_deref() != Some(v.as_str())
                || !bundle_cli_matches(&bdl, &v))
        {
            why = format!("version in the bundle is not {v}");
        }
        if why.is_empty() {
            let m = plutil_extract(&info, "LSMinimumSystemVersion").unwrap_or_default();
            let mac = bash_out("sw_vers -productVersion 2>/dev/null")
                .trim_end_matches('\n')
                .to_string();
            if unewer(&v3(&m), &v3(&mac)) {
                why = format!("needs macOS {m}");
            }
        }
        if !why.is_empty() {
            return Err(err1(format!(
                "downloaded bundle refused: {why}; nothing was changed"
            )));
        }
        usay(&self.log, "bundle checked");
        if crate::intr() > 0 {
            return Err((130, None));
        }
        if self.ctx.conf.role == "host" && !self.force {
            let mut last = String::new();
            loop {
                if crate::intr() > 0 {
                    return Err((130, None));
                }
                let n = ujobs(self.ctx);
                if n == 0 {
                    break;
                }
                let s = n.to_string();
                if s != last {
                    usay(
                        &self.log,
                        &format!(
                            "waiting for {n} running or queued job(s) to finish (sidekick update --force skips this)"
                        ),
                    );
                    last = s;
                }
                let poll = env_nonempty("SIDEKICK_UPDATE_POLL").unwrap_or_else(|| "5".into());
                sleep_bash(&poll);
            }
        }
        if crate::intr() > 0 {
            return Err((130, None));
        }
        if !Command::new("ditto")
            .arg(&bdl)
            .arg(&self.app_new)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            remove_any(Path::new(&self.app_new));
            return Err(err1(format!(
                "cannot copy the new bundle next to {}; nothing was changed",
                self.app
            )));
        }
        let _ = Command::new("xattr")
            .args(["-dr", "com.apple.quarantine", &self.app_new])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let o = pgrep_pids().into_iter().next().unwrap_or_default();
        // SAFETY: SIG_IGN is a valid disposition; no memory is touched.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
        }
        let app_old = format!("{}.old", self.app);
        let mut path = "swap";
        if uswap(&self.app_new, &self.app) {
            remove_any(Path::new(&app_old));
            let _ = mv_cmd(&self.app_new, &app_old);
        } else {
            path = "two moves";
            remove_any(Path::new(&app_old));
            if !mv_cmd(&self.app, &app_old) {
                remove_any(Path::new(&self.app_new));
                return Err(err1(
                    "cannot move the old app aside; nothing was changed".into(),
                ));
            }
            if !mv_cmd(&self.app_new, &self.app) {
                remove_any(Path::new(&self.app));
                let _ = mv_cmd(&app_old, &self.app);
                remove_any(Path::new(&self.app_new));
                return Err(err1(
                    "cannot move the new app in; the old app is back".into(),
                ));
            }
        }
        usay(
            &self.log,
            &format!(
                "installed Sidekick {v} ({path}); old app kept as {}.old",
                basename(&self.app)
            ),
        );
        if !o.is_empty() {
            if self.ctx.conf.role == "worker" {
                let sk = home_dir().join(".sidekick");
                let _ = fs::create_dir_all(&sk);
                let _ = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(sk.join("push"));
            }
            let _ = bash("osascript -e 'quit app \"Sidekick\"' >/dev/null 2>&1")
                .stdin(Stdio::null())
                .status();
            for _ in 0..15 {
                if !pgrep_pids().iter().any(|l| l == &o) {
                    break;
                }
                sleep_bash("1");
                if crate::intr() > 0 {
                    return Err((130, None));
                }
            }
            let _ = bash(&format!("open {}", sq(&self.app)))
                .stdin(Stdio::null())
                .status();
            for _ in 0..10 {
                if pgrep_pids().iter().any(|l| l != &o) {
                    break;
                }
                sleep_bash("1");
                if crate::intr() > 0 {
                    return Err((130, None));
                }
            }
            if !pgrep_pids().iter().any(|l| l != &o) {
                let _ = fs::remove_file(home_dir().join(".sidekick/push"));
                if !uswap(&self.app, &app_old)
                    && mv_cmd(&self.app, &self.app_new)
                    && mv_cmd(&app_old, &self.app)
                {
                    let _ = mv_cmd(&self.app_new, &app_old);
                }
                let _ = bash(&format!("open {}", sq(&self.app)))
                    .stdin(Stdio::null())
                    .status();
                usay(
                    &self.log,
                    "the new app did not start within 10 s; the old app is back in place",
                );
                return Err((1, None));
            }
            let _ = fs::remove_file(home_dir().join(".sidekick/push"));
            usay(&self.log, "app opened again");
        }
        let la = home_dir().join(format!("Library/LaunchAgents/{WATCH_ID}.plist"));
        let a = plutil_extract(&la, "ProgramArguments.0").unwrap_or_default();
        if a.starts_with(&format!("{}/", self.app)) {
            // SAFETY: getuid takes no arguments and touches no memory.
            let uid = unsafe { libc::getuid() };
            if bash_ok(&format!(
                "launchctl kickstart -k gui/{uid}/{WATCH_ID} >/dev/null 2>&1"
            )) {
                usay(&self.log, "watch restarted");
            }
        }
        Ok(())
    }
}

fn update_install(ctx: &Ctx, args: &[String]) -> i32 {
    let mut force = false;
    for a in args {
        match a.as_str() {
            "--force" => force = true,
            _ => usage(),
        }
    }
    let app = uapp();
    let log = home_dir().join("Library/Logs/Sidekick/update.log");
    let _ = fs::create_dir_all(log.parent().unwrap_or(Path::new(".")));
    match ublocked().as_str() {
        "git" => die(
            4,
            &format!(
                "this CLI runs from a git checkout ({}); update it with: git pull",
                dirname(&self_path().display().to_string())
            ),
        ),
        "no-app" => die(
            4,
            &format!(
                "no Sidekick app at {app}; download it yourself: {}",
                umanual()
            ),
        ),
        "not-writable" => die(
            4,
            &format!(
                "Sidekick cannot replace {app} on this Mac (no write access); download it yourself: {}",
                umanual()
            ),
        ),
        _ => {}
    }
    let mut u = Upd::default();
    if !ucheck(ctx, &mut u, false) {
        uwrite(ctx, &mut u);
        die(1, &format!("update check failed: {}", u.err));
    }
    let (_, cur, avail) = uwrite(ctx, &mut u);
    if !avail {
        println!("Sidekick {cur} is up to date");
        return 0;
    }
    let v = u.latest.clone();
    let d = ctx.st.join("update").join(&v);
    let app_new = format!("{app}.new");
    remove_any(&d);
    remove_any(Path::new(&app_new));
    if fs::create_dir_all(&d).is_err()
        || fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).is_err()
    {
        die(1, &format!("cannot create {}", d.display()));
    }
    let _ = crate::intr();
    let res = {
        let _cleanup = Cleanup { d: d.clone() };
        let mut inst = Install {
            ctx,
            u: &mut u,
            v: v.clone(),
            d: d.clone(),
            app: app.clone(),
            app_new,
            force,
            log,
        };
        inst.run()
    };
    if let Err((code, msg)) = res {
        if let Some(m) = msg {
            die(code, &m);
        }
        return code;
    }
    uwrite(ctx, &mut u);
    if ctx.conf.role == "host" && ctx.conf.get("update.syncWorkers").as_deref() != Some("false") {
        let _ = update_sync(ctx, &[]);
    }
    0
}

fn update_back() -> i32 {
    let app = uapp();
    let old = format!("{app}.old");
    if !Path::new(&app).is_dir() {
        die(1, &format!("no app at {app}"));
    }
    if !Path::new(&old).is_dir() {
        die(4, &format!("no older app at {old}; nothing to go back to"));
    }
    let bo = match plutil_extract(
        &Path::new(&old).join("Contents/Info.plist"),
        "CFBundleShortVersionString",
    ) {
        Some(v) => v,
        None => die(
            1,
            &format!("{old} has no readable version; nothing was changed"),
        ),
    };
    let v = uappver(&app).unwrap_or_default();
    let log = home_dir().join("Library/Logs/Sidekick/update.log");
    let _ = fs::create_dir_all(log.parent().unwrap_or(Path::new(".")));
    let o = pgrep_pids().into_iter().next().unwrap_or_default();
    usay(&log, &format!("going back: Sidekick {v} to {bo}"));
    let new = format!("{app}.new");
    remove_any(Path::new(&new));
    if !mv_cmd(&app, &new) {
        die(1, "cannot move the current app aside; nothing was changed");
    }
    if !mv_cmd(&old, &app) {
        let _ = mv_cmd(&new, &app);
        die(1, "cannot move the older app in; the current app is back");
    }
    remove_any(Path::new(&new));
    usay(
        &log,
        &format!("now Sidekick {bo}; the newer app was removed"),
    );
    if !o.is_empty() {
        let _ = bash("osascript -e 'quit app \"Sidekick\"' >/dev/null 2>&1")
            .stdin(Stdio::null())
            .status();
        for _ in 0..15 {
            if !pgrep_pids().iter().any(|l| l == &o) {
                break;
            }
            sleep_bash("1");
        }
        if !bash(&format!("open {} >/dev/null 2>&1", sq(&app)))
            .stdin(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            usay(
                &log,
                "the app is back; macOS would not open it, start Sidekick yourself",
            );
        }
    }
    0
}

pub fn update(ctx: &Ctx, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("--check") => update_check(ctx, &args[1..]),
        Some("sync") => update_sync(ctx, &args[1..]),
        Some("back") | Some("--back") => update_back(),
        Some("--force") | None => update_install(ctx, args),
        _ => usage(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_allow_list() {
        assert!(uvalid("1.2.3"));
        assert!(!uvalid("1.2"));
        assert!(!uvalid("1.2.3.4"));
        assert!(unewer("1.3.10", "1.3.9"));
        assert!(!unewer("1.3.9", "1.3.10"));
        assert!(!unewer("1.2.3", "1.2.3"));
        assert!(unewer("1.0.0", "bogus"));
        assert_eq!(v3("14.0"), "14.0.0");
        assert_eq!(v3(""), "0.0.0");
        assert!(valid_tag("v1.3.3"));
        assert!(!valid_tag("1.3.3"));
        assert!(uallowed(
            "https://api.github.com/repos/air-buddy410/sidekick-rust/releases/latest"
        ));
        assert!(uallowed("https://objects.githubusercontent.com/o/x"));
        assert!(!uallowed("http://github.com/x"));
        assert!(!uallowed("https://evil.example/x"));
        assert!(!uallowed("https://user@github.com/x"));
    }

    #[test]
    fn bundle_cli_version_bash_script_or_rust_binary() {
        use std::os::unix::fs::PermissionsExt;
        let dir = uswap_tmp("cli");
        let res = dir.join("Contents/Resources");
        fs::create_dir_all(&res).unwrap();
        let cli = res.join("sidekick");
        // bash 1.4.5 CLI: a script with VERSION=1.4.5
        fs::write(&cli, "#!/bin/bash\nVERSION=1.4.6\n").unwrap();
        assert!(bundle_cli_matches(&dir, "1.4.6"));
        assert!(!bundle_cli_matches(&dir, "1.4.7"));
        // this Rust CLI: a binary that answers `version`
        fs::write(&cli, "#!/bin/sh\necho sidekick 1.4.6\n").unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(bundle_cli_matches(&dir, "1.4.6"));
        assert!(!bundle_cli_matches(&dir, "1.4.5"));
        // a script that answers something else fails
        fs::write(&cli, "#!/bin/sh\necho bogus\n").unwrap();
        assert!(!bundle_cli_matches(&dir, "1.4.6"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plutil_raw_fields() {
        let v: Value =
            serde_json::from_str(r#"{"a":"x","b":true,"c":null,"d":["x","y"]}"#).unwrap();
        assert_eq!(raw_value(v.get("a").unwrap()).as_deref(), Some("x"));
        assert_eq!(raw_value(v.get("b").unwrap()).as_deref(), Some("true"));
        assert_eq!(raw_value(v.get("c").unwrap()), None);
        assert_eq!(raw_value(v.get("d").unwrap()).as_deref(), Some("2"));
    }

    fn uswap_tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sk-uswap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn uswap_native_swaps_two_files() {
        let dir = uswap_tmp("ok");
        let (a, b) = (dir.join("a"), dir.join("b"));
        fs::write(&a, "A").unwrap();
        fs::write(&b, "B").unwrap();
        assert!(uswap_with(a.to_str().unwrap(), b.to_str().unwrap(), None));
        assert_eq!(fs::read_to_string(&a).unwrap(), "B");
        assert_eq!(fs::read_to_string(&b).unwrap(), "A");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uswap_native_missing_target_fails() {
        let dir = uswap_tmp("notarget");
        let (a, b) = (dir.join("a"), dir.join("missing"));
        fs::write(&a, "A").unwrap();
        assert!(!uswap_with(a.to_str().unwrap(), b.to_str().unwrap(), None));
        assert_eq!(fs::read_to_string(&a).unwrap(), "A");
        assert!(!b.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uswap_native_missing_source_fails() {
        let dir = uswap_tmp("nosource");
        let (a, b) = (dir.join("missing"), dir.join("b"));
        fs::write(&b, "B").unwrap();
        assert!(!uswap_with(a.to_str().unwrap(), b.to_str().unwrap(), None));
        assert_eq!(fs::read_to_string(&b).unwrap(), "B");
        assert!(!a.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uswap_ruby_override_false_prevents_native_swap() {
        let dir = uswap_tmp("rubyfalse");
        let (a, b) = (dir.join("a"), dir.join("b"));
        fs::write(&a, "A").unwrap();
        fs::write(&b, "B").unwrap();
        assert!(!uswap_with(
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            Some("/usr/bin/false")
        ));
        assert_eq!(fs::read_to_string(&a).unwrap(), "A");
        assert_eq!(fs::read_to_string(&b).unwrap(), "B");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uswap_ruby_override_runs_instead_of_native() {
        let dir = uswap_tmp("rubyscript");
        let (a, b) = (dir.join("a"), dir.join("b"));
        fs::write(&a, "A").unwrap();
        fs::write(&b, "B").unwrap();
        let ruby = dir.join("fake-ruby");
        fs::write(
            &ruby,
            "#!/bin/sh\na=$3; b=$4; t=\"$a.tmp\"\n/bin/mv \"$a\" \"$t\" && /bin/mv \"$b\" \"$a\" && /bin/mv \"$t\" \"$b\"\n",
        )
        .unwrap();
        fs::set_permissions(&ruby, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(uswap_with(
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            Some(ruby.to_str().unwrap())
        ));
        assert_eq!(fs::read_to_string(&a).unwrap(), "B");
        assert_eq!(fs::read_to_string(&b).unwrap(), "A");
        let _ = fs::remove_dir_all(&dir);
    }
}
