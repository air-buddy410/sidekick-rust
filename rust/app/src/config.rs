//! `config.json` (BSD §1, §9.1, §10.2, §11.2): the full config the app may edit plus the keys
//! owned by the CLI, and `encoded(keeping:)` so saving Settings never wipes what the CLI wrote.
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigWorker {
    pub name: String,
    pub kind: Option<String>,
    pub tags: Option<Vec<String>>,
    pub cable: Option<String>,
    pub lan: String,
    pub vpn: Option<String>,
    pub cable_host_override: Option<String>,
    pub max_jobs: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Share {
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notify {
    pub long_job_seconds: i64,
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            long_job_seconds: 60,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tools {
    pub exclude: Option<Vec<String>>,
    /// CLI-owned; kept by `encoded(keeping:)`, never written by `encoded()`.
    pub versions: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Telegram {
    /// CLI-owned (`telegram link`), kept by `encoded(keeping:)`.
    pub chat_id: Option<String>,
    pub summary_time: Option<String>,
    pub lang: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardOpts {
    pub exclude: Option<Vec<String>>,
    pub bots: Option<BTreeMap<String, String>>,
    pub stale_days: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Web {
    pub port: Option<i64>,
    pub login: Option<bool>,
    /// CLI-owned, kept by `encoded(keeping:)`.
    pub session_minutes: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queue {
    pub wait_minutes: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuotaOpts {
    pub auto: Option<bool>,
    pub minutes: Option<i64>,
    pub low_pct: Option<i64>,
    pub exclude: Option<Vec<String>>,
    /// CLI-owned (`quota --keychain`), kept by `encoded(keeping:)`.
    pub keychain: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkerOpts {
    pub keep_awake: Option<bool>,
    pub disable_sleep: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateOpts {
    pub auto: Option<bool>,
    pub sync_workers: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileEntry {
    pub path: Option<String>,
    pub from: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CleanOpts {
    pub threshold_gb: Option<f64>,
    pub min_hours: Option<i64>,
    pub notify_gb: Option<f64>,
    pub auto: Option<bool>,
    pub whitelist: Option<Vec<String>>,
    pub purge: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub version: i64,
    pub role: String,
    pub data_root: String,
    pub share: Option<Share>,
    pub forward_ports: Option<Vec<i64>>,
    pub poll_seconds: u64,
    pub notify: Notify,
    pub sync_exclude: Option<Vec<String>>,
    pub tools: Option<Tools>,
    pub workers: Option<Vec<ConfigWorker>>,
    pub telegram: Option<Telegram>,
    pub board: Option<BoardOpts>,
    pub web: Option<Web>,
    pub queue: Option<Queue>,
    pub quota: Option<QuotaOpts>,
    pub worker: Option<WorkerOpts>,
    pub update: Option<UpdateOpts>,
    /// CLI-owned keys read along; `encoded(keeping:)` keeps the old raw values.
    pub files: Option<Vec<FileEntry>>,
    pub clean: Option<CleanOpts>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            role: "host".into(),
            data_root: String::new(),
            share: None,
            forward_ports: None,
            poll_seconds: 30,
            notify: Notify::default(),
            sync_exclude: None,
            tools: None,
            workers: None,
            telegram: None,
            board: None,
            web: None,
            queue: None,
            quota: None,
            worker: None,
            update: None,
            files: None,
            clean: None,
        }
    }
}

fn field<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.as_object()?.get(k)
}

fn as_str(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(String::from)
}

fn as_i64(v: Option<&Value>) -> Option<i64> {
    v?.as_i64()
}

fn as_f64(v: Option<&Value>) -> Option<f64> {
    v?.as_f64()
}

fn as_bool(v: Option<&Value>) -> Option<bool> {
    v?.as_bool()
}

fn as_list(v: Option<&Value>) -> Option<Vec<String>> {
    v?.as_array().map(|a| {
        a.iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect()
    })
}

fn as_obj(v: Option<&Value>) -> Option<&Map<String, Value>> {
    v?.as_object()
}

impl Config {
    /// Lenient per-field parse: one odd value never hides the others (D1 `Config.parse`).
    pub fn parse(d: &[u8]) -> Option<Config> {
        let v: Value = serde_json::from_slice(d).ok()?;
        if !v.is_object() {
            return None;
        }
        Some(Config::from_value(&v))
    }

    pub fn from_value(v: &Value) -> Config {
        let workers = field(v, "workers").and_then(|x| x.as_array()).map(|a| {
            a.iter()
                .filter_map(|w| {
                    let o = w.as_object()?;
                    let name = o.get("name").and_then(|x| x.as_str())?.to_string();
                    Some(ConfigWorker {
                        name,
                        kind: as_str(o.get("kind")),
                        tags: as_list(o.get("tags")),
                        cable: as_str(o.get("cable")),
                        lan: as_str(o.get("lan")).unwrap_or_default(),
                        vpn: as_str(o.get("vpn")),
                        cable_host_override: as_str(o.get("cableHostOverride")),
                        max_jobs: as_i64(o.get("maxJobs")),
                    })
                })
                .collect()
        });
        Config {
            version: as_i64(field(v, "version")).unwrap_or(1),
            role: as_str(field(v, "role")).unwrap_or_else(|| "host".into()),
            data_root: as_str(field(v, "dataRoot")).unwrap_or_default(),
            share: as_obj(field(v, "share")).map(|o| Share {
                url: as_str(o.get("url")),
            }),
            forward_ports: field(v, "forwardPorts")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_i64()).collect()),
            poll_seconds: as_i64(field(v, "pollSeconds")).map_or(30, |s| s.clamp(10, 300) as u64),
            notify: Notify {
                long_job_seconds: as_i64(
                    as_obj(field(v, "notify")).and_then(|o| o.get("longJobSeconds")),
                )
                .unwrap_or(60),
            },
            sync_exclude: as_list(field(v, "syncExclude")),
            tools: as_obj(field(v, "tools")).map(|o| Tools {
                exclude: as_list(o.get("exclude")),
                versions: o.get("versions").cloned(),
            }),
            workers,
            telegram: as_obj(field(v, "telegram")).map(|o| Telegram {
                chat_id: as_str(o.get("chatId")),
                summary_time: as_str(o.get("summaryTime")),
                lang: as_str(o.get("lang")),
            }),
            board: as_obj(field(v, "board")).map(|o| BoardOpts {
                exclude: as_list(o.get("exclude")),
                bots: o.get("bots").and_then(|b| b.as_object()).map(|b| {
                    b.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                }),
                stale_days: as_i64(o.get("staleDays")),
            }),
            web: as_obj(field(v, "web")).map(|o| Web {
                port: as_i64(o.get("port")),
                login: as_bool(o.get("login")),
                session_minutes: as_i64(o.get("sessionMinutes")),
            }),
            queue: as_obj(field(v, "queue")).map(|o| Queue {
                wait_minutes: as_i64(o.get("waitMinutes")),
            }),
            quota: as_obj(field(v, "quota")).map(|o| QuotaOpts {
                auto: as_bool(o.get("auto")),
                minutes: as_i64(o.get("minutes")),
                low_pct: as_i64(o.get("lowPct")),
                exclude: as_list(o.get("exclude")),
                keychain: as_bool(o.get("keychain")),
            }),
            worker: as_obj(field(v, "worker")).map(|o| WorkerOpts {
                keep_awake: as_bool(o.get("keepAwake")),
                disable_sleep: as_bool(o.get("disableSleep")),
            }),
            update: as_obj(field(v, "update")).map(|o| UpdateOpts {
                auto: as_bool(o.get("auto")),
                sync_workers: as_bool(o.get("syncWorkers")),
            }),
            files: field(v, "files").and_then(|x| x.as_array()).map(|a| {
                a.iter()
                    .filter_map(|f| {
                        let o = f.as_object()?;
                        Some(FileEntry {
                            path: as_str(o.get("path")),
                            from: as_str(o.get("from")),
                        })
                    })
                    .collect()
            }),
            clean: as_obj(field(v, "clean")).map(|o| CleanOpts {
                threshold_gb: as_f64(o.get("thresholdGB")),
                min_hours: as_i64(o.get("minHours")),
                notify_gb: as_f64(o.get("notifyGB")),
                auto: as_bool(o.get("auto")),
                whitelist: as_list(o.get("whitelist")),
                purge: as_bool(o.get("purge")),
            }),
        }
    }

    /// K25 on by default since v1.3.1 (same default as the CLI); no key = the default.
    pub fn sleep_off(&self) -> bool {
        self.worker
            .as_ref()
            .and_then(|w| w.disable_sleep)
            .unwrap_or(true)
    }

    /// Trimmed, empty optionals dropped, defaults omitted, so the file only holds what the user filled in.
    pub fn cleaned(&self) -> Config {
        fn trim(s: &str) -> Option<String> {
            let v = s.trim();
            (!v.is_empty()).then(|| v.to_string())
        }
        fn trim_opt(s: Option<&String>) -> Option<String> {
            s.and_then(|x| trim(x))
        }
        fn trim_list(a: Option<&Vec<String>>) -> Option<Vec<String>> {
            let v: Vec<String> = a.into_iter().flatten().filter_map(|s| trim(s)).collect();
            (!v.is_empty()).then_some(v)
        }
        let mut c = self.clone();
        c.data_root = self.data_root.trim().to_string();
        c.share = trim_opt(self.share.as_ref().and_then(|s| s.url.as_ref()))
            .map(|url| Share { url: Some(url) });
        c.sync_exclude = trim_list(self.sync_exclude.as_ref());
        c.tools =
            trim_list(self.tools.as_ref().and_then(|t| t.exclude.as_ref())).map(|exclude| Tools {
                exclude: Some(exclude),
                versions: None,
            });
        c.forward_ports = self.forward_ports.clone().filter(|v| !v.is_empty());
        let tg = Telegram {
            chat_id: None,
            summary_time: trim_opt(self.telegram.as_ref().and_then(|t| t.summary_time.as_ref())),
            lang: trim_opt(self.telegram.as_ref().and_then(|t| t.lang.as_ref())),
        };
        c.telegram = (tg.summary_time.is_some() || tg.lang.is_some()).then_some(tg);
        let bo = BoardOpts {
            exclude: trim_list(self.board.as_ref().and_then(|b| b.exclude.as_ref())),
            bots: self
                .board
                .as_ref()
                .and_then(|b| b.bots.clone())
                .filter(|m| !m.is_empty()),
            stale_days: self.board.as_ref().and_then(|b| b.stale_days),
        };
        c.board =
            (bo.exclude.is_some() || bo.bots.is_some() || bo.stale_days.is_some()).then_some(bo);
        let wb = Web {
            port: self.web.as_ref().and_then(|w| w.port),
            login: (self.web.as_ref().and_then(|w| w.login) == Some(true)).then_some(true),
            session_minutes: None,
        };
        c.web = (wb.port.is_some() || wb.login.is_some()).then_some(wb);
        c.queue = self
            .queue
            .as_ref()
            .and_then(|q| q.wait_minutes)
            .filter(|&m| m != 60)
            .map(|wait_minutes| Queue {
                wait_minutes: Some(wait_minutes),
            });
        let qo = QuotaOpts {
            auto: (self.quota.as_ref().and_then(|q| q.auto) == Some(false)).then_some(false),
            minutes: self
                .quota
                .as_ref()
                .and_then(|q| q.minutes)
                .filter(|&m| m != 5),
            low_pct: self
                .quota
                .as_ref()
                .and_then(|q| q.low_pct)
                .filter(|&p| p != 10),
            exclude: trim_list(self.quota.as_ref().and_then(|q| q.exclude.as_ref())),
            keychain: None,
        };
        c.quota = (qo.auto.is_some()
            || qo.minutes.is_some()
            || qo.low_pct.is_some()
            || qo.exclude.is_some())
        .then_some(qo);
        let wo = WorkerOpts {
            keep_awake: (self.worker.as_ref().and_then(|w| w.keep_awake) == Some(true))
                .then_some(true),
            disable_sleep: self.worker.as_ref().and_then(|w| w.disable_sleep),
        };
        c.worker = (wo.keep_awake.is_some() || wo.disable_sleep.is_some()).then_some(wo);
        let uo = UpdateOpts {
            auto: (self.update.as_ref().and_then(|u| u.auto) == Some(false)).then_some(false),
            sync_workers: (self.update.as_ref().and_then(|u| u.sync_workers) == Some(false))
                .then_some(false),
        };
        c.update = (uo.auto.is_some() || uo.sync_workers.is_some()).then_some(uo);
        c.workers = self.workers.as_ref().map(|ws| {
            ws.iter()
                .map(|w| {
                    let mut w = w.clone();
                    w.name = w.name.trim().to_string();
                    w.lan = w.lan.trim().to_string();
                    w.kind = trim_opt(w.kind.as_ref());
                    w.tags = trim_list(w.tags.as_ref());
                    w.cable = trim_opt(w.cable.as_ref());
                    w.vpn = trim_opt(w.vpn.as_ref());
                    if w.max_jobs == Some(2) {
                        w.max_jobs = None;
                    }
                    w
                })
                .collect()
        });
        c
    }

    fn cleaned_value(&self) -> Value {
        let c = self.cleaned();
        let mut m = Map::new();
        m.insert("version".into(), json!(c.version));
        m.insert("role".into(), json!(c.role));
        m.insert("dataRoot".into(), json!(c.data_root));
        m.insert("pollSeconds".into(), json!(c.poll_seconds));
        m.insert(
            "notify".into(),
            json!({ "longJobSeconds": c.notify.long_job_seconds }),
        );
        if let Some(url) = c.share.and_then(|s| s.url) {
            m.insert("share".into(), json!({ "url": url }));
        }
        if let Some(v) = c.forward_ports {
            m.insert("forwardPorts".into(), json!(v));
        }
        if let Some(v) = c.sync_exclude {
            m.insert("syncExclude".into(), json!(v));
        }
        if let Some(exclude) = c.tools.and_then(|t| t.exclude) {
            m.insert("tools".into(), json!({ "exclude": exclude }));
        }
        if let Some(ws) = c.workers {
            let arr: Vec<Value> = ws
                .into_iter()
                .map(|w| {
                    let mut o = Map::new();
                    o.insert("name".into(), json!(w.name));
                    o.insert("lan".into(), json!(w.lan));
                    if let Some(v) = w.kind {
                        o.insert("kind".into(), json!(v));
                    }
                    if let Some(v) = w.tags {
                        o.insert("tags".into(), json!(v));
                    }
                    if let Some(v) = w.cable {
                        o.insert("cable".into(), json!(v));
                    }
                    if let Some(v) = w.vpn {
                        o.insert("vpn".into(), json!(v));
                    }
                    if let Some(v) = w.cable_host_override {
                        o.insert("cableHostOverride".into(), json!(v));
                    }
                    if let Some(v) = w.max_jobs {
                        o.insert("maxJobs".into(), json!(v));
                    }
                    Value::Object(o)
                })
                .collect();
            m.insert("workers".into(), Value::Array(arr));
        }
        if let Some(tg) = c.telegram {
            let mut o = Map::new();
            if let Some(v) = tg.summary_time {
                o.insert("summaryTime".into(), json!(v));
            }
            if let Some(v) = tg.lang {
                o.insert("lang".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("telegram".into(), Value::Object(o));
            }
        }
        if let Some(b) = c.board {
            let mut o = Map::new();
            if let Some(v) = b.exclude {
                o.insert("exclude".into(), json!(v));
            }
            if let Some(v) = b.bots {
                o.insert("bots".into(), json!(v));
            }
            if let Some(v) = b.stale_days {
                o.insert("staleDays".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("board".into(), Value::Object(o));
            }
        }
        if let Some(w) = c.web {
            let mut o = Map::new();
            if let Some(v) = w.port {
                o.insert("port".into(), json!(v));
            }
            if let Some(v) = w.login {
                o.insert("login".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("web".into(), Value::Object(o));
            }
        }
        if let Some(w) = c.queue.and_then(|q| q.wait_minutes) {
            m.insert("queue".into(), json!({ "waitMinutes": w }));
        }
        if let Some(q) = c.quota {
            let mut o = Map::new();
            if let Some(v) = q.auto {
                o.insert("auto".into(), json!(v));
            }
            if let Some(v) = q.minutes {
                o.insert("minutes".into(), json!(v));
            }
            if let Some(v) = q.low_pct {
                o.insert("lowPct".into(), json!(v));
            }
            if let Some(v) = q.exclude {
                o.insert("exclude".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("quota".into(), Value::Object(o));
            }
        }
        if let Some(w) = c.worker {
            let mut o = Map::new();
            if let Some(v) = w.keep_awake {
                o.insert("keepAwake".into(), json!(v));
            }
            if let Some(v) = w.disable_sleep {
                o.insert("disableSleep".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("worker".into(), Value::Object(o));
            }
        }
        if let Some(u) = c.update {
            let mut o = Map::new();
            if let Some(v) = u.auto {
                o.insert("auto".into(), json!(v));
            }
            if let Some(v) = u.sync_workers {
                o.insert("syncWorkers".into(), json!(v));
            }
            if !o.is_empty() {
                m.insert("update".into(), Value::Object(o));
            }
        }
        Value::Object(m)
    }

    fn encode(v: &Value) -> Vec<u8> {
        // Sort keys ourselves: serde_json's `preserve_order` feature in the workspace would keep
        // insertion order, while the Swift encoder always writes sorted keys.
        fn sorted(v: &Value) -> Value {
            match v {
                Value::Object(m) => {
                    let bt: BTreeMap<String, Value> =
                        m.iter().map(|(k, v)| (k.clone(), sorted(v))).collect();
                    Value::Object(bt.into_iter().collect())
                }
                Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
                x => x.clone(),
            }
        }
        serde_json::to_string_pretty(&sorted(v))
            .unwrap_or_else(|_| "{}".into())
            .into_bytes()
    }

    pub fn encoded(&self) -> Vec<u8> {
        Config::encode(&self.cleaned_value())
    }

    /// `encoded()`, plus every key of the saved file the app does not edit (telegram.chatId,
    /// files, parity, tools.versions, web.sessionMinutes, quota.keychain, update.future…).
    pub fn encoded_keeping(&self, old: Option<&[u8]>) -> Vec<u8> {
        let Value::Object(mut n) = self.cleaned_value() else {
            unreachable!()
        };
        let old_val = old.and_then(|d| serde_json::from_slice::<Value>(d).ok());
        let Some(Value::Object(o)) = old_val.as_ref() else {
            return Config::encode(&Value::Object(n));
        };
        let own: &[(&str, Option<&[&str]>)] = &[
            ("version", None),
            ("role", None),
            ("dataRoot", None),
            ("share", None),
            ("forwardPorts", None),
            ("pollSeconds", None),
            ("syncExclude", None),
            ("workers", None),
            ("notify", Some(&["longJobSeconds"])),
            ("tools", Some(&["exclude"])),
            ("telegram", Some(&["summaryTime", "lang"])),
            ("board", Some(&["exclude", "bots", "staleDays"])),
            ("web", Some(&["port", "login"])),
            ("queue", Some(&["waitMinutes"])),
            ("quota", Some(&["auto", "minutes", "lowPct", "exclude"])),
            ("worker", Some(&["keepAwake", "disableSleep"])),
            ("update", Some(&["auto", "syncWorkers"])),
        ];
        for (k, v) in o {
            match own.iter().find(|(name, _)| *name == k.as_str()) {
                None => {
                    n.insert(k.clone(), v.clone());
                }
                Some((_, None)) => {}
                Some((_, Some(sub))) => {
                    let Some(ov) = v.as_object() else { continue };
                    let mut nv = n
                        .get(k)
                        .and_then(Value::as_object)
                        .cloned()
                        .unwrap_or_default();
                    for (sk, sv) in ov {
                        if !sub.contains(&sk.as_str()) {
                            nv.insert(sk.clone(), sv.clone());
                        }
                    }
                    if !nv.is_empty() {
                        n.insert(k.clone(), Value::Object(nv));
                    }
                }
            }
        }
        Config::encode(&Value::Object(n))
    }
}

/// "infra=MyBot, x" → {"infra": "MyBot"}; entries without "=" are dropped, a leading @ is removed.
pub fn bots(s: &str) -> Option<BTreeMap<String, String>> {
    let mut d = BTreeMap::new();
    for p in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let mut kv = p.splitn(2, '=').map(str::trim);
        if let (Some(k), Some(v)) = (kv.next(), kv.next())
            && !k.is_empty()
            && !v.is_empty()
        {
            d.insert(k.to_string(), v.strip_prefix('@').unwrap_or(v).to_string());
        }
    }
    (!d.is_empty()).then_some(d)
}

/// Comma-separated list field: trimmed, empty entries dropped.
pub fn strings(s: &str) -> Option<Vec<String>> {
    let v: Vec<String> = s
        .split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect();
    (!v.is_empty()).then_some(v)
}

/// Comma-separated ports, keep 1–65535; none = nil.
pub fn ports(s: &str) -> Option<Vec<i64>> {
    let v: Vec<i64> = s
        .split(',')
        .filter_map(|x| x.trim().parse::<i64>().ok())
        .filter(|p| (1..=65535).contains(p))
        .collect();
    (!v.is_empty()).then_some(v)
}

pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(b: &[u8]) -> Value {
        serde_json::from_slice(b).unwrap()
    }

    #[test]
    fn roundtrip_trims_drops_defaults_and_keeps_worker_extras() {
        let raw = r#"{"version":1,"role":"host","dataRoot":" /Volumes/W ","pollSeconds":30,"notify":{"longJobSeconds":60},"tools":{"exclude":[]},"share":{"url":""},"workers":[{"name":"mb","lan":"mb-lan","cable":"","tags":["a"," "],"cableHostOverride":"x"}]}"#;
        let c = Config::parse(raw.as_bytes()).unwrap();
        let o = value(&c.encoded());
        let w0 = &o["workers"][0];
        assert_eq!(o["dataRoot"], "/Volumes/W");
        assert!(o.get("share").is_none() && o.get("tools").is_none());
        assert!(w0.get("cable").is_none());
        assert_eq!(w0["tags"], json!(["a"]));
        assert_eq!(w0["cableHostOverride"], "x");
        assert!(w0.get("id").is_none());
        assert_eq!(o["notify"], json!({"longJobSeconds": 60}));
    }

    #[test]
    fn keeping_old_preserves_cli_owned_keys_and_drops_app_owned_ones() {
        let raw = r#"{"version":1,"role":"host","dataRoot":" /Volumes/W ","pollSeconds":30,"notify":{"longJobSeconds":60},"tools":{"exclude":[]},"share":{"url":""},"workers":[{"name":"mb","lan":"mb-lan","cable":"","tags":["a"," "],"cableHostOverride":"x"}]}"#;
        let c = Config::parse(raw.as_bytes()).unwrap();
        let old = r#"{"telegram":{"chatId":"42"},"files":[{"path":"~/a"}],"tools":{"exclude":["z"],"versions":[{"check":"c"}]},"share":{"url":"smb://x"}}"#;
        let m = value(&c.encoded_keeping(Some(old.as_bytes())));
        assert_eq!(m["telegram"]["chatId"], "42");
        assert!(m.get("files").is_some());
        assert!(m.get("share").is_none());
        assert!(m["tools"].get("versions").is_some());
        assert!(m["tools"].get("exclude").is_none());
        assert_eq!(m["dataRoot"], "/Volumes/W");
    }

    #[test]
    fn keeping_old_t18_t38_t46_t51_t65_nested_keys() {
        let raw = r#"{"version":1,"role":"host","dataRoot":" /Volumes/W ","pollSeconds":30,"notify":{"longJobSeconds":60},"tools":{"exclude":[]},"share":{"url":""},"workers":[{"name":"mb","lan":"mb-lan","cable":"","tags":["a"," "],"cableHostOverride":"x"}]}"#;
        let mut c = Config::parse(raw.as_bytes()).unwrap();
        c.telegram = Some(Telegram {
            chat_id: None,
            summary_time: Some(" 07:30 ".into()),
            lang: None,
        });
        c.web = Some(Web {
            port: Some(8765),
            login: None,
            session_minutes: None,
        });
        c.board = Some(BoardOpts {
            exclude: Some(vec![" x ".into(), "".into()]),
            bots: None,
            stale_days: None,
        });
        let m = value(&c.encoded_keeping(Some(
            br#"{"telegram":{"chatId":"42","lang":"id"},"web":{"port":1}}"#,
        )));
        assert_eq!(m["telegram"], json!({"chatId":"42","summaryTime":"07:30"}));
        assert_eq!(m["web"]["port"], 8765);
        assert_eq!(m["board"]["exclude"], json!(["x"]));

        // stripping a section keeps only the CLI-owned subkeys from the old file
        let mut c3 = c.clone();
        c3.telegram = None;
        c3.web = None;
        c3.board = None;
        let m3 = value(&c3.encoded_keeping(Some(
            br#"{"telegram":{"chatId":"42"},"web":{"port":1},"board":{"exclude":["y"]}}"#,
        )));
        assert!(m3.get("web").is_none() && m3.get("board").is_none());
        assert_eq!(m3["telegram"], json!({"chatId":"42"}));

        // board.bots + staleDays, web.login false dropped, web.sessionMinutes kept
        let mut c4 = c;
        c4.board = Some(BoardOpts {
            exclude: None,
            bots: Some(BTreeMap::from([("infra".into(), "PerumBot".into())])),
            stale_days: Some(9),
        });
        c4.web = Some(Web {
            port: Some(8765),
            login: Some(false),
            session_minutes: None,
        });
        let m4 = value(&c4.encoded_keeping(Some(
            br#"{"web":{"port":1,"login":true,"sessionMinutes":60}}"#,
        )));
        assert!(m4["web"].get("login").is_none());
        assert_eq!(m4["web"]["sessionMinutes"], 60);
        assert_eq!(m4["board"]["staleDays"], 9);
        assert_eq!(m4["board"]["bots"]["infra"], "PerumBot");

        // queue waitMinutes 0 kept, 60 dropped
        let mut c5 = c4;
        c5.queue = Some(Queue {
            wait_minutes: Some(0),
        });
        let m5 = value(&c5.encoded_keeping(Some(br#"{"queue":{"waitMinutes":30}}"#)));
        assert_eq!(m5["queue"], json!({"waitMinutes": 0}));
        c5.queue = Some(Queue {
            wait_minutes: Some(60),
        });
        let m5 = value(&c5.encoded_keeping(Some(br#"{"queue":{"waitMinutes":30}}"#)));
        assert!(m5.get("queue").is_none());

        // quota defaults not written, keychain and unknown subkeys kept
        let c6 = Config {
            quota: Some(QuotaOpts {
                auto: Some(true),
                minutes: Some(15),
                low_pct: Some(10),
                exclude: Some(vec![" openrouter ".into()]),
                keychain: None,
            }),
            ..Config::default()
        };
        let m6 = value(&c6.encoded_keeping(Some(br#"{"quota":{"keychain":true,"lowPct":20}}"#)));
        assert_eq!(m6["quota"]["keychain"], true);
        assert_eq!(m6["quota"]["minutes"], 15);
        assert!(m6["quota"].get("lowPct").is_none() && m6["quota"].get("auto").is_none());
        assert_eq!(m6["quota"]["exclude"], json!(["openrouter"]));

        // worker keepAwake false dropped, disableSleep written both ways, maxJobs 2 dropped
        let mut c7 = Config {
            workers: Some(vec![
                ConfigWorker {
                    name: "a".into(),
                    lan: "a".into(),
                    max_jobs: Some(2),
                    ..Default::default()
                },
                ConfigWorker {
                    name: "b".into(),
                    lan: "b".into(),
                    max_jobs: Some(3),
                    ..Default::default()
                },
            ]),
            worker: Some(WorkerOpts {
                keep_awake: Some(false),
                disable_sleep: None,
            }),
            ..Config::default()
        };
        let m7 = value(&c7.encoded());
        let mj: Vec<&Value> = m7["workers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| &w["maxJobs"])
            .collect();
        assert_eq!(mj, [&Value::Null, &json!(3)]);
        assert!(m7.get("worker").is_none());
        c7.worker = Some(WorkerOpts {
            keep_awake: None,
            disable_sleep: Some(false),
        });
        let m7 = value(&c7.encoded());
        assert_eq!(m7["worker"], json!({"disableSleep": false}));
        assert!(!c7.sleep_off());
        c7.worker = Some(WorkerOpts {
            keep_awake: None,
            disable_sleep: Some(true),
        });
        assert!(c7.sleep_off());

        // update auto false kept, syncWorkers false kept, future kept from old
        let mut c9 = Config {
            update: Some(UpdateOpts {
                auto: Some(false),
                sync_workers: Some(true),
            }),
            ..Config::default()
        };
        let m9 = value(&c9.encoded_keeping(Some(br#"{"update":{"auto":true,"future":1}}"#)));
        assert_eq!(m9["update"], json!({"auto": false, "future": 1}));
        c9.update = Some(UpdateOpts {
            auto: Some(true),
            sync_workers: None,
        });
        assert!(value(&c9.encoded()).get("update").is_none());
    }

    #[test]
    fn parse_reads_cli_owned_keys_and_helpers_follow_swift() {
        let raw = br#"{"version":1,"role":"host","dataRoot":"/d","files":[{"path":"~/a"}],"clean":{"thresholdGB":1.5,"minHours":6},"tools":{"versions":[{"check":"c"}]},"telegram":{"chatId":"42"},"web":{"sessionMinutes":60},"quota":{"keychain":true}}"#;
        let c = Config::parse(raw).unwrap();
        assert_eq!(c.files.as_ref().unwrap()[0].path.as_deref(), Some("~/a"));
        assert_eq!(c.clean.as_ref().unwrap().threshold_gb, Some(1.5));
        assert_eq!(
            c.tools.as_ref().unwrap().versions.as_ref().unwrap()[0]["check"],
            "c"
        );
        assert_eq!(c.telegram.as_ref().unwrap().chat_id.as_deref(), Some("42"));
        assert_eq!(c.web.as_ref().unwrap().session_minutes, Some(60));
        assert_eq!(c.quota.as_ref().unwrap().keychain, Some(true));

        assert_eq!(
            bots(" infra = PerumBot , x, perumnet=@Atlas_bot "),
            Some(BTreeMap::from([
                ("infra".into(), "PerumBot".into()),
                ("perumnet".into(), "Atlas_bot".into())
            ]))
        );
        assert_eq!(bots(""), None);
        assert_eq!(strings(" a, ,b "), Some(vec!["a".into(), "b".into()]));
        assert_eq!(ports("20128, x, 70000"), Some(vec![20128]));
        assert!(valid_name("mac-1") && !valid_name("Mac") && !valid_name(""));
    }
}
