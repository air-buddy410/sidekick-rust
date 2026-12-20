//! doctor, ssh-test, find-cable, find-vpn, remount.
use crate::config::save_valid;
use crate::node::{Conn, Ctx, SSHO, conf_paths};
use crate::tools::{INVENTORY, files_count, files_states, ssh_out, tdiff, tools_versions};
use crate::{bash_ok, bash_out, die, js, sq, usage};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn ssh_cmd(alias: &str, hostname: Option<&str>) -> Command {
    let mut c = Command::new("ssh");
    for o in SSHO {
        c.arg(o);
    }
    if let Some(h) = hostname.filter(|h| !h.is_empty()) {
        c.arg("-o").arg(format!("HostName={h}"));
    }
    c.arg(alias).arg("true").stdin(Stdio::null());
    c
}

fn ssh_ok(alias: &str, hostname: Option<&str>) -> bool {
    ssh_cmd(alias, hostname)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// `ssh ... <alias> true 2>&1`: (ok, combined error text)
fn ssh_capture(alias: &str, hostname: Option<&str>) -> (bool, String) {
    match ssh_cmd(alias, hostname).output() {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), s)
        }
        Err(_) => (false, String::new()),
    }
}

fn ssh_g_lines(alias: &str) -> Vec<String> {
    Command::new("ssh")
        .args(["-G", alias])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn ssh_g_get(alias: &str, key: &str) -> Option<String> {
    ssh_g_lines(alias).into_iter().find_map(|l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(key))
            .then(|| w.next().map(str::to_string))
            .flatten()
    })
}

fn ssh_g_all(alias: &str, key: &str) -> Vec<String> {
    ssh_g_lines(alias)
        .into_iter()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            if w.next() == Some(key) {
                w.next().map(str::to_string)
            } else {
                None
            }
        })
        .collect()
}

/// One fix for a failed `ssh <alias> true`, from its error text.
fn sshfix(alias: &str, generic: &str, err: &str, worker: Option<&str>) -> String {
    if err.contains("Permission denied") {
        return format!("(user) ssh-copy-id {alias}");
    }
    if err.contains("Host key verification") {
        return format!("(user) ssh {alias} true");
    }
    if err.contains("Could not resolve") {
        let hn = ssh_g_get(alias, "hostname").unwrap_or_default();
        if !hn.is_empty() && hn != alias {
            return format!(
                "(user) {hn} does not resolve from this network; away from the LAN use the worker's Tailscale path: sidekick find-vpn {}",
                worker.unwrap_or("<worker>")
            );
        }
        return format!("(user) add Host {alias} to ~/.ssh/config");
    }
    format!("(user) on {generic}: System Settings > General > Sharing > Remote Login on")
}

fn url_with_host(url: &str, ts: &str) -> String {
    let Some(pos) = url.find("://") else {
        return url.to_string();
    };
    let scheme = &url[..pos];
    let rest = &url[pos + 3..];
    let slash = rest.find('/').unwrap_or(rest.len());
    let auth = &rest[..slash];
    let tail = &rest[slash..];
    match auth.split_once('@') {
        Some((user, _)) => format!("{scheme}://{user}@{ts}{tail}"),
        None => format!("{scheme}://{ts}{tail}"),
    }
}

fn valid_ts(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

fn valid_ip(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

struct Row {
    code: u8,
    target: String,
    check: String,
    fix: String,
}

impl Row {
    fn new(code: u8, target: &str, check: String, fix: String) -> Row {
        Row {
            code,
            target: target.into(),
            check,
            fix,
        }
    }
}

fn curl_code(suffix: &str) -> String {
    Command::new("/usr/bin/curl")
        .args(["-s", "-o", "/dev/null", "-m", "3", "-w", "%{http_code}"])
        .arg(format!("http://127.0.0.1{suffix}"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

pub fn doctor(args: &[String]) -> i32 {
    let json = args.first().map(String::as_str) == Some("--json");
    let mut rows: Vec<Row> = Vec::new();
    for p in ["rsync", "jq"] {
        let ok = bash_ok(&format!("command -v {p} >/dev/null"));
        rows.push(Row::new(
            if ok { 0 } else { 1 },
            "host",
            p.into(),
            "(user) update macOS to 15 or later".into(),
        ));
    }
    match Ctx::try_load("doctor") {
        Err(err) => {
            let conf = conf_paths().1;
            rows.push(Row::new(
                1,
                "host",
                format!("config: {err}"),
                format!(
                    "cp cli/config.example.json {}  # then edit it",
                    sq(&conf.display().to_string())
                ),
            ));
        }
        Ok(ctx) => {
            rows.push(Row::new(0, "host", "config".into(), String::new()));
            let data = ctx.conf.data.clone();
            let ok = Path::new(&data).is_dir() && crate::writable(Path::new(&data));
            let fix = if data.starts_with("/Volumes/") {
                format!(
                    "diskutil mount \"{}\"",
                    data.split('/').nth(2).unwrap_or("")
                )
            } else {
                format!("mkdir -p {}", sq(&data))
            };
            rows.push(Row::new(
                if ok { 0 } else { 1 },
                "host",
                format!("dataRoot {data}"),
                fix,
            ));
            let mo =
                bash_ok("PATH=\"$PATH:/opt/homebrew/bin:/usr/local/bin\" command -v mo >/dev/null");
            rows.push(Row::new(
                if mo { 0 } else { 1 },
                "host",
                "mole".into(),
                "brew install mole".into(),
            ));
            if ctx.conf.role == "host" && !ctx.conf.list("forwardPorts").is_empty() {
                let ok = bash_ok("nc -z -G2 127.0.0.1 22 >/dev/null 2>&1");
                rows.push(Row::new(
                    if ok { 0 } else { 1 },
                    "host",
                    "remote login".into(),
                    "(user) sudo systemsetup -setremotelogin on".into(),
                ));
            }
            if let Some(port) = ctx.conf.get("web.port").filter(|p| !p.is_empty()) {
                let page = curl_code(&format!(":{port}/")) == "200";
                rows.push(Row::new(
                    if page { 0 } else { 1 },
                    "host",
                    format!("web page 127.0.0.1:{port}"),
                    "sidekick watch install".into(),
                ));
                let serve = bash_ok(&format!(
                    "tailscale serve status 2>/dev/null | grep -qF -- \"127.0.0.1:{port}\""
                ));
                rows.push(Row::new(
                    if serve { 0 } else { 1 },
                    "host",
                    "tailscale serve".into(),
                    format!("(user) tailscale serve --bg --https={port} http://127.0.0.1:{port}"),
                ));
                if ctx.conf.get("web.login").as_deref() == Some("true") {
                    use std::os::unix::fs::PermissionsExt;
                    let ruby = fs::metadata("/usr/bin/ruby")
                        .is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
                    let ok = ruby && curl_code(&format!(":{port}/session")) == "200";
                    rows.push(Row::new(
                        if ok { 0 } else { 1 },
                        "host",
                        "web login".into(),
                        "sidekick watch install; ruby comes with macOS".into(),
                    ));
                }
            }
            let mut inv: Option<String> = None;
            for i in 0..ctx.conf.workers.len() {
                let n = ctx.name(i).to_string();
                let lan = ctx.conf.w(i, "lan").unwrap_or_default();
                let conn = match ctx.reach(i) {
                    Err(_) => {
                        if ctx.conf.w(i, "vpn").is_some() {
                            rows.push(Row::new(
                                1,
                                &n,
                                "ssh".into(),
                                format!("(user) {n} is off, asleep, or its Tailscale is down: open it, plug it in, or check Tailscale there"),
                            ));
                        } else {
                            let (_, e) = ssh_capture(&lan, None);
                            let fix = sshfix(&lan, &n, &e, Some(&n));
                            rows.push(Row::new(1, &n, "ssh".into(), fix));
                        }
                        continue;
                    }
                    Ok(c) => c,
                };
                let mut ts = String::new();
                if conn.path == "vpn" {
                    let o = bash_out("tailscale status --json 2>/dev/null");
                    if let Ok(v) = serde_json::from_str::<Value>(&o)
                        && let Some(d) = v
                            .get("Self")
                            .and_then(|s| s.get("DNSName"))
                            .and_then(Value::as_str)
                    {
                        ts = d.strip_suffix('.').unwrap_or(d).to_string();
                    }
                    if ts.is_empty() {
                        let o = bash_out("tailscale ip -4 2>/dev/null | head -1");
                        ts = o.lines().next().unwrap_or("").to_string();
                    }
                    if !valid_ts(&ts) {
                        ts.clear();
                    }
                }
                rows.push(Row::new(
                    0,
                    &n,
                    format!("ssh ({})", conn.path),
                    String::new(),
                ));
                match ctx.conf.w(i, "vpn") {
                    None => rows.push(Row::new(
                        2,
                        &n,
                        "vpn path".into(),
                        format!("sidekick find-vpn {n}"),
                    )),
                    Some(p) => {
                        if conn.path != "vpn" && !ssh_ok(&p, None) {
                            rows.push(Row::new(
                                2,
                                &n,
                                format!("vpn path {p}"),
                                format!("sidekick find-vpn {n}"),
                            ));
                        }
                    }
                }
                let remote = format!(
                    "for t in rsync caffeinate; do command -v $t >/dev/null && echo has$t=1; done; {}",
                    crate::status::metrics_cmd(&ctx)
                );
                let out = ssh_out(&conn, &remote);
                for p in ["rsync", "caffeinate"] {
                    let ok = crate::status::kv(&format!("has{p}"), &out) == "1";
                    rows.push(Row::new(
                        if ok { 0 } else { 1 },
                        &n,
                        p.into(),
                        format!("(user) update macOS on {n}"),
                    ));
                }
                if let Some(url) = ctx.conf.get("share.url") {
                    let ssd = crate::status::kv("ssd", &out) == "1";
                    let check = format!("mount {}", ctx.conf.data);
                    if ssd {
                        rows.push(Row::new(0, &n, check, String::new()));
                    } else if conn.path != "vpn" {
                        rows.push(Row::new(
                            1,
                            &n,
                            check,
                            format!("(user) ssh {} \"open '{url}'\"", conn.host),
                        ));
                    } else if !ts.is_empty() {
                        rows.push(Row::new(
                            2,
                            &n,
                            check,
                            format!(
                                "(user) ssh {} \"open '{}'\"",
                                conn.host,
                                url_with_host(&url, &ts)
                            ),
                        ));
                    } else {
                        rows.push(Row::new(
                            2,
                            &n,
                            check,
                            format!("(user) mount the shared drive on {n} when it is back on the LAN; run uses rsync over vpn"),
                        ));
                    }
                }
                for p in ctx.conf.list("forwardPorts") {
                    if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                        continue;
                    }
                    let ok = crate::status::kv(&format!("port{p}"), &out) == "1";
                    let fix = if conn.path != "vpn" {
                        let local =
                            bash_out("scutil --get LocalHostName 2>/dev/null || hostname -s")
                                .trim()
                                .to_string();
                        format!(
                            "ssh {} 'ssh -fN -L 127.0.0.1:{p}:127.0.0.1:{p} {local}.local'",
                            conn.host
                        )
                    } else if !ts.is_empty() {
                        format!(
                            "ssh {} 'ssh -fN -L 127.0.0.1:{p}:127.0.0.1:{p} {ts}'",
                            conn.host
                        )
                    } else {
                        format!("forward port {p} on {n} when it is back on the LAN")
                    };
                    rows.push(Row::new(
                        if ok { 0 } else { 1 },
                        &n,
                        format!("port {p}"),
                        fix,
                    ));
                }
                if inv.is_none() {
                    inv = Some(bash_out(INVENTORY));
                }
                let winv = ssh_out(&conn, INVENTORY);
                let diffs = tdiff(&ctx, &conn, inv.as_deref().unwrap_or(""), &winv);
                let bad_tools = diffs.iter().any(|d| {
                    d.k != "agent"
                        && (d.st == "missing"
                            || d.st == "older"
                            || (d.st == "newer" && (d.k == "npm" || d.k == "uv")))
                });
                rows.push(Row::new(
                    if bad_tools { 1 } else { 0 },
                    &n,
                    "tool versions".into(),
                    format!("sidekick tools sync {n}"),
                ));
                let mole_ok = conn
                    .ssh("PATH=\"$PATH:/opt/homebrew/bin:/usr/local/bin\"; command -v mo")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                rows.push(Row::new(
                    if mole_ok { 0 } else { 1 },
                    &n,
                    "mole".into(),
                    format!("ssh {} /opt/homebrew/bin/brew install mole", conn.host),
                ));
                if tools_versions(&ctx) > 0 {
                    let bad = diffs.iter().any(|d| d.k == "agent");
                    rows.push(Row::new(
                        if bad { 1 } else { 0 },
                        &n,
                        "agent CLI versions".into(),
                        format!("sidekick tools sync {n}"),
                    ));
                }
                if files_count(&ctx) > 0 {
                    let ok = match files_states(&ctx, &conn) {
                        Ok(states) => !states.iter().any(|s| s == "missing" || s == "differs"),
                        Err(()) => false,
                    };
                    rows.push(Row::new(
                        if ok { 0 } else { 1 },
                        &n,
                        "config files".into(),
                        format!("sidekick files sync {n}"),
                    ));
                }
            }
        }
    }
    let bad = rows.iter().any(|r| r.code == 1);
    if json {
        let mut s = String::from("{\"checks\":[");
        for (k, r) in rows.iter().enumerate() {
            if k > 0 {
                s.push(',');
            }
            let fix = if r.code == 0 {
                "null".to_string()
            } else {
                js(&r.fix)
            };
            s.push_str(&format!(
                "{{\"target\":{},\"check\":{},\"ok\":{},\"fix\":{fix}",
                js(&r.target),
                js(&r.check),
                r.code != 1
            ));
            if r.code == 2 {
                s.push_str(",\"warn\":true");
            }
            s.push('}');
        }
        s.push_str(&format!("],\"ok\":{}}}\n", !bad));
        print!("{s}");
    } else {
        for r in &rows {
            match r.code {
                0 => println!("ok    {:<10} {}", r.target, r.check),
                2 => {
                    println!("warn  {:<10} {}", r.target, r.check);
                    println!("      fix: {}", r.fix);
                }
                _ => {
                    println!("FAIL  {:<10} {}", r.target, r.check);
                    println!("      fix: {}", r.fix);
                }
            }
        }
    }
    if bad { 1 } else { 0 }
}

pub fn ssh_test(args: &[String]) -> i32 {
    if args.len() != 1 {
        usage();
    }
    let alias = &args[0];
    let mut hostname: Option<String> = None;
    if let Ok(ctx) = Ctx::try_load("ssh-test") {
        for i in 0..ctx.conf.workers.len() {
            if ctx.conf.w(i, "cable").as_deref() == Some(alias.as_str()) {
                let f = ctx.st.join("cable").join(ctx.name(i));
                let saved = fs::read_to_string(&f)
                    .map(|s| s.trim_end_matches('\n').to_string())
                    .unwrap_or_default();
                hostname = (!saved.is_empty()).then_some(saved.clone());
                if !ssh_ok(alias, hostname.as_deref()) {
                    let lan = ctx.conf.w(i, "lan").unwrap_or_default();
                    let mut conn = Conn {
                        path: "lan".into(),
                        host: lan,
                        ip: None,
                    };
                    if ctx.recable(i, &mut conn) {
                        let saved = fs::read_to_string(&f)
                            .map(|s| s.trim_end_matches('\n').to_string())
                            .unwrap_or_default();
                        hostname = (!saved.is_empty()).then_some(saved);
                    }
                }
                break;
            }
        }
    }
    let (ok, e) = ssh_capture(alias, hostname.as_deref());
    if ok {
        println!(
            "{{\"alias\":{},\"ok\":true,\"error\":null,\"fix\":null}}",
            js(alias)
        );
        return 0;
    }
    let mut error = String::new();
    for l in e.lines() {
        let t = l.replace('\r', "");
        if !t.is_empty() {
            error = t;
        }
    }
    let fix = sshfix(alias, alias, &e, None);
    println!(
        "{{\"alias\":{},\"ok\":false,\"error\":{},\"fix\":{}}}",
        js(alias),
        js(&error),
        js(&fix)
    );
    1
}

pub fn remount(ctx: &Ctx, args: &[String]) -> i32 {
    if args.len() != 1 {
        usage();
    }
    let w = &args[0];
    let i = ctx
        .widx(w)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {w}")));
    let Some(url) = ctx.conf.get("share.url") else {
        die(2, "config: share.url is not set");
    };
    let conn = ctx
        .wstate(i)
        .unwrap_or_else(|st| die(1, &format!("{w} is {st}")));
    let remote = format!(
        "osascript -e {} >/dev/null; mount | grep -qF -- {}",
        sq(&format!("mount volume \"{url}\"")),
        sq(&format!(" on {} ", ctx.conf.data))
    );
    let ok = conn
        .ssh(&remote)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        die(1, &format!("{w}: share is still not mounted"));
    }
    println!("{w}: mounted");
    0
}

pub fn find_cable(ctx: &Ctx, args: &[String]) -> i32 {
    if args.len() != 1 {
        usage();
    }
    let w = &args[0];
    let i = ctx
        .widx(w)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {w}")));
    if ctx.conf.w(i, "cable").is_none() {
        die(1, &format!("{w} has no cable alias in config"));
    }
    let lan = ctx.conf.w(i, "lan").unwrap_or_default();
    if !ssh_ok(&lan, None) {
        die(1, &format!("{w} is not reachable over LAN"));
    }
    let f = ctx.st.join("cable").join(w);
    let _ = fs::remove_file(&f);
    let mut conn = Conn {
        path: "lan".into(),
        host: lan,
        ip: None,
    };
    if !ctx.recable(i, &mut conn) {
        die(1, &format!("no working Thunderbolt address found for {w}"));
    }
    print!("{}", fs::read_to_string(&f).unwrap_or_default());
    0
}

pub fn find_vpn(ctx: &Ctx, args: &[String]) -> i32 {
    if args.is_empty() || args.len() > 2 {
        usage();
    }
    let w = &args[0];
    let i = ctx
        .widx(w)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {w}")));
    if let Some(a) = ctx.conf.w(i, "vpn")
        && ssh_ok(&a, None)
    {
        println!("{a}");
        return 0;
    }
    let lan = ctx.conf.w(i, "lan").unwrap_or_default();
    let ip: String = if args.len() == 2 {
        let s = &args[1];
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            s.clone()
        } else {
            bash_out(&format!("tailscale ip -4 {} 2>/dev/null | head -1", sq(s)))
                .lines()
                .next()
                .unwrap_or("")
                .to_string()
        }
    } else {
        let conn = ctx.reach(i).unwrap_or_else(|_| {
            die(
                1,
                &format!(
                    "{w} is not reachable; give its Tailscale address: sidekick find-vpn {w} <100.x.y.z>"
                ),
            )
        });
        let remote = "for t in tailscale /usr/local/bin/tailscale /opt/homebrew/bin/tailscale /Applications/Tailscale.app/Contents/MacOS/Tailscale; do command -v \"$t\" >/dev/null 2>&1 && { \"$t\" ip -4 2>/dev/null | head -1; break; }; done";
        ssh_out(&conn, remote).trim_end_matches('\n').to_string()
    };
    if !valid_ip(&ip) {
        die(
            1,
            &format!("{w}: no Tailscale address (install Tailscale on {w} and log in)"),
        );
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let sshdir = Path::new(&home).join(".ssh");
    let f = sshdir.join("config");
    let mut a = String::new();
    if let Ok(cfg) = fs::read_to_string(&f) {
        'outer: for line in cfg.lines() {
            let toks: Vec<&str> = line.split_whitespace().collect();
            if !toks.first().is_some_and(|x| x.eq_ignore_ascii_case("host")) {
                continue;
            }
            for t in &toks[1..] {
                if t.bytes().any(|b| b == b'*' || b == b'?' || b == b'!') {
                    continue;
                }
                if ssh_g_get(t, "hostname").as_deref() == Some(ip.as_str()) {
                    a = t.to_string();
                    break 'outer;
                }
            }
        }
    }
    if a.is_empty() {
        a = format!("{w}-vpn");
        if let Ok(cfg) = fs::read_to_string(&f)
            && cfg
                .lines()
                .any(|l| l.eq_ignore_ascii_case(&format!("Host {a}")))
        {
            die(
                1,
                &format!(
                    "{} already has Host {a} with another address; set its HostName to {ip}",
                    f.display()
                ),
            );
        }
        let us = ssh_g_get(&lan, "user").unwrap_or_default();
        let io = ssh_g_get(&lan, "identitiesonly").unwrap_or_default();
        let mut id = String::new();
        for cand in ssh_g_all(&lan, "identityfile") {
            let expanded = if let Some(rest) = cand.strip_prefix("~/") {
                format!("{home}/{rest}")
            } else if cand == "~" {
                home.clone()
            } else {
                cand.clone()
            };
            if Path::new(&expanded).is_file() {
                id = cand;
                break;
            }
        }
        if fs::create_dir_all(&sshdir).is_err() {
            die(1, &format!("cannot back up {}", f.display()));
        }
        if f.is_file() {
            let bak = format!("{}.bak-sidekick", f.display());
            if fs::copy(&f, &bak).is_err() {
                die(1, &format!("cannot back up {}", f.display()));
            }
        }
        let mut append = format!("\nHost {a}\n  HostName {ip}\n");
        if !us.is_empty() {
            append.push_str(&format!("  User {us}\n"));
        }
        if !id.is_empty() {
            append.push_str(&format!("  IdentityFile {id}\n"));
        }
        if !io.is_empty() {
            append.push_str(&format!("  IdentitiesOnly {io}\n"));
        }
        let wr = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&f)
            .and_then(|mut h| h.write_all(append.as_bytes()));
        if wr.is_err() {
            die(1, &format!("cannot write {}", f.display()));
        }
    }
    if !ssh_ok(&a, None) {
        die(
            1,
            &format!("{a} ({ip}) does not answer ssh; try: ssh {a} true"),
        );
    }
    let (_, conf_path) = conf_paths();
    let text = fs::read_to_string(&conf_path).unwrap_or_default();
    let mut v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|_| die(1, &format!("cannot save workers[{i}].vpn")));
    let Some(obj) = v
        .get_mut("workers")
        .and_then(Value::as_array_mut)
        .and_then(|ws| ws.get_mut(i))
        .and_then(Value::as_object_mut)
    else {
        die(1, &format!("cannot save workers[{i}].vpn"));
    };
    obj.insert("vpn".into(), Value::String(a.clone()));
    let newtext = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n";
    if save_valid(&conf_path, &newtext, true).is_err() {
        die(1, &format!("cannot save workers[{i}].vpn"));
    }
    println!("{a}");
    0
}
