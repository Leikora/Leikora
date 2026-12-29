use super::*;
use crate::{
    http::{json, AuthExpired, J},
    sys::*,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Amazon;

const DEVICE: &str = "A2UMVHOX7UP4V7";
const DRIVER: &str = r#"
const c=new URLSearchParams(location.search).get('openid.oa2.authorization_code'); if(c) PF.done({code:c});
"#;

pub fn ro(p: &Path) -> Option<Connection> {
    if !p.is_file() {
        return None;
    }
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let _ = c.busy_timeout(std::time::Duration::from_secs(3));
    Some(c)
}
fn sql() -> Option<std::path::PathBuf> {
    Some(env_dir("LOCALAPPDATA")?.join("Amazon Games").join("Data").join("Games").join("Sql"))
}
fn random<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).ok()?;
    Some(b)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}
fn client_id(serial: &str) -> String {
    hex(format!("{serial}#{DEVICE}").as_bytes()).to_lowercase()
}

fn auth_url(ctx: &Ctx) -> Option<String> {
    let (serial, verifier) = (hex(&random::<16>()?), URL_SAFE_NO_PAD.encode(random::<32>()?));
    ctx.db.set_secret("amazon_login", &json!({"serial": serial, "verifier": verifier})).ok()?;
    let (id, challenge) = (format!("device:{}", client_id(&serial)), URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())));
    let sel = "http://specs.openid.net/auth/2.0/identifier_select";
    url::Url::parse_with_params(
        "https://www.amazon.com/ap/signin",
        [
            ("openid.ns", "http://specs.openid.net/auth/2.0"),
            ("openid.claimed_id", sel),
            ("openid.identity", sel),
            ("openid.mode", "checkid_setup"),
            ("openid.oa2.scope", "device_auth_access"),
            ("openid.ns.oa2", "http://www.amazon.com/ap/ext/oauth/2"),
            ("openid.oa2.response_type", "code"),
            ("openid.oa2.code_challenge_method", "S256"),
            ("openid.oa2.client_id", &id),
            ("language", "de_DE"),
            ("marketPlaceId", "ATVPDKIKX0DER"),
            ("openid.return_to", "https://www.amazon.com"),
            ("openid.pape.max_auth_age", "0"),
            ("openid.assoc_handle", "amzn_sonic_games_launcher"),
            ("pageId", "amzn_sonic_games_launcher"),
            ("openid.oa2.code_challenge", &challenge),
        ],
    )
    .ok()
    .map(String::from)
}

fn tidy(t: &str) -> String {
    match t.rfind(" (") {
        Some(i) if ["(USK", "(Unbewertet", "(PEGI"].iter().any(|k| t[i + 1..].starts_with(k)) => t[..i].to_string(),
        _ => t.to_string(),
    }
}

impl Connector for Amazon {
    fn info(&self) -> PlatformInfo {
        info("amazon", "Amazon Games", "#ff9d2e", true, "")
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "amazon-games", processes: &["Amazon Games UI.exe", "Amazon Games.exe"], settle: 6 })
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(c) = sql().and_then(|d| ro(&d.join("GameInstallInfo.sqlite"))) else { return Ok(vec![]) };
        let mut s = c.prepare("SELECT Id, ProductTitle, InstallDirectory FROM DbSet WHERE Installed = 1")?;
        let v = s
            .query_map([], |r| {
                Ok(Entry {
                    platform: "amazon".into(),
                    id: r.get(0)?,
                    title: tidy(&r.get::<_, Option<String>>(1)?.unwrap_or_default()),
                    install_dir: r.get(2)?,
                    owned: true,
                    installed: true,
                    extra: json!({}),
                    ..Default::default()
                })
            })?
            .flatten()
            .filter(|e: &Entry| e.install_dir.as_deref().is_some_and(|d| Path::new(d).is_dir()))
            .collect();
        Ok(v)
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(mut s) = ctx.db.secret("amazon") else { return Ok(None) };
        if s["until"].as_i64().unwrap_or(0) <= now() {
            let r = ctx
                .http
                .post("https://api.amazon.com/auth/token")
                .json(&json!({
                    "source_token": s["refresh"], "source_token_type": "refresh_token", "requested_token_type": "access_token",
                    "app_name": "AGSLauncher for Windows", "app_version": "1.0.0"
                }))
                .send()
                .map_err(|e| e.without_url())?;
            if r.status().is_client_error() {
                return Err(AuthExpired.into());
            }
            let v: Value = crate::http::fine(r)?.json()?;
            s["access"] = v["access_token"].clone();
            s["until"] = json!(now() + v.s("/expires_in").parse::<i64>().unwrap_or(3600) - 120);
            ctx.db.set_secret("amazon", &s)?;
        }
        let hash = hex(&Sha256::digest(s.s("/serial").as_bytes()));
        let (mut out, mut next): (Vec<Entry>, Value) = (vec![], Value::Null);
        for _ in 0..200 {
            let v = json(
                ctx.http
                    .post("https://gaming.amazon.com/api/distribution/entitlements")
                    .header("X-Amz-Target", "com.amazon.animusdistributionservice.entitlement.AnimusEntitlementsService.GetEntitlements")
                    .header("x-amzn-token", s.s("/access"))
                    .header("User-Agent", "com.amazon.agslauncher.win/3.0.9202.1")
                    .header("Content-Encoding", "amz-1.0")
                    .json(&json!({
                        "Operation": "GetEntitlements", "clientId": "Sonic", "syncPoint": null, "nextToken": next, "maxResults": 50, "productIdFilter": null,
                        "keyId": "d5dc8b8b-86c8-4fc4-ae93-18c0def5314d", "hardwareHash": hash
                    })),
            )?;
            for e in v.arr("/entitlements") {
                let (id, title) = (e.s("/product/id"), tidy(&e.s("/product/title")));
                if id.is_empty() || title.is_empty() || e.s("/product/productLine") == "Twitch:FuelEntitlement" || out.iter().any(|x| x.id == id) {
                    continue;
                }
                let img = |p: &str| Some(e.s(&format!("/product/productDetail/{p}"))).filter(|u| u.starts_with("https://"));
                let d = e.at("/product/productDetail/details");
                if d.is_object() {
                    let one = |k: &str| Some(d.s(k)).filter(|s| !s.is_empty()).map(|s| [s]);
                    let shots: Vec<Value> = d.arr("/screenshots").iter().filter(|s| s.is_string()).map(|s| json!({"thumb": s, "full": s})).collect();
                    ctx.db.cache(
                        &format!("info_amazon_{id}"),
                        &json!({"title": title, "source": "Amazon Games", "image": img("details/backgroundUrl1").or(img("iconUrl")), "background": img("details/backgroundUrl1"), "short": d["shortDescription"],
                            "shots": shots, "videos": [], "genres": d.arr("/genres"), "features": d.arr("/gameModes"), "developers": one("/developer"), "publishers": one("/publisher"), "release": d.s("/releaseDate").get(..10)}),
                    );
                }
                out.push(Entry {
                    platform: "amazon".into(),
                    id,
                    title,
                    owned: true,
                    cover: img("iconUrl"),
                    hero: img("details/backgroundUrl1").or(img("details/backgroundUrl2")),
                    extra: json!({"since": crate::purchases::when(&e["entitlementDateFromEpoch"])}),
                    ..Default::default()
                });
            }
            next = v["nextToken"].clone();
            if next.as_str().is_none_or(str::is_empty) {
                break;
            }
        }
        Ok(Some(out))
    }
    fn login(&self, ctx: &Ctx) -> Option<WebLogin> {
        login("amazon", &auth_url(ctx)?, &["www.amazon.com", "amazon.com"], DRIVER)
            .map(|l| WebLogin { catch: Some(("amazon.com", "openid.oa2.authorization_code")), ..l })
    }
    fn browser_login(&self, ctx: &Ctx) -> Option<String> {
        auth_url(ctx)
    }
    fn from_text(&self, t: &str) -> Option<Value> {
        Some(json!({"code": url_param(t, "openid.oa2.authorization_code")?}))
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        let Some(l) = ctx.db.secret("amazon_login") else { bail!("Bitte die Anmeldung neu starten") };
        let serial = l.s("/serial");
        let v = json(ctx.http.post("https://api.amazon.com/auth/register").json(&json!({
            "auth_data": {
                "authorization_code": p["code"], "client_domain": "DeviceLegacy", "client_id": client_id(&serial), "code_algorithm": "SHA-256",
                "code_verifier": l["verifier"], "use_global_authentication": false
            },
            "registration_data": {
                "app_name": "AGSLauncher for Windows", "app_version": "1.0.0", "device_model": "Windows", "device_name": null, "device_serial": serial,
                "device_type": DEVICE, "domain": "Device", "os_version": "10.0.19044.0"
            },
            "requested_extensions": ["customer_info", "device_info"], "requested_token_type": ["bearer", "mac_dms"], "user_context_map": {}})))?;
        let t = v.at("/response/success/tokens/bearer");
        if t.s("/refresh_token").is_empty() {
            bail!("Amazon hat die Anmeldung nicht bestätigt")
        }
        ctx.db.set_secret(
            "amazon",
            &json!({
                "access": t["access_token"], "refresh": t["refresh_token"], "until": now() + t.s("/expires_in").parse::<i64>().unwrap_or(3600) - 120,
                "serial": serial
            }),
        )?;
        ctx.db.del("secrets", "amazon_login")
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match a {
            Action::Play | Action::Install => Launch::uri(format!("amazon-games://play/{}", e.id)),
            Action::Uninstall => uninstall_via_windows(),
            Action::Store => Launch::uri("https://luna.amazon.de/claims/home"),
        })
    }
}
#[test]
fn namen() {
    assert_eq!(tidy("Star Wars: KotOR (USK 12)"), "Star Wars: KotOR");
    assert_eq!(tidy("Prey (2017)"), "Prey (2017)");
}
