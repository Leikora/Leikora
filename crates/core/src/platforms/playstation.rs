use super::*;
use crate::{
    http::{enc, fine, json, json_unless, send, AuthExpired, J},
    sys::now,
};
use serde_json::json;

pub struct PlayStation;

const AUTH: &str = "https://ca.account.sony.com/api/authz/v3/oauth";
const CLIENT: &str = "09515159-7237-4370-9b40-3806e67c0891";
const BASIC: &str = "Basic MDk1MTUxNTktNzIzNy00MzcwLTliNDAtMzgwNmU2N2MwODkxOnVjUGprYTV0bnRCMktxc1A=";
const REDIRECT: &str = "com.scee.psxandroid.scecompcall://redirect";
const WISHLIST: &str = "1fa88dd6c70279e3d914f7ba535b2558a7e45821d030cb2a63a8e450963d12c3";
const USERS: &str = "https://m.np.playstation.com/api/userProfile";
const DRIVER: &str = r#"
const S='https://ca.account.sony.com/api/v1/ssocookie';
if(location.host==='ca.account.sony.com'){
  if(location.pathname.startsWith('/api/v1/ssocookie')){ const n=(PF.json()||{}).npsso;
    if(n) PF.done({npsso:n}); else PF.go('https://web.np.playstation.com/api/session/v1/signin?redirect_uri=https%3A%2F%2Fio.playstation.com%2Fcentral%2Fauth%2Flogin%3Flocale%3Dde_DE%26postSignInURL%3Dhttps%253A%252F%252Fwww.playstation.com%252F&smcid=web%3Apdc'); }
} else if(location.host==='www.playstation.com') PF.go(S);
"#;

fn token(ctx: &Ctx, form: &[(&str, &str)]) -> Result<String> {
    let r = send(ctx.http.post(&format!("{AUTH}/token")).header("Authorization", BASIC).form(form))?;
    if refused(&r) {
        return Err(AuthExpired.into());
    }
    let v: Value = fine(r)?.json()?;
    let save = if form.contains(&("grant_type", "refresh_token")) { crate::db::Db::renew_secret } else { crate::db::Db::set_secret };
    save(
        &ctx.db,
        "playstation",
        &json!({"access": v["access_token"], "refresh": v["refresh_token"], "until": now() + v["expires_in"].as_i64().unwrap_or(3600) - 120}),
    )?;
    Ok(v.s("/access_token"))
}

pub(super) fn access(ctx: &Ctx) -> Result<Option<String>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = ctx.db.secret("playstation") else { return Ok(None) };
    let tok = if s["until"].as_i64().unwrap_or(0) > now() {
        s.s("/access")
    } else {
        token(
            ctx,
            &[("grant_type", "refresh_token"), ("refresh_token", &s.s("/refresh")), ("token_format", "jwt"), ("scope", "psn:mobile.v2.core psn:clientapp")],
        )?
    };
    Ok(Some(tok))
}

fn minutes(s: &str) -> u64 {
    let (mut n, mut m) = (0u64, 0u64);
    for c in s.chars() {
        match c {
            '0'..='9' => n = (n * 10 + c as u64 - 48).min(10_000_000),
            'H' => {
                m += n * 60;
                n = 0
            }
            'M' => {
                m += n;
                n = 0
            }
            _ => n = 0,
        }
    }
    m
}

impl Connector for PlayStation {
    fn shop_names(&self) -> &'static [&'static str] {
        &["PlayStation Store"]
    }
    fn info(&self) -> PlatformInfo {
        PlatformInfo {
            console: true,
            ..info("playstation", "PlayStation", "#0b7bff", true, "Zeigt gespielte PS4- und PS5-Titel mit Spielzeit. Nie gestartete Käufe fehlen.")
        }
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        Ok(vec![])
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let mut out: Vec<Entry> = vec![];
        let mut off = 0;
        for _ in 0..100 {
            let v = json(
                ctx.http
                    .get(&format!("https://m.np.playstation.com/api/gamelist/v2/users/me/titles?categories=ps4_game,ps5_native_game&limit=200&offset={off}"))
                    .bearer_auth(&tok),
            )?;
            for t in v.arr("/titles") {
                let title = match t.s("/localizedName") {
                    n if n.is_empty() => t.s("/name"),
                    n => n,
                };
                let dev = if t.s("/category").starts_with("ps5") { "PS5" } else { "PS4" }.to_string();
                if let Some(e) = out.iter_mut().find(|e| norm(&e.title) == norm(&title)) {
                    e.playtime_min += minutes(&t.s("/playDuration"));
                    e.last_played = e.last_played.max(iso(&t.s("/lastPlayedDateTime")));
                    e.extra["first"] = json!([e.extra["first"].as_i64(), iso(&t.s("/firstPlayedDateTime"))].into_iter().flatten().min());
                    e.extra["plays"] = json!(e.extra["plays"].as_i64().unwrap_or(0) + t["playCount"].as_i64().unwrap_or(0));
                    if !e.devices.contains(&dev) {
                        e.devices.push(dev)
                    }
                    continue;
                }
                let shots: Vec<Value> = t
                    .arr("/concept/media/images")
                    .iter()
                    .filter(|i| i.s("/type") == "SCREENSHOT")
                    .map(|i| json!({"thumb": i["url"], "full": i["url"]}))
                    .collect();
                let genres: Vec<String> = t
                    .arr("/concept/genres")
                    .iter()
                    .filter_map(|g| g.as_str())
                    .map(|g| g.chars().take(1).chain(g.to_lowercase().replace('_', " ").chars().skip(1)).collect())
                    .collect();
                let img = |k: &str| t.arr("/concept/media/images").iter().find(|i| i.s("/type") == k).map(|i| i.s("/url"));
                ctx.db.cache(
                    &format!("info_playstation_{}", t.s("/titleId")),
                    &json!({"title": title, "source": "PlayStation", "image": img("GAMEHUB_COVER_ART"), "background": img("GAMEHUB_COVER_ART"), "shots": shots, "videos": [], "genres": genres, "features": []}),
                );
                out.push(Entry {
                    platform: "playstation".into(),
                    id: t.s("/titleId"),
                    title,
                    owned: true,
                    console: true,
                    devices: vec![dev],
                    cover: img("PORTRAIT_BANNER").or(img("MASTER")).or(Some(t.s("/imageUrl"))).filter(|s| !s.is_empty()),
                    hero: img("GAMEHUB_COVER_ART"),
                    playtime_min: minutes(&t.s("/playDuration")),
                    last_played: iso(&t.s("/lastPlayedDateTime")),
                    extra: json!({"concept": t.at("/concept/id"), "first": iso(&t.s("/firstPlayedDateTime")), "plays": t["playCount"]}),
                    ..Default::default()
                });
            }
            let next = v["nextOffset"].as_i64().unwrap_or(0);
            if next <= off {
                break;
            }
            off = next;
        }
        let titles = json(ctx.http.get("https://m.np.playstation.com/api/trophy/v1/users/me/trophyTitles?limit=800&offset=0").bearer_auth(&tok));
        if titles.is_err() {
            let old = ctx.db.entries()?;
            for e in &mut out {
                if let Some(o) = old.iter().find(|o| o.platform == "playstation" && o.id == e.id) {
                    for k in ["ach", "np", "platinum"] {
                        e.extra[k] = o.extra[k].clone()
                    }
                }
            }
        }
        if let Ok(v) = titles {
            let sum = |t: &Value| ["bronze", "silver", "gold", "platinum"].iter().map(|k| t[*k].as_i64().unwrap_or(0)).sum::<i64>();
            for t in v.arr("/trophyTitles") {
                let k = norm(&t.s("/trophyTitleName"));
                let got = sum(&t["earnedTrophies"]);
                if let Some(e) = out.iter_mut().find(|e| norm(&e.title) == k && e.extra["ach"][0].as_i64().is_none_or(|n| got > n)) {
                    e.extra["ach"] = json!([got, sum(&t["definedTrophies"])]);
                    e.extra["np"] = json!([t["npCommunicationId"], t["npServiceName"]]);
                    e.extra["platinum"] = json!(t.at("/earnedTrophies/platinum").as_i64().unwrap_or(0) > 0)
                }
            }
        }
        Ok(Some(out))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        let get = |p: &str| json(ctx.http.get(&format!("https://m.np.playstation.com/api/{p}")).bearer_auth(&tok));
        let t = get("trophy/v1/users/me/trophySummary")?;
        let p = get(&format!("userProfile/v1/internal/users/{}/profiles", t.s("/accountId"))).unwrap_or_default();
        Ok(
            json!({"name": p["onlineId"], "avatar": p.arr("/avatars").last().map(|a| a.s("/url").replacen("http://", "https://", 1)), "level": t["trophyLevel"], "platinum": t.at("/earnedTrophies/platinum")}),
        )
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let ids = known_friends(ctx, "playstation", 1800, || {
            let v = json(ctx.http.get(&format!("{USERS}/v1/internal/users/me/friends?limit=1000")).bearer_auth(&tok))?;
            let Some(l) = v["friends"].as_array() else { bail!("PlayStation hat keine Freundesliste geschickt") };
            Ok(l.iter().filter_map(|i| i.as_str()).map(|i| Friend { id: i.into(), ..Default::default() }).collect())
        })?;
        let person = |f: &Friend| {
            let v = crate::store::cached(ctx, &format!("mates_playstation_{}", f.id), 7 * 86400, || {
                let p = json(ctx.http.get(&format!("{USERS}/v1/internal/users/{}/profiles", f.id)).bearer_auth(&tok))?;
                Ok(json!([p["onlineId"], p.arr("/avatars").last().map(|a| crate::store::https(a.s("/url")))]))
            });
            let v = v.unwrap_or_default();
            Friend { name: v.s("/0"), avatar: v[1].as_str().map(str::to_string), ..f.clone() }
        };
        let mut l: Vec<Friend> = std::thread::scope(|t| {
            let jobs: Vec<_> = ids.chunks(ids.len().div_ceil(4).max(1)).map(|c| t.spawn(|| c.iter().map(person).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).filter(|f| !f.name.is_empty()).collect()
        });
        for part in l.chunks_mut(100) {
            let who = part.iter().map(|f| f.id.as_str()).collect::<Vec<_>>().join(",");
            let r = ctx.http.get(&format!("{USERS}/v2/internal/users/basicPresences")).bearer_auth(&tok);
            let r = r.query(&[("type", "primary"), ("accountIds", &who), ("platforms", "PS4,PS5,MOBILE_APP,PSPC"), ("withOwnGameTitleInfo", "true")]);
            let Some(v) = json_unless(r, &[400, 403, 404])? else { continue };
            for f in part {
                let Some(p) = v.arr("/basicPresences").iter().find(|p| p.s("/accountId") == f.id) else { continue };
                f.state = Some(match (p.s("/primaryPlatformInfo/onlineStatus").as_str(), p.s("/availability").as_str()) {
                    ("online", _) => "online",
                    (_, "availableToCommunicate") => "away",
                    _ => "offline",
                });
                f.game = p.arr("/gameTitleInfoList").first().map(|g| g.s("/titleName")).filter(|g| !g.is_empty() && f.state == Some("online"));
                f.seen = iso(&p.s("/primaryPlatformInfo/lastOnlineDate"));
            }
        }
        Ok(Some(l))
    }
    fn wishlist(&self, ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let r = ctx.http.get("https://web.np.playstation.com/api/graphql/v1/op").bearer_auth(&tok).header("apollo-require-preflight", "true");
        let query = json!({"persistedQuery": {"version": 1, "sha256Hash": WISHLIST}}).to_string();
        let v = json(r.query(&[("operationName", "storeRetrieveWishlist"), ("variables", "{}"), ("extensions", &query)]))?;
        let Some(l) = v.at("/data/storeWishlistSecure").as_array() else { bail!("PlayStation: {}", v.s("/errors/0/message")) };
        Ok(Some(l.iter().filter(|w| !w.s("/name").is_empty()).map(|w| json!({"title": w["name"], "image": w.at("/boxArt/url")})).collect()))
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        let (id, kind) = (e.extra.s("/np/0"), e.extra.s("/np/1"));
        if id.is_empty() {
            return Ok(vec![]);
        }
        let get = |who: &str| {
            let u = format!("https://m.np.playstation.com/api/trophy/v1{who}/npCommunicationIds/{id}/trophyGroups/all/trophies?npServiceName={kind}&limit=800");
            json(ctx.http.get(&u).bearer_auth(&tok).header("Accept-Language", ctx.sony()))
        };
        let (all, mine) = (get("")?, get("/users/me")?);
        Ok(all
            .arr("/trophies")
            .iter()
            .map(|t| {
                let m = mine.arr("/trophies").iter().find(|m| m["trophyId"] == t["trophyId"]).cloned().unwrap_or_default();
                let got = m["earned"] == true;
                json!({"name": t["trophyName"], "desc": t["trophyDetail"], "icon": t["trophyIconUrl"], "hidden": t["trophyHidden"] == true && !got, "got": got, "at": iso(&m.s("/earnedDateTime")), "rare": m.s("/trophyEarnedRate").parse::<f64>().ok()})
            })
            .collect())
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("playstation", "https://ca.account.sony.com/api/v1/ssocookie", &["ca.account.sony.com", "www.playstation.com"], DRIVER)
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        let n = p.s("/npsso");
        if !n.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("Ungültige Antwort von Sony")
        }
        let r = ctx
            .http
            .get_direct(&format!(
                "{AUTH}/authorize?access_type=offline&client_id={CLIENT}&response_type=code&scope={}&redirect_uri={}",
                enc("psn:mobile.v2.core psn:clientapp"),
                enc(REDIRECT)
            ))
            .header("Cookie", format!("npsso={n}"))
            .send()?;
        let loc = r.headers().get("location").and_then(|l| l.to_str().ok()).and_then(|l| url::Url::parse(l).ok());
        let Some(code) = loc.and_then(|u| u.query_pairs().find(|q| q.0 == "code").map(|q| q.1.to_string())) else {
            bail!("Sony hat die Anmeldung nicht bestätigt")
        };
        token(ctx, &[("code", &code), ("redirect_uri", REDIRECT), ("grant_type", "authorization_code"), ("token_format", "jwt")]).map(|_| ())
    }
    fn action(&self, ctx: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        match (a, e.extra.s("/concept")) {
            (Action::Store, c) if !c.is_empty() => Ok(Launch::uri(format!("https://store.playstation.com/{}/concept/{c}", ctx.sony().to_lowercase()))),
            (Action::Store, _) => Ok(Launch::uri(format!("https://store.playstation.com/{}/search/{}", ctx.sony().to_lowercase(), enc(&e.title)))),
            _ => bail!("PlayStation-Spiele lassen sich nur auf der Konsole starten"),
        }
    }
}
#[test]
fn spielzeit() {
    assert_eq!(minutes("PT228H56M33S"), 228 * 60 + 56);
    assert_eq!(minutes("PT45S"), 0);
    assert_eq!(minutes(""), 0);
}
