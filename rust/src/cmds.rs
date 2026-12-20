//! claim, release, switch, check.
use crate::node::{Ctx, json_file, mtime_ms, sput};
use crate::{alive, clean_label, die, iso, js, jsn, now_ms, now_s, usage, uuid};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

/// claim's one try (K22): full, or a free slot that is an older ticket's turn, both refuse.
fn ctry(ctx: &Ctx, m: &str, i: usize, pid: i64, myq: Option<&str>) -> Result<String, &'static str> {
    if ctx.used(m) >= ctx.wmax(i) {
        Err("full")
    } else if ctx.qahead(m, myq) {
        Err("turn")
    } else {
        ctx.slot(m, pid, ctx.wmax(i)).ok_or("full")
    }
}

/// U75 (K24): every refused claim leaves one TAB line for T-34: time, worker, full|turn, label. Not jobs.jsonl.
fn cbusy(ctx: &Ctx, why: &str, m: &str, label: &str) -> ! {
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ctx.st.join("claim-busy.log"))
    {
        let _ = writeln!(f, "{}\t{m}\t{why}\t{label}", iso(now_s()));
    }
    die(1, &format!("{m} is busy"))
}

fn val(args: &[String], k: usize) -> String {
    args.get(k + 1).cloned().unwrap_or_else(|| usage())
}

pub fn claim(ctx: &Ctx, args: &[String]) -> i32 {
    let m = args.first().cloned().unwrap_or_default();
    let (mut label, mut c, mut quiet, mut excl, mut wait) =
        (String::new(), String::new(), false, false, false);
    let mut pid = std::os::unix::process::parent_id().to_string();
    let mut k = 1;
    while let Some(a) = args.get(k) {
        match a.as_str() {
            "--label" | "--cmd" | "--pid" => {
                let v = val(args, k);
                match a.as_str() {
                    "--label" => label = v,
                    "--cmd" => c = v,
                    _ => pid = v,
                }
                k += 2;
                continue;
            }
            "--quiet" => quiet = true,
            "--exclusive" => excl = true,
            "--wait" => wait = true,
            a => die(2, &format!("claim: unknown option {a}")),
        }
        k += 1;
    }
    let label = clean_label(&label);
    if m.is_empty() || label.is_empty() {
        die(2, "claim needs <worker|host> and --label");
    }
    let Some(pid) = pid
        .parse::<i64>()
        .ok()
        .filter(|_| pid.bytes().all(|b| b.is_ascii_digit()))
    else {
        die(2, "claim: --pid must be a number")
    };
    // The lock lives as long as this pid; a dead pid frees the worker on the next run or claim.
    if !alive(pid) {
        die(2, &format!("claim: pid {pid} is not running"));
    }
    let cmd = if c.is_empty() { label.clone() } else { c };
    let (mut sl, mut qid, mut qat, mut conn) = (String::new(), None, None, None);
    if m != "host" {
        let i = ctx
            .widx(&m)
            .unwrap_or_else(|| die(2, &format!("unknown worker: {m}")));
        ctx.qsweep();
        if excl {
            // clean, parity: every slot or nothing, never ahead of the queue (TRD U63)
            if ctx.used(&m) != 0 || ctx.qahead(&m, None) {
                die(1, &format!("{m} is busy"));
            }
            for k in 1..=ctx.wmax(i) {
                let s = Ctx::slot_name(&m, k);
                if !ctx.lock(&s, pid) {
                    ctx.unslot(&sl, pid);
                    die(1, &format!("{m} is busy"));
                }
                sl = format!("{sl} {s}");
            }
        } else {
            match ctry(ctx, &m, i, pid, None) {
                Ok(s) => sl = s,
                Err(why) => {
                    if !wait || ctx.qmin() == 0 {
                        cbusy(ctx, why, &m, &label); // K21: no ticket without --wait
                    }
                    let id = uuid();
                    let w = [m.clone()];
                    match ctx.qwait("external", &label, &cmd, &w, &id, Some(pid), |q| {
                        ctry(ctx, &m, i, pid, Some(q)).ok()
                    }) {
                        Ok((s, at)) => (sl, qat) = (s, Some(at)),
                        Err((4, at)) => {
                            ctx.qexpired("external", &label, &cmd, &w, &id, at);
                            return 1;
                        }
                        Err((2, _)) => die(1, &format!("pid {pid} ended while waiting")),
                        Err(_) => die(1, &format!("{m} went off while waiting")),
                    }
                    qid = Some(id);
                }
            }
        }
        match ctx.wstate(i) {
            Ok(c) => conn = Some(c),
            Err(st) => {
                ctx.unslot(&sl, pid);
                die(1, &format!("{m} is {st}"));
            }
        }
    }
    let id = qid.unwrap_or_else(uuid);
    let dir = std::env::current_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let path = conn.as_ref().map_or("null".into(), |c| jsn(&c.path));
    let mut start = format!(
        "{{\"id\":{},\"event\":\"start\",\"ts\":{},\"cmd\":{},\"dir\":{},\"machine\":{},\"fallback\":false,\"pick\":\"claim\",\"label\":{},\"kind\":\"external\",\"quiet\":{quiet},\"path\":{path}",
        js(&id),
        js(&iso(now_s())),
        js(&cmd),
        js(&dir),
        js(&m),
        js(&label)
    );
    if let Some(at) = qat {
        start += &format!(
            ",\"queuedAt\":{},\"waitMs\":{}",
            js(&iso(at / 1000)),
            now_ms() - at
        );
    }
    ctx.rec(&format!("{start}}}"));
    let running = format!(
        "{start},\"startedAt\":{},\"pid\":{pid},\"slot\":{}}}",
        js(&iso(now_s())),
        jsn(sl.trim_start())
    );
    let _ = fs::write(ctx.st.join("running").join(&id), running);
    if let Some(c) = &conn {
        ctx.wpush(c, &m);
    }
    println!("{id}");
    0
}

pub fn release(ctx: &Ctx, args: &[String]) -> i32 {
    let id = args.first().cloned().unwrap_or_default();
    let mut rc = "0".to_string();
    let mut k = 1;
    while let Some(a) = args.get(k) {
        match a.as_str() {
            "--exit" => rc = val(args, k),
            a => die(2, &format!("release: unknown option {a}")),
        }
        k += 2;
    }
    let Some(exit) = rc
        .parse::<u64>()
        .ok()
        .filter(|_| rc.bytes().all(|b| b.is_ascii_digit()))
    else {
        die(2, "release: --exit must be a number")
    };
    let f = ctx.st.join("running").join(&id);
    let safe = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let v = if safe { json_file(&f) } else { None };
    let Some(v) = v.filter(|v| v.get("kind").and_then(Value::as_str) == Some("external")) else {
        die(2, &format!("release: unknown id: {id}"))
    };
    let s = |k: &str| v.get(k).and_then(crate::conf::raw).unwrap_or_default();
    let (m, p) = (s("machine"), s("pid"));
    let sl = v
        .get("slot")
        .and_then(crate::conf::raw)
        .unwrap_or_else(|| m.clone()); // running file from v1.2: slot 1
    let st = if exit == 0 { "ok" } else { "failed" };
    let dur = mtime_ms(&f).map_or(0, |t| now_ms() - t);
    ctx.rec(&format!(
        "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"exit\":{exit},\"durationMs\":{dur},\"status\":\"{st}\"}}",
        js(&id),
        js(&iso(now_s()))
    ));
    let _ = fs::remove_file(&f);
    if m == "host" {
        return 0;
    }
    ctx.unslot(&sl, p.parse().unwrap_or(0));
    if let Some(i) = ctx.widx(&m)
        && let Ok(c) = ctx.wstate(i)
    {
        ctx.wpush(&c, &m);
    }
    0
}

pub fn switch(ctx: &Ctx, args: &[String]) -> i32 {
    let [w, s] = args else { usage() };
    if ctx.widx(w).is_none() {
        die(2, &format!("unknown worker: {w}"));
    }
    let f = ctx.st.join("switch").join(w);
    match s.as_str() {
        "on" => {
            let _ = fs::write(f, "on\n");
        }
        "off" => {
            let _ = fs::write(f, "off\nmanual\n");
            // U77: tell the worker once, detached; a worker out of reach releases by itself after 10 min.
            if let Ok(me) = std::env::current_exe() {
                let _ = Command::new(me)
                    .args(["switch-notify", w])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
        _ => usage(),
    }
    println!("{w}: {s}");
    0
}

/// The detached half of `switch <worker> off`: the worker's ~/.sidekick/switch.json says off.
pub fn switch_notify(ctx: &Ctx, args: &[String]) -> i32 {
    if let Some(i) = args.first().and_then(|w| ctx.widx(w))
        && let Ok(c) = ctx.reach(i)
    {
        c.ok(&sput("off"));
    }
    0
}

pub fn check(ctx: &Ctx, args: &[String]) -> i32 {
    let list: Vec<usize> = match args.first() {
        Some(w) => vec![
            ctx.widx(w)
                .unwrap_or_else(|| die(2, &format!("unknown worker: {w}"))),
        ],
        None => (0..ctx.conf.workers.len()).collect(),
    };
    let mut any = false;
    for i in list {
        let st = match ctx.wstate(i) {
            Ok(c) => {
                any = true;
                format!("on {}", c.path)
            }
            Err(s) => s,
        };
        println!("{} {st}", ctx.name(i));
    }
    if any { 0 } else { 1 }
}
