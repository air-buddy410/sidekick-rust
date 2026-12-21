//! Board (BSD §6.4, §8.2, §9.3): `state/board.json` or `sidekick board --json`.
use crate::model::serde_ts;
use crate::quota::Quota;
use crate::strings::{t, tf};
use serde::Deserialize;

pub const STATES: [&str; 4] = ["decide", "working", "done", "stuck"];

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Host {
    pub title: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Source {
    pub name: String,
    pub ok: bool,
    pub error: Option<String>,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub source: String,
    pub harness: String,
    pub agent: Option<String>,
    pub machine: Option<String>,
    pub title: Option<String>,
    pub state: String,
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub reason: Option<String>,
    pub exit: Option<i64>,
    pub open: Option<Vec<String>>,
    pub ask: Option<String>,
    pub answered: Option<bool>,
    pub actions: Option<Vec<String>>,
    pub stale: Option<bool>,
    pub chat: Option<String>,
}

impl Card {
    pub fn acts(&self) -> &[String] {
        self.actions.as_deref().unwrap_or(&[])
    }
    /// Answer or Resume, never both (BSD 8.2).
    pub fn main(&self) -> Option<&'static str> {
        let a = self.acts();
        if a.iter().any(|x| x == "answer") {
            Some("answer")
        } else if a.iter().any(|x| x == "resume") {
            Some("resume")
        } else {
            None
        }
    }
    /// Only a t.me link opens: board.json is a file on disk, not trusted (R52).
    pub fn chat_url(&self) -> Option<&str> {
        self.chat
            .as_deref()
            .filter(|c| c.starts_with("https://t.me/"))
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WorkerEntry {
    pub name: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub up: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct UsageRow {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub requests: Option<i64>,
    pub input: Option<i64>,
    pub cached: Option<i64>,
    pub output: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Usage {
    #[serde(default, deserialize_with = "serde_ts::opt")]
    pub since: Option<i64>,
    pub rows: Option<Vec<UsageRow>>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    #[serde(deserialize_with = "serde_ts::req")]
    pub ts: i64,
    pub host: Option<Host>,
    pub sources: Vec<Source>,
    pub cards: Vec<Card>,
    pub workers: Option<Vec<WorkerEntry>>,
    pub usage: Option<Usage>,
    pub quota: Option<Quota>,
    pub stale_days: Option<i64>,
    pub hermes: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dev {
    Mini,
    Laptop,
    Studio,
}

impl Dev {
    pub fn from_kind(kind: Option<&str>) -> Dev {
        let k = kind.unwrap_or("").to_lowercase();
        if k.contains("studio") {
            Dev::Studio
        } else if k.contains("mini") {
            Dev::Mini
        } else {
            Dev::Laptop
        }
    }
}

impl Board {
    pub fn decode(d: &[u8]) -> Result<Board, String> {
        serde_json::from_slice(d).map_err(|e| e.to_string())
    }

    /// Decide oldest first (U9), the rest newest first; the CLI already sorts, the app does not rely on it.
    pub fn cards(&self, state: &str) -> Vec<&Card> {
        let mut c: Vec<&Card> = self.cards.iter().filter(|c| c.state == state).collect();
        if state == "decide" {
            c.sort_by_key(|c| c.since.unwrap_or(self.ts));
        } else {
            c.sort_by_key(|c| std::cmp::Reverse(c.since.unwrap_or(self.ts)));
        }
        c
    }

    pub fn title(&self, m: Option<&str>) -> String {
        match m {
            None | Some("host") => self
                .host
                .as_ref()
                .and_then(|h| h.title.clone())
                .unwrap_or_else(|| t("Host")),
            Some(m) => self
                .workers
                .as_ref()
                .and_then(|ws| ws.iter().find(|w| w.name == m))
                .and_then(|w| w.title.clone())
                .unwrap_or_else(|| m.to_string()),
        }
    }

    pub fn dev(&self, m: Option<&str>) -> Dev {
        let kind = match m {
            None | Some("host") => self
                .host
                .as_ref()
                .and_then(|h| h.kind.clone())
                .unwrap_or_else(|| "mini".into()),
            Some(m) => self
                .workers
                .as_ref()
                .and_then(|ws| ws.iter().find(|w| w.name == m))
                .and_then(|w| w.kind.clone())
                .unwrap_or_else(|| m.to_string()),
        };
        Dev::from_kind(Some(&kind))
    }

    pub fn off(&self, m: Option<&str>) -> bool {
        let Some(m) = m else { return false };
        self.workers
            .as_ref()
            .and_then(|ws| ws.iter().find(|w| w.name == m))
            .is_some_and(|w| w.up.as_deref() == Some("off"))
    }

    /// Sources = adaptors that read fine (DBD §8); 9router is not a source.
    pub fn sources_read(&self) -> usize {
        self.sources.iter().filter(|s| s.ok).count()
    }

    pub fn stale_days(&self) -> i64 {
        self.stale_days.unwrap_or(7)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

/// D-15: what one `sidekick board <action>` result means to the owner (R51).
pub fn action_note(r: &str, a: &str, agent: &str) -> Note {
    let n = |text: String, tone: Tone| Note { text, tone };
    if let Some(e) = r.strip_prefix("error:") {
        return n(e.to_string(), Tone::Fail);
    }
    match r {
        "ready" => {
            if a == "answer" {
                n(tf("Answer sent. %@ can continue.", &[&agent]), Tone::Ok)
            } else {
                n(tf("Resumed. %@ can continue.", &[&agent]), Tone::Ok)
            }
        }
        "todo" => n(t("Answer saved. The task waits for its parent."), Tone::Ok),
        "closed" => n(t("Card closed. The task is archived in Hermes."), Tone::Ok),
        "partial" => n(
            t("Answer saved, task still blocked. Press Resume."),
            Tone::Warn,
        ),
        "changed" => n(
            t("This task changed elsewhere. Board refreshed."),
            Tone::Warn,
        ),
        "children" => n(t("Can't close: child tasks still wait."), Tone::Fail),
        "no-hermes" => n(t("Actions off: Hermes CLI not found."), Tone::Fail),
        _ => {
            if a == "answer" {
                n(
                    t("Not sent · exit 1. Your answer is still here."),
                    Tone::Fail,
                )
            } else {
                n(tf("Failed · exit %lld", &[&1]), Tone::Fail)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    use crate::model::{fmt_days, fmt_tokens, fmt_wait, wrap_at_last_dot};

    #[test]
    fn board_demo_decodes_columns_sources_and_titles() {
        let bd = Demo::board().unwrap();
        let counts: Vec<usize> = STATES.iter().map(|s| bd.cards(s).len()).collect();
        assert_eq!(counts, [2, 5, 12, 3]);
        assert_eq!(bd.sources_read(), 8);
        let agents: Vec<&str> = bd
            .cards("decide")
            .iter()
            .filter_map(|c| c.agent.as_deref())
            .collect();
        assert_eq!(agents, ["reviewer", "frontend"]);
        assert_eq!(
            bd.cards("done").first().and_then(|c| c.agent.as_deref()),
            Some("reviewer")
        );
        assert_eq!(bd.cards("stuck").first().and_then(|c| c.exit), Some(1));
        assert_eq!(bd.title(Some("host")), "Mac mini");
        assert_eq!(bd.title(Some("mac-studio")), "Mac Studio");
        assert!(bd.off(Some("macbook-air")));
        assert_eq!(bd.dev(Some("macbook-pro")), Dev::Laptop);
        assert_eq!(bd.dev(Some("host")), Dev::Mini);
        assert_eq!(
            bd.usage
                .as_ref()
                .and_then(|u| u.rows.as_ref())
                .map(|r| r.len()),
            Some(3)
        );
        assert_eq!(fmt_wait(3 * 3600 + 10 * 60), "3 h 10 min");
        assert_eq!(fmt_wait(24 * 60), "24 min");
        assert!(fmt_tokens(Some(1_240_000)).starts_with('1'));
        assert_eq!(fmt_tokens(Some(0)), "0");
        let bad = Board::decode(
            br#"{"ts":"2026-11-29T14:32:00+08:00","sources":[],"cards":[],"usage":{"since":null,"rows":null,"error":"x"}}"#,
        )
        .unwrap();
        assert!(bad.usage.is_some());
        assert!(bad.usage.as_ref().unwrap().rows.is_none());
        assert!(bad.workers.is_none());
    }

    #[test]
    fn board_card_fields_chat_url_only_tme_and_action_notes() {
        let bd = Demo::board().unwrap();
        let ca = bd
            .cards
            .iter()
            .find(|c| c.id == "hermes-kanban:t_ex01")
            .unwrap();
        let cs = bd
            .cards
            .iter()
            .find(|c| c.id == "hermes-kanban:t_ex04")
            .unwrap();
        assert_eq!(ca.main(), Some("answer"));
        assert!(ca.chat_url().is_some());
        assert_eq!(ca.stale, Some(false));
        assert_eq!(cs.main(), Some("resume"));
        assert_eq!(cs.stale, Some(true));
        assert_eq!(bd.stale_days(), 7);
        let mut cx = ca.clone();
        cx.chat = Some("file:///etc/passwd".into());
        assert!(cx.chat_url().is_none());
        assert!(
            bd.cards("working")
                .iter()
                .all(|c| c.main().is_none() && c.acts().is_empty())
        );

        assert_eq!(action_note("ready", "answer", "x").tone, Tone::Ok);
        assert_eq!(action_note("partial", "answer", "x").tone, Tone::Warn);
        assert_eq!(action_note("children", "close", "x").tone, Tone::Fail);
        assert_eq!(action_note("error:boom", "close", "x").text, "boom");
        assert_eq!(
            action_note("partial", "answer", "x").text,
            t("Answer saved, task still blocked. Press Resume.")
        );
        assert_eq!(fmt_days(9 * 86400 + 5), "9 days");
        assert_eq!(fmt_days(10), "1 day");
        assert_eq!(
            wrap_at_last_dot("2 of 2 jobs · full · 3 waiting"),
            "2 of 2 jobs · full\n3 waiting"
        );
        assert_eq!(wrap_at_last_dot("No jobs"), "No jobs");
    }
}
