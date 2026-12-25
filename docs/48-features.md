# 48. Features and file formats

What LayoutCraft does today. For what is missing or inexact, see [Known gaps](07-known-gaps.md).

## Status

- Early software, released as pre-releases and developed in the open.
- The desktop app and the MCP server share one Rust editing engine (`layoutcraft-engine`); the browser build runs the same
  engine compiled to WebAssembly.
- Fidelity with files made by Microsoft Visio is incomplete. Some notes in this folder predate the move to Rust and still
  describe the old JavaScript editor, so check the code when in doubt.

## Files

- Open: `.vsdx`, `.vstx`, `.vsdm`, `.vstm`, draw.io (`.drawio`, where a filled container is drawn behind the shapes it holds even if the file stores the container after them), Excalidraw (`.excalidraw`), DXF (`.dxf`, desktop app and MCP server:
  the model space as a new drawing with its layers, see `layoutcraft-engine/src/dxf_import.rs`), and LayoutCraft's own model
  JSON (`.layoutcraft.json`, desktop app and MCP server). Stencils (`.vssx`) open in the Shapes pane.
- The older `.vsd` / `.vss` / `.vst` (Visio 2000-2010) and `.vdx` / `.vsx` / `.vtx` files are converted to a new drawing when
  opened (desktop app and MCP server); the app says what could not be carried over ([47](47-legacy-formats.md)).
- Save: `.vsdx`. The writer patches the original package, so parts it does not edit are kept as they were.
- Save the drawing's model as `.layoutcraft.json` (desktop app, File > Save model JSON...; MCP `save` with that ending). The
  file is the model, not the package: picture bytes, master definitions and package-only parts are not in it, and the host
  says what it left behind.
- Export from the desktop app (File > Export): SVG, PDF (all pages), DXF, draw.io (all pages), Excalidraw, PNG (the
  current page, with a resolution of 48 to 600 dpi — 96 dpi is screen size, 192 the default — and a transparent background
  if wanted), a presentation (`.pptx`, one slide per page, each a picture of the page), BPMN 2.0,
  Mermaid flowchart, Graphviz DOT, GraphML and BPMN process documentation (HTML) for the current page, and a single HTML web page with a
  tab per page (or a read-only share file).
  Saving to draw.io or Excalidraw and opening it again keeps the shapes' sizes, text and
  relative positions, but not the page origin or size (the drawing is placed from its own box); a custom filled shape can come
  back as an SVG-picture shape (the documented fallback), and some connector and Excalidraw text-frame detail is not kept yet
  (#298). The File page's Copy as Picture copies the selection as a picture. In the browser build the same commands are
  there and the file is downloaded (see "Browser version" below). The exported SVG is made from the drawing, not from the view:
  fitting the page to the window (Ctrl+Shift+W) or panning and zooming leaves the text positions in the export unchanged (test
  `fitting_the_page_does_not_move_svg_export_text`).
- Print from the desktop app (File > Print, Ctrl+P): every page. On Windows Print sends each page as a picture (up to 300 dpi)
  to a chosen printer through the print spooler, with copies and the header and footer; "Open as PDF" saves the vector PDF
  instead. On Linux and macOS Print hands the PDF to the print queue (CUPS `lp`), with the printer and the number of copies.
  No printing has yet been tried on a real printer, and the browser build says printing is not available yet (export a PDF).

## Editing (desktop app)

- Draw and move shapes, resize, rotate, flip, group/ungroup, change z-order, align and distribute, duplicate,
  cut/copy/paste, undo/redo, snapping to grid, shapes and guides, pan and zoom. The Select menu selects all, shapes,
  connectors, containers, shapes by layer or by master, and by type (pictures, groups, shapes with text). An empty page shows a short hint over the
  paper ("This page is empty": drop a shape from the Shapes panel or pick one on the Draw tab, connect with the Connector
  tool, save with Ctrl+S); it goes as soon as the page has a shape. On first start a Welcome to LayoutCraft window walks
  through the first steps (draw, connect, style, lay out the page, save and export, help); Start drawing closes it and it
  stays closed for the next start (`welcome-seen.txt`), and Help > First steps opens it again.
- Check the spelling of the page's texts with Review > Spelling or F7 (tick Check every page for the whole drawing): each word not in the built-in English dictionary is listed with suggestions to change it (one undo step each), Ignore, Ignore all or Add to dictionary (kept in the settings folder).
- Connectors that stay glued to shapes, and text editing on shapes. Draw them with the connector tool (Ctrl+3) between
  shapes or the empty page, or from the arrows shown around the shape under the pointer (View > Add and Connect Arrows):
  drag an arrow to connect, click it to place a connected shape. Resting the pointer on a shape shows its connection
  points (the X marks), and pulling a connector marks the point it will land on. Arrowheads are under Home > Shape Styles > Line ends;
  File > Options > This drawing and Snap and Attach also choose what new connectors are drawn as: right-angle elbows
  (the default) or straight lines (a session setting, written as `ShapeRouteStyle` 2; straight connectors stay straight
  when their shapes move);
  Reverse Ends is in Home > Arrange. Right-click a connector > Insert shape on connector places a new rectangle, rounded
  rectangle, ellipse, diamond, triangle or text box halfway along its route and splits the connector in two (glued ends
  stay glued, loose ends stay put, the halves keep the route style and arrowheads; one undo step; engine
  `insert_shape_on_connector`, MCP `insert_shape_on_connector`). File > Options > This drawing and Snap and Attach have "Route connectors around other shapes" (off by default; a connector routed again after a glued shape moves keeps clear of other shapes; until the drawing is closed). View > Show > Page Overview shows the whole page with a frame round the part the window shows: click or drag inside the frame to move the view, drag the frame's border to resize it and zoom around its centre, or use the wheel and slider.
- Several drawings at once (desktop app): File > New tab and File > Open in new tab... open more documents beside the shown one; a document tab strip appears above the ribbon while more than one is open (click a tab to switch, × closes a tab with no unsaved changes; a tab with unsaved changes says so and stays open until saved). Each tab keeps its own drawing, undo history, selection, page position and view. Ctrl+T opens a new tab; Ctrl+Tab, Ctrl+F6 and Ctrl+Shift+Tab move between tabs. Limits: AutoRecover copies only the shown tab, the file-changed-on-disk check runs for the shown tab (and when a tab is shown again), there is no tiling or moving a tab into a second window, and the browser build has New tab but Open in new tab says it is not available there.
- Pages: add, duplicate, rename, delete, reorder; move or copy selected shapes to another page from its tab's menu or by dragging them onto the tab (Ctrl copies); Ctrl+drag the right or bottom page edge to resize the page; link a shape to another page (Link to page...), follow it with Ctrl+click, and return with Back in the page tab strip or Alt+Left; page setup; borders and titles; layers; document properties. View > Show > Outline opens an Outline window listing every page and, under each, its shapes (group members nested under their group) and connectors; clicking a page goes to it and clicking a shape or connector selects it (on its page).
- A Shapes pane with the built-in "Basic shapes" stencil, and under More shapes > Built-in stencils the other stencils that
  ship with the product: **Flowchart** (14 shapes), **General** (23: arrows, callout, text box, cloud and more), **Network** (14),
  **UML** (14) and **BPMN** (139), all drawn by the project ([62](62-open-stencils.md)); plus stencils you open, among them those
  of the My Shapes folder (More shapes > My Shapes, [54](54-my-shapes.md)).
- Check a file (File > Check a file..., MCP `validate_package`): a read-only list of what is wrong in a Visio package, by part ([53](53-package-check.md)). A stencil that cannot be opened is refused in plain words.
- Check Diagram (finds loose connectors, overlaps and similar problems), Compare File, Reports (inventory of shapes and
  Shape Data), and comments.
- Visio containers and swimlanes are imported and rendered. The desktop app puts a container round the selected shapes
  (Insert > Container); a container's right-click menu selects its contents, fits it to them, sets its margin and whether it
  grows, locks its membership and disbands it. There is one plain container look; CFF lanes are not editable.
  A shape's right-click menu has **Add callout**: a rounded callout with the text "Callout" is placed up and to the right
  of the shape and attached to it (one undo step; engine `callout_add`, also the MCP `add_callout`), selected so F2 types
  its text; moving either shape makes the tail follow. A callout's right-click menu has **Detach callout** (it stays on
  the page as an ordinary shape, one undo step), and the right-click menu of selected shapes has **Make list** (top to
  bottom, left to right, bottom to top or right to left: the items line up 1.5 mm apart and a new list shape holds them,
  selected, one undo step; engine `list_create`), the same list the MCP tool `create_list` makes
  The Insert tab's Diagram Parts group has **Table**, **Callout** and **List** buttons (List makes a left-to-right list of the
  selected shapes; the shape menu has all four directions). MCP `add_list_item` adds a shape to an existing list at an index
  (0 = first, default the end); the items take their places again and the list grows, one undo step.
  Tables: the page's right-click menu has **Insert table...** (rows, columns, cell width and height, header row): it inserts a group of
  rectangles in the middle of the page in one undo step (engine `table_create`, also MCP `create_table`). There is no native table
  object or cell grid editor; a cell is edited as a rectangle (double-click or F2).
  ([45](45-containers.md)).
- View > UI color mode (also in File > Options): the window is dark, light or follows the operating system (light when the system does not say; on Linux the desktop portal or the GTK theme settings are read at start, so a later change needs a restart). The name avoids confusion with the drawing's Design > Themes. The drawing
  keeps its own colours; those are Design > Themes and Variants.
## Options (todo T3-06)

2026-12-20. The File page's left-hand command list scrolls when it is taller than the window, so the entries at the bottom (Options..., Document Properties) stay reachable (test `the_file_page_command_list_scrolls_to_reach_options_in_a_short_window`). File > Options, Print, Document properties and Export are panes of the File page in place of its New view, not separate windows that can overflow a short screen: the left column stays, choosing New in it (or Cancel in Print or Export) brings the New view back, and Back or Esc leaves the page. The Export pane lists the formats, Export… writes the file (cancelling the save dialog stays in the pane and says so) and Cancel returns to the New view. The Document properties pane edits the drawing's title, subject, creator, keywords, description, category, manager and company; Apply writes them as one undo step and the pane reports "Properties applied.". When a File page file command is cancelled in its dialog (Open, Open in new tab, Open model JSON, Check a file, Open and Repair, Save, Save as, Save model JSON) the File page comes back instead of the drawing. Options' scrollable settings have sections: **Ribbon and toolbar** (quick access toolbar, hidden ribbon commands, Restore the defaults, a **Simplified ribbon (everyday commands only)** checkbox that keeps about twenty everyday commands across File, Home, Insert, Review and View and drops the specialist tabs, kept in `ribbon-simplified.txt`; untick it or use Restore the defaults for the full ribbon; off by default so the Visio-like ribbon stays the default, and a **Ribbon size** choice Small / Normal / Large, kept in `ribbon-size.txt`: the height of the ribbon's command area, with the default Normal tighter than before — items 58 px instead of 70, smaller large icons and no icon-name gap, tighter space between button borders and their text, a shorter group-name row, smaller ribbon tabs (22 px) and smaller group spacing; Small is 52 px items with 18 px large icons and 20 px tabs, Large 68 px items with 28 px icons and 24 px tabs; Restore the defaults puts Normal back), **Appearance and language** (UI color mode dark / light / system, language), **Files and folders** (My Shapes folder, template folder, A4 or US Letter for built-in templates, Clear recent list, stencil pairs US/metric), **SVG files** (the remembered answer for dropped SVG files: ask each time, picture, editable shapes or add to the active stencil), **This drawing** (the shown drawing's glue settings from Snap and Attach), **AutoRecover**, and at the bottom a **Keyboard shortcuts** editor: the Tools, Arrange, Text and View shortcuts (the keys in `shortcuts.rs`) each have Change (press the new keys; Ctrl or Alt with one key; Esc cancels), Reset and Reset all shortcuts; a key another listed command has is refused and the message names it, and changes are kept in `shortcuts.txt` (`id=keys` lines). The editing keys handled inline (Ctrl+C, Ctrl+V, Ctrl+Z, F2 ...) stay fixed. The Help > Keyboard shortcuts window has a fixed default height of 600 px and scrolls its list (max height from the screen height) so it fits a 1080p screen; one table for all groups keeps the keys and actions in two aligned columns across groups. The File page draws the same top row and panel frame as the ribbon: the quick access toolbar buttons and, with the app's own title bar, the app icon, drawing name and the minimise, maximise and close buttons in the theme's panel colour, so the window can still be moved and closed from the File page and the two top bars look alike. With the own title bar the document tabs sit below that title bar row (they overlapped it before); with the system title bar they stay above the ribbon. Controls that already exist elsewhere stay there and edit the same setting: the View tab's UI color mode, the template window's A4 check box, the SVG question's remember box, the Snap and Attach window. `UI color mode` replaces the old label `Palette` (the View ribbon group too), so it is not mistaken for the drawing's Design > Themes.

- **Files.** The two folder fields are typed paths (no folder picker yet); empty means the default. In the browser the folder fields are disabled with a note, since the browser build has no folder access. The settings are kept in `myshapes.txt`, `template-folder.txt`, `template-a4.txt` and `recent.txt` (cleared) and the language in `language.txt`.
- **Language.** Only English is built in so far; the list shows the languages in the language tables, and a second language appears here once one is added and reviewed.
- **SVG choice.** Choosing "Ask each time" forgets the remembered answer (the same as unticking "Remember my choice" in the SVG question), so the question comes back for dropped files; Insert > Picture always asks.
- **This drawing.** The same glue controls as Snap and Attach (attach where dropped, connection points, and the four kept-for-other-programs bits), each change one undo step, "Route connectors around other shapes" (obstacle avoidance) and "New connectors" right-angle elbows or straight lines (route style), session switches that add no undo step. Ruler & Grid, container settings and page setup stay in their own windows because they belong to a page or shape.
- **Not moved here:** view toggles and snap strength (View tab and Snap and Attach), wheel zoom, auto layout or other per-command settings.
- **Restore the defaults** resets the quick access toolbar and hidden ribbon commands only, as before.
- Simplified ribbon (T3-11, 2026-12-20): opt-in via the Options checkbox; `Ribbon::simplify()` filters `ribbon-web.json`'s commands to `ribbon::SIMPLIFIED_COMMANDS` (23 ids: new/open/export, clipboard and duplicate/delete, connector and hand tools, font family/size/bold, fill and line colours, Find, picture, text box, Spelling, Rulers, Grid, Fit and 100%). The picked tab falls back to Home when it disappears.
- Command search (T3-11, 2026-12-20): the box in the tab row (Alt+Q) shows the last five commands run when opened empty — clicking one runs it, Esc closes the list without reopening — and remembers them in `recent-commands.txt`. Commands are remembered when run from the ribbon, the search results, the recent list or a key tip letter. Typo tolerance of one letter was already there. Test: `command_search_lists_recent_commands_when_empty_and_a_recent_one_runs`.
- Tests: `options_gathers_the_scattered_settings_and_changes_them` (every section and label, UI color mode changes the theme and says its new name, glue change one undo step, template paper, clear recent, language and SVG choices shown); the control-name test opens Options and finds every control named; `options_customise_the_quick_toolbar_and_the_ribbon` still passes.

- Keyboard shortcuts are listed under Help > Keyboard shortcuts; Help > What's New shows the notes of this build from the changelog (the pending entries, or the newest release after a release); Help > First steps opens the welcome guide again.

## Browser version

The browser build is the same egui app compiled to WebAssembly ([71](71-browser-host.md)); there is no separate browser
shell and no separate ribbon. File > Open, a dropped drawing, File > New tab, Save as a download, the export formats as
downloads and File > Open model JSON work; palette, quick access toolbar, Quick Shapes counts, the metric/US choice and
language are kept in the browser's local storage. Not available yet: printing (it says to export a PDF) and listing the stencils of the My Shapes folder. The other file choosers (Open in new tab, Check a file, Open and Repair,
Compare File, Insert Picture, table, template and SVG files) use the browser's chooser since 2026-12-23, not tried in a browser. Folder-backed
settings (recent list, opened stencils, My Shapes, template folder), AutoRecover and version history remember nothing there.
Commands the app lacks are left out of the ribbon on both hosts (`ribbon::is_built`).

## AI assistant

The [MCP server](32-mcp.md) exposes drawing tools to any MCP client. The desktop app's
Help > AI assistant (MCP) window shows the client configuration.

## Header and footer on printed pages (todo T2-13)

2026-12-20. The Print settings (printer, copies, header and footer, Print, Open as PDF, Preview..., Cancel) are a pane of the File page in place of the New view, like Options; tests `the_print_pane_opens_on_the_file_page_and_new_or_cancel_returns_to_the_new_view` and `ctrl_p_opens_the_print_dialog_and_cancel_closes_it_without_printing`. 2026-12-16. Print has a header and a footer, each with a left, a centre and a right part (File > Print). A part may use `{title}` (the first page's name), `{date}` (today, UTC, read by the app), `{page}` and `{pages}`. The text is added to every page of the PDF that Print and File > Export make from the engine: `Engine::export_pdf_marked(scale, paper, fonts, pictures, &PageMarks)` (`layoutcraft_engine::pdf::PageMarks`). Without marks the file is byte for byte the one written before (test).

- **Where:** Helvetica 9 pt, dark grey, 24 pt from the paper's edge: the header's baseline 24 pt below the top, the footer 15 pt above the bottom. Left parts start at the left margin, right parts end at it, centre parts are centred (widths from the font's metrics). A drawing that fills the whole sheet is printed over by the marks; there is no setting to shrink the drawing.
- **Limits:** picture pages get the marks too (2026-12-21: drawn as text over the picture; `PdfExport::marks_skipped` stays empty for callers that read it), and the Print Preview draws them over the page picture where the PDF puts them (Helvetica 9 pt, grey, 24 pt from the edges). Characters outside Latin-1 print as `?` in the PDF marks. The fields are kept for the session, not in the file or the settings.
- **Direct printing on Windows (the print spooler route, chosen by the operator 2026-12-16):** Print now sends the pages to the chosen printer on Windows (default: the default printer; the list comes from `EnumPrintersW`). Each page is drawn as a picture at up to 300 dpi (`Engine::print_page_rgba`) and sent with GDI (`CreateDCW("WINSPOOL")`, `StartDocW`, `StartPage`, `StretchDIBits`, `EndPage`, `EndDoc`; `AbortDoc` when anything fails), so any printer with a driver prints it, also one that does not read PDF. Copies are repeated inside one job. A page larger than the printable area is scaled down to fit and centred, and the status line says so; a page that fits keeps its size. The header and footer are drawn as text in Arial 9 pt with the printer's own fonts (not through the PDF). "Open as PDF" is still there beside Print, for the viewer. Code: `print.rs`, module `spooler` (windows-sys features `Win32_Graphics_Printing`, `Win32_Storage_Xps`).
  - **Tried:** the page placement, the colour-order conversion and the mark positions as tests; the printer list read from this machine (read only). **Not tried: an actual print.** No job was sent to a printer or to "Microsoft Print to PDF" while developing; the first real print has to be checked by hand: pick a printer, print a two-page drawing with a header and footer, and look at the paper (or the PDF) for the picture's place and size, the marks, and the page count.
  - **Limits:** the job is built on the window's thread, so a long drawing holds the window while it prints; pictures are not vector (large text is soft at 300 dpi, and files are bigger in the queue than a PDF); no paper size, orientation or tray choice (the printer's defaults are used); no progress bar or cancel.
- **Tests:** `layoutcraft-engine/tests/pdf_marks.rs` (page numbers per page, inside the sheet, left < centre < right, no marks = same bytes); the print dialog's fields are in the control-name test of the app; the picture page test `picture_pages_get_the_header_and_footer_too` and app `print_preview_draws_the_header_and_footer_marks` (2026-12-21).

## Diagram from a table (todo T2-04)

2026-12-16. File > "Diagram from a table..." (and the MCP tool `import_table`) makes a diagram from CSV text: one rounded box per row, and a connector from each row's parent to it. The code is `layoutcraft-engine/src/table_import.rs` (`preview`, `Engine::import_table`), so the app and the MCP server give the same result. Since 2026-12-21 the table may also come from an Excel workbook (see below).

- **Format.** Comma, semicolon or tab separated (found from the first line, or given). Fields in double quotes may hold the delimiter, line breaks and `""` for a quote. Blank lines are skipped; a byte order mark is ignored; CRLF or LF. The first row is a header unless told otherwise. A column is chosen by its number (counted from 1) or by its header name, matched without case: the window lists the columns as `1: id`, `2: name`, ... and chooses None for no parent column; the MCP tool takes a number or a header name and refuses an unknown or repeated name. The id column names a row, the label column is the text of its box (default: the id), the parent column holds the id of the row's parent (empty: a root; no parent column at all: a grid without connectors). A parent cell may list several parent ids separated by `;` or `|` (one connector from each). Every column except the label and parent columns is written to the box as a Shape Data row named after the column (a parent loop is cut, each row of the loop then a root where its last parent edge was cut).
- **Adding to an existing tree.** A parent that is not a row of the table may name a shape already on the page, by its text or by its Shape Data row `id` (as an earlier diagram from a table wrote it); the new box hangs from that shape and the new boxes are placed to the right of the existing drawing (the page grows when needed). The preview on the page counts those connectors and does not warn about them.
- **Excel workbooks (2026-12-21):** an `.xlsx`, `.xlsm`, `.xltx`, `.xltm` or `.xlsb` file is read by the vendored `craft-xlsx` (`layoutcraft-engine/src/workbook.rs`, `Engine::table_text_from_workbook`): the first visible worksheet, or the worksheet named by `sheet` in MCP `import_table`/`link_data`, becomes the same CSV text (cells keep their column places; numbers plain, TRUE/FALSE, error cells as text; dates as serial numbers since number formats are not applied; blank rows skipped). The table windows' **Choose file...** and typed path take `.xlsx`, `.xlsm`, `.xltx`, `.xltm` and `.xlsb` too. Only saved values are read; there is no recalculation, live link or refresh, and the old `.xls` and `.ods` formats are not read yet. Tests: engine `workbook::tests`, MCP and app tests listed in [51](51-craft-libs.md).
- **Limits (refused with a message, never cut):** 200 rows, 64 columns, 2 MB. No file or network access in the engine: the app reads the file you type in or choose with **Choose file...** (a file dialog for `.csv`, `.tsv`, `.txt` and Excel workbooks `.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`; the browser has no file dialog there), the tool reads only below its root (and `csv` text needs no file).
- **Layout.** A tidy tree: leaves side by side, a parent centred over its children, one level per row, from the page's top left; boxes 1.6 x 0.6 in. The page is made larger when the diagram does not fit (nothing is moved or deleted). Placed as new shapes: the document's own styles apply.
- **What it tells you (preview and result `warnings`):** an empty id (row left out), an id used twice (the later row left out), an empty label (the id is shown), a parent that is not a row, a row that is its own parent, a loop of parents (each becomes a root, the loop is cut).
- **One undo step.** All boxes, connectors and the page growth are one step (`collapse_history`); a failure part way undoes what it did and returns the error.
- **Tests.** The reader (quotes, blank lines, CRLF, BOM, delimiters, limits), the tree layout, the warnings, one undo step and the page growth, and choosing columns by header name (unknown and repeated names refused) (`tests/table_import.rs`), the MCP tool below the root (preview, draw, by number and by header name, outside the root, both or neither input), and the app window (draws on the button, one undo; columns picked by header name) and its control names.
- **Not built:** the old binary `.xls` and `.ods` workbook formats; the window draws on the current page only and the file is read by the app (no live source). Link data to shapes has the same **Choose file...** button and reads Excel workbooks the same way.

## AutoRecover (todo T2-01)

2026-12-16. Code: `layoutcraft-app/src/autorecover.rs`, the timer and the offer in `main.rs`.

- **What it does.** While the drawing has unsaved changes, the app writes a copy of it every few minutes (1, 2, 5, 10 or 30; default 5) into `recovery/` of the settings folder (the per-user folder, or the portable one). The copy is written under a name the offer does not read and then renamed, so a kill in the middle leaves the earlier copy. It never writes to the original file. A drawing without unsaved changes has no copy: a clean save, a new or another drawing, switching AutoRecover off and a normal exit delete it.
- **After a crash.** At the next start the window "Recovered drawings" lists the copies of runs that are gone (name of the original, how long ago). Open opens the copy as an **unsaved** drawing with no file name, so Save asks for a name and cannot replace the original by accident; the status line says which file it was a copy of. Discard deletes the copy; closing the window leaves the copies for the next start. A copy that was opened stays on disk until the run ends normally, so a second crash loses nothing.
- **Two apps at once.** Each running app touches a lock file beside its copy every 30 s; a copy whose lock is younger than two minutes belongs to a running app and is not offered to another one. A copy with no lock, or an old one, is offered. This does not use the process list, so a process number that is reused cannot hide a copy; the price is that a copy of an app that crashed less than two minutes ago is offered only at the start after that.
- **Setting.** Options: a check box and the interval, kept in `autorecover.txt`. A test run neither reads nor writes the user's own files.
- **Tests.** The setting; a copy written and the app "killed" (no discard) found by a later run, holding exactly what was written, with the original byte for byte unchanged; a running app's copy not offered; a clean save and a half-written file; the app writes a copy of an edited drawing, not of a clean one, respects the interval and removes the copy when switched off; a recovered copy opens unsaved with no path. **Not done:** a test that kills a real process (the kill is simulated by not cleaning up), and a manual check in the running app.
- **Not covered:** only the shown drawing tab is copied (a parked tab has no copy until it is shown again); the copy is a whole file each time (a very large drawing takes as long as a save, on the window's thread); the browser build has no AutoRecover.

## Mermaid flowchart import (todo T2-03)

2026-12-16. The MCP tool `import_mermaid` (engine: `layoutcraft-engine/src/mermaid.rs`, `Engine::import_mermaid`) draws Mermaid flowchart text on a **new page** as one undo step and returns `{page, nodes, connectors, losses}`. The first page and everything else in the drawing are left alone. Desktop File > Open (or dropping a file) opens a `.mmd` or `.mermaid` file as a new drawing with this reader (2026-12-19).

| Mermaid | Becomes |
|---|---|
| `flowchart` / `graph` with `TD`, `TB`, `BT`, `LR`, `RL` (default TD; fenced ```` ```mermaid ```` text accepted) | the direction of the layers |
| `A`, `A[text]`, `A("text")`, `A{text}`, `A((text))` | rectangle, rounded box, diamond, ellipse |
| `A([text])` stadium, `A[[text]]`, `A[(text)]`, `A[/text/]`, `A>text]`, `A{{text}}`, `A(((text)))` | a rounded box, plain box, plain box, plain box, plain box, diamond, ellipse; **reported** as drawn plainer |
| `-->`, `---`, `-.->`, `==>`, `--o`, `--x`, `<-->` | a connector; dotted, thick, circle/cross ends and two-way arrows are **reported** as drawn plain |
| `-->|text|`, `-- text -->`, `-. text .->`, `== text ==>` | the connector's text |
| `A --> B --> C`, `A & B --> C & D`, `;` between statements | chains and groups: a connector for every pair |
| quoted labels `A["text (with) brackets"]`, `<br/>` | the label, with a line break |
| `%% comment` | ignored |
| `subgraph ... end`, nested subgraphs | a light frame with the subgraph title at its top, behind its nodes (an outer frame behind inner frames); a `direction` in a subgraph is ignored, reported |
| `style`, `classDef`, `class`, `linkStyle`, `click` | ignored, reported once each kind |
| other diagram types (`sequenceDiagram`, `classDiagram`, ...) | refused with a message naming the kind |

Layout: layers by the longest path from a node nothing points at (a link back to an earlier node is ignored for the layers), nodes of a layer in the order the text first names them, layers centred, 1.6 x 0.7 in boxes; the page is made large enough. A subgraph's frame is drawn round the boxes of its nodes and child frames, with a band at the top for its title. A later mention of a node with a label names it. Limits: 200 nodes, 200 KB; more is refused, not cut. A line that cannot be read stops the import with its line number and nothing is added.

Tests: the reader (shapes, labels, chains, quotes, comments, subgraphs and nesting, the loss messages, refusals, layers with a loop), the new page and its one undo step down to the bytes, the directions, frames behind their nodes (also nested), a refused text adds nothing, and the MCP tool (new page, losses, below the root, not both inputs).

**Export as Mermaid text (2026-12-19; subgraphs and styles 2026-12-21).** `Engine::export_mermaid(page)` (MCP `export` with `format: "mermaid"`, and File > Export > "Mermaid flowchart" as `.mmd`) writes a page as a `flowchart` in the subset above: each plain box, rounded box, ellipse or diamond is a node (`n1`, `n2`, ... in page order) with its text; glued connectors between two of them are arrows, with their text as a link label (`-->`, `<-->` for arrowheads at both ends, `---` for none). The direction is chosen from the layout: left to right when the nodes lie wider than tall, otherwise top to bottom. A plain rectangle with text, drawn before other shapes, whose box holds the centre of at least one shape drawn later and which no connector is glued to, is written as a `subgraph` frame (`s1`, `s2`, ...) around the nodes inside it; frames inside frames nest, and a frame is not counted as a node (`subgraphs` in the result). Fills, line colours, widths, dash patterns, text colours and font sizes are written as Mermaid `style` lines for nodes and frames and `linkStyle` lines for links (numbered in link order); bold, italic, underline, font family, opacity, gradients, patterns, alignment and arrowhead shapes other than plain arrows cannot be written and are named in `notes`. What else cannot be written is in `notes`: shapes that are not a plain box, ellipse or diamond (lines, free forms, triangles, pictures, groups), connectors without two glued shape ends, a start arrowhead without an end arrowhead, positions (Mermaid stores no layout), a `|` in a link's text (written `/`), and shapes without text (they come back with the node id as text). A double quote in a node's text is written as Mermaid's `#quot;` and a line break as `<br/>`. Tests: `mermaid_export.rs` unit tests (nodes, links, nested subgraph frames read back, style lines and the notes) and `layoutcraft-engine/tests/mermaid_export.rs` (an imported chart written and read back, LR kept, the notes). **Not built:** sequence and class diagrams; the link types stay plain arrows (look is in `linkStyle`).

**Mermaid sequence diagrams (2026-12-22).** `Engine::export_mermaid_sequence(page)` (MCP `export` `mermaid-sequence`, File >
Export) writes the shapes made from the UML stencil's Lifeline and Actor masters as participants, left to right, and the
connectors between them as messages, top to bottom, a dashed line as a reply. A connector end glued to a lifeline is that
lifeline; a loose end is the lifeline it stands on, across. Activations, notes, loops and other message kinds are not written,
and LayoutCraft does not read sequence diagrams. Test `layoutcraft-engine/tests/mermaid_sequence.rs`. Not checked in a Mermaid
renderer.

**Mermaid class diagrams (2026-12-22).** `Engine::export_mermaid_classes(page)` (MCP `export` `mermaid-classes`, File > Export)
writes the shapes made from the Class and Interface masters as classes (the first line of the text is the name, each further
line a member, divider lines left out) and the connectors between them as relations: hollow triangle (inheritance, realisation
when dashed), hollow and filled diamonds, arrows, plain lines. Multiplicities, packages and notes are not written, and
LayoutCraft does not read class diagrams. Test `layoutcraft-engine/tests/mermaid_classes.rs`. Not checked in a Mermaid renderer.

## Graphviz DOT reader (todo T4-07, engine and MCP)

2026-12-17. `Engine::import_dot(text, name)` and the MCP tool `import_dot` (tool 94) draw a DOT graph on a NEW page in one undo step, with the layered
drawing of the Mermaid reader (`draw_flowchart`). Written from the public DOT grammar; no Graphviz code was read or used (AGENTS.md 15).

- **Read:** `digraph` / `graph` (also `strict`), node statements with `label` and `shape` (box-like, ellipse-like, diamond, rounded), edges `->` and `--`,
  chains `a -> b -> c`, groups `a -> {b c}`, edge `label`, `rankdir` (TB, LR, BT, RL), quoted and unquoted ids, `//`, `/* */` and `#` comments.
- **Clusters (2026-12-23):** a `subgraph cluster...` is drawn as a titled frame behind its nodes, nested ones inside their outer frame (32 deep
  at most). Other subgraphs only group statements, as in Graphviz. The frame is a plain rectangle, not a container.
- **Reported in `losses`, not drawn:** colours, fonts, sizes, line styles, arrow heads, `node [..]`
  and `edge [..]` defaults, ports, an undirected graph's missing arrows (drawn with arrows). Other text is refused with its line.
- At most 200 nodes and 200 KB. Tests: `dot.rs` unit tests, `layoutcraft-engine/tests/dot_import.rs`, the MCP test.
- **Export (2026-12-21):** `Engine::export_dot(page)` (MCP `export` with `format: "dot"`, File > Export > Graphviz DOT as `.dot`, and
  MCP/desktop text paths) writes a `digraph G` with `rankdir` (LR/TB from the layout), nodes `n1..` with their label, shape (`box`,
  `ellipse`, `diamond`; `style="filled,rounded"` for rounded boxes), fill/line colour and pen width, dash style, text colour and size
  (points), and glued connectors as edges with their label, `dir=both/none/back` for non-default arrowheads and line colour/width/dash;
  `notes` name skipped shapes, loose connectors, bold/italic/font family/opacity/gradients/patterns and missing positions. The text
  reads back through the DOT reader.
- **Clusters (2026-12-21):** containers and lists on the page become `subgraph cluster_<id> { label="..."; ... }` blocks (the
  container's or list's own text labels the cluster; its shape is not a node), with the shapes they hold written inside; nested
  containers or lists are written inside their outer cluster (noted). Test `dot_writes_containers_and_lists_as_cluster_subgraphs`.
- **HTML-like and record labels (2026-12-23):** an HTML-like label (`<...>`) is read as its words, a line per `<br/>` and table row, without
  formatting or table lines; until then such a file was refused. A `record` or `Mrecord` label shows one field per line.
- **Not built:** a window inside the app (desktop File > Open opens `.dot`/`.gv` as a new drawing, 2026-12-19; the table window is the model),
  record fields as separate shapes, edge ports.

## GraphML reader (todo T4-07, engine and MCP)

2026-12-19. `Engine::import_graphml(text, name)` and the MCP tool `import_graphml` (tool 102) draw a GraphML graph on a NEW page in one undo
step, with the layered drawing of the Mermaid reader (`draw_flowchart`, top to bottom because GraphML stores no layout). Written from the
public GraphML format description; no GraphML tool or library code is used, and the XML is parsed with `roxmltree`, bounded to 200 KB and
refusing a DTD.

- **Read:** `graphml`, `key` (with `for`, `attr.name` and a `<default>`), `graph` with its `edgedefault` (or an edge's `directed`),
  `node` and `edge` with `data`. A node's label is the text of its `label` or `name` key (not case sensitive), else the node id; an edge's
  label is the text of its `label` or `name` key. A node's `shape` key may be box-like (rectangle, box, square, plain box), rounded (round,
  rounded, stadium), ellipse-like (ellipse, oval, circle) or diamond; else a box. Key defaults are used when a node or edge has no data for
  the key. At most 200 nodes and 200 KB.
- **Reported in `losses`, not drawn:** other node, edge and graph data (by key name), unknown keys, nested graphs of a node that a connector
  ends on (drawn without a frame), graph-level and node extension elements of other vocabularies (such as yEd's shape nodes, which leaves the node named by its id),
  ports, hyperedges, `<desc>` descriptions, an undirected graph or edge (drawn with arrows from the source to the target), and an edge that
  names a node that is not in the file (left out). Malformed XML, a DTD, a root that is not `<graphml>`, and a graph with no nodes are
  refused in plain words.
- Tests: `graphml.rs` unit tests, `layoutcraft-engine/tests/graphml_import.rs` (hand-written GraphML of our own), the MCP test and a tool-list
  entry.
- **Export (2026-12-21):** `Engine::export_graphml(page)` (MCP `export` with `format: "graphml"` as `.graphml`, File > Export > GraphML, and
  the MCP/desktop text paths) writes a GraphML `graph` (`edgedefault="directed"`) with node keys `label` and `shape` (`box`, `rounded`,
  `ellipse`, `diamond`) and an edge key `label`, one `<node>` per plain shape and one `<edge>` per connector with two glued ends; `notes`
  name skipped shapes, loose connectors and that positions, colours and styles are not written. The text reads back through the GraphML
  reader.
- **Nested graphs (2026-12-21):** a container or list is written as its node holding a nested `<graph id="g...">` with the shapes it
  contains (nested containers or lists are flattened into the outer node's graph and noted); since 2026-12-23 the reader draws a node with a
  graph of its own as a titled frame round what it holds (a plain rectangle, not a container). Test
  `graphml_writes_containers_and_lists_as_nested_graphs`.
- **Positions (2026-12-23):** when every node has a finite `x` and `y` (node keys with those names), the nodes are placed accordingly, scaled until no
  two boxes overlap (at most 100 in across), y growing downwards. The units are unknown, so only the relative places are kept. Test
  `tests/graphml_import.rs`.
- **Not built:** a window inside the app (desktop File > Open opens `.graphml` as a new drawing, 2026-12-19), colours/fonts/styles, coordinates in a tool's own extension, GraphML ports,
  hyperedges.

## Export to a presentation (todo T4-01, engine, MCP and desktop)

2026-12-17. `Engine::export_pptx` and `export` with format `pptx` (MCP) write a `.pptx`: one slide per page, each a picture of the page (PNG at 192
pixels to the inch), the page name as the picture's alternative text. The slide size is the first page's size (at most 56 inches, the format's limit,
the page scaled down to fit); a page of another size is fitted inside it. **The slides are pictures, not editable shapes.** The package follows the
public Office Open XML layout (one master, one blank layout, a plain theme of our own); the test reads every part back (well formed XML, PNG pictures,
slide count and size). It was NOT opened in PowerPoint or another presentation program: that check is still to do on a maintainer's machine.
`zip` (MIT, already used by `layoutcraft-vsdx`) became a dependency of `layoutcraft-engine`.

2026-12-19. File > Export in the desktop app offers "Presentation (.pptx: every page as a slide picture, not editable shapes)" and writes the
same package (`desktop_export` in `layoutcraft-app/src/main.rs`); the status line says how many slides were made and that they are pictures, not
editable shapes. Test: `the_export_window_offers_a_presentation` (the window lists it and the desktop path writes a presentation package, not the
SVG fallback).

2026-12-21. **Document properties in the presentation:** when any of the drawing's properties are set (title, subject, creator,
keywords, description, category — the fields of File > Document Properties), the package carries them in `docProps/core.xml`
(`dc:title`, `dc:subject`, `dc:creator`, `cp:keywords`, `dc:description`, `cp:category`), with the content type and package
relationship that part needs; with all of them empty there is no `docProps/core.xml` and the package is as before. Test:
`document_properties_are_written_into_the_presentation`.

Not built: speaker notes, editable shapes on the slides, a choice of pages, hyperlinks.

## Process simulation (docs/79)

2026-12-24. Process > Simulate (ribbon command **Simulate**, id `simulateProcess`, Process > Verify) opens the Process Simulation window for the
shown page, and the MCP tool `simulate_page` runs the same analysis for an assistant. Engine: `Engine::simulate_page`
(`layoutcraft-engine/src/simulation.rs`); core crate `rust/layoutcraft-sim`. Parameters come from Shape Data rows on the BPMN shapes and
connectors: `SIM_TriggerCount` on start events, `SIM_Probability` on sequence flows out of exclusive or inclusive gateways, and for Time
analysis `SIM_Duration` on timed activities and intermediate events and `SIM_InterArrival` on start events. `docs/79-simulation.md` has
the rules, the supported and unsupported constructs and the result fields.

- **Level 1, Validation:** a trigger count of tokens per top-level start event travels through tasks, gateways and events; the result counts
  tokens through each sequence flow, activity and end event, shows which flows were activated, and reports tokens that did not finish and
  where they stopped.
- **Level 2, Time:** tokens arrive at sampled inter-arrival intervals, timed activities take sampled service times, and parallel joins wait
  for the slower branch. Results give throughput time (minimum, maximum, mean, sum) over finished tokens, waiting, service and throughput
  time per activity, and the time of the last finish. Activities have unlimited capacity at this level, so activity waiting time is zero;
  Level 3 resource queues, capacity/cost configuration, multiple resource requirements, std dev/total wait/bottleneck ranking and per-resource tabs are built ([96](96-simulation-resources.md), [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md), [99](99-simulation-statistics-bottlenecks.md)), all four Level 4 calendar slices add weekly/daily/monthly/yearly resource calendars, 24/7 default, a `SIM_StartDate` start date/time, whole-day holidays, named calendar definitions with a default fallback, the Process > Calendars window and available-time results ([100](100-simulation-calendars.md), [101](101-simulation-calendar-recurrence.md), [102](102-simulation-calendar-definitions.md), [103](103-calendar-editor-window.md)), SIM-31 is complete (with time zones/DST and recurrence end/count limits), both SIM-40 slices add named scenarios, Shape Data overrides, duplicate/delete, replicated runs with aggregate statistics, scenario tabs/override editor in Process > Simulate and the What-If Comparison window ([104](104-simulation-scenarios-replications.md), [105](105-what-if-comparison-window.md)), SIM-40 is complete (with subset scenario properties and key-mean comparison limits), the first SIM-41 slice adds the read-only simulation view with red frames and `Problem` tags on shapes/connectors with missing or invalid data ([106](106-simulation-read-only-view.md)), SIM-44 adds Excel results export and a pre-run Check Process gate ([107](107-simulation-export-precheck.md)), SIM-44 is complete (with text-only workbook and Check Process errors-only gate limits), the first SIM-42 slice adds BPSim 1.0/2.0 XML read/write for the supported subset and `.bpm` BPSimData.xml import ([108](108-simulation-bpsim.md)), the second SIM-42 slice adds BPSim scenario description/seed/replication and named scenario mapping ([109](109-simulation-bpsim-scenarios.md)), the third SIM-42 slice exposes BPSim export in the Export pane and MCP ([110](110-simulation-bpsim-export-app-mcp.md)), the fourth SIM-42 slice adds standalone BPSim import via `Engine::import_bpsim_xml` ([111](111-simulation-bpsim-standalone-import.md)), the fifth exposes it in Process > Simulate's **Import BPSim...** button and the MCP `import_bpsim` tool ([112](112-simulation-bpsim-import-app-mcp.md)), the sixth maps performer capacity/fixed/hourly cost to/from BPSim resource ElementParameters ([113](113-simulation-bpsim-resource-settings.md)), the seventh maps named calendar definitions to/from BPSim Scenario Calendar iCalendar elements ([114](114-simulation-bpsim-calendars.md)), SIM-42 is complete (with subset/iCalendar recurrence limits), and the second SIM-41 slice adds live progress with **Stop/cancel** in Process > Simulate and a progress/cancel control API in the sim crate and engine ([115](115-simulation-live-progress.md)) without token movement; SIM-41 is complete (maintainer decision 2026-12-25: token-movement animation is optional and not built).
- **Window:** level strip (1 Validation, 2 Time, 3 Resources, 4 Calendars), a read-only note, scenario name, scenario tabs (Drawing base + named scenarios) with New scenario / Duplicate / Delete scenario and an override editor (element, row, value), Run, Export CSV..., **Export Excel...**, **Highlight problems on the diagram**, What-If..., result tables (resource table at Level 3), and findings with a link that selects
  the shape or connector they are about; with the highlight checkbox on, shapes/connectors named by error findings are framed in red with a `Problem` tag on the drawing. Before running, Check Process errors block the run and are listed under **Pre-run check (Check Process)** with a **Run anyway** checkbox. The controls are named for assistive technology and work by keyboard. Opening, running, switching
  the level and exporting never change the drawing (no undo step); a parameter is edited as ordinary Shape Data and undoes in one step.
- **MCP:** `simulate_page` takes the page, level (`validation`, `time` or `resources`), seed and run limits, changes nothing and returns the run as JSON;
  an error finding is an `isError` result naming its rule and shape. The server has 144 tools.
- **Wording and limits:** this is a what-if **estimate from one seeded run, not a guarantee**, and it is **not** a BPMN execution engine:
  it makes no BPMN 2.0 execution or conformance claim and no BPSim conformance claim. What was not simulated or was simplified is listed
  under Notes (a call activity treated as an activity, an end event with a definition treated as plain, things the export could not say),
  and unsupported constructs are refused with errors naming the element. Only one process (the first with content) is simulated per page;
  scenario description/level/seed/replications in the window, a seed field in Simulate, the animated live run with Start/Stop, BPSim scenario and
  BPSim iCalendar recurrence conversion, optional canvas token-movement animation, live runs in the browser host and translation of the engine's simulation messages are not built. Tested by engine, app frame and MCP tests; the window was not tried by hand and results were not
  compared with another simulator.

## Process simulation: inclusive gateway and event delays (docs/92, SIM-23 first slice)

2026-12-25. First slice of SIM-23: inclusive gateways and optional intermediate-event delays in Levels 1 and 2.

- **Engine:** `layoutcraft-sim` supports `NodeKind::InclusiveGateway` with activation probabilities (`SIM_Probability`, independent per
  outgoing flow, default fallback; equal split when unset), activation groups and inclusive joins that wait only for selected branches that
  can reach the join (`waiting at an inclusive join` when unfinished), and refuses nested inclusive splits on the graph. Intermediate
  catch/throw events take an optional `SIM_Duration` at Level 2 (zero when absent). Standard loops get a specific refusal because the manual
  does not define the loop condition rule; multi-instance, boundary, event-based/complex gateways, event sub-processes and ad-hoc/transaction
  sub-processes remain refused.
- **Hosts:** no new Shape Data rows or MCP tools; `Engine::simulate_page`, the Process > Simulate window and MCP `simulate_page` pick the new
  rules up from the page; the tool count stays 135.
- **Tests:** `layoutcraft-sim` tests for inclusive split/join, activation probabilities, default flow, nested split refusal and Level 2
  timing; `layoutcraft-engine/tests/simulation.rs` checks inclusive gateway probabilities and intermediate-event delays read from Shape Data.
- **Limits:** only one activation group per token (nested inclusive splits refused); branches that statically reach a join but are routed
  away can leave tokens waiting and stuck; event-based gateway, boundary events, event sub-process semantics and standard-loop evaluation
  remain for the next SIM-23 slice; see [92](92-simulation-inclusive-gateway.md).

## Process simulation: event-based gateway and timer boundary events (docs/93, SIM-23 second slice)

2026-12-25. Second slice of SIM-23: exclusive event-based gateways and timer boundary events in Levels 1 and 2.

- **Engine:** `layoutcraft-sim` supports exclusive event-based gateways whose targets are intermediate catching events with a definition
  (Validation picks one catching route by `SIM_Probability`/equal shares; Time analysis picks the target with the shortest sampled
  `SIM_Duration` wait, missing = 0, ties by model order, and refuses probabilities), and timer boundary events on timed activities at
  Level 2 (interrupting cancels host completion and records elapsed host time, non-interrupting spawns a token, late timers ignored,
  boundary `SIM_Duration` required). Parallel event-based gateways, non-timer boundary definitions, boundary on expanded sub-processes
  and timer boundary events at Validation are refused with plain messages.
- **Hosts:** no new Shape Data rows or MCP tools; the Process > Simulate window and MCP `simulate_page` use the new rules through the same
  engine call; tool count stays 135.
- **Tests:** `layoutcraft-sim` Level 1/2 tests for event-based gateway routing, targets, waits and refusals and interrupting/non-interrupting
  boundary timers; `layoutcraft-engine/tests/simulation.rs` reads event-target and boundary `SIM_Duration` rows from Shape Data.
- **Limits:** event-based gateway is exclusive only; boundary timers cover timed activities only and are not listed in `activities`;
  event sub-process semantics and a standard-loop evaluation rule remain for the next SIM-23 slice; see
  [93](93-simulation-event-gateway-boundary.md).

## Process simulation: event sub-process and standard loop (docs/94, SIM-23 third slice)

2026-12-25. Third and final slice of SIM-23: top-level timer event sub-processes and `SIM_LoopCount` standard loops.

- **Engine:** `layoutcraft-sim` simulates standard-loop activities using required `SIM_LoopCount` (whole number at least 1; Level 1 counts
  executions, Level 2 sums independently sampled durations; loop condition not evaluated; refused on expanded sub-processes) and top-level
  timer event sub-processes at Level 2 with one timer start event (`SIM_Duration` wait from run start; interrupting cancels other active
  tokens and records elapsed active activity time, non-interrupting spawns a token, late timers after main flow do not fire). Multi-instance
  markers, transaction/ad-hoc sub-processes, nested/non-timer/multi-start event sub-processes and flow-touching event sub-processes are
  refused with plain messages. `Engine::simulate_page` reads the new `SIM_LoopCount` Shape Data row.
- **Hosts:** no new MCP tools; tool count stays 135. The Process > Simulate window and MCP `simulate_page` use the rules through the same
  engine call.
- **Tests:** `layoutcraft-sim` Level 1/2 tests for standard loops and event sub-process interrupting/non-interrupting/cancelled/late cases;
  `layoutcraft-engine/tests/simulation.rs` reads `SIM_LoopCount` and event sub-process start `SIM_Duration` from Shape Data.
- **Limits:** event sub-process triggers are top-level timer waits only (message/error/signal/conditional starts wait for SIM-24); standard
  loop condition/`loopMaximum` are not evaluated; SIM-23 is complete with documented refusals; see
  [94](94-simulation-event-subprocess-loop.md).

## Process simulation: message, signal and link event matching (docs/95, SIM-24)

2026-12-25. SIM-24: all page processes (pools) are simulated together, with message, signal and link intermediate events matched by flow or key.

- **Engine:** `layoutcraft-sim` adds `ProcessGraph::from_processes`, `simulate_level1_processes` and `simulate_level2_processes`; all page
  processes with content are simulated together and collaboration message flows are counted in `flows`. Intermediate message throw/catch
  events match by outgoing message flow or key (message reference, event name, id), queue messages sent before a catch arrives, and report
  waiting tokens as `waiting for a message`; signal throws broadcast to currently waiting catches of the same name (`waiting for a signal`);
  link throws jump to the same-named link catch. Missing/ambiguous pairs and message flows with wrong endpoints are refused with plain
  `InvalidModel`/`Unsupported` findings naming the event; message/signal/link events take no `SIM_Duration`. `Engine::simulate_page` passes
  all processes and message flows and notes how many were simulated together.
- **Hosts:** no new Shape Data rows or MCP tools; tool count stays 135.
- **Tests:** new `layoutcraft-sim/tests/events.rs` (link jump, missing pairs, signal broadcast, two-pool message flow Levels 1 and 2) and
  `layoutcraft-engine/tests/simulation.rs` two-pool collaboration and missing message pair from Shape Data.
- **Limits:** intermediate message/signal/link events only; message start/end events, send/receive tasks, message boundary events and
  message/signal event sub-process starts are not matched yet; signals are not queued when no catch is waiting; link keys need one catch;
  see [95](95-simulation-message-signal-link.md).

## Process simulation: resources and queueing (docs/96, SIM-30 first slice)

2026-12-25. First Level 3 resource-analysis slice: resources from the model's Performers definitions, FIFO queueing and resource results.

- **Engine:** `layoutcraft-sim` adds `Level3Results`/`ResourceResult` and `simulate_level3_processes` (shared Level 2 runner): performer
  definitions are resources with capacity 1; timed activities claim one resource via `SIM_Resource` (id or case-insensitive name) or their
  `BPMN_Performers` assignment; FIFO queues by resource; activity wait/service/throughput start at acquisition; interrupting boundary or
  event sub-process releases the resource; results add per-resource busy time, idle time, utilisation, acquisitions and wait statistics.
  Missing/undefined resources, non-timed claims, multiple resources and capacity 0 are refused with findings; Level 2 refuses resources.
- **Hosts:** `Engine::simulate_page` level `Resources` (`SimulationOptions::resources()`), JSON level `"resources"` with a `resources` array;
  Process > Simulate offers **3 Resources**, draws the resource table and writes a Resources CSV section; MCP `simulate_page` accepts
  `level: "resources"`. No new MCP tools (135).
- **Tests:** `layoutcraft-sim/tests/level3.rs` (5 queueing/capacity/interruption/refusal tests), engine `tests/simulation.rs` Performers +
  `SIM_Resource`/`BPMN_Performers` resource test, MCP Level 3 assertion; app `cargo check` passed.
- **Limits:** resource cost, configurable counts, multiple resources per activity, standard deviation, bottleneck ranking and
  per-resource tabs were added in [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md) and
  [99](99-simulation-statistics-bottlenecks.md), completing SIM-30; no currency unit; calendars are SIM-31; see [96](96-simulation-resources.md).

## Process simulation: resource counts and cost (docs/97, SIM-30 second slice)

2026-12-25. Second Level 3 slice: configurable resource capacity and costs, activity fixed cost and run cost totals.

- **Engine:** Performer definitions gain optional `resourceCount` (default 1), `resourceFixedCost` and `resourceHourlyCost` (default 0);
  `SIM_ActivityCost` on a timed activity sets its fixed cost per service start. Level 3 results add per-resource `fixedCost`, `hourlyCost`,
  `unitCost`, `totalCost` and `Level3Results.costs` (`activityFixed`, `resourceFixed`, `resourceUnit`, `totalFixed`, `totalUnit`, `total`);
  rules: resource fixed = `capacity * fixed`, resource time = `busy_time / 60 * hourly`, activity fixed per service start. Invalid/negative
  costs and non-timed activity costs are refused.
- **Hosts:** Performers window shows/edits the three resource fields (en/de/es); Process > Simulate shows a cost summary and fixed/time/total
  resource columns plus CSV cost rows; MCP `define_bpmn_performer` accepts the three resource keys and `simulate_page` Level 3 JSON includes
  the cost fields. No new MCP tools (135).
- **Tests:** `layoutcraft-sim/tests/level3.rs` cost/capacity/refusal tests (74 sim tests total), engine simulation test with performer
  count/costs and `SIM_ActivityCost` (13 engine tests), MCP Level 3 cost assertions; app `cargo check` passed.
- **Limits:** multiple resources per activity (AND/OR/quantity) were added in [98](98-simulation-resource-requirements.md) and standard
  deviation, total waiting, bottleneck ranking and per-resource tabs in [99](99-simulation-statistics-bottlenecks.md), completing SIM-30;
  one run in simulated minutes with no currency unit; see [97](97-simulation-resource-costs.md).

## Process simulation: multiple resource requirements (docs/98, SIM-30 third slice)

2026-12-25. Third Level 3 slice: several resources per activity, AND/OR requirement groups with backtracking option choice, quantities and
all-or-nothing shared FIFO queueing.

- **Engine:** `ResourceNeed { resource, quantity }` and requirement groups `Vec<Vec<ResourceNeed>>` on `Parameters::resource_assignments`
  (`with_resource_groups`/`set_resource_groups`; the old list builder makes one required group per resource). Validation rejects empty
  groups, undefined resources, quantity 0, quantity above capacity and requirement sets that can never fit together. A ready activity
  chooses one option per group in listed order with backtracking, acquires the full set all-or-nothing and never holds part of it while
  waiting; queued activities wait in one shared FIFO queue (strict head-of-line fairness) and start from the front when capacity frees.
  Busy time adds `elapsed * quantity`, acquisitions count distinct resources, and resource wait adds one sample per acquisition; costs
  scale with busy units. Interruptions release every held unit; an interrupting event sub-process clears queued requests.
- **Hosts:** `SIM_Resource` on an activity shape supports `;` required groups, `|` alternatives and optional `Name x2` / `Name x 2` /
  `Name *2` / `Name*2` quantities, resolving resource ids or case-insensitive performer names; `BPMN_Performers` stays required groups of
  one unit. Undefined names, zero/non-number quantities and empty options are `invalid-parameter` findings naming the shape. Result types,
  JSON, window, CSV and tool list are unchanged; MCP `simulate_page` level `resources` picks the syntax up. No new MCP tools (135).
- **Tests:** `layoutcraft-sim/tests/level3.rs` 9 tests (77 sim tests total), engine `tests/simulation.rs` 14 tests including
  `resource_requirement_syntax_supports_and_or_and_quantity` (2 performer tests), MCP Level 3 test extended with `Doctor | Nurse x2`;
  no app source or locale change.
- **Limits:** standard deviation, total waiting, bottleneck ranking and per-resource tabs were added in
  [99](99-simulation-statistics-bottlenecks.md), completing SIM-30; option choice is listed-order first-fit with backtracking (no
  cost/load optimisation); strict FIFO can idle a free resource behind a blocked front request; no parameter editor in the window; no
  currency unit; calendars are SIM-31; see [98](98-simulation-resource-requirements.md).

## Process simulation: statistics, total waiting, bottleneck ranking and resource tabs (docs/99, SIM-30 fourth slice, SIM-30 complete)

2026-12-25. Fourth and final Level 3 slice: population standard deviation in every statistic, run total waiting, bottleneck ranking,
served activities per resource and per-resource result tabs.

- **Engine:** `Stats` gains `std_dev` (population standard deviation via Welford; zero for one sample) for throughput, activity and
  resource wait statistics; `Level2Results` gains `total_wait` (sum of activity wait sums, zero at Level 2); `ResourceResult` gains
  `bottleneck_rank` (1-based among acquired resources, sorted by utilisation, waiting total, busy time and id; unused unranked) and
  `activities` (timed activity ids that acquired it, first-acquisition order, unique). JSON adds `stdDev`, `totalWait`, `bottleneckRank`
  and `activities`. No new Shape Data rows or MCP tools (135).
- **Hosts:** Process > Simulate shows total waiting under the time summary, compact statistic cells as `min / mean ± std / max`, a
  bottleneck summary line, a **Summary** tab and one tab per resource; a resource tab shows rank, capacity/busy/idle/utilisation/
  acquisitions, fixed/hourly/time/total cost, a wait-statistics grid (count, min, max, mean, std dev, total) and the activities it served
  with their time statistics. CSV adds throughput/activity/resource std-dev columns, a Total wait summary column, Bottleneck rank and
  Activities resource columns; new labels in en/de/es.
- **Tests:** `layoutcraft-sim/tests/level3.rs` 10 tests (78 sim tests total), engine simulation test 14 (plus 2 performer tests), MCP
  Level 3 JSON assertions (`totalWait`, `stdDev`, `bottleneckRank`, `activities`), app frame test extended with a Doctor resource, total
  waiting, bottleneck summary, Doctor tab selection and Level 3 CSV columns.
- **Limits:** population std dev over one run's samples; `total_wait` sums activity entries (not per-token accumulated wait); bottleneck
  ranking is a deterministic utilisation/wait/busy/id heuristic, not causal analysis; one run in simulated minutes, no currency unit, no
  parameter editor or saved scenarios; calendars are SIM-31 ([100](100-simulation-calendars.md)); see [99](99-simulation-statistics-bottlenecks.md).

## Process simulation: resource calendars (docs/100, SIM-31 first slice, Level 4)

2026-12-25. First Level 4 calendar slice: weekly availability per resource, 24/7 default, queueing and work skipping closed periods, and
available time/calendar text in results.

- **Engine:** `calendar.rs` parses weekly availability text (`;` clauses, day lists/ranges including wrapping, `HH:MM-HH:MM` ranges, start
  included/end excluded, `24:00` end, merged overlaps; Monday 00:00 origin, 1440-minute day, 10080-minute week) with plain errors; `Resource`
  gains `Option<Calendar>` (`Parameters::with_resource_calendar`/`set_resource_calendar`/`clear_resource_calendar`). `simulate_level4` /
  `simulate_level4_processes` return the Level 3 result shape under calendars; Level 3 ignores calendars. Level 4 acquires only when chosen
  resources are open, schedules internal wake-ups at the next opening of closed queued options, works only while all held resources are open
  together, keeps activity wait/service/throughput and boundary/event sub-process timers wall-clock, counts `busy_time` only in common open
  working minutes and `available_time` as open minutes up to the horizon times capacity; invalid or never-overlapping requirement calendars
  are refused. `ResourceResult` gains `available_time` and `calendar`; JSON adds `availableTime` and `calendar`; horizon counts only
  processed events (cancelled/stale finishes ignored).
- **Hosts:** performer definitions gain optional `calendar` (metadata/model/`.vsdx`, validation, `to_json`/`from_spec`), Performers window
  form field with localized hint (en/de/es), MCP `define_bpmn_performer` accepts `calendar`; Process > Simulate adds **4 Calendars**, shows
  an Available column and Calendar/Available in the resource tab, CSV adds level `calendars`, Available and Calendar columns; engine level
  `Calendars` and MCP level `calendars`. No new MCP tools (135).
- **Tests:** calendar unit tests (3; 86 sim tests total including 5 Level 4 fixtures in `tests/level4.rs`), engine simulation test 15 (plus 2
  performer tests), MCP simulation test with calendar level assertions, app frame test with 4 Calendars and full app suite 444 + 1 + 5.
- **Limits:** weekly repeating only, Monday 00:00 simulated origin, no start date/holidays/time zone/DST/monthly or annual recurrence, no
  calendar editor, calendars on performer definitions only (not activities/unlimited resources), no BPSim iCalendar; see
  [100](100-simulation-calendars.md).

## Process simulation: calendar start date, recurrence and holidays (docs/101, SIM-31 second slice)

2026-12-25. Second Level 4 slice: a simulation start date/time, daily/monthly/yearly open rules and closed holiday dates.

- **Engine:** `SimulationStart` (`parse` of `YYYY-MM-DD HH:MM`, `T` separator or date-only midnight; default Monday 2024-01-01 00:00;
  Gregorian civil date arithmetic) and `Parameters::simulation_start` (`with_simulation_start`/`set_simulation_start`). `Calendar::parse`
  adds optional `Weekly`, `Daily`, `Monthly 1,15`/`1-5`, `Yearly 12-25`/`MM-DD` lists and `Holidays`/`Closed` whole dates
  (`YYYY-MM-DD` once or `MM-DD` every year); `intervals_on_date` evaluates weekly/daily rules through the start date's weekday and matches
  monthly/yearly/holiday rules by local date; `is_open_at_from`, `next_open_from_start`, `open_minutes_between_from` and
  `advance_open_minutes_from` use the start date. Level 4 runner helpers moved to date-based common open intervals (including all held
  resources), keeping the first slice's queueing, wake-up, wall-clock activity/timer and open-minute busy/available rules; requirement
  calendars must share an open minute within 28 years of the start (`calendars_overlap_within`). Level 3 ignores calendars and start dates.
- **Hosts:** `SIM_StartDate` on a top-level start event is read by engine `simulate_page` at level `calendars` (invalid/repeated differing
  dates are `invalid-parameter` findings; Levels 1-3 give an unused-parameter note). Performers calendar text accepts the new clauses; no new
  window controls or labels and no new MCP tools (135); MCP `simulate_page` level `calendars` and `set_shape_data` pick up the row.
- **Tests:** calendar unit tests 4 (89 sim tests total, 7 Level 4 fixtures), engine simulation test 16 (plus 2 performer tests), MCP dated
  calendar assertions, full app suite 444 + 1 + 5 passed (no app source change); wasm check, provenance and notices pass.
- **Limits:** no time zone/DST, recurrence end/count, last-day/nth-weekday form, partial holidays or extra open exceptions; start date is a
  Shape Data row and not repeated in results JSON/CSV; named calendar definitions, default calendar fallback and calendar editor remain;
  see [101](101-simulation-calendar-recurrence.md).

## Process simulation: named calendar definitions and default calendar (docs/102, SIM-31 third slice)

2026-12-25. Third Level 4 slice: model-wide named calendar definitions, performer references by id/name or inline text, a default calendar
fallback and four MCP tools (tool count 139).

- **Engine:** `CalendarDef { id, name, description, availability }` and `BpmnMeta.calendars`/`default_calendar` in metadata (model JSON and
  `.vsdx`); validation of unique id/name, availability text, default existence and performer calendar references (defined id/name or inline
  availability). Level 4 resolves a performer's calendar: non-empty id/name match uses the definition's availability; otherwise inline text;
  blank uses the default calendar; no default means 24/7. Level 3 ignores calendars/default; `ResourceResult.calendar` shows resolved
  availability text. Engine operations `bpmn_calendars_page`/`json`, `define_bpmn_calendar` (generated `cal_N` id or update by id, rename
  updates old name references), `remove_bpmn_calendar` (clears default and matching performer references), `set_bpmn_default_calendar` (empty
  clears); each accepted edit is one undo step and refused calls change nothing.
- **MCP:** new tools `get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar`, `set_bpmn_default_calendar`; oracle list and
  count test now 139 tools. No app source, window or locale change (Performers calendar field can hold a definition id/name; editor window
  next slice).
- **Tests:** `bpmn_calendars` unit test; engine simulation test 17 (named resolution by name/id, default Day shift vs Night shift, 24/7
  after clearing); MCP suite 52 tests including `bpmn_calendars_work_over_mcp`; sim tests unchanged 89; full app suite 444 + 1 + 5 passed;
  wasm check, provenance and notices pass.
- **Limits:** no calendar editor window; definitions in metadata/model JSON/`.vsdx` only (not `.bpmn` roots); deleting a calendar clears
  references rather than refusing; no time zones/DST or recurrence end/count; see [102](102-simulation-calendar-definitions.md).

## Process simulation: calendar editor window (docs/103, SIM-31 fourth slice, SIM-31 complete)

2026-12-25. Fourth and final SIM-31 slice: Process > **Calendars** window and one-step performer calendar assignments.

- **Engine:** `set_bpmn_performer_calendar(performer, Option<calendar>)` and `set_bpmn_performer_calendars(&[(performer, Option<calendar>)])`
  validate performer and calendar ids/names, reject unknown or duplicate entries, store named calendars by id, skip no-op assignments and
  write all accepted changes in one metadata write/undo step. Refused calls change nothing.
- **App:** ribbon command `bpmnCalendars` (Process > Verify, Calendars) in native/web ribbon; `bpmn_calendars_ui` BPMN Calendars window with
  definitions list (`name — availability`, default tag), New/Delete, Name/Description/Availability form with localized example hint,
  Default calendar checkbox (immediate set/clear, one undo step, disabled before first save), Save calendar, and resource availability
  matrix (blank = Use default/24/7 or a named definition; custom inline text shown as Custom and left untouched; Save assignments sends only
  changed rows in one undo step). Reloads on revision/page change; en/de/es labels (2572 keys each). No new MCP tools (139).
- **Tests:** engine performer tests 3 (`calendar_definitions_and_performer_assignments_are_one_undo_step_each`); app full suite 445 + 1 + 5
  including `process_calendars_window_defines_defaults_assigns_and_removes_calendars_in_one_undo_step`; engine simulation 17; sim 89; MCP 52.
- **Limits:** time zones/DST, recurrence end/count, last-day/nth-weekday and partial holidays are not built; definitions stay in metadata
  (not `.bpmn`); matrix assigns named definitions only; window not clicked by hand; see [103](103-calendar-editor-window.md).

## Process simulation: live progress with Stop/cancel (docs/115, SIM-41 second slice)

2026-12-25. Second SIM-41 slice (maintainer-approved smaller slice): live progress and Stop/cancel without token movement.

- **Sim crate:** `SimulationProgress { simulated_time, tokens_created, tokens_finished, events_processed }`, `Error::Cancelled`, and
  `simulate_level1/2/3/4_processes_with_control` taking a `FnMut(SimulationProgress) -> bool` callback (called per token creation/processing
  and per arrival/event; false stops with no results); existing functions pass an always-continue callback.
- **Engine:** `simulate_page_with_control` and `simulate_page_scenario_with_control` return a `SimulationRun` whose error finding has rule
  `cancelled` (`SimulationRun::cancelled`); an always-true callback gives the same JSON as the ordinary run.
- **App:** Process > Simulate adds **Start live run** (worker thread on an exported copy of the drawing package) with spinner, progress
  line (`simulated time`, finished/created tokens, events) and a **Stop** button; statuses for starting/stopping/stopped/finished/failed;
  other controls disabled while live; page change or window close cancels and joins; synchronous Run stays the fast path; browser reports
  live runs need the desktop app. Nine new en/de/es labels (2653 keys each).
- **Tests:** engine simulation 20 (new `simulation_reports_progress_and_stops_on_request`); app 450 + 1 + 5 (new
  `process_simulate_live_run_shows_progress_and_stops` with a deterministic slow live run, Stop and a completed small live run); sim 89,
  engine lib 122, MCP 54, wasm checks, provenance 1282 files, notices and locale parity pass.
- **Limits:** no token movement/animation (optional, not built; SIM-41 complete by maintainer decision 2026-12-25); browser host has no live
  worker; MCP stays synchronous; progress updates throttled to every 64 events in the window; see [115](115-simulation-live-progress.md).

## Process simulation: BPSim Scenario calendars (docs/114, SIM-42 seventh slice, SIM-42 complete)

2026-12-25. Seventh and final SIM-42 slice: named calendar definitions map to/from BPSim Scenario Calendar elements.

- **Engine:** `export_bpsim` writes each model calendar definition as `<Calendar id name>` containing an iCalendar VCALENDAR/VEVENT with
  SUMMARY/DESCRIPTION/DTSTART/DTEND and `X-LAYOUTCRAFT-AVAILABILITY` (the LayoutCraft availability text, iCalendar-escaped), in every
  Scenario; notes for default calendar and per-performer calendar references not represented. Parser reads Calendar elements into
  `BpsimScenario.calendars` (`BpsimCalendar { id, name, description, availability }`), unfolding lines and reporting foreign/plain
  calendars without the availability property as not mapped. `.bpm` and standalone imports call `apply_bpsim_calendars_to_meta` to
  update a calendar matched by id/name or create one (`cal_N`, unique names), adding `calendars` to the standalone summary.
- **Tests:** new `bpsim_round_trip_keeps_calendar_definitions` (export XML/VCALENDAR/availability/property/notes, parse back, import into
  existing and fresh drawings); BPSim tests 10; engine lib 122, simulation 19 + performers 3, layoutcraft-bpmn bizagi 11, engine
  `bizagi_import` 2, sim 89, MCP 54, app 449 + 1 + 5, enginetext 3; wasm checks, provenance 1281 files, notices and locale parity pass.
- **Limits:** iCalendar RRULE/FREQ/BYDAY rules from other tools are not converted; default calendar and per-performer calendar links not
  represented; first Scenario's calendars used when scenarios differ; see [114](114-simulation-bpsim-calendars.md). **SIM-42 complete.**

## Process simulation: BPSim performer resource settings (docs/113, SIM-42 sixth slice)

2026-12-25. Sixth SIM-42 slice: performer capacity and costs map to/from BPSim resource ElementParameters.

- **Engine:** `BpsimResource { count, fixed_cost, hourly_cost }` on `BpsimScenario.resources` from resource ElementParameters (Quantity,
  FixedCost, UnitCost, no Role); `export_bpsim` writes each performer with settings as `elementRef="<name>"` with Quantity (default 1)
  and FixedCost/UnitCost and notes kinds/descriptions/calendars are not represented; `.bpm` and standalone import update a performer
  matched by id/name or create a Role performer named after the reference (note), `resources` listed in the standalone summary.
- **Tests:** 2 new BPSim tests (round trip Doctor capacity 2/fixed 10/hourly 60 into an existing Doctor performer with identical Level 3
  results; create Nurse performer when none matches) and the `.bpm` single-scenario test now checks a created Doctor performer; BPSim
  tests 9; engine lib 122, simulation 19 + performers 3, layoutcraft-bpmn bizagi 11, engine `bizagi_import` 2, sim 89, MCP 54, app
  449 + 1 + 5, enginetext 3; wasm checks, provenance 1280 files, notices and locale parity pass.
- **Limits:** performer kind/description/calendar not represented in BPSim; UnitCost uses the hourly cost number directly; first
  scenario's resource settings used when several differ; a resource with only FixedCost maps as activity fixed cost; calendars remain;
  see [113](113-simulation-bpsim-resource-settings.md).

## Process simulation: standalone BPSim import in the app and MCP (docs/112, SIM-42 fifth slice)

2026-12-25. Fifth SIM-42 slice: Process > Simulate **Import BPSim...** and MCP `import_bpsim`.

- **App:** Simulate window adds **Import BPSim...** calling the `.bpsim` file dialog and `SimulationWindow::import_bpsim` (one undo step
  via `Engine::import_bpsim_xml`, status line `Imported BPSim 1.0 data: N row(s), M scenario(s) on page ...`, window refresh; browser
  reports unavailable). Five new en/de/es labels (2644 keys each).
- **MCP:** new tool `import_bpsim` (`path` `.bpsim`/`.xml` below root, optional `page`, `expectedRevision`) returning the JSON summary;
  oracle updated; 144 tools (count test updated).
- **Tests:** extended simulation app frame test (Import BPSim... button, `SimulationWindow::import_bpsim`, summary, one undo step,
  status line); new MCP test `bpsim_import_tool_applies_rows_and_scenarios` (summary, simulate_page level time 2 tokens/5 min makespan,
  scenario list, refusals); app 449 + 1 + 5, MCP 54, engine bpsim 7, engine lib 122, engine simulation 19 + performers 3, sim 89,
  layoutcraft-bpmn bizagi 11, engine `bizagi_import` 2, enginetext 3; wasm checks, provenance 1279 files, notices and locale parity pass.
- **Limits:** engine BPSim subset unchanged (no resource definitions/calendars, no embedded BPSim); browser cannot choose a BPSim file;
  see [112](112-simulation-bpsim-import-app-mcp.md).

## Process simulation: standalone BPSim import (docs/111, SIM-42 fourth slice)

2026-12-25. Fourth SIM-42 slice: engine import of a standalone BPSim document into an existing page.

- **Engine:** `Engine::import_bpsim_xml(page, bytes)` parses a BPSim 1.0/2.0 document, writes mapped rows to shapes/connectors by BPMN element
  id (one Scenario), or adds named scenarios with complete overrides (several Scenarios; base rows stay), allocating unique `scn_N` ids
  and names, returning a JSON summary `{page, pageName, version, rows, elements, scenarios, notes}`, refusing unreadable documents and
  collapsing all edits into ONE undo step (undo/redo tested). No app/MCP entry or locale change yet.
- **Tests:** 2 new engine tests (7 BPSim tests total); engine lib 122, simulation 19 + performers 3, layoutcraft-bpmn bizagi 11, engine
  `bizagi_import` 2, sim 89, MCP 53, app 449 + 1 + 5, enginetext 3; wasm checks, provenance 1278 files, notices and locale parity pass.
- **Limits:** no app/MCP import command; same BPSim subset (no resource definitions/calendars, no embedded BPSim); multi-scenario import
  keeps existing base rows; see [111](111-simulation-bpsim-standalone-import.md).

## Process simulation: BPSim export in the app and MCP (docs/110, SIM-42 third slice)

2026-12-25. Third SIM-42 slice: Export pane and MCP formats for BPSim 1.0/2.0 XML.

- **App:** File > Export adds **BPSim 1.0** and **BPSim 2.0** formats (`bpsim1`/`bpsim2`), saving `stem.bpsim` through the save dialog and
  reporting the version and engine notes in the status line via `desktop_export`. Five new en/de/es labels (2639 keys each).
- **MCP:** `export` accepts `bpsim1` and `bpsim2`, returning the BPSimData XML or writing it below the root with `path`; oracle enum
  and description updated; still 143 tools. Export notes are engine/app-side only.
- **Tests:** new app frame test `the_export_pane_offers_bpsim_xml`; MCP export test checks `bpsim1`/`bpsim2` text, file write below the
  root and refusal above it; full app 449 + 1 + 5, MCP 53, engine bpsim 5, engine lib 122, engine simulation 19 + performers 3, sim 89,
  layoutcraft-bpmn bizagi 11, engine `bizagi_import` 2, wasm checks, provenance 1277 files, notices and locale parity pass.
- **Limits:** engine subset unchanged (no resource definitions/calendars, no standalone import, no embedded BPSim); `.bpsim` is our
  standalone file extension; see [110](110-simulation-bpsim-export-app-mcp.md).

## Process simulation: BPSim scenario properties and named scenarios (docs/109, SIM-42 second slice)

2026-12-25. Second SIM-42 slice: BPSim Scenario description/seed/replication and named scenarios map both ways.

- **Engine:** `BpsimScenario` now has `seed` and `replications`; `Engine::export_bpsim` writes one Scenario per named `ScenarioDef`
  (id, name, description, seed, replication, ElementParameters from page rows merged with scenario overrides; scenario level noted as
  not represented) and keeps the single `scenario_1` base scenario when there are no named scenarios. `.bpm` import keeps a single
  BPSim Scenario's name/description/seed/replication as named scenario `scn_1` (base rows still applied) and maps several BPSim
  Scenarios as named scenarios `scn_1`, `scn_2`, ... with complete overrides and no base rows, normalising names/descriptions and
  reporting per-scenario mapped counts and unmapped items.
- **Tests:** `layoutcraft-engine/tests/bpsim.rs` 5 tests (named scenario export attributes/overrides, imported seed/replication,
  single `.bpm` scenario metadata, new multi-scenario `.bpm` mapping test with makespan 5 vs 8); layoutcraft-bpmn bizagi 11, engine
  `bizagi_import` 2, engine lib 122, engine simulation 19 + performers 3, sim 89, MCP 53, app 448 + 1 + 5, enginetext 3; wasm checks,
  provenance 1276 files, notices and locale parity pass.
- **Limits:** still no app/MCP BPSim export; scenario author/version/Start/Duration/base currency, resource definitions and calendars
  unmapped; one scenario per named scenario on export; see [109](109-simulation-bpsim-scenarios.md).

## Process simulation: BPSim 1.0/2.0 XML and .bpm BPSimData import (docs/108, SIM-42 first slice)

2026-12-25. First SIM-42 slice: a BPSim XML subset reader/writer and `.bpm` BPSimData.xml import.

- **Engine:** `bpsim.rs` parses BPSim 1.0/2.0 `BPSimData` into scenarios with mapped `SIM_*` rows (`ProcessingTime`->`SIM_Duration`,
  `TriggerCount`, `Probability` fraction->percent, `InterTriggerTimer`, `FixedCost`->`SIM_ActivityCost`, `Role`->simple `SIM_Resource`;
  five distribution forms; time units converted to minutes) and notes everything unmapped. `Engine::export_bpsim(page, version)` writes one
  Scenario from the page rows with notes for what it cannot write. `.bpm` import reads non-empty `BPSim*.xml` parts, applies the first
  Scenario's rows and reports mapped count, unmapped items, missing refs and extra scenarios; empty scaffolds are still ignored.
- **Provenance:** element/attribute names read from the CC BY 3.0 BusinessProcessSimulation/BPSim schemas; no schema file committed; not a
  BPSim conformance claim. No app/MCP export or locale change yet.
- **Tests:** 4 in `layoutcraft-engine/tests/bpsim.rs` (round trip with identical Level 3 results, export notes, import unmapped notes, `.bpm`
  import with a self-authored BPSim part); `layoutcraft-bpmn` bizagi 11 and engine `bizagi_import` 2 still pass; engine lib 122, engine
  simulation 19 + performers 3, sim 89, MCP 53, app 448 + 1 + 5; wasm check, provenance, notices and locale parity pass.
- **Limits:** one scenario exported/mapped; scenario attributes, resource definitions, calendars, complex `SIM_Resource`,
  `SIM_LoopCount`/`SIM_StartDate` and BPSim embedded in BPMN relationships are not mapped; no app/MCP BPSim export yet; see
  [108](108-simulation-bpsim.md).

## Process simulation: results Excel export and pre-run check (docs/107, SIM-44)

2026-12-25. SIM-44: simulation results export as an Excel workbook and Process > Simulate checks the process before running.

- **Engine:** `SimulationRun::to_csv(page_name, scenario)` holds the CSV generation moved from the app unchanged (CRLF text, `None` without
  results); `SimulationRun::to_xlsx(page_name, scenario)` writes one `.xlsx` package with one sheet per result table (Summary, Activities,
  Resources, Costs, Sequence flows, End events, Unfinished tokens, Notes where present) with the CSV columns as inline text cells and `Err`
  without results.
- **App:** Process > Simulate adds **Export Excel...** beside Export CSV..., saving `simulation.xlsx` through the save dialog and reporting the
  saved path. On every refresh the window runs `Engine::check_bpmn`; error findings are listed under **Pre-run check (Check Process)** with
  select-shape links and block the simulation (`The process check found N error(s); the simulation did not run.`) until **Run anyway** is
  ticked. Five new en/de/es labels (2634 keys each).
- **Tests:** engine simulation 19 including `simulation_results_export_as_csv_and_excel_workbook` (CSV sections; workbook read back by sheet
  with `workbook_csv`; missing-results errors); app frame test `process_simulate_precheck_blocks_invalid_diagram_until_run_anyway` and the
  extended simulation frame test checking the Export Excel... button and workbook bytes; full app suite 448 + 1 + 5; sim 89, MCP 53 unchanged;
  wasm check, provenance 1272 files, notices and locale parity pass.
- **Limits:** workbook cells are text only and it was not opened in Microsoft Excel; sheet names are fixed; the pre-run gate uses Check Process
  errors only (warnings/notes do not block) and Run anyway is per window; see [107](107-simulation-export-precheck.md).

## Process simulation: read-only view and missing-data highlights (docs/106, SIM-41 first slice)

2026-12-25. First SIM-41 slice: a read-only simulation view that frames shapes and connectors with missing or invalid data on the drawing.

- **Engine:** `SimulationRun::error_shapes()` returns shapes/connectors named by error findings in order, each once (notes and errors without a
  shape excluded); unit test `error_shapes_lists_each_error_shape_once_and_skips_notes_and_global_errors` and extensions to
  `missing_data_is_reported_with_the_shape_it_is_about` cover it.
- **App:** Process > Simulate shows `Read-only results: nothing in this window changes the drawing.` and a **Highlight problems on the diagram**
  checkbox (default on, enabled when error findings name shapes). While the window is open, the box is on and the run is for the shown page, the
  canvas frames each error shape/connector in red `SIMULATION_PROBLEM` with a `Problem` tag; unchecking, closing the window or changing page
  removes them; no drawing change or undo step. Three new en/de/es labels (2629 keys each).
- **Tests:** extended app frame test `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape`; engine lib 122,
  engine simulation 18, app 447 + 1 + 5, sim 89, MCP 53; wasm check, provenance 1271 files, notices and locale parity pass.
- **Limits:** only error findings with shapes are framed; the canvas remains editable; live progress with Stop came in [115](115-simulation-live-progress.md);
  optional token movement is not built; see [106](106-simulation-read-only-view.md).

## Process simulation: what-if comparison window (docs/105, SIM-40 second slice)

2026-12-25. Second and final SIM-40 slice: Process > Simulate scenario tabs and override editor, engine scenario comparison and the What-If
Comparison window.

- **Engine:** `Engine::compare_scenarios(page, left, right, options, replications)` returns `ScenarioComparison { left, right, cells }`
  (`ComparisonSide` scenario/level/seed/replications; `ComparisonCell` section Summary/Activity/Resource, element, name, metric, left, right,
  changed) over aggregate means: finished/unfinished tokens, makespan, throughput, total waiting, total cost, per-activity
  wait/service/throughput and per-resource available/busy/utilisation/cost; scenario runs honor their stored level/seed/replications;
  unknown scenarios are errors naming the side.
- **App:** Process > Simulate gains a Scenarios strip (Drawing base + named scenarios), New scenario, Duplicate, Delete scenario and an override
  editor (Element, Row, Value; Remove; one undo step per edit), runs the selected scenario and notes a replication count. **What-If...**
  opens the What-If Comparison window (level strip, Left/Right scenario choices or Base drawing, Seed, Compare; sides line, Changed cells
  count or no-differences line, table Element/Metric/Left/Right/Changed with differing rows in red marked `changed`). 54 new en/de/es
  locale keys (2626 each).
- **Tests:** engine `scenarios_override_rows_duplicate_and_replications_aggregate` extended with Fast vs Slow comparison (8 changed cells),
  base vs Fast and unknown-left error; app frame test `process_simulate_scenarios_and_what_if_comparison_mark_changed_cells`; full app suite
  447 + 1 + 5 passed; sim 89, MCP 53 unchanged; wasm check, provenance and notices pass.
- **Limits:** compares two sides' key aggregate means only; scenario description/level/seed/replications are not edited in the window; no
  persisted window state; see [105](105-what-if-comparison-window.md).

## Process simulation: named scenarios, overrides and replications (docs/104, SIM-40 first slice)

2026-12-25. First SIM-40 slice: model-wide named scenarios with Shape Data overrides, scenario level/seed/replications, duplicate/delete and
replicated runs with aggregated statistics (engine and MCP; the app scenario tabs and comparison window followed in [105](105-what-if-comparison-window.md)).

- **Engine:** `ScenarioDef { id, name, description, level, seed, replications, overrides }` and `BpmnMeta.scenarios` in metadata (model JSON
  and `.vsdx`), validated (unique ids/names, level enum, replications 1..10000, known SIM_* override rows, text values); scenario runs merge
  overrides over page rows per BPMN id through the same parsing/findings without editing the drawing. CRUD `bpmn_scenarios_page/json`,
  `bpmn_scenario`, `define_bpmn_scenario`, `duplicate_bpmn_scenario`, `remove_bpmn_scenario` (one undo step each, refused calls change
  nothing). `simulate_page_scenario`, `simulate_scenario` and `simulate_page_replications` with seeds base+i and `SimulationReplications` /
  `SimulationAggregate` statistics for finished/unfinished tokens, makespan, throughput mean, total waiting, total cost, per-activity means
  and per-resource available/busy/utilisation/cost.
- **MCP:** four new tools `get_bpmn_scenarios`, `define_bpmn_scenario`, `duplicate_bpmn_scenario`, `delete_bpmn_scenario`; oracle list and
  count test now 143 tools; `simulate_page` accepts `scenario` and `replications` and returns the `{level, seed, scenario, replications,
  runs, aggregate}` envelope when used (single base run keeps the old shape).
- **Tests:** `bpmn_scenarios` unit test; engine simulation 18 tests including `scenarios_override_rows_duplicate_and_replications_aggregate`;
  MCP 53 tests including `bpmn_scenarios_and_replications_work_over_mcp`; sim 89 unchanged; full app suite 445 + 1 + 5 passed; wasm check,
  provenance and notices pass.
- **Limits:** scenario properties are a subset (no author/version/unit/
  duration termination); overrides by BPMN id, unknown ids ignored; replication seeds are base+i; aggregate needs all runs to have results;
  no BPSim scenario storage; see [104](104-simulation-scenarios-replications.md).

## BPMN documentation and typed extended attributes (docs/80)

2026-12-24. Process > Documentation (ribbon command **Documentation**, id `bpmnDocs`, Process > Verify) opens a window for the BPMN process
and element documentation and for typed extended attributes; the engine calls are `Engine::bpmn_docs_page`, `set_bpmn_element_documentation`,
`set_bpmn_process_documentation`, `apply_bpmn_docs_edits` and the attribute methods in `layoutcraft-engine/src/bpmn_docs_engine.rs`
(pure rules in `bpmn_docs.rs`).

- **Documentation:** process documentation (in the document metadata part `layoutcraft/bpmn-metadata.json`, carried in model JSON as
  `bpmnMetadata`) and element documentation (`BPMN_Documentation` Shape Data row) can be written with a safe rich-text subset (paragraphs,
  bullet and numbered lists, bold, italic, underline, http/https/mailto links), in the window and over MCP. Imported `.bpmn` and `.bpm`
  documentation becomes the row and process entry, so saving and reopening keeps it; clearing overrides it. The BPMN export writes
  standard `<documentation>` and the process documentation exports (HTML, Word, Excel, CSV) render the subset safely.
- **Extended attributes:** definitions typed as text, longText, number (range), date, choice, multiChoice, url, file or table, shared
  across element types with `appliesTo` groups or concrete BPMN types, ordered, exported and imported as attribute XML. Values are
  validated and stored in Shape Data rows named by the definition; removing a definition removes its rows in one undo step; changing a
  definition that would invalidate a stored value is refused. Bizagi `.bpm` and `.bpmn` attribute definitions and values are mapped and
  rewritten in our own `lcd` extension; Image attributes and embedded bytes are not imported (reported).
- **Exports and MCP:** the elements table gains one column per attribute when there are definitions. Eight MCP tools: `get_bpmn_docs`,
  `set_bpmn_documentation`, `define_bpmn_attribute`, `delete_bpmn_attribute`, `move_bpmn_attribute`, `set_bpmn_attribute_value`,
  `export_bpmn_attributes`, `import_bpmn_attributes` (134 tools in all; 128 when this section was written).
- **Wording and limits:** rich text is a documented subset; no tables, images or font styling; attribute schema manager is a list and form;
  the window was not tried by hand (release build not opened) and Office files were not opened; see [80](80-bpmn-documentation.md).

## BPMN properties, transforms and flow markers (docs/82)

2026-12-24. Process > BPMN Properties (ribbon command **BPMN Properties**, id `bpmnProps`, Process > Verify, and the shape/connection context menu)
opens a window over the selected BPMN element or sequence flow; the engine calls are `Engine::get_bpmn_properties`, `set_bpmn_properties` and
`transform_bpmn_element` in `layoutcraft-engine/src/bpmn_props_engine.rs`, with the pure notation transforms and marker rule in
`layoutcraft-bpmn/src/notation.rs`.

- **Properties:** dedicated fields for task type and loop, sub-process type and loop when collapsed, call activity reusable target and loop,
  event position, trigger (with the trigger signs the stencil can show for that kind of event), interrupting for start and boundary events,
  timer kind and value, condition for a conditional event, reference picker for message, signal, error and escalation events, gateway type,
  default flow on activities and gateways, and condition plus default flag on sequence flows. Reference and target pickers list the roots in the
  page's exported model; a name or id can also be typed. Saving writes the rows in one undo step.
- **Transforms:** to task, to sub-process, to call activity, task type, sub-process type, event position, trigger, interrupting, loop type and
  gateway type. A transform replaces the shape by the matching BPMN stencil master, keeping Shape Data (including documentation and attributes),
  style, text, z-order and connectors; the window selects the new shape id. Refused transforms and values change nothing; unsupported
  combinations (for example an expanded sub-process transformed while it holds shapes) are refused with a sentence.
- **Markers:** the default sequence flow gets the slash line end (9) at its start, a conditional flow the hollow diamond (22); set at BPMN
  import and refreshed when condition or default changes. They are ordinary line ends, so every exporter and the saved file show them.
- **MCP:** `get_bpmn_properties`, `set_bpmn_properties`, `transform_bpmn_element` (134 tools in all; 128 when this section was written).
- **Limits:** root definitions are not edited here; an expanded sub-process has no repeat marker in this notation; the window and markers were
  not checked by eye in a release build and nothing was compared with Bizagi Modeler or Visio; see [82](82-bpmn-properties.md).

## BPMN connection rules and message-flow checks (docs/83)

2026-12-24. The connection rules live in `layoutcraft-bpmn/src/connections.rs`; Check Process (`check.rs`) and the drawing advice
(`layoutcraft-engine/src/bpmn_connections_engine.rs`, `layoutcraft-app/src/connectors.rs`) both use them.

- **Rules:** sequence flows join flow nodes in one pool (or a drawing without pools), never into a start or boundary event or out of an end
  event; message flows join pools, tasks, sub-processes, call activities or events in different pools; data associations join data with an
  activity/event in one pool; associations join annotations/groups with flow nodes, data or artifacts. A connector with a `BPMN_Type` row
  keeps that kind when its end moves.
- **Check Process:** new rules `message-flow-endpoint`, `message-flow-no-pool`, `event-gateway-incoming`, `boundary-event-interrupting`,
  `boundary-event-cancel-host`, extended `message-flow-same-pool` (same pool or process) and `boundary-event-host` (same scope).
- **Drawing advice:** while pulling a connector from a BPMN shape or moving an end of an existing BPMN connector, legal targets are
  outlined in green, the refused target under the pointer in red, the status bar gives the reason (`connectors.bpmn_not_allowed`), and
  releasing on a refused target draws nothing. Non-BPMN shapes get no advice (generic drawing unchanged); a non-BPMN target of a BPMN
  source is refused.
- **Limits:** the quick-connect shape picker is not filtered; export inference for connectors without `BPMN_Type` is unchanged; the advice
  was not checked by eye in a release build and nothing was compared with Bizagi Modeler or Visio; see [83](83-bpmn-connections.md).

## BPMN performers and resources (docs/84)

2026-12-24. Model-wide performer definitions, process and activity assignments, and their place in documentation, `.bpmn` and the
simulation defaults.

- **Model and storage:** `PerformerDef` (id, name, kind `role` or `entity`, description) in `layoutcraft-engine/src/bpmn_performers.rs`;
  definitions and process assignments in the document metadata part (`bpmnMetadata`), activity assignments in the `BPMN_Performers`
  Shape Data row. Engine methods in `bpmn_performers_engine.rs`: `bpmn_performers_page`, `bpmn_performers_json`,
  `define_bpmn_performer`, `remove_bpmn_performer`, `move_bpmn_performer`, `apply_bpmn_performer_edits`,
  `set_bpmn_process_performers`, `set_bpmn_element_performers`. One undo step per accepted edit and batch; refusals change nothing.
- **Documentation:** process documentation lists process performers; the elements table gains a Performers column (HTML, CSV, XLSX,
  DOCX) when any element has performers; no column when none, so existing documents keep their columns.
- **`.bpmn` interchange:** standard `<resource>` roots (description as `<documentation>`, kind as `lcd:kind`) and
  `<performer><resourceRef>…</resourceRef></performer>` on processes and activities; import maps them back, ignores unknown references
  with a note and `.bpm` performer import stays out.
- **UI:** Process > Performers (ribbon command **Performers**, id `bpmnPerformers`); labels in
  English, German and Spanish. **MCP:** six tools (`get_bpmn_performers`, `define_bpmn_performer`, `delete_bpmn_performer`,
  `move_bpmn_performer`, `set_bpmn_process_performers`, `set_bpmn_element_performers`), 143 tools in all.
- **Simulation:** the definitions are returned as `defaultResources` and consumed by simulation Levels 3 and 4
  ([96](96-simulation-resources.md), [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md),
  [100](100-simulation-calendars.md), [101](101-simulation-calendar-recurrence.md)). Limits: not checked by eye in a release build, not compared with Bizagi Modeler or Visio; see
  [84](84-bpmn-performers.md).

## BPMN multi-page export and data/collaboration drawing (docs/85)

2026-12-24. Multi-page `.bpmn` export behaviour, data input/output drawing and event data associations.

- **Per-page export:** `BpmnSource` remembers the drawn ids of each imported page; `Engine::export_bpmn(page)` treats elements drawn on
  other pages as undrawn on this page and keeps them in the written model (only the exported page's diagram is written). A model-wide
  multi-diagram export command is not built. Hidden-element notes are scoped to the diagram's own process or collaboration.
- **Data drawing:** process/activity `ioSpecification` data inputs/outputs are drawn from their diagram shapes (Data input/Data output
  masters) without becoming flow nodes; data input/output associations of activities and events are drawn, and the opened file's raw
  io associations are kept. The reader's dangling-reference check counts every id in the XML, including raw kept elements.
- **MIWG:** `cargo xtask bpmn-miwg` on 2026-12-24: 14 pass, 8 partial, 0 fail, 0 lost flow nodes in all 22 local reference files;
  C.4.0 and C.5.0 pass, C.10.0 loses no node (one note remains for a linked `.sdmn` file not present). The strict test
  `the_reference_files_are_drawn_and_written_back_without_losing_an_element` passes over the local set. See [77](77-bpmn-miwg.md).
- **Limits:** per-page export does not reflect edits on other pages of an opened file; linked import files must be beside the opened
  file; remaining partial loss notes stay; nothing was compared with Bizagi Modeler or Visio; see [85](85-bpmn-multipage.md).

## On-premise collaboration design (docs/90, BP-83; design only)

2026-12-25. Design note for maintainer approval before any code: a shared `.lccollab` folder bundle (`model.vsdx`, `collab.json`,
`locks/<page>.json`, `history.jsonl`, optional conflict copies), local user profiles, engine lock/lease/sync pure logic, per-page single
editor and three-way conflict resolution phases. Cloud stays out of scope; no `.bpmc` compatibility. See [90](90-on-prem-collaboration-design.md).

## Visio BPMN-stencil mapping (docs/91, BP-61 slice)

2026-12-25. Opening a `.vsdx` drawn with the Visio BPMN stencil recognises shapes from their Shape Data and replaces them with the
LayoutCraft BPMN stencil masters.

- **Engine:** `Engine::map_visio_bpmn(page)` and `Engine::map_visio_bpmn_all()` map Visio BPMN Shape Data (`BpmnElementType`,
  `BpmnActivityType`, `BpmnTaskType`, `BpmnLoopType`, `BpmnSubProcessType`, event types/triggers, `BpmnArtifactType`,
  `BpmnCollection`, connector/condition types, ids and documentation) to BPMN stencil masters and `BPMN_*` rows, preserving text,
  geometry and glued connectors; one undo step per page or for the whole drawing. Unmeasured or invalid combinations are left as
  they are and reported in `unmapped`; expanded sub-process group roots are mapped once and their decorative children dropped.
- **Export:** the BPMN page export now writes `isCollection="true"` on a data object collection, so mapped collections round-trip.
- **Hosts:** the desktop app maps automatically after opening or dropping a `.vsdx` and appends the mapped/unmapped counts to the
  status line (en/de/es); MCP `open` does the same and appends the counts to its result; tool count stays 135.
- **Tests:** `layoutcraft-engine/tests/visio_bpmn.rs` (self-authored Shape Data pages, invalid/unmeasured reporting, private-corpus
  eight-page fixture behind `cfg(private_fixtures)`), app frame test, MCP test.
- **Limits:** only the measured Visio BPMN-stencil data; gateways, pools, lanes and associations were not in the measured fixture
  (row/master-name rules, reported when unrecognised); conditional flow condition text, `BpmnDirection`, `BpmnName`, `BpmnState`,
  `BpmnText`, `BpmnCategoryRef` and `BpmnEventDetailType` are not carried; not tried in Visio or with Orbus/Trisotech stencils; see
  [91](91-visio-bpmn-mapping.md).

## XPDL 2.2 export (docs/89, BP-62 writer slice)

2026-12-25. Writing the shown page as a plain XPDL 2.2 `Package`, the reverse of the read-only import.

- **Engine:** `layoutcraft_bpmn::xpdl::write_xpdl(&Definitions)` and `Engine::export_xpdl(page)` map the page's BPMN model and diagram to
  XPDL 2.2: pools/lanes, workflow processes and activity sets, tasks/call activities/events/gateways/loops, transitions with
  `CONDITION`/`OTHERWISE`, message flows, data objects/store references, annotation/group artifacts and associations, descriptions,
  inline extended attributes and Node/Connector graphics; the result is returned with notes for what the mapping cannot carry.
- **Hosts:** File > Export lists `XPDL 2.2 (the current page as an XPDL process file, from the shapes of the BPMN stencil)`; MCP `export`
  accepts `xpdl` (text or `path` below the root); tool count stays 135.
- **Tests:** `layoutcraft-bpmn/tests/xpdl.rs` writer round trip; `layoutcraft-engine/tests/xpdl_export.rs` imports an order-process
  fixture, exports, re-imports and compares elements/flows/pools/message flows/kinds/graphics; app frame test and MCP test.
- **Limits:** no XSD validation or third-party tool check; activity data I/O/associations, data object references, loop conditions/counts,
  event interrupting flags and BPMN extension elements are not carried; one page per file; see [89](89-xpdl-export.md).

## Comment categories (docs/88, BP-83 slice)

2026-12-25. User-defined categories for the drawing's comments, tagging, filtering and editing them in the Comments pane, and MCP
support.

- **Storage and engine:** categories are a JSON name array in `LayoutCraftCategories` on the `visio/comments.xml` root and a comment's
  category is `LayoutCraftCategory` on its `CommentEntry` (absent when untagged; untagged `list_comments` JSON is unchanged). Engine
  methods: `comment_categories_json`, `add_comment_category`, `rename_comment_category` (retags comments), `delete_comment_category`
  (clears tags), `set_comment_category` and `edit_comment_with_category`; each change is one undo step, refusals write nothing, names are
  1-64 characters without controls and unique without case, and tagging does not change the edit date.
- **App:** Comments pane has a `Filter by` choice (All categories + defined categories), a `Categories...` editor (add, rename, delete)
  and a category choice on each comment. With a filter, a thread with a matching comment stays whole; `No comments in this category` when
  none match. Labels in en/de/es.
- **MCP:** `comment_categories` lists or adds/renames/deletes categories (135 tools in all); `edit_comment` accepts `category` (name tags,
  `null`/empty clears, omitted leaves) and `list_comments` shows `category` on tagged comments.
- **Limits:** one category per comment, model-wide plain names; no lock/sync/conflict/profiles or cloud; LayoutCraft attributes are
  expected to be ignored by Visio and dropped when Visio saves (not measured); no bulk tagging or category on `add_comment` in one step;
  not checked by eye; see [88](88-comment-categories.md).

## Plain XPDL 2.2 import, read-only (docs/87, BP-62 slice)

2026-12-25. Reading a plain `.xpdl` file into the BPMN model and drawing it with the BPMN stencil; no writer and no conformance claim.

- **Reader:** `layoutcraft_bpmn::xpdl::read_xpdl` (`rust/layoutcraft-bpmn/src/xpdl.rs`, shared mapping in `bizagi.rs`) accepts a single
  XML `Package` in `http://www.wfmc.org/2009/XPDL2.2`; XPDL 1.0/2.0/2.1 namespaces, BPMN 2.0 XML, `.bpm` ZIPs and other XML are
  refused in words. `Engine::import_xpdl` is the explicit call and `Engine::import_bpmn` routes XPDL content by root/namespace.
- **Mapping:** pools, lanes, tasks/events/gateways/sub-processes/data/conditions/graphics use the `.bpm` XPDL mapping; inline
  `ExtendedAttributes` become Shape Data (HTML decoded to plain text); attachment paths are reduced to their file name and reported,
  the source path is never stored or shown; `RuntimeProperties`, `Performers`, `Deadline`, `SimulationInformation`, `Applications`,
  `TypeDeclarations`, `ExternalPackages` and `Participants` are reported as not imported.
- **Hosts:** app open/drop filters include `.xpdl` and open it read-only (Ctrl+S does not overwrite it); MCP `import_bpmn` accepts
  `.xpdl`; `--publish-doc` accepts `.xpdl`. The imported drawing exports as `.bpmn` and works in documentation exports.
- **Tests:** `layoutcraft-bpmn/tests/xpdl.rs`, `layoutcraft-engine/tests/xpdl_import.rs`, app frame test, MCP test and CLI publish test;
  fixture `fixtures/public/xpdl/minimal.xpdl` is self-authored.
- **Limits:** read-only (no `.xpdl` writer), XPDL 2.2 only, one diagram per file (`Pages` not mapped), no workflow runtime semantics,
  no XSD validation, not tried in Bizagi/Cameo or by hand; see [87](87-xpdl.md).

## Model-wide BPMN documentation (docs/86, BP-60/BP-80 six slices)

2026-12-24. Publishing selected pages of a drawing as one document, built from the per-page documentation builders.

- **Engine:** `Engine::bpmn_model_documentation` returns a title, included page names, one interactive HTML document (process list
  linking to pages, search box filtering processes and elements, element anchors and deep links, inline diagrams, notes, glossary and
  print CSS), one CSV and one XLSX elements table with a Page column first, Performers when present and the attribute columns;
  `bpmn_model_documentation_docx` returns a Word document with a section and diagram picture per selected page and one glossary.
  `pages` selects and orders pages (default all); a page without BPMN shapes is skipped; empty, duplicate or unknown selections and a
  drawing with no BPMN page are refused. `title` sets the document title.
- **Styles and wizard (second slice, 2026-12-24):** `MODEL_DOC_STYLES` offers the built-in `default` and `classic` looks through
  `bpmn_model_documentation_with_style` and `bpmn_model_documentation_docx_with_style`; `classic` adds serif/deep-blue CSS overrides
  in HTML and Georgia/deep-blue heading styles in Word, with the same content. File > Export offers a `Pages and title...` wizard
  (title, style, ordered page list with Move up/Move down/Remove, All pages, Other pages Add, Done) and a summary line; the choices
  reach `desktop_export_model` and change nothing in the drawing.
- **PDF (third slice, 2026-12-24):** `bpmn_model_documentation_pdf` and `bpmn_model_documentation_pdf_with_style` write one PDF
  with a cover (title, note, process list), a section per selected page starting on a new page (processes, embedded 2x diagram
  picture, elements table with wrapping and repeated header across pages, notes), a glossary and footer page numbers; `default`
  uses Helvetica, `classic` Times text, deep-blue headings and warm paper. Vector text pages can carry embedded Flate RGB images
  (`svgpdf::PdfImage`, `pdf.rs`).
- **Element selection (fourth slice, 2026-12-24):** `BpmnModelDocOptions` adds per-page element ids to pages, title and style;
  `bpmn_model_documentation_with_options`, `_docx_with_options` and `_pdf_with_options` filter the elements tables of HTML, CSV,
  XLSX, Word and PDF to the chosen flow nodes and sequence flows while processes and the diagram stay; pages not listed include
  every element, an empty list includes none, unknown/duplicate ids and invalid pages are refused, and
  `bpmn_model_documentation_elements(page)` lists the choices. The wizard has an `Elements (chosen of total)` checklist per page
  (All elements, No elements, Hide elements) and the Export pane notes when elements are left out.
- **Batch CLI publisher (fifth slice, 2026-12-24):** `layoutcraft-app --publish-doc <file>... --out <folder> [--format
  html|pdf|docx|csv|xlsx] [--style default|classic | --style-file <json>] [--title <text>]` publishes `.bpmn`, `.bpm`, `.xpdl` (read-only), `.vsdx` and `.layoutcraft.json` inputs
  without a window: each to `<folder>/<name>.<ext>`, all pages and elements, with `<folder>/publish.log` (OK/ERROR per file and a
  summary), continue-on-error, exit codes 0/1/2. `BpmnModelDocFormat` and `Engine::bpmn_model_documentation_export` are the engine
  surface and the app Export path uses the same method.
- **User style files (sixth slice, 2026-12-24):** `BpmnModelDocStyle::parse_json` reads a JSON style file (name, basedOn
  `default`/`classic`, `serif`, and colours `paper`, `body`, `heading`, `muted`, `rule`, `grid`, `headFill` in `#rrggbb`), carried in
  `BpmnModelDocOptions.custom_style` and applied to HTML CSS, Word heading styles and the PDF theme; bad fields/types/colours are
  refused. The wizard has `Load style file...` and `Use a built-in style`; MCP `style` accepts an object or `styleFile`; CLI
  `--publish-doc` accepts `--style-file`.
- **App and MCP:** File > Export offers Model documentation (HTML/Word/PDF) and Model elements (CSV/Excel); without the wizard the
  app exports all pages in order. MCP `export` formats `bpmn-model-doc`, `bpmn-model-csv`, `bpmn-model-xlsx`, `bpmn-model-docx`
  and `bpmn-model-pdf` accept optional `pages`, `title`, `style` (name or object), `styleFile` and `elements` (`{page, ids}` list;
  xlsx/docx/pdf need a path). Tool count stays 134.
- **Limits:** no Word `.dot`/`.docx` template files, logos or watermarks yet (style files are our own JSON palette/serif choice); element
  selection filters tables only (not the diagram or process list) and keeps table order; the batch CLI has no saved preferences,
  per-file options or web site tree; search is a plain substring filter over rendered text; the PDF has no bookmarks, links or tagged
  structure and standard fonts only (characters outside Windows-1252 print as `?`); Word files were not opened in Word, the PDF was
  not opened in a viewer, and the HTML and wizard were not checked by eye; see [86](86-bpmn-model-docs.md).
