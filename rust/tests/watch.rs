//! Hermetic `watch` checks: temp HOME/SIDEKICK_HOME and fake-bin (launchctl, curl, security, rsync, ssh,
//! dscl, mo, orca, hermes, osascript, pgrep, open). No real LaunchAgent, Keychain or network is touched.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-watch-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        for d in [
            "home/state/health",
            "data/proj",
            "userhome",
            "remote",
            "tg",
            "extra",
        ] {
            fs::create_dir_all(t.join(d)).unwrap();
        }
        let t = fs::canonicalize(&t).unwrap();
        fs::write(
            t.join("home/state/health/at"),
            format!("{}\n", now() + 3600),
        )
        .unwrap();
        for (name, body) in [
            (
                "osascript",
                "#!/bin/bash\necho \"osascript $*\" >> \"$FAKE_TG/extra\"\nexit 0\n",
            ),
            ("pgrep", "#!/bin/bash\nexit 1\n"),
            (
                "open",
                "#!/bin/bash\necho \"open $*\" >> \"$FAKE_TG/extra\"\nexit 0\n",
            ),
        ] {
            let p = t.join("extra").join(name);
            fs::write(&p, body).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Home(t)
    }

    fn sk(&self, args: &[&str]) -> Command {
        let path = format!(
            "{}:{}:{}",
            self.0.join("extra").display(),
            FAKE_BIN,
            std::env::var("PATH").unwrap_or_default()
        );
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("HOME", self.0.join("userhome"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env("FAKE_TG", self.0.join("tg"))
            .env("PATH", path)
            .env_remove("SIDEKICK_CONFIG")
            .env_remove("SIDEKICK_CLOCK")
            .env_remove("SIDEKICK_HEAVY_NOW")
            .env_remove("SIDEKICK_BOARD_MAXBYTES")
            .env_remove("SIDEKICK_UPDATE_API")
            .env_remove("SIDEKICK_TELEGRAM_API")
            .stdin(Stdio::null());
        c
    }

    fn host_config(&self) {
        let data = self.0.join("data");
        fs::write(
            self.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"host","dataRoot":"{}","pollSeconds":30,"queue":{{"waitMinutes":0}},"quota":{{"auto":false}},"update":{{"auto":false,"syncWorkers":false}},"workers":[{{"name":"w1","kind":"MacBook Air","lan":"w1","maxJobs":1}}]}}"#,
                data.display()
            ),
        )
        .unwrap();
    }

    fn worker_config(&self) {
        let data = self.0.join("data");
        fs::write(
            self.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"worker","dataRoot":"{}"}}"#,
                data.display()
            ),
        )
        .unwrap();
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn watch_once_install_and_lock_are_hermetic() {
    let h = Home::new("host");
    h.host_config();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(
        out.status.success(),
        "watch --once failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let board: serde_json::Value = serde_json::from_str(&h.read("home/state/board.json")).unwrap();
    assert_eq!(board["machines"].as_array().unwrap().len(), 2);
    let wb: serde_json::Value =
        serde_json::from_str(&h.read("home/state/board-worker.json")).unwrap();
    assert_eq!(wb["readOnly"], true);
    assert!(!h.0.join("home/state/watch/pid").exists());
    assert!(!h.0.join("userhome/Library/LaunchAgents").exists());

    let out = h.sk(&["watch", "install"]).output().unwrap();
    assert!(
        out.status.success(),
        "watch install failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("watch installed:"));
    let plist =
        h.0.join("userhome/Library/LaunchAgents/io.github.sidekick.watch.plist");
    assert!(plist.is_file());
    let lint = Command::new("/usr/bin/plutil")
        .arg("-lint")
        .arg(&plist)
        .output()
        .unwrap();
    assert!(lint.status.success(), "plutil -lint: {:?}", lint);
    let launch = h.read("tg/launchctl");
    assert!(launch.contains("bootstrap"), "{launch}");
    let out = h.sk(&["watch", "uninstall"]).output().unwrap();
    assert!(out.status.success());
    assert!(!plist.exists());
    assert!(h.read("tg/launchctl").contains("bootout"));

    let pid = h.0.join("home/state/watch/pid");
    let _ = fs::remove_file(&pid);
    std::os::unix::fs::symlink(std::process::id().to_string(), &pid).unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("watch is already running (pid "),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_file(&pid);
}

#[test]
fn watch_worker_serves_the_host_copy() {
    let h = Home::new("worker");
    h.worker_config();
    fs::create_dir_all(h.0.join("userhome/.sidekick")).unwrap();
    fs::write(
        h.0.join("userhome/.sidekick/board.json"),
        r#"{"readOnly":true,"ts":"x","machines":[]}"#,
    )
    .unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(
        out.status.success(),
        "worker watch failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        h.read("home/state/board.json"),
        r#"{"readOnly":true,"ts":"x","machines":[]}"#
    );
    fs::remove_file(h.0.join("userhome/.sidekick/board.json")).unwrap();
    let out = h.sk(&["watch", "--once"]).output().unwrap();
    assert!(out.status.success());
    assert!(!h.0.join("home/state/board.json").exists());
}
