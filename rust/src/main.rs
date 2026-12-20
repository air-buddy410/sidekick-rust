//! sidekick v1 (Rust): the core CLI of Sidekick 1.3.6 — run, claim, release, switch, check, status.
//! Behavior follows the bash original (`cli/sidekick`); see DECISIONS.md for where it differs.
use std::process::exit;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

mod cmds;
mod conf;
mod node;
mod run;
mod status;

/// Commands of the bash CLI that v1 does not have yet.
const NOT_PORTED: &[&str] = &[
    "tools",
    "files",
    "board",
    "usage",
    "quota",
    "health",
    "clean",
    "watch",
    "telegram",
    "update",
    "awake",
    "stats",
    "mcp",
    "doctor",
    "ssh-test",
    "find-cable",
    "find-vpn",
    "remount",
    "config",
    "app",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    match cmd {
        "version" | "--version" => {
            println!("sidekick {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        // switch-notify: internal, the detached half of `switch <w> off` (see cmds::switch).
        "run" | "claim" | "release" | "switch" | "check" | "status" | "switch-notify" => {}
        c if NOT_PORTED.contains(&c) => die(2, &format!("{c} is not ported to Rust yet (v1)")),
        _ => usage(),
    }
    let ctx = node::Ctx::load(cmd);
    if cmd != "status" && cmd != "run" && ctx.conf.role != "host" {
        die(2, &format!("'{cmd}' needs role host"));
    }
    let rest = &args[1..];
    exit(match cmd {
        "run" => run::run(&ctx, rest),
        "claim" => cmds::claim(&ctx, rest),
        "release" => cmds::release(&ctx, rest),
        "switch" => cmds::switch(&ctx, rest),
        "switch-notify" => cmds::switch_notify(&ctx, rest),
        "check" => cmds::check(&ctx, rest),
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
Not ported to Rust yet (v1): {}.
Config: $SIDEKICK_HOME/config.json (default ~/Library/Application Support/Sidekick).
",
        NOT_PORTED.join(" ")
    );
    exit(2)
}

pub fn die(code: i32, msg: &str) -> ! {
    eprintln!("sidekick: {msg}");
    exit(code)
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
