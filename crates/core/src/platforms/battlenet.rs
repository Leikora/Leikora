use super::*;
use crate::{http::J, sys::*};
use serde_json::json;

pub struct BattleNet;

const DRIVER: &str = r#"
if(location.pathname.startsWith('/login') && !window.pfKeep){
  window.pfKeep=setInterval(()=>{ if(!document.querySelector('input[type=password]')) return;
    const l=[...document.querySelectorAll('input[type=checkbox]')],
      c=l.find(x=>/persist|remember|keep/i.test(x.name+' '+x.id)) || (l.length===1 && l[0]);
    if(c){ clearInterval(window.pfKeep); if(!c.checked) c.click(); } },400);
}
if(location.host==='account.battle.net' && !location.pathname.startsWith('/login')){
  PF.get('/api/games-and-subs').then(async g=>{ if(!g||!g.gameAccounts) return;
    const c=await PF.get('/api/classic-games').catch(()=>null);
    PF.done({games:g.gameAccounts.map(x=>({titleId:x.titleId,name:x.localizedGameName||x.gameAccountName,status:x.gameAccountStatus})),
      classic:((c&&c.classicGames)||[]).map(x=>({name:x.localizedGameName}))}); }).catch(()=>{});
}
"#;

const CODES: &[(&str, &str, &str)] = &[
    ("wow", "WoW", "World of Warcraft"),
    ("wow_classic", "WoWC", "World of Warcraft Classic"),
    ("d3", "D3", "Diablo III"),
    ("s2", "S2", "StarCraft II"),
    ("s1", "S1", "StarCraft"),
    ("hs_beta", "WTCG", "Hearthstone"),
    ("hero", "Hero", "Heroes of the Storm"),
    ("heroes", "Hero", "Heroes of the Storm"),
    ("prometheus", "Pro", "Overwatch 2"),
    ("fenris", "Fen", "Diablo IV"),
    ("osi", "OSI", "Diablo II: Resurrected"),
    ("w3", "W3", "Warcraft III: Reforged"),
    ("viper", "VIPR", "Call of Duty: Black Ops 4"),
    ("odin", "ODIN", "Call of Duty: Modern Warfare"),
    ("lazarus", "LAZR", "Call of Duty: Modern Warfare 2 Campaign Remastered"),
    ("zeus", "ZEUS", "Call of Duty: Black Ops Cold War"),
    ("fore", "FORE", "Call of Duty: Vanguard"),
    ("auks", "AUKS", "Call of Duty"),
    ("anbs", "ANBS", "Diablo Immortal"),
    ("rtro", "RTRO", "Blizzard Arcade Collection"),
    ("wlby", "WLBY", "Crash Bandicoot 4: It's About Time"),
];

fn code_of(id: u64) -> String {
    id.to_be_bytes().iter().filter(|b| b.is_ascii_alphanumeric()).map(|b| *b as char).collect()
}

impl Connector for BattleNet {
    fn info(&self) -> PlatformInfo {
        info("battlenet", "Battle.net", "#2aa8ff", true, "")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Blizzard", "Battle.net"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "battlenet", processes: &["Battle.net.exe"], settle: 8 })
    }
    fn refresh_by_window(&self) -> bool {
        true
    }

    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        for (h, k, _) in uninstall_entries() {
            let g = |n: &str| reg_str(h, &k, n);
            let Some(uid) = g("UninstallString")
                .filter(|u| u.contains("Battle.net"))
                .and_then(|u| u.split("--uid=").nth(1).and_then(|s| s.split([' ', '"']).next()).map(str::to_string))
            else {
                continue;
            };
            if uid == "battle.net" || uid.is_empty() {
                continue;
            }
            let (Some(title), Some(dir)) = (g("DisplayName"), g("InstallLocation")) else { continue };
            let known = CODES.iter().find(|c| c.0 == uid);
            let id = known.map(|c| c.1.to_string()).unwrap_or(uid);
            if out.iter().any(|e| e.id == id) {
                continue;
            }
            out.push(Entry {
                platform: "battlenet".into(),
                id,
                title,
                owned: true,
                installed: true,
                install_dir: Some(dir),
                exe: g("DisplayIcon"),
                size: dir_size_hint(g("EstimatedSize")),
                extra: json!({"known": known.is_some()}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(s) = ctx.db.secret("battlenet") else { return Ok(None) };
        let mut out: Vec<Entry> = vec![];
        for g in s.arr("/games") {
            let code = code_of(g["titleId"].as_u64().unwrap_or(0));
            let title = CODES.iter().find(|c| c.1 == code).map(|c| c.2.to_string()).unwrap_or(g.s("/name"));
            if code.is_empty() || title.is_empty() || out.iter().any(|e| e.id == code) {
                continue;
            }
            out.push(Entry { platform: "battlenet".into(), id: code, title, owned: true, extra: json!({"known": true}), ..Default::default() });
        }
        for g in s.arr("/classic") {
            let t = g.s("/name");
            if !t.is_empty() {
                out.push(Entry { platform: "battlenet".into(), id: norm(&t), title: t, owned: true, extra: json!({"classic": true}), ..Default::default() })
            }
        }
        Ok(Some(out))
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        let hosts = ["account.battle.net", "eu.account.battle.net", "us.account.battle.net", "kr.account.battle.net", "tw.account.battle.net"];
        login("battlenet", "https://account.battle.net/games", &hosts, DRIVER).map(|l| WebLogin { form: Some("/login"), ..l })
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        ctx.db.set_secret("battlenet", p)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match a {
            Action::Play if e.extra["known"] == true => match scheme_exe("battlenet") {
                Some(p) => Launch::Exe { path: p, args: vec![format!("--exec=launch {}", e.id)], cwd: None },
                None => bail!("Battle.net ist nicht installiert"),
            },
            Action::Play if e.exe.is_some() => Launch::Exe { path: e.exe.clone().unwrap(), args: vec![], cwd: e.install_dir.clone() },
            _ if e.extra["classic"] == true => Launch::uri("https://account.battle.net/games#classic-game-accounts"),
            Action::Play | Action::Install => Launch::uri(format!("battlenet://{}", e.id)),
            Action::Uninstall => uninstall_via_windows(),
            Action::Store => Launch::uri("https://shop.battle.net/"),
        })
    }
}
#[test]
fn kuerzel() {
    assert_eq!(code_of(5730135), "WoW");
    assert_eq!(code_of(1465140039), "WTCG");
    assert_eq!(code_of(4613486), "Fen");
    assert_eq!(code_of(17459), "D3");
}
