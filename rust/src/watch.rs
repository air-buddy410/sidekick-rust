//! `watch [install|uninstall|--once]` (R24-R27, R31, R32, R35, R42, R83, R88, A44, A47, U112-U115, u112):
//! the host loop (jobs/problems/quota/parity/summary/clean/heavy/worker/update) and its web page.
//! The JSON programs of bash 1.4.5 stay jq programs: bash `watch` already needs jq.
use crate::board::board_doc;
use crate::node::{Ctx, entries, json_file, mtime_ms};
use crate::telegram::{kc_get, tg_send};
use crate::{alive, bash_ok, die, intr, iso, js, now_s, qnow, usage};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

const WATCH_ID: &str = "io.github.sidekick.watch";

/// Message texts of bash 1.4.5 (U12); every jq program below starts with these defs.
const TXT: &str = r##"def T: {en: {start: "Job started", done: "Job finished", failed: "Job failed", machine: "Machine", time: "Time",
  exit: "Exit", cmd: "Command", off: "is unreachable since", ssd: "shared SSD disconnected", port: "tunnel down, port",
  sum: "Sidekick daily summary", jobs: "Jobs", none: "none", fail: "Failed", longest: "Longest", ext: "External jobs",
  extfail: "failed", tools: "Tools", same: "same", differ: "differ", offw: "off", decide: "Needs your decision",
  oldest: "oldest", test: "Sidekick test message from", expired: "Expired", waited: "Waited"},
 id: {start: "Job mulai", done: "Job selesai", failed: "Job gagal", machine: "Mesin", time: "Lama", exit: "Kode keluar",
  cmd: "Perintah", off: "tidak terjangkau sejak", ssd: "SSD bersama terputus", port: "tunnel mati, port",
  sum: "Ringkasan harian Sidekick", jobs: "Job", none: "tidak ada", fail: "Gagal", longest: "Terlama", ext: "Job luar",
  extfail: "gagal", tools: "Alat", same: "sama", differ: "selisih", offw: "mati", decide: "Perlu keputusanmu",
  oldest: "tertua", test: "Pesan uji Sidekick dari", expired: "Kedaluwarsa", waited: "Menunggu"}} | .[$lang] // .en;
def dur: floor | if . >= 3600 then "\(./3600|floor)h \(.%3600/60|floor)m" elif . >= 60 then "\(./60|floor)m \(.%60)s" else "\(.)s" end;
def jobs: [inputs | fromjson? | objects | select(.id | type == "string")] | group_by(.id)
  | map({id: .[0].id, s: (map(select(.event == "start")) | first), e: (map(select(.event == "end")) | first)});
def failed: .e != null and (.e.status | IN("ok", "rejected") | not);
def name: .s.label // .e.label // ((.s.cmd // .e.cmd // "")[0:80]);
def out: gsub("\n"; "\u001e");"##;

/// ISO-8601 helpers from the quota jq programs (bash QJQ).
const QJQ: &str = r##"def ep: capture("^(?<d>[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})([.][0-9]+)?(?<z>Z|[+-][0-9]{2}:?[0-9]{2})$") as $c
  | ($c.d + "Z" | fromdateiso8601) - (if $c.z == "Z" then 0 else ($c.z | sub(":"; "")) as $z
      | ($z[0:1] + "1" | tonumber) * (($z[1:3] | tonumber) * 3600 + ($z[3:5] | tonumber) * 60) end);
def liso: floor | strflocaltime("%Y-%m-%dT%H:%M:%S%z") | sub("(?<h>[+-][0-9]{2})(?<m>[0-9]{2})$"; "\(.h):\(.m)");
def qsrc: {name, state, plan, checkedAt, okAt, retryAt, error, limited, windows: [.windows[]? | {name, usedPct, resetAt}], credits};
"##;

const WATCH_JOBS_JQ: &str = r##"
    T as $t | ($seen | split("\n") | map(select(. != "")) | INDEX(.)) as $S
    | jobs[] | . as $j
    | ([if .s then "s" else empty end, if .e then "e" else empty end]) as $evs
    | ($evs | map(select($S["\($j.id) \(.)"] == null))) as $new
    | ($evs[] | "S\u001f\($j.id) \(.)"),
      ($new[] | . as $ev | ($j.s.quiet // false) as $q
        | select(if $ev == "s" then ($new | index("e") | not) and $L == 0 and ($q | not)
                 else ($j | failed) or (($q | not) and $j.e.status == "ok" and ($L == 0 or ($j.e.durationMs // 0) / 1000 >= $L)) end)
        | (if $ev == "s" then "start" elif $j.e.status == "expired" then "expired" elif ($j | failed) then "failed" else "done" end) as $k
        | "N\u001f\(if $k == "failed" or $k == "expired" then "fail" else "info" end)\u001f" + ([
            "\($t[$k]) · \($j | name)",
            "\($t.machine): \($j.s.machine // $j.e.machine // ($j.e.workers // [] | join(", ") | select(. != "")) // "host")\(if $j.s.path then " (\($j.s.path))" else "" end)",
            (if $k == "expired" then "\($t.waited): \($j.e.waitMs / 1000 | dur)"
             elif $ev == "e" and $j.e.durationMs != null then "\($t.time): \($j.e.durationMs / 1000 | dur)" else empty end),
            (if $ev == "e" and $j.e.exit != null then "\($t.exit): \($j.e.exit)" else empty end),
            "\($t.cmd): \(($j.s.cmd // $j.e.cmd // "")[0:80])"] | join("\n") | out))"##;

const HEALTH_KEYS_JQ: &str = r##"
      T as $t | def id: $lang == "id";
      def hm: if . == null then "?" else .[11:16] end;
      def lvl: if id then ({Heavy: "Panas", Trapping: "Sangat panas", Sleeping: "Kritis", warning: "Diperlambat"}[.] // .)
               else ({Heavy: "Hot", Trapping: "Very hot", Sleeping: "Critical", warning: "Slowed down"}[.] // .) end;
      def gb: . / 1073741824 * 10 | floor / 10;
      def head($k): if id then "Kesehatan · \($k)" else "Health · \($k)" end;
      . as $w
      | if $w.state == "ok" then
          $w.warn[]? as $k
        # U79: SleepDisabled held by Sidekick stays in warn[] but sends nothing
        | select($k != "sleepDisabled" or ($w.sleepAuto != true))
          | "\($w.name):health:\($k)\u001f" + ((
              if $k == "disk" then [(head("\($w.name): disk")),
                 (if id then "Sisa \($w.diskFreeBytes | gb) GB, batas \($th) GB" else "\($w.diskFreeBytes | gb) GB free, below the \($th) GB limit" end)]
              elif $k == "thermal" then [(head("\($w.name): \(if id then "suhu" else "heat" end)"))] +
                (if $w.thermal.source == "pmset" then
                   [(if id then "macOS memperlambat CPU" else "macOS is slowing the CPU" end),
                    (if id then "Sumber: tanda perlambatan macOS" else "Source: macOS slowdown sign" end)]
                 else
                   [(if id then "\($w.thermal.level | lvl), macOS memperlambat CPU" else "\($w.thermal.level | lvl), macOS is slowing the CPU" end),
                    (if id then "Sumber: pembaca suhu" else "Source: temperature reader" end)] end)
              elif $k == "battery" then [(head("\($w.name): \(if id then "baterai" else "battery" end)")),
                 (if id then "Baterai \($w.battery.pct)%, tidak dicolok" else "Battery \($w.battery.pct)%, not plugged in" end),
                 (if id then "Colok charger sebelum baterai habis" else "Plug in the charger before the battery runs out" end)]
              elif $k == "autoUpdate" then [(head("\($w.name): \(if id then "update otomatis" else "automatic updates" end)")),
                 (if id then "Update otomatis macOS menyala" else "Automatic macOS updates are on" end),
                 (if id then "Bisa restart sendiri lalu berhenti di sandi FileVault" else "It can restart by itself and stop at the FileVault password" end),
                 (if id then "Matikan di Pengaturan Sistem di \($w.name)" else "Turn it off in System Settings on \($w.name)" end)]
              elif $k == "rebooted" then [(head("\($w.name): \(if id then "restart" else "restart" end)")),
                 (if id then "Restart \($w.bootAt | hm), sudah tersambung lagi" else "Restarted at \($w.bootAt | hm), connected again" end),
                 (if id then "Cek Riwayat untuk job yang terputus" else "Check History for cut-off jobs" end)]
              elif $k == "sleepDisabled" then [(head("\($w.name): \(if id then "tidur" else "sleep" end)")),
                 (if id then "Setelan macOS menahan tidur (SleepDisabled 1)" else "A macOS setting keeps this Mac awake (SleepDisabled 1)" end),
                 (if id then "Matikan di \($w.name): sudo pmset -a disablesleep 0" else "Turn it off on \($w.name): sudo pmset -a disablesleep 0" end)]
              else [(head("\($w.name): \($k)"))] end
              ) | join("\u001e"))
        else empty end"##;

const WATCH_PROBLEMS_JQ: &str = r##"T as $t | .workers[]? | .name as $n
    | (select(.switch == "off" and .reason != "manual")
       | if .reason == "locked" then "\($n):locked\u001f" + ([(if $lang == "id" then "Menunggu sandi" else "Waiting for its password" end) + " · " + $n,
           (if $lang == "id" then "Di layar sandi sejak \(.since // "?" | .[11:16])" else "At the password screen since \(.since // "?" | .[11:16])" end),
           (if $lang == "id" then "Ketik sandi di Mac itu. Job baru ke worker lain." else "Type the password on that Mac. New jobs go to other workers." end)] | join("\u001e"))
         else "\($n):off\u001f\($n) \($t.off) \(.since // "?")" + (if $sr[$n] == "on-battery" then "\u001e" + (if $lang == "id"
           then "Terakhir terlihat pakai baterai tanpa job, mungkin sedang tidur." else "Last seen on battery with no job, so it may be asleep." end) else "" end) end),
      (select(.ssd == false and .path != "vpn") | "\($n):ssd\u001f\($n): \($t.ssd)"),
      # U79: sleep released for the battery; same key as the health battery item, so one event = one message
      (select(.awake.reason? == "battery") | "\($n):health:battery\u001f" + ([(if $lang == "id" then "Kesehatan · \($n): baterai" else "Health · \($n): battery" end),
         (if $lang == "id" then "Baterai di bawah 20%, tidak dicolok: tidur dikembalikan" else "Battery below 20%, not plugged in: sleep is back on" end),
         (if $lang == "id" then "Colok charger supaya tetap bangun saat lid ditutup" else "Plug in the charger to stay awake with the lid closed" end)] | join("\u001e"))),
      (.ports // {} | to_entries[] | select(.value == false) | "\($n):port\(.key)\u001f\($n): \($t.port) \(.key)")"##;

const WATCH_QUOTA_JQ: &str = r##"
    def L: {en: {t: "Quota almost used up", on: "on", and: "and", h: "hour", d: "day", win: "window", reset: "Resets"},
            id: {t: "Kuota hampir habis", on: "di", and: "dan", h: "jam", d: "hari", win: "Jendela", reset: "Reset"}} | .[$lang] // .en;
    def src: {codex: "Codex", claude: "Claude", openrouter: "OpenRouter"}[.] // .;
    def names: if length < 3 then join(" \(L.and) ") else "\(.[0:-1] | join(", ")), \(L.and) \(.[-1])" end;
    def wl: (capture("^(?<n>[0-9]+)(?<u>[hd])( (?<x>.+))?$") // {n: ., u: "", x: null}) as $c
      | (if $c.u == "h" then L.h elif $c.u == "d" then L.d else "" end) as $u
      | (if $lang == "id" then "\(L.win) \($c.n) \($u)" else "\($c.n)-\($u) \(L.win)" end) + (if $c.x then " \($c.x)" else "" end);
    def pct: if $lang == "id" then "sisa \(.)%" else "\(.)% left" end;
    def at: (if strflocaltime("%Y-%m-%d") == ($now | strflocaltime("%Y-%m-%d")) then "" else strflocaltime("%m-%d ") end) + strflocaltime("%H:%M");
    def inm: ((. - $now) / 60 | ceil) as $mn | (if $mn < 60 then "\($mn) \(if $lang == "id" then "mnt" else "min" end)"
      else "\($mn / 60 | floor)\(if $lang == "id" then " j" else "h" end) \($mn % 60)m" end) | if $lang == "id" then "\(.) lagi" else "in \(.)" end;
    ($st | split("\n") | map(select(. != "") | split("\t") | {key: (.[0:3] | join("\t")), value: (.[3] // "")}) | from_entries) as $S
    | [.machines[]? | select(.state == "ok") | .name as $m | .sources[]? | select(.state == "ok") | .name as $s | .windows[]?
       | select(.usedPct | type == "number")
       | {m: $m, s: $s, w: .name, left: (100 - .usedPct | if . < 0 then 0 else floor end), r: .resetAt,
          re: (.resetAt | if type == "string" then (try ep catch null) else null end)} | .k = "\(.m)\t\(.s)\t\(.w)"] as $W
    | [$W[] | select(.left < $low) | . as $x | select($S[$x.k] as $o
        | if $o == null then true elif $o != "" and (($o | try ep catch 0) > $now) then false else $x.re != null and $x.re > $now end)] as $N
    | (($S | to_entries | map(select(.key as $k | .value as $o | (($o != "" and (($o | try ep catch 0) > $now))
          or (any($W[]; .k == $k and .left >= $low) | not)))) | from_entries)
        + ($N | map({key: .k, value: (.r // "")}) | from_entries) | to_entries[] | "S\u001f\(.key)\t\(.value)"),
      ($N | group_by([.s, .w, (.r // .k)])[] | . as $g
        | "N\u001f" + ([ "\(L.t) · \($g[0].s | src) \(L.on) \([$g[].m] | names)",
            "\($g[0].w | wl): " + (if ([$g[].left] | unique | length) == 1 then ($g[0].left | pct)
              else "\($g[0].left | pct) \(L.on) \($g[0].m), " + ([$g[1:][] | "\(.left)% \(L.on) \(.m)"] | join(", ")) end),
            (if $g[0].re then "\(L.reset) \($g[0].re | at), \($g[0].re | inm)" else empty end)] | join("\n") | out))"##;

const PARITY_JQ: &str = r##"(.[0].workers[0] // {}) as $t | (.[1].workers[0] // {}) as $f
      | if $t.missing == null then "off" else ([$t.missing[][]] | length) + ($t.older | length)
          + ([$t.newer[] | select(.kind | IN("npm", "uv", "agent"))] | length)
          + ([$f.files[]? | select(.state | IN("missing", "differs"))] | length) end"##;

const WATCH_SUMMARY_JQ: &str = r##"
    T as $t | [jobs[] | select(((.s.ts // .e.ts) // "")[0:10] == $day and .e.status != "rejected")] as $J
    | [$J[] | select(failed)] as $F | [$J[] | select(.e.durationMs != null)] as $D | [$J[] | select(.s.kind == "external")] as $X
    | ($par | split("\n") | map(select(. != "") | split(" ") | "\(.[0]) \(if .[1] == "off" then $t.offw elif .[1] == "0" then $t.same else "\(.[1]) \($t.differ)" end)")) as $P
    | ["\($t.sum) \($day)",
       "\($t.jobs): \([$J | group_by(.s.machine // .e.machine // "host")[] | "\(.[0].s.machine // .[0].e.machine // "host") \(length)"] | join(", ") | if . == "" then $t.none else . end)",
       "\($t.fail): \($F | length)\(if $F == [] then "" else " (\([$F[] | name] | join(", ")))" end)",
       (if $D == [] then empty else ($D | max_by(.e.durationMs)) as $l | "\($t.longest): \($l | name) (\($l.e.durationMs / 1000 | dur), \($l.s.machine // "host"))" end),
       "\($t.ext): \($X | length), \($t.extfail) \([$X[] | select(failed)] | length)",
       (if $P == [] then empty else "\($t.tools): \($P | join(", "))" end),
       (if $dn > 0 then "\($t.decide): \($dn)\(if $dage >= 0 then ", \($t.oldest) \($dage | dur)" else "" end)" else empty end)]
    | join("\n") | out"##;

const CLEAN_LOW_JQ: &str = r##"([{name: "host", f: .host.diskFreeBytes, busy: false}] + [.workers[]? | {name, f: .diskFreeBytes, busy}])[]
    | select(.f != null and .f < $th * 1073741824 and .busy != true) | .name"##;

const HEAVY_JQ: &str = r##"
    def iso: strflocaltime("%Y-%m-%dT%H:%M:%S%z") | sub("(?<h>[+-][0-9]{2})(?<m>[0-9]{2})$"; "\(.h):\(.m)");
    def close: {name, since: (.firstHigh | iso), until: (.lastHigh | iso), seconds: (.lastHigh - .firstHigh), cpuPct, uid, pid, pgid};
    (map({key: (.pgid | tostring), value: .}) | from_entries) as $old
    | [$ps | split("\n")[] | capture("^ *(?<u>[0-9]+) +(?<p>[0-9]+) +(?<pp>[0-9]+) +(?<g>[0-9]+) +(?<c>[0-9.]+) (?<n>.*)$")
       | {uid: (.u | tonumber), pid: (.p | tonumber), ppid: (.pp | tonumber), pgid: (.g | tonumber), cpu: (.c | tonumber),
          name: (.n | split("/") | last)} | select(.uid == $uid)] as $P
    | ($own | until(. as $s | [$P[] | select(.ppid | IN($s[])) | .pid] - $s | length == 0;
         . as $s | . + ([$P[] | select(.ppid | IN($s[])) | .pid] - $s))) as $mine
    | [$P[] | select(.pid | IN($mine[]) | not) | select(.name | IN($ex[]) | not)]
    | group_by(.pgid) | map((map(select(.pid == .pgid)) + .)[0] as $l
        | {key: ($l.pgid | tostring), value: {pgid: $l.pgid, pid: $l.pid, uid: $l.uid, name: $l.name, cpu: (map(.cpu) | add)}})
    | from_entries as $now_g
    | ([$old, $now_g] | map(keys) | add | unique) as $keys
    | [ $keys[] | . as $k | $old[$k] as $o | $now_g[$k] as $n
        | (($o != null) and (($now - ($o.prev // $now)) > 2 * ([$poll, ($o.step // 0)] | max))) as $gap
        | (($o != null) and ($n != null) and ($o.pid != $n.pid or $o.name != $n.name)) as $reused
        | (if $o != null and $o.heavy and ($gap or $reused) then [$o | close] else [] end) as $c1
        | (if $gap or $reused then null else $o end) as $o
        # T99 T-53: macOS ps shows one busy core as 95-99.7%, never 100, so the bar sits 10% under heavy.cpuPct
        | if $n != null and $n.cpu >= $pct * 0.9 then
            {closed: $c1, s: ($n + {firstHigh: ($o.firstHigh // $now), lastHigh: $now, low: 0, cpuPct: ($n.cpu | round),
               step: (if $o then $now - $o.prev else 0 end), prev: $now} | .heavy = (.lastHigh - .firstHigh >= $secs))}
          elif $o != null and $o.heavy then
            if $o.low + 1 >= 2 then {closed: ($c1 + [$o | close]), s: null}
            else {closed: $c1, s: ($o + {low: ($o.low + 1), prev: $now, step: ($now - $o.prev)} + (if $n then {cpu: $n.cpu} else {} end))} end
          else {closed: $c1, s: null} end ] as $r
    | {closed: [$r[].closed[]], state: [$r[].s | select(. != null)]}"##;

const BOARD_ALLOW_JQ: &str = r##"def keep($k): if type == "object" then with_entries(select(.key | IN($k[]))) else . end;
      def each($k): if type == "array" then map(keep($k)) else [] end;
      (.cards | length) as $all
      | keep(["ts", "lang", "staleDays", "waitMinutes", "host", "sources", "cards", "workers", "queue", "machinesAt", "machines"])
      | .host |= keep(["title", "kind"])
      | .sources |= each(["name", "ok", "error", "cards", "since"])
      | .cards = (.cards[:$n] | each(["id", "source", "harness", "agent", "machine", "title", "state", "since", "reason", "exit", "subs"]))
      | .workers |= each(["name", "title", "kind", "switch", "reason", "path", "busy", "running", "maxJobs", "waiting", "up"])
      | .queue |= each(["id", "kind", "label", "cmd", "workers", "since", "pos"])
      | .machines |= (each(["name", "title", "kind", "role", "up", "switch", "reason", "path", "latencyMs", "iface", "since",
          "load", "cpuPct", "memFreePct", "running", "maxJobs", "waiting", "jobs", "heavy"])
          | map(.jobs |= each(["id", "label", "cmd", "since", "kind", "auto"]) | .heavy |= each(["name", "cpuPct", "since", "pgid"])))
      | .readOnly = true | .truncated = ($n < $all)"##;

const WEB_BOARD_JQ: &str =
    r##".cards |= map(del(.ask, .actions, .chat)) | del(.quota, .sessions)"##;

const MACHINES_KEY_JQ: &str = r##"[.workers[]? | [.name, .switch, .reason, .running, .waiting]] + [[.jobs[]? | .id] | sort] + [[$h[].pgid]]"##;

const BOARD_MERGE_JQ: &str =
    r##".usage = $u | .quota = $q | if .machines[0] then .machines[0].heavy = $h else . end"##;

/// One watch process: web server pid/mode and the outbox queue counter (bash WEB_PID/WEB_MODE/QN).
#[derive(Default)]
pub struct WatchState {
    web_child: Option<Child>,
    web_mode: String,
    // bash: WEB_PORT=$(cfg web.port) once at startup; a later config edit does not move or stop the page.
    web_port: String,
    qn: usize,
}

fn lang(ctx: &Ctx) -> String {
    ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into())
}

fn wlog(msg: &str) {
    println!("{} {}", iso(now_s()), msg);
    let _ = std::io::stdout().flush();
}

fn self_exe() -> PathBuf {
    crate::update::self_path()
}

fn append_stdout_log(path: &Path) -> Stdio {
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(f) => Stdio::from(f),
        Err(_) => Stdio::null(),
    }
}

fn spawn_detached(mut c: Command) {
    if let Ok(mut ch) = c.spawn() {
        std::thread::spawn(move || {
            let _ = ch.wait();
        });
    }
}

fn jq_run(args: &[String], stdin: Option<&str>) -> (bool, String) {
    let mut c = Command::new("jq");
    c.args(args).stderr(Stdio::null()).stdout(Stdio::piped());
    if stdin.is_some() {
        c.stdin(Stdio::piped());
    } else {
        c.stdin(Stdio::null());
    }
    let mut ch = match c.spawn() {
        Ok(c) => c,
        Err(_) => return (false, String::new()),
    };
    if let Some(s) = stdin
        && let Some(mut si) = ch.stdin.take()
    {
        let _ = si.write_all(s.as_bytes());
    }
    match ch.wait_with_output() {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        ),
        Err(_) => (false, String::new()),
    }
}

fn self_out(args: &[String]) -> (bool, String) {
    let mut c = Command::new(self_exe());
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    match c.output() {
        Ok(o) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        ),
        Err(_) => (false, String::new()),
    }
}

fn self_silent(args: &[String]) -> i32 {
    Command::new(self_exe())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .and_then(|s| s.code())
        .unwrap_or(1)
}

fn spawn_bg_self_log(args: &[String], log: &Path) {
    let mut c = Command::new(self_exe());
    c.args(args).stdin(Stdio::null());
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(log)
        && let Ok(f2) = f.try_clone()
    {
        c.stdout(Stdio::from(f)).stderr(Stdio::from(f2));
    } else {
        c.stdout(Stdio::null()).stderr(Stdio::null());
    }
    spawn_detached(c);
}

fn queue(ctx: &Ctx, ws: &mut WatchState, kind: &str, text: &str) {
    let dir = ctx.st.join("watch/outbox");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join(format!(
        "{:010}-{:05}-{:03}.{}",
        now_s(),
        std::process::id(),
        ws.qn,
        kind
    ));
    ws.qn += 1;
    let tmp = PathBuf::from(format!("{}.tmp", f.display()));
    if fs::write(&tmp, text.replace('\x1e', "\n")).is_ok() {
        let _ = fs::rename(&tmp, &f);
    }
}

fn flush(ctx: &Ctx) {
    let Some(chat) = ctx.conf.get("telegram.chatId") else {
        return;
    };
    let Some(tok) = kc_get() else {
        return;
    };
    let t = now_s();
    let dir = ctx.st.join("watch/outbox");
    let mut files: Vec<PathBuf> = entries(&dir)
        .into_iter()
        .filter(|p| {
            p.is_file()
                && matches!(
                    p.extension().and_then(|e| e.to_str()),
                    Some("info") | Some("fail")
                )
        })
        .collect();
    files.sort();
    for f in files {
        let fail = f.extension().and_then(|e| e.to_str()) == Some("fail");
        let max = if fail { 86400 } else { 3600 };
        let age = t - mtime_ms(&f).unwrap_or(0) / 1000;
        if age > max {
            let _ = fs::remove_file(&f);
            wlog(&format!("dropped a message older than {max}s"));
            continue;
        }
        if !tg_send(&tok, &chat, &f.to_string_lossy()) {
            wlog("telegram send failed, will retry");
            break;
        }
        let _ = fs::remove_file(&f);
    }
}

// ---- watch_jobs (R24 R25 U1 U2) ----

fn watch_jobs(ctx: &Ctx, ws: &mut WatchState, first: bool) {
    let w = ctx.st.join("watch");
    let l = match ctx.conf.get("notify.longJobSeconds") {
        Some(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s,
        _ => "60".into(),
    };
    let jobs = ctx.st.join("jobs.jsonl");
    if !jobs.is_file() {
        let _ = OpenOptions::new().create(true).append(true).open(&jobs);
    }
    let seen = w.join("seen");
    let program = format!("{TXT}\n{WATCH_JOBS_JQ}");
    let args = vec![
        "-Rnr".into(),
        "--rawfile".into(),
        "seen".into(),
        seen.to_string_lossy().into_owned(),
        "--argjson".into(),
        "L".into(),
        l,
        "--arg".into(),
        "lang".into(),
        lang(ctx),
        program,
        jobs.to_string_lossy().into_owned(),
    ];
    let (ok, out) = jq_run(&args, None);
    if !ok {
        wlog("jobs.jsonl unreadable, nothing sent");
        return;
    }
    let mut seen_new = String::new();
    for line in out.split('\n') {
        if line.is_empty() {
            continue;
        }
        let (k, a) = line.split_once('\x1f').unwrap_or((line, ""));
        if k == "S" {
            seen_new.push_str(a);
            seen_new.push('\n');
        } else if k == "N" {
            let (kind, b) = a.split_once('\x1f').unwrap_or(("info", a));
            if !first {
                queue(ctx, ws, kind, b);
                let first_line = b.split('\x1e').next().unwrap_or("");
                wlog(&format!("queued: {first_line}"));
            }
        }
    }
    let tmp = w.join("seen.new");
    if fs::write(&tmp, seen_new).is_ok() {
        let _ = fs::rename(&tmp, &seen);
    }
}

// ---- problems + health keys (R25, U56, U64, U79, BSD 8.5) ----

fn locked_web(ctx: &Ctx) -> bool {
    let lf = ctx.st.join("watch/login-fails");
    let Ok(text) = fs::read_to_string(&lf) else {
        return false;
    };
    let cutoff = now_s() - 900;
    let n = text
        .lines()
        .filter(|l| {
            l.split_whitespace()
                .next()
                .and_then(|x| x.parse::<f64>().ok())
                .unwrap_or(0.0)
                > cutoff as f64
        })
        .count();
    n >= 5
}

fn health_keys(ctx: &Ctx) -> Vec<(String, String)> {
    let mut out = vec![];
    let th = ctx
        .conf
        .get("clean.thresholdGB")
        .unwrap_or_else(|| "20".into());
    let program = format!("{TXT}\n{HEALTH_KEYS_JQ}");
    let dir = ctx.st.join("health");
    for f in entries(&dir) {
        let Some(name) = f.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !f.is_file() || name.starts_with('.') || !name.ends_with(".json") {
            continue;
        }
        let args = vec![
            "-r".into(),
            "--arg".into(),
            "lang".into(),
            lang(ctx),
            "--argjson".into(),
            "th".into(),
            th.clone(),
            program.clone(),
            f.to_string_lossy().into_owned(),
        ];
        let (ok, text) = jq_run(&args, None);
        if !ok {
            continue;
        }
        for line in text.split('\n') {
            if line.is_empty() {
                continue;
            }
            let (k, b) = line.split_once('\x1f').unwrap_or((line, ""));
            out.push((k.to_string(), b.to_string()));
        }
    }
    out
}

fn watch_problems(ctx: &Ctx, ws: &mut WatchState, status: &str) {
    if status.is_empty() {
        return;
    }
    let w = ctx.st.join("watch");
    let hdir = ctx.st.join("health");
    let mut hcat = String::new();
    for f in entries(&hdir) {
        let Some(name) = f.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if f.is_file()
            && !name.starts_with('.')
            && name.ends_with(".json")
            && let Ok(s) = fs::read_to_string(&f)
        {
            hcat.push_str(&s);
        }
    }
    let sr = if hcat.is_empty() {
        "{}".to_string()
    } else {
        let (ok, o) = jq_run(
            &[
                "-sc".into(),
                "map(select(type == \"object\") | {(.name): .sleepReason}) | add // {}".into(),
            ],
            Some(&hcat),
        );
        let o = o.trim_end_matches('\n').to_string();
        if ok && !o.is_empty() { o } else { "{}".into() }
    };
    let program = format!("{TXT}\n{WATCH_PROBLEMS_JQ}");
    let args = vec![
        "-r".into(),
        "--arg".into(),
        "lang".into(),
        lang(ctx),
        "--argjson".into(),
        "sr".into(),
        sr,
        program,
    ];
    let (_, text) = jq_run(&args, Some(status));
    let mut recs: Vec<(String, String)> = vec![];
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let (k, b) = line.split_once('\x1f').unwrap_or((line, ""));
        recs.push((k.to_string(), b.to_string()));
    }
    recs.extend(health_keys(ctx));

    let old: HashSet<String> = fs::read_to_string(w.join("problems"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut new_text = String::new();
    for (k, b) in recs {
        if !seen.insert(k.clone()) {
            continue;
        }
        new_text.push_str(&k);
        new_text.push('\n');
        if !old.contains(&k) {
            queue(ctx, ws, "fail", &b);
            let first_line = b.split('\x1e').next().unwrap_or("");
            wlog(&format!("queued: {first_line}"));
        }
    }
    // BSD 8.5: the lock drops out of problems with the lock itself, so a new lock is told again.
    if locked_web(ctx) {
        new_text.push_str("web:login\n");
        if !old.contains("web:login") {
            let msg = if lang(ctx) == "id" {
                "Login web terkunci: 5 percobaan gagal dalam 15 menit"
            } else {
                "Web login locked: 5 failed attempts in 15 minutes"
            };
            queue(ctx, ws, "fail", msg);
            wlog("queued: web login locked");
        }
    }
    let tmp = w.join("problems.new");
    if fs::write(&tmp, new_text).is_ok() {
        let _ = fs::rename(&tmp, w.join("problems"));
    }
}

// ---- watch_quota (R88 U74) ----

fn watch_quota(ctx: &Ctx, ws: &mut WatchState) {
    let w = ctx.st.join("watch");
    let low = ctx.conf.get("quota.lowPct").unwrap_or_else(|| "10".into());
    let low_num: f64 = low.parse().unwrap_or(0.0);
    if low_num <= 0.0 || !ctx.st.join("quota.json").is_file() {
        return;
    }
    let lowf = w.join("quota-low");
    let _ = OpenOptions::new().create(true).append(true).open(&lowf);
    let program = format!("{TXT}{QJQ}\n{WATCH_QUOTA_JQ}");
    let args = vec![
        "-r".into(),
        "--rawfile".into(),
        "st".into(),
        lowf.to_string_lossy().into_owned(),
        "--argjson".into(),
        "low".into(),
        low,
        "--argjson".into(),
        "now".into(),
        qnow().to_string(),
        "--arg".into(),
        "lang".into(),
        lang(ctx),
        program,
        ctx.st.join("quota.json").to_string_lossy().into_owned(),
    ];
    let (ok, out) = jq_run(&args, None);
    if !ok {
        wlog("quota.json unreadable, no quota message");
        return;
    }
    let mut new_text = String::new();
    for line in out.split('\n') {
        if line.is_empty() {
            continue;
        }
        let (k, b) = line.split_once('\x1f').unwrap_or((line, ""));
        if k == "S" {
            new_text.push_str(b);
            new_text.push('\n');
        } else if k == "N" {
            queue(ctx, ws, "fail", b);
            let first_line = b.split('\x1e').next().unwrap_or("");
            wlog(&format!("queued: {first_line}"));
        }
    }
    let tmp = w.join("quota-low.new");
    if fs::write(&tmp, new_text).is_ok() {
        let _ = fs::rename(&tmp, &lowf);
    }
}

// ---- watch_parity (R31 U6 U7) ----

fn watch_parity(ctx: &Ctx) {
    let w = ctx.st.join("watch");
    let now = now_s();
    let prev: i64 = fs::read_to_string(w.join("parity-at"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if now - prev < 3600 {
        return;
    }
    let _ = fs::write(w.join("parity-at"), format!("{now}\n"));
    let mut new_text = String::new();
    let pid = std::process::id().to_string();
    for i in 0..ctx.conf.workers.len() {
        let n = ctx.name(i).to_string();
        let (tok, t) = self_out(&["tools".into(), "--json".into(), n.clone()]);
        let t = if tok {
            t.trim_end_matches('\n').to_string()
        } else {
            "{}".into()
        };
        let (fok, f) = self_out(&["files".into(), "--json".into(), n.clone()]);
        let f = if fok {
            f.trim_end_matches('\n').to_string()
        } else {
            "{}".into()
        };
        let input = format!("{t}\n{f}\n");
        let (cok, cout) = jq_run(&["-rs".into(), PARITY_JQ.into()], Some(&input));
        let c = if cok {
            let x = cout.trim_end_matches('\n');
            if x.is_empty() {
                "off".to_string()
            } else {
                x.to_string()
            }
        } else {
            "off".into()
        };
        new_text.push_str(&format!("{n} {c}\n"));
        if ctx.conf.get("parity.auto").as_deref() != Some("true") || c == "off" {
            continue;
        }
        if c.parse::<i64>().unwrap_or(0) <= 0 {
            continue;
        }
        let claim_args = vec![
            "claim".to_string(),
            n.clone(),
            "--label".into(),
            "sidekick: parity".into(),
            "--quiet".into(),
            "--exclusive".into(),
            "--pid".into(),
            pid.clone(),
        ];
        let (clok, id) = self_out(&claim_args);
        if !clok {
            wlog(&format!("parity: {n} busy or off, skipped"));
            continue;
        }
        let id = id.trim().to_string();
        let mut rc = self_silent(&["tools".into(), "sync".into(), n.clone()]);
        if self_silent(&["files".into(), "sync".into(), n.clone()]) != 0 {
            rc = 1;
        }
        let _ = Command::new(self_exe())
            .args(["release", &id, "--exit", &rc.to_string()])
            .stdin(Stdio::null())
            .status();
        wlog(&format!("parity: {n} synced ({c} differed, exit {rc})"));
    }
    if fs::write(w.join("parity.new"), new_text).is_ok() {
        let _ = fs::rename(w.join("parity.new"), w.join("parity"));
    }
}

// ---- watch_summary (R26 U13) ----

fn valid_hhmm(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && (b[0] == b'0' || b[0] == b'1' || b[0] == b'2')
        && b[1].is_ascii_digit()
        && b[2] == b':'
        && (b'0'..=b'5').contains(&b[3])
        && b[4].is_ascii_digit()
        && !(b[0] == b'2' && b[1] > b'3')
}

fn watch_summary(ctx: &Ctx, ws: &mut WatchState) {
    let w = ctx.st.join("watch");
    let at = ctx
        .conf
        .get("telegram.summaryTime")
        .filter(|s| valid_hhmm(s))
        .unwrap_or_else(|| "21:00".into());
    let clock = std::env::var("SIDEKICK_CLOCK")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            Command::new("date")
                .args(["+%Y-%m-%d %H:%M"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
                .unwrap_or_default()
        });
    let (day, time) = match clock.rsplit_once(' ') {
        Some((d, t)) => (d.to_string(), t.to_string()),
        None => (clock.clone(), clock.clone()),
    };
    let stored = fs::read_to_string(w.join("summary-day")).unwrap_or_default();
    let stored = stored.trim_end_matches('\n');
    if time.as_str() < at.as_str() || stored == day {
        return;
    }
    let mut dn = 0i64;
    let mut dage = -1i64;
    let board = ctx.st.join("board.json");
    let mut o = String::new();
    if board.is_file() {
        let (ok, out) = jq_run(
            &[
                "[.cards[]? | select(.state == \"decide\")] | length".into(),
                board.to_string_lossy().into_owned(),
            ],
            None,
        );
        if ok {
            dn = out.trim().parse().unwrap_or(0);
        }
        let (_, oo) = jq_run(
            &[
                "-r".into(),
                "[.cards[]? | select(.state == \"decide\") | .since // empty] | min // empty"
                    .into(),
                board.to_string_lossy().into_owned(),
            ],
            None,
        );
        o = oo.trim_end_matches('\n').to_string();
    }
    if !o.is_empty() {
        let modded = match o.rfind(':') {
            Some(i) => format!("{}{}", &o[..i], &o[i + 1..]),
            None => o.clone(),
        };
        if let Ok(out) = Command::new("date")
            .args(["-j", "-f", "%Y-%m-%dT%H:%M:%S%z", &modded, "+%s"])
            .stderr(Stdio::null())
            .output()
            && out.status.success()
            && let Ok(epoch) = String::from_utf8_lossy(&out.stdout).trim().parse::<i64>()
        {
            dage = now_s() - epoch;
        }
    }
    let _ = fs::write(w.join("summary-day"), format!("{day}\n"));
    let program = format!("{TXT}\n{WATCH_SUMMARY_JQ}");
    let args = vec![
        "-Rnr".into(),
        "--arg".into(),
        "day".into(),
        day.clone(),
        "--arg".into(),
        "lang".into(),
        lang(ctx),
        "--rawfile".into(),
        "par".into(),
        w.join("parity").to_string_lossy().into_owned(),
        "--argjson".into(),
        "dn".into(),
        dn.to_string(),
        "--argjson".into(),
        "dage".into(),
        dage.to_string(),
        program,
        ctx.st.join("jobs.jsonl").to_string_lossy().into_owned(),
    ];
    let (ok, out) = jq_run(&args, None);
    if ok {
        let msg = out.trim_end_matches('\n');
        queue(ctx, ws, "info", msg);
        wlog(&format!("queued: daily summary {day}"));
    }
}

// ---- watch_clean (R42 K12) ----

fn watch_clean(ctx: &Ctx, status: &str) {
    if ctx.conf.get("clean.auto").as_deref() != Some("true") {
        return;
    }
    let th = ctx
        .conf
        .get("clean.thresholdGB")
        .unwrap_or_else(|| "20".into());
    let mh: i64 = ctx
        .conf
        .get("clean.minHours")
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let now = now_s();
    let args = vec![
        "-r".into(),
        "--argjson".into(),
        "th".into(),
        th.clone(),
        CLEAN_LOW_JQ.into(),
    ];
    let (_, out) = jq_run(&args, Some(status));
    for m in out.split('\n') {
        if m.is_empty() {
            continue;
        }
        let f = ctx.st.join("clean").join(format!("at-{m}"));
        let prev: i64 = fs::read_to_string(&f)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if now - prev < mh * 3600 {
            continue;
        }
        let _ = fs::write(&f, format!("{now}\n"));
        wlog(&format!("clean: {m} below {th} GB, starting cleanup"));
        spawn_bg_self_log(
            &["clean".into(), "run".into(), "--auto".into(), m.to_string()],
            &ctx.st.join("watch/clean.log"),
        );
    }
}

// ---- watch_heavy (U122-U124, T99 T-53) ----

fn heavy_ps_file(ctx: &Ctx) -> PathBuf {
    ctx.st
        .join("watch")
        .join(format!("heavy.ps.{}", std::process::id()))
}

fn watch_heavy(ctx: &Ctx) -> Option<String> {
    let m = ctx.conf.get("heavy.minutes").unwrap_or_else(|| "5".into());
    let d = ctx.st.join("heavy");
    if m == "0" {
        let _ = fs::remove_dir_all(&d);
        return Some("[]".into());
    }
    let _ = fs::create_dir_all(&d);
    let now = std::env::var("SIDEKICK_HEAVY_NOW")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| now_s().to_string());
    let mut pids: Vec<String> = vec![];
    for f in entries(&ctx.st.join("running")) {
        if !f.is_file() {
            continue;
        }
        let Some(v) = json_file(&f) else {
            continue;
        };
        let selected = v.get("machine").and_then(Value::as_str) == Some("host")
            || v.get("kind").and_then(Value::as_str) == Some("run");
        if selected && let Some(pid) = v.get("pid") {
            let s = match pid {
                Value::Null | Value::Bool(false) => String::new(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if !s.is_empty() {
                pids.push(s);
            }
        }
    }
    let ps = crate::bash("ps -Ao uid=,pid=,ppid=,pgid=,%cpu=,comm=")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let psf = heavy_ps_file(ctx);
    if fs::write(&psf, format!("{ps}\n")).is_err() {
        return None;
    }
    let mut input = String::new();
    for f in entries(&d) {
        let Some(name) = f.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || !f.is_file() {
            continue;
        }
        if let Ok(s) = fs::read_to_string(&f) {
            input.push_str(&s);
        }
    }
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let pct = ctx.conf.get("heavy.cpuPct").unwrap_or_else(|| "100".into());
    let secs = m.parse::<i64>().unwrap_or(5) * 60;
    let poll = ctx.conf.get("pollSeconds").unwrap_or_else(|| "30".into());
    let ex: Vec<Value> = ctx
        .conf
        .list("heavy.exclude")
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(Value::String)
        .collect();
    let ex_json = Value::Array(ex).to_string();
    let mut own: Vec<i64> = vec![];
    for p in &pids {
        for tok in p.split_whitespace() {
            if let Ok(n) = tok.parse::<i64>() {
                own.push(n);
            }
        }
    }
    let me = std::process::id() as i64;
    if !own.contains(&me) {
        own.push(me);
    }
    let own_json = Value::Array(own.into_iter().map(Value::from).collect()).to_string();
    let args = vec![
        "-s".into(),
        "--rawfile".into(),
        "ps".into(),
        psf.to_string_lossy().into_owned(),
        "--argjson".into(),
        "now".into(),
        now,
        "--argjson".into(),
        "uid".into(),
        uid,
        "--argjson".into(),
        "pct".into(),
        pct,
        "--argjson".into(),
        "secs".into(),
        secs.to_string(),
        "--argjson".into(),
        "poll".into(),
        poll,
        "--argjson".into(),
        "ex".into(),
        ex_json,
        "--argjson".into(),
        "own".into(),
        own_json,
        "-c".into(),
        HEAVY_JQ.into(),
    ];
    let (ok, out) = jq_run(&args, Some(&input));
    let _ = fs::remove_file(&psf);
    let outp = d.join(".out");
    if !ok {
        let _ = fs::remove_file(&outp);
        return None;
    }
    if fs::write(&outp, &out).is_err() {
        let _ = fs::remove_file(&outp);
        return None;
    }
    let (_, closed) = jq_run(
        &[
            "-c".into(),
            ".closed[]".into(),
            outp.to_string_lossy().into_owned(),
        ],
        None,
    );
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(ctx.st.join("heavy.jsonl"))
    {
        let _ = f.write_all(closed.as_bytes());
    }
    let keep = PathBuf::from(".out");
    for f in entries(&d) {
        if f.file_name()
            .map(|n| n == keep.as_os_str())
            .unwrap_or(false)
        {
            continue;
        }
        if f.is_dir() {
            let _ = fs::remove_dir_all(&f);
        } else {
            let _ = fs::remove_file(&f);
        }
    }
    let (sok, states) = jq_run(
        &[
            "-c".into(),
            ".state[]".into(),
            outp.to_string_lossy().into_owned(),
        ],
        None,
    );
    if sok {
        for line in states.split('\n') {
            if line.is_empty() {
                continue;
            }
            let pgid = serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|v| v.get("pgid").cloned())
                .map(|p| match p {
                    Value::Null => "null".into(),
                    Value::String(s) => s,
                    other => other.to_string(),
                })
                .unwrap_or_default();
            if !pgid.is_empty() {
                let _ = fs::write(d.join(&pgid), format!("{line}\n"));
            }
        }
    }
    let (fok, final_out) = jq_run(
        &[
            "-c".into(),
            r##"[.state[] | select(.heavy) | {name, cpuPct, since: (.firstHigh | strflocaltime("%Y-%m-%dT%H:%M:%S%z") | sub("(?<h>[+-][0-9]{2})(?<m>[0-9]{2})$"; "\(.h):\(.m)")), pgid}]"##.into(),
            outp.to_string_lossy().into_owned(),
        ],
        None,
    );
    let _ = fs::remove_file(&outp);
    if fok {
        Some(final_out.trim_end_matches('\n').to_string())
    } else {
        Some(String::new())
    }
}

// ---- board_worker (U113, BSD 12.3) ----

fn bash_q_len(s: &str) -> usize {
    let mut c = Command::new("/bin/bash");
    c.arg("-c")
        .arg("LC_ALL=C printf %q \"$(cat)\"")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut ch) = c.spawn() else {
        return s.len();
    };
    if let Some(mut si) = ch.stdin.take() {
        let _ = si.write_all(s.as_bytes());
    }
    match ch.wait_with_output() {
        Ok(o) => o.stdout.len(),
        Err(_) => s.len(),
    }
}

fn board_worker(ctx: &Ctx) {
    let f = ctx.st.join("board-worker.json");
    if ctx.conf.get("board.toWorkers").as_deref() == Some("false") {
        let _ = fs::remove_file(&f);
        let _ = fs::remove_dir_all(ctx.st.join("board-sent"));
        return;
    }
    let bj = ctx.st.join("board.json");
    if !bj.is_file() {
        return;
    }
    let mut max: i64 = match std::env::var("SIDEKICK_BOARD_MAXBYTES") {
        Ok(v) if !v.is_empty() => v.parse().unwrap_or(0),
        _ => {
            Command::new("getconf")
                .arg("ARG_MAX")
                .output()
                .ok()
                .and_then(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .parse::<i64>()
                        .ok()
                })
                .unwrap_or(4 * 262144)
                / 4
        }
    };
    if max > 262144 {
        max = 262144;
    }
    let bjs = bj.to_string_lossy().into_owned();
    let (nok, nout) = jq_run(&["[.cards | length, 512] | min".into(), bjs.clone()], None);
    if !nok {
        return;
    }
    let mut n: i64 = nout.trim().parse().unwrap_or(0);
    let q = loop {
        let args = vec![
            "-c".into(),
            "--argjson".into(),
            "n".into(),
            n.to_string(),
            BOARD_ALLOW_JQ.into(),
            bjs.clone(),
        ];
        let (qok, qout) = jq_run(&args, None);
        if !qok {
            return;
        }
        let q = qout.trim_end_matches('\n').to_string();
        if (bash_q_len(&q) as i64) <= max {
            break q;
        }
        if n == 0 {
            wlog(&format!(
                "board for workers: machines and queue alone exceed {max} bytes, not sent"
            ));
            let _ = fs::remove_file(&f);
            return;
        }
        n = n * 9 / 10;
    };
    let tmp = PathBuf::from(format!("{}.tmp", f.display()));
    let body = format!("{q}\n");
    let _ = fs::remove_file(&tmp);
    let wrote = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut h| h.write_all(body.as_bytes()));
    if wrote.is_ok() {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        let same = fs::read(&f).ok().is_some_and(|old| old == body.as_bytes());
        if same {
            let _ = fs::remove_file(&tmp);
        } else {
            let _ = fs::rename(&tmp, &f);
        }
    }
}

// ---- worker watch (U113-U115) ----

fn watch_worker(ctx: &Ctx, ws: &mut WatchState) {
    let home = std::env::var("HOME").unwrap_or_default();
    let c = Path::new(&home).join(".sidekick/board.json");
    let ro = fs::read(&c)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| v.is_object() && v.get("readOnly") == Some(&Value::Bool(true)));
    let target = ctx.st.join("board.json");
    if ro {
        let same = fs::read(&c)
            .ok()
            .is_some_and(|a| fs::read(&target).ok().is_some_and(|b| a == b));
        if !same {
            let tmp = ctx.st.join("board.json.tmp");
            if fs::copy(&c, &tmp).is_ok() {
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                let _ = fs::rename(&tmp, &target);
            }
        }
    } else {
        let _ = fs::remove_file(&target);
        let _ = fs::remove_file(ctx.st.join("web/board.json"));
    }
    web_serve(ctx, ws);
}

// ---- watch_install / watch_uninstall ----

fn plutil(args: &[&str]) -> bool {
    Command::new("plutil")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn uid() -> String {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn watch_install(_ctx: &Ctx) {
    let home = std::env::var("HOME").unwrap_or_default();
    let pl = Path::new(&home)
        .join("Library/LaunchAgents")
        .join(format!("{WATCH_ID}.plist"));
    let lg = Path::new(&home).join("Library/Logs/Sidekick");
    let parent = pl.parent().map(Path::to_path_buf).unwrap_or_default();
    if fs::create_dir_all(&parent).is_err() || fs::create_dir_all(&lg).is_err() {
        die(1, &format!("cannot create {}", lg.display()));
    }
    let tmp = PathBuf::from(format!("{}.tmp", pl.display()));
    let tmp_s = tmp.to_string_lossy().into_owned();
    let pl_s = pl.to_string_lossy().into_owned();
    let lg_s = lg.to_string_lossy().into_owned();
    let sk_home = crate::node::conf_paths().0.to_string_lossy().into_owned();
    let self_s = self_exe().to_string_lossy().into_owned();
    let prog_args = format!("[{},{}]", js(&self_s), js("watch"));
    let env_vars = format!(
        "{{\"SIDEKICK_HOME\":{},\"PATH\":\"/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin\"}}",
        js(&sk_home)
    );
    let out_log = format!("{lg_s}/watch.log");
    let ok = plutil(&["-create", "xml1", &tmp_s])
        && plutil(&["-insert", "Label", "-string", WATCH_ID, &tmp_s])
        && plutil(&["-insert", "ProgramArguments", "-json", &prog_args, &tmp_s])
        && plutil(&[
            "-insert",
            "EnvironmentVariables",
            "-json",
            &env_vars,
            &tmp_s,
        ])
        && plutil(&["-insert", "RunAtLoad", "-bool", "true", &tmp_s])
        && plutil(&["-insert", "KeepAlive", "-bool", "true", &tmp_s])
        && plutil(&["-insert", "StandardOutPath", "-string", &out_log, &tmp_s])
        && plutil(&["-insert", "StandardErrorPath", "-string", &out_log, &tmp_s])
        && fs::rename(&tmp, &pl).is_ok();
    if !ok {
        let _ = fs::remove_file(&tmp);
        die(1, &format!("cannot write {}", pl.display()));
    }
    let gui = format!("gui/{}/{WATCH_ID}", uid());
    let _ = Command::new("launchctl")
        .args(["bootout", &gui])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let ok = Command::new("launchctl")
        .args(["bootstrap", &format!("gui/{}", uid()), &pl_s])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        die(
            1,
            &format!("launchctl bootstrap failed; see {lg_s}/watch.log"),
        );
    }
    println!("watch installed: {pl_s}");
}

fn watch_uninstall() {
    let home = std::env::var("HOME").unwrap_or_default();
    let pl = Path::new(&home)
        .join("Library/LaunchAgents")
        .join(format!("{WATCH_ID}.plist"));
    let gui = format!("gui/{}/{WATCH_ID}", uid());
    let _ = Command::new("launchctl")
        .args(["bootout", &gui])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = fs::remove_file(&pl);
    println!("watch removed");
}

// ---- web_serve (R35 U8, D-42c, BSD 8.2/8.5) ----

fn executable(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

fn web_alive(ws: &mut WatchState) -> bool {
    if let Some(ch) = ws.web_child.as_mut() {
        match ch.try_wait() {
            Ok(None) => return true,
            _ => ws.web_child = None,
        }
    }
    false
}

fn stop_web(ws: &mut WatchState) {
    if let Some(mut ch) = ws.web_child.take() {
        let pid = ch.id() as libc::pid_t;
        // SAFETY: SIGTERM to our own web server child; no memory is touched.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        let _ = ch.wait();
    }
}

fn spawn_web(mut c: Command, log: &Path) -> Option<Child> {
    c.stdin(Stdio::null());
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(log)
        && let Ok(f2) = f.try_clone()
    {
        c.stdout(Stdio::from(f)).stderr(Stdio::from(f2));
    } else {
        c.stdout(Stdio::null()).stderr(Stdio::null());
    }
    c.spawn().ok()
}

fn web_serve(ctx: &Ctx, ws: &mut WatchState) {
    if ws.web_port.is_empty() {
        return;
    }
    let port = ws.web_port.clone();
    let lg = ctx.conf.get("web.login").unwrap_or_else(|| "false".into());
    // Switching web.login restarts the server in the other mode on the next cycle.
    if ws.web_child.is_some() && ws.web_mode != lg {
        stop_web(ws);
    }
    let webdir = ctx.st.join("web");
    let _ = fs::create_dir_all(&webdir);
    let self_dir = self_exe()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let web_src = self_dir.join("web/index.html");
    let src = if ctx.conf.role == "worker" {
        let dst = ctx.st.join("watch/index-worker.html");
        if let Ok(text) = fs::read_to_string(&web_src) {
            let marker = "<html lang=\"en\">";
            let worker = "<html lang=\"en\" data-role=\"worker\">";
            let text = text.replacen(marker, worker, 1);
            let tmp = PathBuf::from(format!("{}.tmp", dst.display()));
            if fs::write(&tmp, text.as_bytes()).is_ok() {
                let same = fs::read_to_string(&dst).ok() == Some(text);
                if same {
                    let _ = fs::remove_file(&tmp);
                } else {
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
        dst
    } else {
        web_src.clone()
    };
    let log = ctx.st.join("watch/web.log");
    if lg == "true" {
        // BSD 8.2: with login the board is only served to a session; no public copy is left behind.
        let _ = fs::remove_file(webdir.join("board.json"));
        let _ = fs::remove_file(webdir.join("index.html"));
        if web_alive(ws) {
            return;
        }
        // TRD 14.5: no Ruby = no page at all, never a silent fall back to the page without login.
        if !executable(Path::new("/usr/bin/ruby")) {
            wlog("web.login is on but /usr/bin/ruby is missing; web page not served");
            return;
        }
        let server = web_src
            .parent()
            .map(|p| p.join("server.rb"))
            .unwrap_or_else(|| PathBuf::from("server.rb"));
        let idle = ctx
            .conf
            .get("web.sessionMinutes")
            .unwrap_or_else(|| "30".into());
        let mut c = Command::new("/usr/bin/ruby");
        c.arg(&server)
            .arg(&port)
            .arg(&ctx.st)
            .arg(self_exe())
            .arg(&src)
            .env("SIDEKICK_WEB_IDLE", idle);
        if let Some(ch) = spawn_web(c, &log) {
            let pid = ch.id();
            ws.web_child = Some(ch);
            ws.web_mode = lg;
            wlog(&format!(
                "web page with login on 127.0.0.1:{port} (pid {pid})"
            ));
        }
        return;
    }
    if let Ok(a) = fs::read(&src)
        && fs::read(webdir.join("index.html")).ok().as_deref() != Some(a.as_slice())
    {
        let _ = fs::copy(&src, webdir.join("index.html"));
    }
    // a copy, not a link: the server must never follow a path out of state/web/. AC41: no actions in the public copy.
    if ctx.st.join("board.json").is_file() {
        let (ok, out) = jq_run(
            &[
                "-c".into(),
                WEB_BOARD_JQ.into(),
                ctx.st.join("board.json").to_string_lossy().into_owned(),
            ],
            None,
        );
        if ok {
            let tmp = webdir.join("board.json.tmp");
            if fs::write(&tmp, out.as_bytes()).is_ok() {
                let same = fs::read(webdir.join("board.json"))
                    .ok()
                    .is_some_and(|b| b == out.as_bytes());
                if same {
                    let _ = fs::remove_file(&tmp);
                } else {
                    let _ = fs::rename(&tmp, webdir.join("board.json"));
                }
            }
        }
    }
    if web_alive(ws) {
        return;
    }
    ws.web_mode = lg;
    if executable(Path::new("/usr/bin/ruby")) {
        let mut c = Command::new("/usr/bin/ruby");
        c.args([
            "-run",
            "-e",
            "httpd",
            "--",
            "--bind-address=127.0.0.1",
            &format!("--port={port}"),
            "--do-not-reverse-lookup",
        ])
        .arg(&webdir);
        if let Some(ch) = spawn_web(c, &log) {
            let pid = ch.id();
            ws.web_child = Some(ch);
            wlog(&format!("web page on 127.0.0.1:{port} (pid {pid})"));
        }
    } else {
        let mut c = Command::new("python3");
        c.args(["-m", "http.server", "--bind", "127.0.0.1", "--directory"])
            .arg(&webdir)
            .arg(&port);
        if let Some(ch) = spawn_web(c, &log) {
            let pid = ch.id();
            ws.web_child = Some(ch);
            wlog(&format!("web page on 127.0.0.1:{port} (pid {pid})"));
        }
    }
}

// ---- watch_once ----

fn usage_json_ctx(ctx: &Ctx) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let db = Path::new(&home).join(".9router/db/data.sqlite");
    if !db.is_file() {
        return "null".into();
    }
    let errp = ctx.st.join("watch/usage.err");
    let errf = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&errp);
    let mut c = Command::new(self_exe());
    c.args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    match errf {
        Ok(f) => {
            c.stderr(Stdio::from(f));
        }
        Err(_) => {
            c.stderr(Stdio::null());
        }
    }
    match c.output() {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            let s = s.trim_end_matches('\n');
            if s.is_empty() {
                "null".into()
            } else {
                s.to_string()
            }
        }
        _ => {
            let err = fs::read_to_string(&errp).unwrap_or_default();
            let last = err.lines().last().unwrap_or("");
            format!("{{\"since\":null,\"rows\":null,\"error\":{}}}", js(last))
        }
    }
}

fn touch(path: &Path) {
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

fn mtime_of(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).ok()?.modified().ok()
}

fn watch_once(ctx: &Ctx, ws: &mut WatchState) {
    if ctx.conf.role == "worker" {
        watch_worker(ctx, ws);
        return;
    }
    let w = ctx.st.join("watch");
    touch(&w.join("parity"));
    let first = !w.join("seen").is_file();
    if first {
        let _ = fs::write(w.join("seen"), "");
    }
    let (_, st_raw) = self_out(&["status".into(), "--json".into()]);
    let st = st_raw.trim_end_matches('\n').to_string();

    if ctx.conf.get("quota.auto").as_deref() != Some("false") {
        let prev: i64 = fs::read_to_string(w.join("quota-at"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        let mins: i64 = ctx
            .conf
            .get("quota.minutes")
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        if now_s() - prev >= mins * 60 {
            let _ = fs::write(w.join("quota-at"), format!("{}\n", now_s()));
            let mut c = Command::new(self_exe());
            c.args(["quota"]).stdin(Stdio::null()).stdout(Stdio::null());
            c.stderr(append_stdout_log(&w.join("quota.err")));
            spawn_detached(c);
        }
    }
    {
        let prev: i64 = fs::read_to_string(ctx.st.join("health/at"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if now_s() - prev >= 300 {
            let mut c = Command::new(self_exe());
            c.args(["health"])
                .stdin(Stdio::null())
                .stdout(Stdio::null());
            c.stderr(append_stdout_log(&w.join("health.err")));
            spawn_detached(c);
        }
    }
    {
        let mut c = Command::new(self_exe());
        c.args(["update", "--check", "--auto"])
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        c.stderr(append_stdout_log(&w.join("update.err")));
        spawn_detached(c);
    }

    let hv = watch_heavy(ctx).unwrap_or_else(|| "[]".into());
    let (_, kout) = jq_run(
        &[
            "-c".into(),
            "--argjson".into(),
            "h".into(),
            hv.clone(),
            MACHINES_KEY_JQ.into(),
        ],
        Some(&st),
    );
    let k = kout.trim_end_matches('\n').to_string();
    let old_key = fs::read_to_string(w.join("machines-key")).unwrap_or_default();
    let old_key = old_key.trim_end_matches('\n');
    let board_p = ctx.st.join("board.json");
    let bm = mtime_ms(&board_p).unwrap_or(0) / 1000;
    if k != old_key || now_s() - bm >= 20 {
        let _ = fs::write(w.join("machines-key"), format!("{k}\n"));
        let u = usage_json_ctx(ctx);
        let q = if ctx.conf.get("quota.auto").as_deref() == Some("false") {
            "null".into()
        } else {
            let (qok, qout) = jq_run(
                &[
                    "-c".into(),
                    "objects".into(),
                    ctx.st.join("quota.json").to_string_lossy().into_owned(),
                ],
                None,
            );
            let qout = qout.trim_end_matches('\n');
            if qok && !qout.is_empty() {
                qout.to_string()
            } else {
                "null".into()
            }
        };
        let now = qnow();
        let board_text = board_doc(ctx, &st, now).to_string();
        let (mok, mout) = jq_run(
            &[
                "-c".into(),
                "--argjson".into(),
                "u".into(),
                u,
                "--argjson".into(),
                "q".into(),
                q,
                "--argjson".into(),
                "h".into(),
                hv,
                BOARD_MERGE_JQ.into(),
            ],
            Some(&board_text),
        );
        let tmp = ctx.st.join("board.json.tmp");
        if mok && fs::write(&tmp, mout.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &board_p);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }

    // A47 U87: after each health reading one detached sync round (K29 Q50: whenever a worker is older; off = syncWorkers false)
    if ctx.conf.get("update.syncWorkers").as_deref() != Some("false") {
        let hat = ctx.st.join("health/at");
        let syncp = ctx.st.join("update/sync.json");
        let newer = match (mtime_of(&hat), mtime_of(&syncp)) {
            (Some(a), Some(b)) => a > b,
            (Some(_), None) => true,
            _ => false,
        };
        if newer {
            let _ = fs::create_dir_all(ctx.st.join("update"));
            touch(&syncp);
            let mut c = Command::new(self_exe());
            c.args(["update", "sync"])
                .stdin(Stdio::null())
                .stdout(Stdio::null());
            c.stderr(append_stdout_log(&w.join("update.err")));
            spawn_detached(c);
        }
    }
    web_serve(ctx, ws);
    board_worker(ctx);
    watch_jobs(ctx, ws, first);
    watch_problems(ctx, ws, &st);
    watch_quota(ctx, ws);
    watch_parity(ctx);
    watch_clean(ctx, &st);
    watch_summary(ctx, ws);
    flush(ctx);
}

// ---- cmd_watch ----

pub fn watch(ctx: &Ctx, args: &[String]) -> i32 {
    let mut ws = WatchState {
        web_port: ctx.conf.get("web.port").unwrap_or_default(),
        ..WatchState::default()
    };
    let once = match args.first().map(String::as_str) {
        Some("install") => {
            watch_install(ctx);
            return 0;
        }
        Some("uninstall") => {
            watch_uninstall();
            return 0;
        }
        Some("--once") => true,
        None => false,
        _ => usage(),
    };
    if !bash_ok("command -v jq >/dev/null") {
        die(1, "watch needs /usr/bin/jq (macOS 15 or later)");
    }
    // One instance: same pid-symlink lock as workers, outside $ST/lock so it never looks like a worker.
    let pidf = ctx.st.join("watch/pid");
    let me = std::process::id();
    if std::os::unix::fs::symlink(me.to_string(), &pidf).is_err() {
        let holder = fs::read_link(&pidf)
            .ok()
            .and_then(|p| p.to_string_lossy().parse::<i64>().ok());
        if holder.is_some_and(alive) {
            die(
                1,
                &format!("watch is already running (pid {})", holder.unwrap_or(0)),
            );
        }
        let _ = fs::remove_file(&pidf);
        if std::os::unix::fs::symlink(me.to_string(), &pidf).is_err() {
            die(1, &format!("cannot take {}", pidf.display()));
        }
    }
    // Trap equivalent: INT/TERM/HUP end the loop with 0, EXIT removes the pid and kills the web server.
    let _ = intr();
    if !once {
        wlog(&format!("watch started (pid {me})"));
    }
    // bash `cfg` reads the config file again on every use (web.login switches the page mode, pollSeconds and
    // the watch/clean/quota settings follow the file), so the loop reloads it each cycle.
    let mut owned: Option<Ctx> = None;
    loop {
        if let Ok(fresh) = Ctx::try_load(&ctx.cmd) {
            owned = Some(fresh);
        }
        watch_once(owned.as_ref().unwrap_or(ctx), &mut ws);
        if once || intr() > 0 {
            break;
        }
        if let Ok(fresh) = Ctx::try_load(&ctx.cmd) {
            owned = Some(fresh);
        }
        let poll: u64 = owned
            .as_ref()
            .unwrap_or(ctx)
            .conf
            .get("pollSeconds")
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);
        let end = Instant::now() + Duration::from_secs(poll);
        loop {
            if intr() > 0 {
                break;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(50)));
        }
        if intr() > 0 {
            break;
        }
    }
    stop_web(&mut ws);
    let _ = fs::remove_file(&pidf);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hhmm_validation() {
        for ok in ["00:00", "09:30", "19:59", "20:00", "23:59"] {
            assert!(valid_hhmm(ok), "{ok}");
        }
        for bad in ["24:00", "9:30", "21:60", "21:00 ", ""] {
            assert!(!valid_hhmm(bad), "{bad}");
        }
    }
}
