//! 2026-12-23 JUPITER: board reads Claude Code sessions from every `~/.claude*` config dir
//! with `projects/` plus `quota.claudeConfigDir` (e.g. `~/.claude-rc` from Claude remote-control).
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-claude-dirs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("data/proj")).unwrap();
        fs::create_dir_all(t.join("home")).unwrap();
        fs::create_dir_all(t.join("userhome")).unwrap();
        fs::create_dir_all(t.join("remote")).unwrap();
        let t = fs::canonicalize(&t).unwrap();
        let h = Home(t);
        h.config(
            r#"{"version":1,"role":"host","dataRoot":"DATA","queue":{"waitMinutes":0},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}"#,
        );
        h
    }

    fn config(&self, body: &str) {
        let data = self.0.join("data").display().to_string();
        fs::write(self.0.join("home/config.json"), body.replace("DATA", &data)).unwrap();
    }

    fn sk(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("HOME", self.0.join("userhome"))
            .env("SIDEKICK_BOARD_TIMEOUT", "2")
            .env(
                "PATH",
                format!("{FAKE_BIN}:{}", std::env::var("PATH").unwrap()),
            )
            .stdin(Stdio::null());
        c
    }

    fn userhome(&self) -> PathBuf {
        self.0.join("userhome")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn iso(t: i64) -> String {
    // SAFETY: gmtime_r writes only into the tm we own; a zeroed tm is a valid value.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&(t as libc::time_t), &mut tm);
        tm
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

fn local_day0(now: i64) -> i64 {
    // SAFETY: localtime_r writes only into the tm we own; a zeroed tm is a valid value.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(now as libc::time_t), &mut tm);
        tm
    };
    now - (tm.tm_hour as i64 * 3600 + tm.tm_min as i64 * 60 + tm.tm_sec as i64)
}

fn write_session(
    path: &Path,
    sid: &str,
    cwd: &str,
    ts: &str,
    stop: &str,
    content: &str,
) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let line = format!(
        "{{\"type\":\"assistant\",\"sessionId\":\"{sid}\",\"cwd\":\"{cwd}\",\"timestamp\":\"{ts}\",\"message\":{{\"stop_reason\":\"{stop}\",\"content\":{content}}}}}\n"
    );
    fs::write(path, line).unwrap();
    path.to_path_buf()
}

fn set_mtime(p: &Path, t: i64) {
    let f = fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(t as u64))
        .unwrap();
}

fn board(h: &Home) -> serde_json::Value {
    let o = h.sk(&["board", "--json"]).output().unwrap();
    assert!(
        o.status.success(),
        "board --json failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}

fn claude_cards(b: &serde_json::Value) -> Vec<&serde_json::Value> {
    b["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["source"] == "claude-code")
        .collect()
}

fn claude_tree(uh: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    fn rec(dir: &Path, out: &mut Vec<(PathBuf, u64, SystemTime)>) {
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            let md = fs::symlink_metadata(&p).unwrap();
            if md.is_dir() {
                rec(&p, out);
            } else if md.is_file() {
                out.push((p, md.len(), md.modified().unwrap()));
            }
        }
    }
    let mut out = vec![];
    for e in fs::read_dir(uh).unwrap().flatten() {
        let p = e.path();
        if p.is_dir()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".claude"))
        {
            rec(&p, &mut out);
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn claude_cards_from_default_and_claude_rc_dirs() {
    let h = Home::new("dirs");
    let uh = h.userhome();
    let ts = iso(now_epoch() - 60);
    let p1 = uh.join(".claude/projects/-w-default/old.jsonl");
    write_session(
        &p1,
        "sess-old",
        "/w/defaultproj",
        &ts,
        "tool_use",
        r#"[{"type":"tool_use","name":"Bash","id":"b1"}]"#,
    );
    let p2 = uh.join(".claude-rc/projects/-w-remote/sess-rc.jsonl");
    write_session(
        &p2,
        "sess-rc",
        "/w/remote-control",
        &ts,
        "tool_use",
        r#"[{"type":"tool_use","name":"Bash","id":"b2"}]"#,
    );
    fs::create_dir_all(uh.join(".claude-sidekick")).unwrap();

    let before = claude_tree(&uh);
    let b = board(&h);
    let after = claude_tree(&uh);
    assert_eq!(before, after, "board --json changed files under ~/.claude*");

    let src = b["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "claude-code")
        .expect("claude-code source missing");
    assert_eq!(src["ok"], true);

    let cards = claude_cards(&b);
    let old = cards
        .iter()
        .find(|c| c["id"] == "claude-code:sess-old")
        .expect("session from ~/.claude/projects missing");
    assert_eq!(old["state"], "working");
    assert_eq!(old["agent"], "defaultproj");
    assert_eq!(old["harness"], "Claude Code");

    let rc = cards
        .iter()
        .find(|c| c["id"] == "claude-code:sess-rc")
        .expect("session from ~/.claude-rc/projects missing");
    assert_eq!(rc["state"], "working");
    assert_eq!(rc["agent"], "remote-control");
}

#[test]
fn claude_done_before_today_hidden_and_unanswered_ask_is_decide() {
    let h = Home::new("done-decide");
    let uh = h.userhome();
    let now = now_epoch();
    let d0 = local_day0(now);
    let done = uh.join(".claude/projects/-w-old/old-done.jsonl");
    write_session(
        &done,
        "sess-done-old",
        "/w/old",
        &iso(d0 - 120),
        "end_turn",
        r#"[{"type":"text","text":"done"}]"#,
    );
    set_mtime(&done, d0 - 60);

    let ask = uh.join(".claude-rc/projects/-w-ask/sess-ask.jsonl");
    write_session(
        &ask,
        "sess-ask",
        "/w/ask",
        &iso(now - 30),
        "tool_use",
        r#"[{"type":"tool_use","name":"AskUserQuestion","id":"q1"}]"#,
    );

    let b = board(&h);
    let cards = claude_cards(&b);
    assert!(
        !cards.iter().any(|c| c["id"] == "claude-code:sess-done-old"),
        "done session before local day start should not appear"
    );
    let a = cards
        .iter()
        .find(|c| c["id"] == "claude-code:sess-ask")
        .expect("ask session missing");
    assert_eq!(a["state"], "decide");
    assert_eq!(a["reason"], "needs_input");
}

#[test]
fn claude_config_dir_option_and_dedupe() {
    let h = Home::new("cfg-dedupe");
    let uh = h.userhome();
    let ts = iso(now_epoch() - 60);
    let cfg = uh.join("custom-claude/projects/-w-cfg/cfg-sess.jsonl");
    write_session(
        &cfg,
        "sess-cfg",
        "/w/cfgproj",
        &ts,
        "tool_use",
        r#"[{"type":"tool_use","name":"Bash","id":"b1"}]"#,
    );
    let def = uh.join(".claude/projects/-w-def/def-sess.jsonl");
    write_session(
        &def,
        "sess-def",
        "/w/defproj",
        &ts,
        "tool_use",
        r#"[{"type":"tool_use","name":"Bash","id":"b2"}]"#,
    );

    h.config(
        r#"{"version":1,"role":"host","dataRoot":"DATA","queue":{"waitMinutes":0},"quota":{"claudeConfigDir":"~/custom-claude/"},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}"#,
    );
    let b = board(&h);
    let cards = claude_cards(&b);
    let c = cards
        .iter()
        .find(|c| c["id"] == "claude-code:sess-cfg")
        .expect("session from quota.claudeConfigDir missing");
    assert_eq!(c["state"], "working");
    assert_eq!(c["agent"], "cfgproj");
    assert_eq!(
        cards
            .iter()
            .filter(|c| c["id"] == "claude-code:sess-def")
            .count(),
        1
    );

    h.config(
        r#"{"version":1,"role":"host","dataRoot":"DATA","queue":{"waitMinutes":0},"quota":{"claudeConfigDir":"~/.claude/"},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}"#,
    );
    let b2 = board(&h);
    let cards2 = claude_cards(&b2);
    let defs: Vec<_> = cards2
        .iter()
        .filter(|c| c["id"] == "claude-code:sess-def")
        .collect();
    assert_eq!(defs.len(), 1, "~/.claude counted twice");
    assert_eq!(defs[0]["agent"], "defproj");
}

#[test]
fn claude_no_projects_dir_is_exit_3_and_empty_projects_is_empty_array() {
    let h = Home::new("absent");
    let uh = h.userhome();
    let o = h.sk(&["board-adaptor", "claude-code"]).output().unwrap();
    assert_eq!(o.status.code(), Some(3));
    assert!(o.stdout.is_empty(), "stdout: {:?}", o.stdout);

    fs::create_dir_all(uh.join(".claude/projects/-w-empty")).unwrap();
    let o = h.sk(&["board-adaptor", "claude-code"]).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "[]");
}
