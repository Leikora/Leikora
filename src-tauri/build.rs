fn main() {
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build();
    let v = |k| std::env::var(k).unwrap_or_default();
    if v("CARGO_CFG_TARGET_OS") == "windows" && v("CARGO_CFG_TARGET_ENV") == "gnu" {
        let home = std::env::var("CARGO_HOME").unwrap_or_else(|_| v("HOME") + "/.cargo");
        let mut hit: Vec<_> = std::fs::read_dir(home + "/registry/src")
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|r| std::fs::read_dir(r.path()).into_iter().flatten().flatten())
            .filter(|d| d.file_name().to_string_lossy().starts_with("webview2-com-sys-"))
            .map(|d| d.path().join("x64/WebView2LoaderStatic.lib"))
            .filter(|p| p.exists())
            .collect();
        hit.sort();
        let lib = hit.pop().expect("WebView2LoaderStatic.lib nicht gefunden");
        std::fs::copy(lib, v("OUT_DIR") + "/libwv2static.a").unwrap();
        println!("cargo:rustc-link-search=native={}", v("OUT_DIR"));
        println!("cargo:rustc-link-lib=static:-bundle=wv2static");
        for l in ["ole32", "advapi32", "shell32", "shlwapi", "version"] {
            println!("cargo:rustc-link-lib={l}")
        }
    }
}
