use crate::{
    feeds,
    http::{fine, plain, send, J},
    model::{cut, norm},
    platforms::{self, Ctx},
    store, world,
};
use anyhow::Result;
use serde_json::{json, Value};

pub const ID: &str = "instantgaming";
const SITE: &str = "https://www.instant-gaming.com";
const TONGUES: [&str; 8] = ["de", "en", "fr", "es", "it", "pl", "nl", "pt"];
const STORES: [(&str, &str, &str); 12] = [
    ("steam", "Steam", "pc"),
    ("ubisoft-connect", "Ubisoft Connect", "pc"),
    ("ea-app", "EA App", "pc"),
    ("origin", "EA App", "pc"),
    ("gog-com", "GOG", "pc"),
    ("epic-games", "Epic Games", "pc"),
    ("battle-net", "Battle.net", "pc"),
    ("rockstar", "Rockstar", "pc"),
    ("ncsoft", "NCSOFT", "pc"),
    ("microsoft-store", "Microsoft Store", "xbox"),
    ("playstation-store", "PlayStation Store", "playstation"),
    ("nintendo-eshop", "Nintendo eShop", "nintendo"),
];
const DEVICES: [(&str, &str, &str); 11] = [
    ("pc", "PC", "pc"),
    ("mac", "Mac", "pc"),
    ("linux", "Linux", "pc"),
    ("xbox-series-x-s", "Xbox Series X|S", "xbox"),
    ("xbox-one", "Xbox One", "xbox"),
    ("xbox-360", "Xbox 360", "xbox"),
    ("playstation-5", "PS5", "playstation"),
    ("playstation-4", "PS4", "playstation"),
    ("playstation-3", "PS3", "playstation"),
    ("switch-2", "Switch 2", "nintendo"),
    ("switch", "Switch", "nintendo"),
];
const LANDS: [(&str, &str); 26] = [
    ("latin-america", "AR BO BR CL CO CR DO EC GT HN MX NI PA PE PY SV UY"),
    ("north-america", "US CA"),
    ("us-and-ca", "US CA"),
    ("united-states", "US"),
    ("united-kingdom", "GB"),
    ("united-arab-emirates", "AE"),
    ("czech-republic", "CZ"),
    ("germany", "DE"),
    ("austria", "AT"),
    ("switzerland", "CH"),
    ("france", "FR"),
    ("spain", "ES"),
    ("italy", "IT"),
    ("portugal", "PT"),
    ("poland", "PL"),
    ("netherlands", "NL"),
    ("belgium", "BE"),
    ("ireland", "IE"),
    ("denmark", "DK"),
    ("sweden", "SE"),
    ("norway", "NO"),
    ("finland", "FI"),
    ("greece", "GR"),
    ("croatia", "HR"),
    ("turkey", "TR"),
    ("brazil", "BR"),
];

fn key(title: &str) -> Option<String> {
    let mut o = String::new();
    for c in norm(title).chars() {
        o.push(match c {
            ' ' => continue,
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => return None,
        })
    }
    Some(o).filter(|o| !o.is_empty())
}

pub fn map(x: &str, _: &str) -> Option<Value> {
    let u = feeds::text(x, "loc");
    u.contains("/sitemap_ig_products_en").then(|| json!({"title": u, "url": u}))
}

pub fn product(x: &str, _: &str) -> Option<Value> {
    let u = feeds::text(x, "loc");
    let (id, rest) = u.trim_end_matches('/').rsplit('/').next()?.split_once('-')?;
    let rest = rest.split_once('-')?.1;
    let ends = |at: usize, n: &str| rest[at + n.len() + 1..].is_empty() || rest[at + n.len() + 1..].starts_with('-');
    let store = STORES.iter().filter_map(|t| Some((rest.rfind(&format!("-{}", t.0)).filter(|at| ends(*at, t.0))?, t))).max_by_key(|x| x.0);
    let (mut head, land) = store.map_or((rest, ""), |(at, t)| (&rest[..at], rest[at + t.0.len() + 1..].trim_matches('-')));
    head = head.strip_suffix("-game").unwrap_or(head);
    let mut on = vec![];
    while let Some((cut, d)) = DEVICES
        .iter()
        .filter(|d| store.is_none_or(|(_, t)| d.2 == t.2 || (t.2 == "xbox" && d.2 == "pc")))
        .find_map(|d| Some((head.strip_suffix(d.0)?.strip_suffix('-')?, d)))
    {
        on.insert(0, d);
        head = cut;
    }
    let kind = if on.iter().any(|d| d.0 == "pc") { "pc" } else { on.first().map(|d| d.2).filter(|k| *k != "pc")? };
    let label = store.map(|(_, t)| t.1).or_else(|| STORES.iter().find(|t| t.2 == kind && kind != "pc").map(|t| t.1));
    let mut w: Vec<&str> = head.split('-').collect();
    if let Some(n) = (2..=w.len() / 2).rev().find(|n| w[w.len() - n..] == w[w.len() - 2 * n..w.len() - n]) {
        w.truncate(w.len() - n)
    }
    let names = on.iter().map(|d| d.1).collect::<Vec<_>>().join(", ");
    Some(json!({
        "title": key(&w.join(" "))?, "url": format!("{SITE}/en/{id}-/"), "id": id, "kind": kind, "land": land,
        "drm": label.map(|l| if kind == "pc" { l.to_string() } else { format!("{l} ({names})") })
    }))
}

fn sells(land: &str, cc: &str) -> Option<bool> {
    if land.is_empty() || (land.contains("eur") && world::european(cc)) {
        return Some(true);
    }
    let known: Vec<_> = LANDS.iter().filter(|l| land.contains(l.0)).collect();
    if known.iter().any(|l| l.1.split(' ').any(|c| c == cc)) {
        return Some(true);
    }
    if known.is_empty() && !land.contains("eur") {
        None
    } else {
        Some(false)
    }
}

fn metas<'a>(h: &'a str, name: &str) -> Vec<&'a str> {
    h.split(&format!("itemprop=\"{name}\"")).skip(1).filter_map(|x| x.split('>').next()?.split_once("content=\"")?.1.split('"').next()).collect()
}

fn offer(h: &str, cc: &str, sure: bool) -> Option<Value> {
    let lands = metas(h, "eligibleRegion");
    if !metas(h, "availability").first()?.ends_with("InStock") || if lands.is_empty() { !sure } else { !lands.contains(&cc) } {
        return None;
    }
    let now = metas(h, "price").first()?.parse::<f64>().ok().filter(|p| *p > 0.0)?;
    let reg = h
        .split("class=\"total\"")
        .next()?
        .split_once("class=\"retail\"")
        .and_then(|x| world::number(&plain(x.1.split_once('>')?.1.split('<').next()?)))
        .unwrap_or(now)
        .max(now);
    let url = metas(h, "url").into_iter().find(|u| u.starts_with(SITE))?;
    Some(json!({"shop": "Instant Gaming", "price": now, "regular": reg, "cut": cut(now, reg), "currency": metas(h, "priceCurrency").first()?, "url": url}))
}

pub fn price(ctx: &Ctx, title: &str) -> Result<Option<Value>> {
    if feeds::off(ctx).contains(ID) {
        return Ok(None);
    }
    let (Some(k), Some(l)) = (key(title), feeds::list(ctx, ID, 0).filter(|l| !l.is_empty())) else { return Ok(None) };
    let (cc, _, lang) = ctx.region();
    let lang = if cc == "BR" && lang == "pt" { "br" } else { TONGUES.iter().find(|t| **t == lang).unwrap_or(&"en") };
    let hidden = platforms::hidden_shops(ctx);
    let kinds: Vec<&str> = std::iter::once("pc").chain(STORES.iter().filter(|t| t.2 != "pc" && !hidden.contains(&t.1)).map(|t| t.2)).collect();
    let v = store::cached_for(ctx, &format!("ig_{cc}_{lang}_{}_{k}", kinds.concat()), 12 * 3600, 86400, || {
        let mut out = vec![];
        for kind in &kinds {
            let mut hits: Vec<_> = l.iter().filter(|i| i["title"] == k && i["kind"] == *kind).map(|i| (sells(&i.s("/land"), &cc), i)).collect();
            hits.retain(|h| h.0 != Some(false));
            hits.sort_by_key(|h| h.0.is_none());
            let mut best = Value::Null;
            for (sure, i) in hits.into_iter().take(3) {
                let r = send(ctx.http.get(&format!("{SITE}/{lang}/{}-/", i.s("/id"))))?;
                if r.status() == 404 {
                    continue;
                }
                let Some(mut o) = offer(&fine(r)?.text()?, &cc, sure.is_some()) else { continue };
                if best["price"].as_f64().is_none_or(|b| o["price"].as_f64() < Some(b)) {
                    o["drm"] = json!(i["drm"].as_str().into_iter().collect::<Vec<_>>());
                    if *kind != "pc" {
                        o["console"] = json!(kind)
                    }
                    best = o
                }
            }
            if best.is_object() {
                out.push(best)
            }
        }
        Ok(json!(out))
    })?;
    Ok(Some(v))
}

#[test]
fn adressen() {
    let p = |s: &str| product(&format!("<url><loc>{SITE}/en/{s}/</loc></url>"), "").map(|v| [v.s("/title"), v.s("/kind"), v.s("/drm"), v.s("/land")]);
    for (slug, title, kind, drm, land) in [
        ("10-buy-assassin-s-creed-revelations-pc-game-ubisoft-connect", "Assassin's Creed® Revelations", "pc", "Ubisoft Connect", ""),
        ("64-buy-deus-ex-director-s-cut-director-s-cut-pc-mac-game-steam-europe", "Deus Ex - Director’s Cut", "pc", "Steam", "europe"),
        ("16-buy-civilization-v-gods-and-kings-pc-mac-game-steam", "Civilization V: Gods & Kings", "pc", "Steam", ""),
        ("7-buy-halo-xbox-one-xbox-series-x-s-pc-microsoft-store", "Halo", "pc", "Microsoft Store", ""),
        ("8-buy-kill-switch-pc-steam", "Kill Switch", "pc", "Steam", ""),
        ("406-download-pokemon-pc", "Pokémon", "pc", "", ""),
        ("3412-buy-hollow-knight-switch-nintendo-eshop", "Hollow Knight", "nintendo", "Nintendo eShop (Switch)", ""),
        ("11-buy-overwatch-2-switch-switch-2-game-nintendo-eshop-europe", "Overwatch 2", "nintendo", "Nintendo eShop (Switch, Switch 2)", "europe"),
        ("21-buy-nicktoons-switch-2", "Nicktoons", "nintendo", "Nintendo eShop (Switch 2)", ""),
        ("16189-buy-resident-evil-4-playstation-5-playstation-4-playstation-store", "Resident Evil 4", "playstation", "PlayStation Store (PS5, PS4)", ""),
        ("10923-buy-cyberpunk-2077-xbox-one-game-microsoft-store-united-states", "Cyberpunk 2077", "xbox", "Microsoft Store (Xbox One)", "united-states"),
    ] {
        assert_eq!(p(slug), Some([key(title).unwrap(), kind.into(), drm.into(), land.into()]), "{slug}")
    }
    assert!(p("12-buy-netflix-card-25eur-gift-card-netflix").is_none() && key("Лето 2").is_none());
    assert_eq!(
        [("", "DE"), ("europe-and-us-and-canada", "DE"), ("germany", "DE"), ("spain", "DE"), ("europe", "US"), ("asia", "DE")].map(|(l, c)| sells(l, c)),
        [Some(true), Some(true), Some(true), Some(false), Some(false), None]
    );
}
