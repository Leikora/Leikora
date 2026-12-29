use super::*;
use crate::sys::*;
use serde_json::json;

pub struct Rockstar;

impl Connector for Rockstar {
    fn info(&self) -> PlatformInfo {
        info("rockstar", "Rockstar Games", "#fcaf17", false, "Nur installierte Spiele")
    }
    fn shop_names(&self) -> &'static [&'static str] {
        &["Rockstar Store"]
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        for (h, k, _) in uninstall_entries() {
            let g = |n: &str| reg_str(h, &k, n);
            let Some(u) = g("UninstallString").filter(|u| u.contains("Rockstar Games")) else { continue };
            let Some(id) = u.split("-uninstall=").nth(1).map(|s| s.trim().trim_matches('"').to_string()).filter(|s| !s.is_empty()) else {
                continue;
            };
            let (Some(title), Some(dir)) = (g("DisplayName"), g("InstallLocation")) else { continue };
            let dir = dir.trim_matches('"').to_string();
            out.push(Entry {
                platform: "rockstar".into(),
                id,
                title,
                owned: true,
                installed: true,
                install_dir: Some(dir),
                size: dir_size_hint(g("EstimatedSize")),
                extra: json!({"launcher": exe_of_command(&u)}),
                ..Default::default()
            });
        }
        Ok(out)
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        Ok(match (a, e.extra["launcher"].as_str()) {
            (Action::Play, Some(l)) => {
                Launch::Exe { path: l.into(), args: vec!["-launchTitleInFolder".to_string(), e.install_dir.clone().unwrap_or_default()], cwd: None }
            }
            (Action::Uninstall, _) => uninstall_via_windows(),
            _ => Launch::uri("https://store.rockstargames.com/de"),
        })
    }
}
