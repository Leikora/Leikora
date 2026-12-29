use super::*;

impl Engine {
    pub(super) fn tag_offers(&self, mut v: Value) -> Value {
        let lang = self.ctx.region().2;
        for n in v["notes"].as_array_mut().into_iter().flatten() {
            n["why"] = json!(super::words::speak(&lang, &n.s("/why")))
        }
        for o in v["offers"].as_array_mut().into_iter().flatten() {
            let shop = o.s("/shop");
            for d in o["drm"].as_array_mut().into_iter().flatten().filter(|d| *d == "DRM-frei") {
                *d = json!(self.ctx.pick("DRM-free", "DRM-frei"))
            }
            if let Some(c) = self.conns.iter().find(|c| c.shop_names().iter().any(|n| n.eq_ignore_ascii_case(&shop))) {
                o["platform"] = json!(c.info().id);
                o["client"] = json!(c.client().map(|c| sys::scheme_exe(c.scheme).is_some()).unwrap_or(c.info().id == "xbox" && cfg!(windows)));
            }
        }
        v
    }

    pub(super) fn buy(&self, start: &str) -> Result<Value> {
        let u = url::Url::parse(start)?;
        if self.on("open_in_client") {
            for c in &self.conns {
                let Some(uri) = c.store_uri(&u) else { continue };
                let there = match c.client() {
                    Some(cl) => sys::scheme_exe(cl.scheme).is_some(),
                    None => cfg!(windows),
                };
                if there && sys::open(&uri).is_ok() {
                    return Ok(json!({"in": "client", "name": c.info().name, "uri": uri}));
                }
            }
        }
        self.open_web(u.as_str())?;
        Ok(json!({"in": "web", "uri": u.as_str()}))
    }

    pub(super) fn open_store(&self, p: &str) -> Result<Value> {
        let (epic, sony, xbox) = (self.ctx.epic_lang(), self.ctx.sony().to_lowercase(), self.ctx.xbox_web());
        let (epic, sony, xbox) = (
            format!("https://store.epicgames.com/{epic}/"),
            format!("https://store.playstation.com/{sony}/"),
            format!("https://www.xbox.com/{xbox}/games/browse"),
        );
        let nin = match self.ctx.america() {
            Some("en-US") => "https://www.nintendo.com/us/store/".to_string(),
            Some(l) => format!("https://www.nintendo.com/{}/store/", l.to_lowercase()),
            None if self.ctx.cash("nintendo") == Some("JPY") => "https://store-jp.nintendo.com/".into(),
            None => "https://www.nintendo.com/region-selector/".into(),
        };
        let (client, web) = match p {
            "steam" => (Some("steam://openurl/https://store.steampowered.com/"), "https://store.steampowered.com/"),
            "epic" => (Some("com.epicgames.launcher://store"), epic.as_str()),
            "gog" => (Some("goggalaxy://openStoreUrl/https://www.gog.com/"), "https://www.gog.com/"),
            "xbox" => (Some("ms-windows-store://navigatetopage/?Id=Gaming"), xbox.as_str()),
            "ea" => (None, "https://www.ea.com/games"),
            "ubisoft" => (None, "https://store.ubisoft.com/"),
            "battlenet" => (None, "https://shop.battle.net/"),
            "amazon" => (None, "https://gaming.amazon.com/"),
            "playstation" => (None, sony.as_str()),
            "nintendo" => (None, if self.ctx.region().0 == "DE" { "https://www.nintendo.com/de-de/" } else { nin.as_str() }),
            "humble" => (None, "https://www.humblebundle.com/store"),
            "indiegala" => (None, "https://www.indiegala.com/store"),
            "riot" => (None, "https://www.riotgames.com/"),
            "hoyoplay" => (None, "https://hoyoplay.hoyoverse.com/"),
            "wargaming" => (None, "https://wargaming.net/games"),
            "paradox" => (None, "https://www.paradoxinteractive.com/games"),
            "minecraft" => (None, "https://www.minecraft.net/"),
            "rockstar" => (None, "https://store.rockstargames.com/"),
            "itch" => (None, "https://itch.io/"),
            _ => bail!("Kein Shop bekannt"),
        };
        let c = self.conn(p)?;
        if self.on("open_in_client") {
            let exe = c.client().and_then(|cl| sys::scheme_exe(cl.scheme));
            let ok = match (&exe, client) {
                (_, Some(u)) if exe.is_some() || (p == "xbox" && cfg!(windows)) => sys::open(u).is_ok(),
                (Some(x), None) => sys::run(x, &[], None).is_ok(),
                _ => false,
            };
            if ok {
                return Ok(json!({"in": "client", "name": c.info().name}));
            }
        }
        self.open_web(web)?;
        Ok(json!({"in": "web", "name": c.info().name}))
    }
    pub(super) fn open_web(&self, u: &str) -> Result<()> {
        let p = url::Url::parse(u)?;
        if !matches!(p.scheme(), "https" | "http") {
            bail!("Nur Webadressen erlaubt")
        }
        sys::open(p.as_str())
    }
}
