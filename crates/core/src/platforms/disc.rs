use super::*;

pub struct Disc;

impl Connector for Disc {
    fn info(&self) -> PlatformInfo {
        info("disc", "Auf Disc", "#d9b25f", false, "Spiele, die bei dir im Regal stehen")
    }
    fn installed(&self, _: &Ctx) -> Result<Vec<Entry>> {
        Ok(vec![])
    }
    fn owned(&self, ctx: &Ctx) -> Result<Option<Vec<Entry>>> {
        Ok(Some(ctx.db.entries()?.into_iter().filter(|e| e.platform == "disc").collect()))
    }
    fn action(&self, _: &Ctx, _: &Entry, _: Action) -> Result<Launch> {
        bail!("Dieses Spiel hast du auf Disc. Leg sie ein und starte es dort.")
    }
}
