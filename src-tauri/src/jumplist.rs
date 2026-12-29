use serde::Deserialize;

#[derive(Deserialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Item {
    pub title: String,
    pub args: String,
    #[serde(default)]
    pub icon: String,
}

#[cfg(not(windows))]
pub fn show(_: &str, _: &[Item], _: &[Item]) -> anyhow::Result<()> {
    Ok(())
}
#[cfg(not(windows))]
pub fn name_process(_: &str) {}

#[cfg(windows)]
pub fn name_process(id: &str) {
    let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(id)) };
}

#[cfg(windows)]
fn link(i: &Item) -> windows::core::Result<windows::Win32::UI::Shell::IShellLinkW> {
    use windows::{
        core::{Interface, HSTRING},
        Win32::{
            Storage::EnhancedStorage::PKEY_Title,
            System::Com::{CoCreateInstance, StructuredStorage::PROPVARIANT, CLSCTX_INPROC_SERVER},
            UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
        },
    };
    let me = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(&me))?;
        l.SetArguments(&HSTRING::from(&i.args))?;
        l.SetIconLocation(&HSTRING::from(if std::path::Path::new(&i.icon).is_file() { &i.icon } else { &me }), 0)?;
        let p: IPropertyStore = l.cast()?;
        p.SetValue(&PKEY_Title, &PROPVARIANT::from(i.title.as_str()))?;
        p.Commit()?;
        Ok(l)
    }
}

pub fn icon(png: &[u8]) -> Vec<u8> {
    let mut o = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    o.extend((png.len() as u32).to_le_bytes());
    o.extend(22u32.to_le_bytes());
    o.extend(png);
    o
}
#[cfg_attr(not(windows), allow(dead_code))]
pub fn file_name(title: &str) -> String {
    let t: String = title.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(90).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_end_matches('.').to_string();
    if t.is_empty() {
        "Leikora".into()
    } else {
        t
    }
}
#[test]
fn verknuepfung() {
    assert_eq!((file_name("Tom: Der \"Held\" / 2..."), file_name("???")), ("Tom Der Held 2".into(), "Leikora".to_string()));
    let i = icon(b"PNG!");
    assert_eq!((i.len(), &i[14..18], &i[22..]), (26, &4u32.to_le_bytes()[..], &b"PNG!"[..]));
}

#[cfg(not(windows))]
pub fn save(_: &Item) -> anyhow::Result<()> {
    anyhow::bail!("Nur unter Windows")
}
#[cfg(windows)]
pub fn save(i: &Item) -> anyhow::Result<()> {
    use anyhow::Context;
    use windows::{
        core::{Interface, HSTRING},
        Win32::System::Com::{CoInitializeEx, IPersistFile, COINIT_APARTMENTTHREADED},
    };
    let dir = leikora_core::sys::shell_folder("Desktop").context("Kein Desktop")?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        link(i)?.cast::<IPersistFile>()?.Save(&HSTRING::from(dir.join(format!("{}.lnk", file_name(&i.title))).as_path()), true)?
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn move_icons(_: &std::path::Path, _: &std::path::Path) {}
#[cfg(windows)]
pub fn move_icons(from: &std::path::Path, to: &std::path::Path) {
    use windows::{
        core::{Interface, HSTRING},
        Win32::{
            System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE},
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    let desk = leikora_core::sys::shell_folder("Desktop").and_then(|d| std::fs::read_dir(d).ok());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for p in desk.into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))) {
            let _ = (|| -> windows::core::Result<()> {
                let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                let f: IPersistFile = l.cast()?;
                f.Load(&HSTRING::from(p.as_path()), STGM_READWRITE)?;
                let (mut icon, mut n) = ([0u16; 1024], 0);
                l.GetIconLocation(&mut icon, &mut n)?;
                let icon = String::from_utf16_lossy(icon.split(|c| *c == 0).next().unwrap_or(&[]));
                if let Ok(name) = std::path::Path::new(&icon).strip_prefix(from) {
                    l.SetIconLocation(&HSTRING::from(to.join(name).as_path()), 0)?;
                    f.Save(&HSTRING::from(p.as_path()), true)?
                }
                Ok(())
            })();
        }
    }
}

#[cfg(windows)]
pub fn show(head: &str, games: &[Item], tasks: &[Item]) -> anyhow::Result<()> {
    use std::collections::HashSet;
    use windows::{
        core::{Interface, HSTRING},
        Win32::{
            System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
            UI::Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
            },
        },
    };
    let pile = |l: &[&Item]| -> windows::core::Result<IObjectArray> {
        unsafe {
            let c: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            for i in l {
                c.AddObject(&link(i)?)?
            }
            c.cast()
        }
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        let mut room = 0;
        let gone: IObjectArray = d.BeginList(&mut room)?;
        let mut hidden = HashSet::new();
        for n in 0..gone.GetCount()? {
            let mut args = [0u16; 1024];
            if gone.GetAt::<IShellLinkW>(n).and_then(|l| l.GetArguments(&mut args)).is_ok() {
                hidden.insert(String::from_utf16_lossy(args.split(|c| *c == 0).next().unwrap_or(&[])));
            }
        }
        let games: Vec<&Item> = games.iter().filter(|g| !hidden.contains(&g.args)).take(room.saturating_sub(tasks.len() as u32).max(1) as usize).collect();
        let mut all: Vec<&Item> = tasks.iter().collect();
        if !games.is_empty() && d.AppendCategory(&HSTRING::from(head), &pile(&games)?).is_err() {
            all = games.into_iter().chain(all).collect()
        }
        d.AddUserTasks(&pile(&all)?)?;
        d.CommitList()?;
    }
    Ok(())
}
