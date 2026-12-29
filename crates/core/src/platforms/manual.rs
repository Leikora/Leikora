use super::*;
use crate::http::J;

pub struct Manual;

impl Connector for Manual {
    fn info(&self) -> PlatformInfo {
        info("manual", "Eigene Spiele", "#9aa4b2", false, "Eigene Programme, DRM-freie Spiele und Emulatoren")
    }
    fn installed(&self, ctx: &Ctx) -> Result<Vec<Entry>> {
        Ok(ctx.db.entries()?.into_iter().filter(|e| e.platform == "manual").collect())
    }
    fn action(&self, _: &Ctx, e: &Entry, a: Action) -> Result<Launch> {
        match (a, &e.exe) {
            (Action::Play, Some(x)) => Ok(Launch::Exe { path: x.clone(), args: gog::split_args(&e.extra.s("/args")), cwd: e.install_dir.clone() }),
            _ => bail!("Für eigene Spiele gibt es hier nur „Spielen“"),
        }
    }
}
