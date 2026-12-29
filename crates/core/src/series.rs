use crate::{
    http::{json, J},
    model::norm,
    platforms::{iso, Ctx},
};
use anyhow::Result;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

const MONTH: i64 = 30 * 86400;
const CONTACT: &str = concat!("Leikora/", env!("CARGO_PKG_VERSION"), " (https://github.com/Leikora/Leikora)");

pub fn sparql(ctx: &Ctx, q: &str) -> Result<Vec<Value>> {
    let r = ctx.http.get("https://query.wikidata.org/sparql").header("user-agent", CONTACT).query(&[("format", "json"), ("query", q)]);
    Ok(json(r)?.arr("/results/bindings").to_vec())
}
fn at(r: &Value, k: &str) -> String {
    r.s(&format!("/{k}/value"))
}
fn entity(url: String) -> Option<String> {
    url.rsplit('/').next().filter(|q| q.starts_with('Q') && q[1..].bytes().all(|b| b.is_ascii_digit()) && q.len() > 1).map(str::to_string)
}
fn seen(ctx: &Ctx) -> HashMap<String, Vec<String>> {
    ctx.db.cached("series_seen", MONTH).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

fn learn(ctx: &Ctx, ids: &[String]) -> Result<HashMap<String, Vec<String>>> {
    let mut known = seen(ctx);
    let ids: HashSet<&String> = ids.iter().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())).collect();
    let mut new: Vec<&String> = ids.iter().copied().filter(|i| !known.contains_key(*i)).collect();
    new.sort();
    for part in new.chunks(150) {
        let l = part.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(" ");
        let rows = sparql(ctx, &format!("SELECT DISTINCT ?a ?s WHERE {{ VALUES ?a {{ {l} }} ?x wdt:P1733 ?a ; wdt:P179 ?s . }}"))?;
        for i in part {
            known.entry(i.to_string()).or_default();
        }
        for r in rows {
            if let (Some(l), Some(s)) = (known.get_mut(&at(&r, "a")), entity(at(&r, "s"))) {
                l.push(s)
            }
        }
        ctx.db.cache("series_seen", &json!(known));
        pause(ctx)
    }
    let mut want: Vec<String> = ids.iter().filter_map(|i| known.get(*i)).flatten().cloned().collect::<HashSet<_>>().into_iter().collect();
    want.retain(|s| ctx.db.cached(&format!("series_{s}"), MONTH).is_none());
    want.sort();
    for part in want.chunks(20) {
        let l = part.iter().map(|s| format!("wd:{s}")).collect::<Vec<_>>().join(" ");
        let rows = sparql(
            ctx,
            &format!(
                "SELECT ?s ?g (SAMPLE(?sn) AS ?series) (SAMPLE(?gn) AS ?name) (MIN(?d) AS ?day) (GROUP_CONCAT(DISTINCT ?a;separator=\",\") AS ?steam) (SAMPLE(?e) AS ?epic) (SAMPLE(?o) AS ?gog) WHERE {{ VALUES ?s {{ {l} }} VALUES ?t {{ wd:Q7889 wd:Q4393107 wd:Q65963104 }} ?g wdt:P179 ?s ; wdt:P31 ?t . OPTIONAL{{?g wdt:P577 ?d}} OPTIONAL{{?g wdt:P1733 ?a}} OPTIONAL{{?g wdt:P6278 ?e}} OPTIONAL{{?g wdt:P2725 ?o}} OPTIONAL{{?g rdfs:label ?g1 FILTER(LANG(?g1)=\"en\")}} OPTIONAL{{?g rdfs:label ?g2 FILTER(LANG(?g2)=\"mul\")}} BIND(COALESCE(?g1,?g2) AS ?gn) OPTIONAL{{?s rdfs:label ?s1 FILTER(LANG(?s1)=\"en\")}} OPTIONAL{{?s rdfs:label ?s2 FILTER(LANG(?s2)=\"mul\")}} BIND(COALESCE(?s1,?s2) AS ?sn) }} GROUP BY ?s ?g"
            ),
        )?;
        let mut m: HashMap<&String, (String, Vec<Value>)> = part.iter().map(|s| (s, Default::default())).collect();
        for r in rows {
            let Some(e) = entity(at(&r, "s")).and_then(|s| m.get_mut(&s)) else { continue };
            let text = |k: &str| Some(at(&r, k)).filter(|t| !t.is_empty());
            let Some(title) = text("name") else { continue };
            e.0 = text("series").unwrap_or_default();
            let steam: Vec<String> = at(&r, "steam").split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
            e.1.push(json!({"title": title, "at": text("day").and_then(|d| iso(&d)), "steam": steam, "epic": text("epic"), "gog": text("gog")}))
        }
        for (s, (name, mut games)) in m {
            games.sort_by_key(|g| g["at"].as_i64().unwrap_or(i64::MAX));
            ctx.db.cache(&format!("series_{s}"), &json!({"name": name, "games": games}))
        }
        pause(ctx)
    }
    Ok(known)
}
fn pause(ctx: &Ctx) {
    if !ctx.http.mocked() {
        std::thread::sleep(Duration::from_millis(1200))
    }
}

pub fn list(ctx: &Ctx, owned: &[(String, Option<String>)], ids: &[String], fresh: bool) -> Result<Value> {
    let known = if fresh { learn(ctx, ids)? } else { seen(ctx) };
    let by_id: HashMap<&str, &str> = owned.iter().filter_map(|o| Some((o.1.as_deref()?, o.0.as_str()))).collect();
    let by_name: HashSet<&str> = owned.iter().map(|o| o.0.as_str()).collect();
    let mut want: Vec<&String> = ids.iter().filter_map(|i| known.get(i)).flatten().collect::<HashSet<_>>().into_iter().collect();
    want.sort();
    let mut out = vec![];
    for s in want {
        let Some(v) = ctx.db.cached(&format!("series_{s}"), i64::MAX) else { continue };
        let (mut used, mut games) = (HashSet::new(), vec![]);
        for g in v.arr("/games") {
            let name = norm(&g.s("/title"));
            let key = g.arr("/steam").iter().find_map(|i| by_id.get(i.as_str()?).copied()).or_else(|| by_name.get(name.as_str()).copied());
            let sold = !g.arr("/steam").is_empty() || g["epic"].is_string() || g["gog"].is_string();
            if key.is_none() && !sold || key.is_some_and(|k| !used.insert(k.to_string())) {
                continue;
            }
            games.push(json!({"title": g["title"], "at": g["at"], "key": key, "steam": g["steam"][0]}))
        }
        if (2..80).contains(&games.len()) && !v.s("/name").is_empty() {
            out.push(json!({"id": s, "name": v["name"], "games": games}))
        }
    }
    let have = |v: &Value| v.arr("/games").iter().filter(|g| g["key"].is_string()).count();
    out.sort_by(|a, b| have(b).cmp(&have(a)).then(a.s("/name").to_lowercase().cmp(&b.s("/name").to_lowercase())));
    Ok(json!(out))
}
