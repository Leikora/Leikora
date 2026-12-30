use super::*;
use crate::{
    http::{enc, fine, json, peek, send, AuthExpired, J},
    sys::*,
};
use serde_json::json;

pub struct Epic;

const CLIENT: (&str, &str) = ("34a02cf8f4414e29b15921876da36f9a", "daafbccc737745039dffe53d94fc76cf");
const TOKEN: &str = "https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token";
const REDIRECT: &str = "https://www.epicgames.com/id/api/redirect?clientId=34a02cf8f4414e29b15921876da36f9a&responseType=code";

const DRIVER: &str = r#"
if(location.pathname.startsWith('/id/api/redirect')){
  const c=(PF.json()||{}).authorizationCode;
  if(c) PF.done({code:c});
  else PF.go('https://www.epicgames.com/id/login?redirectUrl='+encodeURIComponent(location.href));
}
"#;

fn token(ctx: &Ctx, form: &[(&str, &str)]) -> Result<Value> {
    let r = send(ctx.http.post(TOKEN).basic_auth(CLIENT.0, Some(CLIENT.1)).form(form))?;
    if refused(&r) {
        return Err(AuthExpired.into());
    }
    let v: Value = fine(r)?.json()?;
    let save = if form.contains(&("grant_type", "refresh_token")) { crate::db::Db::renew_secret } else { crate::db::Db::set_secret };
    save(
        &ctx.db,
        "epic",
        &json!({"access": v["access_token"], "refresh": v["refresh_token"], "until": now() + v["expires_in"].as_i64().unwrap_or(3600) - 120}),
    )?;
    Ok(v)
}

pub fn access(ctx: &Ctx) -> Result<Option<String>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = ctx.db.secret("epic") else { return Ok(None) };
    if s["until"].as_i64().unwrap_or(0) > now() {
        return Ok(Some(s.s("/access")));
    }
    Ok(Some(token(ctx, &[("grant_type", "refresh_token"), ("refresh_token", &s.s("/refresh")), ("token_type", "eg1")])?.s("/access_token")))
}
const ACHIEVEMENTS: &str = "query Achievement($s:String!,$l:String!){Achievement{productAchievementsRecordBySandbox(sandboxId:$s,locale:$l){totalAchievements achievements{achievement{name hidden unlockedDisplayName lockedDisplayName unlockedDescription lockedDescription unlockedIconLink lockedIconLink rarity{percent}}}}}}";
const PROFILE: &str = "query playerProfile($e:String!){PlayerProfile{playerProfile(epicAccountId:$e){displayName avatar{medium large}}}}";
const WISHLIST: &str =
    "query getWishlistQuery($l:String){Wishlist{wishlistItems{elements{created offerId namespace offer(locale:$l){title keyImages{type url}}}}}}";
const UNLOCKED: &str = "query PlayerAchievement($e:String!,$s:String!){PlayerAchievement{playerAchievementGameRecordsBySandbox(epicAccountId:$e,sandboxId:$s){records{totalUnlocked playerAchievements{playerAchievement{unlocked unlockDate achievementName}}}}}}";

fn account(ctx: &Ctx, tok: &str) -> Result<String> {
    let id = json(ctx.http.get("https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/verify").bearer_auth(tok))?.s("/account_id");
    if id.is_empty() {
        bail!("Epic nennt kein Konto")
    }
    Ok(id)
}
pub(crate) fn exchange(ctx: &Ctx, page: &str) -> Option<String> {
    let tok = access(ctx).ok()??;
    let code = json(ctx.http.get("https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/exchange").bearer_auth(tok)).ok()?.s("/code");
    (!code.is_empty()).then(|| format!("https://www.epicgames.com/id/exchange?exchangeCode={}&redirectUrl={}", enc(&code), enc(page)))
}
pub(super) fn ask(ctx: &Ctx, tok: &str, query: &str, vars: Value) -> Result<Value> {
    use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
    static SHUT: AtomicI64 = AtomicI64::new(0);
    if SHUT.load(Relaxed) < now() {
        let r = ctx.http.post("https://launcher.store.epicgames.com/graphql").header("User-Agent", "EpicGamesLauncher/14.0.8-22004686+++Portal+Release-Live");
        match json(r.bearer_auth(tok).json(&json!({"query": query, "variables": vars}))) {
            Ok(mut v) if v["data"].is_object() => return Ok(v["data"].take()),
            Ok(_) => {}
            Err(e) if e.is::<AuthExpired>() => return Err(e),
            Err(e) if e.to_string().contains("antwortet mit 403") => SHUT.store(now() + 1800, Relaxed),
            Err(e) => return Err(e),
        }
    }
    crate::epic_store::gql(ctx, query, vars)
}
fn all_achievements(ctx: &Ctx, tok: &str, ns: &str) -> Result<Vec<Value>> {
    let lo = ctx.epic_lang();
    let v = crate::store::cached(ctx, &format!("epic_ach_{ns}_{lo}"), 30 * 86400, || {
        let v = ask(ctx, tok, ACHIEVEMENTS, json!({"s": ns, "l": lo}))?;
        if v["Achievement"].is_null() {
            bail!("Epic hat keine Erfolgsliste geschickt")
        }
        Ok(json!(v.arr("/Achievement/productAchievementsRecordBySandbox/achievements").iter().map(|a| a["achievement"].clone()).collect::<Vec<_>>()))
    })?;
    Ok(v.as_array().cloned().unwrap_or_default())
}
fn unlocked(ctx: &Ctx, tok: &str, id: &str, ns: &str) -> Result<Vec<(String, Option<i64>)>> {
    let v = ask(ctx, tok, UNLOCKED, json!({"e": id, "s": ns}))?;
    if v["PlayerAchievement"].is_null() {
        bail!("Epic hat keinen Spielstand geschickt")
    }
    let l = v.arr("/PlayerAchievement/playerAchievementGameRecordsBySandbox/records").iter().flat_map(|r| r.arr("/playerAchievements"));
    Ok(l.map(|a| a.at("/playerAchievement")).filter(|a| a["unlocked"] == true).map(|a| (a.s("/achievementName"), iso(&a.s("/unlockDate")))).collect())
}

fn stamps(v: &Value, id: &str, out: &mut std::collections::HashMap<String, i64>) {
    let when = |v: &Value| {
        let t = v.as_i64().map(|n| if n > 100_000_000_000 { n / 1000 } else { n }).or_else(|| iso(v.as_str()?));
        t.filter(|t| (1_262_304_000..=now() + 86400).contains(t))
    };
    let short = |s: &str| s.rsplit(':').next().unwrap_or(s).to_string();
    match v {
        Value::Array(l) => l.iter().for_each(|x| stamps(x, id, out)),
        Value::Object(o) => {
            let own = ["artifactId", "appName", "relationshipId", "key", "id"].iter().find_map(|k| o.get(*k)?.as_str()).unwrap_or(id);
            for (k, x) in o {
                match when(x) {
                    Some(t) => [short(k), short(own)].into_iter().filter(|k| !k.is_empty()).for_each(|k| {
                        let e = out.entry(k).or_insert(t);
                        *e = t.max(*e)
                    }),
                    None => stamps(x, k, out),
                }
            }
        }
        _ => {}
    }
}
fn launcher_log() -> std::collections::HashMap<String, i64> {
    let mut out = std::collections::HashMap::new();
    let Some(d) = env_dir("LOCALAPPDATA").map(|d| d.join("com.epicgames.eglv2")) else { return out };
    for f in ["last-played.json", "last_played.json", "recently-played.json", "recently_played.json"] {
        if let Some(v) = read_lossy(&d.join(f)).and_then(|t| serde_json::from_str(&t).ok()) {
            stamps(&v, "", &mut out)
        }
    }
    out
}
fn presence(v: &Value, l: &mut [Friend]) {
    let all: Vec<&Value> = v.as_array().into_iter().flatten().filter(|c| c.s("/circle") == "friends").flat_map(|c| c.arr("/presences")).collect();
    for f in l {
        let p = all.iter().find(|p| p.s("/accountId") == f.id);
        f.state = Some(match p.map(|p| p.s("/status")).unwrap_or_default().as_str() {
            "" | "offline" => "offline",
            "online" | "chat" => "online",
            _ => "away",
        });
        let Some(p) = p.filter(|_| f.state != Some("offline")) else { continue };
        let runs = p.arr("/perNs").iter().flat_map(|n| n.arr("/conns")).map(|c| c.s("/runningApp/displayName"));
        let named = p.arr("/perNs").iter().map(|n| n.s("/props/EOS_ProductName"));
        f.game = runs.chain(named).find(|g| !g.is_empty())
    }
}
fn times(ctx: &Ctx, tok: &str) -> Result<Times> {
    let id = account(ctx, tok)?;
    let v = json(ctx.http.get(&format!("https://library-service.live.use1a.on.epicgames.com/library/api/public/playtime/account/{id}/all")).bearer_auth(tok))?;
    let Some(l) = v.as_array() else { bail!("Epic hat keine Spielzeiten geschickt") };
    Ok(l.iter().map(|t| (t.s("/artifactId"), (t["totalTime"].as_u64().unwrap_or(0) / 60, None))).collect())
}
fn image(v: &Value, kinds: &[&str]) -> Option<String> {
    kinds.iter().find_map(|k| v.arr("/keyImages").iter().find(|i| i.s("/type") == *k).map(|i| i.s("/url"))).filter(|s| !s.is_empty())
}

impl Connector for Epic {
    fn info(&self) -> PlatformInfo {
        info("epic", "Epic Games", "#c9c9c9", true, "")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Epic Game Store", "Epic Games Store"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "com.epicgames.launcher", processes: &["EpicGamesLauncher.exe"], settle: 8 })
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(d) = env_dir("ProgramData") else { return Ok(vec![]) };
        let mut out = vec![];
        for f in std::fs::read_dir(d.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")).into_iter().flatten().flatten() {
            if f.path().extension().is_none_or(|x| x != "item") {
                continue;
            }
            let Some(v) = read_lossy(&f.path()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let app = v.s("/AppName");
            let main = v.s("/MainGameAppName");
            if app.is_empty() || (!main.is_empty() && main != app) || v.s("/CatalogNamespace") == "ue" || v["bIsIncompleteInstall"] == true {
                continue;
            }
            let dir = v.s("/InstallLocation");
            out.push(Entry {
                platform: "epic".into(),
                id: app,
                title: v.s("/DisplayName"),
                owned: true,
                installed: true,
                exe: Some(std::path::Path::new(&dir).join(v.s("/LaunchExecutable")).display().to_string()),
                install_dir: Some(dir),
                size: v["InstallSize"].as_u64(),
                extra: json!({"ns": v["CatalogNamespace"], "item": v["CatalogItemId"], "version": v["AppVersionString"]}),
                ..Default::default()
            });
        }
        Ok(out)
    }

    fn outdated(&self, ctx: &Ctx, l: &[Entry]) -> Result<Option<Vec<Outdated>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let v = crate::store::cached(ctx, "epic_assets", 3600, || {
            json(ctx.http.get("https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/public/assets/Windows?label=Live").bearer_auth(&tok))
        })?;
        let new: std::collections::HashMap<String, String> = v.as_array().into_iter().flatten().map(|a| (a.s("/appName"), a.s("/buildVersion"))).collect();
        Ok(Some(
            l.iter()
                .filter_map(|e| {
                    let n = new.get(&e.id).filter(|n| !n.is_empty())?;
                    let old = e.extra.s("/version");
                    (!old.is_empty() && old != *n).then(|| Outdated {
                        id: e.id.clone(),
                        size: None,
                        version: None,
                        uri: "com.epicgames.launcher://apps".into(),
                    })
                })
                .collect(),
        ))
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let mut records: Vec<Value> = vec![];
        let mut cursor = String::new();
        for _ in 0..200 {
            let mut u = "https://library-service.live.use1a.on.epicgames.com/library/api/public/items?includeMetadata=true".to_string();
            if !cursor.is_empty() {
                u += &format!("&cursor={}", enc(&cursor));
            }
            let v = json(ctx.http.get(&u).bearer_auth(&tok))?;
            records.extend(v.arr("/records").iter().cloned());
            cursor = v.s("/responseMetadata/nextCursor");
            if cursor.is_empty() {
                break;
            }
        }
        let (country, _, lang) = ctx.region();
        let meta = |ns: &str, item: &str| -> Value {
            let key = format!("epic_item_{item}");
            if let Some(m) = ctx.db.cached(&key, 45 * 86400) {
                return m;
            }
            let u = format!(
                "https://catalog-public-service-prod06.ol.epicgames.com/catalog/api/shared/namespace/{}/bulk/items?id={}&includeDLCDetails=false&includeMainGameDetails=true&country={country}&locale={lang}",
                enc(ns), enc(item)
            );
            match json(ctx.http.get(&u).bearer_auth(&tok)) {
                Ok(v) => {
                    let m = v[item].clone();
                    if m.is_object() {
                        ctx.db.cache(&key, &m);
                    }
                    m
                }
                Err(_) => Value::Null,
            }
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|t| {
            for _ in 0..6 {
                t.spawn(|| {
                    while let Some(r) = records.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        if r.s("/namespace") != "ue" {
                            meta(&r.s("/namespace"), &r.s("/catalogItemId"));
                        }
                    }
                });
            }
        });
        let old = ctx.db.entries()?;
        let mut out: Vec<Entry> = vec![];
        for r in &records {
            let (ns, item, app) = (r.s("/namespace"), r.s("/catalogItemId"), r.s("/appName"));
            if ns == "ue" || app.is_empty() || r.s("/sandboxType") == "PRIVATE" {
                continue;
            }
            let meta = meta(&ns, &item);
            if meta.is_null() {
                if let Some(o) = old.iter().find(|o| o.platform == "epic" && o.id == app && o.owned) {
                    out.push(Entry { installed: false, install_dir: None, ..o.clone() });
                    continue;
                }
            }
            let cat = |p: &str| meta.arr("/categories").iter().any(|c| c.s("/path").starts_with(p));
            if !meta["mainGameItem"].is_null() || cat("addons") || cat("digitalextras") || cat("engines") || cat("plugins") {
                continue;
            }
            let title = match meta.s("/title") {
                t if t.is_empty() => r.s("/sandboxName"),
                t => t,
            };
            if title.is_empty() || title == "Live" {
                continue;
            }
            out.push(Entry {
                platform: "epic".into(),
                id: app,
                title,
                owned: true,
                cover: image(&meta, &["DieselGameBoxTall", "OfferImageTall", "Thumbnail"]),
                hero: image(&meta, &["DieselGameBox", "DieselStoreFrontWide", "OfferImageWide"]),
                extra: json!({"ns": ns, "item": item, "since": iso(&r.s("/acquisitionDate"))}),
                ..Default::default()
            });
        }
        add_times(ctx, "epic", &mut out, times(ctx, &tok), |e| e.id.clone())?;
        let started = launcher_log();
        for e in &mut out {
            e.last_played = e.last_played.max(started.get(&e.id).copied())
        }
        if let Ok(id) = account(ctx, &tok) {
            add_progress(ctx, "epic", &mut out, |e| {
                let ns = e.extra.s("/ns");
                let all = all_achievements(ctx, &tok, &ns)?.len() as i64;
                if all == 0 {
                    return Ok(None);
                }
                let got = unlocked(ctx, &tok, &id, &ns)?;
                Ok(Some((got.len() as i64, all, got.iter().filter_map(|a| a.1).max())))
            })?
        }
        Ok(Some(out))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        let v = ask(ctx, &tok, PROFILE, json!({"e": account(ctx, &tok)?}))?;
        let p = v.at("/PlayerProfile/playerProfile");
        Ok(json!({"name": p["displayName"], "avatar": p.at("/avatar/medium")}))
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let me = crate::store::cached(ctx, "mates_epic_me", 86400, || Ok(json!([account(ctx, &tok)?])))?.s("/0");
        let mut l = known_friends(ctx, "epic", 1800, || {
            let v = json(ctx.http.get(&format!("https://friends-public-service-prod.ol.epicgames.com/friends/api/v1/{me}/summary")).bearer_auth(&tok))?;
            let Some(all) = v["friends"].as_array() else { bail!("Epic hat keine Freundesliste geschickt") };
            let mut out = vec![];
            for part in all.chunks(100) {
                let q: Vec<_> = part.iter().map(|f| ("accountId", f.s("/accountId"))).collect();
                let r = ctx.http.get("https://account-public-service-prod.ol.epicgames.com/account/api/public/account").bearer_auth(&tok).query(&q);
                let names = json(r)?;
                for f in part {
                    let id = f.s("/accountId");
                    let a = names.as_array().into_iter().flatten().find(|a| a.s("/id") == id).cloned().unwrap_or_default();
                    let other = a["externalAuths"].as_object().and_then(|o| o.values().map(|x| x.s("/externalDisplayName")).find(|n| !n.is_empty()));
                    let name = [a.s("/displayName"), f.s("/alias"), other.unwrap_or_default()].into_iter().find(|n| !n.is_empty());
                    out.extend(name.map(|name| Friend { id, name, ..Default::default() }))
                }
            }
            Ok(out)
        })?;
        if !l.is_empty() && super::epic_live::wanted(ctx) {
            super::epic_live::fill(ctx, &me, &mut l);
            return Ok(Some(l));
        }
        if l.is_empty() || ctx.db.cached("mates_epic_why", 6 * 3600).is_some() {
            return Ok(Some(l));
        }
        let u = format!("https://presence-public-service-prod.ol.epicgames.com/presence/api/v1/_/{me}/presence?circle=friends");
        match peek(ctx.http.get(&u).bearer_auth(&tok))? {
            (200, v) if v.is_array() => presence(&v, &mut l),
            (st, _) => mute_status(ctx, "epic", &st.to_string()),
        }
        Ok(Some(l))
    }
    fn wishlist(&self, ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let v = ask(ctx, &tok, WISHLIST, json!({"l": ctx.epic_lang()}))?;
        let Some(l) = v.at("/Wishlist/wishlistItems/elements").as_array() else { bail!("Epic hat keine Wunschliste geschickt") };
        let art = |o: &Value| {
            ["OfferImageWide", "DieselStoreFrontWide", "Thumbnail"]
                .iter()
                .find_map(|k| o.arr("/keyImages").iter().find(|i| i.s("/type") == *k).map(|i| i.s("/url")))
        };
        Ok(Some(
            l.iter()
                .filter(|w| !w.s("/offer/title").is_empty())
                .map(|w| json!({"title": w.at("/offer/title"), "epic_ns": w["namespace"], "image": art(&w["offer"]), "added": iso(&w.s("/created"))}))
                .collect(),
        ))
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        let ns = e.extra.s("/ns");
        let mine = unlocked(ctx, &tok, &account(ctx, &tok)?, &ns)?;
        Ok(all_achievements(ctx, &tok, &ns)?
            .iter()
            .map(|a| {
                let hit = mine.iter().find(|m| m.0 == a.s("/name"));
                let got = hit.is_some();
                let t = |k: &str| a[format!("{}{k}", if got { "unlocked" } else { "locked" })].clone();
                json!({"name": t("DisplayName"), "desc": t("Description"), "icon": t("IconLink"), "hidden": a["hidden"] == true && !got, "got": got, "at": hit.and_then(|h| h.1), "rare": a.at("/rarity/percent")})
            })
            .collect())
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("epic", REDIRECT, &["www.epicgames.com"], DRIVER)
    }
    fn browser_login(&self, _: &Ctx) -> Option<String> {
        Some(format!("https://www.epicgames.com/id/login?redirectUrl={}", enc(REDIRECT)))
    }
    fn from_text(&self, t: &str) -> Option<Value> {
        let c = serde_json::from_str::<Value>(t.trim()).ok().map(|v| v.s("/authorizationCode")).filter(|c| !c.is_empty()).or_else(|| {
            t.split("authorizationCode").nth(1).unwrap_or(t).split(|c: char| !c.is_ascii_alphanumeric()).find(|w| w.len() == 32).map(str::to_string)
        })?;
        Some(json!({"code": c}))
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        token(ctx, &[("grant_type", "authorization_code"), ("code", &p.s("/code")), ("token_type", "eg1")]).map(|_| ())
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let app = match (e.extra.s("/ns"), e.extra.s("/item")) {
            (n, i) if !n.is_empty() && !i.is_empty() => format!("{n}%3A{i}%3A{}", enc(&e.id)),
            _ => enc(&e.id),
        };
        Ok(Launch::uri(match a {
            Action::Play => format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"),
            Action::Install => format!("com.epicgames.launcher://apps/{app}?action=install"),
            Action::Uninstall => "com.epicgames.launcher://apps".into(),
            Action::Store => format!("https://store.epicgames.com/browse?q={}", enc(&e.title)),
        }))
    }
    fn store_uri(&self, u: &url::Url) -> Option<String> {
        if !matches!(u.host_str()?, "store.epicgames.com" | "www.epicgames.com") {
            return None;
        }
        let p: Vec<&str> = u.path().split('/').filter(|s| !s.is_empty()).collect();
        let i = p.iter().position(|s| matches!(*s, "p" | "bundles" | "product"))?;
        let kind = if p[i] == "bundles" { "bundles" } else { "p" };
        Some(format!("com.epicgames.launcher://store/{kind}/{}", p.get(i + 1)?))
    }
}
#[test]
fn eingefuegter_code() {
    let c = "0123456789abcdef0123456789abcdef";
    for t in [
        format!("{{\"redirectUrl\":\"https://localhost/launcher/authorized?code={c}\",\"authorizationCode\":\"{c}\",\"sid\":null}}"),
        format!(" {c}\n"),
        format!("\"{c}\""),
        format!("sid: ffffffffffffffffffffffffffffffff authorizationCode\t\"{c}\""),
    ] {
        assert_eq!(Epic.from_text(&t).unwrap()["code"], c);
    }
    assert!(Epic.from_text("{\"authorizationCode\":null}").is_none() && Epic.from_text("").is_none());
}

#[test]
fn zuletzt_gestartet() {
    let mut o = Default::default();
    stamps(
        &json!({"schemaVersion": 1, "entries": {"n:i:Heron": 1_790_000_000_123i64, "Macaw": {"lastPlayed": "2026-09-21T14:13:20Z", "count": 3}}}),
        "",
        &mut o,
    );
    stamps(&json!([{"artifactId": "Kiwi", "at": 1_780_000_000}, {"artifactId": "Kiwi", "at": 1_770_000_000}]), "", &mut o);
    assert_eq!((o["Heron"], o["Macaw"], o["Kiwi"]), (1_790_000_000, 1_790_000_000, 1_780_000_000));
}
