#![windows_subsystem = "windows"]

mod autostart;
mod config;
mod dropzone;
mod geometry;
mod i18n;
mod import_ini;
mod launch;
mod items;
mod menu;
mod oledrop;
mod setup;
mod theme;

use config::{Config, Item, Modifier, Region, Set};
use i18n::{APP_NAME, tr, trf, wide};
use geometry::Rect;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

const WM_TRIGGER: u32 = WM_APP + 1; // wparam = region index, point in LAST_PT
const WM_TRAY: u32 = WM_APP + 2;
const WM_TRAYMENU_AT_CURSOR: u32 = WM_APP + 3;
const WM_CLOSE_MENU: u32 = WM_APP + 4;
const WM_DRAG_ARM: u32 = WM_APP + 5;
const WM_DROP_ADD: u32 = WM_APP + 6;
const HOTKEY_ID: i32 = 1;
const ID_EDIT: usize = 1;
const ID_SETUP: usize = 4;
const ID_AUTOSTART: usize = 5;
const ID_RELOAD: usize = 2;
const ID_EXIT: usize = 3;
const TRAY_UID: u32 = 1;

// ---------------------------------------------------------------- hook state (hot path)

struct HookState {
    monitors: Vec<Rect>,
    edge: i32,
    modifier: Modifier,
    /// Edges also require the modifier (default: plain right click, as in the original).
    edge_needs_mod: bool,
    /// Some edge is active and drag-to-add is on.
    drop_enabled: bool,
    /// Regions that have a set assigned (indexed like `Region::ALL`).
    active: [bool; 9],
    hwnd: isize,
}

thread_local! {
    static HOOK: RefCell<HookState> = const { RefCell::new(HookState { monitors: Vec::new(), edge: 1, modifier: Modifier::Shift, edge_needs_mod: false, drop_enabled: false, active: [false; 9], hwnd: 0 }) };
    static HOOK_HANDLE: Cell<isize> = const { Cell::new(0) };
    static LAST_PT: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static SWALLOW_UP: Cell<bool> = const { Cell::new(false) };
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    static HOTKEY_REGISTERED: RefCell<String> = const { RefCell::new(String::new()) };
    static APP: RefCell<App> = RefCell::new(App::default());
}

#[derive(Default)]
struct App {
    cfg: Config,
    icons: menu::IconCache,
    taskbar_created: u32,
}

fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn region_index(r: Region) -> usize {
    Region::ALL.iter().position(|&x| x == r).unwrap()
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let pass = || unsafe { CallNextHookEx(None, code, wparam, lparam) };
    if code < 0 {
        return pass();
    }
    let msg = wparam.0 as u32;
    // The button-up of a swallowed click must be swallowed too, even though our menu is already
    // open by then; otherwise the app under the cursor sees it and shows its own context menu.
    if msg == WM_LBUTTONDOWN {
        // a drag may be starting: let the main window decide (cheap: one posted message)
        let (on, hwnd) = HOOK.with(|h| (h.borrow().drop_enabled, h.borrow().hwnd));
        if on && !MENU_OPEN.get() {
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_DRAG_ARM, WPARAM(0), LPARAM(0));
            }
        }
        return pass();
    }
    if msg == WM_RBUTTONUP && SWALLOW_UP.replace(false) {
        return LRESULT(1);
    }
    if msg != WM_RBUTTONDOWN {
        return pass();
    }
    let (shift, ctrl) = (key_down(VK_SHIFT.0 as i32), key_down(VK_CONTROL.0 as i32));
    let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    let (x, y) = (info.pt.x, info.pt.y);

    // Active screen-edge region under the pointer, if any.
    let edge_hit = HOOK.with(|h| {
        let h = h.borrow();
        geometry::region_at(x, y, &h.monitors, h.edge).map(region_index).filter(|&i| h.active[i])
    });

    if MENU_OPEN.get() {
        if shift || ctrl || edge_hit.is_some() {
            // Right click on a trigger edge (or with a modifier) while our menu is open: just
            // close it (toggle) and keep the click from the app underneath, which would
            // otherwise pop up its own context menu.
            let hwnd = HOOK.with(|h| h.borrow().hwnd);
            SWALLOW_UP.set(true);
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE_MENU, WPARAM(0), LPARAM(0));
            }
            return LRESULT(1);
        }
        return pass();
    }

    enum Action {
        Region(usize),
        TrayMenu,
        None,
    }
    let (action, hwnd) = HOOK.with(|h| {
        let h = h.borrow();
        // the configured modifier is held (and not both modifiers)
        let cfg_mod = if h.modifier == Modifier::Shift { shift && !ctrl } else { ctrl && !shift };
        let act = if shift && ctrl {
            Action::TrayMenu // Ctrl+Shift+right click anywhere: setup/exit menu (works with hidden tray)
        } else if let Some(i) = edge_hit.filter(|_| !h.edge_needs_mod || cfg_mod) {
            Action::Region(i) // plain right click on the edge, like the original RUNit
        } else if cfg_mod && h.active[region_index(Region::Caption)] && is_caption(x, y) {
            Action::Region(region_index(Region::Caption))
        } else {
            Action::None
        };
        (act, h.hwnd)
    });
    let (msg, w) = match action {
        Action::None => return pass(),
        Action::Region(i) => (WM_TRIGGER, i),
        Action::TrayMenu => (WM_TRAYMENU_AT_CURSOR, 0),
    };
    LAST_PT.set((x, y));
    SWALLOW_UP.set(true);
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(w), LPARAM(0));
    }
    LRESULT(1) // swallow the click, as the old hook did by zeroing the message
}

/// Is the point on the title bar of a window? Bounded wait so a hung app cannot stall the mouse.
fn is_caption(x: i32, y: i32) -> bool {
    unsafe {
        let w = WindowFromPoint(POINT { x, y });
        if w.0.is_null() {
            return false;
        }
        let mut res = 0usize;
        let lp = ((y as u16 as isize) << 16) | (x as u16 as isize);
        let ok = SendMessageTimeoutW(w, WM_NCHITTEST, WPARAM(0), LPARAM(lp), SMTO_ABORTIFHUNG, 50, Some(&mut res));
        ok.0 != 0 && res == HTCAPTION as usize
    }
}

// ---------------------------------------------------------------- monitors / config glue

unsafe extern "system" fn mon_cb(_: HMONITOR, _: HDC, r: *mut RECT, lp: LPARAM) -> BOOL {
    let v = unsafe { &mut *(lp.0 as *mut Vec<Rect>) };
    let r = unsafe { *r };
    v.push(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom });
    BOOL(1)
}

fn monitors() -> Vec<Rect> {
    let mut v: Vec<Rect> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(mon_cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// (Re)register the global hotkey when the configured string changed. Reports problems once.
fn register_hotkey(hwnd: HWND) {
    let (wanted, nsets) = APP.with(|a| {
        let a = a.borrow();
        (a.cfg.options.hotkey.trim().to_lowercase(), a.cfg.sets.len())
    });
    if wanted == HOTKEY_REGISTERED.with(|h| h.borrow().clone()) {
        return;
    }
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
    }
    HOTKEY_REGISTERED.with(|h| *h.borrow_mut() = wanted.clone());
    if wanted.is_empty() {
        return;
    }
    let Some((mods, vk)) = config::parse_hotkey(&wanted) else {
        msgbox(&trf("Invalid hotkey '{0}' in config.toml.\nUse e.g. \"ctrl+alt+r\" (at least one modifier + one key).", &[&wanted]));
        return;
    };
    let ok = unsafe { RegisterHotKey(Some(hwnd), HOTKEY_ID, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, vk) };
    if ok.is_err() {
        msgbox(&trf("Hotkey '{0}' could not be registered (already used by another program?).", &[&wanted]));
    } else if APP.with(|a| a.borrow().cfg.options.hotkey_set) >= nsets {
        msgbox(&tr("hotkey_set refers to a set that does not exist; the hotkey will do nothing."));
    }
}

fn refresh_hook_state(hwnd: HWND) {
    register_hotkey(hwnd);
    let mons = monitors();
    APP.with(|a| {
        let a = a.borrow();
        HOOK.with(|h| {
            let mut h = h.borrow_mut();
            h.monitors = mons;
            h.edge = a.cfg.options.edge_px;
            h.modifier = a.cfg.options.modifier;
            h.edge_needs_mod = a.cfg.options.edge_needs_modifier;
            h.hwnd = hwnd.0 as isize;
            for (i, r) in Region::ALL.iter().enumerate() {
                h.active[i] = a.cfg.set_for(*r).is_some();
            }
            h.drop_enabled = a.cfg.options.drop_to_add && (0..8).any(|i| h.active[i]);
        });
    });
}

fn default_config() -> Config {
    let prog = |t: &str, p: &str| Item::Program {
        title: t.into(),
        path: p.into(),
        args: String::new(),
        work_dir: String::new(),
        show: config::ShowMode::Normal,
        icon: String::new(),
        icon_index: 0,
        window: None,
    };
    let mut c = Config::default();
    c.sets.push(Set {
        name: "main".into(),
        items: vec![prog("Notepad", "notepad.exe"), prog("Calculator", "calc.exe"), Item::Separator, prog("Explorer", "explorer.exe")],
    });
    for r in [Region::LeftTop, Region::LeftBottom, Region::RightTop, Region::RightBottom] {
        c.assign(r, 0);
    }
    c
}

/// Load config.toml; on first run import a legacy ini (`--import file` or `runit.ini` next to the exe).
fn msgbox(text: &str) {
    i18n::message_box(None, text, MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
}

fn load_or_init(import: Option<PathBuf>) -> Config {
    let path = config::config_path();
    if let Some(ini) = import {
        match import_ini::import(&ini) {
            Ok(cfg) => match cfg.save(&path) {
                Ok(()) => {
                    let n: usize = cfg.sets.iter().map(|s| s.items.len()).sum();
                    let warn = if cfg.regions.is_empty() {
                        tr("\n\nWARNING: no screen edge is assigned to a set ([regions] missing in this file). Import the MAIN ini (the one the old RUNit was started with), otherwise no menu will appear.")
                    } else {
                        String::new()
                    };
                    msgbox(&trf(
                        "Imported {0} set(s), {1} top-level entries, {2} edge assignment(s) from\n{3}\n\nSaved to {4}{5}",
                        &[&cfg.sets.len().to_string(), &n.to_string(), &cfg.regions.len().to_string(), &ini.display().to_string(), &path.display().to_string(), &warn],
                    ));
                    return cfg;
                }
                Err(e) => msgbox(&trf("Import parsed, but saving {0} failed: {1}", &[&path.display().to_string(), &e.to_string()])),
            },
            Err(e) => msgbox(&trf("Import failed: {0}", &[&e])),
        }
    }
    match Config::load(&path) {
        Ok(c) => c,
        Err(_) => {
            // migrate the config of the earlier prototype (%APPDATA%\RUNit) if there is one
            if let Some(old) = config::legacy_config_path() {
                if let Ok(c) = Config::load(&old) {
                    let _ = c.save(&path);
                    return c;
                }
            }
            let legacy = std::env::current_exe().ok().map(|e| e.with_file_name("runit.ini")).filter(|p| p.exists());
            let cfg = legacy.and_then(|p| import_ini::import(&p).ok()).unwrap_or_else(default_config);
            let _ = cfg.save(&path);
            cfg
        }
    }
}

pub(crate) fn reload(hwnd: HWND) {
    if let Ok(cfg) = Config::load(&config::config_path()) {
        theme::apply_menu_mode(cfg.options.theme);
        i18n::set_language(&cfg.options.language);
        APP.with(|a| {
            let mut a = a.borrow_mut();
            a.icons.clear();
            a.cfg = cfg;
        });
        refresh_hook_state(hwnd);
        add_tray(hwnd);
    } else {
        i18n::message_box(Some(hwnd), &tr("config.toml could not be parsed; keeping the previous configuration."), MB_OK | MB_ICONWARNING);
    }
}

// ---------------------------------------------------------------- tray

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
        ..Default::default()
    };
    for (i, c) in APP_NAME.encode_utf16().enumerate() {
        nid.szTip[i] = c;
    }
    nid
}

fn add_tray(hwnd: HWND) {
    let hide = APP.with(|a| a.borrow().cfg.options.hide_tray);
    unsafe {
        let nid = tray_data(hwnd);
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if !hide {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(fg, None));
        let attach = other != 0 && other != me;
        if attach {
            let _ = AttachThreadInput(other, me, true);
        }
        let _ = SetForegroundWindow(hwnd);
        if attach {
            let _ = AttachThreadInput(other, me, false);
        }
    }
}

/// Called by a drop strip: ask the main window to process the pending dropped files.
pub(crate) fn notify_drop() {
    let hwnd = HOOK.with(|h| h.borrow().hwnd);
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_DROP_ADD, WPARAM(0), LPARAM(0));
    }
}

/// Strip rectangles (and region indices) for every active screen edge.
fn drop_targets() -> Vec<(Rect, usize)> {
    let mons = monitors();
    APP.with(|a| {
        let a = a.borrow();
        let t = a.cfg.options.edge_px.max(dropzone::STRIP_PX);
        let mut v = Vec::new();
        for m in &mons {
            for (i, r) in Region::ALL.iter().enumerate() {
                if a.cfg.set_for(*r).is_some() {
                    if let Some(rc) = geometry::region_rect(*r, m, t) {
                        v.push((rc, i));
                    }
                }
            }
        }
        v
    })
}

/// Append dropped files to the set of the edge they were dropped on, then save.
fn add_dropped(hwnd: HWND, region_idx: usize, files: Vec<String>) {
    if setup::is_open() {
        msgbox(&tr("Close the setup window first: files cannot be added while it is open."));
        return;
    }
    let region = Region::ALL[region_idx];
    let (added, saved) = APP.with(|a| {
        let mut a = a.borrow_mut();
        let Some(si) = a.cfg.assigned(region) else { return (0, Ok(())) };
        let mut n = 0;
        for f in files {
            let dup = a.cfg.sets[si].items.iter().any(|i| matches!(i, Item::Program { path, .. } if path.eq_ignore_ascii_case(&f)));
            if !dup {
                a.cfg.sets[si].items.push(setup::program(&f));
                n += 1;
            }
        }
        let r = if n > 0 { a.cfg.save(&config::config_path()) } else { Ok(()) };
        (n, r)
    });
    match saved {
        Err(e) => msgbox(&trf("Files were added but the configuration could not be saved:\n{0}", &[&e.to_string()])),
        Ok(()) if added > 0 => unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_OK);
            let _ = hwnd;
        },
        Ok(()) => {}
    }
}

fn open_setup(hwnd: HWND) {
    let cfg = APP.with(|a| a.borrow().cfg.clone());
    setup::open(hwnd, if cfg.sets.is_empty() { default_config() } else { cfg });
}

fn tray_menu(hwnd: HWND, pt: POINT) {
    unsafe {
        let m = CreatePopupMenu().unwrap_or_default();
        let add = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
            let t = wide(text);
            let _ = AppendMenuW(m, flags, id, PCWSTR(t.as_ptr()));
        };
        add(MF_STRING, ID_SETUP, &tr("Settings…"));
        add(MF_STRING, ID_EDIT, &tr("Open config.toml"));
        add(MF_STRING, ID_RELOAD, &tr("Reload configuration"));
        let on = autostart::is_enabled();
        add(if on { MF_STRING | MF_CHECKED } else { MF_STRING }, ID_AUTOSTART, &tr("Start with Windows"));
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, ID_EXIT, &trf("Exit {0}", &[APP_NAME]));
        force_foreground(hwnd);
        MENU_OPEN.set(true);
        let cmd = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, pt.x, pt.y, hwnd, None).0 as usize;
        MENU_OPEN.set(false);
        let _ = DestroyMenu(m);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        match cmd {
            ID_SETUP => open_setup(hwnd),
            ID_EDIT => launch::open_path(&config::config_path().to_string_lossy()),
            ID_RELOAD => reload(hwnd),
            ID_AUTOSTART => {
                if !autostart::set(!autostart::is_enabled()) {
                    msgbox(&tr("Could not change the autostart setting."));
                }
            }
            ID_EXIT => PostQuitMessage(0),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- trigger -> menu

/// Show the menu of a hot region, or (`region == None`) of the hotkey set at the cursor.
fn on_trigger(hwnd: HWND, region: Option<Region>) {
    let (x, y) = LAST_PT.get();
    // Gather everything from APP first; never hold the borrow across the modal menu loop.
    let (set, corners, large, icons_on, single, setup_entry) = APP.with(|a| {
        let a = a.borrow();
        let o = &a.cfg.options;
        let set = match region {
            Some(r) => a.cfg.set_for(r).cloned(),
            None => a.cfg.sets.get(o.hotkey_set).cloned(),
        };
        (set, o.popup_in_corners, o.large_icons, o.show_icons, o.single_item_run && o.setup_entry == config::SetupEntry::Hidden, o.setup_entry)
    });
    let Some(set) = set else { return };
    if set.items.is_empty() {
        open_setup(hwnd);
        return;
    }
    if single {
        if let [it @ Item::Program { .. }] = set.items.as_slice() {
            launch::run(it);
            return;
        }
    }

    let mons = monitors();
    let mon = mons.iter().find(|m| m.contains(x, y)).copied().or(mons.first().copied());
    let (mut pt, mut ha, mut va) = (POINT { x, y }, menu::HAlign::Left, menu::VAlign::Top);
    if let (true, Some(region), Some(m)) = (corners, region, mon) {
        {
            use Region::*;
            let (right, bottom) = match region {
                LeftTop | TopLeft => (false, false),
                LeftBottom | BottomLeft => (false, true),
                RightTop | TopRight => (true, false),
                RightBottom | BottomRight => (true, true),
                Caption => (false, false),
            };
            if region != Caption {
                pt = POINT { x: if right { m.right } else { m.left }, y: if bottom { m.bottom } else { m.top } };
                ha = if right { menu::HAlign::Right } else { menu::HAlign::Left };
                va = if bottom { menu::VAlign::Bottom } else { menu::VAlign::Top };
            }
        }
    } else if let (Some(m), true) = (mon, region.is_some()) {
        // the click is on the very edge: align the menu to the side that has room
        if x > (m.left + m.right) / 2 {
            ha = menu::HAlign::Right;
        }
        if y > (m.top + m.bottom) / 2 {
            va = menu::VAlign::Bottom;
        }
    }

    let built = APP.with(|a| {
        let mut a = a.borrow_mut();
        menu::build(&set, if icons_on { Some(&mut a.icons) } else { None }, large, setup_entry)
    });
    force_foreground(hwnd);
    MENU_OPEN.set(true);
    let chosen = menu::track(built, hwnd, pt, ha, va);
    MENU_OPEN.set(false);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
    match chosen {
        Some(menu::Choice::Run(it)) => launch::run(&it),
        Some(menu::Choice::Setup) => open_setup(hwnd),
        None => {}
    }
}

// ---------------------------------------------------------------- window procedure

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRIGGER => {
            on_trigger(hwnd, Some(Region::ALL[wp.0]));
            LRESULT(0)
        }
        WM_HOTKEY => {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            LAST_PT.set((p.x, p.y));
            if !MENU_OPEN.get() {
                on_trigger(hwnd, None);
            }
            LRESULT(0)
        }
        WM_DRAG_ARM => {
            dropzone::arm(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == dropzone::TIMER_ID => {
            dropzone::on_timer(hwnd, drop_targets);
            LRESULT(0)
        }
        WM_DROP_ADD => {
            for (region, files) in dropzone::take_pending() {
                add_dropped(hwnd, region, files);
            }
            LRESULT(0)
        }
        WM_CLOSE_MENU => {
            unsafe {
                let _ = EndMenu();
            }
            LRESULT(0)
        }
        WM_TRAYMENU_AT_CURSOR => {
            let (x, y) = LAST_PT.get();
            tray_menu(hwnd, POINT { x, y });
            LRESULT(0)
        }
        WM_TRAY => {
            match (lp.0 & 0xffff) as u32 {
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    let mut p = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut p);
                    }
                    tray_menu(hwnd, p);
                }
                WM_LBUTTONUP => open_setup(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            refresh_hook_state(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => {
            let tb = APP.with(|a| a.borrow().taskbar_created);
            if tb != 0 && msg == tb {
                add_tray(hwnd); // Explorer restarted
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
    }
}

fn main() {
    unsafe {
        // single instance
        let args: Vec<String> = std::env::args().collect();
        i18n::set_language("auto");
        if let Some(i) = args.iter().position(|a| a == "--export-lang") {
            // write the English template for translators: --export-lang [file]
            let path = args.get(i + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("en.toml"));
            match std::fs::write(&path, i18n::template()) {
                Ok(()) => msgbox(&trf("Translation template written to\n{0}", &[&path.display().to_string()])),
                Err(e) => msgbox(&trf("Could not write {0}: {1}", &[&path.display().to_string(), &e.to_string()])),
            }
            return;
        }
        let import = args.iter().position(|a| a == "--import").and_then(|i| args.get(i + 1)).map(PathBuf::from);
        let _m = CreateMutexW(None, true, w!("Local\\RunIt-NG-single-instance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Another instance owns the config: an import still works, it just needs a reload.
            match import {
                Some(ini) => match import_ini::import(&ini).map(|c| c.save(&config::config_path())) {
                    Ok(Ok(())) => msgbox(&trf("Imported. {0} is already running: choose 'Reload configuration' from its tray menu (Ctrl+Shift+right click).", &[APP_NAME])),
                    Ok(Err(e)) => msgbox(&trf("Saving failed: {0}", &[&e.to_string()])),
                    Err(e) => msgbox(&trf("Import failed: {0}", &[&e])),
                },
                None => msgbox(&trf("{0} is already running.", &[APP_NAME])),
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        oledrop::init();
        let cfg = load_or_init(import);
        theme::apply_menu_mode(cfg.options.theme);
        i18n::set_language(&cfg.options.language);
        APP.with(|a| {
            let mut a = a.borrow_mut();
            a.cfg = cfg;
            a.taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        });

        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("RunItNGMain");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("RunIt-NG"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst.into()), None)
            .expect("window");

        refresh_hook_state(hwnd);
        add_tray(hwnd);
        match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(hinst.into()), 0) {
            Ok(h) => HOOK_HANDLE.set(h.0 as isize),
            Err(_) => {
                i18n::message_box(None, &tr("Could not install the mouse hook."), MB_OK | MB_ICONERROR);
                return;
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if setup::is_dialog_message(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let h = HOOK_HANDLE.get();
        if h != 0 {
            let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
        APP.with(|a| a.borrow_mut().icons.clear());
    }
}
