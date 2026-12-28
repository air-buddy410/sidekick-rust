//! `clean check|run [host|<worker>] [--json]`: disk cleanup with Mole (R42, TRD 13).
//! The machine-side work is the bash script bash 1.4.5 sends locally or over ssh (`CLEAN_SH`); the driver,
//! state files and JSON are Rust.
use crate::node::{Conn, Ctx};
use crate::{die, iso, js};
use serde_json::{Map, Value};
use std::io::Write;
use std::process::{Command, Stdio};

/// The Machine side (bash 1.4.5 lines 898-985): prints TAB lines mole/free/auto/ni/partial/freed/err.
const CLEAN_SH: &str = r####"cap() { if [ -x "${SIDEKICK_TIMEOUT-/usr/bin/timeout}" ]; then "${SIDEKICK_TIMEOUT-/usr/bin/timeout}" "$@"; else perl -e 'alarm shift; exec @ARGV or exit 127' "$@"; fi; }
set -u
mode=$1; shift
export PATH="$PATH:${SIDEKICK_MO_PATHS-/opt/homebrew/bin:/usr/local/bin:$HOME/.local/bin}"   # brew and the install.sh copy (/usr/local/bin) both count
free() { df -k / | awk 'NR==2{printf "%.0f", $4 * 1024}'; }
M=$(command -v mo) || { printf 'mole\t-\nfree\t%s\n' "$(free)"; exit 0; }
printf 'mole\t%s\nfree\t%s\n' "$("$M" --version 2>/dev/null | awk '/[Vv]ersion/{print $NF; exit}')" "$(free)"
C=$HOME/.config/mole; W=$C/whitelist; mkdir -p "$C"
fail() { printf 'err\t%s\n' "$1"; exit 1; }
# A saved whitelist replaces Mole's optional defaults (TRD 13.2 #4), so the first write copies them in.
if [ ! -f "$W" ]; then
  for L in "$(dirname "$(readlink -f "$M")")/lib" "$(dirname "$(readlink -f "$(dirname "$M")/mole")")/lib" "$C/lib"; do
    [ -f "$L/core/base.sh" ] && break
  done
  [ -f "$L/core/base.sh" ] || fail "Mole defaults not found; whitelist not written"
  D=$(bash -c 'source "$1/core/base.sh" >/dev/null 2>&1; printf "%s\n" "${DEFAULT_WHITELIST_PATTERNS[@]}"' _ "$L")
  [ -n "$D" ] || fail "Mole defaults empty; whitelist not written"
  printf '%s\n' "$D" > "$W"
fi
[ -f "$W.sidekick-bak" ] || cp "$W" "$W.sidekick-bak"
block() {
  { awk '/^# >>> sidekick/{s=1} !s{print} /^# <<< sidekick/{s=0}' "$W"
    printf '%s\n' "# >>> sidekick (written by sidekick clean; lines inside are replaced)" "$HOME/Library/Logs" "$HOME/.Trash" \
      "$HOME/Library/Application Support/Sidekick" "$@" '/*/node_modules' '/*/venv' '/*/.venv' '/*/vendor' '/*/bin' '/*/obj' \
      '/*/.gradle' '/*/Pods' '/*/.next' '/*/.next/*' '/*/__pycache__' '/*/__pycache__/*' '/*/.dart_tool' '/*/.dart_tool/*' \
      '/*/build' '/*/build/*' "# <<< sidekick"; } > "$W.tmp" && mv -f "$W.tmp" "$W"
  grep -qxF "$HOME/.Trash" "$W" || fail "whitelist block not written"
}
# The old list is removed first, so a stale list from an earlier run never counts (bash 3.2 -nt has 1 s resolution).
dry() { rm -f "$C/clean-list.txt"; cap 300 /usr/sbin/taskpolicy -b "$M" clean --dry-run < /dev/null > /dev/null 2>&1; DRC=$?; [ -f "$C/clean-list.txt" ]; }
# Mole's project-cache stage (.next, __pycache__, .dart_tool, build under purge_paths) is protected outright: its scan
# has a 6 s budget, so a dry run can miss roots that the real run then finds and deletes (30-11: 39 items, 6.97 GB).
# path <TAB> bytes <TAB> auto|ni; last line "#items N". Caches under ~/Library and ~/.* are auto; anything else only
# when git ignores it (K11), otherwise it is reported and protected.
parse() {
  awk -v H="$HOME" '/^# Items:/{n=$3} /^[\/~]/ && !/counted under/ {p=$0; sub(/  #.*/, "", p); sub(/^~/, H, p)
    z=$0; sub(/.*# /, "", z); u=z; gsub(/[0-9.]/, "", u)
    k=(u=="KB")?1024:(u=="MB")?1048576:(u=="GB")?1073741824:(u=="TB")?1099511627776:1; printf "%s\t%.0f\n", p, z*k}
    END{print "#items\t" n+0}' "$C/clean-list.txt" | while IFS=$'\t' read -r p b; do
    case $p in
      ("#items") printf '#items\t%s\n' "$b" ;;
      ("$HOME/Library/"* | "$HOME/."*) printf '%s\t%s\tauto\n' "$p" "$b" ;;
      (*) d=$p; [ -d "$d" ] || d=$(dirname "$p")
         if git -C "$d" check-ignore -q "$p" 2>/dev/null; then printf '%s\t%s\tauto\n' "$p" "$b"; else printf '%s\t%s\tni\n' "$p" "$b"; fi ;;
    esac
  done
}
sums() { awk -F'\t' '$3=="auto"{a+=$2; na++} $3=="ni"{b+=$2; nb++} $1=="#items"{n=$2} !/^#/ && NF==3 {c++}
  END{printf "auto\t%.0f\t%d\nni\t%.0f\t%d\n", a, na, b, nb; if (c != n) print "mismatch"}' <<< "$1"; }
block "$@"
dry || fail "mo clean --dry-run wrote no list (exit $DRC)"
list=$(parse)
if [ "$mode" = check ]; then
  sums "$list" | grep -v mismatch; printf 'partial\t%s\n' "$([ $DRC = 0 ] && echo 0 || echo 1)"; exit 0
fi
# Temp folders come and go between two dry runs, so newly listed paths join the protected ones, up to 3 times.
P=(); ni() { awk -F'\t' '$3=="ni"{print $1}' <<< "$list"; }
for _ in 1 2 3; do
  [ -n "$(ni)" ] || break
  while IFS= read -r p; do P+=("$p"); done <<< "$(ni)"
  block "$@" "${P[@]}"
  dry || fail "second dry run wrote no list (exit $DRC)"
  list=$(parse)
done
[ -z "$(ni)" ] || fail "paths outside git-ignore still listed after protecting them"
[ $DRC = 0 ] || fail "dry run incomplete (exit $DRC); nothing deleted"
! sums "$list" | grep -q mismatch || fail "dry run list and item count differ; nothing deleted"
sudo -n true 2> /dev/null && fail "a sudo session is active; refusing so Mole stays user-level"
sums "$list"
f0=$(free); O=$HOME/Library/Logs/mole/operations.log; o0=$(wc -l < "$O" 2>/dev/null || echo 0)
cap 900 /usr/sbin/taskpolicy -b "$M" clean < /dev/null > /dev/null 2>&1; r=$?
f1=$(free); printf 'freed\t%s\nfree\t%s\n' "$(( f1 > f0 ? f1 - f0 : 0 ))" "$f1"
# Anything Mole removed that the dry run did not list is reported, so a divergence is never silent.
# Mole 1.75+ also runs owner cache commands (npm/uv/gh cache, logged "(owner command: …)") that no dry run lists;
# those are the tool's own cache cleanup under ~/.npm, ~/.cache, ~/Library/Caches and the pnpm store, so they are counted, not failed.
# Owner commands that name no path (brew cleanup, Mole 1.76) are logs of the tool's own steps, not paths: skipped by the ^/ check.
un=$(tail -n +$((o0 + 1)) "$O" 2>/dev/null | awk -F' REMOVED ' 'NF > 1 && !/\(owner command: [^)]*\)$/ {p = $2; sub(/ \([^)]*\)$/, "", p); print p}' \
  | awk -F'\t' -v H="$HOME" 'NR == FNR {if ($3 == "auto") {l[$1] = 1; d = $1; sub(/\/[^\/]*$/, "", d); pd[d] = 1}; next}
      {ok = 0; for (x in l) if ($0 == x || index($0, x "/") == 1) {ok = 1; break}
       # a file written after the dry run (e.g. a new npm debug log) next to a listed cache file in ~/Library or ~/.*
       d = $0; sub(/\/[^\/]*$/, "", d); if (!ok && (d in pd) && (index($0, H "/Library/") == 1 || index($0, H "/.") == 1)) ok = 1
       if (!ok) print}' \
  <(printf '%s\n' "$list") - | grep -c .)
own=$(tail -n +$((o0 + 1)) "$O" 2>/dev/null | awk -F' REMOVED ' 'NF > 1 && /\(owner command: [^)]*\)$/ {p = $2; sub(/ \(owner command: [^)]*\)$/, "", p); if (p ~ /^\//) print p}' \
  | grep -cvE "^($HOME/\.npm|$HOME/\.cache/[^/]+|$HOME/Library/Caches/[^/]+|$HOME/Library/pnpm/store(/[^/]+)?)$")
[ "$own" = 0 ] || fail "Mole owner command removed $own path(s) outside known caches; see $O"
[ "$un" = 0 ] || fail "Mole removed $un path(s) the dry run did not list; see $O"
[ $r = 0 ] || fail "mo clean exit $r"
"####;

/// Run folders a worker no longer needs (R115 keeps the syncExclude names for the next run, so node_modules of closed
/// projects pile up). Arguments: the syncExclude names. A folder goes when nothing but those names is inside, its last
/// job ended over 3 days ago (`wclean` dates it), no pid is alive and no file is open. A job can still start after
/// these checks, so the folder first gets another name (that job makes its own), only entries called exactly like an
/// argument are removed, and `rmdir` takes the empty folder. Anything else inside may be results that were never
/// pulled: the folder is counted, never removed, and keeps its new name, because the next job of that project sends to
/// the old one with `rsync --delete`.
/// Prints `work <removed> <bytes> <kept>`; exits 1 when folders stayed because the open files could not be listed.
/// The caller holds the worker's `--exclusive` claim.
const WORK_SH: &str = r####"set -u
n=0; b=0; k=0
cd ~/.sidekick/work 2>/dev/null || { printf 'work\t0\t0\t0\n'; exit 0; }
W=$(pwd -P)
# This shell stands in $W, so a list without $W itself is a list lsof could not make: then every folder counts as open
# and the last line fails. So does a list cut off after 120 s (lsof can hang on a share that went away).
open=$(perl -e 'alarm shift; exec @ARGV or exit 127' 120 lsof -w -u "$(id -u)" -Fn 2>/dev/null) || open=
grep -qxF "n$W" <<< "$open" || open=
keep=(); for x in "$@"; do keep+=(! -name "$x"); done
for d in * .[!.]*; do
  [[ $d =~ ^(\+[0-9]+-)?[A-Za-z0-9._-]+$ && $d != *.pid ]] || continue   # a run folder, or one renamed below
  [ -d "$d" ] && [ ! -L "$d" ] || continue
  if [ -n "$open" ] && [ -n "$(find "$d" -maxdepth 0 -mtime +3)" ] &&
    x=$(find "$d" -mindepth 1 -maxdepth 1 ${keep[@]+"${keep[@]}"}) && [ -z "$x" ] &&
    ! kill -0 "$(cat "$d.pid" 2>/dev/null || echo x)" 2>/dev/null &&
    ! awk -v p="n$W/$d" '$0 == p || index($0, p "/") == 1 {f = 1} END {exit !f}' <<< "$open"; then
    case $d in (+*) q=$d ;; (*) q=+$$-$d ;; esac   # `run` never puts a + in a folder name, so no job uses this one
    if [ "$q" = "$d" ] || mv "$d" "$q"; then
      s=$(du -sk "$q" | cut -f1)
      for x in "$@"; do
        case $x in ('' | . | .. | */*) ;; (*) rm -rf "./$q/$x" ;; esac
      done
      if rmdir "$q"; then n=$((n + 1)); b=$((b + s * 1024)); continue; fi
    fi
  fi
  k=$((k + 1))
done
printf 'work\t%s\t%s\t%s\n' "$n" "$b" "$k"
[ -n "$open" ] || [ "$k" = 0 ]
"####;

struct CleanState {
    json: bool,
    auto: bool,
    names: Vec<String>,
}

fn num_value(s: &str) -> Value {
    let t = s.trim();
    if let Ok(i) = t.parse::<i64>() {
        return Value::from(i);
    }
    if let Ok(f) = t.parse::<f64>() {
        return Value::from(f);
    }
    Value::Null
}

fn v<'a>(lines: &'a [Vec<&'a str>], key: &str) -> Option<&'a Vec<&'a str>> {
    lines.iter().rev().find(|l| l.first() == Some(&key))
}

fn field<'a>(lines: &'a [Vec<&'a str>], key: &str, i: usize) -> Option<&'a str> {
    v(lines, key).and_then(|l| l.get(i).copied())
}

fn clean_obj(ctx: &Ctx, m: &str, st: &str, out: &str, now: i64) -> Value {
    let lines: Vec<Vec<&str>> = out.lines().map(|l| l.split('\t').collect()).collect();
    let free = field(&lines, "free", 1)
        .map(num_value)
        .filter(|v| !v.is_null());
    let mole = match field(&lines, "mole", 1) {
        Some("-") | None => Value::Null,
        Some(s) => Value::String(s.into()),
    };
    let th: f64 = ctx
        .conf
        .get("clean.thresholdGB")
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let below = match &free {
        Some(Value::Number(n)) => Value::Bool(n.as_f64().unwrap_or(0.0) < th * 1073741824.0),
        Some(_) => Value::Bool(false),
        None => Value::Null,
    };
    let pair = |key: &str| -> Option<(Value, Value)> {
        let l = v(&lines, key)?;
        let b = l.get(1).map(|s| num_value(s)).unwrap_or(Value::Null);
        let it = l.get(2).map(|s| num_value(s)).unwrap_or(Value::Null);
        Some((b, it))
    };
    let auto = pair("auto").map_or(Value::Null, |(b, it)| {
        let mut o = Map::new();
        o.insert("bytes".into(), b);
        o.insert("items".into(), it);
        Value::Object(o)
    });
    let report = pair("ni").map_or(Value::Null, |(b, it)| {
        let mut g = Map::new();
        g.insert("kind".into(), Value::String("not-ignored".into()));
        g.insert("bytes".into(), b.clone());
        g.insert("items".into(), it.clone());
        let mut o = Map::new();
        o.insert("bytes".into(), b);
        o.insert("items".into(), it);
        o.insert("groups".into(), Value::Array(vec![Value::Object(g)]));
        Value::Object(o)
    });
    let error = field(&lines, "err", 1)
        .map(|s| Value::String(s.into()))
        .unwrap_or(Value::Null);
    let prev = crate::node::json_file(&ctx.st.join("clean").join(format!("{m}.json")));
    let last = prev
        .and_then(|p| p.get("last").cloned())
        .filter(crate::truthy)
        .unwrap_or(Value::Null);
    let mut o = Map::new();
    o.insert("name".into(), Value::String(m.into()));
    o.insert("state".into(), Value::String(st.into()));
    o.insert("mole".into(), mole);
    o.insert("diskFreeBytes".into(), free.unwrap_or(Value::Null));
    o.insert("below".into(), below);
    o.insert("checkedAt".into(), Value::String(iso(now)));
    o.insert(
        "partial".into(),
        Value::Bool(field(&lines, "partial", 1) == Some("1")),
    );
    o.insert("auto".into(), auto);
    o.insert("report".into(), report);
    o.insert("error".into(), error);
    o.insert("last".into(), last);
    Value::Object(o)
}

fn clean_save(ctx: &Ctx, m: &str, obj: &Value) {
    let dir = ctx.st.join("clean");
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join(format!("{m}.json.tmp"));
    let path = dir.join(format!("{m}.json"));
    if std::fs::write(&tmp, format!("{obj}\n")).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn clean_exec(
    ctx: &Ctx,
    mode: &str,
    m: &str,
    i: Option<usize>,
    conn: Option<&Conn>,
) -> (String, i32) {
    let args: Vec<String> = ctx
        .conf
        .list("clean.whitelist")
        .into_iter()
        .map(|x| {
            if let Some(rest) = x.strip_prefix('~') {
                format!("$HOME{rest}")
            } else {
                x
            }
        })
        .collect();
    let _ = i;
    let conn = (m != "host").then(|| conn.expect("worker connection"));
    bash_s(CLEAN_SH, &[&[mode.to_string()], &args[..]].concat(), conn)
}

/// `bash -s` with `script` on stdin, here or on a worker: its stdout and exit code.
fn bash_s(script: &str, args: &[String], conn: Option<&Conn>) -> (String, i32) {
    let mut cmd = if let Some(conn) = conn {
        let mut remote = "bash -s -- ".to_string();
        for a in args {
            remote.push_str(&crate::sq(a));
            remote.push(' ');
        }
        let mut c = Command::new("ssh");
        c.args(conn.opts()).arg(&conn.host).arg(remote);
        c
    } else {
        let mut c = Command::new("bash");
        c.args(["-s", "--"]).args(args);
        c
    };
    let mut child = match cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return (String::new(), 1),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(script.as_bytes());
    }
    use std::os::unix::process::ExitStatusExt;
    match child.wait_with_output() {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            let out = s.trim_end_matches('\n').to_string();
            let code = o
                .status
                .code()
                .unwrap_or_else(|| 128 + o.status.signal().unwrap_or(0));
            (out, code)
        }
        Err(_) => (String::new(), 1),
    }
}

fn host_busy(ctx: &Ctx, auto: bool) -> bool {
    for f in crate::node::entries(&ctx.st.join("running")) {
        if !f.is_file() {
            continue;
        }
        if let Some(v) = crate::node::json_file(&f) {
            let machine = v.get("machine").and_then(Value::as_str).unwrap_or("");
            let pid = v.get("pid").and_then(Value::as_i64).unwrap_or(0);
            if machine == "host" && crate::alive(pid) {
                return true;
            }
        }
    }
    if auto {
        // bash -c so an exported fake sysctl in the harness is seen, as in the bash original
        return crate::bash_ok(
            "l=$(sysctl -n vm.loadavg | awk '{print $2}'); n=$(sysctl -n hw.ncpu); awk -v l=\"$l\" -v n=\"$n\" 'BEGIN{exit !(l >= n)}'",
        );
    }
    false
}

fn gb(bytes: f64) -> String {
    format!("{:.1} GB", bytes / 1073741824.0)
}

fn gb_floor(bytes: f64) -> String {
    let x = (bytes / 1073741824.0 * 10.0).floor() / 10.0;
    if x.fract() == 0.0 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

fn val_f64(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

fn row_text(o: &Map<String, Value>) -> String {
    let name = o.get("name").and_then(Value::as_str).unwrap_or("");
    let state = o.get("state").and_then(Value::as_str).unwrap_or("");
    let mole = match o.get("mole") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "-".into(),
        Some(x) => x.to_string(),
    };
    let mut s = format!(
        "{name}  {state}  mole {mole}  free {} GB",
        gb_floor(val_f64(o.get("diskFreeBytes")))
    );
    if let Some(Value::Object(a)) = o.get("auto") {
        s.push_str(&format!(
            "  cleanable {} GB ({})",
            gb_floor(val_f64(a.get("bytes"))),
            a.get("items")
                .map(|x| x.to_string())
                .unwrap_or_else(|| "0".into())
        ));
    }
    if let Some(Value::Object(r)) = o.get("report")
        && val_f64(r.get("items")) > 0.0
    {
        s.push_str(&format!(
            "  kept {} GB ({}, not git-ignored)",
            gb_floor(val_f64(r.get("bytes"))),
            r.get("items")
                .map(|x| x.to_string())
                .unwrap_or_else(|| "0".into())
        ));
    }
    if o.get("partial").and_then(Value::as_bool) == Some(true) {
        s.push_str("  partial");
    }
    if let Some(e) = o.get("error").filter(|x| crate::truthy(x)) {
        let t = match e {
            Value::String(x) => x.clone(),
            x => x.to_string(),
        };
        s.push_str(&format!("  error: {t}"));
    }
    if let Some(l) = o.get("last")
        && l["exit"].as_i64().is_some_and(|x| x != 0)
    {
        let e = l["error"]
            .as_str()
            .map_or_else(|| format!("exit {}", l["exit"]), Into::into);
        s.push_str(&format!("  last cleanup failed: {e}"));
    }
    s
}

fn queue_info(ctx: &Ctx, msg: &str) {
    let dir = ctx.st.join("watch").join("outbox");
    let _ = std::fs::create_dir_all(&dir);
    let name = format!("{:010}-{:05}-000.info", crate::now_s(), std::process::id());
    let tmp = dir.join(format!("{name}.tmp"));
    let path = dir.join(name);
    if std::fs::write(&tmp, msg).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub fn clean(ctx: &Ctx, args: &[String]) -> i32 {
    let sub = match args.first().map(String::as_str) {
        Some("check") => "check",
        Some("run") => "run",
        _ => die(
            2,
            "usage: sidekick clean check|run [host|<worker>] [--json]",
        ),
    };
    let mut st = CleanState {
        json: false,
        auto: false,
        names: vec![],
    };
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--json" => st.json = true,
            "--auto" => st.auto = true,
            s if s.starts_with('-') => die(2, &format!("clean: unknown option {a}")),
            _ => st.names.push(a.clone()),
        }
        i += 1;
    }
    if st.names.is_empty() {
        st.names.push("host".into());
        st.names.extend(ctx.conf.workers.iter().cloned());
    }
    for m in &st.names {
        if m != "host" && ctx.widx(m).is_none() {
            die(2, &format!("unknown worker: {m}"));
        }
    }
    let me = std::process::id() as i64;
    if sub == "run" && !ctx.lock("clean", me) {
        die(4, "another cleanup is running");
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| "sidekick".into());
    let mut rc = 0;
    let mut objs: Vec<Value> = vec![];
    for m in &st.names {
        let now = crate::now_s();
        let mut state = "ok";
        let mut conn: Option<Conn> = None;
        let wi = if m == "host" { None } else { ctx.widx(m) };
        if let Some(i) = wi {
            match ctx.wstate(i) {
                Ok(c) => conn = Some(c),
                Err(_) => state = "off",
            }
        }
        if state == "ok" {
            if m == "host" {
                if host_busy(ctx, st.auto) {
                    state = "busy";
                }
            } else if ctx.used(m) != 0 {
                state = "busy";
            }
        }
        let mut obj;
        if sub == "check" {
            if state == "ok" {
                let (out, r) = clean_exec(ctx, "check", m, wi, conn.as_ref());
                let has_mole_dash = out.lines().any(|l| l.starts_with("mole\t-"));
                let has_err = out.lines().any(|l| l.starts_with("err\t"));
                if has_mole_dash {
                    state = "no-mole";
                }
                if (r != 0 || has_err) && state == "ok" {
                    state = "failed";
                }
                obj = clean_obj(ctx, m, state, &out, now);
            } else {
                let path = ctx.st.join("clean").join(format!("{m}.json"));
                obj = match crate::node::json_file(&path) {
                    Some(Value::Object(mut o)) => {
                        o.insert("state".into(), Value::String(state.into()));
                        Value::Object(o)
                    }
                    _ => clean_obj(ctx, m, state, "", now),
                };
            }
            clean_save(ctx, m, &obj);
            if state == "no-mole" || state == "failed" {
                rc = 1;
            }
        } else {
            if state != "ok" {
                eprintln!("{m}: {state}, not cleaned");
                if rc != 1 {
                    rc = 4;
                }
                continue;
            }
            let claim = Command::new(&exe)
                .args([
                    "claim",
                    m,
                    "--label",
                    "sidekick: clean",
                    "--cmd",
                    "mo clean",
                    "--quiet",
                    "--exclusive",
                    "--pid",
                ])
                .arg(me.to_string())
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            let id = match claim {
                Ok(o) if o.status.success() => {
                    String::from_utf8_lossy(&o.stdout).trim().to_string()
                }
                _ => {
                    eprintln!("{m}: busy, not cleaned");
                    if rc != 1 {
                        rc = 4;
                    }
                    continue;
                }
            };
            // before Mole, so a Mole that fails does not keep the old run folders
            let work = conn
                .as_ref()
                .map(|c| bash_s(WORK_SH, &ctx.excludes(), Some(c)));
            let (mut out, mut r) = clean_exec(ctx, "run", m, wi, conn.as_ref());
            if out.lines().any(|l| l.starts_with("mole\t-")) {
                r = 1;
                out.push_str("\nerr\tMole not installed");
            }
            if out.lines().any(|l| l.starts_with("err\t")) {
                r = 1;
            }
            if let Some((_, w)) = &work
                && *w != 0
                && r == 0
            {
                r = 1;
                out.push_str(&format!("\nerr\told run folders not checked (exit {w})"));
            }
            let _ = Command::new(&exe)
                .args(["release", &id, "--exit", &r.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let freed_val = out
                .lines()
                .find_map(|l| l.strip_prefix("freed\t"))
                .map(num_value)
                .unwrap_or_else(|| Value::from(0));
            let freed = freed_val.as_f64().unwrap_or(0.0);
            obj = clean_obj(ctx, m, if r == 0 { "ok" } else { "failed" }, &out, now);
            if let Some(o) = obj.as_object_mut() {
                let mut last = Map::new();
                last.insert("ts".into(), Value::String(iso(now)));
                last.insert(
                    "trigger".into(),
                    Value::String(if st.auto { "auto" } else { "manual" }.into()),
                );
                last.insert("freedBytes".into(), freed_val.clone());
                last.insert("exit".into(), Value::from(r));
                if r != 0 {
                    last.insert(
                        "error".into(),
                        o.get("error").cloned().unwrap_or(Value::Null),
                    );
                    // a failure by hand does not clear the warning of an automatic one; only a cleanup that works does
                    if st.auto || o["last"]["autoFailed"] == true {
                        last.insert("autoFailed".into(), Value::Bool(true));
                    }
                }
                let n: Vec<Value> = work
                    .iter()
                    .flat_map(|(w, _)| w.trim().split('\t').skip(1).map(num_value))
                    .collect();
                if let [removed, bytes, kept] = &n[..] {
                    last.insert(
                        "work".into(),
                        serde_json::json!({"removed": removed, "bytes": bytes, "kept": kept}),
                    );
                }
                o.insert("last".into(), Value::Object(last));
            }
            clean_save(ctx, m, &obj);
            if r == 0 {
                let disk = obj
                    .get("diskFreeBytes")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                println!("{m}: freed {}, {} free", gb(freed), gb(disk));
                if st.auto {
                    let notify: f64 = ctx
                        .conf
                        .get("clean.notifyGB")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(1.0);
                    if freed >= notify * 1073741824.0 {
                        let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
                        let msg = if lang == "id" {
                            format!("Sidekick membersihkan {m}: {} dibebaskan", gb(freed))
                        } else {
                            format!("Sidekick cleaned {m}: {} freed", gb(freed))
                        };
                        queue_info(ctx, &msg);
                    }
                }
            } else {
                let lines: Vec<Vec<&str>> = out.lines().map(|l| l.split('\t').collect()).collect();
                let err = field(&lines, "err", 1).unwrap_or("");
                eprintln!("{m}: cleanup failed: {err}");
                rc = 1;
            }
        }
        objs.push(obj);
    }
    if sub == "run" {
        ctx.unlock("clean", me);
    }
    if sub == "check" {
        if st.json {
            let th = ctx
                .conf
                .get("clean.thresholdGB")
                .map(|s| serde_json::from_str::<Value>(&s).unwrap_or_else(|_| Value::Null))
                .unwrap_or_else(|| Value::from(20));
            let mut o = Map::new();
            o.insert("ts".into(), Value::String(iso(crate::now_s())));
            o.insert("thresholdGB".into(), th);
            o.insert("machines".into(), Value::Array(objs));
            let v = Value::Object(o);
            println!("{v}");
            let _ = js;
        } else {
            for o in &objs {
                if let Some(m) = o.as_object() {
                    println!("{}", row_text(m));
                }
            }
        }
    }
    rc
}
