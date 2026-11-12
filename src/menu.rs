//! Native popup menu built from a `Set`, with ARGB icon bitmaps.
//!
//! Using the system HMENU keeps the code tiny and gives keyboard navigation, cascading
//! sub-menus, DPI scaling and correct dismissal for free.

use crate::config::{Item, Set, SetupEntry};
use crate::i18n::{APP_NAME, trf};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    GetDC, HBITMAP, ReleaseDC, SelectObject,
};
use windows::Win32::UI::Shell::{ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, InsertMenuW, MF_BYPOSITION, DI_MASK, DI_NORMAL, DestroyIcon, DestroyMenu, DrawIconEx, HICON, HMENU, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MENUITEMINFOW, MIIM_BITMAP, SetMenuItemInfoW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx, TPM_TOPALIGN,
};
use windows::core::PCWSTR;

const FIRST_ID: usize = 1000;
const SETUP_ID: usize = 999;

/// What the user picked from a menu.
pub enum Choice {
    Run(Item),
    Setup,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Cache of rendered icon bitmaps, keyed by (icon file or program path, index, large).
#[derive(Default)]
pub struct IconCache {
    map: HashMap<(String, i32, bool), Option<HBITMAP>>,
}

impl IconCache {
    pub fn clear(&mut self) {
        for (_, b) in self.map.drain() {
            if let Some(b) = b {
                unsafe {
                    let _ = DeleteObject(b.into());
                }
            }
        }
    }

    fn get(&mut self, item: &Item, large: bool) -> Option<HBITMAP> {
        let Item::Program { path, icon, icon_index, .. } = item else { return None };
        let (file, idx) = if icon.is_empty() { (path.clone(), -1) } else { (icon.clone(), *icon_index) };
        *self.map.entry((file.clone(), idx, large)).or_insert_with(|| render(&file, idx, large))
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Load an icon: from resource `idx` of `file` when idx >= 0, else the shell icon of the file itself.
/// The caller owns the returned handle (DestroyIcon).
pub fn load_icon(file: &str, idx: i32, large: bool) -> Option<HICON> {
    unsafe {
        let wfile = wide(file);
        let mut icon = HICON::default();
        if idx >= 0 {
            // explicit icon resource: ExtractIconExW
            let mut small = [HICON::default()];
            let mut big = [HICON::default()];
            let n = ExtractIconExW(PCWSTR(wfile.as_ptr()), idx, Some(big.as_mut_ptr()), Some(small.as_mut_ptr()), 1);
            if n > 0 {
                icon = if large { big[0] } else { small[0] };
                let other = if large { small[0] } else { big[0] };
                if !other.is_invalid() {
                    let _ = DestroyIcon(other);
                }
            }
        }
        if icon.is_invalid() {
            let mut info = SHFILEINFOW::default();
            let flags = SHGFI_ICON | if large { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
            SHGetFileInfoW(PCWSTR(wfile.as_ptr()), Default::default(), Some(&mut info), size_of::<SHFILEINFOW>() as u32, flags);
            icon = info.hIcon;
        }
        (!icon.is_invalid()).then_some(icon)
    }
}

/// The icon an item gets in a menu: its own icon source if set, else the program's icon.
pub fn item_icon(item: &Item, large: bool) -> Option<HICON> {
    let Item::Program { path, icon, icon_index, .. } = item else { return None };
    if icon.is_empty() { load_icon(path, -1, large) } else { load_icon(icon, *icon_index, large) }
}

fn render(file: &str, idx: i32, large: bool) -> Option<HBITMAP> {
    unsafe {
        let icon = load_icon(file, idx, large)?;
        let bmp = icon_to_bitmap(icon, if large { 32 } else { 16 });
        let _ = DestroyIcon(icon);
        bmp
    }
}

/// Draw an icon into a 32-bit top-down DIB, repairing the alpha channel for icons without one.
unsafe fn icon_to_bitmap(icon: HICON, size: i32) -> Option<HBITMAP> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let make = |bits: &mut *mut core::ffi::c_void| CreateDIBSection(Some(screen), &bi, DIB_RGB_COLORS, bits, None, 0).ok();
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = make(&mut bits)?;
        let n = (size * size) as usize;
        let old = SelectObject(dc, color.into());
        let _ = DrawIconEx(dc, 0, 0, icon, size, size, 0, None, DI_NORMAL);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, n);

        if px.iter().all(|p| p >> 24 == 0) {
            // no alpha from the icon: derive it from the AND mask
            let mut mbits: *mut core::ffi::c_void = std::ptr::null_mut();
            if let Some(mask) = make(&mut mbits) {
                SelectObject(dc, mask.into());
                let _ = DrawIconEx(dc, 0, 0, icon, size, size, 0, None, DI_MASK);
                let m = std::slice::from_raw_parts(mbits as *const u32, n);
                for (p, mk) in px.iter_mut().zip(m) {
                    let transparent = mk & 0x00ff_ffff != 0; // white in the mask = transparent
                    *p = if transparent { 0 } else { (*p & 0x00ff_ffff) | 0xff00_0000 };
                }
                SelectObject(dc, color.into());
                let _ = DeleteObject(mask.into());
            }
        }
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        Some(color)
    }
}

/// Built menu plus the id -> item table needed to resolve a selection.
pub struct Built {
    pub hmenu: HMENU,
    pub items: Vec<Item>,
}

pub fn build(set: &Set, icons: Option<&mut IconCache>, large: bool, setup: SetupEntry) -> Built {
    let mut items = Vec::new();
    let mut icons = icons;
    let hmenu = fill(&set.items, &mut items, &mut icons, large);
    let label = wide(&trf("Setup {0}...", &[APP_NAME]));
    unsafe {
        match setup {
            SetupEntry::Hidden => {}
            SetupEntry::Last => {
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(hmenu, MF_STRING, SETUP_ID, PCWSTR(label.as_ptr()));
            }
            SetupEntry::First => {
                let _ = InsertMenuW(hmenu, 0, MF_BYPOSITION | MF_SEPARATOR, 0, PCWSTR::null());
                let _ = InsertMenuW(hmenu, 0, MF_BYPOSITION | MF_STRING, SETUP_ID, PCWSTR(label.as_ptr()));
            }
        }
    }
    Built { hmenu, items }
}

fn fill(src: &[Item], flat: &mut Vec<Item>, icons: &mut Option<&mut IconCache>, large: bool) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu().unwrap_or_default();
        for it in src {
            match it {
                Item::Separator => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                Item::Group { title, items } => {
                    let sub = fill(items, flat, icons, large);
                    let t = wide(title);
                    let _ = AppendMenuW(menu, MF_POPUP | if items.is_empty() { MF_GRAYED } else { MF_STRING }, sub.0 as usize, PCWSTR(t.as_ptr()));
                }
                Item::Program { title, .. } => {
                    let id = FIRST_ID + flat.len();
                    flat.push(it.clone());
                    let t = wide(title);
                    let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(t.as_ptr()));
                    if let Some(bmp) = icons.as_mut().and_then(|c| c.get(it, large)) {
                        let mii = MENUITEMINFOW {
                            cbSize: size_of::<MENUITEMINFOW>() as u32,
                            fMask: MIIM_BITMAP,
                            hbmpItem: bmp,
                            ..Default::default()
                        };
                        let _ = SetMenuItemInfoW(menu, id as u32, false, &mii);
                    }
                }
            }
        }
        menu
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Right,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Bottom,
}

/// Show the menu modally; returns the chosen program, if any. `hwnd` must be our (foreground) window.
pub fn track(built: Built, hwnd: HWND, pt: POINT, h: HAlign, v: VAlign) -> Option<Choice> {
    unsafe {
        let mut flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        flags |= if h == HAlign::Left { TPM_LEFTALIGN } else { TPM_RIGHTALIGN };
        flags |= if v == VAlign::Top { TPM_TOPALIGN } else { TPM_BOTTOMALIGN };
        let cmd = TrackPopupMenuEx(built.hmenu, flags.0, pt.x, pt.y, hwnd, None).0 as usize;
        let _ = DestroyMenu(built.hmenu);
        if cmd == SETUP_ID {
            Some(Choice::Setup)
        } else if cmd >= FIRST_ID {
            built.items.get(cmd - FIRST_ID).cloned().map(Choice::Run)
        } else {
            None
        }
    }
}
