//! `quota [--json] [--keychain] | quota set openrouter`: model quota from the CLI logins on this Mac (BSD 9.2).
//! Tokens live in this process's memory and go to curl/security on stdin only.
use crate::node::{Ctx, conf_paths};
use crate::{die, iso, iso_epoch, qnow, truthy};
use serde_json::{Map, Value};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

const QSRCS: [&str; 4] = ["codex", "claude", "openrouter", "antigravity"];
const KC: &str = "io.github.sidekick";
const CC_KC: &str = "Claude Code-credentials";

fn cq(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn env_url(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn qapi(n: &str) -> String {
    match n {
        "codex" => format!(
            "{}/wham/usage",
            env_url("SIDEKICK_QUOTA_API_CODEX")
                .unwrap_or_else(|| "https://chatgpt.com/backend-api".into())
        ),
        "claude" => format!(
            "{}/api/oauth/usage",
            env_url("SIDEKICK_QUOTA_API_CLAUDE")
                .unwrap_or_else(|| "https://api.anthropic.com".into())
        ),
        "openrouter" => format!(
            "{}/api/v1/key",
            env_url("SIDEKICK_QUOTA_API_OPENROUTER")
                .unwrap_or_else(|| "https://openrouter.ai".into())
        ),
        _ => format!(
            "{}/v1internal:retrieveUserQuota",
            env_url("SIDEKICK_QUOTA_API_ANTIGRAVITY")
                .unwrap_or_else(|| "https://cloudcode-pa.googleapis.com".into())
        ),
    }
}

fn ep(s: &str) -> Option<i64> {
    iso_epoch(s)
}

fn num_value(v: &Value) -> Value {
    if let Some(n) = v.as_f64() {
        if n.fract() == 0.0 && n.abs() < 9.0e15 {
            return Value::from(n as i64);
        }
        return Value::from(n);
    }
    v.clone()
}

fn scalar_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "null".into(),
        Some(x) => x.to_string(),
    }
}

fn read_key_line(prompt: &str) -> String {
    // SAFETY: isatty only reads the descriptor's terminal flag.
    let tty = unsafe { libc::isatty(0) } == 1;
    if tty {
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
    }
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    let line = s.split('\n').next().unwrap_or("").to_string();
    if tty {
        eprintln!();
    }
    line
}

fn security_present(service: &str, account: Option<&str>) -> bool {
    let mut c = Command::new("security");
    c.args(["find-generic-password", "-s", service]);
    if let Some(a) = account {
        c.args(["-a", a]);
    }
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn security_get(service: &str, account: Option<&str>) -> Option<String> {
    let mut c = Command::new("security");
    c.args(["find-generic-password", "-s", service]);
    if let Some(a) = account {
        c.args(["-a", a]);
    }
    c.arg("-w")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim_end_matches('\n')
                .to_string()
        })
}

fn security_put(service: &str, account: &str, secret: &str) -> bool {
    let input = format!("add-generic-password -U -s {service} -a {account} -w {secret}\n");
    let mut c = match Command::new("security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = c.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    c.wait().is_ok_and(|s| s.success())
}

fn sha8(s: &str) -> String {
    let mut c = match Command::new("shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    if let Some(mut stdin) = c.stdin.take() {
        let _ = stdin.write_all(s.as_bytes());
    }
    c.wait_with_output()
        .map(|o| String::from_utf8_lossy(&o.stdout).chars().take(8).collect())
        .unwrap_or_default()
}

fn fetch(post: bool, url: &str, headers: &[String], data: Option<&str>) -> (i32, String, String) {
    let mut input = format!("url = {}\n", cq(url));
    for h in headers {
        input.push_str(&format!("header = {}\n", cq(h)));
    }
    if let Some(d) = data {
        input.push_str(&format!("data = {}\n", cq(d)));
    }
    input.push_str("write-out = \"\\n%{http_code}\"\n");
    let mut c = crate::run::cap(Some(10), "curl");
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
    let _ = post;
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

struct Parsed {
    plan: Value,
    limited: Value,
    windows: Vec<Value>,
    credits: Value,
}

fn window(name: String, used: Value, reset: Value) -> Value {
    let mut o = Map::new();
    o.insert("name".into(), Value::String(name));
    o.insert("usedPct".into(), used);
    o.insert("resetAt".into(), reset);
    Value::Object(o)
}

fn sort_windows(ws: &mut [Value]) {
    ws.sort_by(|a, b| {
        let k = |w: &Value| {
            let n = w.get("name").and_then(Value::as_str).unwrap_or("");
            (n != "5h", n != "7d", n.to_string())
        };
        k(a).cmp(&k(b))
    });
}

fn num_or_err(v: Option<&Value>) -> Result<Value, ()> {
    match v {
        Some(x) if x.is_number() => Ok(num_value(x)),
        _ => Err(()),
    }
}

fn parse_codex(body: &Value) -> Result<Parsed, ()> {
    let r = body.get("rate_limit").filter(|v| v.is_object()).ok_or(())?;
    let plan = match body.get("plan_type") {
        Some(Value::String(s)) => Value::String(s.clone()),
        _ => Value::Null,
    };
    let limited = match r.get("limit_reached") {
        Some(Value::Bool(b)) => Value::Bool(*b),
        _ => Value::Null,
    };
    let mut windows = vec![];
    for k in ["primary_window", "secondary_window"] {
        let w = match r.get(k) {
            Some(v) if !v.is_null() => v,
            _ => continue,
        };
        let used = num_or_err(w.get("used_percent"))?;
        let lws = match w.get("limit_window_seconds") {
            Some(x) if x.is_number() => x.as_f64().unwrap_or(0.0),
            _ => return Err(()),
        };
        let name = if lws == 18000.0 {
            "5h".to_string()
        } else if lws == 604800.0 {
            "7d".to_string()
        } else {
            format!("{}h", (lws / 3600.0).floor() as i64)
        };
        let reset = match w.get("reset_at") {
            Some(x) if x.is_number() => {
                Value::String(iso(x.as_f64().unwrap_or(0.0).floor() as i64))
            }
            _ => Value::Null,
        };
        windows.push(window(name, used, reset));
    }
    let credits = match body.get("credits").and_then(|c| c.get("balance")) {
        Some(Value::String(s)) => s.trim().parse::<f64>().ok().map(|n| {
            let mut o = Map::new();
            o.insert("balance".into(), num_value(&Value::from(n)));
            Value::Object(o)
        }),
        Some(Value::Number(n)) => {
            let mut o = Map::new();
            o.insert("balance".into(), num_value(&Value::Number(n.clone())));
            Some(Value::Object(o))
        }
        _ => None,
    }
    .unwrap_or(Value::Null);
    Ok(Parsed {
        plan,
        limited,
        windows,
        credits,
    })
}

fn ep_to_reset(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => ep(s).map(|t| Value::String(iso(t))).unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn parse_claude(body: &Value) -> Result<Parsed, ()> {
    let obj = body.as_object().ok_or(())?;
    if !(obj.contains_key("five_hour")
        || obj.contains_key("seven_day")
        || obj.contains_key("limits"))
    {
        return Err(());
    }
    let pct = |l: &Value| -> Option<(f64, Value)> {
        let p = match l.get("percent_precise") {
            Some(v) if truthy(v) => v,
            _ => l.get("percent")?,
        };
        let n = p.as_f64()?;
        let norm = if n == n.floor() {
            Value::from(n.floor() as i64)
        } else {
            Value::from(n)
        };
        Some((n, norm))
    };
    let mut limits: Vec<(String, Value, Value)> = vec![];
    if let Some(Value::Array(arr)) = obj.get("limits") {
        for l in arr.iter().filter(|x| x.is_object()) {
            let Some((_, pv)) = pct(l) else { continue };
            let kind = match l.get("kind") {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            };
            let name = match kind.as_str() {
                "five_hour" => "5h".to_string(),
                "weekly_all" => "7d".to_string(),
                "weekly_scoped" => {
                    let d = l
                        .get("scope")
                        .and_then(|s| s.get("model"))
                        .and_then(|m| m.get("display_name"))
                        .filter(|v| truthy(v))
                        .and_then(Value::as_str)
                        .unwrap_or("scoped");
                    format!("7d {}", d.to_lowercase())
                }
                _ => {
                    let k = match l.get("kind") {
                        Some(v) if truthy(v) => scalar_text(Some(v)),
                        _ => "limit".into(),
                    };
                    format!("7d {k}")
                }
            };
            limits.push((name, pv, ep_to_reset(l.get("resets_at"))));
        }
    }
    let windows: Vec<Value> = if !limits.is_empty() {
        let mut v: Vec<Value> = limits
            .into_iter()
            .map(|(n, u, r)| window(n, u, r))
            .collect();
        sort_windows(&mut v);
        v
    } else {
        let keys = [
            "five_hour",
            "seven_day",
            "seven_day_opus",
            "seven_day_sonnet",
            "seven_day_cowork",
            "seven_day_oauth_apps",
        ];
        let mut v = vec![];
        for (key, val) in obj {
            if !keys.contains(&key.as_str()) || val.is_null() {
                continue;
            }
            let u = val.get("utilization").and_then(Value::as_f64).ok_or(())?;
            let name = if key == "five_hour" {
                "5h".to_string()
            } else if key == "seven_day" {
                "7d".to_string()
            } else {
                format!("7d {}", key.trim_start_matches("seven_day_"))
            };
            let used = if u == u.floor() {
                Value::from(u.floor() as i64)
            } else {
                Value::from(u)
            };
            v.push(window(name, used, ep_to_reset(val.get("resets_at"))));
        }
        sort_windows(&mut v);
        v
    };
    let limited = match obj.get("seven_day").and_then(|sd| sd.get("locked_reason")) {
        Some(Value::String(_)) => Value::Bool(true),
        _ => Value::Null,
    };
    Ok(Parsed {
        plan: Value::Null,
        limited,
        windows,
        credits: Value::Null,
    })
}

fn parse_antigravity(body: &Value) -> Result<Parsed, ()> {
    let buckets = body.get("buckets").and_then(Value::as_array).ok_or(())?;
    let mut windows = vec![];
    for b in buckets.iter().filter(|x| x.is_object()) {
        let Some(rf) = b.get("remainingFraction").and_then(Value::as_f64) else {
            continue;
        };
        let mid = b.get("modelId").filter(|v| truthy(v));
        let name = mid
            .and_then(Value::as_str)
            .unwrap_or("all")
            .trim_start_matches("models/")
            .to_lowercase();
        let used = ((1.0 - rf) * 100.0).round() as i64;
        windows.push(window(
            name,
            Value::from(used),
            ep_to_reset(b.get("resetTime")),
        ));
    }
    windows.sort_by(|a, b| {
        let ka = a.get("name").and_then(Value::as_str).unwrap_or("");
        let kb = b.get("name").and_then(Value::as_str).unwrap_or("");
        ka.cmp(kb)
    });
    Ok(Parsed {
        plan: Value::Null,
        limited: Value::Null,
        windows,
        credits: Value::Null,
    })
}

fn parse_openrouter(body: &Value) -> Result<Parsed, ()> {
    let data = body.get("data").filter(|v| v.is_object()).ok_or(())?;
    let credits = match data.get("limit_remaining") {
        Some(v) if v.is_number() => {
            let mut o = Map::new();
            o.insert("balance".into(), num_value(v));
            Value::Object(o)
        }
        _ => Value::Null,
    };
    Ok(Parsed {
        plan: Value::Null,
        limited: Value::Null,
        windows: vec![],
        credits,
    })
}

fn parse_source(name: &str, body: &Value) -> Result<Parsed, ()> {
    match name {
        "codex" => parse_codex(body),
        "claude" => parse_claude(body),
        "antigravity" => parse_antigravity(body),
        _ => parse_openrouter(body),
    }
}

fn norm_windows(v: Option<&Value>) -> Value {
    let arr = v.and_then(Value::as_array).cloned().unwrap_or_default();
    Value::Array(
        arr.iter()
            .map(|w| {
                let mut o = Map::new();
                o.insert("name".into(), w.get("name").cloned().unwrap_or(Value::Null));
                o.insert(
                    "usedPct".into(),
                    w.get("usedPct").cloned().unwrap_or(Value::Null),
                );
                o.insert(
                    "resetAt".into(),
                    w.get("resetAt").cloned().unwrap_or(Value::Null),
                );
                Value::Object(o)
            })
            .collect(),
    )
}

/// `qsrc` in the JQ program: the ten allow-listed fields in contract order.
fn norm_source(v: &Value) -> Value {
    let mut o = Map::new();
    for k in [
        "name",
        "state",
        "plan",
        "checkedAt",
        "okAt",
        "retryAt",
        "error",
        "limited",
    ] {
        o.insert(k.into(), v.get(k).cloned().unwrap_or(Value::Null));
    }
    o.insert("windows".into(), norm_windows(v.get("windows")));
    o.insert(
        "credits".into(),
        v.get("credits").cloned().unwrap_or(Value::Null),
    );
    Value::Object(o)
}

fn build_source(
    name: &str,
    state: &str,
    parsed: Option<&Parsed>,
    prev: Option<&Value>,
    e: &str,
    rt: i64,
    now: i64,
) -> Value {
    let ts = iso(now);
    let pv = |k: &str| prev.and_then(|p| p.get(k)).cloned();
    let mut o = Map::new();
    o.insert("name".into(), Value::String(name.into()));
    o.insert("state".into(), Value::String(state.into()));
    match state {
        "ok" => {
            let p = parsed.unwrap();
            o.insert("plan".into(), p.plan.clone());
            o.insert("checkedAt".into(), Value::String(ts.clone()));
            o.insert("okAt".into(), Value::String(ts));
            o.insert("retryAt".into(), Value::Null);
            o.insert("error".into(), Value::Null);
            o.insert("limited".into(), p.limited.clone());
            o.insert("windows".into(), Value::Array(p.windows.clone()));
            o.insert("credits".into(), p.credits.clone());
        }
        "error" => {
            o.insert("plan".into(), pv("plan").unwrap_or(Value::Null));
            o.insert("checkedAt".into(), Value::String(ts));
            o.insert("okAt".into(), pv("okAt").unwrap_or(Value::Null));
            o.insert(
                "retryAt".into(),
                if rt > 0 {
                    Value::String(iso(rt))
                } else {
                    Value::Null
                },
            );
            o.insert(
                "error".into(),
                if e.is_empty() {
                    Value::Null
                } else {
                    Value::String(e.into())
                },
            );
            o.insert("limited".into(), pv("limited").unwrap_or(Value::Null));
            o.insert(
                "windows".into(),
                norm_windows(prev.and_then(|p| p.get("windows"))),
            );
            o.insert("credits".into(), pv("credits").unwrap_or(Value::Null));
        }
        _ => {
            o.insert("plan".into(), Value::Null);
            o.insert("checkedAt".into(), Value::String(ts));
            o.insert("okAt".into(), pv("okAt").unwrap_or(Value::Null));
            o.insert("retryAt".into(), Value::Null);
            o.insert("error".into(), Value::Null);
            o.insert("limited".into(), Value::Null);
            o.insert("windows".into(), Value::Array(vec![]));
            o.insert("credits".into(), Value::Null);
        }
    }
    Value::Object(o)
}

fn cache_fresh(p: &Value, now: i64, qmin: i64) -> bool {
    let checked = p
        .get("checkedAt")
        .and_then(Value::as_str)
        .and_then(ep)
        .is_some_and(|t| t + qmin * 60 > now);
    let retry = match p.get("retryAt") {
        Some(Value::Null) | None => false,
        Some(v) => {
            let s = match v {
                Value::String(s) => Some(s.as_str()),
                _ => None,
            };
            s.and_then(ep).is_some_and(|t| t > now)
        }
    };
    checked || retry
}

struct QS {
    now: i64,
    qmin: i64,
    kcf: bool,
    prev: Vec<Value>,
}

struct Token {
    tok: String,
    exp: Option<i64>,
}

fn qcc(text: &str) -> Option<Token> {
    let v: Value = serde_json::from_str(text).ok()?;
    let o = v.get("claudeAiOauth")?;
    let tok = o.get("accessToken").and_then(Value::as_str)?;
    if tok.is_empty() {
        return None;
    }
    let exp = match o.get("expiresAt") {
        Some(Value::Null) | None => 9_999_999_999,
        Some(Value::Number(n)) => {
            let f = n.as_f64()?;
            if f > 100_000_000_000.0 {
                (f / 1000.0).floor() as i64
            } else {
                f.floor() as i64
            }
        }
        _ => return None,
    };
    Some(Token {
        tok: tok.to_string(),
        exp: Some(exp),
    })
}

fn write_keychain_flag() {
    let (_, path) = conf_paths();
    let Some(mut conf) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return;
    };
    let Some(o) = conf.as_object_mut() else {
        return;
    };
    match o.get_mut("quota") {
        Some(Value::Object(q)) => {
            q.insert("keychain".into(), Value::Bool(true));
        }
        _ => {
            let mut q = Map::new();
            q.insert("keychain".into(), Value::Bool(true));
            o.insert("quota".into(), Value::Object(q));
        }
    }
    let _ = crate::config::save_valid(&path, &conf.to_string(), true);
}

fn qsrc(ctx: &Ctx, qs: &QS, name: &str) -> Option<Value> {
    let home = std::env::var("HOME").unwrap_or_default();
    let p = qs
        .prev
        .iter()
        .find(|v| v.get("name").and_then(Value::as_str) == Some(name))
        .cloned();
    let mut f = String::new();
    let mut kcname = CC_KC.to_string();
    let mut kok = 0u8;
    match name {
        "codex" => {
            f = format!("{home}/.codex/auth.json");
            let ok = std::fs::read_to_string(&f)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| {
                    v.get("auth_mode")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                })
                .is_some_and(|m| m == "chatgpt");
            if !ok {
                return None;
            }
        }
        "claude" => {
            let mut cdir = ctx.conf.get("quota.claudeConfigDir").unwrap_or_default();
            if !cdir.is_empty() {
                if let Some(rest) = cdir.strip_prefix("~/") {
                    cdir = format!("{home}/{rest}");
                }
                while cdir.ends_with('/') {
                    cdir.pop();
                }
                kcname = format!("{CC_KC}-{}", sha8(&cdir));
                f = format!("{cdir}/.credentials.json");
            } else {
                f = format!("{home}/.claude/.credentials.json");
            }
            if security_present(&kcname, None) {
                kok = 1;
            }
            if !std::path::Path::new(&f).is_file() && kok == 0 {
                return None;
            }
        }
        "openrouter" => {
            if !security_present(KC, Some("openrouter-api-key")) {
                return None;
            }
        }
        _ => {
            f = format!("{home}/.gemini/oauth_creds.json");
            if !std::path::Path::new(&f).is_file() {
                return None;
            }
        }
    }
    let p_state = p
        .as_ref()
        .and_then(|v| v.get("state").and_then(Value::as_str))
        .unwrap_or("");
    let bypass = name == "claude" && qs.kcf && p_state == "permit";
    if let Some(pv) = &p
        && !bypass
        && cache_fresh(pv, qs.now, qs.qmin)
    {
        return Some(pv.clone());
    }
    let mut s = "ok";
    let mut e = String::new();
    let mut rt = 0i64;
    let mut r: Option<Parsed> = None;
    let mut hdr: Vec<String> = vec![];
    let mut tok = String::new();
    match name {
        "codex" => {
            let v = std::fs::read_to_string(&f)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .unwrap_or(Value::Null);
            let t = v
                .pointer("/tokens/access_token")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let acct = v
                .pointer("/tokens/account_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if t.is_empty() {
                s = "login";
            }
            hdr = vec![
                format!("Authorization: Bearer {t}"),
                format!("ChatGPT-Account-ID: {acct}"),
                "OpenAI-Beta: codex-1".into(),
                "originator: codex_cli_rs".into(),
            ];
        }
        "claude" => {
            let mut c: Option<Token> = std::fs::read_to_string(&f).ok().and_then(|t| qcc(&t));
            let keychain_on = ctx.conf.get("quota.keychain").as_deref() == Some("true");
            let over_ssh = std::env::var("SSH_CONNECTION")
                .map(|v| !v.is_empty())
                .unwrap_or(false);
            let mut kc: Option<Token> = None;
            if kok == 1 && (keychain_on || qs.kcf) && !over_ssh {
                if let Some(raw) = security_get(&kcname, None) {
                    kc = qcc(&raw);
                    if qs.kcf && !keychain_on {
                        write_keychain_flag();
                    }
                } else {
                    kok = 2;
                }
            } else if kok == 1 {
                kok = 2;
            }
            let best = match (&c, &kc) {
                (Some(a), Some(b)) => {
                    if b.exp.unwrap_or(0) >= a.exp.unwrap_or(0) {
                        Some(b)
                    } else {
                        Some(a)
                    }
                }
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let c_ok = c.as_ref().and_then(|t| t.exp).is_some_and(|x| x > qs.now);
            if kok == 2 && !c_ok {
                s = "permit";
            } else if let Some(b) = best {
                if b.exp.unwrap_or(0) <= qs.now {
                    s = "login";
                } else {
                    tok = b.tok.clone();
                }
            } else {
                s = "login";
            }
            hdr = vec![
                format!("Authorization: Bearer {tok}"),
                "anthropic-beta: oauth-2025-04-20".into(),
                "anthropic-version: 2023-06-01".into(),
            ];
            let _ = &mut c;
        }
        "openrouter" => {
            tok = security_get(KC, Some("openrouter-api-key")).unwrap_or_default();
            if tok.is_empty() {
                s = "login";
            }
            hdr = vec![format!("Authorization: Bearer {tok}")];
        }
        _ => {
            let v = std::fs::read_to_string(&f)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .unwrap_or(Value::Null);
            let t = v
                .get("access_token")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let expv = ["expiry", "expires_at"]
                .iter()
                .find_map(|k| v.get(*k).filter(|x| truthy(x)).cloned())
                .unwrap_or(Value::from(0));
            let exp: i64 = match expv {
                Value::String(st) => ep(&st).unwrap_or(0),
                Value::Number(n) => {
                    let x = n.as_f64().unwrap_or(0.0);
                    if x > 100_000_000_000.0 {
                        (x / 1000.0).floor() as i64
                    } else {
                        x.floor() as i64
                    }
                }
                _ => 0,
            };
            if !t.is_empty() && exp > 0 && exp <= qs.now {
                s = "login";
            }
            if t.is_empty() {
                s = "login";
            }
            tok = t;
            hdr = vec![
                format!("Authorization: Bearer {tok}"),
                "Content-Type: application/json".into(),
            ];
        }
    }
    if s == "ok" {
        let url = qapi(name);
        let (rc, code, body) = if name == "antigravity" {
            fetch(true, &url, &hdr, Some("{}"))
        } else {
            fetch(false, &url, &hdr, None)
        };
        match (rc, code.as_str()) {
            (0, "200") => match serde_json::from_str::<Value>(&body).ok() {
                Some(v) => match parse_source(name, &v) {
                    Ok(ps) => r = Some(ps),
                    Err(()) => {
                        s = "error";
                        e = "shape".into();
                    }
                },
                None => {
                    s = "error";
                    e = "shape".into();
                }
            },
            (0, "401") => s = "login",
            (0, "403") => {
                if name == "antigravity" {
                    s = "error";
                    e = "http 403".into();
                } else {
                    s = "login";
                }
            }
            (0, "429") => {
                s = "error";
                e = "http 429".into();
                rt = qs.now + 6 * qs.qmin * 60;
            }
            (0, other) => {
                s = "error";
                e = format!("http {other}");
            }
            (28, _) | (124, _) | (142, _) => {
                s = "error";
                e = "timeout".into();
            }
            _ => {
                s = "error";
                e = "network".into();
            }
        }
    }
    Some(build_source(
        name,
        s,
        r.as_ref(),
        p.as_ref(),
        &e,
        rt,
        qs.now,
    ))
}

fn qworker(ctx: &Ctx, qdoc: Option<&Value>, i: usize) -> Value {
    let n = ctx.name(i);
    if let Ok(conn) = ctx.wstate(i) {
        let r = conn.out("cat ~/.sidekick/quota.json");
        if let Some(v) = serde_json::from_str::<Value>(&r).ok()
            && v.is_object()
            && let Some(Value::Array(srcs)) = v.get("sources")
        {
            let sources: Vec<Value> = srcs.iter().map(norm_source).collect();
            let mut o = Map::new();
            o.insert("name".into(), Value::String(n.into()));
            o.insert("state".into(), Value::String("ok".into()));
            o.insert("ts".into(), v.get("ts").cloned().unwrap_or(Value::Null));
            o.insert("sources".into(), Value::Array(sources));
            return Value::Object(o);
        }
        let mut o = Map::new();
        o.insert("name".into(), Value::String(n.into()));
        o.insert("state".into(), Value::String("none".into()));
        o.insert("ts".into(), Value::Null);
        o.insert("sources".into(), Value::Array(vec![]));
        return Value::Object(o);
    }
    if let Some(Value::Array(ms)) = qdoc.and_then(|d| d.get("machines")) {
        for m in ms {
            if m.get("name").and_then(Value::as_str) == Some(n)
                && let Some(o) = m.as_object()
            {
                let mut c = o.clone();
                c.insert("state".into(), Value::String("off".into()));
                return Value::Object(c);
            }
        }
    }
    let mut o = Map::new();
    o.insert("name".into(), Value::String(n.into()));
    o.insert("state".into(), Value::String("off".into()));
    o.insert("ts".into(), Value::Null);
    o.insert("sources".into(), Value::Array(vec![]));
    Value::Object(o)
}

fn write_private(path: &std::path::Path, text: &str) -> bool {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let mut ok = false;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)
    {
        ok = f.write_all(text.as_bytes()).is_ok();
    }
    if ok {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        ok = std::fs::rename(&tmp, path).is_ok();
    }
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
    ok
}

fn quota_set(ctx: &Ctx, args: &[String]) -> i32 {
    let _ = ctx;
    if args.len() != 2 || args[1] != "openrouter" {
        die(2, "usage: sidekick quota set openrouter < key");
    }
    let key = read_key_line("OpenRouter API key: ");
    let valid = (16..=200).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        die(2, "that is not an OpenRouter API key");
    }
    let (rc, code, body) = fetch(
        false,
        &qapi("openrouter"),
        &[format!("Authorization: Bearer {key}")],
        None,
    );
    let parsed_ok = rc == 0
        && code == "200"
        && serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v.get("data").map(|d| d.is_object()))
            .unwrap_or(false);
    if !parsed_ok {
        die(2, "OpenRouter rejected the key");
    }
    if !security_put(KC, "openrouter-api-key", &key)
        || security_get(KC, Some("openrouter-api-key")).as_deref() != Some(key.as_str())
    {
        die(1, "cannot save the key in the Keychain");
    }
    println!("saved. OpenRouter shows up in sidekick quota from the next interval");
    0
}

pub fn quota(ctx: &Ctx, args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("set") {
        return quota_set(ctx, args);
    }
    let mut json = false;
    let mut kcf = false;
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "--keychain" => kcf = true,
            _ => crate::usage(),
        }
    }
    let now = qnow();
    let qmin: i64 = ctx
        .conf
        .get("quota.minutes")
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);
    let home = std::env::var("HOME").unwrap_or_default();
    let f = if ctx.conf.role == "host" {
        ctx.st.join("quota.json")
    } else {
        std::path::PathBuf::from(format!("{home}/.sidekick/quota.json"))
    };
    let qdoc = std::fs::read_to_string(&f)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object);
    let fresh = !kcf
        && qdoc
            .as_ref()
            .and_then(|d| d.get("ts"))
            .and_then(Value::as_str)
            .and_then(ep)
            .is_some_and(|t| t + qmin * 60 > now);
    let mut computed = false;
    let mach: Value;
    if fresh {
        let d = qdoc.as_ref().unwrap();
        match d.get("machines") {
            Some(m) if truthy(m) => mach = m.clone(),
            _ => {
                let mut o = Map::new();
                o.insert("name".into(), Value::String("local".into()));
                o.insert("state".into(), Value::String("ok".into()));
                o.insert("ts".into(), d.get("ts").cloned().unwrap_or(Value::Null));
                o.insert(
                    "sources".into(),
                    d.get("sources").cloned().unwrap_or(Value::Null),
                );
                mach = Value::Array(vec![Value::Object(o)]);
            }
        }
    } else {
        computed = true;
        let prev: Vec<Value> = match qdoc.as_ref() {
            Some(d) if d.get("machines").is_some_and(truthy) => {
                let mut out = vec![];
                if let Some(Value::Array(ms)) = d.get("machines") {
                    for m in ms {
                        if m.get("name").and_then(Value::as_str) == Some("host")
                            && let Some(Value::Array(srcs)) = m.get("sources")
                        {
                            out.extend(srcs.iter().cloned());
                        }
                    }
                }
                out
            }
            Some(d) => match d.get("sources") {
                Some(Value::Array(a)) => a.clone(),
                _ => vec![],
            },
            None => vec![],
        };
        let qs = QS {
            now,
            qmin,
            kcf,
            prev,
        };
        let excluded = ctx.conf.list("quota.exclude");
        let mut srcs: Vec<Value> = vec![];
        for s in QSRCS {
            if excluded.iter().any(|x| x == s) {
                continue;
            }
            if let Some(v) = qsrc(ctx, &qs, s) {
                srcs.push(v);
            }
        }
        let ts = iso(now);
        if ctx.conf.role == "host" {
            let mut ms = vec![];
            let mut h = Map::new();
            h.insert("name".into(), Value::String("host".into()));
            h.insert("state".into(), Value::String("ok".into()));
            h.insert("ts".into(), Value::String(ts));
            h.insert("sources".into(), Value::Array(srcs));
            ms.push(Value::Object(h));
            for i in 0..ctx.conf.workers.len() {
                ms.push(qworker(ctx, qdoc.as_ref(), i));
            }
            mach = Value::Array(ms);
        } else {
            let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new("/")));
            let mut l = Map::new();
            l.insert("name".into(), Value::String("local".into()));
            l.insert("state".into(), Value::String("ok".into()));
            l.insert("ts".into(), Value::String(ts));
            l.insert("sources".into(), Value::Array(srcs));
            mach = Value::Array(vec![Value::Object(l)]);
        }
    }
    let mach_arr = mach.as_array().cloned().unwrap_or_default();
    let first_ts = mach_arr
        .first()
        .and_then(|m| m.get("ts"))
        .map(|v| scalar_text(Some(v)))
        .unwrap_or_else(|| "null".into());
    let low_pct: Value = ctx
        .conf
        .get("quota.lowPct")
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| Value::from(10));
    let mut doc = Map::new();
    doc.insert("ts".into(), Value::String(first_ts));
    doc.insert("minutes".into(), Value::from(qmin));
    doc.insert("lowPct".into(), low_pct);
    doc.insert("machines".into(), Value::Array(mach_arr.clone()));
    let doc = Value::Object(doc);
    if computed {
        let content = if ctx.conf.role == "host" {
            format!("{doc}\n")
        } else {
            let mut o = Map::new();
            o.insert("ts".into(), doc.get("ts").cloned().unwrap_or(Value::Null));
            o.insert(
                "sources".into(),
                mach_arr
                    .first()
                    .and_then(|m| m.get("sources"))
                    .cloned()
                    .unwrap_or(Value::Array(vec![])),
            );
            format!("{}\n", Value::Object(o))
        };
        write_private(&f, &content);
    }
    if json {
        println!("{doc}");
        return 0;
    }
    for m in &mach_arr {
        let mname = scalar_text(m.get("name"));
        let mstate = scalar_text(m.get("state"));
        let sources = m
            .get("sources")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if sources.is_empty() {
            println!("{mname} {mstate} no CLI logged in");
            continue;
        }
        for s in &sources {
            let sname = scalar_text(s.get("name"));
            let sstate = scalar_text(s.get("state"));
            let mut head = format!("{mname} {sname} {sstate}");
            if let Some(err) = s.get("error").filter(|e| truthy(e)) {
                head.push_str(&format!(" ({})", scalar_text(Some(err))));
            }
            let wins = s
                .get("windows")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if !wins.is_empty() {
                for w in &wins {
                    let wn = scalar_text(w.get("name"));
                    let up = scalar_text(w.get("usedPct"));
                    let r = match w.get("resetAt") {
                        Some(v) if truthy(v) => scalar_text(Some(v)),
                        _ => "?".into(),
                    };
                    println!("{head} {wn} {up}% used, resets {r}");
                }
            } else if let Some(c) = s.get("credits").filter(|c| truthy(c)) {
                println!("{head} balance {}", scalar_text(c.get("balance")));
            } else {
                println!("{head}");
            }
        }
    }
    0
}
