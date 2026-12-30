use crate::{
    extras,
    http::{json, J},
    model::WebLogin,
    platforms::{self, Ctx},
    profile, steam_api, store, sys,
};
use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

const DAY: i64 = 86400;
const SHOP: &str = "https://store.steampowered.com";
const MULTI: [i64; 9] = [1, 9, 24, 27, 36, 37, 38, 39, 49];
const COOP: [i64; 4] = [9, 24, 38, 39];

pub fn demo(i: &Value) -> Option<i64> {
    i.at("/related_items/demo_appid/0").as_i64().or(i.at("/related_items/standalone_demo_appid/0").as_i64())
}
pub fn early(i: &Value) -> bool {
    (i["is_early_access"] == true || i.at("/release/is_early_access") == true) && i.at("/release/is_coming_soon") != true
}
fn known(ctx: &Ctx) -> Map<String, Value> {
    ctx.db.kv("radar").unwrap_or_default()
}
fn learn(ctx: &Ctx, ids: &[String]) -> Map<String, Value> {
    let (old, now) = (known(ctx), sys::now());
    let want: Vec<&String> =
        ids.iter().filter(|i| old.get(*i).is_none_or(|k| k["at"].as_i64() < Some(now - 20 * 3600))).collect::<HashSet<_>>().into_iter().collect();
    for part in want.chunks(50) {
        let Ok(l) = steam_api::items(ctx, part, json!({"include_release": true, "include_related_items": true})) else { break };
        let edit = ctx.db.edit();
        let mut all = known(ctx);
        for i in l.iter().filter(|i| i["release"].is_object()) {
            let id = i.s("/appid");
            let was = all.get(&id).map(|k| k["was"].clone()).unwrap_or_default();
            all.insert(
                id,
                json!({"at": now, "title": i["name"], "ea": early(i), "soon": i.at("/release/is_coming_soon") == true, "demo": demo(i),
                "since": i.at("/release/steam_release_date").as_i64().filter(|t| *t > 0), "was": was}),
            );
        }
        for i in part {
            all.entry((*i).clone()).or_insert(json!({}))["at"] = json!(now)
        }
        let _ = ctx.db.set_kv("radar", &all);
        drop(edit);
        if !ctx.http.mocked() {
            std::thread::sleep(std::time::Duration::from_millis(150))
        }
    }
    known(ctx)
}

fn patched(ctx: &Ctx, id: &str) -> Option<Value> {
    let ask = |more: &str| {
        json(
            ctx.http
                .get(&format!("https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={id}&maxlength=1&feeds=steam_community_announcements{more}")),
        )
    };
    store::cached(ctx, &format!("patch_{id}"), DAY, || {
        let (all, tagged) = (ask("&count=30")?, ask("&count=1&tags=patchnotes")?);
        let last =
            |v: &Value, patch: bool| v.arr("/appnews/newsitems").iter().filter(|n| !patch || extras::is_patch(n)).filter_map(|n| n["date"].as_i64()).max();
        Ok(json!({"at": last(&all, true).max(last(&tagged, true)), "said": last(&all, false)}))
    })
    .ok()
}
pub fn states(ctx: &Ctx, ids: &[String]) -> Value {
    let all = learn(ctx, ids);
    let mut out: Vec<(String, Value)> = ids.iter().filter_map(|i| Some((i.clone(), all.get(i).filter(|k| k["title"].is_string())?.clone()))).collect();
    let part = out.len().div_ceil(6).max(1);
    std::thread::scope(|t| {
        for l in out.chunks_mut(part) {
            t.spawn(move || {
                for (id, k) in l.iter_mut().filter(|x| x.1["ea"] == true) {
                    k["patch"] = json!(patched(ctx, id))
                }
            });
        }
    });
    Value::Object(out.into_iter().collect())
}
pub fn changes(ctx: &Ctx, wish: &[String], own: &[String]) -> Result<Vec<(&'static str, String, String)>> {
    let ids: Vec<String> = wish.iter().chain(own).cloned().collect();
    learn(ctx, &ids);
    let _edit = ctx.db.edit();
    let (mut all, mut out) = (known(ctx), vec![]);
    for id in ids.iter().collect::<HashSet<_>>() {
        let Some(k) = all.get_mut(id).filter(|k| k["title"].is_string()) else { continue };
        let (was, title, demo) = (k["was"].clone(), k.s("/title"), k["demo"].is_number());
        if was["ea"] == true && k["ea"] == false && k["soon"] == false {
            out.push(("early", id.clone(), title.clone()))
        }
        if was["demo"] == false && demo && wish.contains(id) {
            out.push(("demo", id.clone(), title))
        }
        k["was"] = json!({"ea": k["ea"], "demo": demo || was["demo"] == true})
    }
    ctx.db.set_kv("radar", &all)?;
    out.sort();
    Ok(out)
}

const OWNED: &str = r#"
if(!window.__pfd){window.__pfd=1;(async()=>{
  const login=location.pathname.startsWith('/login');
  if(login){ if(SILENT) setTimeout(()=>PF.done({out:true}),6000); return; }
  let own=[], err='';
  for(let i=0;i<4&&!own.length;i++){
    if(i) await new Promise(r=>setTimeout(r,1200));
    try{ own=((await (await fetch('/dynamicstore/userdata/?t='+Date.now(),{credentials:'include',cache:'no-store'})).json()).rgOwnedApps)||[]; err=''; }catch(e){ err=String(e&&e.message||e); }
  }
  if(own.length) return PF.done({own:own.join('.')});
  if(SILENT||err) return PF.done({out:true,err});
  PF.go('https://store.steampowered.com/login/?redir=about%2F&redir_ssl=1');
})();}
"#;
pub fn page(silent: bool) -> Option<WebLogin> {
    platforms::login("steam", "https://store.steampowered.com/about/", &["store.steampowered.com"], &OWNED.replace("SILENT", &silent.to_string()))
}
pub fn dlc(ctx: &Ctx, id: &str) -> Result<Value> {
    let game: u64 = id.parse().context("Ungültige Nummer")?;
    store::cached(ctx, &format!("dlc_{id}_{}", ctx.region().0), DAY, || {
        let v = json(ctx.http.get(&format!("{SHOP}/dlc/{id}/ajaxgetdlclist")))?;
        let extra = |n: &str| ["soundtrack", "artbook", "wallpaper"].iter().any(|w| n.to_lowercase().contains(w));
        let ids: Vec<String> = v.arr("/dlcs").iter().filter(|d| !extra(&d.s("/name"))).map(|d| d.s("/appid")).take(400).collect();
        if ids.is_empty() {
            return Ok(json!({"list": [], "sets": []}));
        }
        let mut list = vec![];
        for part in ids.chunks(50) {
            for i in steam_api::items(ctx, part, json!({"include_release": true, "include_assets": true, "include_reviews": true}))? {
                let soon = i.at("/release/is_coming_soon") == true;
                let Some(mut o) = platforms::steam_item(ctx, &i).filter(|o| soon || o["price"].is_number()) else { continue };
                o["soon"] = json!(soon);
                o["n"] = i.at("/reviews/summary_filtered/review_count").clone();
                list.push(o)
            }
        }
        list.sort_by_key(|o| std::cmp::Reverse(o["n"].as_i64()));
        let there: HashSet<String> = list.iter().map(|o| o.s("/steam")).collect();
        let ask = |ids: Value, data: Value| {
            let context = json!({"language": "english", "country_code": ctx.region().0});
            steam_api::ask(ctx, "IStoreBrowseService/GetItems", json!({"ids": ids, "context": context, "data_request": data}))
        };
        let v = ask(json!([{"appid": game}]), json!({"include_all_purchase_options": true}))?;
        let kind = |p: &Value| if p["packageid"].is_number() { "packageid" } else { "bundleid" };
        let offers: Vec<Value> = v.arr("/store_items/0/purchase_options").iter().filter(|p| p[kind(p)].is_number()).take(40).cloned().collect();
        let mut sets = vec![];
        if !offers.is_empty() {
            let v = ask(json!(offers.iter().map(|p| json!({kind(p): p[kind(p)]})).collect::<Vec<_>>()), json!({"include_included_items": true}))?;
            for p in &offers {
                let k = kind(p);
                let same = |x: &&Value| x["id"] == p[k] && (x["item_type"] == 2) == (k == "bundleid");
                let Some(x) = v.arr("/store_items").iter().find(same) else { continue };
                let apps = x.arr("/included_items/included_apps");
                let has = |a: &Value| a["appid"].as_u64() == Some(game);
                let dlc: Vec<String> = apps.iter().map(|a| a.s("/appid")).filter(|a| there.contains(a)).collect();
                let Ok(cents) = p.s("/final_price_in_cents").parse::<f64>() else { continue };
                if dlc.is_empty() || !apps.iter().any(has) || apps.iter().any(|a| a["type"].as_i64().unwrap_or(0) == 0 && !has(a)) {
                    continue;
                }
                let path = if k == "bundleid" { "bundle" } else { "sub" };
                sets.push(json!({"title": p["purchase_option_name"], "price": cents / 100.0, "currency": ctx.cash("steam"), "dlc": dlc,
                    "bundle": k == "bundleid", "url": format!("{SHOP}/{path}/{}/", p[k])}))
            }
        }
        Ok(json!({"list": list, "sets": sets}))
    })
}

pub fn round(ctx: &Ctx, ids: &[String]) -> Result<Value> {
    let mut libs: Vec<(String, HashMap<String, u64>)> = vec![];
    let mine = ctx.db.entries()?.into_iter().filter(|e| e.platform == "steam" && !e.lent());
    libs.push(("me".into(), mine.map(|e| (e.id, e.playtime_min)).collect()));
    let mut closed = vec![];
    for id in ids.iter().take(6) {
        match profile::friend_games(ctx, id)?.as_object() {
            Some(l) => libs.push((id.clone(), l.iter().map(|(k, m)| (k.clone(), m.as_u64().unwrap_or(0))).collect())),
            None => closed.push(id),
        }
    }
    if libs.len() < 2 {
        return Ok(json!({"list": [], "closed": closed}));
    }
    let mut games: BTreeMap<&String, (usize, u64)> = BTreeMap::new();
    for (g, m) in libs.iter().flat_map(|l| &l.1) {
        let e = games.entry(g).or_default();
        *e = (e.0 + 1, e.1 + m);
    }
    let mut some: Vec<_> = games.iter().filter(|g| g.1 .0 < libs.len()).map(|(g, n)| (*n, (*g).clone())).collect();
    some.sort_by(|a, b| b.cmp(a));
    let wish: Vec<String> = ctx.db.table("wishlist")?.iter().map(|w| w.1.s("/steam")).filter(|i| !i.is_empty() && !games.contains_key(i)).take(150).collect();
    let mut want: Vec<String> = some.into_iter().take(250).map(|x| x.1).chain(wish.iter().cloned()).collect();
    want.sort();
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (&want, ctx.region().0).hash(&mut hash);
    let found = store::cached(ctx, &format!("round_{:x}", hash.finish()), 3 * 3600, || {
        let mut out = vec![];
        for part in want.chunks(50) {
            for i in steam_api::items(ctx, part, json!({"include_basic_info": true, "include_assets": true, "include_release": true}))? {
                let modes: Vec<i64> = i.arr("/categories/supported_player_categoryids").iter().filter_map(|c| c.as_i64()).collect();
                if i.at("/release/is_coming_soon") == true || !modes.iter().any(|m| MULTI.contains(m)) {
                    continue;
                }
                if let Some(mut o) = platforms::steam_item(ctx, &i).filter(|o| o["price"].is_number()) {
                    o["coop"] = json!(modes.iter().any(|m| COOP.contains(m)));
                    out.push(o)
                }
            }
        }
        Ok(json!(out))
    })?;
    let list: Vec<Value> = found
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let (mut o, id) = (o.clone(), o.s("/steam"));
            let own: Vec<&str> = libs.iter().filter(|l| l.1.contains_key(&id)).map(|l| l.0.as_str()).collect();
            o["cost"] = json!((o["price"].as_f64().unwrap_or(0.0) * (libs.len() - own.len()) as f64 * 100.0).round() / 100.0);
            o["minutes"] = json!(libs.iter().filter_map(|l| l.1.get(&id)).sum::<u64>());
            o["wish"] = json!(wish.contains(&id));
            o["own"] = json!(own);
            o
        })
        .collect();
    Ok(json!({"list": list, "closed": closed}))
}
