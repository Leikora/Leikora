use crate::{
    http::{json, J},
    platforms::Ctx,
    store::cached,
};
use anyhow::{bail, Result};
use serde_json::{json, Map, Value};

const LANDS: &str = include_str!("world.txt");
const EUROPE: &str = "AD AL AT BA BE BG CH CY CZ DE DK EE ES FI FO FR GF GG GI GL GP GR HR HU IE IM IS IT JE LI LT LU LV MC MD ME MK MQ MT NC NL NO PF PL PM PT RE RO RS SE SI SK SM UA VA WF XK YT";
const SONY: &str = "es-AR:USD en-AU:AUD de-AT:EUR en-BH:USD ar-BH:USD fr-BE:EUR nl-BE:EUR es-BO:USD pt-BR:BRL en-BG:EUR en-CA:CAD fr-CA:CAD es-CL:USD zh-Hans-CN:CNY es-CO:USD es-CR:USD en-HR:EUR en-CY:EUR en-CZ:CZK cs-CZ:CZK en-DK:DKK da-DK:DKK es-EC:USD es-SV:USD en-FI:EUR fi-FI:EUR fr-FR:EUR de-DE:EUR en-GR:EUR es-GT:USD es-HN:HNL en-HK:HKD zh-Hans-HK:HKD en-HU:HUF hu-HU:HUF en-IS:EUR en-IN:INR en-ID:IDR en-IE:EUR en-IL:ILS it-IT:EUR ja-JP:JPY ko-KR:KRW en-KW:USD en-LB:USD de-LU:EUR fr-LU:EUR en-MY:MYR en-MT:EUR es-MX:MXN nl-NL:EUR en-NZ:NZD es-NI:NIO en-NO:NOK no-NO:NOK en-OM:USD es-PA:USD es-PY:USD es-PE:USD en-PL:PLN pl-PL:PLN pt-PT:EUR en-QA:USD en-RO:RON ro-RO:RON ru-RU:RUB en-SA:SAR en-SG:SGD en-SI:EUR en-SK:EUR sk-SK:EUR en-ZA:ZAR es-ES:EUR en-SE:SEK sv-SE:SEK de-CH:CHF fr-CH:CHF it-CH:CHF en-TW:TWD en-TH:THB en-TR:TRY tr-TR:TRY ru-UA:UAH uk-UA:UAH en-AE:AED en-US:USD en-GB:GBP es-UY:USD";
const XBOX: &str = "es-AR en-AU de-AT nl-BE fr-BE pt-BR en-CA fr-CA es-CL zh-CN es-CO cs-CZ da-DK fi-FI fr-FR de-DE el-GR zh-HK en-HK hu-HU en-IN en-IE he-IL it-IT ja-JP ko-KR es-MX nl-NL en-NZ nb-NO en-PH pl-PL pt-PT ru-RU ar-SA en-SG sk-SK en-ZA es-ES sv-SE de-CH fr-CH zh-TW tr-TR uk-UA en-AE en-GB en-US";
const GATE: &str = "de-de:EUR de-at:EUR en-us:USD en-gb:GBP en-br:BRL en-dk:DKK en-jp:JPY en-pl:PLN en-ro:RON en-au:AUD en-hu:HUF en-il:ILS en-in:INR en-ca:CAD en-nz:NZD en-no:NOK en-th:THB en-cz:CZK en-ch:CHF sv-se:SEK en-za:ZAR";
const AMERICA: &str = "en-US:USD en-CA:CAD fr-CA:CAD es-MX:MXN pt-BR:BRL es-AR:ARS es-CL:CLP es-CO:COP es-PE:PEN";
const GMG: &str =
    "AE AT AU BE BG BR CA CL CN CO CY DE EE ES FI FR GB GR HK HR IE IN IT JP KR KW LT LU LV MT MX MY NL NO NZ PE PH PL PT QA RU SA SI SK UA US ZA";
const NINTENDO: &str = "AT BE BG CY DE EE ES FI FR GR HR IE IT LT LU LV MT NL PT SI SK";
const TONGUES: [(&str, [&str; 5]); 17] = [
    ("de", ["german", "de", "de-DE", "de", "de"]),
    ("en", ["english", "en-US", "en-US", "en", "en"]),
    ("fr", ["french", "fr", "fr-FR", "fr", "fr"]),
    ("es", ["spanish", "es-ES", "es-ES", "es", "es"]),
    ("it", ["italian", "it", "en-US", "it", "it"]),
    ("pt", ["brazilian", "pt-BR", "en-US", "pt", "pt"]),
    ("pl", ["polish", "pl", "pl-PL", "en", "pl"]),
    ("nl", ["dutch", "en-US", "en-US", "nl", "nl"]),
    ("cs", ["czech", "en-US", "en-US", "en", "cs"]),
    ("tr", ["turkish", "tr", "en-US", "en", "tr"]),
    ("ru", ["russian", "ru", "ru-RU", "en", "ru"]),
    ("uk", ["ukrainian", "en-US", "en-US", "en", "uk"]),
    ("ja", ["japanese", "ja", "en-US", "en", "ja"]),
    ("ko", ["koreana", "ko", "en-US", "en", "ko"]),
    ("ar", ["arabic", "ar", "en-US", "en", "ar"]),
    ("he", ["english", "en-US", "en-US", "en", "he"]),
    ("zh", ["schinese", "zh-CN", "zh-Hans", "en", "zh"]),
];

fn land(cc: &str) -> Option<Vec<&'static str>> {
    LANDS.lines().find(|l| l.starts_with(cc) && cc.len() == 2).map(|l| l.split(' ').collect())
}
pub fn currency(code: &str) -> Option<&'static str> {
    let all = LANDS.lines().flat_map(|l| l.split(' ').skip(1)).chain(["HNL", "NIO"]);
    Some(code).filter(|c| c.len() == 3).and_then(|c| all.into_iter().find(|x| *x == c))
}
pub fn known(cc: &str) -> bool {
    land(cc).is_some()
}
pub fn home(cc: &str) -> &'static str {
    land(cc).map_or("USD", |l| l[1])
}
pub fn lands() -> Value {
    LANDS.lines().filter_map(|l| l.split_once(' ')).map(|(c, r)| json!([c, &r[..3]])).collect()
}
fn within(list: &str, cc: &str) -> bool {
    list.split(' ').any(|c| c == cc)
}
pub fn european(cc: &str) -> bool {
    within(EUROPE, cc)
}
fn nearest(list: &'static str, cc: &str, lang: &str) -> Option<(&'static str, &'static str)> {
    let l: Vec<_> =
        list.split(' ').map(|x| x.split_once(':').unwrap_or((x, ""))).filter(|x| x.0.rsplit('-').next().is_some_and(|c| c.eq_ignore_ascii_case(cc))).collect();
    [lang, "en", ""].iter().find_map(|w| l.iter().find(|x| x.0.starts_with(w)).copied())
}

pub fn cash(cc: &str, shop: &str) -> Option<&'static str> {
    let l = land(cc)?;
    let own = l[1];
    let or = |list: &[&str]| {
        Some(if list.contains(&own) {
            own
        } else if within(EUROPE, cc) {
            "EUR"
        } else {
            "USD"
        })
    };
    let at = |n: usize| Some(l[n]).filter(|c| *c != "-");
    match shop {
        "steam" => at(2),
        "epic" => at(3),
        "gog" => at(4),
        "xbox" => at(5),
        "playstation" => nearest(SONY, cc, "").map(|x| x.1),
        "nintendo" => match cc {
            "JP" => Some("JPY"),
            "GB" | "GG" | "IM" | "JE" => Some("GBP"),
            _ if within(NINTENDO, cc) => Some("EUR"),
            _ => nearest(AMERICA, cc, "").map(|x| x.1),
        },
        "gamesplanet" => or(&["GBP", "EUR"]),
        "indiegala" => or(&["GBP", "EUR"]),
        "gmg" if within(GMG, cc) => Some(own),
        "gmg" => Some(if within("BA CH CZ DK HU IS SE", cc) { "EUR" } else { "USD" }),
        "fanatical" => or(&["GBP", "EUR", "CAD", "AUD", "JPY"]),
        "gamersgate" => nearest(GATE, cc, "").map(|x| x.1).or_else(|| or(&["EUR"])),
        _ => None,
    }
}

impl Ctx {
    pub fn cash(&self, shop: &str) -> Option<&'static str> {
        cash(&self.region().0, shop)
    }
    fn tongue(&self, n: usize) -> &'static str {
        let lang = self.region().2;
        TONGUES.iter().find(|t| t.0 == lang).unwrap_or(&TONGUES[1]).1[n]
    }
    pub fn steam_lang(&self) -> &'static str {
        match self.region() {
            (cc, _, l) if l == "es" && cc != "ES" && !within(EUROPE, &cc) => "latam",
            (cc, _, l) if l == "pt" && cc == "PT" => "portuguese",
            _ => self.tongue(0),
        }
    }
    pub fn epic_lang(&self) -> &'static str {
        self.tongue(1)
    }
    pub fn gog_lang(&self) -> &'static str {
        self.tongue(2)
    }
    pub fn nin_lang(&self) -> &'static str {
        self.tongue(3)
    }
    pub fn sony(&self) -> &'static str {
        let (cc, _, l) = self.region();
        nearest(SONY, &cc, &l).map_or("en-US", |x| x.0)
    }
    pub fn america(&self) -> Option<&'static str> {
        let (cc, _, l) = self.region();
        nearest(AMERICA, &cc, &l).map(|x| x.0)
    }
    pub fn gate(&self) -> &'static str {
        let cc = self.region().0;
        nearest(GATE, &cc, "").map_or(if self.cash("gamersgate") == Some("EUR") { "de-de" } else { "en-us" }, |x| x.0)
    }
    pub fn xbox_web(&self) -> &'static str {
        let (cc, _, l) = self.region();
        nearest(XBOX, &cc, &l).map_or("en-US", |x| x.0)
    }
    pub fn xbox_lang(&self) -> String {
        let (cc, _, l) = self.region();
        nearest(XBOX, &cc, &l).filter(|x| x.0.starts_with(&l)).map_or(format!("en-{cc}"), |x| x.0.into())
    }
    pub fn worth(&self, price: f64, from: &str, to: &str) -> Option<f64> {
        if from == to {
            return Some(price);
        }
        let r = self.db.cached("rates", 30 * 86400)?;
        Some(price / r[from].as_f64().filter(|x| *x > 0.0)? * r[to].as_f64()?)
    }
}

pub fn rates(ctx: &Ctx) -> Result<Value> {
    cached(ctx, "rates", 24 * 3600, || {
        let hosts = ["https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1", "https://latest.currency-api.pages.dev/v1"];
        let Some(v) = hosts.iter().find_map(|h| json(ctx.http.get(&format!("{h}/currencies/eur.min.json"))).ok().filter(|v| v.at("/eur/usd").is_number()))
        else {
            bail!("Die Wechselkurse sind gerade nicht erreichbar")
        };
        let used: std::collections::HashSet<&str> = LANDS.lines().flat_map(|l| l.split(' ').skip(1)).chain(["HNL", "NIO"]).collect();
        Ok(Value::Object(used.into_iter().filter_map(|c| Some((c.to_string(), v["eur"].get(c.to_lowercase())?.clone()))).collect::<Map<_, _>>()))
    })
}

pub fn number(text: &str) -> Option<f64> {
    let t: String = text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || ".,' \u{a0}\u{202f}".contains(*c)).collect();
    let t = t.trim_end_matches(|c: char| !c.is_ascii_digit());
    if t.is_empty() {
        return None;
    }
    let cents = t.rfind(['.', ',']).filter(|i| (1..3).contains(&(t.len() - i - 1)));
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let (whole, part) = t.split_at(cents.unwrap_or(t.len()));
    format!("{}.{}0", digits(whole), digits(part)).parse().ok()
}

#[test]
fn laender() {
    assert!(LANDS.lines().count() > 200 && LANDS.lines().all(|l| l.split(' ').count() == 6));
    for (cc, shop, cur) in [
        ("DE", "steam", Some("EUR")),
        ("CZ", "steam", Some("EUR")),
        ("CZ", "epic", Some("CZK")),
        ("TR", "steam", Some("USD")),
        ("TR", "gog", Some("TRY")),
        ("AR", "xbox", Some("ARS")),
        ("AR", "nintendo", Some("ARS")),
        ("CH", "nintendo", None),
        ("GB", "nintendo", Some("GBP")),
        ("JP", "nintendo", Some("JPY")),
        ("PH", "playstation", None),
        ("PL", "playstation", Some("PLN")),
        ("PL", "fanatical", Some("EUR")),
        ("IN", "gmg", Some("INR")),
        ("CH", "gmg", Some("EUR")),
        ("TR", "gmg", Some("USD")),
        ("IN", "gamersgate", Some("INR")),
        ("FR", "gamersgate", Some("EUR")),
        ("PR", "xbox", None),
        ("XX", "steam", None),
    ] {
        assert_eq!(cash(cc, shop), cur, "{cc} {shop}")
    }
    assert_eq!(
        (nearest(SONY, "CH", "fr").unwrap().0, nearest(SONY, "CH", "ja").unwrap().0, nearest(SONY, "CN", "zh").unwrap().0),
        ("fr-CH", "de-CH", "zh-Hans-CN")
    );
}
#[test]
fn betraege() {
    for (a, b) in [
        ("€31,99", Some(31.99)),
        ("€1.299,00", Some(1299.0)),
        ("Kostenlos", None),
        ("£5.49", Some(5.49)),
        ("1 899,00 Kč", Some(1899.0)),
        ("29.990 Ft", Some(29990.0)),
        ("Rs 3,999", Some(3999.0)),
        ("Rp 1,129,000", Some(1129000.0)),
        ("70,000원", Some(70000.0)),
        ("RUB 1 429", Some(1429.0)),
        ("3.999,00 TL", Some(3999.0)),
        ("CHF 79.90", Some(79.9)),
    ] {
        assert_eq!(number(a), b, "{a}")
    }
}
