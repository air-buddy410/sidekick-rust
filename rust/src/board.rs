//! `board [--json]` and board actions, plus the hidden `board-adaptor <source>` child (BSD §6.4, §8.5).
use crate::node::{Ctx, entries, json_file};
use crate::{day0, die, iso, iso_epoch, now_s, qnow, sql_json, truthy};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BOARD_SRCS: [&str; 10] = [
    "sidekick",
    "hermes-kanban",
    "orca",
    "hermes-chat",
    "hermes-delegation",
    "claude-code",
    "omp",
    "codex",
    "opencode",
    "antigravity",
];

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

fn norm_num(v: &Value) -> Value {
    if let Some(n) = v.as_f64() {
        if n.fract() == 0.0 && n.abs() < 9.0e15 {
            return Value::from(n as i64);
        }
        return Value::from(n);
    }
    v.clone()
}

fn jq_tostring(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => {
            let n = norm_num(v);
            match n {
                Value::Number(x) => x.to_string(),
                other => other.to_string(),
            }
        }
        _ => v.to_string(),
    }
}

fn scalar(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "null".into(),
        Some(x) => jq_tostring(x),
    }
}

fn clean_ctrl(s: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut in_ctrl = false;
    let mut n = 0usize;
    for ch in s.chars() {
        let c = (ch as u32) <= 0x1f || (ch as u32) == 0x7f;
        if c {
            if !in_ctrl {
                in_ctrl = true;
                if n < limit {
                    out.push(' ');
                    n += 1;
                }
            }
        } else {
            in_ctrl = false;
            if n < limit {
                out.push(ch);
                n += 1;
            }
        }
    }
    out
}

/// `(.field // "") | clean` — 120 chars, control runs to one space.
fn clean_field(v: Option<&Value>) -> String {
    let s = match v {
        Some(x) if truthy(x) => jq_tostring(x),
        _ => String::new(),
    };
    clean_ctrl(&s, 120)
}

/// `tostring | gsub("[[:cntrl:]]+"; " ") | .[0:limit]`
fn clean_val(v: &Value, limit: usize) -> String {
    clean_ctrl(&jq_tostring(v), limit)
}

fn alt(a: Option<&Value>, b: Value) -> Value {
    match a {
        Some(v) if truthy(v) => (*v).clone(),
        _ => b,
    }
}

fn alt_ref<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    match a {
        Some(v) if truthy(v) => Some(v),
        _ => b.filter(|v| truthy(v)),
    }
}

fn jbase(v: Option<&Value>) -> String {
    match v {
        Some(x) if truthy(x) => {
            let s = jq_tostring(x);
            s.rsplit('/').next().unwrap_or("").to_string()
        }
        _ => String::new(),
    }
}

fn strip_frac(s: &str) -> String {
    let b = s.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'.' && b[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let mut out = String::with_capacity(s.len());
            out.push_str(&s[..i]);
            out.push_str(&s[j..]);
            return out;
        }
        i += 1;
    }
    s.to_string()
}

fn ep_board(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => iso_epoch(&strip_frac(s)).map(|x| x as f64),
        _ => None,
    }
}

fn num_field(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn first_truthy_num(v: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(x) = v.get(*k)
            && truthy(x)
        {
            return x.as_f64();
        }
    }
    None
}

fn uri_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn make_card(src: &str, harness: &str, raw: &Value) -> Value {
    let g = |k: &str| raw.get(k);
    let id = format!("{src}:{}", scalar(g("id")));
    let machine = alt(g("machine"), Value::String("host".into()));
    let mut m = Map::new();
    m.insert("id".into(), Value::String(id));
    m.insert("source".into(), Value::String(src.into()));
    m.insert("harness".into(), Value::String(harness.into()));
    m.insert("agent".into(), Value::String(clean_field(g("agent"))));
    m.insert("machine".into(), machine);
    m.insert("title".into(), Value::String(clean_field(g("title"))));
    m.insert("state".into(), g("state").cloned().unwrap_or(Value::Null));
    let since = match g("t") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) => Value::String(s.clone()),
        Some(v) if v.is_number() => Value::String(iso(v.as_f64().unwrap_or(0.0).floor() as i64)),
        _ => Value::Null,
    };
    m.insert("since".into(), since);
    m.insert("reason".into(), alt(g("reason"), Value::Null));
    m.insert("exit".into(), alt(g("exit"), Value::Null));
    m.insert("open".into(), alt(g("open"), Value::Null));
    m.insert("_last".into(), alt(g("last"), Value::Null));
    m.insert("_dir".into(), alt(g("dir"), Value::Null));
    if raw.as_object().is_some_and(|o| o.contains_key("actions")) {
        for k in ["ask", "answered", "actions", "stale", "chat"] {
            m.insert(k.into(), g(k).cloned().unwrap_or(Value::Null));
        }
    }
    Value::Object(m)
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn is_exec(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn find_in_path(name: &str, path: &str) -> Option<PathBuf> {
    for d in path.split(':') {
        if d.is_empty() {
            continue;
        }
        let p = Path::new(d).join(name);
        if is_exec(&p) {
            return Some(p);
        }
    }
    None
}

fn hermes_bin() -> Option<PathBuf> {
    let prefix = match std::env::var("SIDEKICK_HERMES_PATHS") {
        Ok(v) => v,
        Err(_) => format!("{}/.local/bin:/opt/homebrew/bin:/usr/local/bin", home()),
    };
    let path = format!("{prefix}:{}", std::env::var("PATH").unwrap_or_default());
    find_in_path("hermes", &path)
}

fn hk_run(hk: &Path, args: &[&str]) -> bool {
    let mut c = crate::run::cap(Some(30), &hk.to_string_lossy());
    c.args(["kanban", "--board", "default"]);
    c.args(args);
    c.env_remove("HERMES_KANBAN_TASK");
    c.env_remove("HERMES_KANBAN_DB");
    c.env_remove("HERMES_KANBAN_BOARD");
    c.env("HERMES_KANBAN_HOME", format!("{}/.hermes", home()));
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn status_code(s: std::process::ExitStatus) -> i32 {
    s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Adaptors

fn src_sidekick(ctx: &Ctx) -> Result<Value, (i32, String)> {
    let mut run = vec![];
    for f in entries(&ctx.st.join("running")) {
        if !f.is_file() {
            continue;
        }
        let Some(v) = json_file(&f) else { continue };
        let pid = match v.get("pid") {
            Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
            Some(Value::String(s)) => s.parse().unwrap_or(0),
            _ => 0,
        };
        if crate::alive(pid) {
            run.push(v);
        }
    }
    let jobs_path = ctx.st.join("jobs.jsonl");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&jobs_path)
    {
        let _ = f.flush();
    }
    let text = std::fs::read_to_string(&jobs_path).unwrap_or_default();
    let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for l in text.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        if !ev.is_object() {
            continue;
        }
        if let Some(id) = ev.get("id").and_then(Value::as_str) {
            groups.entry(id.to_string()).or_default().push(ev);
        }
    }
    let today: String = iso(now_s()).chars().take(10).collect();
    let mut cards = vec![];
    for r in &run {
        let agent = match r.get("label") {
            Some(v) if truthy(v) => v.clone(),
            _ => r.get("cmd").cloned().unwrap_or(Value::Null),
        };
        let raw = obj(vec![
            ("id", r.get("id").cloned().unwrap_or(Value::Null)),
            ("agent", agent),
            ("title", r.get("cmd").cloned().unwrap_or(Value::Null)),
            ("machine", r.get("machine").cloned().unwrap_or(Value::Null)),
            ("state", Value::String("working".into())),
            ("t", r.get("startedAt").cloned().unwrap_or(Value::Null)),
        ]);
        cards.push(make_card("sidekick", "Sidekick", &raw));
    }
    for (id, evs) in &groups {
        let s = evs
            .iter()
            .find(|e| e.get("event").and_then(Value::as_str) == Some("start"));
        let e = evs
            .iter()
            .find(|e| e.get("event").and_then(Value::as_str) == Some("end"));
        let Some(e) = e else { continue };
        let ets = e
            .get("ts")
            .filter(|v| truthy(v))
            .and_then(Value::as_str)
            .unwrap_or("");
        if ets.chars().take(10).collect::<String>() != today {
            continue;
        }
        let status = e.get("status").and_then(Value::as_str).unwrap_or("");
        if status == "rejected" {
            continue;
        }
        let failed = !(status == "ok" || status == "rejected");
        let agent = {
            let sl = s.and_then(|x| x.get("label"));
            let el = e.get("label");
            let sc = s.and_then(|x| x.get("cmd"));
            let ec = e.get("cmd");
            let cmdval = match alt_ref(sc, ec) {
                Some(Value::String(t)) => Value::String(t.chars().take(80).collect()),
                Some(x) => Value::String(jq_tostring(x).chars().take(80).collect()),
                None => Value::String(String::new()),
            };
            alt_ref(alt_ref(sl, el), Some(&cmdval))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let stitle = match s.and_then(|x| x.get("cmd")) {
            Some(v) if truthy(v) => v.clone(),
            _ => e.get("cmd").cloned().unwrap_or(Value::Null),
        };
        let machine = match s.and_then(|x| x.get("machine")) {
            Some(v) if truthy(v) => v.clone(),
            _ => Value::String("host".into()),
        };
        let mut raw = Map::new();
        raw.insert("id".into(), Value::String(id.clone()));
        raw.insert("agent".into(), agent);
        raw.insert("title".into(), stitle);
        raw.insert("machine".into(), machine);
        raw.insert("t".into(), e.get("ts").cloned().unwrap_or(Value::Null));
        if status == "expired" {
            raw.insert("state".into(), Value::String("stuck".into()));
            raw.insert("reason".into(), Value::String("expired".into()));
            let m = e
                .get("workers")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .cloned()
                .filter(truthy)
                .unwrap_or_else(|| Value::String("host".into()));
            raw.insert("machine".into(), m);
        } else if failed {
            raw.insert("state".into(), Value::String("stuck".into()));
            raw.insert("reason".into(), Value::String("failed".into()));
            raw.insert(
                "exit".into(),
                e.get("exit").cloned().filter(truthy).unwrap_or(Value::Null),
            );
        } else {
            raw.insert("state".into(), Value::String("done".into()));
        }
        cards.push(make_card("sidekick", "Sidekick", &Value::Object(raw)));
    }
    Ok(Value::Array(cards))
}

fn hermes_dbs(home: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut cands: Vec<PathBuf> = vec![PathBuf::from(format!("{home}/.hermes/state.db"))];
    if let Ok(rd) = std::fs::read_dir(format!("{home}/.hermes/profiles")) {
        let mut profs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        profs.sort();
        for p in profs {
            cands.push(p.join("state.db"));
        }
    }
    for f in cands {
        if f.is_file() {
            out.push(f);
        }
    }
    out
}

fn kanban_subs(home: &str, now: i64) -> Value {
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    for f in hermes_dbs(home) {
        let sql = format!(
            "with w as (select session_id, timestamp from messages where id > (select max(id) from messages) - 3000),
      r as (select session_id sid from w group by session_id having max(timestamp) > {now} - 600)
      select (select substr(m.content, instr(m.content, '# Kanban task t_'), 60) from messages m where m.session_id = k.parent_session_id
        and m.role = 'user' and instr(m.content, '# Kanban task t_') > 0 order by m.id limit 1) head, count(*) n
      from sessions k join r on r.sid = k.id join sessions p on p.id = k.parent_session_id
      where k.source = 'subagent' and k.ended_at is null and p.source = 'kanban' group by k.parent_session_id"
        );
        let Ok(Value::Array(rows)) = sql_json(&f.to_string_lossy(), &sql, None) else {
            continue;
        };
        for row in rows {
            let Some(head) = row
                .get("head")
                .filter(|v| truthy(v))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let Some(rest) = head.strip_prefix("# Kanban task t_") else {
                continue;
            };
            let t: String = rest
                .chars()
                .take(32)
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                .collect();
            if t.is_empty() {
                continue;
            }
            let n = row.get("n").and_then(Value::as_f64).unwrap_or(0.0) as i64;
            *totals.entry(format!("t_{t}")).or_insert(0) += n;
        }
    }
    let mut m = Map::new();
    for (k, v) in totals {
        m.insert(k, Value::from(v));
    }
    Value::Object(m)
}

fn src_hermes_kanban(ctx: &Ctx, now: i64, day0v: i64) -> Result<Value, (i32, String)> {
    let home = home();
    let db = format!("{home}/.hermes/kanban.db");
    if !Path::new(&db).is_file() {
        return Err((3, String::new()));
    }
    let q0 = "select id, title, assignee, status, block_kind, created_at, started_at, completed_at, last_heartbeat_at,
      (select max(e.created_at) from task_events e where e.task_id = t.id and e.kind = 'blocked') blocked_at";
    let w = "from tasks t where status in ('running', 'blocked', 'scheduled') or (status = 'done' and completed_at >= $DAY0)"
        .replace("$DAY0", &day0v.to_string());
    let full = format!(
        "{q0},
      (select json_extract(e.payload, '$.reason') from task_events e where e.task_id = t.id and e.kind = 'blocked'
        order by e.id desc limit 1) ask,
      (select max(c.created_at) from task_comments c where c.task_id = t.id and c.author = 'owner') answered_at {w}"
    );
    let rows = match sql_json(&db, &full, None) {
        Ok(v) => v,
        Err(_) => match sql_json(&db, &format!("{q0} {w}"), None) {
            Ok(v) => v,
            Err(e) => return Err((1, e)),
        },
    };
    let hk = hermes_bin().is_some();
    let ks = kanban_subs(&home, now);
    let bots = crate::conf::at(&ctx.conf.v, "board.bots")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let sd: f64 = ctx
        .conf
        .get("board.staleDays")
        .and_then(|s| s.parse().ok())
        .unwrap_or(7.0);
    let rows = rows.as_array().cloned().unwrap_or_default();
    let mut cards = vec![];
    for row in &rows {
        let status = row.get("status").and_then(Value::as_str).unwrap_or("");
        let block_kind = row.get("block_kind").and_then(Value::as_str).unwrap_or("");
        let assignee = row.get("assignee").cloned().unwrap_or(Value::Null);
        let idv = row.get("id").cloned().unwrap_or(Value::Null);
        let id_text = scalar(Some(&idv));
        let answered_at = num_field(row, "answered_at");
        let blocked_at = num_field(row, "blocked_at");
        let ans = answered_at.is_some_and(|a| a >= blocked_at.unwrap_or(0.0));
        let act: Vec<Value> = if !hk || status != "blocked" {
            vec![]
        } else if block_kind == "needs_input" {
            if ans {
                vec![
                    Value::String("resume".into()),
                    Value::String("close".into()),
                ]
            } else {
                vec![
                    Value::String("answer".into()),
                    Value::String("close".into()),
                ]
            }
        } else {
            vec![
                Value::String("resume".into()),
                Value::String("close".into()),
            ]
        };
        let ask = if status == "blocked" {
            match row.get("ask") {
                Some(v) if !v.is_null() => Value::String(clean_val(v, 1000)),
                _ => Value::Null,
            }
        } else {
            Value::Null
        };
        let answered = if status == "blocked" {
            Value::Bool(ans)
        } else {
            Value::Null
        };
        let base_t = blocked_at
            .or_else(|| num_field(row, "created_at"))
            .unwrap_or(0.0);
        let stale = !act.is_empty() && (now as f64) - base_t > sd * 86400.0;
        let bot = assignee
            .as_str()
            .and_then(|a| bots.get(a))
            .filter(|v| truthy(v))
            .map(jq_tostring);
        let chat = match bot {
            Some(b) => Value::String(format!("https://t.me/{b}?text={}%20", uri_enc(&id_text))),
            None => Value::Null,
        };
        let state;
        let reason: Option<&str>;
        let t: Option<f64>;
        if status == "blocked" {
            if block_kind == "needs_input" {
                state = "decide";
                reason = Some("needs_input");
            } else {
                state = "stuck";
                reason = Some("blocked");
            }
            t = first_truthy_num(row, &["blocked_at", "started_at", "created_at"]);
        } else if status == "running" {
            let h = first_truthy_num(row, &["last_heartbeat_at", "started_at", "created_at"])
                .unwrap_or(0.0);
            if (now as f64) - h > 600.0 {
                state = "stuck";
                reason = Some("silent");
                t = Some(h);
            } else {
                state = "working";
                reason = None;
                t = first_truthy_num(row, &["started_at", "created_at"]);
            }
        } else if status == "scheduled" {
            state = "working";
            reason = Some("scheduled");
            t = first_truthy_num(row, &["created_at", "started_at"]);
        } else {
            state = "done";
            reason = None;
            t = first_truthy_num(row, &["completed_at"]);
        }
        let mut raw = Map::new();
        raw.insert("id".into(), idv.clone());
        raw.insert(
            "title".into(),
            row.get("title").cloned().unwrap_or(Value::Null),
        );
        raw.insert("agent".into(), assignee.clone());
        raw.insert(
            "open".into(),
            Value::Array(vec![
                Value::String("hermes".into()),
                Value::String("kanban".into()),
                Value::String("show".into()),
                idv,
            ]),
        );
        raw.insert("actions".into(), Value::Array(act));
        raw.insert("ask".into(), ask);
        raw.insert("answered".into(), answered);
        raw.insert("stale".into(), Value::Bool(stale));
        raw.insert("chat".into(), chat);
        raw.insert("state".into(), Value::String(state.into()));
        if let Some(r) = reason {
            raw.insert("reason".into(), Value::String(r.into()));
        }
        raw.insert(
            "t".into(),
            t.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        let mut card = make_card("hermes-kanban", "Hermes", &Value::Object(raw));
        if let Some(n) = ks.get(&id_text).and_then(Value::as_i64)
            && n > 0
            && let Some(o) = card.as_object_mut()
        {
            o.insert("subs".into(), Value::from(n));
        }
        cards.push(card);
    }
    Ok(Value::Array(cards))
}

fn src_orca(day0v: i64) -> Result<Value, (i32, String)> {
    let path = std::env::var("PATH").unwrap_or_default();
    if find_in_path("orca", &path).is_none() {
        return Err((3, String::new()));
    }
    let out = Command::new("orca")
        .args(["agent", "list", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) => return Err((1, e.to_string())),
    };
    if !out.status.success() {
        let se = String::from_utf8_lossy(&out.stderr);
        let last = se.lines().rev().find(|l| !l.is_empty()).unwrap_or("");
        return Err((1, last.to_string()));
    }
    let v: Value = match serde_json::from_str(&String::from_utf8_lossy(&out.stdout)) {
        Ok(v) => v,
        Err(e) => return Err((1, e.to_string())),
    };
    if v.get("ok") != Some(&Value::Bool(true)) {
        return Err((1, "orca answered ok:false".into()));
    }
    let agents = v
        .pointer("/result/agents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut cards = vec![];
    for a in agents {
        if !a.is_object() {
            continue;
        }
        let u = a.get("updatedAt").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let st = a.get("state").and_then(Value::as_str).unwrap_or("");
        let (state, reason): (&str, Option<&str>) = if st == "working" {
            ("working", None)
        } else if st == "waiting" || st == "blocked" {
            ("decide", Some("needs_input"))
        } else if st == "done" && u >= day0v as f64 {
            ("done", None)
        } else {
            continue;
        };
        let wid = a.get("worktreeId");
        let dir = match wid {
            Some(v) if truthy(v) => {
                let s = jq_tostring(v);
                s.split("::").nth(1).map(|x| Value::String(x.to_string()))
            }
            _ => None,
        };
        let open = match wid {
            Some(v) if truthy(v) => Value::Array(vec![
                Value::String("orca".into()),
                Value::String("worktree".into()),
                Value::String("activate".into()),
                Value::String("--worktree".into()),
                Value::String(format!("id:{}", jq_tostring(v))),
            ]),
            _ => Value::Null,
        };
        let machine = match a.get("hostId") {
            Some(Value::String(h)) if h == "local" => Value::String("host".into()),
            Some(v) => v.clone(),
            None => Value::Null,
        };
        let mut raw = Map::new();
        raw.insert(
            "id".into(),
            a.get("orcaSessionId").cloned().unwrap_or(Value::Null),
        );
        raw.insert(
            "agent".into(),
            a.get("agent").cloned().unwrap_or(Value::Null),
        );
        raw.insert(
            "title".into(),
            a.get("title").cloned().unwrap_or(Value::Null),
        );
        raw.insert("machine".into(), machine);
        raw.insert("t".into(), norm_num(&Value::from(u)));
        if let Some(d) = dir {
            raw.insert("dir".into(), d);
        }
        raw.insert("open".into(), open);
        raw.insert("state".into(), Value::String(state.into()));
        if let Some(r) = reason {
            raw.insert("reason".into(), Value::String(r.into()));
        }
        cards.push(make_card("orca", "Orca", &Value::Object(raw)));
    }
    Ok(Value::Array(cards))
}

fn src_hermes_chat(now: i64) -> Result<Value, (i32, String)> {
    let home = home();
    let dbs = hermes_dbs(&home);
    if dbs.is_empty() {
        return Err((3, String::new()));
    }
    let mut cards = vec![];
    for f in dbs {
        let p = if f == Path::new(&format!("{home}/.hermes/state.db")) {
            "default".to_string()
        } else {
            f.parent()
                .and_then(|x| x.file_name())
                .map(|x| x.to_string_lossy().into_owned())
                .unwrap_or_else(|| "default".into())
        };
        let sql = format!(
            "with w as (select id, session_id, role, tool_calls, tool_call_id, timestamp from messages
        where id > (select max(id) from messages) - 3000),
      asks as (select a.session_id sid, a.timestamp ts, json_extract(c.value, '$.id') cid from w a,
        json_each(case when json_valid(a.tool_calls) then a.tool_calls else '[]' end) c
        where a.role = 'assistant' and a.tool_calls like '%clarify%' and json_extract(c.value, '$.function.name') = 'clarify'),
      open_asks as (select sid, min(ts) ts from asks
        where not exists (select 1 from w r where r.session_id = asks.sid and r.tool_call_id = asks.cid) group by sid),
      recent as (select session_id sid, max(timestamp) last from w group by session_id having last > {now} - 600),
      subs as (select k.parent_session_id sid, count(*) n from sessions k join recent r on r.sid = k.id
        where k.source = 'subagent' and k.ended_at is null group by k.parent_session_id)
      select s.id, coalesce(s.title, s.display_name, s.source) title, s.started_at, r.last, o.ts ask, b.n subs
      from sessions s left join recent r on r.sid = s.id left join open_asks o on o.sid = s.id left join subs b on b.sid = s.id
      where (r.sid is not null or o.sid is not null or b.sid is not null) and s.ended_at is null
        and s.source not in ('kanban', 'subagent', 'cron', 'tool')"
        );
        let rows = match sql_json(&f.to_string_lossy(), &sql, None) {
            Ok(Value::Array(a)) => a,
            Ok(_) => vec![],
            Err(_) => {
                eprintln!("profile {p}: state.db unreadable");
                continue;
            }
        };
        for r in rows {
            if !r.is_object() {
                continue;
            }
            let ask = r.get("ask").filter(|v| truthy(v));
            let mut raw = Map::new();
            raw.insert(
                "id".into(),
                Value::String(format!("{p}/{}", scalar(r.get("id")))),
            );
            raw.insert("agent".into(), Value::String(p.clone()));
            raw.insert(
                "title".into(),
                r.get("title").cloned().unwrap_or(Value::Null),
            );
            if let Some(a) = ask {
                raw.insert("state".into(), Value::String("decide".into()));
                raw.insert("reason".into(), Value::String("needs_input".into()));
                raw.insert("t".into(), a.clone());
            } else {
                raw.insert("state".into(), Value::String("working".into()));
                raw.insert(
                    "t".into(),
                    r.get("started_at").cloned().unwrap_or(Value::Null),
                );
                raw.insert("last".into(), r.get("last").cloned().unwrap_or(Value::Null));
            }
            let mut card = make_card("hermes-chat", "Hermes", &Value::Object(raw));
            if let Some(n) = r.get("subs").and_then(Value::as_f64)
                && n > 0.0
                && let Some(o) = card.as_object_mut()
            {
                o.insert("subs".into(), norm_num(&Value::from(n)));
            }
            cards.push(card);
        }
    }
    Ok(Value::Array(cards))
}

fn delegation_roots(home: &str) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let def = PathBuf::from(format!("{home}/.hermes/cache/delegation/live"));
    if def.is_dir() {
        out.push(("default".to_string(), def));
    }
    if let Ok(rd) = std::fs::read_dir(format!("{home}/.hermes/profiles")) {
        let mut profs: Vec<(String, PathBuf)> = rd
            .flatten()
            .filter_map(|e| {
                let live = e.path().join("cache/delegation/live");
                live.is_dir()
                    .then(|| (e.file_name().to_string_lossy().into_owned(), live))
            })
            .collect();
        profs.sort_by(|a, b| a.0.cmp(&b.0));
        out.extend(profs);
    }
    out
}

fn read_prefix(path: &Path, cap: usize) -> String {
    let Ok(f) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut buf = Vec::new();
    let _ = f.take(cap as u64).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

fn read_tail(path: &Path, cap: usize) -> String {
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(cap as u64);
    if start > 0 && f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::new();
    let _ = f.take(cap as u64).read_to_end(&mut buf);
    let mut s = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        match s.find('\n') {
            Some(i) => s = s[i + 1..].to_string(),
            None => s.clear(),
        }
    }
    if !s.is_empty() && !s.ends_with('\n') {
        match s.rfind('\n') {
            Some(i) => s.truncate(i + 1),
            None => s.clear(),
        }
    }
    s
}

/// `HH:MM:SS <kind><padding>| <text>` from Hermes `live_log.py`.
fn parse_log_line(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    if b.len() < 11
        || !(b[0].is_ascii_digit()
            && b[1].is_ascii_digit()
            && b[2] == b':'
            && b[3].is_ascii_digit()
            && b[4].is_ascii_digit()
            && b[5] == b':'
            && b[6].is_ascii_digit()
            && b[7].is_ascii_digit()
            && b[8] == b' ')
    {
        return None;
    }
    let (kind, text) = line[9..].split_once('|')?;
    let kind = kind.trim();
    if !matches!(
        kind,
        "user" | "start" | "tool" | "result" | "assistant" | "think" | "final"
    ) {
        return None;
    }
    Some((kind, text.trim_start()))
}

fn marker_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(i) = text[from..].find(marker) {
        let idx = from + i;
        if idx == 0 || text.as_bytes()[idx - 1].is_ascii_whitespace() {
            return Some(&text[idx + marker.len()..]);
        }
        from = idx + marker.len();
    }
    None
}

fn delegation_tool(kind: &str, text: &str) -> Option<String> {
    let raw = match kind {
        "tool" => {
            let rest = text.strip_prefix("-> ")?;
            let end = rest
                .find(|c: char| c == '(' || c.is_whitespace())
                .unwrap_or(rest.len());
            &rest[..end]
        }
        "result" => text.split_whitespace().next()?,
        other => other,
    };
    let cleaned = clean_ctrl(raw, 40);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn header_value(head: &str, key: &str) -> Option<String> {
    head.lines().find_map(|l| {
        l.strip_prefix(key)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

fn local_ts(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let o = Command::new("date")
        .args(["-j", "-f", "%Y-%m-%d %H:%M:%S", s, "+%s"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}

fn src_hermes_delegation(now: i64, day0v: i64) -> Result<Value, (i32, String)> {
    let home = home();
    let roots = delegation_roots(&home);
    if roots.is_empty() {
        return Err((3, String::new()));
    }
    let mut cards = vec![];
    for (profile, root) in roots {
        let mut delegs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        delegs.sort();
        for dir in delegs {
            let deleg_id = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let manifest = std::fs::read_to_string(dir.join("manifest.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let manifest_started = manifest
                .as_ref()
                .and_then(|m| m.get("started"))
                .and_then(Value::as_str)
                .map(String::from);
            let mut goals: BTreeMap<i64, String> = BTreeMap::new();
            if let Some(tasks) = manifest
                .as_ref()
                .and_then(|m| m.get("tasks"))
                .and_then(Value::as_array)
            {
                for (pos, t) in tasks.iter().enumerate() {
                    let idx = t.get("index").and_then(Value::as_i64).unwrap_or(pos as i64);
                    if let Some(goal) = t.get("goal").and_then(Value::as_str) {
                        goals.insert(idx, goal.to_string());
                    }
                }
            }
            let mut logs: Vec<(i64, PathBuf)> = std::fs::read_dir(&dir)
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| {
                            let p = e.path();
                            if !p.is_file() {
                                return None;
                            }
                            let name = e.file_name();
                            let name = name.to_string_lossy();
                            let num = name.strip_prefix("task-")?.strip_suffix(".log")?;
                            let idx = num.parse::<i64>().ok()?;
                            (idx >= 0 && idx.to_string() == num).then_some((idx, p))
                        })
                        .collect()
                })
                .unwrap_or_default();
            logs.sort_by_key(|(i, _)| *i);
            for (index, log_path) in logs {
                let Some(mtime) = mtime_s(&log_path) else {
                    continue;
                };
                let head = read_prefix(&log_path, 8192);
                let title = goals
                    .get(&index)
                    .filter(|g| !g.trim().is_empty())
                    .cloned()
                    .or_else(|| header_value(&head, "goal:"))
                    .unwrap_or_default();
                let tail = read_tail(&log_path, 65536);
                let mut has_final = false;
                let mut status = String::new();
                let mut final_summary: Option<String> = None;
                let mut final_error: Option<String> = None;
                let mut last_line: Option<(&str, &str)> = None;
                for line in tail.lines() {
                    let Some((kind, text)) = parse_log_line(line) else {
                        continue;
                    };
                    last_line = Some((kind, text));
                    if kind != "final" {
                        continue;
                    }
                    has_final = true;
                    let mut words = text.split_whitespace();
                    let first = words.next().unwrap_or("");
                    let tok = if first == "end" {
                        words.next().unwrap_or("")
                    } else {
                        first
                    };
                    if let Some(w) = tok.strip_prefix("status=") {
                        status = w.to_string();
                    }
                    if let Some(s) = marker_after(text, "summary: ") {
                        final_summary = Some(s.to_string());
                    }
                    if let Some(e) = marker_after(text, "error: ") {
                        final_error = Some(e.to_string());
                    }
                }
                let mut summary: Option<String> = None;
                let mut reason: Option<&str> = None;
                let state;
                let since;
                if has_final {
                    let completed = status == "completed";
                    if completed && mtime < day0v {
                        continue;
                    }
                    state = if completed { "done" } else { "stuck" };
                    if !completed {
                        reason = Some("failed");
                    }
                    since = Some(mtime);
                    summary = final_summary.or(final_error).and_then(|s| {
                        let s: String = s.chars().take(400).collect();
                        (!s.trim().is_empty()).then_some(s)
                    });
                } else if now - mtime > 600 {
                    state = "stuck";
                    reason = Some("silent");
                    since = Some(mtime);
                } else {
                    state = "working";
                    since = header_value(&head, "started:")
                        .and_then(|s| local_ts(&s))
                        .or_else(|| manifest_started.as_deref().and_then(local_ts));
                }
                let tool = last_line.and_then(|(k, t)| delegation_tool(k, t));
                let mut raw = Map::new();
                raw.insert(
                    "id".into(),
                    Value::String(format!("{profile}:{deleg_id}/{index}")),
                );
                raw.insert("agent".into(), Value::String(profile.clone()));
                raw.insert("machine".into(), Value::String("host".into()));
                raw.insert("title".into(), Value::String(title));
                raw.insert("state".into(), Value::String(state.into()));
                raw.insert("t".into(), since.map(Value::from).unwrap_or(Value::Null));
                if let Some(r) = reason {
                    raw.insert("reason".into(), Value::String(r.into()));
                }
                raw.insert(
                    "open".into(),
                    Value::Array(vec![
                        Value::String("open".into()),
                        Value::String("-t".into()),
                        Value::String(log_path.to_string_lossy().into_owned()),
                    ]),
                );
                let mut card =
                    make_card("hermes-delegation", "Hermes subagent", &Value::Object(raw));
                if let Some(o) = card.as_object_mut() {
                    o.insert("lastAt".into(), Value::String(iso(mtime)));
                    if let Some(t) = tool {
                        o.insert("tool".into(), Value::String(t));
                    }
                    if let Some(s) = summary {
                        o.insert("summary".into(), Value::String(s));
                    }
                }
                cards.push(card);
            }
        }
    }
    Ok(Value::Array(cards))
}

fn mtime_s(p: &Path) -> Option<i64> {
    std::fs::metadata(p)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

fn walk_files(dir: &Path, max_depth: usize, pred: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    fn rec(
        dir: &Path,
        depth: usize,
        max: usize,
        pred: &dyn Fn(&Path) -> bool,
        out: &mut Vec<PathBuf>,
    ) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut ents: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        ents.sort();
        for p in ents {
            if p.is_dir() {
                if depth < max {
                    rec(&p, depth + 1, max, pred, out);
                }
            } else if depth <= max && pred(&p) {
                out.push(p);
            }
        }
    }
    let mut out = vec![];
    rec(dir, 1, max_depth, pred, &mut out);
    out
}

fn fresh_file(p: &Path, max_age: i64) -> bool {
    mtime_s(p).is_some_and(|m| now_s() - m < max_age)
}

fn claude_projects_dirs(ctx: &Ctx) -> Vec<PathBuf> {
    let h = home();
    let home_dir = PathBuf::from(&h);
    let mut cands: Vec<PathBuf> = vec![home_dir.join(".claude/projects")];
    if let Ok(rd) = std::fs::read_dir(&home_dir) {
        let mut ents: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        ents.sort();
        for p in ents {
            if p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(".claude"))
            {
                cands.push(p.join("projects"));
            }
        }
    }
    if let Some(mut cdir) = ctx.conf.get("quota.claudeConfigDir") {
        if let Some(rest) = cdir.strip_prefix("~/") {
            cdir = format!("{h}/{rest}");
        }
        while cdir.ends_with('/') {
            cdir.pop();
        }
        if !cdir.is_empty() {
            cands.push(PathBuf::from(cdir).join("projects"));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for p in cands {
        if !p.is_dir() {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(&p) else {
            continue;
        };
        if seen.insert(real.clone()) {
            out.push(real);
        }
    }
    out
}

fn src_claude_code(ctx: &Ctx, day0v: i64) -> Result<Value, (i32, String)> {
    let dirs = claude_projects_dirs(ctx);
    if dirs.is_empty() {
        return Err((3, String::new()));
    }
    let mut files = vec![];
    for d in &dirs {
        files.extend(walk_files(d, 2, &|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".jsonl"))
                && p.parent().is_some_and(|par| par != d.as_path())
                && fresh_file(p, 86400)
        }));
    }
    let mut cards = vec![];
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let tail: &[&str] = if lines.len() > 400 {
            &lines[lines.len() - 400..]
        } else {
            &lines
        };
        let r: Vec<Value> = tail
            .iter()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v.is_object())
            .collect();
        let m: Vec<&Value> = r
            .iter()
            .filter(|v| {
                matches!(
                    v.get("type").and_then(Value::as_str),
                    Some("assistant") | Some("user")
                )
            })
            .collect();
        let Some(l) = m.last() else { continue };
        let title: Option<Value> = r
            .iter()
            .filter_map(|v| v.get("customTitle"))
            .rfind(|v| truthy(v))
            .cloned();
        let mut res: Vec<Value> = vec![];
        for msg in &m {
            if msg.get("type").and_then(Value::as_str) != Some("user") {
                continue;
            }
            let Some(content) = msg
                .get("message")
                .and_then(|x| x.get("content"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            for item in content {
                if item.get("type").and_then(Value::as_str) == Some("tool_result")
                    && let Some(id) = item.get("tool_use_id")
                {
                    res.push(id.clone());
                }
            }
        }
        let mut ask: Option<Value> = None;
        for msg in &m {
            if msg.get("type").and_then(Value::as_str) != Some("assistant") {
                continue;
            }
            let Some(content) = msg
                .get("message")
                .and_then(|x| x.get("content"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            for item in content {
                if item.get("type").and_then(Value::as_str) == Some("tool_use")
                    && item.get("name").and_then(Value::as_str) == Some("AskUserQuestion")
                {
                    let id = item.get("id").cloned().unwrap_or(Value::Null);
                    if !res.iter().any(|x| x == &id) {
                        ask = msg.get("timestamp").cloned();
                        break;
                    }
                }
            }
            if ask.is_some() {
                break;
            }
        }
        let lt = ep_board(l.get("timestamp"));
        let (state, reason, t): (&str, Option<&str>, Option<f64>) = if let Some(ts) = &ask {
            ("decide", Some("needs_input"), ep_board(Some(ts)))
        } else {
            let stop = l
                .get("message")
                .and_then(|x| x.get("stop_reason"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let stop_done = l.get("type").and_then(Value::as_str) == Some("assistant")
                && matches!(stop, "end_turn" | "stop_sequence" | "max_tokens");
            if stop_done {
                if lt.is_some_and(|x| x >= day0v as f64) {
                    ("done", None, lt)
                } else {
                    continue;
                }
            } else {
                ("working", None, lt)
            }
        };
        let fbase = f
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .trim_end_matches(".jsonl")
            .to_string();
        let idv = match l.get("sessionId") {
            Some(v) if truthy(v) => v.clone(),
            _ => Value::String(fbase),
        };
        let cwd = l.get("cwd");
        let agent = jbase(cwd);
        let titlev = match &title {
            Some(v) if truthy(v) => v.clone(),
            _ => Value::String(agent.clone()),
        };
        let mut raw = Map::new();
        raw.insert("id".into(), idv);
        raw.insert("agent".into(), Value::String(agent));
        raw.insert("title".into(), titlev);
        raw.insert("dir".into(), cwd.cloned().unwrap_or(Value::Null));
        raw.insert(
            "last".into(),
            lt.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert(
            "t".into(),
            t.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert("state".into(), Value::String(state.into()));
        if let Some(r) = reason {
            raw.insert("reason".into(), Value::String(r.into()));
        }
        cards.push(make_card("claude-code", "Claude Code", &Value::Object(raw)));
    }
    Ok(Value::Array(cards))
}

fn omp_subs(dir: &Path) -> usize {
    if !dir.is_dir() {
        return 0;
    }
    let files = walk_files(dir, 100, &|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".jsonl") && n != "changes.jsonl")
    });
    let mut n = 0;
    for f in files {
        if !fresh_file(&f, 600) {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let last = text.lines().last().unwrap_or("");
        let terminal = serde_json::from_str::<Value>(last)
            .ok()
            .filter(Value::is_object)
            .is_some_and(|v| {
                if v.get("customType").and_then(Value::as_str) == Some("session_exit") {
                    return true;
                }
                v.get("type").and_then(Value::as_str) == Some("message")
                    && v.get("message")
                        .and_then(|m| m.get("role"))
                        .and_then(Value::as_str)
                        == Some("assistant")
                    && matches!(
                        v.get("message")
                            .and_then(|m| m.get("stopReason"))
                            .and_then(Value::as_str),
                        Some("stop") | Some("aborted") | Some("error") | Some("length")
                    )
            });
        if !terminal {
            n += 1;
        }
    }
    n
}

fn src_omp(day0v: i64) -> Result<Value, (i32, String)> {
    let d = PathBuf::from(format!("{}/.omp/agent/sessions", home()));
    if !d.is_dir() {
        return Err((3, String::new()));
    }
    let files = walk_files(&d, 2, &|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".jsonl"))
            && p.parent().is_some_and(|par| par != d)
            && fresh_file(p, 86400)
    });
    let mut cards = vec![];
    for f in files {
        let n = omp_subs(Path::new(
            &f.to_string_lossy().trim_end_matches(".jsonl").to_string(),
        ));
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let mut sel: Vec<&str> = vec![];
        sel.extend(lines.iter().take(2));
        let start = lines.len().saturating_sub(300);
        sel.extend(&lines[start..]);
        let r: Vec<Value> = sel
            .iter()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v.is_object())
            .collect();
        let Some(s) = r
            .iter()
            .find(|v| v.get("type").and_then(Value::as_str) == Some("session"))
        else {
            continue;
        };
        let title: Option<Value> = r
            .iter()
            .filter(|v| v.get("type").and_then(Value::as_str) == Some("title"))
            .filter_map(|v| v.get("title").cloned())
            .rfind(|v| v != &Value::String(String::new()));
        let Some(l) = r
            .iter()
            .rev()
            .find(|v| v.get("type").and_then(Value::as_str) == Some("message"))
        else {
            continue;
        };
        let lt = ep_board(l.get("timestamp"));
        let stop = l
            .get("message")
            .and_then(|m| m.get("role"))
            .and_then(Value::as_str)
            == Some("assistant")
            && matches!(
                l.get("message")
                    .and_then(|m| m.get("stopReason"))
                    .and_then(Value::as_str),
                Some("stop") | Some("aborted") | Some("error") | Some("length")
            );
        let state = if stop {
            if lt.is_some_and(|x| x >= day0v as f64) {
                "done"
            } else {
                continue;
            }
        } else {
            "working"
        };
        let cwd = s.get("cwd");
        let agent = jbase(cwd);
        let titlev = match &title {
            Some(v) if truthy(v) => v.clone(),
            _ => Value::String(agent.clone()),
        };
        let mut raw = Map::new();
        raw.insert("id".into(), s.get("id").cloned().unwrap_or(Value::Null));
        raw.insert("agent".into(), Value::String(agent));
        raw.insert("title".into(), titlev);
        raw.insert("dir".into(), cwd.cloned().unwrap_or(Value::Null));
        raw.insert(
            "last".into(),
            lt.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert(
            "t".into(),
            lt.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert("state".into(), Value::String(state.into()));
        let mut card = make_card("omp", "omp", &Value::Object(raw));
        if n > 0
            && let Some(o) = card.as_object_mut()
        {
            o.insert("subs".into(), Value::from(n));
        }
        cards.push(card);
    }
    Ok(Value::Array(cards))
}

fn src_codex(day0v: i64) -> Result<Value, (i32, String)> {
    let cx = match std::env::var("CODEX_HOME") {
        Ok(v) if !v.is_empty() => v,
        _ => format!("{}/.codex", home()),
    };
    let d = PathBuf::from(format!("{cx}/sessions"));
    if !d.is_dir() {
        return Err((3, String::new()));
    }
    let files = walk_files(&d, 100, &|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl"))
            && fresh_file(p, 86400)
    });
    let mut cards = vec![];
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let mut sel: Vec<&str> = vec![];
        if let Some(first) = lines.first() {
            sel.push(first);
        }
        let start = lines.len().saturating_sub(400);
        sel.extend(&lines[start..]);
        let r: Vec<Value> = sel
            .iter()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v.is_object())
            .collect();
        let Some(s) = r
            .iter()
            .find(|v| v.get("type").and_then(Value::as_str) == Some("session_meta"))
            .and_then(|v| v.get("payload"))
            .filter(|v| !v.is_null())
        else {
            continue;
        };
        let k = r.iter().rev().find(|v| {
            v.get("type").and_then(Value::as_str) == Some("event_msg")
                && matches!(
                    v.get("payload")
                        .and_then(|p| p.get("type"))
                        .and_then(Value::as_str),
                    Some("task_started") | Some("task_complete")
                )
        });
        let u = r.iter().rev().find_map(|v| {
            (v.get("type").and_then(Value::as_str) == Some("event_msg")
                && v.get("payload")
                    .and_then(|p| p.get("type"))
                    .and_then(Value::as_str)
                    == Some("user_message"))
            .then(|| v.get("payload").and_then(|p| p.get("message")).cloned())
            .flatten()
        });
        let lt = r.last().and_then(|v| ep_board(v.get("timestamp")));
        let kind = k
            .and_then(|v| v.get("payload"))
            .and_then(|p| p.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let state = if kind == "task_started" {
            "working"
        } else if lt.is_some_and(|x| x >= day0v as f64) {
            "done"
        } else {
            continue;
        };
        let cwd = s.get("cwd");
        let agent = jbase(cwd);
        let titlev = match u {
            Some(v) if truthy(&v) => v,
            _ => Value::String(agent.clone()),
        };
        let mut raw = Map::new();
        raw.insert("id".into(), s.get("id").cloned().unwrap_or(Value::Null));
        raw.insert("agent".into(), Value::String(agent));
        raw.insert("title".into(), titlev);
        raw.insert("dir".into(), cwd.cloned().unwrap_or(Value::Null));
        raw.insert(
            "last".into(),
            lt.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert(
            "t".into(),
            lt.map(|x| norm_num(&Value::from(x))).unwrap_or(Value::Null),
        );
        raw.insert("state".into(), Value::String(state.into()));
        cards.push(make_card("codex", "Codex", &Value::Object(raw)));
    }
    Ok(Value::Array(cards))
}

fn src_opencode(now: i64, day0v: i64) -> Result<Value, (i32, String)> {
    let xdg = match std::env::var("XDG_DATA_HOME") {
        Ok(v) if !v.is_empty() => v,
        _ => format!("{}/.local/share", home()),
    };
    let db = format!("{xdg}/opencode/opencode.db");
    if !Path::new(&db).is_file() {
        return Err((3, String::new()));
    }
    let sql = format!(
        "select s.id, s.title, s.directory, s.time_updated,
      (select json_extract(m.data, '$.role') || '|' || coalesce(json_extract(m.data, '$.finish'), '') from message m
        where m.session_id = s.id order by m.time_created desc limit 1) last,
      (select min(p.time_created) from part p where p.session_id = s.id and p.data like '%\"question\"%'
        and json_extract(p.data, '$.tool') = 'question' and json_extract(p.data, '$.state.status') = 'running') ask
    from session s where s.parent_id is null and s.time_archived is null and s.time_updated > {}",
        (now - 86400) * 1000
    );
    let rows = match sql_json(&db, &sql, None) {
        Ok(Value::Array(a)) => a,
        Ok(_) => vec![],
        Err(e) => return Err((1, e)),
    };
    let mut cards = vec![];
    for row in rows {
        if !row.is_object() {
            continue;
        }
        let u = row
            .get("time_updated")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            / 1000.0;
        let uval = norm_num(&Value::from(u));
        let x = match row.get("last") {
            Some(v) if truthy(v) => jq_tostring(v),
            _ => String::new(),
        };
        let ask = row.get("ask").filter(|v| truthy(v)).cloned();
        let (state, reason, t): (&str, Option<&str>, Value) = if let Some(a) = &ask {
            let t = norm_num(&Value::from(a.as_f64().unwrap_or(0.0) / 1000.0));
            ("decide", Some("needs_input"), t)
        } else if x.starts_with("assistant|") && x != "assistant|tool-calls" && x != "assistant|" {
            if u >= day0v as f64 {
                ("done", None, uval.clone())
            } else {
                continue;
            }
        } else {
            ("working", None, uval.clone())
        };
        let dir = row.get("directory").cloned().unwrap_or(Value::Null);
        let mut raw = Map::new();
        raw.insert("id".into(), row.get("id").cloned().unwrap_or(Value::Null));
        raw.insert(
            "title".into(),
            row.get("title").cloned().unwrap_or(Value::Null),
        );
        raw.insert("agent".into(), Value::String(jbase(Some(&dir))));
        raw.insert("dir".into(), dir.clone());
        raw.insert("last".into(), uval);
        raw.insert("t".into(), t);
        if truthy(&dir) {
            raw.insert("dir".into(), dir);
        }
        raw.insert("state".into(), Value::String(state.into()));
        if let Some(r) = reason {
            raw.insert("reason".into(), Value::String(r.into()));
        }
        cards.push(make_card("opencode", "OpenCode", &Value::Object(raw)));
    }
    Ok(Value::Array(cards))
}

fn src_antigravity(now: i64, day0v: i64) -> Result<Value, (i32, String)> {
    let d = PathBuf::from(format!("{}/.gemini/antigravity-cli/conversations", home()));
    if !d.is_dir() {
        return Err((3, String::new()));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&d)
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let mut cards = vec![];
    for f in files {
        if !f.is_file() {
            continue;
        }
        let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !fname.ends_with(".db") {
            continue;
        }
        let Some(mut m) = mtime_s(&f) else { continue };
        if now_s() - m >= 86400 {
            continue;
        }
        if let Some(w) = mtime_s(Path::new(&format!("{}-wal", f.to_string_lossy())))
            && w > m
        {
            m = w;
        }
        let id = fname.trim_end_matches(".db");
        let (state, t): (&str, i64) = if now - m < 600 {
            ("working", m)
        } else if m >= day0v {
            ("done", m)
        } else {
            continue;
        };
        let id8: String = id.chars().take(8).collect();
        let raw = obj(vec![
            ("id", Value::String(id.to_string())),
            ("agent", Value::String("antigravity".into())),
            ("title", Value::String(format!("Conversation {id8}"))),
            ("t", Value::from(t)),
            ("state", Value::String(state.into())),
        ]);
        cards.push(make_card("antigravity", "Antigravity", &raw));
    }
    Ok(Value::Array(cards))
}

fn hermes_alias(home: &str, profile: &str) -> String {
    let f = if profile == "default" {
        format!("{home}/.hermes/profile.yaml")
    } else {
        format!("{home}/.hermes/profiles/{profile}/profile.yaml")
    };
    let Ok(text) = std::fs::read_to_string(&f) else {
        return profile.to_string();
    };
    let mut active = false;
    let mut found: Option<String> = None;
    for line in text.lines() {
        if !active {
            if line.contains("hermes-bots:") {
                active = true;
            }
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') {
            break;
        }
        let t = line.trim_start_matches(' ');
        if let Some(rest) = t.strip_prefix("title:") {
            found = Some(rest.trim_start_matches(' ').to_string());
            break;
        }
    }
    match found {
        Some(a) if !a.is_empty() => a,
        _ => profile.to_string(),
    }
}

fn hermes_sessions(now: i64) -> Value {
    let home = home();
    let root = format!("{home}/.hermes");
    let Ok(root_canon) = std::fs::canonicalize(&root) else {
        return Value::Array(vec![]);
    };
    let mut cands: Vec<PathBuf> = vec![PathBuf::from(format!("{root}/state.db"))];
    if let Ok(rd) = std::fs::read_dir(format!("{root}/profiles")) {
        let mut profs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        profs.sort();
        for p in profs {
            cands.push(p.join("state.db"));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut dbs: Vec<(String, PathBuf)> = vec![];
    for f in cands {
        if !f.is_file() {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(&f) else {
            continue;
        };
        if !seen.insert(real.clone()) {
            continue;
        }
        let parent = real.parent().unwrap_or(Path::new(""));
        let name = if parent == root_canon.as_path() {
            "default".to_string()
        } else {
            parent
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "default".into())
        };
        dbs.push((name, real));
    }
    let sql = format!(
        "select nullif(s.title, '') title, s.message_count,
      coalesce(s.last_activity_at, s.started_at) last, nullif(coalesce(s.display_name, ''), '') chat,
      coalesce(s.chat_type, '') kind
    from sessions s where s.source = 'telegram' and s.ended_at is null
      and coalesce(s.archived, 0) = 0 and coalesce(s.hidden, 0) = 0
      and s.message_count > 300
      and coalesce(s.last_activity_at, s.started_at) between {now} - 172800 and {now}
    order by s.message_count desc"
    );
    let mut all: Vec<Value> = vec![];
    for (p, f) in dbs {
        let a = hermes_alias(&home, &p);
        let Ok(Value::Array(rows)) = sql_json(&f.to_string_lossy(), &sql, Some(1500)) else {
            continue;
        };
        for r in rows {
            if !r.is_object() {
                continue;
            }
            let chat = match r.get("chat") {
                Some(v) if truthy(v) => clean_val(v, 120),
                _ => String::new(),
            };
            let raw_kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
            let kind = match raw_kind {
                "group" | "supergroup" => "group",
                "dm" | "private" => "dm",
                _ => "",
            };
            let title = match r.get("title") {
                Some(v) if truthy(v) => clean_val(v, 120),
                _ => String::new(),
            };
            let last = r.get("last").and_then(Value::as_f64).unwrap_or(0.0);
            let m = obj(vec![
                ("profile", Value::String(p.clone())),
                ("alias", Value::String(a.clone())),
                ("chat", Value::String(chat)),
                ("kind", Value::String(kind.into())),
                ("title", Value::String(title)),
                (
                    "messages",
                    r.get("message_count").cloned().unwrap_or(Value::Null),
                ),
                ("link", Value::Null),
                ("since", Value::String(iso(last.floor() as i64))),
            ]);
            all.push(m);
        }
    }
    all.sort_by(|a, b| {
        let ma = a.get("messages").and_then(Value::as_f64).unwrap_or(0.0);
        let mb = b.get("messages").and_then(Value::as_f64).unwrap_or(0.0);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });
    Value::Array(all)
}

fn adaptor_result(ctx: &Ctx, name: &str) -> Result<Value, (i32, String)> {
    let now = qnow();
    let d0 = day0();
    match name {
        "sidekick" => src_sidekick(ctx),
        "hermes-kanban" => src_hermes_kanban(ctx, now, d0),
        "orca" => src_orca(d0),
        "hermes-chat" => src_hermes_chat(now),
        "hermes-delegation" => src_hermes_delegation(now, d0),
        "claude-code" => src_claude_code(ctx, d0),
        "omp" => src_omp(d0),
        "codex" => src_codex(d0),
        "opencode" => src_opencode(now, d0),
        "antigravity" => src_antigravity(now, d0),
        _ => Err((2, format!("unknown board source: {name}"))),
    }
}

/// Hidden child: one adaptor, stdout the JSON array, stderr the error line; rc 3 = not on this Mac.
pub fn adaptor(ctx: &Ctx, args: &[String]) -> i32 {
    let name = args.first().map(String::as_str).unwrap_or("");
    match adaptor_result(ctx, name) {
        Ok(v) => {
            println!("{v}");
            0
        }
        Err((code, msg)) => {
            if !msg.is_empty() {
                eprintln!("{msg}");
            }
            code
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Board actions

fn kq(home: &str, sql: &str) -> String {
    let db = format!("{home}/.hermes/kanban.db");
    match sql_json(&db, sql, None) {
        Ok(Value::Array(rows)) => rows
            .first()
            .and_then(Value::as_object)
            .and_then(|o| o.values().next())
            .filter(|v| truthy(v))
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => jq_tostring(other),
            })
            .unwrap_or_default(),
        Ok(_) => String::new(),
        Err(e) => {
            eprintln!("{e}");
            String::new()
        }
    }
}

fn board_done(
    ctx: &Ctx,
    action: &str,
    id: &str,
    result: &str,
    json: &str,
    rc: i32,
    chars: usize,
) -> i32 {
    let via = std::env::var("SIDEKICK_VIA")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "cli".into());
    let actor = std::env::var("SIDEKICK_ACTOR")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "local".into());
    let line = obj(vec![
        ("ts", Value::String(iso(now_s()))),
        ("via", Value::String(via)),
        ("actor", Value::String(actor)),
        ("action", Value::String(action.into())),
        ("id", Value::String(id.into())),
        ("result", Value::String(result.into())),
        ("chars", Value::from(chars as i64)),
    ]);
    let path = ctx.st.join("actions.jsonl");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "{line}");
    }
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    if json == "--json" {
        let o = obj(vec![
            ("id", Value::String(id.into())),
            ("action", Value::String(action.into())),
            ("result", Value::String(result.into())),
        ]);
        println!("{o}");
    } else {
        println!("{id}: {result}");
    }
    rc
}

fn board_act(ctx: &Ctx, args: &[String]) -> i32 {
    let a = args.first().map(String::as_str).unwrap_or("");
    let id = args.get(1).map(String::as_str).unwrap_or("");
    let json = args.get(2).map(String::as_str).unwrap_or("");
    let valid_id = id.strip_prefix("hermes-kanban:").is_some_and(|r| {
        r.strip_prefix("t_").is_some_and(|t| {
            (1..=32).contains(&t.len())
                && t.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    });
    if !valid_id {
        die(
            2,
            &format!("board {a}: id must look like hermes-kanban:t_abc123"),
        );
    }
    if ctx.conf.role != "host" {
        die(2, &format!("board {a} runs on the host only"));
    }
    let t = id.trim_start_matches("hermes-kanban:");
    let mut text = String::new();
    if a != "resume" {
        let mut buf = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut buf);
        let s = String::from_utf8_lossy(&buf);
        let filtered: String = s
            .chars()
            .filter(|c| {
                let x = *c as u32;
                !(x <= 0x08 || (0x0b..=0x1f).contains(&x) || x == 0x7f)
            })
            .collect();
        let lines: Vec<String> = filtered
            .split('\n')
            .map(|l| {
                l.trim_matches(|c: char| {
                    c == ' ' || c == '\t' || c == '\r' || c == '\u{0b}' || c == '\u{0c}'
                })
                .to_string()
            })
            .collect();
        let joined = lines.join("\n");
        text = joined.trim_end_matches('\n').to_string();
        if a == "answer" && text.is_empty() {
            die(2, "board answer: the answer is empty");
        }
        if text.chars().count() > 2000 {
            die(
                2,
                &format!("board {a}: text is longer than 2000 characters"),
            );
        }
    }
    let home = home();
    let Some(hk) = hermes_bin() else {
        return board_done(ctx, a, id, "no-hermes", json, 1, 0);
    };
    let st = kq(&home, &format!("select status from tasks where id = '{t}'"));
    if st != "blocked" {
        return board_done(ctx, a, id, "changed", json, 4, 0);
    }
    let kind = kq(
        &home,
        &format!("select coalesce(block_kind, '') from tasks where id = '{t}'"),
    );
    let ans = kq(
        &home,
        &format!(
            "select count(*) from task_comments c where c.task_id = '{t}' and c.author = 'owner' and c.created_at >=
    coalesce((select max(e.created_at) from task_events e where e.task_id = '{t}' and e.kind = 'blocked'), 0)"
        ),
    );
    match a {
        "answer" => {
            if !(kind == "needs_input" && ans == "0") {
                return board_done(ctx, a, id, "changed", json, 4, 0);
            }
        }
        "resume" => {
            if !(kind != "needs_input" || ans != "0") {
                return board_done(ctx, a, id, "changed", json, 4, 0);
            }
        }
        "close" => {
            let children = kq(
                &home,
                &format!(
                    "select count(*) from task_links l join tasks c on c.id = l.child_id where l.parent_id = '{t}'
             and c.status not in ('done', 'archived')"
                ),
            );
            if children != "0" {
                return board_done(ctx, a, id, "children", json, 4, 0);
            }
        }
        _ => {}
    }
    if !text.is_empty()
        && !hk_run(
            &hk,
            &["comment", "--author", "owner", "--", t, text.as_str()],
        )
    {
        return board_done(ctx, a, id, "failed", json, 1, 0);
    }
    if a == "close" {
        let _ = hk_run(&hk, &["archive", "--", t]);
    } else {
        let _ = hk_run(&hk, &["unblock", "--", t]);
    }
    let st = kq(&home, &format!("select status from tasks where id = '{t}'"));
    let (res, rc) = if a == "close" {
        if st == "archived" {
            ("closed", 0)
        } else if !text.is_empty() {
            ("partial", 1)
        } else {
            ("failed", 1)
        }
    } else if st == "ready" || st == "todo" {
        (if st == "ready" { "ready" } else { "todo" }, 0)
    } else if !text.is_empty() {
        ("partial", 1)
    } else {
        ("failed", 1)
    };
    board_done(ctx, a, id, res, json, rc, text.chars().count())
}

// ---------------------------------------------------------------------------------------------
// Board JSON

fn dk(kind: &str) -> String {
    let l = kind.to_ascii_lowercase();
    if l.contains("studio") {
        "studio".into()
    } else if l.contains("book") {
        "laptop".into()
    } else {
        "mini".into()
    }
}

fn jq_str(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(Value::Null)
}

fn slice120(v: Option<&Value>) -> Value {
    let s = match v {
        Some(x) if truthy(x) => match x {
            Value::String(t) => t.chars().take(120).collect(),
            other => jq_tostring(other).chars().take(120).collect(),
        },
        _ => String::new(),
    };
    Value::String(s)
}

fn job_entry(j: &Value) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), jq_str(j.get("id")));
    m.insert("label".into(), jq_str(j.get("label")));
    m.insert("cmd".into(), slice120(j.get("cmd")));
    m.insert("since".into(), jq_str(j.get("startedAt")));
    m.insert("kind".into(), jq_str(j.get("kind")));
    if j.get("auto").is_some_and(truthy) {
        m.insert("auto".into(), Value::Bool(true));
    }
    Value::Object(m)
}

fn build_mh(status_text: &str) -> Value {
    let Ok(st) = serde_json::from_str::<Value>(status_text) else {
        return obj(vec![
            ("host", Value::Null),
            ("workers", Value::Array(vec![])),
            ("queue", Value::Array(vec![])),
            ("machinesAt", Value::Null),
            ("machines", Value::Array(vec![])),
        ]);
    };
    if !st.is_object() {
        return obj(vec![
            ("host", Value::Null),
            ("workers", Value::Array(vec![])),
            ("queue", Value::Array(vec![])),
            ("machinesAt", Value::Null),
            ("machines", Value::Array(vec![])),
        ]);
    }
    let host_raw = st.get("host").filter(|v| truthy(v));
    let host = match host_raw {
        Some(h) => {
            let kindv = h.get("kind").filter(|v| truthy(v));
            obj(vec![
                (
                    "title",
                    Value::String(kindv.map(jq_tostring).unwrap_or_else(|| "Host".into())),
                ),
                (
                    "kind",
                    Value::String(dk(&kindv.map(jq_tostring).unwrap_or_default())),
                ),
            ])
        }
        None => Value::Null,
    };
    let mut workers_out = vec![];
    let mut machines = vec![];
    let jobs_all: Vec<Value> = st
        .get("jobs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let jobs_for = |m: &str| -> Value {
        let list: Vec<Value> = jobs_all
            .iter()
            .filter(|j| {
                let machine = j
                    .get("machine")
                    .filter(|v| truthy(v))
                    .and_then(Value::as_str)
                    .unwrap_or("host");
                machine == m
            })
            .map(job_entry)
            .collect();
        Value::Array(list)
    };
    let sw = st
        .get("workers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for w in &sw {
        if !w.is_object() {
            continue;
        }
        let namev = jq_str(w.get("name"));
        let kindv = w.get("kind").filter(|v| truthy(v));
        let titlev = kindv.cloned().unwrap_or_else(|| namev.clone());
        let kind = dk(&titlev
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| jq_tostring(&titlev)));
        let up = if w.get("switch").and_then(Value::as_str) == Some("on") {
            "up"
        } else if w.get("reason").and_then(Value::as_str) == Some("manual") {
            "off"
        } else {
            "down"
        };
        workers_out.push(obj(vec![
            ("name", namev.clone()),
            ("title", titlev.clone()),
            ("kind", Value::String(kind.clone())),
            ("switch", jq_str(w.get("switch"))),
            ("reason", jq_str(w.get("reason"))),
            ("path", jq_str(w.get("path"))),
            ("busy", jq_str(w.get("busy"))),
            ("running", jq_str(w.get("running"))),
            ("maxJobs", jq_str(w.get("maxJobs"))),
            ("waiting", jq_str(w.get("waiting"))),
            ("up", Value::String(up.into())),
        ]));
        machines.push(obj(vec![
            ("name", namev.clone()),
            ("title", titlev.clone()),
            ("kind", Value::String(kind)),
            ("role", Value::String("worker".into())),
            ("up", Value::String(up.into())),
            ("switch", jq_str(w.get("switch"))),
            ("reason", jq_str(w.get("reason"))),
            ("path", jq_str(w.get("path"))),
            ("latencyMs", jq_str(w.get("latencyMs"))),
            ("iface", jq_str(w.get("iface"))),
            ("since", jq_str(w.get("since"))),
            ("load", jq_str(w.get("load"))),
            ("cpuPct", jq_str(w.get("cpuPct"))),
            ("memFreePct", jq_str(w.get("memFreePct"))),
            ("running", jq_str(w.get("running"))),
            ("maxJobs", jq_str(w.get("maxJobs"))),
            ("waiting", jq_str(w.get("waiting"))),
            (
                "jobs",
                jobs_for(
                    &namev
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| jq_tostring(&namev)),
                ),
            ),
            ("heavy", Value::Array(vec![])),
        ]));
    }
    let hd = st
        .get("host")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let mut host_machine = Map::new();
    let hkindv = hd.get("kind").filter(|v| truthy(v));
    host_machine.insert("name".into(), Value::String("host".into()));
    host_machine.insert(
        "title".into(),
        Value::String(hkindv.map(jq_tostring).unwrap_or_else(|| "Host".into())),
    );
    host_machine.insert(
        "kind".into(),
        Value::String(dk(&hkindv.map(jq_tostring).unwrap_or_default())),
    );
    host_machine.insert("role".into(), Value::String("host".into()));
    host_machine.insert("up".into(), Value::String("up".into()));
    for k in ["switch", "reason", "path", "latencyMs", "iface", "since"] {
        host_machine.insert(k.into(), Value::Null);
    }
    for k in ["load", "cpuPct", "memFreePct"] {
        host_machine.insert(k.into(), jq_str(hd.get(k)));
    }
    for k in ["running", "maxJobs", "waiting"] {
        host_machine.insert(k.into(), Value::Null);
    }
    host_machine.insert("jobs".into(), jobs_for("host"));
    host_machine.insert("heavy".into(), Value::Array(vec![]));
    machines.insert(0, Value::Object(host_machine));
    let queue = match st.get("queue") {
        Some(v) if truthy(v) => v.clone(),
        _ => Value::Array(vec![]),
    };
    obj(vec![
        ("host", host),
        ("workers", Value::Array(workers_out)),
        ("queue", queue),
        ("machinesAt", jq_str(st.get("ts"))),
        ("machines", Value::Array(machines)),
    ])
}

fn val_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    fn rank(v: &Value) -> u8 {
        match v {
            Value::Null => 0,
            Value::Bool(_) => 1,
            Value::Number(_) => 2,
            Value::String(_) => 3,
            Value::Array(_) => 4,
            Value::Object(_) => 5,
        }
    }
    let (ra, rb) = (rank(a), rank(b));
    if ra != rb {
        return ra.cmp(&rb);
    }
    match (a, b) {
        (Value::Null, Value::Null) => std::cmp::Ordering::Equal,
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        (Value::Number(x), Value::Number(y)) => x
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&y.as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal),
        (Value::String(x), Value::String(y)) => x.cmp(y),
        _ => a.to_string().cmp(&b.to_string()),
    }
}

fn private_file(path: &Path) -> Option<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .ok()
}

/// SIGTERM the adaptor's group, wait briefly, then SIGKILL the group and reap.
fn stop_group(child: &mut std::process::Child, pid: u32) {
    // SAFETY: negative pid signals the process group started for this adaptor.
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(200) {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    // SAFETY: kill remaining group members, including grandchildren still ignoring SIGTERM.
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
    let _ = child.wait();
}

struct SourceDoc {
    name: String,
    ok: bool,
    error: Option<String>,
    cards: Vec<Value>,
}

fn run_adaptors(to_raw: &str, to_secs: f64) -> Vec<SourceDoc> {
    let exe = std::env::current_exe().unwrap_or_else(|_| "sidekick".into());
    let tmp = std::env::temp_dir().join(format!(
        "sidekick-board-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&tmp);
    struct Job {
        child: Option<std::process::Child>,
        pid: u32,
        out: PathBuf,
        err: PathBuf,
        rc: Option<i32>,
        timed_out: bool,
    }
    let mut jobs: Vec<(String, Job)> = vec![];
    for name in BOARD_SRCS {
        let out = tmp.join(format!("{name}.out"));
        let err = tmp.join(format!("{name}.err"));
        let of = private_file(&out);
        let ef = private_file(&err);
        let child = match (of, ef) {
            (Some(of), Some(ef)) => Command::new(&exe)
                .args(["board-adaptor", name])
                .stdin(Stdio::null())
                .stdout(Stdio::from(of))
                .stderr(Stdio::from(ef))
                .process_group(0)
                .spawn()
                .ok(),
            _ => None,
        };
        let (child, pid) = match child {
            Some(c) => {
                let pid = c.id();
                (Some(c), pid)
            }
            None => (None, 0),
        };
        jobs.push((
            name.to_string(),
            Job {
                child,
                pid,
                out,
                err,
                rc: if pid == 0 { Some(1) } else { None },
                timed_out: false,
            },
        ));
    }
    let start = Instant::now();
    let deadline = Duration::from_secs_f64(if to_secs.is_finite() && to_secs >= 0.0 {
        to_secs
    } else {
        5.0
    });
    loop {
        let mut all_done = true;
        for (_, j) in jobs.iter_mut() {
            if j.rc.is_some() {
                continue;
            }
            if let Some(c) = j.child.as_mut() {
                match c.try_wait() {
                    Ok(Some(st)) => {
                        j.rc = Some(status_code(st));
                        j.child = None;
                    }
                    Ok(None) => all_done = false,
                    Err(_) => {
                        j.rc = Some(1);
                        j.child = None;
                    }
                }
            }
        }
        if all_done {
            break;
        }
        if start.elapsed() >= deadline {
            for (_, j) in jobs.iter_mut() {
                if j.rc.is_some() {
                    continue;
                }
                if let Some(c) = j.child.as_mut() {
                    stop_group(c, j.pid);
                }
                j.rc = Some(124);
                j.timed_out = true;
                j.child = None;
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut docs = vec![];
    for (name, mut j) in jobs {
        let rc0 = match j.rc {
            Some(r) => r,
            None => {
                if let Some(c) = j.child.as_mut() {
                    stop_group(c, j.pid);
                }
                124
            }
        };
        if rc0 == 3 && !j.timed_out {
            let _ = std::fs::remove_file(&j.out);
            let _ = std::fs::remove_file(&j.err);
            continue;
        }
        let err_text = std::fs::read_to_string(&j.err).unwrap_or_default();
        let mut err = err_text
            .lines()
            .rev()
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .to_string();
        if j.timed_out || rc0 == 124 {
            err = format!("timed out after {to_raw} s");
        }
        let mut rc = rc0;
        let mut cards: Vec<Value> = vec![];
        if rc == 0 {
            let out_text = std::fs::read_to_string(&j.out).unwrap_or_default();
            match serde_json::from_str::<Value>(&out_text) {
                Ok(Value::Array(a)) => cards = a,
                _ => {
                    rc = 1;
                    err = "adaptor output is not a JSON array".into();
                }
            }
        }
        let error = if err.is_empty() {
            None
        } else {
            Some(err.chars().take(200).collect::<String>())
        };
        let _ = std::fs::remove_file(&j.out);
        let _ = std::fs::remove_file(&j.err);
        docs.push(SourceDoc {
            name,
            ok: rc == 0,
            error,
            cards,
        });
    }
    let _ = std::fs::remove_dir_all(&tmp);
    docs
}

fn prev_since(ctx: &Ctx) -> std::collections::HashMap<String, Value> {
    let mut out = std::collections::HashMap::new();
    let Some(v) = json_file(&ctx.st.join("board.json")) else {
        return out;
    };
    let Some(srcs) = v.get("sources").and_then(Value::as_array) else {
        return out;
    };
    for s in srcs {
        if s.get("ok") == Some(&Value::Bool(false))
            && let Some(since) = s.get("since")
            && !since.is_null()
            && let Some(name) = s.get("name").and_then(Value::as_str)
        {
            out.insert(name.to_string(), since.clone());
        }
    }
    out
}

pub fn board(ctx: &Ctx, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("answer") | Some("resume") | Some("close") => return board_act(ctx, args),
        Some("--json") | None | Some("") => {}
        _ => crate::usage(),
    }
    let now = qnow();
    let status_json = if ctx.conf.role == "host" {
        let exe = std::env::current_exe().unwrap_or_else(|_| "sidekick".into());
        Command::new(exe)
            .args(["status", "--json"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let out = board_doc(ctx, &status_json, now);
    println!("{out}");
    0
}

/// The board document for one status reading (watch fills usage/quota/heavy on top).
pub fn board_doc(ctx: &Ctx, status_json: &str, now: i64) -> Value {
    let mh = build_mh(status_json);
    let sess = if ctx.conf.role == "host" {
        hermes_sessions(now)
    } else {
        Value::Array(vec![])
    };
    let to_raw = std::env::var("SIDEKICK_BOARD_TIMEOUT")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "5".into());
    let to_secs: f64 = to_raw.parse().unwrap_or(5.0);
    let docs = run_adaptors(&to_raw, to_secs);
    // cards in source order
    let mut all_cards: Vec<Value> = vec![];
    for d in &docs {
        all_cards.extend(d.cards.iter().cloned());
    }
    let od_dirs: Vec<String> = all_cards
        .iter()
        .filter(|c| {
            c.get("source").and_then(Value::as_str) == Some("orca")
                && c.get("state").and_then(Value::as_str) != Some("done")
        })
        .filter_map(|c| c.get("_dir").and_then(Value::as_str).map(String::from))
        .collect();
    let sb: Vec<(String, f64)> = all_cards
        .iter()
        .filter(|c| {
            c.get("source").and_then(Value::as_str) != Some("orca")
                && c.get("subs").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                && c.get("_dir").is_some_and(Value::is_string)
        })
        .filter_map(|c| {
            Some((
                c.get("_dir").and_then(Value::as_str)?.to_string(),
                c.get("subs").and_then(Value::as_f64)?,
            ))
        })
        .collect();
    let ex: Vec<String> = ctx.conf.list("board.exclude");
    let mut cards: Vec<Value> = vec![];
    for c in &all_cards {
        let source = c.get("source").and_then(Value::as_str).unwrap_or("");
        let agent = c.get("agent").and_then(Value::as_str).unwrap_or("");
        if matches!(source, "claude-code" | "omp" | "codex" | "opencode")
            && c.get("_dir")
                .and_then(Value::as_str)
                .is_some_and(|d| od_dirs.iter().any(|x| x == d))
        {
            continue;
        }
        if ex
            .iter()
            .any(|x| x == source || x == &format!("{source}:{agent}"))
        {
            continue;
        }
        let mut c = c.clone();
        if source == "orca"
            && c.get("state").and_then(Value::as_str) != Some("done")
            && let Some(d) = c.get("_dir").and_then(Value::as_str).map(String::from)
        {
            let total: f64 = sb.iter().filter(|(dd, _)| dd == &d).map(|(_, n)| *n).sum();
            let any = sb.iter().any(|(dd, _)| dd == &d);
            if any
                && total > 0.0
                && let Some(o) = c.as_object_mut()
            {
                o.insert("subs".into(), norm_num(&Value::from(total)));
            }
        }
        let subs_zero = c.get("subs").and_then(Value::as_f64).unwrap_or(0.0) == 0.0;
        let last = c
            .get("_last")
            .filter(|v| !v.is_null())
            .and_then(Value::as_f64);
        if c.get("state").and_then(Value::as_str) == Some("working")
            && let Some(l) = last
            && (now as f64) - l > 7200.0
            && subs_zero
            && let Some(o) = c.as_object_mut()
        {
            o.insert("state".into(), Value::String("stuck".into()));
            o.insert("reason".into(), Value::String("silent".into()));
        }
        if let Some(o) = c.as_object_mut() {
            o.shift_remove("_last");
            o.shift_remove("_dir");
        }
        cards.push(c);
    }
    let mut decide: Vec<Value> = cards
        .iter()
        .filter(|c| c.get("state").and_then(Value::as_str) == Some("decide"))
        .cloned()
        .collect();
    decide.sort_by(|a, b| {
        let ka = a.get("since").unwrap_or(&Value::Null);
        let kb = b.get("since").unwrap_or(&Value::Null);
        val_cmp(ka, kb)
    });
    let mut ordered = decide;
    for st in ["working", "done", "stuck"] {
        let mut group: Vec<Value> = cards
            .iter()
            .filter(|c| c.get("state").and_then(Value::as_str) == Some(st))
            .cloned()
            .collect();
        group.sort_by(|a, b| {
            let ka = a.get("since").unwrap_or(&Value::Null);
            let kb = b.get("since").unwrap_or(&Value::Null);
            val_cmp(ka, kb)
        });
        group.reverse();
        ordered.extend(group);
    }
    let ts = iso(now);
    let prev = prev_since(ctx);
    let sources: Vec<Value> = docs
        .iter()
        .map(|d| {
            let count = ordered
                .iter()
                .filter(|c| c.get("source").and_then(Value::as_str) == Some(d.name.as_str()))
                .count();
            let since = if d.ok {
                Value::Null
            } else {
                prev.get(&d.name)
                    .cloned()
                    .unwrap_or_else(|| Value::String(ts.clone()))
            };
            obj(vec![
                ("name", Value::String(d.name.clone())),
                ("ok", Value::Bool(d.ok)),
                (
                    "error",
                    d.error.clone().map(Value::String).unwrap_or(Value::Null),
                ),
                ("cards", Value::from(count as i64)),
                ("since", since),
            ])
        })
        .collect();
    let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
    let stale_days: i64 = ctx
        .conf
        .get("board.staleDays")
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);
    obj(vec![
        ("ts", Value::String(ts)),
        ("lang", Value::String(lang)),
        ("staleDays", Value::from(stale_days)),
        ("waitMinutes", Value::from(ctx.qmin())),
        ("host", mh.get("host").cloned().unwrap_or(Value::Null)),
        ("sessions", sess),
        ("sources", Value::Array(sources)),
        ("cards", Value::Array(ordered)),
        (
            "workers",
            mh.get("workers").cloned().unwrap_or(Value::Array(vec![])),
        ),
        (
            "queue",
            mh.get("queue").cloned().unwrap_or(Value::Array(vec![])),
        ),
        (
            "machinesAt",
            mh.get("machinesAt").cloned().unwrap_or(Value::Null),
        ),
        (
            "machines",
            mh.get("machines").cloned().unwrap_or(Value::Array(vec![])),
        ),
    ])
}
