//! `usage [--json]`: 9router requests and tokens since local midnight, per provider and model (R36 U10).
use crate::node::Ctx;
use crate::{day0, iso, sql_json};
use serde_json::{Map, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn fmt_k(v: f64) -> String {
    if v >= 1e6 {
        format!("{}M", fmt_num((v / 1e5).round() / 10.0))
    } else if v >= 1e3 {
        format!("{}k", fmt_num((v / 1e2).round() / 10.0))
    } else {
        fmt_num(v)
    }
}

fn num_of(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "-".into(),
        Some(x) => x.to_string(),
    }
}

pub fn usage(_ctx: &Ctx, args: &[String]) -> i32 {
    let json = match args.first().map(String::as_str) {
        None | Some("") => false,
        Some("--json") => true,
        _ => crate::usage(),
    };
    let home = std::env::var("HOME").unwrap_or_default();
    let db = format!("{home}/.9router/db/data.sqlite");
    if !std::path::Path::new(&db).is_file() {
        eprintln!("9router database not found: {db}");
        return 1;
    }
    let d0 = day0();
    let since = iso(d0);
    let cutoff = Command::new("date")
        .args(["-u", "-r", &d0.to_string(), "+%Y-%m-%dT%H:%M:%S.000Z"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let sql = format!(
        "select provider, model, count(*) requests, sum(c) cached, sum(coalesce(promptTokens, 0)) - sum(c) input,
      sum(coalesce(completionTokens, 0)) output
    from (select *, coalesce(case when json_valid(tokens) then json_extract(tokens, '$.cached_tokens') end, 0) c
          from usageHistory where timestamp >= '{cutoff}')
    group by provider, model order by requests desc"
    );
    let rows = match sql_json(&db, &sql, None) {
        Ok(Value::Array(a)) => a,
        Ok(_) => vec![],
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mapped: Vec<Value> = rows
        .iter()
        .filter_map(Value::as_object)
        .map(|r| {
            let mut m = Map::new();
            for k in ["provider", "model", "requests", "input", "cached", "output"] {
                m.insert(k.into(), r.get(k).cloned().unwrap_or(Value::Null));
            }
            Value::Object(m)
        })
        .collect();
    if json {
        let mut m = Map::new();
        m.insert("since".into(), Value::String(since));
        m.insert("rows".into(), Value::Array(mapped));
        println!("{}", Value::Object(m));
        return 0;
    }
    let mut lines: Vec<String> = vec!["PROVIDER\tMODEL\tREQUESTS\tINPUT\tCACHED\tOUTPUT".into()];
    let (mut tr, mut ti, mut tc, mut to) = (0.0, 0.0, 0.0, 0.0);
    for r in &mapped {
        let o = r.as_object().unwrap_or_else(|| unreachable!());
        let num = |k: &str| num_of(o.get(k));
        let (req, inp, cac, out) = (num("requests"), num("input"), num("cached"), num("output"));
        tr += req;
        ti += inp;
        tc += cac;
        to += out;
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            text_of(o.get("provider")),
            text_of(o.get("model")),
            fmt_num(req),
            fmt_k(inp),
            fmt_k(cac),
            fmt_k(out)
        ));
    }
    lines.push(format!(
        "total\t \t{}\t{}\t{}\t{}",
        fmt_num(tr),
        fmt_k(ti),
        fmt_k(tc),
        fmt_k(to)
    ));
    println!("9router usage since {since}");
    let child = Command::new("column")
        .args(["-t", "-s", "\t"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    if let Ok(mut c) = child {
        if let Some(mut stdin) = c.stdin.take() {
            let _ = stdin.write_all((lines.join("\n") + "\n").as_bytes());
        }
        if let Ok(o) = c.wait_with_output()
            && o.status.success()
        {
            print!("{}", String::from_utf8_lossy(&o.stdout));
            return 0;
        }
    }
    for l in lines {
        println!("{}", l.replace('\t', "  "));
    }
    0
}
