//! `sidekick run`: pick a worker, send the folder, run there, pull the results back; or run on the host.
use crate::node::{Conn, Ctx, REMOTE_ENV, entries, mtime_ms, quiet};
use crate::{clean_label, die, intr, iso, js, jsn, now_ms, now_s, sq, term, usage, uuid, writable};
use std::collections::VecDeque;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio, exit};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// A worker choice: idx None = the host. `why` is jobs.jsonl "pick"; `cands`/`pwhy` are what the queue waits for.
struct Pick {
    idx: Option<usize>,
    slot: String,
    conn: Option<Conn>,
    why: String,
    cands: Vec<usize>,
    pwhy: String,
}

fn me() -> i64 {
    i64::from(std::process::id())
}

/// Order: --on, --tag, then fewest filled slots, then lowest load (TRD U63).
fn pick(ctx: &Ctx, on: Option<&str>, tag: Option<&str>, skip: &[usize]) -> Pick {
    let nw = ctx.conf.workers.len();
    let (cands, why) = if let Some(o) = on {
        (
            vec![
                ctx.widx(o)
                    .unwrap_or_else(|| die(2, &format!("unknown worker: {o}"))),
            ],
            "on".to_string(),
        )
    } else if let Some(t) = tag {
        let c: Vec<usize> = (0..nw)
            .filter(|&i| {
                ctx.conf
                    .list(&format!("workers.{i}.tags"))
                    .iter()
                    .any(|x| x == t)
            })
            .collect();
        if c.is_empty() {
            die(2, &format!("no worker has tag '{t}'"));
        }
        (c, format!("tag:{t}"))
    } else {
        ((0..nw).collect(), "idle-load".to_string())
    };
    ctx.qsweep();
    let mut seen_on = false;
    let mut ranked = vec![];
    for &i in cands.iter().filter(|i| !skip.contains(i)) {
        let (n, u) = (ctx.name(i), ctx.used(ctx.name(i)));
        if u >= ctx.wmax(i) || ctx.qahead(n, None) {
            seen_on = true;
            continue;
        }
        let Ok(c) = ctx.wstate(i) else { continue };
        seen_on = true;
        let load = c
            .out("sysctl -n vm.loadavg")
            .split_whitespace()
            .nth(1)
            .and_then(|l| l.parse::<f64>().ok());
        ranked.push((u, load.unwrap_or(99.0), i));
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, _, i) in ranked {
        let Some(slot) = ctx.slot(ctx.name(i), me(), ctx.wmax(i)) else {
            continue;
        };
        if let Ok(c) = ctx.wstate(i) {
            return Pick {
                idx: Some(i),
                slot,
                conn: Some(c),
                why: why.clone(),
                cands,
                pwhy: why,
            };
        }
        ctx.unlock(&slot, me());
    }
    let busy = if seen_on { "all-busy" } else { "all-off" };
    Pick {
        idx: None,
        slot: String::new(),
        conn: None,
        why: busy.into(),
        cands,
        pwhy: why,
    }
}

/// A waiting run's turn (U71): no ssh until a slot is held; fewest filled slots first, any off skipped.
fn qtry(ctx: &Ctx, cands: &[usize], skip: &[usize], myq: &str) -> Option<(usize, String, Conn)> {
    let mut c: Vec<(usize, usize)> = cands
        .iter()
        .filter(|i| !skip.contains(i))
        .filter_map(|&i| {
            let (n, u) = (ctx.name(i), ctx.used(ctx.name(i)));
            let off = fs::read_to_string(ctx.st.join("switch").join(n))
                .is_ok_and(|s| s.lines().next() == Some("off"));
            (!off && u < ctx.wmax(i) && !ctx.qahead(n, Some(myq))).then_some((u, i))
        })
        .collect();
    c.sort();
    for (_, i) in c {
        let Some(slot) = ctx.slot(ctx.name(i), me(), ctx.wmax(i)) else {
            continue;
        };
        if let Ok(conn) = ctx.wstate(i) {
            return Some((i, slot, conn));
        }
        ctx.unlock(&slot, me());
    }
    None
}

/// R114 U97: the folder against run.vpnMaxMB, measured once, locally, with the run's excludes.
struct Size {
    max: u64,
    /// None = not measured yet; Some(None) = could not be measured.
    bytes: Option<Option<u64>>,
}

impl Size {
    fn big(&mut self, ctx: &Ctx, src: &str, ex: &[String]) -> bool {
        if self.max == 0 {
            return false;
        }
        let max = self.max * 1_048_576;
        self.bytes
            .get_or_insert_with(|| vsize(ctx, src, ex))
            .is_none_or(|b| b >= max)
    }
}

/// Bytes this run would send. The stats line is "Total file size: 4096000 B" (openrsync) or
/// "4,096,000 bytes" (rsync 3.x): keep the digits.
fn vsize(ctx: &Ctx, src: &str, ex: &[String]) -> Option<u64> {
    let d = ctx
        .st
        .join(format!("measure.{}.{}", std::process::id(), now_ms()));
    fs::create_dir(&d).ok()?;
    let out = Command::new("rsync")
        .args(["-a", "--dry-run", "--stats"])
        .args(ex)
        .arg(format!("{src}/"))
        .arg(format!("{}/", d.display()))
        .stderr(Stdio::null())
        .output();
    let _ = fs::remove_dir(&d);
    let out = String::from_utf8_lossy(&out.ok()?.stdout).into_owned();
    let l = out
        .lines()
        .find_map(|l| l.strip_prefix("Total file size:"))?;
    l.chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// `cap <secs> <prog>`: /usr/bin/timeout (or $SIDEKICK_TIMEOUT); without it perl's alarm (exit 142 instead of 124).
pub(crate) fn cap(secs: Option<u32>, prog: &str) -> Command {
    let Some(secs) = secs else {
        return Command::new(prog);
    };
    let t = std::env::var("SIDEKICK_TIMEOUT").unwrap_or_else(|_| "/usr/bin/timeout".into());
    let exe = fs::metadata(&t).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    let mut c = if exe {
        Command::new(&t)
    } else {
        let mut c = Command::new("perl");
        c.args(["-e", "alarm shift; exec @ARGV or exit 127"]);
        c
    };
    c.arg(secs.to_string()).arg(prog);
    c
}

fn code(s: ExitStatus) -> i32 {
    s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
}

/// A command that could not start: bash's messages and exit codes.
fn not_run(p: &str, e: &std::io::Error) -> i32 {
    if e.kind() == ErrorKind::NotFound {
        eprintln!("sidekick: {p}: command not found");
        return 127;
    }
    eprintln!("sidekick: {p}: {e}");
    126
}

/// What the output copies of one step are doing: chunks read so far, copies in the middle of a write.
#[derive(Default)]
struct Flow {
    reads: AtomicU64,
    writing: AtomicUsize,
}

const LOG_MAX: u64 = 52_428_800;
const LOG_KEEP: usize = 1_048_576;

/// T103 U127 (bash `logcap`): copies a child's output to ours and to the job log. The terminal gets every byte;
/// the log stops growing at 50 MB (stdout and stderr share the file, so its size is read from disk) and then keeps
/// the last 1 MB of each stream after a marker line. A reader that went away (EPIPE) ends the copy and closes the
/// pipe, so the command gets SIGPIPE, as when the bash copy dies of it.
fn logcap(
    mut r: impl Read + Send + 'static,
    log: &Path,
    err: bool,
    flow: Arc<Flow>,
    done: mpsc::Sender<()>,
) {
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .ok();
    std::thread::spawn(move || {
        let _done = done;
        let (mut b, mut tail, mut cut) = (vec![0u8; 65536], VecDeque::new(), false);
        loop {
            let n = match r.read(&mut b) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            flow.reads.fetch_add(1, Ordering::SeqCst);
            flow.writing.fetch_add(1, Ordering::SeqCst);
            let w = if err {
                std::io::stderr().write_all(&b[..n])
            } else {
                let mut o = std::io::stdout().lock();
                o.write_all(&b[..n]).and_then(|()| o.flush())
            };
            let gone = w.is_err_and(|e| e.kind() == ErrorKind::BrokenPipe);
            if let (false, Some(f)) = (gone, f.as_mut()) {
                if !cut && f.metadata().is_ok_and(|m| m.len() < LOG_MAX) {
                    let _ = f.write_all(&b[..n]);
                } else {
                    cut = true;
                    tail.extend(&b[..n]);
                    tail.drain(..tail.len().saturating_sub(LOG_KEEP));
                }
            }
            flow.writing.fetch_sub(1, Ordering::SeqCst);
            if gone {
                return; // drops r: the read end closes
            }
        }
        if let (true, Some(f)) = (cut, f.as_mut()) {
            let (a, z) = tail.as_slices();
            let _ = f
                .write_all(b"\nsidekick: log cut at 50 MB; the last 1 MB of this stream follows\n")
                .and_then(|()| f.write_all(a))
                .and_then(|()| f.write_all(z));
        }
    });
}

/// One step of run. With `stoppable`, INT/TERM/HUP to run during the step runs `stop`, then stops the
/// step and its direct children (TRD 18.2 butir 18); the caller reads intr().
fn bgw(mut cmd: Command, log: Option<&Path>, stoppable: bool, stop: &dyn Fn()) -> i32 {
    let n = intr();
    if log.is_some() {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return not_run(&cmd.get_program().to_string_lossy(), &e),
    };
    let (tx, rx) = mpsc::channel();
    let flow = Arc::new(Flow::default());
    if let Some(l) = log {
        if let Some(o) = child.stdout.take() {
            logcap(o, l, false, flow.clone(), tx.clone());
        }
        if let Some(e) = child.stderr.take() {
            logcap(e, l, true, flow.clone(), tx.clone());
        }
    }
    drop(tx);
    let st = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        if stoppable && intr() != n {
            stop();
            quiet({
                let mut k = Command::new("pkill");
                k.args(["-TERM", "-P", &child.id().to_string()]);
                k
            });
            term(child.id());
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // The rest of its output, however slow the reader. Only a pipe a background process keeps open with nothing
    // new for 0.5 s (bash: the copy in a process substitution, not waited for) is left behind.
    let mut seen = flow.reads.load(Ordering::SeqCst);
    while let Err(RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(500)) {
        let now = flow.reads.load(Ordering::SeqCst);
        if now == seen && flow.writing.load(Ordering::SeqCst) == 0 {
            break;
        }
        seen = now;
    }
    st.map_or(1, code)
}

/// What `finish` (the bash EXIT trap) needs once the start line is written.
struct Job<'a> {
    ctx: &'a Ctx,
    id: String,
    t0: i64,
    machine: String,
    slot: String,
    conn: Option<Conn>,
}

impl Job<'_> {
    fn finish(&self, done: bool) {
        let _ = fs::remove_file(self.ctx.st.join("running").join(&self.id));
        if self.machine != "host"
            && self.ctx.unslot(&self.slot, me())
            && let Some(c) = &self.conn
        {
            self.ctx.wpush(c, &self.machine);
        }
        if !done {
            self.ctx.rec(&format!(
                "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"exit\":null,\"durationMs\":{},\"status\":\"interrupted\"}}",
                js(&self.id),
                js(&iso(now_s())),
                now_ms() - self.t0
            ));
        }
    }
}

/// BSD 12.4: the last 2000 lines AND every line of the last 8 days (`cut` = YYYY-MM-DD), so `stats` week never
/// loses the running week. A line's day is the 10 characters after its first `"ts":"` that starts a date (bash awk).
fn pruned(s: &str, cut: &str) -> String {
    let l: Vec<&str> = s.lines().collect();
    let n = l.len().saturating_sub(2000);
    fn day(x: &str) -> Option<&[u8]> {
        let b = x.as_bytes();
        x.match_indices("\"ts\":\"")
            .map(|(i, _)| i + 6)
            .find(|&i| b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'-'))
            .map(|i| &b[i..b.len().min(i + 10)])
    }
    l.iter()
        .enumerate()
        .filter(|&(i, x)| i >= n || day(x).is_some_and(|d| d >= cut.as_bytes()))
        .map(|(_, x)| format!("{x}\n"))
        .collect()
}

fn prune(ctx: &Ctx) {
    let j = ctx.st.join("jobs.jsonl");
    if fs::metadata(&j).is_ok_and(|m| m.len() > 1_048_576)
        && let Ok(s) = fs::read_to_string(&j)
    {
        let tmp = j.with_extension("jsonl.tmp");
        if fs::write(&tmp, pruned(&s, &iso(now_s() - 8 * 86_400)[..10])).is_ok() {
            let _ = fs::rename(&tmp, &j);
        }
    }
    for f in entries(&ctx.st.join("logs")) {
        if f.is_file() && mtime_ms(&f).is_some_and(|m| (now_ms() - m) / 86_400_000 > 30) {
            let _ = fs::remove_file(f);
        }
    }
}

fn md5_8(s: &str) -> String {
    let out = Command::new("md5").args(["-q", "-s", s]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).chars().take(8).collect())
        .unwrap_or_default()
}

pub fn run(ctx: &Ctx, args: &[String]) -> i32 {
    let (mut on, mut tag, mut auto) = (None, None, false);
    let mut label = std::env::var("SIDEKICK_LABEL").unwrap_or_default();
    let mut k = 0;
    while let Some(a) = args.get(k) {
        match a.as_str() {
            "--on" | "--label" | "--tag" => {
                let v = args.get(k + 1).cloned().unwrap_or_else(|| usage());
                match a.as_str() {
                    "--on" => on = Some(v),
                    "--tag" => tag = Some(v),
                    _ => label = v,
                }
                k += 2;
            }
            "--auto" => {
                auto = true;
                k += 1;
            }
            "--" => {
                k += 1;
                break;
            }
            "-h" | "--help" => usage(),
            a if a.starts_with('-') => die(
                2,
                &format!("run: unknown option {a} (put -- before a command that starts with -)"),
            ),
            _ => break,
        }
    }
    let argv = &args[k..];
    if argv.is_empty() {
        usage();
    }
    let label = clean_label(&label);
    let cmdline = argv.join(" ");
    let srcp = std::env::current_dir().unwrap_or_default();
    let src = srcp.display().to_string();
    let job = uuid();
    let mut t0 = now_ms();
    let root = fs::canonicalize(&ctx.conf.data).map(|r| r.display().to_string());
    let inside = root.is_ok_and(|r| format!("{src}/").starts_with(&format!("{r}/")));
    // v1.4 U119: an automatic job outside dataRoot or in a .sidekick-local folder is the real program, here, unlogged.
    let areal = std::env::var("SIDEKICK_AUTO_REAL").unwrap_or_default();
    if auto && (!inside || !writable(&srcp) || srcp.join(".sidekick-local").exists()) {
        let x = if areal.is_empty() { &argv[0] } else { &areal };
        let e = Command::new(x)
            .args(&argv[1..])
            .env("SIDEKICK_AUTO", "0")
            .env_remove("SIDEKICK_AUTO_REAL")
            .exec();
        exit(not_run(x, &e));
    }
    if !inside || !writable(&srcp) {
        ctx.rec(&format!(
            "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"cmd\":{},\"dir\":{},\"machine\":null,\"exit\":3,\"durationMs\":0,\"status\":\"rejected\"}}",
            js(&job),
            js(&iso(now_s())),
            js(&cmdline),
            js(&src)
        ));
        die(
            3,
            &format!(
                "{src} is outside dataRoot ({}) or not writable; move the project there first",
                ctx.conf.data
            ),
        );
    }
    let ex: Vec<String> = ctx
        .excludes()
        .into_iter()
        .filter(|x| !x.is_empty())
        .flat_map(|x| ["--exclude".to_string(), x])
        .collect();
    let vmax = ctx
        .conf
        .get("run.vpnMaxMB")
        .and_then(|x| x.parse().ok())
        .unwrap_or(50);
    let mut size = Size {
        max: vmax,
        bytes: None,
    };
    let mut skip: Vec<usize> = vec![];
    let mut p = if ctx.conf.role == "host" {
        pick(ctx, on.as_deref(), tag.as_deref(), &skip)
    } else {
        Pick {
            idx: None,
            slot: String::new(),
            conn: None,
            why: "local".into(),
            cands: vec![],
            pwhy: "local".into(),
        }
    };
    let on_vpn = |p: &Pick| p.conn.as_ref().is_some_and(|c| c.path == "vpn");
    let min_gb: u64 = ctx
        .conf
        .get("run.minDiskGB")
        .and_then(|x| x.parse().ok())
        .unwrap_or(15);
    // A worker whose disk fills up breaks every job on it. Some(GB free) = under the limit; unreadable = send as before.
    let disk_low = |p: &Pick| {
        let c = p.conn.as_ref().filter(|_| min_gb != 0)?;
        let kb: u64 = c
            .out("df -k ~ | awk 'NR==2{print $4}'")
            .trim()
            .parse()
            .ok()?;
        (kb < min_gb * 1_048_576).then_some(kb / 1_048_576)
    };
    let reject_low = |name: &str, gb: u64| -> ! {
        ctx.rec(&format!(
            "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"cmd\":{},\"dir\":{},\"machine\":null,\"exit\":4,\"durationMs\":0,\"status\":\"rejected\"}}",
            js(&job),
            js(&iso(now_s())),
            js(&cmdline),
            js(&src)
        ));
        die(
            4,
            &format!("{name} has {gb} GB free, below run.minDiskGB ({min_gb} GB); not run"),
        )
    };
    let mut low: Option<(String, u64)> = None;
    // K32 U106 (Q60, Q64): a vpn worker the folder is too big for leaves the candidates; pick again from the others.
    // So does a worker with a nearly full disk.
    while let Some(i) = p.idx {
        if let Some(gb) = disk_low(&p) {
            low = Some((ctx.name(i).to_string(), gb));
        } else if !(on_vpn(&p) && size.big(ctx, &src, &ex)) {
            break;
        }
        ctx.unlock(&p.slot, me());
        skip.push(i);
        p = pick(ctx, on.as_deref(), tag.as_deref(), &skip);
    }
    // U97: a full candidate on vpn (state/path) is not waited for either; none left to wait for = the host at once.
    if !skip.is_empty() || (p.why == "all-busy" && vmax != 0) {
        for x in p.cands.clone() {
            let path =
                fs::read_to_string(ctx.st.join("path").join(ctx.name(x))).unwrap_or_default();
            if !skip.contains(&x)
                && p.why == "all-busy"
                && path.split_whitespace().next() == Some("vpn")
                && size.big(ctx, &src, &ex)
            {
                skip.push(x);
            }
        }
        let left = p.cands.iter().any(|x| !skip.contains(x));
        if p.idx.is_none() && !skip.is_empty() && (p.why == "all-off" || !left) {
            if let Some((name, gb)) = &low {
                reject_low(name, *gb);
            }
            p.why = "vpn-large".into();
        }
    }
    // no queue, one worker too full and the others busy: rejected, as when every worker is too full
    if p.why == "all-busy"
        && ctx.qmin() == 0
        && let Some((name, gb)) = &low
    {
        reject_low(name, *gb);
    }
    // K36 Q72: an automatic job never takes the host while a worker is up: queue 0 = exit 4, too big for vpn = exit 1.
    const VPN_BIG: &str = "too big to send over vpn (run.vpnMaxMB), not run";
    if auto && p.why == "all-busy" && ctx.qmin() == 0 {
        die(4, "queue disabled");
    }
    if auto && p.why == "vpn-large" {
        die(1, VPN_BIG);
    }
    let mut qat = None;
    if p.why == "all-busy" && ctx.qmin() != 0 {
        // R85: wait for a slot instead of the host
        let qn: Vec<String> = p
            .cands
            .iter()
            .filter(|x| !skip.contains(x))
            .map(|&x| ctx.name(x).to_string())
            .collect();
        let cands = p.cands.clone();
        match ctx.qwait("run", &label, &cmdline, &qn, &job, None, |myq| {
            qtry(ctx, &cands, &skip, myq)
        }) {
            Ok(((i, slot, conn), at)) => {
                (qat, t0) = (Some(at), now_ms());
                p = Pick {
                    idx: Some(i),
                    slot,
                    conn: Some(conn),
                    why: p.pwhy.clone(),
                    ..p
                };
                // shortcut: a disk that filled up while waiting rejects the job without trying the other workers;
                // pick again here if owners run several workers.
                if let Some(gb) = disk_low(&p) {
                    ctx.unlock(&p.slot, me());
                    reject_low(ctx.name(i), gb);
                }
                if on_vpn(&p) && size.big(ctx, &src, &ex) {
                    // its path changed while waiting
                    ctx.unlock(&p.slot, me());
                    (p.idx, p.why) = (None, "vpn-large".into());
                    p.slot.clear();
                    if auto {
                        die(1, VPN_BIG);
                    }
                }
            }
            Err((4, at)) => {
                ctx.qexpired("run", &label, &cmdline, &qn, &job, at);
                if auto {
                    eprintln!("sidekick: queue expired");
                }
                exit(4);
            }
            Err((_, at)) => {
                if let Some((name, gb)) = &low {
                    reject_low(name, *gb); // still up, only too full
                }
                // R86: every worker it waited for went off -> the host, as v1.2
                (qat, t0) = (Some(at), now_ms());
                (p.idx, p.why) = (None, "all-off".into());
            }
        }
    }
    intr(); // from here INT/TERM/HUP stop the job cleanly (bash: trap 'INTR=...' / 'exit 130')
    let mut machine = "host".to_string();
    let mut rp = String::new();
    if let (Some(i), Some(c)) = (p.idx, p.conn.clone()) {
        machine = ctx.name(i).to_string();
        let b: String = srcp
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || "._-".contains(ch) {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        // T-32: one folder per slot, so two jobs from one folder on one worker never share a copy.
        rp = format!(".sidekick/work/{b}-{}", md5_8(&src));
        if let Some((_, k)) = p.slot.split_once('.') {
            rp = format!("{rp}-{k}");
        }
        // K32 U105 (Q62): over vpn the send gets 120 s; run.vpnMaxMB 0 turns the cap off as well (Q66).
        let capped = c.path == "vpn" && vmax != 0;
        let cf = ctx.st.join("cleanup").join(&machine);
        if let Ok(s) = fs::read_to_string(&cf)
            && !s.is_empty()
        {
            let _ = fs::write(
                &cf,
                s.lines()
                    .filter(|l| *l != rp)
                    .map(|l| format!("{l}\n"))
                    .collect::<String>(),
            );
        }
        let x = if c
            .ssh(&format!("mkdir -p ~/{rp}"))
            .status()
            .is_ok_and(|s| s.success())
        {
            let mut r = cap(capped.then_some(120), "rsync");
            r.args(["-a", "--delete"])
                .args(&ex)
                .arg("-e")
                .arg(c.sshe())
                .arg(format!("{src}/"))
                .arg(format!("{}:{rp}/", c.host));
            bgw(r, None, true, &|| {})
        } else {
            1
        };
        let clean = |rp: &str| {
            if !ctx.wclean(&c, rp) {
                ctx.wdefer(ctx.name(i), rp);
            }
        };
        if intr() != 0 {
            ctx.unlock(&p.slot, me());
            clean(&rp);
            exit(130);
        }
        if x != 0 {
            // R115: a failed send leaves no copy behind
            ctx.unlock(&p.slot, me());
            clean(&rp);
            if auto {
                die(
                    1,
                    &format!(
                        "sync failed to {machine}, not run (automatic jobs never fall back to this Mac while a worker is up)"
                    ),
                );
            }
            (machine, p.idx) = ("host".into(), None);
            p.slot.clear();
            if capped && (x == 124 || x == 142) {
                p.why = "vpn-slow".into();
            } else {
                p.why = "sync-failed".into();
                eprintln!("sidekick: sync failed, running on this Mac");
            }
        }
    }
    let fallback = p.idx.is_none() && ctx.conf.role == "host";
    match p.why.as_str() {
        "vpn-large" => match size.bytes.flatten() {
            None => eprintln!("sidekick: cannot measure the folder for vpn, running on this Mac"),
            Some(b) => eprintln!(
                "sidekick: {} MB to send over vpn (limit {vmax} MB, run.vpnMaxMB), running on this Mac",
                b.div_ceil(1_048_576)
            ),
        },
        "vpn-slow" => {
            eprintln!("sidekick: sending over vpn took more than 120 s, running on this Mac")
        }
        "local" => {}
        w if p.idx.is_none() => {
            eprintln!("sidekick: no worker available ({w}), running on this Mac")
        }
        _ => {}
    }

    prune(ctx);
    let log = ctx.st.join("logs").join(format!("{job}.log"));
    let path = match &p.conn {
        Some(c) if machine != "host" => js(&c.path),
        _ => "null".into(),
    };
    let mut start = format!(
        "{{\"id\":{},\"event\":\"start\",\"ts\":{},\"cmd\":{},\"dir\":{},\"machine\":{},\"fallback\":{fallback},\"pick\":{},\"label\":{},\"kind\":\"run\",\"quiet\":false,\"path\":{path}",
        js(&job),
        js(&iso(now_s())),
        js(&cmdline),
        js(&src),
        js(&machine),
        js(&p.why),
        jsn(&label)
    );
    if let Some(at) = qat {
        start += &format!(
            ",\"queuedAt\":{},\"waitMs\":{}",
            js(&iso(at / 1000)),
            t0 - at
        );
    }
    if auto {
        start += ",\"auto\":true";
    }
    ctx.rec(&format!("{start}}}"));
    // BSD §2: the app needs startedAt; slot: TRD U63
    let running = format!(
        "{start},\"startedAt\":{},\"pid\":{},\"slot\":{}}}",
        js(&iso(now_s())),
        me(),
        jsn(&p.slot)
    );
    let _ = fs::write(ctx.st.join("running").join(&job), running);
    let j = Job {
        ctx,
        id: job.clone(),
        t0,
        machine: machine.clone(),
        slot: p.slot.clone(),
        conn: p.conn.clone(),
    };

    let (rc, mut st);
    match (&p.conn, machine != "host") {
        (Some(c), true) => {
            // U98: the job writes its pid next to the run folder (not in it, so it is never pulled), then becomes the command.
            let words: Vec<String> = argv.iter().map(|a| sq(a)).collect();
            let remote = format!(
                "{} cd ~/{rp} && {REMOTE_ENV} SIDEKICK_JOB={job} caffeinate -i /bin/sh -c 'echo $$ > \"$0\"; exec \"$@\"' ~/{rp}.pid {}",
                ctx.wput(&machine),
                words.join(" ")
            );
            let mut s = Command::new("ssh");
            s.arg("-n")
                .args(c.opts())
                .arg(&c.host)
                .arg(remote)
                .env_remove("SIDEKICK_AUTO_REAL");
            // R115 Q65: run stopped while the job runs = stop it on the worker first (it and its direct children).
            // shortcut: grandchildren of the job are not followed; a process group needs setsid (not on macOS).
            let jobstop = || {
                c.ok(&format!(
                    "p=$(cat ~/{rp}.pid 2>/dev/null) && {{ pkill -TERM -P $p; kill -TERM $p; }}"
                ));
            };
            rc = bgw(s, Some(&log), true, &jobstop);
            // shortcut: ssh reports a dropped connection as 255, so a command that itself exits 255 is logged as interrupted.
            st = match rc {
                0 => "ok",
                255 => "interrupted",
                _ => "failed",
            };
            let x = intr();
            let mut pull = Command::new("rsync");
            // -u: never overwrite a host file that is newer than the worker copy.
            pull.args(["-a", "-u"])
                .args(&ex)
                .arg("-e")
                .arg(c.sshe())
                .arg(format!("{}:{rp}/", c.host))
                .arg(format!("{src}/"));
            if bgw(pull, None, true, &|| {}) == 0 && intr() == x {
                if !ctx.wclean(c, &rp) {
                    ctx.wdefer(&machine, &rp);
                }
            } else {
                if st != "interrupted" {
                    st = "pull-failed";
                }
                eprintln!("sidekick: could not pull results; they are still on {machine}:~/{rp}");
            }
        }
        _ => {
            // U119: SIDEKICK_JOB stops a shim inside the job from sending it again; an automatic job runs the real program.
            let prog = if auto && !areal.is_empty() {
                &areal
            } else {
                &argv[0]
            };
            let mut c = Command::new(prog);
            c.args(&argv[1..])
                .current_dir(&srcp)
                .env("PWD", &src)
                .env("SIDEKICK_JOB", &job)
                .env_remove("SIDEKICK_AUTO_REAL");
            rc = bgw(c, Some(&log), false, &|| {});
            st = if rc == 0 { "ok" } else { "failed" };
        }
    }
    if intr() != 0 {
        j.finish(false); // recorded as interrupted
        exit(130);
    }
    ctx.rec(&format!(
        "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"exit\":{rc},\"durationMs\":{},\"status\":\"{st}\"}}",
        js(&job),
        js(&iso(now_s())),
        now_ms() - t0
    ));
    j.finish(true);
    rc
}

#[cfg(test)]
mod tests {
    use super::pruned;

    #[test]
    fn prune_keeps_2000_lines_and_the_last_8_days() {
        let line = |i: usize, d: &str| format!(r#"{{"id":"p{i}","ts":"{d}T10:00:00+07:00"}}"#);
        let mut s: String = (0..10).map(|i| line(i, "2026-12-15") + "\n").collect();
        // the day is the first "ts" that starts a date: q is recent, r is old
        s += "{\"id\":\"q\",\"ts\":\"x\",\"y\":{\"ts\":\"2026-12-15\"}}\n";
        s += "{\"id\":\"r\",\"ts\":\"2026-01-01\",\"y\":{\"ts\":\"2026-12-15\"}}\n";
        s += &(12..3000)
            .map(|i| line(i, "2026-01-01") + "\n")
            .collect::<String>();
        let out = pruned(&s, "2026-12-12");
        let ids: Vec<&str> = out.lines().map(|l| &l[7..l.find("\",").unwrap()]).collect();
        assert_eq!(ids.len(), 11 + 2000);
        assert_eq!(&ids[9..12], ["p9", "q", "p1000"]);
        assert_eq!(ids.last(), Some(&"p2999"));
    }
}
