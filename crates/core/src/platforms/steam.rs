use super::*;
use crate::{
    http::{fine, json, send, AuthExpired, J},
    steam_api,
    sys::*,
    vdf,
};
use serde_json::json;
use std::path::{Path, PathBuf};

pub struct Steam;

const START: &str = "https://store.steampowered.com/explore/";
const DRIVER: &str = r#"
if(!location.pathname.startsWith('/login')){(async()=>{
  const conf=k=>{ try{ return JSON.parse(document.querySelector('#application_config').getAttribute(k))||{}; }catch{ return {}; } };
  for(let i=0;i<20;i++){
    let t=conf('data-store_user_config').webapi_token;
    if(!t && i%4===1) try{ t=((await PF.get('/pointssummary/ajaxgetasyncconfig'))||{}).data?.webapi_token; }catch{}
    if(t) return PF.done({token:t});
    if(i>2 && conf('data-userinfo').logged_in===false) return PF.go('https://store.steampowered.com/login/?redir=explore%2F&redir_ssl=1');
    await new Promise(r=>setTimeout(r,500));
  }
})();}
"#;

fn from_cookie(v: &str) -> Option<Value> {
    let v = v.replace("%7C", "|").replace("%7c", "|");
    let t = v.split("||").nth(1)?;
    let c = jwt_claims(t);
    (!c.s("/sub").is_empty() && c["exp"].as_i64()? > now() + 60).then(|| json!({"token": t}))
}

pub fn root() -> Option<PathBuf> {
    reg_str(Hive::Hkcu, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| reg_str(Hive::Hklm, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))
        .map(PathBuf::from)
}
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![root.to_path_buf()];
    if let Some(t) = read_lossy(&root.join("steamapps").join("libraryfolders.vdf")) {
        if let Some(f) = vdf::parse(&t).get("libraryfolders") {
            for x in f.values() {
                let p = match x {
                    vdf::Vdf::Str(s) => Some(s.as_str()),
                    m => m.str("path"),
                };
                if let Some(p) = p.map(PathBuf::from).filter(|p| p.join("steamapps").is_dir()) {
                    if !v.iter().any(|q| q.display().to_string().replace('/', "\\").eq_ignore_ascii_case(&p.display().to_string().replace('/', "\\"))) {
                        v.push(p)
                    }
                }
            }
        }
    }
    v
}
pub fn cover(id: &str) -> String {
    steam_api::image(id, "library_600x900.jpg")
}
pub fn hero(id: &str) -> String {
    steam_api::image(id, "library_hero.jpg")
}

fn entry(id: String, title: String) -> Entry {
    Entry { platform: "steam".into(), cover: Some(cover(&id)), hero: Some(hero(&id)), id, title, owned: true, extra: json!({}), ..Default::default() }
}

fn manifests() -> Vec<(PathBuf, vdf::Vdf)> {
    let Some(root) = root() else { return vec![] };
    libraries(&root)
        .into_iter()
        .map(|l| l.join("steamapps"))
        .flat_map(|apps| {
            std::fs::read_dir(&apps)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| {
                    let n = f.file_name().to_string_lossy().to_string();
                    n.starts_with("appmanifest_") && n.ends_with(".acf")
                })
                .filter_map(|f| Some((apps.clone(), vdf::parse(&read_lossy(&f.path())?))))
                .collect::<Vec<_>>()
        })
        .collect()
}

impl Connector for Steam {
    fn info(&self) -> PlatformInfo {
        info("steam", "Steam", "#66c0f4", true, "")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Steam"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "steam", processes: &["steam.exe"], settle: 6 })
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out = vec![];
        for (apps, v) in manifests() {
            let Some(a) = v.get("appstate") else { continue };
            let (Some(id), Some(name)) = (a.str("appid"), a.str("name")) else { continue };
            if id == "228980" || name.starts_with("Proton ") || name.starts_with("Steam Linux Runtime") {
                continue;
            }
            let flags: u32 = a.str("stateflags").and_then(|s| s.parse().ok()).unwrap_or(0);
            if flags & 4 == 0 {
                continue;
            }
            out.push(Entry {
                installed: true,
                install_dir: a.str("installdir").map(|d| apps.join("common").join(d).display().to_string()),
                size: a.str("sizeondisk").and_then(|s| s.parse().ok()),
                last_played: a.str("lastplayed").and_then(|s| s.parse().ok()).filter(|t| *t > 0),
                ..entry(id.into(), name.into())
            });
        }
        Ok(out)
    }

    fn outdated(&self, _: &Ctx, l: &[Entry]) -> Result<Option<Vec<Outdated>>> {
        Ok(Some(
            manifests()
                .iter()
                .filter_map(|(_, v)| v.get("appstate"))
                .filter_map(|a| {
                    let num = |k: &str| a.str(k).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    let id = a.str("appid").filter(|i| l.iter().any(|e| e.id == *i))?;
                    let target = num("targetbuildid");
                    (num("stateflags") & 2 != 0 || target != 0 && target != num("buildid")).then(|| Outdated {
                        id: id.into(),
                        size: Some(num("bytestodownload").saturating_sub(num("bytesdownloaded"))).filter(|s| *s > 0),
                        version: None,
                        uri: "steam://open/downloads".into(),
                    })
                })
                .collect(),
        ))
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(s) = ctx.db.secret("steam") else { return Ok(None) };
        let token = s["token"].as_str().unwrap_or("");
        let sid = jwt_claims(token).s("/sub");
        if sid.is_empty() {
            return Err(AuthExpired.into());
        }
        let r = send(ctx.http.get("https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/").query(&[
            ("access_token", token),
            ("steamid", &sid),
            ("include_appinfo", "1"),
            ("include_played_free_games", "1"),
            ("language", "english"),
        ]))?;
        if r.status() == 401 || r.status() == 403 {
            return Err(AuthExpired.into());
        }
        let v: Value = fine(r)?.json()?;
        let games = v.arr("/response/games");
        if games.is_empty() && v.at("/response/game_count").is_null() {
            return Err(AuthExpired.into());
        }
        let mut list: Vec<Entry> = games
            .iter()
            .filter(|g| !g.s("/name").is_empty())
            .map(|g| Entry {
                playtime_min: g["playtime_forever"].as_u64().unwrap_or(0),
                last_played: g["rtime_last_played"].as_i64().filter(|t| *t > 0),
                extra: serde_json::json!({"recent": g["playtime_2weeks"]}),
                ..entry(g.s("/appid"), g.s("/name"))
            })
            .collect();
        let lent = family(ctx, token, &sid, &list);
        ctx.db.set_kv("family_error", &lent.as_ref().err().map(|e| format!("{e:#}")))?;
        list.extend(match lent {
            Ok(l) => l,
            Err(_) => ctx.db.entries()?.into_iter().filter(|e| e.platform == "steam" && e.lent() && list.iter().all(|x| x.id != e.id)).map(away).collect(),
        });
        let q = [("access_token", token), ("min_last_played", "0")];
        let seen = json(ctx.http.get("https://api.steampowered.com/IPlayerService/ClientGetLastPlayedTimes/v1/").query(&q));
        if seen.is_err() {
            for o in ctx.db.entries()?.into_iter().filter(|o| o.platform == "steam") {
                if let Some(e) = list.iter_mut().find(|e| e.id == o.id) {
                    e.extra["first"] = o.extra["first"].clone();
                    if e.lent() {
                        (e.playtime_min, e.last_played, e.extra["recent"]) = (o.playtime_min, o.last_played, o.extra["recent"].clone())
                    }
                }
            }
        }
        let seen = seen.unwrap_or_default();
        for t in seen.arr("/response/games") {
            if let Some(e) = list.iter_mut().find(|e| e.id == t.s("/appid")) {
                e.extra["first"] = json!(t["first_playtime"].as_i64().filter(|t| *t > 0));
                if e.lent() {
                    e.playtime_min = t["playtime_forever"].as_u64().unwrap_or(0);
                    e.last_played = t["last_playtime"].as_i64().filter(|t| *t > 0);
                    e.extra["recent"] = t["playtime_2weeks"].clone()
                }
            }
        }
        artwork(ctx, &mut list);
        crate::profile::steam_progress(ctx, &mut list);
        Ok(Some(list))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        crate::profile::me(ctx)
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        crate::profile::steam_friends(ctx)
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        crate::profile::game_achievements(ctx, &e.id)
    }
    fn wishlist(&self, ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        let Some(s) = ctx.db.secret("steam") else { return Ok(None) };
        let token = s.s("/token");
        let sid = jwt_claims(&token).s("/sub");
        let v = json(ctx.http.get("https://api.steampowered.com/IWishlistService/GetWishlist/v1/").query(&[("access_token", &token), ("steamid", &sid)]))?;
        let none = vec![];
        let l = match v.at("/response/items").as_array() {
            Some(l) => l,
            None => {
                let n = json(
                    ctx.http
                        .get("https://api.steampowered.com/IWishlistService/GetWishlistItemCount/v1/")
                        .query(&[("access_token", &token), ("steamid", &sid)]),
                )?;
                if !n["response"].is_object() || n.at("/response/count").as_i64().unwrap_or(0) > 0 {
                    return Ok(None);
                }
                &none
            }
        };
        let mut out = vec![];
        for part in l.chunks(50) {
            let ids: Vec<String> = part.iter().map(|i| i.s("/appid")).collect();
            for i in &steam_api::items(ctx, &ids, json!({"include_assets": true}))? {
                let Some(mut w) = store_item(ctx, i) else { continue };
                w["added"] = part.iter().find(|p| p.s("/appid") == i.s("/appid")).map(|p| p["date_added"].clone()).unwrap_or_default();
                out.push(w);
            }
        }
        Ok(Some(out))
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        let cookie = CookieRule { url: "https://store.steampowered.com/", name: "steamLoginSecure", parse: from_cookie };
        login("steam", START, &["store.steampowered.com"], DRIVER).map(|l| WebLogin { cookie: Some(cookie), ..l })
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        if jwt_claims(p["token"].as_str().unwrap_or("")).s("/sub").is_empty() {
            bail!("Steam hat kein gültiges Token geliefert")
        }
        ctx.db.set_secret("steam", p)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(Launch::uri(match a {
            Action::Play => format!("steam://rungameid/{}", e.id),
            Action::Install => format!("steam://install/{}", e.id),
            Action::Uninstall => format!("steam://uninstall/{}", e.id),
            Action::Store => format!("https://store.steampowered.com/app/{}", e.id),
        }))
    }
    fn store_uri(&self, u: &url::Url) -> Option<String> {
        if u.host_str()? != "store.steampowered.com" {
            return None;
        }
        let p: Vec<&str> = u.path().split('/').filter(|s| !s.is_empty()).collect();
        match p.as_slice() {
            ["app", id, ..] if id.chars().all(|c| c.is_ascii_digit()) => Some(format!("steam://store/{id}")),
            _ => Some(format!("steam://openurl/https://store.steampowered.com{}", u.path())),
        }
    }
}

fn away(e: Entry) -> Entry {
    Entry { installed: false, install_dir: None, size: None, ..e }
}

fn family(ctx: &Ctx, token: &str, me: &str, own: &[Entry]) -> Result<Vec<Entry>> {
    if ctx.db.kv::<Value>("settings").is_some_and(|s| s["family"] == false) {
        return Ok(vec![]);
    }
    let ask = |m: &str, q: &[(&str, &str)]| {
        json(ctx.http.get(&format!("https://api.steampowered.com/IFamilyGroupsService/{m}/v1/")).query(&[("access_token", token)]).query(q))
    };
    let g = ask("GetFamilyGroupForUser", &[("steamid", me), ("include_family_group_response", "true")])?;
    let id = g.s("/response/family_groupid");
    if id.is_empty() || id == "0" || g.at("/response/is_not_member_of_any_group") == true {
        ctx.db.del("kv", "steam_family")?;
        return Ok(vec![]);
    }
    let v = ask(
        "GetSharedLibraryApps",
        &[("family_groupid", &id), ("include_own", "true"), ("include_excluded", "false"), ("language", "english"), ("steamid", me)],
    )?;
    let apps = v.at("/response/apps").as_array().context("Steam antwortet nicht wie erwartet")?;
    let owners = |a: &Value| a.arr("/owner_steamids").iter().map(|o| o.s("")).collect::<Vec<_>>();
    let mut people: Vec<String> = g.arr("/response/family_group/members").iter().map(|m| m.s("/steamid")).chain(apps.iter().flat_map(owners)).collect();
    people.sort();
    people.dedup();
    ctx.db.set_kv("steam_family", &people)?;
    let names: std::collections::HashMap<String, Value> =
        crate::profile::persons(ctx, token, &people).unwrap_or_default().into_iter().map(|p| (p.s("/id"), p["name"].clone())).collect();
    let have: std::collections::HashSet<&str> = own.iter().map(|e| e.id.as_str()).collect();
    Ok(apps
        .iter()
        .filter(|a| a["app_type"].as_i64().unwrap_or(1) == 1 && a["exclude_reason"].as_i64().unwrap_or(0) == 0 && !a.s("/name").is_empty())
        .filter(|a| !have.contains(a.s("/appid").as_str()) && !owners(a).iter().any(|o| o == me))
        .map(|a| {
            let who = owners(a);
            let extra = json!({"pass": true, "copies": who.len(), "family": who.iter().filter_map(|o| names.get(o)).collect::<Vec<_>>()});
            Entry { extra, ..entry(a.s("/appid"), a.s("/name")) }
        })
        .collect())
}

pub fn store_item(ctx: &Ctx, i: &Value) -> Option<Value> {
    let (title, id) = (i.s("/name"), i.s("/appid"));
    if title.is_empty() || id.is_empty() || i["visible"] == false {
        return None;
    }
    let cent = |k: &str| i.s(&format!("/best_purchase_option/{k}")).parse::<f64>().ok().map(|c| c / 100.0);
    let price = if i["is_free"] == true { Some(0.0) } else { cent("final_price_in_cents") };
    Some(
        json!({"title": title, "steam": id, "image": steam_api::asset(i, "header"), "large": steam_api::asset(i, "main_capsule"), "price": price, "regular": cent("original_price_in_cents").or(price),
        "cut": i.at("/best_purchase_option/discount_pct").as_i64().unwrap_or(0), "currency": ctx.cash("steam"), "shop": "Steam"}),
    )
}

pub fn deals(ctx: &Ctx, page: u64) -> Result<Value> {
    const N: u64 = 40;
    let v = steam_api::query(
        ctx,
        json!({
            "start": page * N, "count": N, "sort": 10,
            "filters": {"released_only": true, "type_filters": {"include_games": true}, "price_filters": {"min_discount_percent": 10}}
        }),
        json!({"include_assets": true}),
    )?;
    let items: Vec<Value> = v.arr("/store_items").iter().filter_map(|i| store_item(ctx, i)).collect();
    Ok(json!({"items": items, "more": (page + 1) * N < v.at("/metadata/total_matching_records").as_u64().unwrap_or(0)}))
}

pub fn boxart(ctx: &Ctx, ids: &[String]) -> Value {
    Value::Object(steam_api::remember(ctx, "steam_box", ids, json!({"include_assets": true}), json!([null, null]), |i| {
        json!([steam_api::asset(i, "library_capsule"), steam_api::asset(i, "header")])
    }))
}

pub fn calendar(ctx: &Ctx) -> Result<(Value, bool)> {
    let get = |sort: u64, count: u64| {
        steam_api::query(
            ctx,
            json!({"start": 0, "count": count, "sort": sort, "filters": {"coming_soon_only": true, "type_filters": {"include_games": true}}}),
            json!({"include_assets": true, "include_release": true}),
        )
    };
    let lists: Vec<Result<Value>> = std::thread::scope(|t| {
        [(12, 500), (10, 500), (11, 500), (20, 1000)]
            .map(|(s, n)| t.spawn(move || get(s, n)))
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| bail!("Abbruch")))
            .collect()
    });
    if lists.iter().all(|l| l.is_err()) {
        return lists.into_iter().next().unwrap().map(|v| (v, false));
    }
    let whole = lists.iter().all(|l| l.is_ok());
    let mut out: std::collections::BTreeMap<String, Value> = Default::default();
    for l in lists.iter().flatten() {
        for (n, i) in l.arr("/store_items").iter().enumerate() {
            let id = i.s("/appid");
            if let Some(o) = out.get_mut(&id) {
                if o["rank"].as_u64() > Some(n as u64) {
                    o["rank"] = json!(n)
                }
                continue;
            }
            let Some(at) = i.at("/release/steam_release_date").as_i64().filter(|t| *t > now() - 86400) else { continue };
            let prec = match i.s("/release/coming_soon_display").as_str() {
                "date_full" => "day",
                "date_month" => "month",
                "date_quarter" => "quarter",
                _ => continue,
            };
            let Some(w) = store_item(ctx, i) else { continue };
            out.insert(
                id,
                json!({
                    "title": w["title"], "steam": w["steam"], "image": w["image"], "at": at, "prec": prec, "rank": n,
                    "early": i.at("/release/is_early_access") == true
                }),
            );
        }
    }
    let mut l: Vec<Value> = out.into_values().collect();
    l.sort_by_key(|i| i["rank"].as_u64());
    Ok((json!(l), whole))
}

fn artwork(ctx: &Ctx, list: &mut [Entry]) {
    let ids: Vec<String> = list.iter().map(|e| e.id.clone()).collect();
    let known = steam_api::remember(ctx, "steam_art", &ids, json!({"include_assets": true}), json!([null, null]), |i| {
        json!([steam_api::asset(i, "library_capsule"), steam_api::asset(i, "library_hero")])
    });
    for e in list {
        if let Some(a) = known.get(&e.id) {
            if let Some(c) = a[0].as_str() {
                e.cover = Some(c.into())
            }
            if let Some(c) = a[1].as_str() {
                e.hero = Some(c.into())
            }
        }
    }
}

#[test]
fn cookie_mit_token() {
    use base64::Engine;
    let t = |exp: i64| format!("e30.{}.sig", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json!({"sub": "7656", "exp": exp}).to_string()));
    assert_eq!(from_cookie(&format!("7656%7C%7C{}", t(now() + 9000))).unwrap()["token"], t(now() + 9000).as_str());
    assert!(from_cookie(&format!("7656||{}", t(now() - 5))).is_none(), "abgelaufen");
    assert!(from_cookie("").is_none() && from_cookie("7656||kaputt").is_none());
}
