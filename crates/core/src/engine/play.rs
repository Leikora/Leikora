use super::*;

impl Engine {
    pub(super) fn act(self: &Arc<Self>, platform: &str, id: &str, act: Action) -> Result<Value> {
        if act != Action::Play {
            return self.launch(platform, id, act, 0);
        }
        let key = norm(&self.ctx.db.entry(platform, id)?.context("Spiel nicht gefunden")?.title);
        let at = sys::now();
        {
            let mut r = self.running.lock().unwrap();
            if r.get(&key).is_some_and(|(t, on)| *on || at - t < 60) {
                bail!("Das Spiel läuft schon")
            }
            r.insert(key.clone(), (at, false));
        }
        let r = self.launch(platform, id, act, at);
        if !matches!(&r, Ok(v) if v["missing_client"].is_null()) {
            self.running.lock().unwrap().remove(&key);
        }
        r
    }
    fn launch(self: &Arc<Self>, platform: &str, id: &str, act: Action, at: i64) -> Result<Value> {
        let c = self.conn(platform)?;
        let e = self.ctx.db.entry(platform, id)?.context("Spiel nicht gefunden")?;
        if e.console && act != Action::Store {
            bail!("Konsolenspiele lassen sich hier nicht starten")
        }
        if act == Action::Play && !e.installed {
            bail!("Das Spiel ist nicht installiert")
        }
        let l = c.action(&self.ctx, &e, act)?;
        if act == Action::Store {
            if let Launch::Uri { uri } = &l {
                if uri.starts_with("https://") {
                    return self.buy(uri);
                }
            }
        }
        let key = norm(&e.title);
        let mut started = None;
        if let Some(cl) = c.client() {
            let exe = sys::scheme_exe(cl.scheme);
            let needs = match &l {
                Launch::Uri { uri } => uri.starts_with(&format!("{}:", cl.scheme)),
                Launch::Exe { path, .. } => exe.as_ref() == Some(path),
            };
            if needs {
                let Some(exe) = exe else { return Ok(json!({"missing_client": platform, "name": c.info().name})) };
                if !sys::is_running(cl.processes) {
                    self.host.emit("status", json!({"key": key, "text": "client", "name": c.info().name}));
                    let up = self.start_client(&cl, &exe);
                    self.host.emit("status", Value::Null);
                    up?;
                    started = Some((cl, exe));
                }
            }
        }
        let prep = if act == Action::Play { self.ctx.db.meta(&key)?["prep"].clone() } else { Value::Null };
        let notes = if prep.is_object() { extras::prepare(&self.ctx, &prep, &watch_dir(&e))? } else { vec![] };
        let go = || -> Result<()> {
            match &l {
                Launch::Uri { uri } => sys::open(uri)?,
                Launch::Exe { path, args, cwd } => sys::run(path, args, cwd.as_deref())?,
            }
            Ok(())
        };
        if let Err(e) = go() {
            if self.running.lock().unwrap().len() < 2 {
                extras::restore(&self.ctx)
            }
            return Err(e);
        }
        if act == Action::Play {
            self.host.emit("game", json!({"key": key, "state": "starting"}));
            let me = self.clone();
            std::thread::spawn(move || me.track(key, e, started, at));
        }
        Ok(if notes.is_empty() { Value::Null } else { json!({"notes": notes}) })
    }

    pub(super) fn start_client(&self, cl: &Client, exe: &str) -> Result<()> {
        sys::run(exe, &[], None)?;
        for _ in 0..90 {
            std::thread::sleep(Duration::from_secs(1));
            if sys::is_running(cl.processes) {
                std::thread::sleep(Duration::from_secs(cl.settle));
                return Ok(());
            }
        }
        bail!("Der Client ist nicht gestartet")
    }

    pub(super) fn track(self: Arc<Self>, key: String, e: Entry, client: Option<(Client, String)>, at: i64) {
        let dir = watch_dir(&e);
        let alive = || {
            !dir.is_empty() && sys::processes(true).iter().any(|p| p.2.as_deref().is_some_and(|x| sys::under(x, &dir)) && !p.1.to_lowercase().contains("crash"))
        };
        let mut start = None;
        let mut played = 0;
        for _ in 0..200 {
            if alive() {
                start = Some(sys::now());
                break;
            }
            if self.running.lock().unwrap().get(&key).map(|r| r.0) != Some(at) {
                return;
            }
            if dir.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
        if let Some(t0) = start {
            self.running.lock().unwrap().insert(key.clone(), (at, true));
            self.host.emit("game", json!({"key": key, "state": "running"}));
            self.presence(Some((&key, &e, t0)));
            let (mut gone, mut last, mut row) = (0, sys::now(), (None, 0));
            while gone < 4 {
                std::thread::sleep(Duration::from_secs(4));
                if alive() {
                    gone = 0;
                    last = sys::now()
                } else {
                    gone += 1
                }
                played = last - t0;
                if played >= 30 && (row.1 == 0 || gone > 3 || played - row.1 >= 60) {
                    match row.0 {
                        Some(id) => drop(self.ctx.db.set_session(id, played)),
                        None => row.0 = self.ctx.db.add_session(&key, &e.platform, t0, played).ok(),
                    }
                    row.1 = played
                }
            }
        }
        self.running.lock().unwrap().remove(&key);
        if self.running.lock().unwrap().is_empty() {
            extras::restore(&self.ctx);
            self.presence(None)
        }
        self.host.emit("game", json!({"key": key, "state": "stopped", "secs": played}));
        if let (Some((cl, exe)), Some(_)) = (client, start) {
            if self.on("close_client") {
                std::thread::sleep(Duration::from_secs(45));
                if self.running.lock().unwrap().is_empty() {
                    if cl.scheme == "steam" {
                        let _ = sys::run(&exe, &["-shutdown".into()], None);
                    } else {
                        sys::ask_close(cl.processes)
                    }
                }
            }
        }
    }
}

fn watch_dir(e: &Entry) -> String {
    e.extra["track"].as_str().map(str::to_string).or_else(|| e.install_dir.clone()).unwrap_or_default()
}
