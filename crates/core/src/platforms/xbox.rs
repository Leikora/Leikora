use super::*;
use crate::{
    http::{json, json_unless, AuthExpired, J},
    sys::*,
};
use serde_json::json;
use std::path::Path;

pub struct Xbox;

const CLIENT: &str = "1f907974-e22b-4810-a9de-d9647380c97e";
const SCOPE: &str = "XboxLive.signin offline_access";
const OAUTH: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

fn family(full: &str) -> Option<String> {
    Some(format!("{}_{}", full.split('_').next()?, full.rsplit('_').next()?))
}

struct Manifest {
    name: String,
    app: String,
    exe: Option<String>,
    logo: Option<String>,
    store_id: Option<String>,
}
fn manifest(root: &Path) -> Option<Manifest> {
    let cfg = read_lossy(&root.join("MicrosoftGame.config"))?;
    let doc = roxmltree::Document::parse(&cfg).ok()?;
    let el = |n: &str| doc.descendants().find(|e| e.tag_name().name().eq_ignore_ascii_case(n));
    let vis = el("ShellVisuals");
    let plain = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty() && !s.starts_with("ms-resource"));
    let mut name = vis.and_then(|v| v.attribute("DefaultDisplayName")).and_then(plain);
    let (mut app, mut appx_exe) = (None, None);
    if let Some(x) = read_lossy(&root.join("appxmanifest.xml")).or_else(|| read_lossy(&root.join("AppxManifest.xml"))) {
        if let Ok(d) = roxmltree::Document::parse(&x) {
            if let Some(a) = d.descendants().find(|e| e.tag_name().name() == "Application") {
                app = a.attribute("Id").map(str::to_string);
                appx_exe = a.attribute("Executable").map(str::to_string);
            }
            if name.is_none() {
                name = d.descendants().find(|e| e.tag_name().name() == "DisplayName").and_then(|e| e.text()).and_then(plain)
            }
        }
    }
    let exe = el("Executable");
    Some(Manifest {
        name: name.or_else(|| {
            root.parent()?.file_name().map(|s| s.to_string_lossy().to_string()).filter(|_| root.file_name().is_some_and(|f| f.eq_ignore_ascii_case("Content")))
        })?,
        app: app.or_else(|| exe.and_then(|e| e.attribute("Id")).map(str::to_string)).unwrap_or("Game".into()),
        exe: exe.and_then(|e| e.attribute("Name")).map(str::to_string).or(appx_exe),
        logo: vis.and_then(|v| v.attribute("Square480x480Logo")).map(|l| root.join(l).display().to_string()),
        store_id: el("StoreId").and_then(|e| e.text()).map(str::to_string),
    })
}

fn xtoken(ctx: &Ctx, step: &str, url: &str, relying: &str, props: Value) -> Result<Value> {
    let r = ctx.http.post(url).header("x-xbl-contract-version", "1").json(&json!({"RelyingParty": relying, "TokenType": "JWT", "Properties": props})).send()?;
    let st = r.status().as_u16();
    let v: Value = r.json().unwrap_or_default();
    match (st, v["XErr"].as_i64()) {
        (200, _) if !v.s("/Token").is_empty() => Ok(v),
        (_, Some(2148916233)) => bail!("Dieses Microsoft-Konto hat noch kein Xbox-Profil. Lege auf xbox.com eines an."),
        (_, Some(2148916235)) => bail!("Xbox Live gibt es im Land dieses Kontos nicht"),
        (_, Some(2148916238)) => bail!("Dieses Kinderkonto braucht erst die Freigabe in der Microsoft-Familie"),
        (_, x) => bail!("Xbox lehnt die Anmeldung ab ({step}, Code {st}{})", x.map(|x| format!(", {x}")).unwrap_or_default()),
    }
}
pub(super) fn auth_header(x: &Value) -> String {
    format!("XBL3.0 x={};{}", x.s("/DisplayClaims/xui/0/uhs"), x.s("/Token"))
}
fn oauth(ctx: &Ctx, form: &[(&str, &str)]) -> Result<Value> {
    Ok(crate::http::send(ctx.http.post(&format!("{OAUTH}/token")).form(form))?.json()?)
}

fn ach(a: &Value) -> Value {
    let (got, all, pct) =
        (a["currentAchievements"].as_i64().unwrap_or(0), a["totalAchievements"].as_i64().unwrap_or(0), a["progressPercentage"].as_f64().unwrap_or(0.0));
    if all >= got && all > 0 {
        json!([got, all])
    } else if got > 0 && pct > 0.0 {
        json!([got, ((got as f64 * 100.0 / pct).round() as i64).max(got)])
    } else {
        Value::Null
    }
}

fn times(ctx: &Ctx, x: &Value, xuid: &str, list: &[Entry]) -> Result<Times> {
    let ids: Vec<String> = list.iter().map(|e| e.extra.s("/title_id")).filter(|i| !i.is_empty()).collect();
    let mut out = Times::new();
    for c in ids.chunks(100) {
        let stats: Vec<Value> = c.iter().map(|i| json!({"name": "MinutesPlayed", "titleId": i})).collect();
        let v = json(
            ctx.http
                .post("https://userstats.xboxlive.com/batch")
                .header("x-xbl-contract-version", "2")
                .header("Authorization", auth_header(x))
                .json(&json!({"arrangebyfield": "xuid", "xuids": [xuid], "stats": stats})),
        )?;
        for s in v.arr("/statlistscollection/0/stats") {
            let id = [s.s("/titleid"), s.s("/titleId")].into_iter().find(|i| !i.is_empty()).unwrap_or_default();
            out.insert(id, (s.s("/value").parse::<f64>().unwrap_or(0.0) as u64, None));
        }
    }
    Ok(out)
}
pub(super) fn user(ctx: &Ctx) -> Result<Option<Value>> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = ctx.db.secret("xbox") else { return Ok(None) };
    let t = oauth(ctx, &[("grant_type", "refresh_token"), ("client_id", CLIENT), ("refresh_token", &s.s("/refresh")), ("scope", SCOPE)])?;
    if t.s("/access_token").is_empty() {
        if ["", "invalid_grant", "interaction_required", "expired_token"].contains(&t.s("/error").as_str()) {
            return Err(AuthExpired.into());
        }
        bail!("Microsoft: {}", t.s("/error"))
    }
    if !t.s("/refresh_token").is_empty() {
        ctx.db.renew_secret("xbox", &json!({"refresh": t["refresh_token"]}))?
    }
    drop(one);
    xtoken(
        ctx,
        "Konto",
        "https://user.auth.xboxlive.com/user/authenticate",
        "http://auth.xboxlive.com",
        json!({"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={}", t.s("/access_token"))}),
    )
    .map(Some)
}
pub(super) fn wished(ctx: &Ctx, x: &Value) -> Result<Option<Vec<(String, String)>>> {
    let lo = ctx.xbox_lang();
    let v = json(
        ctx.http
            .get(&format!("https://emerald.xboxservices.com/xboxcomfd/wishlist/default?locale={lo}&details=false"))
            .header("Authorization", auth_header(x))
            .header("X-MS-API-Version", "1.0")
            .header("MS-CV", "LeikoraSync000001.0"),
    )?;
    let Some(l) = v["wishlists"].as_array() else { return Ok(None) };
    let all = l.iter().flat_map(|w| w.arr("/products")).map(|p| (p.s("/productId").to_uppercase(), p.s("/skuId")));
    Ok(Some(all.filter(|p| !p.0.is_empty()).collect()))
}

pub(super) fn xsts(ctx: &Ctx, user: &Value, step: &str, relying: &str) -> Result<Value> {
    xtoken(ctx, step, "https://xsts.auth.xboxlive.com/xsts/authorize", relying, json!({"SandboxId": "RETAIL", "UserTokens": [user["Token"]]}))
}

fn session(ctx: &Ctx) -> Result<Option<Value>> {
    if ctx.db.secret("xbox").is_none() {
        return Ok(None);
    }
    if let Some(mut s) = ctx.db.secret("xbox_session").filter(|s| s["until"].as_i64() > Some(now())) {
        return Ok(Some(s["x"].take()));
    }
    let Some(u) = user(ctx)? else { return Ok(None) };
    let x = xsts(ctx, &u, "Freunde", "http://xboxlive.com")?;
    let until = iso(&x.s("/NotAfter")).unwrap_or(now() + 3600).min(now() + 8 * 3600) - 300;
    ctx.db.set_secret("xbox_session", &json!({"until": until, "x": {"Token": x["Token"], "DisplayClaims": x["DisplayClaims"]}}))?;
    Ok(Some(x))
}
fn friend(p: &Value) -> Friend {
    let running = || p.arr("/presenceDetails").iter().filter(|d| d["IsGame"] == true && d.s("/State") != "Inactive");
    let game = running().find(|d| d["IsPrimary"] == true).or_else(|| running().next()).map(|d| d.s("/PresenceText"));
    Friend {
        id: p.s("/xuid"),
        name: [p.s("/uniqueModernGamertag"), p.s("/gamertag")].into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
        avatar: Some(crate::store::https(p.s("/displayPicRaw"))).filter(|a| !a.is_empty()),
        state: match p.s("/presenceState").as_str() {
            "Online" => Some("online"),
            "Away" => Some("away"),
            "" => None,
            _ => Some("offline"),
        },
        game: game.filter(|g| !g.is_empty() && p.s("/presenceState") != "Offline"),
        seen: iso(&p.s("/lastSeenDateTimeUtc")),
        ..Default::default()
    }
}

fn purchases(ctx: &Ctx, x: &Value, xuid: &str) -> Result<Vec<(String, Option<i64>)>> {
    let mut body = json!({"maxPageSize": 100, "excludeDuplicates": false, "market": ctx.region().0, "validityType": "All",
        "beneficiaries": [{"identityType": "xuid", "identityValue": xuid, "localTicketReference": "leikora"}]});
    let mut out: Vec<(String, Option<i64>)> = vec![];
    for _ in 0..90 {
        let v = json(
            ctx.http
                .post("https://collections.mp.microsoft.com/v7.0/collections/query")
                .header("Authorization", auth_header(x))
                .header("MS-CV", "LeikoraSync000001.0")
                .json(&body),
        )?;
        let Some(items) = v["items"].as_array() else { bail!("Microsoft hat keine Kaufliste geschickt") };
        for i in items {
            let id = i.s("/productId").to_uppercase();
            if id.is_empty()
                || id.starts_with("CFQ7TTC0")
                || i.s("/productKind") != "Game"
                || i.s("/status") != "Active"
                || i["isTrial"] == true
                || i.s("/skuType") == "Trial"
                || i.s("/acquisitionType") == "Recurring"
                || i.arr("/satisfiedByProductIds").iter().any(|p| p.as_str().is_some_and(|p| p.to_uppercase().starts_with("CFQ7TTC0")))
                || out.iter().any(|o| o.0 == id)
            {
                continue;
            }
            out.push((id, iso(&i.s("/acquiredDate")).filter(|t| *t > 0)));
        }
        match v.s("/continuationToken") {
            t if t.is_empty() => return Ok(out),
            t => body["continuationToken"] = json!(t),
        }
    }
    bail!("Die Kaufliste ist zu lang")
}

pub(super) fn catalog(ctx: &Ctx, ids: &[String]) -> Result<Vec<Value>> {
    let (cc, _, l) = ctx.region();
    let lo = if l == "en" { "en-us" } else { "de-de" };
    let mut out = vec![];
    let mut missing = vec![];
    for id in ids {
        match ctx.db.cached(&format!("msp_{id}_{lo}"), 45 * 86400) {
            Some(v) => out.push(v),
            None => missing.push(id.clone()),
        }
    }
    for c in missing.chunks(20) {
        let v = json(ctx.http.get(&format!(
            "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={cc}&languages={lo}&MS-CV=LeikoraSync000001.0",
            c.join(",")
        )))?;
        for p in v.arr("/Products") {
            let l = p.at("/LocalizedProperties/0");
            let img =
                |k: &[&str]| {
                    k.iter()
                        .find_map(|k| l.arr("/Images").iter().find(|i| i.s("/ImagePurpose") == *k).map(|i| i.s("/Uri")))
                        .filter(|u| !u.is_empty())
                        .map(|u| if u.starts_with("//") { format!("https:{u}") } else { u })
                };
            let skus = p.arr("/DisplaySkuAvailabilities");
            let mut names: Vec<String> = skus
                .iter()
                .flat_map(|s| s.arr("/Sku/Properties/Packages"))
                .flat_map(|k| k.arr("/PlatformDependencies"))
                .map(|d| d.s("/PlatformName"))
                .collect();
            if names.is_empty() {
                names = skus
                    .iter()
                    .flat_map(|s| s.arr("/Availabilities"))
                    .flat_map(|a| a.arr("/Conditions/ClientConditions/AllowedPlatforms"))
                    .map(|d| d.s("/PlatformName"))
                    .collect()
            }
            let pc = names.iter().any(|n| n == "Windows.Desktop" || n == "Windows.Universal");
            let addon = p.arr("/MarketProperties").iter().flat_map(|m| m.arr("/RelatedProducts")).any(|r| r.s("/RelationshipType") == "addOnParent");
            let e = json!({"id": p.s("/ProductId").to_uppercase(), "title": l["ProductTitle"], "pfn": p.at("/Properties/PackageFamilyName"), "skip": addon || p.at("/Properties/IsDemo") == true,
                "pc": pc, "xbox": names.iter().any(|n| n == "Windows.Xbox"), "cover": img(&["Poster", "BoxArt"]), "hero": img(&["SuperHeroArt", "TitledHeroArt"])});
            ctx.db.cache(&format!("msp_{}_{lo}", e.s("/id")), &e);
            out.push(e);
        }
    }
    Ok(out)
}

impl Connector for Xbox {
    fn info(&self) -> PlatformInfo {
        info("xbox", "Xbox / Microsoft Store", "#3ddc4a", true, "Zeigt gekaufte und gespielte Titel, auch von der Konsole")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Microsoft Store"]
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        for full in reg_keys(Hive::Hkcu, PACKAGES) {
            let Some(root) = reg_str(Hive::Hkcu, &format!("{PACKAGES}\\{full}"), "PackageRootFolder") else { continue };
            let Some(m) = manifest(Path::new(&root)) else { continue };
            let Some(pfn) = family(&full) else { continue };
            if out.iter().any(|e| e.id == pfn) {
                continue;
            }
            let real = drives().iter().map(|d| d.join("XboxGames").join(&m.name).join("Content")).find(|p| p.is_dir());
            out.push(Entry {
                platform: "xbox".into(),
                id: pfn,
                title: m.name,
                owned: true,
                installed: true,
                exe: m.exe,
                install_dir: Some(real.map(|p| p.display().to_string()).unwrap_or(root)),
                devices: vec!["PC".into()],
                extra: json!({"app": m.app, "store": m.store_id, "logo": m.logo}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(u) = user(ctx)? else { return Ok(None) };
        let xsts = |step: &str, rp: &str| xsts(ctx, &u, step, rp);
        let x = xsts("Profil", "http://xboxlive.com")?;
        let xuid = x.s("/DisplayClaims/xui/0/xid");
        let ask = |what: &str| {
            json(
                ctx.http
                    .get(&format!("https://titlehub.xboxlive.com/users/xuid({xuid})/titles/titlehistory/decoration/{what}"))
                    .header("x-xbl-contract-version", "2")
                    .header("Accept-Language", ctx.xbox_lang())
                    .header("Authorization", auth_header(&x)),
            )
        };
        let v = ask("achievement,detail,image").or_else(|_| ask("detail,image"))?;
        let mut played: Vec<Entry> = v.arr("/titles").iter().filter(|t| t.s("/type") == "Game").map(|t| {
            let devices: Vec<String> = t.arr("/devices").iter().filter_map(|d| d.as_str()).map(|d| match d {
                "XboxSeries" => "Xbox Series X|S", "XboxOne" => "Xbox One", "Xbox360" => "Xbox 360", "Win32" => "PC", x => x
            }.to_string()).collect();
            let pfn = t.s("/pfn");
            let img = |k: &[&str]| k.iter().find_map(|k| t.arr("/images").iter().find(|i| i.s("/type") == *k).map(|i| i.s("/url"))).map(|u| u.replacen("http://", "https://", 1));
            Entry {
                platform: "xbox".into(), id: if pfn.is_empty() { t.s("/titleId") } else { pfn }, title: t.s("/name"), owned: true,
                console: !devices.iter().any(|d| d == "PC"), devices,
                cover: img(&["Poster", "BoxArt"]).or_else(|| Some(t.s("/displayImage").replacen("http://", "https://", 1)).filter(|s| !s.is_empty())),
                hero: img(&["SuperHeroArt", "TitledHeroArt"]), last_played: iso(&t.s("/titleHistory/lastTimePlayed")),
                extra: json!({
                    "title_id": t["titleId"], "history": true, "ach": ach(&t["achievement"]),
                    "score": [t.at("/achievement/currentGamerscore"), t.at("/achievement/totalGamerscore")],
                    "products": t.arr("/detail/availabilities").iter().map(|a| a.s("/ProductId").to_uppercase()).filter(|p| !p.is_empty()).collect::<Vec<_>>()
                }), ..Default::default()
            }
        }).collect();
        let t = times(ctx, &x, &xuid, &played);
        let untimed = add_times(ctx, "xbox", &mut played, t, |e| e.extra.s("/title_id"))?;
        let mut dates: std::collections::HashMap<String, Option<i64>> = Default::default();
        let bought = xsts("Käufe", "http://mp.microsoft.com/").and_then(|m| purchases(ctx, &m, &xuid)).and_then(|l| {
            dates = l.iter().cloned().collect();
            catalog(ctx, &l.into_iter().map(|x| x.0).collect::<Vec<_>>())
        });
        let failed =
            bought.as_ref().err().map(|e| format!("{}: {e:#}", ctx.pick("The list of purchases could not be read", "Die Kaufliste ließ sich nicht lesen")));
        let bought = match bought {
            Ok(b) => b,
            Err(e) if ctx.db.entries()?.iter().any(|x| x.platform == "xbox" && (x.extra["bought"] == true || x.extra["pass"] == true)) => return Err(e),
            Err(_) => vec![],
        };
        ctx.db.set_kv("warn_xbox", &failed.as_ref().or(untimed.as_ref()))?;
        for b in bought {
            let (id, title, pfn) = (b.s("/id"), b.s("/title"), b.s("/pfn"));
            if b["skip"] == true || title.is_empty() {
                continue;
            }
            let hit = played.iter_mut().find(|e| {
                (!pfn.is_empty() && e.id.eq_ignore_ascii_case(&pfn))
                    || e.extra.arr("/products").iter().any(|p| p == id.as_str())
                    || norm(&e.title) == norm(&title)
            });
            if let Some(e) = hit {
                e.extra["bought"] = json!(true);
                e.extra["store"] = json!(id);
                e.extra["since"] = json!(dates.get(&id).copied().flatten());
                if b["pc"] == true && !e.devices.iter().any(|d| d == "PC") {
                    e.devices.push("PC".into());
                    e.console = false
                }
                continue;
            }
            let mut devices = vec![];
            if b["pc"] == true {
                devices.push("PC".to_string())
            }
            if b["xbox"] == true {
                devices.push("Xbox".into())
            }
            played.push(Entry {
                platform: "xbox".into(),
                id: if pfn.is_empty() { id.clone() } else { pfn },
                title,
                owned: true,
                console: b["pc"] != true,
                devices,
                cover: b["cover"].as_str().map(str::to_string),
                hero: b["hero"].as_str().map(str::to_string),
                extra: json!({"store": id, "bought": true, "since": dates.get(&id).copied().flatten()}),
                ..Default::default()
            });
        }
        for e in played.iter_mut().filter(|e| e.extra.arr("/products").iter().any(|p| p.as_str().is_some_and(|p| dates.contains_key(p)))) {
            e.extra["bought"] = json!(true)
        }
        for e in played.iter_mut().filter(|e| failed.is_none() && e.extra["bought"] != true) {
            e.extra["pass"] = json!(true)
        }
        Ok(Some(played))
    }
    fn me(&self, ctx: &Ctx) -> Result<Value> {
        let u = user(ctx)?.ok_or(AuthExpired)?;
        let x = xsts(ctx, &u, "Profil", "http://xboxlive.com")?;
        let v = json(
            ctx.http
                .get("https://profile.xboxlive.com/users/me/profile/settings?settings=Gamertag,GameDisplayPicRaw,Gamerscore")
                .header("x-xbl-contract-version", "2")
                .header("Authorization", auth_header(&x)),
        )?;
        let of = |k: &str| v.arr("/profileUsers/0/settings").iter().find(|s| s.s("/id") == k).map(|s| s.s("/value"));
        Ok(
            json!({"name": of("Gamertag"), "avatar": of("GameDisplayPicRaw").map(|u| u.replacen("http://", "https://", 1)), "score": of("Gamerscore").and_then(|s| s.parse::<i64>().ok())}),
        )
    }
    fn friends(&self, ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        for last in [false, true] {
            let Some(x) = session(ctx)? else { return Ok(None) };
            let r = ctx.http.get("https://peoplehub.xboxlive.com/users/me/people/friends/decoration/detail,presenceDetail");
            let r = r.header("x-xbl-contract-version", "7").header("Accept-Language", ctx.xbox_lang()).header("Authorization", auth_header(&x));
            match json_unless(r, &[401])? {
                Some(v) if v["people"].is_array() => return Ok(Some(v.arr("/people").iter().map(friend).collect())),
                Some(_) => bail!("Xbox hat keine Freundesliste geschickt"),
                None if last => break,
                None => ctx.db.del("secrets", "xbox_session")?,
            }
        }
        Err(AuthExpired.into())
    }
    fn achievements(&self, ctx: &Ctx, e: &Entry) -> Result<Vec<Value>> {
        let (u, title) = (user(ctx)?.ok_or(AuthExpired)?, e.extra.s("/title_id"));
        if title.is_empty() {
            return Ok(vec![]);
        }
        let x = xsts(ctx, &u, "Erfolge", "http://xboxlive.com")?;
        let get = |what: &str, version: &str| {
            json(
                ctx.http
                    .get(&format!("https://achievements.xboxlive.com/users/xuid({})/{what}?titleId={title}&maxItems=1000", x.s("/DisplayClaims/xui/0/xid")))
                    .header("x-xbl-contract-version", version)
                    .header("Accept-Language", ctx.xbox_lang())
                    .header("Authorization", auth_header(&x)),
            )
        };
        let row = |a: &Value, got: bool, icon: Value| {
            let d = [a.s(if got { "/description" } else { "/lockedDescription" }), a.s("/description")].into_iter().find(|d| !d.is_empty());
            let rare = a.at("/rarity/currentPercentage").as_f64().filter(|r| *r > 0.0);
            json!({"name": a["name"], "desc": d, "hidden": a["isSecret"] == true && !got, "got": got, "at": iso(&a.s("/progression/timeUnlocked")).filter(|t| got && *t > 0), "rare": rare, "icon": icon})
        };
        if !e.devices.is_empty() && e.devices.iter().all(|d| d == "Xbox 360") {
            let mine = get("achievements", "1")?;
            let all = get("titleachievements", "1")?;
            let num = title.parse::<u64>().unwrap_or(0);
            return Ok(all
                .arr("/achievements")
                .iter()
                .map(|a| {
                    let got = mine.arr("/achievements").iter().any(|m| m["id"] == a["id"]);
                    row(a, got, json!(format!("https://image-ssl.xboxlive.com/global/t.{num:x}/ach/0/{:x}", a["imageId"].as_u64().unwrap_or(0))))
                })
                .collect());
        }
        Ok(get("achievements", "2")?
            .arr("/achievements")
            .iter()
            .map(|a| row(a, a.s("/progressState") == "Achieved", a.at("/mediaAssets/0/url").clone()))
            .collect())
    }
    fn wishlist(&self, ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        let Some(u) = user(ctx)? else { return Ok(None) };
        let x = xsts(ctx, &u, "Wunschliste", "http://mp.microsoft.com/")?;
        let Some(l) = wished(ctx, &x)? else { return Ok(None) };
        let ids: Vec<String> = l.into_iter().map(|p| p.0).collect();
        Ok(Some(
            catalog(ctx, &ids)?
                .iter()
                .filter(|p| !p.s("/title").is_empty())
                .map(|p| json!({"title": p["title"], "image": p["hero"].as_str().or(p["cover"].as_str())}))
                .collect(),
        ))
    }
    fn device_start(&self, ctx: &Ctx) -> Option<Result<Value>> {
        Some(json(ctx.http.post(&format!("{OAUTH}/devicecode")).form(&[("client_id", CLIENT), ("scope", SCOPE)])).and_then(|v| {
            let uri = v.s("/verification_uri");
            let ok = url::Url::parse(&uri).ok().is_some_and(|u| {
                u.scheme() == "https" && u.host_str().is_some_and(|h| h == "microsoft.com" || h.ends_with(".microsoft.com") || h == "login.live.com")
            });
            if !ok || v.s("/user_code").is_empty() || v.s("/device_code").is_empty() {
                bail!("Microsoft hat keinen Anmeldecode geschickt")
            }
            Ok(json!({
                "code": v["user_code"], "uri": uri, "device": v["device_code"], "interval": v["interval"].as_u64().unwrap_or(5).clamp(2, 30),
                "expires": v["expires_in"].as_u64().unwrap_or(900)
            }))
        }))
    }
    fn device_poll(&self, ctx: &Ctx, device: &str) -> Result<Option<Value>> {
        let v = oauth(ctx, &[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("client_id", CLIENT), ("device_code", device)])?;
        if !v.s("/refresh_token").is_empty() {
            return Ok(Some(json!({"refresh": v["refresh_token"]})));
        }
        match v.s("/error").as_str() {
            "authorization_pending" | "slow_down" => Ok(None),
            "expired_token" | "bad_verification_code" => bail!("Der Code ist abgelaufen. Bitte neu verbinden."),
            "authorization_declined" | "access_denied" => bail!("Die Anmeldung wurde abgelehnt"),
            e => bail!("Microsoft meldet einen Fehler ({e})"),
        }
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        ctx.db.del("secrets", "xbox_session")?;
        ctx.db.set_secret("xbox", p)
    }
    fn action(&self, ctx: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let store = e.extra.s("/store");
        Ok(Launch::uri(match a {
            Action::Play => format!(
                "shell:AppsFolder\\{}!{}",
                e.id,
                match e.extra.s("/app") {
                    a if a.is_empty() => "Game".into(),
                    a => a,
                }
            ),
            Action::Uninstall => return Ok(uninstall_via_windows()),
            _ if !store.is_empty() => format!("ms-windows-store://pdp/?productid={store}"),
            _ if !e.console && e.id.contains('_') => format!("ms-windows-store://pdp/?PFN={}", e.id),
            _ => format!("https://www.xbox.com/{}/search?q={}", ctx.xbox_web(), crate::http::enc(&e.title)),
        }))
    }
    fn store_uri(&self, u: &url::Url) -> Option<String> {
        if !matches!(u.host_str()?, "www.microsoft.com" | "www.xbox.com" | "apps.microsoft.com") {
            return None;
        }
        let id = u
            .path()
            .split('/')
            .map(str::to_uppercase)
            .find(|s| s.len() == 12 && s.starts_with(['9', 'B', 'C']) && s.chars().all(|c| c.is_ascii_alphanumeric()))?;
        Some(format!("ms-windows-store://pdp/?productid={id}"))
    }
}
#[test]
fn paketfamilie() {
    assert_eq!(family("Microsoft.Forza_3.4.5.0_x64__8wekyb3d8bbwe").unwrap(), "Microsoft.Forza_8wekyb3d8bbwe");
}
