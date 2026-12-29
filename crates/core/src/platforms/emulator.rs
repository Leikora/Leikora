use super::*;
use crate::http::J;
use serde_json::json;
use std::path::{Path, PathBuf};

pub struct Emulator;

pub const SYSTEMS: &[(&str, &str, &[&str], &str)] = &[
    ("nes", "NES", &["nes", "fds"], "Nintendo_-_Nintendo_Entertainment_System"),
    ("snes", "Super Nintendo", &["sfc", "smc"], "Nintendo_-_Super_Nintendo_Entertainment_System"),
    ("n64", "Nintendo 64", &["z64", "n64", "v64"], "Nintendo_-_Nintendo_64"),
    ("gc", "GameCube", &["iso", "gcm", "rvz", "ciso", "gcz"], "Nintendo_-_GameCube"),
    ("wii", "Wii", &["iso", "wbfs", "rvz", "wia"], "Nintendo_-_Wii"),
    ("wiiu", "Wii U", &["wua", "wud", "wux", "rpx"], "Nintendo_-_Wii_U"),
    ("gb", "Game Boy", &["gb"], "Nintendo_-_Game_Boy"),
    ("gbc", "Game Boy Color", &["gbc"], "Nintendo_-_Game_Boy_Color"),
    ("gba", "Game Boy Advance", &["gba"], "Nintendo_-_Game_Boy_Advance"),
    ("ds", "Nintendo DS", &["nds"], "Nintendo_-_Nintendo_DS"),
    ("3ds", "Nintendo 3DS", &["3ds", "cci", "cxi"], "Nintendo_-_Nintendo_3DS"),
    ("sms", "Master System", &["sms"], "Sega_-_Master_System_-_Mark_III"),
    ("md", "Mega Drive", &["md", "gen", "smd"], "Sega_-_Mega_Drive_-_Genesis"),
    ("gg", "Game Gear", &["gg"], "Sega_-_Game_Gear"),
    ("sat", "Saturn", &["m3u", "cue", "chd"], "Sega_-_Saturn"),
    ("dc", "Dreamcast", &["m3u", "gdi", "chd", "cdi"], "Sega_-_Dreamcast"),
    ("ps1", "PlayStation", &["m3u", "cue", "chd", "pbp"], "Sony_-_PlayStation"),
    ("ps2", "PlayStation 2", &["m3u", "iso", "chd", "cso"], "Sony_-_PlayStation_2"),
    ("psp", "PSP", &["iso", "cso", "pbp"], "Sony_-_PlayStation_Portable"),
    ("amiga", "Amiga", &["m3u", "adf", "ipf", "lha", "hdf"], "Commodore_-_Amiga"),
    ("c64", "Commodore 64", &["d64", "t64", "crt", "prg"], "Commodore_-_64"),
    ("arcade", "Arcade", &["zip", "7z"], ""),
];

pub fn systems() -> Value {
    json!(SYSTEMS.iter().map(|s| json!({"id": s.0, "name": s.1, "exts": s.2})).collect::<Vec<_>>())
}

fn clean(stem: &str) -> String {
    let s = stem.split(['(', '[']).next().unwrap_or(stem).replace('_', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for a in ["The", "A", "An", "Der", "Die", "Das", "Le", "La", "Les"] {
        let mark = format!(", {a}");
        if let Some(i) = s.find(&mark).filter(|i| s[i + mark.len()..].is_empty() || s[i + mark.len()..].starts_with(" -")) {
            return format!("{a} {}{}", &s[..i], &s[i + mark.len()..]);
        }
    }
    s
}

const REGIONS: &[(&str, &str)] = &[
    ("europe", "EU"),
    ("germany", "DE"),
    ("usa", "US"),
    ("world", "WW"),
    ("japan", "JP"),
    ("france", "FR"),
    ("spain", "ES"),
    ("italy", "IT"),
    ("uk", "GB"),
    ("united kingdom", "GB"),
    ("australia", "AU"),
    ("korea", "KR"),
    ("brazil", "BR"),
    ("china", "CN"),
    ("taiwan", "TW"),
    ("netherlands", "NL"),
    ("sweden", "SE"),
    ("e", "EU"),
    ("u", "US"),
    ("j", "JP"),
    ("g", "DE"),
    ("w", "WW"),
];
const ODD: [&str; 12] = ["beta", "proto", "prototype", "demo", "sample", "hack", "unl", "pirate", "promo", "kiosk", "alt", "possible proto"];

#[derive(Debug, Clone)]
struct Rom {
    path: PathBuf,
    edition: String,
    rank: (bool, usize, bool, i64, usize),
    disc: Option<u32>,
}
fn number(s: &str) -> i64 {
    let mut p =
        s.split('.').map(|x| x.trim().parse::<i64>().unwrap_or_else(|_| x.trim().bytes().next().map_or(0, |b| (b.to_ascii_lowercase() as i64 - 96).max(0))));
    p.next().unwrap_or(0) * 1000 + p.next().unwrap_or(0)
}
fn rom(path: PathBuf, ext: usize, cc: &str, lang: &str) -> Rom {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let marks: Vec<String> = stem.split(['(', '[']).skip(1).filter_map(|p| p.split([')', ']']).next()).map(|p| p.trim().to_lowercase()).collect();
    let (mut disc, mut version, mut odd, mut langs) = (None, 0, false, vec![]);
    let mut lands: Vec<&str> = vec![];
    let mut keep = vec![];
    for m in &marks {
        let after = |heads: &[&str]| heads.iter().find_map(|h| m.strip_prefix(h)).map(str::trim);
        if let Some(d) = after(&["disc ", "disk ", "cd ", "side "]) {
            let d = d.split_whitespace().next().unwrap_or("");
            disc = d.parse().ok().or_else(|| d.bytes().next().filter(u8::is_ascii_lowercase).map(|b| (b - 96) as u32));
            continue;
        }
        keep.push(m.clone());
        if let Some(v) = after(&["rev ", "rev", "v"]).filter(|v| v.starts_with(|c: char| c.is_ascii_digit()) || v.len() == 1) {
            version = number(v);
            continue;
        }
        odd |= ODD.iter().any(|o| m == o || m.strip_prefix(o).is_some_and(|r| r.trim().parse::<u32>().is_ok())) || m.starts_with("bios");
        for p in m.split(',').map(str::trim) {
            match REGIONS.iter().find(|r| r.0 == p) {
                Some(r) => lands.push(r.1),
                None if p.split(['-', '+']).all(|l| l.len() == 2) => langs.extend(p.split(['-', '+']).map(str::to_string)),
                None => {}
            }
        }
    }
    let order: Vec<&str> = match cc {
        "US" | "CA" | "MX" | "BR" => vec![cc, "US", "WW", "EU"],
        "JP" => vec!["JP", "WW", "US", "EU"],
        "KR" | "TW" | "CN" => vec![cc, "WW", "US", "JP"],
        _ => vec![cc, "EU", "WW", "GB", "US"],
    };
    let land = if lands.is_empty() { 2 } else { lands.iter().filter_map(|l| order.iter().position(|o| o == l)).min().unwrap_or(9) };
    keep.dedup();
    Rom { edition: keep.join(", "), rank: (odd, land, !langs.is_empty() && !langs.iter().any(|l| l == lang), -version, ext), disc, path }
}

type Edition = (String, Vec<Rom>);
fn editions(roms: Vec<Rom>) -> Vec<Edition> {
    let mut out: Vec<Edition> = vec![];
    for r in roms {
        match out.iter_mut().find(|e| e.0 == r.edition) {
            Some(e) => e.1.push(r),
            None => out.push((r.edition.clone(), vec![r])),
        }
    }
    for (_, l) in &mut out {
        l.sort_by(|a, b| (a.disc.is_some(), a.disc, a.rank, &a.path).cmp(&(b.disc.is_some(), b.disc, b.rank, &b.path)));
        l.dedup_by_key(|r| r.disc);
        if l[0].disc.is_none() && l[0].path.extension().is_some_and(|x| x.eq_ignore_ascii_case("m3u")) {
            l.truncate(1)
        }
    }
    out.retain(|e| e.1[0].disc.is_none_or(|d| d == 1));
    out.sort_by(|a, b| (a.1[0].rank, &a.1[0].path).cmp(&(b.1[0].rank, &b.1[0].path)));
    out
}
fn playlist(ctx: &Ctx, exe: &str, id: &str, l: &[Rom]) -> Option<PathBuf> {
    let app = Path::new(exe).file_name()?.to_string_lossy().to_lowercase();
    if l.len() < 2 || !["duckstation", "retroarch", "mednafen"].iter().any(|n| app.contains(n)) {
        return None;
    }
    let dir = PathBuf::from(ctx.db.c().path()?).parent()?.join("disks");
    std::fs::create_dir_all(&dir).ok()?;
    let name: String = id.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let (file, text) = (dir.join(format!("{name}.m3u")), l.iter().map(|r| r.path.display().to_string()).collect::<Vec<_>>().join("\n") + "\n");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(&text) {
        std::fs::write(&file, text).ok()?
    }
    Some(file)
}
fn files(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if out.len() >= 5000 {
            return;
        }
        let p = f.path();
        if p.is_dir() {
            if depth > 0 {
                files(&p, depth - 1, out)
            }
        } else {
            out.push(p)
        }
    }
}
fn cover(repo: &str, stem: &str) -> Option<String> {
    let name: String = stem.chars().map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c }).collect();
    (!repo.is_empty()).then(|| {
        format!("https://raw.githubusercontent.com/libretro-thumbnails/{repo}/master/Named_Boxarts/{}.png", crate::http::enc(&name).replace('+', "%20"))
    })
}

impl Connector for Emulator {
    fn info(&self) -> PlatformInfo {
        info("emulator", "Emulatoren", "#8f7bff", false, "Spiele aus deinen ROM-Ordnern")
    }
    fn installed(&self, ctx: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        let (cc, _, lang) = ctx.region();
        let picks: std::collections::HashMap<String, String> = ctx.db.kv("rom_pick").unwrap_or_default();
        for c in ctx.db.kv::<Vec<Value>>("emulators").unwrap_or_default() {
            let Some(sys) = SYSTEMS.iter().find(|s| s.0 == c.s("/system")) else { continue };
            let exe = c.s("/exe");
            let home = Path::new(&exe).parent().map(|p| p.display().to_string()).unwrap_or_default();
            let mut found = vec![];
            files(&PathBuf::from(c.s("/dir")), 4, &mut found);
            let mut games: std::collections::BTreeMap<String, (String, Vec<Rom>)> = Default::default();
            for p in found {
                let Some(ext) = p.extension().and_then(|x| sys.2.iter().position(|e| x.eq_ignore_ascii_case(e))) else { continue };
                let title = clean(&p.file_stem().unwrap_or_default().to_string_lossy());
                if !title.is_empty() {
                    games.entry(norm(&title)).or_insert((title, vec![])).1.push(rom(p, ext, &cc, &lang))
                }
            }
            for (key, (title, roms)) in games {
                let id = format!("{}:{key}", sys.0);
                if out.iter().any(|e| e.id == id) {
                    continue;
                }
                let l = editions(roms);
                if l.is_empty() {
                    continue;
                }
                let chosen = picks.get(&id).and_then(|p| l.iter().find(|e| e.0 == *p)).unwrap_or(&l[0]);
                let first = &chosen.1[0];
                let start = playlist(ctx, &exe, &id, &chosen.1).unwrap_or(first.path.clone());
                let mut extra = json!({"rom": start.display().to_string(), "args": c["args"], "system": sys.1, "track": home});
                if l.len() > 1 {
                    extra["editions"] = json!(l.iter().map(|e| &e.0).collect::<Vec<_>>());
                    extra["edition"] = json!(chosen.0)
                }
                if chosen.1.len() > 1 {
                    extra["discs"] = json!(chosen.1.len())
                }
                out.push(Entry {
                    platform: "emulator".into(),
                    id,
                    title,
                    owned: true,
                    installed: true,
                    exe: Some(exe.clone()),
                    size: Some(chosen.1.iter().filter_map(|r| r.path.metadata().ok()).map(|m| m.len()).sum()),
                    cover: cover(sys.3, &first.path.file_stem().unwrap_or_default().to_string_lossy()),
                    extra,
                    ..Default::default()
                });
            }
        }
        Ok(out)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let (Action::Play, Some(exe)) = (a, &e.exe) else { bail!("Für Emulator-Spiele gibt es hier nur „Spielen“") };
        if !Path::new(exe).is_file() {
            bail!("Den Emulator gibt es nicht mehr: {exe}")
        }
        let rom = e.extra.s("/rom");
        let mut args: Vec<String> = split_args(&e.extra.s("/args")).into_iter().map(|a| a.replace("{rom}", &rom)).collect();
        if !args.iter().any(|a| a.contains(&rom)) {
            args.push(rom)
        }
        Ok(Launch::Exe { path: exe.clone(), args, cwd: Some(e.extra.s("/track")).filter(|d| !d.is_empty()) })
    }
}
#[test]
fn rom_namen() {
    for (a, b) in [
        ("Legend of Zelda, The - Link's Awakening (USA) [!]", "The Legend of Zelda - Link's Awakening"),
        ("Super_Metroid_(Japan, USA)", "Super Metroid"),
        ("Chrono Trigger", "Chrono Trigger"),
    ] {
        assert_eq!(clean(a), b)
    }
    let r = |n: &str| rom(PathBuf::from(format!("{n}.cue")), 1, "DE", "de");
    let best = |l: &[&str]| editions(l.iter().map(|n| r(n)).collect())[0].1.iter().map(|r| r.path.display().to_string()).collect::<Vec<_>>();
    assert_eq!(best(&["A (USA)", "A (Europe) (Rev 1)", "A (Europe)", "A (Germany) (Beta)", "A (Japan)"]), ["A (Europe) (Rev 1).cue"]);
    assert_eq!(best(&["B (Europe) (En,Fr)", "B (Europe) (En,De)"]), ["B (Europe) (En,De).cue"]);
    assert_eq!(
        best(&["C (USA) (Disc 2)", "C (Europe) (Disc 2)", "C (Europe) (Disc 1)", "C (USA) (Disc 1)"]),
        ["C (Europe) (Disc 1).cue", "C (Europe) (Disc 2).cue"]
    );
    assert_eq!((r("D (Side B)").disc, r("Discworld").disc, r("E (v1.1)").rank.3), (Some(2), None, -1001));
}
