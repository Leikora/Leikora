use reqwest::{blocking::Client, Method};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const NAME: &str = "Leikora/Leikora";
const SITE: &str = "https://leikora.github.io/Leikora/";
const ABOUT: &str = "All your games from every launcher in one library, with a store that compares prices, wishlist, playtimes and sofa mode. Free and open source, no account, no API keys. Windows 10 and 11.";
const TOPICS: &[&str] = &[
    "game-launcher",
    "game-library",
    "games",
    "steam",
    "epic-games",
    "gog",
    "xbox",
    "playstation",
    "nintendo",
    "price-comparison",
    "wishlist",
    "emulators",
    "rust",
    "tauri",
    "windows",
];
const NEVER: &[&str] = &[
    ".key",
    ".key.pub",
    ".pfx",
    ".p12",
    ".pem",
    ".env",
    ".db",
    ".db-shm",
    ".db-wal",
    ".log",
    ".zip",
    ".exe",
    ".msi",
    ".pdb",
    "/config.php",
    "/token.json",
    "/lauf.lock",
    "/signatur.json",
    "/release.bat",
    "/zuruecksetzen.bat",
    "diagnose.txt",
    "fehlerbericht.txt",
];
const SECRETS: &[(&str, &str)] = &[
    ("dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5", "der geheime Schlüssel für Updates"),
    ("PRIVATE KEY-----", "ein privater Schlüssel"),
    ("github_pat_", "ein GitHub-Token"),
    ("ghp_", "ein GitHub-Token"),
    ("gho_", "ein GitHub-Token"),
];
type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn git(args: &[&str]) -> Res<String> {
    let o = Command::new("git").args(args).stderr(Stdio::piped()).output().map_err(|_| "git wurde nicht gefunden")?;
    if !o.status.success() {
        return Err(format!("git {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&o.stderr).trim()).into());
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim_end().to_string())
}
fn show(args: &[&str]) -> Res<()> {
    Command::new("git").args(args).status()?.success().then_some(()).ok_or_else(|| format!("git {} ist fehlgeschlagen", args[0]).into())
}
fn remote() -> String {
    std::env::var("LEIKORA_GIT").unwrap_or(format!("https://github.com/{NAME}.git"))
}

pub struct Again {
    base: String,
    here: String,
    there: String,
    pub names: Vec<String>,
    pub take: Vec<String>,
}
pub struct Hub {
    http: Client,
    token: String,
    api: String,
    login: String,
    id: i64,
}
impl Hub {
    pub fn open() -> Res<Self> {
        git(&["--version"])?;
        let token = match std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty()) {
            Some(t) => t,
            None => {
                println!("GitHub-Anmeldung über Git. Falls sich ein Fenster öffnet, melde dich dort an.");
                let mut c = Command::new("git").args(["credential", "fill"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
                c.stdin.take().ok_or("Keine Eingabe")?.write_all(b"protocol=https\nhost=github.com\n\n")?;
                let o = c.wait_with_output()?;
                let t = String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("password=").map(str::to_string));
                t.filter(|t| !t.is_empty()).ok_or("Die Anmeldung bei GitHub hat nicht geklappt")?
            }
        };
        let http = Client::builder().user_agent("Leikora-Release").timeout(Duration::from_secs(600)).build()?;
        let mut me = Self { http, token, api: std::env::var("LEIKORA_GITHUB").unwrap_or("https://api.github.com".into()), login: String::new(), id: 0 };
        let user = me.ask(Method::GET, "/user", None)?.ok_or("GitHub kennt die Anmeldung nicht")?;
        (me.login, me.id) = (user["login"].as_str().unwrap_or("").into(), user["id"].as_i64().unwrap_or(0));
        let repo = me.ask(Method::GET, &format!("/repos/{NAME}"), None)?.ok_or(format!("{} sieht das Repo {NAME} nicht", me.login))?;
        if repo["permissions"]["push"] != true {
            return Err(format!("{} darf nicht in {NAME} schreiben", me.login).into());
        }
        if repo["private"] == true {
            return Err(
                "Das Repo ist privat. Stelle es unter Settings, General, Change visibility auf öffentlich, sonst kann niemand Leikora oder Updates laden."
                    .into(),
            );
        }
        println!("Angemeldet als {}", me.login);
        Ok(me)
    }
    fn send(&self, m: Method, url: &str, body: Option<&Value>, file: Option<Vec<u8>>) -> Res<Option<Value>> {
        let mut r =
            self.http.request(m, url).bearer_auth(&self.token).header("accept", "application/vnd.github+json").header("x-github-api-version", "2022-11-28");
        if let Some(b) = body {
            r = r.json(b)
        }
        if let Some(f) = file {
            r = r.header("content-type", "application/octet-stream").body(f)
        }
        let r = r.send().map_err(|e| format!("GitHub nicht erreichbar: {}", e.without_url()))?;
        let (st, text) = (r.status(), r.text()?);
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        match st.as_u16() {
            404 => Ok(None),
            200..=299 => Ok(Some(v)),
            _ => Err(format!(
                "GitHub antwortet mit {}: {} {}",
                st.as_u16(),
                v["message"].as_str().unwrap_or(""),
                if v["errors"].is_null() { String::new() } else { v["errors"].to_string() }
            )
            .into()),
        }
    }
    fn ask(&self, m: Method, path: &str, body: Option<Value>) -> Res<Option<Value>> {
        self.send(m, &format!("{}{path}", self.api), body.as_ref(), None)
    }
    fn releases(&self, tag: &str) -> Res<Vec<Value>> {
        let l = self.ask(Method::GET, &format!("/repos/{NAME}/releases?per_page=100"), None)?.unwrap_or_default();
        Ok(l.as_array().into_iter().flatten().filter(|r| r["tag_name"] == tag).cloned().collect())
    }
    pub fn is_out(&self, version: &str) -> Res<bool> {
        Ok(self.releases(&format!("v{version}"))?.iter().any(|r| r["draft"] == false))
    }
    pub fn again(&self, version: &str) -> Res<Again> {
        self.ready()?;
        show(&["fetch", "-q", "origin"])?;
        let here = git(&["rev-parse", "-q", "--verify", "HEAD"]).map_err(|_| "Auf diesem PC gibt es noch keinen Commit.")?;
        let there = git(&["rev-parse", "origin/main"])?;
        let of = |c: &str| git(&["show", &format!("{c}:src-tauri/tauri.conf.json")]).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let mut names = vec![];
        let mut base = None;
        for c in git(&["rev-list", "--first-parent", "-n", "200", &there])?.lines() {
            if of(c).is_none_or(|v| v["version"] != version) {
                base = Some(c.to_string());
                break;
            }
            names.push(git(&["log", "-1", "--format=%s", c])?)
        }
        let base = base.ok_or("Vor dieser Version gibt es keinen Commit, auf dem der neue aufbauen kann.")?;
        if names.is_empty() || git(&["merge-base", "--is-ancestor", &base, &here]).is_err() {
            return Err("Die Commits auf diesem PC und auf GitHub passen nicht zusammen. Es wurde nichts geändert.".into());
        }
        let fork = git(&["merge-base", &here, &there])?;
        let (mut take, mut both) = (vec![], vec![]);
        for f in git(&["-c", "core.quotepath=off", "diff", "--name-only", "--no-renames", &fork, &there])?.lines() {
            let at = |c: &str| git(&["rev-parse", "-q", "--verify", &format!("{c}:{f}")]).unwrap_or_default();
            let mine = if Path::new(f).is_file() { git(&["hash-object", "--", f])? } else { String::new() };
            if mine == at(&there) || f.starts_with("docs/screens/") && !mine.is_empty() {
                continue;
            }
            if mine == at(&fork) {
                take.push(f.to_string())
            } else {
                both.push(f.to_string())
            }
        }
        if !both.is_empty() {
            return Err(
                format!("Auf GitHub und auf diesem PC wurde dieselbe Datei verschieden geändert: {}. Es wurde nichts geändert.", both.join(", ")).into()
            );
        }
        names.reverse();
        Ok(Again { base, here, there, names, take })
    }

    fn ready(&self) -> Res<()> {
        if !Path::new(".git").exists() {
            show(&["init", "-q", "-b", "main"])?
        }
        git(&["config", "core.longpaths", "true"])?;
        if git(&["config", "--local", "user.email"]).is_err() {
            git(&["config", "user.name", &self.login])?;
            git(&["config", "user.email", &format!("{}+{}@users.noreply.github.com", self.id, self.login)])?;
        }
        let verb = if git(&["remote", "get-url", "origin"]).is_ok() { "set-url" } else { "add" };
        git(&["remote", verb, "origin", &remote()])?;
        Ok(())
    }
    pub fn reset(&self, version: &str) -> Res<()> {
        let tag = format!("v{version}");
        self.ready()?;
        for r in self.releases(&tag)? {
            self.ask(Method::DELETE, &format!("/repos/{NAME}/releases/{}", r["id"]), None)?;
            println!("Release {tag} gelöscht");
        }
        if !git(&["ls-remote", "origin", &format!("refs/tags/{tag}")])?.is_empty() {
            show(&["push", "-q", "origin", &format!(":refs/tags/{tag}")])?;
            println!("Tag {tag} gelöscht");
        }
        let _ = git(&["tag", "-d", &tag]);
        let _ = git(&["branch", "-D", "neuanfang"]);
        git(&["checkout", "-q", "--orphan", "neuanfang"])?;
        git(&["read-tree", "--empty"])?;
        git(&["add", "LICENSE"])?;
        git(&["commit", "-q", "-m", "Initial commit"])?;
        git(&["branch", "-M", "main"])?;
        show(&["push", "-q", "-f", "-u", "origin", "main"])?;
        println!("main enthält nur noch die Lizenz, die alten Commits sind weg");
        let _ = git(&["reflog", "expire", "--expire=now", "--all"]);
        let _ = git(&["gc", "-q", "--prune=now"]);
        Ok(())
    }

    pub fn fetch(&self, a: &Again) -> Res<()> {
        for f in &a.take {
            let there = git(&["cat-file", "-e", &format!("{}:{f}", a.there)]).is_ok();
            if there {
                show(&["checkout", "-q", &a.there, "--", f])?
            } else {
                std::fs::remove_file(f)?
            }
        }
        Ok(())
    }
    pub fn undo(&self, a: &Again) -> Res<()> {
        show(&["reset", "-q", "--soft", &a.here])
    }
    pub fn code(&self, version: &str, instead: Option<(&Again, &str)>) -> Res<()> {
        self.ready()?;
        show(&["fetch", "-q", "origin"])?;
        let (local, far) = (git(&["rev-parse", "-q", "--verify", "HEAD"]).is_ok(), git(&["rev-parse", "-q", "--verify", "origin/main"]).is_ok());
        if !local && far {
            git(&["update-ref", "refs/heads/main", "origin/main"])?;
            git(&["symbolic-ref", "HEAD", "refs/heads/main"])?;
            git(&["reset", "-q"])?;
            for f in git(&["-c", "core.quotepath=off", "ls-files", "--deleted"])?.lines() {
                git(&["checkout", "-q", "--", f])?;
            }
        }
        show(&["add", "-A"])?;
        for f in git(&["-c", "core.quotepath=off", "ls-files", "-ci", "--exclude-standard"])?.lines() {
            git(&["rm", "-q", "--cached", "--", f])?;
        }
        check()?;
        if let Some((a, name)) = instead {
            show(&["reset", "-q", "--soft", &a.base])?;
            return show(&["commit", "-q", "--allow-empty", "-m", name]);
        }
        if git(&["status", "--porcelain"])?.is_empty() {
            println!("Der Quellcode auf diesem PC ist schon eingetragen.");
        } else {
            show(&["commit", "-q", "-m", &format!("Leikora {version}")])?
        }
        if local && far && show(&["rebase", "-q", "origin/main"]).is_err() {
            let _ = git(&["rebase", "--abort"]);
            return Err("Auf GitHub wurde dieselbe Stelle geändert wie hier. Es wurde nichts hochgeladen.".into());
        }
        Ok(())
    }
    pub fn push(&self, version: &str, instead: Option<&Again>) -> Res<()> {
        let tag = format!("v{version}");
        println!("Lade den Quellcode hoch …");
        if let Some(a) = instead {
            show(&["push", "-q", "-u", &format!("--force-with-lease=refs/heads/main:{}", a.there), "origin", "HEAD:refs/heads/main"])?
        } else {
            show(&["push", "-q", "-u", "origin", "HEAD:refs/heads/main"])?
        }
        git(&["tag", "-f", "-a", &tag, "-m", &format!("Leikora {version}")])?;
        show(&["push", "-q", "-f", "origin", &format!("refs/tags/{tag}")])
    }
    pub fn dress(&self) {
        let path = format!("/repos/{NAME}");
        let pages = format!("{path}/pages");
        let site = match self.ask(Method::GET, &pages, None) {
            Ok(Some(_)) => true,
            Ok(None) => self.ask(Method::POST, &pages, Some(json!({"source": {"branch": "main", "path": "/docs"}}))).is_ok_and(|a| a.is_some()),
            Err(_) => false,
        };
        let home = if site { SITE.to_string() } else { format!("https://github.com/{NAME}/releases/latest") };
        println!(
            "{}",
            if site {
                format!("Webseite: {SITE}")
            } else {
                "Hinweis: Die Webseite schaltest du auf GitHub unter Settings, Pages ein: Branch main, Ordner /docs.".into()
            }
        );
        let todo = [
            (Method::PATCH, path.clone(), json!({"description": ABOUT, "homepage": home, "has_issues": true})),
            (Method::PUT, format!("{path}/topics"), json!({"names": TOPICS})),
            (Method::PUT, format!("{path}/private-vulnerability-reporting"), json!({})),
        ];
        for (m, p, b) in todo {
            if let Err(e) = self.ask(m, &p, Some(b)) {
                println!("Hinweis: {p} ließ sich nicht einstellen: {e}")
            }
        }
    }
    pub fn release(&self, version: &str, notes: &str, files: &[std::path::PathBuf]) -> Res<String> {
        let tag = format!("v{version}");
        for old in self.releases(&tag)? {
            self.ask(Method::DELETE, &format!("/repos/{NAME}/releases/{}", old["id"]), None)?;
        }
        let r = self
            .ask(
                Method::POST,
                &format!("/repos/{NAME}/releases"),
                Some(json!({"tag_name": tag, "name": format!("Leikora {version}"), "body": notes, "draft": true, "prerelease": false})),
            )?
            .ok_or("GitHub legt den Release nicht an")?;
        let to = r["upload_url"].as_str().and_then(|u| u.split('{').next()).ok_or("GitHub nennt keine Adresse zum Hochladen")?.to_string();
        for f in files {
            let name = f.file_name().and_then(|n| n.to_str()).ok_or("Dateiname fehlt")?;
            let data = std::fs::read(f)?;
            println!("Lade {name} hoch ({:.1} MB) …", data.len() as f64 / 1e6);
            let size = data.len() as u64;
            let a = self.send(Method::POST, &format!("{to}?name={name}"), None, Some(data))?.ok_or("Der Entwurf ist verschwunden")?;
            if a["size"].as_u64() != Some(size) {
                return Err(format!("{name} kam unvollständig an").into());
            }
        }
        let done = self
            .ask(Method::PATCH, &format!("/repos/{NAME}/releases/{}", r["id"]), Some(json!({"draft": false, "make_latest": "true"})))?
            .ok_or("Der Entwurf ist verschwunden")?;
        Ok(done["html_url"].as_str().unwrap_or("").to_string())
    }
}

pub fn check() -> Res<()> {
    let list = git(&["-c", "core.quotepath=off", "ls-files"])?;
    let user = std::env::var("USERPROFILE").unwrap_or_default().to_lowercase();
    let homes = [user.clone(), user.replace('\\', "\\\\"), user.replace('\\', "/")];
    let (mut bad, mut size, mut places) = (vec![], 0u64, BTreeSet::new());
    for f in list.lines() {
        let low = format!("/{}", f.to_lowercase());
        if NEVER.iter().any(|n| low.ends_with(n)) || ["/dist/", "/target/", "/sicherung/", "/.leikora/"].iter().any(|d| low.contains(d)) {
            bad.push(format!("{f}: gehört nicht ins Repo"));
        }
        let Ok(b) = std::fs::read(f) else { continue };
        size += b.len() as u64;
        if b.len() > 5_000_000 {
            bad.push(format!("{f}: ungewöhnlich groß"));
        }
        places.insert(f.split('/').next().unwrap_or("").to_string());
        let t = String::from_utf8_lossy(&b);
        if !f.ends_with("examples/github.rs") {
            bad.extend(SECRETS.iter().filter(|s| t.contains(s.0)).map(|s| format!("{f}: enthält {}", s.1)));
        }
        if user.len() > 4 && !b.contains(&0) && homes.iter().any(|h| t.to_lowercase().contains(h)) {
            bad.push(format!("{f}: enthält deinen Windows-Benutzerordner"));
        }
    }
    std::fs::create_dir_all("dist")?;
    std::fs::write("dist/upload.txt", &list)?;
    if !bad.is_empty() {
        let _ = git(&["reset", "-q"]);
        return Err(format!("Nichts wurde hochgeladen. Diese Dateien dürfen nicht ins Repo:\n  {}", bad.join("\n  ")).into());
    }
    println!(
        "\nInhalt des Repos: {} Dateien, {:.1} MB\n  {}\nDie vollständige Liste steht in dist\\upload.txt.",
        list.lines().count(),
        size as f64 / 1e6,
        places.into_iter().collect::<Vec<_>>().join("  ")
    );
    Ok(())
}

#[allow(unused)]
fn main() -> Res<()> {
    check()
}
