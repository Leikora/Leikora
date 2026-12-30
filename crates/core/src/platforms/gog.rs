use super::*;
use crate::{
    http::{enc, fine, json, json_unless, send, AuthExpired, J},
    sys::*,
};
use serde_json::json;
use std::path::Path;

pub struct Gog;

const CLIENT: (&str, &str) = ("46899977096215655", "9d85c43b1482497dbbce61f6e4aa173a433796eeae2ca8c5f6129f2dc4de46d9");
const REDIRECT: &str = "https://embed.gog.com/on_login_success?origin=client";
const DRIVER: &str = r#"
if(location.pathname.startsWith('/on_login_success')){
  const c=new URLSearchParams(location.search).get('code'); if(c) PF.done({code:c});
}
"#;

fn auth_url() -> String {
    format!("https://auth.gog.com/auth?client_id={}&redirect_uri={}&response_type=code&layout=client2", CLIENT.0, enc(REDIRECT))
}

fn token(ctx: &Ctx, q: &[(&str, &str)]) -> Result<String> {
    let r = send(ctx.http.get("https://auth.gog.com/token").query(&[("client_id", CLIENT.0), ("client_secret", CLIENT.1)]).query(q))?;
    if refused(&r) {
        return Err(AuthExpired.into());
    }
    let v: Value = fine(r)?.json()?;
    let save = if q.contains(&("grant_type", "refresh_token")) { crate::db::Db::renew_secret } else { crate::db::Db::set_secret };
    save(
        &ctx.db,
        "gog",
        &json!({"access": v["access_token"], "refresh": v["refresh_token"], "until": now() + v["expires_in"].as_i64().unwrap_or(3600) - 120}),
    )?;
    Ok(v.s("/access_token"))
}

pub(super) fn access(ctx: &Ctx) -> Result<Option<String>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = ctx.db.secret("gog") else { return Ok(None) };
    if s["until"].as_i64().unwrap_or(0) > now() {
        return Ok(Some(s.s("/access")));
    }
    token(ctx, &[("grant_type", "refresh_token"), ("refresh_token", &s.s("/refresh"))]).map(Some)
}
fn galaxy() -> Times {
    let mut out = Times::new();
    let Some(c) = env_dir("ProgramData").and_then(|d| super::amazon::ro(&d.join("GOG.com").join("Galaxy").join("storage").join("galaxy-2.0.db"))) else {
        return out;
    };
    let rows = |q: &str| -> rusqlite::Result<Vec<(String, Option<String>)>> {
        Ok(c.prepare(q)?.query_map([], |r| Ok((r.get::<_, String>(0)?.replacen("gog_", "", 1), r.get(1)?)))?.flatten().collect())
    };
    for (id, v) in rows("SELECT releaseKey, CAST(MAX(minutesInGame) AS TEXT) FROM GameTimes WHERE releaseKey LIKE 'gog\\_%' ESCAPE '\\' GROUP BY releaseKey")
        .unwrap_or_default()
    {
        out.entry(id).or_default().0 = v.and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    for (id, v) in rows(
        "SELECT gameReleaseKey, CAST(MAX(lastPlayedDate) AS TEXT) FROM LastPlayedDates WHERE gameReleaseKey LIKE 'gog\\_%' ESCAPE '\\' GROUP BY gameReleaseKey",
    )
    .unwrap_or_default()
    {
        out.entry(id).or_default().1 = v.and_then(|v| v.parse().ok().or_else(|| iso(&v))).filter(|t| *t > 0);
    }
    out
}

fn user(ctx: &Ctx, tok: &str) -> Result<String> {
    let user = json(ctx.http.get("https://embed.gog.com/userData.json").bearer_auth(tok))?.s("/galaxyUserId");
    if user.is_empty() {
        bail!("GOG nennt kein Konto")
    }
    Ok(user)
}
fn stats(ctx: &Ctx, tok: &str) -> Result<Times> {
    let name = json(ctx.http.get("https://embed.gog.com/userData.json").bearer_auth(tok))?.s("/username");
    let mut out = Times::new();
    for page in 1..100 {
        let v = json(
            ctx.http
                .get(&format!("https://www.gog.com/u/{}/games/stats?sort=recent_playtime&order=desc&page={page}", crate::http::enc(&name)))
                .bearer_auth(tok),
        )?;
        for i in v.arr("/_embedded/items") {
            if let Some(s) = i["stats"].as_object().and_then(|s| s.values().next()) {
                out.insert(i.s("/game/id"), (s["playtime"].as_u64().unwrap_or(0), iso(&s.s("/lastSession")).filter(|t| *t > 0)));
            }
        }
        if page >= v["pages"].as_u64().unwrap_or(1) {
            break;
        }
    }
    Ok(out)
}
fn trophies(ctx: &Ctx, tok: &str, user: &str, e: &Entry) -> Result<Vec<Value>> {
    for id in [e.id.clone(), e.extra.s("/client")].iter().filter(|i| !i.is_empty()) {
        let r = ctx.http.get(&format!("https://gameplay.gog.com/clients/{id}/users/{user}/achievements")).bearer_auth(tok).header("X-Gog-Lc", ctx.gog_lang());
        let l = json_unless(r, &[400, 403, 404])?.unwrap_or_default().arr("/items").to_vec();
        if !l.is_empty() {
            return Ok(l);
        }
    }
    Ok(vec![])
}
fn times(ctx: &Ctx, tok: &str, list: &[Entry], fresh: &[Entry]) -> Result<Times> {
    let user = user(ctx, tok)?;
    let ids = |l: &[Entry]| l.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    ask_times(ctx, "gog", &ids(list), &ids(fresh), |id| {
        let v = json_unless(ctx.http.get(&format!("https://gameplay.gog.com/games/{id}/users/{user}/sessions")).bearer_auth(tok), &[404])?;
        Ok((v.unwrap_or_default()["time_sum"].as_u64().unwrap_or(0), None))
    })
}
fn image(u: &str, suffix: &str) -> Option<String> {
    if u.is_empty() {
        return None;
    }
    let u = if u.starts_with("//") { format!("https:{u}") } else { u.to_string() };
    Some(format!("{u}{suffix}"))
}

impl Connector for Gog {
    fn info(&self) -> PlatformInfo {
        info("gog", "GOG", "#b14cff", true, "Startet DRM-freie Spiele direkt, auch ohne Galaxy")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["GOG"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "goggalaxy", processes: &["GalaxyClient.exe"], settle: 6 })
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let times = galaxy();
        let base = r"SOFTWARE\WOW6432Node\GOG.com\Games";
        let mut out = vec![];
        for id in reg_keys(Hive::Hklm, base) {
            let k = format!("{base}\\{id}");
            let g = |n: &str| reg_str(Hive::Hklm, &k, n);
            if g("dependsOn").is_some_and(|d| !d.is_empty()) {
                continue;
            }
            let (Some(title), Some(path)) = (g("gameName"), g("path")) else { continue };
            if !Path::new(&path).is_dir() {
                continue;
            }
            let meta =
                read_lossy(&Path::new(&path).join(format!("goggame-{id}.info"))).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
            let task = Some(&meta).and_then(|v| v.arr("/playTasks").iter().find(|t| t["isPrimary"] == true && t.s("/type") == "FileTask").cloned());
            let (exe, args, cwd) = match task {
                Some(t) => (
                    Some(Path::new(&path).join(t.s("/path")).display().to_string()),
                    t.s("/arguments"),
                    Some(t.s("/workingDir")).filter(|s| !s.is_empty()).map(|w| Path::new(&path).join(w).display().to_string()),
                ),
                None => (g("exe"), g("launchParam").unwrap_or_default(), g("workingDir")),
            };
            let (playtime_min, last_played) = times.get(&id).copied().unwrap_or_default();
            out.push(Entry {
                playtime_min,
                last_played,
                platform: "gog".into(),
                id: id.clone(),
                title,
                owned: true,
                installed: true,
                install_dir: Some(path),
                exe,
                extra: json!({"args": args, "cwd": cwd, "build": meta["buildId"], "client": meta["clientId"]}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn outdated(&self, ctx: &Ctx, l: &[Entry]) -> Result<Option<Vec<Outdated>>> {
        let check = |e: &Entry| -> Option<Outdated> {
            let have = e.extra.s("/build");
            if have.is_empty() {
                return None;
            }
            let v = crate::store::cached(ctx, &format!("gogbuild_{}", e.id), 6 * 3600, || {
                json(ctx.http.get(&format!("https://content-system.gog.com/products/{}/os/windows/builds?generation=2", e.id)))
            })
            .ok()?;
            let live: Vec<&Value> = v.arr("/items").iter().filter(|b| b["branch"].is_null()).collect();
            let new = live.iter().max_by_key(|b| b.s("/date_published"))?;
            (new.s("/build_id") != have && live.iter().any(|b| b.s("/build_id") == have)).then(|| Outdated {
                id: e.id.clone(),
                size: None,
                version: Some(new.s("/version_name")).filter(|v| !v.is_empty()),
                uri: format!("goggalaxy://openGameView/{}", e.id),
            })
        };
        Ok(Some(std::thread::scope(|t| {
            l.chunks(l.len().div_ceil(6).max(1))
                .map(|c| t.spawn(move || c.iter().filter_map(check).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        })))
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let mut out = vec![];
        for page in 1..500 {
            let v = json(ctx.http.get(&format!("https://embed.gog.com/account/getFilteredProducts?mediaType=1&page={page}")).bearer_auth(&tok))?;
            for p in v.arr("/products") {
                if p["isGame"] == false {
                    continue;
                }
                out.push(Entry {
                    platform: "gog".into(),
                    id: p.s("/id"),
                    title: p.s("/title"),
                    owned: true,
                    cover: image(&p.s("/image"), "_glx_vertical_cover.webp"),
                    hero: image(&p.s("/image"), "_product_tile_extended_432x243.webp"),
                    extra: json!({"url": p["url"]}),
                    ..Default::default()
                });
            }
            if page >= v["totalPages"].as_u64().unwrap_or(1) {
                break;
            }
        }
        let local = galaxy();
        for e in &mut out {
            (e.playtime_min, e.last_played) = local.get(&e.id).copied().unwrap_or_default()
        }
        let seen = match stats(ctx, &tok) {
            Ok(s) => s,
            Err(_) => ctx.db.entries()?.into_iter().filter(|e| e.platform == "gog").map(|e| (e.id, (e.playtime_min, e.last_played))).collect(),
        };
        for (id, (min, last)) in seen {
            if let Some(e) = out.iter_mut().find(|e| e.id == id) {
                e.playtime_min = e.playtime_min.max(min);
                e.last_played = e.last_played.max(last)
            }
        }
        let here = self.installed(ctx)?;
        for e in &mut out {
            if let Some(i) = here.iter().find(|i| i.id == e.id) {
                e.extra["client"] = i.extra["client"].clone()
            }
        }
        let t = times(ctx, &tok, &out, &here);
        add_times(ctx, "gog", &mut out, t, |e| e.id.clone())?;
        if let Ok(user) = user(ctx, &tok) {
            add_progress(ctx, "gog", &mut out, |e| {
                let l = trophies(ctx, &tok, &user, e)?;
                Ok(progress(&l.iter().map(|a| (!a["date_unlocked"].is_null(), iso(&a.s("/date_unlocked")))).collect::<Vec<_>>()))
            })?
        }
        Ok(Some(out))
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        Ok(trophies(ctx, &tok, &user(ctx, &tok)?, e)?
            .iter()
            .map(|a| {
                let got = !a["date_unlocked"].is_null();
                json!({"name": a["name"], "desc": a["description"], "icon": a[if got { "image_url_unlocked" } else { "image_url_locked" }], "hidden": a["visible"] == false && !got, "got": got, "at": iso(&a.s("/date_unlocked")), "rare": a["rarity"]})
            })
            .collect())
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let tok = access(ctx)?.ok_or(AuthExpired)?;
        let v = json(ctx.http.get(&format!("https://users.gog.com/users/{}", user(ctx, &tok)?)).bearer_auth(&tok))?;
        Ok(json!({"name": v["username"], "avatar": v.at("/avatar/large"), "since": iso(&v.s("/created_date"))}))
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let mut l = known_friends(ctx, "gog", 1800, || {
            let v = json(ctx.http.get(&format!("https://chat.gog.com/users/{}/friends", user(ctx, &tok)?)).bearer_auth(&tok))?;
            let Some(l) = v["items"].as_array() else { bail!("GOG hat keine Freundesliste geschickt") };
            Ok(l.iter()
                .map(|f| Friend {
                    id: f.s("/user_id"),
                    name: f.s("/username"),
                    avatar: Some(f.s("/images/medium_2x")).filter(|u| !u.is_empty()),
                    ..Default::default()
                })
                .collect())
        })?;
        let mine: Vec<(String, String)> = ctx.db.entries()?.into_iter().map(|e| (e.extra.s("/client"), e.title)).filter(|e| !e.0.is_empty()).collect();
        for part in l.chunks_mut(100) {
            let who = part.iter().map(|f| f.id.as_str()).collect::<Vec<_>>().join(",");
            let r = ctx.http.get(&format!("https://presence.gog.com/statuses?user_id={who}")).bearer_auth(&tok);
            let Some(v) = json_unless(r, &[400, 403, 404])? else { continue };
            for f in part {
                let on: Vec<&Value> = v.arr("/items").iter().filter(|i| i.s("/user_id") == f.id).collect();
                f.state = Some(if on.is_empty() { "offline" } else { "online" });
                f.game = on.iter().find_map(|i| mine.iter().find(|m| m.0 == i.s("/client_id"))).map(|m| m.1.clone())
            }
        }
        Ok(Some(l))
    }
    fn wishlist(&self, ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        let Some(tok) = access(ctx)? else { return Ok(None) };
        let v = json(ctx.http.get("https://embed.gog.com/user/wishlist.json").bearer_auth(&tok))?;
        let ids: Vec<String> = match &v["wishlist"] {
            Value::Object(o) => o.iter().filter(|x| x.1 == true).map(|x| x.0.clone()).collect(),
            Value::Array(_) => vec![],
            _ => return Ok(None),
        };
        let mut out = vec![];
        for part in ids.chunks(50) {
            let r = json(ctx.http.get(&format!("https://api.gog.com/products?ids={}", part.join(","))).bearer_auth(&tok))?;
            for p in r.as_array().into_iter().flatten().filter(|p| !p.s("/title").is_empty()) {
                out.push(json!({"title": p["title"], "gog": p.s("/id"), "gog_url": p.at("/links/product_card"), "image": image(&p.s("/images/logo2x"), "")}));
            }
        }
        Ok(Some(out))
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("gog", &auth_url(), &["embed.gog.com"], DRIVER).map(|l| WebLogin { catch: Some(("embed.gog.com", "code")), ..l })
    }
    fn browser_login(&self, _: &Ctx) -> Option<String> {
        Some(auth_url())
    }
    fn from_text(&self, t: &str) -> Option<Value> {
        Some(json!({"code": url_param(t, "code")?}))
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        token(ctx, &[("grant_type", "authorization_code"), ("code", &p.s("/code")), ("redirect_uri", REDIRECT)]).map(|_| ())
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match a {
            Action::Play => match &e.exe {
                Some(x) if x.to_lowercase().ends_with(".exe") => {
                    Launch::Exe { path: x.clone(), args: split_args(&e.extra.s("/args")), cwd: Some(e.extra.s("/cwd")).filter(|s| !s.is_empty()) }
                }
                _ => Launch::uri(format!("goggalaxy://openGameView/{}", e.id)),
            },
            Action::Install | Action::Uninstall => Launch::uri(format!("goggalaxy://openGameView/{}", e.id)),
            Action::Store => match e.extra.s("/url") {
                u if u.is_empty() => Launch::uri(format!("https://www.gog.com/games?query={}", enc(&e.title))),
                u => Launch::uri(format!("https://www.gog.com{u}")),
            },
        })
    }
    fn store_uri(&self, u: &url::Url) -> Option<String> {
        if !matches!(u.host_str()?, "www.gog.com" | "gog.com") {
            return None;
        }
        Some(format!("goggalaxy://openStoreUrl/https://www.gog.com{}", u.path()))
    }
}

pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut q, mut any) = (vec![], String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => {
                q = !q;
                any = true
            }
            c if c.is_whitespace() && !q => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false
                }
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur)
    }
    out
}
#[test]
fn argumente() {
    assert_eq!(split_args(r#"-a "C:\Mein Spiel\x" -b"#), ["-a", r"C:\Mein Spiel\x", "-b"]);
}
#[test]
fn code_aus_der_adresse() {
    let l = login("gog", REDIRECT, &[], "").map(|l| WebLogin { catch: Some(("amazon.com", "a.code")), ..l }).unwrap();
    let c = |u: &str| l.catch_url(&u.parse().unwrap());
    assert_eq!(c("https://www.amazon.com/?x=1&a.code=AB%2F1").unwrap()["code"], "AB/1");
    assert!(c("https://www.amazon.com/?x=1").is_none() && c("https://boeseamazon.com/?a.code=1").is_none() && c("https://www.amazon.com/?a.code=").is_none());
}
