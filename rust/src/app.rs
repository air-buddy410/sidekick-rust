//! `app push <worker>`: copy this Mac's Sidekick.app to an idle worker, keep the old one (R81 U57).
use crate::node::Ctx;
use crate::{die, sq, usage};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn app(ctx: &Ctx, args: &[String]) -> i32 {
    if args.len() != 2 || args[0] != "push" {
        usage();
    }
    let m = &args[1];
    let i = ctx
        .widx(m)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {m}")));
    let src = std::env::var("SIDEKICK_APP")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/Applications/Sidekick.app".into());
    let r = std::env::var("SIDEKICK_APP_REMOTE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/Applications".into());
    if !Path::new(&src).join("Contents/Info.plist").is_file() {
        die(1, &format!("no Sidekick app at {src} on this Mac"));
    }
    let conn = ctx
        .wstate(i)
        .unwrap_or_else(|st| die(4, &format!("{m} is {st}")));
    let exe = std::env::current_exe().unwrap_or_else(|_| "sidekick".into());
    let pid = std::process::id().to_string();
    let claim = Command::new(&exe)
        .args([
            "claim",
            m,
            "--label",
            "sidekick: app push",
            "--cmd",
            "app push",
            "--quiet",
            "--exclusive",
            "--pid",
            &pid,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let id = match claim {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => die(4, &format!("{m} is busy")),
    };
    let st = Command::new("rsync")
        .args(["-a", "--delete", "-e", &conn.sshe()])
        .arg(format!("{src}/"))
        .arg(format!("{}:{r}/Sidekick.app.new/", conn.host))
        .stdin(Stdio::null())
        .status();
    let mut rc = match st {
        Ok(s) if s.success() => 0,
        Ok(s) => s.code().unwrap_or(1),
        Err(_) => 1,
    };
    let mut v = String::new();
    if rc == 0 {
        use std::os::unix::process::ExitStatusExt;
        let remote = format!(
            r#"cd {} && rm -rf Sidekick.app.old && {{ [ ! -e Sidekick.app ] || mv Sidekick.app Sidekick.app.old; }} && mv Sidekick.app.new Sidekick.app && plutil -extract CFBundleShortVersionString raw -o - Sidekick.app/Contents/Info.plist && o=$(pgrep -x Sidekick | head -1) && if [ -n "$o" ]; then mkdir -p ~/.sidekick && touch ~/.sidekick/push && osascript -e 'quit app "Sidekick"' >/dev/null 2>&1; for i in $(seq 15); do pgrep -x Sidekick | grep -qxF "$o" || break; sleep 1; done; open Sidekick.app; for i in $(seq 10); do pgrep -x Sidekick | grep -qvxF "$o" && break; sleep 1; done; pgrep -x Sidekick | grep -qvxF "$o" || {{ rm -f ~/.sidekick/push; Sidekick.app/Contents/Resources/sidekick awake off >/dev/null; }}; fi; rm -f ~/.sidekick/push"#,
            sq(&r)
        );
        match conn
            .ssh(&remote)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .output()
        {
            Ok(o) => {
                v = String::from_utf8_lossy(&o.stdout)
                    .trim_end_matches('\n')
                    .to_string();
                rc = if o.status.success() {
                    0
                } else {
                    o.status
                        .code()
                        .unwrap_or_else(|| 128 + o.status.signal().unwrap_or(0))
                };
            }
            Err(e) => {
                rc = 1;
                eprintln!("sidekick: ssh: {e}");
            }
        }
    }
    let _ = crate::cmds::release(ctx, &[id, "--exit".into(), rc.to_string()]);
    if rc != 0 {
        die(
            1,
            &format!(
                "app push to {m} failed (exit {rc}); the old app is still in place or in Sidekick.app.old"
            ),
        );
    }
    let _ = Command::new(&exe)
        .args(["health", m])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    println!("{m}: app {v}, old app kept as Sidekick.app.old");
    0
}
