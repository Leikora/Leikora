use crate::{
    http::J,
    model::norm,
    platforms::Ctx,
    steam_api,
    store::{cached, steam_id},
};
use anyhow::{bail, Result};
use serde_json::{json, Value};

const REVIEWS: &str = "IUserReviewsService/GetAppReviews";

pub fn playtimes(ctx: &Ctx, title: &str, steam: &str) -> Result<Value> {
    cached(ctx, &format!("len_{}", norm(title)), 60 * 86400, || {
        let Some(id) = Some(steam.to_string()).filter(|s| !s.is_empty()).or_else(|| steam_id(ctx, title)).and_then(|s| s.parse::<u64>().ok()) else {
            if steam.is_empty() && ctx.db.cached(&format!("sid_{}", norm(title)), 30 * 86400).is_none() {
                bail!("Steam antwortet nicht")
            }
            return Ok(json!({}));
        };
        let r =
            steam_api::ask(ctx, REVIEWS, json!({"appid": id, "num_per_page": 100, "filter": 1, "languages": ["all"], "review_type": 1, "purchase_type": 1}))?;
        let mut l: Vec<f64> = r
            .arr("/reviews")
            .iter()
            .filter(|r| r["refunded"] != true && r.at("/author/playtime_at_review").as_f64() >= Some(45.0))
            .filter_map(|r| r.at("/author/playtime_forever").as_f64())
            .collect();
        if l.len() < 12 {
            return Ok(json!({}));
        }
        l.sort_by(f64::total_cmp);
        let at = |p: f64| l[((l.len() - 1) as f64 * p) as usize].round();
        Ok(json!({"main": at(0.3), "extra": at(0.5), "full": at(0.75), "count": l.len()}))
    })
}

pub fn summary(ctx: &Ctx, id: &str) -> Value {
    cached(ctx, &format!("rev2_{id}"), 86400, || {
        Ok(steam_api::ask(ctx, REVIEWS, json!({"appid": id.parse::<u64>()?, "num_per_page": 1, "languages": ["all"], "purchase_type": 1}))?["query_summary"]
            .clone())
    })
    .ok()
    .filter(|q| q["total_reviews"].as_f64().unwrap_or(0.0) > 0.0)
    .map(|q| {
        json!({
            "total": q["total_reviews"], "percent": (q["total_positive"].as_f64().unwrap_or(0.0) / q["total_reviews"].as_f64().unwrap_or(1.0) * 100.0).round()
        })
    })
    .unwrap_or(Value::Null)
}
