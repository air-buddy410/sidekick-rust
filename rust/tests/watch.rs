//! Hermetic `watch` checks: temp HOME/SIDEKICK_HOME and fake-bin (launchctl, curl, security, rsync, ssh,
//! dscl, mo, orca, hermes, osascript, pgrep, open). No real LaunchAgent, Keychain or network is touched.
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-watch-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        for d in [
            "home/state/health",
            "data/proj",
            "userhome",
            "remote",
            "tg",
            "extra",
        ] {
            fs::create_dir_all(t.join(d)).unwrap();
        }
        let t = fs::canonicalize(&t).unwrap();
        fs::write(
            t.join("home/state/health/at"),
            format!("{}\n", now() + 3600),
        )
        .unwrap();
        for (name, body) in [
            (
                "osascript",
                "#!/bin/bash\necho \"osascript $*\" >> \"$FAKE_TG/extra\"\nexit 0\n",
            ),
            ("pgrep", "#!/bin/bash\nexit 1\n"),
            (
                "open",
                "#!/bin/bash\necho \"open $*\" >> \"$FAKE_TG/extra\"\nexit 0\n",
            ),
        ] {
            let p = t.join("extra").join(name);
            fs::write(&p, body).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Home(t)
    }

    fn sk(&self, args: &[&str]) -> Command {
        let path = format!(
            "{}:{}:{}",
            self.0.join("extra").display(),
            FAKE_BIN,
            std::env::var("PATH").unwrap_or_default()
        );
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("HOME", self.0.join("userhome"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env("FAKE_TG", self.0.join("tg"))
            .env("PATH", path)
            .env_remove("SIDEKICK_CONFIG")
            .env_remove("SIDEKICK_CLOCK")
            .env_remove("SIDEKICK_HEAVY_NOW")
            .env_remove("SIDEKICK_BOARD_MAXBYTES")
            .env_remove("SIDEKICK_UPDATE_API")
            .env_remove("SIDEKICK_TELEGRAM_API")
            .stdin(Stdio::null());
        c
    }

    fn host_config(&self) {
        let data = self.0.join("data");
        fs::write(
            self.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"host","dataRoot":"{}","pollSeconds":30,"queue":{{"waitMinutes":0}},"quota":{{"auto":false}},"update":{{"auto":false,"syncWorkers":false}},"workers":[{{"name":"w1","kind":"MacBook Air","lan":"w1","maxJobs":1}}]}}"#,
                data.display()
            ),
        )
        .unwrap();
    }

    fn worker_config(&self) {
        let data = self.0.join("data");
        fs::write(
            self.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"worker","dataRoot":"{}"}}"#,
                data.display()
            ),
        )
        .unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn http_status(port: u16, path: &str) -> Option<u16> {
    let mut s = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(300),
    )
    .ok()?;
    s.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).ok()?;
    let head = std::str::from_utf8(&buf[..n]).ok()?;
    head.lines().next()?.split_whitespace().nth(1)?.parse().ok()
}

fn http_status_fragmented(port: u16, gap_ms: u64) -> Option<u16> {
    let mut s = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(300),
    )
    .ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(b"GET / HT").ok()?;
    std::thread::sleep(Duration::from_millis(gap_ms));
    s.write_all(b"TP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let head = std::str::from_utf8(&buf).ok()?;
    head.lines().next()?.split_whitespace().nth(1)?.parse().ok()
}

fn wait_for(secs: f64, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    loop {
        if f() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn pid_after(log: &str, needle: &str) -> Option<i32> {
    let start = log.find(needle)? + needle.len();
    let digits: String = log[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn process_args(pid: i32) -> String {
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "args="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn process_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists; no memory is touched.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn watch_once_install_and_lock_are_hermetic() {
    let h = Home::new("host");
    h.host_config();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(
        out.status.success(),
        "watch --once failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let board: serde_json::Value = serde_json::from_str(&h.read("home/state/board.json")).unwrap();
    assert_eq!(board["machines"].as_array().unwrap().len(), 2);
    let wb: serde_json::Value =
        serde_json::from_str(&h.read("home/state/board-worker.json")).unwrap();
    assert_eq!(wb["readOnly"], true);
    assert!(!h.0.join("home/state/watch/pid").exists());
    assert!(!h.0.join("userhome/Library/LaunchAgents").exists());

    let out = h.sk(&["watch", "install"]).output().unwrap();
    assert!(
        out.status.success(),
        "watch install failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("watch installed:"));
    let plist =
        h.0.join("userhome/Library/LaunchAgents/io.github.sidekick.watch.plist");
    assert!(plist.is_file());
    let lint = Command::new("/usr/bin/plutil")
        .arg("-lint")
        .arg(&plist)
        .output()
        .unwrap();
    assert!(lint.status.success(), "plutil -lint: {:?}", lint);
    let launch = h.read("tg/launchctl");
    assert!(launch.contains("bootstrap"), "{launch}");
    let out = h.sk(&["watch", "uninstall"]).output().unwrap();
    assert!(out.status.success());
    assert!(!plist.exists());
    assert!(h.read("tg/launchctl").contains("bootout"));

    let pid = h.0.join("home/state/watch/pid");
    let _ = fs::remove_file(&pid);
    std::os::unix::fs::symlink(std::process::id().to_string(), &pid).unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("watch is already running (pid "),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_file(&pid);
}

#[test]
fn watch_keeps_serving_on_the_startup_port_when_config_port_is_removed() {
    let h = Home::new("webport");
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let data = h.0.join("data");
    let cfg = |web: &str| {
        format!(
            r#"{{"version":1,"role":"host","dataRoot":"{}","pollSeconds":1,"queue":{{"waitMinutes":0}},"quota":{{"auto":false}},"update":{{"auto":false,"syncWorkers":false}},"workers":[{{"name":"w1","kind":"MacBook Air","lan":"w1","maxJobs":1}}],{web}}}"#,
            data.display()
        )
    };
    let watch_dir = h.0.join("home/state/watch");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::write(watch_dir.join("parity-at"), format!("{}\n", now())).unwrap();
    fs::write(h.0.join("remote/w1.down"), "").unwrap();
    let conf = h.0.join("home/config.json");
    fs::write(
        &conf,
        cfg(&format!(r#""web":{{"port":{port},"login":false}}"#)),
    )
    .unwrap();
    let log_path = h.0.join("watch.out");
    let mut child = h
        .sk(&["watch"])
        .stdout(Stdio::from(fs::File::create(&log_path).unwrap()))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let log = || fs::read_to_string(&log_path).unwrap_or_default();
    let static_up = wait_for(10.0, || http_status(port, "/") == Some(200));

    // login mode: built-in Rust server (hidden web-serve), not /usr/bin/ruby server.rb
    fs::write(&conf, cfg(r#""web":{"login":true}"#)).unwrap();
    let login_needle = format!("web page with login on 127.0.0.1:{port} (pid ");
    let login_mode = wait_for(6.0, || {
        http_status(port, "/session") == Some(200)
            && http_status(port, "/board.json") == Some(401)
            && !h.0.join("home/state/web/board.json").exists()
            && log().contains(&login_needle)
    });
    let login_pid = pid_after(&log(), &login_needle);
    let login_args = login_pid.map(process_args).unwrap_or_default();

    // back to static on the same startup port (web.port is still absent from the config)
    fs::write(&conf, cfg(r#""web":{"login":false}"#)).unwrap();
    let back_static = wait_for(6.0, || {
        http_status(port, "/") == Some(200)
            && http_status(port, "/session") == Some(404)
            && log().contains(&format!("web page on 127.0.0.1:{port} (pid "))
    });
    let login_gone = login_pid
        .map(|pid| wait_for(3.0, || !process_alive(pid)))
        .unwrap_or(false);

    // SAFETY: SIGTERM to the watch child we spawned; no memory is touched.
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    let status = child.wait().unwrap();
    let down = wait_for(2.0, || http_status(port, "/").is_none());
    assert!(static_up, "static page never answered 200 on port {port}");
    assert!(
        login_mode,
        "login mode did not take over within 6 s after web.port was removed: {}",
        log()
    );
    assert!(
        login_pid.is_some(),
        "watch log has no login server pid: {}",
        log()
    );
    assert!(
        login_args.contains("web-serve") && !login_args.contains("ruby"),
        "login server is not the built-in web-serve: {login_args:?}"
    );
    assert!(
        back_static,
        "static page did not come back after web.login=false: {}",
        log()
    );
    assert!(
        login_gone,
        "login server still running after switching back to static"
    );
    assert!(
        status.success(),
        "watch did not exit cleanly on SIGTERM: {status:?}"
    );
    assert!(
        !h.0.join("home/state/watch/pid").exists(),
        "pid lock left behind"
    );
    assert!(down, "web server still listening after watch stopped");
}

#[test]
fn watch_static_server_runs_in_process_stops_and_restarts_on_a_new_port() {
    let h = Home::new("static");
    let data = h.0.join("data");
    let free_port = || {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    };
    let config = |port: u16| {
        format!(
            r#"{{"version":1,"role":"host","dataRoot":"{}","pollSeconds":1,"queue":{{"waitMinutes":0}},"quota":{{"auto":false}},"update":{{"auto":false,"syncWorkers":false}},"workers":[{{"name":"w1","kind":"MacBook Air","lan":"w1","maxJobs":1}}],"web":{{"port":{port},"login":false}}}}"#,
            data.display()
        )
    };
    let watch_dir = h.0.join("home/state/watch");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::write(watch_dir.join("parity-at"), format!("{}\n", now())).unwrap();
    fs::write(h.0.join("remote/w1.down"), "").unwrap();
    let conf = h.0.join("home/config.json");
    let log_path = h.0.join("watch.out");
    let launch = |port: u16| {
        fs::write(&conf, config(port)).unwrap();
        h.sk(&["watch"])
            .stdout(Stdio::from(fs::File::create(&log_path).unwrap()))
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let stop = |mut c: std::process::Child| {
        // SAFETY: SIGTERM to our own watch child; no memory is touched.
        unsafe { libc::kill(c.id() as libc::pid_t, libc::SIGTERM) };
        c.wait().unwrap()
    };

    let port1 = free_port();
    let child = launch(port1);
    let watch_pid = child.id() as i32;
    let up1 = wait_for(10.0, || http_status(port1, "/") == Some(200));
    let reject_slash = wait_for(10.0, || {
        http_status(port1, "/sub%2findex.html") == Some(400)
            && http_status(port1, "//index.html") == Some(400)
    });
    let accept_frag = http_status_fragmented(port1, 100) == Some(200);
    let log1 = fs::read_to_string(&log_path).unwrap_or_default();
    let logged_pid1 = pid_after(&log1, &format!("web page on 127.0.0.1:{port1} (pid "));
    let status1 = stop(child);
    let down1 = wait_for(2.0, || http_status(port1, "/").is_none());
    let released1 = TcpListener::bind(("127.0.0.1", port1)).is_ok();

    let port2 = free_port();
    let child2 = launch(port2);
    let watch_pid2 = child2.id() as i32;
    let up2 = wait_for(10.0, || http_status(port2, "/") == Some(200));
    let log2 = fs::read_to_string(&log_path).unwrap_or_default();
    let logged_pid2 = pid_after(&log2, &format!("web page on 127.0.0.1:{port2} (pid "));
    let status2 = stop(child2);
    let down2 = wait_for(2.0, || http_status(port2, "/").is_none());
    let released2 = TcpListener::bind(("127.0.0.1", port2)).is_ok();

    assert!(up1, "static page never answered on {port1}: {log1}");
    assert!(
        reject_slash,
        "static server accepted encoded/double slash on {port1}"
    );
    assert!(
        accept_frag,
        "static server rejected a fragmented GET on {port1}"
    );
    assert_eq!(
        logged_pid1,
        Some(watch_pid),
        "static server is not in the watch process: {log1}"
    );
    assert!(status1.success(), "watch did not exit cleanly: {status1:?}");
    assert!(down1, "static server still answering after SIGTERM");
    assert!(released1, "port {port1} not released after SIGTERM");
    assert!(
        up2,
        "static page never answered after restart on {port2}: {log2}"
    );
    assert_eq!(
        logged_pid2,
        Some(watch_pid2),
        "restarted static server is not in the watch process: {log2}"
    );
    assert!(
        status2.success(),
        "second watch did not exit cleanly: {status2:?}"
    );
    assert!(
        down2,
        "restarted static server still answering after SIGTERM"
    );
    assert!(released2, "port {port2} not released after SIGTERM");
}

#[test]
fn watch_worker_serves_the_host_copy() {
    let h = Home::new("worker");
    h.worker_config();
    fs::create_dir_all(h.0.join("userhome/.sidekick")).unwrap();
    fs::write(
        h.0.join("userhome/.sidekick/board.json"),
        r#"{"readOnly":true,"ts":"x","machines":[]}"#,
    )
    .unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(
        out.status.success(),
        "worker watch failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        h.read("home/state/board.json"),
        r#"{"readOnly":true,"ts":"x","machines":[]}"#
    );
    fs::remove_file(h.0.join("userhome/.sidekick/board.json")).unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(out.status.success());
    assert!(!h.0.join("home/state/board.json").exists());
}

#[test]
fn watch_once_worker_board_keeps_delegation_fields() {
    let h = Home::new("boardallow");
    h.host_config();
    let dir =
        h.0.join("userhome/.hermes/profiles/leo/cache/delegation/live/deleg_w");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("manifest.json"),
        r#"{"delegation_id":"deleg_w","started":"2026-12-22 15:17:35","task_count":2,"model":"m","provider":"p","tasks":[{"index":0,"goal":"Goal done"},{"index":1,"goal":"Goal work"}]}"#,
    )
    .unwrap();
    fs::write(
        dir.join("task-0.log"),
        "=== Hermes subagent live transcript ===\ndelegation: deleg_w   task: 0\ngoal: Goal done\nstarted: 2026-12-22 15:17:35\n========================================\n15:17:35 user     | kickoff\n16:47:38 final    | status=completed duration=1.0s summary: selesai\n16:47:38 final    | end status=completed exit_reason=completed\n",
    )
    .unwrap();
    fs::write(
        dir.join("task-1.log"),
        "=== Hermes subagent live transcript ===\ndelegation: deleg_w   task: 1\ngoal: Goal work\nstarted: 2026-12-22 15:17:35\n========================================\n15:17:41 tool     | -> terminal(echo hi)\n",
    )
    .unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(
        out.status.success(),
        "watch --once failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let board: serde_json::Value = serde_json::from_str(&h.read("home/state/board.json")).unwrap();
    let wb: serde_json::Value =
        serde_json::from_str(&h.read("home/state/board-worker.json")).unwrap();
    let find = |b: &serde_json::Value, id: &str| {
        b["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .cloned()
    };
    let done_id = "hermes-delegation:leo:deleg_w/0";
    let work_id = "hermes-delegation:leo:deleg_w/1";
    let main_done = find(&board, done_id).expect("main done card");
    assert!(main_done.get("open").is_some());
    assert!(main_done.get("lastAt").is_some());
    let done = find(&wb, done_id).expect("worker done card");
    assert!(done.get("lastAt").is_some());
    assert_eq!(done["tool"], "final");
    assert_eq!(done["summary"], "selesai");
    assert!(done.get("open").is_none(), "open leaked: {done}");
    let work = find(&wb, work_id).expect("worker working card");
    assert!(work.get("lastAt").is_some());
    assert_eq!(work["tool"], "terminal");
    assert!(work.get("summary").is_none());
    assert!(work.get("open").is_none(), "open leaked: {work}");
}
