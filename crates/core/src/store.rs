use crate::{
    http::{enc, json, J},
    model::{cut, norm},
    platforms::Ctx,
    steam_api,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

const KEPT: i64 = 7 * 86400;
thread_local! {
    static KEPT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub(crate) fn kept_only() -> bool {
    KEPT_ONLY.get()
}
pub(crate) fn from_kept<T>(f: impl FnOnce() -> T) -> T {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            KEPT_ONLY.set(false)
        }
    }
    KEPT_ONLY.set(true);
    let _back = Back;
    f()
}

pub(crate) fn cached(ctx: &Ctx, key: &str, age: i64, f: impl FnOnce() -> Result<Value>) -> Result<Value> {
    cached_for(ctx, key, age, 14 * 86400, f)
}
pub(crate) fn cached_for(ctx: &Ctx, key: &str, age: i64, keep: i64, f: impl FnOnce() -> Result<Value>) -> Result<Value> {
    if let Some(v) = ctx.db.cached(key, age) {
        return Ok(v);
    }
    if kept_only() {
        return ctx.db.cached(key, keep.min(KEPT)).context("Noch nichts gespeichert");
    }
    match f() {
        Ok(v) => {
            ctx.db.cache(key, &v);
            Ok(v)
        }
        Err(e) if e.is::<crate::http::AuthExpired>() => Err(e),
        Err(e) => ctx.db.cached(key, keep).ok_or(e),
    }
}
fn lang(ctx: &Ctx) -> (String, String, String) {
    let (c, w, _) = ctx.region();
    (c, w, ctx.steam_lang().into())
}
pub(crate) fn https(u: String) -> String {
    u.replacen("http://", "https://", 1)
}
fn header(id: &str) -> String {
    steam_api::image(id, "header.jpg")
}

pub fn home(ctx: &Ctx) -> Result<Value> {
    let (cc, _, l) = lang(ctx);
    let steam =
        cached(ctx, &format!("home_{cc}_{l}"), 1800, || json(ctx.http.get(&format!("https://store.steampowered.com/api/featuredcategories/?cc={cc}&l={l}"))));
    let mut rows = vec![];
    if let Ok(v) = &steam {
        for (k, t) in [("specials", "specials"), ("top_sellers", "top"), ("new_releases", "new"), ("coming_soon", "soon")] {
            let mut seen = std::collections::HashSet::new();
            let items: Vec<Value> = v
                .arr(&format!("/{k}/items"))
                .iter()
                .filter(|i| i["type"].as_i64().unwrap_or(0) == 0 && seen.insert(i.s("/id")))
                .map(|i| {
                    json!({
                        "title": i["name"], "steam": i.s("/id"), "image": i["header_image"], "large": i["large_capsule_image"],
                        "price": i["final_price"].as_f64().map(|p| p / 100.0), "regular": i["original_price"].as_f64().map(|p| p / 100.0),
                        "cut": i["discount_percent"], "currency": i["currency"], "shop": "Steam",
                    })
                })
                .collect();
            if !items.is_empty() {
                rows.push(json!({"id": t, "items": items}))
            }
        }
    }
    let gog = cached(ctx, &format!("gogdeals_{cc}_{l}"), 3600, || Ok(Value::Array(gog_list(ctx, "discounted=eq:true&order=desc:trending")?)));
    if let Ok(Value::Array(items)) = gog {
        if !items.is_empty() {
            rows.insert(rows.len().min(1), json!({"id": "gog", "items": items}))
        }
    }
    if rows.is_empty() {
        steam?;
        bail!("Der Store liefert gerade keine Daten")
    }
    Ok(json!({"rows": rows}))
}

pub fn deals(ctx: &Ctx, shop: &str, page: u64) -> Result<Value> {
    let (cc, _, l) = lang(ctx);
    cached(ctx, &format!("more_{shop}_{page}_{cc}_{l}"), 1800, || {
        Ok(match shop {
            "steam" => crate::platforms::steam_deals(ctx, page)?,
            "gog" => {
                let i = gog_list(ctx, &format!("discounted=eq:true&order=desc:trending&page={}", page + 1))?;
                json!({"more": i.len() >= 20, "items": i})
            }
            "epic" => {
                let v = crate::browse::page(ctx, "epic", &json!({"sale": true, "sort": "pop"}), page * 48, false)?;
                json!({"more": v["next"].is_number(), "items": v["items"]})
            }
            _ => bail!("Unbekannter Shop"),
        })
    })
}

pub fn pool(ctx: &Ctx, shop: &str) -> Result<Value> {
    let (cc, _, l) = lang(ctx);
    let mut items: Vec<Value> = cached(ctx, &format!("pool_{shop}_{cc}_{l}"), 3600, || {
        let mut o = vec![];
        if shop == "gog" {
            o = gog_page(ctx, "discounted=eq:true&order=desc:trending", 100)?;
        } else if shop != "steam" {
            let mut at = 0;
            for _ in 0..2 {
                let v = crate::browse::page(ctx, shop, &json!({"sale": true, "sort": "pop"}), at, false)?;
                o.extend(v.arr("/items").iter().cloned());
                match v["next"].as_u64() {
                    Some(n) => at = n,
                    None => break,
                }
            }
        } else {
            for p in 0..4 {
                match deals(ctx, shop, p) {
                    Ok(v) => {
                        o.extend(v.arr("/items").iter().cloned());
                        if v["more"] != true {
                            break;
                        }
                    }
                    Err(e) if p == 0 => return Err(e),
                    _ => break,
                }
            }
        }
        o.retain(|i| i["price"].as_f64() > Some(0.0) && i["cut"].as_i64() > Some(0));
        if shop != "gog" {
            let open: Vec<(usize, String)> = o
                .iter()
                .enumerate()
                .filter(|x| x.1.s("/steam").is_empty())
                .map(|(n, i)| (n, base_title(&i.s("/title"))))
                .take(if matches!(shop, "steam" | "epic") { 60 } else { 30 })
                .collect();
            let found: Vec<(usize, Option<String>)> = std::thread::scope(|t| {
                let h: Vec<_> = open
                    .chunks(open.len().div_ceil(5).max(1))
                    .map(|c| t.spawn(move || c.iter().map(|(n, x)| (*n, steam_id(ctx, x))).collect::<Vec<_>>()))
                    .collect();
                h.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
            });
            for (n, id) in found {
                if let Some(id) = id {
                    o[n]["like"] = json!(id)
                }
            }
        }
        Ok(json!(o))
    })?
    .as_array()
    .cloned()
    .unwrap_or_default();
    let id = |i: &Value| match i.s("/steam") {
        s if s.is_empty() => i.s("/like"),
        s => s,
    };
    let ids: Vec<String> = items.iter().map(id).filter(|s| !s.is_empty()).collect();
    let t = tags_of(ctx, &ids);
    for i in &mut items {
        let k = id(i);
        if !k.is_empty() {
            i["t"] = t[&k].clone()
        }
    }
    Ok(json!(items))
}

pub fn picture(ctx: &Ctx, hit: &Value) -> Value {
    let title = hit.s("/title");
    cached(ctx, &format!("picture_{}_{}", hit.s("/steam"), norm(&title)), 14 * 86400, || {
        let id = Some(hit.s("/steam")).filter(|s| !s.is_empty()).or_else(|| steam_id(ctx, &title)).unwrap_or_default();
        let found = steam_api::items(ctx, &[&id], json!({"include_assets": true})).unwrap_or_default();
        let mut l: Vec<String> = found.iter().filter_map(|i| steam_api::asset(i, "header").or_else(|| steam_api::asset(i, "main_capsule"))).collect();
        if l.is_empty() {
            let mut bare = hit.clone();
            bare["image"] = Value::Null;
            let d = detail(ctx, &bare)?;
            l = [&d["image"], &d["background"], d.at("/shots/0/full")]
                .into_iter()
                .filter_map(|u| u.as_str())
                .filter(|u| u.starts_with("https://"))
                .map(str::to_string)
                .collect()
        }
        if l.is_empty() {
            bail!("Kein Bild gefunden")
        }
        Ok(json!(l))
    })
    .unwrap_or(json!([]))
}
pub fn heroes(ctx: &Ctx, steam: &str, title: &str) -> Value {
    cached(ctx, &format!("heroes_{steam}_{}", norm(title)), 14 * 86400, || {
        let id = if steam.is_empty() { steam_id(ctx, title).unwrap_or_default() } else { steam.to_string() };
        let mut l: Vec<String> = vec![];
        if !id.is_empty() {
            for i in steam_api::items(ctx, &[&id], json!({"include_assets": true, "include_screenshots": true})).unwrap_or_default() {
                l.extend(steam_api::asset(&i, "library_hero"));
                l.extend(i.arr("/screenshots/all_ages_screenshots").iter().take(3).map(|s| steam_api::file(&s.s("/filename"))))
            }
        }
        if let Some(g) = crate::gamesdb::find(ctx, title).ok().flatten() {
            l.extend(std::iter::once(&g["background"]).chain(g.arr("/shots").iter().take(3).map(|s| &s["full"])).filter_map(|u| u.as_str().map(str::to_string)))
        }
        if l.is_empty() {
            bail!("Kein breites Bild gefunden")
        }
        Ok(json!(l))
    })
    .unwrap_or(json!([]))
}
pub fn tags_of(ctx: &Ctx, ids: &[String]) -> Value {
    Value::Object(steam_api::remember(ctx, "shop_tags", ids, json!({"include_tag_count": 12}), json!([]), |i| {
        json!(i.arr("/tags").iter().filter_map(|t| t["tagid"].as_i64()).collect::<Vec<_>>())
    }))
}

fn base_title(t: &str) -> String {
    let mut w: Vec<&str> = t.split_whitespace().collect();
    if w.len() > 2 && matches!(w[w.len() - 1].to_lowercase().as_str(), "edition" | "collection" | "bundle" | "pack") {
        w.pop();
        while w.len() > 1
            && matches!(
                w[w.len() - 1].to_lowercase().trim_matches(['-', ':', '–', '&']),
                "" | "deluxe"
                    | "ultimate"
                    | "elite"
                    | "gold"
                    | "complete"
                    | "digital"
                    | "extras"
                    | "premium"
                    | "definitive"
                    | "super"
                    | "standard"
                    | "special"
                    | "legendary"
                    | "champions"
                    | "champion's"
                    | "goty"
                    | "launch"
                    | "cross-gen"
                    | "year"
                    | "the"
                    | "of"
                    | "game"
            )
        {
            w.pop();
        }
    }
    w.join(" ").trim_end_matches([' ', '-', ':', '–']).to_string()
}
#[test]
fn grundspiel() {
    for (a, b) in [
        ("Need for Speed Heat Deluxe Edition", "Need for Speed Heat"),
        ("FOR HONOR  Ultimate Edition", "FOR HONOR"),
        ("Dying Light 2: Stay Human Digital Extras Edition", "Dying Light 2: Stay Human"),
        ("Gone Home", "Gone Home"),
    ] {
        assert_eq!(base_title(a), b)
    }
}
pub(crate) fn gog_search(ctx: &Ctx, q: &str) -> Result<Vec<Value>> {
    gog_list(ctx, &format!("query=like:{}&order=desc:score", enc(q)))
}
fn gog_list(ctx: &Ctx, filter: &str) -> Result<Vec<Value>> {
    gog_page(ctx, filter, 20)
}
fn gog_page(ctx: &Ctx, filter: &str, n: u32) -> Result<Vec<Value>> {
    Ok(crate::browse::gog_get(ctx, &format!("limit={n}&{filter}"))?.arr("/products").iter().map(crate::browse::gog_item).collect())
}
pub(crate) fn epic_gifts(ctx: &Ctx, fresh: bool) -> Result<(Vec<Value>, i64)> {
    let (cc, _, lo) = ctx.region();
    let (key, now) = (format!("epicgifts_{cc}_{lo}"), crate::sys::now());
    let live = |g: &Value| g["start"].as_i64().is_some_and(|t| t <= now) && g["ends"].as_i64().is_some_and(|t| t > now);
    let known = |g: &Value| !g.s("/title").starts_with("Mystery Game");
    let old = ctx.db.cached(&key, 14 * 86400).unwrap_or_default();
    let read = old["at"].as_i64().unwrap_or(0);
    let moved = old.arr("/list").iter().flat_map(|g| [g["start"].as_i64(), g["ends"].as_i64()]).flatten().any(|t| read <= t && t <= now);
    let ready = old.arr("/list").iter().any(|g| live(g) && known(g));
    let age = match (fresh || moved, ready) {
        (true, _) => 30,
        (_, false) => 300,
        _ => 1800,
    };
    let v = if now - read < age || kept_only() {
        old
    } else {
        let url = format!("https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale={}&country={cc}&allowCountries={cc}", ctx.epic_lang());
        match json(ctx.http.get(&url)) {
            Ok(v) => {
                let gift = |e: &Value| {
                    let when = ["promotionalOffers", "upcomingPromotionalOffers"].iter().flat_map(|k| e.arr(&format!("/promotions/{k}")));
                    let p = when.flat_map(|p| p.arr("/promotionalOffers")).find(|p| p.at("/discountSetting/discountPercentage") == 0)?;
                    let mut g = crate::epic_store::item(ctx, e)?;
                    let regular = g["regular"].as_f64().filter(|r| *r > 0.0);
                    (g["id"], g["platform"], g["price"], g["regular"]) = (json!(format!("epic:{}", e.s("/id"))), json!("epic"), json!(0.0), json!(regular));
                    (g["start"], g["ends"]) = (json!(crate::platforms::iso(&p.s("/startDate"))), json!(crate::platforms::iso(&p.s("/endDate"))));
                    Some(g)
                };
                let v = json!({"at": now, "list": v.arr("/data/Catalog/searchStore/elements").iter().filter_map(gift).collect::<Vec<_>>()});
                ctx.db.cache(&key, &v);
                v
            }
            Err(e) if old.is_null() => return Err(e),
            Err(_) => old,
        }
    };
    let next = v.arr("/list").iter().flat_map(|g| [g["start"].as_i64(), g["ends"].as_i64()]).flatten().filter(|t| *t > now).min();
    let list: Vec<Value> = v.arr("/list").iter().filter(|g| live(g) && known(g)).cloned().collect();
    let wait = if list.is_empty() { 300 } else { next.map_or(3600, |t| (t - now + 60).clamp(60, 3600)) };
    Ok((list, wait))
}

fn same(a: &str, b: &str) -> bool {
    let k = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    k(a) == k(b) || a.starts_with("Epic Game") && b.starts_with("Epic Game")
}

pub(crate) fn steam_search(ctx: &Ctx, q: &str) -> Result<Vec<Value>> {
    let (cc, _, l) = lang(ctx);
    let v = json(ctx.http.get(&format!("https://store.steampowered.com/api/storesearch/?term={}&cc={cc}&l={l}", enc(q))))?;
    Ok(v.arr("/items")
        .iter()
        .filter(|i| i.s("/type") == "app" || i["type"].is_null())
        .map(|i| {
            let (f, r) = (i.at("/price/final").as_f64().map(|p| p / 100.0), i.at("/price/initial").as_f64().map(|p| p / 100.0));
            json!({
                "title": i["name"], "steam": i.s("/id"), "image": header(&i.s("/id")), "price": f, "regular": r,
                "cut": f.zip(r).map_or(0, |(f, r)| cut(f, r)), "currency": i.at("/price/currency"), "shop": "Steam", "score": i["metascore"]
            })
        })
        .collect())
}

pub(crate) fn utc(at: i64) -> String {
    let (y, m, d) = crate::sys::date(at / 86400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:00:00.000Z", at % 86400 / 3600)
}

fn merge(list: &mut Vec<Value>, new: Vec<Value>) {
    for n in new {
        let k = norm(&n.s("/title"));
        match list.iter_mut().find(|o| norm(&o.s("/title")) == k) {
            Some(o) => {
                let cheaper = match (n["price"].as_f64(), o["price"].as_f64()) {
                    (Some(a), Some(b)) => a < b && n["currency"] == o["currency"],
                    (Some(_), None) => true,
                    _ => false,
                };
                for (key, v) in n.as_object().unwrap() {
                    let price = matches!(key.as_str(), "price" | "regular" | "cut" | "currency" | "shop");
                    if (price && cheaper) || (!price && o[key].is_null()) {
                        o[key] = v.clone()
                    }
                }
            }
            None => list.push(n),
        }
    }
}

pub fn search(ctx: &Ctx, q: &str) -> Result<Value> {
    let q = q.trim();
    if q.len() < 2 {
        return Ok(json!([]));
    }
    let (s, g, ep) = std::thread::scope(|t| {
        let ep = t.spawn(|| crate::epic_store::search(ctx, q));
        let s = t.spawn(|| steam_search(ctx, q));
        let g = t.spawn(|| gog_search(ctx, q));
        (s.join(), g.join(), ep.join())
    });
    let (s, g) = (s.unwrap_or_else(|_| Ok(vec![])), g.unwrap_or_else(|_| Ok(vec![])));
    if let (Err(e), Err(_)) = (&s, &g) {
        bail!("Suche nicht möglich. {e}")
    }
    let mut out = s.unwrap_or_default();
    merge(&mut out, g.unwrap_or_default());
    merge(&mut out, ep.unwrap_or_default());
    let nq = norm(q);
    let hit = |v: &Value| {
        let t = norm(&v.s("/title"));
        if t == nq {
            0
        } else if t.starts_with(&nq) {
            1
        } else if t.contains(&nq) {
            2
        } else if v["steam"].is_string() {
            3
        } else {
            4
        }
    };
    out.retain(|v| hit(v) < 4);
    out.sort_by_key(hit);
    Ok(Value::Array(out))
}

pub fn steam_id(ctx: &Ctx, title: &str) -> Option<String> {
    let k = norm(title);
    let v =
        cached(ctx, &format!("sid_{k}"), 30 * 86400, || Ok(json!(steam_search(ctx, title)?.iter().find(|h| norm(&h.s("/title")) == k).map(|h| h.s("/steam")))))
            .ok()?;
    v.as_str().map(str::to_string)
}

pub(crate) fn steam_app(ctx: &Ctx, id: &str) -> Result<Value> {
    if !id.chars().all(|c| c.is_ascii_digit()) {
        bail!("Ungültige Nummer")
    }
    let (cc, _, l) = lang(ctx);
    cached_for(ctx, &format!("app_{id}_{cc}_{l}"), 6 * 3600, 86400, || {
        let v = json(ctx.http.get(&format!("https://store.steampowered.com/api/appdetails?appids={id}&cc={cc}&l={l}")))?;
        if v[id]["success"] != true {
            bail!("Steam kennt dieses Spiel nicht (mehr)")
        }
        Ok(v[id]["data"].clone())
    })
}

pub fn detail(ctx: &Ctx, hit: &Value) -> Result<Value> {
    Ok(crate::gamesdb::fill(ctx, &hit.s("/title"), shop_detail(ctx, hit)?))
}
fn shop_detail(ctx: &Ctx, hit: &Value) -> Result<Value> {
    let title = hit.s("/title");
    let mut steam = hit.s("/steam");
    if steam.is_empty() {
        steam = steam_id(ctx, &title).unwrap_or_default()
    }
    if !steam.is_empty() {
        if let Ok(a) = steam_app(ctx, &steam) {
            let pick = |m: &Value| {
                json!({
                    "name": m["name"], "thumb": m["thumbnail"], "hls": m["hls_h264"],
                    "mp4": m.s("/mp4/max").is_empty().then_some(Value::Null).unwrap_or(json!(https(m.s("/mp4/max"))))
                })
            };
            let names = |p: &str| a.arr(p).iter().map(|x| x["description"].clone()).collect::<Vec<_>>();
            return Ok(json!({
                "title": a["name"], "steam": steam, "gog": hit["gog"], "gog_url": hit["gog_url"], "source": "Steam",
                "image": a["header_image"], "background": a["background_raw"], "short": a["short_description"], "html": a["about_the_game"],
                "shots": a.arr("/screenshots").iter().map(|s| json!({"thumb": s["path_thumbnail"], "full": s["path_full"]})).collect::<Vec<_>>(),
                "videos": a.arr("/movies").iter().map(pick).collect::<Vec<_>>(),
                "genres": names("/genres"), "features": names("/categories"), "developers": a["developers"], "publishers": a["publishers"],
                "release": a.at("/release_date/date"), "coming": a.at("/release_date/coming_soon"), "metacritic": a.at("/metacritic/score"),
                "req_min": a.at("/pc_requirements/minimum"), "req_rec": a.at("/pc_requirements/recommended"), "languages": a["supported_languages"],
                "age": a["required_age"], "free": a["is_free"], "reviews": crate::reviews::summary(ctx, &steam),
                "dlc_of": a.at("/fullgame/name"),
            }));
        }
    }
    let gog = hit.s("/gog");
    if !gog.is_empty() && gog.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(d) = gog_detail(ctx, &gog, hit) {
            return Ok(d);
        }
    }
    if let Some(d) = crate::epic_store::detail(ctx, hit).or_else(|| crate::microsoft::detail(ctx, hit)) {
        return Ok(d);
    }
    if hit["nintendo"] == true {
        if let Some(d) = crate::browse::nintendo_detail(ctx, &title) {
            return Ok(d);
        }
    }
    if let Some(d) = Some(hit.s("/info")).filter(|i| i.starts_with("info_")).and_then(|i| ctx.db.cached(&i, i64::MAX)) {
        return Ok(d);
    }
    Ok(json!({
        "title": title, "gog": hit["gog"], "gog_url": hit["gog_url"], "image": hit["image"], "short": hit["short"], "shots": [], "videos": [], "genres": [],
        "features": [], "source": null
    }))
}
fn gog_detail(ctx: &Ctx, id: &str, hit: &Value) -> Result<Value> {
    let lo = ctx.gog_lang();
    let g = cached(ctx, &format!("gogd_{id}_{lo}"), 86400, || json(ctx.http.get(&format!("https://api.gog.com/v2/games/{id}?locale={lo}"))))?;
    let e = &g["_embedded"];
    let names = |p: &str| e.arr(p).iter().map(|x| x["name"].clone()).collect::<Vec<_>>();
    let shot = |s: &Value, f: &str| s.s("/_links/self/href").replace("{formatter}", f);
    let need = |k: &str| {
        let os = e.arr("/supportedOperatingSystems").iter().find(|o| o.s("/operatingSystem/name") == "windows")?;
        let r = os.arr("/systemRequirements").iter().find(|r| r.s("/type") == k)?;
        let l: String = r.arr("/requirements").iter().map(|x| format!("<li><strong>{}</strong> {}</li>", x.s("/name"), x.s("/description"))).collect();
        Some(if l.is_empty() { r.s("/description") } else { format!("<ul>{l}</ul>") }).filter(|t| !t.is_empty())
    };
    let mut lang: Vec<String> = vec![];
    for l in e.arr("/localizations") {
        let n = l.s("/_embedded/language/name");
        if !n.is_empty() && !lang.contains(&n) {
            lang.push(n)
        }
    }
    Ok(json!({
        "title": e.at("/product/title"), "gog": id, "gog_url": if hit["gog_url"].is_null() { g.at("/_links/store/href") } else { &hit["gog_url"] }, "source": "GOG", "image": hit["image"],
        "background": g.at("/_links/backgroundImage/href"), "html": g["description"],
        "shots": e.arr("/screenshots").iter().map(|s| json!({"thumb": shot(s, "product_card_screenshot_748"), "full": shot(s, "1600")})).collect::<Vec<_>>(),
        "videos": e.arr("/videos").iter().filter(|v| v.s("/provider") == "youtube").map(|v| json!({"name": "Trailer", "thumb": v.at("/_links/thumbnail/href"), "web": format!("https://www.youtube.com/watch?v={}", v.s("/videoId"))})).collect::<Vec<_>>(),
        "release": e.s("/product/globalReleaseDate").get(..10), "genres": names("/tags"), "features": names("/features"), "developers": names("/developers"),
        "publishers": Some(e.s("/publisher/name")).filter(|p| !p.is_empty()).map(|p| [p]), "req_min": need("minimum"), "req_rec": need("recommended"), "languages": lang.join(", ")
    }))
}
pub fn prices(ctx: &Ctx, hit: &Value) -> Result<Value> {
    let _ = crate::world::rates(ctx);
    let title = hit.s("/title");
    let sid = match hit.s("/steam") {
        s if s.is_empty() => steam_id(ctx, &title).unwrap_or_default(),
        s => s,
    };
    let (steam, gog, ms, ep, fan, gate, ig) = std::thread::scope(|t| {
        let e = t.spawn(|| crate::epic_store::price(ctx, hit));
        let m = t.spawn(|| crate::microsoft::price(ctx, &title));
        let f = t.spawn(|| crate::dealers::price(ctx, "fanatical", &title));
        let gg = t.spawn(|| crate::dealers::price(ctx, "gamersgate", &title));
        let i = t.spawn(|| crate::instant::price(ctx, &title));
        let s = t.spawn(|| -> Result<Option<Value>> {
            let id = sid.clone();
            if id.is_empty() { return Ok(None) }
            let a = steam_app(ctx, &id)?;
            let p = &a["price_overview"];
            let free = a["is_free"] == true;
            if p.is_null() && !free { return Ok(None) }
            Ok(Some(json!({"shop": "Steam", "price": if free { json!(0.0) } else { json!(p["final"].as_f64().unwrap_or(0.0) / 100.0) }, "regular": p["initial"].as_f64().unwrap_or(0.0) / 100.0,
                "cut": p["discount_percent"].as_i64().unwrap_or(0), "currency": if free && p.is_null() { json!(ctx.cash("steam")) } else { p["currency"].clone() }, "url": format!("https://store.steampowered.com/app/{id}/"), "drm": ["Steam"]})))
        });
        let g = t.spawn(|| -> Result<Option<Value>> {
            let k = norm(&title);
            Ok(gog_search(ctx, &title)?.into_iter().find(|p| norm(&p.s("/title")) == k && p["price"].is_number()).map(|p| {
                json!({
                    "shop": "GOG", "price": p["price"], "regular": p["regular"], "cut": p["cut"], "currency": p["currency"], "url": p["gog_url"],
                    "drm": ["DRM-frei"]
                })
            }))
        });
        (s.join(), g.join(), m.join(), e.join(), f.join(), gg.join(), i.join())
    });
    let mut notes = vec![];
    let mut take = |r: std::thread::Result<Result<Option<Value>>>, n: &str| match r {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            notes.push(json!({"shop": n, "why": format!("{e:#}")}));
            None
        }
        Err(_) => None,
    };
    let (steam, gog) = (take(steam, "Steam"), take(gog, "GOG"));
    let (ms, ep) = (take(ms, "Microsoft Store"), take(ep, "Epic Games Store"));
    let (fan, gate, ig) = (take(fan, "Fanatical"), take(gate, "GamersGate"), take(ig, "Instant Gaming"));
    let mut hidden = crate::platforms::hidden_shops(ctx);
    let off = crate::feeds::off(ctx);
    hidden.extend(crate::feeds::DEALERS.iter().filter(|d| off.contains(d.0)).map(|d| d.1));
    let hide = |s: &str| hidden.iter().any(|h| h.eq_ignore_ascii_case(s) || same(h, s));
    let mut offers: Vec<Value> = [steam, gog, ms, ep, fan, gate].into_iter().flatten().collect();
    offers.extend(ig.and_then(|v| v.as_array().cloned()).unwrap_or_default());
    offers.extend(crate::feeds::offers(ctx, &sid, &title));
    let since = hit["also_at"].as_i64().or(hit["added"].as_i64()).filter(|t| crate::sys::now() - t > 86400);
    for o in hit.arr("/also") {
        let (shop, url) = (o.s("/shop"), o.s("/url"));
        if !url.starts_with("https://") || offers.iter().any(|x| same(&x.s("/shop"), &shop)) {
            continue;
        }
        offers.push(json!({
            "shop": shop, "price": if since.is_some() && o["regular"].is_number() { &o["regular"] } else { &o["price"] }, "regular": o["regular"], "cut": if since.is_some() { json!(0) } else { o["cut"].clone() }, "currency": o["currency"], "url": url,
            "drm": if o["drm"].is_array() { o["drm"].clone() } else { json!([]) }
        }));
    }
    offers.retain(|o| o["price"].is_number() && !hide(&o.s("/shop")));
    let here = ctx.region().1;
    let worth = |o: &Value| ctx.worth(o["price"].as_f64()?, o["currency"].as_str().unwrap_or(&here), &here);
    let from = hit.arr("/from");
    let wanted = |o: &Value| from.contains(&o["console"]) && from.iter().all(|f| ["xbox", "playstation", "nintendo"].iter().any(|c| f == c));
    let main = !from.is_empty() || offers.iter().any(|o| o["console"].is_null());
    for o in offers.iter_mut().filter(|o| main && o["console"].is_string() && !wanted(o)) {
        o["side"] = json!(true)
    }
    offers.sort_by_cached_key(|o| (o["side"] == true, worth(o).map_or(i64::MAX, |w| (w * 1e4) as i64)));
    if !offers.iter().any(|o| o["shop"] == "Epic Games Store") && !hide("Epic Games Store") {
        if let Some(url) = crate::epic_store::page(ctx, hit) {
            offers.push(json!({"shop": "Epic Games Store", "price": null, "url": url}));
        }
    }
    let k = norm(&title);
    let best = offers.iter().find(|o| o["price"].is_number() && o["side"] != true).cloned();
    if let Some(b) = &best {
        let _ = ctx.db.add_price(&k, b["price"].as_f64().unwrap_or(0.0), &b.s("/currency"), &b.s("/shop"));
    }
    let cur = best.as_ref().map(|b| b.s("/currency")).unwrap_or(ctx.region().1);
    let hist = ctx.db.prices(&k, &cur)?;
    let since = hist.first().map(|h| h.0).filter(|t| crate::sys::now() - t > 3 * 86400);
    let low = since.map(|t| json!({"all": hist.iter().map(|h| h.1).fold(f64::INFINITY, f64::min), "currency": cur, "since": t}));
    let tip = best.as_ref().map(|b| advice(b["price"].as_f64().unwrap_or(0.0), b["cut"].as_i64().unwrap_or(0), &hist));
    Ok(json!({"history": hist, "advice": tip, "offers": offers, "low": low, "notes": notes}))
}

pub fn subscription(ctx: &Ctx, which: &str) -> Result<Value> {
    let id = match which {
        "gamepass" => "fdd9e2a7-0fee-49f6-ad69-4354098401ff",
        "eaplay" => "1d33fbb9-b895-4732-a8ca-a55c8b99fa2c",
        _ => bail!("Unbekanntes Abo"),
    };
    let (cc, _, _) = lang(ctx);
    let lo = ctx.xbox_lang();
    cached(ctx, &format!("{which}_{cc}_{lo}"), 86400, || {
        let v = json(ctx.http.get(&format!("https://catalog.gamepass.com/sigls/v2?id={id}&language={lo}&market={cc}")))?;
        let ids: Vec<String> = v.as_array().into_iter().flatten().map(|i| i.s("/id")).filter(|s| !s.is_empty()).collect();
        let mut out = vec![];
        for c in ids.chunks(20) {
            let p = json(ctx.http.get(&format!(
                "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={cc}&languages={lo}&MS-CV=DGU1mcuYo0WMMp",
                c.join(",")
            )))?;
            out.extend(p.arr("/Products").iter().map(|x| json!(norm(&x.s("/LocalizedProperties/0/ProductTitle")))));
        }
        Ok(Value::Array(out))
    })
}

fn advice(now: f64, cut: i64, hist: &[(i64, f64, String)]) -> &'static str {
    let low = hist.iter().filter(|h| h.0 < crate::sys::now() - 86400).map(|h| h.1).fold(f64::INFINITY, f64::min);
    let long = hist.first().is_some_and(|h| crate::sys::now() - h.0 > 30 * 86400);
    if now == 0.0 {
        "buy"
    } else if low.is_finite() && (low < now || long) && now <= low * 1.05 + 0.01 || low.is_finite() && now <= low + 0.01 && cut > 0 {
        "buy"
    } else if low.is_finite() && now > low * 1.25 {
        "wait"
    } else if cut == 0 && low.is_finite() && low < now {
        "wait"
    } else if cut >= 50 {
        "good"
    } else {
        "none"
    }
}
#[test]
fn kaufen_oder_warten() {
    let h = |p: &[f64]| p.iter().enumerate().map(|(i, x)| (crate::sys::now() - 86400 * (90 - i as i64), *x, String::new())).collect::<Vec<_>>();
    assert_eq!(advice(10.0, 50, &h(&[9.99, 10.0])), "buy");
    assert_eq!(advice(30.0, 0, &h(&[10.0, 30.0])), "wait");
    assert_eq!(advice(30.0, 0, &[]), "none");
    assert_eq!(advice(15.0, 50, &h(&[30.0, 15.0])), "buy");
    assert_eq!(advice(28.0, 0, &h(&[25.0, 28.0])), "wait");
    assert_eq!(advice(0.0, 100, &[]), "buy");
    assert_eq!(advice(20.0, 30, &[(crate::sys::now(), 20.0, String::new())]), "none", "allein mit sich selbst verglichen");
}
