use crate::{
    http::{json, J},
    model::{cut, norm},
    platforms::Ctx,
    store,
};
use anyhow::{bail, Result};
use serde_json::{json, Value};

const CMS: &str = "https://store-content.ak.epicgames.com/api";
const DETAIL: &str = "query detail($s:String!,$l:String!){Product{sandbox(sandboxId:$s){configuration(locale:$l){... on StoreConfiguration{configs{developerDisplayName publisherDisplayName productDisplayName shortDescription supportedAudio supportedText tags(locale:$l){name groupName} technicalRequirements{windows{minimum recommended title}}}} ... on HomeConfiguration{configs{longDescription keyImages{... on KeyImage{type url} ... on Video{type url}}}}}}} Catalog{catalogNs(namespace:$s){mappings(pageType:\"productHome\"){pageSlug mappings{offerId}}}} RatingsPolls{getProductResult(sandboxId:$s,locale:$l){averageRating}}}";
const OFFER: &str = "query offer($n:String!,$i:String!,$l:String){Catalog{catalogOffer(namespace:$n,id:$i,locale:$l){title description longDescription developerDisplayName publisherDisplayName releaseDate pcReleaseDate effectiveDate keyImages{type url}}}}";
const HOME: &str = "https://store.epicgames.com/robots.txt";
const QUERY: &str = "query searchStoreQuery($country:String!,$locale:String,$keywords:String,$tag:String,$onSale:Boolean,$freeGame:Boolean,$priceRange:String,$releaseDate:String,$sortBy:String,$sortDir:String,$start:Int,$count:Int){Catalog{searchStore(allowCountries:$country,category:\"games/edition/base\",country:$country,locale:$locale,keywords:$keywords,tag:$tag,onSale:$onSale,freeGame:$freeGame,priceRange:$priceRange,releaseDate:$releaseDate,sortBy:$sortBy,sortDir:$sortDir,start:$start,count:$count){elements{id namespace title description effectiveDate productSlug urlSlug keyImages{type url} tags{id} catalogNs{mappings(pageType:\"productHome\"){pageSlug}} offerMappings{pageSlug} price(country:$country){totalPrice{discountPrice originalPrice currencyCode currencyInfo{decimals}}}} paging{total}}}}";
pub const STEP: u64 = 40;
const TAGS: [(&str, u64); 24] = [
    ("action", 1216),
    ("adventure", 1117),
    ("rpg", 1367),
    ("strategy", 1115),
    ("simulation", 1393),
    ("shooter", 1210),
    ("puzzle", 1298),
    ("platformer", 1151),
    ("racing", 1212),
    ("sports", 1283),
    ("fighting", 1344),
    ("cards", 1181),
    ("horror", 1218),
    ("fantasy", 1287),
    ("survival", 1080),
    ("openworld", 1307),
    ("roguelike", 1083),
    ("building", 1146),
    ("cozy", 1296),
    ("story", 1395),
    ("single", 1370),
    ("coop", 1264),
    ("multi", 1203),
    ("multi", 29088),
];

fn slugs(ctx: &Ctx) -> Vec<(String, String)> {
    let v = store::cached(ctx, "epic_map", 86400, || json(ctx.http.get(&format!("{CMS}/content/productmapping")))).unwrap_or_default();
    v.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, s)| s.as_str())
        .map(|s| s.trim_end_matches("/home"))
        .filter(|s| plain(s))
        .map(|s| (norm(&s.replace('-', " ")), s.to_string()))
        .collect()
}
fn plain(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}
fn slug(ctx: &Ctx, hit: &Value) -> Option<String> {
    let k = norm(&hit.s("/title"));
    let all = slugs(ctx);
    let given = hit.s("/epic");
    all.iter().find(|s| s.1 == given).or_else(|| all.iter().find(|s| s.0 == k)).map(|s| s.1.clone())
}

fn product(ctx: &Ctx, slug: &str) -> Result<Value> {
    let lo = ctx.epic_lang();
    store::cached(ctx, &format!("epic_p_{slug}_{lo}"), 3 * 86400, || {
        let v = json(ctx.http.get(&format!("{CMS}/{lo}/content/products/{slug}")))?;
        let page = v.arr("/pages").iter().find(|p| p.s("/type") == "productHome").or(v.arr("/pages").first()).cloned().unwrap_or_default();
        let d = &page["data"];
        let name = match v.s("/productName") {
            n if n.is_empty() => slug
                .split('-')
                .map(|w| {
                    if w.chars().all(|c| "ivx".contains(c)) {
                        w.to_uppercase()
                    } else {
                        let mut c = w.chars();
                        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
            n => n,
        };
        let some = |l: &[&str]| l.iter().map(|p| d.s(p)).find(|s| s.starts_with("https://"));
        Ok(json!({"title": name, "ns": page.at("/offer/namespace"), "offer": page.at("/offer/id"),
            "image": some(&[
                "/hero/backgroundImageUrl", "/about/image/src", "/hero/portraitBackgroundImageUrl"
            ]), "short": d.at("/about/shortDescription"), "text": d.at("/about/description"),
            "shots": d.arr("/carousel/items").iter().map(|i| i.s("/image/src")).chain(d.arr("/gallery/galleryImages").iter().map(|i| i.s("/src"))).filter(|s| s.starts_with("https://")).collect::<Vec<_>>(),
            "developer": d.at("/about/developerAttribution"), "publisher": d.at("/about/publisherAttribution"), "release": d.at("/meta/releaseDate")}))
    })
}
pub fn tag(name: &str) -> Option<u64> {
    TAGS.iter().find(|t| t.0 == name).map(|t| t.1)
}
fn locale(ctx: &Ctx) -> &'static str {
    ctx.epic_lang()
}
fn link(ctx: &Ctx, slug: &str) -> String {
    format!("https://store.epicgames.com/{}/p/{slug}", locale(ctx))
}

pub fn ask(ctx: &Ctx, wishes: Vec<Value>) -> Result<Vec<(Vec<Value>, u64)>> {
    let cc = ctx.region().0;
    let bodies: Vec<Value> = wishes
        .into_iter()
        .map(|mut v| {
            v["country"] = json!(cc);
            v["locale"] = json!(locale(ctx));
            if v["count"].is_null() {
                v["count"] = json!(STEP)
            }
            json!({"query": QUERY, "variables": v})
        })
        .collect();
    ctx.http
        .page_post(HOME, "/graphql", &bodies)?
        .iter()
        .map(|v| {
            let r = v.at("/data/Catalog/searchStore");
            let Some(l) = r["elements"].as_array() else { bail!("Epic liefert gerade keine Daten. {}", v.s("/errors/0/message")) };
            Ok((l.clone(), r.at("/paging/total").as_u64().unwrap_or(0)))
        })
        .collect()
}

pub fn item(ctx: &Ctx, e: &Value) -> Option<Value> {
    let slug = [e.s("/catalogNs/mappings/0/pageSlug"), e.s("/offerMappings/0/pageSlug"), e.s("/productSlug"), e.s("/urlSlug")]
        .into_iter()
        .map(|s| s.trim_end_matches("/home").to_string())
        .find(|s| plain(s))?;
    let p = e.at("/price/totalPrice");
    let div = 10f64.powi(p.at("/currencyInfo/decimals").as_i64().unwrap_or(2) as i32);
    let (now, reg) = (p["discountPrice"].as_f64()? / div, p["originalPrice"].as_f64()? / div);
    let date = crate::platforms::iso(&e.s("/effectiveDate")).filter(|t| *t < 4_000_000_000);
    let out = date.is_some_and(|t| t <= crate::sys::now());
    let img = |k: &[&str]| k.iter().find_map(|k| e.arr("/keyImages").iter().find(|i| i.s("/type") == *k).map(|i| i.s("/url")));
    let own: Vec<u64> = e.arr("/tags").iter().filter_map(|t| t.s("/id").parse().ok()).collect();
    let names: Vec<&str> = TAGS.iter().filter(|t| own.contains(&t.1)).map(|t| t.0).collect();
    Some(json!({
        "title": e["title"], "epic": slug, "image": img(&["OfferImageWide", "DieselStoreFrontWide", "featuredMedia"]), "short": e["description"],
        "price": Some(now).filter(|_| out || reg > 0.0), "regular": reg, "cut": cut(now, reg), "currency": p["currencyCode"], "shop": "Epic Games Store",
        "url": link(ctx, &slug), "drm": ["Epic"], "date": date, "t": crate::browse::steam_tags(&names), "g": names
    }))
}

fn find(ctx: &Ctx, text: &str) -> Result<Vec<Value>> {
    let (cc, _, lo) = ctx.region();
    let v = store::cached(ctx, &format!("epic_find_{cc}_{lo}_{}", norm(text)), 3 * 3600, || {
        Ok(Value::Array(ask(ctx, vec![json!({"keywords": text, "count": 20})])?.remove(0).0))
    })?;
    Ok(v.as_array().cloned().unwrap_or_default())
}
fn best(ctx: &Ctx, hit: &Value) -> Result<Option<(Value, Value)>> {
    let (k, given) = (norm(&hit.s("/title")), hit.s("/epic"));
    Ok(find(ctx, &hit.s("/title"))?
        .into_iter()
        .filter_map(|e| Some((item(ctx, &e)?, e)))
        .filter(|x| !given.is_empty() && x.0["epic"] == given || norm(&x.0.s("/title")) == k || norm(&x.0.s("/epic").replace('-', " ")) == k)
        .min_by_key(|x| (x.0["epic"] != given, x.0["price"].as_f64().unwrap_or(0.0) <= 0.0, x.0["price"].is_null())))
}

fn only(mut i: Value, keep: &[&str]) -> Value {
    if let Some(o) = i.as_object_mut() {
        o.retain(|k, _| keep.contains(&k.as_str()))
    }
    i
}
pub fn price(ctx: &Ctx, hit: &Value) -> Result<Option<Value>> {
    let k = norm(&hit.s("/title"));
    let gift = store::epic_gifts(ctx, false).map(|g| g.0).unwrap_or_default().into_iter().find(|g| norm(&g.s("/title")) == k);
    let found = best(ctx, hit).map(|b| b.map(|x| x.0).filter(|i| i["price"].is_number()));
    let i = match gift {
        Some(mut g) => {
            if let Some(r) = found.ok().flatten().and_then(|i| i["regular"].as_f64()).filter(|r| *r > 0.0) {
                (g["regular"], g["cut"]) = (json!(r), json!(100))
            }
            Some(g)
        }
        None => found?,
    };
    Ok(i.map(|i| only(i, &["shop", "price", "regular", "cut", "currency", "url", "drm"])))
}

pub fn offer(ctx: &Ctx, hit: &Value) -> Result<Option<Value>> {
    Ok(best(ctx, hit)?.map(|(i, e)| json!({"id": e["id"], "ns": e["namespace"], "url": i["url"]})))
}

pub fn page(ctx: &Ctx, hit: &Value) -> Option<String> {
    Some(hit.s("/epic")).filter(|s| plain(s)).or_else(|| slug(ctx, hit)).map(|s| link(ctx, &s))
}

pub fn search(ctx: &Ctx, q: &str) -> Vec<Value> {
    let l = find(ctx, q).unwrap_or_default();
    l.iter().filter_map(|e| item(ctx, e)).map(|i| only(i, &["title", "epic", "image", "short", "shop", "price", "regular", "cut", "currency"])).collect()
}

pub fn deals(ctx: &Ctx) -> Result<Vec<Value>> {
    let wish = |n: u64| json!({"onSale": true, "sortBy": "releaseDate", "sortDir": "DESC", "start": n * STEP});
    let (mut l, total) = ask(ctx, vec![wish(0)])?.remove(0);
    let rest: Vec<Value> = (1..total.div_ceil(STEP).min(100)).map(wish).collect();
    for part in rest.chunks(12) {
        l.extend(ask(ctx, part.to_vec())?.into_iter().flat_map(|x| x.0))
    }
    Ok(l.iter().filter_map(|e| item(ctx, e)).filter(|i| i["price"].as_f64() > Some(0.0) && i["cut"].as_i64() > Some(0)).collect())
}

pub fn gql(ctx: &Ctx, query: &str, vars: Value) -> Result<Value> {
    Ok(ctx.http.page_post(HOME, "/graphql", &[json!({"query": query, "variables": vars})])?.remove(0)["data"].take())
}

fn html(text: &str) -> String {
    let mut t = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace("\r\n", "\n");
    while let Some(a) = t.find("&lt;!--") {
        let b = t[a..].find("--&gt;").map_or(t.len(), |b| a + b + 6);
        t.replace_range(a..b, "");
    }
    let line = |l: &str| -> String {
        let mut o = String::new();
        let mut c = l.chars().peekable();
        while let Some(x) = c.next() {
            match (x, c.peek()) {
                ('\\', Some(n)) if n.is_ascii_punctuation() => o.extend(c.next()),
                _ => o.push(x),
            }
        }
        o.split("**").enumerate().map(|(n, p)| if n % 2 == 1 { format!("<b>{p}</b>") } else { p.to_string() }).collect()
    };
    let mut out = String::new();
    for block in t.split("\n\n") {
        let l: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("![")).collect();
        let Some(first) = l.first() else { continue };
        let ruled = l.get(1).is_some_and(|u| u.len() > 1 && (u.chars().all(|c| c == '=') || u.chars().all(|c| c == '-')));
        let rest = if first.starts_with('#') || ruled {
            out += &format!("<h3>{}</h3>", line(first.trim_matches(['#', ' '])));
            &l[1 + ruled as usize..]
        } else {
            &l[..]
        };
        let points: Vec<&str> = rest.iter().filter_map(|l| l.strip_prefix("* ").or_else(|| l.strip_prefix("- "))).collect();
        if rest.is_empty() {
        } else if points.len() == rest.len() {
            out += &format!("<ul>{}</ul>", points.iter().map(|p| format!("<li>{}</li>", line(p))).collect::<String>())
        } else {
            out += &format!("<p>{}</p>", rest.iter().map(|l| line(l)).collect::<Vec<_>>().join("<br>"))
        }
    }
    out
}

fn trailers(ctx: &Ctx, images: &[Value]) -> Vec<Value> {
    let l: Vec<(String, String)> = images
        .iter()
        .filter_map(|i| url::Url::parse(&i.s("/url")).ok())
        .filter(|u| u.scheme() == "com.epicgames.video")
        .filter_map(|u| {
            let id = u.host_str()?.to_string();
            let cover = u.query_pairs().find(|q| q.0 == "cover").map(|q| q.1.to_string()).unwrap_or_default();
            plain(&id).then_some((id, cover))
        })
        .take(4)
        .collect();
    if l.is_empty() {
        return vec![];
    }
    let part = |f: &dyn Fn(usize, &str) -> String, ids: &[String]| ids.iter().enumerate().map(|(n, i)| f(n, i)).collect::<Vec<_>>().join(" ");
    let ids: Vec<String> = l.iter().map(|x| x.0.clone()).collect();
    let q = format!(
        "query videos{{Video{{{}}}}}",
        part(&|n, i| format!("v{n}:fetchVideoByLocale(videoId:\"{i}\",locale:\"{}\"){{recipe mediaRefId}}", locale(ctx)), &ids)
    );
    let v = gql(ctx, &q, json!({})).unwrap_or_default();
    let refs: Vec<(usize, String)> = (0..l.len())
        .flat_map(|n| {
            v.arr(&format!("/Video/v{n}"))
                .iter()
                .filter(|r| ["video-hls", "video-webm"].contains(&r.s("/recipe").as_str()))
                .map(move |r| (n, r.s("/mediaRefId")))
        })
        .filter(|r| plain(&r.1))
        .collect();
    if refs.is_empty() {
        return vec![];
    }
    let q = format!(
        "query media{{Media{{{}}}}}",
        part(&|n, i| format!("m{n}:getMediaRef(mediaRefId:\"{i}\"){{outputs{{url key contentType}}}}"), &refs.iter().map(|r| r.1.clone()).collect::<Vec<_>>())
    );
    let m = gql(ctx, &q, json!({})).unwrap_or_default();
    l.iter()
        .enumerate()
        .map(|(n, (_, cover))| {
            let outs: Vec<&Value> = refs.iter().enumerate().filter(|r| r.1 .0 == n).flat_map(|(k, _)| m.arr(&format!("/Media/m{k}/outputs"))).collect();
            let pick = |key: &str, kind: &str| {
                outs.iter()
                    .find(|o| o.s("/key") == key && o.s("/contentType").to_lowercase().contains(kind))
                    .map(|o| o.s("/url"))
                    .filter(|u| u.starts_with("https://"))
            };
            json!({"name": "Trailer", "thumb": cover, "hls": pick("manifest", "mpegurl"), "mp4": pick("high", "webm").or(pick("medium", "webm"))})
        })
        .filter(|v| v["hls"].is_string() || v["mp4"].is_string())
        .collect()
}

fn full(ctx: &Ctx, ns: &str) -> Result<Value> {
    let lo = locale(ctx);
    store::cached(ctx, &format!("epic_d_{ns}_{lo}"), 3 * 86400, || {
        let v = gql(ctx, DETAIL, json!({"s": ns, "l": lo}))?;
        let mut c = serde_json::Map::new();
        for x in v.arr("/Product/sandbox/configuration") {
            c.extend(x["configs"].as_object().cloned().unwrap_or_default().into_iter().filter(|x| !x.1.is_null()))
        }
        let c = Value::Object(c);
        let map = v.at("/Catalog/catalogNs/mappings/0");
        let id = map.s("/mappings/offerId");
        let o = if id.is_empty() { Value::Null } else { gql(ctx, OFFER, json!({"n": ns, "i": id, "l": lo})).unwrap_or_default() };
        let o = o.at("/Catalog/catalogOffer");
        if c.s("/shortDescription").is_empty() && o.is_null() {
            bail!("Epic kennt dieses Spiel nicht")
        }
        let first = |l: [String; 2]| l.into_iter().find(|s| !s.is_empty());
        let images = if c.arr("/keyImages").is_empty() { o.arr("/keyImages") } else { c.arr("/keyImages") };
        let img = |k: &[&str]| k.iter().find_map(|k| o.arr("/keyImages").iter().chain(images).find(|i| i.s("/type") == *k).map(|i| i.s("/url")));
        let shots: Vec<Value> = images.iter().filter(|i| i.s("/type") == "featuredMedia").map(|i| json!({"thumb": i["url"], "full": i["url"]})).collect();
        let tags = |g: &str| c.arr("/tags").iter().filter(|t| t.s("/groupName") == g).map(|t| t["name"].clone()).collect::<Vec<_>>();
        let release = ["/pcReleaseDate", "/releaseDate", "/effectiveDate"]
            .iter()
            .map(|k| o.s(k))
            .find(|d| d.len() > 10 && !d.starts_with("2099"))
            .map(|d| d[..10].to_string());
        let features = [tags("feature"), tags("epicfeature")].concat();
        let need = |k: &str| {
            let l: String = c
                .arr("/technicalRequirements/windows")
                .iter()
                .filter(|r| !r.s(k).is_empty())
                .map(|r| format!("<li><strong>{}:</strong> {}</li>", line_safe(r.s("/title").trim_end_matches(" (Windows)")), line_safe(&r.s(k))))
                .collect();
            (!l.is_empty()).then(|| format!("<ul>{l}</ul>"))
        };
        let words = |k: &str| c.arr(k).iter().filter_map(|x| x.as_str()).map(line_safe).collect::<Vec<_>>().join(", ");
        let (text, audio) = (words("/supportedText"), words("/supportedAudio"));
        let spoken = ctx.pick("Audio", "Sprachausgabe");
        Ok(json!({
            "title": first([c.s("/productDisplayName"), o.s("/title")]), "epic": Some(map.s("/pageSlug")).filter(|s| plain(s)), "epic_ns": ns, "source": "Epic Games Store",
            "image": img(&["OfferImageWide", "DieselStoreFrontWide", "featuredMedia"]), "background": shots.first().map(|s| s["full"].clone()),
            "short": first([c.s("/shortDescription"), o.s("/description")]), "html": html(&first([c.s("/longDescription"), o.s("/longDescription")]).unwrap_or_default()),
            "shots": shots, "videos": trailers(ctx, images), "genres": tags("genre"), "features": features,
            "developers": first([c.s("/developerDisplayName"), o.s("/developerDisplayName")]).map(|d| [d]),
            "publishers": first([c.s("/publisherDisplayName"), o.s("/publisherDisplayName")]).map(|d| [d]),
            "release": release,
            "req_min": need("/minimum"), "req_rec": need("/recommended"), "rating": v.at("/RatingsPolls/getProductResult/averageRating"),
            "languages": if audio.is_empty() { text } else { format!("{text}<br><br><strong>{spoken}:</strong> {audio}") }
        }))
    })
}
fn line_safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn detail(ctx: &Ctx, hit: &Value) -> Option<Value> {
    let given = Some(hit.s("/epic_ns")).filter(|n| plain(n));
    let found = if given.is_none() { best(ctx, hit).ok().flatten() } else { None };
    if let Some(d) = given.or_else(|| found.as_ref().map(|f| f.1.s("/namespace")).filter(|n| plain(n))).and_then(|n| full(ctx, &n).ok()) {
        return Some(d);
    }
    if let Some((s, p)) = slug(ctx, hit).and_then(|s| Some((s.clone(), product(ctx, &s).ok()?))) {
        let text = Some(p.s("/text")).filter(|t| !t.is_empty()).unwrap_or(p.s("/short"));
        let one = |k: &str| Some(p[k].clone()).filter(|v| v.as_str().is_some_and(|s| !s.is_empty())).map(|v| json!([v]));
        return Some(
            json!({"title": p["title"], "epic": s, "source": "Epic Games Store", "image": p["image"], "background": p["image"], "short": p["short"], "html": html(&text),
            "shots": p.arr("/shots").iter().map(|u| json!({"thumb": u, "full": u})).collect::<Vec<_>>(), "videos": [], "genres": [], "features": [], "developers": one("developer"), "publishers": one("publisher"), "release": p.s("/release").get(..10)}),
        );
    }
    let (i, e) = found?;
    let shots: Vec<Value> = e.arr("/keyImages").iter().filter(|k| k["type"] == "featuredMedia").map(|k| json!({"thumb": k["url"], "full": k["url"]})).collect();
    Some(json!({"title": i["title"], "epic": i["epic"], "source": "Epic Games Store", "image": i["image"], "background": i["image"], "short": i["short"],
        "html": "", "shots": shots, "videos": [], "genres": [], "features": [], "release": Some(e.s("/effectiveDate")).filter(|_| i["date"].is_number()).and_then(|d| d.get(..10).map(str::to_string))}))
}

#[test]
fn beschreibung() {
    assert_eq!(
        html("<!--textBlock-->\n<!--text-->\nFBI\\-Agentin **Saga**\n\nTitel\n=====\n\n* a\n* b <i>\n\n![x](https://y)"),
        "<p>FBI-Agentin <b>Saga</b></p><h3>Titel</h3><ul><li>a</li><li>b &lt;i&gt;</li></ul>"
    );
    assert_eq!(html("# Kopf\nText\n\n<!-- offen"), "<h3>Kopf</h3><p>Text</p>");
}
