use base64::Engine;
use leikora_core::{browse, db::Db, http::Http, platforms::Ctx, profile, radar, store};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc,
    },
    time::Duration,
};

const DIR: &str = "docs/screens";
pub const VIEWS: &[(&str, &str, &str)] = &[
    ("library", "Library", "go('library')"),
    ("store", "Store", "go('store')"),
    ("sofa", "Sofa mode", "S.sofa=true;go('sofa')"),
    ("time", "Where your time went", "go('profile','home')"),
    ("stats", "Statistics", "go('profile','stats')"),
    ("today", "What should I play today?", "go('today')"),
    ("year", "Year in review", "go('profile','year')"),
];
type Res<T> = Result<T, Box<dyn std::error::Error>>;

pub fn file(name: &str) -> PathBuf {
    Path::new(DIR).join(format!("{name}.png"))
}
fn edge() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("LEIKORA_BROWSER") {
        return Some(p.into());
    }
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().find_map(|k| {
        let base = PathBuf::from(std::env::var_os(k)?);
        ["Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe"].iter().map(|p| base.join(p)).find(|p| p.is_file())
    })
}
fn param(url: &str) -> String {
    url::Url::parse(&format!("http://x{url}")).ok().and_then(|u| u.query_pairs().next().map(|q| q.1.into_owned())).unwrap_or_default()
}
fn shop(ctx: &Ctx, m: &str, a: &Value) -> Option<Value> {
    let list = |k: &str| a[k].as_array().into_iter().flatten().filter_map(|i| i.as_str().map(str::to_string)).collect::<Vec<_>>();
    let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let v = match m {
        "store_home" => store::home(ctx),
        "browse" => browse::page(ctx, &text("shop"), &a["filter"], a["from"].as_u64().unwrap_or(0), false),
        "store_pool" => store::pool(ctx, &text("shop")),
        "gems" => browse::gems(ctx).map(|g| json!(g)),
        "freebies" => profile::freebies(ctx, false),
        "heroes" => Ok(store::heroes(ctx, &text("steam"), &text("title"))),
        "radar" => Ok(radar::states(ctx, &list("ids"))),
        "store_tags" => Ok(store::tags_of(ctx, &list("ids"))),
        "calendar" => Ok(json!([])),
        "replay" => Ok(json!({"years": {}, "names": {}})),
        _ => return None,
    };
    Some(v.map_or_else(|e| json!({"err": format!("{e:#}")}), |v| json!({"ok": v})))
}
fn page(url: &str, at: i64) -> String {
    let step = VIEWS.iter().find(|v| v.0 == param(url)).map_or("", |v| v.2);
    let html = std::fs::read_to_string("ui/index.html").unwrap_or_default();
    let at = if param(url) == "store" { leikora_core::sys::now() } else { at };
    let clock = format!("<script>(()=>{{const O=Date,d={at}000-O.now();window.Date=class extends O{{constructor(...a){{a.length?super(...a):super(O.now()+d)}}static now(){{return O.now()+d}}}}}})()</script></head>");
    let drive = format!("<script>(()=>{{const t=setInterval(()=>{{if(!document.querySelector('.card'))return;clearInterval(t);{step};let n=0;const w=setInterval(()=>{{if(document.querySelector('#main .loading')){{n=0;return}}if(++n<10)return;clearInterval(w);fetch('/api',{{method:'POST',body:JSON.stringify({{method:'bild_da'}})}})}},100)}},100)}})()</script></body>");
    html.replacen("</head>", &clock, 1).replacen("</body>", &drive, 1)
}

pub fn take() -> Res<()> {
    let browser = edge().ok_or("Weder Edge noch Chrome gefunden")?;
    let data: Value = serde_json::from_str(include_str!("shots.json"))?;
    let fresh = std::env::current_dir()?.join("dist/screens");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh)?;
    let ctx = Arc::new(Ctx { db: Arc::new(Db::open(&fresh.join("store.db"))?), http: Arc::new(Http::new(std::env::var("LEIKORA_MOCK").ok())?) });
    ctx.db.set_kv("settings", &json!({"lang": "en", "country": "US"}))?;
    let http = reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).build()?;
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?);
    let port = server.server_addr().to_ip().ok_or("Kein Port")?.port();
    let mute: Arc<std::sync::Mutex<std::collections::BTreeSet<String>>> = Default::default();
    let (lost, whole) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (good, bad, end) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let known: Arc<std::sync::Mutex<std::collections::HashMap<String, Option<(String, Vec<u8>)>>>> = Default::default();
    let threads: Vec<_> = (0..12)
        .map(|_| {
            let whole = whole.clone();
            let (mute, ctx, lost, server, http, data, good, bad, end, known) =
                (mute.clone(), ctx.clone(), lost.clone(), server.clone(), http.clone(), data.clone(), good.clone(), bad.clone(), end.clone(), known.clone());
            std::thread::spawn(move || {
                let load = |u: &str| -> Option<(String, Vec<u8>)> {
                    if let Some(k) = known.lock().unwrap().get(u) {
                        return k.clone();
                    }
                    let far = std::env::var("LEIKORA_ART").map_or(u.to_string(), |a| u.replacen("https://", &a, 1));
                    let got = http.get(far).send().ok().filter(|r| u.starts_with("https://") && r.status().is_success()).and_then(|r| {
                        let kind = r.headers().get("content-type")?.to_str().ok()?.to_string();
                        Some((kind, r.bytes().ok()?.to_vec())).filter(|g| g.0.starts_with("image/"))
                    });
                    if got.is_some() { &good } else { &bad }.fetch_add(1, SeqCst);
                    known.lock().unwrap().insert(u.into(), got.clone());
                    got
                };
                while !end.load(SeqCst) {
                    let Ok(Some(mut r)) = server.recv_timeout(Duration::from_millis(200)) else { continue };
                    let (url, path) = (r.url().to_string(), r.url().split('?').next().unwrap_or("").to_string());
                    let (kind, body) = match path.as_str() {
                        "/" => ("text/html; charset=utf-8".to_string(), page(&url, data["at"].as_i64().unwrap_or(0)).into_bytes()),
                        "/api" => {
                            let mut b = String::new();
                            let _ = r.as_reader().read_to_string(&mut b);
                            let q: Value = serde_json::from_str(&b).unwrap_or_default();
                            let m = q["method"].as_str().unwrap_or("");
                            whole.fetch_or(m == "bild_da", SeqCst);
                            if let Some(v) = shop(&ctx, m, &q["args"]) {
                                if v["err"].is_string() && ["store_home", "gems"].contains(&m) {
                                    lost.store(true, SeqCst)
                                }
                                if v["err"].is_string() && m == "browse" {
                                    mute.lock().unwrap().insert(q["args"]["shop"].as_str().unwrap_or("").to_string());
                                }
                                let _ = r.respond(tiny_http::Response::from_string(v.to_string()));
                                continue;
                            }
                            let v = match m {
                                "image_data" => load(q["args"]["url"].as_str().unwrap_or(""))
                                    .map(|(k, d)| json!(format!("data:{k};base64,{}", base64::engine::general_purpose::STANDARD.encode(d))))
                                    .unwrap_or(Value::Null),
                                "state" => {
                                    let (mut s, mute) = (data["api"][m].clone(), mute.lock().unwrap());
                                    for p in s["platforms"].as_array_mut().into_iter().flatten().filter(|p| p["id"].as_str().is_some_and(|i| mute.contains(i)))
                                    {
                                        p["shown"] = json!(false)
                                    }
                                    s["settings"]["dealers_off"] = json!(*mute);
                                    s["settings"]["news_seen"] = s["version"].clone();
                                    s
                                }
                                _ => data["api"][m].clone(),
                            };
                            ("application/json".into(), json!({"ok": v}).to_string().into_bytes())
                        }
                        "/netz" | "/live" => match load(&param(&url)) {
                            Some(g) => g,
                            None => {
                                let _ = r.respond(tiny_http::Response::empty(404));
                                continue;
                            }
                        },
                        p if p.contains("..") => (String::new(), vec![]),
                        p => {
                            let kind = match p.rsplit('.').next() {
                                Some("css") => "text/css",
                                Some("js") => "text/javascript",
                                Some("woff2") => "font/woff2",
                                _ => "text/plain",
                            };
                            (kind.into(), std::fs::read(format!("ui{p}")).unwrap_or_default())
                        }
                    };
                    let _ = r.respond(tiny_http::Response::from_data(body).with_header(tiny_http::Header::from_bytes("Content-Type", kind).unwrap()));
                }
            })
        })
        .collect();
    let profile = std::env::temp_dir().join(format!("leikora-bilder-{}", std::process::id()));
    let mut result = Ok(());
    for (name, title, _) in VIEWS {
        let out = fresh.join(format!("{name}.png"));
        let shoot = || {
            let ok = Command::new(&browser)
                .args([
                    "--headless=new",
                    "--disable-gpu",
                    "--no-first-run",
                    "--disable-extensions",
                    "--hide-scrollbars",
                    "--lang=en-US",
                    "--force-device-scale-factor=1",
                    "--window-size=1600,1000",
                    "--timeout=40000",
                    "--virtual-time-budget=20000",
                ])
                .args(std::env::var("LEIKORA_BROWSER_ARGS").iter().flat_map(|a| a.split(' ')))
                .arg(format!("--user-data-dir={}", profile.display()))
                .arg(format!("--screenshot={}", out.display()))
                .arg(format!("http://127.0.0.1:{port}/?bild={name}"))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            ok.is_ok_and(|s| s.success()) && std::fs::metadata(&out).is_ok_and(|m| m.len() > 60_000)
        };
        if *name == "store" {
            shoot();
            lost.store(false, SeqCst);
            if !shoot() || lost.load(SeqCst) {
                println!("  Den Store gibt es diesmal nicht als Bild");
                let _ = std::fs::remove_file(&out);
            } else {
                println!("  {title}")
            }
            continue;
        }
        let done = || {
            whole.store(false, SeqCst);
            shoot() && whole.load(SeqCst)
        };
        if !(0..3).any(|_| done()) {
            result = Err(format!("„{title}“ hat nicht geklappt").into());
            break;
        }
        println!("  {title}");
    }
    end.store(true, SeqCst);
    for t in threads {
        let _ = t.join();
    }
    let _ = std::fs::remove_dir_all(profile);
    let (g, b) = (good.load(SeqCst), bad.load(SeqCst));
    if result.is_ok() && g < b * 2 + 30 {
        result = Err(format!("Zu wenige Titelbilder geladen ({g} von {})", g + b).into());
    }
    if result.is_ok() {
        std::fs::create_dir_all(DIR)?;
        for v in VIEWS {
            let new = fresh.join(format!("{}.png", v.0));
            if new.is_file() {
                std::fs::copy(new, file(v.0))?;
            }
        }
    }
    result
}

#[allow(unused)]
fn main() -> Res<()> {
    take()
}
