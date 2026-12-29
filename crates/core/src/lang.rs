use serde_json::{Map, Value};
use std::{collections::HashMap, sync::OnceLock};

const FILES: [(&str, &str); 15] = [
    ("fr", include_str!("../lang/fr.json")),
    ("es", include_str!("../lang/es.json")),
    ("it", include_str!("../lang/it.json")),
    ("pt", include_str!("../lang/pt.json")),
    ("pl", include_str!("../lang/pl.json")),
    ("nl", include_str!("../lang/nl.json")),
    ("cs", include_str!("../lang/cs.json")),
    ("tr", include_str!("../lang/tr.json")),
    ("ru", include_str!("../lang/ru.json")),
    ("uk", include_str!("../lang/uk.json")),
    ("ja", include_str!("../lang/ja.json")),
    ("ko", include_str!("../lang/ko.json")),
    ("zh", include_str!("../lang/zh.json")),
    ("ar", include_str!("../lang/ar.json")),
    ("he", include_str!("../lang/he.json")),
];

pub fn known(lang: &str) -> bool {
    ["de", "en"].contains(&lang) || FILES.iter().any(|f| f.0 == lang)
}
pub fn table(lang: &str) -> Option<&'static Map<String, Value>> {
    static ALL: OnceLock<HashMap<&'static str, Map<String, Value>>> = OnceLock::new();
    ALL.get_or_init(|| FILES.iter().map(|(l, t)| (*l, serde_json::from_str(t).unwrap_or_default())).collect()).get(lang)
}
pub fn say(lang: &str, en: &'static str, de: &'static str) -> &'static str {
    if lang == "de" {
        return de;
    }
    table(lang).and_then(|t| t.get(en)?.as_str()).unwrap_or(en)
}
pub fn system() -> (String, String) {
    let (lang, land) = crate::sys::locale();
    fit(&lang, &land)
}
fn fit(lang: &str, land: &str) -> (String, String) {
    let lang = lang.split(['-', '_']).next().unwrap_or("").to_lowercase();
    (if known(&lang) { lang } else { "en".into() }, if crate::world::known(land) { land.into() } else { "US".into() })
}

#[test]
fn systemsprache() {
    for (l, c, want) in [
        ("de-DE", "DE", ("de", "DE")),
        ("pt-PT", "PT", ("pt", "PT")),
        ("zh-Hans-CN", "CN", ("zh", "CN")),
        ("sv-SE", "SE", ("en", "SE")),
        ("", "", ("en", "US")),
        ("en-GB", "001", ("en", "US")),
    ] {
        assert_eq!(fit(l, c), (want.0.to_string(), want.1.to_string()), "{l}")
    }
}
#[test]
fn woerterbuecher() {
    let marks = |t: &str| (0..10).filter(|n| t.contains(&format!("{{{n}}}"))).collect::<Vec<_>>();
    let all = table("fr").unwrap();
    for (l, raw) in FILES {
        let t: Map<String, Value> = serde_json::from_str(raw).unwrap_or_else(|e| panic!("{l}: {e}"));
        for (k, v) in &t {
            match v {
                Value::String(v) => assert!(!v.is_empty() && marks(k) == marks(v), "{l}: {k} → {v}"),
                Value::Object(f) => assert!(k.contains('|') && f.values().all(|v| v.as_str().is_some_and(|v| v.contains("{0}"))), "{l}: {k}"),
                _ => panic!("{l}: {k}"),
            }
        }
        let gaps: Vec<_> = all.keys().filter(|k| !t.contains_key(*k)).take(5).collect();
        assert!(gaps.is_empty() && t.len() == all.len(), "{l}: {} statt {}, es fehlt {gaps:?}", t.len(), all.len());
    }
}
