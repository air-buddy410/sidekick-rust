//! config.json: read with plutil-like `raw` values and checked like bash `load_conf`.
use serde_json::Value;

pub struct Conf {
    pub v: Value,
    pub role: String,
    pub data: String,
    /// Worker names in config order (empty on a worker).
    pub workers: Vec<String>,
}

/// A value as `plutil -extract <key> raw` prints it; null counts as missing.
pub fn raw(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Array(a) => Some(a.len().to_string()),
        Value::Object(o) => Some(o.len().to_string()),
    }
}

/// `a.0.b` style lookup.
pub fn at<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.').try_fold(v, |v, k| match v {
        Value::Array(a) => a.get(k.parse::<usize>().ok()?),
        Value::Object(o) => o.get(k),
        _ => None,
    })
}

fn uint(s: &str) -> Option<u64> {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

/// `^[0-9]+(\.[0-9]+)?$`
fn decimal(s: &str) -> bool {
    let mut p = s.splitn(2, '.');
    let ok =
        |x: Option<&str>| x.is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()));
    let i = p.next();
    ok(i) && p.next().is_none_or(|f| ok(Some(f)))
}

fn word(s: &str, min: usize, max: usize, extra: &[u8], upper: bool) -> bool {
    (min..=max).contains(&s.len())
        && s.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || (upper && b.is_ascii_uppercase())
                || extra.contains(&b)
        })
}

impl Conf {
    pub fn get(&self, key: &str) -> Option<String> {
        at(&self.v, key).and_then(raw)
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        match at(&self.v, key) {
            Some(Value::Array(a)) => a.iter().filter_map(raw).collect(),
            _ => vec![],
        }
    }

    /// `workers.<i>.<key>`
    pub fn w(&self, i: usize, key: &str) -> Option<String> {
        self.get(&format!("workers.{i}.{key}"))
    }

    /// Parse and check a config; the error is the bash message without "sidekick: ".
    pub fn parse(text: &str) -> Result<Conf, String> {
        let v: Value = serde_json::from_str(text)
            .map_err(|_| "config is not valid JSON or has no version".to_string())?;
        let mut c = Conf {
            v,
            role: String::new(),
            data: String::new(),
            workers: vec![],
        };
        c.get("version")
            .ok_or("config is not valid JSON or has no version")?;
        c.role = c.get("role").ok_or("config: role is required")?;
        if c.role != "host" && c.role != "worker" {
            return Err("config: role must be host or worker".into());
        }
        c.data = c.get("dataRoot").ok_or("config: dataRoot is required")?;
        if c.role == "host" {
            let nw = c.get("workers").and_then(|n| uint(&n)).unwrap_or(0);
            if nw == 0 {
                return Err("config: a host needs at least one worker".into());
            }
            for i in 0..nw as usize {
                let n = c
                    .w(i, "name")
                    .ok_or(format!("config: workers[{i}].name is required"))?;
                if !word(&n, 1, usize::MAX, b"-", false) {
                    return Err(format!("config: worker name '{n}' may only use a-z 0-9 -"));
                }
                if c.workers.contains(&n) {
                    return Err(format!("config: duplicate worker name '{n}'"));
                }
                c.w(i, "lan")
                    .ok_or(format!("config: workers[{i}].lan is required"))?;
                if c.w(i, "maxJobs").is_some_and(|x| {
                    !matches!(x.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8")
                }) {
                    return Err(format!("config: workers[{i}].maxJobs must be 1-8"));
                }
                c.workers.push(n);
            }
        }
        c.check_options()?;
        Ok(c)
    }

    /// Every optional key bash `load_conf` checks, in its order.
    fn check_options(&self) -> Result<(), String> {
        let bad = |key: &str, ok: &dyn Fn(&str) -> bool, msg: &str| match self.get(key) {
            Some(x) if !ok(&x) => Err(format!("config: {msg}")),
            _ => Ok(()),
        };
        let range =
            |lo: u64, hi: u64| move |x: &str| uint(x).is_some_and(|n| (lo..=hi).contains(&n));
        let boolean = |x: &str| x == "true" || x == "false";
        bad(
            "web.port",
            &|x| x.is_empty() || range(1024, 65535)(x),
            "web.port must be a number 1024-65535",
        )?;
        for (key, hi) in [("run.vpnMaxMB", 102400), ("run.minDiskGB", 1000)] {
            let msg = format!("{key} must be a whole number 0-{hi}");
            if at(&self.v, key).is_some_and(|v| !v.is_i64() && !v.is_u64()) {
                return Err(format!("config: {msg}"));
            }
            bad(key, &range(0, hi), &msg)?;
        }
        bad(
            "queue.waitMinutes",
            &range(0, 1440),
            "queue.waitMinutes must be 0-1440",
        )?;
        let hhmm = |x: &str| {
            let b = x.as_bytes();
            b.len() == 5
                && b[2] == b':'
                && matches!(
                    (b[0], b[1]),
                    (b'0'..=b'1', b'0'..=b'9') | (b'2', b'0'..=b'3')
                )
                && (b'0'..=b'5').contains(&b[3])
                && b[4].is_ascii_digit()
        };
        bad(
            "telegram.summaryTime",
            &hhmm,
            "telegram.summaryTime must be HH:MM",
        )?;
        bad(
            "telegram.lang",
            &|x| x == "en" || x == "id",
            "telegram.lang must be en or id",
        )?;
        bad(
            "clean.thresholdGB",
            &|x| decimal(x) && x != "0" && x != "0.0",
            "clean.thresholdGB must be a number > 0",
        )?;
        bad(
            "clean.minHours",
            &range(1, 168),
            "clean.minHours must be 1-168",
        )?;
        bad(
            "clean.notifyGB",
            &decimal,
            "clean.notifyGB must be a number >= 0",
        )?;
        bad("clean.auto", &boolean, "clean.auto must be true or false")?;
        bad(
            "board.staleDays",
            &range(1, 365),
            "board.staleDays must be 1-365",
        )?;
        bad("quota.auto", &boolean, "quota.auto must be true or false")?;
        bad(
            "quota.keychain",
            &boolean,
            "quota.keychain must be true or false",
        )?;
        bad(
            "quota.minutes",
            &range(5, 1440),
            "quota.minutes must be 5-1440",
        )?;
        bad("quota.lowPct", &range(0, 99), "quota.lowPct must be 0-99")?;
        if self.list("quota.exclude").iter().any(|x| {
            !matches!(
                x.as_str(),
                "codex" | "claude" | "openrouter" | "antigravity"
            )
        }) {
            return Err(
                "config: quota.exclude entries must be codex, claude, openrouter or antigravity"
                    .into(),
            );
        }
        bad(
            "quota.claudeConfigDir",
            &|x| x.starts_with("~/") || x.starts_with('/'),
            "quota.claudeConfigDir must be an absolute path",
        )?;
        bad("update.auto", &boolean, "update.auto must be true or false")?;
        bad(
            "update.syncWorkers",
            &boolean,
            "update.syncWorkers must be true or false",
        )?;
        bad("web.login", &boolean, "web.login must be true or false")?;
        bad(
            "worker.disableSleep",
            &boolean,
            "worker.disableSleep must be true or false",
        )?;
        bad(
            "web.sessionMinutes",
            &range(5, 720),
            "web.sessionMinutes must be 5-720",
        )?;
        // v1.4 BSD 12.1
        bad(
            "board.toWorkers",
            &boolean,
            "board.toWorkers must be true or false",
        )?;
        bad(
            "heavy.cpuPct",
            &range(10, 3200),
            "heavy.cpuPct must be 10-3200",
        )?;
        bad(
            "heavy.minutes",
            &range(0, 1440),
            "heavy.minutes must be 0-1440",
        )?;
        if let Some(x) = at(&self.v, "heavy.exclude").filter(|x| !x.is_null()) {
            let ok = x.as_array().is_some_and(|a| {
                a.iter().all(|n| {
                    n.as_str().is_some_and(|n| {
                        (1..=255).contains(&n.chars().count())
                            && !n.chars().any(|c| c == '/' || c.is_control())
                    })
                })
            });
            if !ok {
                return Err(
                    "config: heavy.exclude must be a list of program names without a path".into(),
                );
            }
        }
        // BSD 8.1: {"<profile>": "<username>"}
        if let Some(b) = at(&self.v, "board.bots").filter(|b| !b.is_null()) {
            let ok = b.as_object().is_some_and(|o| {
                o.iter().all(|(k, v)| {
                    word(k, 1, 32, b"_-", false)
                        && v.as_str().is_some_and(|v| word(v, 5, 32, b"_", true))
                })
            });
            if !ok {
                return Err("config: board.bots must map profile names to Telegram usernames (5-32 of A-Z a-z 0-9 _, no @)".into());
            }
        }
        // Mole's own rules for whitelist lines (TRD 13.4)
        if self.list("clean.whitelist").iter().any(|x| {
            !(x.starts_with('/') || x.starts_with("~/"))
                || x.contains("..")
                || x.chars().any(char::is_control)
        }) {
            return Err(
                "config: clean.whitelist entry must be an absolute or ~/ path without ..".into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(extra: &str) -> String {
        let base =
            r#"{"version":1,"role":"host","dataRoot":"/d","workers":[{"name":"w1","lan":"w1"}]"#;
        Conf::parse(&format!("{base}{extra}}}"))
            .err()
            .unwrap_or_default()
    }

    #[test]
    fn required_keys_and_workers() {
        assert_eq!(
            Conf::parse("nope").err().unwrap(),
            "config is not valid JSON or has no version"
        );
        assert_eq!(
            Conf::parse(r#"{"role":"host"}"#).err().unwrap(),
            "config is not valid JSON or has no version"
        );
        assert_eq!(
            Conf::parse(r#"{"version":1,"role":"boss","dataRoot":"/x"}"#)
                .err()
                .unwrap(),
            "config: role must be host or worker"
        );
        assert_eq!(
            Conf::parse(r#"{"version":1,"role":"worker"}"#)
                .err()
                .unwrap(),
            "config: dataRoot is required"
        );
        assert_eq!(
            Conf::parse(r#"{"version":1,"role":"host","dataRoot":"/x","workers":[]}"#)
                .err()
                .unwrap(),
            "config: a host needs at least one worker"
        );
        let two = r#"{"version":1,"role":"host","dataRoot":"/x","workers":[{"name":"a","lan":"a"},{"name":"a","lan":"b"}]}"#;
        assert_eq!(
            Conf::parse(two).err().unwrap(),
            "config: duplicate worker name 'a'"
        );
        let up =
            r#"{"version":1,"role":"host","dataRoot":"/x","workers":[{"name":"W","lan":"a"}]}"#;
        assert_eq!(
            Conf::parse(up).err().unwrap(),
            "config: worker name 'W' may only use a-z 0-9 -"
        );
        let nolan = r#"{"version":1,"role":"host","dataRoot":"/x","workers":[{"name":"a"}]}"#;
        assert_eq!(
            Conf::parse(nolan).err().unwrap(),
            "config: workers[0].lan is required"
        );
        let nine = r#"{"version":1,"role":"host","dataRoot":"/x","workers":[{"name":"a","lan":"a","maxJobs":9}]}"#;
        assert_eq!(
            Conf::parse(nine).err().unwrap(),
            "config: workers[0].maxJobs must be 1-8"
        );
        let c = Conf::parse(r#"{"version":1,"role":"worker","dataRoot":"/x"}"#)
            .ok()
            .unwrap();
        assert!(c.workers.is_empty());
    }

    #[test]
    fn optional_keys() {
        assert_eq!(err(""), "");
        assert_eq!(
            err(r#","web":{"port":80}"#),
            "config: web.port must be a number 1024-65535"
        );
        assert_eq!(err(r#","web":{"port":8080}"#), "");
        for bad in ["102401", "-1", "\"50\"", "1.5"] {
            assert_eq!(
                err(&format!(r#","run":{{"vpnMaxMB":{bad}}}"#)),
                "config: run.vpnMaxMB must be a whole number 0-102400",
                "{bad}"
            );
        }
        for bad in ["1001", "-1", "\"15\"", "1.5"] {
            assert_eq!(
                err(&format!(r#","run":{{"minDiskGB":{bad}}}"#)),
                "config: run.minDiskGB must be a whole number 0-1000",
                "{bad}"
            );
        }
        assert_eq!(err(r#","run":{"minDiskGB":0}"#), "");
        assert_eq!(
            err(r#","queue":{"waitMinutes":2000}"#),
            "config: queue.waitMinutes must be 0-1440"
        );
        assert_eq!(
            err(r#","telegram":{"summaryTime":"9pm"}"#),
            "config: telegram.summaryTime must be HH:MM"
        );
        assert_eq!(
            err(r#","telegram":{"summaryTime":"23:59","lang":"id"}"#),
            ""
        );
        assert_eq!(
            err(r#","telegram":{"lang":"fr"}"#),
            "config: telegram.lang must be en or id"
        );
        assert_eq!(
            err(r#","clean":{"thresholdGB":0}"#),
            "config: clean.thresholdGB must be a number > 0"
        );
        assert_eq!(err(r#","clean":{"thresholdGB":1.5,"minHours":6}"#), "");
        assert_eq!(
            err(r#","clean":{"minHours":200}"#),
            "config: clean.minHours must be 1-168"
        );
        assert_eq!(
            err(r#","clean":{"whitelist":["rel/path"]}"#),
            "config: clean.whitelist entry must be an absolute or ~/ path without .."
        );
        assert_eq!(
            err(r#","clean":{"whitelist":["~/../x"]}"#),
            "config: clean.whitelist entry must be an absolute or ~/ path without .."
        );
        assert_eq!(
            err(r#","quota":{"keychain":1}"#),
            "config: quota.keychain must be true or false"
        );
        assert_eq!(
            err(r#","quota":{"exclude":["9router"]}"#),
            "config: quota.exclude entries must be codex, claude, openrouter or antigravity"
        );
        assert_eq!(err(r#","quota":{"exclude":["antigravity"]}"#), "");
        assert_eq!(
            err(r#","quota":{"claudeConfigDir":"rel/path"}"#),
            "config: quota.claudeConfigDir must be an absolute path"
        );
        assert_eq!(
            err(r#","board":{"bots":{"design":"@design"}}"#)
                .split(" (")
                .next()
                .unwrap(),
            "config: board.bots must map profile names to Telegram usernames"
        );
        assert_eq!(
            err(r#","board":{"bots":{"design":"design_test_bot"},"staleDays":7}"#),
            ""
        );
        assert_eq!(
            err(r#","web":{"sessionMinutes":1}"#),
            "config: web.sessionMinutes must be 5-720"
        );
        assert_eq!(
            err(r#","worker":{"disableSleep":"x"}"#),
            "config: worker.disableSleep must be true or false"
        );
        // v1.4: the bad values of v14.sh AC106
        let heavy = "config: heavy.exclude must be a list of program names without a path";
        for (bad, msg) in [
            (
                r#","heavy":{"cpuPct":5}"#,
                "config: heavy.cpuPct must be 10-3200",
            ),
            (
                r#","heavy":{"cpuPct":4000}"#,
                "config: heavy.cpuPct must be 10-3200",
            ),
            (
                r#","heavy":{"minutes":-1}"#,
                "config: heavy.minutes must be 0-1440",
            ),
            (
                r#","heavy":{"minutes":2000}"#,
                "config: heavy.minutes must be 0-1440",
            ),
            (r#","heavy":{"exclude":"node"}"#, heavy),
            (r#","heavy":{"exclude":["a/b"]}"#, heavy),
            (r#","heavy":{"exclude":[""]}"#, heavy),
            (r#","heavy":{"exclude":["a\u0007"]}"#, heavy),
            (
                r#","board":{"toWorkers":"yes"}"#,
                "config: board.toWorkers must be true or false",
            ),
        ] {
            assert_eq!(err(bad), msg, "{bad}");
        }
        assert_eq!(
            err(
                r#","heavy":{"cpuPct":100,"minutes":0,"exclude":["skylight","é"],"x":null},"board":{"toWorkers":false}"#
            ),
            ""
        );
        assert_eq!(err(r#","heavy":{"exclude":null}"#), "");
    }
}
