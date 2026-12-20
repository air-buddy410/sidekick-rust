//! `auto on|off|status [--json]`: automatic send through PATH shims in ~/.sidekick/shims (U118-U121).
use crate::node::{Ctx, entries};
use crate::{die, usage};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AUTO_DEF: [&str; 4] = [
    "npx hyperframes render",
    "npx remotion render",
    "ffmpeg",
    "blender -b",
];

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn shims() -> PathBuf {
    home().join(".sidekick").join("shims")
}

fn self_path() -> PathBuf {
    let e = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sidekick"));
    fs::canonicalize(&e).unwrap_or(e)
}

/// bash `q`: always single-quoted, ' becomes '\''.
fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn executable(p: &str) -> bool {
    !p.is_empty() && fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

fn remove_any(p: &Path) {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => {
            let _ = fs::remove_dir_all(p);
        }
        Ok(_) => {
            let _ = fs::remove_file(p);
        }
        Err(_) => {}
    }
}

fn cksum_first(s: &str) -> String {
    if let Ok(mut c) = Command::new("cksum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = c.stdin.take() {
            let _ = stdin.write_all(s.as_bytes());
        }
        if let Ok(o) = c.wait_with_output()
            && o.status.success()
            && let Some(w) = String::from_utf8_lossy(&o.stdout).split_whitespace().next()
        {
            return w.to_string();
        }
    }
    format!("{} 0", s.len())
}

fn ok_pattern(s: &str) -> bool {
    if s.contains("*.") {
        return false;
    }
    let mut words = s.split(' ');
    let Some(first) = words.next() else {
        return false;
    };
    if first.is_empty()
        || !first
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return false;
    }
    for w in words {
        if w.is_empty() {
            return false;
        }
        let core = w.strip_suffix('*').unwrap_or(w);
        if core.is_empty()
            || !core
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".:_-".contains(&b))
        {
            return false;
        }
    }
    true
}

/// Validated auto config as compact JSON: {"patterns": [...], "projects": {"<physical dir>": [...]}}.
/// Err carries the full `sidekick:` error message.
fn auto_conf(ctx: &Ctx) -> Result<Value, String> {
    let root = fs::canonicalize(&ctx.conf.data)
        .ok()
        .filter(|p| p.is_dir())
        .ok_or_else(|| format!("dataRoot {} is not reachable", ctx.conf.data))?;
    let auto = ctx.conf.v.get("auto").filter(|v| v.is_object());
    let patterns_val = auto
        .and_then(|a| a.get("patterns"))
        .filter(|v| crate::truthy(v));
    let patterns: Vec<String> = match patterns_val {
        None => AUTO_DEF.iter().map(|s| s.to_string()).collect(),
        Some(v) => {
            let ok = v.as_array().is_some_and(|a| {
                a.len() <= 50
                    && a.iter()
                        .all(|x| x.as_str().is_some_and(|s| AUTO_DEF.contains(&s)))
            });
            if !ok {
                return Err(format!(
                    "config: auto.patterns must be a subset of: {}",
                    AUTO_DEF.join(", ")
                ));
            }
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        }
    };
    let projects_val = auto
        .and_then(|a| a.get("projects"))
        .filter(|v| crate::truthy(v));
    let projects_obj = match projects_val {
        None => serde_json::Map::new(),
        Some(Value::Object(o)) => {
            if o.len() > 50 {
                return Err(
                    "config: auto.projects must map at most 50 folders to pattern lists".into(),
                );
            }
            o.clone()
        }
        Some(_) => {
            return Err(
                "config: auto.projects must map at most 50 folders to pattern lists".into(),
            );
        }
    };
    if projects_obj.keys().any(|k| !k.starts_with('/')) {
        return Err("config: auto.projects keys must be absolute paths".into());
    }
    for v in projects_obj.values() {
        let ok = v
            .as_array()
            .is_some_and(|a| a.len() <= 50 && a.iter().all(|x| x.as_str().is_some_and(ok_pattern)));
        if !ok {
            return Err(
                "config: auto.projects patterns: program name, then words; * only at the end of an argument word"
                    .into(),
            );
        }
    }
    let mut phys = BTreeMap::new();
    for r in projects_obj.keys() {
        let d = fs::canonicalize(r)
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| format!("config: auto.projects folder {r} does not exist"))?;
        let inside = format!("{}/", d.display()).starts_with(&format!("{}/", root.display()));
        if !inside {
            return Err(format!(
                "config: auto.projects folder {r} is outside dataRoot"
            ));
        }
        phys.insert(r.clone(), d.display().to_string());
    }
    let mut projects = serde_json::Map::new();
    for (k, v) in &projects_obj {
        projects.insert(phys[k].clone(), v.clone());
    }
    let mut m = Map::new();
    m.insert(
        "patterns".into(),
        Value::Array(patterns.into_iter().map(Value::String).collect()),
    );
    m.insert("projects".into(), Value::Object(projects));
    Ok(Value::Object(m))
}

/// `auto status` fallback when auto_conf fails: raw config values, no physicalization.
fn fallback_conf(ctx: &Ctx) -> Value {
    let auto = ctx.conf.v.get("auto");
    let arr = |k: &str, d: Value| {
        auto.and_then(|a| a.get(k))
            .filter(|v| crate::truthy(v))
            .cloned()
            .unwrap_or(d)
    };
    let mut m = Map::new();
    m.insert("patterns".into(), arr("patterns", Value::Array(vec![])));
    m.insert(
        "projects".into(),
        arr("projects", Value::Object(serde_json::Map::new())),
    );
    Value::Object(m)
}

/// PATH without the shim folder, first executable named `name`, resolved like readlink -f.
fn auto_real(name: &str) -> Option<String> {
    let sh = shims();
    let s = fs::canonicalize(&sh)
        .ok()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let path = std::env::var("PATH").unwrap_or_default();
    let mut found: Option<PathBuf> = None;
    for d in path.split(':') {
        if d.is_empty() {
            continue;
        }
        let phys = fs::canonicalize(d)
            .ok()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        if phys == s {
            continue;
        }
        let cand = Path::new(d).join(name);
        if cand.is_file() && executable(&cand.display().to_string()) {
            found = Some(cand);
            break;
        }
    }
    let x = found?;
    let resolved = fs::canonicalize(&x).ok()?;
    let rs = resolved.display().to_string();
    if !resolved.is_file() || !executable(&rs) {
        return None;
    }
    if let Some(parent) = resolved.parent()
        && parent.display().to_string() == s
    {
        return None;
    }
    Some(rs)
}

fn shim_real(p: &Path) -> String {
    let Ok(s) = fs::read_to_string(p) else {
        return String::new();
    };
    for l in s.lines() {
        if let Some(rest) = l.strip_prefix("REAL='")
            && let Some(v) = rest.strip_suffix('\'')
        {
            return v.to_string();
        }
    }
    String::new()
}

fn rest_words(pattern: &str, name: &str) -> Option<String> {
    let mut it = pattern.split(' ');
    let prog = it.next()?;
    if prog != name {
        return None;
    }
    Some(it.collect::<Vec<_>>().join(" "))
}

fn auto_shim(name: &str, real: &str, conf: &Value, key: &str, sk: &Path, sh: &Path) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "#!/bin/sh\n# sidekick auto shim for {name}, written by `sidekick auto on`; with .on gone it only passes calls through\n"
    ));
    s.push_str(&format!("# key {key}\n"));
    s.push_str(&format!("REAL={}\n", shq(real)));
    s.push_str(&format!("SK={}\n", shq(&sk.display().to_string())));
    s.push_str(&format!(
        "ON={}\n",
        shq(&sh.join(".on").display().to_string())
    ));
    if let Ok(h) = std::env::var("SIDEKICK_HOME")
        && !h.is_empty()
    {
        s.push_str(&format!(
            "SIDEKICK_HOME=${{SIDEKICK_HOME:-{}}}; export SIDEKICK_HOME\n",
            shq(&h)
        ));
    }
    s.push_str(
        r#"[ "${SIDEKICK_AUTO:-}" = 0 ] && exec "$REAL" "$@"
[ -n "${SIDEKICK_JOB:-}" ] && exec "$REAL" "$@"
[ -e "$ON" ] || exec "$REAL" "$@"
{ [ -t 0 ] || [ -t 1 ] || [ -t 2 ]; } && exec "$REAL" "$@"
case $(ps -o tty= -p $$ 2>/dev/null) in '' | *'?'*) ;; *) exec "$REAL" "$@" ;; esac
case " $* " in *" -i - "* | *" -i pipe:"* | *" pipe:0 "*) exec "$REAL" "$@" ;; esac
set -f
m() { w=$1; shift; for x in $w; do [ $# -gt 0 ] || return 1; case $x in *'*') case $1 in "${x%?}"*) ;; *) return 1 ;; esac ;; *) [ "$1" = "$x" ] || return 1 ;; esac; shift; done; }
M=0
"#,
    );
    if let Some(pats) = conf.get("patterns").and_then(Value::as_array) {
        for p in pats.iter().filter_map(Value::as_str) {
            if let Some(rest) = rest_words(p, name) {
                s.push_str(&format!("m {} \"$@\" && M=1\n", shq(&rest)));
            }
        }
    }
    s.push_str("case \"$(pwd -P)/\" in\n");
    if let Some(obj) = conf.get("projects").and_then(Value::as_object) {
        let mut keys: Vec<&String> = obj.keys().collect();
        keys.sort_by(|a, b| {
            b.chars()
                .count()
                .cmp(&a.chars().count())
                .then_with(|| b.cmp(a))
        });
        for k in keys {
            s.push_str(&format!("  {}*) :", shq(&format!("{k}/"))));
            if let Some(arr) = obj.get(k).and_then(Value::as_array) {
                for p in arr.iter().filter_map(Value::as_str) {
                    if let Some(rest) = rest_words(p, name) {
                        s.push_str(&format!("; m {} \"$@\" && M=1", shq(&rest)));
                    }
                }
            }
            s.push_str(" ;;\n");
        }
    }
    s.push_str(&format!(
        "esac\n[ $M = 1 ] || exec \"$REAL\" \"$@\"\nSIDEKICK_AUTO_REAL=$REAL exec \"$SK\" run --auto -- {} \"$@\"\n",
        shq(name)
    ));
    s
}

fn auto_on(ctx: &Ctx) -> Result<(), (i32, String)> {
    let conf = auto_conf(ctx).map_err(|e| (2, e))?;
    let conf_str = conf.to_string();
    let sh = shims();
    if fs::create_dir_all(&sh).is_err()
        || fs::set_permissions(&sh, fs::Permissions::from_mode(0o700)).is_err()
    {
        return Err((1, format!("cannot create {}", sh.display())));
    }
    let lock = sh.join(".lock");
    if fs::create_dir(&lock).is_err() {
        return Err((1, "another 'auto on' or 'auto off' is running".into()));
    }
    struct Guard(PathBuf);
    impl Drop for Guard {
        fn drop(&mut self) {
            remove_any(&self.0.join(".lock"));
            remove_any(&self.0.join(".new"));
        }
    }
    let _guard = Guard(sh.clone());

    let key = cksum_first(&conf_str);
    let mut names = BTreeSet::new();
    if let Some(pats) = conf.get("patterns").and_then(Value::as_array) {
        for p in pats.iter().filter_map(Value::as_str) {
            if let Some(n) = p.split(' ').next() {
                names.insert(n.to_string());
            }
        }
    }
    if let Some(obj) = conf.get("projects").and_then(Value::as_object) {
        for arr in obj.values().filter_map(Value::as_array) {
            for p in arr.iter().filter_map(Value::as_str) {
                if let Some(n) = p.split(' ').next() {
                    names.insert(n.to_string());
                }
            }
        }
    }
    let new = sh.join(".new");
    remove_any(&new);
    if fs::DirBuilder::new().mode(0o700).create(&new).is_err() {
        return Err((1, format!("cannot write {}", sh.display())));
    }
    let sk = self_path();
    for n in &names {
        let Some(real) = auto_real(n) else {
            eprintln!("sidekick: {n} not found outside {}, skipped", sh.display());
            continue;
        };
        let content = auto_shim(n, &real, &conf, &key, &sk, &sh);
        let p = new.join(n);
        let ok = fs::write(&p, content).is_ok()
            && fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).is_ok()
            && Command::new("sh")
                .args(["-n"])
                .arg(&p)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
        if !ok {
            return Err((1, format!("cannot write the shim for {n}")));
        }
    }
    // a shim whose pattern is gone stays as a pass-through, so a shell that cached its path keeps working
    let empty = {
        let mut m = Map::new();
        m.insert("patterns".into(), Value::Array(vec![]));
        m.insert("projects".into(), Value::Object(serde_json::Map::new()));
        Value::Object(m)
    };
    for f in entries(&sh) {
        let Some(name) = f.file_name().and_then(|x| x.to_str()).map(str::to_string) else {
            continue;
        };
        if name.starts_with('.') || !f.is_file() || new.join(&name).exists() {
            continue;
        }
        let real = shim_real(&f);
        if real.is_empty() {
            continue;
        }
        let content = auto_shim(&name, &real, &empty, &key, &sk, &sh);
        let p = new.join(&name);
        if fs::write(&p, content).is_ok() {
            let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o755));
        }
    }
    let _ = fs::remove_file(sh.join(".on"));
    let mut bad = false;
    for f in entries(&new) {
        let Some(name) = f.file_name().and_then(|x| x.to_str()) else {
            continue;
        };
        if name.starts_with('.') || !f.is_file() {
            continue;
        }
        if fs::rename(&f, sh.join(name)).is_err() {
            bad = true;
        }
    }
    if !bad {
        let tmp = sh.join(".on.tmp");
        if fs::write(&tmp, b"").is_err() || fs::rename(&tmp, sh.join(".on")).is_err() {
            bad = true;
        }
    }
    if bad {
        return Err((
            1,
            "could not publish the shims; automatic send stays off (run 'sidekick auto on' again)"
                .into(),
        ));
    }
    let shs = sh.display().to_string();
    println!("automatic send on. Shims: {shs}");
    println!(
        "Put this first in the PATH of the agents that should use it: export PATH=\"{shs}:$PATH\""
    );
    Ok(())
}

fn auto_off() -> i32 {
    let sh = shims();
    if !sh.is_dir() {
        println!("automatic send off");
        return 0;
    }
    let lock = sh.join(".lock");
    if fs::create_dir(&lock).is_err() {
        die(1, "another 'auto on' or 'auto off' is running");
    }
    let on = sh.join(".on");
    let ok = match fs::remove_file(&on) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    };
    let _ = fs::remove_dir(&lock);
    if !ok {
        die(1, &format!("cannot remove {}", on.display()));
    }
    println!("automatic send off (shims stay and pass every call to the real program)");
    0
}

fn auto_status(ctx: &Ctx, args: &[String]) -> i32 {
    let json = args.first().map(String::as_str) == Some("--json");
    let c = auto_conf(ctx).unwrap_or_else(|_| fallback_conf(ctx));
    let key = cksum_first(&c.to_string());
    let sh = shims();
    let mut list: Vec<(String, String, String)> = vec![];
    for f in entries(&sh) {
        let Some(name) = f.file_name().and_then(|x| x.to_str()).map(str::to_string) else {
            continue;
        };
        if name.starts_with('.') || !f.is_file() {
            continue;
        }
        let real = shim_real(&f);
        let state = if !executable(&real) {
            "missing"
        } else {
            let keyline = format!("# key {key}");
            let key_ok = fs::read_to_string(&f)
                .map(|s| s.lines().any(|l| l == keyline))
                .unwrap_or(false);
            let cur = auto_real(&name).unwrap_or_default();
            if !key_ok || cur != real {
                "stale"
            } else {
                "ok"
            }
        };
        list.push((name, real, state.to_string()));
    }
    let s0 = fs::canonicalize(&sh).ok().filter(|p| p.is_dir());
    let on_path = s0.as_ref().is_some_and(|s0| {
        std::env::var("PATH")
            .unwrap_or_default()
            .split(':')
            .any(|d| {
                !d.is_empty()
                    && fs::canonicalize(d)
                        .ok()
                        .filter(|p| p.is_dir())
                        .is_some_and(|p| &p == s0)
            })
    });
    let enabled = sh.join(".on").exists();
    let mut m = Map::new();
    m.insert("enabled".into(), Value::Bool(enabled));
    m.insert(
        "patterns".into(),
        c.get("patterns")
            .cloned()
            .unwrap_or_else(|| Value::Array(vec![])),
    );
    m.insert(
        "projects".into(),
        c.get("projects")
            .cloned()
            .unwrap_or_else(|| Value::Object(serde_json::Map::new())),
    );
    m.insert("shimDir".into(), Value::String(sh.display().to_string()));
    m.insert("onPath".into(), Value::Bool(on_path));
    let shims_json: Vec<Value> = list
        .iter()
        .map(|(n, p, s)| {
            let mut o = Map::new();
            o.insert("name".into(), Value::String(n.clone()));
            o.insert("path".into(), Value::String(p.clone()));
            o.insert("state".into(), Value::String(s.clone()));
            Value::Object(o)
        })
        .collect();
    m.insert("shims".into(), Value::Array(shims_json));
    if json {
        println!("{}", Value::Object(m));
        return 0;
    }
    let mut s = format!(
        "automatic send: {}\nshims: {} ({}in this PATH)\n",
        if enabled { "on" } else { "off" },
        sh.display(),
        if on_path { "" } else { "not " }
    );
    let rows: Vec<String> = list
        .iter()
        .map(|(n, p, st)| format!("  {n}  {st}  {p}"))
        .collect();
    if !rows.is_empty() {
        s.push_str(&rows.join("\n"));
    }
    println!("{s}");
    0
}

pub fn auto(ctx: &Ctx, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("on") => match auto_on(ctx) {
            Ok(()) => 0,
            Err((c, m)) => die(c, &m),
        },
        Some("off") => auto_off(),
        Some("status") => auto_status(ctx, &args[1..]),
        _ => usage(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_the_jq_rules() {
        for ok in [
            "ffmpeg",
            "npx remotion render",
            "npm run build:*",
            "a.b_c-d x",
            "npm run a:b",
        ] {
            assert!(ok_pattern(ok), "{ok}");
        }
        for bad in [
            "",
            " npm",
            "npm  test",
            "npm te*st",
            "a*.b",
            "-x*",
            "a*",
            "*.x",
            "npm t?st",
        ] {
            assert!(!ok_pattern(bad), "{bad}");
        }
    }

    #[test]
    fn shim_matches_and_quotes() {
        let conf: Value = serde_json::from_str(
            r#"{"patterns":["ffmpeg","npx remotion render"],"projects":{"/p/a":["ffmpeg -i"],"/p/long":["npx output:*"]}}"#,
        )
        .unwrap();
        let s = auto_shim(
            "ffmpeg",
            "/bin/ffmpeg",
            &conf,
            "42",
            Path::new("/sk"),
            Path::new("/sh"),
        );
        assert!(s.contains("# key 42\nREAL='/bin/ffmpeg'\nSK='/sk'\nON='/sh/.on'\n"));
        assert!(s.contains("\nm '' \"$@\" && M=1\n"));
        assert!(s.contains("  '/p/long/'*) : ;;"));
        assert!(s.contains("  '/p/a/'*) :; m '-i' \"$@\" && M=1 ;;\n"));
        assert!(
            s.contains("SIDEKICK_AUTO_REAL=$REAL exec \"$SK\" run --auto -- 'ffmpeg' \"$@\"\n")
        );
        assert!(!s.contains("eval") && !s.contains("sh -c"));
    }

    #[test]
    fn cksum_first_is_a_number() {
        assert!(cksum_first("{}").bytes().all(|b| b.is_ascii_digit()));
    }
}
