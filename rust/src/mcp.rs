//! `mcp`: MCP server over stdio, one JSON-RPC 2.0 message per line (tools: status, check, switch, run, tools).
use crate::truthy;
use serde_json::{Map, Value};
use std::fs;
use std::io::{BufRead, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TOOLS_JSON: &str = r####"{"tools":[
{"name":"status","description":"Full Sidekick status as JSON: each worker's switch, path (cable/lan/vpn), shared SSD mount, forwarded ports, load, free RAM/disk, busy flag, plus running jobs.","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":true}},
{"name":"check","description":"One line per worker: '<name> on <path>' or '<name> off manual|unreachable <since>'. Error result when no worker is on.","inputSchema":{"type":"object","properties":{"worker":{"type":"string","description":"Worker name from status, e.g. 'macbook'. Omit for all."}}},"annotations":{"readOnlyHint":true,"openWorldHint":true}},
{"name":"switch","description":"Take a worker out of rotation (off) or put it back (on). A manual off stays off until switched on.","inputSchema":{"type":"object","properties":{"worker":{"type":"string"},"state":{"type":"string","enum":["on","off"]}},"required":["worker","state"]},"annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}},
{"name":"run","description":"Run a heavy, rerunnable command on the least-loaded free worker and sync results back into dir. When every worker slot is taken it waits in the queue (counted in timeoutSeconds); it runs on this Mac only when every worker is off. dir must be inside dataRoot, otherwise the call is refused. Returns the last 20000 characters of output.","inputSchema":{"type":"object","properties":{"dir":{"type":"string","description":"Absolute project folder inside dataRoot, e.g. /Volumes/Work/my-video"},"command":{"type":"array","items":{"type":"string"},"minItems":1,"description":"argv, e.g. [\"npx\",\"hyperframes\",\"render\",\".\"]"},"on":{"type":"string","description":"Force this worker"},"tag":{"type":"string","description":"Only workers with this tag"},"timeoutSeconds":{"type":"integer","minimum":1,"maximum":86400,"default":600}},"required":["dir","command"]},"annotations":{"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":true}},
{"name":"tools","description":"Per worker: brew/cask/npm/uv tools installed on this Mac but missing, older or newer on the worker. Read-only; installing is 'sidekick tools sync' in a terminal.","inputSchema":{"type":"object","properties":{"worker":{"type":"string"}}},"annotations":{"readOnlyHint":true,"openWorldHint":true}}
]}"####;

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

fn jq_tostring(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => v.to_string(),
        _ => v.to_string(),
    }
}

fn jq_raw(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => v.to_string(),
        _ => v.to_string(),
    }
}

fn respond_ok(w: &mut impl Write, id: &Value, result: Value) -> bool {
    let v = obj(vec![
        ("jsonrpc", Value::String("2.0".into())),
        ("id", id.clone()),
        ("result", result),
    ]);
    let _ = writeln!(w, "{v}");
    let _ = w.flush();
    true
}

fn respond_err(w: &mut impl Write, id: &Value, code: i64, msg: &str) -> bool {
    let e = obj(vec![
        ("code", Value::from(code)),
        ("message", Value::String(msg.into())),
    ]);
    let v = obj(vec![
        ("jsonrpc", Value::String("2.0".into())),
        ("id", id.clone()),
        ("error", e),
    ]);
    let _ = writeln!(w, "{v}");
    let _ = w.flush();
    true
}

fn jget<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.as_object().and_then(|o| o.get(k))
}

fn s_arg(v: Option<&Value>) -> Result<String, String> {
    match v {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(x) => Err(format!("{} must be a string", jq_tostring(x))),
        None => Err("null must be a string".into()),
    }
}

fn build_argv(req: &Value) -> Result<Vec<String>, String> {
    let params = req.get("params");
    let name_val = params.filter(|p| p.is_object()).and_then(|p| p.get("name"));
    let name = name_val.and_then(Value::as_str);
    let args = params
        .and_then(|p| p.get("arguments"))
        .filter(|v| truthy(v))
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    match name {
        Some("status") => Ok(vec!["status".into(), "--json".into()]),
        Some("check") => {
            let mut v = vec!["check".to_string()];
            if let Some(Value::String(s)) = jget(&args, "worker") {
                v.push(s.clone());
            }
            Ok(v)
        }
        Some("tools") => {
            let mut v = vec!["tools".to_string()];
            if let Some(Value::String(s)) = jget(&args, "worker") {
                v.push(s.clone());
            }
            Ok(v)
        }
        Some("switch") => {
            let w = s_arg(jget(&args, "worker"))?;
            let st = s_arg(jget(&args, "state"))?;
            Ok(vec!["switch".into(), w, st])
        }
        Some("run") => {
            if !matches!(jget(&args, "dir"), Some(Value::String(_))) {
                return Err("run needs dir (absolute folder inside dataRoot)".into());
            }
            let cmd = match jget(&args, "command") {
                Some(Value::Array(a)) if !a.is_empty() => a,
                _ => return Err("run needs command: a non-empty array of strings".into()),
            };
            let mut v = vec!["run".to_string()];
            if let Some(on) = jget(&args, "on").filter(|x| truthy(x)) {
                v.push("--on".into());
                v.push(s_arg(Some(on))?);
            }
            if let Some(tag) = jget(&args, "tag").filter(|x| truthy(x)) {
                v.push("--tag".into());
                v.push(s_arg(Some(tag))?);
            }
            v.push("--".into());
            for c in cmd {
                v.push(s_arg(Some(c))?);
            }
            Ok(v)
        }
        _ => Err(format!(
            "unknown tool: {}",
            name_val.map(jq_tostring).unwrap_or_else(|| "null".into())
        )),
    }
}

fn timeout_secs(args: &Value) -> Result<(String, u64), String> {
    let raw = jget(args, "timeoutSeconds")
        .filter(|v| truthy(v))
        .map(jq_raw)
        .unwrap_or_else(|| "600".into());
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) || raw == "0" {
        return Err("timeoutSeconds must be a whole number >= 1".into());
    }
    Ok((raw.clone(), raw.parse::<u64>().unwrap_or(0)))
}

fn run_tool(argv: &[String], dir: &str, to_raw: &str, secs: u64) -> (String, bool) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "sidekick".into());
    let tmp = std::env::temp_dir().join(format!("sidekick-mcp-{}", uuid::Uuid::new_v4()));
    let file = match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
    {
        Ok(f) => f,
        Err(_) => return (String::new(), true),
    };
    let mut cmd = Command::new(&exe);
    cmd.args(argv).stdin(Stdio::null()).process_group(0);
    if argv.first().map(String::as_str) == Some("run") && !dir.is_empty() {
        cmd.current_dir(dir);
    }
    let spawned = match (file.try_clone(), file.try_clone()) {
        (Ok(o), Ok(e)) => cmd
            .stdout(Stdio::from(o))
            .stderr(Stdio::from(e))
            .spawn()
            .ok(),
        _ => None,
    };
    drop(file);
    let mut timed_out = false;
    let rc = match spawned {
        None => {
            if argv.first().map(String::as_str) == Some("run") {
                3
            } else {
                127
            }
        }
        Some(mut child) => {
            let pid = child.id() as i32;
            let dur = Duration::from_secs(secs);
            let start = Instant::now();
            let status = loop {
                match child.try_wait() {
                    Ok(Some(s)) => break Some(s),
                    Ok(None) => {
                        if start.elapsed() >= dur {
                            // SAFETY: negative pid signals the process group created with process_group(0).
                            unsafe {
                                libc::kill(-pid, libc::SIGTERM);
                            }
                            timed_out = true;
                            break child.wait().ok();
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break None,
                }
            };
            match status {
                Some(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
                None => 1,
            }
        }
    };
    let out = fs::read(&tmp).unwrap_or_default();
    let _ = fs::remove_file(&tmp);
    let start = out.len().saturating_sub(20_000);
    let mut text = String::from_utf8_lossy(&out[start..]).into_owned();
    if timed_out {
        text.push_str(&format!("\nsidekick: timed out after {to_raw}s"));
    }
    if rc != 0 {
        text.push_str(&format!("\n(exit {rc})"));
    }
    (text, rc != 0)
}

fn mcp_call(w: &mut impl Write, id: &Value, req: &Value) {
    let params = req.get("params");
    let args = params
        .and_then(|p| p.get("arguments"))
        .filter(|v| truthy(v))
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let argv = match build_argv(req) {
        Ok(a) => a,
        Err(e) => {
            respond_err(w, id, -32602, &e);
            return;
        }
    };
    let (to_raw, secs) = if argv.first().map(String::as_str) == Some("run") {
        match timeout_secs(&args) {
            Ok((raw, s)) => (raw, s),
            Err(e) => {
                respond_err(w, id, -32602, &e);
                return;
            }
        }
    } else {
        ("120".into(), 120)
    };
    let dir = if argv.first().map(String::as_str) == Some("run") {
        jget(&args, "dir")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    let (text, is_err) = run_tool(&argv, &dir, &to_raw, secs);
    let content = vec![obj(vec![
        ("type", Value::String("text".into())),
        ("text", Value::String(text)),
    ])];
    let res = obj(vec![
        ("content", Value::Array(content)),
        ("isError", Value::Bool(is_err)),
    ]);
    respond_ok(w, id, res);
}

pub fn mcp(_args: &[String]) -> i32 {
    let tools = serde_json::from_str::<Value>(TOOLS_JSON).unwrap_or(Value::Null);
    let stdin = std::io::stdin();
    let mut rd = stdin.lock();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = match rd.read_until(b'\n', &mut buf) {
            Ok(n) => n,
            Err(_) => break,
        };
        if n == 0 {
            break;
        }
        if buf.ends_with(b"\n") {
            buf.pop();
        }
        if buf.is_empty() {
            continue;
        }
        let parsed = std::str::from_utf8(&buf)
            .map_err(|_| ())
            .and_then(|line| serde_json::from_str::<Value>(line).map_err(|_| ()));
        let req = match parsed {
            Ok(v) if v.is_object() => v,
            _ => {
                respond_err(&mut out, &Value::Null, -32700, "parse error");
                continue;
            }
        };
        let id = req
            .get("id")
            .filter(|v| truthy(v))
            .cloned()
            .unwrap_or(Value::Null);
        let method = match req.get("method") {
            Some(Value::String(s)) => s.clone(),
            Some(x) if truthy(x) => jq_raw(x),
            _ => String::new(),
        };
        match method.as_str() {
            "initialize" => {
                let proto = req
                    .get("params")
                    .and_then(|p| p.get("protocolVersion"))
                    .filter(|v| truthy(v))
                    .cloned()
                    .unwrap_or_else(|| Value::String("2025-06-18".into()));
                let res = obj(vec![
                    ("protocolVersion", proto),
                    ("capabilities", obj(vec![("tools", obj(vec![]))])),
                    (
                        "serverInfo",
                        obj(vec![
                            ("name", Value::String("sidekick".into())),
                            ("version", Value::String(env!("CARGO_PKG_VERSION").into())),
                        ]),
                    ),
                ]);
                respond_ok(&mut out, &id, res);
            }
            "ping" => {
                respond_ok(&mut out, &id, obj(vec![]));
            }
            "tools/list" => {
                respond_ok(&mut out, &id, tools.clone());
            }
            "tools/call" => mcp_call(&mut out, &id, &req),
            _ => {
                if !id.is_null() {
                    let msg = format!("method not found: {method}");
                    respond_err(&mut out, &id, -32601, &msg);
                }
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn tool_argv_matches_the_jq_program() {
        assert_eq!(
            build_argv(&req(r#"{"params":{"name":"status"}}"#)).unwrap(),
            ["status", "--json"]
        );
        assert_eq!(
            build_argv(&req(
                r#"{"params":{"name":"check","arguments":{"worker":"w1"}}}"#
            ))
            .unwrap(),
            ["check", "w1"]
        );
        assert_eq!(
            build_argv(&req(
                r#"{"params":{"name":"switch","arguments":{"worker":"w1","state":"off"}}}"#
            ))
            .unwrap(),
            ["switch", "w1", "off"]
        );
        assert_eq!(
            build_argv(&req(r#"{"params":{"name":"run","arguments":{"dir":"/d","command":["true"],"on":"w1","tag":"t"}}}"#)).unwrap(),
            ["run", "--on", "w1", "--tag", "t", "--", "true"]
        );
        assert_eq!(
            build_argv(&req(
                r#"{"params":{"name":"run","arguments":{"dir":"/d"}}}"#
            ))
            .unwrap_err(),
            "run needs command: a non-empty array of strings"
        );
        assert_eq!(
            build_argv(&req(r#"{"params":{"name":"switch","arguments":{}}}"#)).unwrap_err(),
            "null must be a string"
        );
        assert_eq!(
            build_argv(&req(r#"{"params":{"name":"nope"}}"#)).unwrap_err(),
            "unknown tool: nope"
        );
    }

    #[test]
    fn timeout_validation() {
        let a = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
        assert_eq!(timeout_secs(&a(r#"{"timeoutSeconds":1}"#)).unwrap().1, 1);
        assert!(timeout_secs(&a(r#"{"timeoutSeconds":0}"#)).is_err());
        assert!(timeout_secs(&a(r#"{"timeoutSeconds":"x"}"#)).is_err());
        assert!(timeout_secs(&a(r#"{"timeoutSeconds":1.0}"#)).is_err());
        assert_eq!(timeout_secs(&a(r#"{}"#)).unwrap().1, 600);
    }
}
