use crate::{browse, http::J, model::norm, platforms::Ctx, store};
use anyhow::Result;
use serde_json::{json, Map, Value};

pub fn all(ctx: &Ctx) -> Vec<Value> {
    ctx.db.kv("studios").unwrap_or_default()
}
pub fn games(ctx: &Ctx, name: &str) -> Result<Vec<Value>> {
    let v = store::cached(ctx, &format!("studio_{}_{}", ctx.region().0, norm(name)), 5 * 3600, || Ok(json!(browse::by_studio(ctx, name)?)))?;
    Ok(v.as_array().cloned().unwrap_or_default())
}
fn state(l: &[Value]) -> Value {
    Value::Object(l.iter().map(|i| (i.s("/steam"), json!([i["soon"], i["date"], i["prec"], i["cut"]]))).collect::<Map<_, _>>())
}

pub fn follow(ctx: &Ctx, name: &str, on: bool) -> Result<Vec<Value>> {
    let seen = if on { games(ctx, name).ok().map(|l| state(&l)) } else { None };
    let _edit = ctx.db.edit();
    let mut l = all(ctx);
    l.retain(|s| norm(&s.s("/name")) != norm(name));
    if on {
        l.push(json!({"name": name, "seen": seen}))
    }
    ctx.db.set_kv("studios", &l)?;
    Ok(l)
}

pub fn changes(ctx: &Ctx) -> Vec<(String, &'static str, Value)> {
    let mut out = vec![];
    for s in all(ctx) {
        let name = s.s("/name");
        let Ok(l) = games(ctx, &name) else { continue };
        if l.is_empty() && s["seen"].as_object().is_some_and(|m| !m.is_empty()) {
            continue;
        }
        let new = state(&l);
        if s["seen"].is_object() {
            for i in &l {
                let (was, soon) = (&s["seen"][i.s("/steam")], i["soon"] == true);
                let kind = match () {
                    _ if was.is_null() => Some(if soon { "new" } else { "out" }),
                    _ if was[0] == true && !soon => Some("out"),
                    _ if soon && i["prec"] != "open" && (was[1] != i["date"] || was[2] != i["prec"]) => Some("date"),
                    _ if i["cut"].as_i64().unwrap_or(0) > was[3].as_i64().unwrap_or(0) => Some("sale"),
                    _ => None,
                };
                out.extend(kind.map(|k| (name.clone(), k, i.clone())))
            }
        }
        let _edit = ctx.db.edit();
        let mut now = all(ctx);
        if let Some(x) = now.iter_mut().find(|x| x["name"] == s["name"]) {
            x["seen"] = new;
            let _ = ctx.db.set_kv("studios", &now);
        }
    }
    out
}
