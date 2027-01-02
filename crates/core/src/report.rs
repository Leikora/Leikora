use crate::{http::J, platforms::Ctx, sys};
use serde_json::Value;
use std::{io::Write, path::Path};

const LOG: &str = "fehler.log";

pub fn note(dir: &Path, text: &str) {
    let p = dir.join(LOG);
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 80_000) {
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let half = old.char_indices().map(|c| c.0).find(|i| *i > old.len() / 2).unwrap_or(0);
        let _ = std::fs::write(&p, old[half..].split_once('\n').map_or("", |x| x.1));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{} {}", stamp(sys::now()), veil(&text.replace(['\r', '\n'], " ").chars().take(600).collect::<String>(), &[]));
    }
}
fn stamp(t: i64) -> String {
    let (y, m, d) = sys::date(t.div_euclid(86400));
    let s = t.rem_euclid(86400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

pub fn veil(text: &str, names: &[String]) -> String {
    let mut t = text.to_string();
    for (lead, sep) in [("\\users\\", '\\'), ("/users/", '/'), ("/home/", '/'), ("\\\\users\\\\", '\\')] {
        let mut from = 0;
        while let Some(i) = t.to_ascii_lowercase().get(from..).and_then(|l| l.find(lead)) {
            let a = from + i + lead.len();
            let b = t[a..].find([sep, '"', '\n']).map_or(t.len(), |n| a + n);
            t.replace_range(a..b, "<name>");
            from = a + 6
        }
    }
    for n in names.iter().filter(|n| n.chars().count() > 2) {
        t = t.replace(n.as_str(), "<name>")
    }
    let part = |c: char| c.is_alphanumeric() || "._%+@-=~".contains(c);
    let mut out = String::new();
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String| {
        let (digits, letters) = (w.chars().filter(char::is_ascii_digit).count(), w.chars().filter(|c| c.is_alphabetic()).count());
        out.push_str(match () {
            _ if w.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')) => "<mail>",
            _ if w.len() >= 24 && digits > 2 && letters > 2 => "<geheim>",
            _ if digits >= 7 && letters == 0 && !w.contains('-') => "<nr>",
            _ => w,
        });
        w.clear()
    };
    let mut query = false;
    for c in t.chars() {
        if query {
            if c.is_whitespace() || "\"')>".contains(c) {
                query = false
            } else {
                continue;
            }
        }
        if part(c) {
            word.push(c);
            continue;
        }
        let url = c == '?' && !word.is_empty() && out.rsplit(char::is_whitespace).next().is_some_and(|w| w.contains("://"));
        flush(&mut word, &mut out);
        if url {
            query = true;
            out.push_str("?…");
            continue;
        }
        out.push(c)
    }
    flush(&mut word, &mut out);
    out
}

fn tail(p: &Path, lines: usize) -> String {
    let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let l: Vec<&str> = t.lines().collect();
    l[l.len().saturating_sub(lines)..].join("\n")
}

pub fn build(ctx: &Ctx, dir: &Path, platforms: &Value, settings: &Value, a: &Value) -> String {
    let mut names: Vec<String> = ["USERNAME", "COMPUTERNAME", "USER"].iter().filter_map(|k| std::env::var(k).ok()).collect();
    names.push(settings.s("/profile_name"));
    names.extend(ctx.db.cached_all("who").unwrap_or_default().iter().map(|c| c.1.s("/name")));
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut o = format!(
        "{} {}\nWindows: {}\nFenster: {}\nInstalliert: {}\n",
        crate::APP_NAME,
        env!("CARGO_PKG_VERSION"),
        sys::windows(),
        a.s("/ua"),
        if sys::packaged().is_some() { "Microsoft Store".to_string() } else { sys::installed().to_string() }
    );
    let region = ctx.region();
    o += &format!("Sprache: {}, Land: {}, Währung: {}\nErstellt: {}\n\n## Plattformen\n", region.2, region.0, region.1, stamp(sys::now()));
    for p in
        platforms.as_array().into_iter().flatten().filter(|p| p["connected"] == true || p["installed"].as_u64() > Some(0) || !p.s("/status/error").is_empty())
    {
        let st = &p["status"];
        o += &format!(
            "{}: {}{}{}\n",
            p.s("/id"),
            if p["connected"] == true { "verbunden" } else { "nicht verbunden" },
            st["at"].as_i64().map(|t| format!(", abgeglichen {}", stamp(t))).unwrap_or_default(),
            Some(st.s("/error")).filter(|e| !e.is_empty()).map(|e| format!(", Fehler: {e}")).unwrap_or_default()
        );
    }
    let mut part = |t: &str, file: &str, n: usize| {
        let l = tail(&dir.join(file), n);
        o += &format!("\n## {t}\n{}\n", if l.is_empty() { "keine" } else { &l });
    };
    part("Letzte Fehler", LOG, 60);
    part("Anmeldefenster", "anmeldung.log", 40);
    if dir.join("kauf-diagnose.txt").is_file() {
        part("Kauf-Diagnose", "kauf-diagnose.txt", 80)
    }
    veil(&o, &names)
}

#[test]
fn nichts_persoenliches() {
    let v = |t: &str| veil(t, &["Lasse".into()]);
    assert_eq!(v("C:\\Users\\Benjamin Müller\\AppData\\x.db fehlt"), "C:\\Users\\<name>\\AppData\\x.db fehlt");
    assert_eq!(v("a.b+c@web.de und Lasse"), "<mail> und <name>");
    assert_eq!(v("Token eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9abc123 weg"), "Token <geheim> weg");
    assert_eq!(v("https://x.de/a?code=123&s=abc antwortet mit 403"), "https://x.de/a?… antwortet mit 403");
    assert_eq!(v("76561198000000001 in 2026-12-28 22:49, HTTP 404?"), "<nr> in 2026-12-28 22:49, HTTP 404?");
    assert_eq!(v("Leikora 0.7.0, Fehler: Der Steam-Verlauf-ist-ungewöhnlich-lang"), "Leikora 0.7.0, Fehler: Der Steam-Verlauf-ist-ungewöhnlich-lang");
}
