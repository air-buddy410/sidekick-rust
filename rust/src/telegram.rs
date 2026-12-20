//! `telegram set|link|test`: bot token from stdin into the Keychain, chat id in config, one test message (T13).
use crate::node::{Ctx, conf_paths};
use crate::{config::save_valid, die};
use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

const KC: &str = "io.github.sidekick";

fn tg_api() -> String {
    match std::env::var("SIDEKICK_TELEGRAM_API") {
        Ok(v) if !v.is_empty() => v,
        _ => "https://api.telegram.org".into(),
    }
}

/// curl config quoting: backslash then double quote.
fn cq(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn tg(token: &str, method: &str, extra: &[String]) -> String {
    let url = format!("{}/bot{token}/{method}", tg_api());
    let mut input = format!("url = {}\n", cq(&url));
    for l in extra {
        input.push_str(l);
        input.push('\n');
    }
    let mut c = match Command::new("curl")
        .args(["-sS", "-m", "10", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    if let Some(mut stdin) = c.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    c.wait_with_output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn tg_ok(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("ok").and_then(Value::as_bool))
        == Some(true)
}

fn kc_get() -> Option<String> {
    let o = Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            KC,
            "-a",
            "telegram-bot-token",
            "-w",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&o.stdout);
    Some(s.trim_end_matches('\n').to_string())
}

fn kc_put(tok: &str) -> bool {
    let input = format!("add-generic-password -U -s {KC} -a telegram-bot-token -w {tok}\n");
    let mut c = match Command::new("security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = c.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    c.wait().is_ok_and(|s| s.success())
}

/// One line from stdin; a terminal gets the prompt on stderr first.
fn read_secret(prompt: &str) -> String {
    // SAFETY: isatty only reads the descriptor's terminal flag.
    let tty = unsafe { libc::isatty(0) } == 1;
    if tty {
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
    }
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    s.split('\n').next().unwrap_or("").to_string()
}

fn json_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "null".into(),
        Some(x) => x.to_string(),
    }
}

fn tg_send(token: &str, chat: &str, file: &str) -> bool {
    let body = tg(
        token,
        "sendMessage",
        &[
            format!("data = {}", cq(&format!("chat_id={chat}"))),
            format!("data-urlencode = {}", cq(&format!("text@{file}"))),
        ],
    );
    tg_ok(&body)
}

fn hostname() -> String {
    let o = Command::new("scutil")
        .args(["--get", "ComputerName"])
        .stderr(Stdio::null())
        .output();
    if let Ok(o) = o
        && o.status.success()
    {
        return String::from_utf8_lossy(&o.stdout)
            .trim_end_matches('\n')
            .to_string();
    }
    Command::new("hostname")
        .arg("-s")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn valid_token(t: &str) -> bool {
    let Some((digits, rest)) = t.split_once(':') else {
        return false;
    };
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn telegram(ctx: &Ctx, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("set") => {
            let tok = read_secret("Bot token from @BotFather: ");
            if !valid_token(&tok) {
                die(2, "that is not a bot token (digits:letters)");
            }
            let r = tg(&tok, "getMe", &[]);
            if !tg_ok(&r) {
                die(2, "Telegram rejected the token");
            }
            if !(kc_put(&tok) && kc_get().as_deref() == Some(tok.as_str())) {
                die(1, "cannot save the token in the Keychain");
            }
            let username = serde_json::from_str::<Value>(&r)
                .ok()
                .and_then(|v| v.pointer("/result/username").cloned())
                .map(|v| json_text(Some(&v)))
                .unwrap_or_else(|| "null".into());
            println!("saved. Send any message to @{username}, then run: sidekick telegram link");
            0
        }
        Some("link") => {
            let Some(tok) = kc_get() else {
                die(1, "no token yet: sidekick telegram set");
            };
            let r = tg(&tok, "getUpdates", &[]);
            let id = serde_json::from_str::<Value>(&r)
                .ok()
                .and_then(|v| {
                    let arr = v.get("result")?.as_array()?;
                    for e in arr {
                        let msg = match e.get("message") {
                            Some(m) if super::truthy(m) => Some(m),
                            _ => e.get("edited_message"),
                        };
                        let Some(msg) = msg else { continue };
                        let Some(chat) = msg.get("chat") else {
                            continue;
                        };
                        if chat.get("type").and_then(Value::as_str) != Some("private") {
                            continue;
                        }
                        let cid = chat.get("id")?;
                        let s = match cid {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            _ => continue,
                        };
                        return Some(s);
                    }
                    None
                })
                .unwrap_or_default();
            if !all_digits(&id) {
                die(
                    1,
                    "no private message to the bot yet; send it one, then run this again",
                );
            }
            let (_, path) = conf_paths();
            let mut conf: Value = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_else(|| Value::Object(Default::default()));
            let ok = if let Some(o) = conf.as_object_mut() {
                match o.get_mut("telegram") {
                    Some(Value::Object(t)) => {
                        t.insert("chatId".into(), Value::String(id.clone()));
                        true
                    }
                    _ => {
                        let mut t = serde_json::Map::new();
                        t.insert("chatId".into(), Value::String(id.clone()));
                        o.insert("telegram".into(), Value::Object(t));
                        true
                    }
                }
            } else {
                false
            };
            if !ok || save_valid(&path, &conf.to_string(), true).is_err() {
                die(1, "cannot save telegram.chatId");
            }
            println!("linked chat {id}");
            0
        }
        Some("test") => {
            let Some(tok) = kc_get() else {
                die(1, "no token yet: sidekick telegram set");
            };
            let Some(chat) = ctx.conf.get("telegram.chatId") else {
                die(1, "no chat yet: sidekick telegram link");
            };
            let lang = ctx.conf.get("telegram.lang").unwrap_or_else(|| "en".into());
            let label = if lang == "id" {
                "Pesan uji Sidekick dari"
            } else {
                "Sidekick test message from"
            };
            let f = std::env::temp_dir().join(format!("sidekick-tg-{}.txt", std::process::id()));
            let _ = std::fs::write(&f, format!("{label} {}\n", hostname()));
            let ok = tg_send(&tok, &chat, &f.to_string_lossy());
            let _ = std::fs::remove_file(&f);
            if !ok {
                die(1, "sending failed (no network, or the bot was blocked)");
            }
            0
        }
        _ => crate::usage(),
    }
}
