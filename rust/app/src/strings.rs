//! `t()`: the app's strings from the bundled `Localizable.xcstrings` (JSON), English key = English text.
use serde_json::{Map, Value};
use std::fmt::Display;
use std::path::Path;
use std::sync::OnceLock;

pub struct Catalog {
    strings: Map<String, Value>,
    lang: String,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

impl Catalog {
    /// A missing or unreadable file gives an empty catalog: every string shows its English key.
    pub fn load(path: &Path, lang: &str) -> Catalog {
        let strings = std::fs::read(path)
            .ok()
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
            .and_then(|v| v.get("strings")?.as_object().cloned())
            .unwrap_or_default();
        Catalog {
            strings,
            lang: lang.to_string(),
        }
    }

    pub fn tf(&self, key: &str, args: &[&dyn Display]) -> String {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let unit = self
            .strings
            .get(key)
            .and_then(|e| e["localizations"].get(&self.lang));
        let tpl = unit.and_then(|u| {
            u["stringUnit"]["value"].as_str().or_else(|| {
                // plural variations pick by the first integer argument of the key (`%lld`)
                let n = segs(key).into_iter().find_map(|s| match s {
                    Seg::Arg(i, 'd') => args.get(i)?.parse::<i64>().ok(),
                    _ => None,
                });
                let p = &u["variations"]["plural"];
                p[if n == Some(1) { "one" } else { "other" }]["stringUnit"]["value"].as_str()
            })
        });
        format(tpl.unwrap_or(key), &args)
    }
}

/// Startup only: the catalog of the bundle in the user's language. Later calls are ignored.
pub fn init(c: Catalog) {
    let _ = CATALOG.set(c);
}

/// Without `init` (unit tests) every string is its English key.
pub fn tf(key: &str, args: &[&dyn Display]) -> String {
    match CATALOG.get() {
        Some(c) => c.tf(key, args),
        None => format(key, &args.iter().map(|a| a.to_string()).collect::<Vec<_>>()),
    }
}

pub fn t(key: &str) -> String {
    tf(key, &[])
}

/// "en" or "id", as picked at startup.
pub fn lang() -> &'static str {
    CATALOG.get().map_or("en", |c| c.lang.as_str())
}

/// The bundle has en and id: the first of the user's languages that is one of them wins, like
/// `Bundle.preferredLocalizations`; none = en.
pub fn pick_lang<S: AsRef<str>>(preferred: &[S]) -> &'static str {
    for l in preferred {
        let l = l.as_ref();
        if l == "id" || l.starts_with("id-") || l.starts_with("id_") {
            return "id";
        }
        if l == "en" || l.starts_with("en-") || l.starts_with("en_") {
            return "en";
        }
    }
    "en"
}

enum Seg<'a> {
    Lit(&'a str),
    /// argument index, conversion ('@' object, 'd' integer, 'f' float)
    Arg(usize, char),
}

/// printf-style pieces of a catalog string: `%@`, `%lld`, positional `%2$@`, `%%`.
fn segs(s: &str) -> Vec<Seg<'_>> {
    let (b, mut out, mut lit, mut next, mut i) = (s.as_bytes(), Vec::new(), 0, 0, 0);
    while i < b.len() {
        if b[i] != b'%' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if b.get(j) == Some(&b'%') {
            out.push(Seg::Lit(&s[lit..j]));
            i = j + 1;
            lit = i;
            continue;
        }
        let digits = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        let pos = if j > digits && b.get(j) == Some(&b'$') {
            let n: usize = s[digits..j].parse().unwrap_or(1);
            j += 1;
            Some(n.saturating_sub(1))
        } else {
            j = digits;
            None
        };
        while matches!(b.get(j), Some(b'l' | b'h' | b'q')) {
            j += 1;
        }
        let conv = match b.get(j) {
            Some(b'@' | b's') => '@',
            Some(b'd' | b'i' | b'u') => 'd',
            Some(b'f') => 'f',
            _ => {
                i += 1;
                continue;
            }
        };
        out.push(Seg::Lit(&s[lit..i]));
        out.push(Seg::Arg(
            pos.unwrap_or_else(|| {
                next += 1;
                next - 1
            }),
            conv,
        ));
        i = j + 1;
        lit = i;
    }
    out.push(Seg::Lit(&s[lit..]));
    out
}

fn format(tpl: &str, args: &[String]) -> String {
    segs(tpl)
        .into_iter()
        .map(|s| match s {
            Seg::Lit(l) => l,
            Seg::Arg(i, _) => args.get(i).map_or("", String::as_str),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(lang: &str) -> Catalog {
        Catalog::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("Resources/Localizable.xcstrings"),
            lang,
        )
    }

    #[test]
    fn english_and_indonesian_from_the_bundled_catalog() {
        let (en, id) = (cat("en"), cat("id"));
        assert_eq!(en.tf("Quit", &[]), "Quit");
        assert_eq!(id.tf("Quit", &[]), "Keluar");
        assert_eq!(id.tf("Checked %@", &[&"14:30"]), "Dicek 14:30");
        assert_eq!(id.tf("Not in the catalog", &[]), "Not in the catalog");
    }

    #[test]
    fn positional_arguments_and_plurals() {
        let (en, id) = (cat("en"), cat("id"));
        // en has its own "%1$lld h %2$lld min" value; id keeps the plain order
        assert_eq!(en.tf("%lld h %lld min", &[&3, &5]), "3 h 5 min");
        assert_eq!(id.tf("%lld h %lld min", &[&3, &5]), "3 j 5 mnt");
        assert_eq!(en.tf("%@ · lost %@", &[&"LAN", &"9:41"]), "LAN · lost 9:41");
        // the count is the %lld argument, not the first one
        let a11y = "Sidekick, %@, %lld jobs";
        assert_eq!(
            en.tf(a11y, &[&"all normal", &1]),
            "Sidekick, all normal, 1 job"
        );
        assert_eq!(en.tf(a11y, &[&"1", &2]), "Sidekick, 1, 2 jobs");
        assert_eq!(
            id.tf(a11y, &[&"semua normal", &2]),
            "Sidekick, semua normal, 2 job"
        );
        assert_eq!(format("100%% · %@", &["x".into()]), "100% · x");
    }

    #[test]
    fn missing_catalog_shows_keys_and_language_pick_follows_the_list() {
        let c = Catalog::load(Path::new("/nonexistent/Localizable.xcstrings"), "id");
        assert_eq!(c.tf("Quit", &[]), "Quit");
        assert_eq!(pick_lang(&["id-ID", "en-US"]), "id");
        assert_eq!(pick_lang(&["fr-FR", "en-ID", "id"]), "en");
        assert_eq!(pick_lang(&["fr-FR"]), "en");
        assert_eq!(pick_lang::<&str>(&[]), "en");
    }
}
