use crate::{
    http::{fine, send, J},
    platforms::Ctx,
};
use anyhow::Result;
use serde_json::{json, Value};

pub const REPO: &str = "https://github.com/Leikora/Leikora";

fn parts(v: &str) -> Vec<u64> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    v.split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
}
pub fn newer(new: &str, old: &str) -> bool {
    let (a, b) = (parts(new), parts(old));
    let n = a.len().max(b.len());
    let get = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..n).map(|i| get(&a, i).cmp(&get(&b, i))).find(|o| o.is_ne()) == Some(std::cmp::Ordering::Greater)
}

pub fn latest(ctx: &Ctx, fresh: bool) -> Result<Value> {
    if crate::sys::packaged().is_some() {
        return Ok(json!({"now": env!("CARGO_PKG_VERSION"), "newer": false, "store": true}));
    }
    let v = match ctx.db.cached("app_release", if fresh { 60 } else { 20 * 3600 }) {
        Some(v) => v,
        None => {
            let r = send(ctx.http.get("https://api.github.com/repos/Leikora/Leikora/releases/latest").header("accept", "application/vnd.github+json"))?;
            let v = if r.status().as_u16() == 404 {
                Value::Null
            } else {
                let v: Value = fine(r)?.json()?;
                json!({"version": v.s("/tag_name").trim_start_matches('v'), "notes": v["body"], "at": v["published_at"].as_str().and_then(crate::platforms::iso)})
            };
            ctx.db.cache("app_release", &v);
            v
        }
    };
    let now = env!("CARGO_PKG_VERSION");
    let new = v.s("/version");
    Ok(json!({"now": now, "version": v["version"], "notes": v["notes"], "at": v["at"], "newer": newer(&new, now), "url": format!("{REPO}/releases/latest")}))
}

#[test]
fn reihenfolge() {
    assert!(newer("v0.8.0", "0.7.0") && newer("0.7.1", "0.7") && newer("0.10.0", "0.9.9"));
    assert!(!newer("0.7.0", "0.7.0") && !newer("0.6.9", "0.7.0") && !newer("", "0.7.0"));
}
