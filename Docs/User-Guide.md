# RunIt-NG — User Guide

RunIt-NG is a tiny launcher for Windows 10/11. Right-click on the edge of your screen and a menu
of *your* programs, documents and folders appears — no taskbar, no desktop clutter. It is a modern
rewrite of the classic **RUNit 2.2b1**, one small file (about 0.5 MB), no installer.

> **Credits.** RunIt-NG is a reworked version of the original **RUNit** by **Andreas Höller** ("lex"),
> <http://www.magister-lex.at/RUNit>. The idea, the concept and the original program are his work and full credit
> goes to him; RunIt-NG is an independent, non-official reimplementation (renamed to avoid confusion with the original).
> The original is freeware.
>
> ![About box of the original RUNit 2.1 BETA-6a](images/original-about.png)

![The RunIt-NG menu](images/menu-en-light.png)

## 1. Getting started

1. Copy `RunIt-NG.exe` anywhere you like (optionally with the `lang` folder next to it for other languages).
2. Run it. A small icon appears in the notification area (the *tray*); on first start you get an example menu.
3. **Right-click on the outermost pixel of the right or left edge of the screen** — your menu opens.
4. **Left-click the tray icon** to open the settings window and build your own menu (chapter 3).

To start RunIt-NG together with Windows, tick *Start RunIt-NG with Windows* in the settings, or use
the same entry in the tray icon's right-click menu.

## 2. Opening a menu

| How | What happens |
|---|---|
| **Right-click on a screen edge** | opens the menu assigned to that edge. Each of the four edges is split in two halves (for example *Right edge, top half* and *Right edge, bottom half*), and each half can open a different menu. Works on every monitor. |
| **Right-click again on the edge** | closes the menu. |
| **Modifier + right-click on a window's title bar** | opens the menu assigned to *Title bar* (the modifier is Shift or Ctrl, your choice). |
| **Global hotkey** (optional, e.g. `ctrl+alt+r`) | opens a chosen menu at the mouse pointer. |
| **Ctrl+Shift + right-click anywhere** | opens the tray menu — useful if you hid the tray icon. |

Good to know:

- The "edge" is the very last row/column of pixels of the screen. If it is hard to hit, increase *Edge thickness* in the settings (3–5 px is comfortable).
- The right-click on an assigned edge is used by RunIt-NG and does not reach the program under the pointer (for example a taskbar docked at that edge). If that bothers you, tick *Edges also need the modifier*.
- Clicks in windows of programs running **as administrator** are not seen unless RunIt-NG runs as administrator too (a Windows restriction).

## 3. The settings window

Open it with a **left-click on the tray icon** (or *Settings…* in its right-click menu). It has two tabs.
Changes are applied with **Save**; **Cancel** (or closing the window) discards them.

### 3.1 Tab "Menus"

![Settings, Menus tab](images/setup-menus-en-light.png)

- **Menu set** — a *set* is one complete menu. You can have several (for example *Work*, *Games*) and assign each to a different edge. Use **New set** / **Delete set**; the **Name** box renames the current set.
- **The tree** lists the entries of the set, in menu order. It can contain three kinds of entries:
  - *programs* (also documents, folders, shortcuts, web addresses…),
  - *groups* (a sub-menu), and
  - *separators* (a line).
- **Add program…** adds an entry (you choose the file); **Add group** and **Add separator** do what they say.
  New entries are inserted after the selected one — or *inside* it, if a group is selected.
- **Up / Down** move the entry; **Into group** moves it into the group just above; **Out** moves it out of its group; **Remove** deletes it.
- **Selected entry** (right side) edits the entry:
  - *Title* — the text shown in the menu; *Program / document* — what to launch (**Browse…** to pick it);
  - *Arguments* — command-line arguments; *Start in* — working directory;
  - *Window* — Normal, Minimized or Maximized;
  - *Icon from* — optional file (exe, dll, ico) and *Index* for the icon; empty = the program's own icon. The square next to the title shows the icon you will get;
  - *Place the window after launch* — puts the new window at the given position and size.
- **Drag files from Explorer onto this window** to add them quickly.

### 3.2 Tab "Triggers and options"

![Settings, Triggers and options tab](images/setup-options-en-light.png)

- **Which menu opens where** — for each of the eight edge halves and for the title bar, pick the set to open (or *(none)*).
- **Show icons in menus / Large icons** — icons next to the entries.
- **Run the entry directly if a set has only one** — skips the menu.
- **Open the menu in the screen corner** — instead of at the pointer.
- **Hide the tray icon** — you can still open the tray menu with Ctrl+Shift+right-click.
- **Modifier key** — Shift or Ctrl, used for the title bar. **Edges also need the modifier** makes the edges require it as well.
- **Edge thickness (px)** — how many pixels wide the active edge is.
- **Global hotkey** and **Hotkey opens set** — for example `ctrl+alt+r`; at least one modifier (`ctrl`, `alt`, `shift`, `win`) plus one key (a letter, digit, `F1`–`F24`, `space`).
- **"Setup RunIt-NG…" entry** — adds a menu entry that opens the settings: *Hidden*, *At the top* or *At the bottom*.
- **Theme** — follow Windows, light or dark. **Language** — follow Windows, English, or any installed translation (both apply when you reopen the settings; use *Reload configuration* in the tray menu for menus).
- **Drop files on an active edge to add them** and **Start RunIt-NG with Windows**.

## 4. Adding files by drag and drop

While you drag a file from Explorer, thin invisible strips appear along every edge that has a menu assigned.
**Drop the file on the edge** where the menu lives and it is added at the end of that menu — a short beep confirms it.
(It is not possible while the settings window is open, and not from programs running as administrator.)

## 5. Importing your old RUNit configuration

Start RunIt-NG once from a command prompt (or a shortcut) with the **main** `.ini` file of the old RUNit:

```
RunIt-NG.exe --import "C:\path\to\runit.ini"
```

You get a summary (sets, entries, edge assignments). If it warns that **no edge is assigned**, you picked an additional set file instead of the main one.
If RunIt-NG is already running, use *Reload configuration* from the tray menu afterwards. A file named `runit.ini` next to the exe is imported automatically on first start.
Not carried over from the old program: menu background images, custom fonts/colours, "whole screen" mode.

## 6. Languages and themes

The program is in English; other languages are small text files in the `lang` folder next to the exe (or in `%APPDATA%\RunIt-NG\lang`).
An Italian translation is included. To make your own, run

```
RunIt-NG.exe --export-lang mylang.toml
```

then edit the values (never the keys) in the file, set `name` under `[meta]` to your language's name, and save it as `lang\<code>.toml` (for example `de.toml`).
Missing texts fall back to English. Keep texts about as short as the English ones: the window layout is fixed.

## 7. Where things are stored

| What | Where |
|---|---|
| Settings and menus | `%APPDATA%\RunIt-NG\config.toml` (a plain text file; the previous version is kept as `config.toml.bak`) |
| **Portable mode** | put a `config.toml` next to `RunIt-NG.exe` — it is used instead, nothing is written elsewhere |
| Translations | `lang\*.toml` next to the exe, or `%APPDATA%\RunIt-NG\lang` |
| Autostart | one value `RunIt-NG` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` |

You can edit `config.toml` with any text editor; choose *Reload configuration* from the tray menu afterwards.
To uninstall: exit from the tray menu, untick *Start RunIt-NG with Windows*, delete the exe and the `%APPDATA%\RunIt-NG` folder.

## 8. Troubleshooting

- **Nothing happens when I right-click the edge** — check *Which menu opens where*: the edge half you click must have a set assigned. Try *Edge thickness* 3–5, and make sure the pointer is really on the last pixel row/column (on a second monitor the edge between two monitors is *inside* the screens, not at their border with each other).
- **The menu does not open on some windows** — the program under the pointer runs as administrator: start RunIt-NG as administrator too.
- **"Hotkey could not be registered"** — another program already uses that combination; choose a different one.
- **The configuration looks broken** — copy `config.toml.bak` over `config.toml`, or delete `config.toml` to start again with the example menu.
- **An entry does nothing** — check *Program / document* (use **Browse…**); relative names such as `notepad.exe` work for programs found on the system path, but the entry's icon may be blank.
- **Only one copy runs** — starting RunIt-NG twice just tells you it is already running.

## 9. Tray menu

*Settings…* · *Open config.toml* · *Reload configuration* · *Start with Windows* (checked when on) · *Exit RunIt-NG*.
