use crate::{
    browse::*,
    http::{json, J},
    model::norm,
    platforms::{self, Ctx},
    steam_api, sys,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

pub fn upcoming(ctx: &Ctx) -> Result<Value> {
    let (cc, _, lo) = ctx.region();
    let (full, part) = (format!("calendar5_{cc}_{lo}"), format!("calendar5_part_{cc}_{lo}"));
    if let Some(v) = ctx.db.cached(&full, 12 * 3600).or_else(|| ctx.db.cached(&part, 20 * 60)) {
        return Ok(v);
    }
    if crate::store::kept_only() {
        return ctx.db.cached(&full, 14 * 86400).or_else(|| ctx.db.cached(&part, 14 * 86400)).context("Noch nichts gespeichert");
    }
    match collect(ctx) {
        Ok((v, complete)) => {
            ctx.db.cache(if complete { &full } else { &part }, &v);
            Ok(v)
        }
        Err(e) => ctx.db.cached(&full, 14 * 86400).ok_or(e),
    }
}

fn collect(ctx: &Ctx) -> Result<(Value, bool)> {
    let now = sys::now() - 86400;
    let (st, gg, xb, ni, ig) = std::thread::scope(|t| {
        let s = t.spawn(|| platforms::steam_calendar(ctx));
        let g = t.spawn(|| -> Result<Vec<Value>> {
            let mut o = vec![];
            for p in 1..=5 {
                let v = gog_get(ctx, &format!("limit=100&order=desc:releaseDate&releaseStatuses=in:upcoming&page={p}"))?;
                o.extend(v.arr("/products").iter().cloned());
                if p >= v["pages"].as_u64().unwrap_or(0) {
                    break;
                }
            }
            Ok(o)
        });
        let x = t.spawn(|| -> Result<Vec<Value>> {
            let mut o = vec![];
            for n in 0..14 {
                let v = xbox_get(ctx, &[("PlayWith", vec!["PC"]), ("orderby", vec!["ReleaseDate desc"])], n * 25)?;
                let l = v.arr("/productSummaries");
                let dated: Vec<i64> = l.iter().filter_map(|p| platforms::iso(&p.s("/releaseDate"))).collect();
                o.extend(l.iter().cloned());
                if l.is_empty() || dated.len() > 4 && dated.iter().all(|d| *d < now) {
                    break;
                }
            }
            Ok(o)
        });
        let n = t.spawn(|| nin_soon(ctx));
        let i = t.spawn(|| wikidata(ctx));
        (s.join(), g.join(), x.join(), n.join(), i.join())
    });
    let complete = matches!(st, Ok(Ok((_, true)))) && matches!(gg, Ok(Ok(_))) && matches!(xb, Ok(Ok(_))) && matches!(ni, Ok(Ok(_))) && matches!(ig, Ok(Ok(_)));
    let mut out: Vec<Value> = match st {
        Ok(Ok((v, _))) => v.as_array().cloned().unwrap_or_default(),
        _ => vec![],
    };
    for i in &mut out {
        i["shops"] = json!(["steam"])
    }
    let mut idx: std::collections::HashMap<String, Vec<usize>> = Default::default();
    for (n, i) in out.iter().enumerate() {
        idx.entry(norm(&i.s("/title"))).or_default().push(n)
    }
    let mut add = |i: Value, shop: &str| {
        let (k, at) = (norm(&i.s("/title")), i["at"].as_i64());
        let near = |o: &Value| at.is_none_or(|a| o["at"].as_i64().is_some_and(|b| (a - b).abs() < 45 * 86400));
        if let Some(n) = idx.get(&k).and_then(|l| l.iter().copied().find(|n| near(&out[*n]))) {
            let o = &mut out[n];
            if !o.arr("/shops").iter().any(|s| s == shop) {
                o["shops"].as_array_mut().unwrap().push(json!(shop));
            }
            if o["prec"] != "day" && i["prec"] == "day" {
                o["at"] = i["at"].clone();
                o["prec"] = json!("day")
            }
            for f in ["gog", "gog_url", "image", "steam", "demo_url"] {
                if o[f].is_null() && !i[f].is_null() {
                    o[f] = i[f].clone()
                }
            }
            if let Some(u) = i["url"].as_str() {
                if !o["links"].is_array() {
                    o["links"] = json!([])
                }
                o["links"].as_array_mut().unwrap().push(json!({"shop": i["shop"], "url": u}))
            }
            return;
        }
        let Some(at) = at.filter(|a| *a > now) else { return };
        let mut i = i;
        i["shops"] = json!([shop]);
        i["at"] = json!(at);
        if i["prec"].is_null() {
            i["prec"] = json!("day")
        }
        if i["rank"].is_null() {
            i["rank"] = json!(600)
        }
        if let Some(u) = i["url"].as_str().map(str::to_string) {
            i["links"] = json!([{"shop": i["shop"], "url": u}])
        }
        idx.entry(k).or_default().push(out.len());
        out.push(i);
    };
    let slim = |i: &Value, at: Option<i64>, prec: &str, rank: u64| {
        json!({
            "title": i["title"], "image": i["image"], "gog": i["gog"], "gog_url": i["gog_url"], "shop": i["shop"], "url": i["url"], "at": at, "prec": prec,
            "rank": rank
        })
    };
    if let Ok(Ok(l)) = gg {
        for p in &l {
            let i = gog_item(p);
            let d = i["date"].as_i64().filter(|d| *d > now);
            add(slim(&i, d, "day", 400), "gog")
        }
    }
    if let Ok(Ok(l)) = xb {
        for (n, p) in l.iter().enumerate() {
            let t = p.s("/title").to_lowercase();
            if ["upgrade", "deluxe", "premium", "ultimate", "collector", "bundle", "digital edition", "founder"].iter().any(|w| t.contains(w)) {
                continue;
            }
            let i = xbox_item(ctx, p);
            let mut s = slim(&i, i["date"].as_i64(), "day", 300 + n as u64);
            s["title"] = json!(p.s("/title").trim_end_matches(" Standard Edition").trim_end_matches(" - Standard Edition").trim_end_matches(" (Windows)"));
            add(s, "xbox")
        }
    }
    if let Ok(Ok(v)) = ni {
        for (n, d) in v.iter().enumerate() {
            let i = nin_item(d);
            let at = i["date"].as_i64();
            let pretty = d.s("/pretty_date_s");
            let prec = if pretty.matches(['.', '/', '-']).count() == 2 {
                "day"
            } else if ["uartal", "rimest", "wartaal"].iter().any(|w| pretty.contains(w)) || pretty.starts_with('Q') {
                "quarter"
            } else {
                continue;
            };
            let mut s = slim(&i, at, prec, 500 + n as u64);
            if d["demo_availability"] == true {
                s["demo_url"] = i["url"].clone()
            }
            add(s, "nintendo")
        }
    }
    if let Ok(Ok(l)) = ig {
        for i in l {
            let on = i.s("/on");
            let mut i = i;
            if let Some(o) = i.as_object_mut() {
                o.remove("on");
            }
            add(i, &on)
        }
    }
    if out.is_empty() {
        bail!("Gerade kein Kalender verfügbar")
    }
    out.sort_by_key(|i| i["rank"].as_u64());
    Ok((json!(out), complete))
}

fn wikidata(ctx: &Ctx) -> Result<Vec<Value>> {
    let day = |n: i64| {
        let (y, m, d) = sys::date(sys::now() / 86400 + n);
        format!("\"{y:04}-{m:02}-{d:02}T00:00:00Z\"^^xsd:dateTime")
    };
    let q = format!(
        "SELECT ?i ?n ?d (GROUP_CONCAT(DISTINCT ?p;separator=\",\") AS ?on) (SAMPLE(?e) AS ?epic) (SAMPLE(?s) AS ?steam) (SAMPLE(?c) AS ?ps) WHERE {{ hint:Query hint:optimizer \"None\". ?v wikibase:timeValue ?d. hint:Prior hint:rangeSafe true. FILTER(?d >= {} && ?d < {}) ?v wikibase:timePrecision 11 . ?st psv:P577 ?v. ?i p:P577 ?st; wdt:P31 wd:Q7889. OPTIONAL{{?i rdfs:label ?en FILTER(LANG(?en)=\"en\")}} OPTIONAL{{?i rdfs:label ?mul FILTER(LANG(?mul)=\"mul\")}} BIND(COALESCE(?en,?mul) AS ?n) FILTER(BOUND(?n)) OPTIONAL{{?st pq:P400 ?p1}} OPTIONAL{{?i wdt:P400 ?p2}} BIND(COALESCE(?p1,?p2) AS ?p) OPTIONAL{{?i wdt:P6278 ?e}} OPTIONAL{{?i wdt:P1733 ?s}} OPTIONAL{{?i wdt:P12332 ?c}} }} GROUP BY ?i ?n ?d ORDER BY ?d",
        day(0), day(400)
    );
    let v = json(ctx.http.get("https://query.wikidata.org/sparql").query(&[("format", "json"), ("query", &q)]))?;
    Ok(v.arr("/results/bindings")
        .iter()
        .filter_map(|r| {
            let f = |k: &str| r.s(&format!("/{k}/value"));
            let (on, epic, steam, ps) = (f("on"), f("epic"), f("steam"), f("ps"));
            let has = |ids: &[&str]| on.split(',').any(|p| ids.iter().any(|i| p.ends_with(&format!("/{i}"))));
            let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_/".contains(c));
            let mut l = vec![];
            if ok(&steam) {
                l.push(("steam", "Steam", Some(format!("https://store.steampowered.com/app/{steam}/"))))
            }
            if ok(&epic) {
                l.push(("epic", "Epic Games Store", Some(format!("https://store.epicgames.com/p/{}", epic.trim_start_matches("p/")))))
            }
            if has(&["Q63184502"]) {
                l.push(("playstation", "PlayStation Store", ok(&ps).then(|| format!("https://store.playstation.com/concept/{ps}"))))
            }
            if has(&["Q98973368", "Q64513817"]) {
                l.push(("xbox", "Microsoft Store", None))
            }
            if has(&["Q19610114", "Q122761124"]) {
                l.push(("nintendo", "Nintendo eShop", None))
            }
            let at = platforms::iso(&f("d"))?;
            Some(l.into_iter().map(|(id, shop, url)| json!({
            "title": f("n"), "at": at, "prec": "day", "rank": 450, "steam": ok(&steam).then(|| steam.clone()), "image": ok(&steam).then(|| steam_api::image(&steam, "header.jpg")),
            "shop": shop, "url": url, "on": id
        })).collect::<Vec<_>>())
        })
        .flatten()
        .collect())
}
