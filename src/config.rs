//! Config model + TOML persistence (atomic write, backup).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The 9 hot regions of the original RUNit (8 screen-edge halves + title bar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Region {
    LeftTop,
    LeftBottom,
    TopLeft,
    TopRight,
    RightTop,
    RightBottom,
    BottomLeft,
    BottomRight,
    Caption,
}

impl Region {
    pub const ALL: [Region; 9] = [
        Region::LeftTop,
        Region::LeftBottom,
        Region::TopLeft,
        Region::TopRight,
        Region::RightTop,
        Region::RightBottom,
        Region::BottomLeft,
        Region::BottomRight,
        Region::Caption,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    #[default]
    Shift,
    Ctrl,
}

/// Colour scheme of menus and the setup window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow the Windows "app mode" setting.
    #[default]
    Auto,
    Light,
    Dark,
}

/// Where (if anywhere) menus offer an entry that opens the setup window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetupEntry {
    #[default]
    Hidden,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShowMode {
    #[default]
    Normal,
    Minimized,
    Maximized,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    Separator,
    /// Sub-menu; `items` are its children.
    Group { title: String, items: Vec<Item> },
    Program {
        title: String,
        /// Executable / document / shortcut to launch.
        path: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        args: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        work_dir: String,
        #[serde(default)]
        show: ShowMode,
        /// File holding the icon (empty = icon of `path`).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        icon: String,
        #[serde(default)]
        icon_index: i32,
        /// Optional window placement after launch: x, y, width, height.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<[i32; 4]>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Set {
    pub name: String,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub show_icons: bool,
    pub large_icons: bool,
    /// Modifier for the title-bar trigger (and for the edges when `edge_needs_modifier`).
    pub modifier: Modifier,
    /// Require the modifier on the screen edges too. Default off: a plain right click
    /// on the edge opens the menu, exactly like the original RUNit.
    pub edge_needs_modifier: bool,
    /// Dragging files onto an active edge adds them to that edge's set.
    pub drop_to_add: bool,
    pub hide_tray: bool,
    /// Left click on the tray icon opens setup instead of nothing.
    pub left_click_setup: bool,
    /// A set with a single entry launches it without showing the menu.
    pub single_item_run: bool,
    /// Menu appears at the screen corner instead of under the cursor.
    pub popup_in_corners: bool,
    pub theme: Theme,
    /// UI language: "auto" (Windows locale), "en" or the code of a `lang/<code>.toml` file.
    pub language: String,
    /// Add a "Setup RUNit..." entry to every menu (first / last / hidden).
    pub setup_entry: SetupEntry,
    /// Thickness in physical pixels of the trigger strip at the screen edges.
    pub edge_px: i32,
    /// Global hotkey that opens `hotkey_set` at the cursor, e.g. "ctrl+alt+r" ("" = disabled).
    pub hotkey: String,
    pub hotkey_set: usize,
    pub font_face: String,
    pub font_size: i32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            show_icons: true,
            large_icons: false,
            modifier: Modifier::Shift,
            edge_needs_modifier: false,
            drop_to_add: true,
            hide_tray: false,
            left_click_setup: false,
            single_item_run: false,
            popup_in_corners: false,
            setup_entry: SetupEntry::Hidden,
            theme: Theme::Auto,
            language: "auto".into(),
            edge_px: 1,
            hotkey: String::new(),
            hotkey_set: 0,
            font_face: "Segoe UI".into(),
            font_size: 9,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub sets: Vec<Set>,
    /// Region -> index into `sets`.
    #[serde(default)]
    pub regions: std::collections::BTreeMap<String, usize>,
}

impl Config {
    pub fn set_for(&self, r: Region) -> Option<&Set> {
        let key = serde_json_key(r);
        self.regions.get(&key).and_then(|&i| self.sets.get(i))
    }

    pub fn assign(&mut self, r: Region, set: usize) {
        self.regions.insert(serde_json_key(r), set);
    }

    pub fn unassign(&mut self, r: Region) {
        self.regions.remove(&serde_json_key(r));
    }

    pub fn assigned(&self, r: Region) -> Option<usize> {
        self.regions.get(&serde_json_key(r)).copied().filter(|&i| i < self.sets.len())
    }

    /// Delete a set and keep region / hotkey indices consistent.
    pub fn remove_set(&mut self, k: usize) {
        if k >= self.sets.len() {
            return;
        }
        self.sets.remove(k);
        self.regions.retain(|_, v| *v != k);
        for v in self.regions.values_mut() {
            if *v > k {
                *v -= 1;
            }
        }
        let h = &mut self.options.hotkey_set;
        if *h > k {
            *h -= 1;
        } else if *h == k {
            *h = 0;
        }
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn load(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Config::parse(&text)
    }

    /// Atomic save: write temp file, keep a `.bak` of the previous version, rename.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        if path.exists() {
            let _ = std::fs::copy(path, path.with_extension("toml.bak"));
        }
        std::fs::rename(&tmp, path)
    }
}

fn serde_json_key(r: Region) -> String {
    match r {
        Region::LeftTop => "left-top",
        Region::LeftBottom => "left-bottom",
        Region::TopLeft => "top-left",
        Region::TopRight => "top-right",
        Region::RightTop => "right-top",
        Region::RightBottom => "right-bottom",
        Region::BottomLeft => "bottom-left",
        Region::BottomRight => "bottom-right",
        Region::Caption => "caption",
    }
    .to_string()
}

/// Parse "ctrl+alt+shift+win+KEY" into (RegisterHotKey modifiers, virtual-key code).
/// KEY is a letter, digit, F1..F24 or "space". At least one modifier is required.
pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let (mut mods, mut vk) = (0u32, None);
    for tok in s.split('+').map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()) {
        match tok.as_str() {
            "alt" => mods |= 0x1,
            "ctrl" | "control" => mods |= 0x2,
            "shift" => mods |= 0x4,
            "win" | "super" => mods |= 0x8,
            "space" => vk = Some(0x20),
            t if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => vk = Some(t.as_bytes()[0].to_ascii_uppercase() as u32),
            t if t.starts_with('f') => match t[1..].parse::<u32>() {
                Ok(n) if (1..=24).contains(&n) => vk = Some(0x70 + n - 1),
                _ => return None,
            },
            _ => return None,
        }
    }
    if mods == 0 { None } else { vk.map(|k| (mods, k)) }
}

/// Name of the per-user data folder under %APPDATA%.
pub const APP_DIR: &str = "RunIt-NG";

/// `%APPDATA%\RunIt-NG\config.toml`, or `config.toml` next to the exe when present (portable mode).
pub fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let portable = exe.with_file_name("config.toml");
        if portable.exists() {
            return portable;
        }
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DIR).join("config.toml")
}

/// Config of the earlier prototype of this rewrite (`%APPDATA%\RUNit\config.toml`), if present.
pub fn legacy_config_path() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("APPDATA")?).join("RUNit").join("config.toml");
    p.exists().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_set_fixes_indices() {
        let mut c = Config::default();
        for n in ["a", "b", "c"] {
            c.sets.push(Set { name: n.into(), items: vec![] });
        }
        c.assign(Region::LeftTop, 0);
        c.assign(Region::TopLeft, 1);
        c.assign(Region::RightTop, 2);
        c.options.hotkey_set = 2;
        c.remove_set(1);
        assert_eq!(c.assigned(Region::LeftTop), Some(0));
        assert_eq!(c.assigned(Region::TopLeft), None);
        assert_eq!(c.assigned(Region::RightTop), Some(1));
        assert_eq!(c.options.hotkey_set, 1);
        assert_eq!(c.sets.len(), 2);
    }

    #[test]
    fn hotkeys() {
        assert_eq!(parse_hotkey("Ctrl+Alt+R"), Some((0x3, b'R' as u32)));
        assert_eq!(parse_hotkey("win + shift + F12"), Some((0xC, 0x7B)));
        assert_eq!(parse_hotkey("ctrl+space"), Some((0x2, 0x20)));
        assert_eq!(parse_hotkey("r"), None); // no modifier
        assert_eq!(parse_hotkey("ctrl+"), None); // no key
        assert_eq!(parse_hotkey("ctrl+f25"), None);
        assert_eq!(parse_hotkey("ctrl+banana"), None);
        assert_eq!(parse_hotkey(""), None);
    }

    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.sets.push(Set {
            name: "main".into(),
            items: vec![
                Item::Program {
                    title: "Notepad".into(),
                    path: "notepad.exe".into(),
                    args: "".into(),
                    work_dir: "".into(),
                    show: ShowMode::Maximized,
                    icon: "".into(),
                    icon_index: 0,
                    window: Some([1, 2, 3, 4]),
                },
                Item::Separator,
                Item::Group { title: "Tools".into(), items: vec![Item::Separator] },
            ],
        });
        c.assign(Region::LeftTop, 0);
        let text = c.to_toml();
        let back = Config::parse(&text).unwrap();
        assert_eq!(c, back);
        assert_eq!(back.set_for(Region::LeftTop).unwrap().name, "main");
        assert!(back.set_for(Region::Caption).is_none());
    }
}
