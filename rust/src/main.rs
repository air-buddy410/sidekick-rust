//! sidekick v1 (Rust): the core CLI of Sidekick 1.4.5 — run, claim, release, switch, check, status.
//! Behavior follows the bash original (`cli/sidekick`); see DECISIONS.md for where it differs.
use std::process::exit;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

mod app;
mod auto;
mod awake;
mod board;
mod clean;
mod cmds;
mod conf;
mod config;
mod doctor;
mod health;
mod mcp;
mod node;
mod quota;
mod run;
mod staticsrv;
mod stats;
mod status;
mod telegram;
mod tools;
mod update;
mod usage;
mod watch;
mod web;
mod websrv;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    match cmd {
        "version" | "--version" => {
            println!("sidekick {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "doctor" => exit(doctor::doctor(&args[1..])),
        "config" => exit(config::config(&args[1..])),
        "ssh-test" => exit(doctor::ssh_test(&args[1..])),
        "mcp" => exit(mcp::mcp(&args[1..])),
        // web-serve: internal login page server child of `watch` (runs before the config is read).
        "web-serve" => exit(websrv::serve(&args[1..])),
        // switch-notify: internal, the detached half of `switch <w> off` (see cmds::switch).
        // board-adaptor: internal, one board source run as a child so it can be timed out.
        "run" | "claim" | "release" | "switch" | "check" | "status" | "switch-notify" | "tools"
        | "files" | "find-cable" | "find-vpn" | "remount" | "awake" | "health" | "stats"
        | "app" | "board" | "usage" | "quota" | "clean" | "telegram" | "board-adaptor" | "auto"
        | "web" | "update" | "watch" => {}
        _ => usage(),
    }
    let rest = &args[1..];
    let ctx = node::Ctx::load(cmd);
    if cmd == "awake" {
        // awake rule needs no worker setting, so it runs anywhere (BSD 9.7).
        if ctx.conf.role != "worker" && rest.first().map(String::as_str) != Some("rule") {
            die(2, "'awake' needs role worker");
        }
    } else if cmd == "update" {
        if rest.first().map(String::as_str) == Some("sync") && ctx.conf.role != "host" {
            die(2, "'update sync' needs role host");
        }
    } else if !matches!(
        cmd,
        "status" | "run" | "board" | "usage" | "quota" | "board-adaptor" | "web"
    ) && !(cmd == "watch" && rest.first().map(String::as_str) != Some("install"))
        && ctx.conf.role != "host"
    {
        die(2, &format!("'{cmd}' needs role host"));
    }
    exit(match cmd {
        "run" => run::run(&ctx, rest),
        "claim" => cmds::claim(&ctx, rest),
        "release" => cmds::release(&ctx, rest),
        "switch" => cmds::switch(&ctx, rest),
        "switch-notify" => cmds::switch_notify(&ctx, rest),
        "check" => cmds::check(&ctx, rest),
        "tools" => tools::tools(&ctx, rest),
        "files" => tools::files(&ctx, rest),
        "find-cable" => doctor::find_cable(&ctx, rest),
        "find-vpn" => doctor::find_vpn(&ctx, rest),
        "remount" => doctor::remount(&ctx, rest),
        "awake" => awake::awake(&ctx, rest),
        "health" => health::health(&ctx, rest),
        "stats" => stats::stats(&ctx, rest),
        "app" => app::app(&ctx, rest),
        "board" => board::board(&ctx, rest),
        "board-adaptor" => board::adaptor(&ctx, rest),
        "usage" => usage::usage(&ctx, rest),
        "quota" => quota::quota(&ctx, rest),
        "clean" => clean::clean(&ctx, rest),
        "telegram" => telegram::telegram(&ctx, rest),
        "auto" => auto::auto(&ctx, rest),
        "web" => web::web(&ctx, rest),
        "update" => update::update(&ctx, rest),
        "watch" => watch::watch(&ctx, rest),
        _ => status::status(&ctx),
    })
}

pub fn usage() -> ! {
    eprint!(
        "\
sidekick — run heavy jobs on a worker Mac; when every slot is taken they wait in a queue, the host only when all are off.
  sidekick run [--on <worker>] [--tag <tag>] [--label <t>] [--] <command...>   run from a folder inside dataRoot; exit 4 = waited queue.waitMinutes, not run
  sidekick claim <worker|host> --label <t> [--cmd <t>] [--quiet] [--pid <n>] [--wait] [--exclusive]   job run elsewhere; prints its id
  sidekick release <id> [--exit <n>]                         end a claimed job, free the worker
  sidekick switch <worker> on|off                            worker leaves / comes back
  sidekick check [<worker>]                                  one line per worker
  sidekick status [--json]                                   full status as JSON
  sidekick version                                           this CLI's version
Config: $SIDEKICK_HOME/config.json (default ~/Library/Application Support/Sidekick).
"
    );
    exit(2)
}

pub fn die(code: i32, msg: &str) -> ! {
    eprintln!("sidekick: {msg}");
    exit(code)
}

/// jq truthiness: only null and false are falsy.
pub fn truthy(v: &serde_json::Value) -> bool {
    !(v.is_null() || v == &serde_json::Value::Bool(false))
}

/// sqlite3 -json read-only, with the bash `sq` retry: mode=ro, sleep 0.2, mode=ro, then
/// immutable=1 only when there is no WAL content. Err is "<basename>: cannot open read-only".
pub fn sql_json(db: &str, sql: &str, to: Option<u32>) -> Result<serde_json::Value, String> {
    use std::process::{Command, Stdio};
    let run = |uri: String| -> Result<serde_json::Value, ()> {
        let mut c = Command::new("sqlite3");
        c.arg("-json").arg(uri);
        if let Some(t) = to {
            c.arg(format!(".timeout {t}"));
        }
        let out = c
            .arg(sql)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|_| ())?;
        if !out.status.success() {
            return Err(());
        }
        let s = String::from_utf8_lossy(&out.stdout);
        let s = s.trim();
        if s.is_empty() {
            return Ok(serde_json::Value::Array(vec![]));
        }
        serde_json::from_str(s).map_err(|_| ())
    };
    let uri = format!("file:{db}?mode=ro");
    let mut r = run(uri.clone()).or_else(|_| {
        std::thread::sleep(std::time::Duration::from_millis(200));
        run(uri)
    });
    if r.is_err() {
        let wal = format!("{db}-wal");
        let has_wal = std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0);
        if !has_wal {
            r = run(format!("file:{db}?immutable=1"));
        }
    }
    r.map_err(|_| {
        let b = std::path::Path::new(db)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(db);
        format!("{b}: cannot open read-only")
    })
}

/// `qnow`: SIDEKICK_CLOCK ("YYYY-MM-DD HH:MM", tests only) or the real clock.
pub fn qnow() -> i64 {
    if let Ok(c) = std::env::var("SIDEKICK_CLOCK")
        && !c.is_empty()
        && let Ok(o) = std::process::Command::new("date")
            .args(["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{c}:00"), "+%s"])
            .output()
        && o.status.success()
        && let Ok(n) = String::from_utf8_lossy(&o.stdout).trim().parse::<i64>()
    {
        return n;
    }
    now_s()
}

/// Local midnight today (bash `date -j -f ... "$(date +%Y-%m-%d) 00:00:00" +%s`).
pub fn day0() -> i64 {
    let today = std::process::Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    std::process::Command::new("date")
        .args([
            "-j",
            "-f",
            "%Y-%m-%d %H:%M:%S",
            &format!("{today} 00:00:00"),
            "+%s",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<i64>()
                .ok()
        })
        .unwrap_or(0)
}

/// A `bash -c` command: exported test functions and PATH work as in the bash original.
pub fn bash(script: &str) -> std::process::Command {
    let mut c = std::process::Command::new("bash");
    c.arg("-c").arg(script);
    c
}

/// `bash -c <script>` stdout (stderr and stdin at /dev/null).
pub fn bash_out(script: &str) -> String {
    let o = bash(script)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// `bash -c <script>` exit status success.
pub fn bash_ok(script: &str) -> bool {
    bash(script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn now_s() -> i64 {
    now_ms() / 1000
}

/// Local time with its offset, as the bash `now`: 2026-12-20T10:00:00+07:00.
pub fn iso(t: i64) -> String {
    // SAFETY: localtime_r writes only into the tm we own; an all-zero tm (null tm_zone) is a valid value.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(t as libc::time_t), &mut tm);
        tm
    };
    let off = tm.tm_gmtoff / 60;
    let (sign, off) = if off < 0 { ('-', -off) } else { ('+', off) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        off / 60,
        off % 60
    )
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Seconds since the epoch of an ISO time with its offset (`2026-12-20T10:00:00+07:00`).
pub fn iso_epoch(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |a: usize, z: usize| s.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (
        num(0, 4)?,
        num(5, 7)?,
        num(8, 10)?,
        num(11, 13)?,
        num(14, 16)?,
        num(17, 19)?,
    );
    let rest = &s[19..];
    let mut r = rest;
    if r.starts_with('.') {
        let idx = r.find(['+', '-', 'Z']).unwrap_or(r.len());
        r = &r[idx..];
    }
    let off = if r.is_empty() || r == "Z" {
        0
    } else if r.starts_with('+') || r.starts_with('-') {
        let sign = if r.starts_with('-') { -1 } else { 1 };
        let t = &r[1..];
        let (hs, ms) = if t.len() == 5 && t.as_bytes()[2] == b':' {
            (&t[0..2], &t[3..5])
        } else if t.len() == 4 {
            (&t[0..2], &t[2..4])
        } else {
            return None;
        };
        sign * (hs.parse::<i64>().ok()? * 3600 + ms.parse::<i64>().ok()? * 60)
    } else {
        return None;
    };
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se - off)
}

/// A JSON string.
pub fn js(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

/// A JSON string, or null when empty.
pub fn jsn(s: &str) -> String {
    if s.is_empty() { "null".into() } else { js(s) }
}

/// A number as JSON, null when it is not one (bash `num`).
pub fn num(s: &str) -> String {
    let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if ok && s.parse::<f64>().is_ok() {
        s.into()
    } else {
        "null".into()
    }
}

/// R20: control characters dropped, at most 80 characters.
pub fn clean_label(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(*c as u32, 0..=0x1f | 0x7f))
        .take(80)
        .collect()
}

/// One shell word, quoted only when it needs it (bash `printf %q`).
pub fn sq(s: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"%+,-./:=@_^".contains(&b);
    if !s.is_empty() && s.bytes().all(plain) {
        s.into()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// `kill -0 <pid>`: the process exists and we may signal it.
pub fn alive(pid: i64) -> bool {
    // SAFETY: signal 0 only checks the process exists; no memory is touched.
    pid > 0 && pid <= i64::from(i32::MAX) && unsafe { libc::kill(pid as libc::pid_t, 0) } == 0
}

pub fn term(pid: u32) {
    // SAFETY: sends SIGTERM to a child we spawned; no memory is touched.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
}

static GOT_SIG: AtomicI32 = AtomicI32::new(0);

extern "C" fn note_sig(sig: libc::c_int) {
    GOT_SIG.store(sig, Ordering::SeqCst);
}

/// A terminal set to no-echo for one secret line; Drop restores the flags and signal handlers.
struct QuietTty {
    restore: Option<libc::termios>,
    old: Vec<(libc::c_int, libc::sigaction)>,
}

impl QuietTty {
    fn new(tty: bool) -> Self {
        let mut restore = None;
        let mut old = Vec::new();
        if tty {
            GOT_SIG.store(0, Ordering::SeqCst);
            for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
                // SAFETY: zeroed sigaction plus the handler/mask fields is valid; sigaction fills prev.
                unsafe {
                    let mut act: libc::sigaction = std::mem::zeroed();
                    act.sa_sigaction = note_sig as *const () as libc::sighandler_t;
                    libc::sigemptyset(&mut act.sa_mask);
                    act.sa_flags = 0;
                    let mut prev: libc::sigaction = std::mem::zeroed();
                    if libc::sigaction(sig, &act, &mut prev) == 0 {
                        old.push((sig, prev));
                    }
                }
            }
            // SAFETY: zeroed termios is a valid POD value for tcgetattr.
            let mut orig: libc::termios = unsafe { std::mem::zeroed() };
            // SAFETY: orig is a valid out pointer for tcgetattr on fd 0.
            if unsafe { libc::tcgetattr(0, &mut orig) } == 0 {
                let mut quiet = orig;
                quiet.c_lflag &= !libc::ECHO;
                // SAFETY: quiet is an initialized termios for fd 0.
                if unsafe { libc::tcsetattr(0, libc::TCSANOW, &quiet) } == 0 {
                    restore = Some(orig);
                }
            }
        }
        Self { restore, old }
    }
}

impl Drop for QuietTty {
    fn drop(&mut self) {
        if let Some(orig) = &self.restore {
            // SAFETY: orig came from tcgetattr on fd 0.
            unsafe {
                libc::tcsetattr(0, libc::TCSANOW, orig);
            }
        }
        for (sig, act) in &self.old {
            // SAFETY: act was returned by sigaction for sig.
            unsafe {
                libc::sigaction(*sig, act, std::ptr::null_mut());
            }
        }
    }
}

/// Write `buf` to `fd`, polling for writability so a pending signal (GOT_SIG) ends the wait.
fn write_signal_aware(fd: libc::c_int, mut buf: &[u8]) {
    while !buf.is_empty() && GOT_SIG.load(Ordering::SeqCst) == 0 {
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        // SAFETY: one valid pollfd; the 50 ms timeout keeps a pending signal responsive.
        let r = unsafe { libc::poll(&mut pfd, 1, 50) };
        if r == 0 {
            continue;
        }
        if r < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        // SAFETY: buf is a valid slice and fd is the polled descriptor.
        let n = unsafe { libc::write(fd, buf.as_ptr().cast(), buf.len()) };
        if n > 0 {
            buf = &buf[n as usize..];
            continue;
        }
        if n < 0 {
            let e = std::io::Error::last_os_error();
            if matches!(
                e.kind(),
                std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
            ) {
                continue;
            }
        }
        return;
    }
}

/// One line from stdin, without echo on a terminal, restored on EOF, error or SIGINT/TERM/HUP.
pub fn read_secret_line(prompt: &str) -> String {
    // SAFETY: isatty only reads the descriptor's terminal flag.
    let tty = unsafe { libc::isatty(0) } == 1;
    let guard = QuietTty::new(tty);
    if tty {
        write_signal_aware(2, prompt.as_bytes());
    }
    let mut line = Vec::new();
    let mut b = [0u8; 1];
    loop {
        if tty {
            if GOT_SIG.load(Ordering::SeqCst) != 0 {
                break;
            }
            let mut pfd = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd on fd 0; the 50 ms timeout wakes the loop to check GOT_SIG.
            let r = unsafe { libc::poll(&mut pfd, 1, 50) };
            if GOT_SIG.load(Ordering::SeqCst) != 0 {
                break;
            }
            if r == 0 {
                continue;
            }
            if r < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
        }
        // SAFETY: reads one byte into a valid buffer from fd 0.
        let n = unsafe { libc::read(0, b.as_mut_ptr().cast(), 1) };
        if n == 0 {
            break;
        }
        if n < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                if GOT_SIG.load(Ordering::SeqCst) != 0 {
                    break;
                }
                continue;
            }
            break;
        }
        if b[0] == b'\n' {
            break;
        }
        line.push(b[0]);
    }
    drop(guard);
    let sig = GOT_SIG.swap(0, Ordering::SeqCst);
    if tty {
        if sig == 0 {
            eprintln!();
        } else {
            let mut pfd = libc::pollfd {
                fd: 2,
                events: libc::POLLOUT,
                revents: 0,
            };
            // SAFETY: one valid pollfd with a zero timeout: a full stderr must not delay the re-raise.
            if unsafe { libc::poll(&mut pfd, 1, 0) } > 0 {
                // SAFETY: writes the newline to fd 2.
                unsafe {
                    libc::write(2, b"\n".as_ptr().cast(), 1);
                }
            }
        }
    }
    if sig != 0 {
        // SAFETY: Drop restored the previous disposition; raising it ends the process as the shell expects.
        unsafe {
            libc::raise(sig);
        }
    }
    String::from_utf8_lossy(&line).into_owned()
}

/// `[ -w <path> ]`.
pub fn writable(p: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: c is a valid NUL-terminated string that outlives the call.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

pub fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

static INTR: AtomicUsize = AtomicUsize::new(0);

/// INT/TERM/HUP received so far. The first call stops them from killing the process: from then on
/// run and the queue poll this count and exit 130 at their own checkpoints (the bash traps).
pub fn intr() -> usize {
    static ON: LazyLock<()> = LazyLock::new(|| {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
        if let Ok(mut s) = signal_hook::iterator::Signals::new([SIGINT, SIGTERM, SIGHUP]) {
            std::thread::spawn(move || {
                for _ in s.forever() {
                    INTR.fetch_add(1, Ordering::SeqCst);
                }
            });
        }
    });
    LazyLock::force(&ON);
    INTR.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_drops_control_chars_and_keeps_80() {
        let l = clean_label(&format!("a\tb\n{}", "0".repeat(90)));
        assert_eq!(l.chars().count(), 80);
        assert!(l.starts_with("ab0"));
        assert_eq!(clean_label("straße ✓"), "straße ✓");
    }

    #[test]
    fn quoting_survives_a_shell() {
        for s in [
            "plain",
            "a b",
            "it's",
            "",
            "$HOME",
            "x;rm -rf ~",
            "İstanbul",
        ] {
            let out = std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(format!("printf %s {}", sq(s)))
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&out.stdout), s);
        }
        assert_eq!(sq("node_modules"), "node_modules");
    }

    #[test]
    fn json_helpers() {
        assert_eq!(jsn(""), "null");
        assert_eq!(js("a\"b\n"), r#""a\"b\n""#);
        assert_eq!(num("1.50"), "1.50");
        assert_eq!(num("."), "null");
        assert_eq!(num("12k"), "null");
    }

    #[test]
    fn iso_has_offset() {
        let s = iso(0);
        assert_eq!(s.len(), 25, "{s}");
        assert!(matches!(&s[19..20], "+" | "-") && &s[22..23] == ":", "{s}");
    }
}
