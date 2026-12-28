//! `sidekick run` end to end, on the host and through ssh to a worker (the tests/compat fakes):
//! SATURN 2026-12-20 T1/T2 (a job's output reaches the reader and `logs/<id>.log` whole, however slow the reader;
//! a reader that goes away stops the job) and the v1.4 `--auto` rules that need a live worker.
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A temp home, one worker `w1` (switched off for the host path), a project inside dataRoot; removed on drop.
struct Home(PathBuf);

impl Home {
    fn new(tag: &str, worker: bool) -> Home {
        let t = std::env::temp_dir().join(format!("sk-run-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("data/proj")).unwrap();
        fs::create_dir_all(t.join("home/state/switch")).unwrap();
        fs::create_dir_all(t.join("remote")).unwrap();
        let t = fs::canonicalize(&t).unwrap();
        fs::write(
            t.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"host","dataRoot":"{}","queue":{{"waitMinutes":0}},"workers":[{{"name":"w1","lan":"w1","maxJobs":1}}]}}"#,
                t.join("data").display()
            ),
        )
        .unwrap();
        if !worker {
            fs::write(t.join("home/state/switch/w1"), "off\nmanual\n").unwrap();
        }
        // the worker's free disk: `.dfk` in its home, else plenty, so no test depends on this Mac's disk
        fs::create_dir_all(t.join("bin")).unwrap();
        let df = t.join("bin/df");
        fs::write(
            &df,
            "#!/bin/sh\nprintf 'h\\nd 0 0 %s\\n' \"$(cat \"$HOME/.dfk\" 2>/dev/null || echo 99999999)\"\n",
        )
        .unwrap();
        fs::set_permissions(&df, fs::Permissions::from_mode(0o755)).unwrap();
        Home(t)
    }

    fn sk(&self, args: &[&str]) -> Command {
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat/fake-bin");
        let mut c = Command::new(env!("CARGO_BIN_EXE_sidekick"));
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env(
                "PATH",
                format!(
                    "{}:{}:{}",
                    self.0.join("bin").display(),
                    fake.display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        c
    }

    fn log_bytes(&self) -> u64 {
        fs::read_dir(self.0.join("home/state/logs"))
            .map(|d| {
                d.flatten()
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// The `machine` of every start line in jobs.jsonl.
    fn started_on(&self) -> Vec<String> {
        let j = fs::read_to_string(self.0.join("home/state/jobs.jsonl")).unwrap_or_default();
        j.lines()
            .filter(|l| l.contains("\"event\":\"start\""))
            .filter_map(|l| l.split("\"machine\":\"").nth(1)?.split('"').next())
            .map(String::from)
            .collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn on(worker: bool) -> Vec<String> {
    vec![if worker { "w1" } else { "host" }.into()]
}

/// `sidekick run yes TOKEN | head -1`: run ends within 5 s and the log stays under 10 MB. Bounded: the run is
/// killed (and `yes` with its pipe) as soon as either limit is passed.
fn closed_reader(worker: bool) {
    let h = Home::new(if worker { "pipe-w" } else { "pipe-h" }, worker);
    let t0 = Instant::now();
    let mut c = h.sk(&["run", "yes", "TOKEN"]).spawn().unwrap();
    let mut out = c.stdout.take().unwrap();
    let mut b = [0u8; 6];
    out.read_exact(&mut b).unwrap();
    assert_eq!(&b, b"TOKEN\n");
    drop(out);
    let ended = loop {
        if let Some(s) = c.try_wait().unwrap() {
            break Some(s);
        }
        if t0.elapsed() > Duration::from_secs(5) || h.log_bytes() > 10 << 20 {
            let _ = c.kill();
            let _ = c.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let log = h.log_bytes();
    assert!(
        ended.is_some(),
        "run still going {:?} after its reader closed; log {log} bytes",
        t0.elapsed()
    );
    assert!(log < 10 << 20, "log {log} bytes");
    assert_eq!(h.started_on(), on(worker));
}

/// A reader taking 4 KB per 20 ms gets all 400000 bytes, and so does the log.
fn slow_reader(worker: bool) {
    let h = Home::new(if worker { "slow-w" } else { "slow-h" }, worker);
    let mut c = h
        .sk(&["run", "sh", "-c", "head -c 400000 /dev/zero | tr '\\0' a"])
        .spawn()
        .unwrap();
    let mut out = c.stdout.take().unwrap();
    let (mut n, mut b) = (0, [0u8; 4096]);
    while let Ok(k @ 1..) = out.read(&mut b) {
        n += k;
        std::thread::sleep(Duration::from_millis(20));
    }
    let st = c.wait().unwrap();
    assert_eq!(n, 400_000, "bytes the reader got");
    assert_eq!(h.log_bytes(), 400_000, "log bytes");
    assert!(st.success(), "{st:?}");
    assert_eq!(h.started_on(), on(worker));
}

#[test]
fn closed_reader_stops_a_host_job() {
    closed_reader(false);
}

#[test]
fn closed_reader_stops_a_worker_job() {
    closed_reader(true);
}

#[test]
fn slow_reader_gets_all_of_a_host_job() {
    slow_reader(false);
}

#[test]
fn slow_reader_gets_all_of_a_worker_job() {
    slow_reader(true);
}

/// T3: a worker has no host "remote login" check, so `doctor` with forwardPorts exits 0 like bash 1.4.5.
#[test]
fn doctor_on_a_worker_with_forward_ports_is_ok() {
    let t = std::env::temp_dir().join(format!("sk-doctor-worker-{}", std::process::id()));
    let _ = fs::remove_dir_all(&t);
    fs::create_dir_all(t.join("home")).unwrap();
    fs::create_dir_all(t.join("data")).unwrap();
    fs::write(
        t.join("home/config.json"),
        format!(
            r#"{{"version":1,"role":"worker","dataRoot":"{}","forwardPorts":[1]}}"#,
            t.join("data").display()
        ),
    )
    .unwrap();
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat/fake-bin");
    let o = Command::new(env!("CARGO_BIN_EXE_sidekick"))
        .args(["doctor", "--json"])
        .env("SIDEKICK_HOME", t.join("home"))
        .env("HOME", t.join("home"))
        .env(
            "PATH",
            format!("{}:{}", fake.display(), std::env::var("PATH").unwrap()),
        )
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let _ = fs::remove_dir_all(&t);
    assert!(o.status.success(), "doctor rc {:?}: {out}", o.status.code());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], true);
    assert!(
        !v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["check"] == "remote login"),
        "{out}"
    );
}

/// v1.4 U119: the job knows its id on the worker too (a shim inside it runs the real program).
#[test]
fn worker_job_gets_its_id() {
    let h = Home::new("id-w", true);
    let o = h
        .sk(&["run", "sh", "-c", "printf %s \"$SIDEKICK_JOB\""])
        .output()
        .unwrap();
    let id = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success());
    assert_eq!(id.len(), 36, "{id}");
    assert!(
        fs::read_to_string(h.0.join("home/state/jobs.jsonl"))
            .unwrap()
            .contains(&*id)
    );
}

/// K36 Q72: an automatic job never takes the host while a worker is up: slot full with queue 0 = exit 4,
/// a failed send = exit 1; neither runs the command or writes a start line.
#[test]
fn auto_never_takes_the_host_while_a_worker_is_up() {
    let h = Home::new("auto-w", true);
    let mut hold = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = hold.id().to_string();
    let claim = h
        .sk(&["claim", "w1", "--label", "hold", "--pid", &pid])
        .output()
        .unwrap();
    assert!(claim.status.success());
    let auto = |h: &Home| {
        let o = h
            .sk(&["run", "--auto", "touch", "ran"])
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    assert_eq!(auto(&h), (Some(4), "sidekick: queue disabled\n".into()));
    let id = String::from_utf8_lossy(&claim.stdout).trim().to_string();
    assert!(h.sk(&["release", &id]).status().unwrap().success());
    let _ = hold.kill();
    let _ = hold.wait();
    fs::write(h.0.join("remote/rsync.partial"), "").unwrap();
    let (rc, err) = auto(&h);
    assert_eq!(rc, Some(1));
    assert!(
        err.contains("sidekick: sync failed to w1, not run (automatic jobs never fall back"),
        "{err}"
    );
    assert!(!h.0.join("data/proj/ran").exists());
    let j = fs::read_to_string(h.0.join("home/state/jobs.jsonl")).unwrap();
    assert!(
        !j.lines()
            .any(|l| l.contains("\"event\":\"start\"") && l.contains("touch ran")),
        "{j}"
    );
}

/// run.minDiskGB (default 15): a worker with less free gets no job, and the job does not move to the host either;
/// another worker with room takes it. 0 = no limit; an unreadable number = sent as before.
#[test]
fn a_worker_with_a_full_disk_gets_no_job() {
    let h = Home::new("disk", true);
    let conf = |run: &str| {
        fs::write(
            h.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"host","dataRoot":"{}","queue":{{"waitMinutes":0}}{run},"workers":[{{"name":"w1","lan":"w1"}},{{"name":"w2","lan":"w2"}}]}}"#,
                h.0.join("data").display()
            ),
        )
        .unwrap();
    };
    let free = |w: &str, kb: &str| {
        fs::create_dir_all(h.0.join("remote").join(w)).unwrap();
        fs::write(h.0.join("remote").join(w).join(".dfk"), kb).unwrap();
    };
    let run = |on: &[&str]| {
        let o = h
            .sk(&[&["run"], on, &["true"]].concat())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let nine_gb = "9437184";
    conf("");
    free("w1", nine_gb);
    let (rc, err) = run(&["--on", "w1"]);
    assert_eq!(
        (rc, err.as_str()),
        (
            Some(4),
            "sidekick: w1 has 9 GB free, below run.minDiskGB (15 GB); not run\n"
        )
    );
    assert!(h.started_on().is_empty());
    assert!(!h.0.join("remote/w1/.sidekick/work").exists(), "sent");
    let j = fs::read_to_string(h.0.join("home/state/jobs.jsonl")).unwrap();
    assert!(
        j.contains(r#""exit":4,"durationMs":0,"status":"rejected""#),
        "{j}"
    );

    assert_eq!(run(&[]).0, Some(0));
    assert_eq!(h.started_on(), ["w2"]);
    free("w2", nine_gb);
    assert_eq!(run(&[]).0, Some(4), "both full");

    conf(r#","run":{"minDiskGB":0}"#);
    assert_eq!(run(&["--on", "w1"]).0, Some(0));
    conf("");
    free("w1", "x");
    assert_eq!(run(&["--on", "w1"]).0, Some(0));
    assert_eq!(h.started_on(), ["w2", "w1", "w1"]);
}

/// Without a queue, one worker too full and the other busy reject the job as well: the host does not take it.
#[test]
fn a_full_disk_and_a_busy_worker_without_a_queue_reject_the_job() {
    let h = Home::new("disk-busy", true);
    fs::write(
        h.0.join("home/config.json"),
        format!(
            r#"{{"version":1,"role":"host","dataRoot":"{}","queue":{{"waitMinutes":0}},"workers":[{{"name":"w1","lan":"w1","maxJobs":1}},{{"name":"w2","lan":"w2","maxJobs":1}}]}}"#,
            h.0.join("data").display()
        ),
    )
    .unwrap();
    fs::create_dir_all(h.0.join("remote/w1")).unwrap();
    fs::write(h.0.join("remote/w1/.dfk"), "9437184").unwrap();
    let pid = std::process::id().to_string();
    let mut claim = h.sk(&["claim", "w2", "--label", "hold", "--pid", &pid]);
    assert!(claim.status().unwrap().success());
    let before = h.started_on();
    for args in [
        &["run", "touch", "ran"][..],
        &["run", "--auto", "touch", "ran"],
    ] {
        let o = h.sk(args).stderr(Stdio::piped()).output().unwrap();
        assert_eq!(
            (o.status.code(), &*String::from_utf8_lossy(&o.stderr)),
            (
                Some(4),
                "sidekick: w1 has 9 GB free, below run.minDiskGB (15 GB); not run\n"
            )
        );
    }
    assert_eq!(h.started_on(), before, "a job started");
    assert!(!h.0.join("data/proj/ran").exists());
}
