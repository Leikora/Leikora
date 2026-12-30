use crate::{
    http::{enc, json, J},
    model::{cut, norm},
    platforms::{self, Ctx},
    steam_api, store, sys,
};
use anyhow::{bail, Result};
use base64::Engine as _;
use serde_json::{json, Value};

mod consoles;
pub(crate) use consoles::nintendo_detail;
pub(crate) use consoles::{nin_find, nin_ids, nin_item, nin_soon, xbox_get, xbox_item};
use consoles::{nin_genre, nintendo, playstation, xbox};

pub const SHOPS: [&str; 11] = ["steam", "epic", "gog", "xbox", "nintendo", "playstation", "gamesplanet", "gmg", "indiegala", "fanatical", "gamersgate"];

const GENRES: &[(&str, &[u64], &str, &str, &str, &str)] = &[
    ("action", &[19], "action", "Action & adventure", "action", "ACTION"),
    ("adventure", &[21], "adventure", "Action & adventure", "adventure", "ADVENTURE"),
    ("rpg", &[122], "role-playing", "Role playing", "rpg", "ROLE_PLAYING_GAMES"),
    ("strategy", &[9], "strategy", "Strategy", "strategy", "STRATEGY"),
    ("simulation", &[599], "simulation", "Simulation", "simulation", "SIMULATION"),
    ("shooter", &[1774, 1663], "shooter", "Shooter", "shooter", "SHOOTER"),
    ("puzzle", &[1664], "puzzle", "Puzzle & trivia", "puzzle", "PUZZLE"),
    ("platformer", &[1625], "platformer", "Platformer", "platformer", "PLATFORMER"),
    ("racing", &[699], "racing", "Racing & flying", "racing", "RACING"),
    ("sports", &[701], "sports", "Sports", "sports", "SPORTS"),
    ("fighting", &[1743], "fighting", "Fighting", "fighting", "FIGHTING"),
    ("cards", &[1666], "card-game", "Card & board", "board_game", ""),
    ("horror", &[1667], "horror", "", "", "HORROR"),
    ("fantasy", &[1684], "fantasy", "", "", "FANTASY"),
    ("scifi", &[3942], "sci-fi", "", "", ""),
    ("survival", &[1662], "survival", "", "", ""),
    ("openworld", &[1695], "open-world", "", "", ""),
    ("roguelike", &[1716, 3959], "roguelike,roguelite", "", "", ""),
    ("building", &[4328, 1643], "city-builder,building", "", "", ""),
    ("management", &[12472], "management", "", "", ""),
    ("metroidvania", &[1628], "metroidvania", "", "", ""),
    ("pointclick", &[1698], "point-and-click", "", "", ""),
    ("cozy", &[97376, 1654], "cozy,relaxing", "", "", ""),
    ("story", &[1742], "story-rich", "", "", ""),
];
type Genre = (&'static str, &'static [u64], &'static str, &'static str, &'static str, &'static str);

pub(crate) fn steam_tags(names: &[&str]) -> Vec<u64> {
    GENRES.iter().filter(|g| names.contains(&g.0)).map(|g| g.1[0]).collect()
}

pub(crate) fn genres_of(tags: &[u64]) -> Vec<&'static str> {
    GENRES.iter().filter(|g| g.1.iter().any(|t| tags.contains(t))).map(|g| g.0).collect()
}

struct F {
    q: String,
    genre: Option<Genre>,
    max: Option<f64>,
    free: bool,
    demo: bool,
    gem: bool,
    sale: bool,
    cut: i64,
    mode: String,
    sort: String,
}
impl F {
    fn new(a: &Value) -> Result<Self> {
        let g = a.s("/genre");
        let genre = GENRES.iter().find(|x| x.0 == g).copied();
        if !g.is_empty() && genre.is_none() {
            bail!("Unbekanntes Genre")
        }
        let sort = a.s("/sort");
        Ok(Self {
            q: a.s("/q").trim().chars().take(80).collect(),
            genre,
            max: a["max"].as_f64().filter(|m| *m > 0.0),
            free: a["free"] == true,
            demo: a["demo"] == true,
            gem: a["gem"] == true,
            sale: a["sale"] == true || a["cut"].as_i64() > Some(0),
            cut: a["cut"].as_i64().unwrap_or(0).clamp(0, 95),
            mode: a.s("/mode"),
            sort: if sort.is_empty() { "pop".into() } else { sort },
        })
    }
    fn key(&self) -> String {
        format!(
            "{}|{}|{:?}|{}|{}|{}|{}|{}|{}|{}",
            norm(&self.q),
            self.genre.map(|g| g.0).unwrap_or(""),
            self.max,
            self.free,
            self.demo,
            self.gem,
            self.sale,
            self.cut,
            self.mode,
            self.sort
        )
    }
    fn mode_tags(&self) -> &'static [u64] {
        match self.mode.as_str() {
            "single" => &[4182],
            "coop" => &[1685, 3843, 3841],
            "multi" => &[3859, 1775, 3843],
            _ => &[],
        }
    }

    fn fits(&self, i: &Value) -> bool {
        let p = i["price"].as_f64();
        (!self.free || p == Some(0.0))
            && self.max.is_none_or(|m| p.is_some_and(|p| p <= m))
            && (!self.sale || i["cut"].as_i64() > Some(0) && p > Some(0.0))
            && i["cut"].as_i64().unwrap_or(0) >= self.cut
    }
    fn tags_fit(&self, t: &Value) -> bool {
        let has = |l: &[u64]| l.is_empty() || t.as_array().is_some_and(|t| t.iter().any(|x| x.as_u64().is_some_and(|x| l.contains(&x))));
        has(self.genre.map(|g| g.1).unwrap_or(&[])) && has(self.mode_tags())
    }
}
struct Page {
    items: Vec<Value>,
    next: Option<u64>,
    total: Option<u64>,
}

pub fn page(ctx: &Ctx, shop: &str, a: &Value, from: u64, aged: bool) -> Result<Value> {
    if !SHOPS.contains(&shop) {
        bail!("Unbekannter Shop")
    }
    let mut f = F::new(a)?;
    if let (Some(m), Some(c)) = (f.max, ctx.cash(shop)) {
        f.max = Some(ctx.worth(m, &ctx.region().1, c).unwrap_or(m))
    }
    if let Some(n) = unable(ctx, shop, &f) {
        return Ok(json!({"items": [], "next": null, "note": n}));
    }
    let (cc, _, lo) = ctx.region();
    let key = format!("br2_{shop}_{cc}_{lo}_{}_{from}", f.key());
    let old = if aged && ctx.db.cached(&key, 1800).is_none() { ctx.db.cached(&key, 86400) } else { None };
    let is_old = old.is_some();
    let load = || {
        let p = match shop {
            "steam" if f.demo => steam_demos(ctx, &f, from),
            "steam" if f.gem => steam_gems(ctx, &f, from),
            "steam" => steam(ctx, &f, from),
            "gog" => gog(ctx, &f, from),
            "epic" => epic(ctx, &f, from),
            "fanatical" | "gamersgate" => dealer(ctx, &f, from, shop),
            "gamesplanet" | "gmg" | "indiegala" => feed(ctx, &f, from, shop),
            "xbox" => xbox(ctx, &f, from),
            "nintendo" => nintendo(ctx, &f, from),
            _ => playstation(ctx, &f, from),
        }?;
        Ok(json!({"items": p.items, "next": p.next, "total": p.total}))
    };
    let mut v = match old {
        Some(v) => v,
        None => store::cached_for(ctx, &key, 1800, 3 * 86400, load)?,
    };
    if is_old {
        v["aged"] = json!(true)
    }
    if let Some(l) = v["items"].as_array_mut() {
        for i in l {
            i["p"] = json!(shop)
        }
    }
    Ok(v)
}

fn unable(ctx: &Ctx, shop: &str, f: &F) -> Option<&'static str> {
    let g = f.genre;
    let eu = ["EUR", "GBP"].contains(&ctx.cash(shop).unwrap_or(""));
    match shop {
        s if ctx.cash(s).is_none() => Some("region"),
        "nintendo" if f.demo && !eu => Some("demo"),
        s if f.gem && s != "steam" => Some("gem"),
        s if f.demo && !["steam", "gog", "nintendo"].contains(&s) => Some("demo"),
        "xbox" if g.is_some_and(|g| g.3.is_empty()) => Some("genre"),
        "nintendo" if !eu && g.is_some_and(|g| !nin_genre(ctx, g.0)) => Some("genre"),
        "nintendo" if !eu && !f.mode.is_empty() => Some("mode"),
        "nintendo" if g.is_some_and(|g| g.4.is_empty()) => Some("genre"),
        "playstation" if g.is_some_and(|g| g.5.is_empty()) => Some("genre"),
        "xbox" | "nintendo" | "playstation" if f.sort == "rating" => Some("rating"),
        "xbox" if !f.q.is_empty() && (g.is_some() || !f.mode.is_empty()) => Some("search"),
        "playstation" if !f.q.is_empty() => Some("search"),
        "playstation" if !f.mode.is_empty() => Some("mode"),
        "nintendo" if f.mode == "coop" => Some("mode"),
        "playstation" | "fanatical" | "gamersgate" | "gamesplanet" | "gmg" | "indiegala" if f.free => Some("free"),
        "gamesplanet" | "gmg" | "indiegala" if !f.mode.is_empty() => Some("mode"),
        "gamesplanet" | "gmg" | "indiegala" if f.sort == "rating" => Some("rating"),
        "epic" if g.is_some_and(|g| crate::epic_store::tag(g.0).is_none()) => Some("genre"),
        "epic" if f.sort == "rating" => Some("rating"),
        "gamersgate" if !f.mode.is_empty() => Some("mode"),
        "gamersgate" if f.sort == "rating" => Some("rating"),
        "gamersgate" if g.is_some_and(|g| crate::dealers::section(g.0).is_none()) => Some("genre"),
        "gmg" if f.sort == "new" => Some("date"),
        "indiegala" if g.is_some() => Some("genre"),
        "gamesplanet" | "gmg" if g.is_some_and(|g| !["action", "adventure", "rpg", "strategy", "simulation", "shooter", "racing", "sports"].contains(&g.0)) => {
            Some("genre")
        }
        _ => None,
    }
}
fn date(s: &str) -> Option<i64> {
    platforms::iso(&format!("{}T12:00:00Z", s.replace('.', "-").get(..10)?))
}

const STEAM: u64 = 100;
fn steam_query(ctx: &Ctx, f: &F, sort: u64, start: u64) -> Result<(Vec<Value>, u64)> {
    let mut must: Vec<Value> = vec![];
    for l in [f.genre.map(|g| g.1).unwrap_or(&[]), f.mode_tags()] {
        if !l.is_empty() {
            must.push(json!({"tagids": l.iter().map(|t| t.to_string()).collect::<Vec<_>>()}))
        }
    }
    let mut fl = json!({"released_only": true, "type_filters": {"include_games": true}});
    if !must.is_empty() {
        fl["tagids_must_match"] = json!(must)
    }
    if f.free {
        fl["price_filters"] = json!({"only_free_items": true})
    } else if f.sale {
        fl["price_filters"] = json!({"exclude_free_items": true, "min_discount_percent": f.cut.max(1)})
    } else if f.max.is_some() || f.sort == "price" {
        fl["price_filters"] = json!({"exclude_free_items": true})
    }
    let v = steam_api::query(
        ctx,
        json!({"start": start, "count": STEAM, "sort": sort, "filters": fl}),
        json!({"include_assets": true, "include_release": true, "include_reviews": true, "include_tag_count": 10, "include_basic_info": true}),
    )?;
    Ok((
        v.arr("/store_items")
            .iter()
            .filter_map(|i| {
                let o = steam_shown(ctx, i)?;
                f.fits(&o).then_some(o)
            })
            .collect(),
        v.at("/metadata/total_matching_records").as_u64().unwrap_or(0),
    ))
}
fn steam(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    if !f.q.is_empty() {
        let mut l = store::steam_search(ctx, &f.q)?;
        let t = store::tags_of(ctx, &l.iter().map(|i| i.s("/steam")).collect::<Vec<_>>());
        for i in &mut l {
            let k = i.s("/steam");
            i["t"] = t[&k].clone();
            i["url"] = json!(format!("https://store.steampowered.com/app/{k}/"));
        }
        l.retain(|i| f.fits(i) && f.tags_fit(&i["t"]));
        order(&mut l, &f.sort);
        return Ok(Page { total: Some(l.len() as u64), items: l, next: None });
    }
    if matches!(f.sort.as_str(), "price" | "cut") {
        let key = format!("sorted_{}_{}", ctx.region().0, f.key());
        let all = store::cached_for(ctx, &key, 1800, 86400, || {
            let l: Vec<Result<(Vec<Value>, u64)>> = std::thread::scope(|t| {
                (0..5)
                    .map(|n| t.spawn(move || steam_query(ctx, f, 10, n * STEAM)))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|_| bail!("Abbruch")))
                    .collect()
            });
            if l.iter().all(|x| x.is_err()) {
                return Err(l.into_iter().next().unwrap().err().unwrap());
            }
            let mut all: Vec<Value> = l.into_iter().flatten().flat_map(|x| x.0).collect();
            order(&mut all, &f.sort);
            Ok(json!(all))
        })?;
        let all = all.as_array().cloned().unwrap_or_default();
        let n = all.len() as u64;
        return Ok(Page { items: all.into_iter().skip(from as usize).take(48).collect(), next: (from + 48 < n).then_some(from + 48), total: Some(n) });
    }
    let sort = match f.sort.as_str() {
        "new" => 40,
        "rating" => 21,
        _ => 10,
    };
    let (mut out, mut at, mut total) = (vec![], from, 0);
    for _ in 0..4 {
        let (l, n) = match steam_query(ctx, f, sort, at) {
            Err(_) if !out.is_empty() => break,
            x => x?,
        };
        total = n;
        at += STEAM;
        out.extend(l);
        if out.len() >= 40 || at >= n {
            break;
        }
    }
    Ok(Page { items: out, next: (at < total).then_some(at), total: f.max.is_none().then_some(total) })
}
fn appids(html: &str) -> Vec<String> {
    let ids = html.split("data-ds-appid=\"").skip(1).filter_map(|x| x.split('"').next());
    ids.filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())).map(str::to_string).collect()
}

const VOTES: std::ops::RangeInclusive<u64> = 500..=12_000;
pub fn gems(ctx: &Ctx) -> Result<Vec<Value>> {
    let v = store::cached(ctx, &format!("gems_{}", ctx.region().0), 86400, || {
        let f = &F::new(&json!({}))?;
        let mut all = vec![];
        for round in 0..5 {
            let l: Vec<Result<(Vec<Value>, u64)>> = std::thread::scope(|t| {
                let jobs: Vec<_> = (0..5).map(|n| t.spawn(move || steam_query(ctx, f, 21, (round * 5 + n) * STEAM))).collect();
                jobs.into_iter().map(|h| h.join().unwrap_or_else(|_| bail!("Abbruch"))).collect()
            });
            let l = l.into_iter().collect::<Result<Vec<_>>>()?;
            let few = l.iter().any(|p| p.0.iter().all(|i| i["votes"].as_u64() < Some(*VOTES.start())));
            all.extend(l.into_iter().flat_map(|p| p.0));
            if few {
                break;
            }
        }
        let mut seen = std::collections::HashSet::new();
        all.retain(|i| {
            i["price"].is_number() && i["rating"].as_u64() >= Some(95) && i["votes"].as_u64().is_some_and(|v| VOTES.contains(&v)) && seen.insert(i.s("/steam"))
        });
        Ok(json!(all))
    })?;
    Ok(v.as_array().cloned().unwrap_or_default())
}
fn steam_gems(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let q = norm(&f.q);
    let mut l = gems(ctx)?;
    l.retain(|i| f.fits(i) && f.tags_fit(&i["t"]) && (f.q.is_empty() || norm(&i.s("/title")).contains(&q)));
    match f.sort.as_str() {
        "new" => l.sort_by_key(|i| std::cmp::Reverse(i["date"].as_i64())),
        "price" | "cut" => order(&mut l, &f.sort),
        "rating" => {}
        _ => l.sort_by_key(|i| std::cmp::Reverse(i["votes"].as_u64())),
    }
    let n = l.len() as u64;
    Ok(Page { items: l.into_iter().skip(from as usize).take(48).collect(), next: (from + 48 < n).then_some(from + 48), total: Some(n) })
}

pub fn by_studio(ctx: &Ctx, name: &str) -> Result<Vec<Value>> {
    let v = json(ctx.http.get(&format!(
        "https://store.steampowered.com/search/results/?query&start=0&count=100&infinite=1&category1=998&l=english&cc={}&sort_by=Released_DESC&developer={}",
        ctx.region().0,
        enc(name)
    )))?;
    let mut out = vec![];
    for part in appids(&v.s("/results_html")).chunks(50) {
        for i in steam_api::items(
            ctx,
            part,
            json!({"include_assets": true, "include_release": true, "include_reviews": true, "include_basic_info": true, "include_tag_count": 10}),
        )? {
            let Some(mut o) = steam_shown(ctx, &i) else { continue };
            o["soon"] = json!(i.at("/release/is_coming_soon") == true);
            o["prec"] = json!(match i.s("/release/coming_soon_display").as_str() {
                "date_month" => "month",
                "date_quarter" => "quarter",
                "date_year" => "year",
                "date_full" => "day",
                _ if o["soon"] == true => "open",
                _ => "day",
            });
            out.push(o)
        }
    }
    Ok(out)
}
fn steam_demos(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let mode = match f.mode.as_str() {
        "single" => Some(4182),
        "coop" => Some(1685),
        "multi" => Some(3859),
        _ => None,
    };
    let tags: Vec<String> = f.genre.iter().map(|g| g.1[0]).chain(mode).map(|t| t.to_string()).collect();
    let sort = match f.sort.as_str() {
        "new" => "Released_DESC",
        "rating" => "Reviews_DESC",
        _ => "_ASC",
    };
    let ranked = matches!(f.sort.as_str(), "price" | "cut");
    let (mut out, mut at, mut total, mut seen): (Vec<Value>, _, _, _) = (vec![], from, 0, std::collections::HashSet::new());
    for _ in 0..4 {
        let v = json(ctx.http.get(&format!(
            "https://store.steampowered.com/search/results/?query&start={at}&count=50&infinite=1&category1=10&l=english&cc={}&sort_by={sort}&term={}&tags={}",
            ctx.region().0,
            enc(&f.q),
            tags.join(",")
        )))?;
        total = v["total_count"].as_u64().unwrap_or(0);
        at += 50;
        let ids = appids(&v.s("/results_html"));
        let data = json!({"include_assets": true, "include_release": true, "include_related_items": true, "include_basic_info": true, "include_tag_count": 10, "include_reviews": true});
        let by_id = |ids: &[String]| -> Result<std::collections::HashMap<String, Value>> {
            Ok(steam_api::items(ctx, ids, data.clone())?.into_iter().map(|i| (i.s("/appid"), i)).collect())
        };
        let demos = by_id(&ids)?;
        let parent = |d: &Value| d.at("/related_items/parent_appid").as_u64().map(|p| p.to_string());
        let games = by_id(&demos.values().filter_map(parent).collect::<Vec<_>>())?;
        for d in ids.iter().filter_map(|i| demos.get(i)) {
            let game = parent(d).and_then(|p| games.get(&p)).filter(|g| g["visible"] != false).unwrap_or(d);
            let Some(mut o) = steam_shown(ctx, game) else { continue };
            o["date"] = d.at("/release/steam_release_date").clone();
            o["demo"] = json!(true);
            if game.at("/release/is_coming_soon") == true {
                o["soon"] = json!(true)
            } else if std::ptr::eq(game, d) {
                o["price"] = Value::Null
            }
            if f.fits(&o) && seen.insert(o.s("/steam")) {
                out.push(o)
            }
        }
        if ids.is_empty() || at >= total || !ranked && out.len() >= 40 {
            break;
        }
    }
    if ranked {
        order(&mut out, &f.sort)
    }
    Ok(Page { items: out, next: (at < total && !ranked).then_some(at), total: (f.max.is_none() && !f.sale && !f.free && !ranked).then_some(total) })
}
fn steam_shown(ctx: &Ctx, i: &Value) -> Option<Value> {
    let mut o = platforms::steam_item(ctx, i)?;
    o["date"] = i.at("/release/steam_release_date").clone();
    o["short"] = i.at("/basic_info/short_description").clone();
    o["rating"] = i.at("/reviews/summary_filtered/percent_positive").clone();
    o["votes"] = i.at("/reviews/summary_filtered/review_count").clone();
    o["t"] = json!(i.arr("/tags").iter().filter_map(|t| t["tagid"].as_u64()).collect::<Vec<_>>());
    o["url"] = json!(format!("https://store.steampowered.com/app/{}/", i.s("/appid")));
    Some(o)
}
fn order(l: &mut [Value], sort: &str) {
    let n = |v: &Value, k: &str, or: f64| v[k].as_f64().unwrap_or(or);
    match sort {
        "price" => l.sort_by(|a, b| n(a, "price", 1e9).total_cmp(&n(b, "price", 1e9))),
        "cut" => l.sort_by(|a, b| n(b, "cut", 0.0).total_cmp(&n(a, "cut", 0.0))),
        "new" => l.sort_by(|a, b| n(b, "date", 0.0).total_cmp(&n(a, "date", 0.0))),
        "rating" => l.sort_by(|a, b| n(b, "rating", 0.0).total_cmp(&n(a, "rating", 0.0))),
        _ => {}
    }
}

pub(crate) fn gog_item(p: &Value) -> Value {
    json!({"title": p["title"], "gog": p.s("/id"), "gog_url": p["storeLink"], "url": p["storeLink"], "image": p["coverHorizontal"], "cover": p["coverVertical"], "price": p.s("/price/finalMoney/amount").parse::<f64>().ok(), "regular": p.s("/price/baseMoney/amount").parse::<f64>().ok(),
        "currency": p.at("/price/finalMoney/currency"), "cut": p.s("/price/discount").trim_matches(['-', '%']).parse::<i64>().unwrap_or(0), "shop": "GOG", "date": date(&p.s("/releaseDate")).or_else(|| date(&p.s("/storeReleaseDate"))),
        "rating": p["reviewsRating"].as_f64().filter(|r| *r > 0.0).map(|r| (r * 2.0).round()), "votes": p["reviewsCount"], "tn": p.arr("/genres").iter().chain(p.arr("/tags")).map(|t| json!([t["name"], t["slug"]])).take(14).collect::<Vec<_>>()})
}
pub(crate) fn gog_get(ctx: &Ctx, q: &str) -> Result<Value> {
    let (cc, cur) = (ctx.region().0, ctx.cash("gog").unwrap_or("USD"));
    json(
        ctx.http.get(&format!("https://catalog.gog.com/v1/catalog?{q}&productType=in:game,pack&countryCode={cc}&locale={}&currencyCode={cur}", ctx.gog_lang())),
    )
}
fn gog_demo(mut i: Value) -> Option<Value> {
    let t = i.s("/title");
    let at = t.to_lowercase().rfind("demo").filter(|n| t.is_char_boundary(*n))?;
    let name = t[..at].trim_end().trim_end_matches(['(', '-', '–', ':']).trim_end();
    if name.is_empty() {
        return None;
    }
    i["title"] = json!(name);
    (i["demo_url"], i["demo"]) = (i["url"].clone(), json!(true));
    for k in ["gog", "gog_url", "price", "regular", "rating", "votes"] {
        i[k] = Value::Null
    }
    Some(i)
}
fn gog(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let mut q = format!(
        "limit=48&order={}",
        match f.sort.as_str() {
            "new" => "desc:storeReleaseDate",
            "price" => "asc:price",
            "cut" => "desc:discount",
            "rating" => "desc:reviewsRating",
            _ if !f.q.is_empty() => "desc:score",
            _ => "desc:trending",
        }
    );
    if !f.q.is_empty() {
        q += &format!("&query=like:{}", enc(&f.q))
    } else if f.demo {
        q += "&query=like:demo"
    }
    if let Some(g) = f.genre {
        q += &format!("&tags=in:{}", g.2)
    }
    if f.free || f.demo {
        q += "&price=between:0,0"
    } else if let Some(m) = f.max {
        q += &format!("&price=between:0,{m}")
    } else if f.sort == "price" {
        q += "&price=between:0.01,1000"
    }
    if f.sale && !f.demo {
        q += "&discounted=eq:true"
    }
    if !f.mode.is_empty() {
        q += &format!("&features=in:{}", f.mode)
    }
    let (mut out, mut at, mut pages, mut total) = (vec![], from + 1, 0, 0);
    for _ in 0..4 {
        let v = gog_get(ctx, &format!("{q}&page={at}"))?;
        pages = v["pages"].as_u64().unwrap_or(0);
        total = v["productCount"].as_u64().unwrap_or(0);
        at += 1;
        out.extend(
            v.arr("/products")
                .iter()
                .filter(|p| p["productState"] != "coming-soon")
                .map(gog_item)
                .filter_map(|i| if f.demo { gog_demo(i) } else { Some(i).filter(|i| !(i["price"] == 0.0 && i.s("/title").contains("Demo"))) })
                .filter(|i| f.fits(i)),
        );
        if out.len() >= 24 || at > pages {
            break;
        }
    }
    Ok(Page { items: out, next: (at <= pages).then_some(at - 1), total: (f.cut == 0).then_some(total) })
}

fn feed(ctx: &Ctx, f: &F, from: u64, shop: &str) -> Result<Page> {
    let Some(l) = crate::feeds::list(ctx, shop, 60).filter(|l| !l.is_empty()) else {
        bail!(if crate::feeds::busy(ctx, shop) { "Die Preisliste lädt noch" } else { "Die Preisliste ist gerade nicht erreichbar" })
    };
    let q = norm(&f.q);
    let mut hit: Vec<&Value> = l
        .iter()
        .filter(|i| {
            f.fits(i)
                && (f.q.is_empty() || norm(&i.s("/title")).contains(&q))
                && f.genre.is_none_or(|g| i.arr("/g").iter().any(|x| x == g.0))
                && (f.mode.is_empty() || i.arr("/g").iter().any(|x| *x == f.mode))
        })
        .collect();
    let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
    match f.sort.as_str() {
        "price" => hit.sort_by(|a, b| n(a, "price").total_cmp(&n(b, "price"))),
        "cut" => hit.sort_by(|a, b| n(b, "cut").total_cmp(&n(a, "cut"))),
        "new" => {
            if matches!(shop, "indiegala" | "epic") {
                hit.sort_by(|a, b| n(b, "date").total_cmp(&n(a, "date")))
            }
        }
        _ => {
            let r = crate::feeds::popular(ctx);
            hit.sort_by_cached_key(|i| r.get(&i.s("/steam")).or_else(|| r.get(&norm(&i.s("/title")))).copied().unwrap_or(usize::MAX))
        }
    }
    let total = hit.len() as u64;
    let mut items: Vec<Value> = hit.into_iter().skip(from as usize).take(48).cloned().collect();
    let t = store::tags_of(ctx, &items.iter().map(|i| i.s("/steam")).filter(|s| !s.is_empty()).collect::<Vec<_>>());
    for i in &mut items {
        let k = i.s("/steam");
        if !k.is_empty() {
            i["t"] = t[&k].clone()
        }
        if let Some(o) = i.as_object_mut() {
            o.remove("g");
        }
    }
    Ok(Page { items, next: (from + 48 < total).then_some(from + 48), total: Some(total) })
}

fn dealer(ctx: &Ctx, f: &F, from: u64, shop: &str) -> Result<Page> {
    let w = crate::dealers::Wish { q: &f.q, genre: f.genre.map_or("", |g| g.0), mode: &f.mode, sort: &f.sort, max: f.max, sale: f.sale, cut: f.cut };
    let (mut out, mut at, mut more) = (vec![], from, true);
    while more && out.len() < 24 && at < from + 4 {
        let p = if shop == "fanatical" { crate::dealers::fanatical(ctx, &w, at) } else { crate::dealers::gamersgate(ctx, &w, at) }?;
        at += 1;
        more = at < p.pages;
        out.extend(p.items.into_iter().filter(|i| f.fits(i)));
    }
    if f.sort == "cut" {
        order(&mut out, "cut")
    }
    Ok(Page { items: out, next: more.then_some(at), total: None })
}

const LIVE: u64 = 100_000;
fn epic(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let listed = f.sale || f.sort == "cut";
    if from < LIVE && !f.free && (listed || f.sort == "pop" && f.q.is_empty()) {
        let mut p = feed(ctx, f, from, "epic")?;
        if !listed {
            p.next = p.next.or(Some(LIVE));
            p.total = None
        }
        return Ok(p);
    }
    let wanted: Vec<&str> = f.genre.iter().map(|g| g.0).chain(Some(f.mode.as_str()).filter(|m| !m.is_empty())).collect();
    let mut v = json!({"tag": wanted.first().and_then(|t| crate::epic_store::tag(t)).map(|t| t.to_string()), "releaseDate": format!("[,{}]", store::utc(crate::sys::now()))});
    if !f.q.is_empty() {
        v["keywords"] = json!(f.q)
    } else {
        v["sortBy"] = json!(if f.sort == "price" { "currentPrice" } else { "releaseDate" });
        v["sortDir"] = json!(if f.sort == "price" { "ASC" } else { "DESC" })
    }
    if f.free {
        v["freeGame"] = json!(true)
    } else if f.max.is_some() || f.sort == "price" {
        v["priceRange"] = json!(format!("[1,{}]", f.max.map_or(String::new(), |m| ((m * 100.0).round() as u64).to_string())))
    }
    let (mut out, mut at, mut total) = (vec![], from % LIVE, 0);
    for _ in 0..3 {
        v["start"] = json!(at);
        let (l, n) = crate::epic_store::ask(ctx, vec![v.clone()])?.remove(0);
        total = n;
        at += crate::epic_store::STEP;
        out.extend(
            l.iter()
                .filter_map(|e| crate::epic_store::item(ctx, e))
                .filter(|i| i["price"].is_number() && f.fits(i) && wanted.iter().all(|w| i.arr("/g").iter().any(|g| g == w))),
        );
        if out.len() >= 24 || at >= total {
            break;
        }
    }
    for i in &mut out {
        if let Some(o) = i.as_object_mut() {
            o.remove("g");
        }
    }
    if !f.q.is_empty() {
        order(&mut out, &f.sort)
    }
    Ok(Page { items: out, next: (at < total).then_some(LIVE + at), total: None })
}
