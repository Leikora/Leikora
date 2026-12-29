use serde_json::json;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

pub fn ready(app: &AppHandle) -> bool {
    let key = app.config().plugins.0.get("updater").and_then(|u| u["pubkey"].as_str()).unwrap_or("");
    key.len() > 40 && leikora_core::sys::installed()
}

pub async fn install(app: AppHandle) -> anyhow::Result<()> {
    let u = app.updater_builder().timeout(std::time::Duration::from_secs(900)).build()?.check().await?;
    let u = u.ok_or_else(|| anyhow::anyhow!("Kein Update gefunden"))?;
    let (mut got, mut last) = (0u64, 0u64);
    let shown = app.clone();
    let bytes = u
        .download(
            |n, all| {
                got += n as u64;
                let p = all.filter(|a| *a > 0).map_or(0, |a| got * 100 / a);
                if p != last {
                    last = p;
                    let _ = shown.emit("app_loading", json!(p));
                }
            },
            || {},
        )
        .await?;
    u.install(bytes)?;
    app.restart()
}
