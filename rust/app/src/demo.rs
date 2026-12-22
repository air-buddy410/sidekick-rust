//! Fixed data for screenshots and design review: `Sidekick -demo <scene>`. Never reads real logs.
//! Port of `Demo.swift` (same numbers, same fixed dates).
use crate::board::{Board, Card};
use crate::config::{Config, ConfigWorker, Share, Tools};
use crate::model::{Metrics, Queued, RunningJob, Status, Up, Worker, parse_ts};
use crate::quota::{Credits, Machine, Quota, Source, Window};
use crate::strings::lang;
use crate::workers::{
    Awake, Day, Doctor, DoctorCheck, Health, Longest, StatsW, SyncW, ToolsReport, ToolsW,
    UpdateInfo, WorkerStats,
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Demo;

pub const ROOT: &str = "/Volumes/Work";

pub const SCENES: &[&str] = &[
    "checking",
    "1w-normal",
    "1w-wifi",
    "1w-vpn",
    "1w-off",
    "1w-down",
    "1w-ssd",
    "3w-normal",
    "3w-masalah",
    "3w-ssd",
    "worker",
    "worker-empty",
    "v13",
    "v13-worker",
];

pub fn d(s: &str) -> i64 {
    parse_ts(&format!("2026-11-{s}+08:00")).expect("demo date")
}

pub fn d13(hms: &str) -> i64 {
    d13_day(hms, "02")
}

pub fn d13_day(hms: &str, day: &str) -> i64 {
    parse_ts(&format!("2026-12-{day}T{hms}+08:00")).expect("demo date")
}

fn iso_d(s: &str) -> String {
    format!("2026-11-{s}+08:00")
}

fn iso_d13(hms: &str) -> String {
    format!("2026-12-02T{hms}+08:00")
}

pub fn now_for(scene: &str) -> i64 {
    if scene.starts_with("v13") {
        d13("14:32:00")
    } else {
        d("27T14:32:00")
    }
}

fn now_iso(scene: &str) -> String {
    if scene.starts_with("v13") {
        iso_d13("14:32:00")
    } else {
        iso_d("27T14:32:00")
    }
}

pub fn ssd_lost() -> i64 {
    d("27T14:30:00")
}

pub fn seen_failures_at() -> i64 {
    d("27T09:00:00")
}

fn ports_true() -> Option<BTreeMap<String, Option<bool>>> {
    Some(BTreeMap::from([("20128".to_string(), Some(true))]))
}

fn host() -> Metrics {
    Metrics {
        kind: Some("Mac mini".into()),
        ssd: Some(true),
        ports: ports_true(),
        cpu_pct: Some(41.0),
        mem_free_bytes: Some(12_400_000_000),
        disk_free_bytes: Some(318_000_000_000),
    }
}

#[allow(clippy::too_many_arguments)]
fn w(
    name: &str,
    kind: &str,
    path: Option<&str>,
    lat: Option<f64>,
    cpu: f64,
    mem: i64,
    disk: i64,
    iface: Option<&str>,
) -> Worker {
    Worker {
        name: name.into(),
        kind: Some(kind.into()),
        switch: "on".into(),
        reason: None,
        since: None,
        path: path.map(String::from),
        latency_ms: lat,
        ssd: Some(true),
        ports: ports_true(),
        cpu_pct: Some(cpu),
        mem_free_bytes: Some(mem),
        disk_free_bytes: Some(disk),
        iface: iface.map(String::from),
        busy: Some(false),
        running: None,
        max_jobs: None,
        waiting: None,
    }
}

fn mbp() -> Worker {
    w(
        "macbook",
        "MacBook Pro",
        Some("cable"),
        Some(0.4),
        23.0,
        9_800_000_000,
        412_000_000_000,
        Some("Thunderbolt Bridge"),
    )
}

fn studio() -> Worker {
    w(
        "studio",
        "Mac Studio",
        Some("lan"),
        Some(0.9),
        61.0,
        38_200_000_000,
        1_200_000_000_000,
        Some("Ethernet"),
    )
}

fn air() -> Worker {
    w(
        "air",
        "MacBook Air",
        Some("lan"),
        Some(4.2),
        8.0,
        5_100_000_000,
        96_000_000_000,
        Some("Wi-Fi"),
    )
}

fn off(mut x: Worker, reason: &str, since: &str) -> Worker {
    x.switch = "off".into();
    x.reason = Some(reason.into());
    x.since = Some(iso_d(since));
    x.path = None;
    x.latency_ms = None;
    x.ssd = None;
    x.ports = Some(BTreeMap::new());
    x.cpu_pct = None;
    x.mem_free_bytes = None;
    x.disk_free_bytes = None;
    x
}

fn job(id: &str, cmd: &str, dir: &str, start: &str, on: &str, label: &str) -> RunningJob {
    RunningJob {
        id: Some(id.into()),
        cmd: cmd.into(),
        dir: Some(format!("{ROOT}/{dir}")),
        started_at: Some(iso_d(start)),
        since: None,
        machine: Some(on.into()),
        label: Some(label.into()),
        kind: Some("run".into()),
        elapsed: None,
    }
}

fn j_hf() -> RunningJob {
    job(
        "j1",
        "npx hyperframes render .",
        "Video/2026-11-27-promo",
        "27T14:28:48",
        "macbook",
        "render promo",
    )
}
fn j_uv() -> RunningJob {
    job(
        "j2",
        "uv run build.py",
        "Brief/2026-11-27-deck",
        "27T14:31:19",
        "macbook",
        "build deck",
    )
}
fn j_bl() -> RunningJob {
    job(
        "j3",
        "blender -b scene.blend -a",
        "3D/2026-11-26-cabin-scene",
        "27T14:17:24",
        "studio",
        "render villa",
    )
}

fn status_with(scene: &str, ws: Vec<Worker>, js: Vec<RunningJob>) -> Status {
    let mut ws = ws;
    for x in &mut ws {
        x.busy = Some(
            js.iter()
                .any(|j| j.machine.as_deref() == Some(x.name.as_str())),
        );
    }
    Status {
        ts: now_iso(scene),
        role: None,
        data_root: Some(ROOT.into()),
        data_free_bytes: Some(1_200_000_000_000),
        host: Some(host()),
        workers: ws,
        jobs: js,
        queue: Vec::new(),
    }
}

fn worker_status(scene: &str, cpu: f64, mem: i64, disk: i64, jobs: Vec<RunningJob>) -> Status {
    Status {
        ts: now_iso(scene),
        role: Some("worker".into()),
        data_root: None,
        data_free_bytes: None,
        host: Some(Metrics {
            kind: Some("MacBook Pro".into()),
            ssd: Some(true),
            ports: Some(BTreeMap::new()),
            cpu_pct: Some(cpu),
            mem_free_bytes: Some(mem),
            disk_free_bytes: Some(disk),
        }),
        workers: Vec::new(),
        jobs,
        queue: Vec::new(),
    }
}

fn v13_status() -> Status {
    fn w13(mut x: Worker, run: i64, wait: i64, cpu: f64, mem: i64, disk: i64) -> Worker {
        x.running = Some(run);
        x.max_jobs = Some(2);
        x.waiting = Some(wait);
        x.busy = Some(run > 0);
        x.cpu_pct = Some(cpu);
        x.mem_free_bytes = Some(mem);
        x.disk_free_bytes = Some(disk);
        x
    }
    fn j(
        id: &str,
        cmd: &str,
        dir: &str,
        start: &str,
        on: &str,
        label: &str,
        kind: &str,
    ) -> RunningJob {
        RunningJob {
            id: Some(id.into()),
            cmd: cmd.into(),
            dir: Some(format!("{ROOT}/{dir}")),
            started_at: Some(iso_d13(start)),
            since: None,
            machine: Some(on.into()),
            label: Some(label.into()),
            kind: Some(kind.into()),
            elapsed: None,
        }
    }
    fn q(pos: i64, label: &str, cmd: &str, ws: &[&str], since: &str) -> Queued {
        Queued {
            id: format!("q{pos}"),
            kind: Some("run".into()),
            label: Some(label.into()),
            cmd: cmd.into(),
            workers: ws.iter().map(|s| s.to_string()).collect(),
            since: iso_d13(since),
            pos,
        }
    }
    let mut a = off(air(), "locked", "27T00:00:00");
    a.since = Some(iso_d13("13:58:00"));
    a.max_jobs = Some(2);
    a.running = Some(0);
    a.waiting = Some(0);
    Status {
        ts: iso_d13("14:32:00"),
        role: None,
        data_root: Some(ROOT.into()),
        data_free_bytes: Some(1_200_000_000_000),
        host: Some(host()),
        workers: vec![
            w13(mbp(), 2, 3, 78.0, 6_200_000_000, 398_000_000_000),
            w13(studio(), 2, 2, 92.0, 21_400_000_000, 18_000_000_000),
            a,
        ],
        jobs: vec![
            j(
                "r1",
                "npx hyperframes render .",
                "Video/2026-12-02-promo",
                "13:51:48",
                "macbook",
                "render promo",
                "run",
            ),
            j(
                "r2",
                "uv run build.py",
                "Brief/2026-12-02-deck",
                "14:00:55",
                "macbook",
                "build deck",
                "run",
            ),
            j(
                "r3",
                "blender -b scene.blend -a",
                "3D/2026-11-26-villa-uluwatu",
                "13:39:20",
                "studio",
                "render villa",
                "run",
            ),
            j(
                "r4",
                "gh run watch",
                "Dev/example-repo",
                "13:57:58",
                "studio",
                "CI example-repo #142",
                "external",
            ),
        ],
        queue: vec![
            q(
                1,
                "render reel",
                "npx hyperframes render .",
                &["macbook"],
                "14:05:00",
            ),
            q(
                2,
                "build docs",
                "uv run mkdocs build",
                &["macbook", "studio"],
                "14:12:00",
            ),
            q(
                3,
                "thumbnail",
                "python3 thumbs.py",
                &["macbook"],
                "14:19:00",
            ),
            q(
                4,
                "render kamar",
                "blender -b kamar.blend -a",
                &["studio"],
                "14:26:00",
            ),
        ],
    }
}

impl Demo {
    pub fn scenes() -> &'static [&'static str] {
        SCENES
    }

    pub fn d(s: &str) -> i64 {
        d(s)
    }

    pub fn d13(hms: &str) -> i64 {
        d13(hms)
    }

    pub fn d13_day(hms: &str, day: &str) -> i64 {
        d13_day(hms, day)
    }

    pub fn now_for(scene: &str) -> i64 {
        now_for(scene)
    }

    pub fn ssd_lost() -> i64 {
        ssd_lost()
    }

    pub fn seen_failures_at() -> i64 {
        seen_failures_at()
    }

    pub fn status(scene: &str) -> Option<Status> {
        Self::status_with(scene, false)
    }

    pub fn status_with(scene: &str, demo135: bool) -> Option<Status> {
        Some(match scene {
            "1w-normal" => status_with(scene, vec![mbp()], vec![j_hf(), j_uv()]),
            "1w-wifi" => {
                let mut x = mbp();
                x.path = Some("lan".into());
                x.iface = Some("Wi-Fi".into());
                x.latency_ms = Some(4.2);
                status_with(scene, vec![x], vec![j_hf(), j_uv()])
            }
            "1w-vpn" => {
                let mut x = mbp();
                x.path = Some("vpn".into());
                x.iface = Some("Tailscale".into());
                x.latency_ms = Some(38.0);
                status_with(scene, vec![x], vec![j_hf(), j_uv()])
            }
            "1w-off" => {
                let mut j = j_uv();
                j.machine = Some("host".into());
                status_with(scene, vec![off(mbp(), "manual", "27T14:10:00")], vec![j])
            }
            "1w-down" => status_with(
                scene,
                vec![off(mbp(), "unreachable", "27T14:21:00")],
                vec![],
            ),
            "1w-ssd" => {
                let mut x = mbp();
                x.ssd = Some(false);
                status_with(scene, vec![x], vec![j_hf(), j_uv()])
            }
            "3w-normal" => status_with(
                scene,
                vec![mbp(), studio(), air()],
                vec![j_hf(), j_uv(), j_bl()],
            ),
            "3w-masalah" => status_with(
                scene,
                vec![
                    mbp(),
                    off(studio(), "manual", "27T13:40:00"),
                    off(air(), "unreachable", "27T14:21:00"),
                ],
                vec![j_hf(), j_uv()],
            ),
            "3w-ssd" => {
                let mut x = mbp();
                x.ssd = Some(false);
                status_with(
                    scene,
                    vec![x, studio(), air()],
                    vec![j_hf(), j_uv(), j_bl()],
                )
            }
            "v13" => {
                let mut s = v13_status();
                if demo135 {
                    let i = s.workers.iter().position(|w| w.name == "air").unwrap();
                    s.workers[i].reason = Some("unreachable".into());
                }
                s
            }
            "v13-worker" => worker_status(scene, 78.0, 6_200_000_000, 398_000_000_000, vec![]),
            "worker" => {
                let jobs = [j_hf(), j_uv()]
                    .into_iter()
                    .map(|j| RunningJob {
                        id: j.id,
                        cmd: j.cmd,
                        dir: Some(String::new()),
                        started_at: j.started_at,
                        since: None,
                        machine: None,
                        label: j.label,
                        kind: None,
                        elapsed: None,
                    })
                    .collect();
                worker_status(scene, 23.0, 9_800_000_000, 412_000_000_000, jobs)
            }
            "worker-empty" => worker_status(scene, 23.0, 9_800_000_000, 412_000_000_000, vec![]),
            _ => return None,
        })
    }

    /// Demo actions change the fixed data in memory only.
    pub fn apply(args: &[String], st: Option<Status>) -> Option<Status> {
        let mut st = st?;
        if st.is_worker() || args.len() < 2 {
            return Some(st);
        }
        let Some(i) = st.workers.iter().position(|w| w.name == args[1]) else {
            return Some(st);
        };
        match (args[0].as_str(), args.last().map(String::as_str)) {
            ("switch", Some("off")) => {
                st.workers[i] = off(st.workers[i].clone(), "manual", "27T14:32:00");
            }
            ("switch", Some("on")) => {
                if let Some(x) = [mbp(), studio(), air()]
                    .into_iter()
                    .find(|x| x.name == args[1])
                {
                    st.workers[i] = x;
                }
            }
            ("remount", _) => st.workers[i].ssd = Some(true),
            _ => {}
        }
        Some(st)
    }

    pub fn history(scene: &str) -> Vec<JobRecord> {
        if scene.starts_with("v13") {
            history13()
        } else {
            history()
        }
    }

    pub fn board() -> Option<Board> {
        Self::board_for("")
    }

    pub fn board_for(scene: &str) -> Option<Board> {
        let mut b = Board::decode(BOARD_JSON.as_bytes()).ok()?;
        if scene.starts_with("v13") {
            b.cards.insert(
                0,
                Card {
                    id: "sidekick:e2".into(),
                    source: "sidekick".into(),
                    harness: "Sidekick".into(),
                    agent: Some("export audio".into()),
                    machine: Some("macbook-pro".into()),
                    title: Some("ffmpeg -i take3.wav take3.m4a".into()),
                    state: "stuck".into(),
                    since: Some(d13("12:47:00")),
                    reason: Some("expired".into()),
                    exit: None,
                    open: None,
                    ask: None,
                    answered: None,
                    actions: None,
                    stale: None,
                    chat: None,
                    subs: None,
                    last_at: None,
                    tool: None,
                    summary: None,
                },
            );
        }
        if lang() == "id" {
            for c in &mut b.cards {
                if let Some(t) = c.title.take() {
                    c.title = Some(board_id(&t).unwrap_or(&t).to_string());
                }
                if let Some(a) = c.agent.take() {
                    c.agent = Some(board_id(&a).unwrap_or(&a).to_string());
                }
            }
        }
        Some(b)
    }

    pub fn quota(worker: bool) -> Option<Quota> {
        Self::quota_with(worker, false)
    }

    pub fn quota_with(worker: bool, keychain_allowed: bool) -> Option<Quota> {
        let ts14_30 = parse_ts("2026-12-02T14:30:00+08:00").unwrap();
        let cx = Source {
            name: "codex".into(),
            state: "ok".into(),
            plan: Some("Plus".into()),
            checked_at: Some(ts14_30),
            ok_at: Some(ts14_30),
            retry_at: None,
            error: None,
            limited: Some(false),
            windows: Some(vec![
                win("5h", 91.0, "2026-12-02T15:10:00+08:00"),
                win("7d", 64.0, "2026-12-05T09:00:00+08:00"),
            ]),
            credits: None,
        };
        let cl = Source {
            name: "claude".into(),
            state: "ok".into(),
            plan: Some("Max".into()),
            checked_at: Some(ts14_30),
            ok_at: Some(ts14_30),
            retry_at: None,
            error: None,
            limited: None,
            windows: Some(vec![
                win("5h", 22.0, "2026-12-02T17:00:00+08:00"),
                win("7d", 48.0, "2026-12-03T10:00:00+08:00"),
                win("7d opus", 81.0, "2026-12-03T10:00:00+08:00"),
            ]),
            credits: None,
        };
        let or = Source {
            name: "openrouter".into(),
            state: "ok".into(),
            plan: None,
            checked_at: Some(ts14_30),
            ok_at: Some(ts14_30),
            retry_at: None,
            error: None,
            limited: None,
            windows: Some(vec![]),
            credits: Some(Credits {
                balance: Some(12.4),
            }),
        };
        let cl_s = Source {
            name: "claude".into(),
            state: "ok".into(),
            plan: Some("Pro".into()),
            checked_at: Some(ts14_30),
            ok_at: Some(ts14_30),
            retry_at: None,
            error: None,
            limited: None,
            windows: Some(vec![
                win("5h", 40.0, "2026-12-02T16:00:00+08:00"),
                win("7d", 55.0, "2026-12-04T08:00:00+08:00"),
            ]),
            credits: None,
        };
        let cx_s = Source {
            name: "codex".into(),
            state: "login".into(),
            plan: None,
            checked_at: Some(ts14_30),
            ok_at: None,
            retry_at: None,
            error: None,
            limited: None,
            windows: Some(vec![]),
            credits: None,
        };
        let ts13_55 = parse_ts("2026-12-02T13:55:00+08:00").unwrap();
        let cl_a = Source {
            name: "claude".into(),
            state: "ok".into(),
            plan: Some("Pro".into()),
            checked_at: Some(ts13_55),
            ok_at: Some(ts13_55),
            retry_at: None,
            error: None,
            limited: None,
            windows: Some(vec![
                win("5h", 10.0, "2026-12-02T16:40:00+08:00"),
                win("7d", 30.0, "2026-12-04T08:00:00+08:00"),
            ]),
            credits: None,
        };
        let cl_w = if keychain_allowed {
            cl_s.clone()
        } else {
            Source {
                name: "claude".into(),
                state: "permit".into(),
                plan: None,
                checked_at: Some(ts14_30),
                ok_at: None,
                retry_at: None,
                error: None,
                limited: None,
                windows: Some(vec![]),
                credits: None,
            }
        };
        let machines = if worker {
            vec![Machine {
                name: "local".into(),
                state: "ok".into(),
                ts: Some(ts14_30),
                sources: vec![cx, cl_w],
            }]
        } else {
            vec![
                Machine {
                    name: "host".into(),
                    state: "ok".into(),
                    ts: Some(ts14_30),
                    sources: vec![cx.clone(), cl.clone(), or],
                },
                Machine {
                    name: "macbook".into(),
                    state: "ok".into(),
                    ts: Some(ts14_30),
                    sources: vec![cx, cl],
                },
                Machine {
                    name: "studio".into(),
                    state: "ok".into(),
                    ts: Some(ts14_30),
                    sources: vec![cl_s, cx_s],
                },
                Machine {
                    name: "air".into(),
                    state: "off".into(),
                    ts: Some(ts13_55),
                    sources: vec![cl_a],
                },
            ]
        };
        Some(Quota {
            ts: Some(ts14_30),
            minutes: Some(5),
            low_pct: Some(10),
            machines,
        })
    }

    pub fn health() -> BTreeMap<String, Health> {
        let m = r#"{"name":"macbook","state":"ok","checkedAt":"2026-12-02T14:30:00+08:00","thermal":{"source":"script","level":"Nominal","cpuW":6.1},"battery":{"pct":84,"ac":true},"diskFreeBytes":398000000000,"load":3.2,"cores":10,"bootAt":"2026-11-30T08:12:00+08:00","macos":"27.2.1","app":"1.3.0","autoUpdate":false,"fileVault":true,"keepAwake":true,"warn":[]}"#;
        let s = r#"{"name":"studio","state":"ok","checkedAt":"2026-12-02T14:30:00+08:00","thermal":{"source":"pmset","level":"warning","cpuW":null},"battery":null,"diskFreeBytes":18000000000,"load":14.8,"cores":20,"bootAt":"2026-11-25T21:40:00+08:00","macos":"27.2.1","app":"1.2.0","autoUpdate":true,"fileVault":true,"keepAwake":false,"warn":["thermal","disk","autoUpdate","app"]}"#;
        let a = r#"{"name":"air","state":"locked","checkedAt":"2026-12-02T13:55:00+08:00","thermal":{"source":"pmset","level":"Nominal","cpuW":null},"battery":{"pct":62,"ac":true},"diskFreeBytes":96000000000,"load":0.4,"cores":8,"bootAt":null,"macos":"27.2.1","app":"1.3.0","autoUpdate":false,"fileVault":true,"keepAwake":true,"warn":[]}"#;
        [m, s, a]
            .into_iter()
            .filter_map(|x| Health::decode(x.as_bytes()).ok())
            .map(|h| (h.name.clone(), h))
            .collect()
    }

    pub fn stats() -> Option<WorkerStats> {
        fn days(h: &[f64]) -> Vec<Day> {
            const NAMES: [&str; 8] = [
                "2026-11-25",
                "2026-11-26",
                "2026-11-27",
                "2026-11-28",
                "2026-11-29",
                "2026-11-30",
                "2026-12-01",
                "2026-12-02",
            ];
            h.iter()
                .enumerate()
                .map(|(i, x)| Day {
                    day: NAMES[i].into(),
                    jobs: if *x > 0.0 { 5 } else { 0 },
                    seconds: (*x * 3600.0) as i64,
                    failed: 0,
                })
                .collect()
        }
        Some(WorkerStats {
            since: Some(parse_ts("2026-11-25T09:00:00+08:00").unwrap()),
            until: Some(parse_ts("2026-12-02T14:30:00+08:00").unwrap()),
            workers: vec![
                StatsW {
                    name: "macbook".into(),
                    jobs: 100,
                    ok: 98,
                    failed: 2,
                    seconds: 36000,
                    longest: Some(Longest {
                        label: Some("ci: build".into()),
                        seconds: Some(1800),
                        day: Some("2026-11-30".into()),
                    }),
                    days: days(&[0.8, 1.2, 1.5, 0.3, 0.9, 4.0, 0.8, 0.5]),
                },
                StatsW {
                    name: "studio".into(),
                    jobs: 64,
                    ok: 63,
                    failed: 1,
                    seconds: 81600,
                    longest: Some(Longest {
                        label: Some("render villa".into()),
                        seconds: Some(8040),
                        day: Some("2026-12-01".into()),
                    }),
                    days: days(&[2.0, 3.5, 1.0, 0.0, 4.2, 3.0, 6.5, 2.5]),
                },
                StatsW {
                    name: "air".into(),
                    jobs: 18,
                    ok: 18,
                    failed: 0,
                    seconds: 11160,
                    longest: Some(Longest {
                        label: Some("build docs".into()),
                        seconds: Some(1440),
                        day: Some("2026-11-27".into()),
                    }),
                    days: days(&[0.5, 0.4, 1.1, 0.0, 0.3, 0.6, 0.2, 0.0]),
                },
            ],
        })
    }

    pub fn update(kind: &str, _worker: bool) -> Option<UpdateInfo> {
        let latest = if kind == "latest" { "1.3.0" } else { "1.3.3" };
        let notes = "Check for Updates: Sidekick checks GitHub once a day and installs a new version on your click.\nWorkers get the host's version by themselves once they have no job.\nQuota numbers are green, yellow or red by what is left.\n\nFull notes: https://github.com/air-buddy410/sidekick-rust/releases";
        Some(UpdateInfo {
            checked_at: Some(parse_ts("2026-12-02T14:10:00+08:00").unwrap()),
            ok_at: Some(parse_ts("2026-12-02T14:10:00+08:00").unwrap()),
            error: if kind == "failed" {
                Some("timeout".into())
            } else {
                None
            },
            current: Some("1.3.0".into()),
            latest: Some(latest.into()),
            available: Some(kind != "latest"),
            published_at: Some(parse_ts("2026-12-02T02:00:00Z").unwrap()),
            url: Some("https://github.com/air-buddy410/sidekick-rust/releases/tag/v1.3.3".into()),
            notes: Some(notes.into()),
            blocked: if kind == "blocked" {
                Some("not-writable".into())
            } else {
                None
            },
            dev_cli: Some(kind == "devcli"),
        })
    }

    pub fn sync(state: &str) -> BTreeMap<String, SyncW> {
        BTreeMap::from([(
            "studio".to_string(),
            SyncW {
                name: "studio".into(),
                app: Some("1.2.0".into()),
                state: state.into(),
                reason: Some("busy".into()),
                since: Some(d13("14:05:00")),
            },
        )])
    }

    pub fn awake() -> Awake {
        Awake {
            want: Some(0),
            sleep_disabled: Some(false),
            rule: Some(false),
            reason: Some("no-rule".into()),
            ac: None,
            jobs: None,
        }
    }

    pub fn tools(st: Option<&Status>, synced: &BTreeSet<String>) -> ToolsReport {
        fn miss_map(
            brew: &[&str],
            cask: &[&str],
            npm: &[&str],
            uv: &[&str],
        ) -> BTreeMap<String, Vec<String>> {
            BTreeMap::from([
                (
                    "brew".to_string(),
                    brew.iter().map(|s| s.to_string()).collect(),
                ),
                (
                    "cask".to_string(),
                    cask.iter().map(|s| s.to_string()).collect(),
                ),
                (
                    "npm".to_string(),
                    npm.iter().map(|s| s.to_string()).collect(),
                ),
                ("uv".to_string(), uv.iter().map(|s| s.to_string()).collect()),
            ])
        }
        let miss: BTreeMap<&str, BTreeMap<String, Vec<String>>> = BTreeMap::from([
            (
                "macbook",
                miss_map(&["ffmpeg", "yt-dlp"], &[], &["hyperframes"], &["ruff"]),
            ),
            ("studio", miss_map(&[], &["blender"], &[], &[])),
            ("air", miss_map(&["imagemagick"], &[], &[], &[])),
        ]);
        let empty = miss_map(&[], &[], &[], &[]);
        let workers = st
            .map(|s| s.workers.as_slice())
            .unwrap_or(&[])
            .iter()
            .map(|w| {
                if w.up() != Up::Up {
                    return ToolsW {
                        name: w.name.clone(),
                        state: if w.reason.as_deref() == Some("manual") {
                            "off manual".into()
                        } else {
                            "off unreachable".into()
                        },
                        missing: None,
                    };
                }
                let missing = if synced.contains(&w.name) {
                    empty.clone()
                } else {
                    miss.get(w.name.as_str())
                        .cloned()
                        .unwrap_or_else(|| empty.clone())
                };
                ToolsW {
                    name: w.name.clone(),
                    state: format!("on {}", w.path.as_deref().unwrap_or("lan")),
                    missing: Some(missing),
                }
            })
            .collect();
        ToolsReport { workers }
    }

    pub fn config(names: &[String]) -> Config {
        let all = [mbp(), studio(), air()];
        let workers: Vec<ConfigWorker> = all
            .into_iter()
            .filter(|x| names.contains(&x.name))
            .map(|x| ConfigWorker {
                name: x.name.clone(),
                kind: x.kind.clone(),
                tags: if x.name == "air" {
                    None
                } else {
                    Some(vec!["render".into()])
                },
                cable: if x.name == "macbook" {
                    Some("macbook-cable".into())
                } else {
                    None
                },
                lan: format!("{}-lan", x.name),
                vpn: if x.name == "studio" {
                    None
                } else {
                    Some(format!("{}-vpn", x.name))
                },
                cable_host_override: None,
                max_jobs: None,
            })
            .collect();
        Config {
            data_root: ROOT.into(),
            share: Some(Share {
                url: Some("smb://my-host.local/Work".into()),
            }),
            forward_ports: Some(vec![20128]),
            tools: Some(Tools {
                exclude: Some(vec!["docker".into(), "nginx".into()]),
                versions: None,
            }),
            workers: Some(workers),
            ..Config::default()
        }
    }

    pub fn doctor(c: Option<&Config>) -> Doctor {
        let root = c
            .map(|c| c.data_root.clone())
            .unwrap_or_else(|| ROOT.to_string());
        let mut checks = vec![
            DoctorCheck {
                target: "host".into(),
                check: "rsync".into(),
                ok: true,
                fix: None,
                warn: None,
            },
            DoctorCheck {
                target: "host".into(),
                check: "jq".into(),
                ok: true,
                fix: None,
                warn: None,
            },
            DoctorCheck {
                target: "host".into(),
                check: "config".into(),
                ok: true,
                fix: None,
                warn: None,
            },
            DoctorCheck {
                target: "host".into(),
                check: format!("dataRoot {root}"),
                ok: true,
                fix: None,
                warn: None,
            },
        ];
        if let Some(c) = c {
            for w in c.workers.as_deref().unwrap_or(&[]) {
                let path = if w.cable.is_none() { "lan" } else { "cable" };
                checks.push(DoctorCheck {
                    target: w.name.clone(),
                    check: format!("ssh ({path})"),
                    ok: true,
                    fix: None,
                    warn: None,
                });
                checks.push(DoctorCheck {
                    target: w.name.clone(),
                    check: format!("mount {root}"),
                    ok: w.name != "air",
                    fix: if w.name == "air" {
                        Some("(user) ssh air-lan \"open 'smb://my-host.local/Work'\"".into())
                    } else {
                        None
                    },
                    warn: None,
                });
            }
        }
        let ok = checks.iter().all(|c| c.ok);
        Doctor { checks, ok }
    }

    pub fn live_log(id: &str) -> Vec<String> {
        let lines: &[&str] = match id {
            "j1" => &[
                "Rendering frame 2140/3600",
                "  encoder: h264 crf 18, 30 fps",
                "Wrote chunk 07 (12.4 MB)",
                "warning: font fallback for 'Instrument Serif' in scene-04/title.html, using the system serif instead",
                "Rendering frame 2260/3600",
            ],
            "j2" => &[
                "Building slides 12/18",
                "Embedding fonts",
                "Slide 13: image 2400×1350 resized",
            ],
            "j3" => &[
                "Fra:118 Mem:2.1G | Rendering 64/128 samples",
                "Fra:118 Mem:2.1G | Denoising",
                "Saved: frame_0118.png",
                "Fra:119 Mem:2.1G | Syncing objects",
                "Fra:119 Mem:2.1G | Rendering 12/128 samples",
            ],
            _ => {
                let alt = format!("j{}", id.chars().skip(1).collect::<String>());
                if alt == id {
                    return Vec::new();
                }
                return Self::live_log(&alt);
            }
        };
        lines.iter().map(|s| s.to_string()).collect()
    }

    pub fn log() -> &'static str {
        "[14:29:52] encoding frame 812/1401\n[14:29:58] write /Volumes/Work/Video/2026-11-27-promo/out/frame-0812.png\n[14:30:00] error: ENOENT /Volumes/Work not mounted\n[14:30:00] exit 1\n"
    }

    pub fn sync_log() -> Vec<String> {
        [
            "macbook",
            "==> Fetching ffmpeg",
            "==> Installing ffmpeg",
            "==> Pouring ffmpeg--8.0.arm64_tahoe.bottle.tar.gz",
            "==> Installing yt-dlp",
            "added 1 package in 6s",
            "Installed 1 executable: ruff",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }
}

fn win(name: &str, used: f64, reset: &str) -> Window {
    Window {
        name: name.into(),
        used_pct: used,
        reset_at: Some(parse_ts(reset).unwrap()),
    }
}

use crate::model::JobRecord;

#[allow(clippy::too_many_arguments)]
fn r(
    id: &str,
    cmd: &str,
    dir: &str,
    ts: &str,
    sec: i64,
    exit: i64,
    st: &str,
    on: Option<&str>,
    fb: bool,
    label: Option<&str>,
) -> JobRecord {
    JobRecord {
        id: id.into(),
        cmd: cmd.into(),
        dir: if dir.starts_with('/') {
            dir.into()
        } else {
            format!("{ROOT}/{dir}")
        },
        machine: on.map(String::from),
        fallback: fb,
        start: d(ts),
        exit: Some(exit),
        duration_ms: Some(sec * 1000),
        status: Some(st.into()),
        label: label.map(String::from),
        ..Default::default()
    }
}

fn history() -> Vec<JobRecord> {
    vec![
        r(
            "h1",
            "npx hyperframes render .",
            "Video/2026-11-27-promo",
            "27T14:27:47",
            133,
            1,
            "failed",
            Some("macbook"),
            false,
            Some("render promo"),
        ),
        r(
            "h2",
            "uv run build.py",
            "Brief/2026-11-27-deck",
            "27T14:10:30",
            46,
            0,
            "ok",
            Some("host"),
            true,
            Some("build deck"),
        ),
        r(
            "h3",
            "blender -b scene.blend -a",
            "3D/2026-11-26-cabin-scene",
            "27T13:02:00",
            862,
            0,
            "ok",
            Some("studio"),
            false,
            Some("render villa"),
        ),
        r(
            "h4",
            "ffmpeg -i in.mov -c:v h264 out.mp4",
            "Video/booth-v2",
            "27T12:15:00",
            151,
            0,
            "ok",
            Some("macbook"),
            false,
            None,
        ),
        r(
            "h5",
            "python3 export_pdf.py",
            "Brief/2026-11-27-deck",
            "27T11:58:00",
            9,
            0,
            "ok",
            Some("macbook"),
            false,
            None,
        ),
        r(
            "h6",
            "npm run build",
            "Dev/sidekick-site",
            "27T11:20:00",
            37,
            1,
            "failed",
            Some("macbook"),
            false,
            None,
        ),
        r(
            "h7",
            "make",
            "/tmp/coba",
            "27T10:51:00",
            0,
            3,
            "rejected",
            None,
            false,
            None,
        ),
        r(
            "h8",
            "npx remotion render",
            "Video/reel-edukasi",
            "26T17:30:00",
            185,
            0,
            "ok",
            Some("host"),
            true,
            None,
        ),
        r(
            "h9",
            "uv run ocr.py scan.pdf",
            "Brief/arsip-nota",
            "26T15:11:00",
            52,
            0,
            "ok",
            Some("air"),
            false,
            None,
        ),
        r(
            "h10",
            "npx hyperframes render .",
            "Video/2026-11-26-teaser",
            "26T10:44:00",
            291,
            0,
            "ok",
            Some("macbook"),
            false,
            None,
        ),
    ]
}

fn history13() -> Vec<JobRecord> {
    let ok = JobRecord {
        id: "e1".into(),
        cmd: "uv run build.py".into(),
        dir: format!("{ROOT}/Brief/2026-12-02-deck"),
        machine: Some("macbook".into()),
        start: d13("13:12:00"),
        exit: Some(0),
        duration_ms: Some(41_000),
        status: Some("ok".into()),
        label: Some("build deck".into()),
        wait_ms: Some(12 * 60_000),
        ..Default::default()
    };
    let ex = JobRecord {
        id: "e2".into(),
        cmd: "ffmpeg -i take3.wav take3.m4a".into(),
        dir: format!("{ROOT}/Video/podcast-12"),
        machine: None,
        start: d13("12:47:00"),
        exit: None,
        duration_ms: Some(0),
        status: Some("expired".into()),
        label: Some("export audio".into()),
        wait_ms: Some(60 * 60_000),
        workers: Some(vec!["macbook".into()]),
        ..Default::default()
    };
    let failed = JobRecord {
        id: "e3".into(),
        cmd: "npm test".into(),
        dir: format!("{ROOT}/Dev/checkout"),
        machine: Some("macbook".into()),
        start: d13("12:05:00"),
        exit: Some(1),
        duration_ms: Some(48_000),
        status: Some("failed".into()),
        label: Some("checkout tests".into()),
        ..Default::default()
    };
    let villa = JobRecord {
        id: "e4".into(),
        cmd: "blender -b scene.blend -a".into(),
        dir: format!("{ROOT}/3D/2026-11-26-villa-uluwatu"),
        machine: Some("studio".into()),
        start: d13("11:30:00"),
        exit: Some(0),
        duration_ms: Some(8_040_000),
        status: Some("ok".into()),
        label: Some("render villa".into()),
        ..Default::default()
    };
    vec![ok, ex, failed, villa]
}

fn board_id(s: &str) -> Option<&'static str> {
    Some(match s {
        "Pick one of two palettes for the pricing page" => {
            "Pilih satu dari dua palet halaman harga"
        }
        "Permission to run the test database migration" => "Izin menjalankan migrasi database uji",
        "Update the install README" => "Perbarui README instalasi",
        "Add tests for CSV import" => "Tambah tes untuk impor CSV",
        "Refactor the billing module" => "Refaktor modul tagihan",
        "Review PR #42 navigation" => "Tinjau PR #42 navigasi",
        "Summarize Swift release notes" => "Rangkum catatan rilis Swift",
        "Fix button spacing on phones" => "Perbaiki jarak tombol di HP",
        "Fix typo in settings copy" => "Perbaiki salah ketik di teks pengaturan",
        "Add alt text to screenshots" => "Tambah teks alt ke tangkapan layar",
        "Bump lint rules to the new preset" => "Naikkan aturan lint ke preset baru",
        "Rename keys in the env sample" => "Ganti nama kunci di contoh env",
        "Tidy footer links" => "Rapikan tautan kaki halaman",
        "List open accessibility issues" => "Daftar isu aksesibilitas terbuka",
        "checkout tests" => "tes checkout",
        "No test API key yet" => "Kunci API uji belum ada",
        "Translate the user guide" => "Terjemahkan panduan pengguna",
        _ => return None,
    })
}

const BOARD_JSON: &str = r#"{"ts":"2026-11-29T14:32:00+08:00","staleDays":7,"hermes":true,"host":{"title":"Mac mini","kind":"mini"},
 "sources":[{"name":"hermes-kanban","ok":true,"error":null,"cards":4,"since":null},{"name":"orca","ok":true,"error":null,"cards":2,"since":null},{"name":"claude-code","ok":true,"error":null,"cards":3,"since":null},{"name":"codex","ok":true,"error":null,"cards":2,"since":null},{"name":"hermes-chat","ok":false,"error":"database is locked","cards":0,"since":"2026-11-29T14:20:00+08:00"},{"name":"sidekick","ok":true,"error":null,"cards":6,"since":null},{"name":"opencode","ok":true,"error":null,"cards":2,"since":null},{"name":"antigravity","ok":true,"error":null,"cards":2,"since":null},{"name":"omp","ok":true,"error":null,"cards":1,"since":null}],"cards":[
  {"id":"hermes-kanban:t_ex01","source":"hermes-kanban","harness":"Hermes","agent":"reviewer","machine":"host","title":"Pick one of two palettes for the pricing page","state":"decide","since":"2026-11-29T11:22:00+08:00","reason":"needs_input","open":["hermes","kanban","show","t_ex01"],"actions":["answer","close"],"answered":false,"stale":false,"ask":"Palette A keeps the current teal; palette B moves to warm orange. A is safer for contrast, B matches the new logo. Which one?","chat":"https://t.me/example_reviewer_bot?text=t_ex01%20"},
  {"id":"orca:ex-frontend-12","source":"orca","harness":"Orca","agent":"frontend","machine":"macbook-pro","title":"Permission to run the test database migration","state":"decide","since":"2026-11-29T14:08:00+08:00","reason":"needs_input","open":["orca","open","ex-frontend-12"]},
  {"id":"claude-code:ex-docs-3","source":"claude-code","harness":"Claude Code","agent":"docs","machine":"host","title":"Update the install README","state":"working","since":"2026-11-29T14:02:00+08:00","reason":null,"open":null},
  {"id":"hermes-kanban:t_ex02","source":"hermes-kanban","harness":"Hermes","agent":"backend","machine":"host","title":"Add tests for CSV import","state":"working","since":"2026-11-29T13:48:00+08:00","reason":null,"open":["hermes","kanban","show","t_ex02"]},
  {"id":"sidekick:j_ex11","source":"sidekick","harness":"Sidekick","agent":"render promo","machine":"macbook-pro","title":"npx hyperframes render .","state":"working","since":"2026-11-29T14:28:00+08:00","reason":null,"open":null},
  {"id":"codex:ex-builder-7","source":"codex","harness":"Codex","agent":"builder","machine":"macbook-pro","title":"Refactor the billing module","state":"working","since":"2026-11-29T14:20:00+08:00","reason":null,"open":null},
  {"id":"sidekick:j_ex12","source":"sidekick","harness":"Sidekick","agent":"render villa","machine":"mac-studio","title":"blender -b scene.blend -a","state":"working","since":"2026-11-29T14:17:00+08:00","reason":null,"open":null},
  {"id":"opencode:ex-rev-42","source":"opencode","harness":"OpenCode","agent":"reviewer","machine":"host","title":"Review PR #42 navigation","state":"done","since":"2026-11-29T13:40:00+08:00","reason":null,"open":null},
  {"id":"sidekick:j_ex09","source":"sidekick","harness":"Sidekick","agent":"build deck","machine":"macbook-pro","title":"uv run build.py","state":"done","since":"2026-11-29T13:12:00+08:00","reason":null,"open":null},
  {"id":"antigravity:ex-res-5","source":"antigravity","harness":"Antigravity","agent":"research","machine":"host","title":"Summarize Swift release notes","state":"done","since":"2026-11-29T12:05:00+08:00","reason":null,"open":null},
  {"id":"omp:ex-fe-9","source":"omp","harness":"omp","agent":"frontend","machine":"macbook-pro","title":"Fix button spacing on phones","state":"done","since":"2026-11-29T11:30:00+08:00","reason":null,"open":null},
  {"id":"sidekick:j_ex08","source":"sidekick","harness":"Sidekick","agent":"CI example-repo #141","machine":"host","title":"gh run watch","state":"done","since":"2026-11-29T10:58:00+08:00","reason":null,"open":null},
  {"id":"opencode:ex-rev-41","source":"opencode","harness":"OpenCode","agent":"reviewer","machine":"host","title":"Fix typo in settings copy","state":"done","since":"2026-11-29T10:41:00+08:00","reason":null,"open":null},
  {"id":"claude-code:ex-docs-2","source":"claude-code","harness":"Claude Code","agent":"docs","machine":"host","title":"Add alt text to screenshots","state":"done","since":"2026-11-29T10:20:00+08:00","reason":null,"open":null},
  {"id":"codex:ex-builder-6","source":"codex","harness":"Codex","agent":"builder","machine":"macbook-pro","title":"Bump lint rules to the new preset","state":"done","since":"2026-11-29T09:52:00+08:00","reason":null,"open":null},
  {"id":"sidekick:j_ex07","source":"sidekick","harness":"Sidekick","agent":"CI example-repo #140","machine":"host","title":"gh run watch","state":"done","since":"2026-11-29T09:31:00+08:00","reason":null,"open":null},
  {"id":"hermes-kanban:t_ex03","source":"hermes-kanban","harness":"Hermes","agent":"backend","machine":"host","title":"Rename keys in the env sample","state":"done","since":"2026-11-29T09:14:00+08:00","reason":null,"open":null},
  {"id":"orca:ex-frontend-11","source":"orca","harness":"Orca","agent":"frontend","machine":"macbook-pro","title":"Tidy footer links","state":"done","since":"2026-11-29T08:47:00+08:00","reason":null,"open":null},
  {"id":"antigravity:ex-res-4","source":"antigravity","harness":"Antigravity","agent":"research","machine":"host","title":"List open accessibility issues","state":"done","since":"2026-11-29T08:20:00+08:00","reason":null,"open":null},
  {"id":"sidekick:j_ex10","source":"sidekick","harness":"Sidekick","agent":"checkout tests","machine":"macbook-pro","title":"npm test","state":"stuck","since":"2026-11-29T14:05:00+08:00","reason":"failed","exit":1,"open":null},
  {"id":"hermes-kanban:t_ex04","source":"hermes-kanban","harness":"Hermes","agent":"backend","machine":"host","title":"No test API key yet","state":"stuck","since":"2026-11-20T12:40:00+08:00","reason":"blocked","open":["hermes","kanban","show","t_ex04"],"actions":["resume","close"],"answered":null,"stale":true,"ask":"I need a test API key for the payment sandbox before I can go on.","chat":null},
  {"id":"claude-code:ex-docs-1","source":"claude-code","harness":"Claude Code","agent":"docs","machine":"host","title":"Translate the user guide","state":"stuck","since":"2026-11-29T11:50:00+08:00","reason":"silent","open":null}],
 "workers":[{"name":"macbook-pro","title":"MacBook Pro","kind":"laptop","switch":"on","path":"cable","busy":true,"up":"up"},{"name":"mac-studio","title":"Mac Studio","kind":"studio","switch":"on","path":"lan","busy":true,"up":"up"},{"name":"macbook-air","title":"MacBook Air","kind":"laptop","switch":"off","path":"vpn","busy":false,"up":"off"}],
 "machinesAt":"2026-11-29T14:32:00+08:00",
 "machines":[
  {"name":"host","title":"Mac mini","kind":"mini","role":"host","load":4.14,"cpuPct":41,"memFreePct":38,"jobs":[],"heavy":[]},
  {"name":"macbook-pro","title":"MacBook Pro","kind":"laptop","role":"worker","up":"up","switch":"on","path":"cable","latencyMs":0.4,"iface":"Thunderbolt Bridge","load":2.3,"cpuPct":23,"memFreePct":46,"running":1,"maxJobs":2,"waiting":0,"jobs":[{"id":"j_ex11","label":"render promo","cmd":"npx hyperframes render .","since":"2026-11-29T14:28:00+08:00"}],"heavy":[]},
  {"name":"mac-studio","title":"Mac Studio","kind":"studio","role":"worker","up":"up","switch":"on","path":"lan","latencyMs":0.9,"iface":"Ethernet","load":3.2,"cpuPct":61,"memFreePct":44,"running":1,"maxJobs":2,"waiting":0,"jobs":[{"id":"j_ex12","label":"render villa","cmd":"blender -b scene.blend -a","since":"2026-11-29T14:17:00+08:00"}],"heavy":[]},
  {"name":"macbook-air","title":"MacBook Air","kind":"laptop","role":"worker","up":"off","switch":"off","reason":"manual","path":"vpn","load":null,"cpuPct":null,"memFreePct":null,"running":0,"maxJobs":2,"waiting":0,"jobs":[],"heavy":[]}
 ],
 "usage":{"since":"2026-11-29T00:00:00+08:00","rows":[{"provider":"provider-1","model":"model-a-large","requests":214,"input":1240000,"cached":610000,"output":98400},{"provider":"provider-1","model":"model-b-fast","requests":156,"input":402000,"cached":120000,"output":41200},{"provider":"provider-2","model":"model-c-mini","requests":42,"input":88100,"cached":0,"output":12600}]}}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Status;

    #[test]
    fn every_demo_scene_returns_and_decodes() {
        for k in Demo::scenes().iter().skip(1) {
            let s = Demo::status(k).unwrap_or_else(|| panic!("{k} missing"));
            let parsed = Status::parse(
                serde_json::to_string(&status_json_like(&s))
                    .unwrap()
                    .as_bytes(),
            );
            assert!(parsed.is_ok(), "{k}: {parsed:?}");
            assert!(parse_ts(&s.ts).is_some(), "{k} ts");
            for w in &s.workers {
                if let Some(since) = &w.since {
                    assert!(parse_ts(since).is_some(), "{k} worker since");
                }
            }
            for j in &s.jobs {
                if let Some(at) = &j.started_at {
                    assert!(parse_ts(at).is_some(), "{k} job start");
                }
            }
        }
        assert!(Demo::status("checking").is_none());
        let off = Demo::apply(
            &["switch".into(), "macbook".into(), "off".into()],
            Demo::status("1w-normal"),
        )
        .unwrap();
        assert_eq!(off.workers[0].up(), Up::Off);
    }

    /// Serialize the demo Status into the same JSON shape the CLI writes, so the real decoder runs.
    fn status_json_like(s: &Status) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert("ts".into(), serde_json::json!(s.ts));
        if let Some(r) = &s.role {
            m.insert("role".into(), serde_json::json!(r));
        }
        if let Some(r) = &s.data_root {
            m.insert("dataRoot".into(), serde_json::json!(r));
        }
        if let Some(v) = s.data_free_bytes {
            m.insert("dataFreeBytes".into(), serde_json::json!(v));
        }
        if let Some(h) = &s.host {
            let mut hm = serde_json::Map::new();
            if let Some(k) = &h.kind {
                hm.insert("kind".into(), serde_json::json!(k));
            }
            if let Some(v) = h.ssd {
                hm.insert("ssd".into(), serde_json::json!(v));
            }
            if let Some(p) = &h.ports {
                hm.insert("ports".into(), serde_json::json!(p));
            }
            if let Some(v) = h.cpu_pct {
                hm.insert("cpuPct".into(), serde_json::json!(v));
            }
            if let Some(v) = h.mem_free_bytes {
                hm.insert("memFreeBytes".into(), serde_json::json!(v));
            }
            if let Some(v) = h.disk_free_bytes {
                hm.insert("diskFreeBytes".into(), serde_json::json!(v));
            }
            let hv = serde_json::Value::Object(hm);
            if s.role.as_deref() == Some("worker") {
                if let serde_json::Value::Object(hm) = hv {
                    for (k, v) in hm {
                        m.insert(k, v);
                    }
                }
            } else {
                m.insert("host".into(), hv);
            }
        }
        m.insert(
            "workers".into(),
            serde_json::json!(s
                .workers
                .iter()
                .map(|w| {
                    serde_json::json!({
                        "name": w.name, "kind": w.kind, "switch": w.switch, "reason": w.reason,
                        "since": w.since, "path": w.path, "latencyMs": w.latency_ms, "ssd": w.ssd,
                        "ports": w.ports, "cpuPct": w.cpu_pct, "memFreeBytes": w.mem_free_bytes,
                        "diskFreeBytes": w.disk_free_bytes, "iface": w.iface, "busy": w.busy,
                        "running": w.running, "maxJobs": w.max_jobs, "waiting": w.waiting
                    })
                })
                .collect::<Vec<_>>()),
        );
        m.insert(
            "jobs".into(),
            serde_json::json!(
                s.jobs
                    .iter()
                    .map(|j| {
                        serde_json::json!({
                            "id": j.id, "cmd": j.cmd, "dir": j.dir, "startedAt": j.started_at,
                            "since": j.since, "machine": j.machine, "label": j.label,
                            "kind": j.kind, "elapsed": j.elapsed
                        })
                    })
                    .collect::<Vec<_>>()
            ),
        );
        m.insert(
            "queue".into(),
            serde_json::json!(
                s.queue
                    .iter()
                    .map(|q| {
                        serde_json::json!({
                            "id": q.id, "kind": q.kind, "label": q.label, "cmd": q.cmd,
                            "workers": q.workers, "since": q.since, "pos": q.pos
                        })
                    })
                    .collect::<Vec<_>>()
            ),
        );
        serde_json::Value::Object(m)
    }

    #[test]
    fn demo_board_quota_health_stats_update_tools_config_doctor() {
        let bd = Demo::board_for("3w-normal").unwrap();
        assert_eq!(bd.cards.len(), 22);
        assert_eq!(bd.stale_days(), 7);
        assert_eq!(bd.machines_at, Some(bd.ts));
        let cells = bd.cells();
        assert_eq!(cells.len(), 4);
        assert_eq!(cells[0].cpu_pct, Some(41.0));
        assert_eq!(cells[0].mem_free_pct, Some(38.0));
        assert_eq!(cells[1].cpu_pct, Some(23.0));
        assert_eq!(cells[1].mem_free_pct, Some(46.0));
        assert_eq!(cells[2].cpu_pct, Some(61.0));
        assert_eq!(cells[2].mem_free_pct, Some(44.0));
        assert_eq!(Demo::board_for("v13").unwrap().cards.len(), 23);
        let qd = Demo::quota(false).unwrap();
        assert_eq!(qd.machines.len(), 4);
        assert_eq!(Demo::quota(true).unwrap().machines[0].name, "local");
        assert_eq!(
            Demo::quota_with(true, true).unwrap().machines[0].sources[1].state,
            "ok"
        );
        let hd = Demo::health();
        assert_eq!(hd.len(), 3);
        assert_eq!(hd["studio"].warns().len(), 4);
        assert_eq!(Demo::stats().unwrap().workers.len(), 3);
        assert!(Demo::update("available", false).unwrap().newer());
        assert_eq!(
            Demo::update("blocked", false).unwrap().blocked.as_deref(),
            Some("not-writable")
        );
        let st = Demo::status("3w-normal").unwrap();
        let tools = Demo::tools(Some(&st), &BTreeSet::new());
        assert_eq!(tools.workers.len(), 3);
        assert_eq!(tools.workers[0].state, "on cable");
        let synced = BTreeSet::from(["macbook".to_string()]);
        let tools2 = Demo::tools(Some(&st), &synced);
        assert_eq!(tools2.workers[0].missing.as_ref().unwrap()["brew"].len(), 0);
        let c = Demo::config(&["macbook".into(), "studio".into(), "air".into()]);
        assert_eq!(c.workers.as_ref().unwrap().len(), 3);
        assert_eq!(c.tools.as_ref().unwrap().exclude.as_ref().unwrap().len(), 2);
        let doc = Demo::doctor(Some(&c));
        assert!(!doc.ok);
        assert_eq!(
            doc.checks.last().unwrap().fix.as_deref(),
            Some("(user) ssh air-lan \"open 'smb://my-host.local/Work'\"")
        );
        assert_eq!(Demo::history("1w-normal").len(), 10);
        assert_eq!(Demo::history("v13").len(), 4);
        assert_eq!(
            Demo::history("v13")[1].outcome(),
            crate::model::Outcome::Expired
        );
        assert_eq!(Demo::sync("pending").len(), 1);
        assert_eq!(Demo::awake().reason.as_deref(), Some("no-rule"));
        assert_eq!(Demo::live_log("j1").len(), 5);
        assert_eq!(Demo::log().lines().count(), 4);
    }
}
