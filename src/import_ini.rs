//! Importer for RUNit 2.x `.ini` files (semantics taken from the old `ReadFromIni`).

use crate::config::{Config, Item, Modifier, Region, Set, ShowMode};
use crate::i18n::tr;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Minimal case-insensitive INI document: section -> key -> value.
#[derive(Default, Debug)]
pub struct Ini {
    sections: HashMap<String, HashMap<String, String>>,
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        let mut cur = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                if let Some(end) = rest.find(']') {
                    cur = rest[..end].trim().to_lowercase();
                    ini.sections.entry(cur.clone()).or_default();
                }
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let mut v = v.trim();
                // GetPrivateProfileString strips a matching pair of surrounding quotes.
                if v.len() >= 2 && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\''))) {
                    v = &v[1..v.len() - 1];
                }
                ini.sections.entry(cur.clone()).or_default().insert(k.trim().to_lowercase(), v.to_string());
            }
        }
        ini
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(&section.to_lowercase())?.get(&key.to_lowercase()).map(|s| s.as_str())
    }

    fn int(&self, section: &str, key: &str) -> Option<i32> {
        self.get(section, key)?.trim().parse().ok()
    }
}

/// Old files are ANSI (Windows-1252). Accept UTF-8 if valid, otherwise map bytes through
/// the Windows-1252 table (identical to Latin-1 except 0x80..0x9F).
pub fn decode_ansi(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.trim_start_matches('\u{feff}').to_string();
    }
    const HI: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|&b| if (0x80..0xA0).contains(&b) { HI[(b - 0x80) as usize] } else { b as char })
        .collect()
}

/// Split `path*arguments` (separator '*', both trimmed).
pub fn split_args(whole: &str) -> (String, String) {
    match whole.split_once('*') {
        Some((p, a)) => (p.trim().to_string(), a.trim().to_string()),
        None => (whole.trim().to_string(), String::new()),
    }
}

struct Flat {
    group: String,
    item: Item,
}

fn read_entries(ini: &Ini) -> Vec<Flat> {
    let mut out = Vec::new();
    for i in 0.. {
        let sec = i.to_string();
        let Some(title) = ini.get(&sec, "title") else { break };
        let path_raw = ini.get(&sec, "path").unwrap_or("").to_string();
        let group = ini.get(&sec, "group").unwrap_or("").to_string();
        let item = if path_raw.eq_ignore_ascii_case("SEPARATOR") {
            Item::Separator
        } else if path_raw.eq_ignore_ascii_case("GROUP") {
            Item::Group { title: title.to_string(), items: Vec::new() }
        } else {
            let (path, args) = split_args(&path_raw);
            let wd = ini.get(&sec, "work-dir").unwrap_or("");
            let work_dir = match wd {
                "NULL" | "GROUP" | "SHORTCUT PROPERTIES" => String::new(),
                other => other.to_string(),
            };
            let show = match ini.int(&sec, "run").unwrap_or(0) {
                1 => ShowMode::Minimized,
                2 => ShowMode::Maximized,
                _ => ShowMode::Normal,
            };
            let ico = ini.get(&sec, "ico-path").unwrap_or("");
            let icon = if ico == "GROUP" { String::new() } else { ico.to_string() };
            let (x, y, cx, cy) = (
                ini.int(&sec, "x").unwrap_or(0),
                ini.int(&sec, "y").unwrap_or(0),
                ini.int(&sec, "cx").unwrap_or(0),
                ini.int(&sec, "cy").unwrap_or(0),
            );
            Item::Program {
                title: title.to_string(),
                path,
                args,
                work_dir,
                show,
                icon,
                icon_index: ini.int(&sec, "ico-idx").unwrap_or(0),
                window: if cx > 0 && cy > 0 { Some([x, y, cx, cy]) } else { None },
            }
        };
        out.push(Flat { group, item });
    }
    out
}

fn build(flat: &[Flat], parent: &str, depth: usize) -> Vec<Item> {
    let mut v = Vec::new();
    for f in flat.iter().filter(|f| f.group.eq_ignore_ascii_case(parent)) {
        match &f.item {
            Item::Group { title, .. } if depth < 8 => {
                v.push(Item::Group { title: title.clone(), items: build(flat, title, depth + 1) })
            }
            Item::Group { .. } => {}
            other => v.push(other.clone()),
        }
    }
    v
}

/// Parse a single set file's entries.
pub fn parse_set(text: &str, default_name: &str) -> Option<Set> {
    let ini = Ini::parse(text);
    // plausibility test of the original: [0] must have title or path
    if ini.get("0", "title").is_none() && ini.get("0", "path").is_none() {
        return None;
    }
    let name = ini.get("sets", "main").unwrap_or(default_name).to_string();
    Some(Set { name, items: build(&read_entries(&ini), "", 0) })
}

/// Import a main `.ini` (plus the additional set files it references).
pub fn import(main_ini: &Path) -> Result<Config, String> {
    let bytes = std::fs::read(main_ini).map_err(|e| format!("{}: {e}", main_ini.display()))?;
    let text = decode_ansi(&bytes);
    let dir = main_ini.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = main_ini.file_stem().and_then(|s| s.to_str()).unwrap_or("main");
    let mut cfg = import_text(&text, stem, |rel| {
        let p = PathBuf::from(rel);
        let p = if p.is_absolute() || p.exists() { p } else { dir.join(rel) };
        std::fs::read(&p).ok().map(|b| decode_ansi(&b))
    });
    if cfg.sets.iter().all(|s| s.items.is_empty()) {
        return Err(tr("No entries found: this does not look like a RUNit .ini file."));
    }
    cfg.options.font_size = cfg.options.font_size.clamp(6, 32);
    Ok(cfg)
}

/// Pure core of `import`; `load_set` resolves additional set files by their ini path.
pub fn import_text(text: &str, default_name: &str, load_set: impl Fn(&str) -> Option<String>) -> Config {
    let ini = Ini::parse(text);
    let mut cfg = Config::default();

    // sets: main + [sets] 1..n = file paths (failed ones are skipped, as the original does)
    let main_name = ini.get("sets", "main").unwrap_or(default_name).to_string();
    cfg.sets.push(Set { name: main_name, items: build(&read_entries(&ini), "", 0) });
    let mut index_map: HashMap<i32, usize> = HashMap::new();
    index_map.insert(0, 0);
    for i in 1.. {
        let Some(file) = ini.get("sets", &i.to_string()) else { break };
        if file.eq_ignore_ascii_case("NULL") {
            break;
        }
        if let Some(set) = load_set(file).and_then(|t| parse_set(&t, file)) {
            index_map.insert(i, cfg.sets.len());
            cfg.sets.push(set);
        }
    }

    // options
    let o = &mut cfg.options;
    match ini.int("options", "icons").unwrap_or(1) {
        0 => {
            o.show_icons = false;
            o.large_icons = false;
        }
        2 => {
            o.show_icons = true;
            o.large_icons = true;
        }
        _ => {}
    }
    o.modifier = if ini.int("options", "mod-SHIFT").unwrap_or(1) != 0 { Modifier::Shift } else { Modifier::Ctrl };
    o.hide_tray = ini.int("options", "hide tray icon").unwrap_or(0) != 0;
    o.left_click_setup = ini.int("options", "left mouse Setup").unwrap_or(0) != 0;
    o.single_item_run = ini.int("options", "single item run").unwrap_or(0) != 0;
    o.popup_in_corners = ini.get("workshop", "corners-popup").map(|s| s != "0").unwrap_or(false);
    if let Some(face) = ini.get("font", "face") {
        o.font_face = face.to_string();
    }
    if let Some(h) = ini.int("font", "height") {
        if h != 0 {
            o.font_size = (h.abs() * 72 + 48) / 96;
        }
    }

    // regions: old single-edge keys first, then the specific halves override them
    let mut reg: HashMap<Region, i32> = HashMap::new();
    let both = |reg: &mut HashMap<Region, i32>, key: &str, a: Region, b: Region| {
        if let Some(v) = ini.int("regions", key) {
            if v != -2 {
                reg.insert(a, v);
                reg.insert(b, v);
            }
        }
    };
    both(&mut reg, "left", Region::LeftTop, Region::LeftBottom);
    both(&mut reg, "top", Region::TopLeft, Region::TopRight);
    both(&mut reg, "right", Region::RightTop, Region::RightBottom);
    both(&mut reg, "bottom", Region::BottomLeft, Region::BottomRight);
    for (key, r) in [
        ("left.top", Region::LeftTop),
        ("left.bottom", Region::LeftBottom),
        ("top.left", Region::TopLeft),
        ("top.right", Region::TopRight),
        ("right.top", Region::RightTop),
        ("right.bottom", Region::RightBottom),
        ("bottom.left", Region::BottomLeft),
        ("bottom.right", Region::BottomRight),
        ("caption", Region::Caption),
    ] {
        if let Some(v) = ini.int("regions", key) {
            if v != -2 {
                reg.insert(r, v);
            }
        }
    }
    for (r, v) in reg {
        if v >= 0 {
            if let Some(&idx) = index_map.get(&v) {
                cfg.assign(r, idx);
            }
        }
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = r#"
[sets]
main=Work
1=extra.ini
[options]
icons=2
mod-SHIFT=0
single item run=1
[regions]
left=0
top.left=1
caption=-1
[workshop]
corners-popup=1
[0]
title=Notepad
path=C:\Windows\notepad.exe * readme.txt
work-dir=NULL
run=2
ico-path=
ico-idx=0
x=10
y=20
cx=300
cy=200
[1]
title=Tools
path=GROUP
group=
[2]
title=Calc
path=calc.exe
group=Tools
[3]
title=sep
path=SEPARATOR
group=Tools
[4]
title=Top
path=SEPARATOR
group=
"#;

    const EXTRA: &str = "[0]\ntitle=A\npath=a.exe\n";

    #[test]
    fn imports_everything() {
        let cfg = import_text(MAIN, "x", |f| (f == "extra.ini").then(|| EXTRA.to_string()));
        assert_eq!(cfg.sets.len(), 2);
        assert_eq!(cfg.sets[0].name, "Work");
        assert!(cfg.options.large_icons && cfg.options.single_item_run);
        assert_eq!(cfg.options.modifier, Modifier::Ctrl);
        assert!(cfg.options.popup_in_corners);

        let items = &cfg.sets[0].items;
        assert_eq!(items.len(), 3);
        match &items[0] {
            Item::Program { path, args, show, window, work_dir, .. } => {
                assert_eq!(path, r"C:\Windows\notepad.exe");
                assert_eq!(args, "readme.txt");
                assert_eq!(*show, ShowMode::Maximized);
                assert_eq!(*window, Some([10, 20, 300, 200]));
                assert!(work_dir.is_empty());
            }
            _ => panic!(),
        }
        match &items[1] {
            Item::Group { title, items } => {
                assert_eq!(title, "Tools");
                assert_eq!(items.len(), 2);
            }
            _ => panic!(),
        }
        // regions: legacy `left` covers both halves, specific `top.left` -> set 1, caption disabled
        assert_eq!(cfg.set_for(Region::LeftTop).unwrap().name, "Work");
        assert_eq!(cfg.set_for(Region::LeftBottom).unwrap().name, "Work");
        assert_eq!(cfg.set_for(Region::TopLeft).unwrap().name, extra_name());
        assert!(cfg.set_for(Region::TopRight).is_none());
        assert!(cfg.set_for(Region::Caption).is_none());
    }

    fn extra_name() -> &'static str {
        "extra.ini"
    }

    #[test]
    fn ansi_decoding() {
        assert_eq!(decode_ansi(&[0x4d, 0xfc, 0x80]), "Mü€");
        assert_eq!(split_args("a.exe *  -x "), ("a.exe".to_string(), "-x".to_string()));
    }
}
