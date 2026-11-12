# RunIt-NG — Technical details

Developer documentation **and** hand-over notes for future work sessions. Everything needed to
resume the project should be here; if something is missing, add it here.

- Snapshot date: 2026-11-12 · crate version `0.1.0` · Rust 1.96 (`x86_64-pc-windows-msvc`) · `windows` crate 0.62
- Owner/user language: **Italian** (talk to the user in Italian). Product UI default: **English**.
- Product goal: a *lean* rewrite of the old Win32 launcher **RUNit 2.2b1** (edge-triggered custom
  menus). Keep it small: one exe, no runtime, no DLL, no UI framework (currently ~530 KB).

## 1. Quick start for a new session

```powershell
cd D:\gcc\DevTemp\runit_source_2.2b1\runit-rs      # the folder keeps its old name; the program is RunIt-NG (§2)
cargo test                       # 14 unit tests (config, ini import, geometry, tree ops, i18n)
cargo build --release            # target\release\RunIt-NG.exe  (build.rs also regenerates the string template)
pwsh tools\screenshot-setup.ps1 -Theme dark -Language it     # visual check of the settings window
pwsh tools\test-edge-drop.ps1                                # end-to-end drag&drop test (moves the real mouse!)
pwsh tools\package.ps1                                       # tests + release + PDF guides + dist\RunIt-NG\
```

Always **close any running `RunIt-NG.exe` before building** (the exe is locked while it runs):
`Get-Process RunIt-NG | Stop-Process -Force`.

Checklist before declaring work done: `cargo test` green · release build without warnings ·
if UI strings changed: translations in `lang\*.toml` updated (a test enforces it, §8) ·
screenshot of the changed UI · `Docs\*` updated.

## 2. Repository layout

The working directory of the sessions is `D:\gcc\DevTemp\runit_source_2.2b1\`. It is **not a git
repository**. It contains the legacy sources next to the new project:

```
runit_source_2.2b1\
  Main.c Rest.c Mymennu.c data.c helper.c Runit.h resource.h runit.rc  ← legacy C sources (RUNit 2.2b1, 2002)
  *.bmp *.ico *.cur, Run.dsp/.dsw/.ncb/.opt                            ← legacy resources / VC6 project
  exe\Runit.exe            legacy compiled program (2008 build)
  exe\runit.lex            the legacy hook DLL ("runitlib.dll"), extracted by the user (see §3)
  exe\quickref.rtf         legacy built-in help, decoded from the RCDATA resource by a script (artefact of this work)
  runit-rs\                ← THE NEW PROJECT (folder name kept; only the program was renamed to RunIt-NG)
    Cargo.toml  Cargo.lock  build.rs  runit.manifest  README.md  .gitignore
    src\          main.rs config.rs geometry.rs items.rs import_ini.rs menu.rs launch.rs
                  setup.rs dropzone.rs oledrop.rs theme.rs autostart.rs i18n.rs
    lang\         it.toml (shipped translation) · en.toml.template (copy of the generated English template)
    tools\        screenshot-setup.ps1 · screenshot-menu.ps1 · test-edge-drop.ps1 · build-docs.py · package.ps1
    Docs\         Technical-details.md (this file) · User-Guide.md/.pdf (EN) · Guida-Utente.md/.pdf (IT) · images\
    dist\RunIt-NG\  ready-to-ship folder produced by tools\package.ps1 (ignored by git)
    target\       build output (ignored)
```

Source sizes (lines): main 700 · setup 1024 · config 359 · import_ini 352 · menu 244 · items 188 ·
i18n 181 · dropzone 138 · geometry 110 · launch 102 · oledrop 92 · theme 58 · autostart 26 · build.rs 113.

Naming: product = **RunIt-NG** (exe `RunIt-NG.exe`, crate `runit-ng`, window classes `RunItNG*`, mutex
`Local\RunIt-NG-single-instance`, data folder `%APPDATA%\RunIt-NG`, autostart value `RunIt-NG`).
"RUNit" always means the *old* program.

## 3. Analysis of the legacy program (why things are the way they are)

Legacy RUNit 2.2b1: Win32/C (~8.4k lines, VC6), `.ini` configuration, owner-drawn HMENU menus built
from a big bitmap cache, a global hook DLL, RICHED32 help dialog, `PickIconDlg` via shell32 ordinal 62.

**Trigger mechanism (important).** The DLL (`runit.lex`, x86, 5 KB; the exe used to extract it from an
RCDATA resource at first start — the resource is empty in the sources) installs a `WH_GETMESSAGE`
hook in every process. Disassembly (done with `objdump -d -M intel`) shows it handles only the
*"whole screen" mode*: `WM_RBUTTONDOWN` with `wParam` = RBUTTON+SHIFT (6) or +CTRL (0xA) → `PostMessage(WM_APP)`
to the `RUNit` window with the click position (message is zeroed = swallowed); +SHIFT+CTRL (0xE) → `WM_APP+2` (setup/exit popup);
`WM_NCRBUTTONDOWN` (title bar) with the modifier → `WM_APP`. The **screen-edge triggers are not in the DLL**:
per the built-in quick reference *"a click of the right mouse button in the hot area makes the menu appear; the hot
area can be any border of the screen or the whole screen (hold CTRL or SHIFT in whole-screen mode)"*.
The exe builds 1-pixel strips (`RedrawWnd`, `Rest.c:1194-1222`: e.g. `left.top = rect(0,0,1,H/2)`) = 8 halves of the 4 edges + caption.
Being an x86 DLL injected through `SetWindowsHookEx`, the old hook only reached 32-bit processes on x64 Windows, which is the main
reason the old tool is fragile today.
**Lesson: an earlier session wrongly claimed "the modifier was always needed". It is only needed for whole-screen mode and the
title bar. Edge clicks are plain right clicks.**

Legacy `.ini` structure (read by `ReadFromIni`, `Rest.c:3944`; importer = `import_ini.rs`): `[sets]` (`main`, `1..n` = paths of
extra set files), `[options]`, `[font]`, `[regions]`, `[workshop]`, and entries `[0]..[n]` with `title`, `path` (`program*arguments`;
`GROUP`/`SEPARATOR` are special values), `group`, `work-dir`, `run`, `ico-path`, `ico-idx`, `x y cx cy`.

Hidden legacy options and what became of them:

| Legacy option | Real effect | In RunIt-NG |
|---|---|---|
| `god mode` | only a joke MessageBox | dropped |
| `old-style` | no "Setup RUNit" menu entry | replaced by option *Setup entry: hidden/top/bottom* |
| `no top-bottom seps` | cosmetic | dropped |
| `CRTL-SHIFT setup/keyboard` | tray-less setup popup; keyboard activation | `Ctrl+Shift+right click` tray menu + global hotkey |
| `mod-SHIFT` | modifier of whole-screen mode | `options.modifier` (title bar; edges optional) |
| `left mouse Setup`, `open Setup onDrop` | tray / drop behaviour | tray left click always opens settings; drop adds silently |
| `single item run` | run directly if a set has one entry | `single_item_run` |
| `symbol lib` | icon library path | not carried over |
| `workshop/bgimage`, `font/*` colours | menu background / fonts | **not implemented** (native menus) |
| `workshop/corners-popup` | menu at the screen corner | `popup_in_corners` |

Features of the legacy tool deliberately **not** ported: whole-screen mode, background images, custom fonts/colours,
RichEdit help, old ".lex" DLL mechanism, tree drag&drop inside the setup (buttons instead).

## 4. Architecture

Single UI thread (the main thread) does everything; no worker threads except a short-lived one in `launch.rs`
(window placement after launch). All state lives in `thread_local!`s; there is no `Mutex`/global `static mut`.

| Module | Responsibility |
|---|---|
| `main.rs` | entry point, hidden main window `RunItNGMain`, `WH_MOUSE_LL` hook (`mouse_proc`), tray icon, hotkey, message handlers, `on_trigger` (build+show menu), `add_dropped`, `reload`, CLI (`--import`, `--export-lang`) |
| `config.rs` | data model (`Config`, `Options`, `Set`, `Item`, enums), TOML load/save (atomic + `.bak`), `config_path()` (portable aware), legacy migration path, `parse_hotkey` |
| `geometry.rs` | pure: `region_at(x,y,monitors,edge)` hit test, `region_rect(region,monitor,thickness)` (strip rectangles) |
| `items.rs` | pure: index-path operations on the nested item tree (`insert`, `remove`, `move_by`, `indent`, `outdent`) |
| `import_ini.rs` | legacy `.ini` → `Config` (pure core `import_text`), ANSI (cp1252) decoding |
| `menu.rs` | builds the native popup `HMENU` from a `Set` (icons as 32-bit ARGB DIBs, cached), `track()`, `Choice::{Run,Setup}`; `load_icon`/`item_icon` |
| `launch.rs` | `ShellExecuteExW` ("open"), show mode, optional window placement thread |
| `setup.rs` | the settings window (plain Win32 controls created in code), dark theme, drop target registration |
| `dropzone.rs` | temporary drop-strip windows shown while the left button is held |
| `oledrop.rs` | reusable OLE `IDropTarget` that yields dropped file paths (via `IShellItemArray`) |
| `theme.rs` | light/dark resolution, dark popup menus via uxtheme ordinals 135/136 |
| `autostart.rs` | `HKCU\...\Run` value |
| `i18n.rs` | `tr()/trf()`, language loading, `message_box()`; template embedded from `build.rs` |
| `build.rs` | embeds `runit.manifest` (`/MANIFEST:EMBED /MANIFESTINPUT`), extracts `tr("…")` literals → `$OUT_DIR\en.toml` |

### 4.1 Triggers (the mouse hook)

`SetWindowsHookExW(WH_MOUSE_LL)` in-process (no DLL, works for x86/x64/ARM64 targets; limited by UIPI for elevated windows).
Rules in `mouse_proc` (must stay cheap: only hit-testing + `PostMessageW`):

1. `WM_LBUTTONDOWN` → if `drop_enabled` and no menu open: post `WM_DRAG_ARM`; always pass on.
2. `WM_RBUTTONUP` → if `SWALLOW_UP` (we swallowed the matching down) → swallow it too (otherwise the app under the cursor shows its context menu).
3. `WM_RBUTTONDOWN`: `edge_hit` = active region under the pointer (`geometry::region_at`).
   - If our menu is open (`MENU_OPEN`): Shift/Ctrl held **or** `edge_hit` → post `WM_CLOSE_MENU`, swallow (toggle). Otherwise pass.
   - Else: Shift+Ctrl → `WM_TRAYMENU_AT_CURSOR`; `edge_hit` and (`!edge_needs_modifier` or configured modifier held) → `WM_TRIGGER(region)`;
     configured modifier + caption region assigned + `is_caption()` (`WindowFromPoint` + `SendMessageTimeout(WM_NCHITTEST, 50 ms)` = `HTCAPTION`) → `WM_TRIGGER(Caption)`.
   - A handled click is swallowed (`return 1`), position saved in `LAST_PT`, `SWALLOW_UP` set.

Regions: 8 halves (`left-top`, `left-bottom`, `top-left`, `top-right`, `right-top`, `right-bottom`, `bottom-left`, `bottom-right`) per monitor +
`caption`. Edge thickness = `options.edge_px` physical pixels (default 1). `Config.regions` maps the kebab-case region name → index into `sets`.

### 4.2 Menu

`on_trigger(hwnd, Option<Region>)`: picks the set (region's set, or `sets[hotkey_set]` for the hotkey), shows setup instead if the set is empty,
runs the single entry directly if `single_item_run` (and setup entry hidden), computes position/alignment (screen corner option or
side with more room), `menu::build` → `TrackPopupMenuEx(TPM_RETURNCMD)` after `force_foreground` (`AttachThreadInput` trick). Item ids: `1000 + flat index`
(program entries only), `999` = "Setup RunIt-NG...". Groups are sub-popups. Icons: `item_icon` → `ExtractIconExW(file, idx)` or `SHGetFileInfoW`; converted to
top-down 32-bit DIBs (alpha repaired from the AND mask when the icon has none) and cached per (file, index, large) in `IconCache`.
`MENU_OPEN` is true while a menu loop runs (hook behaviour changes, hotkey ignored).

### 4.3 Launch

`launch::run(&Item)`: `ShellExecuteExW` verb `open`, `lpParameters`=args, `lpDirectory`=work dir, `nShow` from `ShowMode`. If `window = Some([x,y,w,h])` a thread polls
(30×200 ms) for a visible un-owned top-level window of the started process and `SetWindowPos`es it.

### 4.4 Drag files onto an edge (`dropzone.rs` + `oledrop.rs`)

- Hook posts `WM_DRAG_ARM` on left-down → `dropzone::arm` starts timer `TIMER_ID=77` (250 ms).
- On a tick with the button still down (`GetAsyncKeyState(VK_LBUTTON)`) → `show(targets)`: one topmost, no-activate, layered (alpha 1/255 — hit-testable but
  invisible) `WS_POPUP` window per active region per monitor, rectangle = `geometry::region_rect(region, monitor, max(edge_px, 8))`, each registered with
  `oledrop::register`.
- Button released → strips hidden after 2 idle ticks; timer killed.
- A drop calls back with the paths → pushed to `PENDING` → `notify_drop()` posts `WM_DROP_ADD` → `main::add_dropped` appends `setup::program(path)` entries to the
  region's set (skips duplicates by path), saves the config, `MessageBeep`. Refused (message box) while the settings window is open.
- **Why a real `IDropTarget`**: `WS_EX_ACCEPTFILES`/`DragAcceptFiles` did *not* receive drags coming from Explorer in tests. `oledrop` reads paths with
  `SHCreateShellItemArrayFromDataObject` (handles `CF_HDROP` *and* the shell IDList format). `OleInitialize` is called once in `main()`.
- Option `drop_to_add` (default true) disables the whole mechanism (`HookState.drop_enabled`).

### 4.5 Settings window (`setup.rs`)

Plain Win32 child controls created by `Mk` helpers (`label/edit/button/check/combo/group/ctl`), positions in logical pixels scaled by the window DPI.
Two pages (a `SysTabControl32` used only as header strip; page controls are siblings shown/hidden by `show_page`):
*Menus* (set combo + name, `SysTreeView32`, entry fields, icon preview) and *Triggers and options* (region combos, options, theme, language, autostart).

Key patterns (keep them when editing):
- `St` (model + handles) lives in `SETUP: RefCell<Option<St>>`; accessed only through `with(|st| …)` (uses `try_borrow_mut`).
- The window edits a **clone** of the config. *Save* writes the file and calls `crate::reload(main)` (which re-reads it); *Cancel*/close discards.
- `BUSY` guard: `proc_` ignores `WM_COMMAND/WM_NOTIFY/WM_FILES_DROPPED` while a handler runs → programmatic control updates cannot re-enter
  (the whole handler runs "busy"). Never hold a `borrow_mut` across `DestroyWindow` (handlers return `After::{Nothing,Close,Saved}` and the proc acts after releasing).
- Tree items: `lParam` = index into `St.paths` (`Vec<Vec<usize>>`), the model is addressed by index paths (`items.rs`); the tree is rebuilt from the model after structural changes.
- `sync_entry(st,h,icon_changed)` writes the entry fields into the selected item; `update_preview` shows the entry's icon (`HICON` kept in `St.preview`, destroyed when replaced).
- Dark theme: if `theme::resolve(options.theme)` → brushes in `BRUSHES`, `WM_CTLCOLOR*`/`WM_ERASEBKGND` handlers, `DwmSetWindowAttribute(USE_IMMERSIVE_DARK_MODE)`,
  `SetWindowTheme` per control class (`DarkMode_Explorer`, `DarkMode_CFD`); the tab strip is owner-drawn (`TCS_OWNERDRAWFIXED`, un-themed, subclassed for its background).
- Modeless: the main loop calls `setup::is_dialog_message(&msg)` (`IsDialogMessageW`) for Tab/Esc navigation. Save has id 200 (not `IDOK`, so Enter does not save).
- Files can be dropped on the window (registered with `oledrop`; **not verified end-to-end with Explorer** — a native test source reached it, my Explorer automation for it was unreliable).

### 4.6 Main window messages (all `WM_APP+n`, in `main.rs`/`setup.rs`)

| Message | Meaning |
|---|---|
| `WM_APP+1` `WM_TRIGGER` | wParam = region index (`Region::ALL` order); position in `LAST_PT` |
| `WM_APP+2` `WM_TRAY` | tray icon callback (`lParam` low word = mouse message: right → tray menu, left → settings) |
| `WM_APP+3` | open the tray menu at `LAST_PT` (Ctrl+Shift+right click) |
| `WM_APP+4` `WM_CLOSE_MENU` | `EndMenu()` (toggle close) |
| `WM_APP+5` `WM_DRAG_ARM` | left button went down: start the drag watcher timer |
| `WM_APP+6` `WM_DROP_ADD` | process files dropped on an edge strip |
| `WM_APP+7` (setup window) | files dropped on the settings window |
| `WM_HOTKEY` id 1 | global hotkey → `on_trigger(None)` |
| `WM_TIMER` id 77 | drop-strip watcher |
| `TaskbarCreated` | Explorer restarted → re-add tray icon |

Tests drive the app with `PostMessage(FindWindow("RunItNGMain","RunIt-NG"), 0x8002, 1, 0x202)` (= "tray left click" → opens settings).

### 4.7 Other behaviours

- **Single instance**: named mutex. A second start with `--import` still imports (then tells the user to *Reload*).
- **Hotkey**: `RegisterHotKey(MOD_NOREPEAT)`; string like `ctrl+alt+r`, `win+shift+F12`, `ctrl+space` (`config::parse_hotkey`: needs ≥1 modifier + 1 key, F1–F24, letters/digits, space).
  Re-registered only when the string changes; failures reported once.
- **DPI**: PerMonitorV2 (manifest + API call). Strips/hook use physical pixels.
- **Theme**: `Auto|Light|Dark` (`options.theme`). `theme::apply_menu_mode` calls unnamed `uxtheme.dll` exports (135 = `SetPreferredAppMode`: 1 AllowDark/2 ForceDark/3 ForceLight; 136 = `FlushMenuThemes`); silently no-op if absent.
- **Autostart**: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `RunIt-NG` = quoted exe path. Toggle in tray menu and settings (applied on *Save*).
- **Tray**: icon = `IDI_APPLICATION` (no custom icon resource yet), tooltip = app name; menu: Settings…, Open config.toml, Reload configuration, Start with Windows (checked), Exit.

## 5. Configuration

File: **portable** `config.toml` next to the exe if it exists, else `%APPDATA%\RunIt-NG\config.toml`.
On first start without a config: migrate `%APPDATA%\RUNit\config.toml` (earlier prototype of this rewrite) if present, else a `runit.ini` next to the exe is
imported, else a built-in default (Notepad/Calculator/Explorer on the four side regions). Saving: write `config.toml.tmp`, copy old to `config.toml.bak`, rename.
Unknown/missing fields use defaults (`#[serde(default)]` on `Options`).

```toml
[options]
show_icons = true          large_icons = false
modifier = "shift"         # "shift" | "ctrl"  — title bar (and edges if edge_needs_modifier)
edge_needs_modifier = false
drop_to_add = true
hide_tray = false
left_click_setup = false   # legacy, ignored (tray left click always opens settings)
single_item_run = false
popup_in_corners = false
theme = "auto"             # "auto" | "light" | "dark"
language = "auto"          # "auto" | "en" | code of lang/<code>.toml
setup_entry = "hidden"     # "hidden" | "first" | "last"  — "Setup RunIt-NG..." entry in menus
edge_px = 1
hotkey = ""                # e.g. "ctrl+alt+r"
hotkey_set = 0             # index into [[sets]]
font_face = "Segoe UI"     # unused (native menus)
font_size = 9              # unused

[[sets]]
name = "main"
[[sets.items]]
kind = "program"           # "program" | "group" | "separator"
title = "Notepad"
path = 'C:\Windows\notepad.exe'
args = ""                  # omitted when empty
work_dir = ""
show = "normal"            # "normal" | "minimized" | "maximized"
icon = ""                  # file with the icon; empty = icon of `path`
icon_index = 0
window = [x, y, w, h]      # optional placement after launch
[[sets.items]]
kind = "group"
title = "Tools"
items = [ { kind = "program", title = "Calculator", path = 'calc.exe' } ]

[regions]                  # region name -> index into sets
right-top = 0
top-left = 0               # all keys: left-top left-bottom top-left top-right right-top right-bottom bottom-left bottom-right caption
```

Legacy import (`--import file.ini` or `runit.ini` next to the exe): `import_ini::import`. Entries are read until the first missing `[n]/title`; `group=Name`
links an entry to the `GROUP` entry with that title (nested, max depth 8); `run` 0/1/2 → normal/min/max; `work-dir` values `NULL/GROUP/SHORTCUT PROPERTIES` ignored;
window rect only if `cx,cy > 0`; extra sets `[sets] n=file` are loaded relative to the main ini (a failing file is skipped); regions: legacy keys `left/top/right/bottom`
fill both halves, specific keys (`left.top`…) override, `-2` = unset, `-1` = none; set indices are remapped; font height (pixels, 96 dpi) → points. The import
message box reports counts and **warns when no edge assignment was found** (typical mistake: importing an additional set file instead of the main ini).

## 6. Localisation (i18n)

- Code writes **English text as the key**: `tr("Menu set:")`, `trf("Delete the set \"{0}\"?", &[name])` (placeholders `{0}`, `{1}`… replaced in order). Only literal first arguments are extracted — do **not** pass variables to `tr()`.
- `build.rs` scans `src/*.rs` (except `i18n.rs`) for `tr("…")`/`trf("…")` and writes `$OUT_DIR\en.toml`; `i18n.rs` embeds it (`i18n::template()`), `RunIt-NG.exe --export-lang [file]` writes it out (default `en.toml` in the current directory).
- Translation file: `lang\<code>.toml` next to the exe, or `%APPDATA%\RunIt-NG\lang\<code>.toml`:
  `[meta] name = "Italiano"` and `[strings] "English key" = "translation"`. Missing keys fall back to English; empty values also fall back.
- Language selection: `options.language` = `auto` (Windows user locale via `GetUserDefaultLocaleName`, tries `it-it` then `it`), `en`, or a code. Applied at start and on *Reload*; the settings window shows the language at open time ("on reopen").
- `lang\en.toml.template` in the repo is a snapshot of the generated template for translators (refresh it after adding strings: copy from `target\release\build\runit-ng-*\out\en.toml`). `lang\it.toml` is generated by a script from a Python dict (not kept in the repo) — **edit `lang\it.toml` directly now**.
- Tests (`i18n::tests`): the template parses and is non-trivial; every `lang\*.toml` has **exactly** the template's keys (no missing, no stale) and no foreign placeholders. Adding/changing a `tr()` string therefore fails the test until the shipped translations are updated.
- **Layout is fixed-pixel**: translations should stay close to the English length (the Italian file had to be shortened for labels/buttons). Labels are ~100–150 px wide, buttons 60–140 px.
- The brand name is passed as `{0}` = `APP_NAME` where it appears in a sentence.

## 7. Build, packaging, tests

- `Cargo.toml`: bin `RunIt-NG`; release profile `opt-level="z"`, `lto`, `codegen-units=1`, `panic="abort"`, `strip`. Dependencies: `serde`, `toml`, `windows` (many `Win32_*` features — add features when a new API says "no X in module"), `windows-core` (**required** by `#[implement]`).
- `build.rs`: manifest (Common Controls v6, PerMonitorV2, longPathAware, UTF-8 code page, Win10/11 compat) + string template. Needs the MSVC linker (`/MANIFESTINPUT`).
- `build.rs` also copies `lang\*.toml` to `target\<profile>\lang` so that running `target\release\RunIt-NG.exe` directly finds the translations (a user once ran the dev exe, saw no Italian and no language option: translations are only found in `<exe dir>\lang` or `%APPDATA%\RunIt-NG\lang`). Tell the user **which exe** to run (`dist\RunIt-NG\` is the packaged one).
- **Distribution** = `RunIt-NG.exe` + optional `lang\*.toml` (+ `config.toml` for portable mode). `tools\package.ps1` runs the tests, builds, builds the PDFs and assembles `dist\RunIt-NG\` (exe, lang, README, Docs with guides and images).
- **User guides**: Markdown sources `Docs\User-Guide.md` (EN) and `Docs\Guida-Utente.md` (IT) — keep them in sync with the UI and with each other. `python tools\build-docs.py` produces the PDFs: python-markdown → HTML (embedded CSS) → Microsoft Edge `--headless=new --print-to-pdf` (Edge returns before the file is complete; the script waits for a stable size). Needs `pip install markdown`. Screenshots in `Docs\images\` come from `tools\screenshot-setup.ps1` and `tools\screenshot-menu.ps1` (the latter uses a white backdrop so no desktop content leaks into the images); regenerate them when the UI changes.
- **ARM64**: not built/tested (`rustup target add aarch64-pc-windows-msvc` + VS ARM64 build tools needed; no ARM device was available). Code has no x86-specific parts.
- Unit tests (14): `config` (roundtrip, hotkeys, remove_set), `import_ini`, `geometry` (hit test, strips), `items` (tree ops), `i18n`.
- `tools\screenshot-setup.ps1` — portable temp copy with a sample config, opens settings via the tray message, saves PNGs of both pages (options: theme/language). Uses `PrintWindow`.
- `tools\screenshot-menu.ps1` — popup menu on a white backdrop, opened with the hotkey Ctrl+Alt+R in a temp portable copy (moves the mouse briefly).
- `tools\test-edge-drop.ps1` — real Explorer drag onto the right edge using UI Automation + `mouse_event`; asserts the file lands in the temp config. **Moves the real mouse**; 3/3 and 4/4 passes so far; first run after boot can fail if Explorer is slow (script now polls).

## 8. Pitfalls & lessons learned (read before touching related code)

windows-rs 0.62 specifics:
- `HTREEITEM(isize)`; `SendMessageW(hwnd, msg, Option<WPARAM>, Option<LPARAM>)`, `PostMessageW(Option<HWND>, …)`; `BOOL` lives in `windows::core`; `CreateWindowExW` takes `Option<HINSTANCE>`, `Option<HMENU>`.
- No `SS_ICON`/`SS_CENTERIMAGE` constants (literals `0x3`/`0x200`); `SetWindowSubclass`/`DefSubclassProc` are in `Win32::UI::Shell`; `MessageBeep` in `Win32::System::Diagnostics::Debug`; `ReleaseStgMedium` needs `Win32_System_Com_StructuredStorage`.
- `IDataObject::QueryGetData` returns an `HRESULT`: **`S_FALSE` (1) = "format not available" but `.is_ok()` is true** — compare with `S_OK`. (Cost an hour.)
- Registry paths in `w!()` need raw strings (`w!(r"Software\…")`).
- Wide-string statics: keep the `Vec<u16>` alive while the `PCWSTR` is used.

Win32/behaviour:
- The mouse-up of a swallowed right-down must be swallowed too (else the app under the cursor opens its context menu); and while our menu is open a second right click on the edge must close it (toggle) — both were bugs found by the user.
- Layered windows with alpha 1/255 are still hit-testable (alpha 0 is not) — OK for drop strips.
- Dark mode: the themed tab control paints a white strip whatever you do; fix = un-themed + owner-draw + subclass. Popup menus need the undocumented uxtheme ordinals.
- Comctl32 v6 needs the manifest; the manifest is embedded by the linker, not by a resource script.
- Top-level modeless windows need `IsDialogMessage` in the main loop for Tab navigation.
- `TCS_*`, `ES_*`, `BS_*` constants are `i32` newtypes: cast with `as u32` when OR-ing with `WS_*`.

Testing/automation on this machine (Windows 11, 2 monitors: primary 1920×1080 at x=0, second 1920×1200 at x=-1920, PowerShell 7, Python 3.11/3.14 available, Edge installed, no pandoc):
- Scripts run through the assistant's shell: **avoid heredocs containing backslashes or nested here-strings** (escaping got mangled → write scripts with the file-write tool). A PowerShell function named `Cls` is the `Clear-Host` alias. `WindowFromPoint` P/Invoke needs a `POINT` struct (not two ints). Use `-NullString` for null string P/Invoke arguments (`FindWindow(class, $null)` becomes `""`).
- PowerShell is DPI-unaware: UI Automation rectangles vs `SetCursorPos` can disagree if a window was moved/resized; leave Explorer where it opens.
- A .NET `DoDragDrop` harness could **not** drag across processes (not a RunIt-NG problem); a real Explorer drag works. A native Rust drag source with `SHCreateDataObject` offers only the shell IDList format (hence the `IShellItemArray` approach).
- The session scratchpad is not persistent: keep reusable scripts in `tools\`.
- Never write to the user's real `%APPDATA%\RunIt-NG` while testing: use a portable `config.toml` next to a temp copy of the exe (or override the `APPDATA` environment variable for the test process, as done for the migration test).

## 9. Status, known limitations, ideas

Implemented and verified by the author: edge/title/hotkey triggers, menus with icons and groups, set management, ini import (user's real file imported OK),
setup window (all controls rendered; screenshot-verified in light/dark, EN/IT), drag-to-edge add (real Explorer drag), single-instance, autostart code (not exercised: it writes the user's registry), dark menus,
language loading (IT verified by screenshot), config migration from the prototype folder (verified with a fake `APPDATA`).

Not verified / known gaps:
1. **Setup window drop from Explorer** (registered, not confirmed end-to-end). "Add program…" always works.
2. **Autostart toggle** and **tray menu text** were never clicked by an automated test.
3. **ARM64** build untested; **Windows 10** untested (uses only Win10+ APIs).
4. Tray icon is the default application icon; no app icon resource.
5. Menus are native: no custom fonts/colours/background images (legacy `workshop`/`font` options not honoured). `font_face/font_size/left_click_setup` exist in the config but are ignored.
6. Whole-screen mode of the legacy tool is not implemented.
7. Right click on the *very last pixel* of an assigned edge is always swallowed (e.g. a taskbar docked there): use `edge_needs_modifier`.
8. Fixed pixel layout → very long translations are truncated.
9. The first right click on an edge while a *different* app's menu is open follows normal Windows rules.
10. Dark tab strip has light borders (classic un-themed look).

Ideas: dwell/hover trigger, whole-screen mode, drag&drop reordering in the tree, app icon + tray icon, installer/winget manifest, signed binary, per-set hotkeys, menu font/size options via owner-draw, localisation of the docs.

## 10. Working agreements with the user

- Answer in **Italian**, concise, honest about what was and was not verified ("not tested" must be said). The user tests builds themselves and reports back; they care about a **lean** program (no bloat).
- Keep the original behaviour where the legacy tool defined it; the user corrected two wrong assumptions of mine (modifier on edges; see §3) — verify claims against the legacy sources/`exe\` files before stating them.
- Do not modify the user's real config/registry in tests; tell them clearly when something needs their manual check.
- Deliverables live inside `runit-rs\` (code), `runit-rs\Docs\` (documents), optionally `runit-rs\dist\`.
