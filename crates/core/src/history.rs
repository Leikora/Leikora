use crate::{
    model::norm,
    platforms::{iso, steam, Ctx},
    profile, sys, vdf,
};
use anyhow::Result;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

const REST: i64 = 300;
const LONGEST: i64 = 16 * 3600;

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub app: String,
    pub start: i64,
    pub end: i64,
}

fn time(line: &str) -> Option<(&str, &str)> {
    let (t, rest) = line.strip_prefix('[')?.split_once("] ")?;
    (t.len() == 19).then_some((t, rest))
}
fn at(t: &str) -> i64 {
    iso(t).map_or(0, sys::from_local)
}

pub fn runs(text: &str) -> Vec<Run> {
    let (mut open, mut out, mut last): (HashMap<&str, i64>, Vec<Run>, &str) = Default::default();
    for (t, x) in text.lines().filter_map(time) {
        if x.starts_with("Client version") {
            let end = at(last);
            out.extend(open.drain().map(|(app, start)| Run { app: app.into(), start, end }));
        }
        let mut done = |open: &mut HashMap<&str, i64>, app: &str| {
            if let Some(start) = open.remove(app) {
                out.push(Run { app: app.into(), start, end: at(t) })
            }
        };
        if let Some((app, what)) = x.strip_prefix("AppID ").and_then(|x| x.split_once(' ')) {
            let state = what.strip_prefix("state changed : ");
            if what.starts_with("adding PID") || state.is_some_and(|s| s.contains("App Running")) {
                open.entry(app).or_insert_with(|| at(t));
            } else if state.is_some() {
                done(&mut open, app)
            }
        } else if let Some(app) = x.strip_prefix("Remove ").and_then(|x| x.strip_suffix(" from running list")) {
            done(&mut open, app)
        }
        last = t
    }
    out.sort_by_key(|r| (r.end, r.start));
    out
}

pub fn without(start: i64, end: i64, taken: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut left = vec![(start, end)];
    for (a, b) in taken.iter().filter(|t| t.0 < end && t.1 > start) {
        left = left.into_iter().flat_map(|(s, e)| [(s, e.min(*a)), (s.max(*b), e)]).filter(|(s, e)| e > s).collect();
        left.dedup()
    }
    left.retain(|(s, e)| e - s >= 60);
    left
}

fn logons(text: &str) -> Vec<(i64, u64)> {
    text.lines()
        .filter_map(time)
        .filter_map(|(t, x)| {
            let id = x.split_once("RecvMsgClientLogOnResponse() : [U:1:")?.1.strip_suffix("] 'OK'")?;
            Some((at(t), id.parse().ok()?))
        })
        .collect()
}

struct Who {
    me: u64,
    known: Vec<(i64, u64)>,
}
impl Who {
    fn new(ctx: &Ctx, root: &Path) -> Option<Self> {
        let l = sys::read_lossy(&root.join("config").join("loginusers.vdf")).map(|t| vdf::parse(&t));
        let users: Vec<(u64, bool)> = match l.as_ref().and_then(|l| l.get("users")) {
            Some(vdf::Vdf::Map(m)) => m.iter().filter_map(|(k, v)| Some((k.parse::<u64>().ok()? & 0xffff_ffff, v.str("mostrecent") == Some("1")))).collect(),
            _ => vec![],
        };
        let mine = profile::steam_auth(ctx).and_then(|a| Some(a.1.parse::<u64>().ok()? & 0xffff_ffff));
        let me = mine.or_else(|| users.iter().find(|u| u.1).map(|u| u.0)).unwrap_or(0);
        if users.iter().all(|u| u.0 == me) {
            return None;
        }
        let logs = root.join("logs");
        let known =
            ["connection_log.previous.txt", "connection_log.txt"].iter().filter_map(|f| sys::read_lossy(&logs.join(f))).flat_map(|t| logons(&t)).collect();
        Some(Self { me, known })
    }
    fn plays(&self, at: i64) -> bool {
        self.known.iter().rev().find(|k| k.0 <= at).is_some_and(|k| k.1 == self.me)
    }
}

pub fn steam(ctx: &Ctx) -> Result<usize> {
    let Some(root) = steam::root() else { return Ok(0) };
    let db = &ctx.db;
    let done = db.kv::<i64>("steam_log").unwrap_or(0);
    let logs = root.join("logs");
    let changed = |f: &str| {
        let m = std::fs::metadata(logs.join(f)).ok()?.modified().ok()?;
        m.duration_since(std::time::UNIX_EPOCH).ok().filter(|m| m.as_secs() as i64 > done)
    };
    let read =
        |l: [&str; 2]| -> String { l.iter().filter(|f| changed(f).is_some()).filter_map(|f| sys::read_lossy(&logs.join(f))).collect::<Vec<_>>().join("\n") };
    let main = read(["gameprocess_log.previous.txt", "gameprocess_log.txt"]);
    let from = main.lines().find_map(time).map_or(i64::MAX, |l| at(l.0));
    let mut found = runs(&main);
    if done == 0 || main.is_empty() {
        found.extend(runs(&read(["content_log.previous.txt", "content_log.txt"])).into_iter().filter(|r| r.start < from))
    }
    let now = sys::now();
    found.retain(|r| r.end > done && r.end <= now - REST && r.start > 0);
    let upto = found.iter().map(|r| r.end).max();
    found.retain(|r| (60..=LONGEST).contains(&(r.end - r.start)));
    if !found.is_empty() {
        if let Some(who) = Who::new(ctx, &root) {
            found.retain(|r| who.plays(r.start))
        }
    }

    let _edit = db.edit();
    let names: HashMap<String, String> = db.entries()?.into_iter().filter(|e| e.platform == "steam").map(|e| (e.id, norm(&e.title))).collect();
    found.extend(db.take_nameless(&names)?);
    let untimed: HashSet<String> = db.table("meta")?.into_iter().filter(|m| m.1["untimed"] == true).map(|m| m.0).collect();
    found.sort_by_key(|r| (r.end, r.start));
    let known = db.sessions()?;
    let mut taken: Vec<(i64, i64)> = known.iter().filter(|s| s.src != "nintendo").map(|s| (s.start, s.start + s.secs + s.idle)).collect();
    let mut new = vec![];
    for r in found {
        let Some(key) = names.get(&r.app) else {
            new.push((format!("#{}", r.app), r.start, r.end - r.start));
            continue;
        };
        if untimed.contains(key) {
            continue;
        }
        let own = known
            .iter()
            .filter(|s| s.src.is_empty() && s.key == *key && s.start < r.end + 60 && s.start + s.secs + s.idle > r.start - 60)
            .map(|s| s.start)
            .min();
        for (a, b) in without(r.start, own.map_or(r.end, |o| o.min(r.end)), &taken) {
            taken.push((a, b));
            new.push((key.clone(), a, b - a))
        }
    }
    let n = new.iter().filter(|s| !s.0.starts_with('#')).count();
    db.add_found("steam", &new)?;
    if let Some(t) = upto {
        db.set_kv("steam_log", &t)?
    }
    Ok(n)
}

pub fn nintendo(ctx: &Ctx, played: &Value, names: &HashMap<String, String>) -> Result<()> {
    use crate::http::J;
    let mut l = vec![];
    for d in played.arr("/recentPlayHistories") {
        let day = d.s("/playedDate");
        let Some(noon) = day.get(..10).and_then(|d| iso(&format!("{d}T12:00:00"))).map(sys::from_local) else { continue };
        for g in d.arr("/dailyPlayHistories") {
            let (Some(key), Some(min)) = (names.get(&g.s("/titleId")), g["totalPlayedMinutes"].as_i64().filter(|m| (1..=1440).contains(m))) else { continue };
            l.push((key.clone(), noon, min * 60))
        }
    }
    ctx.db.set_days("nintendo", &l)
}

pub fn told(ctx: &Ctx) -> Value {
    let l = ctx.db.sessions().unwrap_or_default();
    let s = || l.iter().filter(|s| s.src == "steam");
    json!({"n": s().count(), "from": s().map(|s| s.start).min()})
}

#[test]
fn protokoll_wird_zu_sitzungen() {
    let r = runs(
        "[2026-01-01 10:00:00] Client version: 1\n[2026-01-01 10:01:00] AppID 7 adding PID 1 as a tracked process \"\"C:\\x\"\"\r\n[2026-01-01 10:01:05] AppID 7 adding PID 2 as a tracked process\n\
         [2026-01-01 11:00:00] AppID 7 no longer tracking PID 1, exit code 0\n[2026-01-01 11:01:00] Remove 7 from running list\n\nKaputte Zeile\n\
         [2026-01-01 12:00:00] AppID 8 state changed : Fully Installed,App Running,\n[2026-01-01 12:30:00] AppID 8 state changed : Fully Installed,App Running,\n\
         [2026-01-01 13:00:00] AppID 8 state changed : Fully Installed,\n[2026-01-01 13:00:01] AppID 8 state changed : Fully Installed,Update Queued,\n\
         [2026-01-01 14:00:00] AppID 9 adding PID 3 as a tracked process\n[2026-01-01 14:20:00] SSGL: UI mode (0->7)\n[2026-01-03 09:00:00] Client version: 1\n[2026-01-03 10:00:00] AppID 9 adding PID 3 as a tracked process",
    );
    let l: Vec<_> = r.iter().map(|r| (r.app.as_str(), r.end - r.start)).collect();
    assert_eq!(l, [("7", 3600), ("8", 3600), ("9", 1200)], "nach einem Absturz zählt nur, was belegt ist");
    assert_eq!(without(0, 1000, &[(200, 400), (300, 500)]), [(0, 200), (500, 1000)]);
    assert_eq!(without(0, 1000, &[(0, 990)]), []);
    assert_eq!(logons("[2026-01-01 10:00:00] [Logging On, 4, 3] [U:1:5] RecvMsgClientLogOnResponse() : [U:1:5] 'OK'\n"), [(1767261600, 5)]);
}
