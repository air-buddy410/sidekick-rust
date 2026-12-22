//! Board source `hermes-delegation`: read-only Hermes delegate_task live transcripts.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-deleg-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("data/proj")).unwrap();
        fs::create_dir_all(t.join("home/state/switch")).unwrap();
        fs::create_dir_all(t.join("remote")).unwrap();
        fs::create_dir_all(t.join("tg")).unwrap();
        fs::create_dir_all(t.join("userhome")).unwrap();
        let t = fs::canonicalize(&t).unwrap();
        let h = Home(t);
        let data = h.0.join("data").display().to_string();
        let cfg = r#"{"version":1,"role":"host","dataRoot":"DATA","queue":{"waitMinutes":0},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}"#.replace("DATA", &data);
        fs::write(h.0.join("home/config.json"), cfg).unwrap();
        fs::write(h.0.join("home/state/switch/w1"), "off\nmanual\n").unwrap();
        h
    }

    fn userhome(&self) -> PathBuf {
        self.0.join("userhome")
    }

    fn sk(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("HOME", self.userhome())
            .env("FAKE_ROOT", self.0.join("remote"))
            .env("FAKE_TG", self.0.join("tg"))
            .env(
                "SIDEKICK_QUOTA_API_OPENROUTER",
                "https://openrouter.invalid",
            )
            .env("SIDEKICK_TELEGRAM_API", "https://telegram.invalid")
            .env(
                "PATH",
                format!("{FAKE_BIN}:{}", std::env::var("PATH").unwrap()),
            )
            .stdin(Stdio::null());
        c
    }

    fn board(&self) -> serde_json::Value {
        let out = self.sk(&["board", "--json"]).output().unwrap();
        assert!(
            out.status.success(),
            "board failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn now_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn set_mtime(path: &Path, epoch: i64) {
    let f = fs::OpenOptions::new().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(epoch.max(0) as u64))
        .unwrap();
}

fn local_ts(s: &str) -> i64 {
    let o = Command::new("date")
        .args(["-j", "-f", "%Y-%m-%d %H:%M:%S", s, "+%s"])
        .output()
        .unwrap();
    assert!(o.status.success(), "date failed for {s}");
    String::from_utf8(o.stdout).unwrap().trim().parse().unwrap()
}

fn iso_local(epoch: i64) -> String {
    let o = Command::new("date")
        .args(["-r", &epoch.to_string(), "+%Y-%m-%dT%H:%M:%S%z"])
        .output()
        .unwrap();
    assert!(o.status.success());
    let s = String::from_utf8(o.stdout).unwrap();
    let s = s.trim();
    format!("{}:{}", &s[..22], &s[22..])
}

fn day0() -> i64 {
    let today = Command::new("date").arg("+%Y-%m-%d").output().unwrap();
    let today = String::from_utf8_lossy(&today.stdout).trim().to_string();
    let o = Command::new("date")
        .args([
            "-j",
            "-f",
            "%Y-%m-%d %H:%M:%S",
            &format!("{today} 00:00:00"),
            "+%s",
        ])
        .output()
        .unwrap();
    assert!(o.status.success());
    String::from_utf8(o.stdout).unwrap().trim().parse().unwrap()
}

fn write_deleg(dir: &Path, started: &str, tasks: &[(i64, &str)]) {
    fs::create_dir_all(dir).unwrap();
    let tasks: Vec<serde_json::Value> = tasks
        .iter()
        .map(|(i, goal)| {
            serde_json::json!({
                "index": i,
                "goal": goal,
                "log": dir.join(format!("task-{i}.log")).display().to_string(),
                "status": "running"
            })
        })
        .collect();
    let m = serde_json::json!({
        "delegation_id": dir.file_name().unwrap().to_string_lossy(),
        "started": started,
        "task_count": tasks.len(),
        "model": "m",
        "provider": "p",
        "tasks": tasks
    });
    fs::write(dir.join("manifest.json"), m.to_string()).unwrap();
}

fn write_log(path: &Path, header_goal: &str, started: &str, lines: &[&str]) {
    let mut s = format!(
        "=== Hermes subagent live transcript ===\ndelegation: deleg   task: 0\ngoal: {header_goal}\nstarted: {started}\n(append-only; streams while the subagent runs — tail -f me)\n========================================\n"
    );
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    fs::write(path, s).unwrap();
}

fn card<'a>(board: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    board["cards"]
        .as_array()?
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
}

fn snapshot(root: &Path) -> Vec<(String, u64, u64)> {
    fn rec(dir: &Path, out: &mut Vec<(String, u64, u64)>) {
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            let md = fs::symlink_metadata(&p).unwrap();
            if md.is_dir() {
                out.push((format!("dir:{}", p.display()), 0, 0));
                rec(&p, out);
            } else {
                let m = md
                    .modified()
                    .unwrap()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                out.push((p.display().to_string(), md.len(), m));
            }
        }
    }
    let mut out = vec![];
    rec(root, &mut out);
    out.sort();
    out
}

#[test]
fn delegation_states_fields_and_tool_lines() {
    let h = Home::new("states");
    let dir = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_a");
    let started = "2026-12-22 15:17:35";
    write_deleg(
        &dir,
        started,
        &[
            (0, "Goal working"),
            (1, "Goal done"),
            (2, "Goal failed"),
            (3, "Goal silent"),
            (4, "Goal terminal"),
            (5, "Goal result"),
            (6, "Goal think"),
        ],
    );
    let now = now_s();
    let old = day0() - 3600;
    let log = |i: i64| dir.join(format!("task-{i}.log"));

    // (a) running task: fresh mtime -> working, since = header started.
    write_log(
        &log(0),
        "Goal working",
        started,
        &[
            "15:17:35 user     | kickoff: Goal working",
            "15:17:41 tool     | -> process_manage(wait proc_1 180s)",
        ],
    );
    set_mtime(&log(0), now);

    // (b) ending lines win over manifest status "running" (write_deleg sets it).
    write_log(
        &log(1),
        "Goal done",
        started,
        &[
            "15:17:35 user     | kickoff",
            "16:47:28 assistant| KEU-1 selesai",
            "16:47:38 final    | status=completed duration=5401.85s summary: Ringkasan selesai",
            "16:47:38 final    | end status=completed exit_reason=completed",
        ],
    );
    set_mtime(&log(1), now);

    // (c) failed end line -> stuck/failed, exit null; stuck cards survive old mtime.
    write_log(
        &log(2),
        "Goal failed",
        started,
        &["17:00:00 final    | end status=failed exit_reason=error error: boom bang"],
    );
    set_mtime(&log(2), old);

    // (d) no final line and >600 s quiet -> stuck/silent, since = mtime.
    let silent_m = now - 900;
    write_log(
        &log(3),
        "Goal silent",
        started,
        &["15:17:41 tool     | -> skill_view(antislop)"],
    );
    set_mtime(&log(3), silent_m);

    // (h) tool labels: tool line, result line, think line.
    write_log(
        &log(4),
        "Goal terminal",
        started,
        &["15:17:41 tool     | -> terminal(n=$(grep -n x file | head))"],
    );
    set_mtime(&log(4), now);
    write_log(
        &log(5),
        "Goal result",
        started,
        &["15:17:41 result   | terminal ok 0.1s: {\"output\": \"x\"}"],
    );
    set_mtime(&log(5), now);
    write_log(
        &log(6),
        "Goal think",
        started,
        &["15:17:41 think    | memikirkan langkah berikut"],
    );
    set_mtime(&log(6), now);

    let b = h.board();
    let src = b["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "hermes-delegation")
        .expect("hermes-delegation source");
    assert_eq!(src["ok"], true);

    let c0 = card(&b, "hermes-delegation:leo:deleg_a/0").expect("working card");
    assert_eq!(c0["source"], "hermes-delegation");
    assert_eq!(c0["harness"], "Hermes subagent");
    assert_eq!(c0["agent"], "leo");
    assert_eq!(c0["machine"], "host");
    assert_eq!(c0["title"], "Goal working");
    assert_eq!(c0["state"], "working");
    assert_eq!(c0["since"], iso_local(local_ts(started)));
    assert_eq!(c0["lastAt"], iso_local(now));
    assert_eq!(c0["tool"], "process_manage");
    assert_eq!(c0["reason"], serde_json::Value::Null);
    assert_eq!(c0["exit"], serde_json::Value::Null);
    assert!(c0.get("summary").is_none());
    assert_eq!(
        c0["open"],
        serde_json::json!(["open", "-t", log(0).display().to_string()])
    );

    let c1 = card(&b, "hermes-delegation:leo:deleg_a/1").expect("done card");
    assert_eq!(c1["state"], "done");
    assert_eq!(c1["since"], iso_local(now));
    assert_eq!(c1["lastAt"], iso_local(now));
    assert_eq!(c1["summary"], "Ringkasan selesai");
    assert_eq!(c1["reason"], serde_json::Value::Null);
    assert_eq!(c1["tool"], "final");

    let c2 = card(&b, "hermes-delegation:leo:deleg_a/2").expect("failed card");
    assert_eq!(c2["state"], "stuck");
    assert_eq!(c2["reason"], "failed");
    assert_eq!(c2["summary"], "boom bang");
    assert_eq!(c2["since"], iso_local(old));
    assert_eq!(c2["exit"], serde_json::Value::Null);

    let c3 = card(&b, "hermes-delegation:leo:deleg_a/3").expect("silent card");
    assert_eq!(c3["state"], "stuck");
    assert_eq!(c3["reason"], "silent");
    assert_eq!(c3["since"], iso_local(silent_m));
    assert_eq!(c3["lastAt"], iso_local(silent_m));
    assert_eq!(c3["tool"], "skill_view");

    let c4 = card(&b, "hermes-delegation:leo:deleg_a/4").expect("terminal tool card");
    assert_eq!(c4["state"], "working");
    assert_eq!(c4["tool"], "terminal");
    let c5 = card(&b, "hermes-delegation:leo:deleg_a/5").expect("result tool card");
    assert_eq!(c5["tool"], "terminal");
    let c6 = card(&b, "hermes-delegation:leo:deleg_a/6").expect("think tool card");
    assert_eq!(c6["tool"], "think");
}

#[test]
fn delegation_done_before_today_filtered_default_profile_and_read_only() {
    let h = Home::new("filter");
    let now = now_s();
    let old = day0() - 60;

    // (e) done before local day start -> card omitted.
    let leo = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_old");
    write_deleg(&leo, "2026-12-21 23:00:00", &[(0, "Old done")]);
    write_log(
        &leo.join("task-0.log"),
        "Old done",
        "2026-12-21 23:00:00",
        &["23:59:00 final    | status=completed duration=10s summary: kemarin"],
    );
    set_mtime(&leo.join("task-0.log"), old);

    // (f) default profile root + header goal fallback when manifest goal is empty.
    let def = h.userhome().join(".hermes/cache/delegation/live/deleg_def");
    write_deleg(&def, "2026-12-22 10:00:00", &[(0, "")]);
    write_log(
        &def.join("task-0.log"),
        "Header fallback",
        "2026-12-22 10:00:00",
        &["10:00:01 tool     | -> terminal(echo hi)"],
    );
    set_mtime(&def.join("task-0.log"), now);

    // (i) `~/.hermes` bytes, mtimes and sizes unchanged by board --json.
    let hermes = h.userhome().join(".hermes");
    let before = snapshot(&hermes);
    let b = h.board();
    let after = snapshot(&hermes);
    assert_eq!(before, after, "board --json changed ~/.hermes");
    assert!(card(&b, "hermes-delegation:leo:deleg_old/0").is_none());

    let c = card(&b, "hermes-delegation:default:deleg_def/0").expect("default card");
    assert_eq!(c["agent"], "default");
    assert_eq!(c["title"], "Header fallback");
    assert_eq!(c["state"], "working");
    let open = c["open"].as_array().unwrap();
    assert_eq!(open[0], "open");
    assert_eq!(open[1], "-t");
    let p = open[2].as_str().unwrap();
    assert!(Path::new(p).is_absolute(), "open path not absolute: {p}");
    assert!(p.ends_with("/.hermes/cache/delegation/live/deleg_def/task-0.log"));
}

#[test]
fn delegation_without_roots_hides_source() {
    let h = Home::new("noroots");
    let b = h.board();
    assert!(
        b["sources"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["name"] != "hermes-delegation")
    );
    assert!(
        b["cards"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["source"] != "hermes-delegation")
    );
    let out = h
        .sk(&["board-adaptor", "hermes-delegation"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn delegation_status_only_from_final_marker_head() {
    let h = Home::new("statushead");
    let now = now_s();
    let dir = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_head");
    let started = "2026-12-22 15:17:35";
    write_deleg(
        &dir,
        started,
        &[
            (0, "Goal summary text"),
            (1, "Goal end marker"),
            (2, "Goal malformed"),
        ],
    );
    write_log(
        &dir.join("task-0.log"),
        "Goal summary text",
        started,
        &[
            "16:47:38 final    | status=completed duration=1.0s summary: sisa status=failed dan status=stuck",
        ],
    );
    write_log(
        &dir.join("task-1.log"),
        "Goal end marker",
        started,
        &[
            "16:47:38 final    | end status=interrupted exit_reason=interrupted error: berhenti status=completed",
        ],
    );
    write_log(
        &dir.join("task-2.log"),
        "Goal malformed",
        started,
        &["16:47:38 final    | completion status=completed"],
    );
    for i in 0..3 {
        set_mtime(&dir.join(format!("task-{i}.log")), now);
    }

    let b = h.board();
    let c0 = card(&b, "hermes-delegation:leo:deleg_head/0").expect("summary text card");
    assert_eq!(c0["state"], "done");
    assert_eq!(c0["summary"], "sisa status=failed dan status=stuck");
    let c1 = card(&b, "hermes-delegation:leo:deleg_head/1").expect("end marker card");
    assert_eq!(c1["state"], "stuck");
    assert_eq!(c1["reason"], "failed");
    assert_eq!(c1["summary"], "berhenti status=completed");
    let c2 = card(&b, "hermes-delegation:leo:deleg_head/2").expect("malformed card");
    assert_eq!(c2["state"], "stuck");
    assert_eq!(c2["reason"], "failed");
    assert!(c2.get("summary").is_none());
}

#[test]
fn delegation_final_line_without_newline_is_ignored() {
    let h = Home::new("nonewline");
    let now = now_s();
    let dir = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_nl");
    let started = "2026-12-22 15:17:35";
    write_deleg(&dir, started, &[(0, "Goal partial")]);
    let p = dir.join("task-0.log");
    write_log(
        &p,
        "Goal partial",
        started,
        &["15:17:41 tool     | -> terminal(echo hi)"],
    );
    let mut body = fs::read_to_string(&p).unwrap();
    body.push_str(
        "16:47:38 final    | status=completed duration=1.0s summary: belum selesai ditulis",
    );
    fs::write(&p, body).unwrap();
    set_mtime(&p, now);

    let b = h.board();
    let c = card(&b, "hermes-delegation:leo:deleg_nl/0").expect("partial card");
    assert_eq!(c["state"], "working");
    assert!(c.get("summary").is_none());
    assert_eq!(c["tool"], "terminal");

    let mut body = fs::read_to_string(&p).unwrap();
    body.push('\n');
    fs::write(&p, body).unwrap();
    set_mtime(&p, now);
    let b = h.board();
    let c = card(&b, "hermes-delegation:leo:deleg_nl/0").expect("completed card");
    assert_eq!(c["state"], "done");
    assert_eq!(c["summary"], "belum selesai ditulis");
}

#[test]
fn delegation_ignores_noncanonical_task_log_names() {
    let h = Home::new("canonical");
    let now = now_s();
    let started = "2026-12-22 15:17:35";
    let dir = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_names");
    write_deleg(&dir, started, &[(1, "Goal one")]);
    for (name, summary) in [
        ("task-1.log", "canonical"),
        ("task-01.log", "leading zero"),
        ("task-+1.log", "plus sign"),
    ] {
        let p = dir.join(name);
        let line = format!("16:47:38 final    | status=completed duration=1.0s summary: {summary}");
        write_log(&p, "Goal one", started, &[&line]);
        set_mtime(&p, now);
    }
    let bad = h
        .userhome()
        .join(".hermes/profiles/leo/cache/delegation/live/deleg_badonly");
    write_deleg(&bad, started, &[(0, "Goal bad")]);
    let p = bad.join("task-00.log");
    write_log(
        &p,
        "Goal bad",
        started,
        &["16:47:38 final    | status=completed duration=1.0s summary: noncanon"],
    );
    set_mtime(&p, now);

    let b = h.board();
    let cards: Vec<_> = b["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["id"].as_str().is_some_and(|id| {
                id.contains("leo:deleg_names/") || id.contains("leo:deleg_badonly/")
            })
        })
        .collect();
    assert_eq!(cards.len(), 1, "cards: {cards:?}");
    assert_eq!(cards[0]["id"], "hermes-delegation:leo:deleg_names/1");
    assert_eq!(cards[0]["summary"], "canonical");
}
