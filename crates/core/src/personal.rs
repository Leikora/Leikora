use crate::{
    calendar,
    http::J,
    model::norm,
    platforms::{self, Ctx},
    steam_api, sys,
};
use anyhow::Result;
use serde_json::{json, Value};
use std::collections::HashMap;

const DAY: i64 = 86400;

pub fn keys(ctx: &Ctx) -> Result<Vec<Value>> {
    let give: Vec<String> = ctx.db.kv("keys_give").unwrap_or_default();
    let own: Vec<_> = ctx.db.entries()?.into_iter().filter(|e| !e.id.starts_with("key:") && e.extra["pass"] != true).collect();
    let list = ctx.db.secret("humble").map(|s| s.arr("/keys").to_vec()).unwrap_or_default();
    let mut count: HashMap<String, usize> = HashMap::new();
    for k in &list {
        *count.entry(norm(&k.s("/1"))).or_default() += 1;
    }
    Ok(list
        .iter()
        .map(|k| {
            let (id, title, steam) = (k.s("/0"), k.s("/1"), k.s("/3"));
            let key = norm(&title);
            let mut on: Vec<&str> = own
                .iter()
                .filter(|e| norm(&e.title) == key || e.platform == "steam" && !steam.is_empty() && e.id == steam)
                .map(|e| e.platform.as_str())
                .collect();
            on.dedup();
            json!({
                "id": id, "title": title, "type": k.s("/2"), "steam": steam, "ends": k[4].as_i64().filter(|t| *t > 0), "from": k.s("/5"), "own": on,
                "copies": count[&key], "give": give.contains(&id)
            })
        })
        .collect())
}
pub fn give(ctx: &Ctx, id: &str, on: bool) -> Result<()> {
    let mut l: Vec<String> = ctx.db.kv("keys_give").unwrap_or_default();
    l.retain(|x| x != id);
    if on {
        l.push(id.into())
    }
    ctx.db.set_kv("keys_give", &l)
}

pub fn keys_ending(ctx: &Ctx) -> Result<Vec<String>> {
    let mut told: Vec<String> = ctx.db.kv("keys_told").unwrap_or_default();
    let now = sys::now();
    let l: Vec<Value> =
        keys(ctx)?.into_iter().filter(|k| k["ends"].as_i64().is_some_and(|t| t > now && t < now + 7 * DAY) && !told.contains(&k.s("/id"))).collect();
    told.extend(l.iter().map(|k| k.s("/id")));
    ctx.db.set_kv("keys_told", &told)?;
    Ok(l.iter().map(|k| k.s("/title")).collect())
}

pub fn released(ctx: &Ctx) -> Result<Vec<Value>> {
    let cal = calendar::upcoming(ctx).unwrap_or_default();
    let now = sys::now();
    let rows = ctx.db.table("wishlist")?;
    let ids: Vec<String> = rows.iter().filter(|(_, w)| w["soon"] != false).map(|(_, w)| w.s("/steam")).filter(|i| !i.is_empty()).collect();
    let mut steam: std::collections::HashMap<String, Value> = Default::default();
    for part in ids.chunks(50) {
        let Ok(l) = steam_api::items(ctx, part, json!({"include_release": true})) else { break };
        steam.extend(l.into_iter().map(|i| (i.s("/appid"), i["release"].clone())));
    }
    let mut out = vec![];
    for (k, mut w) in rows {
        let (before, id) = (w.clone(), w.s("/steam"));
        let hit = cal.as_array().into_iter().flatten().find(|i| i["prec"] == "day" && (!id.is_empty() && i.s("/steam") == id || norm(&i.s("/title")) == k));
        if let Some(i) = hit {
            w["release"] = i["at"].clone()
        }
        let mut fresh = false;
        if let Some(r) = steam.get(&id) {
            let soon = r["is_coming_soon"] == true;
            fresh = w["soon"] == true && !soon;
            w["soon"] = json!(soon);
            if hit.is_none() && soon && r["coming_soon_display"] == "date_full" {
                w["release"] = r["steam_release_date"].clone()
            }
            if fresh {
                w["release"] = json!(r["steam_release_date"].as_i64().filter(|t| (now - 30 * DAY..=now).contains(t)).unwrap_or(now))
            }
        }
        if w["soon"] != true && (fresh || w["release"].as_i64().is_some_and(|t| t / DAY <= now / DAY)) {
            let at = w["release"].as_i64().unwrap_or(now);
            if at > now - 30 * DAY && w["released"].as_i64().is_none_or(|t| (t - at).abs() > 3 * DAY) {
                w["released"] = json!(at);
                out.push(w.clone())
            }
            w["release"] = Value::Null;
        }
        if before != w {
            change(ctx, &k, &w, &["release", "released", "soon"])?
        }
    }
    Ok(out)
}
fn change(ctx: &Ctx, key: &str, w: &Value, fields: &[&str]) -> Result<()> {
    let _edit = ctx.db.edit();
    let Some(mut now) = ctx.db.row("wishlist", key)? else { return Ok(()) };
    fields.iter().for_each(|f| now[*f] = w[*f].clone());
    ctx.db.put("wishlist", key, &now)
}

pub fn sales(ctx: &Ctx) -> Result<Vec<Value>> {
    let own: std::collections::HashSet<String> = platforms::library(ctx)?.iter().map(|e| norm(&e.title)).collect();
    let mut out = vec![];
    for (k, mut w) in ctx.db.table("wishlist")? {
        let (told, gaps) = (w["sale"].as_f64(), w["gaps"] == true);
        let price = w.at("/best/price").as_f64().filter(|_| w.at("/best/cut").as_f64() > Some(0.0));
        match price {
            None if told.is_some() && !gaps && w["best"].is_object() => w["sale"] = Value::Null,
            Some(p) if told.is_none_or(|t| (t - p).abs() > 0.004 && !(gaps && p > t)) => {
                w["sale"] = json!(p);
                if !own.contains(&k) && w["notified"].as_f64() != Some(p) {
                    out.push(w.clone())
                }
            }
            _ => continue,
        }
        change(ctx, &k, &w, &["sale"])?
    }
    out.sort_by(|a, b| b.at("/best/cut").as_f64().unwrap_or(0.0).total_cmp(&a.at("/best/cut").as_f64().unwrap_or(0.0)));
    Ok(out)
}

pub fn hunt(ctx: &Ctx, lib: &Value, set: &Value) -> Result<Value> {
    let rows: Vec<(String, String, i64, i64, bool)> = lib
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["hidden"] != true)
        .flat_map(|g| {
            let open = !["done", "dropped"].contains(&g.s("/status").as_str());
            g.arr("/ach").iter().map(|a| (g.s("/key"), a.s("/p"), a["got"].as_i64().unwrap_or(0), a["all"].as_i64().unwrap_or(0), open)).collect::<Vec<_>>()
        })
        .collect();
    let _edit = ctx.db.edit();
    let week = (sys::now() / DAY - 4).div_euclid(7) * 7 + 4;
    let mut s: Value = ctx.db.kv("hunt").unwrap_or(json!({}));
    let progress = |s: &Value| rows.iter().map(|r| s["base"][format!("{}|{}", r.0, r.1)].as_i64().map_or(0, |b| (r.2 - b).max(0))).sum::<i64>();
    if s["week"].as_i64() != Some(week) {
        let mut past = s.arr("/past").to_vec();
        if s["week"].is_number() {
            past.push(json!({"week": s["week"], "goal": s["goal"], "got": progress(&s)}))
        }
        let skip = past.len().saturating_sub(26);
        s = json!({"week": week, "goal": s["goal"].as_i64().unwrap_or(5), "base": {}, "games": [], "no": [], "past": past[skip..]});
    }
    let added: std::collections::HashSet<String> = ctx.db.added()?.into_iter().filter(|a| a.2 >= week * DAY).map(|a| format!("{}|{}", a.0, a.1)).collect();
    let known: std::collections::HashSet<String> =
        s["base"].as_object().into_iter().flat_map(|o| o.keys()).filter_map(|k| Some(k.rsplit_once('|')?.1.to_string())).collect();
    for r in &rows {
        let k = format!("{}|{}", r.0, r.1);
        if s["base"][&k].is_null() {
            s["base"][&k] = json!(if known.contains(&r.1) && added.contains(&k) { 0 } else { r.2 })
        }
    }
    if let Some(g) = set["goal"].as_i64() {
        s["goal"] = json!(g.clamp(1, 50))
    }
    if let Some(k) = set["swap"].as_str() {
        let left: Vec<Value> = s.arr("/games").iter().filter(|g| *g != k).cloned().collect();
        s["games"] = json!(left);
        if let Some(l) = s["no"].as_array_mut() {
            l.push(json!(k))
        }
    }
    let known = |s: &Value, k: &str| s.arr("/games").iter().chain(s.arr("/no")).any(|g| g == k);
    let mut near: Vec<_> = rows.iter().filter(|r| r.4 && r.2 > 0 && r.2 < r.3).collect();
    near.sort_by_key(|r| (r.3 - r.2, -r.2));
    for r in near {
        if s.arr("/games").len() >= 3 {
            break;
        }
        if !known(&s, &r.0) {
            if let Some(l) = s["games"].as_array_mut() {
                l.push(json!(r.0))
            }
        }
    }
    let (got, goal) = (progress(&s), s["goal"].as_i64().unwrap_or(5));
    let fresh = got >= goal && s["told"] != true;
    if fresh {
        s["told"] = json!(true)
    }
    ctx.db.set_kv("hunt", &s)?;
    let past = s.arr("/past").iter().rev().zip(1i64..);
    let streak = past.take_while(|(p, n)| p["week"].as_i64() == Some(week - n * 7) && p["got"].as_i64() >= p["goal"].as_i64()).count() + (got >= goal) as usize;
    let games: Vec<Value> = s
        .arr("/games")
        .iter()
        .filter_map(|k| {
            let r = rows.iter().filter(|r| k == r.0.as_str()).max_by_key(|r| r.2 * 1000 / r.3.max(1))?;
            Some(json!({"key": r.0, "got": r.2, "all": r.3, "new": r.2 - s["base"][format!("{}|{}", r.0, r.1)].as_i64().unwrap_or(r.2)}))
        })
        .collect();
    Ok(json!({"week": week, "ends": (week + 7) * DAY, "goal": goal, "got": got, "games": games, "past": s["past"], "streak": streak, "reached": fresh}))
}

pub const KINDS: [(&str, &str); 18] = [
    ("mate", "win"),
    ("alarm", "win"),
    ("studio", "win"),
    ("trouble", "bell"),
    ("mile", "bell"),
    ("price", "win"),
    ("sale", "win"),
    ("free", "win"),
    ("release", "win"),
    ("show", "win"),
    ("demo", "win"),
    ("early", "win"),
    ("keys", "win"),
    ("goal", "win"),
    ("badge", "bell"),
    ("updates", "bell"),
    ("sync", "bell"),
    ("app", "win"),
];
pub fn wants(settings: &Value, kind: &str) -> String {
    settings["notify"][kind].as_str().map(str::to_string).unwrap_or_else(|| KINDS.iter().find(|k| k.0 == kind).map_or("bell", |k| k.1).into())
}
pub fn notices(ctx: &Ctx) -> Vec<Value> {
    ctx.db.kv("notices").unwrap_or_default()
}
pub fn add_notice(ctx: &Ctx, kind: &str, title: &str, text: &str, target: Value) -> Result<()> {
    let _edit = ctx.db.edit();
    let mut l = notices(ctx);
    let id = l.first().and_then(|n| n["id"].as_i64()).unwrap_or(0) + 1;
    l.insert(0, json!({"id": id, "at": sys::now(), "kind": kind, "title": title, "text": text, "to": target}));
    l.truncate(80);
    ctx.db.set_kv("notices", &l)
}
