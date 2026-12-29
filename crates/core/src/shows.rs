use crate::{
    browse, feeds,
    http::{fine, json, plain, send, J},
    model::norm,
    platforms::{self, iso, Ctx},
    radar, steam_api, store, sys,
};
use anyhow::{bail, Result};
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicUsize, Ordering},
};

const FEED: &str = "https://leikora.scarala.de";
const IGDB: &str = "https://www.igdb.com/events";
const NINTENDO: &str = "https://www.nintendo.com/us/nintendo-direct";
const PRICE: [&str; 5] = ["price", "regular", "cut", "currency", "shop"];
const HOUR: i64 = 3600;
const DAY: i64 = 86400;

fn between<'a>(x: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = x.find(a)? + a.len();
    Some(&x[i..i + x[i..].find(b)?])
}
fn page(ctx: &Ctx, url: &str) -> Result<String> {
    Ok(fine(send(ctx.http.get(url).header("accept", "text/html"))?)?.text()?)
}
fn nintendo(ctx: &Ctx, slug: &str) -> Result<Map<String, Value>> {
    let html = page(ctx, &format!("{NINTENDO}/{slug}/"))?;
    let Some(raw) = html.split("id=\"__NEXT_DATA__\"").nth(1).and_then(|x| between(x, ">", "</script>")) else {
        bail!("Nintendo ist anders aufgebaut als erwartet")
    };
    let v: Value = serde_json::from_str(raw)?;
    Ok(v.at("/props/pageProps/initialApolloState").as_object().cloned().unwrap_or_default())
}

fn maker(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if has(&["nintendo", "indie world", "pokémon presents"]) {
        "nintendo"
    } else if has(&["state of play", "playstation", "sony"]) {
        "playstation"
    } else if has(&["xbox", "microsoft"]) {
        "xbox"
    } else {
        ""
    }
}
fn from_feed(s: &Value) -> Option<(String, Value)> {
    let (id, name) = (format!("ig-{}", s["id"].as_i64()?), s.s("/name"));
    let by = maker(&name);
    Some((
        id.clone(),
        json!({"id": id, "name": name, "at": s["start"].as_i64()?, "timed": true, "by": by, "slug": s["slug"], "end": s["end"], "watch": s["watch"], "n": s["n"]}),
    ))
}

fn pacific(day: i64) -> i64 {
    let (y, ..) = sys::date(day);
    let sunday = |m: u8, n: i64| {
        let first = iso(&format!("{y:04}-{m:02}-01")).unwrap_or(0) / DAY;
        first + (3 - first).rem_euclid(7) + 7 * (n - 1)
    };
    if (sunday(3, 2)..sunday(11, 1)).contains(&day) {
        7
    } else {
        8
    }
}
fn clock(text: &str) -> Option<i64> {
    let t = text.to_lowercase().replace("a.m.", "am").replace("p.m.", "pm");
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != ':').filter(|w| !w.is_empty()).collect();
    let at = w.iter().position(|w| ["pt", "pst", "pdt", "pacific"].contains(w))?;
    let last = *w.get(at.checked_sub(1)?)?;
    let time = if ["am", "pm"].contains(&last) { format!("{}{last}", w.get(at.checked_sub(2)?)?) } else { last.to_string() };
    let late = time.ends_with("pm");
    let time = time.strip_suffix(if late { "pm" } else { "am" })?;
    let (h, m) = time.split_once(':').unwrap_or((time, "0"));
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    (1..=12).contains(&h).then_some((h % 12 + if late { 12 } else { 0 }) * HOUR + m * 60)
}
fn from_nintendo(d: &Value) -> Option<(String, Value)> {
    let slug = d.s("/slug");
    let n: Vec<i64> = slug.split('-').filter_map(|x| x.parse().ok()).collect();
    let &[m, day, y] = n.as_slice() else { return None };
    let day = iso(&format!("{y:04}-{m:02}-{day:02}"))?;
    let text = d.at("/description/json").to_string();
    let time = clock(&text).map(|c| c + pacific(day / DAY) * HOUR);
    let id = format!("nin-{slug}");
    let full = d.s("/name");
    let name = full.split(&format!("{m}.{}", n[1])).next().unwrap_or(&full).trim_end_matches([' ', '-']).to_string();
    Some((
        id.clone(),
        json!({"id": id, "name": name, "at": day + time.unwrap_or(12 * HOUR), "timed": time.is_some(), "by": "nintendo", "slug": slug, "watch": format!("{NINTENDO}/{slug}/")}),
    ))
}

fn known(ctx: &Ctx) -> Map<String, Value> {
    ctx.db.kv("shows").unwrap_or_default()
}
fn learn(ctx: &Ctx, source: &str, new: Vec<(String, Value)>) -> Result<()> {
    if new.is_empty() {
        bail!("Die Liste ist leer")
    }
    let _edit = ctx.db.edit();
    let mut all = known(ctx);
    all.retain(|id, _| ["ig-", "nin-"].iter().any(|p| id.starts_with(p)) && !(source == "ig-" && id.starts_with(source)));
    all.extend(new);
    ctx.db.set_kv("shows", &all)
}

pub fn refresh(ctx: &Ctx) -> Result<()> {
    if ctx.db.cached("feed_read", 6 * HOUR).is_some_and(|ok| ok == true) {
        return Ok(());
    }
    let feed = || learn(ctx, "ig-", json(ctx.http.get(&format!("{FEED}/index.json")))?.arr("/shows").iter().filter_map(from_feed).collect());
    let own = || {
        let l = nintendo(ctx, "archive")?;
        learn(ctx, "nin-", l.values().filter(|v| v["__typename"] == "NintendoDirect").filter_map(from_nintendo).collect())
    };
    let (feed, own) = std::thread::scope(|t| {
        let own = t.spawn(own);
        (feed(), own.join().unwrap_or(Ok(())))
    });
    let bad: Vec<String> = [("Konferenzen", feed), ("Nintendo", own)].into_iter().filter_map(|(n, r)| Some(format!("{n}: {:#}", r.err()?))).collect();
    ctx.db.cache("feed_read", &if bad.is_empty() { json!(true) } else { json!(bad.join(". ")) });
    if !bad.is_empty() {
        bail!("{}", bad.join(". "))
    }
    Ok(())
}
pub fn covers(ctx: &Ctx) {
    let now = sys::now();
    for s in merged(ctx).iter().rev().filter(|s| (now - 200 * DAY..now).contains(&s["at"].as_i64().unwrap_or(0))).take(6) {
        let _ = games(ctx, s);
    }
}

pub fn begins(title: &str, name: &str) -> bool {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (t, n) = (words(title), words(name));
    n.iter().map(|w| w.len()).sum::<usize>() > 3 && t.starts_with(&n)
}
pub fn recap(ctx: &Ctx, series: &Value) -> Vec<(Value, Vec<String>)> {
    let now = sys::now();
    let mut told: Vec<String> = ctx.db.kv("show_told").unwrap_or_default();
    let wish: HashSet<String> = ctx.db.table("wishlist").unwrap_or_default().into_iter().map(|w| w.0).collect();
    let names: Vec<String> = series.as_array().into_iter().flatten().map(|s| s.s("/name")).collect();
    let mut out = vec![];
    for s in merged(ctx).into_iter().filter(|s| (now - 3 * DAY..now - 2 * HOUR).contains(&s["at"].as_i64().unwrap_or(0))) {
        let id = s.s("/id");
        if told.contains(&id) {
            continue;
        }
        let l = ctx.db.cached(&format!("show_games_{id}"), i64::MAX).unwrap_or_default();
        let mut hits: Vec<(bool, String)> = l.arr("").iter().map(|g| g.s("/title")).map(|t| (!wish.contains(&norm(&t)), t)).collect();
        hits.retain(|(other, t)| !other || names.iter().any(|n| begins(t, n)));
        hits.sort();
        if !hits.is_empty() {
            told.push(id);
            out.push((s, hits.into_iter().map(|h| h.1).collect()))
        }
    }
    if !out.is_empty() {
        let _ = ctx.db.set_kv("show_told", &told);
    }
    out
}

fn merged(ctx: &Ctx) -> Vec<Value> {
    let all = known(ctx);
    let day = |v: &Value| v["at"].as_i64().unwrap_or(0) / DAY;
    let twin = |n: &Value| {
        let mut same = all.iter().filter(|(id, v)| id.starts_with("ig-") && day(v) == day(n));
        same.any(|(_, v)| v["by"] == "nintendo" || norm(&n.s("/name")).contains(&norm(&v.s("/name"))))
    };
    let mut l: Vec<Value> = all.iter().filter(|(id, v)| !id.starts_with("nin-") || !twin(v)).map(|(_, v)| v.clone()).collect();
    l.sort_by_key(|v| (v["at"].as_i64(), v.s("/id")));
    l
}
pub fn list(ctx: &Ctx, fresh: bool) -> Result<Value> {
    if fresh {
        let _ = refresh(ctx);
    }
    let watch: Vec<String> = ctx.db.kv("show_watch").unwrap_or_default();
    let trouble = ctx.db.cached("feed_read", i64::MAX).filter(Value::is_string);
    let l: Vec<Value> = merged(ctx)
        .into_iter()
        .map(|mut v| {
            let id = v.s("/id");
            if let Some(g) = ctx.db.cached(&format!("show_games_{id}"), i64::MAX) {
                let g = g.as_array().cloned().unwrap_or_default();
                if !g.is_empty() {
                    v["n"] = json!(g.len())
                }
                v["heads"] = json!(g.iter().filter_map(|g| g["image"].as_str()).take(5).collect::<Vec<_>>());
            }
            v["watched"] = json!(watch.contains(&id));
            v
        })
        .collect();
    Ok(json!({"list": l, "trouble": trouble}))
}
pub fn watch(ctx: &Ctx, id: &str, on: bool) -> Result<()> {
    let _edit = ctx.db.edit();
    let mut l: Vec<String> = ctx.db.kv("show_watch").unwrap_or_default();
    l.retain(|x| x != id);
    if on {
        l.push(id.into())
    }
    ctx.db.set_kv("show_watch", &l)
}
pub fn due(ctx: &Ctx) -> Vec<Value> {
    let l: Vec<String> = ctx.db.kv("show_watch").unwrap_or_default();
    let (all, now) = (known(ctx), sys::now());
    let soon = |s: &&Value| {
        let at = s["at"].as_i64().unwrap_or(0);
        if s["timed"] == true {
            (now - HOUR..now + 3 * HOUR).contains(&at)
        } else {
            at / DAY == now / DAY
        }
    };
    let hit: Vec<Value> = l.iter().filter_map(|id| all.get(id)).filter(soon).cloned().collect();
    for s in &hit {
        let _ = watch(ctx, &s.s("/id"), false);
    }
    hit
}

fn title(name: &str) -> Option<String> {
    let t = name.replace(['™', '®'], "");
    let low = t.to_lowercase();
    if ["expansion pass", "upgrade pack", "bundle", " dlc"].iter().any(|w| low.contains(w)) {
        return None;
    }
    let end = [" – nintendo switch", " - nintendo switch", ": nintendo switch", " nintendo switch", " (free update"].iter().filter_map(|w| low.find(w)).min();
    Some(t.get(..end.unwrap_or(t.len())).unwrap_or(&t).trim().to_string()).filter(|t| !t.is_empty())
}
fn strip(x: &str) -> String {
    let mut inside = false;
    let t: String = x
        .chars()
        .filter(|c| {
            let out = !inside && *c != '<';
            inside = *c == '<' || inside && *c != '>';
            out
        })
        .collect();
    plain(&t).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn direct(ctx: &Ctx, slug: &str) -> Result<Vec<Value>> {
    let shop: Vec<Value> = nintendo(ctx, slug)?
        .into_iter()
        .filter(|(_, p)| p["__typename"] == "Product" && p.s("/topLevelCategory/code") == "GAMES")
        .filter_map(|(_, p)| {
            Some(json!({
                "title": title(&p.s("/name"))?, "image": Some(p.s("/productImage/publicId")).filter(|i| !i.is_empty()).map(|i| format!("https://assets.nintendo.com/image/upload/q_auto/f_auto/w_640/{i}")),
                "date": p.s("/releaseDate").get(..10), "on": ["Switch 2"], "url": format!("https://www.nintendo.com/us/store/products/{}/", p.s("/urlKey"))
            }))
        })
        .collect();
    let n: Vec<&str> = slug.split('-').collect();
    let text = match n.as_slice() {
        [m, d, y] => page(ctx, &format!("https://www.nintendo.com/jp/nintendo-direct/description/{y}{m:0>2}{d:0>2}_en-US.html")).unwrap_or_default(),
        _ => String::new(),
    };
    let told = text.split("<h2>").skip(1).filter_map(|x| {
        let (name, rest) = x.split_once("</h2>")?;
        rest.trim_start().starts_with("<ul>").then(|| title(&strip(name)))?
    });
    let mut out: Vec<Value> = vec![];
    for g in told.map(|t| json!({"title": t, "on": ["Switch 2"]})).chain(shop) {
        let k = norm(&g.s("/title"));
        match out.iter_mut().find(|o| norm(&o.s("/title")) == k) {
            Some(o) => {
                for f in ["image", "date", "url"] {
                    if o[f].is_null() {
                        o[f] = g[f].clone()
                    }
                }
            }
            None => out.push(g),
        }
    }
    Ok(out)
}
fn shown(ctx: &Ctx, s: &Value) -> Result<Vec<Value>> {
    if s.s("/id").starts_with("nin-") {
        return direct(ctx, &s.s("/slug"));
    }
    let v = json(ctx.http.get(&format!("{FEED}/show/{}.json", s.s("/id").trim_start_matches("ig-"))))?;
    let mut out = v.arr("/games").to_vec();
    for g in &mut out {
        g["film"] = json!(g["film"].as_str().map(|f| format!("https://www.youtube.com/watch?v={f}")))
    }
    let mut seen = HashSet::new();
    out.retain(|g| !g.s("/title").is_empty() && seen.insert(norm(&g.s("/title"))));
    Ok(out)
}
fn games(ctx: &Ctx, s: &Value) -> Result<Value> {
    let (at, now) = (s["at"].as_i64().unwrap_or(0), sys::now());
    if at > now + HOUR && s["n"].as_u64().unwrap_or(0) == 0 {
        return Ok(json!([]));
    }
    let age = if at > now - 3 * DAY { HOUR } else { DAY };
    store::cached(ctx, &format!("show_games_{}", s.s("/id")), age, || Ok(json!(shown(ctx, s)?)))
}

fn abroad(ctx: &Ctx, name: &str) -> Option<Value> {
    let k = norm(name);
    let v = store::cached(ctx, &format!("nin_i_{}_{k}", ctx.region().0), DAY, || {
        let l = browse::nin_find(ctx, name)?;
        Ok(json!(l.iter().find(|d| title(&d.s("/title")).is_some_and(|t| norm(&t) == k)).map(browse::nin_item)))
    });
    v.ok().filter(Value::is_object)
}
fn shops(ctx: &Ctx, l: &[Value]) -> Vec<Value> {
    let xbox = format!("https://www.xbox.com/{}/games/store/x/", ctx.xbox_web());
    let bases = [
        ("steam", "https://store.steampowered.com/app/"),
        ("epic", "https://store.epicgames.com/p/"),
        ("gog", "https://www.gog.com/"),
        ("xbox", xbox.as_str()),
        ("playstation", "https://store.playstation.com/"),
    ];
    let one = |g: &Value| {
        let (mut g, name) = (g.clone(), g.s("/title"));
        let on = |p: &str| g.arr("/on").iter().any(|x| x.as_str().is_some_and(|x| x.contains(p)));
        let (pc, switch) = (on("Windows"), on("Switch"));
        if !g["shops"].is_object() {
            g["shops"] = json!({})
        }
        if pc && !g["shops"]["steam"].is_string() {
            if let Some(i) = store::steam_id(ctx, &name) {
                g["shops"]["steam"] = json!(i)
            }
        }
        let id =
            |shop: &str| Some(g.s(&format!("/shops/{shop}"))).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || "-_/".contains(c)));
        let mut links: Vec<Value> = bases.iter().filter_map(|(p, base)| Some(json!({"p": p, "url": format!("{base}{}", id(p)?)}))).collect();
        let steam = id("steam");
        let eshop = switch.then(|| abroad(ctx, &name)).flatten();
        if let Some(u) = eshop.as_ref().map(|i| &i["url"]).or(Some(&g["url"])).filter(|u| u.is_string()) {
            links.push(json!({"p": "nintendo", "url": u}))
        }
        if let Some(i) = eshop {
            for f in PRICE {
                g[f] = i[f].clone()
            }
            if let Some(d) = i["date"].as_i64() {
                g["soon"] = json!(d > sys::now())
            }
            let own: Vec<&str> = i.arr("/tn").iter().flat_map(|t| feeds::genre(&t.s("/0"))).collect();
            g["genres"] = json!(joined(&g["genres"], &own))
        }
        g["steam"] = json!(steam);
        g["links"] = json!(links);
        g
    };
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, Value)> = std::thread::scope(|t| {
        let run = || std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, one(l.get(n)?))))).collect::<Vec<_>>();
        let all: Vec<_> = (0..6).map(|_| t.spawn(run)).collect();
        all.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

fn joined(old: &Value, new: &[&str]) -> Vec<String> {
    let mut l: Vec<String> =
        old.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).chain(new.iter().map(|x| x.to_string())).collect();
    let mut seen = HashSet::new();
    l.retain(|x| seen.insert(x.clone()));
    l
}
fn facts(ctx: &Ctx, l: &mut [Value]) -> Result<()> {
    let ids: Vec<String> = l.iter().map(|g| g.s("/steam")).filter(|i| !i.is_empty()).collect();
    let mut found: HashMap<String, Value> = HashMap::new();
    for part in ids.chunks(50) {
        for i in steam_api::items(ctx, part, json!({"include_release": true, "include_tag_count": 10, "include_related_items": true}))? {
            found.insert(i.s("/appid"), i);
        }
    }
    for g in l {
        let Some(i) = found.get(&g.s("/steam")) else { continue };
        if let Some(p) = platforms::steam_item(ctx, i).filter(|p| p["price"].is_number()) {
            for f in PRICE {
                g[f] = p[f].clone()
            }
        }
        g["soon"] = json!(i.at("/release/is_coming_soon") == true);
        let tags: Vec<u64> = i.arr("/tags").iter().filter_map(|t| t["tagid"].as_u64()).collect();
        g["genres"] = json!(joined(&g["genres"], &browse::genres_of(&tags)));
        g["t"] = json!(tags);
        g["demo"] = json!(radar::demo(i).is_some());
        g["ea"] = json!(radar::early(i))
    }
    Ok(())
}

pub fn one(ctx: &Ctx, id: &str, with_shops: bool) -> Result<Value> {
    let Some(mut s) = known(ctx).get(id).cloned() else { bail!("Diese Konferenz ist nicht bekannt") };
    let l = games(ctx, &s)?;
    let l = l.as_array().cloned().unwrap_or_default();
    s["games"] = if with_shops && !l.is_empty() {
        let key = format!("{id}_{}_{}", ctx.region().0, l.len());
        store::cached(ctx, &format!("show_all_{key}"), 3 * HOUR, || {
            let mut l = store::cached(ctx, &format!("show_links_{key}"), DAY, || Ok(json!(shops(ctx, &l))))?.as_array().cloned().unwrap_or_default();
            facts(ctx, &mut l)?;
            Ok(json!(l))
        })
        .or_else(|_| Ok::<_, anyhow::Error>(ctx.db.cached(&format!("show_links_{key}"), i64::MAX).unwrap_or(json!(l))))?
    } else {
        json!(l)
    };
    s["watched"] = json!(ctx.db.kv::<Vec<String>>("show_watch").unwrap_or_default().iter().any(|x| x == id));
    let site = if id.starts_with("nin-") { NINTENDO } else { IGDB };
    s["page"] = json!(format!("{site}/{}", s.s("/slug")));
    Ok(s)
}

#[test]
fn uhrzeiten() {
    assert_eq!(clock("Tune in on September 9 at 7am PT / 10am ET"), Some(7 * HOUR));
    assert_eq!(clock("on Jan. 7 at 6 a.m. PST for roughly 15 minutes"), Some(6 * HOUR));
    assert_eq!(clock("at 2:30 PM PT"), Some(14 * HOUR + 1800));
    assert_eq!(clock("ohne Zeit"), None);
    let day = |s: &str| pacific(iso(s).unwrap() / DAY);
    assert_eq!((day("2026-03-07"), day("2026-03-08"), day("2026-10-31"), day("2026-11-01")), (8, 7, 7, 8));
}
