use super::*;
use crate::{http::J, sys::*};
use serde_json::json;

pub struct Humble;

pub(crate) const FLIGHT: &str = r#"const flight=text=>{
    const b=new TextEncoder().encode(text), d=new TextDecoder(), o={}; let i=0;
    while(i<b.length){
      let c=i; while(c<b.length&&b[c]!==58) c++;
      const id=d.decode(b.slice(i,c)).trim(); i=c+1;
      if(b[i]===84){ let k=i+1; while(b[k]!==44) k++; const n=parseInt(d.decode(b.slice(i+1,k)),16); o[id]=d.decode(b.slice(k+1,k+1+n)); i=k+1+n; continue; }
      let e=i; while(e<b.length&&b[e]!==10) e++;
      try{ o[id]=JSON.parse(d.decode(b.slice(i,e))); }catch(x){}
      i=e+1;
    }
    const full=(v,n)=>{
      if(n>40) return null;
      if(typeof v==='string'){ const m=v.match(/^\$(?:L|@)?([0-9a-f]+)((?::[^:]+)*)$/); if(v==='$undefined') return undefined; if(v.startsWith('$D')) return v.slice(2); if(!m||!(m[1] in o)) return v; let x=o[m[1]]; for(const p of m[2].split(':').slice(1)) x=x==null?x:x[p]; return full(x,n+1); }
      if(Array.isArray(v)) return v.map(x=>full(x,n+1));
      if(v&&typeof v==='object') return Object.fromEntries(Object.entries(v).map(([k,x])=>[k,full(x,n+1)]));
      return v;
    };
    return Object.values(o).map(v=>full(v,0));
  };"#;

const DRIVER: &str = r#"
if(location.host==='www.humblebundle.com' && !window.__pf){ window.__pf=1; (async()=>{
  const PAGE='/home/library', wait=ms=>new Promise(r=>setTimeout(r,ms));
  FLIGHT
  const walk=(v,f)=>{ if(!v||typeof v!=='object') return; if(!Array.isArray(v)&&f(v)) return; for(const x of Object.values(v)) walk(x,f); };
  const action=async()=>{
    const html=await (await fetch(PAGE,{credentials:'include'})).text();
    const list=[...new Set([...html.matchAll(/\/_next\/static\/chunks\/[\w.\-]+\.js/g)].map(m=>m[0]))];
    const found=await Promise.all(list.map(u=>fetch(u).then(r=>r.text()).then(t=>(t.match(/"([0-9a-f]{40,44})",[^"]{0,80}"filterUserLibrary"/)||[])[1]).catch(()=>null)));
    return found.find(Boolean);
  };
  const ask=async(id,page)=>{
    const f=new FormData(), v={requestId:String(page),query:'',sort:'mostRecent',cursor:String(50*page),page:String(page),limit:'50',hideRevealed:'false',hideExpired:'false',dateExpires:''};
    for(const k in v) f.append('_1_'+k,v[k]);
    f.append('0',JSON.stringify([{results:[],pagination:{page:1,totalPages:1,totalDocs:0},success:true},'$K1']));
    const t=await (await fetch(PAGE,{method:'POST',credentials:'include',headers:{'next-action':id,accept:'text/x-component'},body:f})).text();
    let a=null; walk(flight(t),x=>{ if(Array.isArray(x.results)&&x.pagination){ a=x; return true; } }); return a;
  };
  const games={}, keys={}, seen=new Set(); let docs=0, fields='';
  const take=i=>{
    if(seen.has(i.id)) return; seen.add(i.id); const e=i.entitlements||{};
    if((e.downloads||[]).some(d=>d&&(d.platform==='windows'||(d.downloads||[]).some(x=>x&&x.platform==='windows')))) games[i.id]=[i.title,''];
    for(const k of e.keys||[]){ if(!k||k.redeemedAt||(k.redemptionData&&k.redemptionData.keyFormatted)||k.expired||k.giftStatus==='gifted') continue;
      const end=Date.parse(k.unavailableAfter||''); keys[k.id||i.id]=[k.title||i.title,k.type||(i.deliveryMethods||[])[0]||'',String(k.steamAppId||''),end>0?Math.floor(end/1000):0,i.subTitle||'']; }
  };
  const read=async()=>{
    const id=await action(); if(!id) throw 'keine Abfrage';
    const groups=[]; let pages=1;
    for(let n=1;n<=pages&&n<=100;n++){
      const a=await ask(id,n); if(!a) throw 'keine Antwort';
      if(a.error==='not_authenticated'){ if(location.pathname!==PAGE) location.href=PAGE; return; }
      if(!a.success) throw a.error;
      pages=a.pagination.totalPages||1; docs=a.pagination.totalDocs||0;
      for(const i of a.results){ if(!fields) fields=Object.keys(i).join(' '); if(i.itemType==='entitlement-group') groups.push(i.id); else take(i); }
    }
    for(let n=0;n<groups.length;n+=6) await Promise.all(groups.slice(n,n+6).map(async g=>{
      const t=await (await fetch(PAGE+'/group/'+encodeURIComponent(g),{credentials:'include',headers:{RSC:'1'}})).text();
      walk(flight(t),x=>{ if(x.title&&x.entitlements&&(x.entitlements.keys||x.entitlements.downloads)){ take(x); return true; } });
    }));
    PF.done({games:Object.entries(games).map(([k,v])=>[k,...v]),keys:Object.entries(keys).map(([k,v])=>[k,...v]),docs,groups:groups.length,fields});
  };
  for(let n=0;n<8;n++){ try{ return await read(); }catch(x){ await wait(2500); } }
})(); }
"#;

fn app() -> Vec<Value> {
    env_dir("APPDATA")
        .and_then(|d| read_lossy(&d.join("Humble App").join("config.json")))
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| v.arr("/game-collection-4").to_vec())
        .unwrap_or_default()
}

impl Connector for Humble {
    fn info(&self) -> PlatformInfo {
        info("humble", "Humble Bundle", "#cb272c", true, "")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Humble Store"]
    }
    fn client(&self) -> Option<Client> {
        Some(Client { scheme: "humble", processes: &["Humble App.exe"], settle: 6 })
    }
    fn refresh_by_window(&self) -> bool {
        true
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        Ok(app()
            .iter()
            .filter(|g| ["installed", "downloaded"].contains(&g.s("/status").to_lowercase().as_str()))
            .filter_map(|g| {
                let id = g.s("/downloadMachineName");
                let id = if id.is_empty() { g.s("/machineName") } else { id };
                let dir = g.s("/filePath");
                let exe = Some(g.s("/executablePath"))
                    .filter(|e| !e.is_empty() && !dir.is_empty())
                    .map(|e| format!("{}\\{}", dir.trim_end_matches('\\'), e.trim_start_matches('\\')));
                (!id.is_empty() && !g.s("/gameName").is_empty()).then(|| Entry {
                    platform: "humble".into(),
                    id,
                    title: g.s("/gameName"),
                    owned: true,
                    installed: true,
                    exe,
                    install_dir: Some(dir).filter(|d| !d.is_empty()),
                    cover: Some(g.s("/imagePath")).filter(|u| u.starts_with("https://")),
                    last_played: g["lastPlayed"].as_i64().or_else(|| g.s("/lastPlayed").parse().ok()).filter(|t| *t > 0),
                    extra: json!({"app": true}),
                    ..Default::default()
                })
            })
            .collect())
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        let Some(s) = ctx.db.secret("humble") else { return Ok(None) };
        let mut out: Vec<Entry> = vec![];
        for g in s.arr("/games") {
            out.push(Entry { platform: "humble".into(), id: g.s("/0"), title: g.s("/1"), owned: true, ..Default::default() })
        }
        for k in s.arr("/keys") {
            let t = k.s("/1");
            if out.iter().any(|e| norm(&e.title) == norm(&t)) {
                continue;
            }
            out.push(Entry {
                platform: "humble".into(),
                id: format!("key:{}", k.s("/0")),
                title: t,
                owned: true,
                extra: json!({"key": k.s("/2")}),
                ..Default::default()
            });
        }
        out.retain(|e| !e.id.is_empty() && !e.title.is_empty());
        Ok(Some(out))
    }
    fn login(&self, _: &Ctx) -> Option<WebLogin> {
        login("humble", "https://www.humblebundle.com/home/library", &["www.humblebundle.com"], &DRIVER.replace("FLIGHT", FLIGHT))
    }
    fn finish_login(&self, ctx: &Ctx, p: &Value) -> Result<()> {
        if !p["games"].is_array() && !p["keys"].is_array() {
            bail!("Humble hat keine Bibliothek geliefert")
        }
        if p["docs"].as_u64() > Some(0) && p["groups"] == 0 && !p.s("/fields").contains("entitlements") {
            bail!("Humble hat {} Einträge geliefert, die Leikora nicht lesen kann ({})", p["docs"], p.s("/fields"))
        }
        ctx.db.set_kv("docs_humble", &p["docs"].as_u64().unwrap_or(0))?;
        ctx.db.set_secret("humble", p)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        if e.extra["key"].is_string() {
            return Ok(Launch::uri("https://www.humblebundle.com/home/keys"));
        }
        Ok(match (a, &e.exe) {
            (Action::Play, Some(x)) => Launch::Exe { path: x.clone(), args: vec![], cwd: e.install_dir.clone() },
            (Action::Play, None) => Launch::uri(format!("humble://launch/{}", e.id)),
            (Action::Uninstall, _) if e.extra["app"] == true => Launch::uri(format!("humble://uninstall/{}", e.id)),
            (Action::Store, _) => Launch::uri("https://www.humblebundle.com/store"),
            _ => Launch::uri("https://www.humblebundle.com/home/library"),
        })
    }
}
