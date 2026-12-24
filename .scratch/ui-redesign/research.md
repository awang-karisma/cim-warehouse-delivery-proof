# Research: arranging Bukti Kirim's main window with GPUI Kit

Question: how should the main window's components be arranged so warehouse staff find it clear and easy to use, built from GPUI Kit components?

Scope: research only, no app code changed. The code is as on `dev` (`fd4954d`). The GUI was not driven; every statement about the current UI comes from reading the source.

Citation conventions:

- `src/...:N` is a line in this repo.
- `gpui-component-1.0.0/...`, `gpui-base-1.0.0/...`, `gpui-0.3.0/...` and `gpui-kit-1.0.0/...` are paths under `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`.
- Guideline claims cite the page URL they came from (fetched 2026-12-24).
- **Facts** sections only report what a source says. Proposals appear under **Recommendation** headings.

---

## Summary: the most important recommendations

1. **Add one always-visible status area and stop showing problems as red text.** A GPUI Kit `StatusBar` at the bottom would show upload state (a `Progress` bar plus "Mengunggah 3 dari 10 foto…") and an "Unggah sekarang" button for each archive. It would replace the permanent 130-character close hint (`src/shell/main_window.rs:278-288`, `locales/id.ftl:20`). Problems that stop uploads become an `Alert` banner with severity and an action, following Fluent's InfoBar guidance. They are not plain red `Label`s (`src/shell/main_window.rs:267-273`). See §4.1.2.
2. **Make Deliveries a real list/details screen.**
   - The `DataTable` should fill the window instead of being fixed at 320 px (`src/deliveries/table_view.rs:1004-1006`).
   - Opening a Delivery should no longer replace the whole table (`:996-997`).
   - Arrow keys must not open the detail. Today `TableEvent::SelectRow` fires on keyboard moves and opens it at once (`:360-363`, `gpui-component-1.0.0/src/table/state.rs:92-93`). Use Enter or double-click instead.
   - Add the Responsible Staff and Courier columns the spec asks for (`.scratch/delivery-proof/spec.md:79`).
3. **Give attention notices their own place, with one decision control per notice.**
   - Today identity and similar-name warnings are red text stacked under the "Unplaced photos" heading, with one button per (folder × Customer Post) combination (`src/deliveries/table_view.rs:765-990`, worst case at `:954-984`).
   - Instead, give each workspace a sub-tab with a count `Badge`: "Perlu perhatian (n)". Each notice becomes a card with a `Select` of candidate posts and one primary action.
4. **Build Customer Deliveries and Supplier Receipts from one shared workspace layout.** Both already reuse `DeliveriesView` (`src/supplier_view.rs:39`), but the shells around it differ:
   - The Customer page nests the upload panel and the table in `GroupBox`es (`src/shell/main_window.rs:108-136`).
   - The Supplier page repeats that with its own headings (`src/supplier_view.rs:67-77`).
   - An unconfigured Supplier page is a dead end with no action (`src/supplier_view.rs:58-65`).
   - The fix is one `ArchiveWorkspace` arrangement: header, banner, sub-tabs, toolbar, table/detail, plus an `Empty` state that has a "Buka Pengaturan" action.
5. **Redesign Photo Intake as a guided three-step task built on list/detail.**
   - Use the GPUI Kit `Stepper` instead of the hand-drawn step boxes, whose active step has a *danger* red border (`src/photo_organizer_view.rs:566-610`).
   - Add a group list on the left and a group editor on the right, with photo thumbnails.
   - Use a `DatePicker` for the date and a `Combobox`/`Select` for the Customer.
   - Replace the per-photo row of "Pindahkan ke grup N" buttons (`:1252-1274`) with a "Pindahkan ke grup ▾" `DropdownMenu` that acts on the selected photos.
   - Move the folder settings to Settings (`:1406-1470`).
6. **Turn Settings into a real settings page.** Today "Settings" reruns the whole first-setup wizard in place of the main window (`src/setup.rs:66-85`). Use GPUI Kit's `Settings`/`SettingPage`/`SettingGroup` (`gpui-component-1.0.0/src/setting/settings.rs:39`) with `Switch`, `Select`/`RadioGroup` and folder pickers. Keep the wizard for first launch only, and fix it:
   - one task per page;
   - `Select` for server, category and Proof Forum, with the raw ID inputs moved behind a `Collapsible` "advanced" section;
   - success messages no longer shown in danger red (`src/setup.rs:896-900`, `locales/id.ftl:178`).
7. **Translate what is untranslated, then fix colour semantics and target sizes.**
   - 50 of the 54 Supplier keys in `locales/id.ftl:348-401` are still English.
   - The token placeholder is hard-coded English (`src/setup.rs:165`).
   - GPUI Kit's own strings (calendar, dialog OK/Cancel) have no Indonesian: `gpui-component-1.0.0/locales/ui.yml` has no `id` entries and falls back to `en` (`gpui-component-1.0.0/src/lib.rs:128`).
   - The `xsmall` suggestion buttons are 20 px tall (`src/deliveries/details_editor.rs:204`, `gpui-component-1.0.0/src/button/button.rs:753`), below WCAG 2.2's 24 × 24 minimum.

Ranked by impact versus effort in §4.4. GPUI Kit gaps are in §2.3. Open questions are in §5, and a suggested `/prototype` is in §6.

---

## 1. The current UI (facts)

### 1.1 Window shell and navigation

- **Window.** 900 × 720, titled "Bukti Kirim" (`src/shell/mod.rs:352-364`). The first launch shows `SetupView`. Otherwise it shows `MainWindow` (`src/setup.rs:87-108`). `gpui_kit::open_window` wraps the view in `gpui_base::Root` (`gpui-kit-1.0.0/src/lib.rs:195-211`), so GPUI Kit's dialog, sheet and notification layers are available.
- **Navigation.** An underline `TabBar` with four tabs: Pengiriman, Supplier Receipts (untranslated), Foto Masuk, Pengaturan (`src/shell/main_window.rs:25-49`, `:88-106`). Below 320 px it collapses to a menu (`:91`). There is no keyboard shortcut and no attention indicator on the tabs.
- **Content.** One scroll view that scrolls both ways (`:250-277`), with a minimum width of 480 px on the archive pages (`:233-241`).
- **Errors.** `last_error` (e.g. the language failing to save) and the first upload problem of either archive appear as danger-coloured `Label`s above the page (`:221-224`, `:266-273`). They have no icon, title, action or dismiss control.
- **Footer.** Permanently shows the close-to-tray hint (`:278-288`), 130 characters in Indonesian (`locales/id.ftl:20`).

### 1.2 Deliveries workspace (Customer)

- **Layout** (`src/shell/main_window.rs:108-136`):
  - a `GroupBox` "Unggah" wrapping `UploadNowView`;
  - then a `GroupBox` "Pengiriman" wrapping `DeliveriesView`.
- **Upload panel** (`src/upload_now_view.rs:91-141`):
  - one primary "Unggah sekarang" button with a loading state;
  - one text line: the progress "Mengunggah {done} dari {total} foto: {name}, {date}" (`:71-88`), or the last result;
  - per-photo errors as plain labels.
  - There is no progress bar, although done/total is known (`:72-85`).
- **Toolbar** (`src/deliveries/table_view.rs:697-732`):
  - a Customer filter `Input` and a range `DatePicker`, each fixed at 240 px;
  - a spacer;
  - an outline "Pindai ulang" button with a loading state.
- **Table** (`:1003-1007`): `DataTable`, striped and small, inside a fixed `h(px(320.))` box.
  - Columns: Customer, Delivery Date, Photos, Pending, Status (`Tag`), Discord (link button) (`:69-86`, `:141-182`).
  - The Responsible Staff and Courier columns the spec requires are missing (`.scratch/delivery-proof/spec.md:79`).
  - Only Customer and Date sort (`:184-203`).
- **Empty state.** Centred muted text, "no deliveries" or "none match" (`:273-288`). It has no action.
- **Status line.** "Showing n of m", or scanning, or a scan error in red (`:734-763`).
- **Scan issues** (`:765-990`). Below the table, under the heading "Unplaced photos", one long column holds:
  - each Unplaced Photo's full path and reason (`:782-792`);
  - the similar-name lookup error (`:793-804`);
  - each similar-name warning, in red, with one button per candidate post plus "Create Customer" (`:805-851`);
  - each identity warning, in red, with buttons that depend on the problem (`:852-987`). For `MissingFolder` there is one button per (local Customer folder × candidate post) pair (`:954-984`), so the button count grows multiplicatively.
- **Opening a Delivery.** A row selection opens the detail and **replaces** the table, toolbar and issues (`:360-363`, `:637-671`, `:996-997`). `TableEvent::SelectRow` is documented as "Single click or move to selected row" (`gpui-component-1.0.0/src/table/state.rs:92-93`), so moving through rows with the arrow keys opens the detail on the first move.

### 1.3 Delivery detail

Everything is stacked in one column (`src/deliveries/detail_view.rs:195-203`):

1. A header: a ghost "Back" button and the title "Customer · date" (`:145-159`).
2. A `DescriptionList` summary: Customer, date, photos, pending, status `Tag` (`:101-137`).
3. The last upload error, if any (`:172-179`).
4. A primary "Open in Discord" button, or a muted "not uploaded" label (`:180-194`).
5. Free space (`FreeSpaceView`):
   - two sibling small buttons, "Periksa salinan di Discord" and "Kosongkan ruang…" (`src/deliveries/free_space_view.rs:296-316`);
   - an inline confirmation text with a danger "Hapus N foto" button and a ghost "Batal" (`:262-295`).
6. The gallery (`DeliveryGallery`):
   - a title and a ghost reload button;
   - a wrap of fixed-size thumbnails;
   - a click enlarges the photo inline below the grid (`src/deliveries/gallery_view.rs:105-158`, `:175-212`).
   - Thumbnails are plain `div`s with `on_click` (`:105-124`), so they are not focusable buttons.
7. Responsible Staff and Courier (`DeliveryDetailsEditor`, Customer Deliveries only):
   - each field is an `Input` 320 px wide with a row of `xsmall` ghost suggestion buttons (`src/deliveries/details_editor.rs:191-227`);
   - then a primary "Simpan" button and a status label (`:230-258`).
   - This editor comes *after* the gallery, the last item on a long page (`detail_view.rs:202-203`).

Other states: "gone from the Proof Folder" (`detail_view.rs:161-171`); gallery loading, failed and empty (`gallery_view.rs:186-197`).

### 1.4 Supplier Receipts

- **Unconfigured.** A muted English sentence telling staff to configure it in Settings, with no button (`src/supplier_view.rs:58-65`, `locales/id.ftl:354`).
- **Configured.** `GroupBox` "Supplier upload" with an `UploadNowView`, then `GroupBox` "Supplier Receipts" with a supplier `DeliveriesView` (`src/supplier_view.rs:67-77`). It uses the same table and detail. The details editor is skipped (`detail_view.rs:84-86`).
- **Differences from Customer.** The Customer page draws a border under the upload box (`main_window.rs:131-133`) and the Supplier page does not. Both pages repeat the archive name as a GroupBox title under a tab that already says it.

### 1.5 Photo Intake (Organization Session)

- **Page.** One `GroupBox` "Foto Masuk" (`src/photo_organizer_view.rs:1472-1529`) containing:
  1. **Two mode buttons.** "Foto Masuk" and "Foto Ditahan", one primary and one outline (`:1475-1499`).
  2. **Folder settings** (`:1406-1470`, shown on the intake mode every time):
     - each folder with "Pilih" and "Hapus" buttons;
     - the rolling gap as "− 5 menit" / "+ 5 menit" buttons.
  3. **Session steps** (`:566-610`):
     - three hand-drawn boxes "1. Tinjau grup · Saat ini";
     - the *current* step's border uses `theme().danger` (`:603-606`);
     - not the GPUI Kit `Stepper`.
  4. **Review section** (`:400-565`):
     - the primary "Pindai" button (`:426-437`);
     - a count line;
     - a `uniform_list` at most 8 rows tall (`:560`) of group headings, full file paths, raw timestamps, warnings and GPS text, each path row with a "Salin jalur" button (`:544-555`).
  5. **Session controls** (`:659-1394`):
     - one shared Customer `Input` with "Periksa Pelanggan yang mirip", a Date text `Input` and a Staff `Input` with "Tetapkan Staf Penanggung Jawab sesi" (`:904-998`);
     - a blockers list (`:612-657`);
     - then one bordered card per group (`:1000-1288`): a summary line, buttons for candidate Customers and "Buat Pelanggan", "Tetapkan tanggal", "Tetapkan staf khusus grup", candidate posts, "Tahan grup" and "Gabung".
     - **Inside each group card, every photo is a row** with "Tahan foto ini", "Pisahkan sebelum foto ini" and **one "Pindahkan ke grup N" button per other group** (`:1219-1285`). With *g* groups and *p* photos that is about *p·(g+1)* buttons.
  6. **Final review** (`:716-892`): summary lines, blockers in red, then "Kembali" and a primary "Konfirmasi dan pindahkan foto". The confirm button is disabled while blockers exist (`:795`).
- **No thumbnails.** Photos appear only as file paths (`:479`, `:1223`).
- **Dates and times are not localized.** They appear as `Date::to_string()` (ISO) and raw timestamps (`:468-471`, `:485`, `:1005-1008`), not in the `format_date` style used in Deliveries (`src/deliveries/table_view.rs:57-60`).
- **Error strings.** Session errors arrive as English strings and are matched literally to catalog keys (`:48-85`). Unmatched lines are shown as-is (`:81`). This goes against the spec's "core errors carry a message key" (`.scratch/delivery-proof/spec.md:154`).

### 1.6 Settings and first-setup wizard

- **Settings tab** (`src/shell/main_window.rs:115-121`, `:138-208`): three stacked `GroupBox`es.
  - "Pengaturan": an "Ubah pengaturan" button and a toggle button whose *label* carries the state, "Mulai bersama komputer: Aktif" (`:155-187`). A failed toggle is only logged, with no feedback to staff (`:179-182`).
  - "Bahasa": two outline buttons, the active one `selected` (`:138-153`).
  - "Tentang": a `DescriptionList` with version, commit and build date (`:189-208`).
- **"Ubah pengaturan"** emits `OpenSettings`. `AppRoot` then swaps the whole main window for a fresh `SetupView` (`src/setup.rs:66-85`).
- **Wizard** (`src/setup.rs:870-931`):
  - a `Stepper` with six steps: Bahasa, Folder Bukti, Token bot, Undang bot, Tujuan Discord, Mulai bersama komputer;
  - a `GroupBox` titled just "Pengaturan" around the step content (`:892-894`);
  - one status label, **always danger-coloured**, even for "Token bot valid." and "Pengaturan tersimpan." (`:896-900`, `locales/id.ftl:178`, `:194`);
  - Back and Next/Save buttons. Next does not check the step (`:913-928`). Validation happens only on Save (`:536-665`).
- **Steps that mix tasks.** The folder step also holds the optional Supplier folder and a bare Supplier Proof Forum ID `Input` (`:688-714`). The Discord step lists servers, categories and forums as rows of outline buttons, then shows the raw server ID and forum ID `Input`s as well (`:746-848`).
- **Hard-coded English.** The token `Input` placeholder "Discord bot token" (`:165`).

### 1.7 Tray and attention notices

- **Tray menu.** Only "Tampilkan jendela" and "Keluar" (`src/shell/tray.rs:136-150`).
- **Tray tooltip.** Idle, uploading or problem, or the attention texts joined with " — " and cut to 127 UTF-16 units (`:88-134`).
- **Tray icon.** A single drawn icon with no status variant (`:172-200`).
- **Opening the window from the tray.** Double-click only on Windows (`:152-170`).
- **Attention.** Organizer attention (held photos, or a draft with groups, duplicates or failures) and Customer identity attention are recomputed every 300 s and after scans (`src/shell/mod.rs:74-85`, `:191-270`; `src/shell/attention.rs:50-69`).
- **New attention** sends an OS notification through `notify_rust` (`attention.rs:146-156`), throttled per message to one a minute (`:125-140`).
- **Fallback.** If neither the OS notification, nor the window, nor the tray is available, the next window open shows a `window.prompt` modal (`attention.rs:163-169`, `src/shell/mod.rs:315-322`, `:378-388`).
- **No in-app indicator.** Inside the window, attention appears only as content in Deliveries or Photo Intake. The notice text "Buka Pengiriman untuk meninjau pemberitahuan" points staff at the Deliveries tab (`locales/id.ftl:265`), which has no marker.

### 1.8 Strings and the bilingual UI

Indonesian is the default. Measured from the catalogs, typical button and label strings run 10–50% longer than English, more for the longer ones:

| Key | English | Indonesian |
|---|---|---|
| `upload-now-button` | 10 | 15 |
| `deliveries-filter-customer` | 18 | 24 |
| `free-space-verify-button` | 20 | 26 |
| `identity-keep-discord` | 17 | 24 |
| `intake-session-staff` | 29 | 35 |
| `deliveries-column-delivery-date` | 13 | 18 |
| `deliveries-status-pending` | 7 | 15 |

Fixed widths that these strings must fit:

- the filter `Input` and `DatePicker`, 240 px (`table_view.rs:702`, `:706`);
- the date column, 170 px (`:156`);
- the detail label column, 180 px (`detail_view.rs:108`);
- the editor inputs, 320 px (`details_editor.rs:223`).

Microsoft's list-view guidance is to "include an additional 30 percent (up to 200 percent for shorter text) for any text … that will be localized" (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views).

Untranslated in `locales/id.ftl`: lines 348-401, the Supplier block ("Supplier Receipts", "Upload supplier receipts", "Arrival date", "Pending", "Error", "Open", …): 50 of its 54 keys are identical to the English; only `supplier-upload-progress`, `supplier-permissions-checking`, `supplier-permissions-missing` and `supplier-forum-check-failed` (`:353`, `:361-363`) are translated. GPUI Kit's built-in strings have no `id` locale either (§2.3).

### 1.9 UX problems found

| # | Problem | Evidence |
|---|---|---|
| P1 | Upload problems and app errors are plain red text with no severity icon, title or fix action. Uploads that stopped look the same as a language-save error. | `src/shell/main_window.rs:266-273` |
| P2 | No persistent status area. Upload progress is a text line inside a GroupBox on one tab only, and the Supplier progress is on another tab. The footer is spent on a permanent hint. | `src/upload_now_view.rs:91-141`; `src/shell/main_window.rs:278-288` |
| P3 | The table is fixed at 320 px regardless of window height. A selection replaces it, so list and detail are never seen together. | `src/deliveries/table_view.rs:1004-1006`, `:996-997` |
| P4 | Keyboard: arrow keys open the detail (SelectRow); gallery thumbnails are not focusable; no shortcuts exist. | `table_view.rs:360-363`; `gallery_view.rs:105-124`; no `actions!` or key bindings anywhere in `src/` |
| P5 | Identity and similar-name decisions are hidden below the table under an "Unplaced photos" heading, in red, as button walls whose size grows with folders × posts. | `table_view.rs:765-990`, `:954-984` |
| P6 | The detail page puts the editable fields last, after the gallery. The destructive free-space buttons sit high up next to the "check" button with equal weight. | `detail_view.rs:195-203`; `free_space_view.rs:298-315` |
| P7 | Customer and Supplier pages wrap the same view differently. The unconfigured Supplier page has no action. Too many stacked GroupBoxes repeat the tab name. | `main_window.rs:108-136`; `supplier_view.rs:58-77` |
| P8 | Photo Intake shows folder settings on every visit. The stepper is hand-drawn with a danger border. Photos are paths without thumbnails. Per-photo button rows grow with the group count. Dates are text inputs and raw ISO strings. | `photo_organizer_view.rs:1406-1470`, `:566-610`, `:1219-1285`, `:904-977`, `:468-485` |
| P9 | Photo Intake's primary "Konfirmasi" is disabled while blockers exist. The blockers are listed, but away from the groups they refer to. | `photo_organizer_view.rs:771-795`, `:612-657` |
| P10 | Settings re-runs the six-step wizard in place of the main window to change one value. Start-on-boot is a button whose label carries the state, and its failure gives no feedback. | `setup.rs:66-85`; `main_window.rs:155-187` |
| P11 | Wizard: every status line is red, including success. Steps mix tasks (Supplier on the folder step). Raw ID inputs sit next to the pickers. Next does not validate. | `setup.rs:896-900`, `:688-714`, `:811-812`, `:913-928` |
| P12 | Untranslated strings: the Supplier block, the token placeholder, GPUI Kit component strings, and organizer errors that miss the match table. | `locales/id.ftl:348-401`; `setup.rs:165`; `photo_organizer_view.rs:81` |
| P13 | Target size: the `xsmall` suggestion buttons are 20 px tall. | `details_editor.rs:204`; `gpui-component-1.0.0/src/button/button.rs:753` |
| P14 | The tray icon never changes, so a stopped upload is visible only in the tooltip. The menu has no "Unggah sekarang". | `tray.rs:136-150`, `:172-200` |

---

## 2. What GPUI Kit 1.0.0 offers (facts)

### 2.1 How `gpui-kit` packages it

- `gpui-kit = "=1.0.0"` (`Cargo.toml:9`) depends on `gpui =0.3.0`, `gpui-base 1.0.0`, `gpui-component 1.0.0` and `gpui-kit-assets` (`gpui-kit-1.0.0/Cargo.toml:343-363`).
- It re-exports them as follows (`gpui-kit-1.0.0/src/lib.rs:1-20`, `:104`, `:138`, `:181`, `:184`):
  - `gpui_kit::*` is GPUI;
  - `gpui_kit::base` is gpui-base;
  - `gpui_kit::component` is gpui-component;
  - `gpui_kit::assets` is the assets crate.
- `gpui_kit::open_window` wraps the root view in `base::Root` (`:195-211`).
- gpui-component registers a root plugin that hosts dialogs, sheets and notifications (`gpui-component-1.0.0/src/root.rs:1-22`). Overlays therefore work without extra setup.
- The component crate ships a translation catalog, `locales/ui.yml`, loaded with `fallback = "en"` (`gpui-component-1.0.0/src/lib.rs:128`). The app sets it with `gpui_kit::component::set_locale` (`src/shell/mod.rs:46`).
- The only example is `gpui-kit-1.0.0/examples/data_table_workflows.rs`: column filters, collapsible groups and inline editing on a `DataTable`. gpui-component has no `examples/` or story crate in this release.

### 2.2 Components relevant here

Paths are relative to `gpui-component-1.0.0/src/` unless marked.

| Need | Component (API) | Source |
|---|---|---|
| Left navigation | `Sidebar::new().collapsible(SidebarCollapsible::{Icon,Offcanvas,None}).header(..).footer(..).child(SidebarGroup/SidebarMenu)`. `SidebarMenuItem::new(label).icon().active().on_click().suffix(\|w,cx\| Badge..)`. `SidebarToggleButton`. Menus share one Tab stop, with arrow keys, Home and End. | `sidebar/mod.rs:38-60`, `:240-316`; `sidebar/menu.rs:80-81`, `:287-323`, `:454-604`; `sidebar/group.rs:13-56`; `sidebar/header.rs:12`; `sidebar/footer.rs:11` |
| Tabs / sub-navigation | `TabBar::new(id).underline()/pill()/segmented()/outline().selected_index().prefix().suffix().menu(bool)`; `Tab::new().label().icon().prefix().suffix().disabled().on_click()` | `tab/tab_bar.rs:52-207`; `tab/tab.rs:541-710` |
| Data table | `DataTable::new(&state).stripe().bordered().accessibility_label()`, with a keyboard focus ring by default. `TableState::new(delegate).row_selectable().sortable().col_resizable().frozen_rows().scroll_to_row().set_selected_row()`. `TableEvent::{SelectRow, DoubleClickedRow, RightClickedRow, ColumnWidthsChanged, …}`. `TableDelegate::{column, render_td, perform_sort, context_menu, render_empty, loading, render_loading, cell_label, row_label}`. `Column::new(key,name).width().min_width().fixed_left().resizable().sortable().text_right()`. The README advertises virtual scrolling. | `table/data_table.rs:101-219`, `:418-427`; `table/state.rs:91-136`, `:394-975`; `table/delegate.rs:18-309`; `table/column.rs:10-252`; README "Data Tables" |
| Resizable split (list/details) | `h_resizable(id)` / `v_resizable`, `resizable_panel().size().size_range().visible()`, `ResizablePanelGroup` | `resizable.rs:29-51`; `lib.rs:116-118`; `gpui-base-1.0.0/src/resizable/mod.rs:27`, `panel.rs:28-291` |
| Dock (draggable panels) | `dock` module (panels, tab panels) | `dock/` |
| List | `ListState::new(delegate).searchable().selectable()`, `ListDelegate`, `ListItem::new().selected().suffix().on_click()`, `ListEvent`. Also `v_virtual_list`/`h_virtual_list` and GPUI's `uniform_list`. | `list/list.rs:47-275`; `list/delegate.rs:13`; `list/list_item.rs:27-133`; `lib.rs:124` |
| Form layout | `Form::vertical()/horizontal().label_width().columns().child(Field).footer()`; `Field::new().label().description().error().required()` | `form/form.rs:15-101`; `form/field.rs:84-239` |
| Text input | `Input::new(&InputState).cleanable().mask_toggle().prefix().suffix().disabled()`; `Input::list(&ListState)` for autocomplete suggestions; `NumberInput` with stepper buttons | `input/input.rs:224-542`, `:408`; `input/number_input.rs:21-91` |
| Date | `DatePicker::new(&DatePickerState::new()/range()).date_format().number_of_months().disabled_matcher()`; presets; `DatePickerEvent::Change` | `time/date_picker.rs:41-353`, `:553-611` |
| Select / dropdown | `Select` + `SelectState` (searchable, `set_selected_value`, `placeholder`, `cleanable`, `empty`); `Combobox` + `ComboboxState` (multiple, searchable, query); `DropdownMenu` trait; `PopupMenu` with `PopupMenuItem::{new,separator,submenu,checked,danger,disabled}`; `DropdownButton` | `select.rs:74-783`; `combobox.rs:115-840`; `menu/dropdown_menu.rs:12-72`; `menu/popup_menu.rs:46-344`; `button/dropdown_button.rs` |
| Toggles | `Switch::new().checked().label().on_change()`; `Checkbox` (indeterminate); `Radio`, `RadioGroup::vertical()/horizontal().selected_index()`; `ButtonGroup` (segmented buttons) | `switch.rs:17-142`; `checkbox.rs:23-143`; `radio.rs:23-374`; `button/button_group.rs:16-121` |
| Settings page | `Settings::new().searchable().sidebar_width().page(SettingPage)`; `SettingPage::new().title().icon().group(SettingGroup)`; `SettingGroup::new().title().description().item(SettingItem)`; fields for bool, dropdown, number, string and custom elements | `setting/settings.rs:39-154`, `:532-640`; `setting/page.rs:27-111`; `setting/group.rs:18-95`; `setting/item.rs:53-222`; `setting/fields/` |
| Dialog / modal | `window.open_dialog(cx, \|dialog, ..\| ..)`, `Dialog::new().title().content().footer().button_props().on_ok().on_cancel().width().keyboard()`; `open_alert_dialog` with `AlertDialog::new().confirm().title().description().ok_text().ok_variant().cancel_text().icon()` | `window_ext.rs:75`, `:101`; `dialog/dialog.rs:48-104`, `:336-596`; `dialog/alert_dialog.rs:67-323` |
| Sheet / drawer | `window.open_sheet(cx, ..)`/`open_sheet_at(placement, ..)`; `Sheet::new().title().footer().size().resizable().overlay()` | `window_ext.rs:13-33`; `sheet.rs:59-157` |
| Toast / notification | `window.push_notification(..)`; `Notification::info/success/warning/error().title().action().autohide(false).on_click()`. `.delivery(InApp \| System \| InAppAndSystem)` / `.system()` posts to the OS notification centre. On Windows the app must call `App::set_app_identity` first. | `window_ext.rs:123-136`; `notification.rs:38-77`, `:114-357` (platform note at `:290-305`); `gpui-0.3.0/src/app.rs:2213-2229` |
| Banner / inline alert | `Alert::info/success/warning/error(msg).title().icon().banner().on_close().visible()` | `alert.rs:19-177` |
| Status bar | `StatusBar::new().left(..).right(..).child(..)` | `status_bar.rs:10-65` |
| Toolbar | `Toolbar::new(id)` with roving arrow-key focus; `ToolbarGroup::new().label()` | `toolbar.rs:42-158` |
| Badge / tag | `Badge::new().count().dot().max().icon()`; `Tag::primary/secondary/success/warning/danger/info().outline().rounded_full()` | `badge.rs:30-83`; `tag.rs:9-217` |
| Progress / spinner / skeleton | `Progress::new().value().loading().accessibility_label()`; `ProgressCircle`; `Spinner::new()`; `Skeleton::new()` | `progress/progress.rs:15-68`; `progress/progress_circle.rs:17-72`; `spinner.rs:10-47`; `skeleton.rs:10-25` |
| Stepper | `Stepper::new(id).selected_index().items(StepperItem::new().icon().disabled()).vertical().on_click()` | `stepper/stepper.rs:15-90`; `stepper/item.rs:15-59` |
| Breadcrumb | `Breadcrumb` + `BreadcrumbItem::new().on_click().disabled()` | `breadcrumb.rs:12-155` |
| Empty state | `Empty::new().header(EmptyHeader::new().media(EmptyMedia).title().description()).content(actions)` | `empty.rs:8-326` |
| Tooltip / hover card / popover | `.tooltip(..)` on buttons, `Tooltip::new().key_binding()`; `HoverCard`; `Popover::new().trigger().content()` | `tooltip.rs:40-87`; `hover_card.rs:19-114`; `popover.rs:111-293` |
| Context menu | `ContextMenuExt` (`.context_menu(..)` on elements); `TableDelegate::context_menu`; `SidebarMenuItem::context_menu` | `menu/context_menu.rs:60-203`; `table/delegate.rs:148`; `sidebar/menu.rs:624` |
| Scrolling | `ScrollableElement` (`.overflow_y_scrollbar()` and similar), `Scrollable` | `scroll/scrollable.rs:16-101` |
| Grouping / disclosure | `GroupBox` (variants, title, footer); `DescriptionList`; `Collapsible`; `Accordion` + `AccordionItem` | `group_box.rs:11-116`; `description_list.rs:11-200`; `collapsible.rs:11-45`; `accordion.rs:22-245` |
| Images | `Carousel` with `CarouselContent/Item/Previous/Next/Pagination`; GPUI's `img()` (already used) | `carousel/carousel.rs:28-883` |
| Accessibility helpers | `LiveRegion` (announces status changes to Narrator); `Kbd::binding_for_action()` to show shortcuts | `live_region.rs:7-49`; `kbd.rs:11-134` |
| Theme | `Theme::change(ThemeMode, ..)`, `Theme::sync_system_appearance(..)`, `ThemeMode`, semantic colours (`danger`, `warning`, `success`, `info`, `ring`, `sidebar*`, …), `font_size`, `radius` | `theme/mod.rs:162-419`, `:846`; `theme/theme_color.rs:81-241` |

Control heights, for target size: buttons are `XSmall` 20 px (`h_5`), `Small` 24 px (`h_6`), and `Medium`/`Large` 32 px (`h_8`) (`gpui-component-1.0.0/src/button/button.rs:751-765`).

### 2.3 Gaps and limits for this app (facts, with consequences)

- **No Indonesian in GPUI Kit's own strings.** `locales/ui.yml` has 132 `en` entries and none for `id`. Examples are `Calendar.week.*`, `DatePicker.placeholder` and `Dialog.ok` (`gpui-component-1.0.0/locales/ui.yml:29-40`, `:296-310`, `:579-585`). The fallback is `en` (`src/lib.rs:128`). The DatePicker calendar and default dialog buttons therefore show English, even with `set_locale("id")`. The workaround is to always pass explicit `ok_text`/`cancel_text`/`placeholder`. Calendar weekday and month names need an upstream `id` translation or a fork.
- **No image-grid or gallery component.** There is no virtualised thumbnail grid with selection or focus. `grid_layout` is a draggable dashboard layout (`grid_layout.rs:1-6`, `:40`), and `Carousel` shows one item at a time. The Delivery gallery and an intake thumbnail grid stay hand-built from `div` + `img()`, so they need their own focus handling and keyboard support.
- **No drag-between-lists component** for moving photos between Photo Review Groups. GPUI has drag primitives; a "move to group" menu avoids needing one.
- **No tray, and no taskbar overlay or progress.** GPUI has no tray (ADR 0003). The tray stays on `tray-icon`, and status icons there are app work (`src/shell/tray.rs:172-200`).
- **Disabled commit buttons.** `Button::disabled` exists. The guidance below advises against disabling a commit button without an obvious reason; that is a usage choice, not a gap.
- **OS notifications through GPUI Kit** (`Notification::delivery(System)`) need `set_app_identity` on Windows (`notification.rs:290-305`). The app does not call it today (no match in `src/`). Whether it can replace `notify_rust` on the office PC is a manual Windows check.

---

## 3. Desktop UX guidance (facts, cited)

**Navigation.**

- Fluent NavigationView recommends *top* navigation when "You have 5 or fewer top-level navigation categories that are equally important". It recommends *left* navigation for "5-10 equally important top-level navigation categories" or when "You want navigation categories to be very prominent".
- Settings is an optional pane-footer item. Footer menu items sit "at the end of the navigation pane".
- Content margins are 24 px, or 12 px in minimal mode.
- Narrow windows should switch from Top to LeftMinimal rather than collapse items into overflow.
- https://learn.microsoft.com/en-us/windows/apps/design/controls/navigationview
- GNOME HIG: a sidebar suits apps where users "frequently move between locations", ordered by usefulness. https://developer.gnome.org/hig/patterns/nav/sidebars.html

**List/details.**

- Use "stacked" (drill-down, one pane at a time) at 320–640 epx of available width and "side-by-side" at 641 epx or wider.
- In side-by-side, the list shows the selection and selecting an item updates the details pane.
- https://learn.microsoft.com/en-us/windows/apps/design/controls/list-details

**Data tables (list views).**

- Put the identifying column first and long variable data last.
- Right-align numbers and left-align text and dates.
- First header click sorts ascending, the second descending.
- "Avoid presenting empty list views"; initialize the list with instructions.
- Show 3–20 rows.
- "Make double-click behavior redundant": there should always be a button or context-menu command with the same effect.
- Make sort and column settings persist.
- Add about 30% width for localized text.
- https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views

**Wizards.**

- "One wizard, one task."
- "Don't use wizards to combine independent tasks."
- Use a commit button with "a specific response to the main instruction (for example, Print, Connect, or Start)", not "Next" or "Finish".
- "Avoid disabling a positive commit button… give a helpful error message".
- "Preserve user selections through navigation".
- Every page has a main instruction.
- Use inline errors for control-specific problems.
- https://learn.microsoft.com/en-us/windows/win32/uxguide/win-wizards

**Progressive disclosure.**

- Show essential information and reveal detail on demand.
- Risks are discoverability and stability.
- Use labels like "More/Fewer options" or "Show/Hide details". Remove, don't disable, disclosure controls that don't apply.
- https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-progressive-disclosure-controls

**Status and notifications.**

- **InfoBar** is for "app-wide status messages … highly visible yet non-intrusive". It stays until closed or resolved, with severity Error, Warning, Success or Default, and an optional action button.
  - Examples: "Internet connectivity lost", or an error "when triggered automatically, not related to specific user action".
  - "Icons and color should not be the only UI components signifying meaning".
  - Messages vary in length by language.
  - Don't let the bar flash in and out.
  - https://learn.microsoft.com/en-us/windows/apps/design/controls/infobar
- **GNOME banners** are for "persistent states" and not for "events, one-time messages, or short-lived states" (use toasts for those). https://developer.gnome.org/hig/patterns/feedback/banners.html
- **Progress controls.**
  - Use a determinate ProgressBar "during an operation whose duration is known" that does not block interaction.
  - Use an indeterminate ProgressRing when the user must wait.
  - For background work of minimal interest, "use text".
  - https://learn.microsoft.com/en-us/windows/apps/design/controls/progress-controls
- **App notifications.** They "should not be noisy". "Too many interruptions leads to users turning off this critical communication channel". Clicking one should launch the app "in the notification's context". https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/app-notifications-ux-guidance
- **Notification area (tray).**
  - Use icon overlays for warning, error or disabled status.
  - "Don't flash the icon".
  - The tooltip is "Program name - Status summary".
  - A left single-click should "Display whatever users most likely want to see".
  - The context menu has a bold default "Open", then commands, then "Exit".
  - Background tasks get Suspend/Resume.
  - For a feature with "desktop presence", show status "in the program's status bar".
  - https://learn.microsoft.com/en-us/windows/win32/uxguide/winenv-notification

**Dialogs and destructive actions.**

- Use dialogs for "confirmation … before an action can be completed".
- Button text should be "specific responses" to the main instruction.
- There must be at least one safe button (Close/Cancel), and Esc maps to it.
- Don't use dialogs for errors contextual to one place on the page.
- The default button responds to Enter and gets focus.
- https://learn.microsoft.com/en-us/windows/apps/design/controls/dialogs-and-flyouts/dialogs

**Empty states.** A placeholder needs a heading that "communicates the empty state and provides guidance", an optional description, and optional actions "such as adding content or starting a setup assistant". https://developer.gnome.org/hig/patterns/feedback/placeholders.html

**Keyboard.**

- Use a logical tab order and arrow-key "inner navigation" inside groups.
- Put initial focus on the primary action, but not on a destructive one ("don't set focus to the delete button").
- Enter activates; Esc cancels transient UI and "does not close, or back navigate through, app UI".
- F6 cycles between panes.
- Ctrl accelerators are for frequent commands, and Alt access keys are localized.
- https://learn.microsoft.com/en-us/windows/apps/design/input/keyboard-interactions

**Contrast, text and target size.**

- Text contrast is at least 4.5:1. Don't rely on high-contrast mode. Test with Windows text scaling. https://learn.microsoft.com/en-us/windows/apps/design/accessibility/accessible-text-requirements
- Fluent touch targets are about 40 × 40 px (7.5 mm). Use larger targets and more spacing for frequent or high-consequence actions. https://learn.microsoft.com/en-us/windows/apps/design/input/guidelines-for-targeting
- WCAG 2.2 SC 2.5.8: "at least 24 by 24 CSS pixels", or spaced so 24 px circles don't intersect. https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html

---

## 4. Recommendations

Everything in this section is **Recommendation**. Indonesian labels are shown as staff would see them by default. New strings need keys in both catalogs (AGENTS.md "UI text").

### 4.1 App-wide

#### 4.1.1 Navigation shell

**Recommendation: a left `Sidebar`, not collapsible (`SidebarCollapsible::None`), about 220 px wide, with workspaces in workflow order and Settings in the footer.**

Four destinations would also fit Fluent's "5 or fewer → top" rule (§3). A sidebar is still recommended because:

- It gives each workspace room for an attention `Badge` (`SidebarMenuItem::suffix`, `sidebar/menu.rs:592`) next to long Indonesian labels.
- It moves Settings to the footer, as NavigationView does.
- It gives the status area a permanent home in the sidebar footer, visible on every page.

```
┌──────────────────────┬──────────────────────────────────────────────────┐
│ Bukti Kirim          │  [Alert banner: uploads stopped … [Buka Pengaturan]]
│                      │──────────────────────────────────────────────────│
│ ▸ Foto Masuk     (3) │                                                  │
│ ▸ Pengiriman     (1) │            workspace content                     │
│ ▸ Barang Supplier    │                                                  │
│                      │                                                  │
│                      │                                                  │
│──────────────────────│                                                  │
│ ⚙ Pengaturan         │                                                  │
├──────────────────────┴──────────────────────────────────────────────────┤
│ ● Mengunggah 3 dari 10 foto: Puskesmas Ubung, 17 Desember 2026 ▓▓▓░░░░  │
│                                     Terakhir: 10.42   [Unggah sekarang]  │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Components:**
  - `Sidebar`, `SidebarHeader`, `SidebarMenu`/`SidebarMenuItem`, `SidebarFooter` (`sidebar/`);
  - `Badge::count` as the item suffix (`badge.rs:30-83`);
  - `h_flex` with the content `div` set to `flex_1`.
  - Use 24 px content padding, per NavigationView.
- **Cheaper alternative** (low effort, rank 8b in §4.4): keep the `TabBar` (`main_window.rs:88-106`). Put a `Badge` in `Tab::suffix` (`tab/tab.rs:698`) and move Settings to `TabBar::suffix` as a ghost icon button.
- **Order.** Foto Masuk → Pengiriman → Supplier, the order staff work in (dump, organize, upload, check). The default landing page is an open question (§5).
- **Window size.** At the current 900 px default, a 220 px sidebar leaves about 680 px of content. That is just above Fluent's 641 epx side-by-side threshold, which matters for §4.2.1.

#### 4.1.2 Status area for uploads and problems

**Recommendation: two layers.**

1. **Bottom `StatusBar`** (`status_bar.rs:33`), always visible, replacing the close-hint footer (`main_window.rs:278-288`):
   - **left:** one segment per configured archive, each with a `Spinner` or a determinate `Progress` (`progress/progress.rs:15`) and the existing progress message (`upload_now_view.rs:71-88`);
   - **right:** the time of the last finished pass, and a single "Unggah sekarang" button that runs every configured archive. Alternatively a `DropdownButton` with per-archive items; see §5.
   - Wrap the text in `LiveRegion` (`live_region.rs:40`) so Narrator announces "Unggahan selesai".
   - This follows Fluent: a determinate bar for known duration that doesn't block, and status-bar status for a program with desktop presence (§3).
2. **`Alert` banner** (`alert.rs:62`, `.banner()` at `:142`) at the top of the content area for persistent states:
   - `Alert::error` with title "Unggahan berhenti" and the problem text for `upload_problems`;
   - an action `Button` such as "Buka Pengaturan" or "Coba lagi";
   - not closable while the problem lasts.
   - Show `last_error` as `Alert::warning` with an `on_close` control.
   - This follows InfoBar and GNOME-banner guidance: persistent and actionable, colour plus icon plus text, no flashing. To avoid flicker, show and hide only on state change.

Move the close-to-tray hint into a one-time in-app `Notification` the first time the window is closed (an open question), and into the Settings → Tentang page.

#### 4.1.3 Notification strategy alongside the tray

| Situation | Channel |
|---|---|
| Upload pass finished, details saved, session confirmed, folder chosen | In-app `Notification::success` toast with autohide (`notification.rs:210`); status-bar text |
| Uploads stopped (token, permission, forum) | `Alert::error` banner (persistent); tray overlay icon and tooltip; one OS notification when the window is hidden |
| New attention (held photos, identity or similar-name notice) | Sidebar `Badge` count; workspace "Perlu perhatian" sub-tab; OS notification only when the window is hidden (current throttle `attention.rs:125-140`); clicking it opens that workspace's attention tab, per "launch in the notification's context" (§3) |
| Neither OS notification nor tray available | Keep the existing modal fallback (`attention.rs:163-169`) |
| Destructive or committing action | `AlertDialog` (§4.2.2), not a toast |

**Tray** (outside GPUI Kit; `tray-icon`):

- Add warning/error icon variants for "uploads stopped" and "needs attention". Don't animate while uploading.
- Make "Tampilkan jendela" the default item, then add "Unggah sekarang", then "Keluar".
- On Windows, consider a single left click to show the window, so a click always "displays something".

Whether to switch from `notify_rust` to `Notification::system()` / `in_app_and_system()` is an open question; it needs `set_app_identity` and a Windows check.

#### 4.1.4 Keyboard flow

- Define actions with `gpui_kit::actions!` (the macro is at `gpui-kit-1.0.0/src/lib.rs:59-75`) and bind them:
  - **Ctrl+F**: focus the filter.
  - **F5**: scan again.
  - **Ctrl+U**: upload now.
  - **Ctrl+1/2/3**: workspaces.
  - **Esc**: back from a drill-in detail *only if* detail is a sheet or overlay. Fluent says Esc doesn't back-navigate app UI, so with a drill-in page, use Alt+Left or the Breadcrumb.
  - **F6**: cycle sidebar, table and detail.
- Show the bindings in tooltips with `Tooltip::key_binding` / `Kbd` (`tooltip.rs:81`, `kbd.rs:75`).
- In the table, change detail opening from `SelectRow` to `DoubleClickedRow` and Enter. Selection then only highlights, or updates the side pane in side-by-side mode. Also add a "Buka" row action and a context menu (`TableDelegate::context_menu`) so double-click is redundant (§3, list views).
- Make gallery tiles `Button`s or focusable elements with arrow-key movement.
- Put initial focus on the primary action of each page: Pindai on Photo Intake, the table on Deliveries. Never put it on "Kosongkan ruang".

#### 4.1.5 Theming, colour and sizes

- **Severity colours.** `danger` only for errors. Use `success` for success, `info`/`muted_foreground` for neutral status, and `primary`/`ring` for the current step. Specific fixes:
  - the wizard status (`setup.rs:896-900`);
  - the intake step border (`photo_organizer_view.rs:603-606`);
  - identity notices, which are mostly warnings rather than errors (`table_view.rs:814`, `:879`).
- **Light/dark.** Call `Theme::sync_system_appearance` (`theme/mod.rs:385`) so the app follows the Windows light/dark setting, unless the maintainer wants light only (§5).
- **Contrast.** Check `muted_foreground` on `background` for 4.5:1. It carries much of the helper text, such as the hint and empty states.
- **Target size.** Use at least `Small` (24 px) for clickable controls and `Medium` (32 px) for primary and frequent actions. Replace the `xsmall` suggestion buttons (`details_editor.rs:204`).
- **Width.** Size fixed widths for Indonesian +30%, or drop them. Use `Form`/`Field` layout (`form/`) instead of hand-set `w(px(320.))`.

### 4.2 Per screen

#### 4.2.1 Deliveries and Supplier Receipts: one `ArchiveWorkspace` layout

Both archives get the same arrangement. Only the text keys and the details editor differ, which `DeliveriesView` already supports with its `supplier` flag (`table_view.rs:127-129`).

```
┌ Pengiriman ─────────────────────────────── 12 menunggu · 340 terunggah ┐
│ [Alert banner if this archive's uploads stopped]                        │
│ ┌Daftar┐ Foto tidak pada tempatnya (2)  Perlu perhatian (1)            │  ← TabBar underline + Badge
│ [🔍 Saring menurut pelanggan…] [📅 Tanggal pengiriman ▾] [Status ▾]  [⟳ Pindai ulang] │ ← Toolbar
│ ┌──────────────────────────────────┬──────────────────────────────────┐ │
│ │ Pelanggan   Tanggal   Foto Mngg  │  Puskesmas Ubung · 17 Des 2026   │ │
│ │ Puskesmas…  17 Des…    12   0 ✓  │  [Semua terunggah]  [Buka di Discord ↗]
│ │ RSUD …      16 Des…     8   3 ⏳ │  ── Detail ─────────────────────  │ │
│ │ …                                │  Staf: [Budi ▾]  Kurir: [BSA ▾]  │ │
│ │                                  │                    [Simpan]       │ │
│ │                                  │  ── Foto di Discord ────────────  │ │
│ │   (DataTable fills height)       │  ▢ ▢ ▢ ▢ ▢ ▢                     │ │
│ │                                  │  ── Ruang disk ─────────────────  │ │
│ │                                  │  [Kosongkan ruang…]               │ │
│ └──────────────────────────────────┴──────────────────────────────────┘ │
│ Menampilkan 24 dari 24 pengiriman                                        │
└──────────────────────────────────────────────────────────────────────────┘
```

**Header.**

- The workspace title (no GroupBox, since the sidebar already names the page), with summary `Tag`s for the pending and uploaded counts.
- Drop the two `GroupBox`es (`main_window.rs:123-136`, `supplier_view.rs:67-72`).
- The upload button moves to the status bar (§4.1.2).

**Banner.** An `Alert` for this archive's problem (`upload_problems[kind]`, `shell/mod.rs:105-108`).

**Sub-tabs.** A `TabBar::underline` with:

- "Daftar";
- "Foto tidak pada tempatnya (n)", the Unplaced Photos;
- "Perlu perhatian (n)", the identity and similar-name notices.

Each count is a `Badge`, shown only when non-zero (remove the tab when empty, per progressive-disclosure guidance). This takes the issues out from under the table (P5).

**Toolbar.** `Toolbar` (`toolbar.rs:158`) holding:

- the filter `Input` with `.cleanable()`;
- the range `DatePicker`;
- optionally a status `Select` (Semua / Menunggu / Gagal);
- a spacer;
- a ghost "Pindai ulang".

Give the inputs flexible widths with a minimum (Indonesian placeholders are 24–26 characters).

**Table.**

- `DataTable` in a `flex_1 min_h_0` container, not the fixed 320 px.
- Columns, in list-view order (identifier first, numbers right-aligned):
  - Pelanggan / Supplier (fixed left);
  - Tanggal;
  - Foto;
  - Menunggu;
  - Staf Penanggung Jawab and Kurir (Customer only, as the spec requires);
  - Status `Tag`;
  - Discord link.
- `.col_resizable(true)`, and persist the widths with `TableEvent::ColumnWidthsChanged`.
- `TableDelegate::render_empty` returns `Empty` (`empty.rs:14`) with an action:
  - Customer: heading "Belum ada pengiriman", a description of the `<Pelanggan>/<YYYY-MM-DD>/` layout, and a button "Buka Foto Masuk";
  - unconfigured Supplier: "Arsip supplier belum diatur" with "Buka Pengaturan", replacing `supplier_view.rs:58-65`;
  - filtered to nothing: "Tidak ada yang cocok" with "Hapus saringan".
- `TableDelegate::loading` / `render_loading` with a `Skeleton` while the first scan runs, instead of a text line.

**Detail arrangement.** This is the most uncertain question (§6). There are two options:

- **A. Side-by-side.** When the content is wide, `h_resizable` with the table panel and a detail panel of 360–480 px, `size_range`. This follows Fluent list/details at ≥641 epx.
- **B. Stacked drill-in.** In a narrow window, as today, but with a `Breadcrumb` "Pengiriman › Puskesmas Ubung · 17 Desember 2026" and the table's selection and scroll kept on return.

A right `Sheet` (`sheet.rs:59`) is a third candidate. It overlays, so the list stays visible but is dimmed.

At 900 × 720 with a sidebar, A is tight. Recommendation: make A the default when the content is at least about 960 px wide and fall back to B below that, possibly with a larger default window; to be decided by the prototype.

**Row actions.** A context menu with "Buka detail", "Buka di Discord ↗", "Ubah staf & kurir…" (Customer) and "Kosongkan ruang…". The context-menu items keep double-click redundant.

**Attention tab content.** One card per notice, using a `GroupBox` with a fill variant or a bordered `v_flex`:

- an icon and severity `Tag`;
- the plain-language problem;
- for posts: one `Select` of candidate posts (`select.rs:145`) instead of N buttons;
- for `MissingFolder`: a second `Select` for the local folder, instead of folders × posts buttons;
- one primary action ("Hubungkan" / "Perbarui Post Discord" / "Pulihkan penanda");
- secondary actions as outline buttons ("Pertahankan nama Discord", "Abaikan").
- Changing a Discord title is outward-facing (spec story 50). Confirm it with an `AlertDialog` that names the old and new titles.

**Unplaced tab.** A `DataTable` or `List` with columns Foto (file name), Folder (path, middle-ellipsis) and Alasan. Row actions: "Salin jalur" and "Buka folder" (GPUI `App::reveal_path`, `gpui-0.3.0/src/app.rs:2311`).

#### 4.2.2 Delivery detail (in the panel or page)

Order by task, with the destructive action last (P6):

1. **Header.** Title, status `Tag`, and a primary "Buka di Discord ↗" button. The not-uploaded label becomes a muted `Tag` "Belum di Discord".
2. **Summary.** `DescriptionList` with one column in a narrow panel and two in a wide page. Show an error as `Alert::error` inline.
3. **"Detail di Discord"** (Customer only). A `Form` with two `Field`s, Staf Penanggung Jawab and Kurir:
   - each an `Input` with `.list(&suggestions)` (`input/input.rs:408`) for free text plus earlier names, instead of a row of `xsmall` buttons;
   - a `Field::description` carrying the hint "Keduanya boleh kosong…" (`locales/id.ftl:105`);
   - a primary "Simpan" with a busy state;
   - the result as a success toast, and as `Field::error` on failure.
4. **"Foto di Discord" gallery.** A responsive wrap of focusable tiles, each with a file-name tooltip and a `Skeleton` while loading. Clicking or pressing Enter opens a `Dialog` (`dialog/dialog.rs:336`) at about 80% of the window, holding a `Carousel` with Previous/Next (`carousel/carousel.rs:28`, `:603`, `:665`). Esc closes it. Missing photos keep a warning tile.
5. **"Ruang disk" (free space).** One secondary "Kosongkan ruang…" button, with "Periksa salinan di Discord" as a ghost or secondary action beside it, or in `Collapsible` "Opsi lain". Confirm in an `AlertDialog`:
   - title "Hapus 12 foto (8,4 MB) dari komputer ini?";
   - the description from `free-space-confirm`;
   - `ok_variant` danger with text "Hapus 12 foto", and cancel text "Batal";
   - Indonesian button text passed explicitly (§2.3 gap);
   - initial focus on Batal, per the keyboard guidance.
   - Report the result as a toast, and as a warning `Alert` if photos were kept.

#### 4.2.3 Photo Intake (Organization Session)

Arrangement, top to bottom:

- **Header.** "Foto Masuk", plus a `TabBar::segmented` (`tab/tab_bar.rs:112`): "Sesi baru" | "Foto ditahan (n)". This replaces the primary/outline mode buttons (`photo_organizer_view.rs:1475-1499`).
- **`Stepper`** (`stepper/stepper.rs:15`) with three steps: "Pindai", "Kelompokkan & tetapkan", "Tinjau & pindahkan". `on_click` goes back to completed steps.
- **Step 1, Pindai.** When nothing is scanned, an `Empty` state:
  - heading "Salin foto dari ponsel ke folder Foto Masuk";
  - the folder path;
  - a primary "Pindai foto" button;
  - a link "Ubah folder di Pengaturan".
  - If no folder is configured, the button becomes "Pilih folder Foto Masuk…".
  - Folder and gap settings move to Settings (§4.2.4), so they no longer show on every visit (P8).
- **Step 2, Kelompokkan & tetapkan.** List/detail:

```
┌ Grup (5) ──────────────┬ Grup 2 · Selasa, 17 Desember 2026 · 14 foto ────────┐
│ ● Grup 1  09.10  8 ✓   │ Pelanggan  [Puskesmas Ubung        ▾] [+ Pelanggan baru…]
│ ● Grup 2  11.40 14 ⚠   │ Tanggal    [17/12/2026 📅]   Staf [Budi (sesi) ▾]     │
│ ○ Grup 3  13.05  6 !   │ ⚠ 2 foto: tanggal nama file ≠ EXIF  [Tinjau]          │
│ …                      │ ☐ Pilih semua   [Pisahkan di sini] [Pindahkan ke ▾] [Tahan]
│                        │ ▢ ▢ ▢ ▢ ▢ ▢ ▢   (thumbnails, checkboxes, time label)  │
│ Staf sesi: [Budi ▾]    │ ▢ ▢ ▢ ▢ ▢ ▢ ▢                                         │
│                        │                    [Gabung dengan grup berikutnya]     │
└────────────────────────┴────────────────────────────────────────────────────────┘
                                     [Batalkan sesi]   [Lanjut ke tinjauan →]
```

  - **Left, group `List`** (`list/list.rs:85`). Each `ListItem` shows the time range, a photo count and a readiness `Tag`: ✓ ready, ⚠ warnings, ! missing a Customer or date. The session-staff `Field` sits below the list.
  - **Right, group editor.** A `Form` with:
    - Customer: a searchable `Select`/`Combobox` of known Customers (`combobox.rs:785`), plus an explicit "Pelanggan baru…" `Dialog` that runs the similar-name check before creating (spec stories 24–26);
    - Tanggal: a single `DatePicker` (`time/date_picker.rs:553`), replacing the text `Input` (`:970`);
    - Staf: the session default plus an override.
  - **Warnings.** An `Alert::warning` per kind with a "Tinjau" disclosure.
  - **Photos.** A thumbnail grid with `Checkbox` selection. One `Toolbar` acts on the selection: "Pisahkan di sini", "Pindahkan ke ▾" (a `DropdownMenu` listing the groups), "Tahan". This replaces p·(g+1) buttons with three (P8).
  - **Dates and times** use `format_date` and HH.MM, Indonesian style.
  - **GPS** as a small `Tag` with a tooltip ("evidence only").
  - **Footer.** "Batalkan sesi" (outline) and "Lanjut ke tinjauan" (primary). Following the wizard guidance, keep "Lanjut" enabled. If blockers exist, select the first blocked group and show its `Field::error`s instead of disabling the button.
- **Step 3, Tinjau & pindahkan.** A `DataTable` of the destination Delivery Folders: Pelanggan, Tanggal, Foto, Staf, Tujuan. Then `Alert`s for duplicates and held photos with their counts and a `Collapsible` "Tampilkan detail". Then the commit button with a specific verb, "Pindahkan 28 foto", per the wizard guidance. A move failure shows an `Alert::error` listing the paths, with "Coba lagi".
- **Foto ditahan tab.** A `DataTable` with `Checkbox` rows (photo, reason, date held), "Pilih semua", and a primary "Mulai sesi dengan N foto".

**Thumbnails need work beyond layout:**

- GPUI Kit has no image-grid component (§2.3).
- HEIC needs a decoded preview, presumably from `photo_preparation`, cached and run off the UI thread.
- Until that exists, a fallback is a file-name list plus a `HoverCard` or `Popover` preview for JPEG/PNG.

#### 4.2.4 Settings

Replace the re-run wizard (`setup.rs:66-85`) with GPUI Kit `Settings` (`setting/settings.rs:39`), whose sidebar of pages sits inside the Settings workspace. Pages:

- **Umum.**
  - Bahasa: a `RadioGroup` or `Select`, applied immediately (as today).
  - Mulai bersama komputer: a `Switch` (`switch.rs:17`) with an inline `Field::error` if the system call fails (today it is only logged, `main_window.rs:180-182`).
  - Tampilan (theme), if wanted.
- **Folder.** Folder Bukti, Folder Foto Masuk, Duplikat, Foto Ditahan: each a path label with "Pilih…" and, where optional, "Kosongkan". Plus the rolling gap as a `NumberInput` in minutes (`input/number_input.rs:21`), replacing ±5 buttons.
- **Discord.**
  - The bot token: a masked `Input` with "Periksa token".
  - Server, category and Proof Forum: `Select`s.
  - The permission check result as `Alert::success` or `Alert::warning` with "Undang bot lagi".
  - A `Collapsible` "Masukkan ID secara manual" with the raw IDs.
- **Arsip supplier.** On/off `Switch`, Supplier Folder, Supplier Proof Forum `Select`, and the "must be distinct" error as a `Field::error`.
- **Tentang.** The current `DescriptionList` (`main_window.rs:189-208`) and the close-to-tray explanation.

Whether changes apply per item or with a page "Simpan" is an open question. The Discord page probably needs an explicit save after validation.

#### 4.2.5 First-setup wizard

Keep `Stepper`. Apply "one wizard, one task":

- **Pages:** Bahasa → Folder Bukti → Token bot → Undang bot → Tujuan Discord → Mulai bersama komputer.
- Move the optional Supplier archive out of the folder step (`setup.rs:701-713`) into Settings. Or add it as an explicitly optional last step, "Arsip supplier (opsional)", with "Lewati".
- **Each page** gets a main instruction (a `Label` at `text_lg`) and a `Form` with `Field::description`. Remove the generic "Pengaturan" `GroupBox` title (`:892-894`).
- **Tujuan Discord:** three `Select`s that fill in sequence (server → category → forum), replacing the button rows (`:766-810`), and a `Collapsible` with the raw ID `Input`s (`:811-812`).
- **Status by severity:**
  - "Token bot valid." becomes `Alert::success`;
  - a wrong token becomes a `Field::error` on the token input;
  - a missing permission becomes `Alert::warning` with "Undang lagi".
  - Never use red for success (P11).
- **Next.** Validate the current step on "Lanjut" and show the reason inline. Don't disable it.
- **Commit.** The last button gets a specific verb, "Simpan dan mulai". Back remains available and keeps selections (it does today).
- **Layout.** Make the content scroll (`overflow_y_scrollbar`) so a 720 px window never clips the Discord step. Translate the token placeholder (`:165`).

### 4.3 How Customer and Supplier share one layout

**Recommendation:** extract an `ArchiveWorkspace` view that owns the header, banner, sub-tabs, toolbar and table/detail split. It takes an `ArchiveKind { Customer, Supplier }` that supplies:

- the text keys (the existing `text_key` pattern, `table_view.rs:127-129`);
- the upload kind (`UploadKind`, `src/shell/uploads.rs`);
- the engine factory (`supplier_view.rs:34-37`);
- the per-kind extras: the details editor, and the Staff and Courier columns, for Customer only.

`SupplierView` then reduces to the unconfigured `Empty` state or an `ArchiveWorkspace`. Both archives get the same status-bar segment and banner.

On naming: "Foto Masuk" (photo intake) and the Supplier workspace must not be confused in Indonesian. A label such as "Barang Masuk" for supplier receipts would sit right next to "Foto Masuk". The Indonesian name is a maintainer/staff decision (§5).

### 4.4 Ranked by impact versus effort

H/M/L are judgements, not measurements. "Gap" marks items that need a component GPUI Kit lacks, or work outside it.

| Rank | Recommendation | Impact | Effort | Notes |
|---|---|---|---|---|
| 1 | Translate the Supplier block and token placeholder; pass Indonesian `ok_text`/`cancel_text`/placeholders to GPUI Kit dialogs and pickers | H | L | Calendar names still English: **gap** (upstream `id` locale) |
| 2 | Open the detail on Enter/double-click, not `SelectRow`; keep table selection and scroll on return | H | L | `table_view.rs:360-363` |
| 3 | Bottom `StatusBar` with `Progress` + "Unggah sekarang"; `Alert` banner for stopped uploads; remove the permanent hint | H | L–M | Needs both archives' uploaders in the shell (already global, `src/shell/uploads.rs`) |
| 4 | Severity colours (no red success, no red current step); `Small`+ targets; flexible widths | M | L | `setup.rs:896-900`, `photo_organizer_view.rs:603-606`, `details_editor.rs:204` |
| 5 | Table fills height; Staff and Courier columns; `Empty` states with actions; `Skeleton` loading | M–H | L | Staff and Courier are a spec requirement |
| 6 | Attention and Unplaced as sub-tabs with `Badge`; notice cards with `Select` instead of button walls | H | M | `table_view.rs:765-990` |
| 7 | Shared `ArchiveWorkspace` for Customer and Supplier; unconfigured Supplier `Empty` with "Buka Pengaturan" | M | M | Removes the nested GroupBoxes |
| 8a | Left `Sidebar` with badges, Settings in footer | M | M | |
| 8b | …or keep `TabBar`, with `Badge` suffix and Settings as suffix | M | L | Cheaper alternative |
| 9 | Detail reordered; `AlertDialog` for free space; focusable gallery with `Dialog` + `Carousel` viewer | M | M | Gallery grid hand-built: **gap** |
| 10 | Settings page with `Settings`/`SettingPage`/`Switch`/`Select`, instead of re-running the wizard | M | M–H | Needs an apply/save decision (§5) |
| 11 | Wizard: `Select` pickers, one task per page, inline validation, "Simpan dan mulai" | M | L–M | |
| 12 | Photo Intake: `Stepper`, group list/detail, `DatePicker`, Customer `Combobox`, selection toolbar, settings moved out | H | H | Thumbnail grid and HEIC previews: **gap**; core errors as keys (`photo_organizer_view.rs:48-85`) |
| 13 | Keyboard actions (Ctrl+F, F5, Ctrl+U, Ctrl+1–3, F6) with `Kbd` hints | M | L | |
| 14 | Tray: status icon variants, "Unggah sekarang" item, default item, single click | M | M | Outside GPUI Kit (`tray-icon`): **gap** |
| 15 | OS notifications through `Notification::system()` and `set_app_identity` | L–M | M | Windows-only manual check |
| 16 | Follow the system light/dark theme | L | L | `Theme::sync_system_appearance` |

---

## 5. Open questions for the maintainer

1. **Navigation:** left `Sidebar` (8a) or tabs with badges (8b)? And which workspace opens first: always Deliveries (today, `main_window.rs:79`), the workflow start (Foto Masuk), or whichever needs attention?
2. **Detail arrangement:** side-by-side resizable panel, drill-in page with breadcrumb, or right `Sheet`? Should the default window grow beyond 900 × 720 (`src/shell/mod.rs:359`)? What resolution does the office PC's screen have?
3. **Attention placement:** per-workspace "Perlu perhatian" tabs (recommended), or one global attention page in the sidebar that gathers Customer identity, Supplier identity and held photos?
4. **"Unggah sekarang":** one button for both archives, or one per archive?
5. **Settings behaviour:** apply each change immediately, or "Simpan" per page? Must Discord changes still go through the wizard's check sequence?
6. **Indonesian names:** for "Supplier Receipts", "Unplaced Photos" ("Foto tidak pada tempatnya"?) and "Needs attention", ask staff. Watch for a "Foto Masuk" / "Barang Masuk" clash.
7. **Close-to-tray hint:** a one-time toast on first close, or keep it visible somewhere?
8. **OS notifications:** keep `notify_rust`, or move to GPUI's `Notification::system()` (needs `set_app_identity`, checked on Windows)?
9. **Theme:** light only, or follow Windows dark mode?
10. **Intake thumbnails:** is decoding HEIC previews worth the CPU on the office PC, or is a file-name list with a hover preview for JPEG enough at first?
11. **Calendar localization:** contribute an `id` locale to GPUI Kit upstream, accept English weekday/month names in the date picker, or avoid the calendar popup?

---

## 6. Suggested `/prototype`

**The most uncertain question is how the Delivery detail sits next to the table at the office PC's window size** (open question 2). It decides the Deliveries and Supplier layout, keyboard behaviour (Esc vs back) and the default window size.

**Prototype:** a throwaway GPUI Kit binary behind a cargo example or feature, not in app code. It would show:

- a sidebar and the `ArchiveWorkspace` arrangement;
- 40 fake Indonesian rows with long Customer names;
- a fake detail with the staff/courier form and 8 placeholder thumbnails;
- a `TabBar::segmented` switch between (A) `h_resizable` side-by-side, (B) drill-in with `Breadcrumb`, and (C) a right `Sheet`;
- window presets of 900 × 720, 1280 × 720 and 1366 × 768.

Staff would try each arrangement on the office PC, then report which feels clearer and where text is cut off.

A second candidate, if time allows, is the Photo Intake step 2 group list/detail with a fake thumbnail grid and the selection toolbar.
