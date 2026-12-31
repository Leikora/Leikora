use crate::model::Entry;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub struct Session {
    pub key: String,
    pub platform: String,
    pub start: i64,
    pub secs: i64,
    pub idle: i64,
    pub src: String,
}
pub struct Db(Mutex<Connection>, Mutex<()>);

impl Db {
    pub fn open(p: &Path) -> Result<Self> {
        let c = Connection::open(p)?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS entries(platform TEXT, id TEXT, json TEXT NOT NULL, PRIMARY KEY(platform,id));
             CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS secrets(key TEXT PRIMARY KEY, data BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS cache(key TEXT PRIMARY KEY, at INTEGER NOT NULL, json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions(id INTEGER PRIMARY KEY, key TEXT NOT NULL, platform TEXT, start INTEGER, secs INTEGER);
             CREATE INDEX IF NOT EXISTS s_key ON sessions(key);
             CREATE TABLE IF NOT EXISTS plays(key TEXT NOT NULL, platform TEXT, at INTEGER, min INTEGER);
             CREATE TABLE IF NOT EXISTS seen(platform TEXT, id TEXT, key TEXT, at INTEGER, PRIMARY KEY(platform,id));
             CREATE TABLE IF NOT EXISTS prices(key TEXT NOT NULL, at INTEGER, price REAL, currency TEXT, shop TEXT);
             CREATE TABLE IF NOT EXISTS diary(id INTEGER PRIMARY KEY, key TEXT NOT NULL, at INTEGER, mood INTEGER, text TEXT);
             CREATE INDEX IF NOT EXISTS p_key ON prices(key);
             CREATE TABLE IF NOT EXISTS wishlist(key TEXT PRIMARY KEY, json TEXT NOT NULL);",
        )?;
        let _ = c.execute("ALTER TABLE sessions ADD COLUMN idle INTEGER NOT NULL DEFAULT 0", []);
        let _ = c.execute("ALTER TABLE sessions ADD COLUMN src TEXT NOT NULL DEFAULT ''", []);
        Ok(Self(Mutex::new(c), Mutex::new(())))
    }
    pub fn c(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn edit(&self) -> MutexGuard<'_, ()> {
        self.1.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn entries(&self) -> Result<Vec<Entry>> {
        let c = self.c();
        let mut s = c.prepare("SELECT json FROM entries")?;
        let v = s.query_map([], |r| r.get::<_, String>(0))?.flatten().filter_map(|j| serde_json::from_str(&j).ok()).collect();
        Ok(v)
    }
    pub fn entry(&self, platform: &str, id: &str) -> Result<Option<Entry>> {
        let j: Option<String> = self.c().query_row("SELECT json FROM entries WHERE platform=? AND id=?", [platform, id], |r| r.get(0)).optional()?;
        Ok(j.and_then(|j| serde_json::from_str(&j).ok()))
    }
    pub fn replace_platform(&self, platform: &str, list: &[Entry]) -> Result<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        t.execute("DELETE FROM entries WHERE platform=?", [platform])?;
        for e in list {
            t.execute("INSERT OR REPLACE INTO entries VALUES(?,?,?)", params![platform, e.id, serde_json::to_string(e)?])?;
        }
        t.commit()?;
        Ok(())
    }
    pub fn table(&self, table: &str) -> Result<Vec<(String, Value)>> {
        debug_assert!(["meta", "wishlist"].contains(&table));
        let c = self.c();
        let mut s = c.prepare(&format!("SELECT key,json FROM {table}"))?;
        let v = s
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .flatten()
            .filter_map(|(k, j)| Some((k, serde_json::from_str(&j).ok()?)))
            .collect();
        Ok(v)
    }
    pub fn put(&self, table: &str, key: &str, v: &Value) -> Result<()> {
        debug_assert!(["meta", "wishlist", "kv"].contains(&table));
        self.c().execute(&format!("INSERT OR REPLACE INTO {table} VALUES(?,?)"), params![key, v.to_string()])?;
        Ok(())
    }
    pub fn row(&self, table: &str, key: &str) -> Result<Option<Value>> {
        debug_assert!(["meta", "wishlist"].contains(&table));
        let j: Option<String> = self.c().query_row(&format!("SELECT json FROM {table} WHERE key=?"), [key], |r| r.get(0)).optional()?;
        Ok(j.and_then(|j| serde_json::from_str(&j).ok()))
    }
    pub fn forget(&self, prefix: &str) -> Result<()> {
        self.c().execute("DELETE FROM cache WHERE substr(key,1,?)=?", params![prefix.chars().count() as i64, prefix])?;
        Ok(())
    }
    pub fn del(&self, table: &str, key: &str) -> Result<()> {
        debug_assert!(["meta", "wishlist", "kv", "secrets", "cache"].contains(&table));
        self.c().execute(&format!("DELETE FROM {table} WHERE key=?"), [key])?;
        Ok(())
    }
    pub fn kv<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let j: Option<String> = self.c().query_row("SELECT json FROM kv WHERE key=?", [key], |r| r.get(0)).optional().ok()?;
        serde_json::from_str(&j?).ok()
    }
    pub fn set_kv<T: Serialize>(&self, key: &str, v: &T) -> Result<()> {
        self.put("kv", key, &serde_json::to_value(v)?)
    }

    pub fn secret(&self, key: &str) -> Option<Value> {
        let b: Option<Vec<u8>> = self.c().query_row("SELECT data FROM secrets WHERE key=?", [key], |r| r.get(0)).optional().ok()?;
        serde_json::from_slice(&crate::sys::unprotect(&b?).ok()?).ok()
    }
    pub fn set_secret(&self, key: &str, v: &Value) -> Result<()> {
        let b = crate::sys::protect(v.to_string().as_bytes())?;
        self.c().execute("INSERT OR REPLACE INTO secrets VALUES(?,?)", params![key, b])?;
        Ok(())
    }

    pub fn renew_secret(&self, key: &str, v: &Value) -> Result<()> {
        self.c().execute("UPDATE secrets SET data=? WHERE key=?", params![crate::sys::protect(v.to_string().as_bytes())?, key])?;
        Ok(())
    }

    pub fn cached(&self, key: &str, max_age: i64) -> Option<Value> {
        let (at, j): (i64, String) = self.c().query_row("SELECT at,json FROM cache WHERE key=?", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
        if crate::sys::now() - at > max_age {
            return None;
        }
        serde_json::from_str(&j).ok()
    }

    pub fn cached_all(&self, prefix: &str) -> Result<Vec<(String, Value)>> {
        let c = self.c();
        let mut s = c.prepare("SELECT substr(key,?1),json FROM cache WHERE substr(key,1,?2)=?3")?;
        let v = s
            .query_map(params![prefix.len() as i64 + 1, prefix.len() as i64, prefix], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .flatten()
            .filter_map(|(k, j)| Some((k, serde_json::from_str(&j).ok()?)))
            .collect();
        Ok(v)
    }
    pub fn cache(&self, key: &str, v: &Value) {
        let _ = self.c().execute("INSERT OR REPLACE INTO cache VALUES(?,?,?)", params![key, crate::sys::now(), v.to_string()]);
    }
    pub fn drop_tokens(&self) {
        let _ = self.c().execute(
            "DELETE FROM kv WHERE (key LIKE 'sync_%' OR key LIKE 'told_%' OR key='notices') AND (json LIKE '%access_token=%' OR json LIKE '%refresh_token=%' OR json LIKE '%client_secret=%')",
            [],
        );
    }
    pub fn age_cache(&self, secs: i64) {
        let _ = self.c().execute("UPDATE cache SET at=at-?", [secs]);
    }
    pub fn prune_cache(&self) {
        let _ = self.c().execute("DELETE FROM cache WHERE at < ?", [crate::sys::now() - 60 * 86400]);
        let _ = self.c().execute("DELETE FROM cache WHERE at < ? AND (substr(key,1,4)='br2_' OR substr(key,1,7)='sorted_')", [crate::sys::now() - 3 * 86400]);
    }
    pub fn diary(&self) -> Result<Vec<Value>> {
        let c = self.c();
        let mut s = c.prepare("SELECT id,key,at,mood,text FROM diary ORDER BY at DESC")?;
        let v = s.query_map(
            [],
            |r| Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "key": r.get::<_, String>(1)?, "at": r.get::<_, i64>(2)?, "mood": r.get::<_, i64>(3)?, "text": r.get::<_, String>(4)?
            }))
        )?.flatten().collect();
        Ok(v)
    }
    pub fn diary_set(&self, id: Option<i64>, key: &str, at: i64, mood: i64, text: &str) -> Result<()> {
        self.c().execute("INSERT OR REPLACE INTO diary VALUES(?,?,?,?,?)", params![id, key, at, mood, text])?;
        Ok(())
    }
    pub fn diary_del(&self, id: i64) -> Result<()> {
        self.c().execute("DELETE FROM diary WHERE id=?", [id])?;
        Ok(())
    }
    pub fn meta(&self, key: &str) -> Result<Value> {
        let j: Option<String> = self.c().query_row("SELECT json FROM meta WHERE key=?", [key], |r| r.get(0)).optional()?;
        Ok(j.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or(serde_json::json!({})))
    }
    pub fn rename(&self, old: &str, new: &str, alone: bool) -> Result<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        for table in ["sessions", "plays", "seen"] {
            t.execute(&format!("UPDATE {table} SET key=? WHERE key=? AND platform='manual'"), [new, old])?;
        }
        if alone {
            t.execute("UPDATE diary SET key=? WHERE key=?", [new, old])?;
            let get = |k: &str| -> Result<Option<Value>> {
                let j: Option<String> = t.query_row("SELECT json FROM meta WHERE key=?", [k], |r| r.get(0)).optional()?;
                Ok(j.and_then(|j| serde_json::from_str(&j).ok()))
            };
            if let Some(mut mine) = get(old)? {
                let there = get(new)?.unwrap_or(serde_json::json!({}));
                if let Some(o) = mine.as_object_mut() {
                    ["auto", "sid", "gdb"].iter().for_each(|k| drop(o.remove(*k)));
                    for (k, v) in there.as_object().into_iter().flatten() {
                        if o.get(k).is_none_or(Value::is_null) {
                            o.insert(k.clone(), v.clone());
                        }
                    }
                }
                t.execute("INSERT OR REPLACE INTO meta VALUES(?,?)", params![new, mine.to_string()])?;
                t.execute("DELETE FROM meta WHERE key=?", [old])?;
            }
        }
        t.commit()?;
        Ok(())
    }
    pub fn add_play(&self, key: &str, platform: &str, at: i64, min: i64) -> Result<()> {
        self.c().execute("INSERT INTO plays VALUES(?,?,?,?)", params![key, platform, at, min])?;
        Ok(())
    }
    pub fn seen(&self, platform: &str, id: &str, key: &str, at: i64) -> Result<()> {
        self.c().execute("INSERT OR IGNORE INTO seen VALUES(?,?,?,?)", params![platform, id, key, at])?;
        Ok(())
    }
    pub fn knows(&self, platform: &str) -> Result<bool> {
        Ok(self.c().query_row("SELECT EXISTS(SELECT 1 FROM seen WHERE platform=?)", [platform], |r| r.get(0))?)
    }

    pub fn sessions(&self) -> Result<Vec<Session>> {
        let c = self.c();
        let mut s = c.prepare("SELECT key,platform,start,secs,idle,src FROM sessions WHERE key NOT LIKE '#%' ORDER BY start")?;
        let v = s
            .query_map([], |r| Ok(Session { key: r.get(0)?, platform: r.get(1)?, start: r.get(2)?, secs: r.get(3)?, idle: r.get(4)?, src: r.get(5)? }))?
            .flatten()
            .collect();
        Ok(v)
    }
    pub fn add_found(&self, src: &str, l: &[(String, i64, i64)]) -> Result<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        for (key, start, secs) in l {
            t.execute("INSERT INTO sessions(key,platform,start,secs,src) VALUES(?1,?2,?3,?4,?2)", params![key, src, start, secs])?;
        }
        t.commit()?;
        Ok(())
    }
    pub fn set_days(&self, src: &str, l: &[(String, i64, i64)]) -> Result<()> {
        for (key, start, _) in l {
            self.c().execute("DELETE FROM sessions WHERE src=? AND key=? AND start=?", params![src, key, start])?;
        }
        self.add_found(src, l)
    }
    pub fn take_nameless(&self, names: &std::collections::HashMap<String, String>) -> Result<Vec<crate::history::Run>> {
        let l: Vec<(i64, String, i64, i64)> = {
            let c = self.c();
            let mut s = c.prepare("SELECT id,substr(key,2),start,secs FROM sessions WHERE key LIKE '#%'")?;
            let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.flatten().collect();
            v
        };
        let mut out = vec![];
        for (id, app, start, secs) in l.into_iter().filter(|x| names.contains_key(&x.1)) {
            self.c().execute("DELETE FROM sessions WHERE id=?", [id])?;
            out.push(crate::history::Run { app, start, end: start + secs })
        }
        Ok(out)
    }
    pub fn drop_found(&self, src: &str) -> Result<()> {
        self.c().execute("DELETE FROM sessions WHERE src=?", [src])?;
        Ok(())
    }

    pub fn plays(&self) -> Result<Vec<(String, String, i64, i64)>> {
        self.rows4("SELECT key,platform,at,min FROM plays ORDER BY at")
    }

    pub fn play_ends(&self) -> Result<Vec<(String, String, i64, i64)>> {
        self.rows4("SELECT key,platform,MAX(at),0 FROM plays GROUP BY key,platform")
    }

    pub fn added(&self) -> Result<Vec<(String, String, i64, i64)>> {
        self.rows4("SELECT key,platform,at,0 FROM seen WHERE at>0 ORDER BY at")
    }
    fn rows4(&self, q: &str) -> Result<Vec<(String, String, i64, i64)>> {
        let c = self.c();
        let mut s = c.prepare(q)?;
        let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.flatten().collect();
        Ok(v)
    }

    pub fn add_price(&self, key: &str, price: f64, currency: &str, shop: &str) -> Result<()> {
        let now = crate::sys::now();
        let c = self.c();
        let last: Option<(i64, i64, f64)> = c
            .query_row("SELECT rowid,at,price FROM prices WHERE key=? AND currency=? ORDER BY at DESC LIMIT 1", [key, currency], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        match last {
            Some((id, at, p)) if at / 86400 == now / 86400 => {
                if price < p {
                    c.execute("UPDATE prices SET price=?,shop=? WHERE rowid=?", params![price, shop, id])?;
                }
            }
            _ => {
                c.execute("INSERT INTO prices VALUES(?,?,?,?,?)", params![key, now, price, currency, shop])?;
            }
        }
        Ok(())
    }

    pub fn prices(&self, key: &str, currency: &str) -> Result<Vec<(i64, f64, String)>> {
        let c = self.c();
        let mut s = c.prepare("SELECT at,price,shop FROM prices WHERE key=? AND currency=? AND at>? ORDER BY at")?;
        let v = s.query_map(params![key, currency, crate::sys::now() - 730 * 86400], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.flatten().collect();
        Ok(v)
    }
    pub fn add_session(&self, key: &str, platform: &str, start: i64, secs: i64) -> Result<i64> {
        let c = self.c();
        c.execute("INSERT INTO sessions(key,platform,start,secs) VALUES(?,?,?,?)", params![key, platform, start, secs])?;
        Ok(c.last_insert_rowid())
    }
    pub fn set_session(&self, id: i64, secs: i64, idle: i64) -> Result<()> {
        self.c().execute("UPDATE sessions SET secs=?,idle=? WHERE id=?", [secs, idle, id])?;
        Ok(())
    }
}
