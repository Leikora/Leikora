use crate::{
    db::Session,
    http::{json, json_unless, J},
    model::{norm, Entry},
    platforms::{self, Ctx, Friend},
    purchases, steam_api, store, sys,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

const API: &str = "https://api.steampowered.com";

pub fn note_progress(ctx: &Ctx, platform: &str, old: &[Entry], new: &[Entry]) -> Result<()> {
    let before: HashMap<&str, &Entry> = old.iter().map(|e| (e.id.as_str(), e)).collect();
    let now = sys::now();
    if ctx.db.kv::<i64>("track_since").is_none() {
        ctx.db.set_kv("track_since", &now)?
    }
    let first = !ctx.db.knows(platform)?;
    let had: HashSet<String> = old.iter().filter(|e| !e.lent()).map(|e| norm(&e.title)).collect();
    let timed = old.iter().any(|e| e.playtime_min > 0);
    for e in new {
        if let Some(o) = before.get(e.id.as_str()).filter(|o| timed && e.playtime_min > o.playtime_min && e.lent() == o.lent()) {
            let at = e.last_played.filter(|t| *t <= now && *t > now - 60 * 86400).unwrap_or(now);
            ctx.db.add_play(&norm(&e.title), platform, at, (e.playtime_min - o.playtime_min) as i64)?;
        }
        if e.lent() {
            continue;
        }
        ctx.db.seen(platform, &e.id, &norm(&e.title), if first || had.contains(&norm(&e.title)) { 0 } else { now })?;
    }
    Ok(())
}

pub fn activity(ctx: &Ctx) -> Result<Value> {
    let ses = ctx.db.sessions()?;
    let since = ctx.db.kv::<i64>("track_since");
    let kind = |s: &Session| match s.src.as_str() {
        "" => json!(true),
        "nintendo" => json!(3),
        _ => json!(2),
    };
    let mut log: Vec<Value> = ses.iter().filter(|s| s.secs >= 60).map(|s| json!([s.key, s.platform, s.start, s.secs / 60, kind(s)])).collect();
    let mut last: HashMap<(String, String), i64> = HashMap::new();
    for (k, p, at, min) in ctx.db.plays()? {
        let from = last.insert((k.clone(), p.clone()), at).unwrap_or(0);
        let part = |s: &Session| {
            let (all, from) = (s.secs + s.idle, if s.src.is_empty() { from } else { from.max(since.unwrap_or(0)) });
            match s.src == "nintendo" {
                true if s.start < from - 86400 => 0,
                true => all / 60,
                false => all.min(s.start + all - from).max(0) / 60,
            }
        };
        let own: i64 = ses.iter().filter(|s| s.key == k && s.platform == p && s.start <= at + if s.src == "nintendo" { 86400 } else { 600 }).map(part).sum();
        if min > own + 1 {
            log.push(json!([k, p, at, min - own, false]))
        }
    }
    log.sort_by_key(|l| l[2].as_i64());
    Ok(json!({"since": since, "log": log, "added": ctx.db.added()?.into_iter().map(|a| json!([a.0, a.1, a.2])).collect::<Vec<_>>()}))
}

fn facts_of(ctx: &Ctx) -> serde_json::Map<String, Value> {
    ctx.db.kv::<serde_json::Map<String, Value>>("steam_facts").unwrap_or_default()
}

pub fn facts(ctx: &Ctx) -> Value {
    Value::Object(facts_of(ctx))
}
pub fn fill_facts(ctx: &Ctx, ids: &[String]) -> Result<bool> {
    let mut known = facts_of(ctx);
    let old = sys::now() - 60 * 86400;
    let missing: Vec<&String> = ids.iter().filter(|i| known.get(*i).is_none_or(|f| f["at"].as_i64() < Some(old) || f["demo"].is_null())).collect();
    for part in missing.chunks(50) {
        for i in steam_api::items(ctx, part, json!({"include_tag_count": 12, "include_basic_info": true, "include_release": true}))? {
            let nums = |p: &str| i.arr(p).iter().filter_map(|x| x.as_i64()).collect::<Vec<_>>();
            known.insert(i.s("/appid"), json!({"at": sys::now(), "demo": i["type"] == 1, "t": i.arr("/tags").iter().filter_map(|t| t["tagid"].as_i64()).collect::<Vec<_>>(), "p": nums("/categories/supported_player_categoryids"), "c": nums("/categories/controller_categoryids"),
                "d": i.at("/basic_info/developers/0/name"), "y": i.at("/release/steam_release_date").as_i64().map(|t| 1970 + t / 31_556_952)}));
        }
        for i in part {
            let f = known.entry((*i).clone()).or_insert(json!({}));
            f["at"] = json!(sys::now());
            if f["demo"].is_null() {
                f["demo"] = json!(false)
            }
        }
        ctx.db.set_kv("steam_facts", &known)?;
        std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) { 0 } else { 150 }));
    }
    Ok(!missing.is_empty())
}
pub fn tag_names(ctx: &Ctx) -> Result<Value> {
    let l = ctx.steam_lang();
    store::cached(ctx, &format!("tag_names_{l}"), 30 * 86400, || {
        let v = json(ctx.http.get(&format!("{API}/IStoreService/GetMostPopularTags/v1/?language={l}")))?;
        Ok(Value::Object(v.arr("/response/tags").iter().map(|t| (t.s("/tagid"), t["name"].clone())).collect()))
    })
}

pub(crate) fn steam_auth(ctx: &Ctx) -> Option<(String, String)> {
    let t = ctx.db.secret("steam")?.s("/token");
    let id = platforms::jwt_claims(&t).s("/sub");
    (!id.is_empty()).then_some((t, id))
}

pub fn steam_progress(ctx: &Ctx, list: &mut [Entry]) {
    let Some((tok, id)) = steam_auth(ctx) else { return };
    let mut known: HashMap<String, (i64, i64)> = ctx.db.kv("steam_ach").unwrap_or_default();
    let ids: Vec<String> = list.iter().filter(|e| e.playtime_min > 0).map(|e| e.id.clone()).collect();
    for part in ids.chunks(100) {
        let mut form = vec![("access_token".to_string(), tok.clone()), ("steamid".into(), id.clone()), ("language".into(), "german".into())];
        form.extend(part.iter().enumerate().map(|(n, a)| (format!("appids[{n}]"), a.clone())));
        let Ok(v) = json(ctx.http.post(&format!("{API}/IPlayerService/GetAchievementsProgress/v1/")).form(&form)) else { break };
        for a in v.arr("/response/achievement_progress") {
            if let (Some(u), Some(t)) = (a["unlocked"].as_i64().or(Some(0)), a["total"].as_i64()) {
                if t > 0 {
                    known.insert(a.s("/appid"), (u, t));
                }
            }
        }
    }
    let _ = ctx.db.set_kv("steam_ach", &known);
    for e in list {
        if let Some((u, t)) = known.get(&e.id) {
            e.extra["ach"] = json!([u, t])
        }
    }
}

fn unlocked(ctx: &Ctx, ids: &[String], each: u32) -> Result<Vec<Value>> {
    let (tok, id) = steam_auth(ctx).context("Steam ist nicht verbunden")?;
    let l = ctx.steam_lang();
    let mut out = vec![];
    for part in ids.chunks(40) {
        let mut q = vec![
            ("access_token".to_string(), tok.clone()),
            ("steamid".into(), id.clone()),
            ("language".into(), l.into()),
            ("max_achievements".into(), each.to_string()),
        ];
        q.extend(part.iter().enumerate().map(|(n, a)| (format!("appids[{n}]"), a.clone())));
        let v = json(ctx.http.get(&format!("{API}/IPlayerService/GetTopAchievementsForGames/v1/")).query(&q))?;
        for g in v.arr("/response/games") {
            for a in g.arr("/achievements") {
                let app = g.s("/appid");
                out.push(json!({
                    "app": app, "name": a["name"], "desc": a["desc"],
                    "icon": format!("https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{app}/{}", a.s("/icon")),
                    "rare": a.s("/player_percent_unlocked").parse::<f64>().ok()
                }));
            }
        }
    }
    out.sort_by(|a, b| a["rare"].as_f64().unwrap_or(101.0).total_cmp(&b["rare"].as_f64().unwrap_or(101.0)));
    Ok(out)
}
pub fn rarest(ctx: &Ctx) -> Result<Value> {
    store::cached(ctx, "rarest", 12 * 3600, || {
        let mut l: Vec<Entry> = ctx.db.entries()?.into_iter().filter(|e| e.platform == "steam" && e.extra["ach"][0].as_i64() > Some(0)).collect();
        l.sort_by_key(|e| std::cmp::Reverse(e.playtime_min));
        let ids: Vec<String> = l.into_iter().take(200).map(|e| e.id).collect();
        Ok(Value::Array(unlocked(ctx, &ids, 5)?.into_iter().take(24).collect()))
    })
}

pub fn game_achievements(ctx: &Ctx, id: &str) -> Result<Vec<Value>> {
    if !id.chars().all(|c| c.is_ascii_digit()) {
        bail!("Ungültige Nummer")
    }
    let l = ctx.steam_lang();
    let all = store::cached(ctx, &format!("ach_{id}_{l}"), 7 * 86400, || {
        json(ctx.http.get(&format!("{API}/IPlayerService/GetGameAchievements/v1/?appid={id}&language={l}")))
    })?;
    let mine: Option<HashSet<String>> = unlocked(ctx, &[id.to_string()], 5000).ok().map(|l| l.iter().map(|a| a.s("/name")).collect());
    Ok(all.arr("/response/achievements").iter().map(|a| {
        let got = mine.as_ref().map(|m| m.contains(&a.s("/localized_name")));
        let secret = a["hidden"] == true && got != Some(true);
        json!({"name": a["localized_name"], "desc": if secret { Value::Null } else { a["localized_desc"].clone() }, "hidden": secret, "got": got, "rare": a.s("/player_percent_unlocked").parse::<f64>().ok(),
            "icon": format!(
                "https://cdn.akamai.steamstatic.com/steamcommunity/public/images/apps/{id}/{}", a.s(if got == Some(false) { "/icon_gray" } else { "/icon" })
            )})
    }).collect())
}

pub fn family_now(ctx: &Ctx, id: &str) -> Result<Value> {
    let (tok, me) = steam_auth(ctx).context("Verbinde zuerst dein Steam-Konto")?;
    let l = store::cached_for(ctx, "family_now", 60, 60, || Ok(json!(persons(ctx, &tok, &ctx.db.kv::<Vec<String>>("steam_family").unwrap_or_default())?)))?;
    Ok(json!(l.arr("").iter().filter(|p| p.s("/app") == id && p.s("/id") != me).map(|p| p["name"].clone()).collect::<Vec<_>>()))
}

pub fn players(ctx: &Ctx, id: &str) -> Result<Value> {
    store::cached_for(ctx, &format!("players_{id}"), 300, 300, || {
        let v = json_unless(ctx.http.get(&format!("{API}/ISteamUserStats/GetNumberOfCurrentPlayers/v1/")).query(&[("appid", id)]), &[404])?;
        Ok(v.map(|v| v.at("/response/player_count").clone()).unwrap_or_default())
    })
}

fn avatar_hash(s: &str) -> String {
    use base64::Engine;
    if s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        return s.to_lowercase();
    }
    let raw = base64::engine::general_purpose::STANDARD_NO_PAD.decode(s.trim_end_matches('=').replace('-', "+").replace('_', "/")).unwrap_or_default();
    if raw.len() == 20 {
        raw.iter().map(|b| format!("{b:02x}")).collect()
    } else {
        String::new()
    }
}
pub(crate) fn persons(ctx: &Ctx, tok: &str, ids: &[String]) -> Result<Vec<Value>> {
    let mut out = vec![];
    for part in ids.chunks(100) {
        let mut q = vec![("access_token".to_string(), tok.to_string())];
        q.extend(part.iter().enumerate().map(|(n, a)| (format!("steamids[{n}]"), a.clone())));
        let v = json(ctx.http.get(&format!("{API}/IPlayerService/GetPlayerLinkDetails/v1/")).query(&q))?;
        for a in v.arr("/response/accounts") {
            let p = &a["public_data"];
            let h = avatar_hash(&p.s("/sha_digest_avatar"));
            let avatar = if h.chars().all(|c| c == '0') { "fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb".into() } else { h };
            out.push(json!({
                "id": p["steamid"], "name": p["persona_name"], "avatar": format!("https://avatars.steamstatic.com/{avatar}_full.jpg"),
                "playing": a.at("/private_data/game_extra_info"), "app": app_of(&a.s("/private_data/game_id")), "online": a.at("/private_data/persona_state").as_i64().unwrap_or(0) > 0,
                "state": a.at("/private_data/persona_state"), "seen": a.at("/private_data/last_seen_online")
            }));
        }
    }
    let (first, asked) = (playing(&out), seek_games(ctx, tok, &mut out));
    name_games(ctx, &mut out);
    ctx.db.cache("mates_steam_how", &json!(format!("Kontodaten {first}, Übersicht {asked}, gesamt {}", playing(&out))));
    Ok(out)
}
fn playing(l: &[Value]) -> usize {
    l.iter().filter(|p| !p.s("/playing").is_empty() || !p.s("/app").is_empty()).count()
}
fn seek_games(ctx: &Ctx, tok: &str, l: &mut [Value]) -> String {
    let open = |p: &Value| p["online"] == true && p.s("/playing").is_empty() && p.s("/app").is_empty();
    let mut said = "0".to_string();
    let ids: Vec<String> = l.iter().filter(|p| open(p)).map(|p| p.s("/id")).collect();
    for part in ids.chunks(100) {
        let r = ctx.http.get(&format!("{API}/ISteamUserOAuth/GetUserSummaries/v2/")).query(&[("access_token", tok), ("steamids", &part.join(","))]);
        match json(r) {
            Ok(v) => {
                let found: Vec<&Value> = v.arr("/players").iter().chain(v.arr("/response/players")).filter(|p| p["gameid"].is_string()).collect();
                said = found.len().to_string();
                for p in l.iter_mut() {
                    if let Some(f) = found.iter().find(|f| f.s("/steamid") == p.s("/id")) {
                        (p["playing"], p["app"]) = (f["gameextrainfo"].clone(), json!(app_of(&f.s("/gameid"))))
                    }
                }
            }
            Err(e) => said = format!("{e:#}"),
        }
    }
    let rest: Vec<&mut Value> = l.iter_mut().filter(|p| open(p)).take(24).collect();
    let next = std::sync::Mutex::new(rest.into_iter());
    std::thread::scope(|t| {
        for _ in 0..4 {
            t.spawn(|| loop {
                let Some(p) = next.lock().unwrap_or_else(|e| e.into_inner()).next() else { break };
                let Some(n) = p.s("/id").parse::<u64>().ok().and_then(|i| i.checked_sub(76_561_197_960_265_728)) else { continue };
                let mini = store::cached_for(ctx, &format!("mini_{n}"), 100, 100, || {
                    Ok(json(ctx.http.get(&format!("https://steamcommunity.com/miniprofile/{n}/json/")))?["in_game"]["name"].take())
                });
                if let Ok(Value::String(g)) = mini {
                    p["playing"] = json!(g)
                }
            });
        }
    });
    said
}
fn app_of(game: &str) -> String {
    let n: u64 = game.parse().unwrap_or(0);
    if n >> 24 == 0 && n > 0 {
        n.to_string()
    } else {
        String::new()
    }
}
fn name_games(ctx: &Ctx, l: &mut [Value]) {
    let open = |p: &Value| p.s("/playing").is_empty() && !p.s("/app").is_empty();
    let own = |id: &str| ctx.db.entry("steam", id).ok().flatten().map(|e| e.title);
    let mut ids: Vec<String> = l.iter().filter(|p| open(p)).map(|p| p.s("/app")).filter(|i| own(i).is_none()).collect();
    ids.sort();
    ids.dedup();
    let names = if ids.is_empty() { Default::default() } else { steam_api::remember(ctx, "app_names", &ids, json!({}), json!(""), |i| i["name"].clone()) };
    for p in l.iter_mut().filter(|p| open(p)) {
        let id = p.s("/app");
        p["playing"] = own(&id).map(Value::from).or_else(|| names.get(&id).cloned()).filter(|n| n != "").unwrap_or_default()
    }
}
fn friend_ids(ctx: &Ctx, tok: &str) -> Result<Vec<String>> {
    let v = json(ctx.http.get(&format!("{API}/IFriendsListService/GetFriendsList/v1/")).query(&[("access_token", tok)]))?;
    let l = v.arr("/response/friendslist/friends").iter().filter(|f| f["efriendrelationship"].as_i64() == Some(3));
    Ok(l.map(|f| f.s("/ulfriendid")).filter(|s| !s.is_empty()).collect())
}
pub fn steam_friends(ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
    let Some((tok, _)) = steam_auth(ctx) else { return Ok(None) };
    let known =
        platforms::known_friends(ctx, "steam", 1800, || Ok(friend_ids(ctx, &tok)?.into_iter().map(|id| Friend { id, ..Default::default() }).collect()))?;
    let ids: Vec<String> = known.into_iter().map(|f| f.id).collect();
    let text = |v: &Value| v.as_str().map(str::to_string).filter(|s| !s.is_empty());
    let l = persons(ctx, &tok, &ids)?;
    Ok(Some(
        l.iter()
            .map(|p| Friend {
                id: p.s("/id"),
                name: p.s("/name"),
                avatar: text(&p["avatar"]),
                state: Some(match p["state"].as_i64().unwrap_or(0) {
                    0 | 7 if text(&p["playing"]).is_none() => "offline",
                    2..=4 if text(&p["playing"]).is_none() => "away",
                    _ => "online",
                }),
                game: text(&p["playing"]),
                seen: p["seen"].as_i64().filter(|t| *t > 0),
                ..Default::default()
            })
            .collect(),
    ))
}
pub fn friends(ctx: &Ctx) -> Result<Value> {
    let (tok, _) = steam_auth(ctx).context("Verbinde zuerst dein Steam-Konto")?;
    store::cached_for(ctx, "mates", 600, 3600, || {
        let ids = friend_ids(ctx, &tok)?;
        let mut l = persons(ctx, &tok, &ids)?;
        l.sort_by_key(|p| (p["online"] != true, p.s("/name").to_lowercase()));
        Ok(json!(l))
    })
}

pub fn replay(ctx: &Ctx) -> Result<Value> {
    let Some((tok, id)) = steam_auth(ctx) else { return Ok(json!({"years": {}, "names": {}})) };
    let this = sys::date(sys::now() / 86400).0;
    let year = |y: i64| -> Result<Value> {
        let key = format!("replay_{id}_{y}");
        let age = |v: &Value| if v["g"].as_array().is_some_and(|g| !g.is_empty()) && y < this { 60 } else { 1 } * 86400;
        if let Some(v) = ctx.db.cached(&key, 60 * 86400).filter(|v| ctx.db.cached(&key, age(v)).is_some()) {
            return Ok(v);
        }
        let ask = |again: &str| {
            let r = ctx.http.get(&format!("{API}/ISaleFeatureService/GetUserYearInReview/v1/"));
            json(r.query(&[("access_token", tok.as_str()), ("steamid", &id), ("year", &y.to_string()), ("force_regenerate", again)]))
        };
        let mut v = ask("false")?;
        if v.arr("/response/stats/playtime_stats/months").is_empty() && y < this {
            v = ask("true").unwrap_or(v)
        }
        let s = v.at("/response/stats/playtime_stats");
        let trial = |id: &Value| s.arr("/game_summary").iter().any(|g| g["appid"] == *id && (g["demo"] == true || g["playtest"] == true));
        let mut g = vec![];
        for m in s.arr("/months") {
            let Some(at) = m["rtime_month"].as_i64().map(|t| sys::date((t + 36 * 3600) / 86400)).filter(|m| m.0 == y) else { continue };
            for a in m.arr("/appid").iter().filter(|a| !trial(&a["appid"])) {
                if let (id, Some(secs)) = (a.s("/appid"), a.at("/stats/total_playtime_seconds").as_i64().filter(|n| *n > 0)) {
                    g.push(json!([id, at.1, secs]))
                }
            }
        }
        let v = json!({"g": g, "streak": s.at("/playtime_streak/longest_consecutive_days")});
        ctx.db.cache(&key, &v);
        Ok(v)
    };
    let mut years = serde_json::Map::new();
    let (mut last, mut miss) = (None, vec![]);
    for y in 2022..=this {
        match year(y) {
            Ok(v) if !v.arr("/g").is_empty() => drop(years.insert(y.to_string(), v)),
            Ok(_) => {}
            Err(e) => {
                last = Some(e);
                miss.push(y)
            }
        }
    }
    if let Some(e) = last.filter(|_| years.is_empty()) {
        return Err(e);
    }
    let own: HashSet<String> = ctx.db.entries()?.into_iter().filter(|e| e.platform == "steam").map(|e| e.id).collect();
    let ids: HashSet<String> = years.values().flat_map(|v| v.arr("/g")).map(|g| g.s("/0")).filter(|i| !own.contains(i)).collect();
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort();
    let names = steam_api::remember(ctx, "replay_names", &ids, json!({}), Value::Null, |i| i["name"].clone());
    Ok(
        json!({"years": years, "miss": miss, "names": ids.iter().filter_map(|i| Some((i.clone(), names.get(i)?.clone()))).filter(|n| n.1.is_string()).collect::<serde_json::Map<_, _>>()}),
    )
}

pub fn friend_games(ctx: &Ctx, id: &str) -> Result<Value> {
    if !id.chars().all(|c| c.is_ascii_digit()) {
        bail!("Ungültige Nummer")
    }
    let (tok, _) = steam_auth(ctx).context("Verbinde zuerst dein Steam-Konto")?;
    store::cached(ctx, &format!("fgames_{id}"), 86400, || {
        let v = json(ctx.http.get(&format!("{API}/IPlayerService/GetOwnedGames/v1/")).query(&[
            ("access_token", tok.as_str()),
            ("steamid", id),
            ("include_played_free_games", "1"),
        ]))?;
        Ok(v.at("/response/games")
            .as_array()
            .map(|l| Value::Object(l.iter().map(|g| (g.s("/appid"), json!(g["playtime_forever"].as_u64().unwrap_or(0)))).collect()))
            .unwrap_or(Value::Null))
    })
}

pub fn me(ctx: &Ctx) -> Result<Value> {
    let Some((tok, id)) = steam_auth(ctx) else { return Ok(Value::Null) };
    store::cached(ctx, "who", 86400, || {
        let mut p = persons(ctx, &tok, std::slice::from_ref(&id))?.pop().unwrap_or_default();
        p["level"] = json(ctx.http.get(&format!("{API}/IPlayerService/GetSteamLevel/v1/")).query(&[("access_token", &tok), ("steamid", &id)]))
            .map(|v| v.at("/response/player_level").clone())
            .unwrap_or_default();
        Ok(p)
    })
}

pub fn buying(ctx: &Ctx, a: &Value) -> Result<()> {
    let (Some(p), t) = (a["price"].as_f64(), a.s("/title")) else { return Ok(()) };
    if t.is_empty() {
        return Ok(());
    }
    let _edit = ctx.db.edit();
    let mut l: BTreeMap<String, Value> = ctx.db.kv("buying").unwrap_or_default();
    l.retain(|_, v| v["at"].as_i64() > Some(sys::now() - 14 * 86400));
    l.insert(norm(&t), json!({"at": sys::now(), "amount": p, "currency": a["currency"]}));
    ctx.db.set_kv("buying", &l)
}

pub fn settle(ctx: &Ctx, old: &[Entry], new: &[Entry]) -> Result<()> {
    let mut l: BTreeMap<String, Value> = ctx.db.kv("buying").unwrap_or_default();
    if l.is_empty() || old.is_empty() {
        return Ok(());
    }
    let had: HashSet<String> = old.iter().filter(|e| !e.lent()).map(|e| norm(&e.title)).collect();
    for (k, title) in new.iter().filter(|e| !e.lent()).map(|e| (norm(&e.title), &e.title)).filter(|e| !had.contains(&e.0)) {
        if let Some(b) = l.remove(&k) {
            purchases::bought(ctx, &k, title, &b)?
        }
    }
    ctx.db.set_kv("buying", &l)
}

pub fn dir_size(p: &Path) -> u64 {
    let (mut n, mut todo, mut files) = (0u64, vec![p.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            if f.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            if m.is_dir() {
                todo.push(f.path())
            } else {
                n += m.len();
                files += 1;
            }
            if files > 400_000 {
                return n;
            }
        }
    }
    n
}

pub fn storage(ctx: &Ctx) -> Result<Value> {
    let mut games = vec![];
    let all = ctx.db.entries()?;
    for e in all.iter().filter(|e| e.installed) {
        let dir = e.install_dir.clone().unwrap_or_default();
        let size = e.size.filter(|s| *s > 0).or_else(|| {
            if crate::extras::shared(e, &all) {
                return std::fs::metadata(e.exe.as_ref()?).ok().map(|m| m.len());
            }
            if dir.is_empty() || !Path::new(&dir).is_dir() {
                return None;
            }
            let k = format!("size_{dir}");
            if let Some(v) = ctx.db.cached(&k, 7 * 86400) {
                return v.as_u64();
            }
            let s = dir_size(Path::new(&dir));
            ctx.db.cache(&k, &json!(s));
            Some(s)
        });
        games.push(json!({
            "key": norm(&e.title), "title": e.title, "platform": e.platform, "id": e.id, "size": size,
            "drive": dir.get(..2).filter(|d| d.ends_with(':')).map(|d| d.to_uppercase())
        }));
    }
    Ok(json!({"drives": sys::disk_space(), "games": games}))
}

fn gift_title(t: &str) -> String {
    let t = t.trim().trim_end_matches("Giveaway").trim().trim_end_matches("Key").trim();
    match t.rfind('(') {
        Some(i) if t.ends_with(')') && i > 0 => t[..i].trim().to_string(),
        _ => t.to_string(),
    }
}

pub fn freebies(ctx: &Ctx, fresh: bool) -> Result<Value> {
    let (epic, others) = (store::epic_gifts(ctx, fresh), giveaways(ctx, fresh));
    if epic.is_err() {
        return others;
    }
    let mut l = epic?.0;
    let gifts = !l.is_empty();
    l.extend(others.unwrap_or_default().as_array().into_iter().flatten().filter(|g| !gifts || g["platform"] != "epic").cloned());
    Ok(json!(l))
}
fn giveaways(ctx: &Ctx, fresh: bool) -> Result<Value> {
    store::cached(ctx, "freebies", if fresh { 60 } else { 3600 }, || {
        let v = json(ctx.http.get("https://www.gamerpower.com/api/giveaways?platform=pc&type=game"))?;
        let mut out: Vec<Value> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter(|g| g.s("/status") == "Active")
            .map(|g| {
                let on = format!("{} {}", g.s("/platforms"), g.s("/title")).to_lowercase();
                let p = [
                    ("epic", "epic games"),
                    ("steam", "steam"),
                    ("gog", "gog"),
                    ("amazon", "prime"),
                    ("amazon", "amazon"),
                    ("ubisoft", "ubisoft"),
                    ("ea", "origin"),
                    ("itch", "itch"),
                ]
                .iter()
                .find(|x| on.contains(x.1))
                .map(|x| x.0);
                json!({
                    "id": g.s("/id"), "title": gift_title(&g.s("/title")), "platform": p, "image": g["image"],
                    "regular": g.s("/worth").trim_start_matches('$').parse::<f64>().ok(),
                    "ends": platforms::iso(&g.s("/end_date").replace(' ', "T").chars().chain(['Z']).collect::<String>()), "url": g["open_giveaway_url"]
                })
            })
            .filter(|g| !g.s("/title").is_empty())
            .collect();
        out.sort_by_key(|g| {
            let p = g.s("/platform");
            (p.is_empty() as u8 * 2 + (p == "itch") as u8, g["ends"].as_i64().unwrap_or(i64::MAX))
        });
        Ok(json!(out))
    })
}

pub fn new_freebies(ctx: &Ctx) -> Result<Vec<Value>> {
    let l = freebies(ctx, false)?;
    let first = ctx.db.kv::<Vec<String>>("free_seen").is_none();
    let mut seen: HashSet<String> = ctx.db.kv("free_seen").unwrap_or_default();
    let entries = ctx.db.entries()?;
    let have = |g: &Value| {
        let k = norm(&g.s("/title"));
        entries.iter().any(|e| e.extra["pass"] != true && norm(&e.title) == k && (g["platform"] != "epic" || e.platform == "epic"))
    };
    let now: Vec<String> = l.as_array().into_iter().flatten().map(|g| g.s("/id")).collect();
    let info: Vec<_> = platforms::builtin().iter().map(|c| c.info()).collect();
    let on = platforms::shown(ctx, info.iter().map(|i| (i.id.as_str(), i.login)));
    let new = l
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| !first && on.contains(&g.s("/platform")) && !seen.contains(&g.s("/id")) && !["", "itch"].contains(&g.s("/platform").as_str()) && !have(g))
        .cloned()
        .collect::<Vec<_>>();
    seen.extend(now);
    ctx.db.set_kv("free_seen", &seen)?;
    Ok(new)
}
#[test]
fn geschenktitel() {
    for (a, b) in [
        ("Memoria (GOG) Giveaway", "Memoria"),
        ("Dwarven Realms (Steam) Key Giveaway", "Dwarven Realms"),
        ("Ohne Zusatz", "Ohne Zusatz"),
        ("Spiel (2020) (Epic Games) Giveaway", "Spiel (2020)"),
    ] {
        assert_eq!(gift_title(a), b)
    }
}

#[test]
fn profilbild() {
    let hex = "1cfe32d01b2baac05c24c037db07edfa3c943bca";
    assert_eq!((avatar_hash(hex), avatar_hash("HP4y0BsrqsBcJMA32wft+jyUO8o=")), (hex.into(), hex.into()));
    assert_eq!((avatar_hash(""), avatar_hash("AAAAAAAAAAAAAAAAAAAAAAAAAAA=")), (String::new(), "0".repeat(40)));
}
