use crate::{
    http::enc,
    model::WebLogin,
    platforms::{epic, humble, login, Ctx},
};

const STEAM: &str = r#"
if(location.pathname.startsWith('/login')){ if(SILENT&&!window.__pfb){ window.__pfb=1; setTimeout(()=>PF.done({out:true}),12000); } }
else if(!window.__pfb){window.__pfb=1;(async()=>{
  const nap=n=>new Promise(r=>setTimeout(r,n)), flat=e=>(e?e.textContent:'').replace(/\s+/g,' ').trim();
  const load=async(url,o)=>{ for(let i=0;;i++){ const r=await fetch(url,{credentials:'include',...o}); if(r.ok) return r; if(i>4) throw 'HTTP '+r.status; await nap(1500*(i+1)); } };
  const rows=[]; let market=0, all=0;
  const take=html=>{
    const t=document.createElement('template'); t.innerHTML=/<table/i.test(html)?html:'<table><tbody>'+html+'</tbody></table>';
    for(const r of t.content.querySelectorAll('.wallet_table_row')){
      const c=n=>r.querySelector('.wht_'+n), items=c('items'), type=c('type'), total=c('total');
      if(!items||!type||!total) continue;
      all++; document.title='PF:'+all;
      const kind=flat([...type.children].find(e=>!e.matches('.wth_payment'))||type), gone=e=>!!e&&(/refunded/.test(e.className)||!!e.querySelector('[class*=refunded]'));
      if(/market/i.test(kind)||/community market/i.test(flat(items))){ market++; continue; }
      const own=[...items.children].filter(e=>!e.matches('.wth_payment')&&flat(e)), note=flat(items.querySelector('.wth_payment'));
      rows.push([flat(c('date')),kind,flat(total),own.length?own.map(e=>[flat(e),gone(e)]):[[flat(items),false]],gone(total)||/refunded/.test(items.className),note]);
    }
  };
  try{
    const first=await load('/account/history/?l=english');
    if(new URL(first.url).pathname.startsWith('/login')) return SILENT?PF.done({out:true}):PF.go('https://store.steampowered.com/login/?redir=account%2Fhistory%2F&redir_ssl=1');
    const html=await first.text(), find=re=>(html.match(re)||[])[1];
    take(new DOMParser().parseFromString(html,'text/html').querySelector('.wallet_history_table')?.outerHTML||'');
    let cursor=find(/g_historyCursor\s*=\s*(\{[^;]*\})\s*;/); cursor=cursor?JSON.parse(cursor):null;
    const sid=find(/g_sessionID\s*=\s*"([^"]+)"/)||(document.cookie.match(/sessionid=([^;]+)/)||[])[1]||'', seen=new Set();
    while(cursor){
      const key=JSON.stringify(cursor); if(seen.has(key)) break; seen.add(key);
      const body=new URLSearchParams({sessionid:sid,l:'english'});
      for(const [k,v] of Object.entries(cursor)) body.append('cursor['+k+']',v);
      const j=await (await load('/account/AjaxLoadMoreHistory/?l=english',{method:'POST',body})).json();
      if(j.html) take(j.html);
      cursor=j.cursor||null; await nap(200);
    }
    const lic=[]; let miss='';
    try{
      const text=x=>{ const a=document.createElement('textarea'); for(let i=0;i<2&&/&\w+;/.test(x);i++){ a.innerHTML=x; x=a.value; } return x; };
      for(let page=0,at=0,url='/account/licenses/?l=english';url&&page<400;page++){
        const html=await (await load(url)).text(), t=new DOMParser().parseFromString(html,'text/html'); url='';
        for(const r of t.querySelectorAll('.account_table tr')){
          if(r.cells.length<3||r.querySelector('th')) continue;
          const name=r.cells[1].cloneNode(true), how=flat(r.cells[2]); name.querySelectorAll('.free_license_remove_link,a').forEach(e=>e.remove());
          if(/gift|guest|retail/i.test(how)) lic.push([flat(r.cells[0]),text(flat(name)),/retail/i.test(how)?'key':'gift']);
        }
        document.title='PF:'+(all+lic.length);
        let best=Infinity;
        for(const m of html.matchAll(/continuationToken=([^&"'\s<>]+)(?:&amp;|&)offset=(\d+)|offset=(\d+)(?:&amp;|&)continuationToken=([^&"'\s<>]+)/g)){
          const to=+(m[2]||m[3]); if(to>at&&to<best){ best=to; url='/account/licenses/?l=english&continuationToken='+(m[1]||m[4])+'&offset='+to; }
        }
        at=best; await nap(150);
      }
    }catch(e){ miss=String(e&&e.message||e); }
    PF.done({rows,market,all,lic,miss,acc:find(/g_AccountID\s*=\s*(\d+)/)||''});
  }catch(e){ PF.done({err:String(e&&e.message||e)}); }
})();}
"#;

const FRAME: &str = r#"
if(!window.__pfb){window.__pfb=1;(async()=>{
  const nap=n=>new Promise(r=>setTimeout(r,n)), START='START_URL';
  if(location.host!=='MAIN_HOST'||/LOGIN_PATH/.test(location.pathname)){
    if('BACK_HOST'&&location.host==='BACK_HOST') return PF.go(START);
    if(SILENT) setTimeout(()=>PF.done({out:true}),12000);
    return;
  }
  let rows=[], got=0, free=0, shape='', none='';
  const beat=()=>{ document.title='PF:'+got; };
  const json=async(url,o)=>{ for(let i=0;;i++){
    beat(); let r, t; try{ r=await fetch(url,{credentials:'include',signal:AbortSignal.timeout(25000),...o,headers:{accept:'application/json',...(o&&o.headers)}}); t=await r.text(); }catch(e){ if(i<2){ await nap(1000); continue; } throw got?'keine Antwort':'out'; }
    if((r.status===429||r.status>=500||got&&[401,403].includes(r.status))&&i<4){ await nap(3000*(i+1)); continue; }
    if([401,403].includes(r.status)) throw got?'HTTP '+r.status:'out'; if(!r.ok) throw 'HTTP '+r.status;
    try{ return JSON.parse(t); }catch(e){ if(got&&i<3){ await nap(3000); continue; } throw got?'unlesbare Antwort':'out'; } } };
  const add=(a,k,t,c,i,n)=>++got&&rows.push({a,k:String(k||''),t:t??null,c:c||'',i,n:n||''});
  const val=x=>x&&typeof x==='object'?x.formattedValue??x.formatted??x.amount??x.value??null:x??null, cur=x=>x&&typeof x==='object'?x.currencyCode||x.currency||x.code||x.symbol||'':'';
  const bad=s=>/refunded|cancel|declin|fail/i.test(s)?'refund':0;
  const dig=(v,alt)=>{
    if(!v||typeof v!=='object') return;
    if(Array.isArray(v)) return v.forEach(x=>dig(x,alt));
    const e=Object.entries(v), one=(re,ok)=>(e.find(([k,x])=>re.test(k)&&ok(x))||[])[1], text=x=>typeof x==='string'&&!!x.trim(), cash=x=>typeof val(x)==='number'||/\d/.test(val(x)||'');
    const name=o=>{ const l=Object.entries(o); for(const re of [/^(local)?title$/i,/title$/i,/name$/i,/description$/i]){ const h=l.find(([k,x])=>re.test(k)&&text(x)); if(h) return h[1]; } };
    const day=one(/date|created|purchased/i,x=>typeof x==='number'&&x>1e9||text(x)&&/\d{4}/.test(x)), sum=[/^(local|grand|order)?total$/i,/total/i,/amount|price|spent/i].map(re=>one(re,cash)).find(x=>x!=null);
    const list=one(/items|products|lines/i,x=>Array.isArray(x)&&x.some(i=>i&&name(i)));
    const title=name(v)||alt&&alt(v);
    if(day==null||sum==null||!(list||title)) return e.forEach(([,x])=>dig(x,alt));
    const state=o=>Object.entries(o).filter(([k,x])=>/status|state|type/i.test(k)&&text(x)).map(x=>x[1]).join(' ');
    const price=o=>val((Object.entries(o).find(([k,x])=>/^(local)?total(price)?$|^price$|^amount$/i.test(k)&&cash(x))||[])[1]);
    add(day,state(v),val(sum),cur(sum)||one(/currency/i,text)||'',list?list.filter(i=>i&&name(i)).map(i=>[name(i),price(i),bad(state(i))]):[[title,null,0]]);
  };
  const read=async()=>{ BODY };
  for(;;){
    try{ rows=[]; got=free=0; await read(); return PF.done({rows,free,shape,none}); }
    catch(e){ const t=String(e&&e.message||e); if(got) return PF.done({rows,free,part:t}); if(e!=='out') return PF.done({err:t}); }
    const n=+(sessionStorage.__pfn||0), may=n<(SILENT?RETRY:2);
    if(may&&GO_URL){ sessionStorage.__pfn=n+1; return PF.go(GO_URL); }
    if(SILENT){ const w=+(sessionStorage.__pfw||0); if(w>=PATIENCE) return PF.done({out:true}); sessionStorage.__pfw=w+1; }
    await nap(4000);
  }
})();}
"#;

const EPIC: &str = r#"
  const seen=new Set(), all=[]; let p='';
  const book=()=>{ rows=[]; free=0; const back={}; for(const o of all) if(/refund/i.test(o.orderType)) for(const i of o.items||[]) if(i.offerId) back[i.offerId]=Math.max(back[i.offerId]||0,o.createdAtMillis);
    for(const o of all){ const l=o.items||[], t=(o.total||o.subtotal||{}).amount;
      rows.push({a:o.createdAtMillis,k:[o.orderType,o.orderStatus].join(' '),t:t==null?null:t/100,c:(o.total||{}).currency||(l[0]||{}).currency||'',n:'',i:l.map(i=>[i.description,(+i.amount||0)/100,i.giftRecipient?'gift':back[i.offerId]>o.createdAtMillis?'refund':bad(i.status||'')])}); } };
  try{ for(;;){
    const v=await json('/account/v2/payment/ajaxGetOrderHistory?count=50&sortDir=DESC&sortBy=DATE&nextPageToken='+encodeURIComponent(p)+'&locale=en-US');
    if(!v||!Array.isArray(v.orders)) throw 'out';
    for(const o of v.orders){ if(o.orderId&&seen.has(o.orderId)) continue; seen.add(o.orderId); all.push(o); got++; }
    p=v.nextPageToken; if(!p||seen.has(p)) break; seen.add(p); await nap(60);
  } }finally{ book(); }
  if(!all.length) none='empty';
"#;

const GOG: &str = r#"
  let l=[];
  for(let n=1,all=1;n<=all&&n<300;n++){
    const v=await json('/account/settings/orders/data?canceled=false&completed=true&in_progress=false&not_redeemed=true&pending=false&redeemed=true&page='+n);
    if(!v||!Array.isArray(v.orders)) throw 'out'; l.push(...v.orders); all=v.totalPages||1; await nap(200);
  }
  for(const o of l){ const gift=Object.entries(o).some(([k,x])=>/gift/i.test(k)&&x&&(x===true||typeof x==='string'||x.email));
    add(o.date,gift?'gift':o.status,val(o.total),cur(o.total),(o.products||[]).map(p=>[p.title,val(p.price),p.isRefunded?'refund':0])); }
  if(l.length) return;
  if(!location.pathname.includes('/settings/orders')) return PF.go(START);
  for(let i=0;i<20&&!document.querySelector('[gog-order-item]');i++) await nap(500);
  for(const e of document.querySelectorAll('[gog-order-item]')){
    const all=s=>[...e.querySelectorAll(s)].map(x=>x.textContent.replace(/\s+/g,' ').trim()), n=all('[hook-test="productTitle"]'), p=all('[data-cy="product-price"]'), d=e.querySelector('[gog-relative-time]');
    if(n.length) add(+(d&&d.getAttribute('gog-relative-time')),/refunded/i.test(e.textContent)?'refunded':'',null,'',n.map((t,i)=>[t,p.length===n.length?p[i]:null,0]));
  }
"#;

const HUMBLE: &str = r#"
  FLIGHT
  const PAGE='/home/purchases', flat=e=>{ const w=document.createTreeWalker(e,NodeFilter.SHOW_TEXT,n=>/^(SCRIPT|STYLE)$/.test(n.parentNode.tagName)?2:1), l=[]; while(w.nextNode()) l.push(w.currentNode.data); return l.join(' ').replace(/\s+/g,' ').trim(); }, seen=new Set();
  const fresh=n=>{ const l=rows.splice(n); got-=l.length; for(const r of l){ const k=[r.a,r.t,r.i[0]&&r.i[0][0]].join(); if(!seen.has(k)){ seen.add(k); rows.push(r); got++; } } return rows.length>n; };
  const order=o=>{ const e=Object.entries(o).find(([k,x])=>/^(order|purchase|transaction)?_?(id|number)$/i.test(k)&&x&&typeof x!=='object'); return e&&'Humble-Bestellung '+String(e[1]).slice(0,12); };
  let data=[];
  for(let n=1;n<61;n++){
    let r; try{ r=await fetch(PAGE+(n>1?'?page='+n:''),{credentials:'include',headers:{RSC:'1'}}); }catch(e){ throw 'out'; }
    if(new URL(r.url).host!==location.host||/login/.test(new URL(r.url).pathname)) throw 'out';
    const was=rows.length, f=flight(await r.text()); if(n===1) data=f; f.forEach(x=>dig(x,order)); beat(); if(!fresh(was)) break;
  }
  if(rows.length) return;
  const words=[]; const find=v=>{ if(!v||typeof v!=='object') return; if(typeof v.noOrders==='string') words.push(v); Object.values(v).forEach(find); }; data.forEach(find);
  const says=t=>typeof t==='string'&&t.length>3&&flat(document.body).includes(t.replace(/\s+/g,' ').trim());
  const nothing=()=>words.some(w=>says(w.noOrders))&&(none=words.some(w=>Object.values(w.legacySyncBanner||{}).some(says))?'late':'empty');
  const DAY=/\b(\d{1,2}[./]\d{1,2}[./]\d{4}|\d{4}-\d\d-\d\d|[A-Za-zäÄ]{3,9}\.? \d{1,2},? \d{4}|\d{1,2}\.? [A-Za-zäÄ]{3,9}\.? \d{4})\b/, CASH=/(?:US\$|[$€£]|EUR|USD|GBP)\s?\d[\d.,]*|\d[\d.,]*\s?(?:[$€£]|EUR|USD|GBP)/g;
  const both=e=>{ const t=flat(e); return t.length<600&&DAY.test(t)&&t.search(CASH)>=0; };
  const scan=()=>{ const was=rows.length;
    for(const e of document.querySelectorAll('main *, body *')){ if(!both(e)||[...e.children].some(both)) continue;
      const t=flat(e), leaf=[...e.querySelectorAll('*')].filter(x=>!x.children.length).map(flat), id=(t.match(/#?\b(?=[A-Z0-9-]*\d)[A-Za-z0-9-]{6,}\b/)||[])[0];
      const n=leaf.filter(x=>/[a-z]{3}/i.test(x)&&!DAY.test(x)&&x.search(CASH)<0&&!/^(order|bestell|total|gesamt|status|complete|paid|view|details|refund|invoice|receipt|date|datum)/i.test(x)&&x!==id).sort((a,b)=>b.length-a.length)[0];
      add(t.match(DAY)[0],/refunded|erstattet/i.test(t)?'refunded':'',t.match(CASH).pop(),'',[[n||'Humble-Bestellung '+(id||''),null,0]]); }
    return fresh(was); };
  for(let i=0;i<24&&!rows.length;i++){ await nap(500); if(!scan()&&i>7&&nothing()) return; }
  for(let i=0;rows.length&&i<60;i++){
    const b=[...document.querySelectorAll('a,button')].find(x=>!x.disabled&&x.getAttribute('aria-disabled')!=='true'&&/^(next|weiter|nächste|load more|show more|mehr|›|»|>)/i.test((x.getAttribute('aria-label')||flat(x)).trim()));
    if(!b) break; b.click(); let more=false; for(let k=0;k<8&&!more;k++){ await nap(500); more=scan(); } beat(); if(!more) break;
  }
  if(rows.length) return;
  const veil=t=>String(t).slice(0,60).replace(/\p{L}/gu,'x').replace(/\d/g,'0'), keys=new Set();
  const look=v=>{ if(!v||typeof v!=='object') return; if(Array.isArray(v)) return v.forEach(look); const e=Object.entries(v); if(e.length>2) keys.add(e.map(([k,x])=>(/\d/.test(k)?veil(k):k)+':'+(x===null?'null':Array.isArray(x)?'[]':typeof x)).join(' ').slice(0,400)); e.forEach(([,x])=>look(x)); };
  const tree=(e,n)=>n>14?'':[...e.children].filter(x=>!/^(SCRIPT|STYLE|SVG)$/i.test(x.tagName)).map(x=>' '.repeat(n)+x.tagName.toLowerCase()+(x.children.length?'':' '+veil(flat(x)))+'\n'+tree(x,n+1)).join('');
  data.forEach(look); shape=[...keys].slice(0,120).join('\n').slice(0,40000)+'\n\n'+tree(document.querySelector('main')||document.body,0).slice(0,40000);
"#;

const BATTLENET: &str = r#"
  const seen=new Set();
  for(const r of [2,1,3]){
    const v=await json('/api/transactions?regionId='+r); if(!v||!Array.isArray(v.purchases)) throw 'out';
    for(const p of v.purchases){ const k=JSON.stringify(p); if(seen.has(k)) continue; seen.add(k);
      const d=(Object.entries(p).find(([k,x])=>/date|time/i.test(k)&&x)||[])[1];
      add(d,p.status,p.formattedTotal??val(p.total),cur(p.total),[[p.productTitle,null,0]]); }
  }
"#;

const NINTENDO: &str = r#"
  const hit=window.__pfh||(window.__pfh=[]);
  if(!window.__pff){ const F=window.__pff=window.fetch; window.fetch=async(...a)=>{ const r=await F(...a);
    try{ const o=a[1]||{}, u=String(a[0]&&a[0].url||a[0]); if(/graphql/i.test(u.split('?')[0])&&/transaction/i.test(u.replace(/^[^?]*/,'')+(typeof o.body==='string'?o.body:''))) hit.push([u,o]); }catch(e){}
    return r; }; }
  for(let i=0;i<50&&!hit.length;i++) await nap(500);
  if(!hit.length) throw 'out'; await nap(1000);
  const [u,o]=hit[hit.length-1], h={}; new Headers(o.headers).forEach((v,k)=>h[k]=v);
  const ask=n=>{ const a=new URL(u,location.href);
    if(typeof o.body==='string'){ const b=JSON.parse(o.body); b.variables.offset=n; return json(a.href,{method:o.method||'POST',headers:h,credentials:o.credentials||'same-origin',body:JSON.stringify(b)}); }
    const v=JSON.parse(a.searchParams.get('variables')||'{}'); v.offset=n; a.searchParams.set('variables',JSON.stringify(v)); return json(a.href,{headers:h,credentials:o.credentials||'same-origin'}); };
  for(let n=0,all=1;n<all&&n<5000;){
    const v=await ask(n), l=(((v||{}).data||{}).account||{}).transactionHistories; if(!l||!Array.isArray(l.transactionHistories)) throw got?'unlesbare Antwort':'out';
    all=(l.offsetInfo||{}).total||0; if(!l.transactionHistories.length) break;
    for(const t of l.transactionHistories){ const pay=['PURCHASE','SEND_PRESENT'].includes(t.transactionType);
      add(t.datetime,(t.transactionType==='SEND_PRESENT'?'gift ':'')+(t.itemType==='CONSUMABLE'||t.consumableItemName?'consumable':''),pay?val(t.amount):null,'',[[[t.title,t.consumableItemName].filter(Boolean).join(' - ')||'Nintendo eShop',null,0]]); }
    n+=l.transactionHistories.length; await nap(150);
  }
  if(!rows.length) none='empty';
"#;

const PLAYSTATION: &str = r#"
  const time=d=>encodeURIComponent(d.replace('Z','+0000')), seen=new Set(); let end=new Date().toISOString();
  const ask=async e=>{ const q='limit=100&startDate='+time('2006-01-01T00:00:00.000Z')+'&endDate='+time(e)+'&includePurged=false&transactionTypes=PRODUCT_PURCHASE,VOUCHER_PURCHASE,CYCLE_SUBSCRIPTION';
    try{ return await json('/api/graphql/v1/transact/transaction/history?'+q); }catch(x){ if(x==='out') throw x; return json('/api/transactions/v2/history?'+q); } };
  while(end&&!seen.has(end)){
    seen.add(end); const v=await ask(end); if(!v||!Array.isArray(v.transactions)) throw 'out';
    for(const t of v.transactions){ const l=(t.additionalInfo||{}).orderItems||[]; if(l.length) add((t.transactionDetail||{}).transactionDate,'',null,t.currencyCode,l.map(i=>[i.productName,val(i.totalPrice),0])); }
    end=v.nextEndDate; await nap(200);
  }
"#;

const XBOX: &str = r#"
  const hit=[], test=u=>/billing\/orders\/list/.test(String(u));
  if(!window.__pfh){ window.__pfh=hit; const F=window.fetch, X=XMLHttpRequest.prototype, O=X.open, H=X.setRequestHeader;
    window.fetch=async(...a)=>{ const r=await F(...a), u=a[0]&&a[0].url||a[0]; if(test(u)&&r.ok){ const h={}; new Headers((a[1]||{}).headers||(a[0]||{}).headers).forEach((v,k)=>h[k]=v); hit.push([String(u),h]); } return r; };
    X.open=function(m,u,...r){ this.__u=u; this.__h={}; return O.call(this,m,u,...r); };
    X.setRequestHeader=function(k,v){ if(this.__h) this.__h[k]=v; if(test(this.__u)&&!hit.some(x=>x[0]===String(this.__u))) hit.push([String(this.__u),this.__h]); return H.call(this,k,v); }; }
  for(let i=0;i<24&&!window.__pfh.length;i++) await nap(500);
  const t=document.querySelector('input[name=__RequestVerificationToken]'), [u,h]=window.__pfh[0]||['/billing/orders/list?orderTypeFilter=All&filterChangeCount=0&isInD365Orders=true&isPiDetailsRequired=true&timeZoneOffsetMinutes=0',t?{__RequestVerificationToken:t.value}:{}];
  const next=v=>{ if(!v||typeof v!=='object') return; for(const [k,x] of Object.entries(v)){ if(/continuationToken/i.test(k)&&typeof x==='string'&&x) return x; const d=next(x); if(d) return d; } };
  const seen=new Set(), a=new URL(u,location.href); a.searchParams.set('period','AllTime'); a.searchParams.delete('continuationToken');
  for(;;){ const v=await json(a.href,{headers:h}); dig(v); const c=next(v); if(!c||seen.has(c)) break; seen.add(c); a.searchParams.set('continuationToken',c); await nap(250); }
"#;

const EA: &str = r#"
  const v=await json('/am/data/1/order-history?dateRange=ALL'), l=((v||{}).result||{}).orders; if(!Array.isArray(l)) throw 'out';
  for(const o of l) add(o.date,[o.gift?'gift':'',o.transactionType&&o.transactionType!=='DEBIT'?'refund':'',o.status,o.statusReason].join(' '),o.displayTotal,o.currency,(o.items||[]).map(i=>[i.name,i.displayTotalPrice??null,bad(i.status||'')]));
  if(!l.length) none='empty';
"#;

pub const SHOPS: [&str; 10] = ["steam", "epic", "gog", "amazon", "humble", "battlenet", "xbox", "playstation", "nintendo", "ea"];
const SONY: &str = "https://web.np.playstation.com/api/session/v1/signin?redirect_uri=https%3A%2F%2Fio.playstation.com%2Fcentral%2Fauth%2Flogin%3Flocale%3Dde_DE%26postSignInURL%3Dhttps%253A%252F%252Fwww.playstation.com%252F&smcid=web%3Apdc";
const EPIC_PAGE: &str = "https://www.epicgames.com/account/transactions";

pub fn page(ctx: &Ctx, shop: &str, silent: bool) -> Option<WebLogin> {
    let more = |l: WebLogin| WebLogin { wait: Some(240), ..l };
    if shop == "steam" {
        return login("steam", "https://store.steampowered.com/account/history/", &["store.steampowered.com"], &STEAM.replace("SILENT", &silent.to_string()))
            .map(more);
    }
    let epic_in = format!("https://www.epicgames.com/id/login?redirectUrl={}", enc(EPIC_PAGE));
    let (start, hosts, path, body, go): (&str, &[&str], &str, &str, &str) = match shop {
        "epic" => (EPIC_PAGE, &["accounts.epicgames.com", "www.epicgames.com"], "^\\/(id|auth|login)\\b", EPIC, &epic_in),
        "gog" => {
            ("https://www.gog.com/en/account/settings/orders", &["www.gog.com", "login.gog.com", "auth.gog.com"], "^$", GOG, "https://www.gog.com/##openlogin")
        }
        "humble" => (
            "https://www.humblebundle.com/home/purchases",
            &["www.humblebundle.com", "auth.humblebundle.com"],
            "^\\/login",
            HUMBLE,
            "https://www.humblebundle.com/home/purchases",
        ),
        "battlenet" => (
            "https://account.battle.net/transactions",
            &["account.battle.net", "battle.net", "eu.battle.net", "us.battle.net", "kr.battle.net", "oauth.battle.net"],
            "^\\/login",
            BATTLENET,
            "https://account.battle.net/transactions",
        ),
        "nintendo" => (
            "https://ec.nintendo.com/my/transactions/1",
            &["ec.nintendo.com", "accounts.nintendo.com"],
            "^$",
            NINTENDO,
            "https://ec.nintendo.com/my/transactions/1",
        ),
        "playstation" => (
            "https://web.np.playstation.com/api/graphql/v1/transact/transaction/history?limit=1",
            &["web.np.playstation.com", "www.playstation.com", "ca.account.sony.com", "my.account.sony.com"],
            "signin",
            PLAYSTATION,
            SONY,
        ),
        "xbox" => (
            "https://account.microsoft.com/billing/orders?period=AllTime&type=All",
            &["account.microsoft.com", "login.live.com", "login.microsoftonline.com", "account.live.com"],
            "^$",
            XBOX,
            "https://account.microsoft.com/billing/orders?period=AllTime&type=All",
        ),
        "ea" => ("https://myaccount.ea.com/am/ui/payment-wallet/order-history", &["myaccount.ea.com", "signin.ea.com", "accounts.ea.com"], "^$", EA, ""),
        _ => return None,
    };
    let js = FRAME
        .replace("BODY", body)
        .replace("FLIGHT", humble::FLIGHT)
        .replace("GO_URL", &serde_json::json!(go).to_string())
        .replace("START_URL", start)
        .replace("MAIN_HOST", hosts[0])
        .replace("BACK_HOST", if shop == "playstation" { hosts[1] } else { "" })
        .replace("LOGIN_PATH", path)
        .replace("RETRY", if ["playstation", "gog", "nintendo"].contains(&shop) { "1" } else { "0" })
        .replace("PATIENCE", if shop == "gog" { "4" } else { "0" })
        .replace("SILENT", &silent.to_string());
    let first = if shop == "epic" { epic::exchange(ctx, EPIC_PAGE).unwrap_or(start.into()) } else { start.into() };
    login(shop, &first, hosts, &js).map(more)
}
