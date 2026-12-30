use anyhow::{anyhow, bail, Result};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug)]
pub struct AuthExpired;
impl std::fmt::Display for AuthExpired {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Anmeldung abgelaufen, bitte neu verbinden")
    }
}
impl std::error::Error for AuthExpired {}

const UA: &str = concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Leikora/", env!("CARGO_PKG_VERSION"));

type PagePost = Box<dyn Fn(&str, &str, &[Value]) -> Result<Vec<(u16, String)>> + Send + Sync>;
pub struct Http {
    pub page: std::sync::OnceLock<PagePost>,
    follow: Client,
    direct: Client,
    mock: Option<String>,
}

impl Http {
    pub fn new(mock: Option<String>) -> Result<Self> {
        let b = || Client::builder().user_agent(UA).timeout(Duration::from_secs(25)).connect_timeout(Duration::from_secs(10));
        Ok(Self { page: Default::default(), follow: b().build()?, direct: b().redirect(reqwest::redirect::Policy::none()).build()?, mock })
    }
    fn url(&self, u: &str) -> String {
        match &self.mock {
            Some(m) => u.replacen("https://", &format!("{m}/"), 1),
            None => u.to_string(),
        }
    }
    pub fn mocked(&self) -> bool {
        self.mock.is_some()
    }
    pub fn get(&self, u: &str) -> RequestBuilder {
        self.follow.get(self.url(u))
    }
    pub fn post(&self, u: &str) -> RequestBuilder {
        self.follow.post(self.url(u))
    }

    pub fn page_post(&self, start: &str, path: &str, bodies: &[Value]) -> Result<Vec<Value>> {
        let host = url::Url::parse(start)?.host_str().unwrap_or("").to_string();
        if self.mock.is_some() {
            return bodies.iter().map(|b| json(self.post(&format!("https://{host}{path}")).json(b))).collect();
        }
        let ask = self.page.get().ok_or_else(|| anyhow!("{host} lässt sich hier nicht abfragen"))?;
        ask(start, path, bodies)?
            .into_iter()
            .map(|(st, body)| match st {
                200 => serde_json::from_str(&body).map_err(|_| anyhow!("{host} liefert keine gültigen Daten")),
                0 => bail!("Keine Verbindung zu {host}: {body}"),
                _ => bail!("{host} antwortet mit {st}"),
            })
            .collect()
    }

    pub fn get_direct(&self, u: &str) -> RequestBuilder {
        self.direct.get(self.url(u))
    }
    pub fn request_direct(&self, method: &str, u: &str) -> Result<RequestBuilder> {
        Ok(self.direct.request(method.parse().map_err(|_| anyhow!("Ungültige Methode"))?, self.url(u)))
    }
}

pub fn send(r: RequestBuilder) -> Result<reqwest::blocking::Response> {
    r.send().map_err(|e| anyhow!("Keine Verbindung: {}", e.without_url()))
}
pub fn fine(r: reqwest::blocking::Response) -> Result<reqwest::blocking::Response> {
    r.error_for_status().map_err(|e| e.without_url().into())
}
pub fn json(r: RequestBuilder) -> Result<Value> {
    Ok(json_unless(r, &[])?.unwrap_or_default())
}
pub fn json_unless(mut r: RequestBuilder, none: &[u16]) -> Result<Option<Value>> {
    let mut waits = [700, 2000].into_iter();
    let resp = loop {
        let next = r.try_clone();
        let resp = send(r)?;
        let Some(n) = next.filter(|_| [429, 502, 503, 504].contains(&resp.status().as_u16())) else { break resp };
        let Some(ms) = waits.next() else { break resp };
        std::thread::sleep(Duration::from_millis(ms));
        r = n;
    };
    let st = resp.status();
    let host = resp.url().host_str().unwrap_or("").to_string();
    if none.contains(&st.as_u16()) {
        return Ok(None);
    }
    if st == 401 {
        return Err(AuthExpired.into());
    }
    let body = resp.text()?;
    if !st.is_success() {
        let short: String = if body.trim_start().starts_with('<') { String::new() } else { body.chars().take(400).collect() };
        bail!("{host} antwortet mit {} {short}", st.as_u16());
    }
    serde_json::from_str(&body).map(Some).map_err(|_| anyhow!("{host} liefert keine gültigen Daten"))
}

pub fn peek(r: RequestBuilder) -> Result<(u16, Value)> {
    let r = send(r)?;
    Ok((r.status().as_u16(), r.json().unwrap_or_default()))
}

pub fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")
}

pub fn plain(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

pub trait J {
    fn s(&self, p: &str) -> String;
    fn arr(&self, p: &str) -> &[Value];
    fn at(&self, p: &str) -> &Value;
}
impl J for Value {
    fn at(&self, p: &str) -> &Value {
        self.pointer(p).unwrap_or(&Value::Null)
    }
    fn s(&self, p: &str) -> String {
        match self.at(p) {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        }
    }
    fn arr(&self, p: &str) -> &[Value] {
        self.at(p).as_array().map(|v| v.as_slice()).unwrap_or(&[])
    }
}
