use leikora_core::{
    db::Db,
    http::Http,
    platforms::{builtin, Ctx},
};
fn main() {
    let p = std::env::temp_dir().join("logins.db");
    let ctx = Ctx { db: Db::open(&p).unwrap().into(), http: Http::new(None).unwrap().into() };
    println!("{}", serde_json::to_string(&builtin().iter().filter_map(|c| c.login(&ctx)).collect::<Vec<_>>()).unwrap());
}
