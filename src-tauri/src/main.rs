#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(all(windows, target_env = "gnu"))]
mod gnu;
mod jumplist;
mod tidy;
mod updater;
use leikora_core::{
    engine::{Engine, Host},
    model::WebLogin,
    APP_NAME, LOGIN_SENTINEL,
};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc, Arc, LazyLock, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::NewWindowResponse,
    AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

const HELPER: &str = r#"
(() => {
  if (window.top !== window || !HOSTS.includes(location.host)) return;
  const PF = {
    hash: location.hash,
    text: () => (document.querySelector('pre') || document.body || {}).textContent || '',
    json: () => { try { return JSON.parse(PF.text()); } catch { return null; } },
    get: u => fetch(u, { credentials: 'include', headers: { Accept: 'application/json' } }).then(r => r.ok ? r.json() : null),
    go: u => { location.href = u; },
    done: d => { location.href = SENTINEL + encodeURIComponent(JSON.stringify(d)); },
  };
  const run = () => { DRIVER };
  document.readyState === 'loading' ? addEventListener('DOMContentLoaded', run) : run();
  let seen = location.pathname + location.search;
  setInterval(() => { const now = location.pathname + location.search; if (now !== seen) { seen = now; run(); } }, 400);
})();
"#;

#[cfg(not(windows))]
fn keep_signed_in(_: &WebviewWindow) -> String {
    String::new()
}
#[cfg(windows)]
fn keep_signed_in(w: &WebviewWindow) -> String {
    use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_2};
    use windows_core::{Interface, BOOL, PCWSTR, PWSTR};
    let (tx, rx) = mpsc::channel();
    let _ = w.with_webview(move |v| unsafe {
        let later = std::time::UNIX_EPOCH.elapsed().map_or(0.0, |d| d.as_secs_f64()) + 60.0 * 86400.0;
        let ask = move || -> windows_core::Result<()> {
            let jar = v.controller().CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
            let keep = jar.clone();
            jar.GetCookies(
                PCWSTR::null(),
                &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                    let (mut n, mut session, mut all) = (0, BOOL::default(), vec![]);
                    if let Some(l) = list {
                        l.Count(&mut n)?;
                        for i in 0..n {
                            let c = l.GetValueAtIndex(i)?;
                            c.IsSession(&mut session)?;
                            let (mut name, mut ends) = (PWSTR::null(), 0.0);
                            c.Name(&mut name)?;
                            c.Expires(&mut ends)?;
                            let days = (ends - (later - 60.0 * 86400.0)) / 86400.0;
                            all.push(format!(
                                "{} {}",
                                webview2_com::take_pwstr(name),
                                if session.as_bool() { "Sitzung".into() } else { format!("{days:.1} T") }
                            ));
                            if session.as_bool() {
                                c.SetExpires(later)?;
                                keep.AddOrUpdateCookie(&c)?;
                            }
                        }
                    }
                    let _ = tx.send(all.join(", "));
                    Ok(())
                })),
            )
        };
        let _ = ask();
    });
    rx.recv_timeout(Duration::from_secs(4)).unwrap_or_default()
}

struct Desktop {
    app: AppHandle,
    dir: PathBuf,
}
static COUNTER: AtomicU32 = AtomicU32::new(0);
static PAGE: LazyLock<Mutex<Instant>> = LazyLock::new(|| Mutex::new(Instant::now()));
const POST: &str = r#"
(() => {
  const list = BODIES, out = [];
  let n = 0;
  const work = async () => {
    while (n < list.length) {
      const i = n++;
      try {
        const r = await fetch(PATH, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(list[i]) });
        out[i] = [r.status, await r.text()];
      } catch (e) { out[i] = [0, String(e)]; }
    }
  };
  Promise.all([work(), work(), work(), work(), work()]).then(() => { window.KEY = JSON.stringify(out); });
})();
"#;

impl Desktop {
    fn page(&self, start: &str) -> anyhow::Result<WebviewWindow> {
        let url: url::Url = start.parse()?;
        let host = url.host_str().unwrap_or("").to_string();
        let mut used = PAGE.lock().unwrap();
        *used = Instant::now();
        if let Some(w) = self.app.get_webview_window("page") {
            return Ok(w);
        }
        let own = host.clone();
        let w = WebviewWindowBuilder::new(&self.app, "page", WebviewUrl::External(url))
            .title(APP_NAME)
            .visible(false)
            .skip_taskbar(true)
            .focused(false)
            .data_directory(self.dir.join("shopseite"))
            .additional_browser_args(tidy::SMALL)
            .on_navigation(move |u| u.host_str() == Some(&own))
            .build()?;
        let end = Instant::now() + Duration::from_secs(25);
        while look(&w, "document.readyState === 'complete' ? location.host : ''").as_deref() != Some(&host) {
            if Instant::now() > end {
                let _ = w.destroy();
                anyhow::bail!("{host} lädt nicht")
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        *used = Instant::now();
        let app = self.app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(30));
            let used = PAGE.lock().unwrap();
            let Some(w) = app.get_webview_window("page") else { break };
            if used.elapsed() > Duration::from_secs(180) {
                let _ = w.destroy();
                break;
            }
        });
        Ok(w)
    }
}
fn look(w: &WebviewWindow, js: &str) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    w.eval_with_callback(js, move |v| {
        let _ = tx.send(v);
    })
    .ok()?;
    serde_json::from_str(&rx.recv_timeout(Duration::from_secs(5)).ok()?).ok()
}

impl Host for Desktop {
    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit_to("main", event, payload);
    }
    fn notify(&self, title: &str, text: &str) {
        if leikora_core::sys::packaged().is_some() && leikora_core::sys::toast(title, text).is_ok() {
            return;
        }
        let _ = self.app.notification().builder().title(title).body(text).show();
    }
    fn forget_login(&self, platform: &str) {
        let d = self.dir.join("anmeldung").join(platform);
        for _ in 0..10 {
            let _ = std::fs::remove_dir_all(&d);
            if !d.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    fn page_post(&self, start: &str, path: &str, bodies: &[Value]) -> anyhow::Result<Vec<(u16, String)>> {
        let w = self.page(start)?;
        let key = format!("pf{}", COUNTER.fetch_add(1, Ordering::Relaxed));
        w.eval(POST.replace("KEY", &key).replace("PATH", &json!(path).to_string()).replace("BODIES", &json!(bodies).to_string()))?;
        let end = Instant::now() + Duration::from_secs(30 + bodies.len() as u64);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(80));
            let r = look(&w, &format!("(() => {{ const v = window.{key} || ''; if (v) delete window.{key}; return v; }})()"));
            if let Some(t) = r.filter(|t| !t.is_empty()) {
                let l: Vec<(u16, String)> = serde_json::from_str(&t)?;
                if l.iter().any(|x| x.0 == 403) {
                    let _ = w.destroy();
                }
                return Ok(l);
            }
            if self.app.get_webview_window("page").is_none() {
                break;
            }
        }
        let _ = w.destroy();
        anyhow::bail!("Der Shop antwortet nicht")
    }

    fn web_login(&self, f: &WebLogin, silent: bool) -> anyhow::Result<Value> {
        let open = tidy::GATE.read().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = mpsc::channel::<Option<Value>>();
        let label = format!("login-{}", COUNTER.fetch_add(1, Ordering::Relaxed));
        let script = HELPER.replace("HOSTS", &json!(f.hosts).to_string()).replace("SENTINEL", &json!(LOGIN_SENTINEL).to_string()).replace("DRIVER", &f.driver);
        let (nav, close) = (tx.clone(), tx);
        let url: url::Url = f.start.parse()?;
        let log = LoginLog::new(&self.dir, &f.platform, silent);
        let nav_log = log.clone();
        let flow = f.clone();
        let alive = Arc::new(Mutex::new(Instant::now()));
        let (seen, who, reads) = (alive.clone(), f.platform.clone(), f.wait.is_some());
        let begun = Arc::new(AtomicBool::new(false));
        let begin = begun.clone();
        let asked = Arc::new(Mutex::new(None::<Instant>));
        let (form, asking) = (f.form.filter(|_| silent), asked.clone());
        let w = WebviewWindowBuilder::new(&self.app, &label, WebviewUrl::External(url))
            .title(format!("{} – {APP_NAME}", say("Anmelden", "Sign in")))
            .inner_size(560.0, 760.0)
            .center()
            .visible(!silent)
            .skip_taskbar(silent)
            .focused(!silent)
            .data_directory(self.dir.join("anmeldung").join(&f.platform))
            .additional_browser_args(tidy::SMALL)
            .initialization_script(script)
            .on_new_window(|u, _| if u.scheme() == "https" || u.as_str() == "about:blank" { NewWindowResponse::Allow } else { NewWindowResponse::Deny })
            .on_navigation(move |u| {
                nav_log.add(&format!("Seite {}{}", u.host_str().unwrap_or(""), u.path()));
                *asking.lock().unwrap_or_else(|e| e.into_inner()) = form.filter(|p| u.path().starts_with(p)).map(|_| Instant::now());
                if let Some(d) = u.as_str().strip_prefix(LOGIN_SENTINEL) {
                    let _ = nav.send(percent(d).and_then(|s| serde_json::from_str(&s).ok()));
                    return false;
                }
                if let Some(v) = flow.catch_url(u) {
                    let _ = nav.send(Some(v));
                    return false;
                }
                matches!(u.scheme(), "https" | "about" | "blob" | "data")
            })
            .on_document_title_changed(move |w, t| {
                if let Some(h) = w.url().ok().and_then(|u| u.host_str().map(str::to_string)) {
                    let _ = w.set_title(&format!("{h} – {APP_NAME}"));
                }
                if let Some(n) = t.strip_prefix("PF:").filter(|_| reads) {
                    begin.store(true, Ordering::Relaxed);
                    *seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
                    let _ = w.emit("buys", json!({"platform": who, "n": n.parse::<u64>().unwrap_or(0)}));
                }
            })
            .build()?;
        w.on_window_event(move |e| {
            if let WindowEvent::Destroyed = e {
                let _ = close.send(None);
            }
        });
        let end = Instant::now() + Duration::from_secs(if silent { f.wait.unwrap_or(30) } else { 900 });
        let mut since: Option<Instant> = None;
        let start = Instant::now();
        let r = loop {
            if silent && reads && !begun.load(Ordering::Relaxed) && start.elapsed().as_secs() > 60 {
                break Ok(Some(json!({"out": true})));
            }
            if asked.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed().as_secs() > 8) {
                log.add("Anmeldeseite, abgemeldet");
                break Ok(Some(json!({"out": true})));
            }
            match rx.recv_timeout(Duration::from_secs(1)) {
                Err(mpsc::RecvTimeoutError::Timeout)
                    if Instant::now() < end || reads && alive.lock().unwrap_or_else(|e| e.into_inner()).elapsed().as_secs() < 90 => {}
                r => break r,
            }
            let Some(c) = &f.cookie else { continue };
            let hit = c
                .url
                .parse()
                .ok()
                .and_then(|u| w.cookies_for_url(u).ok())
                .into_iter()
                .flatten()
                .filter(|k| k.name() == c.name)
                .find_map(|k| (c.parse)(k.value()));
            match hit {
                Some(v) if since.get_or_insert_with(Instant::now).elapsed().as_secs() >= 5 => {
                    log.add("Anmeldung am Cookie erkannt");
                    break Ok(Some(v));
                }
                Some(_) => {}
                None => since = None,
            }
        };
        log.add(match &r {
            Ok(Some(_)) => "Fertig",
            Ok(None) => "Fenster geschlossen",
            Err(_) => "Zeit abgelaufen",
        });
        if r.as_ref().is_ok_and(|v| v.as_ref().is_some_and(|v| v["out"] != true)) {
            log.add(&format!("Cookies: {}", keep_signed_in(&w)))
        }
        let _ = w.destroy();
        drop(open);
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(12));
            tidy::logins(&dir)
        });
        match r {
            Ok(Some(v)) => Ok(v),
            Ok(None) => anyhow::bail!("Anmeldung abgebrochen"),
            Err(_) => anyhow::bail!("Die Anmeldung hat zu lange gedauert"),
        }
    }
}

#[derive(Clone)]
struct LoginLog(PathBuf);
impl LoginLog {
    fn new(dir: &std::path::Path, platform: &str, silent: bool) -> Self {
        let l = Self(dir.join("anmeldung.log"));
        if std::fs::metadata(&l.0).is_ok_and(|m| m.len() > 100_000) {
            let _ = std::fs::remove_file(&l.0);
        }
        l.add(&format!("--- {platform}{}", if silent { " (still)" } else { "" }));
        l
    }
    fn add(&self, text: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.0) {
            let _ = writeln!(f, "{text}");
        }
    }
}
fn percent(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            o.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?);
            i += 3
        } else {
            o.push(b[i]);
            i += 1
        }
    }
    String::from_utf8(o).ok()
}

#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;
static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);

#[tauri::command]
async fn api(app: AppHandle, method: String, args: Value) -> Result<Value, String> {
    let e = ENGINE.get().ok_or("Startet noch")?.clone();
    let words = method == "settings" && args["set"]["lang"].is_string();
    let r =
        tauri::async_runtime::spawn_blocking(move || e.call(&method, args).map_err(|x| format!("{x:#}"))).await.map_err(|_| "Interner Fehler".to_string())?;
    if let (true, Some(t), Ok(m)) = (words, app.tray_by_id("tray"), tray_menu(&app)) {
        let _ = t.set_menu(Some(m));
    }
    r
}

#[tauri::command]
fn ready() {
    if !STARTED.swap(true, Ordering::SeqCst) {
        if let Some(e) = ENGINE.get() {
            e.clone().background()
        }
    }
}
#[tauri::command]
async fn pick_exe(app: AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().add_filter("Programme", &["exe", "lnk", "bat", "cmd"]).blocking_pick_file().map(|p| p.to_string())
    })
    .await
    .ok()?
}
#[tauri::command]
async fn pick_dir(app: AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder().map(|p| p.to_string())).await.ok()?
}

fn setting(k: &str) -> Value {
    ENGINE.get().map(|e| e.setting(k)).unwrap_or_default()
}
fn playing() -> bool {
    ENGINE.get().is_some_and(|e| e.playing())
}
fn say(de: &'static str, en: &'static str) -> &'static str {
    leikora_core::lang::say(setting("lang").as_str().unwrap_or("en"), en, de)
}
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(
        app,
        &[&item("open", say("Leikora öffnen", "Open Leikora"))?, &item("quick", say("Schnellstart", "Quick start"))?, &item("quit", say("Beenden", "Quit"))?],
    )
}
static ASKING: AtomicBool = AtomicBool::new(false);
static FEEL: AtomicU64 = AtomicU64::new(0);

fn feel_pads(app: &AppHandle, on: bool) {
    let turn = FEEL.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        (0..4).for_each(|i| drop(app.emit_to("main", "pad", json!({"i": i, "s": null}))));
        let (mut last, mut look) = ([None; 4], [Instant::now(); 4]);
        while on && FEEL.load(Ordering::SeqCst) == turn {
            let front = leikora_core::sys::in_front();
            for i in 0..4 {
                let now = if front && (last[i].is_some() || Instant::now() >= look[i]) { leikora_core::sys::pad_state(i as u32) } else { None };
                if front && now.is_none() && Instant::now() >= look[i] {
                    look[i] = Instant::now() + Duration::from_secs(2)
                }
                if now != last[i] {
                    last[i] = now;
                    let _ = app.emit_to("main", "pad", json!({"i": i, "s": now}));
                }
            }
            std::thread::sleep(Duration::from_millis(if front { 12 } else { 250 }))
        }
    });
}

#[cfg(windows)]
fn thrift(w: &WebviewWindow, on: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL};
    use windows_core::Interface;
    let _ = w.with_webview(move |v| unsafe {
        if let Ok(c) = v.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
            let _ = c.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL(on as i32));
        }
    });
}
#[cfg(not(windows))]
fn thrift(_: &WebviewWindow, _: bool) {}

fn open_main(app: &AppHandle, visible: bool) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .data_directory(home(app)?)
        .additional_browser_args(tidy::MAIN)
        .title(APP_NAME)
        .inner_size(1380.0, 860.0)
        .min_inner_size(860.0, 560.0)
        .center()
        .visible(visible)
        .disable_drag_drop_handler()
        .on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost"))
        .build()
}

fn to_tray(app: &AppHandle) {
    if let Some(t) = app.tray_by_id("tray") {
        let _ = t.set_visible(true);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
        thrift(&w, true)
    }
}
#[tauri::command]
fn closing(app: AppHandle, how: Option<String>) {
    ASKING.store(false, Ordering::SeqCst);
    match how.as_deref() {
        Some("tray") => to_tray(&app),
        Some("quit") => app.exit(0),
        _ => {}
    }
}
fn close_main(app: &AppHandle) {
    match setting("on_close").as_str() {
        Some("tray") => to_tray(app),
        Some("quit") => app.exit(0),
        _ if ASKING.swap(true, Ordering::SeqCst) => app.exit(0),
        _ => {
            show_main(app);
            let _ = app.emit_to("main", "closing", ());
        }
    }
}
fn show_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else {
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = open_main(&app, true).map(|w| w.set_focus());
        });
        return;
    };
    thrift(&w, false);
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
}

static ORDER: Mutex<Option<Value>> = Mutex::new(None);
fn deliver(app: &AppHandle, o: Value) {
    let visible = o["view"].is_string();
    if STARTED_UI.load(Ordering::SeqCst) {
        if visible {
            show_main(app)
        }
        let _ = app.emit("order", o);
        return;
    }
    *ORDER.lock().unwrap() = Some(o);
    if app.get_webview_window("main").is_none() {
        let app = app.clone();
        std::thread::spawn(move || drop(open_main(&app, visible)));
    } else if visible {
        show_main(app)
    }
}
static STARTED_UI: AtomicBool = AtomicBool::new(false);

const PLACES: [&str; 7] = ["today", "sofa", "store", "library", "wishlist", "profile", "cinema"];
fn order(args: &[String]) -> Option<Value> {
    args.iter().skip(1).find_map(|a| {
        if let Some(u) = a.strip_prefix("leikora:") {
            let u = u.trim_matches('/');
            if let Some(g) = u.strip_prefix("play/") {
                return percent(g).filter(|v| !v.is_empty()).map(|v| json!({ "play": v }));
            }
            return Some(json!({ "view": PLACES.iter().find(|p| **p == u).unwrap_or(&"library") }));
        }
        let (k, v) = a.split_once('=')?;
        let v = percent(&v.replace('~', "%")).filter(|v| !v.is_empty())?;
        match k {
            "--play" => Some(json!({ "play": v })),
            "--view" => PLACES.contains(&v.as_str()).then(|| json!({ "view": v })),
            _ => None,
        }
    })
}
#[test]
fn startbefehle() {
    let o = |a: &str| order(&["leikora.exe".into(), a.into()]);
    assert_eq!(o("--play=k~C3~BCste~202"), Some(json!({"play": "küste 2"})));
    assert_eq!(o("--view=today"), Some(json!({"view": "today"})));
    assert_eq!(o("leikora://play/k%C3%BCste%202/"), Some(json!({"play": "küste 2"})));
    assert_eq!((o("leikora://sofa/"), o("leikora://was%22")), (Some(json!({"view": "sofa"})), Some(json!({"view": "library"}))));
    assert!(o("--view=settings").is_none() && o("--hintergrund").is_none() && o("--play=").is_none());
}
#[tauri::command]
fn first_order() -> Option<Value> {
    static DONE: AtomicBool = AtomicBool::new(false);
    STARTED_UI.store(true, Ordering::SeqCst);
    if let Some(o) = ORDER.lock().unwrap().take() {
        DONE.store(true, Ordering::Relaxed);
        return Some(o);
    }
    (!DONE.swap(true, Ordering::Relaxed)).then(|| order(&std::env::args().collect::<Vec<_>>())).flatten()
}
#[tauri::command]
fn jump_list(head: String, games: Vec<jumplist::Item>, tasks: Vec<jumplist::Item>) {
    std::thread::spawn(move || {
        if let (Err(e), Some(g)) = (jumplist::show(&head, &games, &tasks), ENGINE.get()) {
            leikora_core::report::note(&g.dir, &format!("Taskleisten-Menü: {e:#}"))
        }
    });
}
#[tauri::command]
async fn shortcut(app: AppHandle, title: String, args: String, png: String) -> Result<(), String> {
    use base64::Engine as _;
    let run = move || -> anyhow::Result<()> {
        let mut icon = String::new();
        if let Some(p) = png.strip_prefix("data:image/png;base64,").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()) {
            let dir = home(&app)?.join("symbole");
            std::fs::create_dir_all(&dir)?;
            let f = dir.join(format!("{}.ico", jumplist::file_name(&title)));
            std::fs::write(&f, jumplist::icon(&p))?;
            icon = f.display().to_string()
        }
        jumplist::save(&jumplist::Item { title, args, icon })
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|_| "Interner Fehler".to_string())?.map_err(|e| {
        if let Some(g) = ENGINE.get() {
            leikora_core::report::note(&g.dir, &format!("Verknüpfung: {e:#}"))
        }
        say("Die Verknüpfung ließ sich nicht anlegen", "The shortcut could not be created").into()
    })
}
#[tauri::command]
fn own_scheme() -> Result<bool, String> {
    leikora_core::sys::own_scheme(true).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn updatable(app: AppHandle) -> bool {
    updater::ready(&app)
}
#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    if playing() {
        return Err(say("Gerade läuft ein Spiel. Beende es zuerst.", "A game is running. Quit it first.").into());
    }
    updater::install(app).await.map_err(|e| {
        if let Some(g) = ENGINE.get() {
            leikora_core::report::note(&g.dir, &format!("Update: {e:#}"))
        }
        say(
            "Das Update ließ sich nicht laden. Versuche es später noch einmal oder lade es von der Download-Seite.",
            "The update could not be loaded. Try again later or get it from the download page.",
        )
        .into()
    })
}
#[tauri::command]
fn hotkey(app: AppHandle, combo: Option<String>) -> Result<bool, String> {
    static ACTIVE: Mutex<String> = Mutex::new(String::new());
    let mut active = ACTIVE.lock().unwrap();
    let Some(c) = combo else { return Ok(!active.is_empty()) };
    let g = app.global_shortcut();
    let _ = g.unregister_all();
    if c.is_empty() {
        active.clear();
        return Ok(false);
    }
    if g.register(c.as_str()).is_err() {
        if !active.is_empty() && g.register(active.as_str()).is_err() {
            active.clear()
        }
        return Err(say("Diese Tasten benutzt schon ein anderes Programm", "Another program already uses these keys").into());
    }
    *active = c;
    Ok(true)
}
#[tauri::command]
fn quick_hide(app: AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
}
#[tauri::command]
async fn quick_show(app: AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn toggle_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            return;
        }
        let _ = w.center();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("opened()");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let Ok(dir) = home(&app) else { return };
        let _ = WebviewWindowBuilder::new(&app, "quick", WebviewUrl::App("quick.html".into()))
            .data_directory(dir)
            .additional_browser_args(tidy::MAIN)
            .title(say("Leikora Schnellstart", "Leikora quick start"))
            .inner_size(620.0, 440.0)
            .center()
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost"))
            .build()
            .map(|w| w.set_focus());
    });
}
#[tauri::command]
fn fullscreen(window: tauri::WebviewWindow, on: bool, zoom: f64) {
    feel_pads(window.app_handle(), on);
    let _ = window.set_fullscreen(on);
    let _ = window.set_zoom(if on { zoom.clamp(0.5, 4.0) } else { 1.0 });
}

#[tauri::command]
fn chrome(window: tauri::WebviewWindow, bg: String, text: String, dark: bool) {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(hwnd: *mut core::ffi::c_void, attr: u32, value: *const u32, size: u32) -> i32;
        }
        let Ok(w) = window.hwnd() else { return };
        for (attr, value) in [(20, Some(dark as u32)), (35, colorref(&bg)), (34, colorref(&bg)), (36, colorref(&text))] {
            if let Some(v) = value {
                unsafe {
                    DwmSetWindowAttribute(w.0 as _, attr, &v, 4);
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (window, colorref(&bg), text, dark);
}

fn colorref(s: &str) -> Option<u32> {
    let n = u32::from_str_radix(s.strip_prefix('#').filter(|x| x.len() == 6)?, 16).ok()?;
    Some((n & 0xff) << 16 | n & 0xff00 | n >> 16)
}
#[test]
fn farbe() {
    assert_eq!(colorref("#10212b"), Some(0x2b2110));
    assert!(colorref("rot").is_none() && colorref("#12").is_none());
}

const OLD: [&str; 3] = ["de.scarala.leikora", "de.scarala.playfolio", "de.scarala.spielregal"];

fn home(app: &AppHandle) -> tauri::Result<std::path::PathBuf> {
    let local = app.path().local_data_dir()?;
    Ok(match leikora_core::sys::packaged() {
        Some(p) => local.join("Packages").join(p).join("LocalState").join("data"),
        None => local.join("Leikora").join("data"),
    })
}
fn bring(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let db = "bibliothek.db";
    if to.join(db).exists() || !from.join(db).exists() {
        return Ok(());
    }
    let part = to.with_extension("neu");
    let _ = std::fs::remove_dir_all(&part);
    tidy::copy(from, &part)?;
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&part, to)
}
fn take_over(local: &std::path::Path, dir: &std::path::Path, tries: u32) -> bool {
    let db = "bibliothek.db";
    if dir.join(db).exists() {
        return true;
    }
    let Some(old) = OLD.iter().map(|n| local.join(n)).find(|d| d.join(db).exists()) else { return true };
    let _ = dir.parent().map(std::fs::create_dir_all);
    let _ = std::fs::remove_dir(dir);
    for n in 0..tries {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(250))
        }
        if !dir.exists() && std::fs::rename(&old, dir).is_ok() {
            return true;
        }
    }
    if std::fs::create_dir_all(dir).is_err() || std::fs::rename(old.join(db), dir.join(db)).is_err() {
        return false;
    }
    for e in std::fs::read_dir(&old).into_iter().flatten().flatten() {
        let _ = std::fs::rename(e.path(), dir.join(e.file_name()));
    }
    true
}

fn own_window(label: &str) -> bool {
    ["main", "quick"].contains(&label)
}

fn main() {
    #[cfg(all(windows, target_env = "gnu"))]
    gnu::init();
    let r = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| match order(&args) {
            Some(o) => deliver(app, o),
            None => show_main(app),
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, e| {
                    if e.state() == ShortcutState::Pressed {
                        toggle_quick(app)
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("bild", |ctx, req, done| {
            let ok = ctx.webview_label() == "main";
            let id = req.uri().path().trim_matches('/').to_string();
            let far = req.uri().query().and_then(|q| percent(q.strip_prefix("u=")?)).filter(|_| ["netz", "live"].contains(&id.as_str()));
            let live = id == "live";
            let known = own_window(ctx.webview_label());
            std::thread::spawn(move || {
                if let Some(u) = far {
                    let r = tauri::http::Response::builder();
                    let r = match ENGINE.get().filter(|_| known).and_then(|e| if live { e.art_live(&u) } else { e.art(&u) }) {
                        Some((kind, b)) => r.header("Content-Type", kind).header("Cache-Control", if live { "no-store" } else { "max-age=86400" }).body(b),
                        None => r.status(404).body(vec![]),
                    };
                    if let Ok(r) = r {
                        done.respond(r)
                    }
                    return;
                }
                let p = ENGINE.get().filter(|_| ok).and_then(|e| e.shot(&id));
                let kind = match p.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
                    "png" => "image/png",
                    "webp" => "image/webp",
                    _ => "image/jpeg",
                };
                let r = tauri::http::Response::builder().header("Content-Type", kind).header("Cache-Control", "max-age=3600");
                let r = match p.and_then(|p| std::fs::read(p).ok()) {
                    Some(b) => r.body(b),
                    None => r.status(404).body(vec![]),
                };
                if let Ok(r) = r {
                    done.respond(r)
                }
            });
        })
        .invoke_handler({
            let all: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![api, ready, pick_exe, pick_dir, chrome, hotkey, quick_hide, quick_show, fullscreen, closing, jump_list, first_order, shortcut, own_scheme, updatable, update_install]);
            move |i| {
                if own_window(i.message.webview_ref().label()) {
                    return all(i);
                }
                i.resolver.reject("Dieses Fenster darf nicht mit Leikora sprechen");
                true
            }
        })
        .setup(|app| {
            let (dir, local) = (home(app.handle())?, app.path().local_data_dir()?);
            let first = !dir.join("bibliothek.db").exists();
            if leikora_core::sys::packaged().is_some() {
                if let Err(e) = bring(&local.join("Leikora").join("data"), &dir) {
                    eprintln!("{e}")
                }
            } else if !take_over(&local, &dir, 32) {
                let h = app.handle().clone();
                app.dialog()
                    .message("Eine ältere Version läuft noch. Beende sie, auch im Infobereich neben der Uhr, und starte Leikora dann noch einmal. Deine Bibliothek zieht dabei um.\n\nAn older version is still running. Quit it, also in the notification area, and start Leikora again. Your library then moves along.")
                    .title(APP_NAME)
                    .show(move |_| h.exit(0));
                return Ok(());
            }
            std::fs::create_dir_all(&dir)?;
            if first {
                let (from, to) = (local.join(OLD[0]).join("symbole"), dir.join("symbole"));
                std::thread::spawn(move || jumplist::move_icons(&from, &to));
            }
            leikora_core::sys::adopt_autostart();
            let _ = leikora_core::sys::own_scheme(false);
            let host = Arc::new(Desktop { app: app.handle().clone(), dir: dir.clone() });
            tidy::start(&dir, OLD.map(|n| local.join(n)));
            let log = dir.clone();
            let old = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |p| {
                leikora_core::report::note(&log, &format!("Absturz: {p}"));
                old(p)
            }));
            if leikora_core::sys::installed() {
                jumplist::name_process(&app.config().identifier)
            }
            let _ = ENGINE.set(Engine::new(dir, host, None)?);
            if let Some(e) = ENGINE.get() {
                e.keep_autostart()
            }
            let auto = std::env::args().any(|a| a == "--hintergrund") || leikora_core::sys::from_task();
            let how = setting("start_as");
            let small = auto && how == "min";
            let silent = auto && !small && how != "open";
            let menu = tray_menu(app.handle())?;
            let mut t = TrayIconBuilder::with_id("tray")
                .tooltip(APP_NAME)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show_main(app),
                    "quick" => toggle_quick(app),
                    _ => app.exit(0),
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(t.app_handle())
                    }
                });
            if let Some(i) = app.default_window_icon() {
                t = t.icon(i.clone())
            }
            let _ = t.build(app)?.set_visible(silent || setting("on_close") == "tray");
            let keys = setting("hotkey");
            let _ = hotkey(app.handle().clone(), Some(keys.as_str().unwrap_or("Ctrl+Alt+KeyP").to_string()));
            if silent {
                ready()
            } else {
                let w = open_main(app.handle(), !small)?;
                if small {
                    let _ = w.minimize();
                    let _ = w.show();
                }
            }
            Ok(())
        })
        .on_window_event(|w, e| match (w.label(), e) {
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                close_main(w.app_handle());
            }
            ("main", WindowEvent::Destroyed) => w.app_handle().exit(0),
            ("main", WindowEvent::Focused(on)) => {
                if let Some(m) = w.app_handle().get_webview_window("main") {
                    thrift(&m, !on && playing())
                }
            }
            ("quick", WindowEvent::Focused(false)) => {
                let _ = w.hide();
            }
            _ => {}
        })
        .build(tauri::generate_context!());
    match r {
        Ok(app) => app.run(|_, e| {
            if let RunEvent::ExitRequested { code: None, api, .. } = e {
                api.prevent_exit()
            }
        }),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
#[test]
fn prozent() {
    assert_eq!(percent("%7B%22a%22%3A%22%C3%A4%22%7D").unwrap(), "{\"a\":\"ä\"}");
    assert!(percent("%zz").is_none() && percent("%4").is_none());
}
#[test]
fn mitbringen() {
    let b = std::env::temp_dir().join(format!("pf-mitbringen-{}", std::process::id()));
    let (from, to) = (b.join("Leikora/data"), b.join("Packages/x/LocalState/data"));
    bring(&from, &to).unwrap();
    assert!(!to.exists());
    for (f, t) in [
        ("bibliothek.db", "alt"),
        ("anmeldung/gog/EBWebView/Default/Network/Cookies", "k"),
        ("EBWebView/Default/Cache/f", "viel"),
        ("EBWebView/ShaderCache/f", "viel"),
    ] {
        std::fs::create_dir_all(from.join(f).parent().unwrap()).unwrap();
        std::fs::write(from.join(f), t).unwrap()
    }
    bring(&from, &to).unwrap();
    assert!(to.join("anmeldung/gog/EBWebView/Default/Network/Cookies").is_file() && from.join("bibliothek.db").is_file());
    assert!(!to.join("EBWebView/Default/Cache").exists() && !to.join("EBWebView/ShaderCache").exists());
    std::fs::write(from.join("bibliothek.db"), "anders").unwrap();
    bring(&from, &to).unwrap();
    assert_eq!(std::fs::read_to_string(to.join("bibliothek.db")).unwrap(), "alt");
    let _ = std::fs::remove_dir_all(b);
}
#[test]
fn umzug() {
    let b = std::env::temp_dir().join(format!("pf-umzug-{}", std::process::id()));
    let read = |d: &std::path::Path| std::fs::read_to_string(d.join("bibliothek.db")).unwrap();
    for (n, name) in OLD.iter().enumerate() {
        let (local, old) = (b.join(n.to_string()), b.join(n.to_string()).join(name));
        let new = local.join("Leikora/data");
        std::fs::create_dir_all(old.join("anmeldung/steam")).unwrap();
        std::fs::create_dir_all(local.join("Leikora")).unwrap();
        std::fs::write(local.join("Leikora/leikora.exe"), "x").unwrap();
        std::fs::write(old.join("bibliothek.db"), "alt").unwrap();
        if n == 1 {
            std::fs::create_dir_all(new.join("EBWebView")).unwrap()
        }
        assert!(take_over(&local, &new, 1));
        assert!(new.join("anmeldung/steam").is_dir() && read(&new) == "alt" && !old.join("bibliothek.db").exists());
        assert!(local.join("Leikora/leikora.exe").is_file());
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("bibliothek.db"), "anders").unwrap();
        assert!(take_over(&local, &new, 1) && read(&new) == "alt");
    }
    let _ = std::fs::remove_dir_all(b);
}
