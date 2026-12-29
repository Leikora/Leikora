use crate::{
    http::{json, J},
    model::{norm, Entry},
    platforms::{self, Ctx},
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
    let timed = old.iter().any(|e| e.playtime_min > 0);
    for e in new {
        if let Some(o) = before.get(e.id.as_str()).filter(|o| timed && e.playtime_min > o.playtime_min) {
            let at = e.last_played.filter(|t| *t <= now && *t > now - 60 * 86400).unwrap_or(now);
            ctx.db.add_play(&norm(&e.title), platform, at, (e.playtime_min - o.playtime_min) as i64)?;
        }
        ctx.db.seen(platform, &e.id, &norm(&e.title), if first { 0 } else { now })?;
    }
    Ok(())
}

pub fn activity(ctx: &Ctx) -> Result<Value> {
    let ses = ctx.db.sessions()?;
    let mut log: Vec<Value> = ses.iter().filter(|s| s.3 >= 60).map(|s| json!([s.0, s.1, s.2, s.3 / 60, true])).collect();
    let mut last: HashMap<(String, String), i64> = HashMap::new();
    for (k, p, at, min) in ctx.db.plays()? {
        let from = last.insert((k.clone(), p.clone()), at).unwrap_or(0);
        let own: i64 = ses.iter().filter(|s| s.0 == k && s.1 == p && s.2 > from && s.2 <= at + 600).map(|s| s.3 / 60).sum();
        if min > own + 1 {
            log.push(json!([k, p, at, min - own, false]))
        }
    }
    log.sort_by_key(|l| l[2].as_i64());
    Ok(json!({"since": ctx.db.kv::<i64>("track_since"), "log": log, "added": ctx.db.added()?.into_iter().map(|a| json!([a.0, a.1, a.2])).collect::<Vec<_>>()}))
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
            let f = known.entry((*i).clone()).or_insert(json!({"at": sys::now()}));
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

fn steam_auth(ctx: &Ctx) -> Option<(String, String)> {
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
fn persons(ctx: &Ctx, tok: &str, ids: &[String]) -> Result<Vec<Value>> {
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
                "playing": a.at("/private_data/game_extra_info"), "online": a.at("/private_data/persona_state").as_i64().unwrap_or(0) > 0
            }));
        }
    }
    Ok(out)
}
pub fn friends(ctx: &Ctx) -> Result<Value> {
    let (tok, _) = steam_auth(ctx).context("Verbinde zuerst dein Steam-Konto")?;
    store::cached(ctx, "mates", 600, || {
        let v = json(ctx.http.get(&format!("{API}/IFriendsListService/GetFriendsList/v1/")).query(&[("access_token", &tok)]))?;
        let ids: Vec<String> = v
            .arr("/response/friendslist/friends")
            .iter()
            .filter(|f| f["efriendrelationship"].as_i64() == Some(3))
            .map(|f| f.s("/ulfriendid"))
            .filter(|s| !s.is_empty())
            .collect();
        let mut l = persons(ctx, &tok, &ids)?;
        l.sort_by_key(|p| (p["online"] != true, p.s("/name").to_lowercase()));
        Ok(json!(l))
    })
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
    let had: HashSet<String> = old.iter().map(|e| norm(&e.title)).collect();
    for (k, title) in new.iter().map(|e| (norm(&e.title), &e.title)).filter(|e| !had.contains(&e.0)) {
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
    for e in ctx.db.entries()?.into_iter().filter(|e| e.installed) {
        let dir = e.install_dir.clone().unwrap_or_default();
        let size = e.size.filter(|s| *s > 0).or_else(|| {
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
