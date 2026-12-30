#[allow(dead_code)]
#[path = "github.rs"]
mod github;
#[allow(dead_code)]
#[path = "shots.rs"]
mod shots;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const REPO: &str = "https://github.com/Leikora/Leikora";
const CONF: &str = "src-tauri/tauri.conf.json";
type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn tauri() -> Command {
    match std::env::var("TAURI_CLI") {
        Ok(p) => Command::new(p),
        Err(_) => {
            let mut c = Command::new("cargo");
            c.arg("tauri");
            c
        }
    }
}
fn run(c: &mut Command) -> Res<()> {
    c.status()?.success().then_some(()).ok_or_else(|| "Der letzte Schritt ist fehlgeschlagen".into())
}
fn key() -> Res<PathBuf> {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"))?;
    Ok(Path::new(&home).join(".leikora").join("update.key"))
}
fn conf() -> Res<Value> {
    Ok(serde_json::from_str(&std::fs::read_to_string(CONF)?)?)
}
fn has_env(k: &str) -> bool {
    std::env::var(k).is_ok_and(|v| !v.is_empty())
}

fn setup_key() -> Res<()> {
    let k = key()?;
    if !k.is_file() {
        std::fs::create_dir_all(k.parent().unwrap())?;
        println!("Es gibt noch keinen Schlüssel für Updates. Denk dir ein Passwort aus und merke es dir gut. Beim Tippen bleibt die Zeile leer.");
        run(tauri().args(["signer", "generate", "-w"]).arg(&k))?;
        println!("\nSchlüssel: {}\nSichere diese Datei und das Passwort. Ohne beides bekommt niemand mehr Updates.\nGib die Datei nie weiter und lege sie nie ins Projekt.\n", k.display());
    }
    let public = std::fs::read_to_string(k.with_extension("key.pub"))?.trim().to_string();
    let old = conf()?["plugins"]["updater"]["pubkey"].as_str().unwrap_or("").to_string();
    if old != public {
        if !old.is_empty() {
            return Err(
                "In tauri.conf.json steht ein anderer öffentlicher Schlüssel. Mit dem falschen Schlüssel lehnt jede installierte Version das Update ab.".into(),
            );
        }
        let t = std::fs::read_to_string(CONF)?.replacen("\"pubkey\": \"\"", &format!("\"pubkey\": \"{public}\""), 1);
        std::fs::write(CONF, t)?;
        println!("Öffentlicher Schlüssel eingetragen in {CONF}");
    }
    Ok(())
}

fn notes(version: &str) -> Res<String> {
    let log = std::fs::read_to_string("CHANGELOG.md")?.replace("\r\n", "\n");
    let part = log.split("\n## ").find(|p| p.split_whitespace().next() == Some(version)).ok_or(format!("CHANGELOG.md hat keinen Abschnitt {version}"))?;
    Ok(part.split_once('\n').map_or("", |p| p.1).trim().to_string())
}

fn manifest(setup: &Path) -> Res<()> {
    let version = conf()?["version"].as_str().ok_or("Keine Version")?.to_string();
    if version != env!("CARGO_PKG_VERSION") {
        return Err(format!("Cargo.toml sagt {}, tauri.conf.json sagt {version}", env!("CARGO_PKG_VERSION")).into());
    }
    let (notes, out) = (notes(&version)?, Path::new("dist/release"));
    std::fs::create_dir_all(out)?;
    let name = format!("Leikora_{version}_x64-setup.exe");
    let file = out.join(&name);
    std::fs::copy(setup, &file)?;
    let mut sign = tauri();
    sign.args(["signer", "sign", "--app-version", &version]);
    if !has_env("TAURI_SIGNING_PRIVATE_KEY") {
        sign.arg("-f").arg(key()?);
    }
    run(sign.arg(&file))?;
    let sig = out.join(format!("{name}.sig"));
    let signature = std::fs::read_to_string(&sig)?.trim().to_string();
    std::fs::remove_file(sig)?;
    let (y, m, d) = leikora_core::sys::date(leikora_core::sys::now() / 86400);
    let v = json!({
        "version": version, "notes": notes, "pub_date": format!("{y:04}-{m:02}-{d:02}T00:00:00Z"),
        "platforms": {"windows-x86_64": {"signature": signature, "url": format!("{REPO}/releases/download/v{version}/{name}")}}
    });
    std::fs::write(out.join("latest.json"), serde_json::to_string_pretty(&v)?)?;
    std::fs::write("dist/notes.md", notes)?;
    let dir = PathBuf::from(format!("dist/winget/{version}"));
    std::fs::create_dir_all(&dir)?;
    for (f, t) in winget(&version, &name, &std::fs::read(&file)?, &format!("{y:04}-{m:02}-{d:02}")) {
        std::fs::write(dir.join(f), t)?
    }
    Ok(())
}

fn winget(version: &str, name: &str, setup: &[u8], day: &str) -> [(&'static str, String); 4] {
    use sha2::Digest;
    let hash: String = sha2::Sha256::digest(setup).iter().map(|b| format!("{b:02X}")).collect();
    let page = |kind: &str, body: &str| {
        format!("# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.1.12.0.schema.json\nPackageIdentifier: Leikora.Leikora\nPackageVersion: {version}\n{body}ManifestType: {kind}\nManifestVersion: 1.12.0\n")
    };
    let en = format!("PackageLocale: en-US\nPublisher: Scarala\nPublisherUrl: https://github.com/Leikora\nPublisherSupportUrl: {REPO}/issues\nPackageName: Leikora\nPackageUrl: {REPO}\nLicense: GPL-3.0\nLicenseUrl: {REPO}/blob/v{version}/LICENSE\nPrivacyUrl: {REPO}/blob/v{version}/PRIVACY.md\nShortDescription: All your games from every launcher in one library, with store, price comparison and wishlist.\nMoniker: leikora\nTags:\n- epic-games\n- game-launcher\n- games\n- gog\n- library\n- prices\n- steam\n- wishlist\nReleaseNotesUrl: {REPO}/releases/tag/v{version}\n");
    let de = format!("PackageLocale: de-DE\nPublisher: Scarala\nPackageName: Leikora\nPackageUrl: {REPO}\nLicense: GPL-3.0\nShortDescription: Alle Spiele aller Launcher in einer Bibliothek, mit Store, Preisvergleich und Wunschliste.\n");
    let setup = format!("InstallerLocale: en-US\nInstallerType: nullsoft\nScope: user\nInstallModes:\n- interactive\n- silent\nUpgradeBehavior: install\nProtocols:\n- leikora\nProductCode: Leikora\nReleaseDate: {day}\nInstallers:\n- Architecture: x64\n  InstallerUrl: {REPO}/releases/download/v{version}/{name}\n  InstallerSha256: {hash}\n");
    [
        ("Leikora.Leikora.yaml", page("version", "DefaultLocale: en-US\n")),
        ("Leikora.Leikora.installer.yaml", page("installer", &setup)),
        ("Leikora.Leikora.locale.en-US.yaml", page("defaultLocale", &en)),
        ("Leikora.Leikora.locale.de-DE.yaml", page("locale", &de)),
    ]
}

fn pictures() -> Res<()> {
    let (from, to) = ("<!-- pictures -->", "<!-- /pictures -->");
    println!("\nMache Bilder für die README, mit echten Spielen und einer erfundenen Bibliothek …");
    if let Err(e) = shots::take() {
        println!("Neue Bilder gibt es nicht: {e}")
    }
    let views: Vec<_> = shots::VIEWS.iter().filter(|v| shots::file(v.0).is_file()).collect();
    let there = views.len() > 1;
    let link = |v: &(&str, &str, &str)| format!("![{}](docs/screens/{}.png)", v.1, v.0);
    let block = if there {
        let rest: String =
            views[1..].chunks(2).map(|c| format!("| {} |\n", c.iter().map(|v| format!("{}<br>{}", link(v), v.1)).collect::<Vec<_>>().join(" | "))).collect();
        format!(
            "\n{}\n\n| | |\n|---|---|\n{rest}\n*Real games, artwork and prices, invented library and playtimes. Artwork belongs to its owners.*\n",
            link(views[0])
        )
    } else {
        "\n".into()
    };
    let t = std::fs::read_to_string("README.md")?;
    let (Some(a), Some(b)) = (t.find(from), t.find(to)) else { return Ok(()) };
    let new = format!("{}{block}{}", &t[..a + from.len()], &t[b..]);
    if new != t {
        std::fs::write("README.md", new)?
    }
    if there && cfg!(windows) {
        let _ = Command::new("explorer").arg("docs\\screens").status();
    }
    Ok(())
}
fn line(q: &str) -> Res<String> {
    use std::io::Write;
    print!("\n{q}");
    std::io::stdout().flush()?;
    let mut a = String::new();
    std::io::stdin().read_line(&mut a)?;
    Ok(a.trim().to_string())
}
fn yes(q: &str) -> Res<bool> {
    Ok(["j", "ja", "y"].contains(&line(&format!("{q} (j/n) "))?.to_lowercase().as_str()))
}
fn publish() -> Res<()> {
    let version = conf()?["version"].as_str().unwrap_or("").to_string();
    notes(&version)?;
    if !std::fs::read_to_string("ui/whatsnew.js")?.contains(&format!("'{version}'")) {
        return Err(format!("ui/whatsnew.js hat keine Neuerungen für {version}").into());
    }
    println!("Leikora {version}\n");
    let hub = github::Hub::open()?;
    let instead = if hub.is_out(&version)? {
        let a = hub.again(&version)?;
        println!("Version {version} ist schon veröffentlicht. Diese Commits auf GitHub gehören dazu und werden zu einem neuen:");
        for n in &a.names {
            println!("  {n}")
        }
        if !a.take.is_empty() {
            println!("Nur auf GitHub geändert, wird übernommen: {}", a.take.join(", "))
        }
        println!("Die alten Downloads verschwinden dabei. Wer {version} schon hat, bekommt den neuen Stand nicht als Update.");
        if !yes("Commits und Release ersetzen?")? {
            return Err("Für eine neue Version erhöhe die Nummer in Cargo.toml und src-tauri\\tauri.conf.json und beschreibe sie in CHANGELOG.md.".into());
        }
        let first = a.names[0].clone();
        let name = line(&format!("Name des neuen Commits (Eingabetaste nimmt „{first}“): "))?;
        hub.fetch(&a)?;
        Some((a, if name.is_empty() { first } else { name }))
    } else {
        None
    };
    build()?;
    pictures()?;
    hub.code(&version, instead.as_ref().map(|(a, n)| (a, n.as_str())))?;
    if !yes(&format!("Leikora {version} jetzt öffentlich auf GitHub {}?", if instead.is_some() { "ersetzen" } else { "veröffentlichen" }))? {
        if let Some((a, _)) = &instead {
            hub.undo(a)?
        }
        println!("Es wurde nichts hochgeladen. Der Installer liegt in dist\\release.");
        return Ok(());
    }
    hub.push(&version, instead.as_ref().map(|i| &i.0))?;
    hub.dress();
    let out = Path::new("dist/release");
    let url = hub.release(&version, &notes(&version)?, &[out.join(format!("Leikora_{version}_x64-setup.exe")), out.join("latest.json")])?;
    println!("\nVeröffentlicht: {url}\nFür winget liegt alles in dist\\winget\\{version}, siehe docs\\RELEASE.de.md.");
    Ok(())
}
fn reset() -> Res<()> {
    let version = conf()?["version"].as_str().unwrap_or("").to_string();
    let hub = github::Hub::open()?;
    if !yes(&format!("Release {version} samt Downloads und alle Commits in main auf GitHub löschen? Das lässt sich nicht rückgängig machen."))? {
        println!("Es wurde nichts gelöscht.");
        return Ok(());
    }
    hub.reset(&version)?;
    println!("\nFertig. Starte jetzt release.bat, um alles neu anzulegen.");
    Ok(())
}
fn build() -> Res<()> {
    if !has_env("TAURI_SIGNING_PRIVATE_KEY") {
        setup_key()?
    }
    let sign = key()?.with_file_name("signatur.json");
    let mut build = tauri();
    build.arg("build");
    if sign.is_file() {
        println!("Windows-Signatur nach {}", sign.display());
        build.arg("--config").arg(sign);
    }
    run(&mut build)?;
    let version = conf()?["version"].as_str().unwrap_or("").to_string();
    println!("\nInstaller für Updates signieren. Das Passwort ist das deines Update-Schlüssels.");
    manifest(&PathBuf::from(format!("target/release/bundle/nsis/Leikora_{version}_x64-setup.exe")))
}

fn main() {
    if let Err(e) = work() {
        eprintln!("\nAbgebrochen: {e}");
        std::process::exit(1)
    }
}
fn work() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("key") => setup_key(),
        Some("manifest") => manifest(Path::new(a.get(1).ok_or("Pfad zum Installer fehlt")?)),
        Some("build") => build(),
        Some("reset") => reset(),
        Some("pictures") => pictures(),
        _ => publish(),
    }
}
