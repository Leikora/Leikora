use crate::{
    http::{json, send, Paused, J},
    platforms::Ctx,
    store,
};
use anyhow::{Context, Result};
use serde_json::{json, Map, Value};

const PROBE: [(&str, &str); 3] = [
    ("steam", "https://api.steampowered.com/ISteamWebAPIUtil/GetServerInfo/v1/"),
    ("gog", "https://catalog.gog.com/v1/catalog?limit=1"),
    ("humble", "https://www.humblebundle.com/robots.txt"),
];
const STORE: &str = "khtrdkxhxjd9";

fn epic(ctx: &Ctx) -> Result<Option<Value>> {
    let v = json(ctx.http.get("https://status.epicgames.com/api/v2/summary.json"))?;
    let bad: Vec<&Value> = v.arr("/components").iter().filter(|c| c["group_id"] == STORE && c["status"] != "operational").collect();
    let hard = bad.iter().any(|c| c.s("/status").ends_with("_outage"));
    Ok((!bad.is_empty()).then(|| json!({"hard": hard, "what": bad.iter().map(|c| c.s("/name")).collect::<Vec<_>>()})))
}
fn sony(ctx: &Ctx) -> Result<Option<Value>> {
    let cc = ctx.region().0;
    let area = match cc.as_str() {
        "US" | "CA" | "MX" | "CL" | "AR" | "BR" | "PE" | "CO" | "PA" | "CR" | "EC" | "GT" | "SV" | "PY" | "HN" | "NI" | "UY" | "BO" => "SCEA",
        "HK" | "TW" | "SG" | "MY" | "ID" | "TH" | "CN" | "KR" | "JP" | "RS" | "PH" | "VN" => "SCEJA",
        _ => "SCEE",
    };
    let v = json(ctx.http.get(&format!("https://status.playstation.com/data/statuses/region/{area}.json")))?;
    let Some(c) = v.arr("/countries").iter().find(|c| c["countryCode"] == cc.as_str()) else { return Ok(None) };
    let mut what = vec![];
    for s in c.arr("/services").iter().filter(|s| ["Account_Management", "PlayStation_Store", "Gaming_And_Social"].contains(&s.s("/serviceId").as_str())) {
        if !s.arr("/status").is_empty() || s.arr("/resources").iter().any(|r| !r.arr("/status").is_empty()) {
            what.push(s.s("/serviceName"))
        }
    }
    Ok((!what.is_empty() || !c.arr("/status").is_empty()).then(|| json!({"hard": true, "what": what})))
}
fn xbox(ctx: &Ctx) -> Result<Option<Value>> {
    let t = send(ctx.http.get("https://xnotify.xboxlive.com/servicestatusv6/US/en-US"))?.error_for_status()?.text()?;
    let d = roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).context("Status")?;
    let text = |n: roxmltree::Node, a: &str| n.children().find(|c| c.has_tag_name(a)).and_then(|c| c.text()).unwrap_or("").to_string();
    let mut what = vec![];
    for c in d.descendants().filter(|n| n.has_tag_name("Category") && n.parent().is_some_and(|p| p.has_tag_name("CoreServices"))) {
        let st = c.children().find(|n| n.has_tag_name("Status")).map(|s| text(s, "Name")).unwrap_or_default();
        if !["", "None"].contains(&st.as_str()) && ["Account & profile", "Store & subscriptions", "Multiplayer gaming"].contains(&text(c, "Name").as_str()) {
            what.push(text(c, "Name"))
        }
    }
    Ok((!what.is_empty()).then(|| json!({"hard": false, "what": what})))
}
fn up(ctx: &Ctx, url: &str) -> bool {
    (0..2).any(|n| {
        if n > 0 && !ctx.http.mocked() {
            std::thread::sleep(std::time::Duration::from_secs(4))
        }
        send(ctx.http.get(url)).map_or_else(|e| e.is::<Paused>(), |r| r.status().as_u16() < 500)
    })
}

pub fn check(ctx: &Ctx, fresh: bool) -> Result<Value> {
    let gone = ctx.db.cached("health", 86400).is_some_and(|v| v["offline"] == true);
    store::cached(
        ctx,
        "health",
        if gone {
            5
        } else if fresh {
            60
        } else {
            600
        },
        || {
            std::thread::scope(|t| {
                let probes: Vec<_> = PROBE.iter().map(|(id, u)| (*id, t.spawn(move || up(ctx, u)))).collect();
                let pages = [("epic", t.spawn(|| epic(ctx))), ("playstation", t.spawn(|| sony(ctx))), ("xbox", t.spawn(|| xbox(ctx)))];
                let mut bad = Map::new();
                let mut any = false;
                for (id, h) in probes {
                    if h.join().unwrap_or(true) {
                        any = true
                    } else {
                        bad.insert(id.into(), json!({"hard": true, "what": []}));
                    }
                }
                for (id, h) in pages {
                    if let Ok(Ok(s)) = h.join() {
                        any = true;
                        if let Some(s) = s {
                            bad.insert(id.into(), s);
                        }
                    }
                }
                Ok(if any { json!({"shops": bad}) } else { json!({"offline": true, "shops": {}}) })
            })
        },
    )
}
