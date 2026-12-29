use super::*;

pub(crate) fn xbox_get(ctx: &Ctx, fl: &[(&str, Vec<&str>)], skip: u64) -> Result<Value> {
    let b64 = |v: Value| base64::engine::general_purpose::STANDARD.encode(v.to_string());
    let fl: serde_json::Map<String, Value> =
        fl.iter().map(|(k, c)| (k.to_string(), json!({"id": k, "choices": c.iter().map(|c| json!({"id": c})).collect::<Vec<_>>()}))).collect();
    let mut b = json!({"Filters": b64(json!(fl)), "ReturnFilters": false, "ChannelKeyToBeUsedInResponse": "X", "ChannelId": ""});
    if skip > 0 {
        b["EncodedCT"] = json!(b64(json!({"HasMore": true, "SkipCount": skip, "TotalCount": 9999, "PreviousPageProductIds": []})))
    }
    json(
        ctx.http
            .post(&format!("https://emerald.xboxservices.com/xboxcomfd/browse?locale={}", ctx.xbox_lang()))
            .header("x-ms-api-version", "1.1")
            .header("ms-cv", "AAAAAAAAAAAAAAAA.1")
            .json(&b),
    )
}
pub(crate) fn xbox_item(ctx: &Ctx, p: &Value) -> Value {
    let pr = p.arr("/specificPrices/purchaseable").iter().find(|x| ["Purchase", "Browse"].iter().all(|n| x.arr("/availabilityActions").iter().any(|a| a == n)));
    let img = |k: &str, w: u32| Some(p.s(&format!("/images/{k}/url"))).filter(|u| !u.is_empty()).map(|u| format!("{}?w={w}&q=80", store::https(u)));
    json!({"title": p["title"], "image": img("superHeroArt", 640).or_else(|| img("boxArt", 480)), "cover": img("poster", 400), "price": pr.map(|x| x["listPrice"].clone()), "regular": pr.map(|x| x["msrp"].clone()), "cut": pr.and_then(|x| x["discountPercentage"].as_f64()).map(|c| c.round() as i64).unwrap_or(0),
    "currency": pr.map(|x| x["currency"].clone()), "shop": "Microsoft Store", "date": platforms::iso(&p.s("/releaseDate")), "short": p.s("/shortDescription").chars().take(400).collect::<String>(), "tn": p.arr("/categories").iter().map(|c| json!([c, c])).collect::<Vec<_>>(), "url": format!(
        "https://www.xbox.com/{}/games/store/x/{}", ctx.xbox_web(), p.s("/productId").to_lowercase()
    )})
}
pub(super) fn xbox(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    if !f.q.is_empty() {
        let mut l = crate::microsoft::search(ctx, &f.q)?;
        l.retain(|i| f.fits(i));
        order(&mut l, &f.sort);
        return Ok(Page { total: Some(l.len() as u64), items: l, next: None });
    }
    let mut fl: Vec<(&str, Vec<&str>)> = vec![
        ("PlayWith", vec!["PC"]),
        (
            "orderby",
            vec![match f.sort.as_str() {
                "new" => "ReleaseDate desc",
                "price" => "Price asc",
                "cut" => "DiscountPercentage desc",
                _ => "MostPopular desc",
            }],
        ),
    ];
    if let Some(g) = f.genre {
        fl.push(("Genre", vec![g.3]))
    }
    match f.mode.as_str() {
        "single" => fl.push(("Multiplayer", vec!["SinglePlayer"])),
        "coop" => fl.push(("Multiplayer", vec!["CoopSupportOnline", "CoopSupportLocal"])),
        "multi" => fl.push(("Multiplayer", vec!["OnlineMultiplayerWithGold", "LocalMultiplayer", "CrossPlatformMultiplayer"])),
        _ => {}
    }
    if f.free {
        fl.push(("Price", vec!["0"]))
    } else if f.sale {
        fl.push(("Price", vec!["OnSale"]))
    } else if (f.max.is_some() || f.sort == "price") && ["EUR", "USD", "GBP"].contains(&ctx.cash("xbox").unwrap_or("")) {
        let m = f.max.unwrap_or(1e9);
        fl.push((
            "Price",
            [("0.01To5", 0.0), ("5To10", 5.0), ("10To20", 10.0), ("20To40", 20.0), ("40To70", 40.0), ("70To", 70.0)]
                .iter()
                .filter(|x| x.1 < m)
                .map(|x| x.0)
                .collect(),
        ))
    }
    let (mut out, mut at, mut total, now) = (vec![], from, 0, sys::now());
    for _ in 0..8 {
        let v = xbox_get(ctx, &fl, at)?;
        let l = v.arr("/productSummaries");
        total = v.at("/channels/X/totalItems").as_u64().unwrap_or(0);
        at += 25;
        out.extend(
            l.iter()
                .map(|p| xbox_item(ctx, p))
                .filter(|i| i["price"].is_number() && (f.sort != "new" || i["date"].as_i64().is_some_and(|d| d <= now)) && f.fits(i)),
        );
        if out.len() >= 24 || at >= total || l.is_empty() {
            break;
        }
    }
    Ok(Page { items: out, next: (at < total).then_some(at), total: (f.max.is_none() && f.cut == 0).then_some(total) })
}

const NCOM: &str = "https://u3b6gr4ua3-dsn.algolia.net/1/indexes";
const NCOM_KEY: &str = "a29c6927638bfd8cee23993e51e721c9";

fn nin_get(ctx: &Ctx, q: &str, fq: &str, sort: &str, rows: u64, start: u64) -> Result<Value> {
    json(ctx.http.get(&format!(
        "https://searching.nintendo-europe.com/{}/select?wt=json&q={}&fq={}&rows={rows}&start={start}{}",
        ctx.nin_lang(),
        enc(q),
        enc(fq),
        if sort.is_empty() { String::new() } else { format!("&sort={}", enc(sort)) }
    )))
}
fn ncom(ctx: &Ctx, locale: &str, sort: &str, body: Value) -> Result<Value> {
    let index = format!("store_game_{}{sort}", locale.to_lowercase().replace('-', "_"));
    json(ctx.http.post(&format!("{NCOM}/{index}/query")).header("X-Algolia-Application-Id", "U3B6GR4UA3").header("X-Algolia-API-Key", NCOM_KEY).json(&body))
}
fn njp(ctx: &Ctx, more: &str, limit: u64, page: u64) -> Result<Value> {
    json(ctx.http.get(&format!("https://search.nintendo.jp/nintendo_soft/search.json?opt_sshow=1&opt_sctg=dl_soft&limit={limit}&page={page}{more}")))
}
fn from_ncom(h: &Value) -> Option<Value> {
    if h["isOnlyDlc"] == true || h.arr("/topLevelFilters").iter().any(|f| ["DLC", "Upgrade pack"].iter().any(|x| f == x)) || h["dlcType"].is_string() {
        return None;
    }
    let (now, reg) = (h.at("/price/finalPrice").as_f64(), h.at("/price/regPrice").as_f64());
    let img = h.s("/productImage");
    Some(json!({
        "title": h["title"], "nsuid_txt": [h["nsuid"]], "image_url": format!("https://assets.nintendo.com/image/upload/q_auto/f_auto/w_640/{img}"),
        "price_regular_f": reg, "price_discounted_f": now, "price_sorting_f": now, "price_has_discount_b": now < reg,
        "price_discount_percentage_f": now.zip(reg).map(|(a, b)| cut(a, b)), "date_from": h["releaseDate"], "excerpt": h["description"],
        "pretty_game_categories_txt": h["gameGenreLabels"], "url": format!("https://www.nintendo.com{}", h.s("/url")),
        "pretty_date_s": if h.s("/releaseDate").contains("-12-31") { "" } else { "1.1.1" }, "developer": h["softwareDeveloper"], "publisher": h["softwarePublisher"], "currency": h.at("/eshopDetails/currency")
    }))
}
fn from_njp(i: &Value) -> Value {
    let n = |k: &str| i[k].as_f64().or_else(|| i.s(&format!("/{k}")).parse().ok());
    let day = i.s("/sdate").split('.').map(|p| format!("{p:0>2}")).collect::<Vec<_>>().join("-");
    json!({
        "title": i["title"], "nsuid_txt": [i["nsuid"]], "image_url": format!("https://img-eshop.cdn.nintendo.net/i/{}.jpg", i.s("/iurl")),
        "price_regular_f": n("price"), "price_discounted_f": n("current_price"), "price_sorting_f": n("current_price"),
        "price_has_discount_b": n("current_price") < n("price"), "price_discount_percentage_f": i.at("/drate/0"),
        "date_from": if day.len() == 10 { json!(format!("{day}T00:00:00Z")) } else { Value::Null }, "excerpt": i["text"],
        "pretty_game_categories_txt": i["genre"], "url": format!("https://store-jp.nintendo.com/item/software/D{}", i.s("/nsuid")), "publisher": i["maker"], "currency": "JPY", "pretty_date_s": if day.len() == 10 { "1.1.1" } else { "" }
    })
}
fn here(ctx: &Ctx, mut l: Vec<Value>) -> Vec<Value> {
    let cur = ctx.cash("nintendo");
    for d in l.iter_mut().filter(|d| d["currency"].is_null()) {
        d["currency"] = json!(cur);
        if cur.is_none() {
            for k in ["price_regular_f", "price_discounted_f", "price_sorting_f"] {
                d[k] = Value::Null
            }
        }
    }
    l
}
fn docs(v: &Value) -> Vec<Value> {
    v.arr("/response/docs").to_vec()
}
pub(crate) fn nin_find(ctx: &Ctx, title: &str) -> Result<Vec<Value>> {
    let q = title.replace(|c: char| !c.is_alphanumeric(), " ");
    let l = match (ctx.america(), ctx.cash("nintendo")) {
        (Some(lo), _) => ncom(ctx, lo, "", json!({"query": q, "hitsPerPage": 20}))?.arr("/hits").iter().filter_map(from_ncom).collect(),
        (_, Some("JPY")) => njp(ctx, &format!("&sort=score&q={}", enc(&q)), 20, 1)?.arr("/result/items").iter().map(from_njp).collect(),
        _ => docs(&nin_get(ctx, &q, "type:GAME AND playable_on_txt:(HAC OR BEE)", "", 20, 0)?),
    };
    Ok(here(ctx, l))
}
pub(crate) fn nin_ids(ctx: &Ctx, ids: &[&str]) -> Result<Vec<Value>> {
    let l = match ctx.america() {
        Some(lo) => {
            let l: Vec<String> = ids.iter().filter_map(|i| Some(format!("objectID:71{}", i.get(i.len().checked_sub(8)?..)?))).collect();
            ncom(ctx, lo, "", json!({"query": "", "hitsPerPage": 100, "filters": l.join(" OR ")}))?.arr("/hits").iter().filter_map(from_ncom).collect()
        }
        _ => docs(&nin_get(ctx, "*", &format!("nsuid_txt:({})", ids.join(" OR ")), "", 100, 0)?),
    };
    Ok(here(ctx, l))
}
pub(crate) fn nin_soon(ctx: &Ctx) -> Result<Vec<Value>> {
    let now = sys::now();
    let l = match (ctx.america(), ctx.cash("nintendo")) {
        (Some(lo), _) => {
            let mut o = vec![];
            for p in 0..4 {
                let v = ncom(ctx, lo, "_release_des", json!({"query": "", "hitsPerPage": 100, "page": p}))?;
                let l = v.arr("/hits");
                o.extend(l.iter().filter_map(from_ncom).filter(|d| platforms::iso(&d.s("/date_from")).is_some_and(|t| t > now)));
                if l.last().is_none_or(|h| platforms::iso(&h.s("/releaseDate")).is_none_or(|t| t < now)) {
                    break;
                }
            }
            o
        }
        (_, Some("JPY")) => {
            njp(ctx, "&opt_ssitu[]=unreleased&opt_ssitu[]=preorder&sort=sodate%20asc", 300, 1)?.arr("/result/items").iter().map(from_njp).collect()
        }
        _ => docs(&nin_get(ctx, "*", "type:GAME AND playable_on_txt:(HAC OR BEE) AND date_from:[NOW TO *]", "date_from asc", 300, 0)?),
    };
    Ok(here(ctx, l))
}
pub(crate) fn nin_item(d: &Value) -> Value {
    let img = ["image_url_h16x9_s", "image_url_h2x1_s", "image_url_sq_s", "image_url"].iter().map(|k| d.s(&format!("/{k}"))).find(|s| s.starts_with("http"));
    let ok = |k: &str| d[k].as_f64().filter(|p| *p >= 0.0 && *p < 9e6);
    let reg = ok("price_regular_f").filter(|p| *p > 0.0);
    let now =
        if d["price_has_discount_b"] == true { ok("price_discounted_f").filter(|p| *p > 0.0).or(ok("price_sorting_f")) } else { reg.or(ok("price_sorting_f")) };
    let now = now.filter(|p| *p < 90000.0 || !["EUR", "GBP"].iter().any(|c| d["currency"] == *c));
    let cut = d["price_discount_percentage_f"].as_f64().filter(|_| d["price_has_discount_b"] == true).unwrap_or(0.0).round() as i64;
    let url = d.s("/url");
    json!({
        "title": d["title"], "image": img.map(store::https), "price": now, "regular": reg.or(now), "cut": cut, "currency": d["currency"], "shop": "Nintendo eShop",
        "date": platforms::iso(&d.s("/date_from")), "short": d["excerpt"],
        "tn": d.arr("/pretty_game_categories_txt").iter().map(|c| json!([c, c])).collect::<Vec<_>>(),
        "url": if url.starts_with("https://") { url } else { format!("https://www.nintendo.com{url}") }
    })
}
pub fn nintendo_detail(ctx: &Ctx, title: &str) -> Option<Value> {
    let k = norm(title);
    let v = store::cached(ctx, &format!("nin_d_{}_{}_{k}", ctx.region().0, ctx.nin_lang()), 3 * 86400, || {
        let l = nin_find(ctx, title)?;
        let Some(d) = l.iter().find(|d| norm(&d.s("/title")) == k) else { return Ok(Value::Null) };
        let (i, one) = (nin_item(d), |k: &str| Some(d.s(k)).filter(|s| !s.is_empty()).map(|s| [s]));
        Ok(json!({
            "title": d["title"], "source": "Nintendo", "image": i["image"], "background": i["image"], "short": Some(d.s("/product_catalog_description_s")).filter(|s| !s.is_empty()).unwrap_or(d.s("/excerpt")),
            "html": "", "shots": [], "videos": [], "genres": d.arr("/pretty_game_categories_txt"), "features": [], "developers": one("/developer"), "publishers": one("/publisher"),
            "release": d.s("/date_from").get(..10), "languages": d.s("/language_availability/0")
        }))
    });
    v.ok().filter(Value::is_object)
}
fn nin_abroad(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let (jp, now) = (ctx.cash("nintendo") == Some("JPY"), sys::now());
    let step = f.sort.as_str();
    let (mut out, mut at, mut total) = (vec![], from, 0);
    for _ in 0..6 {
        let (l, size): (Vec<Value>, u64) = if jp {
            let mut q = String::from("&opt_osale=1");
            q += match step {
                "new" => "&sort=sodate%20desc",
                "price" => "&sort=current_price%20asc",
                "cut" => "&sort=drate%20desc",
                _ => "&sort=score",
            };
            if f.sale {
                q += "&opt_sale_flg=1"
            }
            if let Some(g) = f.genre {
                q += &format!("&opt_genre={}", enc(njp_genre(g.0).unwrap_or("")))
            }
            if !f.q.is_empty() {
                q += &format!("&q={}", enc(&f.q))
            }
            let v = njp(ctx, &q, 48, at + 1)?;
            total = v.at("/result/total").as_u64().unwrap_or(0);
            (v.arr("/result/items").iter().map(from_njp).collect(), 48)
        } else {
            let mut must = vec![];
            if f.free {
                must.push("price.finalPrice=0".to_string())
            } else if let Some(m) = f.max {
                must.push(format!("price.finalPrice<={m}"))
            }
            if f.sale || step == "price" {
                must.push("price.finalPrice>0".into())
            }
            if f.sale {
                must.push(format!("price.percentOff>={}", f.cut.max(1)))
            }
            if let Some(g) = f.genre {
                must.push(format!("gameGenres.code:{}", ncom_genre(g.0).unwrap_or("NONE")))
            }
            let sort = match step {
                "new" => "_release_des",
                "price" => "_price_asc",
                _ => "",
            };
            let v = ncom(ctx, ctx.america().unwrap_or("en-US"), sort, json!({"query": f.q, "hitsPerPage": 48, "page": at, "filters": must.join(" AND ")}))?;
            total = v["nbHits"].as_u64().unwrap_or(0);
            (v.arr("/hits").iter().filter_map(from_ncom).collect(), 48)
        };
        at += 1;
        out.extend(here(ctx, l).iter().map(nin_item).filter(|i| i["price"].is_number() && i["date"].as_i64().is_none_or(|d| d <= now) && f.fits(i)));
        if out.len() >= 24 || at * size >= total {
            break;
        }
    }
    if step == "cut" {
        order(&mut out, step)
    }
    Ok(Page { items: out, next: (at * 48 < total && at < 20).then_some(at), total: None })
}
fn ncom_genre(g: &str) -> Option<&'static str> {
    Some(match g {
        "action" => "ACTION",
        "adventure" => "ADVENTURE",
        "rpg" => "ROLE_PLAYING",
        "strategy" => "STRATEGY",
        "simulation" => "SIMULATION",
        "shooter" => "SHOOTING",
        "puzzle" => "PUZZLE",
        "racing" => "RACING",
        "sports" => "SPORTS",
        "fighting" => "FIGHTING",
        "cards" => "TABLETOP",
        _ => return None,
    })
}
fn njp_genre(g: &str) -> Option<&'static str> {
    Some(match g {
        "action" => "アクション",
        "adventure" => "アドベンチャー",
        "rpg" => "ロールプレイング",
        "strategy" => "ストラテジー",
        "simulation" => "シミュレーション",
        "shooter" => "シューティング",
        "puzzle" => "パズル",
        "racing" => "レース",
        "sports" => "スポーツ",
        "fighting" => "格闘",
        "cards" => "テーブル",
        _ => return None,
    })
}
pub(super) fn nin_genre(ctx: &Ctx, g: &str) -> bool {
    if ctx.america().is_some() {
        ncom_genre(g).is_some()
    } else {
        njp_genre(g).is_some()
    }
}
pub(super) fn nintendo(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    if !["EUR", "GBP"].contains(&ctx.cash("nintendo").unwrap_or("")) {
        return nin_abroad(ctx, f, from);
    }
    let mut fq = "type:GAME AND playable_on_txt:(HAC OR BEE) AND digital_version_b:true AND date_from:[* TO NOW] AND price_sorting_f:".to_string();
    fq +=
        &if f.free { "[0 TO 0]".to_string() } else { format!("[{} TO {}]", if f.sort == "price" || f.sale { "0.01" } else { "0" }, f.max.unwrap_or(90000.0)) };
    if f.demo {
        fq += " AND demo_availability:true"
    }
    if f.sale {
        fq += " AND price_has_discount_b:true"
    }
    if f.cut > 0 {
        fq += &format!(" AND price_discount_percentage_f:[{} TO 100]", f.cut)
    }
    if let Some(g) = f.genre {
        fq += &format!(" AND game_categories_txt:{}", g.4)
    }
    match f.mode.as_str() {
        "single" => fq += " AND players_from_system_i:1",
        "multi" => fq += " AND players_to:[2 TO *]",
        _ => {}
    }
    let q = if f.q.is_empty() { "*".to_string() } else { f.q.replace(|c: char| !c.is_alphanumeric(), " ") };
    let v = nin_get(
        ctx,
        &q,
        &fq,
        match f.sort.as_str() {
            "new" => "date_from desc",
            "price" => "price_sorting_f asc",
            "cut" => "price_discount_percentage_f desc",
            _ if !f.q.is_empty() => "",
            _ => "popularity asc",
        },
        48,
        from,
    )?;
    let total = v.at("/response/numFound").as_u64().unwrap_or(0);
    Ok(Page {
        items: v
            .arr("/response/docs")
            .iter()
            .map(|d| {
                let mut i = nin_item(d);
                i["currency"] = json!(ctx.cash("nintendo"));
                if f.demo {
                    (i["demo"], i["demo_url"]) = (json!(true), i["url"].clone())
                }
                i
            })
            .filter(|i| i["price"].is_number() && f.fits(i))
            .collect(),
        next: (from + 48 < total).then_some(from + 48),
        total: Some(total),
    })
}

pub(crate) fn ps_get(ctx: &Ctx, sort: &str, asc: bool, fl: &[String], size: u64, off: u64) -> Result<(Vec<Value>, u64)> {
    let lo = ctx.sony();
    let v = json!({
        "id": "3f772501-f6f8-49b7-abac-874a88ca4897", "pageArgs": {"size": size, "offset": off}, "sortBy": {"name": sort, "isAscending": asc}, "filterBy": fl,
        "facetOptions": []
    });
    let e = json!({"persistedQuery": {"version": 1, "sha256Hash": "9845afc0dbaab4965f6563fffc703f588c8e76792000e8610843b8d3ee9c4c09"}});
    let r = json(
        ctx.http
            .get("https://web.np.playstation.com/api/graphql/v1/op")
            .query(&[("operationName", "categoryGridRetrieve".to_string()), ("variables", v.to_string()), ("extensions", e.to_string())])
            .header("x-psn-store-locale-override", lo)
            .header("apollo-require-preflight", "true")
            .header("content-type", "application/json"),
    )?;
    let g = r.at("/data/categoryGridRetrieve");
    if g["products"].is_null() {
        bail!("Der PlayStation Store antwortet nicht wie erwartet")
    }
    Ok((
        g.arr("/products")
            .iter()
            .filter_map(|p| {
                let img = ["SIXTEEN_BY_NINE_BANNER", "GAMEHUB_COVER_ART", "MASTER"]
                    .iter()
                    .find_map(|r| p.arr("/media").iter().find(|m| m["role"] == *r && m["type"] == "IMAGE").map(|m| m.s("/url")))
                    .map(|u| format!("{}?w=640&thumb=false", store::https(u)));
                let (now, reg) = (crate::world::number(&p.s("/price/discountedPrice"))?, crate::world::number(&p.s("/price/basePrice"))?);
                Some(json!({
                    "title": p["name"], "image": img, "price": now, "regular": reg, "cut": cut(now, reg), "currency": ctx.cash("playstation"), "shop": "PlayStation Store",
                    "url": format!("https://store.playstation.com/{}/product/{}", lo.to_lowercase(), p.s("/id"))
                }))
            })
            .collect(),
        g.at("/pageInfo/totalCount").as_u64().unwrap_or(0),
    ))
}
pub(super) fn playstation(ctx: &Ctx, f: &F, from: u64) -> Result<Page> {
    let mut fl: Vec<String> = ["FULL_GAME", "GAME_BUNDLE", "PREMIUM_EDITION"].iter().map(|k| format!("storeDisplayClassification:{k}")).collect();
    if let Some(g) = f.genre {
        fl.push(format!("productGenres:{}", g.5))
    }
    if matches!(f.sort.as_str(), "price" | "cut") {
        let mut all = vec![];
        for n in 0..4 {
            let (l, t) = ps_get(ctx, "sales30", false, &fl, 100, n * 100)?;
            all.extend(l.into_iter().filter(|i| f.fits(i)));
            if (n + 1) * 100 >= t {
                break;
            }
        }
        order(&mut all, &f.sort);
        let n = all.len() as u64;
        return Ok(Page { items: all.into_iter().skip(from as usize).take(48).collect(), next: (from + 48 < n).then_some(from + 48), total: None });
    }
    let (mut out, mut at, mut total) = (vec![], from, 0);
    for _ in 0..4 {
        let (l, t) = ps_get(ctx, if f.sort == "new" { "productReleaseDate" } else { "sales30" }, false, &fl, 48, at)?;
        total = t;
        at += 48;
        out.extend(l.into_iter().filter(|i| f.fits(i)));
        if out.len() >= 24 || at >= t {
            break;
        }
    }
    Ok(Page { items: out, next: (at < total).then_some(at), total: (f.max.is_none() && f.cut == 0).then_some(total) })
}
