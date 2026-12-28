//! `health [<worker>] [--json]`, `health updates <worker>`, `health settings <worker>` (BSD 9.4).
use crate::node::Ctx;
use crate::run::cap;
use crate::{bash_ok, die, iso, iso_epoch, now_s, usage};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::process::Stdio;

/// One reader per worker over ssh (TRD U61, one round trip), key=value lines; read-only.
const HREAD: &str = r##"suhu=${SIDEKICK_SUHU:-/usr/local/sbin/sidekick-suhu}
src=pmset level= cpu=
# R82: the optional reader first; no script = no sudo at all (AC53).
if [ -x "$suhu" ] && o=$(sudo -n "$suhu" 2>/dev/null); then
  level=$(printf '%s\n' "$o" | sed -n 's/.*[Pp]ressure level[^:]*: *//p' | head -1)
  case $level in
    (Nominal | Moderate | Heavy | Trapping | Sleeping) src=script ;;
    (*) level= ;;
  esac
  # shortcut: powermetrics prints mW; a number without a unit is taken as W (never seen otherwise).
  cpu=$(printf '%s\n' "$o" | awk -F: 'tolower($1) ~ /cpu power/ {v = $2; u = tolower($2); gsub(/[^0-9.]/, "", v);
    if (u ~ /mw/) v = v / 1000; if (v != "") printf "%.1f", v; exit}')
fi
if [ "$src" = pmset ]; then
  level=Nominal cpu=
  # T-31: normal output = only "No ... has been recorded" lines; anything else is macOS slowing the machine (U76).
  printf '%s\n' "$(pmset -g therm 2>/dev/null)" | grep -vE '^[[:space:]]*(Note: )?No .*recorded' | grep -q '[^[:space:]]' && level=warning
fi
printf 'thermal=%s\nlevel=%s\ncpuw=%s\n' "$src" "$level" "$cpu"
b=$(pmset -g batt 2>/dev/null)
pct=$(printf '%s\n' "$b" | sed -n 's/.*[^0-9]\([0-9][0-9]*\)%.*/\1/p' | head -1)
ac=0; case $(printf '%s\n' "$b" | head -1) in (*"'AC Power'"*) ac=1 ;; esac
printf 'batt=%s\nac=%s\n' "$pct" "$ac"
printf 'disk=%s\n' "$(df -k / | awk 'NR==2{printf "%.0f", $4 * 1024}')"
printf 'load=%s\n' "$(sysctl -n vm.loadavg | awk '{print $2}')"
printf 'boot=%s\n' "$(sysctl -n kern.boottime | sed -n 's/.* sec = \([0-9]*\).*/\1/p')"
printf 'macos=%s\n' "$(sw_vers -productVersion 2>/dev/null)"
printf 'app=%s\n' "$(defaults read /Applications/Sidekick.app/Contents/Info.plist CFBundleShortVersionString 2>/dev/null)"
# T-31: only AutomaticallyInstallMacOSUpdates counts; a missing AutomaticCheckEnabled is not "on" (T-31).
printf 'autoupdate=%s\n' "$([ "$(defaults read /Library/Preferences/com.apple.SoftwareUpdate AutomaticallyInstallMacOSUpdates 2>/dev/null)" = 1 ] && echo 1 || echo 0)"
fv=; case $(fdesetup status 2>/dev/null) in (*"is On"*) fv=1 ;; (*"is Off"*) fv=0 ;; esac
printf 'filevault=%s\n' "$fv"
# shortcut: any caffeinate with -s counts, whoever owns it; R77 owns the real keep-awake check. awk, not grep: a
# grep for the text finds its own process line. Only caffeinate's own options count: they stop at the first word
# that is not an option (the job in `caffeinate -i <cmd>`); -t and -w take a value.
printf 'keepawake=%s\n' "$(ps -Ao args= | awk '$1 ~ /(^|\/)caffeinate$/ {for (i = 2; i <= NF && $i ~ /^-/; i++) {if ($i ~ /s/) f = 1; if ($i ~ /[tw]$/) i++}} END {print f + 0}')"
# pmset -g is read-only here; the T-25 finding (SleepDisabled 1) is only reported, never changed.
printf 'sleepdisabled=%s\n' "$(pmset -g 2>/dev/null | awk '$1 == "SleepDisabled"{print $2; exit}')"
# U79: Sidekick holds it = awake.json younger than 10 min with reason on (BSD 9.4 sleepAuto).
# K31 U96: plus the reason itself while awake.json is young (sleepReason); job is held by Sidekick too
a=~/.sidekick/awake.json; [ -n "$(find "$a" -mmin -10 2>/dev/null)" ] && { grep -qE '"reason":"(on|push|job)"' "$a" && echo sleepauto=1; sed -n 's/.*"reason":"\([a-z-]*\)".*/sleepreason=\1/p' "$a"; }
printf 'read=1\n'
"##;

fn jnum(v: &str) -> Value {
    if v.is_empty() {
        return Value::Null;
    }
    match v.parse::<f64>() {
        Ok(f) if f.is_finite() => {
            if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
                Value::from(f as i64)
            } else {
                serde_json::Number::from_f64(f)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            }
        }
        _ => Value::Null,
    }
}

fn parse_reader(out: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for l in out.split('\n') {
        if let Some((k, v)) = l.split_once('=')
            && !k.is_empty()
            && k.bytes().all(|b| b.is_ascii_lowercase())
        {
            m.insert(k.to_string(), v.to_string());
        }
    }
    m
}

fn hjson(ctx: &Ctx, name: &str, st: &str, out: &str, prev: Option<&Value>, now: i64) -> Value {
    let now_iso = iso(now);
    if st != "ok" {
        let mut map = Map::new();
        for k in [
            "thermal",
            "battery",
            "diskFreeBytes",
            "load",
            "bootAt",
            "macos",
            "app",
            "autoUpdate",
            "fileVault",
            "keepAwake",
            "sleepDisabled",
            "sleepAuto",
            "sleepReason",
        ] {
            map.insert(k.into(), Value::Null);
        }
        if let Some(Value::Object(p)) = prev {
            for (k, v) in p {
                map.insert(k.clone(), v.clone());
            }
        }
        let checked = if st == "failed" {
            Value::String(now_iso)
        } else {
            prev.and_then(|p| p.get("checkedAt"))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::String(now_iso))
        };
        map.insert("name".into(), Value::String(name.into()));
        map.insert("state".into(), Value::String(st.into()));
        map.insert("checkedAt".into(), checked);
        map.insert("warn".into(), Value::Array(vec![]));
        return Value::Object(map);
    }
    let o = parse_reader(out);
    let g = |k: &str| o.get(k).map(String::as_str);
    let script = g("thermal") == Some("script");
    let source = if script { "script" } else { "pmset" };
    let level = match g("level") {
        Some(s) => Value::String(s.into()),
        None => Value::Null,
    };
    let cpuw = if script {
        jnum(g("cpuw").unwrap_or(""))
    } else {
        Value::Null
    };
    let mut thermal = Map::new();
    thermal.insert("source".into(), Value::String(source.into()));
    thermal.insert("level".into(), level.clone());
    thermal.insert("cpuW".into(), cpuw);
    let batt = jnum(g("batt").unwrap_or(""));
    let ac = g("ac") == Some("1");
    let disk = jnum(g("disk").unwrap_or(""));
    let load = jnum(g("load").unwrap_or(""));
    let boot = jnum(g("boot").unwrap_or(""));
    let macos = match g("macos") {
        Some(s) => Value::String(s.into()),
        None => Value::Null,
    };
    let app = match g("app") {
        Some(s) => Value::String(s.into()),
        None => Value::Null,
    };
    let auto_update = g("autoupdate") == Some("1");
    let filevault = match g("filevault") {
        Some(s) if !s.is_empty() => Value::Bool(s == "1"),
        _ => Value::Null,
    };
    let keep_awake = g("keepawake") == Some("1");
    let sleep_disabled = g("sleepdisabled") == Some("1");
    let sleep_auto = g("sleepauto") == Some("1");
    let sleep_reason = match g("sleepreason") {
        Some(s) if !s.is_empty() => Value::String(s.into()),
        _ => Value::Null,
    };
    let th = ctx
        .conf
        .get("clean.thresholdGB")
        .and_then(|x| x.parse::<f64>().ok())
        .unwrap_or(20.0);
    let mut warn: Vec<Value> = Vec::new();
    if disk.as_f64().is_some_and(|d| d < th * 1_073_741_824.0) {
        warn.push("disk".into());
    }
    let lev = g("level").unwrap_or("");
    if (script && matches!(lev, "Heavy" | "Trapping" | "Sleeping")) || (!script && lev == "warning")
    {
        warn.push("thermal".into());
    }
    if batt.as_f64().is_some_and(|b| b < 20.0) && !ac {
        warn.push("battery".into());
    }
    if auto_update {
        warn.push("autoUpdate".into());
    }
    if sleep_disabled && !sleep_auto {
        warn.push("sleepDisabled".into());
    }
    // an automatic cleanup nobody watched; the next one that works (auto or by hand) clears it
    let clean = crate::node::json_file(&ctx.st.join("clean").join(format!("{name}.json")));
    if clean.is_some_and(|c| c["last"]["autoFailed"] == true) {
        warn.push("clean".into());
    }
    let pboot = prev
        .and_then(|p| p.get("bootAt"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .and_then(iso_epoch);
    if let (Some(b), Some(pb)) = (boot.as_f64(), pboot)
        && b > pb as f64
    {
        warn.push("rebooted".into());
    }
    let battery = if batt.is_null() {
        Value::Null
    } else {
        let mut b = Map::new();
        b.insert("pct".into(), batt);
        b.insert("ac".into(), Value::Bool(ac));
        Value::Object(b)
    };
    let boot_at = boot
        .as_f64()
        .map_or(Value::Null, |b| Value::String(iso(b.floor() as i64)));
    let mut map = Map::new();
    map.insert("name".into(), Value::String(name.into()));
    map.insert("state".into(), Value::String("ok".into()));
    map.insert("checkedAt".into(), Value::String(now_iso));
    map.insert("thermal".into(), Value::Object(thermal));
    map.insert("battery".into(), battery);
    map.insert("diskFreeBytes".into(), disk);
    map.insert("load".into(), load);
    map.insert("bootAt".into(), boot_at);
    map.insert("macos".into(), macos);
    map.insert("app".into(), app);
    map.insert("autoUpdate".into(), Value::Bool(auto_update));
    map.insert("fileVault".into(), filevault);
    map.insert("keepAwake".into(), Value::Bool(keep_awake));
    map.insert("sleepDisabled".into(), Value::Bool(sleep_disabled));
    map.insert("sleepAuto".into(), Value::Bool(sleep_auto));
    map.insert("sleepReason".into(), sleep_reason);
    map.insert("warn".into(), Value::Array(warn));
    Value::Object(map)
}

fn hworker(ctx: &Ctx, i: usize) {
    let n = ctx.name(i);
    let dir = ctx.st.join("health");
    let f = dir.join(format!("{n}.json"));
    let prev = fs::read_to_string(&f)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(Value::is_object);
    let (st, out): (&str, String) = match ctx.wstate(i) {
        Ok(conn) => {
            let mut c = cap(Some(30), "ssh");
            c.args(conn.opts())
                .arg(&conn.host)
                .arg(HREAD)
                .stdin(Stdio::null())
                .stderr(Stdio::null());
            let out = c
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            let st = if out.contains("read=1") {
                "ok"
            } else {
                "failed"
            };
            (st, out)
        }
        Err(e) => {
            let st = if e.starts_with("off locked") {
                "locked"
            } else {
                "off"
            };
            (st, String::new())
        }
    };
    let doc = hjson(ctx, n, st, &out, prev.as_ref(), now_s());
    let text = serde_json::to_string(&doc).unwrap_or_default() + "\n";
    let tmp = dir.join(format!("{n}.tmp"));
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, &f);
    }
}

fn dash(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "-".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(v) => v.to_string(),
    }
}

fn tenths_string(tenths: i64) -> String {
    if tenths % 10 == 0 {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, (tenths % 10).abs())
    }
}

fn health_line(doc: &Value) -> String {
    let name = dash(doc.get("name"));
    let state = dash(doc.get("state"));
    let mut s = format!("{name} {state}");
    if let Some(Value::Array(w)) = doc.get("warn")
        && !w.is_empty()
    {
        let list: Vec<String> = w.iter().map(|v| dash(Some(v))).collect();
        s += &format!("  warn {}", list.join(","));
    }
    if let Some(v) = doc.get("sleepReason")
        && !v.is_null()
    {
        s += &format!("  sleep {}", dash(Some(v)));
    }
    let thermal = doc.get("thermal");
    let level = thermal.and_then(|t| t.get("level"));
    let source = thermal.and_then(|t| t.get("source"));
    let disk = doc
        .get("diskFreeBytes")
        .and_then(Value::as_f64)
        .map_or("-".to_string(), |b| {
            let tenths = ((b / 1_073_741_824.0) * 10.0).floor() as i64;
            format!("{} GB", tenths_string(tenths))
        });
    s += &format!(
        "  thermal {} ({})  disk {}  load {}  macOS {}  app {}  {}",
        dash(level),
        dash(source),
        disk,
        dash(doc.get("load")),
        dash(doc.get("macos")),
        dash(doc.get("app")),
        dash(doc.get("checkedAt"))
    );
    s
}

pub fn health(ctx: &Ctx, args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("updates") {
        return hupdates(ctx, &args[1..]);
    }
    if args.first().map(String::as_str) == Some("settings") {
        return hsettings(ctx, &args[1..]);
    }
    let mut json = false;
    let mut names: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            "-h" | "--help" => usage(),
            x if x.starts_with('-') => usage(),
            _ => names.push(a.clone()),
        }
    }
    if !bash_ok("command -v jq >/dev/null") {
        die(1, "health needs /usr/bin/jq (macOS 15 or later)");
    }
    let mut idx: Vec<usize> = Vec::new();
    for n in &names {
        idx.push(
            ctx.widx(n)
                .unwrap_or_else(|| die(2, &format!("unknown worker: {n}"))),
        );
    }
    if idx.is_empty() {
        idx = (0..ctx.conf.workers.len()).collect();
    }
    for &i in &idx {
        hworker(ctx, i);
    }
    let _ = fs::write(ctx.st.join("health/at"), format!("{}\n", now_s()));
    let docs: Vec<Value> = idx
        .iter()
        .map(|&i| {
            let f = ctx.st.join("health").join(format!("{}.json", ctx.name(i)));
            fs::read_to_string(f)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .unwrap_or(Value::Null)
        })
        .collect();
    if json {
        let mut top = Map::new();
        top.insert("ts".into(), Value::String(iso(now_s())));
        top.insert("workers".into(), Value::Array(docs.clone()));
        println!(
            "{}",
            serde_json::to_string(&Value::Object(top)).unwrap_or_default()
        );
    } else {
        for d in &docs {
            println!("{}", health_line(d));
        }
    }
    let failed = docs
        .iter()
        .any(|d| d.get("state").and_then(Value::as_str) == Some("failed"));
    if failed { 1 } else { 0 }
}

fn hupdates(ctx: &Ctx, args: &[String]) -> i32 {
    if args.len() != 1 {
        usage();
    }
    let w = &args[0];
    let i = ctx
        .widx(w)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {w}")));
    let conn = ctx
        .wstate(i)
        .unwrap_or_else(|st| die(4, &format!("{w} is {st}")));
    if ctx.used(w) != 0 {
        die(4, &format!("{w} is busy"));
    }
    let st = cap(Some(120), "ssh")
        .args(conn.opts())
        .arg(&conn.host)
        .arg("softwareupdate -l")
        .stdin(Stdio::null())
        .status();
    match st {
        Ok(s) if s.success() => 0,
        Ok(s) => {
            let rc = s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0));
            die(1, &format!("softwareupdate -l on {w} exited {rc}"))
        }
        Err(e) => die(1, &format!("softwareupdate -l on {w} exited {e}")),
    }
}

fn hsettings(ctx: &Ctx, args: &[String]) -> i32 {
    if args.len() != 1 {
        usage();
    }
    let w = &args[0];
    let i = ctx
        .widx(w)
        .unwrap_or_else(|| die(2, &format!("unknown worker: {w}")));
    let conn = ctx
        .wstate(i)
        .unwrap_or_else(|st| die(4, &format!("{w} is {st}")));
    let ok = cap(Some(30), "ssh")
        .args(conn.opts())
        .arg(&conn.host)
        .arg("open \"x-apple.systempreferences:com.apple.Software-Update-Settings.extension\"")
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        die(1, &format!("could not open System Settings on {w}"));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_values_and_warn() {
        let conf = crate::conf::Conf::parse(
            r#"{"version":1,"role":"host","dataRoot":"/d","clean":{"thresholdGB":1},"workers":[{"name":"w1","lan":"w1"}]}"#,
        )
        .ok()
        .unwrap();
        let ctx = Ctx {
            conf,
            st: "/nonexistent".into(),
            cmd: "health".into(),
        };
        let out = "thermal=pmset\nlevel=Nominal\ncpuw=\nbatt=80\nac=1\ndisk=2000000000\nload=1.25\nboot=700000000\nmacos=27.2.1\napp=1.2.0\nautoupdate=0\nfilevault=1\nkeepawake=0\nsleepdisabled=0\nread=1\n";
        let d = hjson(&ctx, "w1", "ok", out, None, 1_800_000_000);
        assert_eq!(d["thermal"]["source"], "pmset");
        assert_eq!(d["battery"]["pct"], 80);
        assert_eq!(d["battery"]["ac"], true);
        assert_eq!(d["load"], 1.25);
        assert_eq!(d["warn"], serde_json::json!([]));
        assert!(d["bootAt"].as_str().unwrap().len() == 25);
        let failed = hjson(&ctx, "w1", "failed", "", Some(&d), 1_800_000_100);
        assert_eq!(failed["state"], "failed");
        assert_eq!(failed["macos"], "27.2.1");
        assert_ne!(failed["checkedAt"], d["checkedAt"]);
    }
}
