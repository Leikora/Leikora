use super::*;
use crate::sys::*;
use serde_json::json;

pub struct Itch;
fn db() -> Option<rusqlite::Connection> {
    amazon::ro(&env_dir("APPDATA")?.join("itch").join("db").join("butler.db"))
}

impl Connector for Itch {
    fn info(&self) -> PlatformInfo {
        info("itch", "itch.io", "#fa5c5c", false, "Liest die Spiele aus der itch-App. Einmal dort anmelden genügt.")
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "itch", processes: &["itch.exe"], settle: 5 })
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let Some(c) = db() else { return Ok(vec![]) };
        let mut s =
            c.prepare("SELECT c.id, g.id, g.title, g.cover_url, g.url, c.seconds_run, c.installed_size FROM caves c JOIN games g ON g.id = c.game_id")?;
        let v = s
            .query_map([], |r| {
                Ok(Entry {
                    platform: "itch".into(),
                    id: r.get::<_, i64>(1)?.to_string(),
                    title: r.get(2)?,
                    cover: r.get(3)?,
                    owned: true,
                    installed: true,
                    playtime_min: r.get::<_, Option<i64>>(5)?.unwrap_or(0).max(0) as u64 / 60,
                    size: r.get::<_, Option<i64>>(6)?.map(|s| s.max(0) as u64),
                    extra: json!({"cave": r.get::<_, String>(0)?, "url": r.get::<_, Option<String>>(4)?}),
                    ..Default::default()
                })
            })?
            .flatten()
            .collect();
        Ok(v)
    }
    fn owned(&self, _: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(c) = db() else { return Ok(None) };
        let mut s = c.prepare("SELECT DISTINCT g.id, g.title, g.cover_url, g.url FROM download_keys k JOIN games g ON g.id = k.game_id")?;
        let v = s
            .query_map([], |r| {
                Ok(Entry {
                    platform: "itch".into(),
                    id: r.get::<_, i64>(0)?.to_string(),
                    title: r.get(1)?,
                    cover: r.get(2)?,
                    owned: true,
                    extra: json!({"url": r.get::<_, Option<String>>(3)?}),
                    ..Default::default()
                })
            })?
            .flatten()
            .collect();
        Ok(Some(v))
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        let cave = e.extra["cave"].as_str();
        Ok(Launch::uri(match (a, cave) {
            (Action::Play, Some(c)) => format!("itch://caves/{c}/launch"),
            (Action::Store, _) if e.extra["url"].is_string() => e.extra["url"].as_str().unwrap().to_string(),
            _ => format!("itch://games/{}", e.id),
        }))
    }
}
