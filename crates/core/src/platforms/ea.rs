use super::*;
use crate::{
    http::{fine, json, send, AuthExpired, J},
    sys::*,
};
use serde_json::json;
use std::path::Path;

pub struct Ea;

const START: &str = "https://accounts.ea.com/connect/auth?client_id=ORIGIN_JS_SDK&response_type=token&redirect_uri=nucleus%3Arest&prompt=none";
const DRIVER: &str = r#"
const T='https://accounts.ea.com/connect/auth?client_id=ORIGIN_JS_SDK&response_type=token&redirect_uri=nucleus%3Arest&prompt=none';
if(location.host==='www.ea.com') PF.go(T);
else if(location.host==='accounts.ea.com' && location.search.includes('ORIGIN_JS_SDK')){
  const j=PF.json()||{};
  if(j.access_token) PF.done({token:j.access_token});
  else PF.go('https://accounts.ea.com/connect/auth?client_id=EADOTCOM-WEB-SERVER&response_type=code&display=junoWeb/login&locale=de_DE&redirect_uri=https%3A%2F%2Fwww.ea.com%2Flogin_check');
}
"#;
const QUERY: &str = "query{me{ownedGameProducts(locale:\"en\" entitlementEnabled:true storefronts:[EA] type:[DIGITAL_FULL_GAME,PACKAGED_FULL_GAME] platforms:[PC] paging:{limit:9999}){items{originOfferId product{id name gameProductUser{ownershipMethods} gameSlug baseItem{gameType}}}}}}";

const TIMES: &str =
    "query($slugs:[String!]!,$n:Int!){me{recentGames(gameSlugs:$slugs,paging:{limit:$n}){items{gameSlug lastSessionEndDate totalPlayTimeSeconds}}}}";
const GRAPH: &str = "https://service-aggregation-layer.juno.ea.com/graphql";

const FRIENDS: &str = "query{me{friends{items{player{pd psd displayName uniqueName nickname avatar{medium{path}}}}}}}";
const ACHIEVEMENTS: &str = "query($o:String!,$p:String!,$l:Locale!){achievements(offerId:$o,playerPsd:$p,showHidden:true,locale:$l){id achievements{id name description awardCount date}}}";

fn ask(ctx: &Ctx, tok: &str, query: &str, vars: Value) -> Result<Value> {
    let mut v = json(ctx.http.post(GRAPH).bearer_auth(tok).json(&json!({"query": query, "variables": vars})))?;
    if v["data"].is_null() {
        bail!("EA: {}", v.s("/errors/0/message"))
    }
    Ok(v["data"].take())
}
fn player(ctx: &Ctx, tok: &str) -> Result<String> {
    Ok(ask(ctx, tok, "query{me{player{psd}}}", json!({}))?.s("/me/player/psd"))
        .and_then(|p| if p.is_empty() { bail!("EA nennt keinen Spieler") } else { Ok(p) })
}
fn trophies(ctx: &Ctx, tok: &str, player: &str, e: &Entry) -> Result<Vec<Value>> {
    let offer = Some(e.extra.s("/offer")).filter(|o| !o.is_empty()).unwrap_or(e.id.clone());
    let v = ask(ctx, tok, ACHIEVEMENTS, json!({"o": offer, "p": player, "l": if ctx.region().2 == "de" { "DE" } else { "US" }}))?;
    Ok(v.arr("/achievements").iter().flat_map(|s| s.arr("/achievements").iter().cloned()).collect())
}
fn times(ctx: &Ctx, tok: &str, list: &[Entry]) -> Result<Times> {
    let slugs: Vec<String> = list.iter().map(|e| e.extra.s("/slug")).filter(|s| !s.is_empty()).collect();
    let mut out = Times::new();
    for c in slugs.chunks(25) {
        let v = json(ctx.http.post(GRAPH).bearer_auth(tok).json(&json!({"query": TIMES, "variables": {"slugs": c, "n": c.len()}})))?;
        let Some(l) = v.at("/data/me/recentGames/items").as_array() else { bail!("EA: {}", v.s("/errors/0/message")) };
        for g in l {
            let t = out.entry(g.s("/gameSlug")).or_default();
            t.0 = t.0.max(g["totalPlayTimeSeconds"].as_f64().unwrap_or(0.0) as u64 / 60);
            t.1 = t.1.max(iso(&g.s("/lastSessionEndDate")).filter(|t| *t > 0));
        }
    }
    Ok(out)
}

fn content_ids(dir: &str) -> Vec<String> {
    let Some(x) = read_lossy(&Path::new(dir).join("__Installer").join("installerdata.xml")) else { return vec![] };
    let Ok(d) = roxmltree::Document::parse(&x) else { return vec![] };
    d.descendants().filter(|e| e.tag_name().name().eq_ignore_ascii_case("contentID")).filter_map(|e| e.text()).map(|s| s.trim().to_string()).collect()
}

impl Connector for Ea {
    fn info(&self) -> PlatformInfo {
        info("ea", "EA App", "#ff4747", true, "")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["EA Store", "EA"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "origin2", processes: &["EADesktop.exe"], settle: 8 })
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        for (h, k, _) in uninstall_entries() {
            let g = |n: &str| reg_str(h, &k, n);
            if !g("UninstallString").is_some_and(|u| u.contains("EAInstaller") || u.contains("__Installer")) {
                continue;
            }
            let (Some(title), Some(dir)) = (g("DisplayName"), g("InstallLocation")) else { continue };
            let ids = content_ids(&dir);
            let id = ids.first().cloned().unwrap_or_else(|| norm(&title));
            if out.iter().any(|e| e.id == id) {
                continue;
            }
            out.push(Entry {
                platform: "ea".into(),
                id,
                title,
                owned: true,
                installed: true,
                install_dir: Some(dir),
                size: dir_size_hint(g("EstimatedSize")),
                extra: json!({"offers": ids}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(s) = ctx.db.secret("ea") else { return Ok(None) };
        let r = send(ctx.http.post(GRAPH).bearer_auth(s.s("/token")).json(&json!({"query": QUERY})))?;
        if r.status() == 401 || r.status() == 403 {
            return Err(AuthExpired.into());
        }
        let v: Value = fine(r)?.json()?;
        if v.at("/data/me").is_null() {
            return Err(AuthExpired.into());
        }
        let Some(items) = v.at("/data/me/ownedGameProducts/items").as_array() else { bail!("EA: {}", v.s("/errors/0/message")) };
        let mut out: Vec<Entry> = vec![];
        for i in items {
            let title = i.s("/product/name");
            let kind = i.s("/product/baseItem/gameType");
            if title.is_empty() || (!kind.is_empty() && kind != "BASE_GAME") || out.iter().any(|e| norm(&e.title) == norm(&title)) {
                continue;
            }
            let offer = i.s("/originOfferId");
            let how = i.arr("/product/gameProductUser/ownershipMethods");
            let pass = !how.is_empty() && how.iter().all(|m| m.as_str().is_some_and(|m| m.contains("VAULT")));
            out.push(Entry {
                platform: "ea".into(),
                id: offer.clone(),
                title,
                owned: true,
                extra: json!({"offers": [&offer], "offer": offer, "slug": i.at("/product/gameSlug"), "pass": pass}),
                ..Default::default()
            });
        }
        let t = times(ctx, &s.s("/token"), &out);
        add_times(ctx, "ea", &mut out, t, |e| e.extra.s("/slug"))?;
        if let Ok(p) = player(ctx, &s.s("/token")) {
            add_progress(ctx, "ea", &mut out, |e| {
                let l = trophies(ctx, &s.s("/token"), &p, e)?;
                Ok(progress(
                    &l.iter()
                        .map(|a| (a["awardCount"].as_i64() > Some(0), iso(&a.s("/date")).filter(|_| a["awardCount"].as_i64() > Some(0))))
                        .collect::<Vec<_>>(),
                ))
            })?
        }
        Ok(Some(out))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let tok = ctx.db.secret("ea").ok_or(AuthExpired)?.s("/token");
        Ok(json!({"name": ask(ctx, &tok, "query{me{player{psd displayName}}}", json!({}))?.at("/me/player/displayName")}))
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        let Some(s) = ctx.db.secret("ea") else { return Ok(None) };
        let v = ask(ctx, &s.s("/token"), FRIENDS, json!({}))?;
        if v["me"].is_null() {
            return Err(AuthExpired.into());
        }
        let Some(l) = v.at("/me/friends/items").as_array() else { bail!("EA hat keine Freundesliste geschickt") };
        let name = |p: &Value| [p.s("/displayName"), p.s("/uniqueName"), p.s("/nickname")].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        Ok(Some(
            l.iter()
                .map(|f| &f["player"])
                .map(|p| Friend { id: p.s("/pd"), name: name(p), avatar: Some(p.s("/avatar/medium/path")).filter(|u| !u.is_empty()), ..Default::default() })
                .collect(),
        ))
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        let tok = ctx.db.secret("ea").ok_or(AuthExpired)?.s("/token");
        Ok(trophies(ctx, &tok, &player(ctx, &tok)?, e)?
            .iter()
            .map(|a| json!({"name": a["name"], "desc": a["description"], "got": a["awardCount"].as_i64() > Some(0), "at": iso(&a.s("/date")), "hidden": false}))
            .collect())
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("ea", START, &["accounts.ea.com", "www.ea.com"], DRIVER)
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        ctx.db.set_secret("ea", p)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let ids: Vec<&str> = e.extra.arr("/offers").iter().filter_map(|v| v.as_str()).collect();
        let ids = if ids.is_empty() { e.id.clone() } else { ids.join(",") };
        Ok(match a {
            Action::Play | Action::Install => Launch::uri(format!("origin2://game/launch?offerIds={ids}")),
            Action::Uninstall => uninstall_via_windows(),
            Action::Store => Launch::uri(match e.extra.s("/slug") {
                s if s.is_empty() => "https://www.ea.com/games/library".into(),
                s => format!("https://www.ea.com/games/{s}"),
            }),
        })
    }
}
