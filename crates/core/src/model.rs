use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub platform: String,
    pub id: String,
    pub title: String,
    pub owned: bool,
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<String>,
    pub playtime_min: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<i64>,
    pub console: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<String>,
    pub extra: Value,
}

impl Entry {
    pub fn lent(&self) -> bool {
        self.extra["family"].is_array()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Play,
    Install,
    Uninstall,
    Store,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Launch {
    Uri {
        uri: String,
    },
    Exe {
        path: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        cwd: Option<String>,
    },
}

impl Launch {
    pub fn uri(s: impl Into<String>) -> Self {
        Launch::Uri { uri: s.into() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub login: bool,
    pub console: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WebLogin {
    pub platform: String,
    pub start: String,
    pub hosts: Vec<String>,
    pub driver: String,

    #[serde(skip)]
    pub cookie: Option<CookieRule>,

    #[serde(skip)]
    pub catch: Option<(&'static str, &'static str)>,

    #[serde(skip)]
    pub wait: Option<u64>,

    #[serde(skip)]
    pub form: Option<&'static str>,
}
impl WebLogin {
    pub fn catch_url(&self, u: &url::Url) -> Option<Value> {
        let (host, param) = self.catch?;
        let h = u.host_str()?;
        if h != host && !h.ends_with(&format!(".{host}")) {
            return None;
        }
        let mut pairs = u.query_pairs().chain(url::form_urlencoded::parse(u.fragment().unwrap_or("").as_bytes()));
        let v = pairs.find(|q| q.0 == param)?.1.to_string();
        (!v.is_empty()).then(|| serde_json::json!({"code": v}))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CookieRule {
    pub url: &'static str,
    pub name: &'static str,
    pub parse: fn(&str) -> Option<Value>,
}

#[derive(Debug, Clone)]
pub struct Client {
    pub scheme: &'static str,
    pub processes: &'static [&'static str],
    pub settle: u64,
}

pub fn cut(now: f64, reg: f64) -> i64 {
    if reg > now && reg > 0.0 {
        ((1.0 - now / reg) * 100.0).round() as i64
    } else {
        0
    }
}

pub fn norm(title: &str) -> String {
    let mut t = title.to_lowercase();
    for (a, b) in [("™", ""), ("®", ""), ("©", ""), ("(tm)", ""), ("(r)", ""), ("&", " and "), ("’", ""), ("'", "")] {
        t = t.replace(a, b);
    }
    let words: Vec<String> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let mut w: &[String] = &words;
    for suffix in [
        &["standard", "edition"][..],
        &["windows", "edition"],
        &["pc", "edition"],
        &["for", "windows", "10"],
        &["for", "windows"],
        &["windows", "10"],
        &["pc"],
        &["windows"],
    ] {
        if w.len() > suffix.len() && w[w.len() - suffix.len()..].iter().zip(suffix).all(|(a, b)| a == b) {
            w = &w[..w.len() - suffix.len()];
        }
    }
    if w.is_empty() {
        return title.trim().to_lowercase();
    }
    w.join(" ")
}

#[cfg(test)]
mod tests {
    use super::norm;
    #[test]
    fn titel_werden_vereinheitlicht() {
        assert_eq!(norm("The Witcher® 3: Wild Hunt"), norm("The Witcher 3 - Wild Hunt"));
        assert_eq!(norm("Tom Clancy’s Rainbow Six"), norm("Tom Clancy's Rainbow Six"));
        assert_eq!(norm("Forza Horizon 5 Standard Edition"), "forza horizon 5");
        assert_ne!(norm("Portal"), norm("Portal 2"));
        assert_ne!(norm("Skyrim"), norm("Skyrim Special Edition"));
        assert_eq!(norm("Windows"), "windows");
        assert_eq!(norm("東方"), "東方");
        assert_eq!(norm("???"), "???");
    }
}
