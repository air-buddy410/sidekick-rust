//! `web url [--json]`: phone page address from `tailscale serve status` (read-only; exit 1 = not ready).
use crate::node::Ctx;
use crate::{bash_ok, bash_out, die, sq, usage};
use serde_json::{Map, Value};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

fn executable(p: &str) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

fn ts_cmd(ts: &str, args: &str) -> String {
    if ts == "tailscale" {
        format!("tailscale {args} 2>/dev/null")
    } else {
        format!("{} {args} 2>/dev/null", sq(ts))
    }
}

fn backend_running(ts: &str) -> bool {
    let out = bash_out(&ts_cmd(ts, "status --json"));
    serde_json::from_str::<Value>(&out)
        .ok()
        .and_then(|v| {
            v.get("BackendState")
                .and_then(Value::as_str)
                .map(|s| s == "Running")
        })
        .unwrap_or(false)
}

/// First Web key whose "/" handler proxies to `target`.
fn serve_key(ts: &str, target: &str) -> Option<String> {
    let out = bash_out(&ts_cmd(ts, "serve status --json"));
    let v: Value = serde_json::from_str(&out).ok()?;
    let web = v.get("Web")?.as_object()?;
    for (k, entry) in web {
        let proxy = entry
            .get("Handlers")
            .and_then(|h| h.get("/"))
            .and_then(|h| h.get("Proxy"))
            .and_then(Value::as_str);
        if proxy == Some(target) {
            return Some(k.clone());
        }
    }
    None
}

pub fn web(ctx: &Ctx, args: &[String]) -> i32 {
    if args.first().map(String::as_str) != Some("url") {
        usage();
    }
    let port = ctx.conf.get("web.port").unwrap_or_default();
    if port.is_empty() {
        die(2, "web.port is not set");
    }
    let cmd = format!("tailscale serve --bg --https={port} http://127.0.0.1:{port}");
    let mut ts = "tailscale".to_string();
    if !bash_ok("command -v tailscale >/dev/null") {
        for k in [
            "/opt/homebrew/bin/tailscale",
            "/usr/local/bin/tailscale",
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
        ] {
            if executable(k) {
                ts = k.to_string();
                break;
            }
        }
    }
    let (mut state, mut url) = ("notailscale".to_string(), String::new());
    if backend_running(&ts) {
        let target = format!("http://127.0.0.1:{port}");
        if let Some(k) = serve_key(&ts, &target) {
            let host = k.strip_suffix(":443").unwrap_or(&k);
            url = format!("https://{host}");
            let code = Command::new("/usr/bin/curl")
                .args([
                    "-s",
                    "-o",
                    "/dev/null",
                    "-m",
                    "3",
                    "-w",
                    "%{http_code}",
                    &format!("http://127.0.0.1:{port}/"),
                ])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .trim_end_matches('\n')
                        .to_string()
                })
                .unwrap_or_default();
            state = if code == "200" {
                "ready".into()
            } else {
                "down".into()
            };
        } else {
            state = "off".into();
        }
    }
    if args.get(1).map(String::as_str) == Some("--json") {
        let mut m = Map::new();
        m.insert("state".into(), Value::String(state));
        m.insert(
            "url".into(),
            if url.is_empty() {
                Value::Null
            } else {
                Value::String(url)
            },
        );
        m.insert("port".into(), Value::from(port.parse::<u64>().unwrap_or(0)));
        m.insert("command".into(), Value::String(cmd));
        println!("{}", Value::Object(m));
        return 0;
    }
    if state != "ready" {
        eprintln!("sidekick: phone page {state}; turn it on with: {cmd}");
        return 1;
    }
    println!("{url}");
    0
}
