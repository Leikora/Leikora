use crate::{
    http::{plain, J},
    model::{cut, norm},
    platforms::Ctx,
    steam_api, store, sys,
};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    sync::{Arc, Condvar, Mutex},
};

pub const FEEDS: [&str; 3] = ["gamesplanet", "gmg", "indiegala"];
type List = Arc<Vec<Value>>;
#[derive(Default)]
struct State {
    lists: HashMap<String, (i64, List)>,
    busy: HashSet<String>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static READY: Condvar = Condvar::new();
const AGE: i64 = 12 * 3600;

fn inner<'a>(x: &'a str, tag: &str) -> Option<&'a str> {
    let a = x.find(&format!("<{tag}>"))? + tag.len() + 2;
    let b = x[a..].find(&format!("</{tag}>"))?;
    Some(x[a..a + b].trim())
}
pub(crate) fn text(x: &str, tag: &str) -> String {
    let t = inner(x, tag).unwrap_or("");
    let t = t.strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")).unwrap_or(t);
    plain(t).trim().to_string()
}
fn num(x: &str, tag: &str) -> Option<f64> {
    text(x, tag).parse().ok()
}
pub(crate) fn drm(k: &str) -> Option<&'static str> {
    Some(match k {
        "steam" => "Steam",
        "uplay" => "Ubisoft Connect",
        "gog" => "GOG",
        "msstore" | "microsoft" => "Microsoft Store",
        "epic" | "epicgames" => "Epic Games",
        "rockstarsocial" | "rockstarsocialclub" => "Rockstar",
        "arenanet" => "ArenaNet",
        "zenimax" | "teso" => "ZeniMax",
        "wargaming" => "Wargaming",
        "download" | "other" | "indieio" | "giants" | "ncsoft" | "eveonline" => "Eigener Launcher",
        _ => return None,
    })
}
pub(crate) fn genre(t: &str) -> Vec<&'static str> {
    let t = t.to_lowercase();
    [
        ("action", "action"),
        ("adventure", "adventure"),
        ("rpg", "rpg"),
        ("rollenspiel", "rpg"),
        ("strateg", "strategy"),
        ("simulation", "simulation"),
        ("shooter", "shooter"),
        ("fps", "shooter"),
        ("racing", "racing"),
        ("rennspiel", "racing"),
        ("sport", "sports"),
        ("puzzle", "puzzle"),
        ("horror", "horror"),
        ("platform", "platformer"),
        ("fighting", "fighting"),
        ("casual", "cozy"),
        ("building", "building"),
        ("aventure", "adventure"),
        ("stratég", "strategy"),
        ("jeu de rôle", "rpg"),
        ("course", "racing"),
        ("réflexion", "puzzle"),
    ]
    .iter()
    .filter(|x| t.contains(x.0))
    .map(|x| x.1)
    .collect()
}
fn gp(x: &str, cur: &str) -> Option<Value> {
    let (now, reg) = (num(x, "price")?, num(x, "price_base").unwrap_or(0.0));
    Some(json!({
        "title": text(x, "name"), "steam": text(x, "steam_id").strip_prefix("app/"), "image": text(x, "teaser620"), "price": now, "regular": reg.max(now),
        "cut": cut(now, reg), "currency": cur, "shop": "Gamesplanet", "url": text(x, "link"), "g": genre(&text(x, "category")),
        "drm": [drm(&text(x, "delivery_type"))?]
    }))
}
fn gmg(x: &str, _: &str) -> Option<Value> {
    let (now, reg) = (num(x, "price")?, num(x, "rrp_price").unwrap_or(0.0));
    let id = text(x, "steamapp_id");
    Some(json!({
        "title": text(x, "product_name"), "steam": Some(id).filter(|i| !i.is_empty() && i != "0" && i.chars().all(|c| c.is_ascii_digit())),
        "image": text(x, "image_url"), "price": now, "regular": reg.max(now), "cut": cut(now, reg), "currency": text(x, "currency"),
        "shop": "GreenManGaming", "url": text(x, "deep_link"), "g": genre(&text(x, "categories")), "drm": [drm(&text(x, "drm"))?]
    }))
}
fn gala(x: &str, cur: &str) -> Option<Value> {
    let (now, reg) = (num(x, &format!("discountPrice{cur}")).or_else(|| num(x, &format!("price{cur}")))?, num(x, &format!("price{cur}"))?);
    let (url, info) = (text(x, "link"), text(x, "drminfo"));
    let id = url.rsplit('/').next().filter(|i| i.len() > 1 && i.chars().all(|c| c.is_ascii_digit())).map(str::to_string);
    if text(x, "state") != "available" {
        return None;
    }
    Some(json!({
        "title": text(x, "title"), "steam": id, "image": format!("https://www.indiegalacdn.com/{}", text(x, "boximg")), "price": now,
        "regular": reg.max(now), "cut": cut(now, reg), "currency": cur, "shop": "IndieGala", "url": url, "date": crate::platforms::iso(&text(x, "date")),
        "drm": [if info.contains("Steam") { "Steam" } else { "DRM-frei" }]
    }))
}

fn read(ctx: &Ctx, url: &str, tag: &str, cur: &str, f: fn(&str, &str) -> Option<Value>, out: &mut Vec<Value>) -> Result<usize> {
    let mut r = crate::http::fine(crate::http::send(ctx.http.get(url).timeout(std::time::Duration::from_secs(240)))?)?;
    let (end, mut buf, mut chunk, mut n) = (format!("</{tag}>").into_bytes(), Vec::<u8>::new(), vec![0u8; 1 << 16], 0);
    loop {
        let k = r.read(&mut chunk)?;
        if k == 0 {
            break;
        }
        let from = buf.len().saturating_sub(end.len());
        buf.extend_from_slice(&chunk[..k]);
        let (mut done, mut at) = (0, from);
        while let Some(i) = buf[at..].windows(end.len()).position(|w| w == end) {
            let stop = at + i + end.len();
            let x = String::from_utf8_lossy(&buf[done..stop]);
            n += 1;
            if let Some(v) = x
                .find(&format!("<{tag}>"))
                .and_then(|a| f(&x[a..], cur))
                .filter(|v| !v.s("/title").is_empty() && v.s("/url").starts_with("https://") && v["price"].as_f64().is_none_or(|p| p > 0.0))
            {
                out.push(v)
            }
            done = stop;
            at = stop;
        }
        buf.drain(..done);
        if buf.len() > 4_000_000 {
            bail!("Unerwartetes Format")
        }
    }
    Ok(n)
}
fn load(ctx: &Ctx, shop: &str) -> Result<Vec<Value>> {
    let (cc, cur) = (ctx.region().0, ctx.cash(shop).unwrap_or("USD"));
    let mut o = vec![];
    match shop {
        "gamesplanet" => {
            let (host, c) = match cc.as_str() {
                "FR" | "BE" | "LU" | "MC" if ctx.region().2 == "fr" => ("fr", cur),
                _ => (
                    if cur == "GBP" {
                        "uk"
                    } else if cur == "EUR" {
                        "de"
                    } else {
                        "us"
                    },
                    cur,
                ),
            };
            read(ctx, &format!("https://{host}.gamesplanet.com/api/v1/products/feed.xml"), "product", c, gp, &mut o)?;
        }
        crate::instant::ID => {
            let mut maps = vec![];
            read(ctx, "https://www.instant-gaming.com/sitemap_ig.xml", "sitemap", cur, crate::instant::map, &mut maps)?;
            for m in maps {
                read(ctx, &m.s("/url"), "url", cur, crate::instant::product, &mut o)?;
            }
        }
        "epic" => o = crate::epic_store::deals(ctx)?,
        "gmg" => {
            let mut ask = |cur: &str| {
                let url = format!("https://api.greenmangaming.com/api/productfeed/prices/current?cc={}&cur={}&lang=en", cc.to_lowercase(), cur.to_lowercase());
                read(ctx, &url, "product", cur, gmg, &mut o)
            };
            let mut tries = vec![cur, crate::world::home(&cc), "USD", "EUR", "GBP"];
            let mut seen = HashSet::new();
            tries.retain(|c| seen.insert(*c));
            let mut last = Ok(0);
            for c in tries {
                last = ask(c);
                if last.is_ok() {
                    break;
                }
            }
            last?;
        }
        _ => {
            for p in 1..=10 {
                let n = read(ctx, &format!("https://www.indiegala.com/store_games_rss?page={p}&sale=true"), "item", cur, gala, &mut o)?;
                if n < 400 {
                    break;
                }
            }
        }
    }
    if o.is_empty() {
        bail!("Die Preisliste ist leer")
    }
    let mut seen = HashSet::new();
    o.retain(|i| seen.insert(i.s("/url")));
    Ok(o)
}

pub fn list(ctx: &Ctx, shop: &str, wait: u64) -> Option<List> {
    let (cc, cur, _) = ctx.region();
    let (key, age) = if shop == crate::instant::ID { (format!("feed_{shop}_all"), 3 * 86400) } else { (format!("feed_{shop}_{cc}_{cur}"), AGE) };
    let mut g = STATE.lock().unwrap();
    let st = g.get_or_insert_with(Default::default);
    if !st.lists.contains_key(&key) {
        if let Some(v) = ctx.db.cached(&key, 14 * 86400) {
            let l: List = Arc::new(v["l"].as_array().cloned().unwrap_or_default());
            st.lists.insert(key.clone(), (v["at"].as_i64().unwrap_or(0), l));
        }
    }
    let old = st.lists.get(&key).cloned();
    if old.as_ref().is_some_and(|x| sys::now() - x.0 < age) {
        return old.map(|x| x.1);
    }
    if st.busy.insert(key.clone()) {
        let (c, k, s) = (Ctx { db: ctx.db.clone(), http: ctx.http.clone() }, key.clone(), shop.to_string());
        std::thread::spawn(move || {
            let r = load(&c, &s);
            let mut g = STATE.lock().unwrap();
            let st = g.get_or_insert_with(Default::default);
            match r {
                Ok(l) => {
                    let at = sys::now();
                    c.db.cache(&k, &json!({"at": at, "l": l}));
                    st.lists.insert(k.clone(), (at, Arc::new(l)));
                }
                Err(e) => {
                    eprintln!("{s}: {e:#}");
                    let l = st.lists.get(&k).map(|x| x.1.clone()).unwrap_or_default();
                    st.lists.insert(k.clone(), (sys::now() - age + 3600, l));
                }
            }
            st.busy.remove(&k);
            READY.notify_all();
        });
    }
    if old.as_ref().is_some_and(|x| !x.1.is_empty()) || wait == 0 {
        return old.map(|x| x.1);
    }
    let (g, _) = READY.wait_timeout_while(g, std::time::Duration::from_secs(wait), |s| s.as_ref().is_some_and(|s| s.busy.contains(&key))).unwrap();
    g.as_ref().and_then(|s| s.lists.get(&key)).map(|x| x.1.clone())
}
pub fn busy(ctx: &Ctx, shop: &str) -> bool {
    let (cc, cur, _) = ctx.region();
    STATE.lock().unwrap().as_ref().is_some_and(|s| s.busy.contains(&format!("feed_{shop}_{cc}_{cur}")))
}

pub fn offers(ctx: &Ctx, steam: &str, title: &str) -> Vec<Value> {
    let k = norm(title);
    let off = off(ctx);
    FEEDS
        .iter()
        .filter(|s| !off.contains(**s))
        .filter_map(|s| {
            let l = list(ctx, s, 0)?;
            l.iter()
                .filter(|i| norm(&i.s("/title")) == k && (steam.is_empty() || i["steam"].is_null() || i.s("/steam") == steam))
                .min_by(|a, b| a["price"].as_f64().unwrap_or(1e9).total_cmp(&b["price"].as_f64().unwrap_or(1e9)))
                .cloned()
        })
        .map(|i| {
            json!({
                "shop": i["shop"], "price": i["price"], "regular": i["regular"], "cut": i["cut"], "currency": i["currency"], "url": i["url"], "drm": i["drm"]
            })
        })
        .collect()
}
pub const DEALERS: [(&str, &str); 6] = [
    ("gamesplanet", "Gamesplanet"),
    ("gmg", "GreenManGaming"),
    ("indiegala", "IndieGala"),
    ("fanatical", "Fanatical"),
    ("gamersgate", "GamersGate"),
    (crate::instant::ID, "Instant Gaming"),
];

pub fn off(ctx: &Ctx) -> HashSet<String> {
    ctx.db.kv::<Value>("settings").unwrap_or_default().arr("/dealers_off").iter().filter_map(|s| s.as_str().map(str::to_string)).collect()
}

pub fn popular(ctx: &Ctx) -> HashMap<String, usize> {
    let cc = ctx.region().0;
    store::cached(ctx, &format!("ranks_{cc}"), 24 * 3600, || {
        let l: Vec<Vec<String>> = std::thread::scope(|t| {
            (0..10u64)
                .map(|n| {
                    t.spawn(move || {
                        steam_api::query(
                            ctx,
                            json!({"start": n * 200, "count": 200, "sort": 10, "filters": {"released_only": true, "type_filters": {"include_games": true}}}),
                            json!({}),
                        )
                        .map(|v| v.arr("/store_items").iter().map(|i| format!("{}|{}", i.s("/appid"), norm(&i.s("/name")))).collect())
                        .unwrap_or_default()
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });
        let l: Vec<String> = l.into_iter().flatten().collect();
        if l.is_empty() {
            bail!("Keine Rangliste")
        }
        Ok(json!(l))
    })
    .ok()
    .and_then(|v| {
        v.as_array().map(|l| {
            let mut m = HashMap::new();
            for (n, i) in l.iter().enumerate() {
                for k in i.as_str().unwrap_or("").splitn(2, '|').filter(|k| !k.is_empty()) {
                    m.entry(k.to_string()).or_insert(n);
                }
            }
            m
        })
    })
    .unwrap_or_default()
}
#[test]
fn eintraege() {
    let v = gp(
        "<product><name>A &amp; B</name><price>5.0</price><price_base>20.0</price_base><link>https://x</link><category>Strategie (Building)</category><delivery_type>steam</delivery_type><steam_id>app/12</steam_id></product>",
        "EUR"
    ).unwrap();
    assert_eq!((v.s("/title"), v["cut"].as_i64(), v.s("/steam"), v["g"].clone()), ("A & B".into(), Some(75), "12".into(), json!(["strategy", "building"])));
    assert!(gmg("<product><product_name>K</product_name><price>5</price><drm>giftcard</drm></product>", "EUR").is_none());
}
