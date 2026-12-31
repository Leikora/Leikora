use super::*;
use crate::{
    http::{enc, fine, json, send, AuthExpired, J},
    sys::now,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::json;
use sha2::{Digest, Sha256};

pub struct Nintendo;

const ACCOUNTS: &str = "https://accounts.nintendo.com";
const CLIENT: &str = "5c38e31cd085304b";
const REDIRECT: &str = "npf5c38e31cd085304b://auth";
const APP: &str = "com.nintendo.znej/3.0.3 (iOS/26.0.1)";
const CARDS: &str = "https://wb.lp1.savanna.srv.nintendo.net/graphql";
const CARDS_KEY: &str = "cb610bc1048f7abce1a9a81a5cdb9b63b2add68c8bf5a4616e5eb8ea27b9e7ba";
const PLAYED: &str = "https://app-api.znej.nintendo.com/api/v2.0/users/me/play_histories";
const PAGE: usize = 300;
const QUERY: &str = "query getVgcs($idToken: String!, $country: CountryCode!, $language: LanguageCode!, $shopId: Int!, $limit: Int!, $nasLanguage: String!, $offset: Int!, $order: RequestableVgcViewOrder!, $sortBy: RequestableVgcViewSortBy!, $isHidden: Boolean!) @inContext(country: $country, language: $language, shopId: $shopId) { account { vgc { vgcViewsV2(idToken: $idToken, limit: $limit, language: $nasLanguage, offset: $offset, order: $order, sortBy: $sortBy, isHidden: $isHidden) { offsetInfo { total offset } views { applicationId applicationName ownerNaId userNaId isLending hasReleasedApplication hasReleasedNxApplication hasReleasedOunceApplication } } } } }";
const DRIVER: &str = r#"
if(!window.__pf){ window.__pf=1; addEventListener('click',e=>{
  const a=e.composedPath().find(x=>x.getAttribute&&(x.getAttribute('href')||'').startsWith('npf5c38e31cd085304b://auth')); if(!a) return;
  e.preventDefault(); e.stopImmediatePropagation();
  const c=new URLSearchParams(a.getAttribute('href').split('#')[1]||'').get('session_token_code'); if(c) PF.done({code:c});
},true); }
"#;

fn auth_url(ctx: &Ctx) -> Option<String> {
    let mut b = [0u8; 48];
    getrandom::fill(&mut b).ok()?;
    let (verifier, state) = (URL_SAFE_NO_PAD.encode(&b[..32]), URL_SAFE_NO_PAD.encode(&b[32..]));
    ctx.db.set_secret("nintendo_login", &json!({"verifier": verifier})).ok()?;
    url::Url::parse_with_params(
        &format!("{ACCOUNTS}/connect/1.0.0/authorize"),
        [
            ("client_id", CLIENT),
            ("redirect_uri", REDIRECT),
            ("response_type", "session_token_code"),
            ("scope", "openid user user.mii user.email user.links[].id"),
            ("session_token_code_challenge", &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))),
            ("session_token_code_challenge_method", "S256"),
            ("state", &state),
            ("theme", "login_form"),
        ],
    )
    .ok()
    .map(String::from)
}

fn tokens(ctx: &Ctx, session: &str) -> Result<(String, String)> {
    let r = send(
        ctx.http
            .post(&format!("{ACCOUNTS}/connect/1.0.0/api/token"))
            .header("User-Agent", APP)
            .json(&json!({"client_id": CLIENT, "session_token": session, "grant_type": "urn:ietf:params:oauth:grant-type:jwt-bearer-session-token"})),
    )?;
    if [400, 401, 403].contains(&r.status().as_u16()) {
        return Err(AuthExpired.into());
    }
    let v: Value = fine(r)?.json()?;
    let (id, access) = (v.s("/id_token"), v.s("/access_token"));
    if id.is_empty() || access.is_empty() {
        bail!("Nintendo hat keine Zugangsdaten geliefert")
    }
    Ok((id, access))
}

pub(super) fn savanna(ctx: &Ctx, query: &str, vars: Value) -> Result<Value> {
    let r = ctx.http.post(CARDS).header("Origin", ACCOUNTS).header("Referer", format!("{ACCOUNTS}/")).header("X-Nintendo-Savanna-Client-Id", CARDS_KEY);
    let mut v = json(r.json(&json!({"query": query, "variables": vars})))?;
    if let Some(e) = v.arr("/errors").first() {
        bail!("Nintendo liefert die Liste nicht: {} {}", e.s("/message"), e.s("/extensions/title"))
    }
    Ok(v["data"].take())
}
pub(super) fn country(ctx: &Ctx, id_token: &str) -> String {
    Some(jwt_claims(id_token).s("/country")).filter(|c| !c.is_empty()).unwrap_or_else(|| ctx.region().0)
}
pub(super) fn session(ctx: &Ctx) -> Result<Option<(String, String)>> {
    let Some(s) = ctx.db.secret("nintendo") else { return Ok(None) };
    let session = s.s("/session");
    if session.is_empty() || jwt_claims(&session)["exp"].as_i64().is_some_and(|t| t < now()) {
        return Err(AuthExpired.into());
    }
    tokens(ctx, &session).map(Some)
}

fn cards(ctx: &Ctx, id_token: &str, hidden: bool) -> Result<Vec<Value>> {
    let country = country(ctx, id_token);
    let mut out = vec![];
    for page in 0..50 {
        let vars = json!({
            "idToken": id_token, "country": country, "language": "en", "shopId": 3, "limit": PAGE, "nasLanguage": "en-US",
            "offset": page * PAGE, "order": "DESC", "sortBy": "ACTIVATED_DATE", "isHidden": hidden
        });
        let v = savanna(ctx, QUERY, vars)?;
        let l = v.at("/account/vgc/vgcViewsV2");
        let views = l.arr("/views");
        out.extend(views.iter().cloned());
        if views.is_empty() || out.len() as u64 >= l.at("/offsetInfo/total").as_u64().unwrap_or(0) {
            break;
        }
    }
    Ok(out)
}

pub(crate) fn wished(ctx: &Ctx, ids: &[Value]) -> Result<Vec<Value>> {
    let ids: Vec<&str> = ids.iter().filter_map(Value::as_str).filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())).collect();
    let mut out = vec![];
    for part in ids.chunks(40) {
        out.extend(crate::browse::nin_ids(ctx, part)?.iter().map(crate::browse::nin_item));
    }
    Ok(out)
}

fn owns(c: &Value) -> bool {
    let (owner, user) = (c.s("/ownerNaId"), c.s("/userNaId"));
    !c.s("/applicationId").is_empty() && c["hasReleasedApplication"] == true && c["isLending"] != true && (owner.is_empty() || user.is_empty() || owner == user)
}

fn entry(id: String, title: String, devices: Vec<String>) -> Entry {
    Entry { platform: "nintendo".into(), id, title: title.replace('\n', " "), owned: true, console: true, devices, ..Default::default() }
}

fn add_played(list: &mut Vec<Entry>, played: &[Value]) {
    for p in played {
        let (id, title, minutes) = (p.s("/titleId"), p.s("/titleName"), p["totalPlayedMinutes"].as_u64().unwrap_or(0));
        let last = p["lastPlayedAt"].as_i64().or_else(|| iso(&p.s("/lastPlayedAt"))).filter(|t| *t > 0);
        let console = Some(p.s("/platform")).filter(|s| !s.is_empty()).unwrap_or_else(|| p.s("/deviceType"));
        let console = if ["BEE", "Nintendo Switch 2"].contains(&console.as_str()) { "Switch 2" } else { "Switch" };
        let known = list.iter().position(|e| e.id == id);
        let i = match known {
            Some(i) => i,
            None => {
                let low = title.to_lowercase();
                if id.is_empty() || title.is_empty() || low.ends_with(" demo") || low.contains("nintendo switch online") || low.contains("nintendo classics") {
                    continue;
                }
                list.push(entry(id, title, vec![console.into()]));
                list.len() - 1
            }
        };
        list[i].playtime_min += minutes;
        list[i].last_played = list[i].last_played.max(last);
        if let Some(t) = p["firstPlayedAt"].as_i64().or_else(|| iso(&p.s("/firstPlayedAt"))).filter(|t| *t > 0) {
            list[i].extra["first"] = json!(list[i].extra["first"].as_i64().unwrap_or(t).min(t))
        }
    }
}

impl Connector for Nintendo {
    fn shop_names(&self) -> &'static [&'static str] {
        &["Nintendo eShop"]
    }
    fn info(&self) -> PlatformInfo {
        PlatformInfo {
            console: true,
            ..info("nintendo", "Nintendo", "#e60012", true, "Zeigt digitale Käufe und gespielte Switch-Spiele mit Spielzeit, auch von Karte")
        }
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        Ok(vec![])
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some((id_token, access)) = session(ctx)? else { return Ok(None) };
        let mut out: Vec<Entry> = vec![];
        for hidden in [false, true] {
            for c in cards(ctx, &id_token, hidden)?.iter().filter(|c| owns(c)) {
                let mut on: Vec<String> = vec![];
                if c["hasReleasedNxApplication"] == true || c["hasReleasedOunceApplication"] != true {
                    on.push("Switch".into())
                }
                if c["hasReleasedOunceApplication"] == true {
                    on.push("Switch 2".into())
                }
                let id = c.s("/applicationId");
                match out.iter_mut().find(|e| e.id == id) {
                    Some(e) => on.into_iter().for_each(|d| {
                        if !e.devices.contains(&d) {
                            e.devices.push(d)
                        }
                    }),
                    None => out.push(entry(id, c.s("/applicationName"), on)),
                }
            }
        }
        let played = json(ctx.http.get(PLAYED).bearer_auth(&access).header("User-Agent", APP).header("Gentry-Locale", "en-GB"));
        match &played {
            Ok(p) => {
                add_played(&mut out, p.arr("/playHistories"));
                crate::history::nintendo(ctx, p, &out.iter().map(|e| (e.id.clone(), crate::model::norm(&e.title))).collect())?
            }
            Err(_) => {
                let old = ctx.db.entries()?.into_iter().filter(|o| o.platform == "nintendo");
                let gone: Vec<Entry> = old.filter(|o| !out.iter().any(|e| e.id == o.id)).collect();
                out.extend(gone)
            }
        }
        let done = played.map(|_| Times::new());
        add_times(ctx, "nintendo", &mut out, done, |_| String::new())?;
        Ok(Some(out))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let (_, access) = session(ctx)?.ok_or(AuthExpired)?;
        let v = json(ctx.http.get("https://api.accounts.nintendo.com/2.0.0/users/me").bearer_auth(&access).header("User-Agent", APP))?;
        Ok(json!({"name": v["nickname"], "avatar": v["iconUri"], "since": v["createdAt"]}))
    }
    fn login(&self, ctx: &Ctx) -> Option<WebLogin> {
        let start = auth_url(ctx)?;
        login("nintendo", &start, &["accounts.nintendo.com"], DRIVER).map(|l| WebLogin { catch: Some(("auth", "session_token_code")), ..l })
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        let verifier = ctx.db.secret("nintendo_login").unwrap_or_default().s("/verifier");
        let v = json(ctx.http.post(&format!("{ACCOUNTS}/connect/1.0.0/api/session_token")).header("User-Agent", APP).form(&[
            ("client_id", CLIENT),
            ("session_token_code", &p.s("/code")),
            ("session_token_code_verifier", &verifier),
        ]))?;
        if v.s("/session_token").is_empty() {
            bail!("Nintendo hat die Anmeldung nicht bestätigt")
        }
        ctx.db.set_secret("nintendo", &json!({"session": v["session_token"]}))?;
        ctx.db.del("secrets", "nintendo_login")
    }
    fn action(&self, ctx: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        match a {
            Action::Store => Ok(Launch::uri(match ctx.america() {
                Some(l) => format!("https://www.nintendo.com/{}/search/?q={}", l.to_lowercase(), enc(&e.title)),
                None if ctx.region().0 == "GB" => format!("https://www.nintendo.com/en-gb/Search/Search-299117.html?q={}", enc(&e.title)),
                None => format!("https://www.nintendo.com/de-de/Suche/Suche-299117.html?q={}", enc(&e.title)),
            })),
            _ => bail!("Nintendo-Spiele lassen sich nur auf der Konsole starten"),
        }
    }
}

#[test]
fn rueckgabe_der_anmeldung() {
    let l = login("nintendo", ACCOUNTS, &[], "").map(|l| WebLogin { catch: Some(("auth", "session_token_code")), ..l }).unwrap();
    let u = |s: &str| l.catch_url(&url::Url::parse(s).unwrap());
    assert_eq!(u(&format!("{REDIRECT}#session_state=x&session_token_code=abc.def&state=y")).unwrap()["code"], "abc.def");
    assert!(u("https://accounts.nintendo.com/connect/1.0.0/authorize?client_id=1").is_none());
}
