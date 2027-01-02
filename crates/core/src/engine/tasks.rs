use super::*;

fn wish_arg(w: &Value) -> Value {
    json!({"title": w["title"], "steam": w["steam"], "gog": w["gog"], "gog_url": w["gog_url"], "epic": w["epic"], "image": w["image"]})
}

impl Engine {
    pub fn check_wishlist(&self) -> Result<Vec<Value>> {
        let mut out = vec![];
        let (first, mut rest): (Vec<_>, Vec<_>) =
            self.ctx.db.table("wishlist")?.into_iter().partition(|(_, w)| w["own"] == true || w.get("from").is_none() || w["target"].is_number());
        rest.sort_by_key(|x| x.1["checked"].as_i64().unwrap_or(0));
        let (mut asked, mut failed) = (0, 0);
        for (n, (k, mut w)) in first.into_iter().chain(rest.into_iter().take(60)).enumerate() {
            if n >= 10 {
                std::thread::sleep(Duration::from_millis(1200))
            }
            if n % 5 == 4 {
                self.host.emit("wishlist", Value::Null)
            }
            asked += 1;
            let p = store::prices(&self.ctx, &w);
            failed += p.is_err() as usize;
            let note = {
                let _edit = self.ctx.db.edit();
                let Some(mut now) = self.ctx.db.row("wishlist", &k)? else { continue };
                now["checked"] = json!(sys::now());
                let note = p.ok().and_then(|p| {
                    now["gaps"] = json!(!p.arr("/notes").is_empty());
                    self.priced(&mut now, &p)
                });
                self.ctx.db.put("wishlist", &k, &now)?;
                w = now;
                note
            };
            if let Some(text) = note {
                self.tell("price", &w.s("/title"), &text, json!({"view": "detail", "arg": wish_arg(&w)}))
            }
            w["key"] = json!(k);
            out.push(w);
        }
        if asked > 0 && failed == asked {
            bail!("Die Preise ließen sich nicht abfragen")
        }
        Ok(out)
    }
    fn deal(&self, o: &Value) -> String {
        let sum = format!(
            "{:.*} {}",
            if ["JPY", "KRW", "CLP", "VND"].contains(&o.s("/currency").as_str()) { 0 } else { 2 },
            o["price"].as_f64().unwrap_or(0.0),
            o.s("/currency")
        );
        let sum = if ["en", "ja", "ko", "zh"].contains(&self.ctx.region().2.as_str()) { sum } else { sum.replacen('.', ",", 1) };
        format!("{sum} {} {}", self.ctx.pick("at", "bei"), o.s("/shop"))
    }
    pub fn tell_sales(&self) {
        let l = personal::sales(&self.ctx).unwrap_or_default();
        let Some(w) = l.first() else { return };
        let cut = |w: &Value| format!("−{:.0} %", w.at("/best/cut").as_f64().unwrap_or(0.0));
        if l.len() == 1 {
            let text = format!("{} {}, {}", self.ctx.pick("On sale:", "Im Angebot:"), cut(w), self.deal(&w["best"]));
            return self.tell("sale", &w.s("/title"), &text, json!({"view": "detail", "arg": wish_arg(w)}));
        }
        let names = l.iter().take(5).map(|w| format!("{} {}", w.s("/title"), cut(w))).collect::<Vec<_>>().join(", ");
        self.tell(
            "sale",
            &format!("{} {}", l.len(), self.ctx.pick("wishlist games are on sale", "Spiele deiner Wunschliste sind im Angebot")),
            &(names + if l.len() > 5 { " …" } else { "" }),
            json!({"view": "wishlist", "arg": "sale"}),
        )
    }
    fn priced(&self, w: &mut Value, p: &Value) -> Option<String> {
        let here = self.ctx.region().1;
        let best = p
            .arr("/offers")
            .iter()
            .filter(|o| o["price"].is_number() && o["side"] != true)
            .find_map(|o| Some((self.ctx.worth(o["price"].as_f64()?, o["currency"].as_str().unwrap_or(&here), &here)?, o)));
        w["low"] = p["low"].clone();
        w["best"] = best.map(|b| b.1.clone()).unwrap_or_default();
        let (price, target) = (best?.0, w["target"].as_f64()?);
        if price > target {
            if w["gaps"] != true {
                w["notified"] = Value::Null
            }
            return None;
        }
        if w["notified"].as_f64().is_some_and(|n| price >= n) {
            return None;
        }
        w["notified"] = json!(price);
        Some(self.deal(&w["best"]))
    }

    pub fn fill_facts(&self) {
        let Some(_busy) = self.busy("facts") else { return };
        let _ = self.fill_facts_inner();
    }
    pub(super) fn steam_ids(&self) -> Result<Vec<(String, Option<String>)>> {
        let meta: HashMap<String, Value> = self.ctx.db.table("meta")?.into_iter().collect();
        let (_, l) = self.library()?;
        Ok(l.as_array()
            .into_iter()
            .flatten()
            .map(|g| {
                let k = g.s("/key");
                let own = g.arr("/entries").iter().find(|e| e.s("/platform") == "steam").map(|e| e.s("/id"));
                let id = own.or_else(|| meta.get(&k)?["sid"].as_str().map(str::to_string)).filter(|i| !i.is_empty());
                (k, id)
            })
            .collect())
    }
    fn shows_due(&self) {
        for s in shows::due(&self.ctx) {
            let left = s["at"].as_i64().unwrap_or(0) - sys::now();
            let text = match (s["timed"] == true, left / 60) {
                (false, _) => self.ctx.pick("Airs today", "Läuft heute").to_string(),
                (_, ..=0) => self.ctx.pick("Has just started", "Hat gerade begonnen").to_string(),
                (_, m) => self.ctx.pick("Starts in about {} minutes", "Beginnt in etwa {} Minuten").replace("{}", &(m / 5 * 5).max(5).to_string()),
            };
            self.tell("show", &s.s("/name"), &text, json!({"view": "shows", "arg": s["id"]}))
        }
    }
    fn app_update(&self) {
        if !self.on("app_updates") {
            return;
        }
        if let Some(v) = updates::latest(&self.ctx, false).ok().filter(|v| v["newer"] == true) {
            let title = self.ctx.pick("Update available", "Update verfügbar");
            self.tell_once("app", "app", title, &format!("{} {}", crate::APP_NAME, v.s("/version")), json!({"view": "settings", "arg": "about"}));
            self.host.emit("app_update", v)
        }
    }
    pub(super) fn fill_facts_inner(&self) -> Result<()> {
        let (_, shelf) = self.library()?;
        let l = shelf.arr("");
        let ids = |s: &Self| -> Result<Vec<String>> { Ok(s.steam_ids()?.into_iter().filter_map(|g| g.1).collect()) };
        if profile::fill_facts(&self.ctx, &ids(self)?)? {
            self.host.emit("covers", Value::Null)
        }
        let mut n = 0;
        for g in l.iter().filter(|g| !g.arr("/entries").iter().any(|e| e.s("/platform") == "steam")) {
            let k = g.s("/key");
            if self.ctx.db.meta(&k)?["sid"].is_string() {
                continue;
            }
            let sid = store::steam_id(&self.ctx, &g.s("/title"));
            if sid.is_none() && self.ctx.db.cached(&format!("sid_{k}"), 30 * 86400).is_none() {
                break;
            }
            self.call_meta(&k, &json!({"sid": sid.unwrap_or_default()}))?;
            n += 1;
            if n >= 250 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1600));
        }
        if n > 0 && profile::fill_facts(&self.ctx, &ids(self)?)? {
            self.host.emit("covers", Value::Null)
        }
        Ok(())
    }

    pub(super) fn fill_times(&self) {
        let Ok((_, shelf)) = self.library() else { return };
        let l = shelf.arr("");
        for g in l.iter().filter(|g| self.ctx.db.cached(&format!("len_{}", g.s("/key")), 60 * 86400).is_none()).take(300) {
            let steam = g.arr("/entries").iter().find(|e| e.s("/platform") == "steam").map(|e| e.s("/id")).unwrap_or_default();
            if reviews::playtimes(&self.ctx, &g.s("/title"), &steam).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
        self.host.emit("covers", Value::Null);
    }

    pub(super) fn fill_covers(&self) {
        let Some(_busy) = self.busy("covers") else { return };
        self.fill_covers_inner();
    }
    pub(super) fn fill_covers_inner(&self) {
        let Ok((_, shelf)) = self.library() else { return };
        let l = shelf.arr("");
        let mut found = 0;
        let meta: HashMap<String, Value> = self.ctx.db.table("meta").unwrap_or_default().into_iter().collect();
        let lacks = |g: &Value, a: &Value| {
            let steam = g.arr("/entries").iter().any(|e| e.s("/platform") == "steam");
            (g["cover"].is_null() && !a[0].is_string(), g["hero"].is_null() && !a[1].is_string() && !steam)
        };
        for g in l {
            let (k, title) = (g.s("/key"), g.s("/title"));
            let asked = meta.get(&k).and_then(|m| m["gdb"].as_i64()).unwrap_or(0) > sys::now() - 30 * 86400;
            let (mut auto, mut slow) = (g["auto"].clone(), false);
            if g["cover"].is_null() && auto.is_null() {
                slow = true;
                match store::steam_id(&self.ctx, &title) {
                    Some(id) => {
                        auto = json!([platforms::steam_cover(&id), format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{id}/header.jpg")])
                    }
                    None if self.ctx.db.cached(&format!("sid_{k}"), 30 * 86400).is_none() => break,
                    None => {}
                }
            }
            let gap = lacks(g, &auto);
            let ask = !asked && (gap.0 || gap.1);
            if !slow && !ask {
                continue;
            }
            if ask {
                let Ok(d) = gamesdb::find(&self.ctx, &title) else { break };
                let mut d = d.unwrap_or_default();
                if gap.0 && d["cover"].is_null() {
                    d["cover"] = store::detail(&self.ctx, &json!({"title": title})).map(|d| d["image"].clone()).unwrap_or_default()
                }
                let or = |old: &Value, gap: bool, new: &str| if gap { d[new].clone() } else { old.clone() };
                auto = json!([or(&auto[0], gap.0, "cover"), or(&auto[1], gap.1, "background")]);
                if auto[0].is_null() && auto[1].is_null() {
                    auto = json!([])
                }
                let _ = self.call_meta(&k, &json!({"gdb": sys::now()}));
            }
            if auto != json!([]) {
                found += 1
            }
            let _ = self.call_meta(&k, &json!({"auto": auto}));
            if found % 15 == 14 {
                self.host.emit("covers", Value::Null)
            }
            std::thread::sleep(Duration::from_millis(if slow { 1600 } else { 300 }));
        }
        if found > 0 {
            self.host.emit("covers", Value::Null)
        }
    }

    pub(super) fn tell(&self, kind: &str, title: &str, text: &str, target: Value) {
        let how = personal::wants(&self.settings(), kind);
        if how == "off" {
            return;
        }
        if personal::add_notice(&self.ctx, kind, title, text, target).is_ok() {
            self.host.emit("notices", Value::Null)
        }
        if how == "win" {
            self.host.notify(title, text)
        }
    }
    pub(super) fn tell_once(&self, id: &str, kind: &str, title: &str, text: &str, target: Value) {
        let k = format!("told_{id}");
        if self.ctx.db.kv::<String>(&k).as_deref() == Some(text) {
            return;
        }
        let _ = self.ctx.db.set_kv(&k, &text);
        self.tell(kind, title, text, target);
    }

    pub fn gifts(&self) -> i64 {
        let new = profile::new_freebies(&self.ctx).unwrap_or_default();
        if !new.is_empty() {
            self.host.emit("gifts", Value::Null);
            let one = new.len() == 1;
            let title = if one {
                self.ctx.pick("Free right now", "Gerade geschenkt")
            } else {
                self.ctx.pick("Several games are free right now", "Gerade mehrere Spiele geschenkt")
            };
            let names = new.iter().take(4).map(|g| g.s("/title")).collect::<Vec<_>>().join(", ") + if new.len() > 4 { " …" } else { "" };
            let to = if one && new[0]["epic"].is_string() { json!({"view": "detail", "arg": wish_arg(&new[0])}) } else { json!({"view": "store"}) };
            self.tell("free", title, &names, to)
        }
        store::epic_gifts(&self.ctx, false).map_or(3600, |g| g.1)
    }
    pub(super) fn reminders(&self) {
        let set = self.settings();
        let on = |k: &str| personal::wants(&set, k) != "off";
        let t = |de: &'static str, e: &'static str| self.ctx.pick(e, de).to_string();
        let names = |l: &[String]| l.iter().take(4).cloned().collect::<Vec<_>>().join(", ") + if l.len() > 4 { " …" } else { "" };
        if on("release") {
            for w in personal::released(&self.ctx).unwrap_or_default() {
                self.tell(
                    "release",
                    &w.s("/title"),
                    &t("Von deiner Wunschliste und jetzt erschienen", "From your wishlist and out now"),
                    json!({"view": "detail", "arg": wish_arg(&w)}),
                )
            }
        }
        if on("early") || on("demo") {
            for (kind, title, target) in self.changes().unwrap_or_default() {
                let text = if kind == "demo" {
                    t("Von deiner Wunschliste und jetzt mit Demo zum Ausprobieren", "From your wishlist, and there is a demo to try now")
                } else {
                    t("Fertig: Das Spiel hat den Early Access verlassen", "Finished: the game has left Early Access")
                };
                self.tell(kind, &title, &text, target)
            }
        }
        if on("show") {
            for (s, l) in shows::recap(&self.ctx, &self.series(&json!({})).unwrap_or_default()) {
                let title = format!("{}: {}", t("Nachlese", "Recap"), s.s("/name"));
                self.tell("show", &title, &format!("{} {}", t("Für dich dabei:", "In it for you:"), names(&l)), json!({"view": "shows", "arg": s["id"]}))
            }
        }
        if on("keys") {
            let l = personal::keys_ending(&self.ctx).unwrap_or_default();
            if !l.is_empty() {
                self.tell(
                    "keys",
                    &if l.len() == 1 {
                        t("Ein Humble-Key läuft bald ab", "A Humble key expires soon")
                    } else {
                        t("Humble-Keys laufen bald ab", "Humble keys expire soon")
                    },
                    &names(&l),
                    json!({"view": "keys"}),
                )
            }
        }
        if on("updates") {
            let l: Option<Vec<String>> = self.updates().ok().map(|u| u.arr("/list").iter().map(|g| g.s("/title")).collect());
            if l.as_ref().is_some_and(|l| l.is_empty()) {
                let _ = self.ctx.db.del("kv", "told_updates");
            }
            let l = l.unwrap_or_default();
            if !l.is_empty() {
                self.tell_once(
                    "updates",
                    "updates",
                    &if l.len() == 1 {
                        t("Ein Spiel braucht ein Update", "One game needs an update")
                    } else {
                        format!("{} {}", l.len(), t("Spiele brauchen ein Update", "games need an update"))
                    },
                    &names(&l),
                    json!({"view": "news"}),
                )
            }
        }
        let _ = self.hunt(&json!({}));
    }
    fn changes(&self) -> Result<Vec<(&'static str, String, Value)>> {
        let wish: Vec<Value> = self.ctx.db.table("wishlist")?.into_iter().map(|w| w.1).filter(|w| !w.s("/steam").is_empty()).collect();
        let own = self.steam_ids()?;
        let ids: Vec<String> = own.iter().filter_map(|g| g.1.clone()).collect();
        let found = radar::changes(&self.ctx, &wish.iter().map(|w| w.s("/steam")).collect::<Vec<_>>(), &ids)?;
        Ok(found
            .into_iter()
            .map(|(kind, id, title)| match (own.iter().find(|g| g.1.as_ref() == Some(&id)), wish.iter().find(|w| w.s("/steam") == id)) {
                (Some(g), _) => (kind, title, json!({"view": "game", "arg": g.0})),
                (_, Some(w)) => (kind, w.s("/title"), json!({"view": "detail", "arg": wish_arg(w)})),
                _ => (kind, title.clone(), json!({"view": "detail", "arg": {"title": title, "steam": id}})),
            })
            .collect())
    }
    pub(super) fn hunt(&self, set: &Value) -> Result<Value> {
        let v = personal::hunt(&self.ctx, &*self.library()?.1, set)?;
        if v["reached"] == true {
            self.tell(
                "goal",
                self.ctx.pick("Weekly goal reached", "Wochenziel geschafft"),
                &format!("{} {}", v["got"], self.ctx.pick("new achievements this week", "neue Erfolge in dieser Woche")),
                json!({"view": "profile", "arg": "wins"}),
            )
        }
        Ok(v)
    }

    pub(super) fn updates(&self) -> Result<Value> {
        let all = self.ctx.db.entries()?;
        let found: Vec<_> = std::thread::scope(|t| {
            self.conns
                .iter()
                .filter_map(|c| {
                    let id = c.info().id;
                    let l: Vec<Entry> = all.iter().filter(|e| e.platform == id && e.installed && !e.console).cloned().collect();
                    (!l.is_empty()).then(|| t.spawn(move || (id, c.outdated(&self.ctx, &l), l)))
                })
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect()
        });
        let (mut list, mut ok, mut no) = (vec![], vec![], vec![]);
        for (id, r, l) in found {
            match r {
                Ok(Some(o)) => {
                    ok.push(id.clone());
                    for u in o {
                        if let Some(e) = l.iter().find(|e| e.id == u.id) {
                            list.push(json!({"key": norm(&e.title), "title": e.title, "platform": id, "size": u.size, "version": u.version, "uri": u.uri}))
                        }
                    }
                }
                _ => no.push(id),
            }
        }
        Ok(json!({"list": list, "checked": ok, "unknown": no}))
    }

    pub fn sync_due(&self, start: bool) {
        let mut order: Vec<_> = self.conns.iter().collect();
        order.sort_by_key(|c| c.refresh_by_window());
        for c in order {
            let id = c.info().id;
            let hours = self.settings()["sync_hours"].as_i64().unwrap_or(24);
            let last: Value = self.ctx.db.kv(&format!("sync_{id}")).unwrap_or_default();
            let due = match hours {
                ..0 => false,
                0 => start,
                h => start && last["error"].is_string() || sys::now() - last["at"].as_i64().unwrap_or(0) >= h * 3600,
            };
            if if self.connected(&id) { due } else { start } {
                let _ = self.sync(&id);
            } else if start {
                let _ = self.scan(&id, c.as_ref());
            }
        }
    }

    pub fn background(self: Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(10));
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.ring()));
        });
        let (me, mut last) = (self.clone(), String::new());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.watch(&mut last)));
        });
        let me = self.clone();
        std::thread::spawn(move || loop {
            let wait = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.gifts())).unwrap_or(3600);
            std::thread::sleep(Duration::from_secs(wait.max(60) as u64));
        });
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            for hour in 0u64.. {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.round(hour)));
                std::thread::sleep(Duration::from_secs(3600));
            }
        });
    }
    fn round(&self, hour: u64) {
        self.app_update();
        let _ = self.trouble(false);
        self.sync_due(hour == 0);
        self.look_back();
        self.shows_due();
        if hour % 6 > 0 {
            return;
        }
        if let Err(e) = shows::refresh(&self.ctx) {
            report::note(&self.dir, &format!("Konferenzen: {e:#}"))
        }
        self.host.emit("shows", Value::Null);
        shows::covers(&self.ctx);
        self.host.emit("shows", Value::Null);
        self.art.renew(&self.ctx.http);
        self.art.trim(None);
        let _ = self.check_wishlist();
        self.tell_sales();
        self.host.emit("wishlist", Value::Null);
        self.reminders();
        self.tell_studios();
        self.fill_facts();
        self.fill_covers();
        self.fill_facts();
        self.fill_times();
        if self.on("series") {
            match self.series(&json!({"fresh": true})) {
                Ok(_) => self.host.emit("series", Value::Null),
                Err(e) => report::note(&self.dir, &format!("Spielereihen: {e:#}")),
            }
        }
    }
}
