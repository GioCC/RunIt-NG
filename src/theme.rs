//! Light / dark handling: system setting lookup and dark popup menus (via uxtheme).

use crate::config::Theme;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::{PCSTR, w};

/// Does the user's Windows setting ask for dark apps?
fn system_is_dark() -> bool {
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        );
        r == ERROR_SUCCESS && value == 0
    }
}

pub fn resolve(t: Theme) -> bool {
    match t {
        Theme::Auto => system_is_dark(),
        Theme::Dark => true,
        Theme::Light => false,
    }
}

/// Make popup menus follow the theme. Uses uxtheme's unnamed exports (ordinal 135 =
/// SetPreferredAppMode, 136 = FlushMenuThemes), which Windows 10 1903+ and Windows 11 provide.
/// If they are missing nothing happens and menus simply stay light.
pub fn apply_menu_mode(t: Theme) {
    type SetMode = unsafe extern "system" fn(i32) -> i32;
    type Flush = unsafe extern "system" fn();
    unsafe {
        let Ok(lib) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        let ord = |n: usize| GetProcAddress(lib, PCSTR(n as *const u8));
        if let Some(f) = ord(135) {
            let set: SetMode = std::mem::transmute(f);
            // 1 = AllowDark (follow the system), 2 = ForceDark, 3 = ForceLight
            set(match t {
                Theme::Auto => 1,
                Theme::Dark => 2,
                Theme::Light => 3,
            });
        }
        if let Some(f) = ord(136) {
            let flush: Flush = std::mem::transmute(f);
            flush();
        }
    }
}
