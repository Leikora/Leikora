use crate::{
    db::Db,
    http::J,
    model::norm,
    platforms::{iso, jwt_claims, Ctx},
    steam_api, sys,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

mod shops;
pub use shops::{page, SHOPS};

type Titles = HashMap<String, (String, String)>;

pub fn all(db: &Db) -> Vec<Value> {
    db.kv("orders").unwrap_or_default()
}
fn single(o: &Value) -> bool {
    o["ingame"] != true && o.arr("/keys").len() == 1
}

pub fn migrate(db: &Db) -> Result<()> {
    if db.kv::<Value>("orders").is_some() {
        return Ok(());
    }
    let names: HashMap<String, String> = db.entries()?.into_iter().map(|e| (norm(&e.title), e.title)).collect();
    let mut l = vec![];
    for (k, m) in db.table("meta")? {
        if m["paid"].is_object() {
            let mut o = m["paid"].clone();
            (o["id"], o["title"], o["keys"]) = (json!(format!("alt:{k}")), json!(names.get(&k).unwrap_or(&k)), json!([k]));
            l.push(o)
        }
    }
    db.set_kv("orders", &l)
}

pub fn set(ctx: &Ctx, a: &Value) -> Result<Value> {
    let _edit = ctx.db.edit();
    let o = &a["order"];
    let mut l = all(&ctx.db);
    let gone: Vec<String> = a.arr("/drop").iter().filter_map(|i| i.as_str().map(str::to_string)).collect();
    let keys: Vec<&str> = o.arr("/keys").iter().filter_map(Value::as_str).filter(|k| !k.is_empty()).collect();
    let (title, amount) = (o.s("/title").trim().to_string(), o["amount"].as_f64().filter(|n| *n >= 0.0).context("Der Preis fehlt")?);
    if title.is_empty() && keys.is_empty() {
        bail!("Wähle ein Spiel aus oder gib einen Namen ein")
    }
    let id = o["id"].as_str().filter(|i| !i.is_empty()).map(str::to_string).unwrap_or_else(|| {
        let n = l.iter().filter_map(|o| o.s("/id").strip_prefix("eigen:")?.parse::<u64>().ok()).max().unwrap_or(0);
        format!("eigen:{}", n + 1)
    });
    let old = l.iter().position(|x| x["id"] == id.as_str());
    let new = json!({
        "id": id, "title": title, "keys": keys, "amount": amount, "currency": o["currency"], "at": o["at"].as_i64().unwrap_or(sys::now()),
        "ingame": o["ingame"] == true, "from": old.map(|i| l[i]["from"].clone()), "own": true, "how": o["how"]
    });
    match old {
        Some(i) => l[i] = new.clone(),
        None => l.push(new.clone()),
    }
    l.retain(|x| x["id"] == id.as_str() || !gone.contains(&x.s("/id")));
    ctx.db.set_kv("orders", &l)?;
    Ok(new)
}

pub fn del(ctx: &Ctx, id: &str) -> Result<()> {
    let _edit = ctx.db.edit();
    let mut l = all(&ctx.db);
    l.retain(|o| o["id"] != id);
    ctx.db.set_kv("orders", &l)
}

pub fn rename(db: &Db, old: &str, new: &str) -> Result<()> {
    let mut l = all(db);
    for k in l.iter_mut().filter_map(|o| o["keys"].as_array_mut()).flatten().filter(|k| **k == old) {
        *k = json!(new)
    }
    db.set_kv("orders", &l)
}

pub fn bought(ctx: &Ctx, key: &str, title: &str, b: &Value) -> Result<()> {
    let mut l = all(&ctx.db);
    if !l.iter().any(|o| o["ingame"] != true && o.arr("/keys").iter().any(|k| k == key)) {
        l.push(json!({"id": format!("auto:{key}"), "title": title, "keys": [key], "amount": b["amount"], "currency": b["currency"], "at": sys::now(), "auto": true}));
        ctx.db.set_kv("orders", &l)?
    }
    Ok(())
}

pub fn per_game(ctx: &Ctx) -> HashMap<String, (Value, f64)> {
    let own = ctx.region().1;
    let mut m: HashMap<String, (Value, f64)> = HashMap::new();
    for o in all(&ctx.db) {
        let (keys, cur) = (o.arr("/keys"), o.s("/currency"));
        let share = o["amount"].as_f64().unwrap_or(0.0) / keys.len().max(1) as f64;
        let (share, cur) = ctx.worth(share, &cur, &own).map_or((share, cur), |s| (s, own.clone()));
        for k in keys.iter().filter_map(Value::as_str) {
            let g = m.entry(k.into()).or_default();
            if o["ingame"] == true {
                g.1 += if cur == own { share } else { 0.0 }
            } else if g.0.is_null() || g.0["currency"] != own.as_str() && cur == own {
                g.0 = json!({"amount": share, "currency": cur, "at": o["at"], "how": o["how"]})
            } else if g.0["currency"] == cur.as_str() {
                g.0["amount"] = json!(g.0["amount"].as_f64().unwrap_or(0.0) + share);
                g.0["at"] = json!(g.0["at"].as_i64().min(o["at"].as_i64()));
                g.0["how"] = Value::Null
            }
        }
    }
    m
}

struct Item {
    name: String,
    price: Option<f64>,
    gone: Option<&'static str>,
}
struct Row {
    at: Option<i64>,
    kind: String,
    name: String,
    total: Option<f64>,
    currency: String,
    items: Vec<Item>,
}

fn cost(text: &str, own: &str) -> Option<(f64, String)> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let num: String = text[start..].replace("--", "00").chars().take_while(|c| c.is_ascii_digit() || ".,' \u{a0}".contains(*c)).collect();
    let num = num.trim_end_matches(|c: char| !c.is_ascii_digit());
    let cents = num.rfind(['.', ',']).filter(|i| num.len() - i - 1 <= 2);
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let (whole, part) = num.split_at(cents.unwrap_or(num.len()));
    let n: f64 = format!("{}.{}", digits(whole), Some(digits(part)).filter(|p| !p.is_empty()).unwrap_or("0".into())).parse().ok()?;
    Some((n, sign(text, own).into()))
}
const SIGNS: [(&str, &str); 48] = [
    ("€", "EUR"),
    ("£", "GBP"),
    ("zł", "PLN"),
    ("₺", "TRY"),
    ("TL", "TRY"),
    ("₽", "RUB"),
    ("pуб", "RUB"),
    ("руб", "RUB"),
    ("₴", "UAH"),
    ("₹", "INR"),
    ("₪", "ILS"),
    ("₫", "VND"),
    ("฿", "THB"),
    ("₩", "KRW"),
    ("원", "KRW"),
    ("円", "JPY"),
    ("元", "CNY"),
    ("₸", "KZT"),
    ("₡", "CRC"),
    ("Kč", "CZK"),
    ("Ft", "HUF"),
    ("lei", "RON"),
    ("CDN$", "CAD"),
    ("CA$", "CAD"),
    ("C$", "CAD"),
    ("NZ$", "NZD"),
    ("HK$", "HKD"),
    ("NT$", "TWD"),
    ("Mex$", "MXN"),
    ("MX$", "MXN"),
    ("CLP$", "CLP"),
    ("COL$", "COP"),
    ("US$", "USD"),
    ("ARS$", "ARS"),
    ("$U", "UYU"),
    ("R$", "BRL"),
    ("AU$", "AUD"),
    ("A$", "AUD"),
    ("S$", "SGD"),
    ("S/", "PEN"),
    ("Rs", "INR"),
    ("Rp", "IDR"),
    ("RM", "MYR"),
    ("₱", "PHP"),
    ("SR", "SAR"),
    ("QR", "QAR"),
    ("KD", "KWD"),
    ("R ", "ZAR"),
];
fn sign<'a>(text: &str, own: &'a str) -> &'a str {
    let code = text.split(|c: char| !c.is_ascii_uppercase()).find_map(crate::world::currency);
    let dollars = ["USD", "CAD", "AUD", "NZD", "SGD", "HKD", "TWD", "MXN", "CLP", "COP", "ARS", "UYU"];
    let hit = code.or_else(|| SIGNS.iter().find(|k| text.contains(k.0)).map(|k| k.1));
    hit.unwrap_or(match own {
        o if text.contains("kr") => {
            if ["SEK", "DKK", "ISK"].contains(&o) {
                o
            } else {
                "NOK"
            }
        }
        o if text.contains(['¥', '￥']) => {
            if o == "CNY" {
                o
            } else {
                "JPY"
            }
        }
        o if text.contains('$') => {
            if dollars.contains(&o) {
                o
            } else {
                "USD"
            }
        }
        o => o,
    })
}
const MONTHS: [&str; 12] = [
    "janv ene gen sty led oca янв січ",
    "févr fév fev lut úno şub фев лют",
    "mär mars mrt bře мар бер",
    "avr abr kwi dub nis апр кві",
    "mai mag mei maj kvě мая май тра",
    "juin giu cze červn haz июн чер",
    "juil lug lip červe tem июл лип",
    "août ago sie srp ağu авг сер",
    "set wrz zář eyl сен вер",
    "okt ott out paź říj eki окт жов",
    "lis kas ноя лис",
    "dez déc dic gru pro ara дек гру",
];

fn currency(text: &str, own: &str) -> String {
    let t = text.trim();
    if t.len() == 3 && t.bytes().all(|b| b.is_ascii_alphabetic()) {
        return t.to_uppercase();
    }
    cost(&format!("{t}1"), own).map_or(own.into(), |c| c.1)
}

pub(crate) fn when(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64().or_else(|| v.as_str()?.parse().ok()).filter(|n| *n > 1e8) {
        return Some(if n > 1e11 { n / 1000.0 } else { n } as i64);
    }
    let text = v.as_str()?.replace(['年', '月', '日', '년', '월', '일'], "-");
    let text = text.as_str();
    let w: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let num = |i: usize| w.get(i)?.parse::<i64>().ok();
    if w.first()?.len() == 4 && num(0).is_some() {
        let ymd = [num(0)?, num(1)?, num(2).unwrap_or(1)];
        return iso(text).or_else(|| iso(&format!("{:04}-{:02}-{:02}T12:00:00Z", ymd[0], ymd[1], ymd[2])));
    }
    let (day, month, year) = if w.iter().take(3).all(|x| x.parse::<u32>().is_ok()) {
        let (a, b) = (num(0)?, num(1)?);
        let us = text.contains('/') && a <= 12;
        (if us { b } else { a }, if us { a } else { b }, num(2)?)
    } else {
        let names = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
        let low: Vec<String> = w.iter().map(|w| w.to_lowercase()).collect();
        let first = low.iter().find_map(|w| (0..12).find(|i| w.starts_with(names[*i])));
        let month = first.or_else(|| low.iter().find_map(|w| (0..12).find(|i| MONTHS[*i].split(' ').any(|m| w.starts_with(m)))))? as i64 + 1;
        (w.iter().filter(|w| w.len() < 3).find_map(|w| w.parse().ok())?, month, w.iter().filter(|w| w.len() == 4).find_map(|w| w.parse().ok())?)
    };
    ((1..13).contains(&month) && (1..32).contains(&day)).then(|| iso(&format!("{year:04}-{month:02}-{day:02}T12:00:00Z")))?
}

fn steam_row(r: &Value, own: &str) -> Row {
    let paid = cost(&r.s("/2"), own);
    let mut kind = r.s("/1").to_lowercase();
    if r.s("/5").to_lowercase().contains("gift") {
        kind.push_str(" gift")
    }
    if r[4] == true {
        kind.push_str(" cancelled")
    }
    Row {
        at: when(&r[0]),
        kind,
        name: String::new(),
        total: paid.as_ref().map(|p| p.0),
        currency: paid.map_or(own.into(), |p| p.1),
        items: r.arr("/3").iter().map(|i| Item { name: i.s("/0"), price: None, gone: (i[1] == true).then_some("refund") }).collect(),
    }
}
fn shop_row(r: &Value, own: &str) -> Row {
    let price = |v: &Value| v.as_f64().or_else(|| cost(v.as_str()?, own).map(|c| c.0));
    let texts = r
        .arr("/i")
        .iter()
        .map(|i| &i[1])
        .chain([&r["t"]])
        .find_map(|v| v.as_str().filter(|t| t.contains(|c: char| !c.is_ascii_digit() && !".,- ".contains(c))));
    let given = r.s("/c");
    Row {
        at: when(&r["a"]),
        kind: r.s("/k").to_lowercase(),
        name: r.s("/n"),
        total: price(&r["t"]).map(f64::abs),
        currency: match texts {
            _ if !given.is_empty() => currency(&given, own),
            Some(t) => cost(t, own).map_or(own.into(), |c| c.1),
            None => own.into(),
        },
        items: r
            .arr("/i")
            .iter()
            .filter(|i| !i.s("/0").trim().is_empty())
            .map(|i| Item {
                name: i.s("/0").trim().into(),
                price: price(&i[1]).map(f64::abs),
                gone: match i.s("/2").as_str() {
                    "gift" => Some("gift"),
                    "refund" => Some("refund"),
                    _ => None,
                },
            })
            .collect(),
    }
}

const EXTRA: [&str; 9] = ["edition", "bundle", "pack", "upgrade", "dlc", "soundtrack", "pass", "expansion", "content"];
const COINS: [&str; 20] = [
    "coins",
    "coin",
    "tokens",
    "token",
    "gems",
    "crystals",
    "credits",
    "points",
    "platinum",
    "diamonds",
    "bucks",
    "shards",
    "currency",
    "cash",
    "gold",
    "münzen",
    "punkte",
    "kristalle",
    "tickets",
    "skin",
];

fn pays_ingame(name: &str) -> bool {
    let n = name.to_lowercase();
    let word = |w: &str| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    ["battle pass", "v-bucks", "in-game", "starter pack"].iter().any(|p| n.contains(p))
        || n.contains(|c: char| c.is_ascii_digit()) && COINS.iter().any(|w| word(w))
}
fn game<'a>(item: &str, titles: &'a Titles) -> Option<&'a str> {
    let k = norm(item);
    if let Some((k, _)) = titles.get_key_value(&k) {
        return Some(k);
    }
    let base = item.rfind(" - ").map(|i| norm(&item[..i]));
    let near =
        |t: &str| base.as_deref() == Some(t) || k.strip_prefix(t).is_some_and(|r| r.starts_with(' ') && EXTRA.iter().any(|e| r.ends_with(&format!(" {e}"))));
    titles.keys().filter(|t| near(t)).max_by_key(|t| t.len()).map(String::as_str)
}
const LOOSE: &str = " retail key keys cd steam store humble bundle monthly choice fanatical gmg amazon ww row eu emea de at ch germany us na global worldwide standard deluxe digital ultimate complete definitive collector collectors ce gold edition version package goty game of the year gift giveaway comp press release early access preorder promo and for beta testing review reviewer thirdparty rtd founder remaster remastered old ";
fn licensed<'a>(name: &str, titles: &'a Titles) -> Vec<&'a str> {
    let one = |name: &str| {
        let bare: String = name.split('(').next().unwrap_or(name).into();
        let k = norm(&bare);
        let loose = |t: &str| k.strip_prefix(t).is_some_and(|r| r.starts_with(' ') && r.split_whitespace().all(|w| LOOSE.contains(&format!(" {w} "))));
        titles
            .get_key_value(&norm(name))
            .or_else(|| titles.get_key_value(&k))
            .map(|t| t.0.as_str())
            .or_else(|| titles.keys().filter(|t| loose(t)).max_by_key(|t| t.len()).map(String::as_str))
    };
    one(name).map(|k| vec![k]).unwrap_or_else(|| if name.contains(" + ") { name.split(" + ").filter_map(one).collect() } else { vec![] })
}
fn texts(l: &[Value]) -> Vec<String> {
    l.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()
}
fn game_inside<'a>(item: &str, titles: &'a Titles) -> Option<&'a str> {
    let k = format!(" {} ", norm(item));
    if k.contains(" v bucks ") {
        return titles.get_key_value("fortnite").map(|t| t.0.as_str());
    }
    titles.keys().filter(|t| t.len() > 3 && k.contains(&format!(" {t} "))).max_by_key(|t| t.len()).map(String::as_str)
}

fn split(total: f64, weights: &[f64]) -> Vec<f64> {
    let cents = (total * 100.0).round();
    let sum: f64 = weights.iter().sum();
    let mut out: Vec<f64> = weights.iter().map(|w| (cents * w / sum).floor()).collect();
    let rest = cents - out.iter().sum::<f64>();
    out[0] += rest;
    out.iter().map(|c| c / 100.0).collect()
}

fn sort_out(
    shop: &str,
    own: &str,
    rows: Vec<Row>,
    titles: &Titles,
    price: impl Fn(&[String]) -> HashMap<String, f64>,
) -> (Vec<Value>, BTreeMap<&'static str, usize>) {
    let mut skip: BTreeMap<&'static str, usize> = BTreeMap::new();
    let same = |r: &Row| format!("{:?} {:?}", r.items.iter().map(|i| &i.name).collect::<Vec<_>>(), r.total);
    let mut back: HashMap<String, i64> = HashMap::new();
    if shop == "steam" {
        for r in &rows {
            if r.kind.contains("refund") {
                *back.entry(same(r)).or_default() += 1
            } else if r.kind.contains("cancelled") {
                *back.entry(same(r)).or_default() -= 1
            }
        }
    }
    let mut keep = vec![];
    for r in rows {
        let first = r.items.first().map(|i| i.name.to_lowercase()).unwrap_or_default();
        let any = |t: &str, l: &[&str]| l.iter().any(|w| t.contains(w));
        let total = r.total.or_else(|| r.items.iter().map(|i| i.price).sum::<Option<f64>>());
        let why = if shop == "steam" && r.kind.contains("refund") {
            continue;
        } else if any(&first, &["wallet credit", "wallet funds", "steam wallet", "gift card", "geschenkkarte", "guthaben", "battle.net balance", "prepaid"])
            || any(&r.kind, &["deposit", "add_fund", "prepaid", "balance", "topup", "top_up"])
        {
            "wallet"
        } else if r.kind.contains("gift") || r.items.iter().all(|i| i.gone == Some("gift")) {
            "gift"
        } else if any(&r.kind, &["refunded", "cancel", "declin", "fail", "revers"])
            || r.kind.split_whitespace().any(|w| w == "refund")
            || r.items.iter().all(|i| i.gone.is_some())
        {
            "refund"
        } else if shop == "steam" && !["purchase", "in-game purchase"].contains(&r.kind.trim()) {
            "other"
        } else if let Some(n) = back.get_mut(&same(&r)).filter(|n| **n > 0) {
            *n -= 1;
            "refund"
        } else if let (Some(t), Some(at)) = (total, r.at) {
            keep.push((r, t, at));
            continue;
        } else {
            "other"
        };
        *skip.entry(why).or_default() += 1;
    }
    let sid = |i: &str| titles.get(&norm(i)).map(|t| t.1.clone());
    let ids: Vec<String> = keep.iter().filter(|k| k.0.items.len() > 1).flat_map(|k| k.0.items.iter().filter_map(|i| sid(&i.name))).collect();
    let prices = price(&ids);
    let (mut out, mut used): (Vec<Value>, HashMap<String, usize>) = (vec![], HashMap::new());
    let mut add = |title: &str, keys: Vec<&str>, amount: f64, r: &Row, at: i64, ingame: bool, guess: bool| {
        let id = format!("{shop}:{at}:{}:{:.0}", norm(title), amount * 100.0);
        let n = used.entry(id.clone()).or_default();
        *n += 1;
        let id = if *n > 1 { format!("{id}:{n}") } else { id };
        out.push(
            json!({"id": id, "title": title, "keys": keys, "amount": amount, "currency": if amount > 0.0 { &r.currency } else { own }, "at": at, "from": shop, "ingame": ingame, "guess": guess}),
        );
    };
    let mut given: HashSet<&str> = HashSet::new();
    for (r, total, at) in &keep {
        if !r.name.is_empty() {
            let mut keys: Vec<&str> = r.items.iter().filter_map(|i| game(&i.name, titles)).collect();
            keys.sort_unstable();
            keys.dedup();
            if *total == 0.0 && keys.is_empty() {
                *skip.entry("free").or_default() += 1
            } else {
                add(&r.name, keys, *total, r, *at, false, false)
            }
            continue;
        }
        let real: Vec<f64> = r.items.iter().filter_map(|i| i.price).collect();
        let known: Vec<f64> = r.items.iter().filter_map(|i| prices.get(&sid(&i.name)?).copied()).collect();
        let (n, sum) = (r.items.len(), real.iter().sum::<f64>());
        let exact = n == 1 || real.len() == n && sum > 0.0;
        let shares = split(
            *total,
            &if exact && sum > 0.0 {
                real
            } else if known.len() == n {
                known
            } else {
                vec![1.0; n]
            },
        );
        for (i, share) in r.items.iter().zip(shares) {
            if let Some(why) = i.gone {
                *skip.entry(why).or_default() += 1;
                continue;
            }
            let ingame = r.kind.contains("in-game") || r.kind.contains("consumable") || !titles.contains_key(&norm(&i.name)) && pays_ingame(&i.name);
            let hit = game(&i.name, titles).or_else(|| ingame.then(|| game_inside(&i.name, titles)).flatten());
            if share == 0.0 && (ingame || !hit.is_some_and(|k| given.insert(k))) {
                *skip.entry("free").or_default() += 1;
                continue;
            }
            add(&i.name, hit.into_iter().collect(), share, r, *at, ingame, !exact && share > 0.0);
        }
    }
    (out, skip)
}

pub fn gifts(l: &[crate::model::Entry]) -> Value {
    let rows: Vec<Value> = l.iter().map(|e| json!({"a": e.extra["since"], "k": "", "t": 0, "c": "", "n": "", "i": [[e.title, 0, 0]]})).collect();
    json!({"none": if rows.is_empty() { "empty" } else { "" }, "rows": rows})
}

pub fn read(ctx: &Ctx, dir: &std::path::Path, shop: &str, name: &str, v: &Value) -> Result<Value> {
    if let Some(e) = v["err"].as_str() {
        bail!("{name} hat die Käufe nicht vollständig geliefert ({e})")
    }
    if ["empty", "late"].contains(&v.s("/none").as_str()) {
        return Ok(json!({"shop": shop, "orders": [], "skip": {}, "none": v["none"]}));
    }
    let free = v["free"].as_u64().unwrap_or(0) as usize;
    let raw = v["rows"].as_array().filter(|l| !l.is_empty() || free > 0 || v["market"].as_u64() > Some(0) || !v.arr("/lic").is_empty());
    if let Some(shape) = v["shape"].as_str().filter(|s| raw.is_none() && !s.is_empty()) {
        let file = dir.join("kauf-diagnose.txt");
        std::fs::write(&file, format!("{shop}\n\n{shape}"))?;
        bail!("{name} nennt gerade keine lesbaren Preise. Der Aufbau der Seite ohne deine Daten steht in {}", file.display())
    }
    let raw = raw.with_context(|| format!("{name} zeigt keine Käufe, oder die Seite ist anders aufgebaut als erwartet"))?;
    let own = ctx.region().1;
    if shop == "steam" {
        let sid = jwt_claims(&ctx.db.secret("steam").unwrap_or_default().s("/token")).s("/sub");
        if let (Ok(sid), Ok(acc)) = (sid.parse::<u64>(), v.s("/acc").parse::<u64>()) {
            if acc > 0 && sid & 0xffff_ffff != acc {
                bail!("In dem Fenster ist ein anderes Steam-Konto angemeldet als in Leikora")
            }
        }
    }
    let rows: Vec<Row> = raw.iter().map(|r| if shop == "steam" { steam_row(r, &own) } else { shop_row(r, &own) }).collect();
    if !rows.is_empty() && !rows.iter().any(|r| r.at.is_some()) {
        bail!("{name} zeigt keine Käufe, oder die Seite ist anders aufgebaut als erwartet")
    }
    let entries = ctx.db.entries()?;
    let mut titles: Titles = entries.iter().filter(|e| e.platform != shop).map(|e| (norm(&e.title), (e.title.clone(), String::new()))).collect();
    if shop != "humble" {
        titles.clear()
    }
    titles.extend(entries.iter().filter(|e| e.platform == shop).map(|e| (norm(&e.title), (e.title.clone(), e.id.clone()))));
    let (mut out, mut skip) = sort_out(shop, &own, rows, &titles, |ids| if shop == "steam" { store_prices(ctx, ids) } else { HashMap::new() });
    if let Some(n) = v["market"].as_u64().filter(|n| *n > 0) {
        skip.insert("market", n as usize);
    }
    if free > 0 {
        *skip.entry("free").or_default() += free
    }
    let (mut ids, mut keys) = (HashSet::new(), HashSet::new());
    for o in all(&ctx.db).iter().filter(|o| o["from"] != shop || o["own"] == true) {
        ids.insert(o.s("/id"));
        if o["ingame"] != true && (o["from"].is_null() || o["from"] == shop) {
            keys.extend(o.arr("/keys").iter().map(|k| k.as_str().unwrap_or("").to_string()))
        }
    }
    let before = out.len();
    out.retain(|o| !ids.contains(&o.s("/id")) && !(single(o) && norm(&o.s("/title")) == o.s("/keys/0") && keys.contains(&o.s("/keys/0"))));
    let kept = before - out.len();
    let other = |o: &&Value| o["ingame"] != true && (o["from"] != shop || o["own"] == true);
    let mut taken: HashSet<String> =
        all(&ctx.db).iter().filter(other).chain(out.iter().filter(|o| o["ingame"] != true)).flat_map(|o| texts(o.arr("/keys"))).collect();
    let mut codes = vec![];
    for how in ["gift", "key"] {
        for l in v.arr("/lic").iter().filter(|l| l[2] == how) {
            let Some(at) = when(&l[0]) else { continue };
            for k in licensed(&l.s("/1"), &titles) {
                if !taken.insert(k.to_string()) {
                    continue;
                }
                let title = &titles[k].0;
                if how == "gift" {
                    out.push(json!({"id": format!("{shop}:{at}:gift:{k}"), "title": title, "keys": [k], "amount": 0.0, "currency": own, "at": at, "from": shop, "ingame": false, "guess": false, "how": how}))
                } else {
                    codes.push(json!({"key": k, "title": title, "at": at}))
                }
            }
        }
    }
    Ok(json!({"shop": shop, "orders": out, "skip": skip, "kept": kept, "part": v["part"], "codes": codes, "miss": v["miss"]}))
}

fn store_prices(ctx: &Ctx, ids: &[String]) -> HashMap<String, f64> {
    let mut m = HashMap::new();
    for part in ids.chunks(50) {
        for i in steam_api::items(ctx, part, json!({})).unwrap_or_default() {
            let c = |n: &str| i.s(&format!("/best_purchase_option/{n}")).parse::<f64>().ok();
            if let Some(p) = c("original_price_in_cents").or_else(|| c("final_price_in_cents")).filter(|p| *p > 0.0) {
                m.insert(i.s("/appid"), p);
            }
        }
    }
    m
}

pub fn codes(ctx: &Ctx) -> HashMap<String, i64> {
    ctx.db.kv("codes").unwrap_or_default()
}
pub fn put_codes(ctx: &Ctx, l: &[Value]) -> Result<()> {
    let l: HashMap<String, i64> = l.iter().filter_map(|c| Some((c["key"].as_str()?.into(), c["at"].as_i64()?))).collect();
    ctx.db.set_kv("codes", &l)
}
pub fn put(ctx: &Ctx, shop: &str, new: &[Value]) -> Result<usize> {
    let _edit = ctx.db.edit();
    let mut l = all(&ctx.db);
    let since = new.iter().filter_map(|o| o["at"].as_i64()).min().unwrap_or(i64::MAX);
    l.retain(|o| o["from"] != shop || o["own"] == true || o["at"].as_i64() < Some(since));
    let have: HashSet<String> = l.iter().map(|o| o.s("/id")).collect();
    let before = l.len();
    let fresh = new.iter().filter(|o| o["from"] == shop && o["amount"].is_number() && o["at"].is_i64() && o["keys"].is_array() && !have.contains(&o.s("/id")));
    l.extend(fresh.cloned());
    ctx.db.set_kv("orders", &l)?;
    Ok(l.len() - before)
}
pub fn undo(ctx: &Ctx, shop: &str) -> Result<usize> {
    let _edit = ctx.db.edit();
    if shop == "steam" {
        ctx.db.del("kv", "codes")?
    }
    let mut l = all(&ctx.db);
    let before = l.len();
    l.retain(|o| o["from"] != shop || o["own"] == true);
    ctx.db.set_kv("orders", &l)?;
    Ok(before - l.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weltweit() {
        for (t, own, n, c) in [
            ("R$ 24,99", "BRL", 24.99, "BRL"),
            ("CDN$ 9.99", "CAD", 9.99, "CAD"),
            ("$59.99 USD", "ARS", 59.99, "USD"),
            ("$9.99", "PLN", 9.99, "USD"),
            ("Mex$ 1,206.03", "MXN", 1206.03, "MXN"),
            ("¥ 7,600", "JPY", 7600.0, "JPY"),
            ("¥ 68.00", "CNY", 68.0, "CNY"),
            ("₩ 64,800", "KRW", 64800.0, "KRW"),
            ("119,00 kr", "SEK", 119.0, "SEK"),
            ("P549.95", "PHP", 549.95, "PHP"),
        ] {
            assert_eq!(cost(t, own), Some((n, c.into())), "{t}")
        }
        for d in [
            "27 déc. 2023",
            "27 grudnia 2023",
            "27 дек. 2023",
            "2023年12月27日",
            "27 Ara 2023",
            "27 dic 2023",
            "27 prosince 2023",
            "2023년 12월 27일",
            "Dec 27, 2023",
        ] {
            assert_eq!(when(&json!(d)).map(|t| crate::sys::date(t / 86400)), Some((2023, 12, 27)), "{d}")
        }
    }

    fn titles(l: &[(&str, &str)]) -> Titles {
        l.iter().map(|(n, i)| (norm(n), (n.to_string(), i.to_string()))).collect()
    }

    #[test]
    fn lizenzen() {
        let t = titles(&[("Portal", "1"), ("Portal 2", "2"), ("Astroneer", "3"), ("Half-Life", "4")]);
        let l = |n: &str| licensed(n, &t).join("|");
        assert_eq!((l("Portal 2 Retail Key"), l("Portal"), l("Portal (ROW)")), ("portal 2".into(), "portal".into(), "portal".into()));
        assert_eq!(
            (l("ASTRONEER - Humble Bundle"), l("Half-Life 3"), l("Astroneer Soundtrack"), l("Portal Stories")),
            ("astroneer".into(), "".into(), "".into(), "".into())
        );
        assert_eq!(
            (l("Portal 2 Steam Store and Retail Key"), l("Astroneer for Beta Testing"), l("Astroneer + Half-Life + X")),
            ("portal 2".into(), "astroneer".into(), "astroneer|half life".into())
        );
    }

    #[test]
    fn preise_und_tage() {
        let c = |t: &str| cost(t, "EUR");
        assert_eq!(c("9,99€"), Some((9.99, "EUR".into())));
        assert_eq!(c("1.234,50€"), Some((1234.5, "EUR".into())));
        assert_eq!(c("1.234€"), Some((1234.0, "EUR".into())));
        assert_eq!(c("20,--€"), Some((20.0, "EUR".into())));
        assert_eq!(c("$1,019.99 USD"), Some((1019.99, "USD".into())));
        assert_eq!(c("CHF 12.50"), Some((12.5, "CHF".into())));
        assert_eq!(c("9,99€ 5,00€ Wallet"), Some((9.99, "EUR".into())));
        assert_eq!(c("Free"), None);
        assert_eq!((currency("eur", "USD"), currency("€", "USD"), currency("", "EUR")), ("EUR".into(), "EUR".into(), "EUR".into()));
        let day = iso("2023-12-27T12:00:00Z");
        for t in [json!("27 Dec, 2023"), json!("Dec 27, 2023"), json!("27.12.2023"), json!("12/27/2023"), json!("27/12/2023"), json!("27. Dez. 2023")] {
            assert_eq!(when(&t), day, "{t}")
        }
        assert_eq!(when(&json!(1703678400000i64)), day);
        assert_eq!(when(&json!("2023-12-27T12:00:00.1234")), day);
        assert_eq!((when(&json!("gestern")), when(&Value::Null)), (None, None));
    }

    #[test]
    fn steam_nur_eigene_kaeufe() {
        let t = titles(&[("Alpha", "1"), ("Beta", "2"), ("Beta Tal", "3"), ("Gamma", "4")]);
        let r = |d: &str, k: &str, p: &str, i: Value, gone: bool| steam_row(&json!([d, k, p, i, gone, ""]), "EUR");
        let one = |n: &str| json!([[n, false]]);
        let rows = vec![
            r("1 Feb, 2024", "Purchase", "20,--€", one("Alpha"), false),
            r("3 Mar, 2024", "Purchase", "5,00€", one("Alpha - Mondreise"), false),
            r("4 Mar, 2024", "Purchase", "30,00€", json!([["Beta Tal Deluxe Edition", false], ["Fremdes Spiel", false], ["Gamma", true]]), false),
            r("5 Mar, 2024", "Purchase", "40,00€", json!([["Beta", false], ["Gamma", false]]), false),
            r("6 Mar, 2024", "Gift Purchase", "15,00€", one("Gamma"), false),
            r("7 Mar, 2024", "Purchase", "50,00€", one("Purchased 50,00€ Wallet Credit"), false),
            r("8 Mar, 2024", "In-Game Purchase", "4,99€", one("Beta"), false),
            r("9 Mar, 2024", "Purchase", "12,00€", one("Gamma"), true),
            r("9 Mar, 2024", "Refund", "12,00€", one("Gamma"), false),
            r("10 Mar, 2024", "Purchase", "12,00€", one("Gamma"), false),
            r("11 Mar, 2024", "Purchase", "7,00€", one("Beta"), false),
            r("12 Mar, 2024", "Refund", "7,00€", one("Beta"), false),
        ];
        let (l, skip) = sort_out("steam", "EUR", rows, &t, |_| [("2".to_string(), 3000.0), ("4".to_string(), 1000.0)].into());
        let g = |k: &str, ingame: bool| {
            l.iter().filter(|o| o["keys"] == json!([k]) && o["ingame"] == ingame).map(|o| o["amount"].as_f64().unwrap()).collect::<Vec<_>>()
        };
        assert_eq!((g("alpha", false), g("beta tal", false), g("gamma", false)), (vec![20.0, 5.0], vec![10.0], vec![10.0, 12.0]));
        assert_eq!((g("beta", false), g("beta", true)), (vec![30.0], vec![4.99]));
        assert!(l.iter().any(|o| o["title"] == "Fremdes Spiel" && o["keys"] == json!([]) && o["guess"] == true));
        assert_eq!(json!(skip), json!({"gift": 1, "refund": 3, "wallet": 1}));
        assert_eq!(split(10.0, &[1.0; 3]).iter().sum::<f64>(), 10.0);
    }

    #[test]
    fn andere_shops() {
        let t = titles(&[("Fortnite", "f"), ("Alpha", "1"), ("Overwatch", "o"), ("Beta", "b")]);
        let go = |shop: &str, l: Value| sort_out(shop, "EUR", l.as_array().unwrap().iter().map(|r| shop_row(r, "EUR")).collect(), &t, |_| HashMap::new());
        let brief = |l: &[Value]| {
            l.iter().map(|o| format!("{}|{}|{}|{}|{}", o["title"].as_str().unwrap(), o["keys"], o["amount"], o.s("/currency"), o["ingame"])).collect::<Vec<_>>()
        };
        let (l, s) = go(
            "epic",
            json!([
                {"a": 1703678400000i64, "k": "PURCHASE COMPLETED", "t": 15.0, "c": "EUR", "i": [["Alpha", 20.0, 0], ["Beta", 10.0, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "PURCHASE COMPLETED", "t": 8.99, "c": "EUR", "i": [["1,000 V-Bucks", 8.99, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "PURCHASE COMPLETED", "t": 0, "c": "EUR", "i": [["Geschenkt", 0, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "PURCHASE COMPLETED", "t": 0, "c": "PLN", "i": [["Overwatch", 0, 0]], "n": ""},
                {"a": 1703678300000i64, "k": "PURCHASE COMPLETED", "t": 0, "c": "EUR", "i": [["Overwatch", 0, 0]], "n": ""},
                {"a": 1703678300000i64, "k": "PURCHASE COMPLETED", "t": 0, "c": "EUR", "i": [["500 V-Bucks", 0, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "PURCHASE REFUNDED", "t": 5, "c": "EUR", "i": [["Beta", 5, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "", "t": 5, "c": "EUR", "i": [["Beta", 5, "gift"]], "n": ""}
            ]),
        );
        assert_eq!(
            brief(&l),
            [
                "Alpha|[\"alpha\"]|10.0|EUR|false",
                "Beta|[\"beta\"]|5.0|EUR|false",
                "1,000 V-Bucks|[\"fortnite\"]|8.99|EUR|true",
                "Overwatch|[\"overwatch\"]|0.0|EUR|false"
            ]
        );
        assert_eq!((json!(s), l[0]["guess"].clone()), (json!({"free": 3, "gift": 1, "refund": 1}), json!(false)));
        let (l, _) = go(
            "humble",
            json!([{"a": "2017-07-23T17:42:57.642320", "k": "", "t": 12.5, "c": "USD", "i": [["Alpha", null, 0], ["Beta", null, 0], ["Buch", null, 0]], "n": "Humble Kolonien Bundle"}]),
        );
        assert_eq!(brief(&l), ["Humble Kolonien Bundle|[\"alpha\",\"beta\"]|12.5|USD|false"]);
        let (l, s) = go(
            "battlenet",
            json!([
                {"a": 1703678400000i64, "k": "Complete", "t": "19,99 €", "c": "", "i": [["2200 Overwatch Coins", null, 0]], "n": ""},
                {"a": 1703678400000i64, "k": "Complete", "t": "20,00 €", "c": "", "i": [["Battle.net Balance", null, 0]], "n": ""}
            ]),
        );
        assert_eq!((brief(&l), json!(s)), (vec!["2200 Overwatch Coins|[\"overwatch\"]|19.99|EUR|true".to_string()], json!({"wallet": 1})));
        let (l, _) = go(
            "playstation",
            json!([{"a": "2023-12-27T12:00:00Z", "k": "", "t": null, "c": "EUR", "i": [["Alpha", "€29.99", 0], ["Beta", "€9.99", 0]], "n": ""}]),
        );
        assert_eq!(l.iter().map(|o| o["amount"].as_f64().unwrap()).collect::<Vec<_>>(), [29.99, 9.99]);
        let (l, s) = go(
            "nintendo",
            json!([{"a": "2023-12-27T12:00:00Z", "k": "add_funds balance", "t": "15", "c": "EUR", "i": [["Funds", null, 0]], "n": ""}, {"a": "2023-12-27T12:00:00Z", "k": "purchase title", "t": "59.99", "c": "EUR", "i": [["Alpha", null, 0]], "n": ""}]),
        );
        assert_eq!((l[0]["amount"].clone(), json!(s)), (json!(59.99), json!({"wallet": 1})));
    }
}
