use crate::{
    http::{enc, json, J},
    model::{cut, norm},
    platforms::Ctx,
    store::{cached, cached_for, https},
};
use anyhow::Result;
use serde_json::{json, Value};

fn market(ctx: &Ctx) -> String {
    ctx.xbox_lang().to_lowercase()
}
fn suggest(ctx: &Ctx, q: &str, count: u32) -> Result<Vec<(String, String, String)>> {
    let v = json(ctx.http.get(&format!(
        "https://www.microsoft.com/msstoreapiprod/api/autosuggest?market={}&clientId=7F27B536-CF6B-4C65-8638-A0F8CBDFCA65&sources=DCatAll-Products&filter=%2BClientType%3AStoreWeb&counts={count}&query={}",
        market(ctx), enc(q)
    )))?;
    let meta = |s: &Value, n: &str| s.arr("/Metas").iter().find(|m| m.s("/Key") == n).map(|m| m.s("/Value")).unwrap_or_default();
    Ok(v.arr("/ResultSets")
        .iter()
        .flat_map(|r| r.arr("/Suggests"))
        .filter(|s| meta(s, "ProductType") == "Games")
        .map(|s| (s.s("/Title"), meta(s, "BigCatalogId"), s.s("/ImageUrl")))
        .filter(|x| !x.1.is_empty())
        .collect())
}
fn products(ctx: &Ctx, ids: &[&str]) -> Result<Value> {
    json(ctx.http.get(&format!(
        "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={}&languages={}&fieldsTemplate=Details",
        ids.iter().map(|i| enc(i)).collect::<Vec<_>>().join(","),
        ctx.region().0,
        market(ctx)
    )))
}
pub fn detail(ctx: &Ctx, hit: &Value) -> Option<Value> {
    let title = hit.s("/title");
    let k = norm(&title);
    let v = cached(ctx, &format!("msdetail_{}_{k}", market(ctx)), 3 * 86400, || {
        let id = match hit.s("/ms") {
            i if i.is_empty() => suggest(ctx, &title, 10)?.into_iter().find(|s| norm(&s.0) == k).map(|s| s.1),
            i => Some(i),
        };
        let Some(id) = id else { return Ok(Value::Null) };
        let v = products(ctx, &[&id])?;
        let (p, l) = (v.at("/Products/0"), v.at("/Products/0/LocalizedProperties/0"));
        let text = l.s("/ProductDescription");
        if text.is_empty() {
            return Ok(Value::Null);
        }
        let img = |kinds: &[&str]| -> Vec<String> {
            let of = |k: &str| l.arr("/Images").iter().filter(|i| i.s("/ImagePurpose") == k).map(|i| i.s("/Uri")).filter(|u| !u.is_empty()).collect::<Vec<_>>();
            kinds
                .iter()
                .map(|k| of(k))
                .find(|l| !l.is_empty())
                .unwrap_or_default()
                .into_iter()
                .map(|u| if u.starts_with("//") { format!("https:{u}") } else { https(u) })
                .collect()
        };
        let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let has = |n: &str| p.arr("/Properties/Attributes").iter().any(|a| a.s("/Name").contains(n));
        let features: Vec<&str> = [
            ("SinglePlayer", ctx.pick("Single-player", "Einzelspieler")),
            ("OnlineMultiPlayer", ctx.pick("Online multiplayer", "Online-Mehrspieler")),
            ("LocalMultiPlayer", ctx.pick("Local multiplayer", "Lokaler Mehrspieler")),
            ("OnlineCoop", ctx.pick("Online co-op", "Online-Koop")),
            ("LocalCoop", ctx.pick("Local co-op", "Lokaler Koop")),
            ("Achievements", ctx.pick("Achievements", "Erfolge")),
            ("CloudSaves", ctx.pick("Cloud saves", "Speichern in der Cloud")),
        ]
        .into_iter()
        .filter(|f| has(f.0))
        .map(|f| f.1)
        .collect();
        let hw = |k: &str| {
            let r = p
                .arr("/DisplaySkuAvailabilities")
                .iter()
                .map(|s| s.at("/Sku/Properties/HardwareProperties"))
                .find(|h| !h.s(&format!("/{k}Processor")).is_empty())?;
            let row =
                |n: &str, f: &str| Some(r.s(&format!("/{k}{f}"))).filter(|v| !v.is_empty()).map(|v| format!("<li><strong>{n}:</strong> {}</li>", safe(&v)));
            Some(format!(
                "<ul>{}</ul>",
                [row(ctx.pick("Processor", "Prozessor"), "Processor"), row(ctx.pick("Graphics", "Grafikkarte"), "Graphics")]
                    .into_iter()
                    .flatten()
                    .collect::<String>()
            ))
        };
        let one = |k: &str| Some(l.s(k)).filter(|s| !s.is_empty()).map(|s| [s]);
        Ok(json!({
            "title": l["ProductTitle"], "source": "Microsoft Store", "image": img(&["SuperHeroArt", "TitledHeroArt", "Poster"]).first(), "background": img(&["SuperHeroArt", "TitledHeroArt"]).first(),
            "short": l["ShortDescription"], "html": safe(&text).replace("\r\n", "\n").split("\n\n").filter(|b| !b.trim().is_empty()).map(|b| format!("<p>{}</p>", b.trim().replace('\n', "<br>"))).collect::<String>(),
            "shots": img(&["Screenshot"]).iter().map(|u| json!({"thumb": format!("{u}?w=480"), "full": u})).collect::<Vec<_>>(), "videos": [],
            "genres": p.at("/Properties/Categories").as_array().cloned().unwrap_or_default(), "features": features, "developers": one("/DeveloperName"), "publishers": one("/PublisherName"),
            "release": p.s("/MarketProperties/0/OriginalReleaseDate").get(..10), "req_min": hw("Minimum"), "req_rec": hw("Recommended")
        }))
    });
    v.ok().filter(Value::is_object)
}
pub fn id(ctx: &Ctx, title: &str) -> Result<Option<String>> {
    let k = norm(title);
    Ok(suggest(ctx, title, 10)?.into_iter().find(|s| norm(&s.0) == k).map(|s| s.1))
}
pub fn price(ctx: &Ctx, title: &str) -> Result<Option<Value>> {
    let (k, Some(cur)) = (norm(title), ctx.cash("xbox")) else { return Ok(None) };
    let v = cached_for(ctx, &format!("msprice_{}_{cur}_{k}", market(ctx)), 3 * 3600, 86400, || {
        let Some((_, id, _)) = suggest(ctx, title, 10)?.into_iter().find(|s| norm(&s.0) == k) else { return Ok(Value::Null) };
        Ok(json!(offer(products(ctx, &[&id])?.at("/Products/0"), cur, ctx.xbox_web(), &id)))
    })?;
    Ok(Some(v).filter(Value::is_object))
}

fn offer(p: &Value, cur: &str, market: &str, id: &str) -> Option<Value> {
    for s in p.arr("/DisplaySkuAvailabilities").iter().filter(|s| s.at("/Sku/Properties/IsTrial") != true) {
        for a in s.arr("/Availabilities") {
            let act = |n: &str| a.arr("/Actions").iter().any(|x| x == n);
            let pr = a.at("/OrderManagementData/Price");
            let pc = a.arr("/Conditions/ClientConditions/AllowedPlatforms").iter().any(|x| x.s("/PlatformName") == "Windows.Desktop");
            if !(act("Purchase") && act("Browse") && pc && pr["CurrencyCode"] == cur) {
                continue;
            }
            let (Some(now), Some(reg)) = (pr["ListPrice"].as_f64(), pr["MSRP"].as_f64()) else { continue };
            return Some(json!({
                "shop": "Microsoft Store", "price": now, "regular": reg, "cut": cut(now, reg), "currency": cur,
                "url": format!("https://www.xbox.com/{market}/games/store/x/{}", id.to_lowercase()), "drm": ["Microsoft Store"]
            }));
        }
    }
    None
}
pub fn search(ctx: &Ctx, q: &str) -> Result<Vec<Value>> {
    let l = suggest(ctx, q, 20)?;
    if l.is_empty() {
        return Ok(vec![]);
    }
    let p = products(ctx, &l.iter().map(|x| x.1.as_str()).collect::<Vec<_>>())?;
    let (cur, market) = (ctx.cash("xbox").unwrap_or("USD"), ctx.xbox_web());
    Ok(l.iter()
        .enumerate()
        .filter_map(|(n, (t, id, img))| {
            let d = p
                .arr("/Products")
                .iter()
                .find(|d| d.s("/ProductId").eq_ignore_ascii_case(id))
                .or_else(|| p.arr("/Products").get(n).filter(|d| d["ProductId"].is_null()))?;
            let mut o = offer(d, cur, market, id)?;
            o["title"] = json!(t);
            if !img.is_empty() {
                o["image"] = json!(if img.starts_with("//") { format!("https:{img}") } else { https(img.clone()) })
            }
            Some(o)
        })
        .collect())
}
