#![allow(dead_code)]
use leikora_core::{
    engine::{Engine, Host},
    model::WebLogin,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

pub const GAMES: &[(&str, &str)] = &[
    ("1001", "Nordwind Chroniken"),
    ("1002", "Hafenmeister 2"),
    ("1003", "Leuchtfeuer™"),
    ("1004", "Synthwave Racer"),
    ("1005", "Tiefsee Kolonie"),
    ("1006", "Runen & Ruinen"),
    ("1007", "Pixelpunk"),
    ("1008", "Sternenwerft"),
    ("1009", "Moorgeister"),
    ("1010", "Kellerkinder"),
    ("1011", "Gleis 9"),
    ("1012", "Wolkenfabrik"),
];
const TAGS: &[(u32, &str)] = &[
    (21, "Abenteuer"),
    (122, "Rollenspiel"),
    (9, "Strategie"),
    (1654, "Entspannend"),
    (97376, "Gemütlich"),
    (19, "Action"),
    (1742, "Komplexe Handlung"),
    (1685, "Koop"),
    (699, "Rennspiel"),
    (599, "Simulation"),
    (1667, "Horror"),
    (1664, "Rätsel"),
    (4166, "Atmosphärisch"),
];
const STUDIOS: &[&str] = &["Studio Fjord", "Kontor Games", "Eulenspiel", "Brandung Interactive"];
const ACH: &[(&str, &str)] = &[
    ("Erste Schritte", "Verlasse den Hafen."),
    ("Eisbrecher", "Durchquere die Nordpassage."),
    ("Ohne Kompass", "Beende das Spiel ohne Karte."),
    ("Sammler", "Finde alle Flaschenpost."),
    ("Geheim", "Das bleibt geheim."),
];

pub static SOON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static EXTRA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static JAM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static TROUBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static ONLY_ONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static RELEASE: Mutex<String> = Mutex::new(String::new());
pub static FAMILY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static MATES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static PUSHED: Mutex<Vec<String>> = Mutex::new(vec![]);
fn html(t: String) -> (u16, Value) {
    (200, Value::String(t))
}
fn feed(path: &str) -> (u16, Value) {
    let now = leikora_core::sys::now();
    let show = |id: i64, name: &str, at: i64, n: usize| json!({"id": id, "name": name, "slug": format!("schau-{id}"), "start": at, "end": at + 5400, "watch": "https://www.youtube.com/watch?v=live", "n": n});
    let game = |n: usize, t: &str, on: &[&str], shops: Value| {
        let mut g = json!({"title": t, "image": format!("https://img.test/show{n}.svg"), "on": on, "shops": shops, "genres": if n % 2 == 0 { json!(["horror"]) } else { json!(null) }});
        if n % 3 == 0 {
            g["date"] = json!(["2027-04-08", "2027", "2027-Q1", "2027-02"][n / 3 % 4])
        }
        if n != 4 {
            g["film"] = json!(format!("film{n}"))
        }
        g
    };
    match path.trim_start_matches("/leikora.scarala.de") {
        "/index.json" => (
            200,
            json!({"version": 1, "at": now, "shows": [
                show(5, "EA (E3 2016)", 1465761600, 1), show(4, "Xbox Games Showcase", now - 200 * 86400, 0), show(2, "Nintendo Direct", 1788962400, 0), show(3, "State of Play", now - 80 * 86400, 0),
                show(1, "Winterschau & Freunde", now - 5 * 86400, 14), show(9, "Entwicklerschau", now + 16 * 86400, 0)
            ]}),
        ),
        "/show/1.json" => {
            let mut l: Vec<Value> = GAMES
                .iter()
                .enumerate()
                .map(|(n, g)| {
                    game(
                        n,
                        g.1,
                        if n % 2 == 0 { &["PC (Microsoft Windows)", "Nintendo Switch 2"] } else { &["PC (Microsoft Windows)", "PlayStation 5"] },
                        json!({}),
                    )
                })
                .collect();
            l[2]["shops"] = json!({"steam": "1003", "epic": "leuchtfeuer", "gog": "game/leuchtfeuer", "xbox": "9NABCDEFGHIJ", "playstation": "concept/777"});
            l[3]["shops"] = json!({"gog": "\"><script>"});
            l.push(game(20, "Sternwarte", &["Nintendo Switch"], json!({})));
            l.push(game(22, "Nirgendwo", &["PlayStation 5"], json!({})));
            (200, json!({"id": 1, "games": l}))
        }
        "/show/5.json" => (200, json!({"id": 5, "games": [game(1, "Pixelpunk", &["PC (Microsoft Windows)"], json!([]))]})),
        p if p.starts_with("/show/") => (200, json!({"games": []})),
        _ => (404, json!({})),
    }
}
fn pushed(s: &str) {
    PUSHED.lock().unwrap().push(s.into())
}
fn jwt() -> String {
    format!("e30.{}.x", {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"sub":"7656"}"#)
    })
}

fn app(id: &str) -> Value {
    let n = GAMES.iter().find(|g| g.0 == id).map(|g| g.1).unwrap_or("Unbekannt");
    json!({id: {"success": true, "data": {"name": n, "is_free": false, "short_description": format!("{n}: Erkunde eine raue Küstenwelt, baue deine Siedlung aus und finde heraus, was unter dem Eis liegt."),
    "about_the_game": "<h2>Eine Welt aus Eis</h2><p>Bau, handle, überlebe.<script>window.pwned=1</script><img src=x onerror=\"window.pwned=1\"></p><ul><li>Große offene Welt</li><li>Koop für bis zu vier</li></ul>",
    "header_image": format!("https://img.test/h{id}.svg"), "background_raw": "https://img.test/bg.svg", "genres": [{"description": "Abenteuer"}, {"description": "Strategie"}], "categories": [
        {"description": "Einzelspieler"}, {"description": "Online-Koop"}, {"id": 30, "description": "Steam Workshop"}
    ],
    "developers": ["Studio Fjord"], "publishers": ["Kontor Games"], "release_date": {"date": "14. Okt. 2025", "coming_soon": false}, "metacritic": {"score": 84},
    "screenshots": (0..5).map(|i| json!({
        "path_thumbnail": format!("https://img.test/t{i}.svg"), "path_full": format!("https://img.test/f{i}.svg")
    })).collect::<Vec<_>>(),
    "movies": [{"name": "Trailer", "thumbnail": "https://img.test/m.svg", "hls_h264": "https://img.test/v.m3u8"}],
    "price_overview": {"currency": "EUR", "initial": 2999, "final": 1499, "discount_percent": 50},
    "pc_requirements": {
        "minimum": "<strong>Minimum:</strong><br><ul><li>Windows 10</li><li><strong>Prozessor:</strong> Intel Core i5-8400 / AMD Ryzen 5 2600</li><li><strong>Arbeitsspeicher:</strong> 12 GB RAM</li><li><strong>Grafik:</strong> NVIDIA GeForce GTX 1060 6GB oder AMD Radeon RX 580</li><li><strong>Speicherplatz:</strong> 60 GB verfügbarer Speicherplatz</li></ul>",
        "recommended": "<strong>Empfohlen:</strong><br><ul><li><strong>Prozessor:</strong> Intel Core i7-12700K</li><li><strong>Arbeitsspeicher:</strong> 16 GB RAM</li><li><strong>Grafik:</strong> NVIDIA GeForce RTX 4070</li><li><strong>Speicherplatz:</strong> 60 GB verfügbarer Speicherplatz</li></ul>"
    }}}})
}

fn day(n: i64) -> (String, String) {
    let z = leikora_core::sys::now() / 86400 + n + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    (format!("{y}-{m:02}-{d:02}"), format!("{d:02}.{m:02}.{y}"))
}

fn route(path: &str, method: &str, body: &str) -> (u16, Value) {
    let (p, q) = path.split_once('?').unwrap_or((path, ""));
    let v = match p {
        "/api.steampowered.com/IPlayerService/GetOwnedGames/v1/" if q.contains("steamid=803") => json!({"response": {}}),
        "/api.steampowered.com/IPlayerService/GetOwnedGames/v1/" if q.contains("steamid=80") => json!({"response": {"games": [
            {"appid": 1002, "playtime_forever": 900}, {"appid": 1006, "playtime_forever": 4100}, {"appid": 1003, "playtime_forever": 0},
            {"appid": 4444, "playtime_forever": 5}
        ]}}),
        "/api.steampowered.com/IPlayerService/GetOwnedGames/v1/" => json!({"response": {
            "game_count": 9,
            "games": GAMES[..9].iter().enumerate().map(|(i, g)| json!({
                "appid": g.0.parse::<u32>().unwrap(), "name": g.1,
                "playtime_forever": i * 137 + EXTRA.load(std::sync::atomic::Ordering::SeqCst) * (i == 5) as usize, "rtime_last_played": 1790000000 + i * 90000
            })).collect::<Vec<_>>()
        }}),
        "/api.steampowered.com/IFamilyGroupsService/GetFamilyGroupForUser/v1/" => match FAMILY.load(std::sync::atomic::Ordering::SeqCst) {
            0 => json!({"response": {"is_not_member_of_any_group": true}}),
            2 => return (500, json!({})),
            _ => json!({"response": {"family_groupid": "9000", "family_group": {"members": [{"steamid": "7656"}, {"steamid": "801"}, {"steamid": "802"}]}}}),
        },
        "/api.steampowered.com/IFamilyGroupsService/GetSharedLibraryApps/v1/" => { assert!(q.contains("family_groupid=9000"));
            json!({"response": {"owner_steamid": "7656", "apps": [
                {"appid": 1001, "owner_steamids": ["7656", "801"], "name": "Nordwind Chroniken", "app_type": 1},
                {"appid": 1011, "owner_steamids": ["801"], "name": "Gleis 9", "app_type": 1, "exclude_reason": 0, "rt_playtime": 77},
                {"appid": 1012, "owner_steamids": ["802", "801"], "name": "Wolkenfabrik", "app_type": 1},
                {"appid": 1010, "owner_steamids": ["802"], "name": "Kellerkinder", "app_type": 1, "exclude_reason": 3},
                {"appid": 7300, "owner_steamids": ["802"], "name": "Kellerkinder Editor", "app_type": 4},
                {"appid": 7301, "owner_steamids": ["802"], "name": "Strandräuber"}
            ]}}) }
        "/api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/" if q.contains("appid=1012") => return (404, json!({"response": {"result": 42}})),
        "/api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/" => json!({"response": {"player_count": 48213, "result": 1}}),
        "/store.steampowered.com/search/results/" if q.contains("developer=") => { let l: Vec<u32> = if q.contains("Kiesel") { if TROUBLE.load(std::sync::atomic::Ordering::SeqCst) { vec![9001, 9002, 9003] } else { vec![9001, 9002] } } else { vec![] };
            json!({"success": 1, "total_count": l.len(), "results_html": l.iter().map(|i| format!("<a data-ds-appid=\"{i}\"></a>")).collect::<String>()}) }
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("%3A9100") => json!({"response": {"store_items": [{"appid": 9100, "name": "Leihschiff"}]}}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("%3A900") => { let on = TROUBLE.load(std::sync::atomic::Ordering::SeqCst); let mut l = json!([
            {"appid": 9001, "name": "Kieselstrand", "visible": true, "release": {"is_coming_soon": !on, "coming_soon_display": "date_quarter", "steam_release_date": 1830000000}, "assets": {"asset_url_format": "steam/apps/9001/${FILENAME}?t=1", "header": "header.jpg"}},
            {"appid": 9002, "name": "Bachlauf", "visible": true, "release": {"steam_release_date": 1700000000}, "best_purchase_option": {"final_price_in_cents": "999", "original_price_in_cents": "1999", "discount_pct": if on { 50 } else { 0 }}, "assets": {"asset_url_format": "steam/apps/9002/${FILENAME}?t=1", "header": "header.jpg"}},
            {"appid": 9003, "name": "Quellgeist", "visible": true, "release": {"is_coming_soon": true, "coming_soon_display": "text_tba"}, "assets": {"asset_url_format": "steam/apps/9003/${FILENAME}?t=1", "header": "header.jpg"}}
        ]);
            l.as_array_mut().unwrap().retain(|i| on || i["appid"] != 9003);
            json!({"response": {"store_items": l}}) }
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if SOON.load(std::sync::atomic::Ordering::SeqCst) && q.contains("include_release") => json!({"response": {"store_items": [{"appid": 1009, "release": {"is_coming_soon": true}}]}}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("%3A810") => json!({"response": {"store_items": [
            {"appid": 8101, "name": "Papierschiff Demo", "is_free": true, "release": {"steam_release_date": 1798000000}, "related_items": {"parent_appid": 8111}},
            {"appid": 8102, "name": "Probierstück", "is_free": true, "release": {"steam_release_date": 1797000000}, "tags": [{"tagid": 21}]}
        ]}}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("%3A8111") => json!({"response": {"store_items": [
            {"appid": 8111, "name": "Papierschiff", "release": {"is_coming_soon": true}, "tags": [{"tagid": 21}, {"tagid": 122}, {"tagid": 9}],
             "assets": {"asset_url_format": "steam/apps/8111/${FILENAME}?t=1", "header": "header.jpg"}}
        ]}}),
        "/store.steampowered.com/dlc/1003/ajaxgetdlclist" => json!({"success": 1, "dlcs": [
            {"appid": "7001", "name": "Leuchtfeuer: Sturmflut"}, {"appid": "7002", "name": "Leuchtfeuer: Nebelbank"}, {"appid": "7003", "name": "Leuchtfeuer: Hutpaket"},
            {"appid": "7004", "name": "Leuchtfeuer Soundtrack"}, {"appid": "7005", "name": "Leuchtfeuer: Polarnacht"}, {"appid": "7006", "name": "Leuchtfeuer: Danke-Paket"}
        ]}),
        p if p.starts_with("/store.steampowered.com/dlc/") => json!({"success": 1, "dlcs": []}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("include_all_purchase_options") => json!({"response": {"store_items": [{"appid": 1003, "purchase_options": [
            {"packageid": 11, "purchase_option_name": "Leuchtfeuer", "final_price_in_cents": "1999"},
            {"packageid": 12, "purchase_option_name": "Leuchtfeuer Komplettausgabe", "final_price_in_cents": "2499"},
            {"bundleid": 13, "purchase_option_name": "Leuchtfeuer + Moorgeister", "final_price_in_cents": "999"}
        ]}]}}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("packageid") => { let a = |i: u32, t: u32| json!({"appid": i, "type": t}); json!({"response": {"store_items": [
            {"id": 11, "item_type": 1, "included_items": {"included_apps": [a(1003, 0)]}},
            {"id": 12, "item_type": 1, "included_items": {"included_apps": [a(1003, 0), a(7001, 4), a(7002, 4), a(7003, 4)]}},
            {"id": 13, "item_type": 2, "included_items": {"included_apps": [a(1003, 0), a(1009, 0), a(7001, 4), a(7002, 4)]}}
        ]}}) }
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("%3A700") => {
            let l = [
                (7001, "Sturmflut", Some("1799"), 900), (7002, "Nebelbank", Some("1299"), 400), (7003, "Hutpaket", Some("499"), 40),
                (7005, "Polarnacht", None, 0), (7006, "Danke-Paket", Some("0"), 10),
            ];
            let l: Vec<Value> = l.iter().map(|d| json!({"appid": d.0, "name": format!("Leuchtfeuer: {}", d.1), "is_free": d.0 == 7006, "best_purchase_option": {"final_price_in_cents": d.2},
                "release": {"is_coming_soon": d.0 == 7005}, "reviews": {"summary_filtered": {"review_count": d.3}},
                "assets": {"asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", d.0), "header": "header.jpg"}})).collect();
            json!({"response": {"store_items": l}})
        }
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if q.contains("bundleid") => { let a = |id: u32, n: &str, c: &str| json!({
            "appid": id, "name": n, "best_purchase_option": {"final_price_in_cents": c, "original_price_in_cents": "2999"}
        });
            json!({"response": {"store_items": [{
                "id": 232, "name": "Nordsee-Paket", "best_purchase_option": {"final_price_in_cents": "2499"},
                "included_items": {"included_apps": [
                    a(1009, "Moorgeister", "1499"), a(1003, "Leuchtfeuer™", "999"), a(6101, "Sternwarte", "1999"), a(6102, "Funkstille", "1299")
                ]}
            }]}}) }
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" if DEMO.load(std::sync::atomic::Ordering::SeqCst) && q.contains("%3A6") => json!({"response": {"store_items": (6000..6140usize).filter(|n| q.contains(&n.to_string())).map(|n| json!({
            "appid": n, "name": "x", "screenshots": {"all_ages_screenshots": [{"filename": format!("steam/apps/{n}/ss_1.jpg")}]}, "tags": (0..5).map(|k| json!({"tagid": TAGS[(n * 5 + k * k + n / 7) % TAGS.len()].0})).collect::<Vec<_>>()
        })).collect::<Vec<_>>()}}),
        "/api.steampowered.com/IStoreBrowseService/GetItems/v1/" => json!({"response": {"store_items": GAMES.iter().filter(|g| q.contains(g.0)).map(|g| json!({"appid": g.0.parse::<u32>().unwrap(), "name": g.1, "is_early_access": match g.0 { "1010" => !READY.load(std::sync::atomic::Ordering::SeqCst), "1012" => true, _ => false }, "related_items": if g.0 == "1007" || g.0 == "1010" && READY.load(std::sync::atomic::Ordering::SeqCst) { json!({"demo_appid": [8000]}) } else { Value::Null }, "best_purchase_option": {"final_price_in_cents": "1999"}, "assets": {
            "header": "header.jpg", "asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", g.0), "library_capsule": "abc/library_600x900.jpg",
            "library_hero": "library_hero.jpg"
        }, "screenshots": {"all_ages_screenshots": [{"filename": format!("steam/apps/{}/ss_1.jpg", g.0)}]},
            "tags": (0..5).map(|n| json!({
                "tagid": TAGS[(g.0.parse::<usize>().unwrap() * 3 + n * n) % TAGS.len()].0, "weight": 100 - n
            })).collect::<Vec<_>>(), "basic_info": {"developers": [{"name": STUDIOS[g.0.parse::<usize>().unwrap() % 4]}]}, "release": {"steam_release_date": 1300000000 + (g.0.parse::<i64>().unwrap() - 1000) * 31_000_000},
            "categories": {
                "supported_player_categoryids": if g.0.parse::<u32>().unwrap() % 2 == 0 { vec![2, 1, 38, 9] } else { vec![2] }, "controller_categoryids": [28]
            }})).collect::<Vec<_>>()}}),
        "/api.steampowered.com/IStoreService/GetMostPopularTags/v1/" => json!({"response": {"tags": TAGS.iter().map(|t| json!({"tagid": t.0, "name": t.1})).collect::<Vec<_>>()}}),
        "/api.steampowered.com/IPlayerService/GetAchievementsProgress/v1/" => { assert!(method == "POST" && body.contains("access_token=") && body.contains("steamid=7656"));
            json!({"response": {"achievement_progress": GAMES.iter().filter(|g| body.contains(g.0)).enumerate().map(|(i, g)| json!({
                "appid": g.0.parse::<u32>().unwrap(), "unlocked": ([31, 12, 40, 3, 0, 22, 9, 17][i % 8]), "total": 40, "percentage": 50.0
            })).collect::<Vec<_>>()}}) }
        "/api.steampowered.com/IPlayerService/GetTopAchievementsForGames/v1/" => json!({"response": {"games": GAMES.iter().filter(|g| q.contains(g.0)).enumerate().map(|(i, g)| json!({
            "appid": g.0.parse::<u32>().unwrap(), "total_achievements": 40,
            "achievements": ACH.iter().enumerate().take(3).map(|(n, a)| json!({
                "statid": 1, "bit": n, "name": a.0, "desc": a.1, "icon": "a.jpg", "icon_gray": "b.jpg", "hidden": false,
                "player_percent_unlocked": format!("{:.1}", 0.7 + (i * 7 + n * 11) as f64)
            })).collect::<Vec<_>>()
        })).collect::<Vec<_>>()}}),
        "/api.steampowered.com/IPlayerService/GetGameAchievements/v1/" => json!({"response": {"achievements": ACH.iter().enumerate().map(|(n, a)| json!({
            "internal_name": format!("A{n}"), "localized_name": a.0, "localized_desc": a.1, "icon": "a.jpg", "icon_gray": "b.jpg", "hidden": n == 4,
            "player_percent_unlocked": format!("{:.1}", 61.0 - n as f64 * 12.0)
        })).collect::<Vec<_>>()}}),
        "/api.steampowered.com/ISaleFeatureService/GetUserYearInReview/v1/" if q.contains("year=2024") => { let a = |id: u32, secs: i64| json!({"appid": id, "stats": {"total_playtime_seconds": secs, "total_sessions": 2}});
            json!({"response": {"stats": {"year": 2024, "playtime_stats": {"playtime_streak": {"longest_consecutive_days": 9},
                "game_summary": [{"appid": 1007, "demo": true}, {"appid": 1002, "new_this_year": false}],
                "months": [{"rtime_month": 1704096000, "appid": [a(1002, 7200), a(1006, 36000), a(1007, 9000)]}, {"rtime_month": 1717225200, "appid": [a(1006, 1800), a(9100, 90000), a(1003, 0)]}, {"rtime_month": 1672560000, "appid": [a(1002, 999999)]}]
            }}}}) }
        "/api.steampowered.com/ISaleFeatureService/GetUserYearInReview/v1/" => json!({"response": {}}),
        "/api.steampowered.com/IFriendsListService/GetFriendsList/v1/" if MATES.load(std::sync::atomic::Ordering::SeqCst) == 4 => json!({"response": {"friendslist": {"friends": [
            {"ulfriendid": "76561197960265729", "efriendrelationship": 3}, {"ulfriendid": "76561197960265730", "efriendrelationship": 3}, {"ulfriendid": "76561197960265731", "efriendrelationship": 3}
        ]}}}),
        "/api.steampowered.com/ISteamUserOAuth/GetUserSummaries/v2/" if q.contains("76561197960265729") => { assert!(q.contains("access_token=")); json!({"players": [
            {"steamid": "76561197960265729", "personastate": 3, "gameid": "1006"}, {"steamid": "76561197960265730", "personastate": 3}
        ]}) }
        "/steamcommunity.com/miniprofile/2/json/" => json!({"level": 3, "persona_name": "Sandbank", "in_game": {"name": "Muschelsuche", "is_non_steam": true}}),
        "/steamcommunity.com/miniprofile/3/json/" => json!({"level": 3, "persona_name": "Dünengras"}),
        "/api.steampowered.com/IFriendsListService/GetFriendsList/v1/" => json!({"response": {"friendslist": {"friends": [
            {"ulfriendid": "801", "efriendrelationship": 3}, {"ulfriendid": "802", "efriendrelationship": 3}, {"ulfriendid": "803", "efriendrelationship": 3},
            {"ulfriendid": "899", "efriendrelationship": 2}
        ]}}}),
        "/api.steampowered.com/IPlayerService/GetPlayerLinkDetails/v1/" => { let hex = |c: &str| c.repeat(40); let who = [
            ("76561197960265729", "Deichkind"), ("76561197960265730", "Sandbank"), ("76561197960265731", "Dünengras"), ("7656", "Scarala"), ("801", "Mirko"), ("802", "Jule_HH"), ("803", "nachtfalter")
        ]; json!({"response": {"accounts": who.iter().filter(|a| q.contains(&format!("={}", a.0))).map(|a| json!({
            "public_data": {"steamid": a.0, "persona_name": a.1, "sha_digest_avatar": hex(if a.0 == "803" { "0" } else { "a" })},
            "private_data": {
                "persona_state": if a.0 == "802" { 1 } else if a.0.len() > 9 { 3 } else { 0 }, "game_id": if a.0 == "802" { json!(if FAMILY.load(std::sync::atomic::Ordering::SeqCst) == 1 { "1012" } else { "1006" }) } else if a.0 == "803" { json!("9876543210123456789") } else { Value::Null }, "game_extra_info": if a.0 == "803" { json!("Eigenes Spiel") } else { Value::Null }
            }
        })).collect::<Vec<_>>()}}) }
        "/api.steampowered.com/ISteamNews/GetNewsForApp/v2/" => { let id = q.split("appid=").nth(1).unwrap().split('&').next().unwrap(); let n: i64 = id.parse().unwrap(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
            json!({"appnews": {"newsitems": [{
                "gid": "1", "title": "Patch 1.4: Neue Häfen",
                "contents": "Wir haben drei neue Häfen eingebaut, die KI der Lotsen überarbeitet und über 40 Fehler behoben, darunter Abstürze beim Laden großer Speicherstände.",
                "date": if n == 1012 { t - 400 * 86_400 } else { t - (n % 5) * 90_000 }, "url": "https://steamstore-a.akamaihd.net/news/externalpost/a/1", "tags": ["patchnotes"]
            },
                {
                    "gid": "2", "title": "Stimmt für uns ab!", "contents": "Die Steam Awards laufen.", "date": t - (n % 7) * 200_000,
                    "url": "https://steamstore-a.akamaihd.net/news/externalpost/a/2"
                }, {"gid": "3", "title": "Uralt", "contents": "", "date": 1000, "url": "https://x"}]}}) }
        "/api.nexusmods.com/v2/graphql" => json!({"data": {"games": {"nodes": if body.contains("Moorgeister") { json!([{
            "name": "Moorgeister", "domainName": "moorgeister", "modCount": 812
        }]) } else { json!([]) }}}}),
        "/api.steampowered.com/IPlayerService/GetSteamLevel/v1/" => json!({"response": {"player_level": 27}}),
        "/www.gamerpower.com/api/giveaways" => json!([{
            "id": 1, "title": "Moorgeister (GOG) Giveaway", "worth": "$14.99", "image": "https://img.test/g1.svg", "end_date": "2099-01-05 23:59:00",
            "platforms": "PC, GOG, DRM-Free", "open_giveaway_url": "https://www.gamerpower.com/open/x", "status": "Active"
        },
            {
                "id": 2, "title": "Papierdrachen (Steam) Key Giveaway", "worth": "$9.99", "image": "https://img.test/g2.svg", "end_date": "N/A",
                "platforms": "PC, Steam", "open_giveaway_url": "https://www.gamerpower.com/open/y", "status": "Active"
            },
            {
                "id": 3, "title": "Winzling (Itch.io) Giveaway", "worth": "N/A", "image": "https://img.test/g3.svg", "end_date": "N/A",
                "platforms": "PC, Itch.io, DRM-Free", "open_giveaway_url": "https://www.gamerpower.com/open/z", "status": "Active"
            }]),
        "/api.steampowered.com/IWishlistService/GetWishlist/v1/" => if ONLY_ONE.load(std::sync::atomic::Ordering::SeqCst) { json!({"response": {"items": [{"appid": 1012, "date_added": 1790000000}]}}) } else { json!({"response": {"items": [
            {"appid": 1010, "priority": 1, "date_added": 1780000000}, {"appid": 1012, "priority": 0, "date_added": 1790000000}
        ]}}) },
        "/api.steampowered.com/IStoreQueryService/Query/v1/" if q.contains("sort%22%3A21") => json!({"response": {"metadata": {"total_matching_records": 24}, "store_items": if q.contains("start%22%3A0") { (0..24u64).map(|i| json!({
            "appid": 6200 + i, "name": format!("{} {}", ["Moosgarten", "Kupferkessel", "Zugvogel", "Nachtwache"][i as usize % 4], i / 4 + 1), "visible": true,
            "assets": {"asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", 6200 + i), "header": "header.jpg"},
            "tags": (0..5).map(|k| json!({"tagid": TAGS[((i * 5 + k * k) as usize) % TAGS.len()].0})).collect::<Vec<_>>(),
            "reviews": {"summary_filtered": {"review_count": match i { 0 => 9, 1 => 40_000, _ => 500 + i * 330 }, "percent_positive": if i == 2 { 91 } else { 99 - i / 6 }}},
            "best_purchase_option": {"final_price_in_cents": format!("{}", 299 + i * 140)}
        })).collect::<Vec<_>>() } else { vec![] }}}),
        "/status.epicgames.com/api/v2/summary.json" => json!({"components": [
            {"id": "a", "name": "Login", "group_id": "khtrdkxhxjd9", "status": if TROUBLE.load(std::sync::atomic::Ordering::SeqCst) { "major_outage" } else { "operational" }},
            {"id": "b", "name": "Fortnite", "group_id": "x", "status": "major_outage"}
        ]}),
        "/status.playstation.com/data/statuses/region/SCEE.json" => json!({"countries": [{"countryCode": "DE", "status": [], "services": [{"serviceId": "PlayStation_Store", "serviceName": "PlayStation Store", "status": [], "resources": [{"status": []}]}]}]}),
        "/api.steampowered.com/ISteamWebAPIUtil/GetServerInfo/v1/" => json!({"servertime": 1}),
        "/api.steampowered.com/IStoreQueryService/Query/v1/" if q.contains("coming_soon_only") => { let t0 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
            let names = [
                "Aschewind", "Der letzte Leuchtturm", "Neonregen 2099", "Kolonie Sieben", "Schattenkartell: Rückkehr nach Altona", "Papierdrachen",
                "Unter dem Eis", "Rostige Ritter", "Mondfahrt", "Klangwald", "Zahnrad & Zauber", "Sturmkap", "Hohe See", "Bergwerk 12", "Lichtfänger"
            ];
            let mut l: Vec<Value> = (0..90i64).map(|i| { let n = names[(i as usize * 7) % names.len()]; let kind = match i % 11 {
                9 => "date_month", 10 => "date_quarter", _ => "date_full"
            };
                json!({
                    "appid": 5000 + i, "name": if i < 15 { n.to_string() } else { format!("{n} {}", i / 15 + 1) }, "visible": true,
                    "assets": {"asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", 5000 + i), "header": "header.jpg"},
                    "release": {"steam_release_date": t0 + 86400 * ((i * i * 3 + i * 5) % 75 + 1), "coming_soon_display": kind, "is_coming_soon": true}
                }) }).collect();
            l.push(json!({"appid": 5999, "name": "Irgendwann", "visible": true, "release": {"coming_soon_display": "text_tba"}}));
            json!({"response": {"store_items": l}}) }
        "/api.steampowered.com/IStoreQueryService/Query/v1/" if DEMO.load(std::sync::atomic::Ordering::SeqCst) => json!({"response": {
            "metadata": {"total_matching_records": 40},
            "store_items": (0..40).map(|i| json!({
                "appid": 6100 + i,
                "name": format!(
                    "{} {}", ["Eisbruch", "Sternwarte", "Funkstille", "Marschland", "Glutkern"][i % 5],
                    ["", "2", "Echo", "Zero", "Tales", "Rivals", "Reborn", "Dawn"][i / 5]
                ).trim(),
                "visible": true, "assets": {"asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", 6100 + i), "header": "header.jpg"},
                "best_purchase_option": {"final_price_in_cents": format!("{}", 499 + i * 100), "original_price_in_cents": "4999", "discount_pct": 90 - i * 2}
            })).collect::<Vec<_>>()
        }}),
        "/api.steampowered.com/IStoreQueryService/Query/v1/" => { let second = q.contains("start%22%3A40"); let r = if second { 9..12 } else { 0..11 };
            json!({"response": {
                "metadata": {"total_matching_records": 60},
                "store_items": GAMES[r].iter().map(|g| json!({
                    "appid": g.0.parse::<u32>().unwrap(), "name": g.1, "visible": true,
                    "assets": {"asset_url_format": format!("steam/apps/{}/${{FILENAME}}?t=1", g.0), "header": "ab/header.jpg"},
                    "best_purchase_option": {"final_price_in_cents": "1237", "original_price_in_cents": "1547", "discount_pct": 20}
                })).collect::<Vec<_>>()
            }}) }
        "/embed.gog.com/user/wishlist/add/77" => { pushed("gog+"); json!({"wishlist": {"77": true}}) }
        "/embed.gog.com/user/wishlist/remove/77" => { pushed("gog-"); json!({"wishlist": []}) }
        "/api.steampowered.com/IWishlistService/AddToWishlist/v1/" if body == "appid=1009" => {
            assert!(q.contains("access_token="), "{q}");
            pushed("steam+");
            json!({"response": {"wishlist_count": 3}})
        }
        "/api.steampowered.com/IWishlistService/RemoveFromWishlist/v1/" if body == "appid=1009" => {
            pushed("steam-");
            json!({"response": {}})
        }
        "/emerald.xboxservices.com/xboxcomfd/wishlist/default/product/9NAAAAAAAAAA" if method == "PUT" => {
            assert!(q.contains("locale=de-DE") && body == "{\"wishlistName\":\"default\"}");
            pushed("xbox+");
            Value::Null
        }
        "/emerald.xboxservices.com/xboxcomfd/wishlist/default/product/9NAAAAAAAAAA" => return (405, Value::Null),
        "/emerald.xboxservices.com/xboxcomfd/wishlist/default/product/9NAAAAAAAAAA/0017" if method == "DELETE" => {
            pushed("xbox-");
            Value::Null
        }
        "/emerald.xboxservices.com/xboxcomfd/wishlist/default" if PUSHED.lock().unwrap().iter().any(|p| p == "xbox+") => json!({"wishlists": [{
            "products": [{"productId": "9kauf0000003", "skuId": "0010"}, {"productId": "9naaaaaaaaaa", "skuId": "0017"}]
        }]}),
        "/web.np.playstation.com/api/graphql/v1/op" if q.contains("getSearchResults") => json!({"data": {"universalSearch": {"results": [{"__typename": "Product", "id": "EP-X", "name": "Moorgeister Deluxe"}, {"__typename": "Product", "id": "EP-M", "name": "Moorgeister™"}]}}}),
        "/web.np.playstation.com/api/graphql/v1/op" if body.contains("wcaAddItemToStoreWishlist") => { assert!(body.contains("\"itemId\":\"EP-M\"") && !body.contains("mutation")); pushed("ps+"); json!({"data": {"storeWishlistAddItem": [{"itemId": "EP-M"}]}}) }
        "/web.np.playstation.com/api/graphql/v1/op" if body.contains("wcaRemoveItemFromStoreWishlist") => { pushed("ps-"); json!({"data": {"storeWishlistRemoveItem": []}}) }
        "/wb.lp1.savanna.srv.nintendo.net/graphql" if body.contains("wishlistDeleteV2") => { pushed("nintendo-"); json!({"data": {"wishlistDeleteV2": true}}) }
        "/embed.gog.com/user/wishlist.json" => json!({"wishlist": {"501": true, "502": true}}),
        "/api.gog.com/products" => json!([
            {
                "id": 501, "title": "Wolkenfabrik™", "links": {"product_card": "https://www.gog.com/game/wolkenfabrik"},
                "images": {"logo2x": "//img.test/gw.svg"}
            },
            {"id": 502, "title": "Eulenpost", "links": {"product_card": "https://www.gog.com/game/eulenpost"}, "images": {"logo2x": "//img.test/ge.svg"}}
        ]),
        "/emerald.xboxservices.com/xboxcomfd/wishlist/default" => json!({"wishlists": [{
            "id": "w", "isDefault": true, "products": [{"productId": "9kauf0000003", "skuId": "0010"}]
        }]}),
        "/account-public-service-prod03.ol.epicgames.com/account/api/oauth/token" if body.contains("code=falsch") || body.contains("refresh_token=alt") => return (400, json!({})),
        "/account-public-service-prod03.ol.epicgames.com/account/api/oauth/token" => json!({"access_token": "ea", "refresh_token": "er", "expires_in": 7200}),
        "/account-public-service-prod03.ol.epicgames.com/account/api/oauth/verify" => json!({"account_id": "konto"}),
        "/library-service.live.use1a.on.epicgames.com/library/api/public/playtime/account/konto/all" | "/userstats.xboxlive.com/batch" if DARK.load(std::sync::atomic::Ordering::SeqCst) => return (500, json!({})),
        "/library-service.live.use1a.on.epicgames.com/library/api/public/playtime/account/konto/all" => json!([
            {"accountId": "konto", "artifactId": "App1", "totalTime": 7260}, {"accountId": "konto", "artifactId": "App3", "totalTime": 45000}
        ]),
        "/userstats.xboxlive.com/batch" if !body.contains("\"xuids\":[\"42\"]") || !body.contains("MinutesPlayed") => return (400, json!({})),
        "/userstats.xboxlive.com/batch" => json!({"groups": [], "statlistscollection": [{"arrangebyfield": "xuid", "arrangebyfieldid": "42", "stats": [
            {"titleid": "1", "name": "MinutesPlayed", "type": "Integer", "value": "333"}, {"titleid": "2", "name": "MinutesPlayed"}
        ]}]}),
        "/public-ubiservices.ubi.com/v3/profiles/sessions" => json!({
            "ticket": "neu", "sessionId": "s2", "userId": "u1", "rememberMeTicket": "r2", "expiration": "2026-12-28T08:00:00.0000000Z", "serverTime": "2026-12-28T05:00:00.0000000Z"
        }),
        "/public-ubiservices.ubi.com/v1/profiles/me/uplay/graphql" => { let g = |s: &str, n: &str, t: &str| json!({
            "spaceId": s, "name": n, "viewer": {"meta": {"ownedPlatformGroups": [[{"type": t}]]}}
        });
            json!({"data": {"viewer": {"ownedGames": {"nodes": [g("sp1", "Klippenläufer", "PC"), g("sp2", "Inselwacht", "PC"), g("sp3", "Nur Konsole U", "XBOXONE")]}}}}) }
        "/public-ubiservices.ubi.com/v1/profiles/u1/statscard" if q.contains("sp1") => json!({"Statscards": [
            {"format": "LongTimespan", "displayName": "Playtime", "statName": "PlayTime", "unit": "Seconds", "value": "10800", "lastModified": "2026-12-05T10:00:00Z"}
        ]}),
        "/public-ubiservices.ubi.com/v1/profiles/u1/statscard" => return (412, json!({"message": "no stats"})),
        "/gamesdb.gog.com/platforms/riot/external_releases/valorant" => json!({"game": {
            "title": {"*": "VALORANT"}, "type": "game", "summary": {"*": "Five against five.\r\n\r\nOne life."}, "genres": [{"name": {"*": "Shooter"}}], "developers": [{"name": "Riot Games"}], "first_release_date": "2020-06-02T00:00:00+0000",
            "vertical_cover": {"url_format": "https://img.test/vc{formatter}.{ext}?namespace=gamesdb"}, "background": {"url_format": "https://img.test/vb{formatter}.{ext}"}, "logo": {"url_format": "https://img.test/vl{formatter}.{ext}"},
            "screenshots": [{"url_format": "https://img.test/vs{formatter}.{ext}"}], "videos": [{"provider": "youtube", "video_id": "abc", "name": "Trailer"}]
        }}),
        "/gamesdb.gog.com/games" => json!({"items": if q.contains("Inselleben") { json!([
            {"title": {"*": "Inselleben"}, "type": "game", "releases": [], "cover": {"url_format": "https://img.test/falsch{formatter}.{ext}"}},
            {"title": {"*": "Inselleben"}, "type": "game", "releases": [{}, {}], "vertical_cover": {"url_format": "https://img.test/insel{formatter}.{ext}"}, "logo": {"url_format": "https://img.test/insel{formatter}.{ext}"}},
            {"title": {"*": "Inselleben Deluxe"}, "type": "game", "releases": [{}, {}, {}]}
        ]) } else { json!([]) }}),
        "/api.steampowered.com/IPlayerService/ClientGetLastPlayedTimes/v1/" if FAMILY.load(std::sync::atomic::Ordering::SeqCst) == 3 => return (500, json!({})),
        "/api.steampowered.com/IPlayerService/ClientGetLastPlayedTimes/v1/" => json!({"response": {"games": [{"appid": 1006, "first_playtime": 1_400_000_000}, {"appid": 1011, "first_playtime": 1_700_000_000, "last_playtime": 1_780_000_000, "playtime_forever": 125, "playtime_2weeks": 30}]}}),
        "/profile.xboxlive.com/users/me/profile/settings" => json!({"profileUsers": [{"settings": [{"id": "Gamertag", "value": "Tester"}, {"id": "Gamerscore", "value": "12450"}, {"id": "GameDisplayPicRaw", "value": "http://img.test/gt.svg"}]}]}),
        "/m.np.playstation.com/api/trophy/v1/users/me/trophySummary" => json!({"accountId": "9", "trophyLevel": 211, "earnedTrophies": {"platinum": 3}}),
        "/m.np.playstation.com/api/userProfile/v1/internal/users/9/profiles" => json!({"onlineId": "Tester_PS", "avatars": [{"size": "s", "url": "http://img.test/a1.svg"}, {"size": "xl", "url": "http://img.test/a2.svg"}]}),
        "/peoplehub.xboxlive.com/users/me/people/friends/decoration/detail,presenceDetail" if MATES.load(std::sync::atomic::Ordering::SeqCst) == 1 => return (401, json!({})),
        "/peoplehub.xboxlive.com/users/me/people/friends/decoration/detail,presenceDetail" => json!({"people": [
            {"xuid": "71", "gamertag": "Mirko", "uniqueModernGamertag": "Mirko#1204", "displayPicRaw": "http://img.test/a1.svg", "presenceState": if MATES.load(std::sync::atomic::Ordering::SeqCst) == 2 { "Offline" } else { "Online" },
                "presenceDetails": [{"IsGame": false, "IsPrimary": true, "State": "Active", "PresenceText": "Home"}, {"IsGame": true, "IsPrimary": false, "State": "Active", "PresenceText": "Synthwave Racer - Nachtfahrt"}]},
            {"xuid": "72", "gamertag": "Fjordkatze", "displayPicRaw": "", "presenceState": "Away", "presenceDetails": []},
            {"xuid": "73", "gamertag": "Tide 09", "presenceState": "Offline", "lastSeenDateTimeUtc": "2026-12-27T19:20:00Z", "presenceDetails": null}
        ]}),
        "/m.np.playstation.com/api/userProfile/v1/internal/users/me/friends" => json!({"friends": ["91", "92", "93"], "totalItemCount": 3}),
        "/m.np.playstation.com/api/userProfile/v1/internal/users/91/profiles" => json!({"onlineId": "jule-hh", "avatars": [{"size": "xl", "url": "http://img.test/a2.svg"}]}),
        "/m.np.playstation.com/api/userProfile/v1/internal/users/92/profiles" => json!({"onlineId": "Kapitaen_Tom", "avatars": []}),
        "/m.np.playstation.com/api/userProfile/v1/internal/users/93/profiles" => return (403, json!({})),
        "/m.np.playstation.com/api/userProfile/v2/internal/users/basicPresences" => { assert!(q.contains("accountIds=91%2C92&"));
            json!({"basicPresences": [
                {"accountId": "91", "availability": "unavailable", "primaryPlatformInfo": {"onlineStatus": "offline", "platform": "PS5", "lastOnlineDate": "2026-12-28T21:00:00.000Z"}, "gameTitleInfoList": [{"titleName": "Alt"}]},
                {"accountId": "92", "availability": "availableToPlay", "primaryPlatformInfo": {"onlineStatus": "online", "platform": "PS5"}, "gameTitleInfoList": [{"titleName": "Moorgeister"}]}
            ]}) }
        "/friends-public-service-prod.ol.epicgames.com/friends/api/v1/konto/summary" => json!({"friends": [
            {"accountId": "e1", "alias": ""}, {"accountId": "e2", "alias": "Sandbank"}, {"accountId": "e3"}, {"accountId": "e4"}
        ], "incoming": [{"accountId": "e9"}]}),
        "/account-public-service-prod.ol.epicgames.com/account/api/public/account" => { assert!(q.contains("accountId=e1&accountId=e2") && !q.contains("e9"));
            json!([{"id": "e1", "displayName": "Leuchtturmwart"}, {"id": "e3", "externalAuths": {"psn": {"externalDisplayName": "Boje_7"}}}]) }
        "/presence-public-service-prod.ol.epicgames.com/presence/api/v1/_/konto/presence" => json!([{"circle": "self", "presences": [{"accountId": "e3", "status": "online"}]}, {"circle": "friends", "presences": [
            {"accountId": "e1", "status": "online", "perNs": [{"ns": "_", "props": {}, "conns": [{"id": "1"}, {"id": "2", "runningApp": {"displayName": "Runen & Ruinen"}}]}]},
            {"accountId": "e2", "status": "xa", "perNs": []}
        ]}]),
        "/chat.gog.com/users/4711/friends" => json!({"items": [
            {"user_id": "51", "username": "Hafenkind", "images": {"medium_2x": "https://img.test/a1.svg"}}, {"user_id": "52", "username": "Ebbe", "images": {}}
        ]}),
        "/presence.gog.com/statuses" => json!({"items": [{"data": {}, "client_id": "46755278331571209", "user_id": "51"}], "limit": 250}),
        "/public-ubiservices.ubi.com/v3/profiles/u1/friends" => return (404, json!({})),
        "/public-ubiservices.ubi.com/v2/profiles/me/friends" => json!({"friends": [
            {"pid": "f1", "nameOnPlatform": "Deichgraf", "state": "Friends"}, {"pid": "f2", "nameOnPlatform": "Fremd", "state": "PendingReceivedInvite"}, {"pid": "f3", "state": "Friends"}
        ]}),
        "/public-ubiservices.ubi.com/v3/profiles" if q.contains("profileIds=f1,f3") => json!({"profiles": [{"profileId": "f3", "userId": "u3", "nameOnPlatform": "Windstille"}, {"profileId": "f1", "userId": "f1", "nameOnPlatform": "Deichgraf"}]}),
        "/public-ubiservices.ubi.com/v1/users/onlineStatuses" if q.contains("UserIds=f1,u3") => json!({"onlineStatuses": [{"userId": "f1", "onlineStatus": "dnd", "connections": []}, {"userId": "u3", "onlineStatus": "offline"}]}),
        "/service-aggregation-layer.juno.ea.com/graphql" if body.contains("friends{") => json!({"data": {"me": {"friends": {"items": [
            {"player": {"pd": "1001", "psd": "p1", "displayName": "Salzwiese", "avatar": {"medium": {"path": "https://img.test/a2.svg"}}}}, {"player": {"pd": "1002", "displayName": "", "nickname": "Strandgut"}}
        ]}}}}),
        "/users.gog.com/users/4711" => json!({"username": "tester", "created_date": "2012-05-06T10:00:00+00:00", "avatar": {"large": "https://img.test/gg.svg"}}),
        "/www.gog.com/u/tester/games/stats" => json!({"pages": 1, "_embedded": {"items": [{"game": {"id": "77"}, "stats": {"4711": {"playtime": 40, "lastSession": "2026-11-05T20:00:00+00:00"}}}, {"game": {"id": "78"}, "stats": []}]}}),
        "/launcher.store.epicgames.com/graphql" => return (403, json!({})),
        "/gameplay.gog.com/clients/77/users/4711/achievements" => json!({"total_count": 2, "items": [
            {"achievement_id": "1", "name": "Erster Geist", "description": "Finde ihn", "visible": true, "date_unlocked": "2026-01-02T10:00:00+0000", "rarity": 61.5, "image_url_unlocked": "https://img.test/g1.svg"},
            {"achievement_id": "2", "name": "Letzter Geist", "description": "Finde alle", "visible": false, "date_unlocked": null, "rarity": 2.1, "image_url_locked": "https://img.test/g2.svg"}
        ]}),
        p if p.starts_with("/api.gog.com/v2/games/77") => json!({
            "description": "<p>Geister im Moor</p>", "_links": {"backgroundImage": {"href": "https://img.test/gb.svg"}, "store": {"href": "https://www.gog.com/de/game/moorgeister"}},
            "_embedded": {
                "product": {"title": "Moorgeister", "globalReleaseDate": "2020-05-19T00:00:00+02:00"}, "tags": [{"name": "Rollenspiel"}], "features": [{"name": "Erfolge"}], "developers": [{"name": "Moorwerk"}], "publisher": {"name": "Torf"},
                "localizations": [{"_embedded": {"language": {"name": "German"}}}, {"_embedded": {"language": {"name": "German"}}}],
                "screenshots": [{"_links": {"self": {"href": "https://img.test/s_{formatter}.jpg"}}}], "videos": [{"provider": "youtube", "videoId": "abc", "_links": {"thumbnail": {"href": "https://img.test/y.jpg"}}}],
                "supportedOperatingSystems": [{"operatingSystem": {"name": "windows"}, "systemRequirements": [{"type": "minimum", "description": "<br>Processor: Core i5", "requirements": []}]}]
            }
        }),
        "/achievements.xboxlive.com/users/xuid(42)/achievements" if q.contains("titleId=1&") => json!({"achievements": [
            {"id": "1", "name": "Erste Wolke", "description": "Gebaut", "lockedDescription": "Baue eine Wolke", "progressState": "Achieved", "isSecret": false, "mediaAssets": [{"url": "https://img.test/x1.svg"}], "rarity": {"currentPercentage": 55.0}},
            {"id": "2", "name": "Zweite Wolke", "description": "Gebaut", "lockedDescription": "Baue zwei", "progressState": "NotStarted", "isSecret": false}
        ]}),
        "/embed.gog.com/userData.json" => json!({"userId": "12", "galaxyUserId": "4711", "username": "tester"}),
        "/gameplay.gog.com/games/77/users/4711/sessions" => json!({"time_sum": 95}),
        p if p.starts_with("/gameplay.gog.com/games/") => return (if p.contains("/users/4711/") { 404 } else { 403 }, json!({"error": "forbidden"})),
        "/library-service.live.use1a.on.epicgames.com/library/api/public/items" => if q.contains("cursor") { json!({
            "records": [
                {"namespace": "n3", "catalogItemId": "i3", "appName": "App3", "sandboxName": "Live"}, {"namespace": "ue", "catalogItemId": "u", "appName": "UE"}
            ],
            "responseMetadata": {}
        }) }
            else { json!({
                "records": [{"namespace": "n1", "catalogItemId": "i1", "appName": "App1", "acquisitionDate": "2017-10-13T15:38:35.424Z"}, {"namespace": "n2", "catalogItemId": "i2", "appName": "Dlc"}],
                "responseMetadata": {"nextCursor": "a+b=="}
            }) },
        p if p.starts_with("/catalog-public-service-prod06.ol.epicgames.com/") => { let id = q.split("id=").nth(1).unwrap().split('&').next().unwrap();
            json!({id: match id {
                "i1" => json!({
                    "title": "Leuchtfeuer", "categories": [{"path": "games"}], "keyImages": [{"type": "DieselGameBoxTall", "url": "https://img.test/c3.svg"}]
                }),
                "i2" => json!({"title": "DLC", "mainGameItem": {"id": "x"}, "categories": [{"path": "addons"}]}),
                _ => json!({"title": "Kellerkinder", "categories": [{"path": "games"}]})
            }}) }
        "/auth.gog.com/token" => json!({"access_token": "g", "refresh_token": "gr", "expires_in": 3600}),
        "/embed.gog.com/account/getFilteredProducts" => json!({
            "totalPages": 2,
            "products": if q.contains("page=1") { json!([{
                "id": 77, "title": "Moorgeister", "image": "//img.test/gog", "isGame": true, "url": "/game/moorgeister"
            }]) } else { json!([{"id": 78, "title": "Gleis 9", "image": "//img.test/gog", "isGame": true}]) }
        }),
        "/login.microsoftonline.com/consumers/oauth2/v2.0/devicecode" => json!({
            "device_code": "dev", "user_code": "ABCD1234", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900, "interval": 1
        }),
        "/login.microsoftonline.com/consumers/oauth2/v2.0/token" if body.contains("device_code=warten") => return (400, json!({"error": "authorization_pending"})),
        "/login.microsoftonline.com/consumers/oauth2/v2.0/token" if body.contains("refresh_token=alt") || body.contains("device_code=weg") => return (400, json!({"error": "expired_token"})),
        "/login.microsoftonline.com/consumers/oauth2/v2.0/token" => json!({"access_token": "ma", "refresh_token": "mr"}),
        "/collections.mp.microsoft.com/v7.0/collections/query" => { let i = |id: &str, k: &str, st: &str| json!({"productId": id, "productKind": k, "status": st});
            if body.contains("continuationToken") { json!({"items": [i("9kauf0000003", "Game", "Active"), i("9PLAYED00001", "Game", "Active")]}) }
            else { json!({
                "continuationToken": "x",
                "items": [
                    i("CFQ7TTC0K5DJ", "Pass", "Active"), i("9KAUF0000001", "Game", "Active"), i("9KAUF0000002", "Game", "Revoked"),
                    json!({"productId": "9KAUFABO0001", "productKind": "Game", "status": "Active", "acquisitionType": "Recurring", "satisfiedByProductIds": ["CFQ7TTC0KGQ8"]}),
                    i("9DLC00000001", "Durable", "Active"), i("9ADDON000001", "Game", "Active")
                ]
            }) } }
        "/displaycatalog.mp.microsoft.com/v7.0/products" if q.contains("9KAUF") => { let p = |id: &str, t: &str, pf: &str, rel: Value| json!({
            "ProductId": id, "LocalizedProperties": [{"ProductTitle": t, "Images": [{"ImagePurpose": "Poster", "Uri": "//img.test/x.svg"}]}],
            "Properties": {"PackageFamilyName": format!("P.{id}_x")}, "MarketProperties": [{"RelatedProducts": rel}],
            "DisplaySkuAvailabilities": [{"Sku": {"Properties": {"Packages": [{"PlatformDependencies": [{"PlatformName": pf}]}]}}}]
        });
            json!({"Products": [
                p("9KAUF0000001", "Gekauft nie gespielt", "Windows.Desktop", json!([])), p("9KAUF0000003", "Nur Konsole", "Windows.Xbox", json!([])),
                p("9PLAYED00001", "Wolkenfabrik Deluxe", "Windows.Desktop", json!([])),
                p("9ADDON000001", "Zusatzpaket", "Windows.Desktop", json!([{"RelationshipType": "addOnParent"}]))
            ]}) }
        "/user.auth.xboxlive.com/user/authenticate" if !body.contains("\"RpsTicket\":\"d=ma\"") => return (403, json!({})),
        "/user.auth.xboxlive.com/user/authenticate" => json!({"Token": "u"}),
        "/xsts.auth.xboxlive.com/xsts/authorize" => json!({"Token": "x", "DisplayClaims": {"xui": [{"uhs": "h", "xid": "42"}]}}),
        "/titlehub.xboxlive.com/users/xuid(42)/titles/titlehistory/decoration/achievement,detail,image" => json!({"titles": [
            {
                "titleId": "1", "pfn": "Studio.Wolkenfabrik_abc", "type": "Game", "detail": {"availabilities": [{"ProductId": "9PLAYED00001"}]},
                "name": "Wolkenfabrik", "devices": ["PC", "XboxSeries"], "displayImage": "http://img.test/x.svg",
                "titleHistory": {"lastTimePlayed": "2026-11-02T10:00:00Z"},
                "achievement": {"currentAchievements": 12, "totalAchievements": 0, "progressPercentage": 24, "currentGamerscore": 240, "totalGamerscore": 1000}
            },
            {
                "titleId": "2", "type": "Game", "name": "Konsolenheld", "devices": ["XboxOne"], "titleHistory": {}
            }, {"titleId": "3", "type": "Application", "name": "Videoapp", "devices": ["PC"]}]}),
        "/service-aggregation-layer.juno.ea.com/graphql" if body.contains("psd}") => json!({"data": {"me": {"player": {"psd": "p9"}}}}),
        "/service-aggregation-layer.juno.ea.com/graphql" if body.contains("playerPsd") => {
            assert!(body.contains("\"o\":\"OFB-1\"") && body.contains("p9"), "{body}");
            json!({"data": {"achievements": [{"id": "s", "achievements": [
                {"id": "1", "name": "Tor", "description": "Schieße ein Tor", "awardCount": 1}, {"id": "2", "name": "Pokal", "description": "Gewinne", "awardCount": 0}, {"id": "3", "name": "Meister", "description": "Alles", "awardCount": 0}
            ]}]}})
        }
        "/service-aggregation-layer.juno.ea.com/graphql" if body.contains("recentGames") => json!({"data": {"me": {"recentGames": {"items": [
            {"gameSlug": "eisliga-27", "lastSessionEndDate": "2026-12-20T20:00:00.000Z", "totalPlayTimeSeconds": 9000}
        ]}}}}),
        "/service-aggregation-layer.juno.ea.com/graphql" => json!({"data": {"me": {"ownedGameProducts": {"items": [
            {"originOfferId": "OFB-1", "product": {"name": "Eisliga 27", "gameSlug": "eisliga-27", "baseItem": {"gameType": "BASE_GAME"}}},
            {"originOfferId": "OFB-3", "product": {"name": "Abokicker", "gameProductUser": {"ownershipMethods": ["VAULT"]}, "baseItem": {"gameType": "BASE_GAME"}}},
            {"originOfferId": "OFB-2", "product": {"name": "Eisliga 27 Pack", "baseItem": {"gameType": "EXPANSION"}}}
        ]}}}}),
        "/api.amazon.com/auth/register" if !body.contains("code_verifier") || !body.contains("\"authorization_code\":\"c\"") => return (400, json!({})),
        "/api.amazon.com/auth/register" => json!({"response": {"success": {"tokens": {"bearer": {
            "access_token": "z", "refresh_token": "zr", "expires_in": "3600"
        }}}}}),
        "/api.amazon.com/auth/token" => json!({"access_token": "z2", "expires_in": 3600}),
        "/gaming.amazon.com/api/distribution/entitlements" => if body.contains("\"nextToken\":null") { json!({
            "nextToken": "n",
            "entitlements": [{"entitlementDateFromEpoch": 1700000000000i64, "product": {"id": "amzn1.a", "title": "Sternenwerft (USK 12)", "productDetail": {"iconUrl": "https://img.test/a.svg"}}}]
        }) }
            else { json!({"entitlements": [
                {"entitlementDateFromEpoch": "1690000000000", "product": {"id": "amzn1.c", "title": "Runen & Ruinen"}}, {"product": {"id": "x", "title": "Altlast", "productLine": "Twitch:FuelEntitlement"}}
            ]}) },
        "/store-content.ak.epicgames.com/api/content/productmapping" => json!({
            "n9": "moorgeister", "n8": "nur-epic-moor", "n7": "sturmkap", "x": "../boese", "y": 5
        }),
        p if p.starts_with("/store-content.ak.epicgames.com/api/de/content/products/") => { let s = p.rsplit('/').next().unwrap();
            json!({"productName": match s {
                "moorgeister" => "Moorgeister", "sturmkap" => "Sturmkap", _ => ""
            }, "pages": [{
                "type": "offer", "offer": {"id": "falsch", "namespace": "n"}
            }, {"type": "productHome", "offer": {"id": format!("o-{s}"), "namespace": "n"},
                "data": {
                    "about": {
                        "shortDescription": "Kurz", "description": "# Titel\n\n**Fett** <script>x</script>\n\n![b](https://x/y.png)",
                        "developerAttribution": "Studio", "image": {"src": "https://img.test/ep.svg"}
                    },
                    "carousel": {"items": [{"image": {}}, {"image": {"src": "https://img.test/e1.svg"}}]}, "meta": {"releaseDate": "2026-05-04T10:00:00.000Z"}
                }}]}) }
        "/accounts.nintendo.com/connect/1.0.0/api/session_token" => {
            if !body.contains("session_token_code=c&") || body.ends_with("verifier=") {
                return (400, json!({"error": "invalid_request"}));
            }
            json!({"session_token": "sitzung"})
        }
        "/accounts.nintendo.com/connect/1.0.0/api/token" => json!({"id_token": "id", "access_token": "zugang"}),
        "/web.np.playstation.com/api/graphql/v1/op" if q.contains("storeRetrieveWishlist") => json!({"data": {"storeWishlistSecure": [{"id": "EP1", "name": "Segelinsel", "boxArt": {"url": "https://img.test/ps.svg"}}, null]}}),
        "/wb.lp1.savanna.srv.nintendo.net/graphql" => {
            let hidden = serde_json::from_str::<Value>(body).unwrap()["variables"]["isHidden"] == true;
            let card = |id: &str, name: &str, game: bool, lent: bool| json!({"applicationId": id, "applicationName": name, "hasReleasedApplication": game, "hasReleasedNxApplication": true, "isLending": lent});
            let views = if hidden { vec![] } else { vec![card("01", "Inselleben", true, false), card("02", "Nur Zusatz", false, false), card("03", "Geliehen", true, true)] };
            json!({"data": {"account": {"vgc": {"vgcViewsV2": {"offsetInfo": {"total": views.len()}, "views": views}}}}})
        }
        "/app-api.znej.nintendo.com/api/v2.0/users/me/play_histories" => json!({"playHistories": [
            {"titleId": "01", "titleName": "Inselleben", "platform": "HAC", "totalPlayedMinutes": 300, "lastPlayedAt": "2026-12-01T10:00:00Z"},
            {"titleId": "09", "titleName": "Modulheld", "platform": "BEE", "totalPlayedMinutes": 45, "lastPlayedAt": "2026-11-01T10:00:00Z"},
            {"titleId": "10", "titleName": "Probierspiel Demo", "platform": "HAC", "totalPlayedMinutes": 5}
        ], "recentPlayHistories": [
            {"playedDate": "2026-12-01T00:00:00+09:00", "dailyPlayHistories": [{"titleId": "01", "titleName": "Inselleben", "platform": "HAC", "totalPlayedMinutes": 80}, {"titleId": "77", "totalPlayedMinutes": 20}]},
            {"playedDate": "2026-11-30T00:00:00+09:00", "dailyPlayHistories": [{"titleId": "01", "titleName": "Inselleben", "platform": "HAC", "totalPlayedMinutes": 0}]}
        ]}),
        "/api.github.com/repos/Leikora/Leikora/releases/latest" => match RELEASE.lock().unwrap().as_str() {
            "" => return (404, json!({"message": "Not Found"})),
            v => json!({"tag_name": format!("v{v}"), "published_at": "2026-12-20T10:00:00Z", "body": "### Added\n- Game series with progress\n- Error report"}),
        },
        p if p.starts_with("/leikora.scarala.de/") => return feed(p),
        "/www.nintendo.com/us/nintendo-direct/archive/" => {
            let (y, m, d) = leikora_core::sys::date(leikora_core::sys::now() / 86400 + 9);
            let say = |t: &str| json!({"json": {"content": [{"content": [{"value": t}]}]}});
            return html(format!("<script id=\"__NEXT_DATA__\" type=\"application/json\">{}</script>", json!({"props": {"pageProps": {"initialApolloState": {
                "a": {"__typename": "NintendoDirect", "slug": format!("{m}-{d}-{y}"), "name": format!("Inselpost Direct {m}.{d}.{y}"), "description": say("Tune in at 6 a.m. PT for 15 minutes")},
                "b": {"__typename": "NintendoDirect", "slug": "9-9-2026", "name": "Nintendo Direct 9.9.2026 + Nintendo Treehouse: Live", "description": say("7am PT")},
                "c": {"__typename": "NintendoDirect", "slug": "9-8-2026", "name": "Laternenfest Direct 9.8.2026", "description": say("7am PT")}
            }}}})));
        }
        "/www.nintendo.com/us/nintendo-direct/9-8-2026/" => {
            let g = |n: &str, k: &str| json!({"__typename": "Product", "name": n, "urlKey": k, "topLevelCategory": {"code": "GAMES"}, "releaseDate": "2026-11-12T00:00:00.000Z", "productImage": {"publicId": "store/x"}});
            return html(format!("<script id=\"__NEXT_DATA__\" type=\"application/json\">{}</script>", json!({"props": {"pageProps": {"initialApolloState": {
                "a": g("Inselpost™ – Nintendo Switch™ 2 Edition", "inselpost-switch-2"), "b": g("Inselpost™ Upgrade Pack", "x"), "c": g("Laternenfest", "laternenfest-switch-2")
            }}}})));
        }
        "/www.nintendo.com/jp/nintendo-direct/description/20260908_en-US.html" => return html("<h2>Opening</h2><p>x</p><h2>Moor &amp; Meer</h2>\n<ul><li>Platform: Nintendo Switch 2</li></ul><h2>Inselpost (free update)</h2><ul></ul>".into()),
        "/query.wikidata.org/sparql" => {
            let uri = |q: &str| json!({"value": format!("http://www.wikidata.org/entity/{q}")});
            if q.contains("SELECT+DISTINCT") {
                let row = |a: &str, s: &str| json!({"a": {"value": a}, "s": uri(s)});
                let all = [("1001", "Q900"), ("1002", "Q901"), ("1002", "Q902"), ("1008", "Q903")];
                let l: Vec<Value> = all.iter().filter(|r| q.contains(&format!("%22{}%22", r.0))).map(|r| row(r.0, r.1)).collect();
                return (200, json!({"results": {"bindings": l}}));
            }
            if q.contains("P179") {
                let row = |s: &str, name: &str, g: &str, day: &str, steam: &str, epic: &str| {
                    let mut r = json!({"s": uri(s), "g": uri("Q1"), "series": {"value": name}, "name": {"value": g}, "steam": {"value": steam}});
                    for (k, v) in [("day", day), ("epic", epic)] {
                        if !v.is_empty() {
                            r[k] = json!({"value": v})
                        }
                    }
                    r
                };
                return (200, json!({"results": {"bindings": [
                    row("Q900", "Nordwind", "Nordwind Chroniken: Eisbrand", "2025-03-04T00:00:00Z", "2001", ""),
                    row("Q900", "Nordwind", "Nordwind Chroniken", "2021-10-14T00:00:00Z", "1001,1901", ""),
                    row("Q900", "Nordwind", "Nordwind Chroniken 3", "", "2003", "nordwind-3"),
                    row("Q900", "Nordwind", "Nordwind für den C64", "1988-01-01T00:00:00Z", "", ""),
                    row("Q901", "Hafenmeister", "Hafenmeister", "2016-05-01T00:00:00Z", "2002", ""),
                    row("Q901", "Hafenmeister", "Hafenmeister 2", "2020-05-01T00:00:00Z", "1002", ""),
                    row("Q902", "Einzelgänger", "Hafenmeister 2", "2020-05-01T00:00:00Z", "1002", ""),
                    row("Q903", "Sternenwerft", "Sternenwerft", "2019-05-01T00:00:00Z", "1008", ""),
                    row("Q903", "Sternenwerft", "Moorgeister", "2022-05-01T00:00:00Z", "", "")
                ]}}));
            }
            assert!(q.replace("%20", "+").contains("timePrecision+11+."), "eine Zahl mit Punkt lehnt Wikidata ab: {q}");
            let row = |n: &str, days: i64, on: &str, epic: &str, ps: &str| { let (y, m, d) = leikora_core::sys::date(leikora_core::sys::now() / 86400 + days); json!({
            "n": {"value": n}, "d": {"value": format!("{y:04}-{m:02}-{d:02}T00:00:00Z")}, "on": {"value": on}, "epic": {"value": epic}, "ps": {"value": ps}
        }) };
            json!({"results": {"bindings": [
                row("Aschekrone", 40, "http://www.wikidata.org/entity/Q63184502,http://www.wikidata.org/entity/Q1406", "aschekrone-1a2b", "10001"),
                row("Nur auf dem Sofa", 55, "http://www.wikidata.org/entity/Q63184502", "", "10002"),
                row("Ohne Shop", 60, "http://www.wikidata.org/entity/Q1406", "", "")
            ]}}) }
        "/store.epicgames.com/graphql" => {
            let b: Value = serde_json::from_str(body).unwrap();
            let v = &b["variables"];
            let q = b["query"].as_str().unwrap();
            if q.starts_with("query detail") {
                if v["s"] != "ns-nur-epic-moor" {
                    return (200, json!({"errors": [{"message": "404"}], "data": {"Product": null, "Catalog": {"catalogNs": {"mappings": null}}, "RatingsPolls": {"getProductResult": null}}}));
                }
                return (200, json!({"data": {
                    "Product": {"sandbox": {"configuration": [
                        {"configs": {"developerDisplayName": "Moorwerk", "publisherDisplayName": "Torf GmbH", "shortDescription": "Ein Moor.", "supportedAudio": ["Deutsch"], "supportedText": ["Deutsch", "Englisch"],
                            "tags": [{"name": "Horror", "groupName": "genre"}, {"name": "Einzelspieler", "groupName": "feature"}, {"name": "Erfolge", "groupName": "epicfeature"}],
                            "technicalRequirements": {"windows": [{"title": "Prozessor (Windows)", "minimum": "Core i5", "recommended": "Core i7"}, {"title": "Prozessor", "minimum": "", "recommended": ""}]}}},
                        {"configs": {"longDescription": "<!--text-->\nIm **Moor**\n\nTiefer\n=====", "keyImages": [
                            {"type": "heroCarouselVideo", "url": "com.epicgames.video://vid-1?cover=https%3A%2F%2Fimg.test%2Fc.svg"}, {"type": "featuredMedia", "url": "https://img.test/m1.svg"}, {"type": "featuredMedia", "url": "https://img.test/m2.svg"}
                        ]}}, {}
                    ]}},
                    "Catalog": {"catalogNs": {"mappings": [{"pageSlug": "nur-epic-moor", "mappings": {"offerId": "of1"}}]}}, "RatingsPolls": {"getProductResult": {"averageRating": 4.6}}
                }}));
            }
            if q.starts_with("query offer") {
                return (200, json!({"data": {"Catalog": {"catalogOffer": {"title": "Nur Epic Moor", "releaseDate": "2025-03-02T10:00:00.000Z", "keyImages": [{"type": "OfferImageWide", "url": "https://img.test/w.svg"}]}}}}));
            }
            if q.starts_with("query videos") {
                return (200, json!({"data": {"Video": {"v0": [{"recipe": "video-webm", "mediaRefId": "r1"}, {"recipe": "video-fmp4", "mediaRefId": "r2"}, {"recipe": "video-hls", "mediaRefId": "r3"}]}}}));
            }
            if q.starts_with("query media") {
                return (200, json!({"data": {"Media": {
                    "m0": {"outputs": [{"key": "high", "contentType": "video/webm", "url": "https://v.test/h.webm"}, {"key": "audio", "contentType": "audio/webm", "url": "https://v.test/a.webm"}]},
                    "m1": {"outputs": [{"key": "low", "contentType": "application/x-mpegURL", "url": "https://v.test/l.m3u8"}, {"key": "manifest", "contentType": "application/x-mpegURL", "url": "https://v.test/x.m3u8"}]}
                }}}));
            }
            if q.starts_with("query playerProfile") {
                return (200, json!({"data": {"PlayerProfile": {"playerProfile": {"displayName": "Tester", "avatar": {"medium": "https://img.test/ea.svg"}}}}}));
            }
            if q.starts_with("mutation addToWishlist") || q.starts_with("mutation removeFromWishlist") {
                let add = q.contains("addToWishlist");
                assert!(!v["n"].as_str().unwrap().is_empty() && !v["o"].as_str().unwrap().is_empty());
                pushed(if add { "epic+" } else { "epic-" });
                return (200, json!({"data": {"Wishlist": {if add { "addToWishlist" } else { "removeFromWishlist" }: {"success": true}}}}));
            }
            if q.starts_with("query getWishlistQuery") {
                return (200, json!({"data": {"Wishlist": {"wishlistItems": {"elements": [
                    {"created": "2026-06-01T10:00:00.000Z", "offerId": "o1", "namespace": "ns-w", "offer": {"title": "Segelinsel", "keyImages": [{"type": "Thumbnail", "url": "https://img.test/ep.svg"}]}},
                    {"created": "2026-06-01T10:00:00.000Z", "offerId": "o2", "namespace": "ns-x", "offer": null}
                ]}}}}));
            }
            if q.starts_with("query Achievement") {
                let l = if v["s"] == "n1" { json!([
                    {"achievement": {"name": "a1", "hidden": false, "unlockedDisplayName": "Licht an", "lockedDisplayName": "Licht?", "unlockedDescription": "Geschafft", "lockedDescription": "Schalte das Licht ein", "unlockedIconLink": "https://img.test/a.svg", "rarity": {"percent": 40}}},
                    {"achievement": {"name": "a2", "hidden": true, "unlockedDisplayName": "Geheim", "lockedDisplayName": "Geheim", "lockedDescription": "Verrat", "rarity": {"percent": 3.5}}}
                ]) } else { Value::Null };
                return (200, json!({"data": {"Achievement": {"productAchievementsRecordBySandbox": {"totalAchievements": null, "achievements": l}}}}));
            }
            if q.starts_with("query PlayerAchievement") {
                assert_eq!(v["e"], "konto");
                return (200, json!({"data": {"PlayerAchievement": {"playerAchievementGameRecordsBySandbox": {"records": [{"totalUnlocked": 1, "playerAchievements": [
                    {"playerAchievement": {"achievementName": "a1", "unlocked": true, "unlockDate": "2026-03-01T10:00:00.000Z"}}, {"playerAchievement": {"achievementName": "a2", "unlocked": false}}
                ]}]}}}}));
            }
            assert!(b["query"].as_str().unwrap().contains("searchStore") && v["country"] == "DE" && v["locale"] == "de" && v["count"].as_u64() <= Some(40), "{v}");
            let g = |t: &str, slug: &str, now: i64, reg: i64, at: &str, tag: &str| json!({
                "id": "o", "namespace": format!("ns-{slug}"), "title": t, "description": "Kurz", "effectiveDate": at, "productSlug": null, "urlSlug": "abc", "keyImages": [{"type": "OfferImageWide", "url": "https://img.test/ew.svg"}, {"type": "featuredMedia", "url": "https://img.test/e1.svg"}],
                "tags": [{"id": tag}], "catalogNs": {"mappings": [{"pageSlug": slug}]}, "offerMappings": [],
                "price": {"totalPrice": {"currencyCode": "EUR", "discountPrice": now, "originalPrice": reg, "currencyInfo": {"decimals": 2}}}
            });
            let past = "2024-05-06T16:30:00.000Z";
            let mut l = vec![
                g("Moorgeister", "moorgeister", 1349, 2999, past, "1216"), g("Nur Epic Moor", "nur-epic-moor", 799, 999, past, "1117"), g("Sturmkap", "sturmkap-1a2b", 699, 699, past, "1367"),
                g("Gratisgrube", "gratisgrube", 0, 0, past, "1216"), g("Kommt noch", "kommt-noch", 0, 0, "2099-01-01T00:00:00.000Z", "1216")
            ];
            if DEMO.load(std::sync::atomic::Ordering::SeqCst) {
                for i in 0..16usize {
                    let t = format!("{} {}", ["Grubenfieber", "Salzwind", "Kupferstadt", "Nachtlinie"][i % 4], ["", "II", "Deluxe Edition", "Origins"][i / 4]);
                    l.push(g(t.trim(), &format!("demo-{i}"), 499 + 100 * i as i64, 2999, past, ["1216", "1117", "1367"][i % 3]))
                }
            }
            if let Some(k) = v["keywords"].as_str() {
                let k = k.to_lowercase();
                l.retain(|e| k.split(' ').any(|w| e["title"].as_str().unwrap().to_lowercase().contains(w)))
            }
            let p = |e: &Value, k: &str| e["price"]["totalPrice"][k].as_i64().unwrap();
            l.retain(|e| (v["onSale"] != true || p(e, "discountPrice") < p(e, "originalPrice")) && (v["freeGame"] != true || p(e, "originalPrice") == 0) && (v["tag"].is_null() || e["tags"][0]["id"] == v["tag"]));
            let (n, from) = (l.len(), v["start"].as_u64().unwrap_or(0) as usize);
            json!({"data": {"Catalog": {"searchStore": {"elements": l.into_iter().skip(from).collect::<Vec<_>>(), "paging": {"total": n}}}}})
        }
        "/store-site-backend-static.ak.epicgames.com/freeGamesPromotions" => { let mk = |t: &str, a: &str, b: &str| json!({
            "title": t, "id": t, "productSlug": "x", "effectiveDate": "2060-12-08T16:00:00.000Z",
            "price": {"totalPrice": {"discountPrice": 0, "originalPrice": 0, "currencyCode": "EUR", "currencyInfo": {"decimals": 2}}},
            "promotions": {"promotionalOffers": [{"promotionalOffers": [{"startDate": a, "endDate": b, "discountSetting": {"discountPercentage": 0}}]}]}
        });
            json!({"data": {"Catalog": {"searchStore": {"elements": [
                mk("Geschenkspiel", "2020-01-01T00:00:00Z", "2099-01-01T00:00:00Z"), mk("Kommt noch", "2098-01-01T00:00:00Z", "2099-01-01T00:00:00Z"), mk("Mystery Game 14 - Holiday Sale", "2020-01-01T00:00:00Z", "2099-01-01T00:00:00Z")
            ]}}}}) }
        "/www.microsoft.com/msstoreapiprod/api/autosuggest" => json!({"ResultSets": [{"Suggests": [
            {"Title": "Moorgeister Premium", "Metas": [{"Key": "BigCatalogId", "Value": "9P"}, {"Key": "ProductType", "Value": "Games"}]},
            {"Title": "Moorgeister Standard Edition", "Metas": [{"Key": "BigCatalogId", "Value": "9NAAAAAAAAAA"}, {"Key": "ProductType", "Value": "Games"}]}
        ]}]}),
        "/displaycatalog.mp.microsoft.com/v7.0/products" if q.contains("fieldsTemplate=Details") => { let av = |act: &[&str], p: f64, r: f64| json!({
            "Actions": act, "OrderManagementData": {"Price": {"CurrencyCode": "EUR", "ListPrice": p, "MSRP": r}},
            "Conditions": {"ClientConditions": {"AllowedPlatforms": [{"PlatformName": "Windows.Desktop"}]}}
        });
            json!({"Products": [{"DisplaySkuAvailabilities": [{
                "Sku": {"Properties": {"IsTrial": false}}, "Availabilities": [av(&["Details", "Purchase"], 0.0, 0.0), av(&["Purchase", "Browse"], 27.99, 29.99)]
            }]}]}) }
        "/www.fanatical.com/api/algolia/key" => json!({"key": "fk", "validUntil": 9999999999999u64}),
        p if p.starts_with("/w2m9492ddv-dsn.algolia.net/1/indexes/fan") => {
            assert!(body.contains("type:game AND price.EUR>0"), "{body}");
            let g = |n: &str, s: &str, p: f64, r: f64| json!({"name": n, "slug": s, "type": "game", "cover": "x.jpeg", "price": {"EUR": p, "USD": 1.0}, "fullPrice": {"EUR": r}, "drm": ["steam"], "percent_recommended": 88, "release_date": 1700000000});
            json!({"nbPages": 1, "hits": [g("Moorgeister Deluxe", "moorgeister-deluxe", 8.0, 40.0), g("Moorgeister", "moorgeister", 13.49, 29.99)]})
        }
        "/www.gamersgate.com/de-de/api/games/" => json!({"number_of_pages": 1, "catalog": [
            {"name": "Moorgeister", "link": "/de-de/product/moorgeister/", "image": "https://img.test/m1.svg", "raw_price": "15.00", "discount_percent": 49.983, "currency_code": "EUR", "is_available": true, "labels": {"discount": "-50%"}},
            {"name": "Moorgeister Soundtrack", "link": "/de-de/product/ost/", "raw_price": "2.00", "discount_percent": 0, "currency_code": "EUR", "is_available": true, "labels": {"dlc": "DLC"}}
        ]}),
        "/ca.account.sony.com/api/authz/v3/oauth/token" => json!({"access_token": "p", "refresh_token": "pr", "expires_in": 3600}),
        "/m.np.playstation.com/api/trophy/v1/users/me/trophyTitles" => json!({"trophyTitles": [{
            "trophyTitleName": "Pixelpunk", "definedTrophies": {"bronze": 20, "silver": 8, "gold": 3, "platinum": 1},
            "earnedTrophies": {"bronze": 14, "silver": 3, "gold": 0, "platinum": 0}
        }]}),
        "/m.np.playstation.com/api/gamelist/v2/users/me/titles" => json!({
            "nextOffset": null,
            "titles": [
                {
                    "titleId": "CUSA1", "name": "Pixelpunk", "category": "ps4_game", "playDuration": "PT10H5M", "playCount": 14, "firstPlayedDateTime": "2019-12-28T08:00:00Z", "lastPlayedDateTime": "2026-05-01T08:00:00Z",
                    "imageUrl": "https://img.test/p.svg"
                },
                {"titleId": "PPSA1", "name": "Pixelpunk", "category": "ps5_native_game", "playDuration": "PT2H"}
            ]
        }),
        "/store.steampowered.com/api/featuredcategories/" => { let it = |r: std::ops::Range<usize>, cut: i64| GAMES[r].iter().map(|g| json!({
            "id": g.0.parse::<u32>().unwrap(), "type": 0, "name": g.1, "discount_percent": cut, "original_price": 2999, "final_price": 2999 * (100 - cut) / 100,
            "currency": "EUR", "header_image": format!("https://img.test/h{}.svg", g.0), "large_capsule_image": format!("https://img.test/l{}.svg", g.0)
        })).collect::<Vec<_>>();
            json!({"specials": {"items": it(0..6, 50)}, "top_sellers": {"items": it(3..12, 0)}, "new_releases": {"items": it(6..12, 10)}}) }
        "/store.steampowered.com/api/storesearch/" => { let t = url::form_urlencoded::parse(q.as_bytes()).find(|x| x.0 == "term").unwrap().1.to_lowercase();
            json!({"items": GAMES.iter().filter(|g| g.1.to_lowercase().contains(t.trim_end_matches('™'))).map(|g| json!({
                "type": "app", "name": g.1, "id": g.0.parse::<u32>().unwrap(), "price": {"currency": "EUR", "initial": 2999, "final": 1499}
            })).collect::<Vec<_>>()}) }
        "/store.steampowered.com/api/appdetails" => app(q.split("appids=").nth(1).unwrap().split('&').next().unwrap()),
        p if p.starts_with("/store.steampowered.com/appreviews/") => panic!("abgeschaltete Adresse"),
        "/api.steampowered.com/IUserReviewsService/GetAppReviews/v1/" => json!({"response": {
            "query_summary": {"total_reviews": 12840, "total_positive": 11812},
            "reviews": if q.contains("1010") { json!([]) } else { (0..101).map(|i| json!({
                "refunded": i == 100, "author": {"playtime_at_review": 60 + i, "playtime_forever": 100 + i * 20}
            })).collect() }
        }}),
        "/catalog.gog.com/v1/catalog" if q.contains("releaseStatuses=in:upcoming") => json!({
            "pages": 1, "productCount": 2,
            "products": [
                {"id": "901", "title": "Aschewind", "storeLink": "https://www.gog.com/de/game/aschewind", "productState": "coming-soon"},
                {
                    "id": "902", "title": "Nur bei GOG", "storeLink": "https://www.gog.com/de/game/nur", "coverHorizontal": "https://img.test/ng.svg",
                    "releaseDate": day(9).0.replace('-', "."), "productState": "coming-soon"
                }
            ]
        }),
        "/store.steampowered.com/search/results/" => {
            assert!(q.contains("category1=10"));
            json!({"success": 1, "total_count": 2, "results_html": "<a data-ds-appid=\"8101\" href=x></a><a data-ds-appid=\"8102\"></a>"})
        }
        "/catalog.gog.com/v1/catalog" if q.contains("like:demo") => json!({"pages": 1, "productCount": 2, "products": [
            {"id": "71", "title": "Eisbruch (Demo)", "storeLink": "https://www.gog.com/de/game/eisbruch_demo", "coverHorizontal": "https://img.test/go1.svg", "releaseDate": "2026.12.20", "price": {"finalMoney": {"amount": "0.00", "currency": "EUR"}}},
            {"id": "72", "title": "Gratisspiel", "storeLink": "https://www.gog.com/de/game/gratis", "price": {"finalMoney": {"amount": "0.00", "currency": "EUR"}}}
        ]}),
        "/catalog.gog.com/v1/catalog" if q.contains("limit=48") => json!({"pages": 1, "productCount": 4, "products": (0..4).map(|i| json!({"id": format!("8{i}"), "title": (["Eisbruch", "Wurzelwerk", "Alte Mühle", "Tiefenrausch"][i]), "storeLink": format!("https://www.gog.com/de/game/g{i}"), "coverHorizontal": format!("https://img.test/go{i}.svg"), "reviewsRating": 44, "releaseDate": "2025.05.01", "tags": [{"name": "Abenteuer", "slug": "adventure"}],
            "price": {
                "discount": "-60%", "finalMoney": {"amount": format!("{}.49", 3 + i * 4), "currency": "EUR"},
                "baseMoney": {"amount": "29.99", "currency": "EUR"}
            }})).collect::<Vec<_>>()}),
        "/emerald.xboxservices.com/xboxcomfd/browse" => { let b: Value = serde_json::from_str(body).unwrap();
            let f = String::from_utf8({ use base64::Engine; base64::engine::general_purpose::STANDARD.decode(b["Filters"].as_str().unwrap()).unwrap() }).unwrap();
            assert!(f.contains("PlayWith"));
            let it = |id: &str, t: &str, d: Value, p: Option<f64>| json!({"title": t, "productId": id, "releaseDate": d, "shortDescription": "Kurz", "categories": ["Simulation"], "images": {"superHeroArt": {"url": format!("https://img.test/xb{id}.svg")}},
                "specificPrices": {"purchaseable": p.map(|p| json!([{
                    "listPrice": p, "msrp": 39.99, "discountPercentage": 50, "currency": "EUR", "availabilityActions": ["Details", "Purchase", "Browse"]
                }])).unwrap_or(json!([]))}});
            json!({
                "productSummaries": if b["EncodedCT"].is_string() { json!([]) } else { json!([
                    it("X1", "Papierdrachen", json!(format!("{}T00:00:00Z", day(20).0)), None),
                    it("X2", "Nur bei Xbox", json!(format!("{}T00:00:00Z", day(12).0)), None),
                    it("X3", "Nur bei Xbox Deluxe Edition", json!(format!("{}T00:00:00Z", day(12).0)), None),
                    it("X4", "Eisbruch", json!("2025-01-01T00:00:00Z"), Some(19.99)), it("X5", "Segelzeit", json!("2025-02-01T00:00:00Z"), Some(9.99))
                ]) },
                "channels": {"X": {"totalItems": 5}}
            }) }
        "/cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/eur.min.json" => json!({"date": "2026-12-29", "eur": {"eur": 1, "usd": 1.0, "gbp": 0.8, "brl": 5.0, "jpy": 160, "pln": 4.0, "chf": 0.9}}),
        "/u3b6gr4ua3-dsn.algolia.net/1/indexes/store_game_pt_br/query" => {
            let g = |t: &str, p: f64, r: f64, dlc: bool| json!({"title": t, "nsuid": "70010000000042", "productImage": "a/b", "releaseDate": "2025-03-04T00:00:00.000Z", "url": format!("/pt-br/store/products/{}/", t.to_lowercase()), "isOnlyDlc": dlc, "price": {"finalPrice": p, "regPrice": r}, "eshopDetails": {"currency": "BRL"}, "gameGenreLabels": ["Corrida"]});
            json!({"nbHits": 3, "hits": [g("Eisbruch", 50.0, 100.0, false), g("Eisbruch Pass", 9.0, 9.0, true), g("Wurzelwerk", 20.0, 20.0, false)]})
        }
        "/search.nintendo.jp/nintendo_soft/search.json" => json!({"result": {"total": 1, "items": [{"title": "Eisbruch", "nsuid": "70010000000043", "iurl": "abc", "price": 7600, "current_price": 5700, "drate": [25.0], "sdate": "2024.9.6", "maker": "任天堂"}]}}),
        "/searching.nintendo-europe.com/de/select" if q.contains("nsuid_txt") => json!({"response": {"docs": [{"title": "Segelinsel", "nsuid_txt": ["7001"], "image_url_sq_s": "https://img.test/segel.svg", "url": "/x"}]}}),
        "/searching.nintendo-europe.com/de/select" => { let it = |t: &str, d: String, pretty: String, p: f64| json!({
            "title": t, "nsuid_txt": ["70010000000001"], "url": "/de-de/Spiele/x.html", "date_from": d, "pretty_date_s": pretty,
            "image_url_h16x9_s": format!("https://img.test/n{}.svg", t.len()), "price_regular_f": 24.99, "price_discounted_f": p, "price_sorting_f": p,
            "price_has_discount_b": p < 24.0, "price_discount_percentage_f": 40, "excerpt": "Kurz"
        });
            if q.contains("NOW+TO") || q.contains("NOW%20TO") { json!({"response": {
                "numFound": 2,
                "docs": [
                    it("Nur für Switch", format!("{}T00:00:00Z", day(15).0), day(15).1, 24.99),
                    it("Irgendwann im Jahr", format!("{}T00:00:00Z", day(300).0), "2027".into(), 24.99)
                ]
            }}) }
            else { json!({"response": {
                "numFound": 2,
                "docs": [
                    it("Sternwarte", "2025-01-01T00:00:00Z".into(), "01.01.2025".into(), 14.99),
                    it("Inselpost", "2025-01-01T00:00:00Z".into(), "01.01.2025".into(), 12.49)
                ]
            }}) } }
        "/web.np.playstation.com/api/graphql/v1/op" => { assert!(q.contains("productGenres") || q.contains("FULL_GAME")); json!({"data": {"categoryGridRetrieve": {
            "pageInfo": {"totalCount": 2},
            "products": [
                {
                    "id": "EP1", "name": "Funkstille", "price": {"basePrice": "€59,99", "discountedPrice": "€23,99"},
                    "media": [{"role": "MASTER", "type": "IMAGE", "url": "https://img.test/ps1.svg"}]
                },
                {"id": "EP2", "name": "Nachtexpress", "price": {"basePrice": "€1.029,99", "discountedPrice": "€31,99"}, "media": []}
            ]
        }}}) }
        "/de.gamesplanet.com/api/v1/products/feed.xml" => Value::String(format!(
            "<products>{}</products>",
            [
                ("Moorgeister", "1009", "9.49"), ("Eisbruch", "6100", "4.49"), ("Kohlenstaub", "777", "7.99")
            ].map(|(t, i, p)| format!("<product><name>{t}</name><price>{p}</price><price_base>29.99</price_base><link>https://de.gamesplanet.com/game/{i}</link><category>Adventure</category><delivery_type>steam</delivery_type><steam_id>app/{i}</steam_id><teaser620>https://img.test/gp{i}.svg</teaser620></product>")).concat()
        )),
        "/www.instant-gaming.com/sitemap_ig.xml" => Value::String(
            ["de", "en", "en_2"].map(|l| format!("<sitemap><loc>https://www.instant-gaming.com/sitemap_ig_products_{l}.xml</loc></sitemap>")).concat(),
        ),
        "/www.instant-gaming.com/sitemap_ig_products_en.xml" => Value::String(
            ["1-buy-moorgeister-pc-game-steam-latin-america", "2-buy-moorgeister-pc-steam", "3-buy-moorgeister-switch-nintendo-eshop", "4-buy-eisbruch-pc-steam",
             "6-buy-moorgeister-xbox-one-game-microsoft-store-turkey", "7-buy-moorgeister-playstation-5-playstation-store"]
                .map(|s| format!("<url><loc>https://www.instant-gaming.com/en/{s}/</loc><lastmod>2026-12-01</lastmod></url>"))
                .concat(),
        ),
        "/www.instant-gaming.com/sitemap_ig_products_en_2.xml" => {
            Value::String("<url><loc>https://www.instant-gaming.com/en/5-buy-moorgeister-pc-game-gog-com-europe/</loc></url>".into())
        }
        p if p.starts_with("/www.instant-gaming.com/de/") => {
            let (id, stock, price, lands) = match p.split('/').nth(3).unwrap_or("") {
                "1-" => (1, "InStock", "3.99", vec!["AR", "BR"]),
                "3-" => (3, "InStock", "2.49", vec!["DE"]),
                "7-" => (7, "InStock", "4.99", vec![]),
                "2-" => (2, "InStock", "8.29", vec!["AT", "DE"]),
                "4-" => (4, "OutOfStock", "2.09", vec![]),
                "5-" => (5, "InStock", "9.19", vec![]),
                _ => return (404, Value::Null),
            };
            let lands: String = lands.iter().map(|l| format!("<meta itemprop=\"eligibleRegion\" content=\"{l}\" />")).collect();
            Value::String(format!(
                "<meta itemprop=\"url\" content=\"https://www.instant-gaming.com/de/{id}-kaufen/\" /><meta itemprop=\"availability\" content=\"http://schema.org/{stock}\" /><meta itemprop=\"priceCurrency\" content=\"EUR\" /><meta itemprop=\"price\" content=\"{price}\" data-price-eur=\"{price}\" />{lands}<div class=\"retail\"> 30&nbsp;€ </div>"
            ))
        }
        "/www.indiegala.com/store_games_rss" => Value::String("<rss><channel><item><title><![CDATA[Moorgeister]]></title><link>https://www.indiegala.com/store/game/moorgeister/1009</link><priceEUR>29.99</priceEUR><discountPriceEUR>8.49</discountPriceEUR><date>2025-01-01T00:00:00Z</date><state>available</state><boximg>moor.jpg</boximg><drminfo>Steam key</drminfo></item></channel></rss>".into()),
        "/api.greenmangaming.com/api/productfeed/prices/current" => Value::String("<products><product><product_name>Moorgeister™</product_name><price>10.99</price><rrp_price>29.99</rrp_price><currency>EUR</currency><deep_link>https://www.greenmangaming.com/games/moor/</deep_link><drm>steam</drm><steamapp_id>1009</steamapp_id><image_url>https://img.test/gm.svg</image_url></product><product><product_name>Guthaben</product_name><price>10</price><drm>giftcard</drm><deep_link>https://www.greenmangaming.com/x</deep_link></product></products>".into()),
        "/catalog.gog.com/v1/catalog" => json!({"products": [
            {
                "id": "77", "slug": "moorgeister", "title": "Moorgeister", "storeLink": "https://www.gog.com/de/game/moorgeister",
                "coverHorizontal": "https://img.test/g.svg",
                "price": {
                    "final": "11,99 €", "discount": "-60%", "finalMoney": {"amount": "11.99", "currency": "EUR"},
                    "baseMoney": {"amount": "29.99", "currency": "EUR"}
                }
            },
            {"id": "99", "title": "Ganz anderes Spiel", "price": null}
        ]}),
        p if p.starts_with("/catalog.gamepass.com/") => json!([{"siglId": "x"}, {"id": "9NAAAAAAAAAA"}]),
        p if p.starts_with("/displaycatalog.mp.microsoft.com/") => json!({"Products": [{"LocalizedProperties": [{"ProductTitle": "Tiefsee Kolonie"}]}]}),
        _ => return (404, json!({"error": path})),
    };
    (200, v)
}

pub fn upstream() -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut r = BufReader::new(&c);
                let mut first = String::new();
                if r.read_line(&mut first).unwrap_or(0) == 0 {
                    return;
                }
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0)
                    }
                }
                let mut body = vec![0; len];
                let _ = r.read_exact(&mut body);
                let mut w = first.split_whitespace();
                let (method, u) = (w.next().unwrap_or(""), w.next().unwrap_or("").to_string());
                let loc = if u.contains("/oauth/authorize") { Some("com.scee.psxandroid.scecompcall://redirect/?code=v3.abc&cid=1") } else { None };
                let (st, head, out) = match loc {
                    Some(l) => (302, format!("Location: {l}\r\n"), String::new()),
                    None => {
                        use std::sync::atomic::Ordering::SeqCst;
                        let steam = u.starts_with("/api.steampowered.com/") || u.starts_with("/store.steampowered.com/");
                        ASKED.fetch_add(u.contains("IStoreQueryService") as usize, SeqCst);
                        let (st, v) = if steam && JAM.load(SeqCst) { (429, json!({})) } else { route(&u, method, &String::from_utf8_lossy(&body)) };
                        if st == 404 {
                            eprintln!("MOCK 404 {u}")
                        }
                        (st, "Content-Type: application/json\r\n".into(), if let Value::String(x) = &v { x.clone() } else { v.to_string() })
                    }
                };
                let _ = write!(&c, "HTTP/1.1 {st} X\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
            });
        }
    });
    base
}

fn bild(r: u8, g: u8) -> Vec<u8> {
    let crc = |b: &[u8]| {
        let mut c = !0u32;
        for x in b {
            c ^= *x as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb88320 ^ (c >> 1) } else { c >> 1 }
            }
        }
        !c
    };
    let (w, h) = (64u32, 36u32);
    let raw: Vec<u8> = (0..h).flat_map(|y| std::iter::once(0).chain((0..w).flat_map(move |x| [r, g.saturating_add((y * 3) as u8), (x * 3) as u8]))).collect();
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 1, 1];
    z.extend((raw.len() as u16).to_le_bytes());
    z.extend((!(raw.len() as u16)).to_le_bytes());
    z.extend(&raw);
    z.extend((b << 16 | a).to_be_bytes());
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |t: &[u8], d: &[u8]| {
        o.extend((d.len() as u32).to_be_bytes());
        let mut x = t.to_vec();
        x.extend(d);
        o.extend(&x);
        o.extend(crc(&x).to_be_bytes());
    };
    let mut hd = vec![];
    hd.extend(w.to_be_bytes());
    hd.extend(h.to_be_bytes());
    hd.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &hd);
    chunk(b"IDAT", &z);
    chunk(b"IEND", b"");
    o
}

#[allow(dead_code)]
pub fn steam_dir(d: &std::path::Path) -> std::path::PathBuf {
    d.join("steam")
}
pub fn alone() -> std::sync::MutexGuard<'static, ()> {
    static M: Mutex<()> = Mutex::new(());
    M.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn pc(d: &Path) {
    let w = |p: &str, s: &str| {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    };
    let at = |p: &str| d.join(p).display().to_string();
    w(
        "steam/steamapps/libraryfolders.vdf",
        &format!(
            "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" \"{}\" }}\n\"1\" {{ \"path\" \"{}\" }}\n\"2\" {{ \"path\" \"/fehlt\" }} }}",
            at("steam"),
            at("steam2")
        ),
    );
    let acf = |id: &str, n: &str, f: u32| {
        format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{n}\"\n\t\"StateFlags\"\t\t\"{f}\"\n\t\"installdir\"\t\t\"{n}\"\n\t\"SizeOnDisk\"\t\t\"12884901888\"\n\t\"LastPlayed\"\t\t\"1797000000\"\n}}")
    };
    w("steam/steamapps/appmanifest_1001.acf", &acf("1001", "Nordwind Chroniken", 6));
    w("steam/steamapps/appmanifest_228980.acf", &acf("228980", "Steamworks Common Redistributables", 4));
    w("steam/steamapps/appmanifest_1002.acf", &acf("1002", "Halb geladen", 1026));
    w("steam2/steamapps/appmanifest_1004.acf", &acf("1004", "Synthwave Racer", 6));
    w(
        "ProgramData/Epic/EpicGamesLauncher/Data/Manifests/a.item",
        &json!({
            "AppName": "App1", "MainGameAppName": "App1", "DisplayName": "Leuchtfeuer", "InstallLocation": at("epic/l"), "LaunchExecutable": "l.exe",
            "InstallSize": 5000, "CatalogNamespace": "n1", "CatalogItemId": "i1"
        })
        .to_string(),
    );
    w("ProgramData/Epic/EpicGamesLauncher/Data/Manifests/b.item", &json!({"AppName": "Dlc", "MainGameAppName": "App1", "DisplayName": "DLC"}).to_string());
    w(
        "gog/m/goggame-77.info",
        &json!({"playTasks": [{"isPrimary": true, "type": "FileTask", "path": "bin/m.exe", "arguments": "-lang \"de de\""}]}).to_string(),
    );
    w("ea/__Installer/installerdata.xml", "<DiPManifest><contentIDs><contentID>111</contentID><contentID>222</contentID></contentIDs></DiPManifest>");
    w("ubi/spiel/x", "");
    let png = |p: &str, r: u8, g: u8| {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, bild(r, g)).unwrap();
    };
    for i in 0..5u8 {
        png(&format!("steam/userdata/77/760/remote/1009/screenshots/2026120{i}_1.png"), 30 + i * 30, 90);
    }
    png("steam/userdata/77/760/remote/1009/screenshots/thumbnails/20261200_1.png", 30, 90);
    png("home/Videos/Captures/Leuchtfeuer 28.12.2026 01_31_10.png", 200, 80);
    png("home/Videos/Captures/Anderes Programm 28.12.2026 01_31_10.png", 200, 80);
    png("home/Pictures/Pixelpunk/a.png", 90, 200);
    png("gog/m/Saved/Screenshots/b.png", 120, 20);
    w("gog/m/Mods/eins/x.txt", "");
    w("gog/m/Mods/zwei/x.txt", "");
    w(
        "XboxGames/Wolkenfabrik/Content/MicrosoftGame.config",
        "<Game configVersion=\"1\"><ExecutableList><Executable Name=\"w.exe\" Id=\"Game\"/></ExecutableList><StoreId>9NBLGGH4R315</StoreId><ShellVisuals DefaultDisplayName=\"Wolkenfabrik\"/></Game>"
    );
    w("home/Games/Mein Spiel/meinspiel.exe", "");
    w("home/Games/Mein Spiel/unins000.exe", "");
    w("home/Games/Leer/readme.txt", "");
    w("home/geheim.txt", "geheim");
    let c = rusqlite::Connection::open({
        let p = d.join("Local/Amazon Games/Data/Games/Sql");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::create_dir_all(d.join("amazon/s")).unwrap();
        p.join("GameInstallInfo.sqlite")
    })
    .unwrap();
    c.execute_batch(&format!(
        "CREATE TABLE DbSet(Id TEXT, ProductTitle TEXT, InstallDirectory TEXT, Installed INT); INSERT INTO DbSet VALUES('amzn1.a','Sternenwerft','{}',1),('amzn1.b','Weg','/weg',1);",
        at("amazon/s")
    )).unwrap();
    let un = r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut r = serde_json::Map::new();
    let mut k = |p: String, v: Value| {
        r.insert(p, v);
    };
    let gp = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    k(format!(r"{gp}\0000"), json!({"DriverDesc": "NVIDIA GeForce RTX 3070", "HardwareInformation.qwMemorySize": "8589934592"}));
    k(format!(r"{gp}\0001"), json!({"DriverDesc": "Microsoft Basic Display Adapter"}));
    k(r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0".into(), json!({"ProcessorNameString": "AMD Ryzen 7 5800X 8-Core Processor"}));
    k(r"HKCU\Software\Valve\Steam".into(), json!({"SteamPath": at("steam")}));
    for s in ["steam", "com.epicgames.launcher", "origin2", "uplay", "battlenet", "amazon-games"] {
        k(format!(r"HKCR\{s}\shell\open\command"), json!({"": format!("\"C:\\{s}\\{s}.exe\" \"%1\"")}));
    }
    k(r"HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\77".into(), json!({"gameName": "Moorgeister", "path": at("gog/m"), "dependsOn": ""}));
    k(r"HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\79".into(), json!({"gameName": "Zusatz", "path": at("gog/m"), "dependsOn": "77"}));
    k(
        format!(r"{un}\{{EA-1}}"),
        json!({"DisplayName": "Eisliga 27", "InstallLocation": at("ea"), "UninstallString": r"C:\Program Files\Common Files\EAInstaller\x\Cleanup.exe"}),
    );
    k(
        format!(r"{un}\Diablo"),
        json!({
            "DisplayName": "Diablo IV", "InstallLocation": "/bnet",
            "UninstallString": "\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=deDE --uid=fenris --displayname=\"Diablo IV\""
        }),
    );
    k(r"HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\46".into(), json!({"InstallDir": at("ubi/spiel")}));
    k(format!(r"{un}\Uplay Install 46"), json!({"DisplayName": "Klippenläufer"}));
    k(
        format!(r"{un}\Rockstar"),
        json!({
            "DisplayName": "Wüstenritt", "InstallLocation": "\"/rs\"",
            "UninstallString": "\"C:\\Program Files\\Rockstar Games\\Launcher\\Launcher.exe\" -enableFullMode -uninstall=wr1"
        }),
    );
    k(
        r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\Studio.Wolkenfabrik_1.0.0.0_x64__abc"
            .into(),
        json!({"PackageRootFolder": at("XboxGames/Wolkenfabrik/Content")}),
    );
    w("reg.json", &Value::Object(r).to_string());
    for (k, v) in [
        ("TEST_REGISTRY", "reg.json"),
        ("ProgramData", "ProgramData"),
        ("LOCALAPPDATA", "Local"),
        ("APPDATA", "Roaming"),
        ("USERPROFILE", "home"),
        ("TEST_DRIVE", ""),
    ] {
        std::env::set_var(k, d.join(v));
    }
}

pub fn roms(d: &Path) -> Value {
    let r = d.join("roms");
    std::fs::create_dir_all(&r).unwrap();
    std::fs::write(d.join("snes9x.exe"), "x").unwrap();
    for f in ["Chrono Trigger (USA).sfc", "Legend of Zelda, The - A Link to the Past (Europe).sfc", "Terranigma (Germany) (Disc 2).sfc", "liesmich.txt"] {
        std::fs::write(r.join(f), "x").unwrap();
    }
    json!([{"system": "snes", "exe": d.join("snes9x.exe").display().to_string(), "dir": r.display().to_string(), "args": "\"{rom}\""}])
}
pub fn pc_more(d: &Path) {
    let w = |p: &str, s: &str| {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    };
    let at = |p: &str| d.join(p).display().to_string();
    w(
        "Roaming/Humble App/config.json",
        &json!({"game-collection-4": [
            {
                "gameName": "Alpha Kolonie", "machineName": "alpha", "downloadMachineName": "alpha", "status": "installed", "filePath": "D:\\Humble\\Alpha",
                "executablePath": "bin\\alpha.exe", "lastPlayed": "1790000000"
            },
            {"gameName": "Nicht da", "machineName": "x", "status": "available"}
        ]})
        .to_string(),
    );
    w("ProgramData/Riot Games/RiotClientInstalls.json", &json!({"rc_live": "C:/Riot Games/Riot Client/RiotClientServices.exe"}).to_string());
    w(
        "ProgramData/Riot Games/Metadata/valorant.live/valorant.live.product_settings.yaml",
        "product_install_full_path: \"C:/Riot Games/VALORANT/live\"\nproduct_install_root: \"C:/Riot Games\"\nshortcut_name: \"VALORANT.lnk\"\n",
    );
    w("ProgramData/Riot Games/Metadata/Riot Client./Riot Client.settings.yaml", "user_data_paths: []\n");
    w("ProgramData/Wargaming.net/GameCenter/apps/WOT.EU.PRODUCTION/abc", &at("wot"));
    w(
        "wot/game_metadata/metadata.xml",
        "<protocol><predefined_section><app_id>WOT.EU.PRODUCTION</app_id><shortcut_name>World_of_Tanks_EU</shortcut_name><executables><executable>WorldOfTanks.exe</executable><executable emul=\"wgc_mac\">mac.exe</executable></executables></predefined_section></protocol>"
    );
    w(
        "Roaming/Paradox Interactive/launcher-v2/userSettings.json",
        &json!({
            "gameLibraryPaths": [
                at("pdx"), {"gameId": "kronenland", "installationPath": at("pdx/k")},
                {"gameId": "hoi4", "installationPath": "D:\\SteamLibrary\\steamapps\\common\\Hearts"}
            ],
            "gamesLaunched": {"kronenland": 1790000000000i64}
        })
        .to_string(),
    );
    w("pdx/k/launcher-settings.json", &json!({"gameId": "kronenland", "displayName": "Kronenland", "exePath": "binaries/k.exe"}).to_string());
    w(
        "Roaming/.minecraft/launcher_profiles.json",
        &json!({"profiles": {"a": {"lastUsed": "2026-12-01T18:00:00.000Z"}, "b": {"lastUsed": "1970-01-01T00:00:00.000Z"}}}).to_string(),
    );
    w(
        "Roaming/IGClient/config.json",
        &json!({"gala_data": {"data": {"showcase_content": {"content": {"user_collection": [
            {
                "prod_name": "Kleine Laterne", "prod_slugged_name": "kleine-laterne", "prod_dev_namespace": "studio", "prod_id_key_name": "kl1",
                "prod_dev_image": "a.jpg"
            },
            {"prod_name": "Rübenkönig", "prod_slugged_name": "rk", "prod_dev_namespace": "studio"}
        ]}}}}})
        .to_string(),
    );
    w(
        "Roaming/IGClient/storage/installed.json",
        &json!([{
            "target": {"item_data": {"name": "Rübenkönig", "slugged_name": "rk"}, "game_data": {"exe_path": "rk.exe", "args": ""}}, "path": ["D:\\IG"],
            "playtime": 7200
        }])
        .to_string(),
    );
    let mut r: serde_json::Map<String, Value> = serde_json::from_str(&std::fs::read_to_string(d.join("reg.json")).unwrap()).unwrap();
    r.insert(r"HKCU\Software\Cognosphere\HYP\1_0\hkrpg_global".into(), json!({"GameInstallPath": "D:\\Hoyo\\Star Rail Game"}));
    r.insert(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\HYP_1_0_global".into(),
        json!({"DisplayName": "HoYoPlay", "InstallPath": "D:\\Hoyo\\HoYoPlay"}),
    );
    w("reg.json", &Value::Object(r).to_string());
}

#[derive(Default)]
pub struct TestHost {
    pub notes: Mutex<Vec<String>>,
    pub silent: Mutex<usize>,
    pub bad: Mutex<bool>,
}
impl Host for TestHost {
    fn emit(&self, _: &str, _: Value) {}
    fn web_login(&self, f: &WebLogin, silent: bool) -> anyhow::Result<Value> {
        if silent {
            *self.silent.lock().unwrap() += 1;
        }
        if f.driver.contains("rgOwnedApps") {
            return Ok(if silent && *self.bad.lock().unwrap() { json!({"out": true}) } else { json!({"own": "1003.7003"}) });
        }
        if f.driver.contains("/wishlist-items?") {
            return Ok(if silent && *self.bad.lock().unwrap() { json!({"out": true}) } else { json!({"ids": ["7001"]}) });
        }
        if f.driver.contains("AjaxLoadMoreHistory") {
            if silent && *self.bad.lock().unwrap() {
                return Ok(json!({"out": true}));
            }
            let one = |d: &str, k: &str, p: &str, l: &[&str]| json!([d, k, p, l.iter().map(|n| json!([n, false])).collect::<Vec<_>>(), false, ""]);
            return Ok(
                json!({"all": 9, "market": 2, "acc": "", "lic": [["12 Nov, 2024", "Hafenmeister 2 Retail", "key"], ["3 Feb, 2023", "Nordwind Chroniken (ROW)", "gift"], ["1 Jan, 2022", "Sternenwerft", "key"], ["1 Jan, 2021", "Fremdes Spiel", "key"], ["5 Mar, 2020", "Tiefsee Kolonie Retail", "key"]], "rows": [
                    one("12 Nov, 2026", "Purchase", "19,99€", &["Synthwave Racer"]), one("3 Jul, 2025", "Purchase", "30,--€", &["Pixelpunk", "Hafenmeister 2"]),
                    one("2 Jul, 2025", "Purchase", "9,99€", &["Vergessener Turm"]), one("1 Jul, 2025", "Gift Purchase", "14,99€", &["Pixelpunk"]),
                    one("5 May, 2025", "Purchase", "25,00€", &["Purchased 25,00€ Wallet Credit"]), one("4 May, 2025", "In-Game Purchase", "4,99€", &["Pixelpunk"]),
                    one("3 May, 2025", "Purchase", "24,99€", &["Runen & Ruinen"])
                ]}),
            );
        }
        if f.driver.contains("__pfb") {
            if silent && *self.bad.lock().unwrap() {
                return Ok(json!({"out": true}));
            }
            return Ok(match f.platform.as_str() {
                "epic" => json!({"rows": [
                    {"a": 1780000000000i64, "k": "PURCHASE COMPLETED", "t": 14.99, "c": "EUR", "i": [["Leuchtfeuer", 14.99, 0]], "n": ""},
                    {"a": 1770000000000i64, "k": "PURCHASE COMPLETED", "t": 0, "c": "EUR", "i": [["Moorgeister", 0, 0]], "n": ""},
                    {"a": 1775000000000i64, "k": "PURCHASE COMPLETED", "t": 8.99, "c": "EUR", "i": [["1,000 V-Bucks", 8.99, 0]], "n": ""}
                ]}),
                "humble" => {
                    json!({"rows": [{"a": "2025-07-23T17:42:57", "k": "", "t": 12, "c": "EUR", "i": [["Pixelpunk", null, 0], ["Hafenmeister 2", null, 0], ["Ein Buch", null, 0]], "n": "Humble Kolonien Bundle"}]})
                }
                "gog" => {
                    json!({"rows": [{"a": 1780000000, "k": "", "t": "9.99", "c": "EUR", "i": [["Etwas", null, 0]], "n": ""}], "free": 7, "part": "HTTP 403"})
                }
                "nintendo" => json!({"rows": [], "shape": "li\n span xxx 00"}),
                _ => json!({"rows": []}),
            });
        }
        if f.driver.contains("addWishlistItem") {
            pushed(if silent { "seite(still)" } else { "seite" });
            let there = !silent && f.platform == "nintendo";
            return Ok(if there { json!({"70010000000001": {"ok": true}}) } else { json!({}) });
        }
        Ok(match f.platform.as_str() {
            "steam" => json!({"token": jwt()}),
            "playstation" => json!({"npsso": "abc123"}),
            "ubisoft" => json!({"ticket": "t", "sessionId": "s", "userId": "u1", "rememberMeTicket": "r", "expiration": "2020-01-01T00:00:00Z"}),
            "battlenet" if silent && *self.bad.lock().unwrap() => json!({"out": true}),
            "battlenet" => {
                json!({"games": [{"titleId": 4613486, "name": "Diablo IV"}, {"titleId": 1465140039u64, "name": "HS"}], "classic": [{"name": "Diablo II"}]})
            }
            "humble" => {
                json!({
                    "games": [["alpha", "Alpha Kolonie", ""], ["beta", "Beta Tal", ""]],
                    "keys": [
                        ["k1", "Gamma Drift", "steam", "555", leikora_core::sys::now() + 5 * 86400, "Winterpaket"],
                        ["k2", "Alpha Kolonie", "steam", "", null, "Kolonien-Bundle"], ["k3", "Gamma Drift", "gog", "", null, ""]
                    ]
                })
            }
            _ if *self.bad.lock().unwrap() => json!({"code": "falsch"}),
            _ => json!({"code": "c", "token": "t"}),
        })
    }
    fn forget_login(&self, _: &str) {}
    fn notify(&self, t: &str, x: &str) {
        self.notes.lock().unwrap().push(format!("{t}: {x}"));
    }
}

pub fn engine(d: &Path) -> (Arc<Engine>, Arc<TestHost>) {
    pc(d);
    let h = Arc::new(TestHost::default());
    let data = d.join("daten");
    std::fs::create_dir_all(&data).unwrap();
    (Engine::new(data, h.clone(), Some(upstream())).unwrap(), h)
}
#[allow(unused)]
fn main() {}
