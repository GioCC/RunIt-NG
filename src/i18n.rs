//! Localisation. The English text is the key: `tr("Menu set:")` returns the translation from an
//! external `lang/<code>.toml` if one is loaded, otherwise the English text itself (built in).
//! `build.rs` collects all `tr("...")`/`trf("...")` literals into `en.toml`, the template for
//! translators (`RunIt-NG.exe --export-lang`).

use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::UI::WindowsAndMessaging::{MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW};
use windows::core::PCWSTR;

pub const APP_NAME: &str = "RunIt-NG";

/// English template generated at build time.
const TEMPLATE: &str = include_str!(concat!(env!("OUT_DIR"), "/en.toml"));

#[derive(Deserialize, Default)]
struct LangFile {
    #[serde(default)]
    meta: Meta,
    #[serde(default)]
    strings: HashMap<String, String>,
}

#[derive(Deserialize, Default)]
struct Meta {
    #[serde(default)]
    name: String,
}

thread_local! {
    static TABLE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// UTF-16, NUL-terminated.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Message box whose caption is the application name.
pub fn message_box(owner: Option<HWND>, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let (t, c) = (wide(text), wide(APP_NAME));
    unsafe { MessageBoxW(owner, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), style) }
}

/// The English template (all translatable strings).
pub fn template() -> &'static str {
    TEMPLATE
}

/// Translate `key` (the English text). Falls back to the key itself.
pub fn tr(key: &str) -> String {
    TABLE.with(|t| t.borrow().get(key).filter(|v| !v.is_empty()).cloned()).unwrap_or_else(|| key.to_string())
}

/// Translate and substitute `{0}`, `{1}`... with `args`.
pub fn trf(key: &str, args: &[&str]) -> String {
    let mut s = tr(key);
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

/// Directories searched for `<code>.toml`: `<exe dir>\lang`, then `%APPDATA%\RunIt-NG\lang`.
fn lang_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("lang"));
        }
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        v.push(PathBuf::from(a).join(APP_NAME).join("lang"));
    }
    v
}

fn parse(text: &str) -> Option<LangFile> {
    toml::from_str(text).ok()
}

/// Installed translations as (code, display name), sorted by code. English is implicit.
pub fn available() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for d in lang_dirs() {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            let Some(code) = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else { continue };
            if code == "en" || out.iter().any(|(c, _)| *c == code) {
                continue;
            }
            let name = std::fs::read_to_string(&p).ok().and_then(|t| parse(&t)).map(|f| f.meta.name).filter(|n| !n.is_empty());
            out.push((code.clone(), name.unwrap_or(code)));
        }
    }
    out.sort();
    out
}

/// Windows' user locale as a lower-case tag, e.g. "it-it".
fn system_locale() -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if n <= 1 {
        return "en".into();
    }
    String::from_utf16_lossy(&buf[..(n as usize - 1)]).to_lowercase()
}

fn load(code: &str) -> Option<HashMap<String, String>> {
    for d in lang_dirs() {
        if let Some(f) = std::fs::read_to_string(d.join(format!("{code}.toml"))).ok().and_then(|t| parse(&t)) {
            return Some(f.strings);
        }
    }
    None
}

/// Select the UI language: "auto" (Windows locale), "en", or the code of an installed `lang/*.toml`.
/// Unknown or missing languages fall back to English.
pub fn set_language(code: &str) {
    let want = if code.eq_ignore_ascii_case("auto") || code.is_empty() { system_locale() } else { code.to_lowercase() };
    let primary = want.split(['-', '_']).next().unwrap_or("en").to_string();
    let table = if primary == "en" { None } else { load(&want).or_else(|| load(&primary)) };
    TABLE.with(|t| *t.borrow_mut() = table.unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_and_placeholders() {
        TABLE.with(|t| t.borrow_mut().insert("Hello {0}".into(), "Ciao {0}".into()));
        assert_eq!(tr("Unknown text"), "Unknown text");
        assert_eq!(trf("Hello {0}", &["Mario"]), "Ciao Mario");
        assert_eq!(trf("Nothing {0} {1}", &["a", "b"]), "Nothing a b");
        TABLE.with(|t| t.borrow_mut().clear());
    }

    #[test]
    fn template_is_valid_and_complete() {
        let f = parse(TEMPLATE).expect("template parses");
        assert!(f.strings.len() > 50, "only {} strings", f.strings.len());
        assert!(f.strings.contains_key("Cancel"));
        assert!(f.strings.iter().all(|(k, v)| k == v));
    }

    /// Every shipped translation must have exactly the template's keys and no foreign placeholders.
    #[test]
    fn shipped_translations_match_template() {
        let tpl = parse(TEMPLATE).unwrap().strings;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("lang");
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            let f = parse(&std::fs::read_to_string(&p).unwrap()).unwrap_or_else(|| panic!("{} does not parse", p.display()));
            let missing: Vec<_> = tpl.keys().filter(|k| !f.strings.contains_key(*k)).collect();
            let stale: Vec<_> = f.strings.keys().filter(|k| !tpl.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{}: missing {missing:?}", p.display());
            assert!(stale.is_empty(), "{}: unknown keys {stale:?}", p.display());
            for (k, v) in &f.strings {
                for ph in ["{0}", "{1}", "{2}", "{3}", "{4}", "{5}"] {
                    // a translation may omit a placeholder, but must not use one the key does not have
                    assert!(!v.contains(ph) || k.contains(ph), "{}: unknown placeholder {ph} in {k:?}", p.display());
                }
            }
        }
    }
}
