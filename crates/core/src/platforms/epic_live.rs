use super::*;
use crate::sys::now;
use base64::Engine as _;
use std::{
    collections::HashMap,
    io::{ErrorKind, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tungstenite::{client::IntoClientRequest, Message, WebSocket};

const HOST: &str = "xmpp-service-prod.ol.epicgames.com";
const DOMAIN: &str = "prod.ol.epicgames.com";
const FRAME: &str = "urn:ietf:params:xml:ns:xmpp-framing";

#[derive(Clone, Debug, PartialEq)]
struct Seat {
    state: &'static str,
    game: Option<String>,
    at: Instant,
}
#[derive(Default)]
struct Line {
    me: String,
    on: bool,
    ready: bool,
    shown: bool,
    why: Option<String>,
    friends: Vec<String>,
    seats: HashMap<String, HashMap<String, Seat>>,
}
static LINE: Mutex<Option<Line>> = Mutex::new(None);

struct Held(MutexGuard<'static, Option<Line>>);
impl std::ops::Deref for Held {
    type Target = Line;
    fn deref(&self) -> &Line {
        self.0.as_ref().unwrap()
    }
}
impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut Line {
        self.0.get_or_insert_default()
    }
}
fn line() -> Held {
    let mut l = LINE.lock().unwrap_or_else(|e| e.into_inner());
    l.get_or_insert_default();
    Held(l)
}

pub fn wanted(ctx: &Ctx) -> bool {
    let s: Value = ctx.db.kv("settings").unwrap_or_default();
    !ctx.http.mocked() && !s.arr("/mates_skip").iter().any(|p| p == "epic") && ctx.db.kv::<bool>("connected_epic").unwrap_or(false)
}

pub fn fill(ctx: &Ctx, me: &str, l: &mut [Friend]) {
    let start = {
        let mut n = line();
        n.friends = l.iter().map(|f| f.id.clone()).collect();
        if n.me != me {
            (n.me, n.ready) = (me.into(), false);
            n.seats.clear()
        }
        !std::mem::replace(&mut n.on, true)
    };
    if start {
        let ctx = Ctx { db: ctx.db.clone(), http: ctx.http.clone() };
        std::thread::spawn(move || {
            run(&ctx);
            *line() = Line::default()
        });
    }
    for _ in 0..60 {
        let n = line();
        if n.ready || n.why.is_some() || !n.on {
            break;
        }
        drop(n);
        std::thread::sleep(Duration::from_millis(250))
    }
    let n = line();
    if !n.ready {
        return mute_status(ctx, "epic", n.why.as_deref().unwrap_or("…"));
    }
    for f in l {
        let best = n.seats.get(&f.id).and_then(|s| s.values().min_by_key(|s| (s.game.is_none(), s.state != "online")));
        f.state = Some(best.map_or("offline", |s| s.state));
        f.game = best.and_then(|s| s.game.clone())
    }
}

fn run(ctx: &Ctx) {
    let mut wait = 10;
    while wanted(ctx) {
        let (from, me) = (Instant::now(), line().me.clone());
        let r = (|| {
            let tok = epic::access(ctx)?.context("Epic ist nicht verbunden")?;
            talk(&mut dial()?, &me, &tok, || wanted(ctx) && line().me == me)
        })();
        {
            let mut n = line();
            (n.ready, n.why) = (false, r.err().map(|e| format!("{e:#}").chars().take(120).collect()));
            n.seats.clear()
        }
        wait = if from.elapsed() > Duration::from_secs(300) { 10 } else { (wait * 2).min(900) };
        for _ in 0..wait {
            if !wanted(ctx) {
                return;
            }
            if line().me != me {
                break;
            }
            std::thread::sleep(Duration::from_secs(1))
        }
    }
}

fn dial() -> Result<WebSocket<impl Read + Write>> {
    let a = (HOST, 443).to_socket_addrs()?.next().context("Epic ist nicht erreichbar")?;
    let s = TcpStream::connect_timeout(&a, Duration::from_secs(10))?;
    s.set_read_timeout(Some(Duration::from_secs(12)))?;
    let side = s.try_clone()?;
    s.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut r = format!("wss://{HOST}/").into_client_request()?;
    r.headers_mut().insert("Sec-WebSocket-Protocol", "xmpp".parse()?);
    match tungstenite::client_tls(r, s) {
        Ok((ws, _)) => {
            side.set_read_timeout(Some(Duration::from_secs(2)))?;
            Ok(ws)
        }
        Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(r))) => bail!("Verbindung {}", r.status().as_u16()),
        Err(_) => bail!("Verbindung abgelehnt"),
    }
}

fn hear<S: Read + Write>(ws: &mut WebSocket<S>) -> Result<Option<String>> {
    match ws.read() {
        Ok(Message::Text(t)) => Ok(Some(t.to_string())),
        Ok(Message::Close(_)) => bail!("Epic hat die Verbindung beendet"),
        Ok(_) => Ok(None),
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
        Err(e) => bail!("Verbindung verloren: {e}"),
    }
}
fn say<S: Read + Write>(ws: &mut WebSocket<S>, t: String) -> Result<()> {
    ws.send(Message::text(t)).map_err(|_| anyhow::anyhow!("Verbindung verloren"))
}
fn until<S: Read + Write>(ws: &mut WebSocket<S>, step: &str, word: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        let Some(t) = hear(ws)? else { continue };
        if t.contains("<failure") || t.contains("type='error'") || t.contains("type=\"error\"") {
            bail!("{step} abgelehnt")
        }
        if t.contains(word) {
            return Ok(());
        }
    }
    bail!("{step}: keine Antwort")
}

fn talk<S: Read + Write>(ws: &mut WebSocket<S>, me: &str, tok: &str, on: impl Fn() -> bool) -> Result<()> {
    let open = || format!("<open xmlns=\"{FRAME}\" to=\"{DOMAIN}\" version=\"1.0\"/>");
    let iq = |id: &str, kind: &str, body: &str| format!("<iq xmlns=\"jabber:client\" id=\"{id}\" type=\"{kind}\">{body}</iq>");
    say(ws, open())?;
    until(ws, "Begrüßung", "features")?;
    let pass = base64::engine::general_purpose::STANDARD.encode(format!("\0{me}\0{tok}"));
    say(ws, format!("<auth xmlns=\"urn:ietf:params:xml:ns:xmpp-sasl\" mechanism=\"PLAIN\">{pass}</auth>"))?;
    until(ws, "Anmeldung", "<success")?;
    say(ws, open())?;
    until(ws, "Sitzung", "features")?;
    let mut raw = [0u8; 16];
    getrandom::fill(&mut raw).map_err(|_| anyhow::anyhow!("Kein Zufall"))?;
    let hex: String = raw.iter().map(|b| format!("{b:02X}")).collect();
    let bind = format!("<bind xmlns=\"urn:ietf:params:xml:ns:xmpp-bind\"><resource>V2:launcher:WIN::{hex}</resource></bind>");
    say(ws, iq("bind", "set", &bind))?;
    until(ws, "Sitzung", "<jid")?;
    say(ws, iq("session", "set", "<session xmlns=\"urn:ietf:params:xml:ns:xmpp-session\"/>"))?;

    line().shown = false;
    let begun = Instant::now();
    let (mut round, mut pinged) = (None::<Instant>, Instant::now());
    let mut heard = false;
    let away = |id: &str| format!("<presence xmlns=\"jabber:client\" type=\"unavailable\" to=\"{id}@{DOMAIN}\"/>");
    while on() {
        let shown = line().shown;
        let due = round.is_none_or(|t| t.elapsed() > Duration::from_secs(55));
        if !shown && due {
            round = Some(Instant::now());
            let l = line().friends.clone();
            for id in l.iter().take(500) {
                say(ws, format!("<presence xmlns=\"jabber:client\" type=\"probe\" to=\"{id}@{DOMAIN}\"/>"))?
            }
        }
        if let Some(t) = hear(ws)? {
            let mut n = line();
            let count = |n: &Held, id: &str| n.seats.get(id).map_or(0, |s| s.len());
            let from = sender(&t);
            let before = count(&n, &from);
            heard |= note(&mut n.seats, me, &t);
            let came = n.shown && count(&n, &from) > before;
            drop(n);
            if came {
                say(ws, away(&from))?
            }
            if let Some(id) = asked(&t) {
                say(ws, iq(&id, "result", ""))?
            }
        }
        if !shown && !heard && begun.elapsed() > Duration::from_secs(6) {
            say(
                ws,
                "<presence xmlns=\"jabber:client\"><show>away</show><status>{\"Status\":\"\",\"bIsPlaying\":false,\"bIsJoinable\":false}</status></presence>"
                    .into(),
            )?;
            let mut n = line();
            (n.shown, n.ready) = (true, false);
            round = Some(Instant::now());
            let l = n.friends.clone();
            drop(n);
            for id in &l {
                say(ws, away(id))?
            }
        }
        if let Some(t) = round.filter(|t| t.elapsed() > Duration::from_secs(4)) {
            let mut n = line();
            if !n.shown && heard {
                n.seats.values_mut().for_each(|s| s.retain(|_, x| x.at >= t || x.at.elapsed() < Duration::from_secs(4)))
            }
            (n.ready, n.why) = (n.shown || heard, None)
        }
        if pinged.elapsed() > Duration::from_secs(50) {
            pinged = Instant::now();
            say(ws, iq(&format!("p{}", now()), "get", "<ping xmlns=\"urn:xmpp:ping\"/>"))?
        }
    }
    let _ = say(ws, format!("<close xmlns=\"{FRAME}\"/>"));
    let _ = ws.close(None);
    Ok(())
}

fn asked(t: &str) -> Option<String> {
    let d = roxmltree::Document::parse(t).ok()?;
    let e = d.root_element();
    let ping = e.tag_name().name() == "iq" && e.attribute("type") == Some("get") && e.children().any(|c| c.tag_name().name() == "ping");
    e.attribute("id").filter(|i| ping && i.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))).map(str::to_string)
}

fn sender(t: &str) -> String {
    let d = roxmltree::Document::parse(t).ok();
    let from = d.as_ref().and_then(|d| d.root_element().attribute("from")).and_then(|f| f.split('@').next()).unwrap_or("");
    from.chars().all(|c| c.is_ascii_alphanumeric()).then(|| from.to_string()).unwrap_or_default()
}

fn note(seats: &mut HashMap<String, HashMap<String, Seat>>, me: &str, t: &str) -> bool {
    let Ok(d) = roxmltree::Document::parse(t) else { return false };
    let e = d.root_element();
    let Some((id, seat)) = e.attribute("from").map(|f| (f.split('@').next().unwrap_or(""), f.split_once('/').map_or("", |x| x.1))) else { return false };
    let kind = e.attribute("type").unwrap_or("");
    if e.tag_name().name() != "presence" || id == me || !["", "unavailable"].contains(&kind) {
        return false;
    }
    let all = seats.entry(id.to_string()).or_default();
    if kind == "unavailable" {
        if seat.is_empty() {
            all.clear()
        } else {
            all.remove(seat);
        }
        return true;
    }
    let text = |n: &str| e.children().find(|c| c.tag_name().name() == n).and_then(|c| c.text()).unwrap_or("").to_string();
    let s: Value = serde_json::from_str(&text("status")).unwrap_or_default();
    let launcher = |g: &String| !g.is_empty() && !["launcher", "epic games launcher", "epicgameslauncher"].contains(&g.to_lowercase().as_str());
    let props = ["running_app_name", "EOS_ProductName"].map(|k| s.s(&format!("/Properties/{k}")));
    let app = Some(seat.split(':').nth(1).unwrap_or("").to_string()).filter(|a| a == "Fortnite").unwrap_or_default();
    let game = props.into_iter().chain([s.s("/ProductName"), app]).find(launcher);
    let state = if text("show").is_empty() || text("show") == "chat" { "online" } else { "away" };
    all.insert(seat.to_string(), Seat { state, game, at: Instant::now() });
    true
}

#[test]
fn freunde_live() {
    use std::net::TcpListener;
    for quiet in [true, false] {
        *line() = Line { on: true, friends: vec!["a1".into(), "b2".into(), "c3".into()], ..Default::default() };
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let far = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
            let (mut opened, mut all) = (0, vec![]);
            while let Ok(m) = ws.read() {
                let Message::Text(t) = m else { continue };
                let t = t.to_string();
                let mut say = |x: &str| ws.send(Message::text(x.to_string())).unwrap();
                let seat = "V2:Fortnite:WIN::1";
                if t.starts_with("<open") {
                    opened += 1;
                    say("<stream:features xmlns:stream='http://etherx.jabber.org/streams'/>")
                } else if t.starts_with("<auth") {
                    assert!(opened == 1 && t.contains(&base64::engine::general_purpose::STANDARD.encode("\0me\0tok")));
                    say("<success xmlns='urn:ietf:params:xml:ns:xmpp-sasl'/>")
                } else if t.contains("<bind") {
                    say("<iq xmlns='jabber:client' type='result' id='bind'><bind><jid>me@x/V2:launcher:WIN::9</jid></bind></iq>");
                    say("<iq xmlns='jabber:client' type='get' id='q-1' from='x'><ping xmlns='urn:xmpp:ping'/></iq>")
                } else if t.contains("probe") && quiet && t.contains("a1") || t.contains("<show>away") {
                    say(&format!("<presence xmlns='jabber:client' from='a1@x/{seat}'><status>{{\"Status\":\"x\",\"bIsPlaying\":true}}</status></presence>"));
                    say("<presence xmlns='jabber:client' from='a1@x/V2:launcher:WIN::2'><show>away</show></presence>");
                    say("<presence xmlns='jabber:client' from='b2@x/V2:launcher:WIN::3'><status>{\"Properties\":{\"running_app_name\":\"Hades\"}}</status></presence>");
                    say("<presence xmlns='jabber:client' from='b2@x/V2:launcher:WIN::3' type='unavailable'/>");
                    say("<presence xmlns='jabber:client' from='me@x/V2:launcher:WIN::9'/>")
                }
                all.push(t);
            }
            all
        });
        let s = TcpStream::connect(at).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let (mut ws, _) = tungstenite::client(format!("ws://{at}/"), s).unwrap();
        let end = Instant::now() + Duration::from_secs(if quiet { 5 } else { 12 });
        talk(&mut ws, "me", "tok", || Instant::now() < end).unwrap();
        drop(ws);
        let all = far.join().unwrap();
        assert!(all.iter().any(|t| t.contains("id=\"q-1\" type=\"result\"")));
        assert_eq!(all.iter().any(|t| t.contains("<show>away")), !quiet, "sichtbar nur, wenn die stille Abfrage nichts bringt");
        let off = |id: &str| all.iter().filter(|t| t.contains("type=\"unavailable\"") && t.contains(&format!("to=\"{id}@"))).count();
        assert_eq!((off("a1"), off("c3"), off("me")), if quiet { (0, 0, 0) } else { (3, 1, 0) }, "bei jedem Freund abgemeldet, auch wenn er neu dazukommt");
        let n = line();
        assert_eq!((n.ready, n.shown), (true, !quiet));
        let a: std::collections::HashSet<_> = n.seats["a1"].values().map(|s| (s.state, s.game.clone())).collect();
        assert_eq!(a, std::collections::HashSet::from([("online", Some("Fortnite".to_string())), ("away", None)]));
        assert!(n.seats["b2"].is_empty() && !n.seats.contains_key("me") && !n.seats.contains_key("c3"));
    }
}
