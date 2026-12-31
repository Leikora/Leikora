# Contributing

Bug reports and ideas are welcome as [issues](https://github.com/Leikora/Leikora/issues), in English or German. For larger changes, please open an issue first.

## Building

You need Windows 10 or 11 and [Rust](https://rustup.rs). Node.js is not needed.

- `build.bat` builds a single `dist\Leikora.exe` for trying things out.
- `installer.bat` builds the installer.

## Structure

- `crates/core`: library, platforms, store and notifications. Runs without a window, so it can be tested.
- `src-tauri`: windows, sign-in, taskbar, updates.
- `ui`: the interface, plain JavaScript without a framework, one file per topic.

`cargo test` runs everything against a simulated PC and simulated shops. `cargo run -p leikora-core --example devserver` shows the interface with sample data in a browser. Both need Linux or WSL.

## Style

- Compact code, no comments, no dead code.
- Every text in the interface exists in German and English: `T('Deutsch', 'English')`. With values: ``T(`${n} neu`, X`${n} new`)``. With a count: `N(n, 'Spiel', 'Spiele', 'game', 'games')`.
- Other languages live in `crates/core/lang`, one file each, keyed by the English text. Values are `{0}`, `{1}`, plural forms follow `Intl.PluralRules`. A missing text falls back to English. Corrections are welcome, also from inside the app under Settings, About and help, “Improve the translation”.
- No API keys and no service that requires one.
- Format with `rustfmt`, and JavaScript with `prettier --print-width 160 --single-quote --arrow-parens avoid --trailing-comma es5`.
