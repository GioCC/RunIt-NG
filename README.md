# RunIt-NG

> **Credits:** reworked from the original **RUNit** by **Andreas Höller** ("lex") — <http://www.magister-lex.at/RUNit>.
> The concept and the original program are his; full credit goes to him. RunIt-NG is an independent, unofficial reimplementation.

A tiny launcher for Windows 10/11: right-click on a screen edge (or press a hotkey) and a menu of your
programs appears. A modern rewrite of the classic **RUNit 2.2b1** (Win32/C, 2002) in Rust — one ~0.5 MB
exe, no DLL, no installer, no runtime. Per-monitor DPI, multi-monitor, light/dark theme, translatable.

- **User guide**: [`Docs/User-Guide.pdf`](Docs/User-Guide.pdf) / [`.md`](Docs/User-Guide.md) · **Guida utente**: [`Docs/Guida-Utente.pdf`](Docs/Guida-Utente.pdf) / [`.md`](Docs/Guida-Utente.md)
- **Developer / hand-over documentation**: [`Docs/Technical-details.md`](Docs/Technical-details.md)

## Quick use
Run `RunIt-NG.exe` → tray icon → **left click** = settings, **right click on a screen edge** = menu.
Import an old RUNit config: `RunIt-NG.exe --import "C:\path\runit.ini"`.
Portable: put `config.toml` next to the exe. Languages: `lang\<code>.toml` next to the exe
(`--export-lang file.toml` writes the English template). Italian is included.

## Build
```
cargo test
cargo build --release          # target\release\RunIt-NG.exe
pwsh tools\package.ps1         # release build + PDF guides + dist\RunIt-NG\ folder
```
Requires Rust (MSVC target) and, for the PDF guides, Python with `markdown` and Microsoft Edge.

## Layout
`src/` code · `lang/` translations · `Docs/` documentation · `tools/` test, screenshot and packaging scripts ·
`build.rs` + `runit.manifest` (manifest embedding, translation template extraction).
