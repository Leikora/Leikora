use crate::{
    db::Db,
    http::{Http, J},
    model::*,
};
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::sync::Arc;

mod amazon;
mod battlenet;
mod disc;
mod ea;
pub mod emufind;
pub mod emulator;
pub(crate) mod epic;
mod epic_live;
mod gog;
pub(crate) mod humble;
mod itch;
mod lokal;
mod manual;
pub(crate) mod nintendo;
mod playstation;
mod rockstar;
pub(crate) mod steam;
mod ubisoft;
pub(crate) mod wishes;
mod xbox;

pub(crate) use gog::split_args;
pub use steam::cover as steam_cover;
pub(crate) use steam::{boxart as steam_boxart, calendar as steam_calendar, deals as steam_deals, root as steam_root, store_item as steam_item};

pub struct Ctx {
    pub db: Arc<Db>,
    pub http: Arc<Http>,
}
impl Ctx {
    pub fn region(&self) -> (String, String, String) {
        let s: Value = self.db.kv("settings").unwrap_or_default();
        let g = |k: &str| s[k].as_str().filter(|x| !["", "auto"].contains(x)).map(str::to_string);
        let (lang, cc) = (g("lang").filter(|l| crate::lang::known(l)), g("country").filter(|c| crate::world::known(c)));
        let sys = if lang.is_none() || cc.is_none() { crate::lang::system() } else { Default::default() };
        let cc = cc.unwrap_or(sys.1);
        let cur = g("currency").unwrap_or_else(|| crate::world::home(&cc).into());
        (cc, cur, lang.unwrap_or(sys.0))
    }
    pub fn pick(&self, en: &'static str, de: &'static str) -> &'static str {
        crate::lang::say(&self.region().2, en, de)
    }
}

pub struct Outdated {
    pub id: String,
    pub size: Option<u64>,
    pub version: Option<String>,
    pub uri: String,
}

#[derive(Default, Clone, serde::Serialize)]
pub struct Friend {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub state: Option<&'static str>,
    pub game: Option<String>,
    pub seen: Option<i64>,
    #[serde(skip)]
    pub alt: String,
}
pub(crate) const HAS_FRIENDS: [&str; 7] = ["steam", "xbox", "playstation", "epic", "gog", "ea", "ubisoft"];

pub(crate) fn known_friends(ctx: &Ctx, platform: &str, age: i64, ask: impl FnOnce() -> Result<Vec<Friend>>) -> Result<Vec<Friend>> {
    let v = crate::store::cached(ctx, &format!("mates_{platform}_list"), age, || {
        Ok(ask()?.into_iter().filter(|f| !f.id.is_empty()).map(|f| serde_json::json!([f.id, f.name, f.avatar, f.alt])).collect())
    })?;
    let l = v.as_array().into_iter().flatten();
    Ok(l.map(|f| Friend { id: f.s("/0"), name: f.s("/1"), avatar: f[2].as_str().map(str::to_string), alt: f.s("/3"), ..Default::default() }).collect())
}

pub(crate) fn mute_status(ctx: &Ctx, platform: &str, why: &str) {
    ctx.db.cache(&format!("mates_{platform}_why"), &Value::from(why))
}

pub trait Connector: Send + Sync {
    fn info(&self) -> PlatformInfo;

    fn installed(&self, ctx: &Ctx) -> Result<Vec<Entry>>;

    fn owned(&self, _ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        Ok(None)
    }

    fn wishlist(&self, _ctx: &Ctx) -> Result<Option<Vec<Value>>> {
        Ok(None)
    }
    fn me(&self, _ctx: &Ctx) -> Result<Value> {
        Ok(Value::Null)
    }
    fn friends(&self, _ctx: &Ctx) -> Result<Option<Vec<Friend>>> {
        Ok(None)
    }
    fn achievements(&self, _ctx: &Ctx, _e: &Entry) -> Result<Vec<Value>> {
        bail!("Diese Plattform gibt keine Erfolge heraus")
    }
    fn login(&self, _ctx: &Ctx) -> Option<WebLogin> {
        None
    }

    fn finish_login(&self, _ctx: &Ctx, _payload: &Value) -> Result<()> {
        bail!("Keine Anmeldung vorgesehen")
    }

    fn device_start(&self, _ctx: &Ctx) -> Option<Result<Value>> {
        None
    }

    fn device_poll(&self, _ctx: &Ctx, _device: &str) -> Result<Option<Value>> {
        bail!("Nicht vorgesehen")
    }

    fn browser_login(&self, _ctx: &Ctx) -> Option<String> {
        None
    }

    fn from_text(&self, _text: &str) -> Option<Value> {
        None
    }

    fn refresh_by_window(&self) -> bool {
        false
    }
    fn action(&self, ctx: &Ctx, e: &Entry, a: Action) -> Result<Launch>;

    fn outdated(&self, _ctx: &Ctx, _installed: &[Entry]) -> Result<Option<Vec<Outdated>>> {
        Ok(None)
    }
    fn client(&self) -> Option<Client> {
        None
    }

    fn store_uri(&self, _web: &url::Url) -> Option<String> {
        None
    }

    fn shop_names(&self) -> &'static [&'static str] {
        &[]
    }
}

pub fn builtin() -> Vec<Arc<dyn Connector>> {
    vec![
        Arc::new(steam::Steam),
        Arc::new(epic::Epic),
        Arc::new(gog::Gog),
        Arc::new(xbox::Xbox),
        Arc::new(ea::Ea),
        Arc::new(ubisoft::Ubisoft),
        Arc::new(battlenet::BattleNet),
        Arc::new(amazon::Amazon),
        Arc::new(playstation::PlayStation),
        Arc::new(nintendo::Nintendo),
        Arc::new(rockstar::Rockstar),
        Arc::new(itch::Itch),
        Arc::new(humble::Humble),
        Arc::new(lokal::IndieGala),
        Arc::new(lokal::Riot),
        Arc::new(lokal::Hoyo),
        Arc::new(lokal::Wargaming),
        Arc::new(lokal::Paradox),
        Arc::new(lokal::Minecraft),
        Arc::new(emulator::Emulator),
        Arc::new(manual::Manual),
        Arc::new(disc::Disc),
    ]
}

pub fn shown<'a>(ctx: &Ctx, all: impl Iterator<Item = (&'a str, bool)>) -> std::collections::HashSet<String> {
    let all: Vec<_> = all.filter(|x| !["manual", "disc"].contains(&x.0)).collect();
    let on = |id: &str| ctx.db.kv::<bool>(&format!("connected_{id}")).unwrap_or(false);
    let every = ctx.db.kv::<Value>("settings").is_some_and(|s| s["only_linked"] == false) || !all.iter().any(|x| x.1 && on(x.0));
    let have: std::collections::HashSet<String> =
        if every { Default::default() } else { ctx.db.entries().unwrap_or_default().into_iter().map(|e| e.platform).collect() };
    all.iter().filter(|x| every || on(x.0) || (!x.1 || x.0 == "ubisoft") && have.contains(x.0)).map(|x| x.0.to_string()).collect()
}

pub fn library(ctx: &Ctx) -> Result<Vec<Entry>> {
    let set = ctx.db.kv::<Value>("settings").unwrap_or_default();
    let has = |s: &str| set["subs"].as_array().is_some_and(|l| l.iter().any(|x| x == s));
    let all = set["hide_unbought"] == false || has("gamepass");
    let ea = if has("eaplay") { ctx.db.cached(&format!("eaplay_{}_{}", ctx.region().0, ctx.xbox_lang()), i64::MAX) } else { None };
    let in_ea = |t: &str| ea.as_ref().and_then(Value::as_array).is_some_and(|l| l.iter().any(|x| *x == norm(t)));
    let mut l = ctx.db.entries()?;
    l.retain(|e| all || e.installed || e.lent() || e.extra["pass"] != true || has("eaplay") && (e.platform == "ea" || in_ea(&e.title)));
    Ok(l)
}

pub fn hidden_shops(ctx: &Ctx) -> Vec<&'static str> {
    let l: Vec<_> = builtin().into_iter().map(|c| (c.info(), c)).collect();
    let on = shown(ctx, l.iter().map(|x| (x.0.id.as_str(), x.0.login)));
    l.iter()
        .filter(|x| !on.contains(&x.0.id))
        .flat_map(|x| x.1.shop_names().iter().copied())
        .filter(|n| crate::feeds::DEALERS.iter().all(|d| d.1 != *n))
        .collect()
}

pub(crate) type Times = std::collections::HashMap<String, (u64, Option<i64>)>;

pub(crate) fn ask_times(ctx: &Ctx, name: &str, ids: &[String], fresh: &[String], ask: impl Fn(&str) -> Result<(u64, Option<i64>)> + Sync) -> Result<Times> {
    let one = |id: &String| -> Result<(String, (u64, Option<i64>))> {
        let key = format!("time_{name}_{id}");
        if !fresh.contains(id) && ctx.db.cached(&key, 7 * 86400).is_some() {
            return Ok((id.clone(), (0, None)));
        }
        let t = ask(id)?;
        if t.0 == 0 {
            ctx.db.cache(&key, &Value::from(0))
        }
        Ok((id.clone(), t))
    };
    std::thread::scope(|t| {
        let one = &one;
        let jobs: Vec<_> = ids.chunks(ids.len().div_ceil(6).max(1)).map(|c| t.spawn(move || c.iter().map(one).collect::<Result<Vec<_>>>())).collect();
        let mut out = Times::new();
        for j in jobs {
            out.extend(j.join().unwrap_or_else(|_| bail!("Abbruch"))?)
        }
        Ok(out)
    })
}

pub(crate) fn add_times(ctx: &Ctx, platform: &str, list: &mut [Entry], times: Result<Times>, key: impl Fn(&Entry) -> String) -> Result<Option<String>> {
    let old = if times.is_err() { ctx.db.entries()? } else { vec![] };
    for e in list {
        let (min, last) = match &times {
            Ok(t) => t.get(&key(e)).copied(),
            Err(_) => {
                old.iter().find(|o| o.platform == platform && (o.id == e.id || norm(&o.title) == norm(&e.title))).map(|o| (o.playtime_min, o.last_played))
            }
        }
        .unwrap_or_default();
        e.playtime_min = e.playtime_min.max(min);
        e.last_played = e.last_played.max(last);
    }
    let failed = times.err().map(|e| format!("{}: {e:#}", ctx.pick("The playtimes could not be read", "Die Spielzeiten ließen sich nicht lesen")));
    ctx.db.set_kv(&format!("warn_{platform}"), &failed)?;
    Ok(failed)
}

pub(crate) type Progress = (i64, i64, Option<i64>);
pub(crate) fn progress(l: &[(bool, Option<i64>)]) -> Option<Progress> {
    (!l.is_empty()).then(|| (l.iter().filter(|a| a.0).count() as i64, l.len() as i64, l.iter().filter_map(|a| a.1).max()))
}
pub(crate) fn add_progress(ctx: &Ctx, platform: &str, list: &mut [Entry], ask: impl Fn(&Entry) -> Result<Option<Progress>> + Sync) -> Result<()> {
    type Known = std::collections::HashMap<String, (i64, i64, u64, Option<i64>)>;
    let key = format!("ach_{platform}");
    let mut known: Known = ctx.db.kv(&key).unwrap_or_default();
    let todo: Vec<&Entry> = list.iter().filter(|e| e.playtime_min > 0 && known.get(&e.id).is_none_or(|k| k.2 != e.playtime_min)).collect();
    let mut failed = None;
    let got: Vec<_> = std::thread::scope(|t| {
        let ask = &ask;
        let jobs: Vec<_> = todo
            .chunks(todo.len().div_ceil(6).max(1))
            .map(|c| t.spawn(move || c.iter().map(|e| (e.id.clone(), e.playtime_min, ask(e))).collect::<Vec<_>>()))
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    for (id, min, r) in got {
        match r {
            Ok(a) => {
                let (g, all, at) = a.unwrap_or_default();
                known.insert(id, (g, all, min, at));
            }
            Err(e) => failed = Some(e),
        }
    }
    ctx.db.set_kv(&key, &known)?;
    for e in list {
        if let Some((g, all, _, at)) = known.get(&e.id).filter(|k| k.1 > 0) {
            e.extra["ach"] = serde_json::json!([g, all]);
            e.last_played = e.last_played.max(*at)
        }
    }
    let warn = format!("warn_{platform}");
    if let Some(e) = failed.filter(|_| ctx.db.kv::<String>(&warn).is_none()) {
        ctx.db.set_kv(&warn, &format!("{}: {e:#}", ctx.pick("The achievements could not be read", "Die Erfolge ließen sich nicht lesen")))?
    }
    Ok(())
}

pub(crate) fn url_param(text: &str, name: &str) -> Option<String> {
    let u = url::Url::parse(text.trim()).ok()?;
    let v = u.query_pairs().find(|q| q.0 == name).map(|q| q.1.to_string());
    v.filter(|v| !v.is_empty())
}

pub(crate) fn info(id: &str, name: &str, color: &str, login: bool, note: &str) -> PlatformInfo {
    PlatformInfo { id: id.into(), name: name.into(), color: color.into(), login, console: false, note: note.into() }
}
pub(crate) fn login(platform: &str, start: &str, hosts: &[&str], driver: &str) -> Option<WebLogin> {
    Some(WebLogin {
        platform: platform.into(),
        start: start.into(),
        hosts: hosts.iter().map(|s| s.to_string()).collect(),
        driver: driver.into(),
        cookie: None,
        catch: None,
        wait: None,
        form: None,
    })
}

pub(crate) fn refused(r: &reqwest::blocking::Response) -> bool {
    [400, 401, 403].contains(&r.status().as_u16())
}

pub(crate) fn uninstall_via_windows() -> Launch {
    Launch::uri("ms-settings:appsfeatures")
}
pub(crate) fn jwt_claims(t: &str) -> Value {
    use base64::Engine;
    t.split('.')
        .nth(1)
        .and_then(|p| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn iso(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, mi, se) = (n(11, 13).unwrap_or(0), n(14, 16).unwrap_or(0), n(17, 19).unwrap_or(0));
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + se)
}
#[test]
fn iso_zeiten() {
    assert_eq!(iso("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(iso("2026-12-27T11:09:44.480Z"), Some(1798369784));
    assert_eq!(iso("kaputt"), None);
}
