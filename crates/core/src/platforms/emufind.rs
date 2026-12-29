use super::emulator::SYSTEMS;
use crate::{http::J, model::Entry, sys};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PLAIN: &str = "\"{rom}\"";
const KNOWN: &[(&str, &str, &[&str], &str)] = &[
    ("dolphin", "Dolphin", &["gc", "wii"], "-b -e \"{rom}\""),
    ("pcsx2", "PCSX2", &["ps2"], "-batch \"{rom}\""),
    ("duckstation", "DuckStation", &["ps1"], "-batch \"{rom}\""),
    ("cemu", "Cemu", &["wiiu"], "-g \"{rom}\""),
    ("ppssppwindows", "PPSSPP", &["psp"], PLAIN),
    ("snes9x", "Snes9x", &["snes"], PLAIN),
    ("mgba", "mGBA", &["gba", "gb", "gbc"], PLAIN),
    ("melonds", "melonDS", &["ds"], PLAIN),
    ("desmume", "DeSmuME", &["ds"], PLAIN),
    ("azahar", "Azahar", &["3ds"], PLAIN),
    ("lime3ds", "Lime3DS", &["3ds"], PLAIN),
    ("citra-qt", "Citra", &["3ds"], PLAIN),
    ("mesen", "Mesen", &["nes", "snes", "gb", "gbc", "sms", "gg"], PLAIN),
    ("fceux", "FCEUX", &["nes"], PLAIN),
    ("project64", "Project64", &["n64"], PLAIN),
    ("simple64-gui", "simple64", &["n64"], PLAIN),
    ("flycast", "Flycast", &["dc"], PLAIN),
    ("x64sc", "VICE", &["c64"], PLAIN),
];
const CORES: &[(&str, &[&str])] = &[
    ("nes", &["mesen", "fceumm", "nestopia"]),
    ("snes", &["snes9x", "bsnes"]),
    ("n64", &["mupen64plus_next", "parallel_n64"]),
    ("gb", &["gambatte", "sameboy", "mgba"]),
    ("gbc", &["gambatte", "sameboy", "mgba"]),
    ("gba", &["mgba", "vbam"]),
    ("ds", &["melondsds", "melonds", "desmume"]),
    ("sms", &["genesis_plus_gx", "picodrive"]),
    ("md", &["genesis_plus_gx", "picodrive"]),
    ("gg", &["genesis_plus_gx"]),
    ("sat", &["mednafen_saturn", "kronos", "yabause"]),
    ("dc", &["flycast"]),
    ("ps1", &["swanstation", "mednafen_psx_hw", "mednafen_psx", "pcsx_rearmed"]),
    ("psp", &["ppsspp"]),
    ("amiga", &["puae"]),
    ("c64", &["vice_x64sc", "vice_x64"]),
    ("arcade", &["fbneo", "mame"]),
];
const SKIP: [&str; 14] = [
    "windows",
    "$recycle.bin",
    "system volume information",
    "node_modules",
    "steamapps",
    "winsxs",
    "packages",
    "temp",
    "cache",
    "microsoft",
    "appdata",
    "target",
    "programdata",
    "perflogs",
];
const SURE: [&str; 14] = ["nes", "sfc", "smc", "z64", "n64", "gba", "gb", "gbc", "nds", "3ds", "gen", "gg", "gdi", "wbfs"];

#[derive(Default)]
struct Found {
    apps: Vec<PathBuf>,
    dirs: HashMap<&'static str, HashMap<PathBuf, usize>>,
    seen: HashSet<PathBuf>,
}
fn system_of(name: &str) -> Option<&'static str> {
    let n: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let more =
        [("psx", "ps1"), ("playstation1", "ps1"), ("genesis", "md"), ("megadrive", "md"), ("gamecube", "gc"), ("ngc", "gc"), ("n3ds", "3ds"), ("nds", "ds")];
    SYSTEMS.iter().find(|s| s.0 == n || s.1.to_lowercase().replace([' ', '-'], "") == n).map(|s| s.0).or_else(|| more.iter().find(|m| m.0 == n).map(|m| m.1))
}
fn walk(dir: &Path, depth: u8, end: Instant, f: &mut Found) {
    if Instant::now() > end || !f.seen.insert(dir.to_path_buf()) {
        return;
    }
    let mut below = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().take(4000) {
        let (p, name) = (e.path(), e.file_name().to_string_lossy().to_lowercase());
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            if !name.starts_with('.') && !SKIP.contains(&name.as_str()) {
                below.push(p)
            }
            continue;
        }
        let Some((stem, ext)) = name.rsplit_once('.') else { continue };
        if ext == "exe"
            && (stem == "retroarch" || KNOWN.iter().any(|k| stem.starts_with(k.0)))
            && !["setup", "install", "unins", "updater", "tool"].iter().any(|w| stem.contains(w))
        {
            f.apps.push(p)
        } else if let Some(s) = SYSTEMS.iter().find(|s| s.2.contains(&ext)) {
            let here = dir.file_name().and_then(|n| system_of(&n.to_string_lossy()));
            let id = match here {
                Some(h) if SYSTEMS.iter().any(|x| x.0 == h && x.2.contains(&ext)) => h,
                _ if SURE.contains(&ext) => s.0,
                _ => continue,
            };
            *f.dirs.entry(id).or_default().entry(dir.to_path_buf()).or_default() += 1
        }
    }
    if depth > 0 {
        below.iter().for_each(|d| walk(d, depth - 1, end, f))
    }
}
fn own_dirs(app: &str, home: &Path) -> Vec<PathBuf> {
    let (docs, local, roaming) = (sys::shell_folder("Personal"), sys::env_dir("LOCALAPPDATA"), sys::env_dir("APPDATA"));
    let all = |l: &[(&Option<PathBuf>, &str)], near: &str| -> Vec<PathBuf> {
        l.iter().filter_map(|(d, p)| Some(d.as_ref()?.join(p))).chain([home.join(near)]).collect()
    };
    let (files, keys): (Vec<PathBuf>, &[&str]) = match app {
        "Dolphin" => {
            (all(&[(&docs, "Dolphin Emulator/Config/Dolphin.ini"), (&roaming, "Dolphin Emulator/Config/Dolphin.ini")], "User/Config/Dolphin.ini"), &["ISOPath"])
        }
        "PCSX2" => (all(&[(&docs, "PCSX2/inis/PCSX2.ini")], "inis/PCSX2.ini"), &["RecursivePaths", "Paths"]),
        "DuckStation" => (all(&[(&docs, "DuckStation/settings.ini"), (&local, "DuckStation/settings.ini")], "settings.ini"), &["RecursivePaths", "Paths"]),
        "Cemu" => (all(&[(&roaming, "Cemu/settings.xml")], "settings.xml"), &["<Entry>"]),
        _ => return vec![],
    };
    let mut out = vec![];
    for t in files.iter().filter_map(|f| sys::read_lossy(f)) {
        for l in t.lines().map(str::trim) {
            let v = match l.strip_prefix("<Entry>") {
                Some(v) => v.strip_suffix("</Entry>"),
                None => l.split_once('=').filter(|(k, _)| keys.iter().any(|x| k.trim().trim_end_matches(|c: char| c.is_ascii_digit()) == *x)).map(|x| x.1),
            };
            out.extend(v.map(|v| PathBuf::from(v.trim())).filter(|d| d.is_dir()))
        }
    }
    out
}

pub fn search(entries: &[Entry], mine: &[Value], roots: Option<Vec<PathBuf>>) -> Vec<Value> {
    let mut f = Found::default();
    let end = Instant::now() + Duration::from_secs(25);
    for e in entries.iter().filter(|e| e.installed && e.title.to_lowercase().contains("retroarch")) {
        e.install_dir.iter().for_each(|d| walk(Path::new(d), 1, end, &mut f))
    }
    let roots = roots.unwrap_or_else(|| {
        let home = |k: &str| sys::env_dir(k);
        let mut l: Vec<PathBuf> = ["LOCALAPPDATA", "APPDATA", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|k| home(k)).collect();
        l.extend(["Personal", "Desktop"].iter().filter_map(|n| sys::shell_folder(n)));
        l.extend(home("USERPROFILE").map(|d| d.join("Downloads")));
        l.extend(sys::drives());
        l
    });
    roots.iter().for_each(|d| walk(d, 4, end, &mut f));
    f.apps.sort_by_key(|p| (p.components().count(), p.clone()));
    let mut out: Vec<Value> = vec![];
    let mut had = HashSet::new();
    for p in &f.apps {
        let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let home = p.parent().unwrap_or(Path::new("")).to_path_buf();
        let list: Vec<(&str, String)> = if stem == "retroarch" {
            let core = |l: &[&str]| {
                l.iter().find(|c| home.join("cores").join(format!("{c}_libretro.dll")).is_file()).map(|c| format!("-L \"cores\\{c}_libretro.dll\" \"{{rom}}\""))
            };
            CORES.iter().filter_map(|(s, l)| Some((*s, core(l)?))).collect()
        } else {
            KNOWN.iter().find(|k| stem.starts_with(k.0)).map(|k| k.2.iter().map(|s| (*s, k.3.to_string())).collect()).unwrap_or_default()
        };
        let name = KNOWN.iter().find(|k| stem.starts_with(k.0)).map_or("RetroArch", |k| k.1);
        let own = own_dirs(name, &home);
        for (id, args) in list {
            if !had.insert((name, id)) {
                continue;
            }
            let Some(s) = SYSTEMS.iter().find(|s| s.0 == id) else { continue };
            let fits = |d: &PathBuf| {
                std::fs::read_dir(d)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| e.path().extension().is_some_and(|x| s.2.iter().any(|y| x.eq_ignore_ascii_case(y))) || e.path().is_dir())
            };
            let best = f.dirs.get(id).and_then(|m| m.iter().max_by_key(|(d, n)| (**n, std::cmp::Reverse((*d).clone()))));
            let dir = own.iter().find(|d| fits(d)).cloned().or_else(|| best.map(|b| b.0.clone()));
            let exe = p.display().to_string();
            let have = mine.iter().any(|m| {
                m.s("/system") == id
                    && (m.s("/exe").eq_ignore_ascii_case(&exe) || dir.as_ref().is_some_and(|d| m.s("/dir").eq_ignore_ascii_case(&d.display().to_string())))
            });
            if !have {
                out.push(json!({"system": id, "name": s.1, "emulator": name, "exe": exe, "args": args, "dir": dir.map(|d| d.display().to_string())}))
            }
        }
    }
    out.sort_by_key(|v| (v["dir"].is_null(), v["emulator"] == "RetroArch", v.s("/name")));
    out
}

#[test]
fn emulatoren_finden() {
    let d = std::env::temp_dir().join(format!("leikora-emus-{}", std::process::id()));
    let put = |p: &str, t: &str| {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap()
    };
    let iso = d.join("Spiele/Wuerfel");
    for f in [
        "Emus/snes9x/snes9x-x64.exe",
        "Emus/RetroArch/retroarch.exe",
        "Emus/RetroArch/cores/mgba_libretro.dll",
        "Roms/SNES/A (Europe).sfc",
        "Roms/PS1/B.cue",
        "Emus/snes9x/readme.md",
        "Spiele/Wuerfel/C.iso",
    ] {
        put(f, "")
    }
    put("Emus/Dolphin/Dolphin.exe", "");
    put("Emus/Dolphin/User/Config/Dolphin.ini", &format!("[General]\nISOPaths = 1\nISOPath0 = {}\n", iso.display()));
    let l = search(&[], &[], Some(vec![d.clone()]));
    let of = |n: &str, s: &str| l.iter().find(|v| v["emulator"] == n && v["system"] == s).unwrap_or_else(|| panic!("{n} {s} fehlt in {l:?}"));
    assert!(of("Snes9x", "snes").s("/dir").ends_with("SNES") && of("Dolphin", "gc").s("/dir").ends_with("Wuerfel"));
    assert!(of("RetroArch", "gba").s("/args").contains("mgba_libretro") && of("RetroArch", "gba")["dir"].is_null());
    let mine = [json!({"system": "snes", "exe": d.join("Emus/snes9x/snes9x-x64.exe").display().to_string()})];
    assert!(!search(&[], &mine, Some(vec![d.clone()])).iter().any(|v| v["system"] == "snes"));
    std::fs::remove_dir_all(&d).unwrap();
}
