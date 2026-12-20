//! `tools [sync] [--json] [<worker>]` and `files [sync] [--json] [<worker>]`.
use crate::node::{Conn, Ctx, REMOTE_ENV};
use crate::{bash_out, die, js, sq};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// One "<name> <version>" line per package under #brew/#cask/#npm/#uv, as bash `INVENTORY`.
pub(crate) const INVENTORY: &str = r##"export PATH=/opt/homebrew/bin:$HOME/.local/bin:$PATH; echo "#brew"; { brew leaves 2>/dev/null | awk "{n=\$1; sub(/.*\//, \"\", n); print \"L\", n, \$1}"; brew list --formula --versions 2>/dev/null; } | awk "\$1==\"L\"{l[\$2]=\$3; next} (\$1 in l){print l[\$1], \$NF}"; echo "#cask"; brew list --cask --versions 2>/dev/null | awk "{print \$1, \$NF}"; echo "#npm"; npm ls -g --depth=0 --parseable --long 2>/dev/null | tail -n +2 | awk -F: "{n=\$2; i=match(n, /@[^@]*\$/); if (i > 1) print substr(n, 1, i-1), substr(n, i+1)}"; echo "#uv"; uv tool list 2>/dev/null | grep -v "^-" | awk "{v=\$2; sub(/^v/, \"\", v); print \$1, v}""##;

pub(crate) fn ssh_out(conn: &Conn, remote: &str) -> String {
    conn.ssh(remote)
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// `grep -oE '[0-9]+(\.[0-9]+)+' | head -1`
fn first_version(s: &str) -> String {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j < b.len() && b[j] == b'.' {
                let mut k = j;
                let mut segs = 0;
                while k + 1 < b.len() && b[k] == b'.' && b[k + 1].is_ascii_digit() {
                    k += 1;
                    while k < b.len() && b[k].is_ascii_digit() {
                        k += 1;
                    }
                    segs += 1;
                }
                if segs > 0 {
                    return s[i..k].to_string();
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    String::new()
}

fn ver_lt(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Option<Vec<u64>> {
        s.split('.')
            .map(|x| x.parse::<u64>().ok())
            .collect::<Option<Vec<u64>>>()
    };
    match (parse(a), parse(b)) {
        (Some(x), Some(y)) => x < y,
        _ => a < b,
    }
}

/// worker version $2 vs host version $1 (`sort -V`)
fn vcmp(host: &str, worker: &str) -> &'static str {
    if host == worker {
        "same"
    } else if ver_lt(worker, host) {
        "older"
    } else {
        "newer"
    }
}

/// One section (#brew/#cask/#npm/#uv) sorted by name, as bash `section | sort -u -k1,1`.
fn section(inv: &str, k: &str) -> BTreeMap<String, String> {
    let header = format!("#{k}");
    let mut on = false;
    let mut m = BTreeMap::new();
    for l in inv.lines() {
        if l.starts_with('#') {
            on = l == header;
            continue;
        }
        if !on {
            continue;
        }
        let mut it = l.split_whitespace();
        if let Some(n) = it.next() {
            m.entry(n.to_string())
                .or_insert_with(|| it.next().unwrap_or("").to_string());
        }
    }
    m
}

pub(crate) struct Diff {
    pub st: String,
    pub k: String,
    pub n: String,
    pub hv: String,
    pub wv: String,
}

pub(crate) fn array_len(v: &serde_json::Value, key: &str) -> usize {
    crate::conf::at(v, key)
        .and_then(|x| x.as_array())
        .map_or(0, Vec::len)
}

pub(crate) fn tools_versions(ctx: &Ctx) -> usize {
    array_len(&ctx.conf.v, "tools.versions")
}

pub(crate) fn files_count(ctx: &Ctx) -> usize {
    array_len(&ctx.conf.v, "files")
}

/// Difference lines between the host and the worker inventory.
pub(crate) fn tdiff(ctx: &Ctx, conn: &Conn, host: &str, worker: &str) -> Vec<Diff> {
    let ex = ctx.conf.list("tools.exclude");
    let excluded = |n: &str| {
        let base = n.rsplit('/').next().unwrap_or(n);
        ex.iter().any(|x| x == n || x == base)
    };
    let mut out = Vec::new();
    for k in ["brew", "cask", "npm", "uv"] {
        let h = section(host, k);
        let w = section(worker, k);
        for (n, hv) in h {
            if excluded(&n) {
                continue;
            }
            match w.get(&n) {
                None => out.push(Diff {
                    st: "missing".into(),
                    k: k.into(),
                    n,
                    hv,
                    wv: "-".into(),
                }),
                Some(wv) => {
                    let c = vcmp(&hv, wv);
                    if c != "same" {
                        out.push(Diff {
                            st: c.into(),
                            k: k.into(),
                            n,
                            hv,
                            wv: wv.clone(),
                        });
                    }
                }
            }
        }
    }
    for j in 0..tools_versions(ctx) {
        let Some(c) = ctx.conf.get(&format!("tools.versions.{j}.check")) else {
            continue;
        };
        let hv = first_version(&bash_out(&format!("{REMOTE_ENV} {c}")));
        if hv.is_empty() {
            continue;
        }
        let wv = first_version(&ssh_out(conn, &format!("{REMOTE_ENV} {c}")));
        if wv.is_empty() {
            out.push(Diff {
                st: "missing".into(),
                k: "agent".into(),
                n: c,
                hv,
                wv: "-".into(),
            });
        } else {
            let k = vcmp(&hv, &wv);
            if k != "same" {
                out.push(Diff {
                    st: k.into(),
                    k: "agent".into(),
                    n: c,
                    hv,
                    wv,
                });
            }
        }
    }
    out
}

/// U3: what `tools sync` runs for one difference line.
fn tfix(ctx: &Ctx, st: &str, k: &str, n: &str, hv: &str) -> String {
    let q = sq(n);
    match (st, k) {
        ("missing", "brew") => format!("brew install {q};"),
        ("missing", "cask") => format!("brew install --cask {q};"),
        ("older", "brew") => format!("brew upgrade {q};"),
        ("older", "cask") => format!("brew upgrade --cask {q};"),
        (_, "npm") => format!("npm i -g {};", sq(&format!("{n}@{hv}"))),
        (_, "uv") => format!("uv tool install --force {};", sq(&format!("{n}=={hv}"))),
        (_, "agent") => {
            for j in 0..tools_versions(ctx) {
                if ctx
                    .conf
                    .get(&format!("tools.versions.{j}.check"))
                    .as_deref()
                    == Some(n)
                    && let Some(f) = ctx.conf.get(&format!("tools.versions.{j}.fix"))
                {
                    return format!("{};", f.replace("{version}", hv));
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn squeeze_spaces(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c == ' ' {
            if !space {
                out.push(c);
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

fn missing_index(k: &str) -> Option<usize> {
    match k {
        "brew" => Some(0),
        "cask" => Some(1),
        "npm" => Some(2),
        "uv" => Some(3),
        _ => None,
    }
}

pub fn tools(ctx: &Ctx, args: &[String]) -> i32 {
    let mut rest = args;
    let mut sync = false;
    let mut json = false;
    if rest.first().map(String::as_str) == Some("sync") {
        sync = true;
        rest = &rest[1..];
    }
    if rest.first().map(String::as_str) == Some("--json") {
        json = true;
        rest = &rest[1..];
    }
    let list: Vec<usize> = match rest.first() {
        Some(w) => vec![
            ctx.widx(w)
                .unwrap_or_else(|| die(2, &format!("unknown worker: {w}"))),
        ],
        None => (0..ctx.conf.workers.len()).collect(),
    };
    let host = bash_out(INVENTORY);
    let mut out = String::new();
    let mut first = true;
    let mut rc = 0;
    if json {
        out.push_str("{\"workers\":[");
    }
    for i in list {
        let n = ctx.name(i).to_string();
        let conn = match ctx.wstate(i) {
            Ok(c) => c,
            Err(st) => {
                if json {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    out.push_str(&format!(
                        "{{\"name\":{},\"state\":{},\"missing\":null,\"older\":null,\"newer\":null}}",
                        js(&n),
                        js(&st)
                    ));
                } else {
                    out.push_str(&format!("{n}: {st}, skipped\n"));
                }
                continue;
            }
        };
        let state = format!("on {}", conn.path);
        let worker = ssh_out(&conn, INVENTORY);
        let diffs = tdiff(ctx, &conn, &host, &worker);
        if !json {
            out.push_str(&n);
            out.push('\n');
            if diffs.is_empty() {
                out.push_str("  all the same\n");
            }
        }
        let mut miss: [Vec<String>; 4] = Default::default();
        let mut older = Vec::new();
        let mut newer = Vec::new();
        let mut inst = String::new();
        for d in &diffs {
            if json {
                match d.st.as_str() {
                    "missing" => {
                        if let Some(ix) = missing_index(&d.k) {
                            miss[ix].push(d.n.clone());
                        }
                    }
                    "older" => older.push(format!(
                        "{{\"kind\":{},\"name\":{},\"host\":{},\"worker\":{}}}",
                        js(&d.k),
                        js(&d.n),
                        js(&d.hv),
                        js(&d.wv)
                    )),
                    "newer" => newer.push(format!(
                        "{{\"kind\":{},\"name\":{},\"host\":{},\"worker\":{}}}",
                        js(&d.k),
                        js(&d.n),
                        js(&d.hv),
                        js(&d.wv)
                    )),
                    _ => {}
                }
            } else {
                let suffix = if d.wv == "-" {
                    String::new()
                } else {
                    format!("(host {}, worker {})", d.hv, d.wv)
                };
                out.push_str(&format!(
                    "  {:<7} {:<5} {} {}\n",
                    d.st,
                    format!("{}:", d.k),
                    d.n,
                    suffix
                ));
            }
            inst.push(' ');
            inst.push_str(&tfix(ctx, &d.st, &d.k, &d.n, &d.hv));
            if sync && d.st == "newer" && (d.k == "brew" || d.k == "cask") {
                eprintln!(
                    "sidekick: {n}: {} {} is newer on the worker ({} > {}); upgrade this Mac by hand",
                    d.k, d.n, d.wv, d.hv
                );
            }
        }
        if json {
            if !first {
                out.push(',');
            }
            first = false;
            let arr = |v: &[String]| v.iter().map(|x| js(x)).collect::<Vec<_>>().join(",");
            out.push_str(&format!(
                "{{\"name\":{},\"state\":{},\"missing\":{{\"brew\":[{}],\"cask\":[{}],\"npm\":[{}],\"uv\":[{}]}},\"older\":[{}],\"newer\":[{}]}}",
                js(&n),
                js(&state),
                arr(&miss[0]),
                arr(&miss[1]),
                arr(&miss[2]),
                arr(&miss[3]),
                older.join(","),
                newer.join(",")
            ));
        }
        let inst = squeeze_spaces(&inst);
        if sync && !inst.trim().is_empty() {
            let remote = format!("export PATH=/opt/homebrew/bin:$HOME/.local/bin:$PATH; {inst}");
            if let Ok(o) = conn.ssh(&remote).output() {
                out.push_str(&String::from_utf8_lossy(&o.stdout));
                out.push_str(&String::from_utf8_lossy(&o.stderr));
            }
            let w2 = ssh_out(&conn, INVENTORY);
            let left: Vec<String> = tdiff(ctx, &conn, &host, &w2)
                .into_iter()
                .filter(|d| {
                    d.st == "missing"
                        || d.st == "older"
                        || (d.st == "newer" && d.k != "brew" && d.k != "cask")
                })
                .map(|d| format!("{}: {}", d.k, d.n))
                .collect();
            if !left.is_empty() {
                eprintln!(
                    "sidekick: {n}: still differs after sync: {}",
                    left.join(" ") + " "
                );
                rc = 1;
            }
        }
    }
    if json {
        out.push_str("]}\n");
    }
    print!("{out}");
    0.max(rc)
}

struct FileSpec {
    rel: String,
    src: PathBuf,
}

/// R30: files[] entries are `~/<path>` without . or .. parts.
fn file_specs(ctx: &Ctx) -> Result<Vec<FileSpec>, usize> {
    let home = std::env::var("HOME").unwrap_or_default();
    let valid = |r: &str| {
        let Some(rel) = r.strip_prefix("~/") else {
            return false;
        };
        if rel.is_empty() {
            return false;
        }
        let w = format!("/{rel}/");
        !(w.contains("/../") || w.contains("/./") || w.contains("//"))
    };
    let mut out = Vec::new();
    for j in 0..files_count(ctx) {
        let Some(p) = ctx.conf.get(&format!("files.{j}.path")) else {
            return Err(j);
        };
        let s = ctx
            .conf
            .get(&format!("files.{j}.from"))
            .unwrap_or_else(|| p.clone());
        if !valid(&p) || !valid(&s) {
            return Err(j);
        }
        out.push(FileSpec {
            rel: p[2..].to_string(),
            src: PathBuf::from(format!("{home}/{}", &s[2..])),
        });
    }
    Ok(out)
}

fn local_sha(p: &Path) -> String {
    if !p.is_file() {
        return String::new();
    }
    let Ok(f) = File::open(p) else {
        return String::new();
    };
    let o = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(Stdio::from(f))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    o.ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .next()
                .map(str::to_string)
        })
        .unwrap_or_default()
}

fn remote_sha(conn: &Conn, rel: &str) -> String {
    let q = sq(rel);
    ssh_out(
        conn,
        &format!("[ -f ~/{q} ] && shasum -a 256 < ~/{q} | cut -d' ' -f1"),
    )
    .trim()
    .to_string()
}

fn file_state(hs: &str, ws: &str) -> &'static str {
    if hs.is_empty() {
        "no-source"
    } else if hs == ws {
        "same"
    } else if ws.is_empty() {
        "missing"
    } else {
        "differs"
    }
}

/// States of the host's files[] entries on an already reachable worker (doctor).
pub(crate) fn files_states(ctx: &Ctx, conn: &Conn) -> Result<Vec<String>, ()> {
    let specs = file_specs(ctx).map_err(|_| ())?;
    Ok(specs
        .iter()
        .map(|s| {
            let hs = local_sha(&s.src);
            let ws = remote_sha(conn, &s.rel);
            file_state(&hs, &ws).to_string()
        })
        .collect())
}

pub fn files(ctx: &Ctx, args: &[String]) -> i32 {
    let mut rest = args;
    let mut sync = false;
    let mut json = false;
    if rest.first().map(String::as_str) == Some("sync") {
        sync = true;
        rest = &rest[1..];
    }
    if rest.first().map(String::as_str) == Some("--json") {
        json = true;
        rest = &rest[1..];
    }
    let specs = match file_specs(ctx) {
        Ok(s) => s,
        Err(j) => die(
            2,
            &format!("files[{j}]: path and from must be ~/<path> without . or .. parts"),
        ),
    };
    let list: Vec<usize> = match rest.first() {
        Some(w) => vec![
            ctx.widx(w)
                .unwrap_or_else(|| die(2, &format!("unknown worker: {w}"))),
        ],
        None => (0..ctx.conf.workers.len()).collect(),
    };
    let mut out = String::new();
    let mut first = true;
    if json {
        out.push_str("{\"workers\":[");
    }
    for i in list {
        let n = ctx.name(i).to_string();
        let conn = match ctx.wstate(i) {
            Ok(c) => c,
            Err(st) => {
                if json {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    out.push_str(&format!(
                        "{{\"name\":{},\"state\":{},\"files\":null}}",
                        js(&n),
                        js(&st)
                    ));
                } else {
                    out.push_str(&format!("{n}: {st}, skipped\n"));
                }
                continue;
            }
        };
        let state = format!("on {}", conn.path);
        if !json {
            out.push_str(&n);
            out.push('\n');
        }
        let mut rows = Vec::new();
        for s in &specs {
            let q = sq(&s.rel);
            let hs = local_sha(&s.src);
            let mut ws = remote_sha(&conn, &s.rel);
            let mut st = file_state(&hs, &ws).to_string();
            if sync && (st == "missing" || st == "differs") {
                if let Ok(f) = File::open(&s.src) {
                    let remote = format!(
                        "f=~/{q}; umask 077; mkdir -p \"$(dirname \"$f\")\" && {{ [ ! -f \"$f\" ] || {{ cp \"$f\" \"$f.sidekick-bak\" && chmod 600 \"$f.sidekick-bak\"; }}; }} && cat > \"$f.sidekick-tmp\" && chmod 600 \"$f.sidekick-tmp\" && mv -f \"$f.sidekick-tmp\" \"$f\""
                    );
                    let _ = conn
                        .ssh(&remote)
                        .stdin(Stdio::from(f))
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                ws = remote_sha(&conn, &s.rel);
                if hs == ws {
                    st = "synced".into();
                }
            }
            if json {
                rows.push(format!(
                    "{{\"path\":{},\"state\":{}}}",
                    js(&format!("~/{}", s.rel)),
                    js(&st)
                ));
            } else {
                out.push_str(&format!("  {:<9} ~/{}\n", st, s.rel));
            }
        }
        if json {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str(&format!(
                "{{\"name\":{},\"state\":{},\"files\":[{}]}}",
                js(&n),
                js(&state),
                rows.join(",")
            ));
        }
    }
    if json {
        out.push_str("]}\n");
    }
    print!("{out}");
    0
}
