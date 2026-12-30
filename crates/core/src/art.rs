use crate::{
    http::{send, Http},
    sys,
};
use anyhow::{bail, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex, MutexGuard,
    },
    time::{Duration, SystemTime},
};

const LIMIT: u64 = 600_000_000;
const MOST: u64 = 15_000_000;
const DAY: i64 = 86400;
const LINES: usize = 10;

pub type Picture = (String, Vec<u8>);
pub struct Art {
    dir: PathBuf,
    busy: Mutex<HashSet<String>>,
    free: Condvar,
    stale: Mutex<HashSet<String>>,
    ahead: AtomicBool,
    wanted: Mutex<Option<Vec<Vec<String>>>>,
}
enum Hit {
    Good(Picture, bool),
    Missing,
    Unknown,
}

fn kind(head: &str, b: &[u8]) -> Option<String> {
    let known = match b {
        [0xff, 0xd8, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => head.split(';').next().unwrap_or("").trim(),
    };
    known.starts_with("image/").then(|| known.to_string())
}

impl Art {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.join("bilder"),
            busy: Default::default(),
            free: Condvar::new(),
            stale: Default::default(),
            ahead: Default::default(),
            wanted: Default::default(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, HashSet<String>> {
        self.busy.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn file(&self, url: &str) -> PathBuf {
        let h: String = Sha256::digest(url.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
        self.dir.join(&h[..2]).join(&h[2..])
    }
    fn stored(&self, url: &str) -> Hit {
        let p = self.file(url);
        let Ok(b) = std::fs::read(&p) else { return Hit::Unknown };
        let Some(end) = b.iter().take(120).position(|c| *c == b'\n') else { return Hit::Unknown };
        let head = String::from_utf8_lossy(&b[..end]).into_owned();
        let Some((at, kind)) = head.split_once(' ') else { return Hit::Unknown };
        let age = sys::now() - at.parse::<i64>().unwrap_or(0);
        if kind == "-" {
            return if age < 3 * DAY { Hit::Missing } else { Hit::Unknown };
        }
        if let Ok(f) = std::fs::metadata(&p).and_then(|m| m.modified()).map(|t| t.elapsed().is_ok_and(|d| d.as_secs() > DAY as u64)) {
            if f {
                let _ = std::fs::File::options().write(true).open(&p).and_then(|f| f.set_modified(SystemTime::now()));
            }
        }
        Hit::Good((kind.to_string(), b[end + 1..].to_vec()), age > 30 * DAY)
    }
    fn store(&self, url: &str, kind: &str, body: &[u8]) -> Result<()> {
        let p = self.file(url);
        std::fs::create_dir_all(p.parent().unwrap_or(&self.dir))?;
        let part = p.with_extension("neu");
        std::fs::write(&part, [format!("{} {kind}\n", sys::now()).as_bytes(), body].concat())?;
        Ok(std::fs::rename(part, p)?)
    }
    pub fn live(http: &Http, url: &str) -> Result<Option<Picture>> {
        if !url.starts_with("https://") {
            return Ok(None);
        }
        let r = send(http.get(url).header("accept", "image/webp,image/png,image/jpeg,image/*;q=0.8"))?;
        if [404, 410].contains(&r.status().as_u16()) {
            return Ok(None);
        }
        if !r.status().is_success() || r.content_length().unwrap_or(0) > MOST {
            bail!("Bild nicht erhalten")
        }
        let head = r.headers().get("content-type").and_then(|t| t.to_str().ok()).unwrap_or("").to_string();
        let mut b = vec![];
        std::io::Read::read_to_end(&mut std::io::Read::take(r, MOST + 1), &mut b)?;
        let Some(k) = kind(&head, &b).filter(|_| !b.is_empty() && b.len() as u64 <= MOST) else { bail!("Kein Bild") };
        Ok(Some((k, b)))
    }
    fn fetch(&self, http: &Http, url: &str) -> Result<Option<Picture>> {
        let p = Self::live(http, url)?;
        match &p {
            Some((k, b)) => self.store(url, k, b)?,
            None => self.store(url, "-", b"")?,
        }
        Ok(p)
    }
    pub fn get(&self, http: &Http, url: &str) -> Option<Picture> {
        if !url.starts_with("https://") {
            return None;
        }
        match self.stored(url) {
            Hit::Good(p, old) => {
                if old {
                    self.stale.lock().unwrap_or_else(|e| e.into_inner()).insert(url.to_string());
                }
                return Some(p);
            }
            Hit::Missing => return None,
            Hit::Unknown => {}
        }
        let mut busy = self.lock();
        let mut waited = false;
        while busy.contains(url) || busy.len() >= LINES {
            waited |= busy.contains(url);
            busy = self.free.wait_timeout(busy, Duration::from_secs(30)).unwrap_or_else(|e| e.into_inner()).0;
        }
        if waited {
            match self.stored(url) {
                Hit::Good(p, _) => return Some(p),
                Hit::Missing => return None,
                Hit::Unknown => {}
            }
        }
        busy.insert(url.to_string());
        drop(busy);
        let r = self.fetch(http, url);
        self.lock().remove(url);
        self.free.notify_all();
        r.unwrap_or_default()
    }
    pub fn renew(&self, http: &Http) {
        let l = std::mem::take(&mut *self.stale.lock().unwrap_or_else(|e| e.into_inner()));
        for u in l {
            let _ = self.fetch(http, &u);
        }
    }
    fn want(&self) -> MutexGuard<'_, Option<Vec<Vec<String>>>> {
        self.wanted.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn kept(&self, url: &str) -> Option<bool> {
        let mut head = [0u8; 40];
        let n = std::fs::File::open(self.file(url)).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).ok()?;
        let (at, kind) = std::str::from_utf8(&head[..n.min(16)]).ok()?.split_once(' ')?;
        let good = !kind.starts_with('-');
        (good || sys::now() - at.parse::<i64>().ok()? < 3 * DAY).then_some(good)
    }
    pub fn ahead(&self, http: &Http, lists: Vec<Vec<String>>) {
        *self.want() = Some(lists);
        if self.ahead.swap(true, Ordering::SeqCst) {
            return;
        }
        loop {
            let Some(lists) = self.want().take() else { break };
            let next = Mutex::new(lists.iter());
            std::thread::scope(|s| {
                for _ in 0..4 {
                    s.spawn(|| loop {
                        let Some(l) = next.lock().unwrap_or_else(|e| e.into_inner()).next().filter(|_| self.want().is_none()) else { break };
                        l.iter().find(|u| self.kept(u).unwrap_or_else(|| self.get(http, u).is_some()));
                    });
                }
            });
        }
        self.ahead.store(false, Ordering::SeqCst);
        if self.want().is_some() {
            let l = self.want().take().unwrap_or_default();
            self.ahead(http, l)
        }
    }
    fn files(&self) -> Vec<(SystemTime, u64, PathBuf)> {
        let list = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        list(&self.dir)
            .iter()
            .flat_map(|d| list(d))
            .filter_map(|p| {
                let m = std::fs::metadata(&p).ok()?;
                Some((m.modified().ok()?, m.len(), p))
            })
            .collect()
    }
    pub fn size(&self) -> u64 {
        self.files().iter().map(|f| f.1).sum()
    }
    pub fn trim(&self, limit: Option<u64>) {
        let limit = limit.unwrap_or(LIMIT);
        let mut l = self.files();
        let mut sum: u64 = l.iter().map(|f| f.1).sum();
        if sum <= limit {
            return;
        }
        l.sort();
        for (_, n, p) in l {
            if sum <= limit / 5 * 4 {
                break;
            }
            if std::fs::remove_file(p).is_ok() {
                sum -= n
            }
        }
    }
}

#[test]
fn bildspeicher() {
    let d = std::env::temp_dir().join(format!("leikora-bilder-{}", std::process::id()));
    let (a, off) = (Art::new(&d), Http::new(Some("http://127.0.0.1:9".into())).unwrap());
    let u = "https://x.de/a.jpg";
    assert!(a.get(&off, u).is_none() && a.size() == 0, "ohne Netz wird nichts gemerkt");
    a.store(u, "image/jpeg", b"\xff\xd8bild").unwrap();
    assert_eq!(a.get(&off, u), Some(("image/jpeg".into(), b"\xff\xd8bild".to_vec())));
    a.store("https://x.de/b.jpg", "-", b"").unwrap();
    assert!(matches!(a.stored("https://x.de/b.jpg"), Hit::Missing));
    std::fs::write(a.file(u), b"5 image/png\nalt").unwrap();
    assert_eq!(a.get(&off, u), Some(("image/png".into(), b"alt".to_vec())), "veraltet ist besser als nichts");
    assert_eq!(
        (kind("text/html", b"<html>"), kind("", b"GIF8"), kind("image/svg+xml; charset=x", b"<svg")),
        (None, Some("image/gif".into()), Some("image/svg+xml".into()))
    );
    assert!(a.get(&off, "http://x.de/a.jpg").is_none());
    assert_eq!((a.kept(u), a.kept("https://x.de/b.jpg"), a.kept("https://x.de/c.jpg")), (Some(true), Some(false), None));
    a.ahead(&off, vec![vec!["https://x.de/c.jpg".into(), u.into()]]);
    assert!(a.want().is_none() && !a.ahead.load(Ordering::SeqCst));
    a.trim(Some(0));
    assert_eq!(a.size(), 0);
    std::fs::remove_dir_all(&d).ok();
}
