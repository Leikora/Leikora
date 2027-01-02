use super::*;
use crate::platforms::HAS_FRIENDS;

const NONE: &str = "Diese Plattform nennt keine Freunde";

impl Engine {
    pub(super) fn mates(&self, a: &Value) -> Result<Value> {
        if let Some(id) = a["platform"].as_str() {
            return self.mates_of(id, a["fresh"] == true);
        }
        let db = &self.ctx.db;
        let from: Vec<Value> = HAS_FRIENDS.iter().filter(|p| self.connected(p)).map(|p| self.last_mates(p)).collect();
        Ok(json!({"from": from, "links": self.mate_links(), "watch": db.kv::<Vec<String>>("mate_watch").unwrap_or_default()}))
    }
    fn last_mates(&self, id: &str) -> Value {
        self.ctx.db.cached(&format!("mates_{id}"), 14 * 86400).unwrap_or_else(|| json!({"platform": id, "at": 0, "list": []}))
    }
    fn mates_of(&self, id: &str, fresh: bool) -> Result<Value> {
        let c = self.conn(id).ok().filter(|_| HAS_FRIENDS.contains(&id)).context(NONE)?;
        let old = self.last_mates(id);
        let bare = old.arr("/list").iter().all(|f| f["state"].is_null());
        let wait = if fresh {
            10
        } else if old["error"].is_string() {
            600
        } else if bare && (id == "ea" || old["why"].is_string() && id != "epic") {
            1800
        } else {
            50
        };
        if !self.connected(id) || old["at"].as_i64() > Some(sys::now() - wait) {
            return Ok(old);
        }
        let Some(_busy) = self.busy(&format!("mates_{id}")) else { return Ok(old) };
        let ask = || c.friends(&self.ctx)?.ok_or_else(|| AuthExpired.into());
        let new = match self.signed(id, ask) {
            Ok(l) => {
                if let Some(h) = self.ctx.db.cached(&format!("mates_{id}_how"), 600).filter(|_| self.ctx.db.cached("mates_told", 3600).is_none()) {
                    self.ctx.db.cache("mates_told", &json!(1));
                    report::note(&self.dir, &format!("mates {id}: Spiele {}", h.as_str().unwrap_or("")))
                }
                let why = self.ctx.db.cached(&format!("mates_{id}_why"), 86400).filter(|_| l.iter().all(|f| f.state.is_none()));
                if let Some(w) = &why {
                    report::note(&self.dir, &format!("mates {id}: Status {}", w.as_str().unwrap_or("")))
                }
                json!({"platform": id, "at": sys::now(), "list": l, "why": why})
            }
            Err(e) => {
                report::note(&self.dir, &format!("mates {id}: {e:#}"));
                let mut l = old["list"].clone();
                for f in l.as_array_mut().into_iter().flatten() {
                    (f["state"], f["game"]) = (Value::Null, Value::Null)
                }
                json!({"platform": id, "at": sys::now(), "list": l, "auth": e.is::<AuthExpired>(), "error": words::speak(&self.ctx.region().2, &format!("{e:#}"))})
            }
        };
        if self.connected(id) {
            self.tell_mates(id, &old, &new);
            self.ctx.db.cache(&format!("mates_{id}"), &new);
        }
        Ok(new)
    }
    fn tell_mates(&self, id: &str, old: &Value, new: &Value) {
        let watch: Vec<String> = self.ctx.db.kv("mate_watch").unwrap_or_default();
        if watch.is_empty() || old["at"].as_i64() < Some(sys::now() - 900) {
            return;
        }
        let here = |s: &str| ["online", "away"].contains(&s);
        let links = self.mate_links();
        for f in new.arr("/list").iter().filter(|f| here(&f.s("/state"))) {
            let key = format!("{id}:{}", f.s("/id"));
            let was = old.arr("/list").iter().find(|o| o["id"] == f["id"]).map(|o| o.s("/state")).unwrap_or_default();
            let elsewhere = links.iter().filter(|l| l.contains(&key)).flatten().filter(|k| **k != key).any(|k| {
                let (p, i) = k.split_once(':').unwrap_or_default();
                self.last_mates(p).arr("/list").iter().any(|o| o.s("/id") == i && here(&o.s("/state")))
            });
            if !watch.contains(&key) || was != "offline" || elsewhere {
                continue;
            }
            let on = self.ctx.pick("Online now", "Jetzt online");
            let name = self.conn(id).map(|c| c.info().name).unwrap_or_default();
            let text = [format!("{on}, {name}"), f.s("/game")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ");
            self.tell("mate", &f.s("/name"), &text, json!({"view": "mates"}))
        }
    }
    fn mate_links(&self) -> Vec<Vec<String>> {
        self.ctx.db.kv("mate_links").unwrap_or_default()
    }
    pub(super) fn mate_watch(&self, ids: &[String], on: bool) -> Result<Value> {
        let mut l: Vec<String> = self.ctx.db.kv("mate_watch").unwrap_or_default();
        l.retain(|k| !ids.contains(k));
        if on {
            l.extend(ids.iter().cloned())
        }
        self.ctx.db.set_kv("mate_watch", &l)?;
        self.mates(&json!({}))
    }
    pub(super) fn mate_link(&self, ids: &[String], on: bool) -> Result<Value> {
        let (hit, mut l): (Vec<_>, Vec<_>) = self.mate_links().into_iter().partition(|g| g.iter().any(|k| ids.contains(k)));
        if on {
            let mut one: Vec<String> = ids.to_vec();
            one.extend(hit.into_iter().flatten());
            let mut seen = HashSet::new();
            one.retain(|k| seen.insert(k.clone()));
            let mut watch: Vec<String> = self.ctx.db.kv("mate_watch").unwrap_or_default();
            if one.iter().any(|k| watch.contains(k)) {
                watch.extend(one.iter().filter(|k| !watch.contains(k)).cloned().collect::<Vec<_>>());
                self.ctx.db.set_kv("mate_watch", &watch)?
            }
            l.push(one)
        } else {
            l.extend(hit.into_iter().map(|mut g| {
                g.retain(|k| !ids.contains(k));
                g
            }))
        }
        l.retain(|g| g.len() > 1);
        self.ctx.db.set_kv("mate_links", &l)?;
        self.mates(&json!({}))
    }
    pub(super) fn mate_open(&self, platform: &str, id: &str, name: &str) -> Result<Value> {
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            bail!("Ungültige Nummer")
        }
        let u = match platform {
            "steam" => format!("steam://friends/message/{id}"),
            "xbox" => format!("https://www.xbox.com/play/user/{}", enc(name)),
            "gog" => format!("https://www.gog.com/u/{}", enc(name)),
            "epic" => format!("https://store.epicgames.com/u/{id}"),
            _ => bail!(NONE),
        };
        sys::open(&u)?;
        Ok(Value::Null)
    }
}
