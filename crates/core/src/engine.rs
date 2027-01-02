use crate::{
    art, browse, calendar,
    db::Db,
    extras, gamesdb,
    http::*,
    model::*,
    personal,
    platforms::{self, Connector, Ctx},
    profile, purchases, radar, report, reviews, series, shows, store, sys, updates,
};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
mod mates;
mod moments;
mod play;
mod shops;
mod tasks;
mod wishes;
mod words;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

pub trait Host: Send + Sync {
    fn emit(&self, event: &str, payload: Value);

    fn web_login(&self, flow: &WebLogin, silent: bool) -> Result<Value>;
    fn forget_login(&self, platform: &str);
    fn page_post(&self, _start: &str, _path: &str, _bodies: &[Value]) -> Result<Vec<(u16, String)>> {
        bail!("Kein Fenster")
    }
    fn notify(&self, title: &str, text: &str);
}

pub struct Engine {
    pub ctx: Ctx,
    pub dir: PathBuf,
    host: Arc<dyn Host>,
    conns: Vec<Arc<dyn Connector>>,
    running: Mutex<HashMap<String, (i64, bool)>>,
    clients: Mutex<Vec<play::Started>>,
    renewed: Mutex<HashMap<String, (i64, bool)>>,
    syncing: Mutex<std::collections::HashSet<String>>,
    shots: Mutex<(i64, HashMap<String, PathBuf>, Value)>,
    art: art::Art,
    discord: Mutex<Option<crate::discord::Pipe>>,
    shelf: Mutex<Option<(u64, i64, Arc<Value>)>>,
}

struct Busy<'a>(&'a Mutex<HashSet<String>>, String);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}

fn texts(a: &Value, at: &str) -> Vec<String> {
    a.arr(at).iter().filter_map(|i| i.as_str().map(str::to_string)).collect()
}
fn arg(a: &Value, k: &str) -> Result<String> {
    a[k].as_str().map(str::to_string).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("Angabe „{k}“ fehlt"))
}

impl Engine {
    pub fn new(dir: PathBuf, host: Arc<dyn Host>, mock: Option<String>) -> Result<Arc<Self>> {
        std::fs::create_dir_all(&dir)?;
        let db = Arc::new(Db::open(&dir.join("bibliothek.db"))?);
        purchases::migrate(&db)?;
        db.prune_cache();
        let conns = platforms::builtin();
        let known: HashSet<String> = conns.iter().map(|c| c.info().id).collect();
        for id in db.entries()?.into_iter().map(|e| e.platform).filter(|p| !known.contains(p)).collect::<HashSet<_>>() {
            let _ = db.replace_platform(&id, &[]);
        }
        db.drop_tokens();
        for (id, field) in [("xbox", "/refresh"), ("nintendo", "/session")] {
            if db.secret(id).is_some_and(|s| s.s(field).is_empty()) {
                for (t, k) in [("secrets", id.to_string()), ("kv", format!("connected_{id}")), ("kv", format!("sync_{id}"))] {
                    let _ = db.del(t, &k);
                }
            }
        }
        let http = Http::new(mock)?;
        let web = host.clone();
        let _ = http.page.set(Box::new(move |start, path, bodies| web.page_post(start, path, bodies)));
        let e = Arc::new(Self {
            art: art::Art::new(&dir),
            ctx: Ctx { db, http: Arc::new(http) },
            dir,
            host,
            conns,
            running: Mutex::default(),
            clients: Mutex::default(),
            renewed: Mutex::default(),
            syncing: Mutex::default(),
            shots: Mutex::default(),
            discord: Mutex::default(),
            shelf: Mutex::default(),
        });
        let me = e.clone();
        let check = move || {
            while extras::still_on(&me.ctx) {
                std::thread::sleep(Duration::from_secs(10))
            }
            if me.running.lock().unwrap().is_empty() {
                extras::restore(&me.ctx)
            }
        };
        if extras::still_on(&e.ctx) {
            std::thread::spawn(check);
        } else {
            check()
        }
        Ok(e)
    }

    fn conn(&self, id: &str) -> Result<Arc<dyn Connector>> {
        self.conns.iter().find(|c| c.info().id == id).cloned().ok_or_else(|| anyhow!("Unbekannte Plattform {id}"))
    }
    fn settings(&self) -> Value {
        let mut s = self.saved();
        let (cc, cur, lang) = self.ctx.region();
        let auto = |k: &str| s[k].as_str().is_none_or(|v| ["", "auto"].contains(&v));
        s["auto"] = json!({"lang": auto("lang"), "country": auto("country"), "currency": auto("currency")});
        s["cash"] = browse::SHOPS.iter().filter_map(|p| Some((p.to_string(), json!(self.ctx.cash(p)?)))).collect::<serde_json::Map<_, _>>().into();
        (s["lang"], s["country"], s["currency"]) = (json!(lang), json!(cc), json!(cur));
        s
    }
    pub fn setting(&self, k: &str) -> Value {
        self.settings()[k].clone()
    }
    pub fn keep_autostart(&self) {
        if sys::autostart() {
            let _ = self.ctx.db.set_kv("autostart", &true);
        } else if self.ctx.db.kv("autostart") == Some(true) {
            let _ = sys::set_autostart(true);
        }
    }
    pub fn playing(&self) -> bool {
        !self.running.lock().unwrap().is_empty()
    }
    fn saved(&self) -> Value {
        self.ctx.db.kv("settings").unwrap_or(json!({}))
    }
    fn on(&self, k: &str) -> bool {
        self.saved()[k].as_bool().unwrap_or(true)
    }

    fn busy(&self, id: &str) -> Option<Busy<'_>> {
        self.syncing.lock().unwrap().insert(id.into()).then(|| Busy(&self.syncing, id.into()))
    }
    fn connected(&self, id: &str) -> bool {
        self.ctx.db.kv::<bool>(&format!("connected_{id}")).unwrap_or(false)
    }
    fn renew(&self, id: &str) -> Result<()> {
        let mut last = self.renewed.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, ok)) = last.get(id).filter(|l| l.0 > sys::now() - 60) {
            return if *ok { Ok(()) } else { Err(AuthExpired.into()) };
        }
        if self.syncing.lock().unwrap_or_else(|e| e.into_inner()).contains(&format!("login_{id}")) {
            return Err(AuthExpired.into());
        }
        let c = self.conn(id)?;
        let r = self.host.web_login(&c.login(&self.ctx).context("Keine Anmeldung")?, true).and_then(|p| {
            if p["out"] == true {
                Err(AuthExpired.into())
            } else {
                c.finish_login(&self.ctx, &p)
            }
        });
        last.insert(id.into(), (sys::now(), r.is_ok()));
        r
    }
    fn signed<T>(&self, id: &str, ask: impl Fn() -> Result<T>) -> Result<T> {
        match ask() {
            Err(e) if e.is::<AuthExpired>() && self.connected(id) && self.renew(id).is_ok() => ask(),
            r => r,
        }
    }

    pub fn call(self: &Arc<Self>, m: &str, a: Value) -> Result<Value> {
        if a["kept"] == true && ["browse", "calendar", "freebies", "gems", "store_home", "store_pool"].contains(&m) {
            return Ok(crate::store::from_kept(|| self.dispatch(m, a)).unwrap_or_default());
        }
        self.dispatch(m, a)
            .inspect_err(|e| report::note(&self.dir, &format!("{m}: {e:#}")))
            .map_err(|e| anyhow!(words::speak(&self.ctx.region().2, &format!("{e:#}"))))
    }
    fn dispatch(self: &Arc<Self>, m: &str, a: Value) -> Result<Value> {
        let db = &self.ctx.db;
        Ok(match m {
            "state" => {
                json!({"app": crate::APP_NAME, "version": env!("CARGO_PKG_VERSION"), "settings": self.settings(), "platforms": self.platforms(),
                "running": self.running.lock().unwrap().keys().collect::<Vec<_>>(), "dir": self.dir.display().to_string(), "loose": sys::loose(), "store": sys::packaged().is_some(), "family": {"error": db.kv::<Value>("family_error"), "people": db.kv::<Vec<String>>("steam_family").map(|l| l.len())}, "discord": crate::discord::ready()})
            }
            "words" => json!(crate::lang::table(&self.ctx.region().2)),
            "lands" => crate::world::lands(),
            "rates" => crate::world::rates(&self.ctx)?,
            "library" => {
                let (rev, l) = self.library()?;
                match a["have"].as_i64() {
                    Some(h) if h == rev => json!({"rev": rev}),
                    Some(_) => json!({"rev": rev, "list": *l}),
                    None => (*l).clone(),
                }
            }
            "series" => self.series(&a)?,
            "app_update" => updates::latest(&self.ctx, a["fresh"] == true)?,
            "note_error" => {
                report::note(&self.dir, &format!("Oberfläche: {}", arg(&a, "text")?));
                Value::Null
            }
            "report" => json!(report::build(&self.ctx, &self.dir, &self.platforms(), &self.settings(), &a)),
            "save_report" => self.save_report(&arg(&a, "text")?)?,
            "sync" => {
                let id = arg(&a, "platform")?;
                if a["again"] == true {
                    let mut l = self.syncing.lock().unwrap_or_else(|e| e.into_inner());
                    if l.contains(&id) {
                        l.insert(format!("{id}+"));
                    }
                }
                self.ctx.db.del("kv", &format!("out_{id}"))?;
                self.sync(&id)?;
                let me = self.clone();
                std::thread::spawn(move || {
                    let _ = me.hunt(&json!({}));
                    me.fill_covers();
                    me.fill_facts();
                });
                self.platforms()
            }
            "orders" => json!(purchases::all(db)),
            "order_set" => purchases::set(&self.ctx, &a)?,
            "order_del" => {
                purchases::del(&self.ctx, &arg(&a, "id")?)?;
                Value::Null
            }
            "buy_shops" => json!(purchases::SHOPS),
            "buys" => {
                let shop = arg(&a, "shop")?;
                let name = self.conn(&shop)?.info().name;
                let ask = |silent| self.host.web_login(&purchases::page(&self.ctx, &shop, silent).context("Keine Seite")?, silent);
                if shop == "amazon" {
                    let c = self.conn(&shop)?;
                    let l = self.signed(&shop, || c.owned(&self.ctx))?.ok_or(AuthExpired)?;
                    return purchases::read(&self.ctx, &self.dir, &shop, &name, &purchases::gifts(&l));
                }
                let v = ask(true).unwrap_or(json!({"out": true}));
                purchases::read(&self.ctx, &self.dir, &shop, &name, &if v["out"] == true { ask(false)? } else { v })?
            }
            "buys_put" => {
                if a["codes"].is_array() {
                    purchases::put_codes(&self.ctx, a.arr("/codes"))?
                }
                json!(purchases::put(&self.ctx, &arg(&a, "shop")?, a.arr("/orders"))?)
            }
            "buys_undo" => json!(purchases::undo(&self.ctx, &arg(&a, "shop")?)?),
            "wish_login" => {
                let id = arg(&a, "platform")?;
                let n = self.pull_wishes(&id, self.conn(&id)?.as_ref(), false)?;
                let mut st: Value = db.kv(&format!("sync_{id}")).unwrap_or(json!({"at": sys::now()}));
                (st["wishes"], st["wish_error"], st["wish_login"]) = (json!(n), Value::Null, Value::Null);
                db.set_kv(&format!("sync_{id}"), &st)?;
                self.platforms()
            }
            "login_code" => {
                let v = self.conn(&arg(&a, "platform")?)?.device_start(&self.ctx).context("Hier geht keine Anmeldung mit Code")??;
                self.open_web(&v.s("/uri"))?;
                v
            }
            "login_code_poll" => {
                let id = arg(&a, "platform")?;
                let c = self.conn(&id)?;
                let Some(p) = c.device_poll(&self.ctx, &arg(&a, "device")?)? else { return Ok(json!({"pending": true})) };
                c.finish_login(&self.ctx, &p)?;
                self.linked(&id)?;
                json!({"platforms": self.platforms()})
            }
            "login_browser" => {
                let u = self.conn(&arg(&a, "platform")?)?.browser_login(&self.ctx).context("Hier geht nur das Anmeldefenster")?;
                self.open_web(&u)?;
                Value::Null
            }
            "login" => self.login(&a)?,
            "logout" => self.logout(&a)?,
            "action" => {
                let act: Action = serde_json::from_value(a["action"].clone())?;
                self.act(&arg(&a, "platform")?, &arg(&a, "id")?, act)?
            }
            "meta_many" => self.meta_many(&a)?,
            "meta" => self.call_meta(&arg(&a, "key")?, &a["set"])?,
            "settings" => self.change_settings(&a)?,
            "disc" => self.disc_set(&a)?,
            "mile" => {
                self.tell("mile", &arg(&a, "title")?, &arg(&a, "text")?, json!({"view": "profile"}));
                Value::Null
            }
            "alarm" => self.alarm(&a)?,
            "health" => self.trouble(a["fresh"] == true)?,
            "pads" => json!(sys::pads()),
            "speed" => json!({"memory": sys::own_memory()}),
            "gems" => json!(browse::gems(&self.ctx)?),
            "studios" => json!(crate::studios::all(&self.ctx).iter().map(|s| s["name"].clone()).collect::<Vec<_>>()),
            "studio" => {
                crate::studios::follow(&self.ctx, &arg(&a, "name")?, a["on"] == true)?;
                self.call("studios", json!({}))?
            }
            "studio_page" => self.studio_page()?,
            "manual_add" => self.manual_add(&a)?,
            "notices" => self.change_notices(&a)?,
            "notify_kinds" => {
                let s = self.settings();
                json!(personal::KINDS.iter().map(|k| (k.0, personal::wants(&s, k.0))).collect::<HashMap<_, _>>())
            }
            "keys" => json!(personal::keys(&self.ctx)?),
            "key_give" => {
                personal::give(&self.ctx, &arg(&a, "id")?, a["on"] == true)?;
                json!(personal::keys(&self.ctx)?)
            }
            "hunt" => self.hunt(&a)?,
            "badge" => {
                self.tell("badge", &arg(&a, "title")?, &a.s("/text"), json!({"view": "profile", "arg": "badges"}));
                Value::Null
            }
            "updates" => self.updates()?,
            "update_open" => {
                let u = arg(&a, "uri")?;
                if !["steam://open/", "com.epicgames.launcher://", "goggalaxy://"].iter().any(|p| u.starts_with(p)) {
                    bail!("Unbekannte Adresse")
                }
                sys::open(&u)?;
                Value::Null
            }
            "emulators" => json!({"systems": platforms::emulator::systems(), "list": db.kv::<Value>("emulators").unwrap_or(json!([]))}),
            "emulators_find" => json!(platforms::emufind::search(&db.entries()?, &db.kv::<Vec<Value>>("emulators").unwrap_or_default(), None)),
            "rom_pick" => {
                let mut l: HashMap<String, String> = db.kv("rom_pick").unwrap_or_default();
                l.insert(arg(&a, "id")?, a.s("/edition"));
                db.set_kv("rom_pick", &l)?;
                self.sync("emulator")?;
                Value::Null
            }
            "emulators_set" => self.emulators_set(&a)?,
            "manual_remove" => {
                let id = arg(&a, "id")?;
                let _edit = db.edit();
                let l: Vec<Entry> = db.entries()?.into_iter().filter(|e| e.platform == "manual" && e.id != id).collect();
                db.replace_platform("manual", &l)?;
                Value::Null
            }
            "store_home" => store::home(&self.ctx)?,
            "boxart" => self.boxart(&a)?,
            "playtimes" => reviews::playtimes(&self.ctx, &arg(&a, "title")?, &a.s("/steam"))?,
            "calendar" => calendar::upcoming(&self.ctx)?,
            "shows" => shows::list(&self.ctx, a["fresh"] == true)?,
            "show" => shows::one(&self.ctx, &arg(&a, "id")?, a["shops"] == true)?,
            "show_watch" => {
                shows::watch(&self.ctx, &arg(&a, "id")?, a["on"] == true)?;
                Value::Null
            }
            "browse" => browse::page(&self.ctx, &arg(&a, "shop")?, &a["filter"], a["from"].as_u64().unwrap_or(0).min(200_000), a["aged"] == true)?,
            "pause" => json!(self.ctx.http.pause()),
            "logo" => gamesdb::find(&self.ctx, &arg(&a, "title")?)?.map(|g| g["logo"].clone()).unwrap_or_default(),
            "picture" => store::picture(&self.ctx, &a),
            "heroes" => store::heroes(&self.ctx, &a.s("/steam"), &a.s("/title")),
            "store_detail" => store::detail(&self.ctx, &a)?,
            "prices" => self.tag_offers(store::prices(&self.ctx, &a)?),
            "subscriptions" => {
                json!({
                    "gamepass": store::subscription(&self.ctx, "gamepass").unwrap_or(json!([])),
                    "eaplay": store::subscription(&self.ctx, "eaplay").unwrap_or(json!([]))
                })
            }
            "buy" => {
                let _ = profile::buying(&self.ctx, &a);
                self.buy(&arg(&a, "url")?)?
            }
            "activity" => profile::activity(&self.ctx)?,
            "history" => {
                if a["look"] == true {
                    self.look_back()
                }
                crate::history::told(&self.ctx)
            }
            "tag_names" => profile::tag_names(&self.ctx)?,
            "rarest" => self.signed("steam", || profile::rarest(&self.ctx))?,
            "achievements" => {
                let (p, id) = (arg(&a, "platform")?, arg(&a, "id")?);
                let e = db.entry(&p, &id)?.context("Spiel nicht gefunden")?;
                let c = self.conn(&p)?;
                let mut l = self.signed(&p, || c.achievements(&self.ctx, &e))?;
                l.iter_mut().filter(|x| x["hidden"] == true).for_each(|x| x["desc"] = Value::Null);
                l.sort_by(|a, b| {
                    (a["got"] != true).cmp(&(b["got"] != true)).then(b["rare"].as_f64().unwrap_or(0.0).total_cmp(&a["rare"].as_f64().unwrap_or(0.0)))
                });
                json!(l)
            }
            "manual_edit" => self.manual_edit(&a)?,
            "friends" => self.signed("steam", || profile::friends(&self.ctx))?,
            "players" => profile::players(&self.ctx, &arg(&a, "id")?)?,
            "family_now" => {
                let id = arg(&a, "id")?;
                self.signed("steam", || profile::family_now(&self.ctx, &id))?
            }
            "mates" => self.mates(&a)?,
            "mate_watch" => self.mate_watch(&texts(&a, "/ids"), a["on"] == true)?,
            "mate_link" => self.mate_link(&texts(&a, "/ids"), a["on"] == true)?,
            "mate_open" => self.mate_open(&arg(&a, "platform")?, &arg(&a, "id")?, &a.s("/name"))?,
            "radar" => radar::states(&self.ctx, &texts(&a, "/ids")),
            "dlc" => self.dlc(&arg(&a, "id")?)?,
            "dlc_own" => json!(self.dlc_own(a["ask"] == true)?),
            "round" => {
                let ids = texts(&a, "/ids");
                self.signed("steam", || radar::round(&self.ctx, &ids))?
            }
            "friend_games" => {
                let id = arg(&a, "id")?;
                self.signed("steam", || profile::friend_games(&self.ctx, &id))?
            }
            "replay" => self.signed("steam", || profile::replay(&self.ctx))?,
            "me" => self.signed("steam", || profile::me(&self.ctx))?,
            "accounts" => self.accounts()?,
            "storage" => profile::storage(&self.ctx)?,
            "freebies" => profile::freebies(&self.ctx, a["fresh"] == true)?,
            "save_image" => self.save_image(&a)?,
            "hardware" => extras::hardware(),
            "artwork" => extras::artwork(&self.ctx, &arg(&a, "title")?, &a.s("/steam"), &a.s("/kind"))?,
            "shots" => self.find_shots(a["fresh"] == true)?,
            "shot_open" => {
                let p = self.shot(&arg(&a, "id")?).context("Das Bild gibt es nicht mehr")?;
                let p = if a["folder"] == true { p.parent().map(PathBuf::from).unwrap_or(p) } else { p };
                sys::open(&p.display().to_string())?;
                Value::Null
            }
            "mods" => {
                let k = arg(&a, "key")?;
                let sid = extras::steam_of(&self.ctx, &k, &db.entries()?).unwrap_or_default();
                extras::mods(&self.ctx, &k, &arg(&a, "title")?, &sid)?
            }
            "mods_open" => {
                let l = extras::mod_dirs(&self.ctx, &arg(&a, "key")?)?;
                sys::open(&l.get(a["n"].as_u64().unwrap_or(0) as usize).context("Den Ordner gibt es nicht mehr")?.display().to_string())?;
                Value::Null
            }
            "news" => self.news()?,
            "bundle" => extras::bundle(&self.ctx, &arg(&a, "text")?)?,
            "similar" => extras::similar(&self.ctx, &a.arr("/tags").iter().filter_map(|t| t.as_u64()).collect::<Vec<_>>(), &a.s("/not"))?,
            "diary" => json!(db.diary()?),
            "diary_set" => self.diary_set(&a)?,
            "diary_del" => {
                db.diary_del(a["id"].as_i64().context("Eintrag fehlt")?)?;
                json!(db.diary()?)
            }
            "store_pool" => store::pool(&self.ctx, &arg(&a, "shop")?)?,
            "store_tags" => store::tags_of(&self.ctx, &texts(&a, "/ids")),
            "open_store" => self.open_store(&arg(&a, "platform")?)?,
            "autostart" => {
                if let Some(on) = a["on"].as_bool() {
                    sys::set_autostart(on)?;
                    db.set_kv("autostart", &on)?
                }
                json!(sys::autostart())
            }
            "lists" | "wish_folders" => db.kv(m).unwrap_or(json!([])),
            "lists_set" | "wish_folders_set" => {
                if !a["lists"].is_array() {
                    bail!("Listen fehlen")
                }
                db.set_kv(m.trim_end_matches("_set"), &a["lists"])?;
                a["lists"].clone()
            }
            "image_data" => self.image_data(&a)?,
            "art_ahead" => {
                let l: Vec<Vec<String>> = serde_json::from_value(a["lists"].clone())?;
                let me = self.clone();
                std::thread::spawn(move || me.art.ahead(&me.ctx.http, l));
                Value::Null
            }
            "art_size" => json!(self.art.size()),
            "art_clear" => {
                self.art.trim(Some(0));
                Value::Null
            }
            "open" => {
                self.open_web(&arg(&a, "url")?)?;
                Value::Null
            }
            "wishlist" => json!(db
                .table("wishlist")?
                .into_iter()
                .map(|(k, mut v)| {
                    v["key"] = json!(k);
                    v
                })
                .collect::<Vec<_>>()),
            "wish_set" => self.wish_set(&a)?,
            "wish_del" => self.wish_del(&a)?,
            "wish_find" => self.wish_find(&a)?,
            "wish_push" => self.wish_push(&a)?,
            "wish_check" => json!(self.check_wishlist()?),
            "open_dir" => self.open_dir(&a)?,
            _ => bail!("Unbekannter Aufruf {m}"),
        })
    }

    fn login(&self, a: &Value) -> Result<Value> {
        let id = arg(a, "platform")?;
        let c = self.conn(&id)?;
        let _open = self.busy(&format!("login_{id}"));
        let p = match a["text"].as_str() {
            Some(t) => c
                .from_text(t)
                .context("Darin steckt kein Anmeldecode. Bitte den ganzen Text oder die ganze Adresse kopieren, oder über das eigene Fenster anmelden.")?,
            None => self.host.web_login(&c.login(&self.ctx).context("Diese Plattform braucht keine Anmeldung")?, false)?,
        };
        c.finish_login(&self.ctx, &p)?;
        self.renewed.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        self.linked(&id)?;
        Ok(self.platforms())
    }
    fn linked(&self, id: &str) -> Result<()> {
        self.ctx.db.set_kv(&format!("connected_{id}"), &true)?;
        self.ctx.db.del("kv", &format!("out_{id}"))?;
        self.ctx.db.forget(&format!("mates_{id}"))?;
        let mut l = self.syncing.lock().unwrap();
        if l.contains(id) {
            l.insert(format!("{id}+"));
        }
        Ok(())
    }

    fn logout(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let id = arg(a, "platform")?;
        db.del("secrets", &id)?;
        if self.connected(&id) {
            db.set_kv(&format!("was_{id}"), &true)?;
        }
        db.del("kv", &format!("connected_{id}"))?;
        self.host.forget_login(&id);
        for k in ["warn", "ach", "sync", "told_sync", "out", "read", "docs"] {
            db.del("kv", &format!("{k}_{id}"))?
        }
        db.forget(&format!("who_{id}"))?;
        db.forget(&format!("time_{id}_"))?;
        db.forget(&format!("mates_{id}"))?;
        db.del("secrets", &format!("{id}_session"))?;
        if id == "steam" {
            db.del("kv", "steam_ach")?;
            db.del("kv", "steam_family")?;
            for k in ["who", "mates", "rarest", "steam_own", "steam_own_out", "family_now"] {
                db.del("cache", k)?
            }
            db.forget("replay_")?;
            db.forget("fgames_")?
        }
        let left: Vec<Entry> = db.entries()?.into_iter().filter(|e| e.platform == id && e.installed).collect();
        db.replace_platform(&id, &left)?;
        self.merge_wishes(&id, vec![])?;
        Ok(self.platforms())
    }

    fn manual_add(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let (title, exe) = (arg(a, "title")?, arg(a, "exe")?);
        if !std::path::Path::new(&exe).is_file() {
            bail!("Die Datei gibt es nicht: {exe}")
        }
        let _edit = db.edit();
        let mut l: Vec<Entry> = db.entries()?.into_iter().filter(|e| e.platform == "manual").collect();
        l.push(Entry {
            platform: "manual".into(),
            id: format!("m{}-{}", sys::now(), l.len()),
            title,
            owned: true,
            installed: true,
            install_dir: home_of(&exe),
            exe: Some(exe),
            cover: a["cover"].as_str().filter(|s| s.starts_with("https://")).map(str::to_string),
            extra: json!({"args": a["args"]}),
            ..Default::default()
        });
        db.replace_platform("manual", &l)?;
        Ok(Value::Null)
    }

    fn manual_edit(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let (id, title, exe) = (arg(a, "id")?, arg(a, "title")?, arg(a, "exe")?);
        if !std::path::Path::new(&exe).is_file() {
            bail!("Die Datei gibt es nicht: {exe}")
        }
        let _edit = db.edit();
        let mut l: Vec<Entry> = db.entries()?.into_iter().filter(|e| e.platform == "manual").collect();
        let e = l.iter_mut().find(|e| e.id == id).context("Spiel nicht gefunden")?;
        let (old, new) = (norm(&e.title), norm(&title));
        e.title = title;
        e.install_dir = home_of(&exe);
        e.exe = Some(exe);
        e.cover = a["cover"].as_str().filter(|s| s.starts_with("https://")).map(str::to_string);
        e.extra["args"] = a["args"].clone();
        db.replace_platform("manual", &l)?;
        if old != new {
            let alone = !db.entries()?.iter().any(|e| norm(&e.title) == old);
            db.rename(&old, &new, alone)?;
            if alone {
                let mut lists: Value = db.kv("lists").unwrap_or(json!([]));
                for k in lists.as_array_mut().into_iter().flatten().filter_map(|l| l["keys"].as_array_mut()) {
                    k.iter_mut().filter(|k| **k == old.as_str()).for_each(|k| *k = json!(new));
                    let mut seen = HashSet::new();
                    k.retain(|x| seen.insert(x.to_string()));
                }
                db.set_kv("lists", &lists)?;
                purchases::rename(db, &old, &new)?
            }
        }
        Ok(json!(new))
    }

    fn emulators_set(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let l = a.arr("/list");
        let old: Vec<Value> = db.kv("emulators").unwrap_or_default();
        for e in l.iter().filter(|e| !old.contains(e)) {
            if !std::path::Path::new(&arg(e, "exe")?).is_file() {
                bail!("Den Emulator gibt es nicht: {}", e.s("/exe"))
            }
            if !std::path::Path::new(&arg(e, "dir")?).is_dir() {
                bail!("Den Ordner gibt es nicht: {}", e.s("/dir"))
            }
            if !platforms::emulator::SYSTEMS.iter().any(|s| s.0 == e.s("/system")) {
                bail!("Unbekanntes System")
            }
        }
        db.set_kv("emulators", &l)?;
        self.sync("emulator")?;
        Ok(self.platforms())
    }

    fn boxart(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let all = db.entries()?;
        let ids: Vec<(String, String)> = a
            .arr("/keys")
            .iter()
            .filter_map(|k| k.as_str())
            .take(400)
            .enumerate()
            .filter_map(|(n, k)| {
                let mut es = all.iter().filter(|e| norm(&e.title) == k);
                let first = es.clone().next()?;
                Some((
                    k.to_string(),
                    es.find(|e| e.platform == "steam").map(|e| e.id.clone()).or_else(|| match n {
                        0..20 => store::steam_id(&self.ctx, &first.title),
                        _ => db.cached(&format!("sid_{k}"), 30 * 86400)?.as_str().map(str::to_string),
                    })?,
                ))
            })
            .collect();
        let art = platforms::steam_boxart(&self.ctx, &ids.iter().map(|i| i.1.clone()).collect::<Vec<_>>());
        Ok(json!(ids.into_iter().map(|(k, id)| (k, art[&id].clone())).collect::<HashMap<_, _>>()))
    }

    fn save_report(&self, text: &str) -> Result<Value> {
        let p = sys::shell_folder("Desktop").unwrap_or_else(|| self.dir.clone()).join("Leikora-Fehlerbericht.txt");
        std::fs::write(&p, text.replace("\r\n", "\n").replace('\n', "\r\n"))?;
        Ok(json!(p.display().to_string()))
    }
    fn dlc(&self, id: &str) -> Result<Value> {
        let mut v = radar::dlc(&self.ctx, id)?;
        let own = |age| self.ctx.db.cached("steam_own", age).filter(|_| self.connected("steam"));
        let have: Option<HashSet<String>> = own(30 * 86400).map(|l| l.s("").split('.').map(str::to_string).collect());
        v["known"] = json!(have.is_some());
        v["fresh"] = json!(own(6 * 3600).is_some());
        for o in v["list"].as_array_mut().into_iter().flatten() {
            o["own"] = json!(have.as_ref().is_some_and(|h| h.contains(&o.s("/steam"))))
        }
        Ok(v)
    }
    fn dlc_own(&self, ask: bool) -> Result<bool> {
        let db = &self.ctx.db;
        if !self.connected("steam") {
            return Ok(false);
        }
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if db.cached("steam_own", 6 * 3600).is_some() {
            return Ok(true);
        }
        if !ask && db.cached("steam_own_out", 6 * 3600).is_some() {
            return Ok(false);
        }
        let v = self.host.web_login(&radar::page(!ask).context("Keine Seite")?, !ask);
        let v = if ask { v? } else { v.unwrap_or_default() };
        let l = v.s("/own");
        if l.is_empty() {
            report::note(&self.dir, &format!("Erweiterungen: Steam nennt keine Liste {}", v.s("/err")));
            db.cache("steam_own_out", &json!(true));
            return Ok(false);
        }
        db.cache("steam_own", &json!(l));
        db.del("cache", "steam_own_out")?;
        Ok(true)
    }
    fn series(&self, a: &Value) -> Result<Value> {
        let owned = self.steam_ids()?;
        let ids: Vec<String> = match a["steam"].as_str() {
            Some(i) => vec![i.into()],
            None => owned.iter().filter_map(|o| o.1.clone()).collect(),
        };
        series::list(&self.ctx, &owned, &ids, a["fresh"] == true)
    }

    fn save_image(&self, a: &Value) -> Result<Value> {
        use base64::Engine as _;
        let b = base64::engine::general_purpose::STANDARD.decode(arg(a, "png")?)?;
        if !b.starts_with(b"\x89PNG") || b.len() > 30_000_000 {
            bail!("Kein Bild")
        }
        let dir = sys::shell_folder("My Pictures").unwrap_or_else(|| self.dir.clone()).join("Leikora");
        std::fs::create_dir_all(&dir)?;
        let name: String = arg(a, "name")?.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
        std::fs::write(dir.join(format!("{name}.png")), b)?;
        if a["show"] == true {
            sys::open(&dir.display().to_string())?;
        }
        Ok(json!(dir.join(format!("{name}.png")).display().to_string()))
    }

    fn news(&self) -> Result<Value> {
        let db = &self.ctx.db;
        let es = db.entries()?;
        let mut seen = HashSet::new();
        let l: Vec<_> = es
            .iter()
            .filter(|e| e.installed && !e.console)
            .filter_map(|e| {
                let k = norm(&e.title);
                if !seen.insert(k.clone()) {
                    return None;
                }
                Some((k.clone(), e.title.clone(), extras::steam_of(&self.ctx, &k, &es)?))
            })
            .take(80)
            .collect();
        extras::news(&self.ctx, &l)
    }

    fn image_data(&self, a: &Value) -> Result<Value> {
        let u = arg(a, "url")?;
        if !u.starts_with("https://") {
            bail!("Nur sichere Adressen")
        }
        let (t, b) = self.art(&u).context("Kein Bild")?;
        use base64::Engine as _;
        Ok(json!(format!("data:{t};base64,{}", base64::engine::general_purpose::STANDARD.encode(b))))
    }

    fn wish_set(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let k = norm(&arg(a, "title")?);
        let _edit = db.edit();
        let mut v = db.row("wishlist", &k)?.unwrap_or(json!({"added": sys::now()}));
        for n in ["title", "steam", "gog", "gog_url", "epic", "image", "target", "also"] {
            if a.get(n).is_some() {
                v[n] = a[n].clone()
            }
        }
        if a["also"].is_array() {
            v["also_at"] = json!(a["also_at"].as_i64().unwrap_or(sys::now()))
        }
        if a.get("target").is_some() {
            v["notified"] = Value::Null
        } else {
            v["own"] = json!(true);
            let mut h = self.hidden_wishes();
            if h.remove(&k) {
                db.set_kv("wish_hidden", &h)?
            }
        }
        db.put("wishlist", &k, &v)?;
        Ok(Value::Null)
    }

    fn wish_del(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let k = arg(a, "key")?;
        let _edit = db.edit();
        if db.row("wishlist", &k)?.is_some_and(|w| !w.arr("/from").is_empty()) {
            let mut h = self.hidden_wishes();
            h.insert(k.clone());
            db.set_kv("wish_hidden", &h)?
        }
        let mut folders: Value = db.kv("wish_folders").unwrap_or(json!([]));
        for l in folders.as_array_mut().into_iter().flatten().filter_map(|f| f["keys"].as_array_mut()) {
            l.retain(|x| *x != k)
        }
        db.set_kv("wish_folders", &folders)?;
        db.del("wishlist", &k)?;
        Ok(Value::Null)
    }

    fn open_dir(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let d = PathBuf::from(db.entry(&arg(a, "platform")?, &arg(a, "id")?)?.and_then(|e| e.install_dir).context("Kein Ordner bekannt")?);
        if !d.is_dir() {
            bail!("Den Ordner gibt es nicht mehr")
        }
        sys::open(&d.display().to_string())?;
        Ok(Value::Null)
    }

    pub fn look_back(&self) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if !self.on("steam_log") {
            return;
        }
        match crate::history::steam(&self.ctx) {
            Ok(0) => {}
            Ok(_) => self.host.emit("history", Value::Null),
            Err(e) => report::note(&self.dir, &format!("Steam-Protokoll: {e:#}")),
        }
    }
    fn change_settings(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let _edit = db.edit();
        let mut s = self.saved();
        for (n, x) in a["set"].as_object().into_iter().flatten() {
            s[n] = x.clone();
        }
        db.set_kv("settings", &s)?;
        if !a["set"]["lang"].is_null() {
            db.forget("epic_item_")?
        }
        if a["set"]["steam_log"] == false {
            db.drop_found("steam")?;
            db.del("kv", "steam_log")?
        }
        Ok(self.settings())
    }

    fn change_notices(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let _edit = db.edit();
        let mut l = personal::notices(&self.ctx);
        if a["read"] == true {
            for n in &mut l {
                n["read"] = json!(true)
            }
            db.set_kv("notices", &l)?
        }
        if a["clear"] == true {
            l.clear();
            db.set_kv("notices", &l)?
        }
        Ok(json!(l))
    }

    fn diary_set(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        let t: String = a.s("/text").trim().chars().take(2000).collect();
        db.diary_set(a["id"].as_i64(), &arg(a, "key")?, a["at"].as_i64().unwrap_or_else(sys::now), a["mood"].as_i64().unwrap_or(0).clamp(0, 4), &t)?;
        Ok(json!(db.diary()?))
    }

    fn platforms(&self) -> Value {
        let (mut n, mut keys): (HashMap<String, (usize, usize)>, _) = (HashMap::new(), 0);
        for e in platforms::library(&self.ctx).unwrap_or_default() {
            if e.platform == "humble" && e.extra["key"].is_string() {
                keys += 1;
                continue;
            }
            let c = n.entry(e.platform).or_default();
            c.0 += 1;
            c.1 += e.installed as usize;
        }
        let infos: Vec<_> = self.conns.iter().map(|c| c.info()).collect();
        let lang = self.ctx.region().2;
        let shown = platforms::shown(&self.ctx, infos.iter().map(|i| (i.id.as_str(), i.login)));
        json!(self
            .conns
            .iter()
            .zip(infos)
            .map(|(c, i)| {
                let on = self.connected(&i.id);
                let mut v = json!(i);
                for k in ["name", "note"] {
                    v[k] = json!(words::speak(&lang, &v.s(&format!("/{k}"))))
                }
                let c2 = n.get(&i.id).copied().unwrap_or_default();
                v["connected"] = json!(on);
                if i.id == "humble" && on {
                    (v["keys"], v["docs"]) = (json!(keys), json!(self.ctx.db.kv::<u64>("docs_humble")))
                }
                v["friends"] = json!(platforms::HAS_FRIENDS.contains(&i.id.as_str()));
                v["shown"] = json!(shown.contains(&i.id));
                v["was"] = json!(on || !i.login || self.ctx.db.kv::<bool>(&format!("was_{}", i.id)).unwrap_or(false));
                v["client"] = json!(c.client().map(|c| sys::scheme_exe(c.scheme).is_some()));
                v["code_login"] = json!(i.id == "xbox");
                v["browser_login"] = json!(["epic", "gog", "amazon"].contains(&i.id.as_str()));
                v["count"] = json!(c2.0);
                v["installed"] = json!(c2.1);
                v["status"] = self.ctx.db.kv(&format!("sync_{}", i.id)).unwrap_or_default();
                v["shops"] = json!(c.shop_names());
                v
            })
            .collect::<Vec<_>>())
    }

    pub fn sync(&self, id: &str) -> Result<()> {
        let c = self.conn(id)?;
        let Some(busy) = self.busy(id) else { return Ok(()) };
        self.host.emit("sync", json!({"platform": id, "busy": true}));
        let r = self.sync_inner(id, c.as_ref());
        let wishes = if r.is_ok() { self.pull_wishes(id, c.as_ref(), true) } else { Ok(None) };
        drop(busy);
        let say = |t: &str| words::speak(&self.ctx.region().2, t);
        let st = match &r {
            Ok(w) => {
                json!({"at": sys::now(), "error": w.as_deref().map(say), "wishes": wishes.as_ref().ok(), "wish_error": wishes.as_ref().err().map(|e| say(&format!("{e:#}"))),
                    "wish_login": matches!(&wishes, Err(e) if e.is::<AuthExpired>()), "out": self.ctx.db.kv::<i64>(&format!("out_{id}")).map(|_| self.ctx.db.kv::<i64>(&format!("read_{id}")).unwrap_or(0))})
            }
            Err(e) => json!({"at": sys::now(), "error": say(&format!("{e:#}"))}),
        };
        let _ = self.ctx.db.set_kv(&format!("sync_{id}"), &st);
        self.host.emit("sync", json!({"platform": id, "busy": false, "status": st}));
        let known = st["error"].is_string() && self.trouble(true).is_ok_and(|v| v["offline"] == true || !v["shops"][id].is_null());
        if let Some(e) = st["error"].as_str().filter(|_| !known && self.connected(id)) {
            self.tell_once(
                &format!("sync_{id}"),
                "sync",
                &format!("{} {}", c.info().name, self.ctx.pick("could not be synced", "lässt sich nicht abgleichen")),
                e,
                json!({"view": "settings", "arg": "platforms"}),
            )
        } else {
            let _ = self.ctx.db.del("kv", &format!("told_sync_{id}"));
        }
        if self.syncing.lock().unwrap().remove(&format!("{id}+")) {
            return self.sync(id);
        }
        if id == "steam" {
            self.look_back()
        }
        r.map(|_| ())
    }
    fn sync_inner(&self, id: &str, c: &dyn Connector) -> Result<Option<String>> {
        let ctx = &self.ctx;
        let connected = self.connected(id);
        let inst = c.installed(ctx)?;
        let (out, read) = (format!("out_{id}"), format!("read_{id}"));
        let tired = ctx.db.kv::<i64>(&out).is_some_and(|t| t > sys::now() - 12 * 3600);
        let mut stale = (connected && !tired && c.refresh_by_window()).then(|| self.renew(id)).and_then(Result::err);
        if stale.as_ref().is_some_and(|e| e.is::<AuthExpired>()) && ctx.db.secret(id).is_some() {
            stale = None;
            ctx.db.set_kv(&out, &sys::now())?
        } else if !tired && stale.is_none() && connected && c.refresh_by_window() {
            ctx.db.del("kv", &out)?;
            ctx.db.set_kv(&read, &sys::now())?
        }
        let own = self.signed(id, || if connected && ctx.db.secret(id).is_none() { Err(AuthExpired.into()) } else { c.owned(ctx) });
        let (own, warn) = match own {
            Ok(o) => {
                let old = stale.map(|e| {
                    format!(
                        "{}: {e:#}",
                        ctx.pick(
                            "The account could not be read again, showing the last state",
                            "Das Konto ließ sich nicht neu lesen, angezeigt wird der letzte Stand"
                        )
                    )
                });
                (o.unwrap_or_default(), old.or(ctx.db.kv::<String>(&format!("warn_{id}"))))
            }
            Err(e) => (self.stored(id)?, Some(format!("{e:#}"))),
        };
        if connected && !self.connected(id) {
            ctx.db.del("secrets", id)?;
            ctx.db.replace_platform(id, &combine(vec![], inst))?;
            return Ok(None);
        }
        self.put_entries(id, combine(own, inst))?;
        Ok(warn)
    }

    fn stored(&self, id: &str) -> Result<Vec<Entry>> {
        let mut l = self.ctx.db.entries()?;
        l.retain(|e| e.platform == id && e.owned && e.extra["local_only"] != true);
        for e in &mut l {
            e.installed = false;
            e.install_dir = None
        }
        Ok(l)
    }

    fn accounts(&self) -> Result<Value> {
        let l: Vec<_> = self.conns.iter().filter(|c| self.connected(&c.info().id)).collect();
        Ok(json!(std::thread::scope(|t| {
            let jobs: Vec<_> = l
                .iter()
                .map(|c| {
                    t.spawn(move || {
                        let id = c.info().id;
                        let mut v = store::cached(&self.ctx, &format!("who_{id}"), 86400, || c.me(&self.ctx))
                            .ok()
                            .or_else(|| self.ctx.db.cached(&format!("who_{id}"), 14 * 86400))
                            .filter(Value::is_object)
                            .unwrap_or(json!({}));
                        v["p"] = json!(id);
                        v
                    })
                })
                .collect();
            jobs.into_iter().filter_map(|j| j.join().ok()).collect::<Vec<_>>()
        })))
    }

    fn put_entries(&self, id: &str, mut new: Vec<Entry>) -> Result<()> {
        let ctx = &self.ctx;
        let _edit = ctx.db.edit();
        let old: Vec<_> = ctx.db.entries()?.into_iter().filter(|e| e.platform == id).collect();
        if ["manual", "disc"].contains(&id) {
            new = old.clone()
        }
        let started = sys::started();
        for e in &mut new {
            let run = e.install_dir.as_ref().and_then(|d| {
                started
                    .iter()
                    .filter(|s| {
                        if id == "manual" {
                            e.exe.as_ref().is_some_and(|x| x.eq_ignore_ascii_case(&s.0))
                        } else {
                            sys::under(&s.0, d) && !sys::helper(&s.0)
                        }
                    })
                    .map(|s| s.1)
                    .max()
            });
            let before = old.iter().find(|o| o.id == e.id).and_then(|o| o.last_played);
            e.last_played = [e.last_played, run, before].into_iter().flatten().filter(|t| *t > 0 && *t <= sys::now() + 86400).max()
        }
        profile::note_progress(ctx, id, &old, &new)?;
        profile::settle(ctx, &old, &new)?;
        ctx.db.replace_platform(id, &new)
    }

    fn scan(&self, id: &str, c: &dyn Connector) -> Result<()> {
        let Some(busy) = self.busy(id) else { return Ok(()) };
        let r = c.installed(&self.ctx).and_then(|inst| self.put_entries(id, combine(self.stored(id)?, inst)));
        drop(busy);
        self.host.emit("sync", json!({"platform": id, "busy": false}));
        if self.syncing.lock().unwrap().remove(&format!("{id}+")) {
            return self.sync(id);
        }
        r
    }

    fn hidden_wishes(&self) -> HashSet<String> {
        self.ctx.db.kv("wish_hidden").unwrap_or_default()
    }

    fn pull_wishes(&self, id: &str, c: &dyn Connector, silent: bool) -> Result<Option<usize>> {
        let connected = || self.connected(id);
        if !self.on("import_wishlist") || !connected() {
            return Ok(None);
        }
        let l = if id == "nintendo" {
            let v = self.host.web_login(&platforms::wishes::list(&self.ctx, silent).context("Keine Seite")?, silent)?;
            Some(platforms::nintendo::wished(&self.ctx, v["ids"].as_array().ok_or(AuthExpired)?)?)
        } else {
            self.signed(id, || c.wishlist(&self.ctx))?
        };
        let Some(l) = l else { return Ok(None) };
        if !connected() {
            return Ok(None);
        }
        let n = l.len();
        self.merge_wishes(id, l)?;
        self.host.emit("wishlist", Value::Null);
        Ok(Some(n))
    }

    fn merge_wishes(&self, id: &str, l: Vec<Value>) -> Result<()> {
        let db = &self.ctx.db;
        let _edit = db.edit();
        let mut have: HashMap<String, Value> = db.table("wishlist")?.into_iter().collect();
        let hidden = self.hidden_wishes();
        let mut seen = HashSet::new();
        for i in l {
            let k = norm(&i.s("/title"));
            if !seen.insert(k.clone()) || hidden.contains(&k) {
                continue;
            }
            let old = have.remove(&k);
            let mut w = old
                .map(|mut w| {
                    if w.get("from").is_none() {
                        w["own"] = json!(true)
                    }
                    w
                })
                .unwrap_or_else(|| json!({"title": i["title"], "added": i["added"].as_i64().filter(|t| *t > 0).unwrap_or(sys::now())}));
            for n in ["steam", "gog", "gog_url", "epic_ns", "image"] {
                if w[n].is_null() && !i[n].is_null() {
                    w[n] = i[n].clone()
                }
            }
            let mut from: Vec<Value> = w.arr("/from").to_vec();
            if !from.iter().any(|f| f == id) {
                from.push(json!(id))
            }
            w["from"] = json!(from);
            if let Some(p) = i["price"].as_f64() {
                let b = &w["best"];
                if b["price"].as_f64().is_none_or(|x| p < x) || b["shop"] == i["shop"] {
                    w["best"] = json!({"shop": i["shop"], "price": p, "regular": i["regular"], "cut": i["cut"], "currency": i["currency"]})
                }
            }
            db.put("wishlist", &k, &w)?;
        }
        for (k, mut w) in have {
            if !w.arr("/from").iter().any(|f| f == id) {
                continue;
            }
            let from: Vec<Value> = w.arr("/from").iter().filter(|f| *f != id).cloned().collect();
            if from.is_empty() && w["own"] != true && w["target"].is_null() {
                db.del("wishlist", &k)?;
                continue;
            }
            w["from"] = json!(from);
            db.put("wishlist", &k, &w)?;
        }
        Ok(())
    }

    fn library(&self) -> Result<(i64, Arc<Value>)> {
        let state = |s: &Self| s.ctx.db.c().total_changes();
        let mut known = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
        let now = state(self);
        if let Some(l) = known.as_ref().filter(|k| k.0 == now) {
            return Ok((l.1, l.2.clone()));
        }
        let l = self.build_library()?;
        let (rev, l) = match known.take() {
            Some((_, rev, old)) if *old == l => (rev, old),
            old => (old.map_or(1, |o| o.1 + 1), Arc::new(l)),
        };
        *known = Some((if state(self) == now { now } else { u64::MAX }, rev, l.clone()));
        Ok((rev, l))
    }
    fn build_library(&self) -> Result<Value> {
        let db = &self.ctx.db;
        let meta: HashMap<String, Value> = db.table("meta")?.into_iter().collect();
        let (facts, paid, codes) = (profile::facts(&self.ctx), purchases::per_game(&self.ctx), purchases::codes(&self.ctx));
        let times: HashMap<String, Value> = db.cached_all("len_")?.into_iter().collect();
        let mut own: HashMap<(String, String), (i64, i64, i64)> = HashMap::new();
        let mut timed: HashMap<String, (i64, i64)> = HashMap::new();
        for s in db.sessions()? {
            if s.src.is_empty() {
                let t = timed.entry(s.key.clone()).or_default();
                *t = (t.0 + s.secs, t.1 + s.idle)
            }
            let o = own.entry((s.key, s.platform)).or_insert((0, 0, 0));
            *o = (o.0 + if s.src.is_empty() { s.secs } else { 0 }, o.1.max(s.start), o.2 + s.secs)
        }
        let ends: HashMap<(String, String), i64> = db.play_ends()?.into_iter().map(|p| ((p.0, p.1), p.2)).collect();
        let mut g: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for e in platforms::library(&self.ctx)? {
            g.entry(norm(&e.title)).or_default().push(e);
        }
        Ok(json!(g.into_iter().map(|(k, mut es)| {
            let m = meta.get(&k).cloned().unwrap_or(json!({}));
            let pref = m.s("/prefer");
            es.sort_by_key(|e| (e.platform != pref, !e.installed, e.lent(), e.console, e.cover.is_none(), e.platform.clone()));
            let (mut min, mut last) = (0u64, 0i64);
            for i in 0..es.len() {
                let p = es[i].platform.clone();
                if !es[..i].iter().any(|e| e.platform == p) {
                    let (s, l, all) = own.get(&(k.clone(), p.clone())).copied().unwrap_or_default();
                    let known: u64 = es.iter().filter(|e| e.platform == p).map(|e| e.playtime_min).sum();
                    let s = if known > 0 { s } else { all };
                    es[i].playtime_min += (s as u64 / 60).saturating_sub(known);
                    es[i].last_played = es[i].last_played.max(Some(l).filter(|l| *l > 0)).max(ends.get(&(k.clone(), p.clone())).copied());
                }
                min += es[i].playtime_min;
                last = last.max(es[i].last_played.unwrap_or(0));
            }
            let num = |k: &str| es.iter().filter_map(|e| e.extra[k].as_i64()).filter(|n| *n > 0).collect::<Vec<_>>();
            let (since, first, recent, plays) = (num("since").into_iter().min(), num("first").into_iter().min(), num("recent").iter().sum::<i64>(), num("plays").iter().sum::<i64>());
            let pick = |f: fn(&Entry) -> &Option<String>| es.iter().find_map(|e| f(e).clone());
            json!({"key": k, "title": es[0].title, "cover": m["cover"].as_str().map(str::to_string).or_else(|| pick(|e| &e.cover)), "hero": m["hero"].as_str().map(str::to_string).or_else(|| pick(|e| &e.hero)), "installed": es.iter().any(|e| e.installed),
                "minutes": min, "timed": timed.get(&k).map(|t| [t.0 / 60, t.1 / 60]), "untimed": m["untimed"] == true, "last": last, "since": since, "first": first, "recent": recent, "plays": plays, "favorite": m["favorite"] == true, "hidden": m["hidden"] == true, "auto": m["auto"], "tags": m["tags"].as_array().cloned().unwrap_or_default(), "note": m["note"], "prefer": pref, "status": m["status"], "done_at": m["done_at"], "rating": m["rating"], "paid": paid.get(&k).map(|p| &p.0), "code": codes.get(&k), "extra": paid.get(&k).map_or(0.0, |p| p.1), "prep": m["prep"], "own": json!({"cover": m["cover"], "hero": m["hero"]}), "time": times.get(&k).map(|t| t["main"].clone()),
                "ach": es.iter().filter(|e| e.extra["ach"].is_array()).map(|e| json!({
                    "p": e.platform, "got": e.extra["ach"][0], "all": e.extra["ach"][1], "platinum": e.extra["platinum"], "score": e.extra["score"][0]
                })).collect::<Vec<_>>(),
                "facts": es.iter().find(|e| e.platform == "steam").map(|e| e.id.clone()).or_else(|| m["sid"].as_str().map(str::to_string)).map(|i| { let mut f = facts[&i].clone(); if let Some(o) = f.as_object_mut() { o.remove("at"); } f }), "entries": es})
        }).collect::<Vec<_>>()))
    }

    fn find_shots(&self, fresh: bool) -> Result<Value> {
        let mut s = self.shots.lock().unwrap();
        if fresh || s.0 < sys::now() - 300 {
            use std::hash::{Hash, Hasher};
            let (mut map, mut out) = (HashMap::new(), vec![]);
            for (k, p, at) in extras::shots(&self.ctx)? {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                p.hash(&mut h);
                let id = format!("{:016x}", h.finish());
                let t = p.parent().map(|d| d.join("thumbnails")).and_then(|d| Some(d.join(p.file_name()?))).filter(|t| t.is_file());
                out.push(json!({"id": id, "key": k, "at": at, "thumb": t.is_some()}));
                if let Some(t) = t {
                    map.insert(format!("{id}t"), t);
                }
                map.insert(id, p);
            }
            *s = (sys::now(), map, json!(out));
        }
        Ok(s.2.clone())
    }
    pub fn art(&self, url: &str) -> Option<art::Picture> {
        self.art.get(&self.ctx.http, url)
    }
    pub fn art_live(&self, url: &str) -> Option<art::Picture> {
        art::Art::live(&self.ctx.http, url).ok().flatten()
    }
    pub fn shot(&self, id: &str) -> Option<PathBuf> {
        self.shots.lock().unwrap().1.get(id).cloned()
    }

    fn call_meta(&self, k: &str, set: &Value) -> Result<Value> {
        let _edit = self.ctx.db.edit();
        let mut v = self.ctx.db.row("meta", k)?.unwrap_or(json!({}));
        for (n, x) in set.as_object().into_iter().flatten() {
            v[n] = x.clone();
        }
        self.ctx.db.put("meta", k, &v)?;
        Ok(v)
    }
}

fn home_of(exe: &str) -> Option<String> {
    let link = exe.to_lowercase().ends_with(".lnk");
    std::path::Path::new(exe).parent().filter(|_| !link).map(|p| p.display().to_string())
}

fn combine(mut own: Vec<Entry>, inst: Vec<Entry>) -> Vec<Entry> {
    for mut i in inst {
        let k = norm(&i.title);
        let p = own.iter().position(|o| o.id == i.id).or_else(|| own.iter().position(|o| !o.installed && !o.console && norm(&o.title) == k));
        match p {
            Some(p) => {
                let o = &mut own[p];
                let same = o.id == i.id;
                o.installed = true;
                o.install_dir = i.install_dir;
                o.exe = i.exe.or(o.exe.take());
                o.size = i.size;
                o.playtime_min = o.playtime_min.max(i.playtime_min);
                o.last_played = o.last_played.max(i.last_played);
                if !same {
                    o.id = i.id
                }
                if let (Some(a), Some(b)) = (o.extra.as_object_mut(), i.extra.as_object()) {
                    for (k, v) in b {
                        if !v.is_null() {
                            a.insert(k.clone(), v.clone());
                        }
                    }
                } else {
                    o.extra = i.extra
                }
            }
            None => {
                if let Some(m) = i.extra.as_object_mut() {
                    m.insert("local_only".into(), json!(true));
                }
                own.push(i)
            }
        }
    }
    own
}
