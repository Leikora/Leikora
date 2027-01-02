#[path = "../examples/mock.rs"]
mod mock;
use leikora_core::{engine::Engine, http::J};
use serde_json::{json, Value};

fn game<'a>(l: &'a Value, k: &str) -> &'a Value {
    l.as_array().unwrap().iter().find(|g| g["key"] == k).unwrap_or_else(|| panic!("{k} fehlt"))
}
fn plat(v: &Value) -> Vec<String> {
    v.arr("/entries").iter().map(|e| e.s("/platform")).collect()
}

fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn gesamter_ablauf() {
    let _allein = mock::alone();
    let d = std::env::temp_dir().join(format!("leikora-{}", std::process::id()));
    let (e, host) = mock::engine(&d);
    let ids = ["steam", "epic", "gog", "xbox", "ea", "ubisoft", "battlenet", "amazon", "playstation", "nintendo", "rockstar", "itch", "manual"];
    for p in ids {
        e.call("sync", json!({"platform": p})).unwrap_or_else(|x| panic!("{p}: {x:#}"));
    }
    let l = e.call("library", json!({})).unwrap();
    let mut inst: Vec<String> = l.as_array().unwrap().iter().filter(|g| g["installed"] == true).map(|g| g.s("/title")).collect();
    inst.sort();
    assert_eq!(
        inst,
        [
            "Diablo IV",
            "Eisliga 27",
            "Klippenläufer",
            "Leuchtfeuer",
            "Moorgeister",
            "Nordwind Chroniken",
            "Sternenwerft",
            "Synthwave Racer",
            "Wolkenfabrik",
            "Wüstenritt"
        ]
    );
    let c = e.call("login_code", json!({"platform": "xbox"})).unwrap();
    assert_eq!((c.s("/code"), c.s("/uri")), ("ABCD1234".into(), "https://www.microsoft.com/link".into()));
    let poll = |d: &str| e.call("login_code_poll", json!({"platform": "xbox", "device": d}));
    assert_eq!(poll("warten").unwrap()["pending"], true);
    assert!(poll("weg").unwrap_err().to_string().contains("abgelaufen"));
    assert!(poll("dev").unwrap().arr("/platforms").iter().any(|p| p["id"] == "xbox" && p["connected"] == true));
    e.call("sync", json!({"platform": "xbox"})).unwrap();
    for p in ["steam", "epic", "gog", "ea", "battlenet", "amazon", "playstation", "nintendo"] {
        let before = e.ctx.db.entries().unwrap().len();
        let st = e.call("login", json!({"platform": p})).unwrap_or_else(|x| panic!("{p}: {x:#}"));
        assert_eq!(st.as_array().unwrap().iter().find(|x| x["id"] == p).unwrap()["connected"], true);
        assert_eq!(e.ctx.db.entries().unwrap().len(), before, "Verbinden liest noch keine Spiele ein");
        e.call("sync", json!({"platform": p})).unwrap_or_else(|x| panic!("{p}: {x:#}"));
    }
    let l = e.call("library", json!({})).unwrap();
    let lf = game(&l, "leuchtfeuer");
    assert_eq!(plat(lf), ["epic", "steam"], "doppelte Spiele werden zusammengefasst, installierte zuerst");
    assert_eq!(game(&l, "moorgeister").arr("/entries").len(), 2);
    assert!(game(&l, "nordwind chroniken").s("/cover").contains("abc/library_600x900.jpg?t=1"));
    assert_eq!(game(&l, "kellerkinder").arr("/entries").len(), 1);
    assert_eq!(game(&l, "eisliga 27").at("/entries/0/extra/offers"), &json!(["111", "222"]));
    assert_eq!(game(&l, "eisliga 27").arr("/entries").len(), 1);
    let pp = game(&l, "pixelpunk");
    assert_eq!(pp["minutes"], 6 * 137 + 725);
    let has = |k: &str| e.call("library", json!({})).unwrap().as_array().unwrap().iter().any(|g| g["key"] == k);
    let set = |v: Value| e.call("settings", json!({"set": v})).unwrap();
    let count = || e.call("state", json!({})).unwrap().arr("/platforms").iter().find(|p| p["id"] == "xbox").unwrap()["count"].as_i64().unwrap();
    let bought = count();
    let at = |t: i64| e.ctx.db.set_kv("sync_gog", &json!({"at": t})).unwrap();
    let last = || e.ctx.db.kv::<Value>("sync_gog").unwrap()["at"].as_i64().unwrap();
    let old = leikora_core::sys::now() - 30 * 3600;
    let before = e.ctx.db.entries().unwrap().len();
    for (hours, start, synced) in [(72, true, false), (-1, true, false), (0, false, false), (24, false, true), (0, true, true)] {
        at(old);
        set(json!({"sync_hours": hours}));
        e.sync_due(start);
        assert_eq!((last() != old, e.ctx.db.entries().unwrap().len()), (synced, before), "alle {hours} Stunden, Start {start}");
    }
    assert!(!has("konsolenheld") && !has("abokicker"), "nur gespielt ist nicht gekauft");
    set(json!({"subs": ["eaplay"]}));
    assert!(!has("konsolenheld") && has("abokicker"));
    set(json!({"subs": ["gamepass"]}));
    assert!(has("konsolenheld") && has("abokicker") && count() == bought + 1);
    set(json!({"subs": [], "hide_unbought": false}));
    assert_eq!(game(&e.call("library", json!({})).unwrap(), "konsolenheld").at("/entries/0/console"), true);
    set(json!({"hide_unbought": true}));
    let w = game(&l, "wolkenfabrik");
    assert_eq!(
        (w.arr("/entries").len(), w.at("/entries/0/extra/bought"), w["installed"].clone()),
        (1, &json!(true), json!(true)),
        "gespielt, gekauft und installiert ist ein Eintrag"
    );
    let g = game(&l, "gekauft nie gespielt");
    assert_eq!((g.at("/entries/0/console"), g.s("/cover")), (&json!(false), "https://img.test/x.svg".into()));
    assert_eq!(game(&l, "nur konsole").at("/entries/0/console"), true);
    assert_eq!(plat(game(&l, "sternenwerft")), ["amazon", "steam"]);
    assert_eq!(game(&l, "sternenwerft").arr("/entries").len(), 2, "Altersfreigabe im Namen stört nicht");
    assert_eq!(plat(game(&l, "runen and ruinen")), ["steam", "amazon"]);
    assert_eq!(game(&l, "inselleben").at("/entries/0/devices/0"), "Switch");
    for t in [
        "dlc",
        "steamworks common redistributables",
        "zusatz",
        "videoapp",
        "eisliga 27 pack",
        "münzen",
        "weg",
        "live",
        "altlast",
        "zusatzpaket",
        "wolkenfabrik deluxe",
    ] {
        assert!(!l.as_array().unwrap().iter().any(|g| g["key"] == t), "{t} gehört nicht in die Bibliothek");
    }
    e.call("login_browser", json!({"platform": "epic"})).unwrap();
    assert!(e.call("login", json!({"platform": "epic", "text": "Unsinn"})).unwrap_err().to_string().contains("Anmeldecode"));
    e.call("login", json!({"platform": "epic", "text": "{\"authorizationCode\":\"0123456789abcdef0123456789abcdef\"}"})).unwrap();
    e.call("login", json!({"platform": "gog", "text": "https://embed.gog.com/on_login_success?origin=client&code=abc"})).unwrap();
    e.call("login_browser", json!({"platform": "amazon"})).unwrap();
    e.call("login", json!({"platform": "amazon", "text": "https://www.amazon.com/?openid.oa2.authorization_code=c&x=1"})).unwrap();
    assert!(e.call("login_browser", json!({"platform": "steam"})).is_err());
    let act = |p: &str, id: &str, a: &str| e.call("action", json!({"platform": p, "id": id, "action": a}));
    assert!(act("playstation", "CUSA1", "play").unwrap_err().to_string().contains("Konsole"));
    assert!(act("steam", "1005", "play").unwrap_err().to_string().contains("nicht installiert"));
    assert_eq!(act("gog", "78", "install").unwrap()["missing_client"], "gog");
    assert!(act("steam", "1001", "store").unwrap().s("/uri").contains("steam://store/1001"));
    e.ctx.db.set_secret("epic", &json!({"access": "x", "refresh": "alt", "until": 0})).unwrap();
    let before = *host.silent.lock().unwrap();
    e.call("sync", json!({"platform": "epic"})).unwrap();
    assert_eq!(*host.silent.lock().unwrap(), before + 1);
    e.ctx.db.set_secret("xbox", &json!({"refresh": "alt"})).unwrap();
    let st = e.call("sync", json!({"platform": "xbox"})).unwrap();
    assert!(st.as_array().unwrap().iter().find(|p| p["id"] == "xbox").unwrap().s("/status/error").contains("abgelaufen"));
    game(&e.call("library", json!({})).unwrap(), "gekauft nie gespielt");
    *host.bad.lock().unwrap() = true;
    e.ctx.db.set_secret("epic", &json!({"access": "x", "refresh": "alt", "until": 0})).unwrap();
    let st = e.call("sync", json!({"platform": "epic"})).unwrap();
    assert!(st[1].s("/status/error").contains("abgelaufen"));
    let l = e.call("library", json!({})).unwrap();
    assert_eq!(game(&l, "kellerkinder").arr("/entries").len(), 1);
    assert_eq!(game(&l, "leuchtfeuer")["installed"], true);
    e.ctx.db.del("secrets", "epic").unwrap();
    e.call("settings", json!({"set": {"dealers_off": ["gamesplanet", "gmg", "indiegala", "instantgaming"]}})).unwrap();
    let hit = json!({"title": "Moorgeister", "steam": "1009"});
    let shops = |p: &Value| p.arr("/offers").iter().map(|o| o.s("/shop")).collect::<Vec<_>>();
    let p = e.call("prices", hit.clone()).unwrap();
    assert_eq!(shops(&p), ["GOG", "Epic Games Store", "Fanatical", "Steam", "GamersGate", "Microsoft Store"]);
    assert_eq!((p.at("/offers/1/platform"), p.at("/offers/5/platform"), p.at("/offers/5/price")), (&json!("epic"), &json!("xbox"), &json!(27.99)));
    assert_eq!(
        (p.at("/offers/2/price"), p.at("/offers/2/cut"), p.at("/offers/2/drm"), p.at("/offers/4/regular")),
        (&json!(13.49), &json!(55), &json!(["Steam"]), &json!(29.99))
    );
    assert_eq!(p.arr("/notes").len(), 0, "{}", p["notes"]);
    assert_eq!(
        (p.s("/offers/2/url"), p.s("/offers/4/url")),
        ("https://www.fanatical.com/de/game/moorgeister".into(), "https://www.gamersgate.com/de-de/product/moorgeister/".into())
    );
    let q = e.call("prices", json!({"title": "Nur Epic Moor"})).unwrap();
    assert_eq!((shops(&q), q.at("/offers/0/price")), (vec!["Epic Games Store".to_string()], &json!(7.99)));
    assert!(shops(&e.call("prices", json!({"title": "Gibt es nirgends"})).unwrap()).is_empty(), "nicht gefundene Shops fehlen in der Liste");
    let q = e.call("prices", json!({"title": "Moorgeister", "epic": "moor-geister"})).unwrap();
    assert_eq!(
        e.call("buy", json!({"url": q.arr("/offers").iter().find(|o| o["platform"] == "epic").unwrap()["url"]})).unwrap().s("/uri"),
        "com.epicgames.launcher://store/p/moorgeister"
    );
    assert!(p["low"].is_null(), "ohne Verlauf kein Tiefstpreis");
    e.call("wish_set", json!({"title": "Moorgeister", "steam": "1009", "target": 10.0})).unwrap();
    e.call("wish_check", json!({})).unwrap();
    assert!(host.notes.lock().unwrap().is_empty(), "{:?}", host.notes.lock().unwrap());
    e.call("wish_del", json!({"key": "moorgeister"})).unwrap();
    let p = e.call("prices", hit.clone()).unwrap();
    assert!(!p.arr("/offers").is_empty());
    let s = leikora_core::store::search(&e.ctx, "moor").unwrap();
    assert!(s.as_array().unwrap().iter().any(|x| x["title"] == "Nur Epic Moor"));
    assert_eq!((s[0].s("/steam"), s[0].s("/gog"), s[0]["price"].as_f64()), ("1009".into(), "77".into(), Some(11.99)));
    assert_eq!(e.call("store_detail", s[0].clone()).unwrap()["metacritic"], 84);
    let h = e.call("store_home", json!({})).unwrap();
    assert_eq!(h.arr("/rows").iter().map(|r| r.s("/id")).collect::<Vec<_>>(), ["specials", "gog", "top", "new"]);
    assert_eq!(e.call("subscriptions", json!({})).unwrap(), json!({"gamepass": ["tiefsee kolonie"], "eaplay": ["tiefsee kolonie"]}));
    let b = e.call("buy", json!({"url": "https://store.epicgames.com/de/p/moorgeister"})).unwrap();
    assert_eq!(b.s("/uri"), "com.epicgames.launcher://store/p/moorgeister");
    let b = e.call("buy", json!({"url": "https://www.gog.com/de/game/moorgeister"})).unwrap();
    assert_eq!(b["in"], "web", "Galaxy ist auf dem Test-PC nicht installiert");
    assert!(e.call("buy", json!({"url": "file:///C:/Windows/calc.exe"})).is_err());
    assert!(e.call("open", json!({"url": "ms-msdt:/x"})).is_err());
    e.call("wish_set", json!({"title": "Moorgeister", "steam": "1009", "target": 12.0})).unwrap();
    e.call("wish_check", json!({})).unwrap();
    e.call("wish_check", json!({})).unwrap();
    assert_eq!(*host.notes.lock().unwrap(), ["Moorgeister: 11,99 EUR bei GOG"]);
    e.call("logout", json!({"platform": "steam"})).unwrap();
    let l = e.call("library", json!({})).unwrap();
    assert!(plat(game(&l, "nordwind chroniken")) == ["steam"] && !l.as_array().unwrap().iter().any(|g| g["key"] == "tiefsee kolonie"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn wunschlisten_und_angebote() {
    let _allein = mock::alone();
    let d = folder("pf-wunsch");
    let up = mock::upstream();
    std::fs::create_dir_all(&d).unwrap();
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(up)).unwrap();
    let wish = || e.call("wishlist", json!({})).unwrap();
    let keys = || wish().as_array().unwrap().iter().map(|w| w.s("/key")).collect::<Vec<_>>();
    e.ctx.db.put("wishlist", "kellerkinder", &json!({"title": "Kellerkinder", "added": 1})).unwrap();
    for p in ["steam", "gog"] {
        e.call("login", json!({"platform": p})).unwrap();
        e.call("sync", json!({"platform": p})).unwrap();
    }
    e.call("login_code_poll", json!({"platform": "xbox", "device": "dev"})).unwrap();
    e.call("sync", json!({"platform": "xbox"})).unwrap();
    let mut k = keys();
    k.sort();
    assert_eq!(k, ["eulenpost", "kellerkinder", "nur konsole", "wolkenfabrik"]);
    let w = game(&wish(), "wolkenfabrik").clone();
    assert_eq!(
        (w["from"].clone(), w.s("/steam"), w.s("/gog"), w.at("/best/price").clone()),
        (json!(["steam", "gog"]), "1012".into(), "501".into(), json!(19.99))
    );
    assert_eq!(w["added"], 1790000000);
    let st = e.call("state", json!({})).unwrap();
    assert_eq!(st.arr("/platforms").iter().find(|p| p["id"] == "steam").unwrap().at("/status/wishes"), 2);
    mock::ONLY_ONE.store(true, std::sync::atomic::Ordering::SeqCst);
    e.call("sync", json!({"platform": "steam"})).unwrap();
    assert_eq!(game(&wish(), "kellerkinder")["from"], json!([]));
    let put = json!([{"id": "a", "name": "Koop", "keys": ["wolkenfabrik", "kellerkinder"]}]);
    e.call("wish_folders_set", json!({"lists": put})).unwrap();
    assert_eq!(e.call("lists", json!({})).unwrap(), json!([]));
    e.call("wish_del", json!({"key": "wolkenfabrik"})).unwrap();
    assert_eq!(e.call("wish_folders", json!({})).unwrap()[0]["keys"], json!(["kellerkinder"]));
    e.call("sync", json!({"platform": "gog"})).unwrap();
    assert!(!keys().contains(&"wolkenfabrik".to_string()));
    e.call("wish_set", json!({"title": "Wolkenfabrik"})).unwrap();
    e.call("sync", json!({"platform": "gog"})).unwrap();
    assert_eq!(game(&wish(), "wolkenfabrik")["from"], json!(["gog"]));
    e.call("wish_set", json!({"title": "Eulenpost", "target": 5.0})).unwrap();
    for p in ["gog", "xbox"] {
        e.call("logout", json!({"platform": p})).unwrap();
    }
    let mut k = keys();
    k.sort();
    assert_eq!(k, ["eulenpost", "kellerkinder", "wolkenfabrik"]);
    e.call("settings", json!({"set": {"import_wishlist": false}})).unwrap();
    e.call("login", json!({"platform": "gog"})).unwrap();
    e.call("sync", json!({"platform": "gog"})).unwrap();
    assert_eq!(game(&wish(), "eulenpost")["from"], json!([]));
    let a = leikora_core::store::deals(&e.ctx, "steam", 0).unwrap();
    assert_eq!(
        (a.arr("/items").len(), a["more"].clone(), a.at("/items/0/price").clone(), a.at("/items/0/cut").clone()),
        (11, json!(true), json!(12.37), json!(20))
    );
    assert_eq!(a.s("/items/0/image"), "https://shared.steamstatic.com/store_item_assets/steam/apps/1001/ab/header.jpg?t=1");
    let b = leikora_core::store::deals(&e.ctx, "steam", 1).unwrap();
    assert_eq!((b.arr("/items").len(), b["more"].clone()), (3, json!(false)));
    let x = leikora_core::store::deals(&e.ctx, "epic", 0).unwrap();
    assert_eq!((x.at("/items/0/cut"), x.s("/items/0/currency"), x.arr("/items").len()), (&json!(55), "EUR".into(), 2));
    assert!(!leikora_core::store::deals(&e.ctx, "gog", 0).unwrap().arr("/items").is_empty() && leikora_core::store::deals(&e.ctx, "../x", 0).is_err());
    let b = e.call("boxart", json!({"keys": ["moorgeister", "gibt es nicht"]})).unwrap();
    assert_eq!(
        b,
        json!({"moorgeister": [
            "https://shared.steamstatic.com/store_item_assets/steam/apps/1009/abc/library_600x900.jpg?t=1",
            "https://shared.steamstatic.com/store_item_assets/steam/apps/1009/header.jpg?t=1"
        ]})
    );
    let c = e.call("calendar", json!({})).unwrap();
    assert_eq!(c.as_array().unwrap().iter().filter(|i| i.arr("/shops").contains(&json!("steam"))).count(), 90, "ohne Termin fehlt");
    assert!(["day", "month", "quarter"].iter().all(|p| c.as_array().unwrap().iter().any(|i| i["prec"] == *p)));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn epic_preise() {
    let _allein = mock::alone();
    let d = folder("pf-epic");
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    let epic = |t: &str| e.call("prices", json!({"title": t})).unwrap().arr("/offers").iter().find(|o| o.s("/shop").starts_with("Epic")).unwrap().clone();
    let o = epic("Moorgeister");
    assert_eq!(
        (o["price"].clone(), o["cut"].clone(), o.s("/currency"), o.s("/url")),
        (json!(13.49), json!(55), "EUR".into(), "https://store.epicgames.com/de/p/moorgeister".into()),
        "Epic-Preise brauchen kein Konto"
    );
    let page = |f: Value| e.call("browse", json!({"shop": "epic", "filter": f})).unwrap();
    let titles = |v: &Value| v.arr("/items").iter().map(|i| i.s("/title")).collect::<Vec<_>>();
    assert_eq!(titles(&page(json!({"sale": true, "genre": "adventure"}))), ["Nur Epic Moor"]);
    assert_eq!(titles(&page(json!({"free": true}))), ["Gratisgrube"]);
    assert_eq!(titles(&page(json!({"sort": "price", "genre": "rpg"}))), ["Sturmkap"]);
    let first = page(json!({}));
    assert_eq!((first.arr("/items").len(), first["next"].as_u64()), (2, Some(100_000)));
    let s = leikora_core::store::search(&e.ctx, "epic moor").unwrap();
    let h = s.as_array().unwrap().iter().find(|x| x["epic"] == "nur-epic-moor").unwrap();
    let t = e.call("store_detail", h.clone()).unwrap();
    assert_eq!(
        (t.s("/source"), t.s("/release"), t.arr("/shots").len(), t.s("/html")),
        ("Epic Games Store".into(), "2025-03-02".into(), 2, "<p>Im <b>Moor</b></p><h3>Tiefer</h3>".into())
    );
    assert_eq!(
        (t.at("/genres"), t.at("/features"), t.at("/developers"), t.at("/rating")),
        (&json!(["Horror"]), &json!(["Einzelspieler", "Erfolge"]), &json!(["Moorwerk"]), &json!(4.6))
    );
    assert_eq!(
        (t.s("/videos/0/hls"), t.s("/videos/0/mp4"), t.s("/videos/0/thumb")),
        ("https://v.test/x.m3u8".into(), "https://v.test/h.webm".into(), "https://img.test/c.svg".into())
    );
    assert_eq!(
        (t.s("/req_min"), t.s("/languages")),
        ("<ul><li><strong>Prozessor:</strong> Core i5</li></ul>".into(), "Deutsch, Englisch<br><br><strong>Sprachausgabe:</strong> Deutsch".into())
    );
    let o = e.call("store_detail", json!({"title": "Sturmkap"})).unwrap();
    assert_eq!(
        (o.s("/release"), o.arr("/shots").len(), o.s("/html")),
        ("2026-05-04".into(), 1, "<h3>Titel</h3><p><b>Fett</b> &lt;script&gt;x&lt;/script&gt;</p>".into())
    );
    let g = e.call("store_detail", json!({"title": "Moorgeister gibt es nicht bei Steam", "gog": "77"})).unwrap();
    assert_eq!(
        (g.s("/source"), g.s("/release"), g.s("/languages"), g.s("/shots/0/full"), g.at("/genres")),
        ("GOG".into(), "2020-05-19".into(), "German".into(), "https://img.test/s_1600.jpg".into(), &json!(["Rollenspiel"]))
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn spielzeiten() {
    let _allein = mock::alone();
    let d = folder("pf-zeit");
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    let t = |n: &str| e.call("playtimes", json!({"title": n}));
    assert_eq!(t("Moorgeister").unwrap(), json!({"main": 680.0, "extra": 1080.0, "full": 1580.0, "count": 100}));
    assert_eq!(t("Gibt es nicht").unwrap(), json!({}));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn persoenliches() {
    let _allein = mock::alone();
    let d = folder("leikora-pr");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    for p in ["steam", "gog", "playstation"] {
        ask("login", json!({"platform": p}));
        ask("sync", json!({"platform": p}));
    }
    ask("login_code_poll", json!({"platform": "xbox", "device": "dev"}));
    ask("sync", json!({"platform": "xbox"}));
    assert_eq!(ask("activity", json!({}))["log"], json!([]), "Alte Spielzeit hat kein Datum");
    let last = game(&ask("library", json!({})), "runen and ruinen")["last"].as_i64().unwrap();
    e.ctx.db.add_session("runen and ruinen", "steam", last - 3600, 40 * 60).unwrap();
    mock::EXTRA.store(100, std::sync::atomic::Ordering::SeqCst);
    ask("sync", json!({"platform": "steam"}));
    ask("sync", json!({"platform": "steam"}));
    let log = ask("activity", json!({}))["log"].clone();
    assert_eq!(
        log.as_array().unwrap().iter().map(|l| (l[3].as_i64().unwrap(), l[4].as_bool().unwrap())).collect::<Vec<_>>(),
        [(40, true), (60, false)],
        "{log}"
    );
    assert_eq!(ask("activity", json!({}))["added"], json!([]), "Erstbestand gilt nicht als neu");
    let l = (0..60)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            e.fill_facts();
            let l = ask("library", json!({}));
            game(&l, "wolkenfabrik")["facts"]["t"].is_array().then_some(l)
        })
        .expect("Merkmale fehlen");
    assert!(game(&l, "wolkenfabrik")["facts"]["t"].as_array().unwrap().len() == 5 && game(&l, "moorgeister")["facts"]["d"].is_string());
    let ach = |k: &str, p: &str| game(&l, k).arr("/ach").iter().find(|x| x["p"] == p).map(|x| json!([x["got"], x["all"]])).unwrap_or_default();
    assert_eq!((ach("wolkenfabrik", "xbox"), ach("pixelpunk", "playstation")), (json!([12, 50]), json!([17, 32])));
    assert!(ach("runen and ruinen", "steam")[1] == 40);
    assert_eq!(ask("tag_names", json!({}))["1685"], "Koop");
    assert!(ask("rarest", json!({}))[0]["rare"].as_f64().unwrap() < 1.0);
    let a = ask("achievements", json!({"platform": "steam", "id": "1006"}));
    assert_eq!((a[0]["got"].clone(), a.as_array().unwrap().len()), (json!(true), 5));
    assert!(a.as_array().unwrap().iter().any(|x| x["hidden"] == true && x["desc"].is_null()));
    assert!(e.call("achievements", json!({"platform": "steam", "id": "1&x=2"})).is_err());
    let f = ask("friends", json!({}));
    assert_eq!(f.as_array().unwrap().iter().map(|x| x.s("/name")).collect::<Vec<_>>(), ["Jule_HH", "Mirko", "nachtfalter"]);
    assert_eq!(ask("friend_games", json!({"id": "801"}))["1006"], 4100);
    let r = ask("replay", json!({}));
    assert_eq!(r["years"], json!({"2024": {"streak": 9, "g": [["1002", 1, 7200], ["1006", 1, 36000], ["1006", 6, 1800], ["9100", 6, 90000]]}}));
    assert_eq!(r["names"], json!({"9100": "Leihschiff"}));
    assert!(ask("friend_games", json!({"id": "803"})).is_null());
    assert_eq!((ask("me", json!({})).s("/name"), ask("me", json!({}))["level"].as_i64()), ("Scarala".into(), Some(27)));
    let _ = e.call("buy", json!({"url": "https://www.gog.com/de/game/x", "title": "Leuchtfeuer", "price": 9.99, "currency": "EUR"}));
    ask("login", json!({"platform": "epic"}));
    ask("sync", json!({"platform": "epic"}));
    assert!(game(&ask("library", json!({})), "leuchtfeuer")["paid"].is_null(), "erster Abgleich einer Plattform ist kein Kauf");
    e.ctx
        .db
        .replace_platform("epic", &e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == "epic" && x.title != "Leuchtfeuer").collect::<Vec<_>>())
        .unwrap();
    ask("sync", json!({"platform": "epic"}));
    let g = ask("library", json!({}));
    assert_eq!((game(&g, "leuchtfeuer").at("/paid/amount").as_f64(), ask("orders", json!({}))[0]["auto"].as_bool()), (Some(9.99), Some(true)));
    let v = ask("buys", json!({"shop": "steam"}));
    let price = |v: &Value, t: &str| v.arr("/orders").iter().find(|r| r["title"] == t).map(|r| (r["amount"].clone(), r["keys"].clone()));
    assert_eq!(price(&v, "Synthwave Racer"), Some((json!(19.99), json!(["synthwave racer"]))), "{v}");
    assert_eq!(price(&v, "Vergessener Turm"), Some((json!(9.99), json!([]))));
    assert_eq!(v["skip"], json!({"gift": 1, "market": 2, "wallet": 1}));
    assert_eq!(
        v["codes"].as_array().unwrap().iter().map(|c| c.s("/key")).collect::<Vec<_>>(),
        ["sternenwerft", "tiefsee kolonie"],
        "Hafenmeister 2 steht schon bei den Käufen"
    );
    let gift = v.arr("/orders").iter().find(|o| o["how"] == "gift").unwrap();
    assert_eq!((gift.s("/keys/0"), gift["amount"].as_f64()), ("nordwind chroniken".into(), Some(0.0)));
    ask("order_set", json!({"order": {"title": "", "keys": ["pixelpunk"], "amount": 3.0, "currency": "EUR", "at": 5}}));
    let v2 = ask("buys", json!({"shop": "steam"}));
    assert_eq!((v2["kept"].clone(), v2.arr("/orders").len()), (json!(1), v.arr("/orders").len() - 1), "eigener Preis bleibt, Kauf im Spiel kommt trotzdem");
    let n = v2.arr("/orders").len();
    let count = |shop: &str| ask("orders", json!({})).as_array().unwrap().iter().filter(|o| o["from"] == shop).count();
    for _ in 0..2 {
        assert_eq!(ask("buys_put", json!({"shop": "steam", "orders": v2["orders"], "codes": v2["codes"]})), json!(n));
        assert_eq!(count("steam"), n);
    }
    let g = ask("library", json!({}));
    assert_eq!((game(&g, "pixelpunk").at("/paid/amount").as_f64(), game(&g, "pixelpunk")["extra"].as_f64()), (Some(3.0), Some(4.99)));
    assert!(game(&g, "sternenwerft")["code"].is_i64() && game(&g, "nordwind chroniken").s("/paid/how") == "gift");
    let e2 = ask("buys", json!({"shop": "epic"}));
    assert_eq!((e2.arr("/orders").len(), e2["skip"].clone(), e2["kept"].clone()), (1, json!({"free": 1}), json!(1)), "beim Kaufen schon erfasst: {e2}");
    ask("buys_put", json!({"shop": "epic", "orders": e2["orders"]}));
    let turm = ask("orders", json!({})).as_array().unwrap().iter().find(|o| o["title"] == "Vergessener Turm").unwrap().clone();
    let single: Vec<Value> = ask("orders", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["keys"] == json!(["pixelpunk"]) && o["ingame"] != true)
        .map(|o| o["id"].clone())
        .collect();
    let mut b = turm.clone();
    (b["title"], b["keys"], b["amount"]) = (json!("Turmbundle"), json!(["pixelpunk", "gleis 9"]), json!(10));
    ask("order_set", json!({"order": b, "drop": single}));
    let g = ask("library", json!({}));
    assert_eq!((game(&g, "pixelpunk").at("/paid/amount").as_f64(), game(&g, "leuchtfeuer").at("/paid/amount").as_f64()), (Some(5.0), Some(9.99)));
    let v3 = ask("buys", json!({"shop": "steam"}));
    assert!(price(&v3, "Vergessener Turm").is_none(), "bearbeiteter Kauf kommt nicht doppelt");
    ask("buys_put", json!({"shop": "steam", "orders": v3["orders"]}));
    assert_eq!(ask("orders", json!({})).as_array().unwrap().iter().filter(|o| o["title"] == "Turmbundle").count(), 1);
    ask("buys_undo", json!({"shop": "steam"}));
    ask("buys_undo", json!({"shop": "epic"}));
    assert_eq!((count("steam"), count("epic")), (1, 0));
    ask("order_del", json!({"id": turm["id"]}));
    assert_eq!(ask("orders", json!({})).as_array().unwrap().len(), 1, "nur der automatische Eintrag bleibt");
    assert!(
        e.call("order_set", json!({"order": {"title": " ", "keys": [], "amount": 3}})).is_err()
            && e.call("order_set", json!({"order": {"title": "x"}})).is_err()
    );
    assert!(e.call("buys", json!({"shop": "ea"})).unwrap_err().to_string().contains("keine Käufe"));
    let o = |id: &str, at: i64| json!({"id": id, "title": id, "keys": [], "amount": 1, "currency": "EUR", "at": at, "from": "gog", "ingame": false});
    let had = || ask("orders", json!({})).as_array().unwrap().iter().filter(|x| x["from"] == "gog").map(|x| x.s("/id")).collect::<Vec<_>>();
    ask("buys_put", json!({"shop": "gog", "orders": [o("alt", 100), o("mitte", 200), o("neu", 300)]}));
    ask("buys_put", json!({"shop": "gog", "orders": [o("mitte", 200), o("neuer", 400)]}));
    assert_eq!(had(), ["alt", "mitte", "neuer"], "ältere Käufe bleiben bei unvollständigem Abruf");
    ask("buys_undo", json!({"shop": "gog"}));
    let v = ask("buys", json!({"shop": "gog"}));
    assert_eq!((v["part"].clone(), v["skip"].clone()), (json!("HTTP 403"), json!({"free": 7})));
    let m = e.call("buys", json!({"shop": "nintendo"})).unwrap_err().to_string();
    assert!(m.contains("kauf-diagnose.txt") && e.dir.join("kauf-diagnose.txt").is_file(), "{m}");
    let p = ask("store_pool", json!({"shop": "steam"}));
    assert!(p.as_array().unwrap().iter().all(|i| i["t"].as_array().is_some_and(|t| !t.is_empty())) && !p.as_array().unwrap().is_empty(), "{p}");
    assert_eq!(ask("store_pool", json!({"shop": "fanatical", "kept": true})), Value::Null, "ohne gespeicherten Stand kommt nichts und nichts wird geladen");
    e.ctx.db.age_cache(5 * 86400);
    assert_eq!(ask("store_pool", json!({"shop": "steam", "kept": true})), p, "ein alter Stand kommt sofort");
    assert!(e.ctx.db.cached("shop_tags", 86400).is_none(), "dabei wird nichts erneuert");
    e.ctx.db.age_cache(5 * 86400);
    assert_eq!(ask("store_pool", json!({"shop": "steam", "kept": true})), Value::Null, "nach einer Woche ist er zu alt");
    assert!(ask("store_pool", json!({"shop": "epic"})).as_array().unwrap().iter().any(|i| i["t"].is_array()));
    assert_eq!(
        (ask("open_store", json!({"platform": "steam"}))["in"].clone(), ask("open_store", json!({"platform": "gog"}))["in"].clone()),
        (json!("client"), json!("web"))
    );
    assert!(e.call("open_store", json!({"platform": "manual"})).is_err());
    ask("meta", json!({"key": "moorgeister", "set": {"status": "done", "rating": 4}}));
    assert_eq!(game(&ask("library", json!({})), "moorgeister")["status"], "done");
    ask("lists_set", json!({"lists": [{"id": "1", "name": "Koop", "keys": ["moorgeister"]}]}));
    assert_eq!(ask("lists", json!({}))[0]["name"], "Koop");
    let s = ask("storage", json!({}));
    assert!(s.arr("/games").iter().any(|g| g["size"].as_u64() > Some(0)) && s.arr("/drives").len() == 2);
    let f = ask("freebies", json!({}));
    assert_eq!(
        f.as_array().unwrap().iter().map(|x| (x.s("/title"), x.s("/platform"))).collect::<Vec<_>>(),
        [
            ("Geschenkspiel".into(), "epic".into()),
            ("Moorgeister".into(), "gog".into()),
            ("Papierdrachen".into(), "steam".into()),
            ("Winzling".into(), "itch".to_string())
        ]
    );
    assert_eq!((f[0]["price"].clone(), f[0]["regular"].clone(), f[0].s("/url").contains("/p/x")), (json!(0.0), Value::Null, true));
    let p = ask("prices", json!({"title": "Geschenkspiel"}));
    assert!(p.arr("/offers").iter().any(|o| o["shop"] == "Epic Games Store" && o["price"] == 0.0), "{p}");
    assert!(leikora_core::profile::new_freebies(&e.ctx).unwrap().is_empty(), "beim ersten Mal keine Flut an Meldungen");
    e.ctx.db.set_kv("free_seen", &json!([])).unwrap();
    assert_eq!(
        leikora_core::profile::new_freebies(&e.ctx).unwrap().iter().map(|x| x.s("/title")).collect::<Vec<_>>(),
        ["Geschenkspiel", "Papierdrachen"],
        "Eigenes und Kleinkram wird nicht gemeldet"
    );
    ask("prices", json!({"title": "Moorgeister", "steam": "1009"}));
    let p = ask("prices", json!({"title": "Moorgeister", "steam": "1009"}));
    assert_eq!(p.arr("/history").len(), 1, "ein Eintrag je Tag");
    assert!(p["advice"].is_string());
    assert!(e.call("image_data", json!({"url": "http://img.test/x"})).is_err());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn zugaben() {
    let _allein = mock::alone();
    let d = folder("leikora-zu");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    for p in ["steam", "gog"] {
        ask("login", json!({"platform": p}));
        ask("sync", json!({"platform": p}));
    }
    ask("login", json!({"platform": "epic"}));
    ask("sync", json!({"platform": "epic"}));
    ask("login", json!({"platform": "playstation"}));
    ask("sync", json!({"platform": "playstation"}));
    let h = ask("hardware", json!({}));
    assert_eq!((h.arr("/gpu").len(), h.at("/gpu/0/name").as_str(), h.at("/gpu/0/vram").as_u64()), (1, Some("NVIDIA GeForce RTX 3070"), Some(8 << 30)));
    assert!(h.s("/cpu").contains("5800X") && h["ram"].as_u64() > Some(0));
    let s = ask("shots", json!({}));
    let n = |k: &str| s.as_array().unwrap().iter().filter(|x| x["key"] == k).count();
    assert_eq!((n("moorgeister"), n("leuchtfeuer"), n("pixelpunk"), s.as_array().unwrap().len()), (6, 1, 1, 8), "{s}");
    assert!(e.shot(&s[0].s("/id")).unwrap().is_file() && e.shot("../../geheim.txt").is_none());
    assert!(!s.to_string().contains("/screenshots"));
    let m = ask("mods", json!({"key": "moorgeister", "title": "Moorgeister™"}));
    assert_eq!(
        (m.at("/nexus/modCount").as_u64(), m["workshop"].as_bool(), m.arr("/folders").len(), m.at("/folders/0/count").as_u64()),
        (Some(812), Some(true), 1, Some(2)),
        "{m}"
    );
    ask("mods_open", json!({"key": "moorgeister", "n": 0}));
    assert!(e.call("mods_open", json!({"key": "moorgeister", "n": 5})).is_err());
    let n = ask("news", json!({}));
    assert!(
        n.as_array().unwrap().iter().any(|x| x["patch"] == true)
            && n.as_array().unwrap().iter().any(|x| x["patch"] == false)
            && !n.to_string().contains("Uralt")
    );
    let b = ask("bundle", json!({"text": "https://store.steampowered.com/bundle/232/Valve_Complete_Pack/"}));
    assert_eq!((b["price"].as_f64(), b.arr("/items").len(), b.at("/items/0/price").as_f64()), (Some(24.99), 4, Some(14.99)));
    let b = ask("bundle", json!({"text": "1. Moorgeister 14,99 €\n• Gibt es nicht\n\nMoorgeister"}));
    assert_eq!((b.arr("/items").len(), b.at("/items/0/steam").as_str(), b.at("/items/1/price").is_null()), (2, Some("1009"), true));
    assert!(e.call("bundle", json!({"text": "https://store.steampowered.com/app/10/"})).is_err());
    assert!(!ask("similar", json!({"tags": [21, 122, 9], "not": "1009"})).as_array().unwrap().iter().any(|x| x["steam"] == "1009"));
    let art = ask("artwork", json!({"title": "Moorgeister", "steam": "1009", "kind": "cover"}));
    assert!(art[0].s("/url").ends_with("steam/apps/1009/abc/library_600x900.jpg?t=1"), "{art}");
    let t = ask("diary_set", json!({"key": "moorgeister", "mood": 9, "text": " Endlich den Boss gelegt "}));
    assert_eq!((t[0]["mood"].as_i64(), t[0].s("/text")), (Some(4), "Endlich den Boss gelegt".into()));
    let t = ask("diary_set", json!({"id": t[0]["id"], "key": "moorgeister", "at": 5, "mood": 1, "text": "Doch nicht"}));
    assert_eq!((t.as_array().unwrap().len(), t[0]["at"].as_i64()), (1, Some(5)));
    assert_eq!(ask("diary_del", json!({"id": t[0]["id"]})), json!([]));
    use leikora_core::extras;
    let p = json!({"apps": [{"path": "C:\\x\\tool.exe", "args": "-a"}], "display": "external", "volume": 40});
    extras::prepare(&e.ctx, &p, "").unwrap();
    assert!(e.ctx.db.kv::<Value>("prep_back").is_none());
    extras::prepare(&e.ctx, &p, "C:\\Spiele\\X").unwrap();
    assert_eq!(e.ctx.db.kv::<Value>("prep_back").unwrap(), json!({"close": ["tool.exe"], "dirs": ["C:\\Spiele\\X"], "display": "extend", "volume": 0.8f32}));
    e.ctx.db.set_kv("prep_back", &json!({"close": ["alt.exe"], "dirs": ["D:\\A"], "display": "internal", "volume": 0.5})).unwrap();
    extras::prepare(&e.ctx, &p, "C:\\Spiele\\X").unwrap();
    let b = e.ctx.db.kv::<Value>("prep_back").unwrap();
    assert_eq!((b["close"].clone(), b["display"].clone(), b["volume"].clone()), (json!(["alt.exe", "tool.exe"]), json!("internal"), json!(0.5)));
    extras::restore(&e.ctx);
    assert!(e.ctx.db.kv::<Value>("prep_back").is_none_or(|v| v.is_null()));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn instant_gaming() {
    let _allein = mock::alone();
    let d = folder("pf-instant");
    let (e, _) = mock::engine(&d);
    let ask = |a: Value| e.call("prices", a).unwrap();
    let find = |t: &str| {
        let p = ask(json!({"title": t}));
        assert_eq!(p.arr("/notes").len(), 0, "{}", p["notes"]);
        p.arr("/offers").iter().find(|o| o["shop"] == "Instant Gaming").cloned()
    };
    let o = (0..50)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            find("Moorgeister")
        })
        .expect("Instant Gaming fehlt");
    assert_eq!((&o["price"], &o["regular"], &o["cut"], &o["drm"]), (&json!(8.29), &json!(30.0), &json!(72), &json!(["Steam"])));
    assert_eq!((o.s("/currency"), o.s("/url")), ("EUR".into(), "https://www.instant-gaming.com/de/2-kaufen/".into()));
    assert!(find("Eisbruch").is_none(), "ausverkauft");
    let ig = |p: &Value| {
        let l = p.arr("/offers").iter().filter(|o| o["shop"] == "Instant Gaming");
        l.map(|o| (o["price"].as_f64().unwrap(), o.s("/console"), o.s("/drm/0"))).collect::<Vec<_>>()
    };
    let p = ask(json!({"title": "Moorgeister"}));
    assert_eq!(
        ig(&p),
        [
            (8.29, "".into(), "Steam".into()),
            (2.49, "nintendo".into(), "Nintendo eShop (Switch)".into()),
            (4.99, "playstation".into(), "PlayStation Store (PS5)".into())
        ]
    );
    assert!(p["offers"][0]["console"].is_null() && p.arr("/offers").iter().rev().take(2).all(|o| o["console"].is_string()), "Konsolen stehen unten");
    let first = |from: Value| ask(json!({"title": "Moorgeister", "from": from}))["offers"][0]["price"].clone();
    assert_eq!((first(json!(["nintendo"])), first(json!(["steam", "nintendo"]))), (json!(2.49), json!(8.29)));
    e.call("settings", json!({"set": {"dealers_off": ["instantgaming"]}})).unwrap();
    assert!(find("Moorgeister").is_none());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn neue_launcher_und_katalog() {
    let _allein = mock::alone();
    let d = folder("pf-neu");
    let (e, _) = mock::engine(&d);
    mock::pc_more(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    for p in ["riot", "hoyoplay", "wargaming", "paradox", "minecraft", "indiegala"] {
        ask("sync", json!({"platform": p}));
    }
    let l = e.ctx.db.entries().unwrap();
    let find = |p: &str, id: &str| l.iter().find(|e| e.platform == p && e.id == id).unwrap_or_else(|| panic!("{p}/{id} fehlt"));
    assert_eq!(find("riot", "valorant").title, "VALORANT");
    assert_eq!(
        (find("hoyoplay", "hkrpg_global").title.as_str(), find("hoyoplay", "hkrpg_global").extra.s("/launcher")),
        ("Honkai: Star Rail", "D:\\Hoyo\\HoYoPlay\\launcher.exe".into())
    );
    assert!(find("wargaming", "WOT.EU.PRODUCTION").exe.as_deref().unwrap().ends_with("\\WorldOfTanks.exe"));
    assert_eq!((find("paradox", "kronenland").title.as_str(), find("paradox", "kronenland").last_played), ("Kronenland", Some(1790000000)));
    assert_eq!(l.iter().filter(|e| e.platform == "paradox").count(), 1, "Steam-Spiele gehören Steam");
    assert!(find("minecraft", "java").last_played.is_some());
    assert_eq!((find("riot", "valorant").installed, find("riot", "lion").installed), (true, false), "auch nicht installierte Riot-Spiele");
    assert_eq!((find("indiegala", "rk").installed, find("indiegala", "rk").playtime_min, find("indiegala", "kleine-laterne").installed), (true, 120, false));
    let on = |p: Value| p.as_array().unwrap().iter().filter(|p| p["shown"] == true).map(|p| p.s("/id")).collect::<Vec<_>>();
    assert!(on(ask("state", json!({}))["platforms"].clone()).len() > 15);
    ask("login", json!({"platform": "humble"}));
    ask("sync", json!({"platform": "humble"}));
    let p = ask("state", json!({}));
    let p = p["platforms"].as_array().unwrap().iter().find(|p| p["id"] == "humble").unwrap();
    assert!(p["keys"].as_u64() > Some(0) && p["count"].as_u64() > Some(0), "{p}");
    let h: Vec<_> = e.ctx.db.entries().unwrap().into_iter().filter(|e| e.platform == "humble").collect();
    assert_eq!(
        (h.len(), h.iter().find(|x| x.id == "alpha").unwrap().installed, h.iter().any(|x| x.id == "key:k1"), h.iter().any(|x| x.id == "key:k2")),
        (3, true, true, false)
    );
    let s = on(ask("state", json!({}))["platforms"].clone());
    assert!(
        s.contains(&"humble".to_string()) && s.contains(&"riot".to_string()) && !s.contains(&"steam".to_string()) && !s.contains(&"ea".to_string()),
        "{s:?}"
    );
    ask("login", json!({"platform": "steam"}));
    let p = ask("logout", json!({"platform": "steam"}));
    let st = p.as_array().unwrap().iter().find(|p| p["id"] == "steam").unwrap();
    assert_eq!((st["shown"].clone(), st["was"].clone()), (json!(false), json!(true)), "im Profil bleibt, was einmal verbunden war");
    let shops = |v: &Value| v.arr("/offers").iter().map(|o| o.s("/shop")).collect::<Vec<_>>();
    ask("browse", json!({"shop": "gamesplanet", "filter": {}}));
    ask("browse", json!({"shop": "gmg", "filter": {}}));
    ask("browse", json!({"shop": "indiegala", "filter": {}}));
    ask("settings", json!({"set": {"dealers_off": ["instantgaming"]}}));
    let v = ask("prices", json!({"title": "Moorgeister", "steam": "1009"}));
    assert_eq!(shops(&v), ["IndieGala", "Gamesplanet", "GreenManGaming", "Fanatical", "GamersGate"]);
    ask("settings", json!({"set": {"dealers_off": ["gmg", "indiegala", "instantgaming"]}}));
    assert_eq!(shops(&ask("prices", json!({"title": "Moorgeister", "steam": "1009"}))), ["Gamesplanet", "Fanatical", "GamersGate"]);
    ask("settings", json!({"set": {"only_linked": false}}));
    assert!(shops(&ask("prices", json!({"title": "Moorgeister", "steam": "1009"}))).contains(&"Steam".to_string()));
    let page = |s: &str, f: Value| ask("browse", json!({"shop": s, "filter": f}));
    for s in ["steam", "gog", "epic", "xbox", "nintendo", "playstation", "gamesplanet", "indiegala", "fanatical", "gamersgate"] {
        let v = page(s, json!({}));
        assert!(!v.arr("/items").is_empty(), "{s} leer");
        for i in v.arr("/items") {
            assert!(!i.s("/title").is_empty() && i["price"].is_number() && i.s("/url").starts_with("https://") && i["p"] == s, "{s}: {i}");
        }
        for i in page(s, json!({"max": 10, "sale": true})).arr("/items") {
            assert!(i["price"].as_f64() <= Some(10.0) && i["cut"].as_i64() > Some(0), "{s}: {i}");
        }
    }
    assert_eq!(page("playstation", json!({})).at("/items/0/cut"), &json!(60));
    assert_eq!(
        (page("playstation", json!({"free": true}))["note"].clone(), page("xbox", json!({"genre": "horror"}))["note"].clone()),
        (json!("free"), json!("genre"))
    );
    let v = page("steam", json!({"demo": true, "sort": "new"}));
    let l: Vec<_> = v.arr("/items").iter().map(|i| (i.s("/title"), i.s("/steam"), i["date"].as_i64(), i["demo"] == true)).collect();
    assert_eq!(l, [("Papierschiff".into(), "8111".into(), Some(1798000000), true), ("Probierstück".into(), "8102".into(), Some(1797000000), true)]);
    assert!(v["items"][0]["soon"] == true && v["items"][1]["price"].is_null());
    let v = page("gog", json!({"demo": true}));
    assert_eq!((v.arr("/items").len(), v.s("/items/0/title"), v["items"][0]["price"].is_null()), (1, "Eisbruch".into(), true));
    assert_eq!(v.s("/items/0/demo_url"), "https://www.gog.com/de/game/eisbruch_demo");
    assert_eq!(page("epic", json!({"demo": true})).s("/note"), "demo");
    assert!(page("nintendo", json!({"demo": true})).arr("/items").iter().all(|i| i["demo_url"].is_string()));
    assert!(e.call("browse", json!({"shop": "../x"})).is_err() && e.call("browse", json!({"shop": "gog", "filter": {"genre": "x&y=1"}})).is_err());
    let c = ask("calendar", json!({}));
    let g = |t: &str| c.as_array().unwrap().iter().find(|i| i["title"] == t).unwrap_or_else(|| panic!("{t} fehlt im Kalender")).clone();
    assert_eq!(g("Aschewind")["shops"], json!(["steam", "gog"]), "ohne eigenes Datum nur der Hinweis auf den Shop");
    assert_eq!(
        (g("Nur bei GOG")["shops"].clone(), g("Nur bei Xbox")["shops"].clone(), g("Nur für Switch")["shops"].clone()),
        (json!(["gog"]), json!(["xbox"]), json!(["nintendo"]))
    );
    assert_eq!(g("Nur bei Xbox").at("/links/0/url"), "https://www.xbox.com/de-DE/games/store/x/x2");
    assert_eq!(
        (g("Nur auf dem Sofa")["shops"].clone(), g("Nur auf dem Sofa").s("/links/0/url")),
        (json!(["playstation"]), "https://store.playstation.com/concept/10002".into())
    );
    assert!(!c.as_array().unwrap().iter().any(|i| i["title"] == "Ohne Shop"));
    assert!(!c.as_array().unwrap().iter().any(|i| i["title"] == "Irgendwann im Jahr" || i["title"] == "Nur bei Xbox Deluxe Edition"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn erinnerungen_und_emulatoren() {
    let _allein = mock::alone();
    let d = folder("pf-neu");
    mock::pc(&d);
    mock::pc_more(&d);
    let host = std::sync::Arc::new(mock::TestHost::default());
    let e = Engine::new(d.clone(), host.clone(), Some(mock::upstream())).unwrap();
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    for p in ["steam", "humble"] {
        ask("login", json!({"platform": p}));
        ask("sync", json!({"platform": p}));
    }
    ask("login", json!({"platform": "nintendo"}));
    ask("sync", json!({"platform": "nintendo"}));
    let mut n: Vec<_> = e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == "nintendo").map(|x| (x.title, x.playtime_min, x.devices)).collect();
    n.sort();
    assert_eq!(n, [("Inselleben".into(), 300, vec!["Switch".into()]), ("Modulheld".into(), 45, vec!["Switch 2".into()])]);

    let k = ask("keys", json!({}));
    assert_eq!(
        (k.as_array().unwrap().len(), k[0]["copies"].as_u64(), k[0].s("/from"), k[1]["own"].clone()),
        (3, Some(2), "Winterpaket".into(), json!(["humble"]))
    );
    assert!(k[0]["ends"].is_number() && k[1]["ends"].is_null());
    assert_eq!(ask("key_give", json!({"id": "k2", "on": true}))[1]["give"], true);
    assert_eq!(leikora_core::personal::keys_ending(&e.ctx).unwrap(), ["Gamma Drift"]);
    assert!(leikora_core::personal::keys_ending(&e.ctx).unwrap().is_empty(), "nur einmal melden");
    let u = ask("updates", json!({}));
    assert_eq!((u.arr("/list").len(), u.s("/list/0/title"), u.arr("/checked").contains(&json!("steam"))), (2, "Nordwind Chroniken".into(), true), "{u}");
    assert!(e.call("update_open", json!({"uri": "file:///c:/x.exe"})).is_err());
    ask("emulators_set", json!({"list": mock::roms(&d)}));
    let l: Vec<_> = e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == "emulator").collect();
    let t: Vec<_> = l.iter().map(|x| x.title.as_str()).collect();
    assert!(t.len() == 2 && t.contains(&"Chrono Trigger") && t.contains(&"The Legend of Zelda - A Link to the Past"), "{t:?}");
    assert!(e.call("emulators_set", json!({"list": [{"system": "snes", "exe": "/fehlt", "dir": "/fehlt"}]})).is_err());
    assert_eq!(ask("hunt", json!({"goal": 3}))["goal"], 3);
    let h = ask("hunt", json!({}));
    assert_eq!(h["got"], 0);
    if let Some(g) = h.arr("/games").first() {
        let k = g.s("/key");
        assert!(!ask("hunt", json!({"swap": k})).arr("/games").iter().any(|x| x.s("/key") == k))
    }
    assert_eq!(ask("notify_kinds", json!({}))["updates"], "bell");
    ask("settings", json!({"set": {"notify": {"price": "bell"}}}));
    ask("wish_set", json!({"title": "Moorgeister", "steam": "1009", "target": 50.0}));
    ask("wish_check", json!({}));
    let n = ask("notices", json!({}));
    assert_eq!((n[0].s("/kind"), n[0].s("/title"), host.notes.lock().unwrap().len()), ("price".into(), "Moorgeister".into(), 0));
    assert_eq!(ask("notices", json!({"read": true}))[0]["read"], true);
    assert_eq!(ask("notices", json!({"clear": true})), json!([]));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn spielzeiten_der_dienste() {
    use std::sync::atomic::Ordering::SeqCst;
    let _allein = mock::alone();
    let d = folder("pf-zeit");
    mock::pc(&d);
    let g = d.join("ProgramData/GOG.com/Galaxy/storage");
    std::fs::create_dir_all(&g).unwrap();
    rusqlite::Connection::open(g.join("galaxy-2.0.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE GameTimes(userId INTEGER, releaseKey TEXT, minutesInGame INTEGER);
             CREATE TABLE LastPlayedDates(userId INTEGER, gameReleaseKey TEXT, lastPlayedDate TEXT);
             INSERT INTO GameTimes VALUES(1,'gog_78',61),(1,'gog_77',10),(1,'steam_78',999);
             INSERT INTO LastPlayedDates VALUES(1,'gog_78','2026-12-01 18:00:00');",
        )
        .unwrap();
    let egl = leikora_core::sys::env_dir("LOCALAPPDATA").unwrap().join("com.epicgames.eglv2");
    std::fs::create_dir_all(&egl).unwrap();
    std::fs::write(egl.join("last-played.json"), r#"{"entries": {"n3:i3:App3": 1790000000000}}"#).unwrap();
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    for p in ["epic", "gog", "ea", "ubisoft"] {
        ask("login", json!({"platform": p}));
        ask("sync", json!({"platform": p}));
    }
    ask("login_code_poll", json!({"platform": "xbox", "device": "dev"}));
    ask("sync", json!({"platform": "xbox"}));
    let time = |p: &str, t: &str| {
        let x = e.ctx.db.entries().unwrap().into_iter().find(|x| x.platform == p && x.title == t).unwrap_or_else(|| panic!("{p} {t}"));
        (x.playtime_min, x.last_played.is_some())
    };
    let all = || {
        assert_eq!((time("epic", "Leuchtfeuer").0, time("epic", "Kellerkinder").0), (121, 750));
        assert_eq!(time("xbox", "Wolkenfabrik"), (333, true));
    };
    all();
    assert_eq!((time("gog", "Moorgeister").0, time("gog", "Gleis 9")), (95, (61, true)), "Konto und Galaxy ergänzen sich");
    assert_eq!(time("ea", "Eisliga 27"), (150, true));
    assert_eq!((time("ubisoft", "Klippenläufer"), time("ubisoft", "Inselwacht").0), ((180, true), 0));
    let u = e.ctx.db.secret("ubisoft").unwrap();
    assert_eq!((u.s("/ticket"), u.s("/remember")), ("neu".into(), "r2".into()), "abgelaufene Sitzung wird erneuert");
    let k = e.ctx.db.entry("ubisoft", "46").unwrap().unwrap();
    assert!(k.installed && !e.ctx.db.entries().unwrap().iter().any(|x| x.title == "Nur Konsole U"));
    let l = ask("library", json!({}));
    let ach = |k: &str, p: &str| game(&l, k).arr("/ach").iter().find(|a| a["p"] == p).map(|a| (a["got"].as_i64().unwrap(), a["all"].as_i64().unwrap()));
    assert_eq!(
        (ach("leuchtfeuer", "epic"), ach("kellerkinder", "epic"), ach("moorgeister", "gog"), ach("eisliga 27", "ea")),
        (Some((1, 2)), None, Some((1, 2)), Some((1, 3)))
    );
    let list = |p: &str, t: &str| {
        let id = e.ctx.db.entries().unwrap().into_iter().find(|x| x.platform == p && x.title == t).unwrap().id;
        ask("achievements", json!({"platform": p, "id": id}))
    };
    let last = |p: &str, t: &str| e.ctx.db.entries().unwrap().into_iter().find(|x| x.platform == p && x.title == t).unwrap().last_played;
    assert_eq!((last("epic", "Leuchtfeuer"), last("epic", "Kellerkinder")), (Some(1_772_359_200), Some(1_790_000_000)), "Erfolg und Launcher-Liste");
    assert_eq!((last("gog", "Moorgeister"), game(&l, "leuchtfeuer")["since"].as_i64()), (Some(1_793_908_800), Some(1_507_909_115)));
    let me = ask("accounts", json!({}));
    let me = |p: &str| me.as_array().unwrap().iter().find(|a| a["p"] == p).unwrap().clone();
    assert_eq!((me("epic").s("/name"), me("gog")["since"].clone(), me("xbox")["score"].clone()), ("Tester".into(), json!(1_336_298_400), json!(12450)));
    let x = list("epic", "Leuchtfeuer");
    assert_eq!(x[0]["at"], 1_772_359_200);
    assert_eq!(
        (x[0].s("/name"), x[0]["got"].clone(), x[1]["hidden"].clone(), x[1]["desc"].clone()),
        ("Licht an".into(), json!(true), json!(true), Value::Null)
    );
    assert_eq!((list("gog", "Moorgeister")[0].s("/name"), list("ea", "Eisliga 27").as_array().unwrap().len()), ("Erster Geist".into(), 3));
    let x = list("xbox", "Wolkenfabrik");
    assert_eq!((x[0].s("/desc"), x[1].s("/desc")), ("Gebaut".into(), "Baue zwei".into()));
    mock::DARK.store(true, SeqCst);
    for p in ["epic", "xbox"] {
        ask("sync", json!({"platform": p}));
        assert!(e.ctx.db.kv::<String>(&format!("warn_{p}")).is_some_and(|w| w.contains("Spielzeiten")), "{p} meldet den Ausfall");
    }
    mock::DARK.store(false, SeqCst);
    all();
    ask("sync", json!({"platform": "epic"}));
    assert!(e.ctx.db.kv::<String>("warn_epic").is_none());
    e.ctx.db.add_session("moorgeister", "gog", 1_790_000_000, 200 * 60).unwrap();
    let l = ask("library", json!({}));
    let m = game(&l, "moorgeister");
    assert_eq!(m.arr("/entries").iter().filter(|x| x["platform"] == "gog").map(|x| x["playtime_min"].as_u64().unwrap()).sum::<u64>(), 200);
    let old = e
        .ctx
        .db
        .entries()
        .unwrap()
        .into_iter()
        .filter(|x| x.platform == "epic")
        .map(|x| leikora_core::model::Entry { playtime_min: 0, ..x })
        .collect::<Vec<_>>();
    let before = e.ctx.db.plays().unwrap().len();
    e.ctx.db.replace_platform("epic", &old).unwrap();
    ask("sync", json!({"platform": "epic"}));
    assert_eq!(e.ctx.db.plays().unwrap().len(), before, "erstmals gelesene Zeiten sind kein neuer Spieltag");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn weitere_wunschlisten() {
    let _allein = mock::alone();
    let d = folder("pf-wuensche");
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    for p in ["epic", "playstation", "nintendo"] {
        e.call("login", json!({"platform": p})).unwrap();
        e.call("sync", json!({"platform": p})).unwrap();
        let st = e.call("state", json!({})).unwrap();
        let st = st.arr("/platforms").iter().find(|x| x["id"] == p).unwrap()["status"].clone();
        assert_eq!((st["wishes"].clone(), st["wish_error"].clone()), (json!(1), Value::Null), "{p} {st}");
    }
    let host = std::sync::Arc::new(mock::TestHost::default());
    *host.bad.lock().unwrap() = true;
    let d3 = folder("pf-wuensche-nin");
    let n = Engine::new(d3.clone(), host.clone(), Some(mock::upstream())).unwrap();
    n.ctx.db.set_kv("connected_nintendo", &true).unwrap();
    n.ctx.db.set_secret("nintendo", &e.ctx.db.secret("nintendo").unwrap()).unwrap();
    let state = || n.call("state", json!({})).unwrap().arr("/platforms").iter().find(|x| x["id"] == "nintendo").unwrap()["status"].clone();
    n.call("sync", json!({"platform": "nintendo"})).unwrap();
    assert!(state()["wish_login"] == true && state()["error"].is_null(), "{}", state());
    n.call("wish_login", json!({"platform": "nintendo"})).unwrap();
    assert!(state()["wish_error"].is_null() && state()["wishes"] == 1, "{}", state());
    let _ = std::fs::remove_dir_all(d3);
    let w = e.call("wishlist", json!({})).unwrap();
    let w = game(&w, "segelinsel");
    assert_eq!((w["from"].clone(), w.s("/epic_ns"), w["added"].clone()), (json!(["epic", "playstation", "nintendo"]), "ns-w".into(), json!(1780308000)));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn luecken_fuellen() {
    let _allein = mock::alone();
    let d = folder("pf-luecken");
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    let riot = leikora_core::model::Entry { platform: "riot".into(), id: "valorant".into(), title: "VALORANT".into(), owned: true, ..Default::default() };
    e.ctx.db.replace_platform("riot", &[riot]).unwrap();
    let v = ask("store_detail", json!({"title": "VALORANT"}));
    assert_eq!(
        (v.s("/source"), v.s("/html"), v.s("/release")),
        ("GOG GamesDB".into(), "<p>Five against five.</p><p>One life.</p>".into(), "2020-06-02".into())
    );
    assert_eq!(
        (v.at("/genres"), v.s("/shots/0/full"), v.s("/background")),
        (&json!(["Shooter"]), "https://img.test/vs.webp".into(), "https://img.test/vb.webp".into())
    );
    assert_eq!((ask("logo", json!({"title": "VALORANT"})), ask("logo", json!({"title": "Inselleben"}))), (json!("https://img.test/vl.webp"), Value::Null));
    let m = ask("store_detail", json!({"title": "Nur Epic Moor"}));
    assert_eq!(m.s("/source"), "Epic Games Store");
    e.call("login", json!({"platform": "nintendo"})).unwrap();
    e.call("sync", json!({"platform": "nintendo"})).unwrap();
    let auto = |k: &str| {
        for _ in 0..60 {
            let l = ask("library", json!({}));
            if let Some(a) = l.as_array().unwrap().iter().find(|g| g["key"] == k).map(|g| g["auto"].clone()).filter(|a| !a.is_null()) {
                return a;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        Value::Null
    };
    assert_eq!(
        (auto("valorant"), auto("inselleben")),
        (json!(["https://img.test/vc.webp?namespace=gamesdb", "https://img.test/vb.webp"]), json!(["https://img.test/insel.webp", null]))
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn eigene_spiele_bearbeiten() {
    let _allein = mock::alone();
    let d = folder("pf-eigen");
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(mock::upstream())).unwrap();
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    let exe = |n: &str| {
        let p = d.join(n);
        std::fs::write(&p, "x").unwrap();
        p.display().to_string()
    };
    ask("manual_add", json!({"title": "Alte Mühle", "exe": exe("a.exe")}));
    let id = e.ctx.db.entries().unwrap()[0].id.clone();
    ask("meta", json!({"key": "alte mühle", "set": {"favorite": true, "auto": ["x"], "sid": "5"}}));
    ask("lists_set", json!({"lists": [{"id": "l", "name": "L", "keys": ["alte mühle", "anderes"]}]}));
    e.ctx.db.add_session("alte mühle", "manual", 1_790_000_000, 7200).unwrap();
    let new = ask("manual_edit", json!({"id": id, "title": "Neue Mühle", "exe": exe("b.exe"), "args": "-w", "cover": ""}));
    assert_eq!(new, "neue mühle");
    let l = ask("library", json!({}));
    let g = game(&l, "neue mühle");
    assert_eq!(
        (g["minutes"].as_u64(), g["favorite"].clone(), g["auto"].clone(), g.s("/entries/0/extra/args")),
        (Some(120), json!(true), Value::Null, "-w".into())
    );
    assert!(g.s("/entries/0/exe").ends_with("b.exe") && l.as_array().unwrap().len() == 1);
    assert_eq!(ask("lists", json!({}))[0]["keys"], json!(["neue mühle", "anderes"]));
    assert!(e.call("manual_edit", json!({"id": id, "title": "Neue Mühle", "exe": "/fehlt.exe"})).is_err());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn wuensche_in_die_konten() {
    let _allein = mock::alone();
    let d = folder("pf-wunschsync");
    let up = mock::upstream();
    std::fs::create_dir_all(&d).unwrap();
    let e = Engine::new(d.clone(), std::sync::Arc::new(mock::TestHost::default()), Some(up)).unwrap();
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    mock::PUSHED.lock().unwrap().clear();
    ask("wish_set", json!({"title": "Moorgeister", "steam": "1009"}));
    ask("wish_set", json!({"title": "Sternwarte"}));
    assert!(e.call("wish_push", json!({"shop": "steam", "keys": ["moorgeister"], "on": true})).is_err(), "nicht verbunden");
    for p in ["steam", "epic", "gog", "playstation", "nintendo"] {
        ask("login", json!({"platform": p}));
    }
    ask("login_code_poll", json!({"platform": "xbox", "device": "dev"}));
    let f = ask("wish_find", json!({"title": "Moorgeister", "steam": "1009"}));
    for (p, has) in [("steam", true), ("epic", true), ("gog", true), ("xbox", true), ("playstation", true), ("nintendo", false)] {
        assert_eq!(f[p]["has"], has, "{p} {f}");
    }
    let push = |shop: &str, key: &str, on: bool| ask("wish_push", json!({"shop": shop, "keys": [key], "on": on}))[0].clone();
    let from = |k: &str| game(&ask("wishlist", json!({})), k)["from"].clone();
    for p in ["steam", "epic", "gog", "xbox", "playstation"] {
        let r = push(p, "moorgeister", true);
        assert_eq!(r["ok"], true, "{p} {r}");
    }
    assert_eq!(from("moorgeister"), json!(["steam", "epic", "gog", "xbox", "playstation"]));
    assert_eq!(push("nintendo", "sternwarte", true)["ok"], true);
    assert_eq!(from("sternwarte"), json!(["nintendo"]));
    ask("wish_set", json!({"title": "Unverkäuflich", "steam": "666"}));
    let s = push("steam", "unverkäuflich", true);
    assert!(s["ok"] == false && s.s("/why").contains("Steam antwortet mit") && s.s("/url").contains("/app/666"), "{s}");
    assert!(push("nintendo", "moorgeister", true).s("/why").contains("Gibt es in diesem Shop nicht"));
    assert_eq!(push("nintendo", "sternwarte", false)["ok"], true);
    for p in ["steam", "epic", "gog", "xbox", "playstation"] {
        assert_eq!(push(p, "moorgeister", false)["ok"], true, "{p}");
    }
    assert_eq!(from("moorgeister"), json!([]));
    assert_eq!(mock::PUSHED.lock().unwrap().join(" "), "steam+ epic+ gog+ xbox+ ps+ seite(still) seite seite(still) nintendo- steam- epic- gog- xbox- ps-");
    ask("settings", json!({"set": {"wish_sync": false}}));
    assert!(e.call("wish_push", json!({"shop": "steam", "keys": ["moorgeister"], "on": true})).is_err(), "abgeschaltet");
    assert_eq!(mock::PUSHED.lock().unwrap().len(), 14);
    mock::PUSHED.lock().unwrap().clear();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn haerte() {
    let _allein = mock::alone();
    let d = folder("leikora-haerte");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    let db = &e.ctx.db;
    ask("login", json!({"platform": "steam"}));
    ask("sync", json!({"platform": "steam"}));
    for m in ["me", "rarest", "friends", "accounts"] {
        ask(m, json!({}));
    }
    db.set_kv("steam_ach", &json!({"10": [1, 2]})).unwrap();
    db.del("secrets", "steam").unwrap();
    let before = db.entries().unwrap().len();
    ask("sync", json!({"platform": "steam"}));
    assert!(db.entries().unwrap().len() >= before, "Eine unlesbare Anmeldung darf keine Spiele kosten");
    ask("logout", json!({"platform": "steam"}));
    for k in ["who", "mates", "rarest", "who_steam"] {
        assert!(db.cached(k, i64::MAX).is_none(), "{k}");
    }
    assert!(db.kv::<Value>("steam_ach").is_none());
    let cal = ask("calendar", json!({}));
    let day = cal.as_array().unwrap().iter().find(|i| i["prec"] == "day").unwrap().clone();
    ask("wish_set", json!({"title": day["title"], "steam": day["steam"]}));
    let k = ask("wishlist", json!({})).at("/0/key").as_str().unwrap().to_string();
    let mut w = db.row("wishlist", &k).unwrap().unwrap();
    w["release"] = json!(leikora_core::sys::now() - 60);
    w["steam"] = json!("0");
    w["title"] = json!("Kommt nie");
    db.del("wishlist", &k).unwrap();
    db.put("wishlist", "kommt nie", &w).unwrap();
    use leikora_core::personal;
    assert_eq!(personal::released(&e.ctx).unwrap().len(), 1);
    assert!(personal::released(&e.ctx).unwrap().is_empty(), "Eine Erscheinung wird nur einmal gemeldet");
    let soon = |on: bool| mock::SOON.store(on, std::sync::atomic::Ordering::SeqCst);
    db.del("wishlist", "kommt nie").unwrap();
    db.put("wishlist", "bald da", &json!({"title": "Bald da", "steam": "1009"})).unwrap();
    soon(true);
    assert!(personal::released(&e.ctx).unwrap().is_empty());
    soon(false);
    assert_eq!(personal::released(&e.ctx).unwrap().len(), 1, "Steam meldet das Spiel als erschienen");
    assert!(personal::released(&e.ctx).unwrap().is_empty());
    db.del("wishlist", "bald da").unwrap();
    let offer = |price: f64, cut: i64, gaps: bool| {
        let mut w = db.row("wishlist", "traumspiel").unwrap().unwrap_or(json!({"title": "Traumspiel"}));
        w["best"] = json!({"price": price, "cut": cut, "currency": "EUR", "shop": "Steam"});
        w["gaps"] = json!(gaps);
        db.put("wishlist", "traumspiel", &w).unwrap();
        personal::sales(&e.ctx).unwrap().len()
    };
    let seen = [
        (20.0, 0, false),
        (10.0, 50, false),
        (10.0, 50, false),
        (15.0, 25, true),
        (8.0, 60, false),
        (20.0, 0, true),
        (8.0, 60, false),
        (20.0, 0, false),
        (8.0, 60, false),
    ];
    assert_eq!(seen.map(|(p, c, g)| offer(p, c, g)), [0, 1, 0, 0, 1, 0, 0, 0, 1]);
    db.put("meta", "alt", &json!({"rating": 5, "note": null, "sid": "1"})).unwrap();
    db.put("meta", "neu", &json!({"rating": 2, "note": "bleibt", "favorite": true})).unwrap();
    db.rename("alt", "neu", true).unwrap();
    assert_eq!(db.meta("neu").unwrap(), json!({"rating": 5, "note": "bleibt", "favorite": true}));
    db.set_kv("sync_gog", &json!({"error": "https://x/?access_token=geheim"})).unwrap();
    db.drop_tokens();
    assert!(db.kv::<Value>("sync_gog").is_none());
    ask("settings", json!({"set": {"lang": "en"}}));
    assert_eq!(e.call("action", json!({"platform": "gog", "id": "x", "action": "play"})).unwrap_err().to_string(), "Game not found");
    assert!(ask("state", json!({})).arr("/platforms").iter().any(|p| p["name"] == "Own games"));
    std::thread::scope(|t| {
        for n in 0..20 {
            let e = &e;
            t.spawn(move || e.call("meta", json!({"key": "alle", "set": {format!("f{n}"): n}})).unwrap());
        }
    });
    assert_eq!(db.meta("alle").unwrap().as_object().unwrap().len(), 20, "Gleichzeitige Änderungen gehen nicht verloren");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn reihen_updates_und_bericht() {
    let _allein = mock::alone();
    let d = folder("leikora-reihen");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    ask("login", json!({"platform": "steam"}));
    ask("sync", json!({"platform": "steam"}));
    assert_eq!(ask("series", json!({})), json!([]), "ohne Abfrage bleibt es still");
    let l = ask("series", json!({"fresh": true}));
    let names: Vec<String> = l.as_array().unwrap().iter().map(|s| s.s("/name")).collect();
    assert_eq!(names, ["Sternenwerft", "Hafenmeister", "Nordwind"]);
    let north = &l[2];
    let titles: Vec<String> = north.arr("/games").iter().map(|g| g.s("/title")).collect();
    assert_eq!(titles, ["Nordwind Chroniken", "Nordwind Chroniken: Eisbrand", "Nordwind Chroniken 3"]);
    assert_eq!((north.s("/games/0/key"), north["games"][1]["key"].is_null()), ("nordwind chroniken".into(), true));
    assert_eq!(ask("series", json!({})), l);
    assert_eq!(ask("series", json!({"steam": "1002", "fresh": true})).as_array().unwrap().len(), 1);

    assert_eq!(ask("app_update", json!({}))["newer"], false);
    *mock::RELEASE.lock().unwrap() = "99.1.0".into();
    assert_eq!(ask("app_update", json!({}))["newer"], false, "zwischengespeichert");
    let _ = e.ctx.db.del("cache", "app_release");
    let u = ask("app_update", json!({}));
    assert!(u["newer"] == true && u.s("/version") == "99.1.0" && u.s("/notes").contains("series"));
    mock::RELEASE.lock().unwrap().clear();

    assert!(e.call("gibtsnicht", json!({})).is_err());
    ask("settings", json!({"set": {"profile_name": "Käpt’n Blaubär"}}));
    ask("note_error", json!({"text": "Käpt’n Blaubär sah https://x.de/a?token=geheim in C:\\Users\\Hein\\AppData"}));
    let r = ask("report", json!({"ua": "Prüfung"}));
    let r = r.as_str().unwrap();
    assert!(r.contains("Unbekannter Aufruf gibtsnicht") && r.contains("steam: verbunden") && r.contains(env!("CARGO_PKG_VERSION")), "{r}");
    assert!(!r.contains("geheim") && !r.contains("Hein") && !r.contains("Blaubär"), "{r}");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn leere_kaufseiten() {
    let _allein = mock::alone();
    let d = folder("leikora-leer");
    let (e, _) = mock::engine(&d);
    let read = |shop: &str, v: Value| leikora_core::purchases::read(&e.ctx, &d, shop, shop, &v);
    assert_eq!(read("humble", json!({"rows": [], "none": "late"})).unwrap().s("/none"), "late");
    assert_eq!(read("nintendo", json!({"rows": [], "none": "empty"})).unwrap()["orders"], json!([]));
    let row = |n: &str, t: &str, c: &str, k: &str| json!({"a": "2024-03-16", "k": k, "t": t, "c": c, "i": [[n, t, 0]]});
    let v = read("ea", json!({"rows": [row("Dead Space", "59,99 €", "EUR", "Completed"), row("Origin", "NS0", "EUR", "Completed"), row("Sims", "49,90 PLN", "PLN", "Completed"), row("Kaputt", "9,99 €", "EUR", "Failed")], "none": ""})).unwrap();
    let l: Vec<(String, f64, String)> = v.arr("/orders").iter().map(|o| (o.s("/title"), o["amount"].as_f64().unwrap(), o.s("/currency"))).collect();
    assert_eq!(l, [("Dead Space".into(), 59.99, "EUR".into()), ("Sims".into(), 49.9, "PLN".into())]);
    assert_eq!((v["skip"]["free"].as_u64(), v["skip"]["refund"].as_u64()), (Some(1), Some(1)));
    assert!(v["orders"][0]["at"].as_i64() > Some(1_710_000_000));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn schluessel_liegen_nie_offen() {
    let _allein = mock::alone();
    let d = folder("leikora-schluessel");
    let (e, _) = mock::engine(&d);
    for p in ["steam", "epic", "gog", "ea", "battlenet", "amazon", "playstation", "nintendo", "humble", "ubisoft"] {
        let _ = e.call("login", json!({"platform": p}));
        let _ = e.call("sync", json!({"platform": p}));
    }
    e.call("login_code_poll", json!({"platform": "xbox", "device": "dev"})).unwrap();
    let _ = e.call("sync", json!({"platform": "xbox"}));
    let _ = e.call("gibtsnicht", json!({}));
    fn leaves(k: &str, v: &Value, out: &mut Vec<(String, String)>) {
        match v {
            Value::String(s)
                if s.len() > 5 && ["token", "refresh", "access", "session", "cookie", "verifier", "key"].iter().any(|w| k.to_lowercase().contains(w)) =>
            {
                out.push((k.into(), s.clone()))
            }
            Value::Object(o) => o.iter().for_each(|(k, v)| leaves(k, v, out)),
            Value::Array(l) => l.iter().for_each(|v| leaves(k, v, out)),
            _ => {}
        }
    }
    let mut found = vec![];
    let mut shops = 0;
    for p in ["steam", "epic", "gog", "ea", "battlenet", "amazon", "playstation", "nintendo", "humble", "ubisoft", "xbox"] {
        if let Some(s) = e.ctx.db.secret(p) {
            shops += 1;
            leaves("", &s, &mut found)
        }
    }
    assert!(shops >= 9 && found.len() >= 6, "{shops} Plattformen, {} Schlüssel", found.len());
    for f in std::fs::read_dir(&d).unwrap().flatten().filter(|f| f.path().is_file()) {
        let b = std::fs::read(f.path()).unwrap();
        for (k, s) in &found {
            assert!(!b.windows(s.len()).any(|w| w == s.as_bytes()), "{k} steht lesbar in {:?}", f.file_name());
        }
    }
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn amazon_geschenke() {
    let _allein = mock::alone();
    let d = folder("leikora-amazon");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    ask("login", json!({"platform": "amazon"}));
    ask("sync", json!({"platform": "amazon"}));
    let v = ask("buys", json!({"shop": "amazon"}));
    let l: Vec<(String, i64, f64)> = v.arr("/orders").iter().map(|o| (o.s("/title"), o["at"].as_i64().unwrap(), o["amount"].as_f64().unwrap())).collect();
    assert_eq!(l, [("Sternenwerft".into(), 1_700_000_000, 0.0), ("Runen & Ruinen".into(), 1_690_000_000, 0.0)]);
    for _ in 0..2 {
        assert_eq!(ask("buys_put", json!({"shop": "amazon", "orders": v["orders"]})), 2);
    }
    let g = ask("library", json!({}));
    let g = game(&g, "sternenwerft");
    assert_eq!((g["since"].as_i64(), g.at("/paid/amount").as_f64()), (Some(1_700_000_000), Some(0.0)), "{g}");
    assert_eq!(ask("buys_undo", json!({"shop": "amazon"})), 2);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn konferenzen() {
    let _allein = mock::alone();
    let d = folder("leikora-konferenzen");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    assert_eq!(ask("shows", json!({}))["list"], json!([]));
    ask("shows", json!({"fresh": true}));
    leikora_core::shows::covers(&e.ctx);
    let l = ask("shows", json!({}));
    assert!(l["trouble"].is_null());
    let l = l.arr("/list");
    let names: Vec<String> = l.iter().map(|s| s.s("/name")).collect();
    assert_eq!(names.iter().filter(|n| *n == "Nintendo Direct").count(), 1, "dieselbe Schau aus zwei Quellen: {names:?}");
    assert!(
        ["EA (E3 2016)", "Laternenfest Direct", "Inselpost Direct", "Entwicklerschau", "Winterschau & Freunde"].iter().all(|n| names.iter().any(|x| x == n)),
        "{names:?}"
    );
    let by = |n: &str| l.iter().find(|s| s.s("/name") == n).unwrap();
    assert_eq!(
        (by("State of Play").s("/by"), by("Xbox Games Showcase").s("/by"), by("Inselpost Direct").s("/by")),
        ("playstation".into(), "xbox".into(), "nintendo".into())
    );
    assert_eq!(by("Laternenfest Direct")["at"], 1788876000);
    assert_eq!(by("Winterschau & Freunde")["n"], 14, "die letzten Schauen sind schon gelesen");

    let w = ask("show", json!({"id": "ig-1", "shops": true}));
    assert_eq!(w.arr("/games").len(), 14);
    let g = |n: &str| w.arr("/games").iter().find(|g| g.s("/title") == n).unwrap().clone();
    let shops = |g: &Value| g.arr("/links").iter().map(|l| l.s("/p")).collect::<Vec<_>>();
    assert_eq!(shops(&g("Leuchtfeuer™")), ["steam", "epic", "gog", "xbox", "playstation"]);
    assert_eq!(g("Leuchtfeuer™").s("/links/2/url"), "https://www.gog.com/game/leuchtfeuer");
    assert_eq!((shops(&g("Sternwarte")), shops(&g("Nirgendwo"))), (vec!["nintendo".to_string()], vec![]));
    assert_eq!(shops(&g("Synthwave Racer")), ["steam"], "seltsame Kennungen fallen weg");
    let pixel = g("Pixelpunk");
    assert_eq!((pixel["price"].as_f64(), pixel["currency"].is_string(), pixel["soon"] == false), (Some(19.99), true, true));
    assert!(!pixel.arr("/genres").is_empty() && g("Leuchtfeuer™").arr("/genres").iter().any(|x| x == "horror"), "Genres aus beiden Quellen");
    assert_eq!(g("Sternwarte")["price"], 14.99, "Preis vom Nintendo eShop");
    assert_eq!(g("Sternwarte")["soon"], false);
    assert!(g("Nirgendwo")["price"].is_null() && g("Nirgendwo")["soon"].is_null());
    assert!(g("Tiefsee Kolonie")["film"].is_null() && g("Pixelpunk")["film"].is_string());
    assert_eq!(w.s("/page"), "https://www.igdb.com/events/schau-1");

    assert_eq!(ask("show", json!({"id": "ig-5", "shops": true})).s("/games/0/title"), "Pixelpunk", "alte Schau");
    let n = ask("show", json!({"id": "nin-9-8-2026"}));
    let t: Vec<String> = n.arr("/games").iter().map(|g| g.s("/title")).collect();
    assert_eq!(t, ["Moor & Meer", "Inselpost", "Laternenfest"]);
    assert_eq!(ask("show", json!({"id": "ig-9"}))["games"], json!([]), "noch nicht gelaufen");
    assert!(e.call("show", json!({"id": "ig-99"})).is_err());

    let mut old: Value = e.ctx.db.kv("shows").unwrap();
    old["gr-7"] = json!({"id": "gr-7", "name": "Alte Quelle", "at": 1});
    old["ig-77"] = json!({"id": "ig-77", "name": "Bei IGDB entfernt", "at": 1});
    e.ctx.db.set_kv("shows", &old).unwrap();
    e.ctx.db.cache("feed_read", &json!("Konferenzen: 403"));
    assert_eq!(ask("shows", json!({})).s("/trouble"), "Konferenzen: 403");
    assert!(ask("shows", json!({"fresh": true}))["trouble"].is_null(), "nach einem Fehler wird sofort neu gefragt");
    let l = ask("shows", json!({}));
    assert!(!l.arr("/list").iter().any(|s| ["Alte Quelle", "Bei IGDB entfernt"].contains(&s.s("/name").as_str())));
    ask("show_watch", json!({"id": "ig-9", "on": true}));
    assert_eq!(ask("show", json!({"id": "ig-9"}))["watched"], true);
    assert!(leikora_core::shows::due(&e.ctx).is_empty(), "noch zu früh");
    let mut all: Value = e.ctx.db.kv("shows").unwrap();
    all["ig-9"]["at"] = json!(leikora_core::sys::now() + 3600);
    e.ctx.db.set_kv("shows", &all).unwrap();
    assert_eq!(leikora_core::shows::due(&e.ctx).len(), 1);
    assert!(leikora_core::shows::due(&e.ctx).is_empty(), "nur einmal melden");
}

#[test]
fn radar_und_runde() {
    let _allein = mock::alone();
    let d = folder("leikora-radar");
    let (e, host) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    mock::READY.store(false, std::sync::atomic::Ordering::SeqCst);
    ask("login", json!({"platform": "steam"}));
    ask("sync", json!({"platform": "steam"}));
    for (t, i) in [("Kellerkinder", "1010"), ("Wolkenfabrik", "1012")] {
        ask("wish_set", json!({"title": t, "steam": i}));
    }
    let r = ask("radar", json!({"ids": ["1010", "1012", "1007", "99999", "x"]}));
    assert_eq!((r["1010"]["ea"] == true, r["1010"]["demo"].is_null(), r["1007"]["demo"].as_i64()), (true, true, Some(8000)));
    let day = |v: &Value| (leikora_core::sys::now() - v.as_i64().unwrap()) / 86400;
    assert!(day(&r["1012"]["patch"]["at"]) > 390 && day(&r["1010"]["patch"]["at"]) < 5 && r["99999"].is_null() && r["x"].is_null());

    let wish = vec!["1010".to_string(), "1012".into()];
    let own = vec!["1007".to_string()];
    let look = || leikora_core::radar::changes(&e.ctx, &wish, &own).unwrap();
    assert!(look().is_empty(), "beim ersten Mal nur merken");
    mock::READY.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut all: Value = e.ctx.db.kv("radar").unwrap();
    all["1010"]["at"] = json!(0);
    e.ctx.db.set_kv("radar", &all).unwrap();
    let l = look();
    assert_eq!(l.iter().map(|x| (x.0, x.1.as_str())).collect::<Vec<_>>(), [("demo", "1010"), ("early", "1010")]);
    assert!(look().is_empty(), "nur einmal melden");
    mock::READY.store(false, std::sync::atomic::Ordering::SeqCst);

    assert_eq!((ask("dlc", json!({"id": "1003"}))["known"] == false, ask("dlc", json!({"id": "1003"}))["fresh"] == false), (true, true));
    *host.bad.lock().unwrap() = true;
    assert_eq!(ask("dlc_own", json!({})), false, "Steam will eine neue Anmeldung");
    *host.bad.lock().unwrap() = false;
    assert_eq!(ask("dlc_own", json!({})), false, "nicht dauernd nachfragen");
    assert_eq!(ask("dlc_own", json!({"ask": true})), true);
    let v = ask("dlc", json!({"id": "1003"}));
    let names: Vec<String> = v.arr("/list").iter().map(|o| o.s("/steam")).collect();
    assert_eq!(names, ["7001", "7002", "7003", "7006", "7005"], "ohne Soundtrack, wichtigste zuerst");
    assert_eq!((v["known"] == true, v["list"][2]["own"] == true, v["list"][0]["own"] == true), (true, true, false));
    assert_eq!((v.arr("/sets").len(), v.s("/sets/0/title"), v["sets"][0]["dlc"].as_array().unwrap().len()), (1, "Leuchtfeuer Komplettausgabe".into(), 3));
    assert_eq!(ask("dlc", json!({"id": "1001"}))["list"], json!([]));

    let r = ask("round", json!({"ids": ["801", "803"]}));
    assert_eq!(r["closed"], json!(["803"]));
    let l = r.arr("/list");
    let k = l.iter().find(|o| o.s("/steam") == "1010").expect("Wunschliste zählt mit");
    assert_eq!((k["wish"] == true, k["cost"].as_f64(), k["own"].clone()), (true, Some(39.98), json!([])));
    assert!(!l.iter().any(|o| ["1002", "1006"].contains(&o.s("/steam").as_str())), "was alle haben, fehlt hier");
    let h = l.iter().find(|o| o.s("/steam") == "1008").unwrap();
    assert_eq!((h["cost"].as_f64(), h["own"].clone()), (Some(19.99), json!(["me"])));

    ask("shows", json!({"fresh": true}));
    leikora_core::shows::covers(&e.ctx);
    let mut all: Value = e.ctx.db.kv("shows").unwrap();
    all["ig-1"]["at"] = json!(leikora_core::sys::now() - 20 * 3600);
    e.ctx.db.set_kv("shows", &all).unwrap();
    let l = leikora_core::shows::recap(&e.ctx, &json!([{"name": "Hafenmeister"}]));
    assert_eq!(l.iter().map(|x| x.1.clone()).collect::<Vec<_>>(), [["Kellerkinder", "Wolkenfabrik", "Hafenmeister 2"]]);
    assert!(leikora_core::shows::recap(&e.ctx, &json!([])).is_empty());
    assert!(leikora_core::shows::begins("Control Resonant", "Control") && !leikora_core::shows::begins("Controller", "Control"));
    let s = ask("show", json!({"id": "ig-1", "shops": true}));
    assert!(s.arr("/games").iter().any(|g| g["demo"] == true && g["t"].is_array()) && s.arr("/games").iter().any(|g| g["ea"] == true));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn laender_und_sprachen() {
    let _allein = mock::alone();
    let d = folder("leikora-welt");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    let set = |a: Value| ask("settings", json!({"set": a}));
    let s = ask("state", json!({}))["settings"].clone();
    assert_eq!((s.s("/lang"), s.s("/country"), s.s("/currency"), s.at("/auto/lang") == true), ("de".into(), "DE".into(), "EUR".into(), true));
    assert_eq!(ask("rates", json!({}))["BRL"], 5.0);
    let s = set(json!({"country": "BR", "lang": "pt"}));
    assert_eq!(
        (s.s("/currency"), s.s("/cash/nintendo"), s.s("/cash/gamesplanet"), s.at("/auto/country") == false),
        ("BRL".into(), "BRL".into(), "USD".into(), true)
    );
    let shop = |shop: &str, f: Value| ask("browse", json!({"shop": shop, "filter": f}));
    let l = shop("nintendo", json!({"max": 60}));
    assert_eq!(
        l.arr("/items").iter().map(|i| (i.s("/title"), i["price"].as_f64(), i["cut"].as_i64(), i.s("/currency"))).collect::<Vec<_>>(),
        [("Eisbruch".to_string(), Some(50.0), Some(50), "BRL".to_string()), ("Wurzelwerk".into(), Some(20.0), Some(0), "BRL".into())]
    );
    assert!(l.s("/items/0/url").starts_with("https://www.nintendo.com/pt-br/"));
    assert_eq!(shop("nintendo", json!({"genre": "horror"}))["note"], "genre");
    set(json!({"country": "JP"}));
    let i = shop("nintendo", json!({})).at("/items/0").clone();
    assert_eq!((i["price"].as_f64(), i["cut"].as_i64(), i.s("/currency"), i["date"].as_i64()), (Some(5700.0), Some(25), "JPY".into(), Some(1725580800)));
    let s = set(json!({"country": "CH", "currency": "auto"}));
    assert_eq!((s.s("/currency"), s.at("/cash/nintendo").is_null(), shop("nintendo", json!({}))["note"] == "region"), ("CHF".into(), true, true));
    set(json!({"country": "DE", "currency": "BRL"}));
    let l = shop("gog", json!({"max": 50}));
    let p: Vec<f64> = l.arr("/items").iter().filter_map(|i| i["price"].as_f64()).collect();
    assert!(!p.is_empty() && p.iter().all(|p| *p <= 10.0), "50 Real sind 10 Euro: {l}");
    set(json!({"lang": "fr"}));
    assert_eq!(
        e.call("action", json!({"platform": "gog", "id": "x", "action": "play"})).unwrap_err().to_string(),
        leikora_core::lang::say("fr", "Game not found", "")
    );
    assert_eq!((set(json!({"lang": "xx"})).s("/lang"), set(json!({"lang": "auto"})).s("/lang")), ("de".into(), "de".into()));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn neue_ideen() {
    use std::sync::atomic::Ordering::SeqCst;
    let _allein = mock::alone();
    let d = folder("leikora-ideen");
    let (e, _host) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    mock::TROUBLE.store(false, SeqCst);

    let g = ask("gems", json!({}));
    let g = g.as_array().unwrap();
    assert_eq!(g.len(), 21, "zu wenige, zu viele und zu schlechte Bewertungen fallen raus");
    assert!(g.iter().all(|i| i["votes"].as_u64() >= Some(500) && i["rating"].as_u64() >= Some(95)));
    let b = ask("browse", json!({"shop": "steam", "filter": {"gem": true, "max": 10, "sort": "price"}}));
    assert!(!b.arr("/items").is_empty() && b.arr("/items").iter().all(|i| i["price"].as_f64() <= Some(10.0)));
    assert_eq!(ask("browse", json!({"shop": "gog", "filter": {"gem": true}}))["note"], "gem");

    assert_eq!(ask("studio", json!({"name": "Kiesel Interactive", "on": true})), json!(["Kiesel Interactive"]));
    assert_eq!(ask("studio_page", json!({}))[0].arr("/games").len(), 2);
    let new = || ask("notices", json!({})).as_array().unwrap().iter().map(|n| (n.s("/kind"), n.s("/title"))).collect::<Vec<_>>();
    e.tell_studios();
    assert!(new().is_empty(), "beim Folgen nur merken");
    mock::TROUBLE.store(true, SeqCst);
    e.ctx.db.forget("studio_").unwrap();
    e.tell_studios();
    let mut n: Vec<_> = new().into_iter().map(|n| n.1).collect();
    n.sort();
    assert_eq!(n, ["Kiesel Interactive: im Angebot", "Kieselstrand", "Quellgeist"]);
    e.tell_studios();
    assert_eq!(new().len(), 3, "jede Neuigkeit nur einmal");
    assert_eq!(ask("studio", json!({"name": "kiesel interactive", "on": false})), json!([]));

    let h = ask("health", json!({}));
    assert_eq!((h["shops"]["epic"]["what"].clone(), h["shops"].get("steam"), h["shops"].get("playstation")), (json!(["Login"]), None, None), "{h}");
    mock::TROUBLE.store(false, SeqCst);
    e.ctx.db.forget("health").unwrap();
    assert!(ask("health", json!({}))["shops"].get("epic").is_none());

    ask("disc", json!({"title": "Alte Schätze", "system": "PlayStation 2", "steam": "1010"}));
    for m in 0..2 {
        ask("sync", json!({"platform": "disc"}));
        let l = ask("library", json!({}));
        let g = game(&l, "alte schätze");
        assert_eq!(
            (plat(g), g["installed"].clone(), g["entries"][0]["devices"][0].clone()),
            (vec!["disc".to_string()], json!(false), json!("PlayStation 2")),
            "{m}"
        );
    }
    assert!(e.call("action", json!({"platform": "disc", "id": "alte schätze", "action": "play"})).is_err());
    ask("meta_many", json!({"keys": ["alte schätze", "x"], "set": {"status": "done"}, "tag": "Regal"}));
    ask("meta_many", json!({"keys": ["alte schätze"], "set": {"favorite": true}, "tag": "Regal"}));
    let l = ask("library", json!({}));
    let g = game(&l, "alte schätze");
    assert_eq!((g["status"].clone(), g["favorite"].clone(), g["tags"].clone()), (json!("done"), json!(true), json!(["Regal"])));
    ask("disc", json!({"title": "Alte Schätze"}));
    assert!(!ask("library", json!({})).as_array().unwrap().iter().any(|g| g["key"] == "alte schätze"));

    let now = leikora_core::sys::now();
    assert!(e.call("alarm", json!({"at": now - 5000})).is_err());
    ask("alarm", json!({"at": now + 1, "daily": true, "clock": "23:00"}));
    e.ring();
    assert!(!new().iter().any(|n| n.0 == "alarm"));
    e.ctx.db.set_kv("alarm", &json!({"at": now - 5, "daily": true, "clock": "23:00"})).unwrap();
    e.ring();
    assert!(new().iter().any(|n| n.0 == "alarm") && ask("alarm", json!({}))["at"] == now - 5 + 86400);
    ask("alarm", json!({"off": true}));
    assert!(ask("alarm", json!({})).is_null());

    let r = d.join("mehrfach");
    std::fs::create_dir_all(&r).unwrap();
    for f in [
        "Sturmsee (Europe) (Disc 1).cue",
        "Sturmsee (Europe) (Disc 2).cue",
        "Sturmsee (Europe) (Disc 1).bin",
        "Sturmsee (USA) (Disc 1).cue",
        "Sturmsee (USA) (Disc 2).cue",
        "Kompass (Japan).chd",
    ] {
        std::fs::write(r.join(f), "x").unwrap()
    }
    std::fs::write(d.join("duckstation-qt.exe"), "x").unwrap();
    ask(
        "emulators_set",
        json!({"list": [{"system": "ps1", "exe": d.join("duckstation-qt.exe").display().to_string(), "dir": r.display().to_string(), "args": "{rom}"}]}),
    );
    let of = || e.ctx.db.entries().unwrap().into_iter().filter(|x| x.platform == "emulator").collect::<Vec<_>>();
    let s = of().into_iter().find(|x| x.title == "Sturmsee").unwrap();
    assert_eq!((of().len(), s.extra["editions"].clone(), s.extra["discs"].clone()), (2, json!(["europe", "usa"]), json!(2)));
    let list = |x: &leikora_core::model::Entry| std::fs::read_to_string(x.extra.s("/rom")).unwrap();
    assert!(s.extra.s("/rom").ends_with(".m3u") && list(&s).lines().count() == 2 && list(&s).contains("(Europe) (Disc 2)"));
    ask("rom_pick", json!({"id": s.id, "edition": "usa"}));
    let s = of().into_iter().find(|x| x.title == "Sturmsee").unwrap();
    assert!(list(&s).contains("(USA) (Disc 2)") && s.extra["edition"] == "usa");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn freunde_aller_plattformen() {
    use std::sync::atomic::Ordering::SeqCst;
    let d = folder("leikora-freunde");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    assert_eq!(ask("mates", json!({}))["from"], json!([]));
    for p in ["steam", "epic", "gog", "ea", "playstation"] {
        ask("login", json!({"platform": p}));
    }
    ask("login_code_poll", json!({"platform": "xbox", "device": "dev"}));
    e.ctx.db.set_secret("ubisoft", &json!({"ticket": "t", "session": "s", "user": "u1", "until": leikora_core::sys::now() + 9000})).unwrap();
    e.ctx.db.set_kv("connected_ubisoft", &true).unwrap();
    let of = |p: &str, fresh: bool| ask("mates", json!({"platform": p, "fresh": fresh}));
    let rows = |v: &Value| v.arr("/list").iter().map(|f| format!("{}|{}|{}", f.s("/name"), f.s("/state"), f.s("/game"))).collect::<Vec<_>>();
    for (p, want) in [
        ("steam", vec!["Mirko|offline|", "Jule_HH|online|Runen & Ruinen", "nachtfalter|online|Eigenes Spiel"]),
        ("xbox", vec!["Mirko#1204|online|Synthwave Racer - Nachtfahrt", "Fjordkatze|away|", "Tide 09|offline|"]),
        ("playstation", vec!["jule-hh|offline|", "Kapitaen_Tom|online|Moorgeister"]),
        ("epic", vec!["Leuchtturmwart|online|Runen & Ruinen", "Sandbank|away|", "Boje_7|offline|"]),
        ("gog", vec!["Hafenkind|online|", "Ebbe|offline|"]),
        ("ea", vec!["Salzwiese||", "Strandgut||"]),
        ("ubisoft", vec!["Deichgraf|away|", "Windstille|offline|"]),
    ] {
        let mut got = of(p, false);
        assert!(got["error"].is_null(), "{p}: {got}");
        assert_eq!(rows(&got), want, "{p}");
        got["at"] = json!(5);
        assert_ne!(of(p, false)["at"], got["at"]);
    }
    assert_eq!(ask("mates", json!({})).arr("/from").len(), 7);
    assert!(e.call("mates", json!({"platform": "nintendo"})).is_err());

    let back = |by: i64| {
        let mut v = e.ctx.db.cached("mates_xbox", i64::MAX).unwrap();
        v["at"] = json!(leikora_core::sys::now() - by);
        e.ctx.db.cache("mates_xbox", &v)
    };
    let news = || ask("notices", json!({})).as_array().unwrap().iter().filter(|n| n["kind"] == "mate").count();
    ask("mate_link", json!({"ids": ["steam:801", "xbox:71"], "on": true}));
    let v = ask("mate_watch", json!({"ids": ["steam:801", "xbox:71"], "on": true}));
    assert_eq!((v["links"].clone(), v["watch"].as_array().unwrap().len()), (json!([["steam:801", "xbox:71"]]), 2));
    mock::MATES.store(2, SeqCst);
    back(60);
    assert_eq!(rows(&of("xbox", false))[0], "Mirko#1204|offline|");
    assert_eq!(news(), 0);
    mock::MATES.store(0, SeqCst);
    back(60);
    of("xbox", false);
    assert_eq!(news(), 1, "kommt online");
    back(60);
    of("xbox", false);
    assert_eq!(news(), 1, "bleibt online");
    mock::MATES.store(1, SeqCst);
    back(60);
    let v = of("xbox", false);
    assert!(v["error"].is_string() && rows(&v) == ["Mirko#1204||", "Fjordkatze||", "Tide 09||"], "{v}");
    mock::MATES.store(0, SeqCst);
    back(60);
    assert!(of("xbox", false)["error"].is_string(), "nach einem Fehler erst später wieder");
    back(700);
    assert!(of("xbox", false)["error"].is_null());
    assert_eq!(news(), 1);
    assert_eq!(ask("mate_link", json!({"ids": ["xbox:71"], "on": false}))["links"], json!([]));
    assert!(e.call("mate_open", json!({"platform": "steam", "id": "1/../x"})).is_err());
    ask("logout", json!({"platform": "xbox"}));
    assert!(e.ctx.db.cached("mates_xbox", i64::MAX).is_none() && e.ctx.db.secret("xbox_session").is_none());
    assert_eq!(ask("mates", json!({})).arr("/from").len(), 6);
}

#[test]
fn steam_freunde_im_spiel() {
    use std::sync::atomic::Ordering::SeqCst;
    let _allein = mock::alone();
    let d = folder("leikora-imspiel");
    let (e, _) = mock::engine(&d);
    mock::MATES.store(4, SeqCst);
    e.call("login", json!({"platform": "steam"})).unwrap();
    let v = e.call("mates", json!({"platform": "steam", "fresh": true})).unwrap();
    mock::MATES.store(0, SeqCst);
    let rows: Vec<String> = v.arr("/list").iter().map(|f| format!("{}|{}|{}", f.s("/name"), f.s("/state"), f.s("/game"))).collect();
    assert_eq!(rows[..3], ["Deichkind|online|Runen & Ruinen", "Sandbank|online|Muschelsuche", "Dünengras|away|"]);
    assert_eq!(e.ctx.db.cached("mates_steam_how", 60).unwrap(), "Kontodaten 0, Übersicht 1, gesamt 2");
}

#[test]
fn steam_familie() {
    use std::sync::atomic::Ordering::SeqCst;
    let _allein = mock::alone();
    let d = folder("leikora-familie");
    let (e, _) = mock::engine(&d);
    let ask = |m: &str, a: Value| e.call(m, a).unwrap_or_else(|x| panic!("{m}: {x:#}"));
    let of = |k: &str| ask("library", json!({})).as_array().unwrap().iter().find(|g| g["key"] == k).cloned();
    let share = |n| {
        mock::FAMILY.store(n, SeqCst);
        ask("sync", json!({"platform": "steam"}))
    };
    ask("login", json!({"platform": "steam"}));
    share(0);
    let own = ask("library", json!({})).as_array().unwrap().len();
    assert!(of("gleis 9").is_none());
    let added = ask("activity", json!({})).arr("/added").len();
    share(1);
    let g = of("gleis 9").unwrap();
    let x = &g["entries"][0];
    assert_eq!((g["minutes"].as_u64(), g["last"].as_i64(), x["extra"]["family"].clone()), (Some(125), Some(1_780_000_000), json!(["Mirko"])));
    assert_eq!((x["installed"].clone(), x["extra"]["copies"].clone()), (json!(false), json!(1)));
    assert!(of("nordwind chroniken").unwrap()["entries"].as_array().unwrap().iter().all(|e| e["extra"]["family"].is_null()), "eigene Spiele bleiben eigene");
    assert!(of("kellerkinder").is_none() && of("kellerkinder editor").is_none(), "nur freigegebene Spiele");
    assert_eq!(ask("activity", json!({})).arr("/added").len(), added, "Geteiltes ist kein Neuzugang");
    assert_eq!(ask("state", json!({}))["family"]["people"], 3);
    assert_eq!((ask("family_now", json!({"id": "1012"})), ask("family_now", json!({"id": "1011"}))), (json!(["Jule_HH"]), json!([])));
    assert_eq!((ask("players", json!({"id": "1001"})), ask("players", json!({"id": "1012"}))), (json!(48213), Value::Null));
    let log = ask("activity", json!({})).arr("/log").len();
    share(3);
    assert_eq!(of("gleis 9").unwrap()["minutes"], 125, "ohne Spielzeiten von Steam bleiben die alten");
    share(1);
    assert_eq!(ask("activity", json!({})).arr("/log").len(), log, "und keine erfundene Sitzung");
    share(2);
    assert_eq!(of("gleis 9").unwrap()["minutes"], 125, "bei einer Störung bleibt der letzte Stand");
    assert!(ask("state", json!({}))["family"]["error"].is_string());
    share(1);
    ask("settings", json!({"set": {"family": false}}));
    share(1);
    assert!(of("gleis 9").is_none());
    assert!(ask("library", json!({})).as_array().unwrap().len() <= own);
    ask("settings", json!({"set": {"family": true}}));
    share(0);
    assert!(of("gleis 9").is_none(), "nach dem Austritt verschwinden sie");
    mock::FAMILY.store(0, SeqCst);
}

#[test]
fn leerlauf_und_plattformzeit() {
    let d = folder("leikora-leerlauf");
    let (e, _) = mock::engine(&d);
    let (db, t) = (&e.ctx.db, leikora_core::sys::now() - 9000);
    let id = db.add_session("gleis 9", "gog", t, 3600).unwrap();
    db.set_session(id, 3600, 1800).unwrap();
    db.add_play("gleis 9", "gog", t + 5400, 90).unwrap();
    let log = e.call("activity", json!({})).unwrap();
    assert_eq!(log.arr("/log").len(), 1, "Leerlauf taucht nicht als zweite Sitzung auf: {log}");
    let id = db.add_session("moor", "steam", t, 7200).unwrap();
    db.set_session(id, 7200, 0).unwrap();
    db.add_play("moor", "steam", t + 3600, 60).unwrap();
    db.add_play("moor", "steam", t + 7200, 60).unwrap();
    let log = e.call("activity", json!({})).unwrap();
    assert_eq!(log.arr("/log").iter().filter(|l| l[0] == "moor").count(), 1, "Abgleich mitten im Spiel zählt nicht doppelt: {log}");
    let now = leikora_core::sys::now();
    e.call("alarm", json!({"at": now + 600, "snooze": true})).unwrap();
    assert_eq!(e.call("alarm", json!({})).unwrap()["snooze"], now + 600);
    assert!(e.call("alarm", json!({"off": true})).unwrap().is_null(), "Ausschalten beendet auch die Verlängerung");
}

#[test]
fn steam_macht_pause() {
    use std::sync::atomic::Ordering::SeqCst;
    let _allein = mock::alone();
    let d = folder("leikora-pause");
    let (e, _host) = mock::engine(&d);
    let page = |f: Value, aged: bool| e.call("browse", json!({"shop": "steam", "filter": f, "aged": aged}));
    let asked = || mock::ASKED.swap(0, SeqCst);
    let first = page(json!({"sort": "pop"}), true).unwrap();
    page(json!({"sort": "price"}), true).unwrap();
    asked();
    e.call("browse", json!({"shop": "steam", "filter": {"sort": "price"}, "from": 48})).unwrap();
    assert_eq!(asked(), 0, "die sortierte Liste gilt für alle Seiten");

    e.ctx.db.age_cache(3600);
    let old = page(json!({"sort": "pop"}), true).unwrap();
    assert!(old["aged"] == true && old["items"] == first["items"] && asked() == 0, "Gemerktes sofort, ohne Anfrage");
    assert!(page(json!({"sort": "pop"}), false).unwrap()["aged"].is_null() && asked() > 0);
    assert!(page(json!({"sort": "pop"}), true).unwrap()["aged"].is_null());

    mock::JAM.store(true, SeqCst);
    e.ctx.db.age_cache(3600);
    let x = page(json!({"sort": "new"}), true);
    let n = asked();
    let y = page(json!({"sort": "rating"}), true);
    let kept = page(json!({"sort": "pop"}), false);
    let (m, pause) = (asked(), e.call("pause", json!({})).unwrap().as_u64().unwrap());
    mock::JAM.store(false, SeqCst);
    let (x, y) = (x.unwrap_err().to_string(), y.unwrap_err().to_string());
    assert!(x.contains("keine weiteren Anfragen") && x == y, "{x} / {y}");
    assert_eq!((n, m), (1, 0), "nach der Absage fragt Leikora nicht weiter");
    assert_eq!(kept.unwrap()["items"], first["items"], "Gemerktes hilft über die Pause");
    assert!((50..=60).contains(&pause), "{pause}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn autostart_bleibt_nach_neuinstallation() {
    let _allein = mock::alone();
    let d = folder("leikora-autostart");
    let (e, _host) = mock::engine(&d);
    let set = |on: bool| e.call("autostart", json!({"on": on})).unwrap();
    let after_setup = || {
        leikora_core::sys::set_autostart(false).unwrap();
        e.keep_autostart();
        e.call("autostart", json!({})).unwrap()
    };
    assert_eq!(after_setup(), json!(false), "ungefragt schaltet sich nichts ein");
    set(true);
    assert_eq!(after_setup(), json!(true), "der Installer hat den Eintrag gelöscht");
    set(false);
    assert_eq!(after_setup(), json!(false), "aus bleibt aus");
    leikora_core::sys::set_autostart(true).unwrap();
    e.keep_autostart();
    assert_eq!(after_setup(), json!(true), "ein Eintrag von früher wird übernommen");
    set(false);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sitzungen_aus_dem_steam_protokoll() {
    let _allein = mock::alone();
    let d = folder("leikora-protokoll");
    let (e, _) = mock::engine(&d);
    let now = leikora_core::sys::now();
    let base = (now / 86400 - 20) * 86400 + 36000;
    let at = |t: i64| {
        let ((y, m, d), s) = (leikora_core::sys::date(t / 86400), t % 86400);
        format!("[{y}-{m:02}-{d:02} {:02}:{:02}:{:02}]", s / 3600, s / 60 % 60, s % 60)
    };
    let run =
        |app: &str, a: i64, b: i64| format!("{} AppID {app} adding PID 5 as a tracked process \"x\"\r\n{} Remove {app} from running list\r\n", at(a), at(b));
    let logs = mock::steam_dir(&d).join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let put = |f: &str, t: &str| std::fs::write(logs.join(f), t).unwrap();
    let list = || {
        let l = e.ctx.db.sessions().unwrap();
        l.into_iter().map(|s| (s.key, s.start - base, s.secs, s.src)).collect::<Vec<_>>()
    };
    let steam = |l: &[(&str, i64, i64)]| l.iter().map(|x| (x.0.to_string(), x.1, x.2, "steam".to_string())).collect::<Vec<_>>();
    let day = 86400;
    let content = format!(
        "{} AppID 1001 state changed : Fully Installed,App Running,\n{} AppID 1001 state changed : Fully Installed,\n{} AppID 1001 state changed : Fully Installed,App Running,\n{} AppID 1001 state changed : Fully Installed,\n",
        at(base), at(base + 3600), at(base + day), at(base + day + 1800)
    );
    put("content_log.txt", &content);
    let mut text =
        run("1001", base + day, base + day + 1800) + &run("1004", base + 2 * day, base + 2 * day + 7200) + &run("555", base + 3 * day, base + 3 * day + 600);
    put("gameprocess_log.txt", &text);
    e.call("sync", json!({"platform": "steam"})).unwrap();
    let (nord, synth) = ("nordwind chroniken", "synthwave racer");
    let first = steam(&[(nord, 0, 3600), (nord, day, 1800), (synth, 2 * day, 7200)]);
    assert_eq!(list(), first);
    e.look_back();
    e.call("sync", json!({"platform": "steam"})).unwrap();
    assert_eq!(list(), first, "nichts wird ein zweites Mal eingelesen");
    let l = e.call("library", json!({})).unwrap();
    assert!(game(&l, nord)["timed"].is_null(), "nachgetragen ist nicht selbst gemessen");
    assert_eq!(e.call("history", json!({})).unwrap(), json!({"n": 3, "from": base}));

    let own = e.ctx.db.add_session(nord, "steam", base + 4 * day + 5, 3000).unwrap();
    e.ctx.db.set_session(own, 3000, 500).unwrap();
    let own = |k: &str, a: i64, s: i64| (k.to_string(), a, s, String::new());
    text += &(run("1001", base + 4 * day, base + 4 * day + 3900) + &run("1004", base + 5 * day, base + 5 * day + 1200) + &run("1001", now - 4000, now - 30));
    put("gameprocess_log.txt", &text);
    e.look_back();
    let mut second = first.clone();
    second.extend([own(nord, 4 * day + 5, 3000), steam(&[(synth, 5 * day, 1200)]).remove(0)]);
    assert_eq!(list(), second, "selbst Gemessenes zählt nicht doppelt, gerade Beendetes wartet");
    e.ctx.db.set_kv("track_since", &base).unwrap();
    e.ctx.db.add_play(synth, "steam", base + 5 * day + 1300, 20).unwrap();
    let a = e.call("activity", json!({})).unwrap();
    assert_eq!(a.arr("/log").iter().filter(|x| x[0] == synth).count(), 2, "Abgleich und Protokoll zählen nur einmal: {a}");

    e.call("settings", json!({"set": {"steam_log": false}})).unwrap();
    e.look_back();
    assert_eq!(list(), [own(nord, 4 * day + 5, 3000)]);
    let users = mock::steam_dir(&d).join("config");
    std::fs::create_dir_all(&users).unwrap();
    std::fs::write(users.join("loginusers.vdf"), "\"users\" { \"76561197960265733\" { \"MostRecent\" \"1\" } \"76561197960265734\" { \"MostRecent\" \"0\" } }")
        .unwrap();
    let on = |t: i64, id: u32| format!("{} [Logging On, 4, 3] [U:1:{id}] RecvMsgClientLogOnResponse() : [U:1:{id}] 'OK'\n", at(t));
    put("connection_log.txt", &(on(base, 6) + &on(base + 2 * day, 5) + &on(base + 5 * day - 60, 6)));
    e.ctx.db.del("secrets", "steam").unwrap();
    e.call("settings", json!({"set": {"steam_log": true}})).unwrap();
    e.look_back();
    assert_eq!(list(), [steam(&[(synth, 2 * day, 7200)]).remove(0), own(nord, 4 * day + 5, 3000)], "Sitzungen anderer Steam-Konten bleiben draußen");
}

#[test]
fn nintendo_nennt_die_letzten_tage() {
    let _allein = mock::alone();
    let (e, _) = mock::engine(&folder("leikora-nintendotage"));
    e.call("login", json!({"platform": "nintendo"})).unwrap();
    for _ in 0..2 {
        e.call("sync", json!({"platform": "nintendo"})).unwrap();
    }
    let l: Vec<_> = e.ctx.db.sessions().unwrap().into_iter().map(|s| (s.key, s.secs, s.src)).collect();
    assert_eq!(l, [("inselleben".to_string(), 4800, "nintendo".to_string())], "jeder Tag steht nur einmal da");
    assert_eq!(e.call("activity", json!({})).unwrap()["log"][0][4], 3);
}

#[test]
fn hintergrundbilder() {
    let _allein = mock::alone();
    let (e, _) = mock::engine(&folder("leikora-hintergrund"));
    let ask = |steam: &str, title: &str| e.call("heroes", json!({"steam": steam, "title": title})).unwrap();
    let l = ask("1009", "Moorgeister");
    assert!(l[0].as_str().unwrap().contains("1009/library_hero.jpg") && l[1].as_str().unwrap().ends_with("1009/ss_1.jpg"));
    assert!(ask("", "VALORANT").as_array().unwrap().iter().all(|u| u.as_str().unwrap().starts_with("https://")));
    assert_eq!(ask("", "Gibt es nicht 77"), json!([]));
    let small = |a: Value| e.call("picture", a).unwrap();
    assert!(small(json!({"title": "Moorgeister"}))[0].as_str().unwrap().contains("1009/header.jpg?t=1"), "die Nummer findet sich über den Titel");
    assert_eq!(small(json!({"title": "Gibt es nicht 77"})), json!([]));
}
#[test]
fn bibliothek_nur_bei_aenderung() {
    let _allein = mock::alone();
    let (e, _) = mock::engine(&folder("leikora-stand"));
    e.call("sync", json!({"platform": "steam"})).unwrap();
    let ask = |have: i64| e.call("library", json!({ "have": have })).unwrap();
    let all = ask(-1);
    let (rev, n) = (all["rev"].as_i64().unwrap(), all["list"].as_array().unwrap().len());
    assert!(n > 0 && e.call("library", json!({})).unwrap() == all["list"]);
    e.ctx.db.set_kv("egal", &1).unwrap();
    assert_eq!(ask(rev), json!({ "rev": rev }), "fremde Einträge ändern die Bibliothek nicht");
    e.call("meta", json!({"key": all["list"][0]["key"], "set": {"rating": 3}})).unwrap();
    let new = ask(rev);
    assert!(new["rev"] != all["rev"] && new["list"][0]["rating"] == 3);
}
#[test]
fn battlenet_meldet_ab_ohne_fehler() {
    let _allein = mock::alone();
    let d = folder("leikora-battlenet");
    let sync = |e: &std::sync::Arc<Engine>| {
        e.call("sync", json!({"platform": "battlenet"})).unwrap();
        let p = e.call("state", json!({})).unwrap();
        let p = p["platforms"].as_array().unwrap().iter().find(|p| p["id"] == "battlenet").unwrap().clone();
        (p["status"]["error"].clone(), p["status"]["out"].clone(), p["count"].as_u64().unwrap())
    };
    let n = {
        let (e, _) = mock::engine(&d);
        e.call("login", json!({"platform": "battlenet"})).unwrap();
        let (err, out, n) = sync(&e);
        assert!(err.is_null() && out.is_null() && n >= 3);
        n
    };
    let host = std::sync::Arc::new(mock::TestHost::default());
    let e = Engine::new(d.join("daten"), host.clone(), Some(mock::upstream())).unwrap();
    *host.bad.lock().unwrap() = true;
    let (err, out, m) = sync(&e);
    assert!(err.is_null(), "abgemeldet ist kein Fehler: {err}");
    assert!(out.as_i64().unwrap() > 0 && m == n);
    let asked = *host.silent.lock().unwrap();
    e.sync("battlenet").unwrap();
    assert_eq!(*host.silent.lock().unwrap(), asked, "im Hintergrund wird nicht ständig neu versucht");
    *host.bad.lock().unwrap() = false;
    e.call("login", json!({"platform": "battlenet"})).unwrap();
    assert!(sync(&e).1.is_null(), "nach dem Anmelden ist sofort alles wieder gut");
}
