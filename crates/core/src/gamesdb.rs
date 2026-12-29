use crate::{
    http::{json, json_unless, J},
    model::{norm, Entry},
    platforms::Ctx,
    store,
};
use anyhow::Result;
use serde_json::{json, Value};

const API: &str = "https://gamesdb.gog.com";
pub const NAME: &str = "GOG GamesDB";

fn id(e: &Entry) -> Option<(&'static str, String)> {
    let or_id = |k: &str| match &e.extra[k] {
        Value::Null => e.id.clone(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    Some(match e.platform.as_str() {
        "steam" => ("steam", e.id.clone()),
        "epic" => ("epic", e.id.clone()),
        "gog" => ("gog", e.id.clone()),
        "amazon" => ("amazon", e.id.clone()),
        "battlenet" => ("battlenet", e.id.to_lowercase()),
        "riot" => ("riot", e.id.clone()),
        "playstation" => ("psn", e.id.clone()),
        "xbox" => ("xboxone", or_id("title_id")),
        "ubisoft" => ("uplay", or_id("uplay")),
        "ea" => ("origin", or_id("offer")),
        _ => return None,
    })
    .filter(|x| !x.1.is_empty())
}

fn image(v: &Value, size: &str) -> Option<String> {
    Some(v.s("/url_format")).filter(|u| u.starts_with("https://")).map(|u| u.replace("{formatter}", size).replace("{ext}", "webp"))
}

fn shape(g: &Value) -> Value {
    let word = |v: &Value| if v.is_string() { v.clone() } else { v["*"].clone() };
    let names = |k: &str| g.arr(k).iter().map(|x| word(&x["name"])).filter(Value::is_string).collect::<Vec<_>>();
    let cover = image(&g["vertical_cover"], "").or(image(&g["cover"], ""));
    let text = [g.s("/summary/en-US"), g.s("/summary/*")].into_iter().find(|t| !t.is_empty()).unwrap_or_default().replace("\r\n", "\n");
    let html: String =
        if text.contains('<') { text } else { text.split("\n").filter(|p| !p.trim().is_empty()).map(|p| format!("<p>{}</p>", p.trim())).collect() };
    let wide = image(&g["background"], "").or(image(&g["horizontal_artwork"], ""));
    json!({
        "title": word(&g["title"]), "cover": cover, "image": wide, "background": wide, "logo": image(&g["logo"], "").filter(|l| Some(l) != cover.as_ref()), "html": html,
        "shots": g.arr("/screenshots").iter().chain(g.arr("/artworks")).take(16).filter_map(|s| Some(json!({"thumb": image(s, "_product_card_v2_mobile_slider_639")?, "full": image(s, "")?}))).collect::<Vec<_>>(),
        "videos": g.arr("/videos").iter().filter(|v| v.s("/provider") == "youtube").take(3).map(|v| json!({
            "name": v["name"], "thumb": format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.s("/video_id")), "web": format!("https://www.youtube.com/watch?v={}", v.s("/video_id"))
        })).collect::<Vec<_>>(),
        "genres": names("/genres"), "features": names("/game_modes"), "developers": names("/developers"), "publishers": names("/publishers"), "release": g.s("/first_release_date").get(..10)
    })
}

pub fn find(ctx: &Ctx, title: &str) -> Result<Option<Value>> {
    let k = norm(title);
    let v = store::cached(ctx, &format!("gdb_{k}"), 14 * 86400, || {
        for (p, i) in ctx.db.entries()?.iter().filter(|e| norm(&e.title) == k).filter_map(id) {
            let r = ctx.http.get(&format!("{API}/platforms/{p}/external_releases/{}", crate::http::enc(&i)));
            if let Some(v) = json_unless(r, &[400, 404])?.filter(|v| v["game"].is_object()) {
                return Ok(shape(&v["game"]));
            }
        }
        let v = json(ctx.http.get(&format!("{API}/games")).query(&[("title", title)]))?;
        let hit = v
            .arr("/items")
            .iter()
            .filter(|g| g.s("/type") == "game" && norm(&g.s("/title/*")) == k)
            .max_by_key(|g| (g["vertical_cover"].is_object(), g.arr("/releases").len()));
        Ok(hit.map(shape).unwrap_or_default())
    })?;
    Ok(Some(v).filter(Value::is_object))
}

fn empty(v: &Value) -> bool {
    v.is_null() || v == "" || v.as_array().is_some_and(Vec::is_empty)
}

pub fn fill(ctx: &Ctx, title: &str, mut d: Value) -> Value {
    let words = empty(&d["html"]) && empty(&d["short"]);
    if !words && !["shots", "genres", "developers", "background"].iter().any(|k| empty(&d[*k])) {
        return d;
    }
    let Ok(Some(g)) = find(ctx, title) else { return d };
    let mut used = false;
    for k in ["image", "background", "shots", "videos", "genres", "features", "developers", "publishers", "release"].into_iter().chain(words.then_some("html"))
    {
        if empty(&d[k]) && !empty(&g[k]) {
            d[k] = g[k].clone();
            used = true;
        }
    }
    if used {
        d["source"] = json!(match d.s("/source") {
            s if s.is_empty() => NAME.to_string(),
            s => format!("{s}, {NAME}"),
        })
    }
    d
}
