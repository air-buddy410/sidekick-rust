//! SATURN 2026-12-20 wave C2a blockers: `update --check` without an app uses the bash-compatible 1.4.5,
//! `mcp` answers -32700 to a non-JSON line (lossy UTF-8 like jq), then keeps serving, and a valid request
//! with an invalid byte inside a string is still answered under its own id.
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-c2a-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("home")).unwrap();
        fs::create_dir_all(t.join("remote/update")).unwrap();
        fs::create_dir_all(t.join("tg")).unwrap();
        let t = fs::canonicalize(&t).unwrap();
        fs::write(
            t.join("home/config.json"),
            r#"{"version":1,"role":"host","dataRoot":".","workers":[{"name":"w1","lan":"w1"}]}"#,
        )
        .unwrap();
        Home(t)
    }

    fn sk(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("SIDEKICK_APP", self.0.join("apps/Sidekick.app"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env("FAKE_TG", self.0.join("tg"))
            .env(
                "PATH",
                format!("{FAKE_BIN}:{}", std::env::var("PATH").unwrap()),
            )
            .stdin(Stdio::null());
        c
    }

    fn api(&self, v: &str) {
        fs::write(
            self.0.join("remote/update/api.json"),
            format!(
                r#"{{"tag_name":"v{v}","draft":false,"prerelease":false,"published_at":"2026-12-20T00:00:00Z","body":"notes","assets":[]}}"#
            ),
        )
        .unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn update_check_without_app_falls_back_to_compat_145() {
    let h = Home::new("update");
    h.api("1.4.5");
    let o = h.sk(&["update", "--check", "--json"]).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["current"], "1.4.5");
    assert_eq!(j["latest"], "1.4.5");
    assert_eq!(j["available"], false);
    assert_eq!(j["cli"], env!("CARGO_PKG_VERSION"));

    h.api("1.4.6");
    let o = h.sk(&["update", "--check", "--json"]).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(10),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["current"], "1.4.5");
    assert_eq!(j["latest"], "1.4.6");
    assert_eq!(j["available"], true);
}

#[test]
fn mcp_invalid_utf8_line_answers_parse_error_and_continues() {
    let mut c = Command::new(BIN)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin
        .take()
        .unwrap()
        .write_all(b"\xff\xfe{}\n{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"ping\"}\n")
        .unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32700,\"message\":\"parse error\"}}\n{\"jsonrpc\":\"2.0\",\"id\":6,\"result\":{}}\n"
    );
}

#[test]
fn mcp_invalid_byte_in_string_answers_under_its_id() {
    let mut c = Command::new(BIN)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin
        .take()
        .unwrap()
        .write_all(
            b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\",\"x\":\"\xff\"}\n{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"ping\"}\n",
        )
        .unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "{\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{}}\n{\"jsonrpc\":\"2.0\",\"id\":8,\"result\":{}}\n"
    );
}
