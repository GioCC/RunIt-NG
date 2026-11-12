//! Drag files onto an active screen edge to add them to that edge's set.
//!
//! Thin, almost invisible topmost strips exist only while the left mouse button is held down
//! (a drag in progress), so they never steal normal clicks at the screen edges. Files arrive
//! through a registered OLE drop target (see `oledrop`).

use crate::geometry::Rect;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub const TIMER_ID: usize = 77;
const TIMER_MS: u32 = 250;
/// A press must last this many timer ticks before we assume it may be a drag.
const ARM_TICKS: u32 = 0;
pub const STRIP_PX: i32 = 8;

thread_local! {
    static STRIPS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static TIMER_ON: Cell<bool> = const { Cell::new(false) };
    static TICKS_DOWN: Cell<u32> = const { Cell::new(0) };
    static IDLE: Cell<u32> = const { Cell::new(0) };
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
    static PENDING: RefCell<Vec<(usize, Vec<String>)>> = const { RefCell::new(Vec::new()) };
}

fn lbutton_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

/// Called (from the main window) when the left button went down: start watching.
pub fn arm(main: HWND) {
    if !TIMER_ON.replace(true) {
        TICKS_DOWN.set(0);
        IDLE.set(0);
        unsafe {
            SetTimer(Some(main), TIMER_ID, TIMER_MS, None);
        }
    }
}

/// Timer tick. `targets()` yields (strip rect, region index) for every active edge; it is only
/// evaluated when the strips actually need to be shown.
pub fn on_timer(main: HWND, targets: impl FnOnce() -> Vec<(Rect, usize)>) {
    let visible = STRIPS.with(|s| !s.borrow().is_empty());
    if lbutton_down() {
        IDLE.set(0);
        let t = TICKS_DOWN.get() + 1;
        TICKS_DOWN.set(t);
        if !visible && t > ARM_TICKS {
            show(targets());
        }
    } else {
        TICKS_DOWN.set(0);
        // keep the strips a little after the release: the drop is delivered around then
        let idle = IDLE.get() + 1;
        IDLE.set(idle);
        if !visible || idle >= 2 {
            hide();
            TIMER_ON.set(false);
            unsafe {
                let _ = KillTimer(Some(main), TIMER_ID);
            }
        }
    }
}

fn register_class() {
    if REGISTERED.replace(true) {
        return;
    }
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: w!("RunItNGDrop"), ..Default::default() };
        RegisterClassW(&wc);
    }
}

fn show(targets: Vec<(Rect, usize)>) {
    register_class();
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        for (rc, region) in targets {
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
            let Ok(h) = CreateWindowExW(
                ex,
                w!("RunItNGDrop"),
                w!(""),
                WS_POPUP,
                rc.left,
                rc.top,
                rc.right - rc.left,
                rc.bottom - rc.top,
                None,
                None,
                Some(hinst.into()),
                None,
            ) else {
                continue;
            };
            SetWindowLongPtrW(h, GWLP_USERDATA, region as isize);
            let ok = crate::oledrop::register(h, move |files| {
                PENDING.with(|p| p.borrow_mut().push((region, files)));
                crate::notify_drop(); // processed by the main window, outside the OLE callback
            });
            if !ok {
                let _ = DestroyWindow(h);
                continue;
            }
            // alpha 1/255: invisible to the eye, but still hit-testable (alpha 0 is not)
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            STRIPS.with(|s| s.borrow_mut().push(h));
        }
    }
}

pub fn hide() {
    let list: Vec<HWND> = STRIPS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    for h in list {
        unsafe {
            crate::oledrop::revoke(h);
            let _ = DestroyWindow(h);
        }
    }
}

/// Files dropped since the last call: (region index, paths).
pub fn take_pending() -> Vec<(usize, Vec<String>)> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}
