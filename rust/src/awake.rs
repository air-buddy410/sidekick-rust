//! `awake [--json] | awake off | awake rule`: hold disablesleep on a worker (BSD 9.6-9.8).
use crate::node::{Ctx, json_file, mtime_ms};
use crate::{bash, bash_out, iso, js, now_ms, now_s, usage};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// `[ -n "$(find "$1" -mmin -<mins> 2>/dev/null)" ]`
fn young(p: &Path, mins: i64) -> bool {
    mtime_ms(p).is_some_and(|m| now_ms() - m < mins * 60_000)
}

fn sleep_now() -> String {
    let out = bash_out("pmset -g 2>/dev/null");
    for l in out.lines() {
        let mut w = l.split_whitespace();
        if w.next() == Some("SleepDisabled") {
            return if w.next() == Some("1") {
                "1".into()
            } else {
                "0".into()
            };
        }
    }
    "0".into()
}

fn batt_pct(b: &str) -> Option<i64> {
    for line in b.lines() {
        let Some(idx) = line.rfind('%') else {
            continue;
        };
        let bytes = &line.as_bytes()[..idx];
        let mut s = bytes.len();
        while s > 0 && bytes[s - 1].is_ascii_digit() {
            s -= 1;
        }
        if s < bytes.len() && s > 0 {
            return line[s..idx].parse().ok();
        }
    }
    None
}

pub fn awake(ctx: &Ctx, args: &[String]) -> i32 {
    let (mut json, mut quit) = (false, false);
    match args {
        [] => {}
        [a] if a == "rule" => {
            // SAFETY: getuid takes no arguments and touches no memory.
            let u = unsafe { libc::getuid() };
            println!(
                "#{u} ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1"
            );
            return 0;
        }
        [a] if a == "off" => quit = true,
        [a] if a == "--json" => json = true,
        _ => usage(),
    }
    let rule_path = std::env::var("SIDEKICK_AWAKE_RULE")
        .ok()
        .filter(|s| !s.is_empty())
        .map_or_else(
            || PathBuf::from("/etc/sudoers.d/sidekick-awake"),
            PathBuf::from,
        );
    let rule = rule_path.exists();
    let sk = home().join(".sidekick");
    let pushf = sk.join("push");
    let mut push = false;
    if quit && young(&pushf, 2) {
        let _ = fs::remove_file(&pushf);
        push = true;
    }
    let auto = ctx
        .conf
        .get("worker.disableSleep")
        .unwrap_or_else(|| "true".into());
    let awakef = sk.join("awake.json");
    let prev = json_file(&awakef)
        .and_then(|v| v.get("reason").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default();
    let mut cur = sleep_now();
    // Power, battery and the host's job list are read in every branch (K31 U94).
    let batt_out = bash("pmset -g batt 2>/dev/null")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    let batt: Option<String> = match batt_out {
        Ok(o) if o.status.success() => Some(String::from_utf8_lossy(&o.stdout).into_owned()),
        _ => None,
    };
    let pct = batt.as_deref().and_then(batt_pct);
    let ac = match batt.as_deref().map(|b| b.lines().next().unwrap_or("")) {
        Some(l) if l.contains("'AC Power'") => Some(true),
        Some(l) if l.contains("'Battery Power'") => Some(false),
        _ => None,
    };
    let mut jobs = 0i64;
    let rj = sk.join("running.json");
    if young(&rj, 10)
        && let Some(v) = json_file(&rj)
        && let Some(n) = crate::conf::raw(v.get("jobs").unwrap_or(&Value::Null))
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        jobs = n.parse().unwrap_or(0);
    }
    let sw = sk.join("switch.json");
    let sw_fresh = young(&sw, 10);
    let sw_on = fs::read_to_string(&sw).is_ok_and(|s| s.contains("\"switch\":\"on\""));
    let mut want = 0i32;
    let mut why: &str;
    if auto == "false" {
        why = "disabled";
    } else if !rule {
        why = "no-rule";
    } else if push {
        why = "push";
        want = cur.parse().unwrap_or(0);
    } else if quit {
        why = "quit";
    } else if !sw_fresh {
        why = "stale";
    } else if !sw_on {
        why = "off";
    } else if batt.is_none() || (pct.is_some_and(|p| p < 20) && ac != Some(true)) {
        why = "battery";
        // U77: the first cycle only records it; the next releases.
        if prev != "battery" {
            want = cur.parse().unwrap_or(0);
        }
    } else if ac != Some(false) {
        why = "on";
        want = 1;
    } else if jobs > 0 {
        why = "job";
        want = 1;
    } else {
        why = "on-battery";
    }
    let was = cur.clone();
    if auto != "false" && rule && cur != want.to_string() {
        let _ = Command::new("sudo")
            .args([
                "-n",
                "/usr/bin/pmset",
                "-a",
                "disablesleep",
                &want.to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        cur = sleep_now();
        if cur != want.to_string() {
            why = "failed";
        }
    }
    let slp = was == "1"
        && cur == "0"
        && ac == Some(false)
        && crate::bash_ok(
            "ioreg -r -k AppleClamshellState -d1 2>/dev/null | grep -q '\"AppleClamshellState\" = Yes'",
        );
    let _ = fs::create_dir_all(&sk);
    let ac_js = match ac {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    };
    let doc = format!(
        "{{\"ts\":{},\"want\":{want},\"sleepDisabled\":{},\"rule\":{rule},\"reason\":{},\"ac\":{ac_js},\"jobs\":{jobs}}}\n",
        js(&iso(now_s())),
        cur == "1",
        js(why)
    );
    let tmp = sk.join("awake.json.tmp");
    if fs::write(&tmp, &doc).is_ok() {
        let _ = fs::rename(&tmp, &awakef);
    }
    if json {
        print!("{doc}");
    } else {
        println!("disablesleep {cur} ({why})");
        if why == "no-rule" {
            println!("the sudo rule is not installed: nothing changed (see: sidekick awake rule)");
        }
    }
    if slp {
        let _ = bash("pmset sleepnow >/dev/null 2>&1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    if why == "failed" { 1 } else { 0 }
}
