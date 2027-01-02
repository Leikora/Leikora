#[path = "mock.rs"]
mod mock;
use serde_json::{json, Value};
const SHELF: &[(&str, &str, &str, i64, i64, &str, i64)] = &[
    ("620", "Portal 2", "steam", 34, 12, "done", 5),
    ("1145360", "Hades", "steam", 96, 0, "playing", 5),
    ("413150", "Stardew Valley", "steam", 212, 3, "playing", 5),
    ("367520", "Hollow Knight", "gog", 61, 6, "done", 5),
    ("504230", "Celeste", "epic", 18, 45, "done", 4),
    ("292030", "The Witcher 3: Wild Hunt", "gog", 148, 20, "done", 5),
    ("632470", "Disco Elysium", "gog", 41, 70, "done", 5),
    ("753640", "Outer Wilds", "epic", 27, 9, "done", 5),
    ("1091500", "Cyberpunk 2077", "gog", 89, 2, "playing", 4),
    ("1245620", "ELDEN RING", "steam", 134, 5, "playing", 5),
    ("105600", "Terraria", "steam", 76, 130, "", 0),
    ("548430", "Deep Rock Galactic", "steam", 58, 4, "", 4),
    ("1086940", "Baldur's Gate 3", "steam", 121, 1, "playing", 5),
    ("264710", "Subnautica", "epic", 33, 90, "done", 4),
    ("427520", "Factorio", "steam", 187, 8, "", 5),
    ("588650", "Dead Cells", "steam", 44, 33, "", 4),
    ("646570", "Slay the Spire", "steam", 68, 15, "", 5),
    ("1174180", "Red Dead Redemption 2", "epic", 72, 60, "done", 5),
    ("1794680", "Vampire Survivors", "xbox", 29, 25, "done", 4),
    ("1092790", "Inscryption", "steam", 14, 200, "done", 4),
    ("653530", "Return of the Obra Dinn", "steam", 9, 160, "done", 5),
    ("1057090", "Ori and the Will of the Wisps", "xbox", 16, 48, "done", 4),
    ("383870", "Firewatch", "gog", 5, 300, "done", 4),
    ("268910", "Cuphead", "steam", 22, 110, "dropped", 3),
    ("526870", "Satisfactory", "epic", 83, 7, "playing", 4),
    ("275850", "No Man's Sky", "steam", 39, 75, "", 3),
    ("870780", "Control Ultimate Edition", "epic", 21, 95, "done", 4),
    ("782330", "DOOM Eternal", "xbox", 24, 40, "done", 4),
    ("1593500", "God of War", "steam", 36, 28, "done", 5),
    ("1449560", "Metro Exodus Enhanced Edition", "epic", 0, 0, "planned", 0),
    ("1237970", "Titanfall 2", "ea", 12, 180, "done", 5),
    ("1328670", "Mass Effect Legendary Edition", "ea", 93, 52, "done", 5),
    ("242760", "The Forest", "steam", 0, 0, "planned", 0),
    ("739630", "Phasmophobia", "steam", 47, 11, "", 4),
    ("1426210", "It Takes Two", "ea", 13, 85, "done", 5),
    ("812140", "Assassin's Creed Odyssey", "ubisoft", 65, 140, "dropped", 3),
];
fn shelf(e: &std::sync::Arc<leikora_core::engine::Engine>) {
    use leikora_core::model::Entry;
    let (now, base) = (leikora_core::sys::now(), "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps");
    for p in ["steam", "epic", "gog", "xbox", "ea", "ubisoft"] {
        let l: Vec<Entry> = SHELF
            .iter()
            .filter(|g| g.2 == p)
            .map(|g| {
                let all = 12 + g.0.len() as i64 * 6 + g.3 % 11;
                Entry {
                    platform: p.into(),
                    id: g.0.into(),
                    title: g.1.into(),
                    owned: true,
                    installed: g.4 < 10 && g.3 > 0,
                    size: (g.4 < 10 && g.3 > 0).then_some((6 + g.3 as u64 % 80) << 30),
                    cover: Some(format!("{base}/{}/library_600x900.jpg", g.0)),
                    hero: Some(format!("{base}/{}/library_hero.jpg", g.0)),
                    playtime_min: g.3 as u64 * 60,
                    last_played: (g.3 > 0).then_some(now - g.4 * 86400 - 5400),
                    extra: if g.3 > 0 { json!({"ach": [(all * (30 + g.6 * 12) / 100).min(all), all]}) } else { json!({}) },
                    ..Default::default()
                }
            })
            .collect();
        e.ctx.db.replace_platform(p, &l).unwrap();
    }
    let keys: Vec<Value> = e.call("library", json!({})).unwrap().as_array().unwrap().clone();
    let key = |t: &str| keys.iter().find(|k| k["title"] == t).unwrap()["key"].as_str().unwrap().to_string();
    for (n, g) in SHELF.iter().enumerate() {
        let mut m = json!({"favorite": g.6 == 5 && g.3 > 90});
        if !g.5.is_empty() {
            m["status"] = json!(g.5)
        }
        if g.5 == "done" {
            m["done_at"] = json!(now - g.4 * 86400)
        }
        if g.6 > 0 {
            m["rating"] = json!(g.6)
        }
        e.call("meta", json!({"key": key(g.1), "set": m})).unwrap();
        for i in 0..(g.3 / 4).min(40) {
            let day = g.4 + i * (2 + n as i64 % 5);
            e.ctx.db.add_session(&key(g.1), g.2, now - day * 86400 - 7200 - (i * 37 % 4) * 3600, 2400 + (i * 911 + n as i64 * 577) % 9000).unwrap();
        }
    }
    e.ctx.db.set_kv("track_since", &(now - 360 * 86400)).unwrap();
    e.call("settings", json!({"set": {"lang": "en", "country": "US", "setup_done": true, "tour_done": true}})).unwrap();
}
fn crowd(e: &std::sync::Arc<leikora_core::engine::Engine>, n: usize) {
    use leikora_core::model::Entry;
    let now = leikora_core::sys::now();
    for (i, p) in ["steam", "epic", "gog", "xbox"].into_iter().enumerate() {
        let mut l: Vec<Entry> = e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == p).collect();
        l.extend((i..n).step_by(4).map(|k| {
            let id = format!("{}", 900_000 + k);
            Entry {
                platform: p.into(),
                title: format!(
                    "{} {} {k}",
                    ["Alte", "Blaue", "Dunkle", "Ferne", "Kleine", "Letzte", "Stille", "Wilde"][k * 7 % 8],
                    ["Festung", "Insel", "Reise", "Stadt", "Werft"][k * 3 % 5]
                ),
                owned: true,
                cover: Some(format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/library_600x900.jpg")),
                hero: Some(format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/library_hero.jpg")),
                playtime_min: (k * 37 % 900) as u64,
                last_played: (k % 3 == 0).then_some(now - k as i64 * 40_000),
                extra: json!({"ach": [k % 20, 40], "since": now - k as i64 * 50_000}),
                id,
                ..Default::default()
            }
        }));
        e.ctx.db.replace_platform(p, &l).unwrap();
    }
}
fn main() {
    *mock::RELEASE.lock().unwrap() = "0.8.0".into();
    let d = std::env::temp_dir().join("leikora-vorschau");
    let _ = std::fs::remove_dir_all(&d);
    mock::DEMO.store(true, std::sync::atomic::Ordering::SeqCst);
    mock::FAMILY.store(1, std::sync::atomic::Ordering::SeqCst);
    let (e, _) = mock::engine(&d);
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "bilder" {
        println!("Anbieter {}", mock::upstream());
        shelf(&e)
    } else if mode != "leer" {
        for p in ["steam", "epic", "gog", "ea", "battlenet", "amazon", "playstation", "nintendo"] {
            e.call("login", json!({"platform": p})).unwrap();
            e.call("sync", json!({"platform": p})).unwrap();
        }
        mock::pc_more(&d);
        e.call("login", json!({"platform": "humble"})).unwrap();
        for p in ["humble", "riot", "hoyoplay", "wargaming", "paradox", "minecraft", "indiegala"] {
            e.call("sync", json!({"platform": p})).unwrap();
        }
        e.call("login_code_poll", json!({"platform": "xbox", "device": "dev"})).unwrap();
        for p in ["xbox", "ubisoft", "rockstar"] {
            e.call("sync", json!({"platform": p})).unwrap();
        }
        e.call("wish_set", json!({"title": "Moorgeister", "steam": "1009", "target": 12.0})).unwrap();
        e.call("wish_check", json!({})).unwrap();
        let now = leikora_core::sys::now();
        let keys = ["runen and ruinen", "synthwave racer", "moorgeister", "hafenmeister 2", "pixelpunk"];
        for i in 0..150i64 {
            if (i * 7 + i / 5) % 3 == 0 {
                continue;
            }
            let k = keys[(i * i % 7 % 5) as usize];
            e.ctx.db.add_session(k, "steam", now - i * 86400 - (i * 37 % 5) * 3600, 1500 + (i * 911 % 9000)).unwrap();
        }
        e.ctx.db.set_kv("track_since", &(now - 150 * 86400)).unwrap();
        let mut l: Vec<_> = e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == "steam").collect();
        for x in l.iter_mut().filter(|x| x.id == "1009") {
            (x.installed, x.install_dir, x.size) = (true, Some("G:/Steam/steamapps/common/Moorgeister".into()), Some(43 << 30))
        }
        e.ctx.db.replace_platform("steam", &l).unwrap();
        let id = e.ctx.db.add_session("moorgeister", "gog", now - 9000, 5400).unwrap();
        e.ctx.db.set_session(id, 5400, 2400).unwrap();
        for (k, m) in [
            ("runen and ruinen", json!({"status": "playing", "rating": 5})),
            ("synthwave racer", json!({"status": "done", "done_at": now - 20 * 86400, "rating": 4})),
            ("hafenmeister 2", json!({"status": "planned"})),
            ("moorgeister", json!({"status": "dropped"})),
        ] {
            e.call("meta", json!({"key": k, "set": m})).unwrap();
        }
        for (t, k, amount, ago, ingame) in [
            ("Runen & Ruinen", "runen and ruinen", 24.99, 40, false),
            ("Synthwave Racer", "synthwave racer", 9.99, 100, false),
            ("Sternenwerft", "sternenwerft", 39.99, 200, false),
            ("Moorgeister", "moorgeister", 14.49, 10, false),
            ("Laternen-Paket", "moorgeister", 4.99, 6, true),
        ] {
            e.call("order_set", json!({"order": {"title": t, "keys": [k], "amount": amount, "currency": "EUR", "at": now - ago * 86400, "ingame": ingame}}))
                .unwrap();
        }
        for i in 0..12i64 {
            let c = rusqlite::Connection::open(d.join("daten/bibliothek.db")).unwrap();
            c.execute(
                "INSERT INTO prices VALUES('moorgeister',?,?,'EUR','GOG')",
                rusqlite::params![now - (12 - i) * 20 * 86400, [29.99, 29.99, 14.99, 29.99, 19.99, 29.99, 29.99, 9.99, 29.99, 24.99, 29.99, 14.99][i as usize]],
            )
            .unwrap();
        }
        e.call(
            "lists_set",
            json!({"lists": [
                {"id": "a", "name": "Für den Winter", "keys": ["moorgeister", "leuchtfeuer"]},
                {"id": "b", "name": "Koop-Abend", "keys": [], "rule": {"mode": "coop"}}
            ]}),
        )
        .unwrap();
        e.call("settings", json!({"set": {"budget": 150, "subs": ["gamepass"]}})).unwrap();
        for g in ["Runen & Ruinen", "Synthwave Racer", "Hafenmeister 2", "Moorgeister", "Leuchtfeuer", "Pixelpunk", "Sternenwerft"] {
            let _ = e.call("playtimes", json!({"title": g}));
        }
        e.call("emulators_set", json!({"list": mock::roms(&d)})).unwrap();
        e.fill_facts();
        for (i, (k, m, t)) in [
            ("moorgeister", 4, "Endlich den Moorkönig besiegt. Drei Abende hat das gedauert, aber die Musik dabei!"),
            ("runen and ruinen", 2, "Nur kurz aufgeräumt."),
            ("moorgeister", 1, "Im Sumpf festgesteckt und alles verloren."),
            ("synthwave racer", 3, "Neue Bestzeit auf der Küstenstraße."),
        ]
        .iter()
        .enumerate()
        {
            e.call("diary_set", json!({"key": k, "mood": m, "text": t, "at": now - i as i64 * 9 * 86400})).unwrap();
        }
    }
    if let Some(n) = std::env::var("TEST_CROWD").ok().and_then(|n| n.parse().ok()) {
        crowd(&e, n)
    }
    if std::env::var_os("TEST_FRONT").is_some() {
        e.clone().background()
    }
    let s = std::sync::Arc::new(tiny_http::Server::http("127.0.0.1:8787").unwrap());
    println!("http://127.0.0.1:8787");
    let t: Vec<_> = (0..6)
        .map(|_| {
            let (s, e) = (s.clone(), e.clone());
            std::thread::spawn(move || {
                for mut r in s.incoming_requests() {
                    let u = r.url().split('?').next().unwrap().to_string();
                    if u == "/api" {
                        let mut b = String::new();
                        let _ = r.as_reader().read_to_string(&mut b);
                        let v: Value = serde_json::from_str(&b).unwrap_or_default();
                        let o = match e.call(v["method"].as_str().unwrap_or(""), v["args"].clone()) {
                            Ok(v) => json!({"ok": v}),
                            Err(x) => json!({"err": format!("{x:#}")}),
                        };
                        let _ = r.respond(tiny_http::Response::from_string(o.to_string()));
                        continue;
                    }
                    if u == "/netz" || u == "/live" {
                        let far = url::Url::parse(&format!("http://x{}", r.url())).unwrap().query_pairs().next().unwrap().1.into_owned();
                        let _ = r.respond(tiny_http::Response::empty(302).with_header(tiny_http::Header::from_bytes("Location", far).unwrap()));
                        continue;
                    }
                    if let Some(id) = u.strip_prefix("/bild/") {
                        let _ = r.respond(
                            tiny_http::Response::from_data(e.shot(id).and_then(|p| std::fs::read(p).ok()).unwrap_or_default())
                                .with_header(tiny_http::Header::from_bytes("Content-Type", "image/png").unwrap()),
                        );
                        continue;
                    }
                    let f = if u == "/" { "index.html" } else { u.trim_start_matches('/') };
                    let f = if f.contains("..") { "" } else { f };
                    let ct = if f.ends_with("css") {
                        "text/css"
                    } else if f.ends_with("js") {
                        "text/javascript"
                    } else if f.ends_with("woff2") {
                        "font/woff2"
                    } else {
                        "text/html"
                    };
                    let _ = r.respond(
                        tiny_http::Response::from_data(std::fs::read(format!("ui/{f}")).unwrap_or_default())
                            .with_header(tiny_http::Header::from_bytes("Content-Type", ct).unwrap()),
                    );
                }
            })
        })
        .collect();
    for t in t {
        let _ = t.join();
    }
}
