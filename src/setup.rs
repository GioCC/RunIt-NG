//! Setup window: edit sets, the item tree, trigger regions and options. Plain Win32 controls
//! created in code (no resource file); Common Controls v6 / DPI come from the manifest.

use crate::config::{Config, Item, Modifier, Region, Set, SetupEntry, ShowMode, Theme};
use crate::i18n::{APP_NAME, message_box, tr, trf};
use crate::items::{self, Path};
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, CreateFontIndirectW, CreateSolidBrush, DeleteObject, FillRect, GetMonitorInfoW, HBRUSH, HDC, HFONT, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT, DrawTextW, DT_CENTER, DT_VCENTER, DT_SINGLELINE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, SystemParametersInfoForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, PWSTR, w};

// ---- control ids
const ID_TAB: i32 = 100;
const ID_SETCOMBO: i32 = 101;
const ID_SETNAME: i32 = 102;
const ID_NEWSET: i32 = 103;
const ID_DELSET: i32 = 104;
const ID_TREE: i32 = 105;
const ID_ADDPROG: i32 = 106;
const ID_ADDGROUP: i32 = 107;
const ID_ADDSEP: i32 = 108;
const ID_UP: i32 = 109;
const ID_DOWN: i32 = 110;
const ID_IN: i32 = 111;
const ID_OUT: i32 = 112;
const ID_REMOVE: i32 = 113;
const E_TITLE: i32 = 120;
const E_PATH: i32 = 121;
const B_PATH: i32 = 122;
const E_ARGS: i32 = 123;
const E_DIR: i32 = 124;
const C_SHOW: i32 = 125;
const E_ICON: i32 = 126;
const B_ICON: i32 = 127;
const E_IDX: i32 = 128;
const K_WIN: i32 = 129;
const E_WIN: i32 = 130; // 130..=133: x, y, width, height
const K_ICONS: i32 = 140;
const K_LARGE: i32 = 141;
const K_HIDETRAY: i32 = 142;
const K_SINGLE: i32 = 143;
const K_CORNERS: i32 = 144;
const C_MOD: i32 = 145;
const E_EDGE: i32 = 146;
const E_HOTKEY: i32 = 147;
const C_HKSET: i32 = 148;
const C_SETUPENTRY: i32 = 149;
const K_EDGEMOD: i32 = 151;
const K_DROP: i32 = 152;
const C_THEME: i32 = 153;
const K_AUTOSTART: i32 = 154;
const C_LANG: i32 = 155;
const ID_PREVIEW: i32 = 150;
const R_BASE: i32 = 160; // 160..=168, one per Region::ALL
const ID_SAVE: i32 = 200;
const WM_FILES_DROPPED: u32 = WM_APP + 7;

/// Region labels in `Region::ALL` order.
fn region_labels() -> Vec<String> {
    vec![
        tr("Left edge, top half"),
        tr("Left edge, bottom half"),
        tr("Top edge, left half"),
        tr("Top edge, right half"),
        tr("Right edge, top half"),
        tr("Right edge, bottom half"),
        tr("Bottom edge, left half"),
        tr("Bottom edge, right half"),
        tr("Title bar (+ modifier)"),
    ]
}

struct St {
    cfg: Config,
    cur: usize,
    paths: Vec<Path>,
    main: HWND,
    font: HFONT,
    pages: [Vec<HWND>; 2],
    /// Icon currently shown in the preview box (owned; destroyed when replaced).
    preview: HICON,
}

const DK_BG: u32 = 0x0020_2020;
const DK_EDIT: u32 = 0x002D_2D2D;
const DK_TEXT: u32 = 0x00F0_F0F0;

thread_local! {
    static DARK: Cell<bool> = const { Cell::new(false) };
    /// (background brush, edit brush) while the dark theme is active.
    static BRUSHES: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    /// Files dropped on the setup window, waiting for the UI handler.
    static DROPPED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SETUP: RefCell<Option<St>> = const { RefCell::new(None) };
    static SETUP_HWND: Cell<isize> = const { Cell::new(0) };
    /// Set while a handler runs: notifications caused by our own control updates are ignored.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn with<R>(f: impl FnOnce(&mut St) -> R) -> Option<R> {
    SETUP.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------- small control helpers

fn dlg(h: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(Some(h), id).unwrap_or_default() }
}

fn send(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe { SendMessageW(h, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0 }
}

fn get_text(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h);
        if n <= 0 {
            return String::new();
        }
        let mut b = vec![0u16; n as usize + 1];
        let n = GetWindowTextW(h, &mut b);
        String::from_utf16_lossy(&b[..n.max(0) as usize])
    }
}

fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    unsafe {
        let _ = SetWindowTextW(h, PCWSTR(w.as_ptr()));
    }
}

fn is_checked(h: HWND) -> bool {
    send(h, BM_GETCHECK, 0, 0) == BST_CHECKED.0 as isize
}

fn set_checked(h: HWND, on: bool) {
    send(h, BM_SETCHECK, if on { BST_CHECKED.0 as usize } else { 0 }, 0);
}

fn enable(h: HWND, on: bool) {
    unsafe {
        let _ = EnableWindow(h, on);
    }
}

fn combo_fill(h: HWND, items: &[String], sel: usize) {
    send(h, CB_RESETCONTENT, 0, 0);
    for s in items {
        let w = wide(s);
        send(h, CB_ADDSTRING, 0, w.as_ptr() as isize);
    }
    send(h, CB_SETCURSEL, sel, 0);
}

fn combo_sel(h: HWND) -> Option<usize> {
    let r = send(h, CB_GETCURSEL, 0, 0);
    (r >= 0).then_some(r as usize)
}

fn num(h: HWND) -> i32 {
    get_text(h).trim().parse().unwrap_or(0)
}

struct Mk {
    parent: HWND,
    font: HFONT,
    dpi: i32,
    inst: HINSTANCE,
}

impl Mk {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    #[allow(clippy::too_many_arguments)]
    fn ctl(&self, class: PCWSTR, text: &str, style: u32, ex: u32, id: i32, x: i32, y: i32, wd: i32, ht: i32) -> HWND {
        let t = wide(text);
        let h = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(ex),
                class,
                PCWSTR(t.as_ptr()),
                WINDOW_STYLE(style | WS_CHILD.0 | WS_VISIBLE.0),
                self.s(x),
                self.s(y),
                self.s(wd),
                self.s(ht),
                Some(self.parent),
                Some(HMENU(id as isize as *mut _)),
                Some(self.inst),
                None,
            )
        }
        .unwrap_or_default();
        send(h, WM_SETFONT, self.font.0 as usize, 1);
        h
    }
    fn label(&self, text: &str, x: i32, y: i32, wd: i32) -> HWND {
        self.ctl(w!("STATIC"), text, 0, 0, -1, x, y, wd, 18)
    }
    fn edit(&self, id: i32, x: i32, y: i32, wd: i32) -> HWND {
        self.ctl(w!("EDIT"), "", ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, WS_EX_CLIENTEDGE.0, id, x, y, wd, 24)
    }
    fn button(&self, id: i32, text: &str, x: i32, y: i32, wd: i32) -> HWND {
        self.ctl(w!("BUTTON"), text, BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 0, id, x, y, wd, 26)
    }
    fn check(&self, id: i32, text: &str, x: i32, y: i32, wd: i32) -> HWND {
        self.ctl(w!("BUTTON"), text, BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 0, id, x, y, wd, 22)
    }
    fn combo(&self, id: i32, x: i32, y: i32, wd: i32) -> HWND {
        self.ctl(w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0 | WS_TABSTOP.0, 0, id, x, y, wd, 220)
    }
    fn group(&self, text: &str, x: i32, y: i32, wd: i32, ht: i32) -> HWND {
        self.ctl(w!("BUTTON"), text, BS_GROUPBOX as u32, 0, -1, x, y, wd, ht)
    }
}

fn browse(owner: HWND, filter: &str) -> Option<String> {
    let mut file = [0u16; 1024];
    let f: Vec<u16> = filter.encode_utf16().chain([0, 0]).collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(f.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut ofn) }.as_bool().then(|| {
        let n = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        String::from_utf16_lossy(&file[..n])
    })
}

fn filter_programs() -> String {
    format!("{}\0*.exe;*.lnk;*.bat;*.cmd;*.msc;*.cpl\0{}\0*.*\0", tr("Programs and documents"), tr("All files"))
}

fn filter_icons() -> String {
    format!("{}\0*.ico;*.exe;*.dll;*.icl\0{}\0*.*\0", tr("Icon sources"), tr("All files"))
}

// ---------------------------------------------------------------- model <-> controls

fn item_label(it: &Item) -> String {
    match it {
        Item::Program { title, .. } | Item::Group { title, .. } => title.clone(),
        Item::Separator => format!("\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500} {} \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}", tr("separator")),
    }
}

pub(crate) fn program(path: &str) -> Item {
    let title = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    Item::Program {
        title,
        path: path.into(),
        args: String::new(),
        work_dir: String::new(),
        show: ShowMode::Normal,
        icon: String::new(),
        icon_index: 0,
        window: None,
    }
}

fn tree_add(tree: HWND, parent: HTREEITEM, list: &[Item], prefix: &mut Path, paths: &mut Vec<Path>, want: Option<&[usize]>, found: &mut Option<HTREEITEM>) {
    for (i, it) in list.iter().enumerate() {
        prefix.push(i);
        let text = wide(&item_label(it));
        let mut tvi: TVINSERTSTRUCTW = unsafe { std::mem::zeroed() };
        tvi.hParent = parent;
        tvi.hInsertAfter = TVI_LAST;
        tvi.Anonymous.item = TVITEMW {
            mask: TVIF_TEXT | TVIF_PARAM,
            pszText: PWSTR(text.as_ptr() as *mut u16),
            lParam: LPARAM(paths.len() as isize),
            ..Default::default()
        };
        paths.push(prefix.clone());
        let hi = HTREEITEM(send(tree, TVM_INSERTITEMW, 0, &tvi as *const _ as isize));
        if want == Some(prefix.as_slice()) {
            *found = Some(hi);
        }
        if let Item::Group { items, .. } = it {
            tree_add(tree, hi, items, prefix, paths, want, found);
            send(tree, TVM_EXPAND, TVE_EXPAND.0 as usize, hi.0 as isize);
        }
        prefix.pop();
    }
}

fn refresh_tree(st: &mut St, h: HWND, select: Option<Path>) {
    let tree = dlg(h, ID_TREE);
    send(tree, WM_SETREDRAW, 0, 0);
    send(tree, TVM_DELETEITEM, 0, TVI_ROOT.0 as isize);
    st.paths.clear();
    let mut found = None;
    let items = st.cfg.sets[st.cur].items.clone();
    tree_add(tree, TVI_ROOT, &items, &mut Vec::new(), &mut st.paths, select.as_deref(), &mut found);
    send(tree, WM_SETREDRAW, 1, 0);
    if let Some(hi) = found {
        send(tree, TVM_SELECTITEM, TVGN_CARET as usize, hi.0 as isize);
    }
    load_fields(st, h);
}

fn sel_path(st: &St, h: HWND) -> Option<Path> {
    let tree = dlg(h, ID_TREE);
    let hi = send(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
    if hi == 0 {
        return None;
    }
    let mut tv = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(hi), ..Default::default() };
    send(tree, TVM_GETITEMW, 0, &mut tv as *mut _ as isize);
    st.paths.get(tv.lParam.0 as usize).cloned()
}

fn set_names(st: &St) -> Vec<String> {
    st.cfg.sets.iter().map(|s| s.name.clone()).collect()
}

/// Rebuild everything that lists sets (set combo, hotkey set combo, region combos).
fn refresh_sets(st: &St, h: HWND, update_name_edit: bool) {
    let names = set_names(st);
    combo_fill(dlg(h, ID_SETCOMBO), &names, st.cur);
    if update_name_edit {
        set_text(dlg(h, ID_SETNAME), &st.cfg.sets[st.cur].name);
    }
    combo_fill(dlg(h, C_HKSET), &names, st.cfg.options.hotkey_set.min(names.len().saturating_sub(1)));
    let mut with_none = vec![tr("(none)")];
    with_none.extend(names);
    for (i, r) in Region::ALL.iter().enumerate() {
        combo_fill(dlg(h, R_BASE + i as i32), &with_none, st.cfg.assigned(*r).map(|s| s + 1).unwrap_or(0));
    }
}

/// Show the icon the selected entry gets in menus (same lookup as the menu code).
fn update_preview(st: &mut St, item: Option<&Item>, h: HWND) {
    let new = item.and_then(|it| crate::menu::item_icon(it, true)).unwrap_or_default();
    send(dlg(h, ID_PREVIEW), STM_SETICON, new.0 as usize, 0);
    if !st.preview.is_invalid() {
        unsafe {
            let _ = DestroyIcon(st.preview);
        }
    }
    st.preview = new;
}

fn load_fields(st: &mut St, h: HWND) {
    let sel = sel_path(st, h);
    let item = sel.as_deref().and_then(|p| items::get(&st.cfg.sets[st.cur].items, p));
    let (prog, grp) = (matches!(item, Some(Item::Program { .. })), matches!(item, Some(Item::Group { .. })));
    for id in [E_PATH, B_PATH, E_ARGS, E_DIR, C_SHOW, E_ICON, B_ICON, E_IDX, K_WIN] {
        enable(dlg(h, id), prog);
    }
    enable(dlg(h, E_TITLE), prog || grp);
    for (id, on) in [(ID_UP, item.is_some()), (ID_DOWN, item.is_some()), (ID_IN, item.is_some()), (ID_OUT, item.is_some()), (ID_REMOVE, item.is_some())] {
        enable(dlg(h, id), on);
    }
    let show_names = [tr("Normal"), tr("Minimized"), tr("Maximized")];
    match item {
        Some(Item::Program { title, path, args, work_dir, show, icon, icon_index, window }) => {
            set_text(dlg(h, E_TITLE), title);
            set_text(dlg(h, E_PATH), path);
            set_text(dlg(h, E_ARGS), args);
            set_text(dlg(h, E_DIR), work_dir);
            combo_fill(dlg(h, C_SHOW), &show_names, *show as usize);
            set_text(dlg(h, E_ICON), icon);
            set_text(dlg(h, E_IDX), &icon_index.to_string());
            set_checked(dlg(h, K_WIN), window.is_some());
            let w = window.unwrap_or([0; 4]);
            for (i, v) in w.iter().enumerate() {
                set_text(dlg(h, E_WIN + i as i32), &v.to_string());
            }
        }
        other => {
            set_text(dlg(h, E_TITLE), if let Some(Item::Group { title, .. }) = other { title } else { "" });
            for id in [E_PATH, E_ARGS, E_DIR, E_ICON, E_IDX] {
                set_text(dlg(h, id), "");
            }
            combo_fill(dlg(h, C_SHOW), &show_names, 0);
            set_checked(dlg(h, K_WIN), false);
            for i in 0..4 {
                set_text(dlg(h, E_WIN + i), "");
            }
        }
    }
    let win_on = prog && is_checked(dlg(h, K_WIN));
    for i in 0..4 {
        enable(dlg(h, E_WIN + i), win_on);
    }
    let item = item.cloned();
    update_preview(st, item.as_ref(), h);
}

fn sync_entry(st: &mut St, h: HWND, icon_changed: bool) {
    let Some(path) = sel_path(st, h) else { return };
    let cur = st.cur;
    let (title, p, a, d) = (get_text(dlg(h, E_TITLE)), get_text(dlg(h, E_PATH)), get_text(dlg(h, E_ARGS)), get_text(dlg(h, E_DIR)));
    let (ic, idx) = (get_text(dlg(h, E_ICON)), num(dlg(h, E_IDX)));
    let show = match combo_sel(dlg(h, C_SHOW)) {
        Some(1) => ShowMode::Minimized,
        Some(2) => ShowMode::Maximized,
        _ => ShowMode::Normal,
    };
    let win_on = is_checked(dlg(h, K_WIN));
    let win = [num(dlg(h, E_WIN)), num(dlg(h, E_WIN + 1)), num(dlg(h, E_WIN + 2)), num(dlg(h, E_WIN + 3))];
    let label;
    match items::get_mut(&mut st.cfg.sets[cur].items, &path) {
        Some(Item::Group { title: t, .. }) => {
            *t = title.clone();
            label = Some(title);
        }
        Some(Item::Program { title: t, path: pp, args, work_dir, show: s, icon, icon_index, window }) => {
            *t = title.clone();
            *pp = p;
            *args = a;
            *work_dir = d;
            *s = show;
            *icon = ic;
            *icon_index = idx;
            *window = win_on.then_some(win);
            label = Some(title);
        }
        _ => label = None,
    }
    for i in 0..4 {
        enable(dlg(h, E_WIN + i), win_on);
    }
    if icon_changed {
        let item = items::get(&st.cfg.sets[cur].items, &path).cloned();
        update_preview(st, item.as_ref(), h);
    }
    if let Some(l) = label {
        let tree = dlg(h, ID_TREE);
        let hi = send(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
        if hi != 0 {
            let w = wide(&l);
            let tv = TVITEMW { mask: TVIF_TEXT, hItem: HTREEITEM(hi), pszText: PWSTR(w.as_ptr() as *mut u16), ..Default::default() };
            send(tree, TVM_SETITEMW, 0, &tv as *const _ as isize);
        }
    }
}

/// (code, display name): "auto", "en", then every installed translation.
fn lang_choices() -> Vec<(String, String)> {
    let mut v = vec![("auto".to_string(), tr("Follow Windows")), ("en".to_string(), "English".to_string())];
    v.extend(crate::i18n::available());
    v
}

fn load_options(st: &St, h: HWND) {
    let o = &st.cfg.options;
    set_checked(dlg(h, K_ICONS), o.show_icons);
    set_checked(dlg(h, K_LARGE), o.large_icons);
    set_checked(dlg(h, K_HIDETRAY), o.hide_tray);
    set_checked(dlg(h, K_SINGLE), o.single_item_run);
    set_checked(dlg(h, K_CORNERS), o.popup_in_corners);
    set_checked(dlg(h, K_EDGEMOD), o.edge_needs_modifier);
    set_checked(dlg(h, K_DROP), o.drop_to_add);
    combo_fill(dlg(h, C_MOD), &[tr("Shift"), tr("Ctrl")], if o.modifier == Modifier::Ctrl { 1 } else { 0 });
    set_text(dlg(h, E_EDGE), &o.edge_px.to_string());
    set_text(dlg(h, E_HOTKEY), &o.hotkey);
    let sel = match o.setup_entry {
        SetupEntry::Hidden => 0,
        SetupEntry::First => 1,
        SetupEntry::Last => 2,
    };
    let th = match o.theme {
        Theme::Auto => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    };
    combo_fill(dlg(h, C_THEME), &[tr("Follow Windows"), tr("Light"), tr("Dark")], th);
    set_checked(dlg(h, K_AUTOSTART), crate::autostart::is_enabled());
    let langs = lang_choices();
    let names: Vec<String> = langs.iter().map(|(_, n)| n.clone()).collect();
    let cur = langs.iter().position(|(c, _)| c.eq_ignore_ascii_case(&o.language)).unwrap_or(0);
    combo_fill(dlg(h, C_LANG), &names, cur);
    combo_fill(dlg(h, C_SETUPENTRY), &[tr("Hidden"), tr("At the top"), tr("At the bottom")], sel);
}

fn sync_options(st: &mut St, h: HWND) {
    let o = &mut st.cfg.options;
    o.show_icons = is_checked(dlg(h, K_ICONS));
    o.large_icons = is_checked(dlg(h, K_LARGE));
    o.hide_tray = is_checked(dlg(h, K_HIDETRAY));
    o.single_item_run = is_checked(dlg(h, K_SINGLE));
    o.popup_in_corners = is_checked(dlg(h, K_CORNERS));
    o.edge_needs_modifier = is_checked(dlg(h, K_EDGEMOD));
    o.drop_to_add = is_checked(dlg(h, K_DROP));
    o.modifier = if combo_sel(dlg(h, C_MOD)) == Some(1) { Modifier::Ctrl } else { Modifier::Shift };
    o.edge_px = num(dlg(h, E_EDGE)).clamp(1, 50);
    o.hotkey = get_text(dlg(h, E_HOTKEY)).trim().to_string();
    o.hotkey_set = combo_sel(dlg(h, C_HKSET)).unwrap_or(0);
    o.theme = match combo_sel(dlg(h, C_THEME)) {
        Some(1) => Theme::Light,
        Some(2) => Theme::Dark,
        _ => Theme::Auto,
    };
    if let Some(i) = combo_sel(dlg(h, C_LANG)) {
        if let Some((code, _)) = lang_choices().get(i) {
            o.language = code.clone();
        }
    }
    o.setup_entry = match combo_sel(dlg(h, C_SETUPENTRY)) {
        Some(1) => SetupEntry::First,
        Some(2) => SetupEntry::Last,
        _ => SetupEntry::Hidden,
    };
}

fn sync_region(st: &mut St, h: HWND, idx: usize) {
    let r = Region::ALL[idx];
    match combo_sel(dlg(h, R_BASE + idx as i32)) {
        Some(n) if n > 0 => st.cfg.assign(r, n - 1),
        _ => st.cfg.unassign(r),
    }
}

fn show_page(st: &St, page: usize) {
    for (i, ctrls) in st.pages.iter().enumerate() {
        for c in ctrls {
            unsafe {
                let _ = ShowWindow(*c, if i == page { SW_SHOW } else { SW_HIDE });
            }
        }
    }
}

// ---------------------------------------------------------------- commands

enum After {
    Nothing,
    Close,
    Saved(HWND),
}

fn insert_item(st: &mut St, h: HWND, item: Item) {
    let sel = sel_path(st, h);
    let cur = st.cur;
    let np = items::insert(&mut st.cfg.sets[cur].items, sel.as_deref(), item);
    refresh_tree(st, h, Some(np));
}

fn edit_tree(st: &mut St, h: HWND, f: impl FnOnce(&mut Vec<Item>, &[usize]) -> Option<Path>) {
    let Some(p) = sel_path(st, h) else { return };
    let cur = st.cur;
    if let Some(np) = f(&mut st.cfg.sets[cur].items, &p) {
        refresh_tree(st, h, Some(np));
    }
}

fn command(h: HWND, id: i32, code: u32) -> After {
    with(|st| {
        let edit_changed = code == EN_CHANGE;
        let clicked = code == BN_CLICKED;
        let sel_changed = code == CBN_SELCHANGE;
        match id {
            ID_SETCOMBO if sel_changed => {
                if let Some(i) = combo_sel(dlg(h, ID_SETCOMBO)).filter(|&i| i < st.cfg.sets.len()) {
                    st.cur = i;
                    set_text(dlg(h, ID_SETNAME), &st.cfg.sets[i].name);
                    refresh_tree(st, h, None);
                }
            }
            ID_SETNAME if edit_changed => {
                let cur = st.cur;
                st.cfg.sets[cur].name = get_text(dlg(h, ID_SETNAME));
                refresh_sets(st, h, false);
            }
            ID_NEWSET if clicked => {
                st.cfg.sets.push(Set { name: trf("Set {0}", &[&(st.cfg.sets.len() + 1).to_string()]), items: vec![] });
                st.cur = st.cfg.sets.len() - 1;
                refresh_sets(st, h, true);
                refresh_tree(st, h, None);
            }
            ID_DELSET if clicked => {
                if st.cfg.sets.len() <= 1 {
                    message_box(Some(h), &tr("At least one set must remain."), MB_OK | MB_ICONINFORMATION);
                } else {
                    let ask = trf("Delete the set \"{0}\" and all its entries?", &[&st.cfg.sets[st.cur].name]);
                    if message_box(Some(h), &ask, MB_YESNO | MB_ICONQUESTION) == IDYES {
                        let k = st.cur;
                        st.cfg.remove_set(k);
                        st.cur = st.cur.min(st.cfg.sets.len() - 1);
                        refresh_sets(st, h, true);
                        refresh_tree(st, h, None);
                    }
                }
            }
            ID_ADDPROG if clicked => {
                if let Some(p) = browse(h, &filter_programs()) {
                    insert_item(st, h, program(&p));
                }
            }
            ID_ADDGROUP if clicked => insert_item(st, h, Item::Group { title: tr("New group"), items: vec![] }),
            ID_ADDSEP if clicked => insert_item(st, h, Item::Separator),
            ID_UP if clicked => edit_tree(st, h, |r, p| items::move_by(r, p, -1)),
            ID_DOWN if clicked => edit_tree(st, h, |r, p| items::move_by(r, p, 1)),
            ID_IN if clicked => edit_tree(st, h, |r, p| items::indent(r, p)),
            ID_OUT if clicked => edit_tree(st, h, |r, p| items::outdent(r, p)),
            ID_REMOVE if clicked => {
                if let Some(p) = sel_path(st, h) {
                    let cur = st.cur;
                    items::remove(&mut st.cfg.sets[cur].items, &p);
                    let mut next = p.clone();
                    if next.last().copied().unwrap_or(0) > 0 {
                        *next.last_mut().unwrap() -= 1;
                    }
                    refresh_tree(st, h, Some(next));
                }
            }
            E_PATH | E_ICON | E_IDX if edit_changed => sync_entry(st, h, true),
            E_TITLE | E_ARGS | E_DIR | E_WIN..=133 if edit_changed => sync_entry(st, h, false),
            C_SHOW if sel_changed => sync_entry(st, h, false),
            K_WIN if clicked => sync_entry(st, h, false),
            B_PATH if clicked => {
                if let Some(p) = browse(h, &filter_programs()) {
                    set_text(dlg(h, E_PATH), &p);
                }
            }
            B_ICON if clicked => {
                if let Some(p) = browse(h, &filter_icons()) {
                    set_text(dlg(h, E_ICON), &p);
                }
            }
            K_ICONS | K_LARGE | K_HIDETRAY | K_SINGLE | K_CORNERS | K_EDGEMOD | K_DROP if clicked => sync_options(st, h),
            C_MOD | C_HKSET | C_SETUPENTRY | C_THEME | C_LANG if sel_changed => sync_options(st, h),
            E_EDGE | E_HOTKEY if edit_changed => sync_options(st, h),
            i if (R_BASE..R_BASE + 9).contains(&i) && sel_changed => sync_region(st, h, (i - R_BASE) as usize),
            ID_SAVE if clicked => {
                sync_options(st, h);
                let hk = st.cfg.options.hotkey.clone();
                if !hk.is_empty() && crate::config::parse_hotkey(&hk).is_none() {
                    message_box(Some(h), &tr("The hotkey is not valid.\nUse e.g. ctrl+alt+r (at least one modifier plus one key)."), MB_OK | MB_ICONWARNING);
                    return After::Nothing;
                }
                return match st.cfg.save(&crate::config::config_path()) {
                    Ok(()) => {
                        let want = is_checked(dlg(h, K_AUTOSTART));
                        if want != crate::autostart::is_enabled() && !crate::autostart::set(want) {
                            message_box(Some(h), &tr("Settings saved, but the autostart entry could not be changed."), MB_OK | MB_ICONWARNING);
                        }
                        After::Saved(st.main)
                    }
                    Err(e) => {
                        message_box(Some(h), &trf("Could not save the configuration:\n{0}", &[&e.to_string()]), MB_OK | MB_ICONERROR);
                        After::Nothing
                    }
                };
            }
            x if x == IDCANCEL.0 => return After::Close,
            _ => {}
        }
        After::Nothing
    })
    .unwrap_or(After::Nothing)
}

fn dropped(h: HWND) {
    let files: Vec<String> = DROPPED.with(|d| std::mem::take(&mut *d.borrow_mut()));
    with(|st| {
        for p in files {
            insert_item(st, h, program(&p));
        }
    });
}

// ---------------------------------------------------------------- dark theme

unsafe extern "system" fn dark_child(c: HWND, _: LPARAM) -> BOOL {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(c, &mut buf) }.max(0) as usize;
    let cls = String::from_utf16_lossy(&buf[..n]).to_lowercase();
    let theme = match cls.as_str() {
        "button" | "systreeview32" => w!("DarkMode_Explorer"),
        "systabcontrol32" => w!(""),
        "combobox" | "edit" => w!("DarkMode_CFD"),
        _ => return BOOL(1),
    };
    unsafe {
        let _ = SetWindowTheme(c, theme, if cls == "systabcontrol32" { w!("") } else { PCWSTR::null() });
    }
    if cls == "systabcontrol32" {
        unsafe {
            let _ = SetWindowSubclass(c, Some(tab_sub), 1, 0);
        }
    }
    if cls == "systreeview32" {
        send(c, TVM_SETBKCOLOR, 0, DK_EDIT as isize);
        send(c, TVM_SETTEXTCOLOR, 0, DK_TEXT as isize);
    }
    BOOL(1)
}

/// Subclass of the tab strip in dark mode: paint the background ourselves.
unsafe extern "system" fn tab_sub(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_ERASEBKGND {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(h, &mut rc);
            FillRect(HDC(wp.0 as *mut _), &rc, HBRUSH(BRUSHES.get().0 as *mut _));
        }
        return LRESULT(1);
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

/// Dark title bar + dark control themes; colours of statics/edits come from WM_CTLCOLOR*.
fn apply_dark(h: HWND) {
    unsafe {
        let on: i32 = 1;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const i32 as *const _, 4);
        let _ = EnumChildWindows(Some(h), Some(dark_child), LPARAM(0));
    }
}

// ---------------------------------------------------------------- window

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND | WM_NOTIFY | WM_FILES_DROPPED => {
            if BUSY.replace(true) {
                if msg == WM_FILES_DROPPED {
                    // busy (e.g. a dialog is open): try again shortly
                    unsafe {
                        let _ = PostMessageW(Some(h), WM_FILES_DROPPED, WPARAM(0), LPARAM(0));
                    }
                }
                return LRESULT(0);
            }
            let after = match msg {
                WM_COMMAND => command(h, (wp.0 & 0xffff) as i32, ((wp.0 >> 16) & 0xffff) as u32),
                WM_NOTIFY => {
                    let nm = unsafe { &*(lp.0 as *const NMHDR) };
                    if nm.idFrom == ID_TREE as usize && nm.code == TVN_SELCHANGEDW {
                        with(|st| load_fields(st, h));
                    } else if nm.idFrom == ID_TAB as usize && nm.code == TCN_SELCHANGE {
                        let page = send(dlg(h, ID_TAB), TCM_GETCURSEL, 0, 0).max(0) as usize;
                        with(|st| show_page(st, page.min(1)));
                    }
                    After::Nothing
                }
                _ => {
                    dropped(h);
                    After::Nothing
                }
            };
            BUSY.set(false);
            match after {
                After::Nothing => {}
                After::Close => {
                    let _ = unsafe { DestroyWindow(h) };
                }
                After::Saved(main) => {
                    let _ = unsafe { DestroyWindow(h) };
                    crate::reload(main);
                }
            }
            LRESULT(0)
        }
        WM_DRAWITEM if DARK.get() => unsafe {
            let d = &*(lp.0 as *const DRAWITEMSTRUCT);
            if d.CtlID as i32 != ID_TAB {
                return DefWindowProcW(h, msg, wp, lp);
            }
            let selected = d.itemState.0 & 1 != 0; // ODS_SELECTED
            let brush = CreateSolidBrush(COLORREF(if selected { 0x0040_4040 } else { DK_BG }));
            FillRect(d.hDC, &d.rcItem, brush);
            let _ = DeleteObject(brush.into());
            SetBkMode(d.hDC, TRANSPARENT);
            SetTextColor(d.hDC, COLORREF(DK_TEXT));
            let mut text = wide(&[tr("Menus"), tr("Triggers and options")].get(d.itemID as usize).cloned().unwrap_or_default());
            let mut rc = d.rcItem;
            DrawTextW(d.hDC, &mut text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            LRESULT(1)
        },
        WM_ERASEBKGND if DARK.get() => unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            FillRect(HDC(wp.0 as *mut _), &rc, HBRUSH(BRUSHES.get().0 as *mut _));
            LRESULT(1)
        },
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN if DARK.get() => unsafe {
            let hdc = HDC(wp.0 as *mut _);
            SetTextColor(hdc, COLORREF(DK_TEXT));
            SetBkColor(hdc, COLORREF(DK_BG));
            LRESULT(BRUSHES.get().0)
        },
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX if DARK.get() => unsafe {
            let hdc = HDC(wp.0 as *mut _);
            SetTextColor(hdc, COLORREF(DK_TEXT));
            SetBkColor(hdc, COLORREF(DK_EDIT));
            LRESULT(BRUSHES.get().1)
        },
        WM_DESTROY => {
            let (b1, b2) = BRUSHES.replace((0, 0));
            for b in [b1, b2] {
                if b != 0 {
                    unsafe {
                        let _ = DeleteObject(HBRUSH(b as *mut _).into());
                    }
                }
            }
            DARK.set(false);
            crate::oledrop::revoke(h);
            SETUP_HWND.set(0);
            if let Some(st) = SETUP.with(|s| s.try_borrow_mut().ok().and_then(|mut g| g.take())) {
                unsafe {
                    let _ = DeleteObject(st.font.into());
                    if !st.preview.is_invalid() {
                        let _ = DestroyIcon(st.preview);
                    }
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

pub fn is_open() -> bool {
    SETUP_HWND.get() != 0
}

/// Route keyboard navigation (Tab, Esc, ...) to the setup window; true if the message was consumed.
pub fn is_dialog_message(msg: &MSG) -> bool {
    let h = SETUP_HWND.get();
    h != 0 && unsafe { IsDialogMessageW(HWND(h as *mut _), msg) }.as_bool()
}

pub fn open(main: HWND, cfg: Config) {
    unsafe {
        let existing = SETUP_HWND.get();
        if existing != 0 {
            let _ = SetForegroundWindow(HWND(existing as *mut _));
            return;
        }
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TREEVIEW_CLASSES | ICC_TAB_CLASSES | ICC_STANDARD_CLASSES };
        let _ = InitCommonControlsEx(&icc);

        let class = w!("RunItNGSetup");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_),
            hInstance: hinst,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            ..Default::default()
        };
        RegisterClassW(&wc);

        // open on the monitor under the cursor
        let mut cp = POINT::default();
        let _ = GetCursorPos(&mut cp);
        let mon = MonitorFromPoint(cp, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let ex = WS_EX_CONTROLPARENT;
        let title = wide(&trf("{0} settings", &[APP_NAME]));
        let h = match CreateWindowExW(ex, class, PCWSTR(title.as_ptr()), style, mi.rcWork.left + 40, mi.rcWork.top + 40, 100, 100, None, None, Some(hinst), None) {
            Ok(h) => h,
            Err(_) => return,
        };
        let dpi = GetDpiForWindow(h).max(96) as i32;

        // message font at this DPI
        let mut ncm = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, ncm.cbSize, Some(&mut ncm as *mut _ as *mut _), 0, dpi as u32);
        let font = CreateFontIndirectW(&ncm.lfMessageFont);

        let dark = crate::theme::resolve(cfg.options.theme);
        DARK.set(dark);
        if dark {
            BRUSHES.set((CreateSolidBrush(COLORREF(DK_BG)).0 as isize, CreateSolidBrush(COLORREF(DK_EDIT)).0 as isize));
        }

        let mk = Mk { parent: h, font, dpi, inst: hinst };
        let mut pages: [Vec<HWND>; 2] = [Vec::new(), Vec::new()];

        // tab control first, so every other control is drawn above it
        // dark mode: owner-drawn tab labels on an un-themed (transparent) strip; the themed one stays white
        let tab_style = if dark { 0x2000 /* TCS_OWNERDRAWFIXED */ } else { 0 };
        let tab = mk.ctl(w!("SysTabControl32"), "", tab_style | WS_TABSTOP.0 | WS_CLIPSIBLINGS.0, 0, ID_TAB, 8, 8, 764, 32);
        for (i, name) in [tr("Menus"), tr("Triggers and options")].iter().enumerate() {
            let t = wide(name);
            let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(t.as_ptr() as *mut u16), ..Default::default() };
            send(tab, TCM_INSERTITEMW, i, &item as *const _ as isize);
        }

        // ---- page 0: menus
        let p0 = &mut pages[0];
        p0.push(mk.label(&tr("Menu set:"), 24, 48, 70));
        p0.push(mk.combo(ID_SETCOMBO, 96, 44, 190));
        p0.push(mk.label(&tr("Name:"), 300, 48, 44));
        p0.push(mk.edit(ID_SETNAME, 346, 44, 170));
        p0.push(mk.button(ID_NEWSET, &tr("New set"), 526, 43, 84));
        p0.push(mk.button(ID_DELSET, &tr("Delete set"), 614, 43, 90));
        p0.push(mk.ctl(w!("SysTreeView32"), "", TVS_HASLINES as u32 | TVS_LINESATROOT as u32 | TVS_HASBUTTONS as u32 | TVS_SHOWSELALWAYS as u32 | WS_TABSTOP.0, WS_EX_CLIENTEDGE.0, ID_TREE, 24, 80, 360, 380));
        p0.push(mk.button(ID_ADDPROG, &tr("Add program..."), 24, 468, 110));
        p0.push(mk.button(ID_ADDGROUP, &tr("Add group"), 138, 468, 100));
        p0.push(mk.button(ID_ADDSEP, &tr("Add separator"), 242, 468, 142));
        p0.push(mk.button(ID_UP, &tr("Up"), 24, 500, 60));
        p0.push(mk.button(ID_DOWN, &tr("Down"), 88, 500, 60));
        p0.push(mk.button(ID_IN, &tr("Into group"), 152, 500, 92));
        p0.push(mk.button(ID_OUT, &tr("Out"), 248, 500, 60));
        p0.push(mk.button(ID_REMOVE, &tr("Remove"), 312, 500, 72));
        p0.push(mk.label(&tr("Tip: drop files from Explorer onto this window to add them."), 24, 530, 360));

        p0.push(mk.group(&tr("Selected entry"), 400, 80, 360, 456));
        p0.push(mk.label(&tr("Title"), 412, 104, 200));
        p0.push(mk.edit(E_TITLE, 412, 122, 290));
        p0.push(mk.ctl(w!("STATIC"), "", 0x3 /* SS_ICON */ | 0x200 /* SS_CENTERIMAGE */, 0, ID_PREVIEW, 712, 112, 36, 36));
        p0.push(mk.label(&tr("Program / document"), 412, 152, 200));
        p0.push(mk.edit(E_PATH, 412, 170, 244));
        p0.push(mk.button(B_PATH, &tr("Browse..."), 662, 169, 86));
        p0.push(mk.label(&tr("Arguments"), 412, 200, 200));
        p0.push(mk.edit(E_ARGS, 412, 218, 336));
        p0.push(mk.label(&tr("Start in (working directory)"), 412, 248, 250));
        p0.push(mk.edit(E_DIR, 412, 266, 336));
        p0.push(mk.label(&tr("Window"), 412, 296, 100));
        p0.push(mk.combo(C_SHOW, 412, 314, 150));
        p0.push(mk.label(&tr("Icon from (exe, dll, ico)"), 412, 348, 250));
        p0.push(mk.edit(E_ICON, 412, 366, 178));
        p0.push(mk.button(B_ICON, &tr("..."), 594, 365, 36));
        p0.push(mk.label(&tr("Index"), 640, 370, 40));
        p0.push(mk.edit(E_IDX, 684, 366, 64));
        p0.push(mk.check(K_WIN, &tr("Place the window after launch (x, y, width, height)"), 412, 404, 336));
        for i in 0..4 {
            p0.push(mk.edit(E_WIN + i, 412 + i * 86, 430, 76));
        }
        p0.push(mk.label(&tr("Without an icon source the program's own icon is used."), 412, 470, 340));

        // ---- page 1: triggers & options
        let p1 = &mut pages[1];
        p1.push(mk.group(&tr("Which menu opens where (right click on the edge)"), 24, 48, 366, 440));
        for (i, label) in region_labels().iter().enumerate() {
            let y = 80 + i as i32 * 40;
            p1.push(mk.label(label, 40, y + 4, 150));
            p1.push(mk.combo(R_BASE + i as i32, 196, y, 180));
        }
        p1.push(mk.label(&tr("Edges are the outermost pixels of every monitor."), 40, 450, 340));
        p1.push(mk.group(&tr("Options"), 404, 48, 356, 500));
        p1.push(mk.check(K_ICONS, &tr("Show icons in menus"), 420, 74, 320));
        p1.push(mk.check(K_LARGE, &tr("Large icons"), 420, 98, 320));
        p1.push(mk.check(K_SINGLE, &tr("Run the entry directly if a set has only one"), 420, 122, 330));
        p1.push(mk.check(K_CORNERS, &tr("Open the menu in the screen corner"), 420, 146, 320));
        p1.push(mk.check(K_HIDETRAY, &tr("Hide the tray icon"), 420, 170, 320));
        p1.push(mk.label(&tr("Use Ctrl+Shift+right click for the tray menu."), 438, 192, 316));
        p1.push(mk.label(&tr("Modifier key"), 420, 224, 100));
        p1.push(mk.combo(C_MOD, 540, 220, 120));
        p1.push(mk.check(K_EDGEMOD, &tr("Edges also need the modifier (like title bar)"), 420, 248, 330));
        p1.push(mk.label(&tr("Edge thickness (px)"), 420, 282, 120));
        p1.push(mk.edit(E_EDGE, 540, 278, 60));
        p1.push(mk.label(&tr("Global hotkey"), 420, 314, 110));
        p1.push(mk.edit(E_HOTKEY, 540, 310, 150));
        p1.push(mk.label(&tr("Hotkey opens set"), 420, 346, 110));
        p1.push(mk.combo(C_HKSET, 540, 342, 190));
        p1.push(mk.label(&tr("Hotkey example: ctrl+alt+r  (empty = disabled)."), 420, 374, 330));
        p1.push(mk.label(&trf("\"Setup {0}...\" entry", &[APP_NAME]), 420, 406, 118));
        p1.push(mk.combo(C_SETUPENTRY, 540, 402, 150));
        p1.push(mk.label(&tr("Theme"), 420, 436, 100));
        p1.push(mk.combo(C_THEME, 540, 432, 120));
        p1.push(mk.label(&tr("(on reopen)"), 666, 436, 90));
        p1.push(mk.label(&tr("Language"), 420, 466, 100));
        p1.push(mk.combo(C_LANG, 540, 462, 120));
        p1.push(mk.label(&tr("(on reopen)"), 666, 466, 90));
        p1.push(mk.check(K_DROP, &tr("Drop files on an active edge to add them"), 420, 492, 330));
        p1.push(mk.check(K_AUTOSTART, &trf("Start {0} with Windows", &[APP_NAME]), 420, 516, 330));

        mk.button(ID_SAVE, &tr("Save"), 590, 560, 86);
        mk.button(IDCANCEL.0, &tr("Cancel"), 684, 560, 86);

        let mut st = St { cfg, cur: 0, paths: Vec::new(), main, font, pages, preview: HICON::default() };
        BUSY.set(true);
        refresh_sets(&st, h, true);
        load_options(&st, h);
        refresh_tree(&mut st, h, None);
        show_page(&st, 0);
        if dark {
            apply_dark(h);
        }
        BUSY.set(false);
        SETUP.with(|s| *s.borrow_mut() = Some(st));
        SETUP_HWND.set(h.0 as isize);
        crate::oledrop::register(h, move |files| {
            DROPPED.with(|d| d.borrow_mut().extend(files));
            let _ = PostMessageW(Some(h), WM_FILES_DROPPED, WPARAM(0), LPARAM(0));
        });

        // final size + centre on the work area
        let (cw, ch) = (780 * dpi / 96, 600 * dpi / 96);
        let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectExForDpi(&mut r, style, false, ex, dpi as u32);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let x = mi.rcWork.left + ((mi.rcWork.right - mi.rcWork.left) - ww) / 2;
        let y = mi.rcWork.top + ((mi.rcWork.bottom - mi.rcWork.top) - wh) / 2;
        let _ = SetWindowPos(h, None, x, y, ww, wh, SWP_NOZORDER);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}
