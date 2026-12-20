//! `stats [<worker>] [--json]`: job time per worker from jobs.jsonl, plus the last-7-days week (U117).
use crate::node::{Ctx, entries, json_file};
use crate::{alive, bash_ok, die, iso, iso_epoch, now_s, usage};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

fn first_event<'a>(evs: &[&'a Value], name: &str) -> Option<&'a Value> {
    evs.iter()
        .copied()
        .find(|v| v.get("event").and_then(Value::as_str) == Some(name))
}

fn jobs_groups(jobs: &[Value]) -> BTreeMap<String, Vec<&Value>> {
    let mut g: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for j in jobs {
        if let Some(id) = j.get("id").and_then(Value::as_str) {
            g.entry(id.to_string()).or_default().push(j);
        }
    }
    g
}

fn read_jobs(path: &std::path::Path) -> Vec<Value> {
    let s = fs::read_to_string(path).unwrap_or_default();
    s.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v.is_object() && v.get("id").is_some_and(|id| id.is_string()))
        .collect()
}

fn jstr(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(true)) => "true".into(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => other.to_string(),
    }
}

fn ep_val(v: Option<&Value>) -> Option<i64> {
    v.and_then(Value::as_str).and_then(iso_epoch)
}

/// A truthy jq value (not null and not false).
fn truthy(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| !matches!(x, Value::Null | Value::Bool(false)))
}

fn live_ids(st: &std::path::Path) -> Vec<String> {
    entries(&st.join("running"))
        .into_iter()
        .filter(|f| f.is_file())
        .filter_map(|f| {
            let v = json_file(&f)?;
            let pid = v.get("pid").and_then(Value::as_i64).or_else(|| {
                v.get("pid")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse().ok())
            })?;
            alive(pid).then(|| {
                f.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
        })
        .collect()
}

fn active_heavy(st: &std::path::Path) -> String {
    let mut s = String::new();
    for f in entries(&st.join("heavy")) {
        if f.is_file() {
            s.push_str(&fs::read_to_string(&f).unwrap_or_default());
        }
    }
    s
}

pub(crate) fn week_json(ctx: &Ctx) -> Option<Value> {
    let now = match std::env::var("SIDEKICK_STATS_NOW")
        .ok()
        .filter(|s| !s.is_empty())
    {
        Some(v) => v.parse::<i64>().ok()?,
        None => now_s(),
    };
    let since = now - 604_800;
    let jobs = read_jobs(&ctx.st.join("jobs.jsonl"));
    let groups = jobs_groups(&jobs);
    let live = live_ids(&ctx.st);
    let mut skipped: Vec<Value> = Vec::new();
    let mut in_jobs: Vec<(f64, f64, bool, bool)> = Vec::new();
    for (id, evs) in &groups {
        let s = first_event(evs, "start");
        let e = first_event(evs, "end");
        let e_status = e.and_then(|v| v.get("status")).and_then(Value::as_str);
        let keep = s.is_some() || !matches!(e_status, Some("rejected") | Some("expired"));
        if !keep {
            continue;
        }
        let Some(sv) = s else {
            // end without start
            let t = ep_val(e.and_then(|x| x.get("ts"))).unwrap_or(0) as f64;
            if t >= since as f64 && t < now as f64 {
                let mut m = Map::new();
                m.insert("id".into(), Value::String(id.clone()));
                m.insert("reason".into(), Value::String("end without start".into()));
                skipped.push(Value::Object(m));
            }
            continue;
        };
        let a = ep_val(sv.get("ts"))? as f64;
        let b: Option<f64> = if let Some(ev) = e {
            match ev.get("durationMs") {
                Some(Value::Number(n)) => Some(a + n.as_f64()? / 1000.0),
                _ => Some(ep_val(ev.get("ts"))? as f64),
            }
        } else if live.iter().any(|x| x == id) {
            Some(now as f64)
        } else {
            None
        };
        match b {
            None => {
                if a >= since as f64 && a < now as f64 {
                    let mut m = Map::new();
                    m.insert("id".into(), Value::String(id.clone()));
                    m.insert("reason".into(), Value::String("start without end".into()));
                    skipped.push(Value::Object(m));
                }
            }
            Some(b) => {
                let lo = a.max(since as f64);
                let hi = b.min(now as f64);
                if hi > lo {
                    let auto = sv.get("auto") == Some(&Value::Bool(true));
                    in_jobs.push((lo, hi, auto, e.is_none()));
                }
            }
        }
    }
    let secs_sum: f64 = in_jobs.iter().map(|(a, b, _, _)| b - a).sum();
    let sidekick_seconds = secs_sum.floor() as i64;
    let auto_jobs = in_jobs.iter().filter(|(_, _, a, _)| *a).count();
    let jobs_count = in_jobs.len();
    let running_jobs = in_jobs.iter().filter(|(_, _, _, l)| *l).count();
    // heavy: recorded intervals and active groups
    let mut hgroups: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    let hv = fs::read_to_string(ctx.st.join("heavy.jsonl")).unwrap_or_default();
    for l in hv.split('\n') {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        let k = format!(
            "{}/{}/{}/{}",
            jstr(o.get("uid")),
            jstr(o.get("pid")),
            jstr(o.get("pgid")),
            jstr(o.get("name"))
        );
        let a = ep_val(o.get("since"))? as f64;
        let b = ep_val(o.get("until"))? as f64;
        hgroups.entry(k).or_default().push((a, b));
    }
    let act = active_heavy(&ctx.st);
    for l in act.split('\n') {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        if o.get("heavy") != Some(&Value::Bool(true)) {
            continue;
        }
        let k = format!(
            "{}/{}/{}/{}",
            jstr(o.get("uid")),
            jstr(o.get("pid")),
            jstr(o.get("pgid")),
            jstr(o.get("name"))
        );
        let a = o.get("firstHigh").and_then(Value::as_f64).unwrap_or(0.0);
        let b = o.get("lastHigh").and_then(Value::as_f64).unwrap_or(0.0);
        hgroups.entry(k).or_default().push((a, b));
    }
    let mut heavy_secs = 0.0f64;
    for (_, mut ivs) in hgroups {
        let mut clipped: Vec<(f64, f64)> = ivs
            .drain(..)
            .filter_map(|(a, b)| {
                let lo = a.max(since as f64);
                let hi = b.min(now as f64);
                (hi > lo).then_some((lo, hi))
            })
            .collect();
        clipped.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for cur in clipped {
            if let Some(last) = merged.last_mut()
                && cur.0 <= last.1
            {
                if cur.1 > last.1 {
                    last.1 = cur.1;
                }
                continue;
            }
            merged.push(cur);
        }
        heavy_secs += merged.iter().map(|(a, b)| b - a).sum::<f64>();
    }
    let host_heavy_seconds = heavy_secs.floor() as i64;
    let share = if sidekick_seconds + host_heavy_seconds == 0 {
        Value::Null
    } else {
        let tenths = (1000.0 * sidekick_seconds as f64
            / (sidekick_seconds + host_heavy_seconds) as f64)
            .floor() as i64;
        let txt = if tenths % 10 == 0 {
            (tenths / 10).to_string()
        } else {
            format!("{}.{}", tenths / 10, (tenths % 10).abs())
        };
        serde_json::from_str::<Value>(&txt).unwrap_or(Value::Null)
    };
    let mut map = Map::new();
    map.insert("since".into(), Value::String(iso(since)));
    map.insert("until".into(), Value::String(iso(now)));
    map.insert("sidekickSeconds".into(), Value::from(sidekick_seconds));
    map.insert("hostHeavySeconds".into(), Value::from(host_heavy_seconds));
    map.insert("heavyOverlapSeconds".into(), Value::from(0));
    map.insert("sharePct".into(), share);
    map.insert("autoJobs".into(), Value::from(auto_jobs));
    map.insert("jobs".into(), Value::from(jobs_count));
    map.insert("runningJobs".into(), Value::from(running_jobs));
    map.insert("skipped".into(), Value::Array(skipped));
    Some(Value::Object(map))
}

fn dur(x: i64) -> String {
    if x >= 3600 {
        format!("{}h {}m", x / 3600, (x % 3600) / 60)
    } else if x >= 60 {
        format!("{}m {}s", x / 60, x % 60)
    } else {
        format!("{x}s")
    }
}

struct Row {
    m: String,
    day: String,
    sec: f64,
    failed: bool,
    label: String,
}

fn name_of(s: Option<&Value>, e: Option<&Value>) -> String {
    if let Some(l) =
        truthy(s.and_then(|v| v.get("label"))).or_else(|| truthy(e.and_then(|v| v.get("label"))))
    {
        return match l {
            Value::String(x) => x.clone(),
            other => other.to_string(),
        };
    }
    match truthy(s.and_then(|v| v.get("cmd"))).or_else(|| truthy(e.and_then(|v| v.get("cmd")))) {
        Some(Value::String(x)) => x.chars().take(80).collect(),
        Some(other) => other.to_string().chars().take(80).collect(),
        None => String::new(),
    }
}

pub fn stats(ctx: &Ctx, args: &[String]) -> i32 {
    let mut json = false;
    let mut keep: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "-h" | "--help" => usage(),
            x if x.starts_with('-') => usage(),
            _ => {
                if ctx.widx(a).is_none() {
                    die(2, &format!("unknown worker: {a}"));
                }
                keep.push(a.clone());
            }
        }
    }
    if !bash_ok("command -v jq >/dev/null") {
        die(1, "stats needs /usr/bin/jq (macOS 15 or later)");
    }
    let jf = ctx.st.join("jobs.jsonl");
    if !jf.is_file() {
        let _ = fs::write(&jf, "");
    }
    let week = week_json(ctx);
    let jobs = read_jobs(&jf);
    let groups = jobs_groups(&jobs);
    let mut ts_strings: Vec<String> = Vec::new();
    for evs in groups.values() {
        let s = first_event(evs, "start");
        let e = first_event(evs, "end");
        let ts =
            truthy(s.and_then(|v| v.get("ts"))).or_else(|| truthy(e.and_then(|v| v.get("ts"))));
        if let Some(Value::String(x)) = ts {
            ts_strings.push(x.clone());
        }
    }
    let since = ts_strings
        .into_iter()
        .min()
        .map_or(Value::Null, Value::String);
    let mut rows: Vec<Row> = Vec::new();
    for evs in groups.values() {
        let s = first_event(evs, "start");
        let e = first_event(evs, "end");
        let Some(ev) = e else { continue };
        let m = match truthy(s.and_then(|v| v.get("machine"))).or_else(|| truthy(ev.get("machine")))
        {
            Some(Value::String(x)) => x.clone(),
            _ => String::new(),
        };
        if m.is_empty() || m == "host" || (!keep.is_empty() && !keep.iter().any(|k| k == &m)) {
            continue;
        }
        let ts = truthy(s.and_then(|v| v.get("ts"))).or_else(|| truthy(ev.get("ts")));
        let day: String = match ts {
            Some(Value::String(x)) => x.chars().take(10).collect(),
            _ => String::new(),
        };
        let sec = match ev.get("durationMs") {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) / 1000.0,
            _ => 0.0,
        };
        let failed = !matches!(
            ev.get("status").and_then(Value::as_str),
            Some("ok") | Some("rejected")
        );
        let label = name_of(s, Some(ev));
        rows.push(Row {
            m,
            day,
            sec,
            failed,
            label,
        });
    }
    let names: BTreeSet<String> = rows.iter().map(|r| r.m.clone()).collect();
    let mut workers_json: Vec<Value> = Vec::new();
    let mut text_blocks: Vec<String> = Vec::new();
    for m in &names {
        let w: Vec<&Row> = rows.iter().filter(|r| &r.m == m).collect();
        let jobs_n = w.len();
        let ok_n = w.iter().filter(|r| !r.failed).count();
        let failed_n = w.iter().filter(|r| r.failed).count();
        let seconds: i64 = w.iter().map(|r| r.sec).sum::<f64>().floor() as i64;
        let longest = w
            .iter()
            .copied()
            .reduce(|a, b| if b.sec >= a.sec { b } else { a })
            .unwrap();
        let mut days: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
        for r in &w {
            days.entry(r.day.clone()).or_default().push(r);
        }
        let days_json: Vec<Value> = days
            .iter()
            .map(|(day, list)| {
                let mut d = Map::new();
                d.insert("day".into(), Value::String(day.clone()));
                d.insert("jobs".into(), Value::from(list.len()));
                d.insert(
                    "seconds".into(),
                    Value::from(list.iter().map(|r| r.sec).sum::<f64>().floor() as i64),
                );
                d.insert(
                    "failed".into(),
                    Value::from(list.iter().filter(|r| r.failed).count()),
                );
                Value::Object(d)
            })
            .collect();
        let mut longest_map = Map::new();
        longest_map.insert("label".into(), Value::String(longest.label.clone()));
        longest_map.insert("seconds".into(), Value::from(longest.sec.floor() as i64));
        longest_map.insert("day".into(), Value::String(longest.day.clone()));
        let mut wm = Map::new();
        wm.insert("name".into(), Value::String(m.clone()));
        wm.insert("jobs".into(), Value::from(jobs_n));
        wm.insert("ok".into(), Value::from(ok_n));
        wm.insert("failed".into(), Value::from(failed_n));
        wm.insert("seconds".into(), Value::from(seconds));
        wm.insert("longest".into(), Value::Object(longest_map));
        wm.insert("days".into(), Value::Array(days_json));
        workers_json.push(Value::Object(wm));

        if !json {
            let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
            let (l_jobs, l_ok, l_failed, l_dur, l_longest) = if lang == "id" {
                (
                    "job",
                    "berhasil",
                    "gagal",
                    "durasi job di worker",
                    "terlama",
                )
            } else {
                ("jobs", "ok", "failed", "job time in the worker", "longest")
            };
            let mut block = format!(
                "{}  {} {}  {} {}  {} {}  {} {}  {} {} {} ({})",
                m,
                jobs_n,
                l_jobs,
                ok_n,
                l_ok,
                failed_n,
                l_failed,
                dur(seconds),
                l_dur,
                l_longest,
                longest.label,
                dur(longest.sec.floor() as i64),
                longest.day
            );
            for (day, list) in &days {
                let secs = list.iter().map(|r| r.sec).sum::<f64>().floor() as i64;
                let fail = list.iter().filter(|r| r.failed).count();
                block.push_str(&format!(
                    "\n  {day}  {} {l_jobs}  {}",
                    list.len(),
                    dur(secs)
                ));
                if fail > 0 {
                    block.push_str(&format!("  {fail} {l_failed}"));
                }
            }
            text_blocks.push(block);
        }
    }
    let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
    let (l_since, l_until) = if lang == "id" {
        ("sejak", "sampai")
    } else {
        ("since", "until")
    };
    let until = iso(now_s());
    if json {
        let mut top = Map::new();
        top.insert("since".into(), since);
        top.insert("until".into(), Value::String(until));
        top.insert("workers".into(), Value::Array(workers_json));
        top.insert("week".into(), week.unwrap_or(Value::Null));
        println!(
            "{}",
            serde_json::to_string_pretty(&Value::Object(top)).unwrap_or_default()
        );
        return 0;
    }
    let since_txt = since.as_str().unwrap_or("-");
    let mut out = format!("{l_since} {since_txt} · {l_until} {until}");
    for b in &text_blocks {
        out.push('\n');
        out.push_str(b);
    }
    out.push('\n');
    if let Some(w) = week {
        let (l_week, l_jobs, l_heavy, l_share, l_note) = if lang == "id" {
            (
                "7 hari terakhir",
                "job",
                "kerja berat di host",
                "bagian lewat Sidekick",
                "Detik job/kelompok hasil sampling (dua job paralel 10 menit = 20 menit): bukan waktu CPU, bukan jam dinding, bukan ukuran kepatuhan lengkap; kerja host yang pendek atau ringan tidak terlihat. (group-seconds, not CPU time, not complete)",
            )
        } else {
            (
                "last 7 days",
                "jobs",
                "heavy work on the host",
                "share through Sidekick",
                "Job/group-seconds from sampling (two parallel 10 min jobs = 20 min): not CPU time, not wall-clock, not a complete compliance measure; short or light host work is not seen.",
            )
        };
        let gs = |k: &str| w.get(k).and_then(Value::as_i64).unwrap_or(0);
        let share = match w.get("sharePct") {
            Some(Value::Null) | None => "-".to_string(),
            Some(v) => format!("{v}%"),
        };
        let ws = w.get("since").and_then(Value::as_str).unwrap_or("");
        let wu = w.get("until").and_then(Value::as_str).unwrap_or("");
        out.push('\n');
        out.push_str(&format!(
            "{l_week} {ws} - {wu}\n  Sidekick {} ({} {l_jobs}, {} auto) · {l_heavy} {} · {l_share} {share}\n  {l_note}",
            dur(gs("sidekickSeconds")),
            gs("jobs"),
            gs("autoJobs"),
            dur(gs("hostHeavySeconds"))
        ));
        out.push('\n');
    }
    print!("{out}");
    0
}
