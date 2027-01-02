use std::{
    path::{Path, PathBuf},
    sync::RwLock,
};

pub const MAIN: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --disk-cache-size=60000000";
pub const SMALL: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disk-cache-size=15000000 --disable-component-update";
pub static GATE: RwLock<()> = RwLock::new(());

const PROFILE: [&str; 6] = ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache", "Service Worker"];
const ROOT: [&str; 14] = [
    "Subresource Filter",
    "component_crx_cache",
    "extensions_crx_cache",
    "GPUPersistentCache",
    "ShaderCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "Speech Recognition",
    "hyphen-data",
    "WidevineCdm",
    "MEIPreload",
    "Trust Protection Lists",
    "Crashpad",
    "BrowserMetrics",
];

fn size(p: &Path) -> u64 {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.metadata().map_or(0, |m| if m.is_dir() { size(&e.path()) } else { m.len() })).sum()
}
pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (n, t) = (e.file_name(), e.file_type()?);
        let skip = n.to_str().is_some_and(|n| PROFILE.contains(&n) || ROOT.contains(&n) || n == "lockfile");
        if t.is_dir() && !skip {
            copy(&e.path(), &to.join(n))?
        } else if t.is_file() && !skip {
            std::fs::copy(e.path(), to.join(n))?;
        }
    }
    Ok(())
}
fn slim(profile: &Path) {
    let web = profile.join("EBWebView");
    for d in ROOT.iter().map(|n| web.join(n)).chain(PROFILE.iter().map(|n| web.join("Default").join(n))) {
        let _ = std::fs::remove_dir_all(d);
    }
}

pub fn start(dir: &Path, old: [PathBuf; 3]) {
    let cache = dir.join("EBWebView/Default/Cache");
    if size(&cache) > 90_000_000 {
        let _ = std::fs::remove_dir_all(cache);
    }
    let _ = std::fs::remove_dir(dir.join("themes"));
    slim(&dir.join("shopseite"));
    for old in old {
        if !old.join("bibliothek.db").exists() {
            for d in ["EBWebView", "shopseite"] {
                let _ = std::fs::remove_dir_all(old.join(d));
            }
            let _ = std::fs::remove_dir(old);
        }
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || logins(&dir));
}
pub fn logins(dir: &Path) {
    let Ok(_alone) = GATE.try_write() else { return };
    let l: Vec<PathBuf> = std::fs::read_dir(dir.join("anmeldung")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    l.iter().for_each(|p| slim(p))
}

#[test]
fn aufraeumen() {
    let d = std::env::temp_dir().join(format!("leikora-aufraeumen-{}", std::process::id()));
    let web = d.join("anmeldung/epic/EBWebView");
    let put = |p: &str| {
        let f = web.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, "x").unwrap()
    };
    let keep = ["Local State", "Default/Network/Cookies", "Default/Local Storage/leveldb/1.ldb", "Default/IndexedDB/a/1", "Default/Preferences"];
    let gone = ["Subresource Filter/1/rules", "Default/Cache/Cache_Data/f_1", "Default/Code Cache/js/1"];
    keep.iter().chain(&gone).for_each(|p| put(p));
    {
        let _open = GATE.read().unwrap();
        logins(&d);
        assert!(web.join(gone[0]).exists(), "nicht während einer Anmeldung");
    }
    logins(&d);
    assert!(keep.iter().all(|p| web.join(p).is_file()) && !gone.iter().any(|p| web.join(p).exists()));
    std::fs::remove_dir_all(&d).ok();
}
