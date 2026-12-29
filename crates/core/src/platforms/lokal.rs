use super::*;
use crate::{http::J, sys::*};
use serde_json::json;
use std::path::{Path, PathBuf};

fn file(p: &Path) -> Option<Value> {
    serde_json::from_str(&read_lossy(p)?).ok()
}
fn found(p: &str, id: String, title: String, dir: Option<String>) -> Entry {
    Entry { platform: p.into(), id, title, owned: true, installed: true, install_dir: dir, ..Default::default() }
}
fn slash(p: &str) -> String {
    p.replace('/', "\\")
}
fn exe(path: String, args: &[String], cwd: Option<String>) -> Launch {
    Launch::Exe { path, args: args.to_vec(), cwd }
}

pub struct Riot;
const RIOT: &[(&str, &str)] = &[("league_of_legends", "League of Legends"), ("valorant", "VALORANT"), ("bacon", "Legends of Runeterra"), ("lion", "2XKO")];
fn riot() -> Option<PathBuf> {
    Some(env_dir("ProgramData")?.join("Riot Games"))
}
fn riot_client() -> Option<String> {
    let v = file(&riot()?.join("RiotClientInstalls.json"))?;
    ["/rc_live", "/rc_default"].iter().map(|k| v.s(k)).find(|s| !s.is_empty()).map(|s| slash(&s))
}
impl Connector for Riot {
    fn info(&self) -> PlatformInfo {
        info("riot", "Riot Games", "#eb0029", false, "Alle Spiele sind kostenlos, ein Konto braucht Leikora dafür nicht")
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "riotclient", processes: &["RiotClientServices.exe"], settle: 5 })
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let (Some(root), Some(client)) = (riot(), riot_client()) else { return Ok(vec![]) };
        let mut out = vec![];
        for d in std::fs::read_dir(root.join("Metadata")).into_iter().flatten().flatten() {
            let n = d.file_name().to_string_lossy().to_string();
            let Some((product, line)) = n.split_once('.').map(|(a, b)| (a.to_lowercase(), b.to_string())) else { continue };
            let Some(y) = read_lossy(&d.path().join(format!("{n}.product_settings.yaml")))
                .and_then(|t| yaml_rust2::YamlLoader::load_from_str(&t).ok())
                .and_then(|v| v.into_iter().next())
            else {
                continue;
            };
            let Some(dir) = y["product_install_full_path"].as_str().map(slash).filter(|s| !s.is_empty()) else { continue };
            let title = RIOT
                .iter()
                .find(|x| x.0 == product)
                .map(|x| x.1.to_string())
                .or_else(|| y["shortcut_name"].as_str().map(|s| s.trim_end_matches(".lnk").to_string()))
                .unwrap_or(product.clone());
            out.push(Entry {
                extra: json!({"client": client, "line": line}),
                ..found("riot", product, if line == "live" { title } else { format!("{title} ({line})") }, Some(dir))
            });
        }
        Ok(out)
    }
    fn owned(&self, _: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(client) = riot_client() else { return Ok(None) };
        let game =
            |g: &(&str, &str)| Entry { installed: false, extra: json!({"client": client, "line": "live"}), ..found("riot", g.0.into(), g.1.into(), None) };
        Ok(Some(RIOT.iter().map(game).collect()))
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let what = match a {
            Action::Play | Action::Install => "launch",
            Action::Uninstall => "uninstall",
            Action::Store => return Ok(Launch::uri("https://www.riotgames.com/de")),
        };
        Ok(exe(e.extra.s("/client"), &[format!("--{what}-product={}", e.id), format!("--{what}-patchline={}", e.extra.s("/line"))], None))
    }
}

pub struct Hoyo;
const HOYO: &[(&str, &str)] = &[("hk4e", "Genshin Impact"), ("hkrpg", "Honkai: Star Rail"), ("nap", "Zenless Zone Zero"), ("bh3", "Honkai Impact 3rd")];
const HYP: &str = r"Software\Cognosphere\HYP";
impl Connector for Hoyo {
    fn info(&self) -> PlatformInfo {
        info("hoyoplay", "HoYoPlay", "#5a7bff", false, "Nur installierte Spiele")
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        let launcher = uninstall_entries()
            .into_iter()
            .filter(|x| x.2.starts_with("HYP_"))
            .find_map(|(h, k, _)| reg_str(h, &k, "InstallPath").or_else(|| reg_str(h, &k, "InstallLocation")))
            .map(|d| format!("{}\\launcher.exe", d.trim_end_matches('\\')));
        for v in reg_keys(Hive::Hkcu, HYP) {
            for biz in reg_keys(Hive::Hkcu, &format!("{HYP}\\{v}")) {
                let k = format!("{HYP}\\{v}\\{biz}");
                let Some(dir) = reg_str(Hive::Hkcu, &k, "GameInstallPath").filter(|d| !d.is_empty()) else { continue };
                let Some(t) = HOYO.iter().find(|x| biz.split('_').next() == Some(x.0)) else { continue };
                if out.iter().any(|e| e.id == biz) {
                    continue;
                }
                let prog = reg_str(Hive::Hkcu, &k, "GameExeName").or_else(|| {
                    std::fs::read_dir(&dir)
                        .ok()?
                        .flatten()
                        .map(|f| f.file_name().to_string_lossy().to_string())
                        .find(|n| ["GenshinImpact.exe", "StarRail.exe", "ZenlessZoneZero.exe", "BH3.exe"].contains(&n.as_str()))
                });
                out.push(Entry {
                    exe: prog.map(|p| format!("{}\\{p}", dir.trim_end_matches('\\'))),
                    extra: json!({"launcher": launcher}),
                    ..found("hoyoplay", biz, t.1.into(), Some(dir))
                });
            }
        }
        Ok(out)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let l = Some(e.extra.s("/launcher")).filter(|l| !l.is_empty());
        Ok(match (a, &e.exe, l) {
            (Action::Play, _, Some(l)) => exe(l, &[format!("--game={}", e.id)], None),
            (Action::Play, Some(x), None) => exe(x.clone(), &[], e.install_dir.clone()),
            (Action::Uninstall, ..) => uninstall_via_windows(),
            _ => Launch::uri("https://hoyoplay.hoyoverse.com/"),
        })
    }
}

pub struct Wargaming;
impl Connector for Wargaming {
    fn info(&self) -> PlatformInfo {
        info("wargaming", "Wargaming", "#d8392b", false, "Nur installierte Spiele")
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "wgc", processes: &["wgc.exe"], settle: 6 })
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(apps) = env_dir("ProgramData").map(|d| d.join("Wargaming.net").join("GameCenter").join("apps")) else { return Ok(vec![]) };
        let (mut todo, mut dirs) = (vec![apps], vec![]);
        while let Some(d) = todo.pop() {
            for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = f.path();
                if p.is_dir() {
                    todo.push(p)
                } else if f.metadata().is_ok_and(|m| m.len() < 2000) {
                    if let Some(t) = read_lossy(&p) {
                        dirs.push(t.trim_matches(['\0', '\r', '\n', ' ']).to_string())
                    }
                }
            }
        }
        dirs.sort();
        dirs.dedup();
        let mut out = vec![];
        for dir in dirs {
            let Some(x) = read_lossy(&Path::new(&dir).join("game_metadata").join("metadata.xml")) else { continue };
            let Ok(doc) = roxmltree::Document::parse(&x) else { continue };
            let get = |n: &str| doc.descendants().find(|e| e.has_tag_name(n)).and_then(|e| e.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let run = doc
                .descendants()
                .find(|e| e.has_tag_name("executables"))
                .and_then(|e| e.children().find(|c| c.is_element() && c.attribute("emul").is_none()))
                .and_then(|e| e.text())
                .map(|t| t.trim().to_string())
                .or_else(|| get("executable_name"));
            let (Some(id), Some(name)) = (get("app_id"), get("shortcut_name").or_else(|| get("name"))) else { continue };
            let title = name.replace('_', " ").replace("WoT", "World of Tanks");
            out.push(Entry { exe: run.map(|r| format!("{}\\{}", dir.trim_end_matches(['\\', '/']), slash(&r))), ..found("wargaming", id, title, Some(dir)) });
        }
        Ok(out)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match (a, &e.exe) {
            (Action::Play, Some(x)) => exe(x.clone(), &[], e.install_dir.clone()),
            (Action::Uninstall, _) => uninstall_via_windows(),
            _ => Launch::uri("https://wargaming.net/games"),
        })
    }
}

pub struct Paradox;
impl Connector for Paradox {
    fn info(&self) -> PlatformInfo {
        info("paradox", "Paradox", "#e8c15a", false, "Spiele, die der Paradox Launcher selbst installiert hat")
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(root) = env_dir("APPDATA").map(|d| d.join("Paradox Interactive").join("launcher-v2")) else { return Ok(vec![]) };
        let (Some(user), meta) = (file(&root.join("userSettings.json")), file(&root.join("game-metadata").join("game-metadata")).unwrap_or_default()) else {
            return Ok(vec![]);
        };
        let mut out = vec![];
        for g in user.arr("/gameLibraryPaths") {
            let (id, dir) = (g.s("/gameId"), g.s("/installationPath"));
            if id.is_empty() || dir.is_empty() || dir.to_lowercase().contains("steamapps") {
                continue;
            }
            let set = file(&Path::new(&dir).join("launcher-settings.json")).unwrap_or_default();
            let m = meta.arr("/data/games").iter().find(|x| x.s("/id") == id).cloned().unwrap_or_default();
            let title = [m.s("/name"), set.s("/displayName"), id.replace('_', " ")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
            let run = [set.s("/exePath"), m.s("/exePath")].into_iter().find(|t| !t.is_empty()).map(|p| {
                if p.contains(':') {
                    slash(&p)
                } else {
                    format!("{}\\{}", dir.trim_end_matches(['\\', '/']), slash(&p))
                }
            });
            let at = user["gamesLaunched"][&id]
                .as_i64()
                .or_else(|| user["gamesLaunched"][&id].as_str()?.parse().ok())
                .map(|t| if t > 100_000_000_000 { t / 1000 } else { t })
                .filter(|t| *t > 0);
            out.push(Entry { exe: run, last_played: at, ..found("paradox", id, title, Some(dir)) });
        }
        Ok(out)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match (a, &e.exe) {
            (Action::Play, Some(x)) => exe(x.clone(), &[], e.install_dir.clone()),
            (Action::Uninstall, _) => uninstall_via_windows(),
            _ => Launch::uri("https://www.paradoxinteractive.com/games"),
        })
    }
}

pub struct Minecraft;
impl Connector for Minecraft {
    fn info(&self) -> PlatformInfo {
        info("minecraft", "Minecraft Launcher", "#5fa83c", false, "Java Edition. Die Bedrock Edition kommt über Xbox.")
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(dir) = env_dir("APPDATA").map(|d| d.join(".minecraft")) else { return Ok(vec![]) };
        let Some(p) = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"].iter().find_map(|f| file(&dir.join(f))) else {
            return Ok(vec![]);
        };
        let old = uninstall_entries()
            .into_iter()
            .find_map(|(h, k, _)| reg_str(h, &k, "DisplayName").filter(|n| n == "Minecraft Launcher").and_then(|_| reg_str(h, &k, "InstallLocation")))
            .map(|d| format!("{}\\MinecraftLauncher.exe", d.trim_end_matches('\\')));
        let last = p["profiles"].as_object().into_iter().flatten().filter_map(|(_, x)| iso(&x.s("/lastUsed"))).max().filter(|t| *t > 86400);
        Ok(vec![Entry { exe: old, last_played: last, ..found("minecraft", "java".into(), "Minecraft: Java Edition".into(), Some(dir.display().to_string())) }])
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match (a, &e.exe) {
            (Action::Play, Some(x)) => exe(x.clone(), &[], None),
            (Action::Play, None) => exe("explorer.exe".into(), &[r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft".into()], None),
            (Action::Uninstall, _) => uninstall_via_windows(),
            _ => Launch::uri("https://www.minecraft.net/de-de"),
        })
    }
}

pub struct IndieGala;
fn gala() -> Option<PathBuf> {
    Some(env_dir("APPDATA")?.join("IGClient"))
}

fn collection(v: &Value) -> Option<&Vec<Value>> {
    match v {
        Value::Object(o) => o.get("user_collection").and_then(|c| c.as_array()).or_else(|| o.values().find_map(collection)),
        Value::Array(a) => a.iter().find_map(collection),
        _ => None,
    }
}
impl Connector for IndieGala {
    fn info(&self) -> PlatformInfo {
        info("indiegala", "IndieGala", "#e2482d", false, "Liest die Spiele aus dem IGClient. Einmal dort anmelden genügt.")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["IndieGala"]
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(l) = gala().and_then(|d| file(&d.join("storage").join("installed.json"))) else { return Ok(vec![]) };
        Ok(l.as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| {
                let (i, slug) = (g.at("/target/item_data"), g.s("/target/item_data/slugged_name"));
                let dir = format!("{}\\{slug}", g.arr("/path").iter().filter_map(|p| p.as_str()).next_back()?.trim_end_matches('\\'));
                let run = Some(g.s("/target/game_data/exe_path")).filter(|e| !e.is_empty()).map(|e| format!("{dir}\\{}", slash(&e)));
                (!slug.is_empty()).then(|| Entry {
                    exe: run,
                    playtime_min: g["playtime"].as_f64().unwrap_or(0.0) as u64 / 60,
                    extra: json!({"args": g.s("/target/game_data/args")}),
                    ..found("indiegala", slug, i.s("/name"), Some(dir))
                })
            })
            .collect())
    }
    fn owned(&self, _: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(v) = gala().and_then(|d| file(&d.join("config.json"))) else { return Ok(None) };
        Ok(collection(&v).map(|l| {
            l.iter()
                .filter(|g| !g.s("/prod_slugged_name").is_empty())
                .map(|g| {
                    let cover = Some(g.s("/prod_dev_image")).filter(|s| !s.is_empty()).map(|i| {
                        format!("https://www.indiegalacdn.com/imgs/devs/{}/products/{}/prodmain/{i}", g.s("/prod_dev_namespace"), g.s("/prod_id_key_name"))
                    });
                    Entry {
                        platform: "indiegala".into(),
                        id: g.s("/prod_slugged_name"),
                        title: g.s("/prod_name"),
                        owned: true,
                        cover,
                        extra: json!({"dev": g.s("/prod_dev_namespace")}),
                        ..Default::default()
                    }
                })
                .collect()
        }))
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let client = || {
            uninstall_entries()
                .into_iter()
                .filter(|x| reg_str(x.0, &x.1, "DisplayName").is_some_and(|n| n.starts_with("IGClient")))
                .find_map(|(h, k, _)| reg_str(h, &k, "DisplayIcon"))
                .map(|i| i.split(',').next().unwrap_or("").to_string())
        };
        Ok(match (a, &e.exe) {
            (Action::Play, Some(x)) => exe(x.clone(), &split_args(&e.extra.s("/args")), e.install_dir.clone()),
            (Action::Play | Action::Install | Action::Uninstall, _) => match client() {
                Some(c) => exe(c, &[], None),
                None => Launch::uri("https://www.indiegala.com/library"),
            },
            _ => match e.extra.s("/dev") {
                d if !d.is_empty() && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => {
                    Launch::uri(format!("https://{d}.indiegala.com/{}", e.id))
                }
                _ => Launch::uri("https://www.indiegala.com/store"),
            },
        })
    }
}
