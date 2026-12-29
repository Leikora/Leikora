use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::{Read, Write};

pub const APP: &str = include_str!("../discord.txt");
pub fn ready() -> bool {
    !APP.trim().is_empty()
}

fn frame(op: u32, v: &Value) -> Vec<u8> {
    let t = v.to_string();
    [&op.to_le_bytes()[..], &(t.len() as u32).to_le_bytes(), t.as_bytes()].concat()
}
fn read(p: &mut impl Read) -> Result<Value> {
    let mut head = [0u8; 8];
    p.read_exact(&mut head)?;
    let n = u32::from_le_bytes(head[4..].try_into()?) as usize;
    if n > 100_000 {
        bail!("Discord antwortet nicht wie erwartet")
    }
    let mut b = vec![0; n];
    p.read_exact(&mut b)?;
    Ok(serde_json::from_slice(&b)?)
}

pub struct Pipe(std::fs::File);
impl Pipe {
    pub fn open() -> Result<Self> {
        let f = (0..10).find_map(|n| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok());
        let mut p = f.context("Discord läuft nicht")?;
        p.write_all(&frame(0, &json!({"v": 1, "client_id": APP.trim()})))?;
        if read(&mut p)?["evt"] != "READY" {
            bail!("Discord lehnt die Verbindung ab")
        }
        Ok(Self(p))
    }
    pub fn show(&mut self, a: &Value) -> Result<()> {
        self.0.write_all(&frame(
            1,
            &json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id(), "activity": a}, "nonce": crate::sys::now().to_string()}),
        ))?;
        read(&mut self.0).map(|_| ())
    }
}
pub fn activity(title: &str, sub: &str, start: i64, cover: Option<&str>) -> Value {
    let long = |t: &str| t.chars().take(120).collect::<String>();
    let mut a = json!({"type": 0, "details": if title.chars().count() < 2 { format!("{title} ") } else { long(title) }, "status_display_type": 2, "timestamps": {"start": start}});
    if sub.chars().count() > 1 {
        a["state"] = json!(long(sub))
    }
    if let Some(c) = cover.filter(|c| c.starts_with("https://") && c.len() < 256) {
        a["assets"] = json!({"large_image": c, "large_text": long(title)})
    }
    a
}

#[test]
fn discord_rahmen() {
    let f = frame(1, &json!({"a": "ü"}));
    assert_eq!((&f[..4], f[4] as usize, f.len()), (&[1u8, 0, 0, 0][..], "{\"a\":\"ü\"}".len(), 8 + "{\"a\":\"ü\"}".len()));
    assert_eq!(read(&mut &f[..]).unwrap(), json!({"a": "ü"}));
    let a = activity("Tetris", "Game Boy", 5, Some("http://x"));
    assert!(a["assets"].is_null() && a["state"] == "Game Boy");
}
