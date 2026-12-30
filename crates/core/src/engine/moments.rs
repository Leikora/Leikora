use super::*;
use crate::{discord, health, studios};

impl Engine {
    pub(super) fn alarm(&self, a: &Value) -> Result<Value> {
        let db = &self.ctx.db;
        if a["off"] == true {
            db.del("kv", "alarm")?;
            db.del("kv", "snooze")?
        } else if let Some(at) = a["at"].as_i64() {
            if a["snooze"] == true {
                db.set_kv("snooze", &json!({"at": at, "daily": a["daily"]}))?;
                return self.alarm(&Value::Null);
            }
            if !(sys::now()..sys::now() + 2 * 86400).contains(&at) {
                bail!("Diese Uhrzeit geht nicht")
            }
            db.set_kv("alarm", &json!({"at": at, "daily": a["daily"] == true, "clock": a["clock"]}))?
        }
        let mut v: Value = db.kv("alarm").unwrap_or_default();
        if let Some(s) = db.kv::<Value>("snooze") {
            v["snooze"] = s["at"].clone()
        }
        Ok(v)
    }
    pub fn ring(&self) {
        self.ring_one("alarm");
        self.ring_one("snooze")
    }
    fn ring_one(&self, key: &str) {
        let db = &self.ctx.db;
        let Some(mut a) = db.kv::<Value>(key) else { return };
        let (at, now) = (a["at"].as_i64().unwrap_or(0), sys::now());
        if now < at {
            return;
        }
        if a["daily"] == true && key == "alarm" {
            a["at"] = json!(at + (now - at) / 86400 * 86400 + 86400);
            let _ = db.set_kv(key, &a);
        } else {
            let _ = db.del("kv", key);
        }
        if now - at > 900 {
            return;
        }
        sys::chime();
        let playing = self.running.lock().unwrap().keys().next().cloned();
        let title = self.ctx.pick("Time is up", "Es ist so weit");
        let text = self.ctx.pick("You wanted to be reminded now.", "Du wolltest jetzt erinnert werden.");
        self.tell("alarm", title, text, json!({"view": "library"}));
        self.host.emit("alarm", json!({"at": at, "daily": a["daily"], "playing": playing}));
    }

    pub(super) fn presence(&self, now: Option<(&str, &Entry, i64)>) {
        let mut p = self.discord.lock().unwrap_or_else(|e| e.into_inner());
        if !discord::ready() || self.settings()["discord"] != true {
            *p = None;
            return;
        }
        let Some((key, e, at)) = now else {
            *p = None;
            return;
        };
        let meta = self.ctx.db.meta(key).unwrap_or_default();
        if meta["hidden"] == true {
            return;
        }
        let name = self.conn(&e.platform).map(|c| words::speak(&self.ctx.region().2, &c.info().name)).unwrap_or_default();
        let sub = e.extra["system"].as_str().map(str::to_string).unwrap_or(name);
        let cover = [&meta["cover"], &meta["auto"][0]].into_iter().find_map(|c| c.as_str()).or(e.cover.as_deref());
        let act = discord::activity(&e.title, &sub, at, cover);
        if p.as_mut().is_none_or(|p| p.show(&act).is_err()) {
            *p = discord::Pipe::open().ok();
            if let Some(p) = p.as_mut() {
                let _ = p.show(&act);
            }
        }
    }

    pub(super) fn trouble(&self, fresh: bool) -> Result<Value> {
        let v = health::check(&self.ctx, fresh)?;
        for c in &self.conns {
            let i = c.info();
            let k = format!("told_trouble_{}", i.id);
            if v["shops"][&i.id].is_null() || !self.connected(&i.id) {
                if self.ctx.db.kv::<String>(&k).is_some() {
                    let _ = self.ctx.db.del("kv", &k);
                }
                continue;
            }
            self.tell_once(
                &format!("trouble_{}", i.id),
                "trouble",
                &format!("{}: {}", i.name, self.ctx.pick("service trouble", "Störung")),
                self.ctx.pick(
                    "The provider is having problems right now, it is not your fault. Leikora tries again later.",
                    "Der Anbieter hat gerade Probleme, es liegt nicht an dir. Leikora versucht es später noch einmal.",
                ),
                json!({"view": "settings", "arg": "platforms"}),
            )
        }
        self.host.emit("health", v.clone());
        Ok(v)
    }

    pub(super) fn studio_page(&self) -> Result<Value> {
        let l = studios::all(&self.ctx);
        let jobs: Vec<(String, Result<Vec<Value>>)> = std::thread::scope(|t| {
            let jobs: Vec<_> = l
                .iter()
                .map(|s| {
                    let n = s.s("/name");
                    (n.clone(), t.spawn(move || studios::games(&self.ctx, &n)))
                })
                .collect();
            jobs.into_iter().map(|(n, j)| (n, j.join().unwrap_or_else(|_| bail!("Abbruch")))).collect()
        });
        Ok(json!(jobs.into_iter().map(|(n, r)| json!({"name": n, "err": r.is_err(), "games": r.unwrap_or_default()})).collect::<Vec<_>>()))
    }
    pub fn tell_studios(&self) {
        let mut sales: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (studio, kind, i) in studios::changes(&self.ctx) {
            let text = match kind {
                "new" => self.ctx.pick("Newly announced by", "Neu angekündigt von"),
                "date" => self.ctx.pick("New release date, by", "Neuer Termin, von"),
                "out" => self.ctx.pick("Out now, by", "Jetzt erschienen, von"),
                _ => {
                    sales.entry(studio).or_default().push(i);
                    continue;
                }
            };
            self.tell("studio", &i.s("/title"), &format!("{text} {studio}"), json!({"view": "detail", "arg": i}))
        }
        for (studio, l) in sales {
            let names = l.iter().take(4).map(|i| format!("{} −{} %", i.s("/title"), i["cut"])).collect::<Vec<_>>().join(", ");
            let title = format!("{studio}: {}", self.ctx.pick("on sale", "im Angebot"));
            self.tell("studio", &title, &(names + if l.len() > 4 { " …" } else { "" }), json!({"view": "studios"}))
        }
    }

    pub(super) fn disc_set(&self, a: &Value) -> Result<Value> {
        let (title, system) = (arg(a, "title")?, a.s("/system"));
        let db = &self.ctx.db;
        let _edit = db.edit();
        let mut l: Vec<Entry> = db.entries()?.into_iter().filter(|e| e.platform == "disc").collect();
        let id = norm(&title);
        l.retain(|e| e.id != id);
        if !system.is_empty() {
            l.push(Entry {
                platform: "disc".into(),
                id: id.clone(),
                title,
                owned: true,
                console: true,
                devices: vec![system.chars().take(40).collect()],
                cover: a["cover"].as_str().filter(|s| s.starts_with("https://")).map(str::to_string),
                extra: json!({"since": sys::now()}),
                ..Default::default()
            })
        }
        db.replace_platform("disc", &l)?;
        if a["steam"].as_str().is_some_and(|s| !s.is_empty()) {
            let mut m = db.row("meta", &id)?.unwrap_or(json!({}));
            m["sid"] = a["steam"].clone();
            db.put("meta", &id, &m)?
        }
        Ok(json!(id))
    }
    pub(super) fn meta_many(&self, a: &Value) -> Result<Value> {
        let _edit = self.ctx.db.edit();
        for k in texts(a, "/keys") {
            let mut m = self.ctx.db.row("meta", &k)?.unwrap_or(json!({}));
            for (n, x) in a["set"].as_object().into_iter().flatten() {
                m[n] = x.clone()
            }
            if let Some(t) = a["tag"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
                let mut l = m.arr("/tags").to_vec();
                l.retain(|x| x != t);
                l.push(json!(t));
                m["tags"] = json!(l)
            }
            self.ctx.db.put("meta", &k, &m)?
        }
        Ok(Value::Null)
    }
}
