use super::*;
use crate::platforms::wishes::{find, page, put, SHOPS};

impl Engine {
    fn wish_shops(&self) -> Vec<&'static str> {
        SHOPS.into_iter().filter(|p| self.connected(p)).collect()
    }

    pub(super) fn wish_find(&self, a: &Value) -> Result<Value> {
        arg(a, "title")?;
        let shops = self.wish_shops();
        let found = std::thread::scope(|t| {
            let l: Vec<_> = shops.iter().map(|s| t.spawn(move || find(&self.ctx, s, a))).collect();
            l.into_iter().map(|h| h.join()).collect::<Vec<_>>()
        });
        let one = |r: std::thread::Result<Result<Option<Value>>>| match r {
            Ok(Ok(v)) => json!({"has": v.is_some()}),
            _ => json!({"has": null}),
        };
        Ok(shops.iter().zip(found).map(|(s, r)| (s.to_string(), one(r))).collect::<serde_json::Map<_, _>>().into())
    }

    pub(super) fn wish_push(&self, a: &Value) -> Result<Value> {
        let (shop, on) = (arg(a, "shop")?, a["on"] == true);
        if !self.on("wish_sync") || !self.wish_shops().contains(&shop.as_str()) {
            bail!("Dieser Shop ist nicht verbunden")
        }
        let rows: HashMap<String, Value> = self.ctx.db.table("wishlist")?.into_iter().collect();
        let mut jobs = vec![];
        for (n, k) in a.arr("/keys").iter().filter_map(Value::as_str).filter(|k| rows.contains_key(*k)).enumerate() {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_millis(300))
            }
            let it = find(&self.ctx, &shop, &rows[k]).and_then(|i| i.context(self.ctx.pick("Not available in this shop", "Gibt es in diesem Shop nicht")));
            let url = it.as_ref().map(|i| i["url"].clone()).unwrap_or_default();
            jobs.push((k, url, it));
        }
        let mut out = vec![];
        let (mut web, mut by_page) = (false, vec![]);
        for (k, url, it) in jobs {
            let done = match it {
                Ok(i) if shop == "nintendo" && on || web => {
                    by_page.push((k, url, i.s("/id"), None));
                    continue;
                }
                Ok(mut i) => match put(
                    &self.ctx,
                    &shop,
                    {
                        i["title"] = rows[k]["title"].clone();
                        &i
                    },
                    on,
                ) {
                    Err(e) if ["steam", "nintendo"].contains(&shop.as_str()) => {
                        web = true;
                        by_page.push((k, url, i.s("/id"), Some(e)));
                        continue;
                    }
                    r => r,
                },
                Err(e) => Err(e),
            };
            out.push((k, url, done));
        }
        if !by_page.is_empty() {
            let ids: Vec<String> = by_page.iter().map(|x| x.2.clone()).collect();
            let r = self.by_page(&shop, &ids, on);
            for (k, url, id, first) in by_page {
                let done = match &r {
                    Ok(v) if v[&id]["ok"] == true => Ok(()),
                    Ok(v) if v[&id]["code"] == 1502 => Err(anyhow!(self.ctx.pick("Your wishlist there is full", "Deine Wunschliste dort ist voll"))),
                    Err(e) if first.is_none() => Err(anyhow!("{e:#}")),
                    _ => {
                        Err(first.unwrap_or_else(|| anyhow!(self.ctx.pick("The shop did not accept the change", "Der Shop hat die Änderung nicht angenommen"))))
                    }
                };
                out.push((k, url, done));
            }
        }
        let out: Vec<Value> = out
            .into_iter()
            .map(|(k, url, done)| {
                let done = done.and_then(|_| self.wish_from(k, &shop, on));
                json!({"key": k, "title": rows[k]["title"], "shop": shop, "ok": done.is_ok(), "why": done.err().map(|e| format!("{e:#}")), "url": url})
            })
            .collect();
        Ok(json!(out))
    }
    fn by_page(&self, shop: &str, ids: &[String], on: bool) -> Result<Value> {
        let open = |silent: bool| {
            let f = page(&self.ctx, shop, ids, on, silent).context("Keine Seite")?;
            self.host.web_login(&f, silent)
        };
        match open(true) {
            Ok(v) if ids.iter().all(|i| v[i].is_object()) => Ok(v),
            _ if shop == "nintendo" => open(false),
            r => r,
        }
    }

    fn wish_from(&self, k: &str, shop: &str, on: bool) -> Result<()> {
        let _edit = self.ctx.db.edit();
        let Some(mut w) = self.ctx.db.row("wishlist", k)? else { return Ok(()) };
        let mut from: Vec<Value> = w.arr("/from").iter().filter(|f| **f != shop).cloned().collect();
        if on {
            from.push(json!(shop))
        }
        w["from"] = json!(from);
        w["own"] = json!(true);
        self.ctx.db.put("wishlist", k, &w)
    }
}
