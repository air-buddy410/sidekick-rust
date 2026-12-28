//! Shared state under $SIDEKICK_HOME/state: worker reachability, slot locks, the queue, running jobs.
use crate::conf::Conf;
use crate::{alive, die, intr, iso, js, jsn, now_ms, now_s, sq};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

pub const SSHO: [&str; 8] = [
    "-o",
    "BatchMode=yes",
    "-o",
    "ConnectTimeout=3",
    "-o",
    "ServerAliveInterval=5",
    "-o",
    "ServerAliveCountMax=3",
];
/// Non-interactive ssh does not load the user's shell profile, so Homebrew and ~/.local/bin are missing.
pub const REMOTE_ENV: &str = r#"[ -x /opt/homebrew/bin/brew ] && eval "$(/opt/homebrew/bin/brew shellenv)"; export PATH="$HOME/.local/bin:$PATH";"#;

/// One live path to a worker: `path` is cable, lan or vpn; `ip` overrides the alias' HostName (cable).
#[derive(Clone)]
pub struct Conn {
    pub path: String,
    pub host: String,
    pub ip: Option<String>,
}

impl Conn {
    pub fn opts(&self) -> Vec<String> {
        let mut o: Vec<String> = SSHO.iter().map(|s| s.to_string()).collect();
        if let Some(ip) = &self.ip {
            o.extend(["-o".into(), format!("HostName={ip}")]);
        }
        o
    }

    /// `ssh <opts> <host> <remote>` with stdin from /dev/null.
    pub fn ssh(&self, remote: &str) -> Command {
        let mut c = Command::new("ssh");
        c.args(self.opts())
            .arg(&self.host)
            .arg(remote)
            .stdin(Stdio::null());
        c
    }

    /// The remote command succeeded; its output is dropped.
    pub fn ok(&self, remote: &str) -> bool {
        quiet(self.ssh(remote))
    }

    /// The remote command's stdout, whatever its exit code.
    pub fn out(&self, remote: &str) -> String {
        self.ssh(remote)
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    }

    /// The `-e` value for rsync.
    pub fn sshe(&self) -> String {
        format!("ssh {}", self.opts().join(" "))
    }
}

pub fn quiet(mut c: Command) -> bool {
    c.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_default()
}

fn line(p: &Path, n: usize) -> String {
    read(p).lines().nth(n).unwrap_or("").to_string()
}

pub fn mtime_ms(p: &Path) -> Option<i64> {
    let t = fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64)
}

/// Directory entries sorted by name, as a bash glob lists them.
pub fn entries(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(d)
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

pub fn json_file(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

pub struct Ctx {
    pub conf: Conf,
    pub st: PathBuf,
    /// The command line verb: check, status, run and claim try every path in order (reach).
    pub cmd: String,
}

/// $SIDEKICK_HOME (or the default app folder) and the config path ($SIDEKICK_CONFIG).
pub fn conf_paths() -> (PathBuf, PathBuf) {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let home = env("SIDEKICK_HOME").map_or_else(
        || {
            PathBuf::from(env("HOME").unwrap_or_default())
                .join("Library/Application Support/Sidekick")
        },
        PathBuf::from,
    );
    let path = env("SIDEKICK_CONFIG").map_or_else(|| home.join("config.json"), PathBuf::from);
    (home, path)
}

impl Ctx {
    pub fn try_load(cmd: &str) -> Result<Ctx, String> {
        let (home, path) = conf_paths();
        if !path.is_file() {
            return Err(format!(
                "no config at {} (see config.example.json)",
                path.display()
            ));
        }
        let conf = Conf::parse(&read(&path))?;
        let st = home.join("state");
        for d in [
            "switch",
            "lock",
            "running",
            "logs",
            "cable",
            "watch/outbox",
            "clean",
            "queue",
            "health",
            "path",
            "cleanup",
        ] {
            let _ = fs::create_dir_all(st.join(d));
        }
        Ok(Ctx {
            conf,
            st,
            cmd: cmd.into(),
        })
    }

    pub fn load(cmd: &str) -> Ctx {
        Ctx::try_load(cmd).unwrap_or_else(|e| die(2, &e))
    }

    pub fn name(&self, i: usize) -> &str {
        &self.conf.workers[i]
    }

    pub fn widx(&self, n: &str) -> Option<usize> {
        self.conf.workers.iter().position(|w| w == n)
    }

    pub fn wmax(&self, i: usize) -> usize {
        self.conf
            .w(i, "maxJobs")
            .and_then(|x| x.parse().ok())
            .unwrap_or(2)
    }

    pub fn rec(&self, l: &str) {
        let f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.st.join("jobs.jsonl"));
        if let Ok(mut f) = f {
            let _ = f.write_all(format!("{l}\n").as_bytes());
        }
    }

    pub fn excludes(&self) -> Vec<String> {
        let x = self.conf.list("syncExclude");
        if x.is_empty() {
            vec!["node_modules".into(), ".DS_Store".into()]
        } else {
            x
        }
    }

    /// find(1) arguments that keep the syncExclude names in a worker's run folder.
    pub fn keep(&self) -> String {
        self.excludes()
            .iter()
            .filter(|x| !x.is_empty())
            .map(|x| format!(" ! -name {}", sq(x)))
            .collect()
    }

    // ---- reach: cable, then LAN, then VPN (U100 path record, one retry) ----

    /// A live path to worker i. Err carries every path's ssh error (U64 reads "Permission denied" from it).
    pub fn reach(&self, i: usize) -> Result<Conn, String> {
        let rec = read(&self.st.join("path").join(self.name(i)));
        let mut it = rec.split_whitespace();
        let (rp, ra) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        let ps = self
            .conf
            .get("pollSeconds")
            .and_then(|p| p.parse::<i64>().ok())
            .unwrap_or(30);
        let young = ra.parse::<i64>().is_ok_and(|a| now_s() - a <= 2 * ps);
        let rp = if young && !rp.is_empty() {
            Some(rp.to_string())
        } else {
            None
        };
        let mut err = String::new();
        if !matches!(
            self.cmd.as_str(),
            "check" | "status" | "doctor" | "run" | "claim"
        ) && let Some(p) = &rp
        {
            match self.ptry(i, p, None) {
                Ok(c) => return Ok(c),
                Err(e) => err += &e,
            }
        }
        for p in ["cable", "lan", "vpn"] {
            match self.ptry(i, p, None) {
                Ok(c) => return Ok(c),
                Err(e) => err += &e,
            }
        }
        if locked_out(&err) {
            return Err(err);
        }
        match &rp {
            Some(p) => self.ptry(i, p, Some(8)).map_err(|e| err + &e),
            None => Err(err),
        }
    }

    /// One path; ssh takes the first value of an option, so the longer timeout goes first.
    fn ptry(&self, i: usize, p: &str, timeout: Option<u32>) -> Result<Conn, String> {
        let Some(a) = self.conf.w(i, p) else {
            return Err(String::new());
        };
        let cable = self.st.join("cable").join(self.name(i));
        let ip = (p == "cable")
            .then(|| read(&cable).trim_end().to_string())
            .filter(|s| !s.is_empty());
        let mut c = Command::new("ssh");
        if let Some(t) = timeout {
            c.arg("-o").arg(format!("ConnectTimeout={t}"));
        }
        let mut conn = Conn {
            path: p.into(),
            host: a,
            ip,
        };
        c.args(conn.opts())
            .arg(&conn.host)
            .arg("true")
            .stdin(Stdio::null());
        let out = c.output().map_err(|e| format!("{e}\n"))?;
        if !out.status.success() {
            let mut e = String::from_utf8_lossy(&out.stdout).into_owned();
            e += &String::from_utf8_lossy(&out.stderr);
            return Err(e + "\n");
        }
        if p == "lan" {
            let _ = self.recable(i, &mut conn);
        }
        let _ = fs::write(
            self.st.join("path").join(self.name(i)),
            format!("{} {}\n", conn.path, now_s()),
        );
        Ok(conn)
    }

    /// Thunderbolt Bridge addresses are link-local and change on every replug or reboot (R14).
    pub(crate) fn recable(&self, i: usize, conn: &mut Conn) -> bool {
        let Some(a) = self.conf.w(i, "cable") else {
            return false;
        };
        let f = self.st.join("cable").join(self.name(i));
        let ip = conn
            .out("ifconfig bridge0 2>/dev/null | awk '/inet /{print $2; exit}'")
            .trim()
            .to_string();
        if ip.is_empty() || ip == read(&f).trim_end() {
            return false;
        }
        let c = Conn {
            path: "cable".into(),
            host: a,
            ip: Some(ip.clone()),
        };
        if c.ok("true") {
            let _ = fs::write(&f, format!("{ip}\n"));
            *conn = c;
            true
        } else {
            false
        }
    }

    /// Updates worker i's switch file. Ok = on; Err = "off manual" | "off unreachable <since>" | "off locked <since>".
    /// A manual off stays off; an unreachable worker turns itself back on once it answers.
    pub fn wstate(&self, i: usize) -> Result<Conn, String> {
        let n = self.name(i);
        let f = self.st.join("switch").join(n);
        let (s, mut r) = (line(&f, 0), line(&f, 1));
        if s == "off" && r == "manual" {
            return Err("off manual".into());
        }
        let seen = self.st.join("health").join(format!("{n}.seen"));
        match self.reach(i) {
            Ok(c) => {
                let _ = fs::write(&f, "on\n");
                let _ = fs::write(&seen, format!("{}\n", now_s()));
                Ok(c)
            }
            Err(e) => {
                // U64: a refused key on a worker that answered before = held at the FileVault screen.
                if locked_out(&e) && seen.exists() {
                    if !r.starts_with("locked") {
                        r = format!("locked {}", iso(now_s()));
                    }
                } else if !r.starts_with("unreachable") {
                    r = format!("unreachable {}", iso(now_s()));
                }
                let _ = fs::write(&f, format!("off\n{r}\n"));
                Err(format!("off {r}"))
            }
        }
    }

    // ---- slots: lock/<name> is slot 1, lock/<name>.<k> slot k; a symlink whose target is the owner pid ----

    fn lockp(&self, s: &str) -> PathBuf {
        self.st.join("lock").join(s)
    }

    fn owner(&self, s: &str) -> Option<String> {
        fs::read_link(self.lockp(s))
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    }

    pub fn locked(&self, s: &str) -> bool {
        self.owner(s)
            .and_then(|p| p.parse().ok())
            .is_some_and(alive)
    }

    /// shortcut: two runs clearing the same stale lock at once can both win; needs a crashed run first. Add flock if seen.
    pub fn lock(&self, s: &str, pid: i64) -> bool {
        if symlink(pid.to_string(), self.lockp(s)).is_ok() {
            return true;
        }
        if self.locked(s) {
            return false;
        }
        let _ = fs::remove_file(self.lockp(s));
        symlink(pid.to_string(), self.lockp(s)).is_ok()
    }

    pub fn unlock(&self, s: &str, pid: i64) -> bool {
        self.owner(s).is_some_and(|o| o == pid.to_string())
            && fs::remove_file(self.lockp(s)).is_ok()
    }

    /// Unlocks every slot in a space-separated list; true when the last one was ours.
    pub fn unslot(&self, slots: &str, pid: i64) -> bool {
        slots
            .split_whitespace()
            .fold(false, |_, s| self.unlock(s, pid))
    }

    pub fn used(&self, n: &str) -> usize {
        let dot = format!("{n}.");
        entries(&self.st.join("lock"))
            .iter()
            .filter_map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()))
            .filter(|f| (f == n || f.starts_with(&dot)) && self.locked(f))
            .count()
    }

    pub fn slot_name(n: &str, k: usize) -> String {
        if k == 1 { n.into() } else { format!("{n}.{k}") }
    }

    /// Takes the first free slot of worker n and returns its lock name.
    pub fn slot(&self, n: &str, pid: i64, max: usize) -> Option<String> {
        (1..=max)
            .map(|k| Ctx::slot_name(n, k))
            .find(|s| self.lock(s, pid))
    }

    // ---- queue (R85 R86): one ticket per waiting job in state/queue/<epoch>-<pid>-<id> ----

    pub fn qmin(&self) -> i64 {
        self.conf
            .get("queue.waitMinutes")
            .and_then(|x| x.parse().ok())
            .unwrap_or(60)
    }

    fn tickets(&self) -> Vec<PathBuf> {
        entries(&self.st.join("queue"))
            .into_iter()
            .filter(|p| p.is_file())
            .collect()
    }

    /// Drops tickets of dead waiters and ones past the limit plus a minute (reused pids).
    pub fn qsweep(&self) {
        let lim = (self.qmin() + 1) * 60_000;
        for f in self.tickets() {
            let pid = json_file(&f)
                .and_then(|v| v.get("pid").and_then(Value::as_i64))
                .unwrap_or(0);
            if !alive(pid) || mtime_ms(&f).is_none_or(|m| now_ms() - m > lim) {
                let _ = fs::remove_file(f);
            }
        }
    }

    fn waits_for(f: &Path, n: &str) -> bool {
        json_file(f)
            .and_then(|v| {
                v.get("workers")
                    .and_then(Value::as_array)
                    .map(|w| w.iter().any(|x| x == n))
            })
            .unwrap_or(false)
    }

    /// A ticket older than `mine` (any ticket when None) waits for worker n.
    pub fn qahead(&self, n: &str, mine: Option<&str>) -> bool {
        self.tickets().iter().any(|f| {
            let older = mine.is_none_or(|m| {
                qkey(&f.file_name().unwrap_or_default().to_string_lossy()) < qkey(m)
            });
            older && Ctx::waits_for(f, n)
        })
    }

    pub fn qwaiting(&self, n: &str) -> usize {
        self.tickets()
            .iter()
            .filter(|f| Ctx::waits_for(f, n))
            .count()
    }

    pub fn queue_json(&self) -> String {
        let q: Vec<Value> = self
            .tickets()
            .iter()
            .filter_map(|f| json_file(f))
            .enumerate()
            .map(|(k, mut v)| {
                if let Some(o) = v.as_object_mut() {
                    o.insert("pos".into(), (k + 1).into());
                    o.shift_remove("pid");
                }
                v
            })
            .collect();
        Value::from(q).to_string()
    }

    /// Writes a ticket and polls `try_` until it gets a slot. Ok((slot, entry ms)); Err((rc, entry ms)):
    /// 1 every worker off, 2 the owner pid gone, 4 wait limit passed. INT/TERM/HUP exit 130 without the ticket.
    #[expect(clippy::too_many_arguments, reason = "the bash qwait's own arguments")]
    pub fn qwait<T>(
        &self,
        kind: &str,
        label: &str,
        cmd: &str,
        workers: &[String],
        qid: &str,
        owner: Option<i64>,
        mut try_: impl FnMut(&str) -> Option<T>,
    ) -> Result<(T, i64), (i32, i64)> {
        let poll = std::env::var("SIDEKICK_QUEUE_POLL")
            .ok()
            .and_then(|p| p.parse::<f64>().ok())
            .unwrap_or(2.0);
        let lim = self.qmin() * 60;
        let mut qat = now_ms();
        let me = std::process::id();
        let myq = format!("{:010}-{:05}-{qid}", qat / 1000, me);
        let f = self.st.join("queue").join(&myq);
        let w: Vec<String> = workers.iter().map(|x| js(x)).collect();
        let t = format!(
            "{{\"id\":{},\"kind\":\"{kind}\",\"label\":{},\"cmd\":{},\"workers\":[{}],\"since\":{},\"pid\":{me}}}\n",
            js(qid),
            jsn(label),
            js(cmd),
            w.join(","),
            js(&iso(qat / 1000))
        );
        let tmp = f.with_extension("tmp");
        if fs::write(&tmp, t).is_ok() {
            let _ = fs::rename(&tmp, &f);
        }
        eprintln!(
            "sidekick: every slot is taken, waiting in the queue (up to {} min)",
            self.qmin()
        );
        let mut n = 0;
        let rc = loop {
            let end = now_ms() + (poll * 1000.0) as i64;
            loop {
                if intr() > 0 {
                    let _ = fs::remove_file(&f);
                    std::process::exit(130);
                }
                let left = end - now_ms();
                if left <= 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(left.min(50) as u64));
            }
            qat = mtime_ms(&f).unwrap_or(qat);
            if now_s() - qat / 1000 >= lim {
                break Err(4);
            }
            if owner.is_some_and(|p| !alive(p)) {
                break Err(2);
            }
            n += 1;
            if n % 15 == 0 {
                // every worker is checked (count, not any): each one's switch file gets updated
                let on = workers
                    .iter()
                    .filter_map(|x| self.widx(x))
                    .filter(|&i| self.wstate(i).is_ok())
                    .count();
                if on == 0 {
                    break Err(1);
                }
            }
            if let Some(t) = try_(&myq) {
                break Ok(t);
            }
        };
        let _ = fs::remove_file(&f);
        rc.map(|t| (t, qat)).map_err(|e| (e, qat))
    }

    /// The expired line (BSD 9.6): like rejected, plus the wait and the workers it waited for.
    pub fn qexpired(
        &self,
        kind: &str,
        label: &str,
        cmd: &str,
        workers: &[String],
        qid: &str,
        qat: i64,
    ) {
        let w: Vec<String> = workers.iter().map(|x| js(x)).collect();
        let dir = std::env::current_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        self.rec(&format!(
            "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"cmd\":{},\"dir\":{},\"machine\":null,\"exit\":null,\"durationMs\":0,\"status\":\"expired\",\"waitMs\":{},\"label\":{},\"kind\":\"{kind}\",\"workers\":[{}]}}",
            js(qid),
            js(&iso(now_s())),
            js(cmd),
            js(&dir),
            now_ms() - qat,
            jsn(label),
            w.join(",")
        ));
        eprintln!(
            "sidekick: waited {} min for a slot, not run anywhere",
            self.qmin()
        );
    }

    // ---- running jobs: state/running/<id>, mirrored to the worker's ~/.sidekick/running.json (R23) ----

    /// The jobs this host has on worker m, as the worker's ~/.sidekick/running.json (BSD §6.2).
    pub fn wrunning(&self, m: &str) -> String {
        let jobs: Vec<String> = entries(&self.st.join("running"))
            .iter()
            .filter_map(|f| Some((f, json_file(f)?)))
            .filter(|(_, v)| {
                str_of(v, "machine") == m && v.get("pid").and_then(Value::as_i64).is_some_and(alive)
            })
            .map(|(f, v)| {
                format!(
                    "{{\"id\":{},\"label\":{},\"cmd\":{},\"since\":{}}}",
                    js(&f.file_name().unwrap_or_default().to_string_lossy()),
                    jsn(str_of(&v, "label")),
                    js(str_of(&v, "cmd")),
                    js(str_of(&v, "startedAt"))
                )
            })
            .collect();
        format!(
            "{{\"ts\":{},\"jobs\":[{}]}}",
            js(&iso(now_s())),
            jobs.join(",")
        )
    }

    /// Remote snippet that replaces the worker's running.json atomically; never fails the command it is part of.
    pub fn wput(&self, m: &str) -> String {
        format!(
            "(mkdir -p ~/.sidekick && printf %s {} > ~/.sidekick/running.json.tmp && mv -f ~/.sidekick/running.json.tmp ~/.sidekick/running.json) 2>/dev/null;",
            sq(&self.wrunning(m))
        )
    }

    pub fn wpush(&self, c: &Conn, m: &str) {
        c.ok(&self.wput(m));
    }

    /// Drops running files of dead pids (recorded as interrupted); the rest, comma-joined.
    pub fn running_json(&self) -> String {
        let mut out = vec![];
        for f in entries(&self.st.join("running"))
            .into_iter()
            .filter(|f| f.is_file())
        {
            let body = read(&f);
            let pid = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v.get("pid").and_then(Value::as_i64));
            if pid.is_some_and(alive) {
                out.push(body.trim_end().to_string());
                continue;
            }
            let _ = fs::remove_file(&f);
            self.rec(&format!(
                "{{\"id\":{},\"event\":\"end\",\"ts\":{},\"exit\":null,\"durationMs\":null,\"status\":\"interrupted\"}}",
                js(&f.file_name().unwrap_or_default().to_string_lossy()),
                js(&iso(now_s()))
            ));
        }
        out.join(",")
    }

    // ---- the worker's run folder (U98) ----

    /// Cleans a worker's run folder as a finished job does (syncExclude names stay) and drops its pid file.
    /// `touch`: rsync -a dated the folder like its source, and `clean run` goes by when its last job ended.
    /// Fails only when the worker did not answer.
    pub fn wclean(&self, c: &Conn, rp: &str) -> bool {
        c.ok(&format!(
            "cd ~/{rp} 2>/dev/null && {{ find . -mindepth 1 -maxdepth 1{} -exec rm -rf {{}} + ; touch .; }}; cd; rmdir ~/{rp} 2>/dev/null; rm -f ~/{rp}.pid; true",
            self.keep()
        ))
    }

    /// A folder that could not be cleaned (worker away) waits in state/cleanup/<worker>, one line each.
    pub fn wdefer(&self, m: &str, rp: &str) {
        let f = self.st.join("cleanup").join(m);
        if !read(&f).lines().any(|l| l == rp)
            && let Ok(mut h) = fs::OpenOptions::new().create(true).append(true).open(&f)
        {
            let _ = writeln!(h, "{rp}");
        }
    }

    /// The next status that finds worker m on with no job from this host cleans those folders.
    /// Only lines a run writes (.sidekick/work/<name>) are run (TRD 18.5 butir 2).
    pub fn wcleanup(&self, c: &Conn, m: &str) {
        let f = self.st.join("cleanup").join(m);
        for l in read(&f).lines() {
            let Some(b) = l.strip_prefix(".sidekick/work/") else {
                continue;
            };
            let ok = !b.is_empty()
                && b != "."
                && b != ".."
                && b.bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x));
            if ok && !self.wclean(c, l) {
                return;
            }
        }
        if f.exists() {
            let _ = fs::write(&f, "");
        }
    }
}

/// U64: ssh refused our key, or the FileVault banner.
fn locked_out(e: &str) -> bool {
    e.contains("Permission denied") || e.contains("This system is locked")
}

/// Turn order of a ticket name: <epoch(10)>-<pid(5)>-<id>.
pub fn qkey(b: &str) -> u64 {
    let d = |r: std::ops::Range<usize>| b.get(r).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    d(0..10) * 100_000 + d(11..16)
}

/// U77: the worker switch as the worker sees it (~/.sidekick/switch.json).
pub fn sput(s: &str) -> String {
    format!(
        "(mkdir -p ~/.sidekick && printf %s {} > ~/.sidekick/switch.json.tmp && mv -f ~/.sidekick/switch.json.tmp ~/.sidekick/switch.json) 2>/dev/null;",
        sq(&format!("{{\"switch\":\"{s}\"}}"))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_order_is_epoch_then_pid() {
        assert!(qkey("1766200000-00042-a") < qkey("1766200000-00043-b"));
        assert!(qkey("1766200000-99999-a") < qkey("1766200001-00001-b"));
    }

    fn ctx(dir: &Path) -> Ctx {
        let conf = Conf::parse(r#"{"version":1,"role":"host","dataRoot":"/d","workers":[{"name":"w1","lan":"w1","maxJobs":2}]}"#)
            .ok()
            .unwrap();
        for d in ["lock", "queue", "running"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        Ctx {
            conf,
            st: dir.into(),
            cmd: "run".into(),
        }
    }

    #[test]
    fn slots_and_queue() {
        let dir = std::env::temp_dir().join(format!("sk-node-{}", std::process::id()));
        let c = ctx(&dir);
        let me = std::process::id() as i64;
        assert_eq!(c.slot("w1", me, 2).as_deref(), Some("w1"));
        assert_eq!(c.slot("w1", me, 2).as_deref(), Some("w1.2"));
        assert_eq!(c.slot("w1", me, 2), None);
        assert_eq!(c.used("w1"), 2);
        assert!(!c.unlock("w1", me + 1), "only the owner unlocks");
        assert!(c.unslot("w1 w1.2", me));
        // a lock whose pid is gone is free again
        symlink("999999", c.lockp("w1")).unwrap();
        assert_eq!(c.used("w1"), 0);
        assert_eq!(c.slot("w1", me, 1).as_deref(), Some("w1"));
        c.unlock("w1", me);

        let t = |name: &str, pid: i64| {
            fs::write(
                c.st.join("queue").join(name),
                format!("{{\"id\":\"x\",\"workers\":[\"w1\"],\"pid\":{pid}}}"),
            )
            .unwrap()
        };
        t("0000000001-00001-a", me);
        t("0000000002-00001-b", 999_999);
        assert!(c.qahead("w1", None));
        assert!(!c.qahead("w1", Some("0000000001-00001-a")));
        assert!(c.qahead("w1", Some("0000000002-00001-b")));
        assert!(!c.qahead("w2", None));
        assert_eq!(c.qwaiting("w1"), 2);
        c.qsweep(); // the dead waiter's ticket goes, the live one stays
        assert_eq!(c.queue_json(), r#"[{"id":"x","workers":["w1"],"pos":1}]"#);
        fs::remove_dir_all(&dir).unwrap();
    }
}
