use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hive {
    Hkcu,
    Hklm,
    Hkcr,
}

pub fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn date(day: i64) -> (i64, i64, i64) {
    let z = day + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

pub fn shell_folder(name: &str) -> Option<PathBuf> {
    reg_str(Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name).map(PathBuf::from).filter(|p| p.is_dir())
}

pub fn exe_of_command(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if let Some(r) = c.strip_prefix('"') {
        return r.split('"').next().map(str::to_string).filter(|s| !s.is_empty());
    }
    let i = c.to_ascii_lowercase().find(".exe")?;
    Some(c[..i + 4].to_string())
}

pub fn scheme_exe(scheme: &str) -> Option<String> {
    exe_of_command(&reg_str(Hive::Hkcr, &format!("{scheme}\\shell\\open\\command"), "")?)
}

pub fn uninstall_entries() -> Vec<(Hive, String, String)> {
    let mut out = vec![];
    for (h, p) in [
        (Hive::Hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        for k in reg_keys(h, p) {
            out.push((h, format!("{p}\\{k}"), k));
        }
    }
    out
}
pub fn dir_size_hint(kb: Option<String>) -> Option<u64> {
    kb?.parse::<u64>().ok().map(|k| k * 1024)
}

pub fn helper(p: &str) -> bool {
    let n = p.rsplit('\\').next().unwrap_or(p).to_lowercase();
    ["unins", "setup", "install", "redist", "crash", "update"].iter().any(|w| n.contains(w))
}

pub type Proc = (u32, String, Option<String>, u32);

pub fn is_running(names: &[&str]) -> bool {
    processes(false).iter().any(|p| names.iter().any(|n| n.eq_ignore_ascii_case(&p.1)))
}
pub fn under(path: &str, dir: &str) -> bool {
    let f = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (p, d) = (f(path), f(dir));
    !d.is_empty() && p.len() > d.len() && p.starts_with(&d) && p.as_bytes()[d.len()] == b'\\'
}

#[cfg(windows)]
mod imp {
    use super::*;
    use anyhow::{anyhow, bail};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Security::Cryptography::*;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use winreg::{enums::*, types::FromRegValue, RegKey};

    fn root(h: Hive) -> RegKey {
        RegKey::predef(match h {
            Hive::Hkcu => HKEY_CURRENT_USER,
            Hive::Hklm => HKEY_LOCAL_MACHINE,
            Hive::Hkcr => HKEY_CLASSES_ROOT,
        })
    }
    pub fn from_local(t: i64) -> i64 {
        use windows_sys::Win32::System::Time::TzSpecificLocalTimeToSystemTime;
        let ((y, m, d), s) = (super::date(t.div_euclid(86400)), t.rem_euclid(86400));
        let w = |n: i64| n as u16;
        let l = SYSTEMTIME {
            wYear: w(y),
            wMonth: w(m),
            wDayOfWeek: 0,
            wDay: w(d),
            wHour: w(s / 3600),
            wMinute: w(s / 60 % 60),
            wSecond: w(s % 60),
            wMilliseconds: 0,
        };
        let mut u: SYSTEMTIME = unsafe { std::mem::zeroed() };
        if unsafe { TzSpecificLocalTimeToSystemTime(std::ptr::null(), &l, &mut u) } == 0 {
            return t;
        }
        let day = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", u.wYear, u.wMonth, u.wDay, u.wHour, u.wMinute, u.wSecond);
        crate::platforms::iso(&day).unwrap_or(t)
    }
    pub fn locale() -> (String, String) {
        use windows_sys::Win32::Globalization::*;
        let (mut l, mut c) = ([0u16; 85], [0u16; 16]);
        unsafe {
            LCIDToLocaleName(GetUserDefaultUILanguage() as u32, l.as_mut_ptr(), l.len() as i32, 0);
            GetUserDefaultGeoName(c.as_mut_ptr(), c.len() as i32);
        }
        (from_wide(&l), from_wide(&c))
    }
    pub fn reg_keys(h: Hive, path: &str) -> Vec<String> {
        root(h).open_subkey(path).map(|k| k.enum_keys().flatten().collect()).unwrap_or_default()
    }
    pub fn started() -> Vec<(String, i64)> {
        let time = |b: &[u8]| i64::from_le_bytes(b.try_into().unwrap_or_default()) / 10_000_000 - 11_644_473_600;
        let mut out = vec![];
        let games = r"System\GameConfigStore\Children";
        for k in reg_keys(Hive::Hkcu, games) {
            let Ok(k) = root(Hive::Hkcu).open_subkey(format!("{games}\\{k}")) else { continue };
            if let (Ok(p), Ok(t)) = (k.get_value::<String, _>("MatchedExeFullPath"), k.get_raw_value("LastAccessed")) {
                out.push((p, time(&t.bytes)))
            }
        }
        let assist = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count";
        for (n, v) in root(Hive::Hkcu).open_subkey(assist).iter().flat_map(|k| k.enum_values().flatten().collect::<Vec<_>>()) {
            let plain = n.chars().map(|c| match c {
                'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
                'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char,
                c => c,
            });
            if let Some(b) = v.bytes.get(60..68) {
                out.push((plain.collect(), time(b)))
            }
        }
        out
    }
    pub fn reg_str(h: Hive, path: &str, name: &str) -> Option<String> {
        let v = root(h).open_subkey(path).ok()?.get_raw_value(name).ok()?;
        match v.vtype {
            REG_DWORD => u32::from_reg_value(&v).ok().map(|n| n.to_string()),
            REG_QWORD => u64::from_reg_value(&v).ok().map(|n| n.to_string()),
            _ => String::from_reg_value(&v).ok(),
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    fn from_wide(b: &[u16]) -> String {
        String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
    }

    pub fn processes(paths: bool) -> Vec<Proc> {
        let mut out = vec![];
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                if e.cntThreads == 0 {
                    ok = Process32NextW(snap, &mut e);
                    continue;
                }
                let mut path = None;
                if paths {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !h.is_null() {
                        let mut buf = [0u16; 1024];
                        let mut n = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0 {
                            path = Some(String::from_utf16_lossy(&buf[..n as usize]));
                        }
                        CloseHandle(h);
                    }
                }
                out.push((e.th32ProcessID, from_wide(&e.szExeFile), path, e.th32ParentProcessID));
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }
    pub fn front() -> Option<String> {
        unsafe {
            let w = GetForegroundWindow();
            if w.is_null() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return Some(String::new());
            }
            let (mut buf, mut n) = ([0u16; 1024], 1024u32);
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
            CloseHandle(h);
            let p = if ok { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() };
            Some(if p.to_lowercase().ends_with("\\applicationframehost.exe") { String::new() } else { p })
        }
    }
    pub fn in_front() -> bool {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
        pid == std::process::id()
    }
    pub fn pad_state(i: u32) -> Option<[i32; 6]> {
        use windows_sys::Win32::UI::Input::XboxController::*;
        let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
        let g = (unsafe { XInputGetState(i, &mut s) } == 0).then_some(s.Gamepad)?;
        Some([g.wButtons as i32, g.bLeftTrigger as i32, g.bRightTrigger as i32, g.sThumbLX as i32, g.sThumbLY as i32, g.sThumbRY as i32])
    }
    pub fn touch() -> u64 {
        use std::hash::{Hash, Hasher};
        use windows_sys::Win32::{Media::Multimedia::*, UI::Input::KeyboardAndMouse::*, UI::Input::XboxController::*};
        let mut out = std::collections::hash_map::DefaultHasher::new();
        unsafe {
            let mut l = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            GetLastInputInfo(&mut l);
            l.dwTime.hash(&mut out);
            for i in 0..4 {
                let mut s: XINPUT_STATE = std::mem::zeroed();
                if XInputGetState(i, &mut s) == 0 {
                    let (g, near) = (s.Gamepad, |t: i16| (t as i32 + 2048) >> 12);
                    (g.wButtons, g.bLeftTrigger >> 5, g.bRightTrigger >> 5, [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY].map(near)).hash(&mut out)
                }
            }
            for i in 0..joyGetNumDevs().min(16) {
                let mut j: JOYINFOEX = std::mem::zeroed();
                (j.dwSize, j.dwFlags) = (std::mem::size_of::<JOYINFOEX>() as u32, 255);
                if joyGetPosEx(i, &mut j) == 0 {
                    let axes = [j.dwXpos, j.dwYpos, j.dwZpos, j.dwRpos, j.dwUpos, j.dwVpos].map(|a| (a + 2048) >> 12);
                    (axes, j.dwButtons, j.dwPOV).hash(&mut out)
                }
            }
        }
        out.finish()
    }
    fn blob(d: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as *mut u8 }
    }
    unsafe fn take(o: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(o.pbData as _);
        v
    }

    pub fn protect(d: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let mut o: CRYPT_INTEGER_BLOB = std::mem::zeroed();
            if CryptProtectData(&blob(d), std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) == 0 {
                bail!("Verschlüsseln fehlgeschlagen")
            }
            Ok(take(o))
        }
    }
    pub fn unprotect(d: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let mut o: CRYPT_INTEGER_BLOB = std::mem::zeroed();
            if CryptUnprotectData(&blob(d), std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) == 0
            {
                bail!("Entschlüsseln fehlgeschlagen")
            }
            Ok(take(o))
        }
    }
    pub fn open(target: &str) -> Result<()> {
        let (op, t) = (wide("open"), wide(target));
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), t.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize;
        if r <= 32 {
            return Err(anyhow!("Windows konnte „{target}“ nicht öffnen (Code {r})"));
        }
        Ok(())
    }
    pub fn run(path: &str, args: &[String], cwd: Option<&str>) -> Result<()> {
        let quoted: Vec<String> = args.iter().map(|a| quote(a)).collect();
        let dir = cwd.map(str::to_string).or_else(|| Path::new(path).parent().map(|p| p.display().to_string())).unwrap_or_default();
        let (op, p, a, d) = (wide("open"), wide(path), wide(&quoted.join(" ")), wide(&dir));
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), p.as_ptr(), a.as_ptr(), d.as_ptr(), SW_SHOWNORMAL) } as isize;
        if r <= 32 {
            return Err(anyhow!("„{path}“ ließ sich nicht starten (Code {r})"));
        }
        Ok(())
    }

    fn quote(a: &str) -> String {
        if !a.is_empty() && !a.contains([' ', '\t', '"']) {
            return a.into();
        }
        let (mut o, mut bs) = (String::from("\""), 0);
        for c in a.chars() {
            match c {
                '\\' => {
                    bs += 1;
                    continue;
                }
                '"' => {
                    o.push_str(&"\\".repeat(bs * 2 + 1));
                    o.push('"')
                }
                _ => {
                    o.push_str(&"\\".repeat(bs));
                    o.push(c)
                }
            }
            bs = 0;
        }
        o.push_str(&"\\".repeat(bs * 2));
        o.push('"');
        o
    }

    pub fn ask_close(names: &[&str]) {
        let pids: Vec<u32> = processes(false).into_iter().filter(|p| names.iter().any(|n| n.eq_ignore_ascii_case(&p.1))).map(|p| p.0).collect();
        unsafe extern "system" fn cb(w: HWND, l: LPARAM) -> i32 {
            let pids = &*(l as *const Vec<u32>);
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            if pids.contains(&pid) && IsWindowVisible(w) != 0 {
                PostMessageW(w, WM_CLOSE, 0, 0);
            }
            1
        }
        unsafe {
            EnumWindows(Some(cb), &pids as *const _ as LPARAM);
        }
    }

    pub fn memory() -> u64 {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 {
            m.ullTotalPhys
        } else {
            0
        }
    }

    pub fn set_display(to: &str) -> Result<String> {
        use windows_sys::Win32::Devices::Display::*;
        let names = [
            ("internal", SDC_TOPOLOGY_INTERNAL, DISPLAYCONFIG_TOPOLOGY_INTERNAL),
            ("clone", SDC_TOPOLOGY_CLONE, DISPLAYCONFIG_TOPOLOGY_CLONE),
            ("extend", SDC_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTEND),
            ("external", SDC_TOPOLOGY_EXTERNAL, DISPLAYCONFIG_TOPOLOGY_EXTERNAL),
        ];
        let flag = names.iter().find(|n| n.0 == to).ok_or_else(|| anyhow!("Unbekannte Anzeige"))?.1;
        let old = unsafe {
            let (mut np, mut nm) = (0u32, 0u32);
            GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut np, &mut nm);
            let mut p: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); np as usize];
            let mut m: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); nm as usize];
            let mut t = 0;
            if QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut np, p.as_mut_ptr(), &mut nm, m.as_mut_ptr(), &mut t) != 0 {
                return Err(anyhow!("Die Bildschirme ließen sich nicht abfragen"));
            }
            names.iter().find(|n| n.2 == t).map(|n| n.0).unwrap_or("extend")
        };
        if old != to && unsafe { SetDisplayConfig(0, std::ptr::null(), 0, std::ptr::null(), SDC_APPLY | flag) } != 0 {
            return Err(anyhow!("Die Bildschirme ließen sich nicht umschalten"));
        }
        Ok(old.into())
    }

    pub fn set_volume(to: f32) -> Result<f32> {
        use windows::Win32::{
            Media::Audio::{eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
            System::Com::*,
        };
        std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let r = (|| -> windows::core::Result<f32> {
                let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let v: IAudioEndpointVolume = e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
                let old = v.GetMasterVolumeLevelScalar()?;
                v.SetMasterVolumeLevelScalar(to.clamp(0.0, 1.0), std::ptr::null())?;
                Ok(old)
            })();
            CoUninitialize();
            r
        })
        .join()
        .map_err(|_| anyhow!("Lautstärke nicht erreichbar"))?
        .map_err(|e| anyhow!("Lautstärke nicht erreichbar: {}", e.message()))
    }
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn packaged() -> Option<String> {
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
        static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        NAME.get_or_init(|| {
            let (mut b, mut n) = ([0u16; 128], 128u32);
            let ok = unsafe { GetCurrentPackageFamilyName(&mut n, b.as_mut_ptr()) } == 0;
            ok.then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(128)])).filter(|s| !s.is_empty())
        })
        .clone()
    }

    fn apart<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Result<T> {
        let r = std::thread::spawn(f).join().map_err(|_| anyhow!("Windows antwortet nicht"))?;
        r.map_err(|e| anyhow!("Windows antwortet nicht: {}", e.message()))
    }

    fn task(to: Option<bool>) -> Result<bool> {
        use windows::ApplicationModel::{StartupTask, StartupTaskState as S};
        apart(move || {
            let t = StartupTask::GetAsync(&"Leikora".into())?.join()?;
            let s = match to {
                Some(true) => t.RequestEnableAsync()?.join()?,
                Some(false) => t.Disable().and_then(|_| t.State())?,
                None => t.State()?,
            };
            Ok(s == S::Enabled || s == S::EnabledByPolicy)
        })
    }

    pub fn from_task() -> bool {
        use windows::ApplicationModel::{Activation::ActivationKind, AppInstance};
        packaged().is_some() && apart(|| AppInstance::GetActivatedEventArgs()?.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)
    }

    pub fn toast(title: &str, text: &str) -> Result<()> {
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType};
        let l = [title.to_string(), text.to_string()];
        apart(move || {
            let x = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
            let rows = x.GetElementsByTagName(&"text".into())?;
            for (i, s) in l.iter().enumerate() {
                rows.Item(i as u32)?.AppendChild(&x.CreateTextNode(&s.as_str().into())?)?;
            }
            ToastNotificationManager::CreateToastNotifier()?.Show(&ToastNotification::CreateToastNotification(&x)?)
        })
    }

    pub fn autostart() -> bool {
        if packaged().is_some() {
            return task(None).unwrap_or(false);
        }
        reg_str(Hive::Hkcu, RUN, "Leikora").is_some()
    }

    pub fn loose() -> bool {
        std::env::current_exe().is_ok_and(|e| in_temp(&e))
    }

    fn in_temp(p: &std::path::Path) -> bool {
        let long = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or(p.into()).display().to_string();
        super::under(&long(p), &long(&std::env::temp_dir()))
    }

    pub fn adopt_autostart() {
        if packaged().is_some() {
            return;
        }
        let gone = |v: String| super::exe_of_command(&v).is_some_and(|p| !std::path::Path::new(&p).exists() || in_temp(p.as_ref()));
        if reg_str(Hive::Hkcu, RUN, "Leikora").is_some_and(gone) {
            let _ = set_autostart(true);
        }
        if reg_str(Hive::Hkcu, RUN, "Playfolio").is_some() && set_autostart(true).is_ok() {
            if let Ok((k, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN) {
                let _ = k.delete_value("Playfolio");
            }
        }
    }

    pub fn own_scheme(on: bool) -> Result<bool> {
        if packaged().is_some() {
            return Ok(true);
        }
        const KEY: &str = r"Software\Classes\leikora";
        let have = reg_str(Hive::Hkcu, &format!(r"{KEY}\shell\open\command"), "");
        if have.is_none() && !on || loose() {
            return Ok(have.is_some());
        }
        let want = format!("\"{}\" \"%1\"", std::env::current_exe()?.display());
        if have.as_deref() != Some(&want) {
            let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (k, _) = user.create_subkey(KEY)?;
            k.set_value("", &"URL:Leikora")?;
            k.set_value("URL Protocol", &"")?;
            user.create_subkey(format!(r"{KEY}\shell\open\command"))?.0.set_value("", &want)?
        }
        Ok(true)
    }

    pub fn chime() {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        std::thread::spawn(|| {
            for _ in 0..3 {
                unsafe { MessageBeep(0x40) };
                std::thread::sleep(std::time::Duration::from_millis(1400));
            }
        });
    }

    pub fn pads() -> Vec<serde_json::Value> {
        use windows::Gaming::Input::RawGameController;
        use windows_sys::Win32::UI::Input::XboxController::*;
        let mut out = vec![];
        for c in RawGameController::RawGameControllers().into_iter().flat_map(|l| l.into_iter().collect::<Vec<_>>()) {
            let level = || -> windows::core::Result<(i32, bool)> {
                let r = c.TryGetBatteryReport()?;
                let (left, all) = (r.RemainingCapacityInMilliwattHours()?.Value()?, r.FullChargeCapacityInMilliwattHours()?.Value()?);
                Ok(((left as i64 * 100 / all.max(1) as i64).clamp(0, 100) as i32, r.Status()? == windows::System::Power::BatteryStatus::Charging))
            };
            if let Ok((n, charging)) = level() {
                out.push(serde_json::json!({"name": c.DisplayName().map(|n| n.to_string()).unwrap_or_default(), "level": n, "charging": charging}))
            }
        }
        if out.is_empty() {
            for i in 0..4 {
                let mut b: XINPUT_BATTERY_INFORMATION = unsafe { std::mem::zeroed() };
                if unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) } == 0
                    && ![BATTERY_TYPE_DISCONNECTED, BATTERY_TYPE_WIRED, BATTERY_TYPE_UNKNOWN].contains(&b.BatteryType)
                {
                    let level = [5, 30, 60, 100][b.BatteryLevel.min(3) as usize];
                    out.push(serde_json::json!({"name": "", "level": level, "rough": true, "charging": false}))
                }
            }
        }
        out
    }

    pub fn own_memory() -> u64 {
        use windows_sys::Win32::System::ProcessStatus::*;
        let all = tree();
        all.into_iter()
            .map(|pid| unsafe {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h.is_null() {
                    return 0;
                }
                let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
                m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
                let ok = K32GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
                CloseHandle(h);
                if ok != 0 {
                    m.PrivateWorkingSetSize as u64
                } else {
                    0
                }
            })
            .sum()
    }
    fn tree() -> Vec<u32> {
        let mut list = vec![];
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return vec![std::process::id()];
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                list.push((e.th32ProcessID, e.th32ParentProcessID));
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        let mut mine = vec![std::process::id()];
        let mut n = 0;
        while n < mine.len() {
            let p = mine[n];
            let more: Vec<u32> = list.iter().filter(|x| x.1 == p && x.0 != p && !mine.contains(&x.0)).map(|x| x.0).collect();
            mine.extend(more);
            n += 1
        }
        mine
    }

    pub fn set_autostart(on: bool) -> Result<()> {
        if packaged().is_some() {
            if task(Some(on))? != on {
                bail!("Windows hat den Autostart gesperrt. Schalte Leikora in den Windows-Einstellungen unter Apps, Autostart ein.")
            }
            return Ok(());
        }
        if on && loose() {
            bail!("Leikora läuft aus einem temporären Ordner. Installiere es zuerst oder verschiebe die Datei an einen festen Ort.")
        }
        let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN)?;
        if on {
            k.set_value("Leikora", &format!("\"{}\" --hintergrund", std::env::current_exe()?.display()))?
        } else {
            let _ = k.delete_value("Leikora");
        }
        Ok(())
    }

    pub fn disk_space() -> Vec<serde_json::Value> {
        drives()
            .iter()
            .filter_map(|d| {
                let (mut free, mut total) = (0u64, 0u64);
                let ok = unsafe {
                    windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                        wide(&d.display().to_string()).as_ptr(),
                        &mut free,
                        &mut total,
                        std::ptr::null_mut(),
                    )
                };
                (ok != 0 && total > 0).then(|| serde_json::json!({"drive": d.display().to_string().trim_end_matches('\\'), "free": free, "total": total}))
            })
            .collect()
    }
    pub fn drives() -> Vec<PathBuf> {
        let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
        (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
            .filter(|p| unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide(&p.display().to_string()).as_ptr()) } == 3)
            .collect()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn from_local(t: i64) -> i64 {
        t
    }
    pub fn locale() -> (String, String) {
        let l = std::env::var("TEST_LOCALE").unwrap_or("de-DE".into());
        let (a, b) = l.split_once('-').unwrap_or((&l, ""));
        (a.into(), b.into())
    }
    fn reg() -> serde_json::Map<String, serde_json::Value> {
        std::env::var("TEST_REGISTRY").ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn full(h: Hive, p: &str) -> String {
        format!(
            "{}\\{p}",
            match h {
                Hive::Hkcu => "HKCU",
                Hive::Hklm => "HKLM",
                Hive::Hkcr => "HKCR",
            }
        )
    }
    pub fn reg_keys(h: Hive, path: &str) -> Vec<String> {
        let pre = full(h, path) + "\\";
        let mut v: Vec<String> = reg().keys().filter_map(|k| k.strip_prefix(&pre)).map(|k| k.split('\\').next().unwrap().to_string()).collect();
        v.sort();
        v.dedup();
        v
    }
    pub fn started() -> Vec<(String, i64)> {
        let l = r"System\GameConfigStore\Children";
        let of = |k: &str, n: &str| reg_str(Hive::Hkcu, &format!("{l}\\{k}"), n);
        reg_keys(Hive::Hkcu, l).iter().filter_map(|k| Some((of(k, "MatchedExeFullPath")?, of(k, "LastAccessed")?.parse().ok()?))).collect()
    }
    pub fn reg_str(h: Hive, path: &str, name: &str) -> Option<String> {
        reg().get(&full(h, path))?.get(name)?.as_str().map(str::to_string)
    }
    pub fn processes(_: bool) -> Vec<Proc> {
        front().filter(|p| !p.is_empty()).map(|p| (1, p.rsplit('\\').next().unwrap_or(&p).to_string(), Some(p.clone()), 0)).into_iter().collect()
    }
    pub fn front() -> Option<String> {
        std::fs::read_to_string(env_dir("TEST_FRONT")?).ok().map(|s| s.trim().to_string())
    }
    pub fn in_front() -> bool {
        false
    }
    pub fn pad_state(_: u32) -> Option<[i32; 6]> {
        None
    }
    pub fn touch() -> u64 {
        now() as u64
    }
    pub fn protect(d: &[u8]) -> Result<Vec<u8>> {
        Ok(d.iter().map(|b| b ^ 0x5a).collect())
    }
    pub fn unprotect(d: &[u8]) -> Result<Vec<u8>> {
        protect(d)
    }
    pub fn open(t: &str) -> Result<()> {
        eprintln!("OPEN {t}");
        Ok(())
    }
    pub fn run(p: &str, a: &[String], _: Option<&str>) -> Result<()> {
        eprintln!("RUN {p} {a:?}");
        Ok(())
    }
    pub fn memory() -> u64 {
        32u64 << 30
    }
    pub fn set_display(to: &str) -> Result<String> {
        eprintln!("DISPLAY {to}");
        Ok("extend".into())
    }
    pub fn set_volume(to: f32) -> Result<f32> {
        eprintln!("VOLUME {to}");
        Ok(0.8)
    }
    pub fn adopt_autostart() {}
    pub fn packaged() -> Option<String> {
        std::env::var("TEST_STORE").ok()
    }
    pub fn from_task() -> bool {
        false
    }
    pub fn toast(_: &str, _: &str) -> Result<()> {
        Ok(())
    }
    pub fn loose() -> bool {
        false
    }
    static AUTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    pub fn autostart() -> bool {
        AUTO.load(std::sync::atomic::Ordering::SeqCst)
    }
    pub fn own_scheme(_: bool) -> Result<bool> {
        Ok(false)
    }
    pub fn chime() {}
    pub fn pads() -> Vec<serde_json::Value> {
        std::env::var("TEST_PAD")
            .ok()
            .and_then(|n| n.parse::<i64>().ok())
            .map(|n| serde_json::json!({"name": "Xbox Wireless Controller", "level": n, "charging": false}))
            .into_iter()
            .collect()
    }
    pub fn own_memory() -> u64 {
        0
    }
    pub fn set_autostart(on: bool) -> Result<()> {
        AUTO.store(on, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    pub fn ask_close(_: &[&str]) {}
    pub fn disk_space() -> Vec<serde_json::Value> {
        vec![
            serde_json::json!({"drive": "C:", "free": 120u64 << 30, "total": 500u64 << 30}),
            serde_json::json!({"drive": "G:", "free": 900u64 << 30, "total": 2000u64 << 30}),
        ]
    }
    pub fn drives() -> Vec<PathBuf> {
        env_dir("TEST_DRIVE").into_iter().collect()
    }
}
pub use imp::*;

pub fn me() -> PathBuf {
    match packaged().and(env_dir("LOCALAPPDATA")) {
        Some(d) => d.join(r"Microsoft\WindowsApps\Leikora.exe"),
        None => std::env::current_exe().unwrap_or_default(),
    }
}
pub fn installed() -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name("uninstall.exe").is_file())
}
pub fn windows() -> String {
    let v = |n: &str| reg_str(Hive::Hklm, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", n).unwrap_or_default();
    format!(
        "{} ({}, Build {}.{})",
        if v("CurrentBuild").parse::<u32>().is_ok_and(|b| b >= 22000) { "11" } else { "10" },
        v("DisplayVersion"),
        v("CurrentBuild"),
        v("UBR")
    )
}
pub fn read_lossy(p: &Path) -> Option<String> {
    let b = std::fs::read(p).ok()?;
    if b.starts_with(&[0xff, 0xfe]) {
        let u: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&u));
    }
    Some(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string())
}
