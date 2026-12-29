use super::{epic, gog, login, nintendo, playstation, xbox, Ctx};
use crate::{
    browse,
    http::{enc, json, AuthExpired, J},
    model::{norm, WebLogin},
    store,
};
use anyhow::{bail, Result};
use reqwest::blocking::RequestBuilder;
use serde_json::{json, Value};

pub const SHOPS: [&str; 6] = ["steam", "epic", "gog", "xbox", "playstation", "nintendo"];
const PSN: &str = "https://web.np.playstation.com/api/graphql/v1/op";
const PSN_SEARCH: &str = "4df6284f982e57bec70f23c77e2c219dc792eb19af7fb3d3a81767aa3f1958aa";
const NINTENDO_DEL: &str = "mutation UseRemoveWishlistWithSession($shopId: Int!, $country: CountryCode!, $language: LanguageCode!, $idToken: String!, $nsUid: NsUid!) @inContext(country: $country, language: $language, shopId: $shopId) { wishlistDeleteV2(idToken: $idToken, nsUid: $nsUid) }";

const PAGE: &str = r#"
if(!window.__pfw){window.__pfw=1;(async()=>{
  const ids=IDS, on=ON, silent=SILENT, out={}, nap=n=>new Promise(r=>setTimeout(r,n));
  const steam=async id=>{
    const sid=(document.cookie.match(/sessionid=([^;]+)/)||[])[1]||'';
    const body=new URLSearchParams({sessionid:sid,appid:id});
    const r=await fetch('/api/'+(on?'addtowishlist':'removefromwishlist'),{method:'POST',credentials:'include',body});
    return (await r.json()).success?{ok:true}:{code:1};
  };
  const nintendo=async id=>{
    const A=window.Alps.Api;
    try{ await (on?A.addWishlistItem(0,id):A.deleteWishlistItem(0,id)); return {ok:true}; }
    catch(e){ const c=e&&e.detail&&e.detail.error&&e.detail.error.code; return c===(on?1503:1504)?{ok:true}:{code:c||0}; }
  };
  const here=location.host==='www.nintendo.com', one=here?nintendo:steam;
  if(here) for(let i=0;i<60&&!(window.Alps&&window.Alps.Api);i++) await nap(250);
  const run=async()=>{ for(const id of ids){ if(out[id]) continue; let r; try{r=await one(id)}catch(e){r={code:0}} if(!r.ok&&!r.code) return false; out[id]=r; } return true; };
  if(await run()||silent) return PF.done(out);
  const b=document.createElement('button');
  b.textContent=TEXT;
  b.style.cssText='position:fixed;z-index:2147483647;left:50%;top:50%;transform:translate(-50%,-50%);padding:22px 34px;border:0;border-radius:18px;background:#e60012;color:#fff;font:600 18px sans-serif;box-shadow:0 0 0 200vmax #000b;cursor:pointer;max-width:80vw';
  b.onclick=()=>{ b.remove(); try{ window.Alps.Api.showLogin() }catch(e){} };
  document.body.append(b);
  for(;;){ await nap(2500); if(!b.isConnected&&await run()) return PF.done(out); }
})();}
"#;

pub fn page(ctx: &Ctx, shop: &str, ids: &[String], on: bool, silent: bool) -> Option<WebLogin> {
    let (start, host) = match shop {
        "nintendo" => ("https://www.nintendo.com/de-de/", "www.nintendo.com"),
        _ => ("https://store.steampowered.com/explore/", "store.steampowered.com"),
    };
    let text =
        ctx.pick("Sign in at Nintendo once so Leikora can fill your wishlist", "Einmal bei Nintendo anmelden, damit Leikora deine Wunschliste füllen kann");
    let js = PAGE
        .replace("IDS", &json!(ids).to_string())
        .replace("ON,", &format!("{on},"))
        .replace("SILENT", &silent.to_string())
        .replace("TEXT", &json!(text).to_string());
    login(shop, start, &[host], &js)
}

const LIST: &str = r#"
if(!window.__pfl){window.__pfl=1;(async()=>{
  const silent=SILENT, nap=n=>new Promise(r=>setTimeout(r,n)), real=window.fetch;
  window.fetch=async(...a)=>{
    const r=await real.apply(window,a);
    if(r.ok&&String(a[0]&&a[0].url||a[0]).includes('/wishlist-items?')) r.clone().json().then(l=>Array.isArray(l)&&PF.done({ids:l.map(x=>String(x&&x.nsuid||x))})).catch(()=>{});
    return r;
  };
  const api=()=>window.Alps&&window.Alps.Api;
  for(let i=0;i<60&&!(api()&&api().isInitialized());i++) await nap(250);
  await nap(2500);
  if(api()&&api().isLoggedIn()) return;
  if(silent) return PF.done({out:true});
  const b=document.createElement('button');
  b.textContent=TEXT;
  b.style.cssText='position:fixed;z-index:2147483647;left:50%;top:50%;transform:translate(-50%,-50%);padding:22px 34px;border:0;border-radius:18px;background:#e60012;color:#fff;font:600 18px sans-serif;box-shadow:0 0 0 200vmax #000b;cursor:pointer;max-width:80vw';
  b.onclick=()=>{ b.remove(); try{ api().showLogin() }catch(e){} };
  document.body.append(b);
})();}
"#;

pub fn list(ctx: &Ctx, silent: bool) -> Option<WebLogin> {
    let text =
        ctx.pick("Sign in at Nintendo once so Leikora can read your wishlist", "Einmal bei Nintendo anmelden, damit Leikora deine Wunschliste lesen kann");
    let js = LIST.replace("SILENT", &silent.to_string()).replace("TEXT", &json!(text).to_string());
    login("nintendo", "https://www.nintendo.com/de-de/", &["www.nintendo.com"], &js)
}

pub fn find(ctx: &Ctx, shop: &str, hit: &Value) -> Result<Option<Value>> {
    let title = hit.s("/title");
    let k = norm(&title);
    let known = |n: &str| Some(hit[n].as_str().unwrap_or("").to_string()).filter(|s| !s.is_empty());
    let (lo, sony) = (ctx.xbox_web(), ctx.sony());
    Ok(match shop {
        "steam" => {
            known("steam").or_else(|| store::steam_id(ctx, &title)).map(|id| json!({"id": id, "url": format!("https://store.steampowered.com/app/{id}/")}))
        }
        "gog" => match known("gog") {
            Some(id) => Some(json!({"id": id, "url": hit["gog_url"]})),
            None => store::gog_search(ctx, &title)?.iter().find(|p| norm(&p.s("/title")) == k).map(|p| json!({"id": p["gog"], "url": p["gog_url"]})),
        },
        "epic" => crate::epic_store::offer(ctx, hit)?,
        "xbox" => crate::microsoft::id(ctx, &title)?.map(|id| json!({"id": id, "url": format!("https://www.xbox.com/{lo}/games/store/x/{id}")})),
        "playstation" => {
            let vars = json!({"countryCode": ctx.region().0, "languageCode": sony.split('-').next(), "nextCursor": "", "pageOffset": 0, "pageSize": 24, "searchTerm": title});
            let ext = json!({"persistedQuery": {"version": 1, "sha256Hash": PSN_SEARCH}});
            let r =
                ctx.http.get(PSN).query(&[("operationName", "getSearchResults".to_string()), ("variables", vars.to_string()), ("extensions", ext.to_string())]);
            let v = json(psn(r, sony))?;
            let Some(l) = v.at("/data/universalSearch/results").as_array() else { bail!("Der PlayStation Store antwortet nicht wie erwartet") };
            l.iter().find(|p| norm(&p.s("/name")) == k && !p.s("/id").is_empty()).map(|p| {
                let kind = if p["__typename"] == "Concept" { "concept" } else { "product" };
                json!({"id": p["id"], "url": format!("https://store.playstation.com/{}/{kind}/{}", sony.to_lowercase(), p.s("/id"))})
            })
        }
        "nintendo" => browse::nin_find(ctx, &title)?
            .iter()
            .find(|d| norm(&d.s("/title")) == k && !d.s("/nsuid_txt/0").is_empty())
            .map(|d| json!({"id": d.s("/nsuid_txt/0"), "url": browse::nin_item(d)["url"]})),
        _ => None,
    })
}

fn psn(r: RequestBuilder, lo: &str) -> RequestBuilder {
    r.header("x-psn-store-locale-override", lo).header("apollo-require-preflight", "true").header("content-type", "application/json")
}

fn send(ctx: &Ctx, r: RequestBuilder) -> Result<Value> {
    let r = r.send().map_err(|e| e.without_url())?;
    let (st, host) = (r.status().as_u16(), r.url().host_str().unwrap_or("").to_string());
    let text = r.text().unwrap_or_default();
    match st {
        200..=299 => Ok(serde_json::from_str(&text).unwrap_or_default()),
        401 => Err(AuthExpired.into()),
        403 => bail!(ctx.pick("The shop does not allow this with the current sign-in", "Der Shop erlaubt das mit der jetzigen Anmeldung nicht")),
        _ => bail!("{host} antwortet mit {st}"),
    }
}

pub fn put(ctx: &Ctx, shop: &str, it: &Value, on: bool) -> Result<()> {
    let id = it.s("/id");
    let refused = || ctx.pick("The shop did not accept the change", "Der Shop hat die Änderung nicht angenommen");
    match shop {
        "steam" => {
            let token = ctx.db.secret("steam").ok_or(AuthExpired)?.s("/token");
            let name = if on { "AddToWishlist" } else { "RemoveFromWishlist" };
            let r = ctx
                .http
                .post(&format!("https://api.steampowered.com/IWishlistService/{name}/v1/"))
                .query(&[("access_token", &token)])
                .form(&[("appid", &id)])
                .send()
                .map_err(|e| e.without_url())?;
            let code = r.headers().get("x-eresult").and_then(|v| v.to_str().ok()).unwrap_or("1").to_string();
            match r.status().as_u16() {
                200 if code == "1" => {}
                401 => return Err(AuthExpired.into()),
                n => bail!("Steam antwortet mit {n}, Code {code}"),
            }
        }
        "gog" => {
            let tok = gog::access(ctx)?.ok_or(AuthExpired)?;
            let v =
                send(ctx, ctx.http.get(&format!("https://embed.gog.com/user/wishlist/{}/{}", if on { "add" } else { "remove" }, enc(&id))).bearer_auth(tok))?;
            if v["wishlist"].is_null() || on && v["wishlist"][&id] != true {
                bail!(refused())
            }
        }
        "epic" => {
            let tok = epic::access(ctx)?.ok_or(AuthExpired)?;
            let (name, more) = if on { ("addToWishlist", "") } else { ("removeFromWishlist", ",operation:REMOVE") };
            let q = format!("mutation {name}($n:String!,$o:String!){{Wishlist{{{name}(namespace:$n,offerId:$o{more}){{success}}}}}}");
            if epic::ask(ctx, &tok, &q, json!({"n": it["ns"], "o": id}))?.at(&format!("/Wishlist/{name}/success")) != true {
                bail!(refused())
            }
        }
        "xbox" => {
            let u = xbox::user(ctx)?.ok_or(AuthExpired)?;
            let x = xbox::xsts(ctx, &u, "Wunschliste", "http://mp.microsoft.com/")?;
            let change = |how: &str, what: &str| -> Result<RequestBuilder> {
                let lo = ctx.xbox_web();
                let url = format!("https://emerald.xboxservices.com/xboxcomfd/wishlist/default/product/{what}?locale={lo}&deviceType=desktop");
                let r = ctx.http.request_direct(how, &url)?.header("Authorization", xbox::auth_header(&x));
                Ok(r.header("X-MS-API-Version", "1.0").header("MS-CV", "LeikoraSync000001.0"))
            };
            if on {
                send(ctx, change("PUT", &id.to_uppercase())?.json(&json!({"wishlistName": "default"})))?;
                return Ok(());
            }
            let l = xbox::wished(ctx, &x)?.unwrap_or_default();
            let ids: Vec<String> = l.iter().map(|p| p.0.clone()).collect();
            let k = norm(&it.s("/title"));
            let mut same: Vec<String> = xbox::catalog(ctx, &ids)?.iter().filter(|p| norm(&p.s("/title")) == k).map(|p| p.s("/id").to_uppercase()).collect();
            same.push(id.to_uppercase());
            for (p, sku) in l.iter().filter(|p| same.contains(&p.0)) {
                let sku = if sku.is_empty() { "0010" } else { sku };
                send(ctx, change("DELETE", &format!("{p}/{sku}"))?)?;
            }
        }
        "playstation" => {
            let tok = playstation::access(ctx)?.ok_or(AuthExpired)?;
            let (op, field, hash) = if on {
                ("wcaAddItemToStoreWishlist", "storeWishlistAddItem", "fe191e0bd0c9dd471a0be55273ca3282d20b0ac00215727ed0e7cafc55ec140e")
            } else {
                ("wcaRemoveItemFromStoreWishlist", "storeWishlistRemoveItem", "961c86ddeeea35e443831c90d2f6db47da629580305879f6ab2f7c88be5650ba")
            };
            let body =
                json!({"operationName": op, "variables": {"input": {"itemId": id}}, "extensions": {"persistedQuery": {"version": 1, "sha256Hash": hash}}});
            let v = send(ctx, psn(ctx.http.post(PSN), ctx.sony()).bearer_auth(tok).body(body.to_string()))?;
            if !v.arr("/errors").is_empty() || v.at(&format!("/data/{field}")).is_null() {
                bail!("{} {}", refused(), v.s("/errors/0/message"))
            }
        }
        "nintendo" => {
            if on {
                bail!(refused())
            }
            let (id_token, _) = nintendo::session(ctx)?.ok_or(AuthExpired)?;
            let vars = json!({"shopId": 3, "country": nintendo::country(ctx, &id_token), "language": ctx.nin_lang(), "idToken": id_token, "nsUid": id});
            nintendo::savanna(ctx, NINTENDO_DEL, vars)?;
        }
        _ => bail!("Unbekannter Shop"),
    }
    Ok(())
}
