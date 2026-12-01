# The desktop (experimental)

The desktop that Peeka draws itself: the wallpaper and the icons of the user's Desktop folder, one window per monitor, over
Explorer's desktop (it comes with the dock's one switch, see `dock.md` "The one switch"; its own value `shell_desktop_cover` is only an
override in the file; `docs/design/shell-host.md` has the windows, the z-order and the
scratch-folder rules). This file says what the desktop does **now**, item by item, and what it still does not do. Source:
`crates/rf-app/src/shell/desktop/` (the view), `crates/rf-core/src/desktop/` (the pure rules), `crates/rf-win/src/desktop/` (Win32).

Nothing changes for a user who has the switch off: no window, no watch, no thread, no read.

## Settings: Masaüstü (deneysel)

A page of its own between "Dock" and "Sayfa düzeni", marked with a small "Deneysel" pill in the page list and "(deneysel)" in its title
(the Dock page is marked the same way). Built like the Dock page: one list of entries (`desktop_page.rs`) that the page draws and the
Settings search reads.

| Setting | Field | Default |
|---|---|---|
| (no switch: the desktop comes with the Dock switch on the Dock page; the Masaüstü page says so in one line) | `shell_desktop_cover` (override, default true; false holds the desktop off) | with the dock |
| Masaüstü simgelerini göster: follow Windows / show / hide | `desktop_show_icons` | follow |
| Bu bilgisayar, Kullanıcı dosyaları, Ağ, Geri Dönüşüm Kutusu, Denetim Masası: follow Windows / show / hide each | `desktop_icon_this_pc`, `_user_files`, `_network`, `_recycle_bin`, `_control_panel` | follow |

* **Follow Windows** (the default) is exactly what the desktop did before: `HideDesktopIcons\NewStartPanel` and `Explorer\Advanced\HideIcons`
  decide. **Show** and **Hide** are this app's own choice, applied in memory on top of what Windows says
  (`rf_core::desktop::virtuals::apply`). **Windows' settings are never written**, so Explorer's desktop and ours may disagree after a
  choice; going back to "follow" brings them together again. (Open decision for the user: also writing Windows' values would keep the two
  in agreement, and would break the rule that nothing here writes the registry. Not done.)
* An organisation's `NoDesktop` policy still wins over every choice (tested).
* Where Windows has "show desktop icons" **off** (`HideIcons = 1`, as it has on the development PC, which also has This PC on), the cover
  desktop with every choice on "follow" shows no icon at all, files included, because Explorer's would not either. Setting
  "Masaüstü simgelerini göster" to "Göster" brings them back; it is the one switch to flip first on such a PC.
* A scratch folder shows no system icon unless the choice says "show" for it (then the Recycle Bin on it is the real one).
* Moved off other pages: only `shell_desktop_cover` (its row, with the same title, text and rules: it needs the dock to be switched on,
  and can always be switched off) left the Dock page, where it sat under "MASAÜSTÜ VE KABUK". That section is now "GÖREV ÇUBUĞU" and holds
  `shell_hide_taskbar` only. The developer page ("Geliştirici araçları") and the advanced page ("Gelişmiş") already held nothing of the dock,
  the desktop or the shell host (the Dock page commit took the block away); a test keeps it so.
* NOT on the page, on purpose: icon size, align to grid, auto arrange and the sort. They are the desktop's layout (`desktop-layout.json`),
  written by the process that draws the desktop (the dock's process, which never saves the settings); the page lives in the main app and a
  second writer of that file would lose what the first wrote. They are on the desktop's right-click menu and the page says so.

## The system icons

This PC, the user's folder, Network, the Recycle Bin, Control Panel. Complete icons:

| | |
|---|---|
| Picture | the shell's own, asked for the icon's state: the Recycle Bin has one for full and one for empty and is asked again when it flips (the old picture stays up until the new one has come; a plain glyph stands in before the first). The user's folder and the others are one picture each. |
| Notices a change | a directory watch on the user's bin folder (`X:\$Recycle.Bin\<SID>`) of every fixed drive that has one (`rf_win::desktop::binwatch`), debounced 300 ms; it works for a delete by any program, for a restore and for emptying. The watch exists only while the bin's icon is shown (none for a hidden icon). A bin folder that appears later (a drive's first delete creates it) is picked up at the next read, which every file operation of the app causes when it ends, and after our own Empty. A question the shell did not answer in time keeps the picture the bin had (it is never read as "empty"). No timer. |
| Name | the shell's localised name (loaded also for a scratch desktop now) |
| Opens (double click, Enter) | This PC and the Recycle Bin in our own windows (the Recycle Bin view included); the user's folder as the folder it is; Network in our window when the shell lets us list it; Control Panel is Explorer's own (an applet list: no file view of ours). In the dock's process the place is handed to the main Peeka, over its pipe when one runs (see below). |
| Menu | Recycle Bin: Open, Empty Recycle Bin (Windows asks first; dimmed when empty, in the protected preview and on a scratch desktop, whose bin icon is the user's real bin; Windows' own menu behind "more options" is not offered for it there either), Properties (Windows' Recycle Bin properties); This PC: Open, Properties (Windows' System page); user's folder: Open, Properties (our window, locked); Network: Open, Properties; Control Panel: Open. All with "Show more options" (Windows' own menu). Cut, Rename, Delete are dimmed. |
| Layout | placed, moved, selected like any icon; they can now also be moved to another monitor (below) |
| Drop | files dropped on the Recycle Bin are deleted to the bin through the app's delete (confirmation per the setting, Status Center, undo); the Public Desktop's files are refused as before |
| Protected | cannot be renamed, deleted, cut or have anything dropped into them (This PC, Network ...): a notice says why |

## What else the desktop does

* **Items**: the user's Desktop and the Public Desktop merged, hidden/system rules, watched; shortcuts show no extension and now carry a small
  arrow badge on the picture (our own drawing; not Windows' overlay).
* **Selection**: click, Ctrl, Shift, rubber band, arrows (column-major neighbours), Shift+arrows, Home/End, type-to-select, Ctrl+A.
* **Operations** (the app's own engines, with undo and the Recycle Bin): open, open many (asks above 15), copy/cut/paste, delete,
  Shift+Delete, new folder/text file, in-place rename (Explorer's rules), drag icons onto a folder/program/the bin, drag files out and in.
* **Item menu**: Open, Open with… (one file), Create shortcut (on the user's own Desktop, also for a Public Desktop item), Copy path, Properties
  (Specifics for system icons above), Windows' own menu behind "Show more options". What is in it for a given selection is
  `menu_plan::item_menu` (a tested table).
* **Menu of the empty desktop** (`menu_plan::background_menu`, a tested table) is Windows 11's own, in its order and grouping: **Görünüm >**
  (Büyük / Orta boyutlu / Küçük simgeler with a dot on the chosen one and the keys Ctrl+Shift+2 / 3 / 4, which work on the desktop | Simgeleri
  otomatik düzenle, Simgeleri kılavuz çizgisine hizala, each with a check mark when on | Masaüstü öğelerini göster, check mark), **Sıralama
  ölçütü >** (Ad, Boyut, Öğe türü, Değiştirme tarihi, a dot on the chosen one; choosing the chosen one turns the order round), **Yenile** |
  **Yeni >** (+ Windows' templates) | **Görüntü ayarları**, **Kişiselleştir** | **Terminalde Aç** | **Daha fazla seçenek göster >** (Windows' own
  menu). Ours, only when they can act, as one group directly under Yenile: **Yapıştır, Kısayol yapıştır, Geri al: Silme, Yinele: ...** (never in the
  protected preview). Nothing else is at the top level: "Peeka'da aç" is the first entry inside "Daha fazla seçenek göster". There is no
  paste button above the menu any more. The keys work on every layout: GPUI reports Turkish Q's Ctrl+Shift+2 as `ctrl-"` and Ctrl+Shift+4 as `ctrl-+`, so the desktop binds the form the layout types as well (`size_keys`). Where Shift+4 types `+` that chord is the same as Ctrl++, and on the desktop it is "Küçük simgeler" (as the menu says); Ctrl+= / Ctrl+- and Ctrl+wheel still zoom. The chosen sort key shows an arrow (up ascending, down descending) at the right of its row; choosing it turns the order round.
* **Names under the icons** are white with a shadow of five translucent black copies of the text (four at the diagonals, one lower): no blur,
  nothing per frame. `label_shadow` holds the numbers and the contrast arithmetic (at least 3.5:1 right beside the strokes on white, 7:1 on a
  mid grey, 15:1 on black, and on the selection fill of a light and a dark accent), the same in both themes. A selected icon has the quiet rounded
  fill only: the file list's accent bar (`selection_pill`) is not drawn on the desktop.
* **Opening a place** (double click, Enter) from the shell host writes the place to the running Peeka's pipe at once (0.16 ms measured)
  and starts `peeka.exe <place>` only when nothing answers (a start of the program measured 220 ms in a debug build just to forward the same
  line). `PEEKA_TRACE_OPEN=1` (set for BOTH processes) writes the marks to the log with the wall clock, so the double click in the host's log and the arrival / window in the main app's log subtract to the time the user waited; for a cold start `PEEKA_TRACE_START=1` in the started program's environment adds its own steps up to "first render". `crates/rf-win/examples/open_handover_probe.rs` is the probe of the hand-over alone (it starts a stand-in, not a window; it needs a `peeka.exe` to start, so it was not run in the review). What was NOT measured: a cold start (nothing running) and the time to a shown window, which also remains the program's own start-up.
* **Auto arrange** persists (it used to apply for one sort only): icons are laid out in the sort order and stay; one put down elsewhere does
  not land (a notice says why); sorting keeps it on; turning it off freezes the arrangement on the screen into the stored positions.
  **Show desktop icons** from the menu is kept in the layout file; the settings' "Gizle" cannot be undone from the menu (the item is dimmed).
* **Where new, pasted and dropped items land**: next to the pointer when the user asked with the mouse (right-click New / Paste shortcut /
  a drop on an empty place, Create shortcut stays at the first free cell): `rf_core::desktop::arrival::place_near` (tested with auto
  arrange on and off, a taken cell, free offsets, several arrivals). Ctrl+V, Ctrl+Shift+N and files another program made go to the first
  free cell as before, whatever was right-clicked earlier: the point belongs to one use of the menu (`menupoint`, tested), a key never takes it, and a press on an icon or a menu opened from the keyboard spends it.
* **Between monitors**: system icons and Public Desktop items (which cannot leave as files) are dropped on another monitor by the layout alone
  (`arrival::move_across`, tested); files of the user's own keep the system's drag as before, which already worked between the monitors'
  windows. The icons are not drawn while they cross (the other monitor's window shows them once the button is up).
* **Cost**: with the switch off, nothing. With it on: one more directory watch per fixed drive with a bin (idle), one state read of the bin
  (a shell call off the UI thread) per burst of changes, a handful of comparisons per tile per frame (the badge); the file list is untouched.

## Still missing

Must-have gaps a reader listed after comparing with Windows 11's desktop, and what became of each:

| Gap | State |
|---|---|
| Choice of the system icons | **done**, as an override only (Windows' values not written) |
| A Masaüstü settings page | **partly**: the page, the cover switch, show icons and the five choices are done; icon size, align to grid, auto arrange and the sort are **not** on the page (they are on the right-click menu; the page cannot write the layout file the host owns, and a second source of truth would drift). Needs a command channel from the main app to the host |
| Auto arrange, Show desktop icons in the menu | **done** |
| Recycle Bin picture and notice | **done** |
| Menu extras | **done** (Undo/Redo, Paste shortcut, Display settings, Personalize, Terminal) |
| New/pasted/dropped items at the pointer | **done** |
| Item menu gaps | **done** (Properties of system icons, Empty Recycle Bin, Create shortcut, Open with) |
| Every kind of icon between monitors | **done** for system icons and the Public Desktop's; no ghost on the target monitor |
| Shortcut arrows and the elevation shield | arrow **done**; the **shield is not** (it needs the program's manifest read off the UI thread; left out rather than half done) |
| Dragging with the right button; copy/move/link by modifier keys | **not done**: the right button still opens the menu, and Alt / Ctrl+Shift do not make shortcuts. Needs a drop menu (Copy here / Move here / Create shortcuts here / Cancel) and the link effect in the pointer hint |

The brief that produced this file carried only the must-have list: there was no "should" or "later" list to carry over.

Also not the same as Explorer's yet (from `shell-host.md`): plain folder pictures where Explorer previews the content; an icon whose Explorer row
is under our dock moves to a free cell above it; only the first virtual desktop shows our icons.

## Not run live

See the report of the increment: the real paths of Properties (shell verbs on `::{CLSID}`), Empty Recycle Bin, the bin watch, Open with,
Create shortcut and the cross-monitor drop have only been built and unit-tested over fakes or read-only probes.
