use crate::{
    feeds,
    http::{enc, json, J},
    model::{cut, norm},
    platforms::Ctx,
    store,
};
use anyhow::{bail, Result};
use serde_json::{json, Value};

const FANATICAL: &str = "https://www.fanatical.com";
const GAMERSGATE: &str = "https://www.gamersgate.com";

pub struct Wish<'a> {
    pub q: &'a str,
    pub genre: &'a str,
    pub mode: &'a str,
    pub sort: &'a str,
    pub max: Option<f64>,
    pub sale: bool,
    pub cut: i64,
}
pub struct Found {
    pub items: Vec<Value>,
    pub pages: u64,
}

fn categories(genre: &str) -> &'static [&'static str] {
    match genre {
        "action" => &["Action"],
        "adventure" => &["Adventure"],
        "rpg" => &["RPG"],
        "strategy" => &["Strategy"],
        "simulation" => &["Simulation"],
        "shooter" => &["Shooter", "FPS"],
        "puzzle" => &["Puzzle"],
        "platformer" => &["Platformer"],
        "racing" => &["Racing"],
        "sports" => &["Sports"],
        "fighting" => &["Fighting"],
        "cards" => &["Card Game"],
        "horror" => &["Horror"],
        "fantasy" => &["Fantasy"],
        "scifi" => &["Sci-fi"],
        "survival" => &["Survival"],
        "openworld" => &["Open World"],
        "roguelike" => &["Roguelike", "Roguelite"],
        "building" => &["Building", "City Builder"],
        "management" => &["Management"],
        "metroidvania" => &["Metroidvania"],
        "pointclick" => &["Point & Click"],
        "cozy" => &["Cozy", "Relaxing"],
        "story" => &["Story Rich"],
        "single" => &["Singleplayer"],
        "coop" => &["Co-op"],
        "multi" => &["Multiplayer"],
        _ => &[],
    }
}
pub fn section(genre: &str) -> Option<u8> {
    Some(match genre {
        "action" => 12,
        "adventure" => 3,
        "cozy" => 9,
        "sports" => 15,
        "racing" => 8,
        "rpg" => 14,
        "simulation" => 16,
        "strategy" => 13,
        _ => return None,
    })
}

pub fn fanatical(ctx: &Ctx, w: &Wish, page: u64) -> Result<Found> {
    let (cur, lo) = (ctx.cash("fanatical").unwrap_or("USD"), if ctx.region().2 == "de" { "de" } else { "en" });
    let index = match w.sort {
        "new" => "fan_release_date_desc",
        "price" => "fan_price_asc",
        "cut" => "fan_discount",
        "rating" => "fan_top_rated",
        _ => "fan",
    };
    let mut must = vec!["type:game".to_string(), format!("price.{cur}>0"), format!("release_date<={}", crate::sys::now())];
    if w.sale {
        must.push(format!("discount_percent>={}", w.cut.max(1)))
    }
    if let Some(m) = w.max {
        must.push(format!("price.{cur}<={m}"))
    }
    for l in [categories(w.genre), categories(w.mode)] {
        if !l.is_empty() {
            must.push(format!("({})", l.iter().map(|c| format!("categories:\"{c}\"")).collect::<Vec<_>>().join(" OR ")))
        }
    }
    if !w.q.is_empty() {
        must.remove(2);
    }
    let key = store::cached(ctx, "fan_key", 200, || json(ctx.http.get(&format!("{FANATICAL}/api/algolia/key"))))?;
    let v = json(
        ctx.http
            .post(&format!("https://w2m9492ddv-dsn.algolia.net/1/indexes/{index}/query"))
            .header("X-Algolia-Application-Id", "W2M9492DDV")
            .header("X-Algolia-API-Key", key.s("/key"))
            .json(&json!({"query": w.q, "page": page, "hitsPerPage": 48, "filters": must.join(" AND ")})),
    )?;
    let Some(hits) = v["hits"].as_array() else { bail!("Fanatical liefert gerade keine Daten") };
    let items = hits
        .iter()
        .filter_map(|h| {
            let (now, slug) = (h["price"][cur].as_f64().filter(|p| *p > 0.0)?, h.s("/slug"));
            if !real(ctx, now, cur, h["price"]["EUR"].as_f64()) {
                return None;
            }
            let reg = h["fullPrice"][cur].as_f64().unwrap_or(now).max(now);
            Some(json!({
                "title": h.s("/name").trim(), "price": now, "regular": reg, "cut": cut(now, reg), "currency": cur, "shop": "Fanatical",
                "image": format!("{FANATICAL}/cdn/product/original/{}?auto=compress,format&w=460", h.s("/cover")),
                "url": format!("{FANATICAL}/{lo}/game/{}", enc(&slug)), "date": h["release_date"], "rating": h["percent_recommended"].as_f64().filter(|r| *r > 0.0),
                "drm": h.arr("/drm").iter().filter_map(|d| feeds::drm(d.as_str()?)).collect::<Vec<_>>()
            }))
        })
        .collect();
    Ok(Found { items, pages: v["nbPages"].as_u64().unwrap_or(0) })
}

pub fn gamersgate(ctx: &Ctx, w: &Wish, page: u64) -> Result<Found> {
    let lo = ctx.gate();
    let mut u = format!(
        "{GAMERSGATE}/{lo}/api/games/?page={}&sort={}",
        page + 1,
        match w.sort {
            "new" => "release",
            "price" => "price_low",
            _ => "default",
        }
    );
    if !w.q.is_empty() {
        u += &format!("&query={}", enc(w.q))
    }
    if w.sale {
        u += "&price_discounted=on"
    }
    if let Some(m) = w.max {
        u += &format!("&price_lte={m}")
    }
    if let Some(c) = section(w.genre) {
        u += &format!("&categories={c}")
    }
    let v = json(ctx.http.get(&u))?;
    let Some(l) = v["catalog"].as_array() else { bail!("GamersGate liefert gerade keine Daten") };
    let pages = v["number_of_pages"].as_u64().unwrap_or(1);
    let items = l
        .iter()
        .filter(|g| {
            page < pages && g["is_available"] != false && g.at("/labels/dlc").is_null() && g.at("/labels/preorder").is_null()
        })
        .filter_map(|g| {
            let now = g.s("/raw_price").parse::<f64>().ok().filter(|p| *p > 0.0)?;
            let off = g["discount_percent"].as_f64().unwrap_or(0.0).clamp(0.0, 99.99);
            let reg = (now / (1.0 - off / 100.0) * 100.0).round() / 100.0;
            Some(json!({
                "title": g["name"], "price": now, "regular": reg, "cut": off.round() as i64, "currency": g["currency_code"], "shop": "GamersGate", "image": g["image"],
                "url": format!("{GAMERSGATE}{}", g.s("/link")), "drm": []
            }))
        })
        .collect();
    Ok(Found { items, pages })
}

pub fn price(ctx: &Ctx, shop: &str, title: &str) -> Result<Option<Value>> {
    let (cc, cur, lo) = ctx.region();
    if feeds::off(ctx).contains(shop) {
        return Ok(None);
    }
    let k = norm(title);
    let v = store::cached_for(ctx, &format!("dp_{shop}_{cc}_{cur}_{lo}_{k}"), 3 * 3600, 86400, || {
        let w = Wish { q: title, genre: "", mode: "", sort: "", max: None, sale: false, cut: 0 };
        let l = if shop == "fanatical" { fanatical(ctx, &w, 0) } else { gamersgate(ctx, &w, 0) }?.items;
        Ok(l.into_iter()
            .filter(|i| norm(&i.s("/title")) == k)
            .min_by(|a, b| a["price"].as_f64().unwrap_or(1e9).total_cmp(&b["price"].as_f64().unwrap_or(1e9)))
            .unwrap_or_default())
    })?;
    Ok(Some(v).filter(|v| v.is_object()))
}
fn real(ctx: &Ctx, now: f64, cur: &str, eur: Option<f64>) -> bool {
    !["AUD", "CAD", "JPY"].contains(&cur) || eur.and_then(|e| ctx.worth(e, "EUR", cur)).is_none_or(|e| now < e * 3.0)
}
