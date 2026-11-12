//! Launching programs (ShellExecuteExW) and optional window placement.

use crate::config::{Item, ShowMode};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::core::BOOL;
use windows::Win32::System::Threading::GetProcessId;
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNORMAL,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, GetWindow, GW_OWNER,
};
use windows::core::PCWSTR;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn open_path(path: &str) {
    let verb = wide("open");
    let file = wide(path);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let _ = ShellExecuteExW(&mut sei);
    }
}

pub fn run(item: &Item) {
    let Item::Program { path, args, work_dir, show, window, .. } = item else { return };
    let verb = wide("open");
    let file = wide(path);
    let params = wide(args);
    let dir = wide(work_dir);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if window.is_some() { SEE_MASK_NOCLOSEPROCESS } else { Default::default() },
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(params.as_ptr()) },
        lpDirectory: if work_dir.is_empty() { PCWSTR::null() } else { PCWSTR(dir.as_ptr()) },
        nShow: match show {
            ShowMode::Normal => SW_SHOWNORMAL,
            ShowMode::Minimized => SW_SHOWMINIMIZED,
            ShowMode::Maximized => SW_SHOWMAXIMIZED,
        }
        .0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut sei).is_err() {
            return;
        }
        if let Some(rect) = *window {
            let h = sei.hProcess;
            if !h.is_invalid() {
                // HANDLE is not Send; pass the raw value to the helper thread.
                let raw = h.0 as isize;
                std::thread::spawn(move || place_window(raw, rect));
            }
        }
    }
}

struct Search {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let s = unsafe { &mut *(lp.0 as *mut Search) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let top_level = unsafe { GetWindow(hwnd, GW_OWNER) }.map(|w| w.0.is_null()).unwrap_or(true);
    if pid == s.pid && unsafe { IsWindowVisible(hwnd) }.as_bool() && top_level {
        s.found = hwnd;
        return BOOL(0);
    }
    BOOL(1)
}

/// Poll up to ~6 s for a visible top-level window of the launched process, then move it.
fn place_window(raw_handle: isize, rect: [i32; 4]) {
    unsafe {
        let h = HANDLE(raw_handle as *mut _);
        let pid = GetProcessId(h);
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let mut s = Search { pid, found: HWND(std::ptr::null_mut()) };
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut s as *mut _ as isize));
            if !s.found.0.is_null() {
                let _ = SetWindowPos(s.found, None, rect[0], rect[1], rect[2], rect[3], SWP_NOZORDER | SWP_NOACTIVATE);
                break;
            }
        }
        let _ = CloseHandle(h);
    }
}
