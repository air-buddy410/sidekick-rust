//! `sidekick status [--json]`: the host's view of every worker, the queue and the running jobs.
use crate::node::{Ctx, sput};
use crate::run::cap;
use crate::{iso, js, jsn, now_s, num, sq};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// Printed by every node (worker over ssh, host locally) as key=value lines for metrics_json. Raw numbers.
const METRICS: &str = r#"echo load=$(sysctl -n vm.loadavg | awk '{print $2}')
echo mem=$(memory_pressure -Q 2>/dev/null | awk -F': ' '/percentage/{print $2+0}')
echo memb=$(sysctl -n hw.memsize)
echo disk=$(df -h / | awk 'NR==2{print $4}')
echo diskk=$(df -k / | awk 'NR==2{print $4}')
echo cpu=$(ps -A -o %cpu= | awk -v n="$(sysctl -n hw.ncpu)" '{s+=$1} END{if (n+0 > 0) printf "%.0f", s/n}')
i=$(route -n get "${SSH_CONNECTION%% *}" 2>/dev/null | awk '/interface:/{print $2}')
[ -n "$i" ] && echo iface=$(networksetup -listallhardwareports | awk -v d="Device: $i" '/^Hardware Port:/{p=substr($0,16)} $0==d{print p}')
true"#;

fn ports(ctx: &Ctx) -> Vec<String> {
    ctx.conf
        .list("forwardPorts")
        .into_iter()
        .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        .collect()
}

pub(crate) fn metrics_cmd(ctx: &Ctx) -> String {
    let mut s = String::new();
    if ctx.conf.get("share.url").is_some() {
        s += &format!(
            "mount | grep -qF -- {} && echo ssd=1 || echo ssd=0;",
            sq(&format!(" on {} ", ctx.conf.data))
        );
    }
    for p in ports(ctx) {
        s += &format!(
            " nc -z -G2 127.0.0.1 {p} >/dev/null 2>&1 && echo port{p}=1 || echo port{p}=0;"
        );
    }
    format!("{s}\n{METRICS}")
}

pub(crate) fn kv<'a>(k: &str, out: &'a str) -> &'a str {
    out.lines()
        .find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
        .unwrap_or("")
}

fn metrics_json(ctx: &Ctx, out: &str) -> String {
    let flag = |v: &str| match v {
        "1" => "true",
        "0" => "false",
        _ => "null",
    };
    let ports: Vec<String> = ports(ctx)
        .iter()
        .map(|p| format!("\"{p}\":{}", flag(kv(&format!("port{p}"), out))))
        .collect();
    let (memb, pct, dk) = (
        num(kv("memb", out)),
        num(kv("mem", out)),
        num(kv("diskk", out)),
    );
    let int = |s: &str| s.parse::<i64>().ok();
    let mb = match (int(&memb), int(&pct)) {
        (Some(b), Some(p)) => (b * p / 100).to_string(),
        _ => "null".into(),
    };
    let dk = int(&dk).map_or(dk.clone(), |k| (k * 1024).to_string());
    format!(
        "\"ssd\":{},\"ports\":{{{}}},\"load\":{},\"memFreePct\":{pct},\"diskFree\":{},\"cpuPct\":{},\"memFreeBytes\":{mb},\"diskFreeBytes\":{dk},\"iface\":{}",
        flag(kv("ssd", out)),
        ports.join(","),
        num(kv("load", out)),
        jsn(kv("disk", out)),
        num(kv("cpu", out)),
        jsn(kv("iface", out))
    )
}

fn sh(script: &str) -> String {
    let out = Command::new("bash")
        .arg("-c")
        .arg(script)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The JSON object in `s`, compact, or null (`jq -c 'objects'`).
fn object(s: &str) -> String {
    serde_json::from_str::<Value>(s)
        .ok()
        .filter(Value::is_object)
        .map_or("null".into(), |v| v.to_string())
}

fn cksum(s: &str) -> String {
    use std::io::Write;
    if let Ok(mut c) = Command::new("cksum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = c.stdin.take() {
            let _ = stdin.write_all(s.as_bytes());
        }
        if let Ok(o) = c.wait_with_output()
            && o.status.success()
        {
            return String::from_utf8_lossy(&o.stdout).trim_end().to_string();
        }
    }
    format!("{} {}", s.len(), 0)
}

/// v1.4 U113: the filtered board copy rides the status ssh only when it changed; false removes it.
fn bput(ctx: &Ctx, n: &str, bq: &str, bs: &str) -> String {
    if ctx.conf.get("board.toWorkers").as_deref() == Some("false") {
        let _ = fs::remove_file(ctx.st.join("board-sent").join(n));
        return "rm -f ~/.sidekick/board.json 2>/dev/null;".into();
    }
    if bq.is_empty() {
        return String::new();
    }
    let sent = std::fs::read_to_string(ctx.st.join("board-sent").join(n))
        .map(|s| s.trim_end_matches('\n').to_string())
        .unwrap_or_default();
    if bs == sent {
        return String::new();
    }
    format!(
        "(umask 077; mkdir -p ~/.sidekick && chmod 700 ~/.sidekick && t=$(mktemp ~/.sidekick/.board.XXXXXX) && printf %s {} > \"$t\" && chmod 600 \"$t\" && mv -f \"$t\" ~/.sidekick/board.json && echo board=ok) 2>/dev/null;",
        sq(bq)
    )
}

fn wjson(ctx: &Ctx, i: usize) -> String {
    let n = ctx.name(i);
    let u = ctx.used(n);
    let kind = ctx.conf.w(i, "kind").unwrap_or_default();
    let head = |sw: &str| {
        format!(
            "{{\"name\":{},\"kind\":{},\"switch\":\"{sw}\",",
            js(n),
            jsn(&kind)
        )
    };
    let mid = match ctx.wstate(i) {
        Ok(c) => {
            if u == 0 {
                ctx.wcleanup(&c, n); // U98: folders a run left while this worker was away
            }
            // U77 + K31 U94: the metrics ssh also says the switch is on, rewrites running.json, reads awake.json;
            // v1.4 U113: and pushes the filtered board copy when it changed; cap 20 bounds a remote that hangs.
            let bq = fs::read_to_string(ctx.st.join("board-worker.json")).unwrap_or_default();
            let bs = if bq.is_empty() {
                String::new()
            } else {
                cksum(&bq)
            };
            let out = cap(Some(20), "ssh")
                .args(c.opts())
                .arg(&c.host)
                .arg(format!(
                    "{} {} {} printf 'awake=%s\\n' \"$(cat ~/.sidekick/awake.json 2>/dev/null)\"; {}",
                    sput("on"),
                    ctx.wput(n),
                    bput(ctx, n, &bq, &bs),
                    metrics_cmd(ctx)
                ))
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            let out = out
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            if kv("board", &out) == "ok" {
                let dir = ctx.st.join("board-sent");
                let _ = fs::create_dir_all(&dir);
                let _ = fs::write(dir.join(n), format!("{bs}\n"));
            }
            let mut g = Command::new("ssh");
            g.arg("-G");
            if let Some(ip) = &c.ip {
                g.args(["-o", &format!("HostName={ip}")]);
            }
            let cfg = g
                .arg(&c.host)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            let cfg = cfg
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            let h = cfg
                .lines()
                .find_map(|l| l.strip_prefix("hostname "))
                .unwrap_or("");
            let lat = if h.is_empty() {
                String::new()
            } else {
                let p = Command::new("ping")
                    .args(["-c1", "-t2", "-q", h])
                    .stderr(Stdio::null())
                    .output();
                let p = p
                    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                    .unwrap_or_default();
                p.lines()
                    .find(|l| l.contains("round-trip"))
                    .and_then(|l| l.split('/').nth(4))
                    .unwrap_or("")
                    .to_string()
            };
            format!(
                "{}\"reason\":null,\"since\":null,\"path\":{},\"latencyMs\":{},{},\"awake\":{},",
                head("on"),
                js(&c.path),
                num(&lat),
                metrics_json(ctx, &out),
                object(kv("awake", &out))
            )
        }
        Err(s) => {
            let w: Vec<&str> = s.split_whitespace().collect();
            let reason = w.get(1).copied().unwrap_or("");
            let since = if reason == "manual" {
                let m = crate::node::mtime_ms(&ctx.st.join("switch").join(n));
                m.map(|m| iso(m / 1000)).unwrap_or_default()
            } else {
                w.get(2).map(|s| s.to_string()).unwrap_or_default()
            };
            format!(
                "{}\"reason\":{},\"since\":{},\"path\":null,\"latencyMs\":null,\"ssd\":null,\"ports\":{{}},\"load\":null,\"memFreePct\":null,\"diskFree\":null,\"cpuPct\":null,\"memFreeBytes\":null,\"diskFreeBytes\":null,\"iface\":null,\"awake\":null,",
                head("off"),
                js(reason),
                jsn(&since)
            )
        }
    };
    format!(
        "{mid}\"busy\":{},\"running\":{u},\"maxJobs\":{},\"waiting\":{}}}",
        u > 0,
        ctx.wmax(i),
        ctx.qwaiting(n)
    )
}

/// Free bytes of the volume holding dataRoot: the longest mount point that is a prefix of it.
fn data_free(data: &str) -> String {
    let m = format!("{data}/");
    let df = Command::new("df").arg("-k").stderr(Stdio::null()).output();
    let df = df
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let best = df
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let mp = *f.last()?;
            m.starts_with(&format!("{mp}/"))
                .then(|| (mp.len(), f.get(3).and_then(|a| a.parse::<u64>().ok())))
        })
        .max_by_key(|(len, _)| *len);
    best.and_then(|(_, f)| f)
        .map_or("null".into(), |f| (f * 1024).to_string())
}

/// A worker's own status: metrics, awake.json and the host's job list (BSD §6.7), else caffeinate jobs from ps.
fn worker(ctx: &Ctx) -> i32 {
    let home = std::env::var("HOME").unwrap_or_default();
    let sk = Path::new(&home).join(".sidekick");
    let jobs = fs::read_to_string(sk.join("running.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("jobs").filter(|j| j.is_array()).map(Value::to_string))
        .unwrap_or_else(|| {
            // shortcut: a host that dies mid-job leaves running.json stale until its next job on this worker.
            let ps = Command::new("ps").args(["-Ao", "etime=,args="]).output();
            let ps = ps
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            let j: Vec<String> = ps
                .lines()
                .filter_map(|l| {
                    let mut w = l.split_whitespace();
                    let (t, c, i) = (w.next()?, w.next()?, w.next()?);
                    (c.ends_with("caffeinate") && i == "-i").then(|| {
                        let cmd: Vec<&str> = w.collect();
                        format!("{{\"cmd\":{},\"elapsed\":{}}}", js(&cmd.join(" ")), js(t))
                    })
                })
                .collect();
            format!("[{}]", j.join(","))
        });
    println!(
        "{{\"ts\":{},\"role\":\"{}\",{},\"awake\":{},\"jobs\":{jobs}}}",
        js(&iso(now_s())),
        ctx.conf.role,
        metrics_json(ctx, &sh(&metrics_cmd(ctx))),
        object(&fs::read_to_string(sk.join("awake.json")).unwrap_or_default())
    );
    0
}

pub fn status(ctx: &Ctx) -> i32 {
    if ctx.conf.role != "host" {
        return worker(ctx);
    }
    ctx.qsweep();
    // nothing here may read inside dataRoot: from the app that would raise a removable-volume privacy prompt
    let (workers, host, kind) = std::thread::scope(|s| {
        let w: Vec<_> = (0..ctx.conf.workers.len())
            .map(|i| s.spawn(move || wjson(ctx, i)))
            .collect();
        let h = s.spawn(|| sh(&metrics_cmd(ctx)));
        let k = s.spawn(|| {
            let o = sh("system_profiler SPHardwareDataType 2>/dev/null");
            o.lines()
                .find_map(|l| l.trim().strip_prefix("Model Name: "))
                .unwrap_or("")
                .to_string()
        });
        let w: Vec<String> = w
            .into_iter()
            .map(|t| t.join().unwrap_or_default())
            .collect();
        (
            w,
            h.join().unwrap_or_default(),
            k.join().unwrap_or_default(),
        )
    });
    println!(
        "{{\"ts\":{},\"role\":\"host\",\"dataRoot\":{},\"dataFreeBytes\":{},\"host\":{{\"kind\":{},{}}},\"workers\":[{}],\"queue\":{},\"jobs\":[{}]}}",
        js(&iso(now_s())),
        js(&ctx.conf.data),
        data_free(&ctx.conf.data),
        jsn(&kind),
        metrics_json(ctx, &host),
        workers.join(","),
        ctx.queue_json(),
        ctx.running_json()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conf::Conf;

    #[test]
    fn metrics_from_key_value_lines() {
        let conf = Conf::parse(
            r#"{"version":1,"role":"host","dataRoot":"/d","forwardPorts":[1,"x",3],"workers":[{"name":"w","lan":"w"}]}"#,
        )
        .ok()
        .unwrap();
        let ctx = Ctx {
            conf,
            st: "/nonexistent".into(),
            cmd: "status".into(),
        };
        let out = "port1=1\nport3=0\nssd=1\nload=1.25\nmem=50\nmemb=1000\ndisk=12Gi\ndiskk=10\ncpu=7\nawake={\"b\":1,\"a\":2}\n";
        assert_eq!(
            metrics_json(&ctx, out),
            r#""ssd":true,"ports":{"1":true,"3":false},"load":1.25,"memFreePct":50,"diskFree":"12Gi","cpuPct":7,"memFreeBytes":500,"diskFreeBytes":10240,"iface":null"#
        );
        assert_eq!(
            object(kv("awake", out)),
            r#"{"b":1,"a":2}"#,
            "key order kept"
        );
        assert_eq!(object("[1]"), "null");
        let none = metrics_json(&ctx, "memb={ 1.00 0.00 0.00 }\n");
        assert!(
            none.contains(r#""memFreeBytes":null"#)
                && none.contains(r#""ports":{"1":null,"3":null}"#),
            "{none}"
        );
    }
}
