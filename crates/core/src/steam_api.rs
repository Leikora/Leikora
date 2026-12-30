use crate::{
    http::{json, J},
    platforms::Ctx,
};
use anyhow::Result;
use serde_json::{json, Map, Value};

const ASSETS: &str = "https://shared.steamstatic.com/store_item_assets/";

pub fn image(id: &str, file: &str) -> String {
    format!("{ASSETS}steam/apps/{id}/{file}")
}
pub fn file(path: &str) -> String {
    format!("{ASSETS}{path}")
}
pub fn asset(item: &Value, name: &str) -> Option<String> {
    let (n, f) = (item.s(&format!("/assets/{name}")), item.s("/assets/asset_url_format"));
    (!n.is_empty() && !f.is_empty()).then(|| file(&f.replace("${FILENAME}", &n)))
}

pub fn ask(ctx: &Ctx, method: &str, input: Value) -> Result<Value> {
    Ok(json(ctx.http.get(&format!("https://api.steampowered.com/{method}/v1/")).query(&[("input_json", input.to_string())]))?["response"].take())
}
fn context(ctx: &Ctx) -> Value {
    json!({"language": "english", "country_code": ctx.region().0})
}
pub fn query(ctx: &Ctx, query: Value, data: Value) -> Result<Value> {
    ask(ctx, "IStoreQueryService/Query", json!({"query": query, "context": context(ctx), "data_request": data}))
}
pub fn items<S: AsRef<str>>(ctx: &Ctx, ids: &[S], data: Value) -> Result<Vec<Value>> {
    let ids: Vec<Value> = ids.iter().filter_map(|i| i.as_ref().parse::<u64>().ok()).map(|i| json!({"appid": i})).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    Ok(ask(ctx, "IStoreBrowseService/GetItems", json!({"ids": ids, "context": context(ctx), "data_request": data}))?.arr("/store_items").to_vec())
}

pub fn remember(ctx: &Ctx, store: &str, ids: &[String], data: Value, none: Value, pick: impl Fn(&Value) -> Value) -> Map<String, Value> {
    let mut known: Map<String, Value> = ctx.db.cached(store, 30 * 86400).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if known.get("@").and_then(Value::as_i64).unwrap_or(0) < crate::sys::now() - 30 * 86400 {
        known.clear();
        known.insert("@".into(), json!(crate::sys::now()));
    }
    let missing: Vec<&String> = ids.iter().filter(|i| !known.contains_key(*i)).collect();
    if missing.is_empty() || crate::store::kept_only() {
        return known;
    }
    for part in missing.chunks(50) {
        let Ok(found) = items(ctx, part, data.clone()) else { break };
        for i in found {
            known.insert(i.s("/appid"), pick(&i));
        }
        for i in part {
            known.entry((*i).clone()).or_insert(none.clone());
        }
    }
    ctx.db.cache(store, &Value::Object(known.clone()));
    known
}
