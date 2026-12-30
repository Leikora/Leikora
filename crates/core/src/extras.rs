use crate::{
    http::{json, J},
    model::{norm, Entry},
    platforms::{self, Ctx},
    steam_api, store,
    sys::{self, Hive},
};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub fn hardware() -> Value {
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut gpu: Vec<Value> = sys::reg_keys(Hive::Hklm, class)
        .iter()
        .filter(|k| k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|k| {
            let p = format!(r"{class}\{k}");
            let name = sys::reg_str(Hive::Hklm, &p, "DriverDesc")?;
            if ["basic", "virtual", "remote", "parsec", "meta ", "idd"].iter().any(|w| name.to_lowercase().contains(w)) {
                return None;
            }
            Some(json!({"name": name, "vram": sys::reg_str(Hive::Hklm, &p, "HardwareInformation.qwMemorySize").and_then(|v| v.parse::<u64>().ok())}))
        })
        .collect();
    gpu.sort_by_key(|g| std::cmp::Reverse(g["vram"].as_u64().unwrap_or(0)));
    gpu.dedup_by_key(|g| g.s("/name"));
    json!({"gpu": gpu, "cpu": sys::reg_str(Hive::Hklm, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").map(|s| s.trim().to_string()),
        "threads": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0), "ram": sys::memory(), "drives": sys::disk_space()})
}

pub fn artwork(ctx: &Ctx, title: &str, steam: &str, kind: &str) -> Result<Value> {
    store::cached(ctx, &format!("art_{kind}_{}", norm(title)), 86400, || {
        let (hero, k) = (kind == "hero", norm(title));
        let hits = store::search(ctx, title)?;
        let hits: Vec<&Value> = hits.as_array().into_iter().flatten().take(12).collect();
        let mut ids: Vec<String> = hits.iter().map(|h| h.s("/steam")).collect();
        if let Some(id) = store::steam_id(ctx, title) {
            ids.insert(0, id)
        }
        ids.insert(0, steam.into());
        let mut seen = std::collections::HashSet::new();
        ids.retain(|i| !i.is_empty() && seen.insert(i.clone()));
        let mut items = steam_api::items(ctx, &ids, json!({"include_assets": true, "include_screenshots": true}))?;
        items.sort_by_key(|i| ids.iter().position(|x| *x == i.s("/appid")));
        let mut out = vec![];
        for i in &items {
            let mut add = |name: &str| {
                if let Some(small) = steam_api::asset(i, name) {
                    out.push(json!({"url": steam_api::asset(i, &format!("{name}_2x")).unwrap_or(small.clone()), "thumb": small, "by": i["name"]}))
                }
            };
            if !hero {
                add("library_capsule");
                add("hero_capsule");
                continue;
            }
            add("library_hero");
            if norm(&i.s("/name")) == k || i.s("/appid") == steam {
                for s in i.arr("/screenshots/all_ages_screenshots").iter().take(16) {
                    out.push(json!({"url": steam_api::file(&s.s("/filename")), "by": i["name"]}))
                }
            }
        }
        for h in hits.iter().filter(|h| h.s("/steam").is_empty() && h["image"].is_string()) {
            out.push(json!({"url": h["image"], "by": h["title"]}))
        }
        if out.len() < 4 {
            if let Some(g) = crate::gamesdb::find(ctx, title).ok().flatten() {
                let l = if hero { std::iter::once(&g["background"]).chain(g.arr("/shots").iter().map(|s| &s["full"])).collect() } else { vec![&g["cover"]] };
                out.extend(l.into_iter().filter(|u| u.is_string()).map(|u| json!({"url": u, "by": crate::gamesdb::NAME})))
            }
        }
        Ok(json!(out))
    })
}

const PICS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
fn is_pic(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| PICS.contains(&e.to_lowercase().as_str()))
}
fn pics(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        if p.is_dir() {
            if depth > 0 && f.file_name() != "thumbnails" {
                pics(&p, depth - 1, out)
            }
        } else if is_pic(&p) {
            out.push(p)
        }
        if out.len() > 4000 {
            return;
        }
    }
}

fn shot_dirs(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().is_dir()) {
        let n = f.file_name().to_string_lossy().to_lowercase();
        if ["screenshots", "screenshot", "photos", "photomode"].contains(&n.as_str()) {
            out.push(f.path())
        } else if depth > 0 {
            shot_dirs(&f.path(), depth - 1, out)
        }
    }
}

fn named_like(title: &str, name: &str) -> bool {
    let marks = |s: &str| s.chars().filter(|c| "+#".contains(*c)).collect::<String>();
    marks(title) == marks(name)
}

pub fn shots(ctx: &Ctx) -> Result<Vec<(String, PathBuf, i64)>> {
    let es = ctx.db.entries()?;
    let steam: HashMap<&str, String> = es.iter().filter(|e| e.platform == "steam").map(|e| (e.id.as_str(), norm(&e.title))).collect();
    let mut out: Vec<(String, PathBuf)> = vec![];
    let add = |k: &str, l: Vec<PathBuf>, out: &mut Vec<(String, PathBuf)>| out.extend(l.into_iter().map(|p| (k.to_string(), p)));
    for u in platforms::steam_root().map(|r| r.join("userdata")).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        for a in std::fs::read_dir(u.path().join("760/remote")).into_iter().flatten().flatten() {
            let Some(k) = steam.get(a.file_name().to_string_lossy().as_ref()) else { continue };
            let mut l = vec![];
            pics(&a.path().join("screenshots"), 0, &mut l);
            add(k, l, &mut out);
        }
    }
    let mut keys: Vec<(String, &str)> = es.iter().map(|e| (norm(&e.title), e.title.as_str())).collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.0.len()));
    keys.dedup();
    let shell = |name: &str, or: &str| {
        sys::reg_str(Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name)
            .map(PathBuf::from)
            .or_else(|| sys::env_dir("USERPROFILE").map(|p| p.join(or)))
    };
    let (videos, pictures) = (shell("My Video", "Videos"), shell("My Pictures", "Pictures"));
    if let Some(d) = &videos {
        let mut l = vec![];
        pics(&d.join("Captures"), 0, &mut l);
        for p in l {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let n = norm(&name);
            if let Some((k, _)) = keys.iter().find(|(k, t)| k.len() > 2 && n.starts_with(k.as_str()) && n[k.len()..].starts_with(' ') && named_like(t, &name)) {
                out.push((k.clone(), p))
            }
        }
    }
    for d in [&videos, &pictures].into_iter().flatten() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|f| f.path().is_dir()) {
            let name = f.file_name().to_string_lossy().into_owned();
            let n = norm(&name);
            if keys.iter().any(|(k, t)| *k == n && named_like(t, &name)) {
                let mut l = vec![];
                pics(&f.path(), 1, &mut l);
                add(&n, l, &mut out);
            }
        }
    }
    for e in es.iter().filter(|e| e.installed) {
        if let Some(d) = e.install_dir.as_ref().filter(|_| !shared(e, &es)) {
            let mut ds = vec![];
            shot_dirs(Path::new(d), 3, &mut ds);
            for x in ds {
                let mut l = vec![];
                pics(&x, 1, &mut l);
                add(&norm(&e.title), l, &mut out);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<_> = out
        .into_iter()
        .filter(|x| seen.insert(x.1.clone()))
        .filter_map(|(k, p)| {
            let t = std::fs::metadata(&p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
            Some((k, p, t))
        })
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.2));
    Ok(out)
}

pub fn shared(e: &Entry, all: &[Entry]) -> bool {
    let Some(d) = e.install_dir.as_deref().filter(|_| e.platform == "manual") else { return false };
    let me = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    d.trim_end_matches(['\\', '/']).len() < 3 || sys::under(&me, d) || all.iter().filter_map(|o| o.install_dir.as_deref()).any(|o| sys::under(o, d))
}

pub fn mod_dirs(ctx: &Ctx, key: &str) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    for e in ctx.db.entries()?.iter().filter(|e| norm(&e.title) == key && e.installed) {
        let Some(d) = e.install_dir.as_ref().map(PathBuf::from) else { continue };
        for n in [
            "Mods",
            "mods",
            "Mod",
            "BepInEx/plugins",
            "MelonLoader/Mods",
            "archive/pc/mod",
            "bin/x64/plugins/cyber_engine_tweaks/mods",
            "ue4ss/Mods",
            "nativePC",
            "Data/Mods",
            "game/mods",
            "Game/Mods",
        ] {
            let p = d.join(n);
            if p.is_dir() {
                out.push(p)
            }
        }
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            for n in ["~mods", "Mods", "LogicMods"] {
                let p = f.path().join("Content/Paks").join(n);
                if p.is_dir() {
                    out.push(p)
                }
            }
        }
        if e.platform == "steam" {
            if let Some(p) = d.parent().and_then(Path::parent).map(|p| p.join("workshop/content").join(&e.id)).filter(|p| p.is_dir()) {
                out.push(p)
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.display().to_string().to_lowercase()));
    Ok(out)
}
pub fn mods(ctx: &Ctx, key: &str, title: &str, steam: &str) -> Result<Value> {
    let clean = title.replace(['™', '®', '©'], "");
    let nexus = store::cached(ctx, &format!("nexus_{key}"), 14 * 86400, || {
        let q = json!({
            "query": "query($n:String!){games(filter:{name:[{value:$n,op:EQUALS}]},count:3){nodes{name domainName modCount}}}", "variables": {"n": clean.trim()}
        });
        let v = json(
            ctx.http
                .post("https://api.nexusmods.com/v2/graphql")
                .header("Application-Name", crate::APP_NAME)
                .header("Application-Version", env!("CARGO_PKG_VERSION"))
                .json(&q),
        )?;
        Ok(v.arr("/data/games/nodes").iter().find(|g| norm(&g.s("/name")) == key).cloned().unwrap_or(Value::Null))
    })
    .unwrap_or_default();
    let workshop = !steam.is_empty() && store::steam_app(ctx, steam).is_ok_and(|a| a.arr("/categories").iter().any(|c| c["id"] == 30));
    let folders: Vec<Value> = mod_dirs(ctx, key)?.iter().map(|p| json!({
        "name": p.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"),
        "workshop": p.display().to_string().replace('\\', "/").contains("/workshop/content/"), "count": std::fs::read_dir(p).map(|d| d.count()).unwrap_or(0)
    })).collect();
    Ok(json!({"nexus": nexus, "workshop": workshop, "folders": folders}))
}

pub fn is_patch(n: &Value) -> bool {
    let t = n.s("/title").to_lowercase();
    let version = |w: &str| {
        let w = w.trim_start_matches('v');
        w.contains('.') && w.starts_with(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
    };
    n.arr("/tags").iter().any(|x| x == "patchnotes")
        || ["patch", "update", "hotfix", "changelog", "release notes", "bugfix", "aktualisierung"].iter().any(|w| t.contains(w))
        || t.split_whitespace().any(version)
}
pub fn news(ctx: &Ctx, games: &[(String, String, String)]) -> Result<Value> {
    let part = games.len().div_ceil(6).max(1);
    let since = sys::now() - 180 * 86400;
    let mut all: Vec<Value> = std::thread::scope(|t| {
        let h: Vec<_> = games.chunks(part).map(|c| t.spawn(move || c.iter().flat_map(|(key, title, id)| {
            let v = store::cached(
                ctx, &format!("news_{id}"), 3 * 3600,
                || json(ctx.http.get(&format!("https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={id}&count=8&maxlength=420&feeds=steam_community_announcements")))
            ).unwrap_or_default();
            v.arr("/appnews/newsitems").iter().filter(|n| n["date"].as_i64() > Some(since)).map(|n| {
                json!({"key": key, "game": title, "title": n["title"], "text": n["contents"], "at": n["date"], "url": n["url"], "patch": is_patch(n)})
            }).collect::<Vec<_>>()
        }).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    all.sort_by_key(|n| std::cmp::Reverse(n["at"].as_i64()));
    all.truncate(150);
    Ok(json!(all))
}

fn price_of(i: &Value) -> (Option<f64>, Option<f64>) {
    let c = |k: &str| i.s(&format!("/best_purchase_option/{k}")).parse::<f64>().ok().map(|x| x / 100.0);
    let p = if i["is_free"] == true { Some(0.0) } else { c("final_price_in_cents") };
    (p, c("original_price_in_cents").or(p))
}

pub fn bundle(ctx: &Ctx, text: &str) -> Result<Value> {
    let cur = ctx.cash("steam");
    if let Some(u) = text.split_whitespace().find(|w| w.contains("store.steampowered.com/")) {
        let p: Vec<&str> = u.split(['/', '?']).collect();
        let at = |k: &str| p.iter().position(|x| *x == k).and_then(|i| p.get(i + 1)).and_then(|s| s.parse::<u64>().ok());
        let id = match (at("bundle"), at("sub")) {
            (Some(b), _) => json!({"bundleid": b}),
            (_, Some(s)) => json!({"packageid": s}),
            _ => bail!("Das ist kein Bundle. Die Adresse enthält /bundle/ oder /sub/."),
        };
        let v = steam_api::ask(
            ctx,
            "IStoreBrowseService/GetItems",
            json!({
                "ids": [id], "context": {"language": "english", "country_code": ctx.region().0},
                "data_request": {"include_included_items": true, "include_assets": true}
            }),
        )?;
        let b = v.at("/store_items/0");
        if b["name"].is_null() {
            bail!("Steam kennt dieses Bundle nicht (mehr)")
        }
        let items: Vec<Value> = b
            .arr("/included_items/included_apps")
            .iter()
            .map(|i| {
                let (p, r) = price_of(i);
                json!({"title": i["name"], "steam": i.s("/appid"), "price": p, "regular": r, "currency": cur})
            })
            .collect();
        return Ok(json!({"name": b["name"], "price": price_of(b).0, "currency": cur, "items": items}));
    }
    let mut seen = std::collections::HashSet::new();
    let lines: Vec<String> =
        text.lines().map(clean_line).filter(|l| l.chars().filter(|c| c.is_alphanumeric()).count() > 1 && seen.insert(norm(l))).take(60).collect();
    if lines.is_empty() {
        bail!("Füge die Adresse eines Steam-Bundles oder die Titel ein, einen je Zeile")
    }
    let part = lines.len().div_ceil(5).max(1);
    let items: Vec<Value> = std::thread::scope(|t| {
        let h: Vec<_> =
            lines
                .chunks(part)
                .map(|c| {
                    t.spawn(move || {
                        c.iter().map(|l| {
            let k = norm(l);
            let f = store::cached(ctx, &format!("find_{k}_{}", ctx.region().0), 6 * 3600, || Ok(json!(store::steam_search(ctx, l)?))).unwrap_or_default();
            let f = f.as_array().cloned().unwrap_or_default();
            match f.iter().find(|h| norm(&h.s("/title")) == k).or_else(|| f.iter().find(|h| norm(&h.s("/title")).starts_with(&k))) {
                Some(h) => json!({"title": h["title"], "steam": h["steam"], "price": h["price"], "regular": h["regular"], "currency": h["currency"]}),
                None => json!({"title": l, "price": null}),
            }
        }).collect::<Vec<_>>()
                    })
                })
                .collect();
        h.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    Ok(json!({"name": null, "price": null, "currency": cur, "items": items}))
}

fn clean_line(l: &str) -> String {
    let l = l.trim().trim_start_matches(['-', '*', '•', '·', '–', '—', '+']).trim();
    let l = match l.split_once(['.', ')']) {
        Some((n, r)) if !n.is_empty() && n.len() < 3 && n.chars().all(|c| c.is_ascii_digit()) && r.starts_with(' ') => r.trim(),
        _ => l,
    };
    let mut w: Vec<&str> = l.split_whitespace().collect();
    while w.len() > 1 && {
        let x = w[w.len() - 1];
        let d = x.trim_matches(['€', '$', '£', '(', ')', '-', '%']);
        x != d && !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
            || ["€", "$", "–", "-"].contains(&x)
            || (x.contains(',') && x.chars().all(|c| c.is_ascii_digit() || c == ','))
    } {
        w.pop();
    }
    w.join(" ")
}
#[test]
fn zeilen() {
    for (a, b) in [
        ("• Hades 24,99 €", "Hades"),
        ("1. Portal 2", "Portal 2"),
        ("- Celeste (19,99€)", "Celeste"),
        ("Cyberpunk 2077", "Cyberpunk 2077"),
        ("7 Days to Die", "7 Days to Die"),
    ] {
        assert_eq!(clean_line(a), b)
    }
}

pub fn similar(ctx: &Ctx, tags: &[u64], not: &str) -> Result<Value> {
    if tags.is_empty() {
        return Ok(json!([]));
    }
    let mut out: Vec<Value> = vec![];
    for n in [3usize, 2, 1] {
        let t: Vec<u64> = tags.iter().take(n).copied().collect();
        if t.len() < n && n > 1 {
            continue;
        }
        let name = t.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("_");
        let v = store::cached(ctx, &format!("alike_{name}_{}", ctx.region().0), 3 * 86400, || {
            let must: Vec<Value> = t.iter().map(|x| json!({"tagids": [x.to_string()]})).collect();
            let v = steam_api::query(
                ctx,
                json!({
                    "start": 0, "count": 40, "sort": 10, "filters": {"released_only": true, "type_filters": {"include_games": true}, "tagids_must_match": must}
                }),
                json!({"include_assets": true}),
            )?;
            Ok(json!(v.arr("/store_items").iter().filter_map(|i| platforms::steam_item(ctx, i)).collect::<Vec<_>>()))
        })?;
        for i in v.as_array().into_iter().flatten() {
            if i.s("/steam") != not && !out.iter().any(|o| o["steam"] == i["steam"]) {
                out.push(i.clone())
            }
        }
        if out.len() >= 14 {
            break;
        }
    }
    let ids: Vec<String> = out.iter().map(|i| i.s("/steam")).collect();
    let t = store::tags_of(ctx, &ids);
    for i in &mut out {
        let k = i.s("/steam");
        i["t"] = t[&k].clone()
    }
    Ok(json!(out))
}

pub fn prepare(ctx: &Ctx, p: &Value, dir: &str) -> Result<Vec<String>> {
    let mut back =
        ctx.db.kv::<Value>("prep_back").filter(|b| b["close"].is_array()).unwrap_or(json!({"close": [], "dirs": [], "display": null, "volume": null}));
    let mut notes = vec![];
    for a in p.arr("/apps") {
        let path = a.s("/path");
        if path.is_empty() {
            continue;
        }
        let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        if exe.to_lowercase().ends_with(".exe") && sys::is_running(&[&exe]) {
            continue;
        }
        match sys::run(&path, &platforms::split_args(&a.s("/args")), None) {
            Ok(()) => {
                if a["close"] != false && exe.to_lowercase().ends_with(".exe") {
                    back["close"].as_array_mut().unwrap().push(json!(exe))
                }
            }
            Err(e) => notes.push(e.to_string()),
        }
    }
    if !dir.is_empty() {
        if let Some(d) = p["display"].as_str().filter(|d| !d.is_empty()) {
            match sys::set_display(d) {
                Ok(old) if back["display"].is_null() => back["display"] = json!(old),
                Ok(_) => {}
                Err(e) => notes.push(e.to_string()),
            }
        }
        if let Some(v) = p["volume"].as_f64() {
            match sys::set_volume(v as f32 / 100.0) {
                Ok(old) if back["volume"].is_null() => back["volume"] = json!(old),
                Ok(_) => {}
                Err(e) => notes.push(e.to_string()),
            }
        }
        if let Some(l) = back["dirs"].as_array_mut() {
            l.push(json!(dir))
        }
        ctx.db.set_kv("prep_back", &back)?;
    }
    Ok(notes)
}
pub fn still_on(ctx: &Ctx) -> bool {
    let b: Value = ctx.db.kv("prep_back").unwrap_or_default();
    let dirs: Vec<&str> = b.arr("/dirs").iter().filter_map(Value::as_str).collect();
    !dirs.is_empty() && sys::processes(true).iter().filter_map(|p| p.2.as_deref()).any(|x| dirs.iter().any(|d| sys::under(x, d) || x.eq_ignore_ascii_case(d)))
}
pub fn restore(ctx: &Ctx) {
    let Some(b) = ctx.db.kv::<Value>("prep_back").filter(|b| b.is_object()) else { return };
    let _ = ctx.db.set_kv("prep_back", &Value::Null);
    if let Some(d) = b["display"].as_str() {
        let _ = sys::set_display(d);
    }
    if let Some(v) = b["volume"].as_f64() {
        let _ = sys::set_volume(v as f32);
    }
    let l = b.arr("/close");
    let names: Vec<&str> = l.iter().filter_map(|x| x.as_str()).collect();
    if !names.is_empty() {
        sys::ask_close(&names)
    }
}

pub fn steam_of(ctx: &Ctx, key: &str, es: &[Entry]) -> Option<String> {
    es.iter()
        .find(|e| e.platform == "steam" && norm(&e.title) == key)
        .map(|e| e.id.clone())
        .or_else(|| ctx.db.meta(key).ok()?["sid"].as_str().filter(|s| !s.is_empty()).map(str::to_string))
}

#[test]
fn bilderordner() {
    assert!(!named_like("Desktop+", "Desktop") && named_like("Desktop+", "desktop+"));
    assert!(named_like("Anno 1800: Gold™", "Anno 1800 - Gold"));
}
