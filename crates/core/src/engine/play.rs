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
            r.insert(key.clone(), (at, true));
        }
        let r = self.launch(platform, id, act, at);
        if !matches!(&r, Ok(v) if v["missing_client"].is_null()) {
            let mut l = self.running.lock().unwrap();
            if l.get(&key).is_some_and(|x| x.0 == at) {
                l.remove(&key);
            }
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
        let notes = if prep.is_object() { extras::prepare(&self.ctx, &prep, own_exe(&e).unwrap_or(&watch_dir(&e)))? } else { vec![] };
        let kin = Kin::new(&e, false);
        let go = || -> Result<()> {
            match &l {
                Launch::Uri { uri } if safe_uri(uri) => sys::open(uri)?,
                Launch::Uri { uri } => bail!("Unbekannte Adresse: {uri}"),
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
            self.running.lock().unwrap().insert(key.clone(), (at, false));
            self.host.emit("game", json!({"key": key, "state": "starting"}));
            let me = self.clone();
            std::thread::spawn(move || me.track(key, e, started, at, kin));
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

    pub(super) fn watch(self: &Arc<Self>, last: &mut String) -> Result<()> {
        let p = sys::front().unwrap_or_default();
        if p == *last {
            return Ok(());
        }
        *last = p.clone();
        if p.is_empty() || sys::helper(&p) || !self.on("watch_play") {
            return Ok(());
        }
        let hit = |e: &Entry| match e.platform.as_str() {
            "emulator" => false,
            "manual" => own_exe(e).is_some_and(|x| same(x, &p)),
            _ => sys::under(&p, &watch_dir(e)),
        };
        let l = self.ctx.db.entries()?.into_iter().filter(|e| e.installed && !e.console && hit(e));
        let Some(e) = l.max_by_key(|e| (watch_dir(e).len(), ["epic", "steam"].iter().position(|p| *p == e.platform))) else { return Ok(()) };
        let (key, at) = (norm(&e.title), sys::now());
        if self.ctx.db.meta(&key)?["untimed"] == true {
            return Ok(());
        }
        {
            let mut r = self.running.lock().unwrap();
            if r.contains_key(&key) {
                return Ok(());
            }
            r.insert(key.clone(), (at, true));
        }
        let (me, kin) = (self.clone(), Kin::new(&e, true));
        std::thread::spawn(move || me.track(key, e, None, at, kin));
        Ok(())
    }

    pub(super) fn track(self: Arc<Self>, key: String, e: Entry, client: Option<(Client, String)>, at: i64, mut kin: Kin) {
        let found = kin.found;
        let mut start = None;
        let (mut played, mut idle);
        played = 0;
        for _ in 0..200 {
            if self.running.lock().unwrap().get(&key).map(|r| r.0) != Some(at) {
                return;
            }
            if kin.alive() {
                start = Some(sys::now());
                break;
            }
            if kin.dir.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
        if let Some(t0) = start {
            if let Some((cl, exe)) = client {
                let ours = pids(&cl, &sys::processes(false));
                let mut l = self.clients.lock().unwrap();
                l.retain(|c| c.0.scheme != cl.scheme);
                l.push((cl, exe, ours))
            }
            self.running.lock().unwrap().insert(key.clone(), (at, true));
            self.host.emit("game", json!({"key": key, "state": "running"}));
            let (me, k, x) = (self.clone(), key.clone(), e.clone());
            std::thread::spawn(move || me.presence(Some((&k, &x, t0))));
            let (mut gone, mut row, mut m) = (0, (None, 0), Meter::new(t0, sys::touch(), found));
            let (count, split) = (self.ctx.db.meta(&key).is_ok_and(|m| m["untimed"] != true), self.on("idle_apart"));
            while gone < 4 {
                std::thread::sleep(Duration::from_secs(4));
                if kin.alive() {
                    gone = 0;
                    m.step(sys::now(), sys::front().is_some_and(|p| p.is_empty() || kin.has(&p)), sys::touch())
                } else {
                    m.now = sys::now();
                    gone += 1
                }
                let left = found && m.now - m.fronted > 1800;
                (played, idle) = if split { (m.active + m.open, m.idle) } else { (m.active + m.open + m.idle, 0) };
                if count && played >= 30 && (row.1 == 0 || gone > 3 || left || played + idle - row.1 >= 60) {
                    if row.0.is_none() {
                        row.0 = self.ctx.db.add_session(&key, &e.platform, t0, played).ok()
                    }
                    if let Some(id) = row.0 {
                        let _ = self.ctx.db.set_session(id, played, idle);
                    }
                    row.1 = played + idle
                }
                if left {
                    break;
                }
            }
        }
        let left = {
            let mut r = self.running.lock().unwrap();
            r.remove(&key);
            r.iter().find(|x| x.1 .1).map(|x| (x.0.clone(), x.1 .0))
        };
        if self.running.lock().unwrap().is_empty() {
            extras::restore(&self.ctx)
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let e = left.as_ref().and_then(|l| me.ctx.db.entries().ok()?.into_iter().find(|e| e.installed && norm(&e.title) == l.0));
            me.presence(left.as_ref().zip(e.as_ref()).map(|((k, t), e)| (k.as_str(), e, *t)))
        });
        self.host.emit("game", json!({"key": key, "state": "stopped", "secs": played}));
        if start.is_some() && self.on("close_client") && !self.clients.lock().unwrap().is_empty() {
            std::thread::sleep(Duration::from_secs(45));
            if self.running.lock().unwrap().is_empty() {
                let l = std::mem::take(&mut *self.clients.lock().unwrap());
                for (cl, exe, _) in still_ours(l, &sys::processes(false)) {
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

pub(super) type Started = (Client, String, Vec<u32>);
fn pids(cl: &Client, all: &[sys::Proc]) -> Vec<u32> {
    all.iter().filter(|p| cl.processes.iter().any(|n| n.eq_ignore_ascii_case(&p.1))).map(|p| p.0).collect()
}
fn still_ours(l: Vec<Started>, all: &[sys::Proc]) -> Vec<Started> {
    l.into_iter().filter(|(cl, _, ours)| pids(cl, all).iter().any(|i| ours.contains(i))).collect()
}
#[test]
fn nur_selbst_gestartete_clients_schliessen() {
    let steam = Client { scheme: "steam", processes: &["steam.exe"], settle: 6 };
    let run = |id: u32| vec![(id, "Steam.exe".to_string(), None, 0)];
    let ours = || vec![(Client { ..steam }, "steam.exe".to_string(), pids(&steam, &run(7)))];
    assert_eq!(still_ours(ours(), &run(7)).len(), 1);
    assert!(still_ours(ours(), &run(8)).is_empty(), "zwischendurch von Hand neu gestartet");
    assert!(still_ours(ours(), &[]).is_empty(), "schon zu");
}

fn same(a: &str, b: &str) -> bool {
    a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"))
}
fn own_exe(e: &Entry) -> Option<&str> {
    e.exe.as_deref().filter(|x| e.platform == "manual" && !x.to_lowercase().ends_with(".lnk"))
}

pub(super) struct Kin {
    dir: String,
    exe: Option<String>,
    found: bool,
    before: HashSet<u32>,
    ours: HashMap<u32, String>,
    first: Option<i64>,
    paths: Vec<String>,
}
impl Kin {
    fn new(e: &Entry, found: bool) -> Self {
        let exe = own_exe(e).map(str::to_string);
        let before = if exe.is_some() { sys::processes(false).iter().map(|p| p.0).collect() } else { HashSet::new() };
        Self { dir: watch_dir(e), exe, found, before, ours: HashMap::new(), first: None, paths: vec![] }
    }
    fn alive(&mut self) -> bool {
        !self.dir.is_empty() && self.look(&sys::processes(true), sys::now())
    }
    fn has(&self, p: &str) -> bool {
        if self.exe.is_some() {
            self.paths.iter().any(|x| same(x, p))
        } else {
            sys::under(p, &self.dir)
        }
    }
    fn look(&mut self, all: &[sys::Proc], now: i64) -> bool {
        const OTHER: [&str; 9] = ["chrome", "msedge", "msedgewebview2", "firefox", "opera", "brave", "vivaldi", "explorer", "leikora"];
        let game = |p: &sys::Proc| {
            let n = p.1.to_lowercase();
            !n.contains("crash") && !OTHER.contains(&n.trim_end_matches(".exe"))
        };
        let Some(exe) = &self.exe else {
            return all.iter().any(|p| p.2.as_deref().is_some_and(|x| sys::under(x, &self.dir)) && game(p));
        };
        let early = self.first.is_none_or(|t| now - t < 20);
        self.ours.retain(|i, name| all.iter().find(|p| p.0 == *i).is_none_or(|p| p.1 == *name));
        loop {
            let n = self.ours.len();
            for p in all.iter().filter(|p| p.0 != 0 && game(p)) {
                let path = p.2.as_deref().unwrap_or("");
                let fresh = !self.before.contains(&p.0);
                if same(path, exe) || fresh && (self.ours.contains_key(&p.3) || early && sys::under(path, &self.dir)) {
                    self.ours.insert(p.0, p.1.clone());
                }
            }
            if self.ours.len() == n {
                break;
            }
        }
        self.paths = all.iter().filter(|p| self.ours.contains_key(&p.0) && game(p)).map(|p| p.2.clone().unwrap_or_default()).collect();
        if !self.paths.is_empty() {
            self.first.get_or_insert(now);
        }
        !self.paths.is_empty()
    }
}
#[test]
fn nur_das_spiel_selbst_zaehlt() {
    let p = |id: u32, path: &str, from: u32| (id, path.rsplit('\\').next().unwrap().to_string(), Some(path.to_string()), from);
    let e = Entry { platform: "manual".into(), exe: Some(r"D:\Games\Start.exe".into()), install_dir: Some(r"D:\Games".into()), ..Default::default() };
    let new = || Kin { before: [5, 6].into(), ..Kin::new(&e, false) };
    let rest = [p(5, r"D:\Games\Leikora\Leikora.exe", 1), p(6, r"D:\Games\Steam\steam.exe", 1)];
    let with = |l: &[sys::Proc]| [&rest[..], l].concat();
    let mut k = new();
    assert!(!k.look(&rest, 0), "was vorher lief, ist nicht das Spiel");
    assert!(k.look(&with(&[p(10, r"d:\games\start.exe", 5)]), 3));
    let far = r"C:\Users\a\AppData\Roaming\X\Spiel.exe";
    assert!(k.look(&with(&[p(11, far, 10)]), 60) && k.has(far), "vom Launcher gestartet, auch in einem anderen Ordner");
    assert!(!k.look(&with(&[p(12, r"D:\Games\itch\itch.exe", 1), p(13, r"C:\x\chrome.exe", 10)]), 64), "Nachbarn und Browser zählen nicht");
    assert!(!k.look(&with(&[p(11, r"C:\Windows\notepad.exe", 1)]), 68), "eine Nummer kann neu vergeben werden");
    let mut k = new();
    assert!(k.look(&with(&[p(20, r"D:\Games\speed2.exe", 19)]), 3), "der Starter war schon wieder weg");
    let steam = Entry { platform: "steam".into(), install_dir: Some(r"D:\Games\Steam\common\X".into()), ..Default::default() };
    let mut k = Kin::new(&steam, false);
    assert!(!k.look(&rest, 0) && k.look(&with(&[p(30, r"D:\Games\Steam\common\X\bin\x.exe", 6)]), 3));
}

const AWAY: i64 = 600;
struct Meter {
    now: i64,
    touch: u64,
    touched: i64,
    fronted: i64,
    shown: bool,
    active: i64,
    open: i64,
    idle: i64,
}
impl Meter {
    fn new(now: i64, touch: u64, shown: bool) -> Self {
        Self { now, touch, touched: now, fronted: now, shown, active: 0, open: 0, idle: 0 }
    }
    fn quiet(&self) -> i64 {
        self.now - self.touched.min(self.fronted)
    }
    fn step(&mut self, now: i64, front: bool, touch: u64) {
        self.open += (now - self.now).clamp(0, 30);
        self.now = now;
        if touch != self.touch {
            (self.touch, self.touched) = (touch, now)
        }
        self.shown |= front;
        if front || !self.shown {
            self.fronted = now
        }
        match self.quiet() {
            0 => self.active += std::mem::take(&mut self.open),
            AWAY.. => self.idle += std::mem::take(&mut self.open),
            _ => {}
        }
    }
}
#[test]
fn leerlauf_zaehlt_getrennt() {
    let mut m = Meter::new(0, 0, false);
    let mut run = |from: i64, to: i64, front: bool, hand: bool| {
        for t in (from + 4..=to).step_by(4) {
            m.step(t, front, if hand { t as u64 } else { from as u64 })
        }
        (m.active, m.open, m.idle)
    };
    assert_eq!(run(0, 400, true, true), (400, 0, 0));
    assert_eq!(run(400, 800, true, false), (400, 400, 0), "eine Filmszene ist noch offen");
    assert_eq!(run(800, 804, true, true), (804, 0, 0), "und zählt, sobald wieder jemand spielt");
    assert_eq!(run(804, 2004, false, true), (804, 0, 1200), "im Hintergrund vergessen");
    assert_eq!(run(2004, 2404, true, true), (1204, 0, 1200));
    m.step(90_000, true, 1);
    assert_eq!((m.active, m.idle), (1234, 1200), "Ruhezustand zählt nicht");
}

fn safe_uri(u: &str) -> bool {
    const KNOWN: [&str; 13] = [
        "https",
        "steam",
        "com.epicgames.launcher",
        "goggalaxy",
        "itch",
        "uplay",
        "origin2",
        "humble",
        "amazon-games",
        "battlenet",
        "ms-windows-store",
        "ms-settings",
        "shell",
    ];
    let Some((scheme, rest)) = u.split_once(':') else { return false };
    KNOWN.contains(&scheme)
        && (scheme != "shell" || rest.starts_with("AppsFolder\\") && !rest.contains(".."))
        && !u.contains(|c: char| c == '"' || c.is_control())
}
#[test]
fn nur_bekannte_adressen() {
    for u in ["steam://rungameid/620", "https://itch.io/a", "shell:AppsFolder\\A.B_c!Game", "ms-settings:appsfeatures"] {
        assert!(safe_uri(u), "{u}")
    }
    for u in ["file://server/x.exe", "C:\\x.exe", "\\\\server\\x.exe", "javascript:1", "shell:Startup", "steam://run/1\" -x", "http://x", "x.exe", ""] {
        assert!(!safe_uri(u), "{u}")
    }
}

fn watch_dir(e: &Entry) -> String {
    e.extra["track"].as_str().map(str::to_string).or_else(|| e.install_dir.clone()).unwrap_or_default()
}
