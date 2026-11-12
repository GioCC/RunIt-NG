//! Minimal OLE drop target that accepts files and hands their paths to a callback.
//!
//! `WS_EX_ACCEPTFILES` / `DragAcceptFiles` did not receive drags from Explorer in testing;
//! a registered `IDropTarget` does.

use std::cell::Cell;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH};
use windows::core::{Ref, Result, implement};

/// Paths of the file-system items in the data object. `IShellItemArray` handles both CF_HDROP
/// and the shell's own "Shell IDList Array" (virtual folders, search results, ...).
fn files_from(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(arr) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d) else {
            return Vec::new();
        };
        let n = arr.GetCount().unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..n {
            let Ok(item) = arr.GetItemAt(i) else { continue };
            if let Ok(p) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                out.push(p.to_string().unwrap_or_default());
                CoTaskMemFree(Some(p.0 as *const _));
            }
        }
        out.retain(|s| !s.is_empty());
        out
    }
}

fn has_files(d: &IDataObject) -> bool {
    unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d).is_ok() }
}

#[implement(IDropTarget)]
struct Target {
    on_drop: Box<dyn Fn(Vec<String>)>,
    accept: Cell<bool>,
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, pdataobj: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ok = pdataobj.as_ref().map(has_files).unwrap_or(false);
        self.accept.set(ok);
        unsafe { *effect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = if self.accept.get() { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(&self, pdataobj: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let files = pdataobj.as_ref().map(files_from).unwrap_or_default();
        let ok = !files.is_empty();
        unsafe { *effect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        if ok {
            (self.on_drop)(files);
        }
        Ok(())
    }
}

/// Initialise OLE for this (the UI) thread. Call once at startup.
pub fn init() {
    unsafe {
        let _ = OleInitialize(None);
    }
}

/// Make `hwnd` accept dropped files; `on_drop` receives their paths (called on the UI thread).
pub fn register(hwnd: HWND, on_drop: impl Fn(Vec<String>) + 'static) -> bool {
    let target: IDropTarget = Target { on_drop: Box::new(on_drop), accept: Cell::new(false) }.into();
    unsafe { RegisterDragDrop(hwnd, &target).is_ok() }
}

pub fn revoke(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}
