use super::*;
use crate::{
    http::{enc, json, json_unless, peek, AuthExpired, J},
    sys::*,
};
use serde_json::json;
use std::path::Path;
use yaml_rust2::{Yaml, YamlLoader};

pub struct Ubisoft;

const APP: &str = "f68a4bb5-608a-4ff2-8123-be8ef797e0a6";
const START: &str = "https://connect.ubisoft.com/login?appId=f68a4bb5-608a-4ff2-8123-be8ef797e0a6&genomeId=954e66a0-be1b-4aa0-9690-fb75201e4e9e&nextUrl=https%3A%2F%2Fconnect.ubisoft.com%2F";
const API: &str = "https://public-ubiservices.ubi.com";
const DRIVER: &str = r#"
const get=k=>{try{return JSON.parse(localStorage.getItem(k))}catch{return null}};
clearInterval(window.__ubi);
let n=0;
window.__ubi=setInterval(()=>{
  const d=get('PRODloginData');
  if(!d||!d.ticket||!d.sessionId||!d.userId||(d.expiration&&Date.parse(d.expiration)<Date.now())) return;
  const r=(get('PRODrememberMe')||{}).rememberMeTicket||d.rememberMeTicket;
  if(!r&&++n<6) return;
  clearInterval(window.__ubi);
  PF.done({ticket:d.ticket,sessionId:d.sessionId,userId:d.userId,rememberMeTicket:r,expiration:d.expiration});
},500);
"#;
const GAMES: &str = "query AllGames{viewer{ownedGames:games(filterBy:{isOwned:true}){nodes{spaceId name viewer{meta{ownedPlatformGroups{type}}}}}}}";

fn keep(ctx: &Ctx, v: &Value, old: &Value) -> Result<Value> {
    let until = iso(&v.s("/expiration")).map_or(now() + 3600, |t| t + iso(&v.s("/serverTime")).map_or(0, |s| now() - s));
    let remember = [v.s("/rememberMeTicket"), old.s("/remember")].into_iter().find(|s| !s.is_empty());
    let s = json!({"ticket": v["ticket"], "session": v["sessionId"], "user": v["userId"], "remember": remember, "until": until - 120});
    if old.is_null() {
        ctx.db.set_secret("ubisoft", &s)?
    } else {
        ctx.db.renew_secret("ubisoft", &s)?
    }
    Ok(s)
}
fn access(ctx: &Ctx) -> Result<Option<Value>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = ctx.db.secret("ubisoft") else { return Ok(None) };
    if s["until"].as_i64().unwrap_or(0) > now() {
        return Ok(Some(s));
    }
    let remember = s.s("/remember");
    if remember.is_empty() {
        return Err(AuthExpired.into());
    }
    let r = ctx.http.post(&format!("{API}/v3/profiles/sessions")).header("Ubi-AppId", APP).header("Authorization", format!("rm_v1 t={remember}"));
    let v = json_unless(r.header("Origin", "https://connect.ubisoft.com").json(&json!({"rememberMe": true})), &[400, 401, 403])?;
    match v {
        Some(v) if !v.s("/ticket").is_empty() => keep(ctx, &v, &s).map(Some),
        _ => Err(AuthExpired.into()),
    }
}
fn signed(r: reqwest::blocking::RequestBuilder, a: &Value) -> reqwest::blocking::RequestBuilder {
    r.header("Ubi-AppId", APP).header("Authorization", format!("Ubi_v1 t={}", a.s("/ticket"))).header("Ubi-SessionId", a.s("/session"))
}

fn account(ctx: &Ctx, a: &Value) -> Result<Vec<(String, String)>> {
    let r = signed(ctx.http.post(&format!("{API}/v1/profiles/me/uplay/graphql")), a);
    let v = json(r.json(&json!({"operationName": "AllGames", "variables": {}, "query": GAMES})))?;
    let Some(l) = v.at("/data/viewer/ownedGames/nodes").as_array() else { bail!("Ubisoft hat keine Spieleliste geschickt") };
    let pc = |g: &Value| {
        g.arr("/viewer/meta/ownedPlatformGroups").iter().flat_map(|p| p.as_array().cloned().unwrap_or_else(|| vec![p.clone()])).any(|p| p.s("/type") == "PC")
    };
    Ok(l.iter().filter(|g| pc(g)).map(|g| (g.s("/spaceId"), g.s("/name"))).filter(|g| !g.0.is_empty() && !g.1.is_empty()).collect())
}

fn minutes(c: &Value) -> u64 {
    let v = c.s("/value").parse::<f64>().unwrap_or(0.0).max(0.0);
    (match c.s("/unit").as_str() {
        "Hours" if v < 100_000.0 => v * 60.0,
        "Minutes" => v,
        "Hours" | "Miliseconds" | "Milliseconds" => v / 60_000.0,
        _ => v / 60.0,
    }) as u64
}
fn played(cards: &[Value]) -> (u64, Option<i64>) {
    let l: Vec<&Value> = cards.iter().filter(|c| c.s("/format") == "LongTimespan").collect();
    let name = |c: &Value| c.s("/displayName").to_lowercase();
    let stat = |c: &Value| c.s("/statName").to_lowercase();
    let total = l
        .iter()
        .find(|c| ["playtime", "time played", "play time", "total play time", "total playtime"].contains(&name(c).as_str()))
        .or_else(|| l.iter().find(|c| ["total", "all", "absolute"].iter().any(|w| name(c).split(' ').any(|x| x == *w) || stat(c).contains(w))));
    let split = [["pvp", "pve"], ["solo", "coop"], ["single", "multi"]];
    let min = match (total, l.as_slice()) {
        (Some(c), _) => minutes(c),
        (None, [a, b]) if split.iter().any(|[x, y]| stat(a).contains(x) && stat(b).contains(y) || stat(a).contains(y) && stat(b).contains(x)) => {
            minutes(a) + minutes(b)
        }
        _ => l.iter().map(|c| minutes(c)).max().unwrap_or(0),
    };
    (min, cards.iter().filter_map(|c| iso(&c.s("/lastModified"))).max().filter(|t| min > 0 && *t > 0))
}
fn times(ctx: &Ctx, a: &Value, list: &[Entry]) -> Result<Times> {
    let on_disk = reg_keys(Hive::Hklm, INSTALLS);
    let ids = |all: bool| list.iter().filter(|e| all || on_disk.contains(&e.id)).map(|e| e.extra.s("/space")).filter(|s| !s.is_empty()).collect::<Vec<_>>();
    ask_times(ctx, "ubisoft", &ids(true), &ids(false), |space| {
        let r = signed(ctx.http.get(&format!("{API}/v1/profiles/{}/statscard?spaceId={space}", a.s("/user"))), a);
        let v = json_unless(r.header("Ubi-RequestedPlatformType", "uplay").header("Ubi-LocaleCode", "en-GB"), &[404, 412])?;
        Ok(played(v.unwrap_or_default().arr("/Statscards")))
    })
}

const INSTALLS: &str = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs";
fn root() -> Option<String> {
    reg_str(Hive::Hklm, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher", "InstallDir")
}

pub fn protobuf(mut b: &[u8]) -> Vec<(u64, u64, &[u8])> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let (x, r) = b.split_first()?;
            *b = r;
            v |= ((*x & 0x7f) as u64) << (7 * i).min(63);
            if x & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut out = vec![];
    while !b.is_empty() {
        let Some(tag) = varint(&mut b) else { break };
        match tag & 7 {
            0 => {
                let Some(v) = varint(&mut b) else { break };
                out.push((tag >> 3, v, &[][..]))
            }
            2 => {
                let Some(n) = varint(&mut b) else { break };
                if n as usize > b.len() {
                    break;
                }
                let (x, r) = b.split_at(n as usize);
                b = r;
                out.push((tag >> 3, 0, x));
            }
            t @ (1 | 5) => {
                let n = if t == 1 { 8 } else { 4 };
                if b.len() < n {
                    break;
                }
                b = &b[n..]
            }
            _ => break,
        }
    }
    out
}

struct Product {
    id: u64,
    install: u64,
    title: String,
    art: Option<String>,
    space: Option<String>,
}

fn products(data: &[u8]) -> Vec<Product> {
    let mut out = vec![];
    for (f, _, msg) in protobuf(data) {
        if f != 1 {
            continue;
        }
        let (mut id, mut install, mut text) = (0, 0, "".into());
        for (n, v, b) in protobuf(msg) {
            match n {
                1 => id = v,
                2 => install = v,
                3 => text = String::from_utf8_lossy(b),
                _ => {}
            }
        }
        let Ok(docs) = YamlLoader::load_from_str(&text) else { continue };
        let Some(d) = docs.first() else { continue };
        let r = &d["root"];
        let truthy = |y: &Yaml| y.as_bool() == Some(true) || y.as_str() == Some("yes");
        if r["start_game"].is_badvalue() || truthy(&r["is_dlc"]) || truthy(&r["is_ulc"]) || !r["third_party_platform"].is_badvalue() {
            continue;
        }
        let loc = |k: &str| d["localizations"]["default"][k].as_str().map(str::to_string);
        let resolve = |s: &str| loc(s).unwrap_or_else(|| s.to_string());
        let mut title = r["name"].as_str().map(resolve).unwrap_or_default();
        if title.is_empty() || matches!(title.as_str(), "l1" | "NAME" | "GAMENAME") {
            title = r["installer"]["game_identifier"].as_str().unwrap_or("").to_string()
        }
        if title.is_empty() {
            continue;
        }
        let art = r["thumb_image"]
            .as_str()
            .map(resolve)
            .filter(|s| s.contains('.'))
            .map(|s| format!("https://ubistatic3-a.akamaihd.net/orbit/uplay_launcher_3_0/assets/{s}"));
        out.push(Product { id, install: if install == 0 { id } else { install }, title, art, space: r["space_id"].as_str().map(str::to_string) });
    }
    out
}
fn cached() -> Vec<Product> {
    root().and_then(|r| std::fs::read(Path::new(&r).join("cache").join("configuration").join("configurations")).ok()).map(|b| products(&b)).unwrap_or_default()
}

impl Connector for Ubisoft {
    fn info(&self) -> PlatformInfo {
        info(
            "ubisoft",
            "Ubisoft Connect",
            "#4c8dff",
            true,
            "Spiele kommen auch ohne Anmeldung aus dem Client. Mit Konto kommen die Spielzeiten dazu, dabei „Angemeldet bleiben“ ankreuzen.",
        )
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Ubisoft Store"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "uplay", processes: &["upc.exe", "UbisoftConnect.exe"], settle: 8 })
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let known = cached();
        let mut out = vec![];
        for id in reg_keys(Hive::Hklm, INSTALLS) {
            let Some(dir) = reg_str(Hive::Hklm, &format!("{INSTALLS}\\{id}"), "InstallDir") else { continue };
            if !Path::new(&dir).is_dir() {
                continue;
            }
            let un = format!(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Uplay Install {id}");
            let title = known
                .iter()
                .find(|p| p.install.to_string() == id)
                .map(|p| p.title.clone())
                .or_else(|| reg_str(Hive::Hklm, &un, "DisplayName"))
                .or_else(|| Path::new(&dir).file_name().map(|s| s.to_string_lossy().to_string()));
            let Some(title) = title else { continue };
            out.push(Entry {
                platform: "ubisoft".into(),
                id,
                title,
                owned: true,
                installed: true,
                install_dir: Some(dir),
                size: dir_size_hint(reg_str(Hive::Hklm, &un, "EstimatedSize")),
                extra: json!({}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let mut out: Vec<Entry> = vec![];
        for p in cached() {
            let id = p.install.to_string();
            if out.iter().any(|e| e.id == id) {
                continue;
            }
            out.push(Entry {
                platform: "ubisoft".into(),
                id,
                title: p.title,
                owned: true,
                hero: p.art,
                extra: json!({"uplay": p.id, "space": p.space}),
                ..Default::default()
            });
        }
        let Some(a) = access(ctx)? else { return Ok(Some(out).filter(|o| !o.is_empty())) };
        let games = account(ctx, &a);
        let t = match games {
            Err(e) if out.is_empty() => return Err(e),
            Err(e) => Err(e),
            Ok(l) => {
                if out.is_empty() {
                    let entry = |(space, title): &(String, String)| Entry {
                        platform: "ubisoft".into(),
                        id: space.clone(),
                        title: title.clone(),
                        owned: true,
                        extra: json!({"space": space}),
                        ..Default::default()
                    };
                    out = l.iter().map(entry).collect()
                }
                for e in out.iter_mut().filter(|e| e.extra["space"].is_null()) {
                    e.extra["space"] = json!(l.iter().find(|g| norm(&g.1) == norm(&e.title)).map(|g| &g.0))
                }
                times(ctx, &a, &out)
            }
        };
        add_times(ctx, "ubisoft", &mut out, t, |e| e.extra.s("/space"))?;
        Ok(Some(out))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let a = access(ctx)?.ok_or(AuthExpired)?;
        let v = json(signed(ctx.http.get(&format!("{API}/v3/profiles/{}", a.s("/user"))), &a))?;
        Ok(json!({"name": v["nameOnPlatform"], "avatar": format!("https://ubisoft-avatars.akamaized.net/{}/default_256_256.png", a.s("/user"))}))
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        let Some(a) = access(ctx)? else { return Ok(None) };
        let get = |path: &str| json_unless(signed(ctx.http.get(&format!("{API}{path}")), &a), &[400, 403, 404]);
        let mut l = known_friends(ctx, "ubisoft", 1800, || {
            let v = match get(&format!("/v3/profiles/{}/friends?locale=en-US", a.s("/user")))? {
                Some(v) if v["friends"].is_array() => v,
                _ => get("/v2/profiles/me/friends")?.unwrap_or_default(),
            };
            let Some(l) = v["friends"].as_array() else { bail!("Ubisoft hat keine Freundesliste geschickt") };
            let first = |f: &Value, k: &[&str]| k.iter().map(|k| f.s(k)).find(|s| !s.is_empty()).unwrap_or_default();
            let real = l.iter().filter(|f| ["", "friends", "accepted"].contains(&first(f, &["/state", "/relationship"]).to_lowercase().as_str()));
            let mut l: Vec<Friend> = real
                .map(|f| Friend {
                    id: first(f, &["/pid", "/profileId", "/friendId", "/userId", "/id"]),
                    name: first(f, &["/nameOnPlatform", "/username", "/name"]),
                    ..Default::default()
                })
                .collect();
            for part in l.chunks_mut(40) {
                let who: Vec<&str> = part.iter().map(|f| f.id.as_str()).collect();
                let v = get(&format!("/v3/profiles?profileIds={}", who.join(","))).ok().flatten().unwrap_or_default();
                for f in part {
                    let Some(p) = v.arr("/profiles").iter().find(|p| p.s("/profileId") == f.id) else { continue };
                    f.alt = p.s("/userId");
                    if f.name.is_empty() {
                        f.name = p.s("/nameOnPlatform")
                    }
                }
            }
            l.retain(|f| !f.name.is_empty());
            l.iter_mut().for_each(|f| f.avatar = Some(format!("https://ubisoft-avatars.akamaized.net/{}/default_146_146.png", f.id)));
            Ok(l)
        })?;
        for part in l.chunks_mut(40) {
            let who = part.iter().map(|f| if f.alt.is_empty() { f.id.as_str() } else { f.alt.as_str() }).collect::<Vec<_>>().join(",");
            let (st, v) = peek(signed(ctx.http.get(&format!("{API}/v1/users/onlineStatuses?UserIds={who}")), &a).header("Ubi-LocaleCode", "en-US"))?;
            mute_status(ctx, "ubisoft", &format!("{st} {}", v.s("/errorCode")));
            for f in part {
                f.state = v.arr("/onlineStatuses").iter().find(|s| [&f.alt, &f.id].contains(&&s.s("/userId"))).and_then(|s| {
                    match s.s("/onlineStatus").to_lowercase().as_str() {
                        "online" => Some("online"),
                        "away" | "dnd" => Some("away"),
                        "offline" => Some("offline"),
                        _ => None,
                    }
                })
            }
        }
        Ok(Some(l))
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("ubisoft", START, &["connect.ubisoft.com"], DRIVER)
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        if p.s("/ticket").is_empty() || p.s("/userId").is_empty() {
            bail!("Ubisoft hat die Anmeldung nicht bestätigt")
        }
        keep(ctx, p, &Value::Null).map(|_| ())
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let numbered = !e.id.is_empty() && e.id.bytes().all(|b| b.is_ascii_digit());
        Ok(Launch::uri(match a {
            Action::Play | Action::Install | Action::Uninstall if !numbered => "uplay://".into(),
            Action::Play => format!("uplay://launch/{}/0", e.id),
            Action::Install => format!("uplay://install/{}", e.id),
            Action::Uninstall => format!("uplay://uninstall/{}", e.id),
            Action::Store => format!("https://store.ubisoft.com/search?q={}", enc(&e.title)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(n: u8, b: &[u8]) -> Vec<u8> {
        let mut v = vec![n << 3 | 2];
        let mut l = b.len();
        loop {
            let x = (l & 0x7f) as u8;
            l >>= 7;
            v.push(if l > 0 { x | 0x80 } else { x });
            if l == 0 {
                break;
            }
        }
        v.extend(b);
        v
    }
    fn game(id: u8, yaml: &str) -> Vec<u8> {
        let mut m = vec![8, id, 16, id];
        m.extend(field(3, yaml.as_bytes()));
        field(1, &m)
    }
    #[test]
    fn spielzeit_der_karten() {
        let c = |f: &str, n: &str, s: &str, u: &str, v: &str| json!({"format": f, "displayName": n, "statName": s, "unit": u, "value": v, "lastModified": "2026-12-01T10:00:00Z"});
        let t = |l: &[Value]| played(l).0;
        assert_eq!(t(&[c("LongTimespan", "Playtime", "p", "Seconds", "7200"), c("LongTimespan", "Longest run", "x", "Seconds", "999999")]), 120);
        assert_eq!(t(&[c("LongTimespan", "PvP", "timePvP", "Seconds", "600"), c("LongTimespan", "PvE", "timePvE", "Seconds", "1200")]), 30);
        assert_eq!(t(&[c("LongTimespan", "Fahrzeit", "a", "Seconds", "600"), c("LongTimespan", "Flugzeit", "b", "Seconds", "1200")]), 20);
        assert_eq!(t(&[c("LongTimespan", "Dauer", "TotalDuration", "Hours", "3600000")]), 60);
        assert_eq!(played(&[c("Number", "Kills", "kills", "", "5")]), (0, None));
        assert!(played(&[c("LongTimespan", "Playtime", "p", "Seconds", "60")]).1.is_some());
    }
    #[test]
    fn konfiguration_wird_gelesen() {
        let mut d = game(46, "root:\n  name: l1\n  start_game:\n    online: {}\nlocalizations:\n  default:\n    l1: Far Cry 3\n");
        d.extend(game(47, "root:\n  name: Zusatz\n  is_dlc: yes\n  start_game: {}\n"));
        d.extend(game(48, "root:\n  name: Nur Steam\n  start_game: {}\n  third_party_platform:\n    name: Steam\n"));
        let p = products(&d);
        assert_eq!(p.iter().map(|p| (p.id, p.title.as_str())).collect::<Vec<_>>(), [(46, "Far Cry 3")]);
        assert!(products(&d[..d.len() - 5]).len() == 1);
        assert!(protobuf(&[0xff; 40]).is_empty());
    }
}
