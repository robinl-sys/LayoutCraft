# 52 Desktop parity: what is left

Written 2026-11-29, when the desktop parity work moved to another machine and the work here turned to drawings and stencils
that open badly. [43](43-ui-parity.md) is the full comparison, with sources and priorities; this note is the working list.
Check the code first: parts of 43 are older than the app.

Re-checked against the code on 2026-12-12. Three entries were smaller than the list said: the engine already takes a
shape's `lock` through its style edit, already edits freeform points and fits a curve, and already makes and shows
background pages. The list below now says what is actually left for each. The unchecked boxes are the checklist of the
rolling desktop-parity pull request; the first unchecked item is the next one to build.

## Asked for by the maintainer

- [x] **Connector line ends before drawing** (P1, 2026-11-29, for drawings with many connectors of one non-default kind,
  such as network diagrams). Built 2026-12-12: the engine keeps the line ends new connectors get
  (`Engine::connector_ends` / `set_connector_ends`) and writes them in the same undo step as the connector, so the
  Connector tool, connect arrows and a shape dropped on an arrow all take them. With the Connector tool in hand or
  nothing selected, the Line ends menu sets that default, shows it, and offers **Back to the default ends**. Still to do:
  check in Visio that a connector drawn this way shows those ends. Copy Format copies line ends since 2026-12-13.
- [x] **Reset scale and rotation** (#300, 2026-12-14). The right-click command on an instance of a master puts its scale
  and rotation back to what a fresh drop of the master has (the master's own size and Angle), about the shape's pin, in
  one undo step. The shape's position is not reset; the issue's mention of position was a typo.

## Containers, callouts and lists ([45](45-containers.md))

- [x] Fit to contents in LayoutCraft. Built 2026-12-12: a container's right-click menu fits its frame to its members
  with the container's own margin and the heading member's room, as measured in `docs/45-containers.md`; the members
  stay where they are and the fit is one undo step.
- [x] A container grows to hold what is dropped on it. Built 2026-12-12: a move that takes a shape wholly into a
  container set to resize as needed grows the container to hold all its members with the container's margin and heading
  room, and never shrinks it; the growth is part of the move's undo step. This follows the Visio measurement in
  `docs/45-containers.md` ("Add an outside shape as a member, expand as needed").
- [x] A container tools tab or menu: margins, resize setting, styles. Built 2026-12-12 as a **Container settings...**
  window from the container's right-click menu: the margin it leaves (used by Fit to contents and by growth), whether it
  grows as needed, and a Styles... button that applies one of the drawing's styles to it. There is still no tab and only
  LayoutCraft's one plain container look (below).

## Waiting on a decision

- Layout: curved connector routing is still not built; straight and right-angle are a session default since 2026-12-21
  (Options > This drawing and Snap and Attach, MCP `set_connector_route_style`). Curved routing waits on a measured router
  (docs/66: curved connectors are only drawn from imported geometry). Automatic layout was approved on 2026-12-16 and built
  on 2026-12-17 (engine, desktop command and MCP `layout_page`: see "Automatic layout" below).

## Waiting on a Visio measurement

- Align, distribute and rotate containers: how Visio moves a container's members under Align, Distribute and Rotate has
  not been measured. Measure it before building; do not guess.
- Callouts and lists were measured through automation on 2026-12-16 (`docs/45-containers.md`, "Callouts and lists"); the
  callout relationship, its tail and attach/detach, and `create_list`, are built in the engine and MCP (2026-12-16). Since
  2026-12-21 a shape's right-click menu has **Add callout** (rounded callout with text "Callout", placed like a dropped
  callout and attached, one undo step; engine `callout_add`), a callout's menu has **Detach callout**, and the selection's
  menu has **Make list** in four directions (engine `list_create`, one undo step); MCP `add_list_item` adds a shape to an existing list
  at an index (2026-12-21, engine `list_add_item`); the desktop app has **Add to list** (at the end, 2026-12-22) but no drag. Since 2026-12-21 the page's right-click menu has **Insert table...** (rows, columns, cell size, header row: a group of rectangles,
  one undo step, engine `table_create`), and the Insert tab's Diagram Parts group has Table, Callout and List buttons (List is left to
  right; the shape menu has all four directions). There is still no native table object or cell grid editor. Swimlanes and
  the application's own drag of callouts and list items are still
  unmeasured.

## Missing in the desktop app

- [x] P1 Shape Styles: quick style gallery. Built 2026-12-12: the Shape Styles menu leads with tiles that show each
  style's fill, line, text and shadow; a click gives the selection that look in one undo step. The seven styles are
  LayoutCraft's own (`layoutcraft-engine`'s `QUICK_STYLES`, `Engine::apply_quick_style`). The Styles window still applies
  the drawing's named styles; a gallery of Visio's own quick styles was not measured and is not claimed.
- [x] P2 Lock a shape from the ribbon. Built 2026-12-12: Home > Arrange > Lock is a switch that locks or unlocks the
  selection's position, size, rotation and delete through the file's Protection cells, one undo step; text and format
  stay editable. The switch shows the selection's state.
- [x] P2 Backgrounds: an entry on the Design tab and a paper colour. Built 2026-12-12: Design > Backgrounds has a
  **Background page** window (which background page lies beneath, and making the shown page a background page; the page
  tab and Page Setup keep their entries) and a **Paper colour** window that changes only the view, as the web shell's
  paper colour did. The drawing, its export and its print keep their own paper.
- [x] P2 Tools: text block. Built 2026-12-12: Home > Tools > Text Block, then drag inside a shape; the text block
  moves and keeps its size, in the shape's own axes (turned or mirrored shapes follow the pointer), in one undo step.
  The engine writes the `TextXForm` cells (`page_op` 41, `layoutcraft-vsdx`'s `text_block_patches`). Ctrl+Shift+4
  picks the tool (2026-12-13).
- [x] P2 Tools: edit points and fit curve. Built 2026-12-12: Home > Tools > Shapes > Edit Points (Home > Tools > Points since 2026-12-13) shows a freeform's points
  (the engine's op 27 moves one, op 29 deletes the chosen one, each one undo step); Fit Curve (op 35) smooths an open
  polyline. Since 2026-12-13 a click on a line adds a point (op 28) and a drag on a line, or on an arc's middle handle, bends
  it (op 34); Delete on a chosen arc straightens it. A shape of several geometry sections (a combined shape) has edit points too: one handle list over
  all its outlines, each edit stays in its outline (`freeform_points_json` lists them in `paths`; no segment joins two outlines).
- [x] P2 View: page breaks. Built 2026-12-12: View > Show > Page Breaks draws dashed lines where the printer cuts the
  page into sheets. The engine's `page_breaks_json` carries the rule measured for the web shell (Visio, step 225):
  printable area over the print scale, from the page's bottom-left corner, and no cuts when the drawing fits one sheet.
- [x] P2 View: print preview. Built 2026-12-12: File > Print Preview (and Preview... in the Print dialog) shows one
  page at a time as it prints, with Previous/Next page. The picture comes from the engine's print scene
  (`Engine::print_page_rgba`), which is the same view the PDF export draws.
- [x] P2 Options: customise the ribbon and the quick toolbar. Built 2026-12-12: File > Options lists the quick access
  toolbar's commands (add, remove, move up or down, up to ten) and a checkbox per ribbon command; the choices are kept
  in `qat.txt` and `ribbon-hidden.txt` in the settings folder. Consolidated 2026-12-19 (T3-06): UI color mode (renamed
  from Palette), language, files and folders, SVG choice, This drawing glue settings, AutoRecover and stencil pairs are
  in the same window, in sections (`docs/48-features.md`, "Options").
- [x] P2 Ribbon: the Draw tab. Built 2026-12-13: the drawing tools (rectangle to pencil, freeform and arc) moved from
  Home > Tools > Shapes to Draw > Drawing Tools, in the shared ribbon data (`ribbon-web.json`) so both hosts show them there; on the desktop Edit
  Points and Fit Curve stay on Home > Tools in a Points drop-down. Each tool's button carries its name and whether it is
  in use for assistive technology. Ink and touch drawing (pens, eraser, lasso) is not built.

The ribbon tests in `rust/layoutcraft-app/src/ribbon.rs` list which commands are not built and which desktop-only
commands exist; a new button changes those lists, so say so in the pull request.

## Partly there (P0 and P1)

- Dynamic grid and AutoConnect: simpler than described in 43.
- Task panes menu, comments pane (replies since T3-12 step 1, resolve/reopen and author editing since 2026-12-21, docked at the right side of the window since 2026-12-21), Shape Data window (one shape at a time, not docked; the right-hand Inspector panel also lists the selected shape's visible fields in sort order, with a Shape Fields... button to edit them, since 2026-12-20: test `the_inspector_shows_the_selected_shape_data_in_order_and_hides_hidden_fields`), New (a blank page, or File > New from template: [New from template](#new-from-template)), help
  pane, snap and glue settings (glue only to connection points and whole shapes; guides, handles, vertices and outlines
  are kept in the file but not glued to).
- Copy Format gives the format once; it copies only cells the source shape holds itself (not what its style or theme
  gives it). Since 2026-12-21 it also copies the shadow's details (colour, offset, blur, transparency, kind, scale and angle; when
  the shadow is on) and the bevel's size (`bevelPx`, from `BevelTopWidth`).
- Shape effects are one preset each, without settings.
- Container style: one plain look.
- The text window shows bold, italic, underline, strike-through and a character's own colour (a colour under 3:1 against the
  field is left out) since 2026-12-22, carried along while typing; a different size is shown
  too (75 to 175 % of the field's text) since 2026-12-24; the font is still seen on the canvas only.

## Open decisions for the maintainer

- Arrow keys: move to the next grid position, and Shift + arrow one screen pixel (changes today's steps)?
- The Home tab says **Select** twice (pointer tool and menu) and **Styles** twice (drop-down and button): rename?
- Tidy Spacing uses our own rule; compare with another product's result or keep it?
- Lock shape and reverse ends: more engine behaviour behind them?

## Missing in both hosts, not on this list

Rows of [43](43-ui-parity.md) section 3 that neither the desktop app nor the browser has, as of 2026-12-21 (the browser is
the same app compiled to wasm, [71](71-browser-host.md), so "both hosts" means the app on both targets). They are not built
and nobody is working on them; they are listed here so that a feature gap is not mistaken for parity. Move a row up into the
lists above when it is picked.

- Data: data graphics (data bars, icon sets, colour by value) and their legend (P3). Imported Visio data graphics are
  tagged and drawn but not rebound or regenerated ([07](07-known-gaps.md) section 2). Linking a table to shapes by key
  (File > Link data to shapes..., MCP `link_data`, 2026-12-17) is built, and since 2026-12-21 CSV text and Excel workbooks
  (`.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`, first visible or named worksheet; `layoutcraft-engine/src/workbook.rs`)
  are read for both the table import and the link; since 2026-12-21 the shape records the values the table wrote (`User.LCDataLink`)
  so linking again refreshes an older table value and keeps a value typed by hand (unless overwrite). There is no live source and no
  separate refresh command beyond running the link again. `.ods` is read since 2026-12-24 (`layoutcraft-engine/src/ods.rs`; not tried with a file from another program); old `.xls` is not read yet.
- Layout: connector route-style choice (P2): straight/right-angle built 2026-12-21 (session default); curved waits on a measured
  router under "Waiting on a decision" above. Automatic layout (layers along
  connectors, direction, spacing presets, one undo) is built in the engine, desktop and MCP (2026-12-17); since 2026-12-21
  also tree (org-chart) layout with a root choice, ghost outline preview on the page, and containers/lists as units
  (2026-12-21). Layers are aligned on their connectors since 2026-12-22. Not built: a tree with more than one parent per shape; Auto Align of
  connector lines (P3).
- Callouts and lists (P2): the relationship, tail, attach/detach and `create_list` exist in the engine and MCP; the desktop
  shape right-click menu has Add callout (with Detach callout on a callout) and Make list (2026-12-21), and the Insert tab's
  Diagram Parts group has Table, Callout and List buttons (2026-12-21; List is left to right). The page right-click menu has
  **Insert table...** (a group of rectangles, no native table object or row/column editing).
- Process: sub-processes, import and export of a workflow (P3).
- Review: tracked markup, language (P3). Spelling is built (Review > Proofing > Spelling or F7; see below).
- Insert: icons (would need our own set), fields and symbols in text, picture crop (P3).
- Developer: Behavior settings (P3; Protection is partly there through Home > Arrange > Lock), the document stencil and
  drawing explorer (P3). Macros and Visual Basic are not planned.
- Window: tile and cascade windows, moving a tab into a second window, the ink tab, contextual tabs (P3); several documents in tabs are built (T4-06).

## The same feature in each host

`AGENTS.md` rule 8 puts behaviour in the engine so that the desktop app, the browser and the MCP server give the same
result. Being in the engine does not make a feature usable from a host: the host has to call it. Checked on 2026-12-12 by
searching `layoutcraft-app`, `layoutcraft-wasm` and `layoutcraft-mcp` (and `web/` for the browser) for the engine call
behind each feature, and refreshed on 2026-12-21: since 0.3.0 the browser is the same egui app compiled to wasm
([71](71-browser-host.md)); `layoutcraft-wasm` and `web/` are gone, so a feature the app calls is in the browser too unless
the host disables it (the file-folder dialogs, printing, Insert Picture, SVG drops; see "Browser version" in `docs/48`).
Rows where all three hosts have the feature are left out.

| Feature | Engine call | Desktop | Browser | MCP |
|---|---|---|---|---|
| Line ends for new connectors | `set_connector_ends` | yes | yes (same app) | `set_connector_ends` (2026-12-13) |
| Quick style gallery | `apply_quick_style`, `quick_styles_json` | yes | yes (same app) | `apply_quick_style` (2026-12-13) |
| Containers: insert, fit, grow, settings, membership lock, disband | `insert_container`, `fit_container`, `container_settings`, `set_container_lock`, `disband_container` | yes | yes (same app) | `insert_container`, `fit_container`, `container_settings` (margin, grow, lock), `disband_container` (2026-12-13; growing one step at a time is not a tool) |
| Lock a shape | style edit (op 10) `lock` | yes | yes | the `lock` key of `style_shapes`'s style object, named in its description since 2026-12-13 (it writes the lock cells; the MCP tools themselves do not check them) |
| Move a text block | `page_op` 41 | yes | yes (same app) | `move_text_block` (2026-12-13) |
| Edit points, fit curve | `page_op` 27, 28, 29, 34, 35 | yes | yes (same app) | `edit_points` (list / move / insert / delete / bend on a freeform), `fit_curve` (2026-12-21) |
| Draw arcs, freeforms, pencil lines | `draw_curve`, `draw_arc`, `draw_polyline`, `draw_stroke` | yes (Ctrl+7, Ctrl+5, Ctrl+4) | yes (same app) | `draw_path` (polyline, polygon, curve, arc) |
| Reverse connector ends | `reverse_ends` | yes | yes | `reverse_connector` (2026-12-13) |
| Change Shape | `replace_shape` | yes | yes | `change_shape` (2026-12-13) |
| Comments | `comments_json`, page ops | yes | yes | `list_comments`, `add_comment`, `edit_comment`, `delete_comment`, `reply_comment` (2026-12-13, reply 2026-12-16) |
| Ruler guides | `guides_json`, `page_op` 16 to 18 | yes | yes | `list_guides`, `add_guide`, `move_guide`, `delete_guide` (2026-12-13) |
| Page breaks | `page_breaks_json` | yes | yes (same app) | `page_breaks` (2026-12-20) |
| Print and print preview | `print_page_rgba`, PDF export | yes | no printer (the Print pane says so); PDF export downloads | PDF export only |
| Tidy Spacing | `tidy` | yes | yes (same app) | `tidy_spacing` (2026-12-13; our own rule, see above) |
| Assign a background page | `page_op` 12–14 | yes | yes (same app) | `background_pages`, `set_background_page`, `make_background_page`, `make_foreground_page` (2026-12-21) |
| PNG export, copy as image | render to PNG | Export PNG (current page, twice screen size); Copy as Picture (selection) | yes (same app; downloads) | `export` format `png`, scale 0.1–8 |
| DXF and old binary formats opened | `dxf_import`, legacy import | yes | yes (same app) | yes |
| Process simulation (Levels 1 to 4, four Level 3 resource slices, four Level 4 calendar slices and both SIM-40 slices 2026-12-25: gateways, events, loops, message/signal/link matching, resource queues, counts and costs, AND/OR quantities, std dev/total wait/bottlenecks/resource tabs, weekly/dated/named calendars, default fallback, holidays, Calendars window, named scenarios/overrides/replications via engine and MCP, Simulate scenario tabs/override editor and What-If Comparison window, read-only Simulate view highlighting missing-data shapes with red frames and Problem tags, Excel results export and pre-run Check Process gate, BPSim 1.0/2.0 XML subset, `.bpm` BPSimData import, BPSim scenario properties/named scenario mapping, Export pane/MCP BPSim 1.0/2.0 `.bpsim` export, engine standalone BPSim import, the Simulate Import BPSim... button, MCP `import_bpsim`, BPSim performer resource settings, BPSim Scenario calendars and Start live run with progress and Stop; SIM-41 and SIM-42 complete) | `simulate_page` | Process > Simulate window with 1 Validation, 2 Time, 3 Resources, 4 Calendars; Process > Calendars window (definitions, default, performer matrix); Performers window resource settings (2026-12-24/2026-12-25) | same app (not tried; Export CSV downloads) | `simulate_page` levels `validation`, `time`, `resources`, `calendars`; `define_bpmn_performer` resource settings; four calendar tools, four scenario tools and `import_bpsim` (tool count 144) |
| BPMN documentation and extended attributes | `bpmn_docs_json`, `apply_bpmn_docs_edits`, attribute methods | Process > Documentation window, two tabs (2026-12-24) | same app (not tried; attribute export downloads, import is desktop only) | `get_bpmn_docs`, `set_bpmn_documentation`, `define_bpmn_attribute`, `delete_bpmn_attribute`, `move_bpmn_attribute`, `set_bpmn_attribute_value`, `export_bpmn_attributes`, `import_bpmn_attributes` (2026-12-24) |
| BPMN properties and transforms | `get_bpmn_properties`, `set_bpmn_properties`, `transform_bpmn_element` | Process > BPMN Properties window and context menu entry (2026-12-24) | same app (not tried) | `get_bpmn_properties`, `set_bpmn_properties`, `transform_bpmn_element` (2026-12-24) |
| BPMN connection rules and drawing advice | `bpmn_connection_guide` | Legal-target outlines and refusal while pulling a connector or moving an end (2026-12-24) | same app (not tried) | through `check_bpmn` (2026-12-24) |
| BPMN performers and resources | `bpmn_performers_page`, definition/assignment methods | Process > Performers window (2026-12-24) | same app (not tried) | `get_bpmn_performers`, `define_bpmn_performer`, `delete_bpmn_performer`, `move_bpmn_performer`, `set_bpmn_process_performers`, `set_bpmn_element_performers` (2026-12-24) |
| BPMN multi-page export and data/collaboration drawing | `export_bpmn` per-page source merge, data I/O drawing | per-page export keeps other pages' elements in the model (2026-12-24) | same app (not tried) | through `export_bpmn`/`check_bpmn` (2026-12-24) |
| On-premise collaboration design (only) | proposed `layoutcraft-engine/src/collab.rs` (not written yet) | design note [90](90-on-prem-collaboration-design.md) (2026-12-25) | not built | not built; approval needed before code |
| Comment categories | `comment_categories_json`, `add/rename/delete_comment_category`, `set_comment_category`, `edit_comment_with_category` | Comments pane `Filter by`, `Categories...` editor and per-comment category (2026-12-25) | same app (not tried by hand) | `comment_categories`; `edit_comment` `category`; `list_comments` shows `category` (2026-12-25; 135 tools) |
| XPDL 2.2 export | `layoutcraft_bpmn::xpdl::write_xpdl`, `Engine::export_xpdl`, `desktop_export` `xpdl` | File > Export lists `XPDL 2.2` (2026-12-25) | same app (not tried by hand) | `export` format `xpdl` (2026-12-25; 135 tools) |
| Plain XPDL 2.2 import (read-only) | `layoutcraft_bpmn::xpdl::read_xpdl`, `Engine::import_xpdl`, `import_bpmn` content detection | app open/drop `.xpdl` (2026-12-25) | same app (not tried by hand) | through `import_bpmn` `.xpdl` and `--publish-doc` `.xpdl` (2026-12-25) |
| Visio BPMN-stencil mapping | `map_visio_bpmn`, `map_visio_bpmn_all` | automatic after opening or dropping a `.vsdx`; status line shows mapped/unmapped counts (2026-12-25) | same app (not tried by hand) | automatic in `open`; tool count stays 135 (2026-12-25) |
| Model-wide BPMN documentation (six slices) | `bpmn_model_documentation`, `bpmn_model_documentation_docx`, `bpmn_model_documentation_pdf`, `*_with_style`, `*_with_options`, `bpmn_model_documentation_elements`, `bpmn_model_documentation_export`, `BpmnModelDocStyle::parse_json` | File > Export: model documentation HTML/Word/PDF and model elements CSV/Excel, `Pages and title...` wizard (title, built-in or loaded style file, ordered pages, per-page element checklist), and `--publish-doc` batch CLI (`--style-file`) (2026-12-24) | same app (not tried by hand; style file chooser not tried) | through `export` formats `bpmn-model-doc`, `bpmn-model-csv`, `bpmn-model-xlsx`, `bpmn-model-docx`, `bpmn-model-pdf` with `pages`, `title`, `style` (name or object), `styleFile`, `elements` (2026-12-24) |

Two notes for the people who change the hosts:

- The browser's differences from the desktop are the host shims in `layoutcraft-app/src/host.rs` and
  `file_dialog`'s wasm stub, listed in [71](71-browser-host.md) and `docs/48` ("Browser version"), not a separate shell.
- The MCP server has 144 tools and covers much of the app, but some desktop commands have no tool (AutoRecover,
  version history, review window controls and the desktop-only windows). Adding one is a change to the tool list
  (`layoutcraft-mcp/tests/oracle/tools-list.json`) and to the maintainers' MCP check ([35](35-mcp-native.md)).

## Not tried by hand

The automated tests cover these, but nobody has used them in the running app: theme and variant pictures, the File page,
the Shapes panel layout, command search, text raised / lowered / small capitals, glow / soft edges / reflection, vertical
text alignment, lasso and Select menu, picture drop and Insert > Picture, Copy Format, Tidy Spacing, the container
commands. Added through 2026-12-21 and likewise not yet tried by hand: the Welcome guide, Outline window, Lay out the page
ghost outlines (layers and tree), Review window Before/After pictures and marks on the drawing, Spell Check, key tips,
Page Overview, document tabs, Select > By type, hover connection points, the connector route-style choice, Add/Detach
callout and Make list, insert shape on connector, page link and Back, PNG export options, and the docked Comments pane.
Added 2026-12-22 and not yet tried by hand: Add to list, the template pictures for your own folders, the colour strips and
Pick from the page, layers aligned on connectors, character formatting in Edit text, the Org chart stencil (also not yet
opened in Visio) and the box and oval callouts.
Also untried since then: the Parent of choice in the tree layout, the Callouts stencil (drop onto a shape; not opened in Visio), the
BPMN elements CSV and Excel exports and the Word process documentation (neither Office file opened in Excel or Word), and in the
browser the discard question for a chosen file and the File page's file chooser.

## Working notes

- `rust/layoutcraft-app/src/main.rs` contains NUL bytes: edit it with a byte-safe tool.
- Pictures of the window: the app has no screenshot mode; use a temporary local hook and never commit it.
- Scripted Visio checks: Windows PowerShell 5.1 can loop for ever in its own COM binding when it opens a file; call
  `Documents.OpenEx` through `[System.__ComObject].InvokeMember(...)` instead, under a time limit, in a hidden instance of
  its own.

## New from template

Added 2026-12-16 (todo T2-02). File > New from template... opens a window with a folder field (remembered between runs), a search box over the template names, the list of `.vstx` files found below that folder (three levels deep, at most 500) and below the usual Office template folders (`Documents\Custom Office Templates`, `%APPDATA%\Microsoft\Templates`), a button to choose one template file, and a Blank drawing button. Choosing one starts a new drawing with the template's pages, styles and shapes.

- The template file is only read. The new drawing has no file name, so Save asks for one, and it is saved as a drawing (`.vsdx`): the engine retypes the main part from template to drawing (`layoutcraft_vsdx::template::template_as_drawing`, `Engine::new_from_template`).
- A macro-enabled template (`.vstm`) is refused in plain words (its macros would not be run or kept); a stencil is refused as not a template; a plain drawing is accepted as a model. Old-format templates (`.vst`) are converted as when opening them.
- Unsaved changes: the usual question is asked first.
- Tests: `layoutcraft-vsdx/tests/template.rs` and `layoutcraft-engine/tests/new_from_template.rs` (templates made by our own writer), the list and search in `layoutcraft-app/src/templates.rs`, and the window end to end in `layoutcraft-app` (`a_template_from_the_list_starts_a_new_drawing_and_the_template_file_is_not_changed`).
- Not done: a folder picker button (the folder is typed; on Windows the app has no folder dialog yet), Visio's own template folders by install path. Our own built-in templates were added since (see "Built-in templates" below).

## Hover tips on shapes

Added 2026-12-16 (todo T2-08). A shape can carry a tip that shows when the pointer rests on it.

- **Where Visio keeps it:** in the shape's own `Comment` cell. Measured on a hidden Visio instance of our own (2026-12-16): setting `Shape.CellsU("Comment").FormulaU` to a quoted text on a new rectangle and saving wrote `<Cell N='Comment' V='My screen tip'/>` among the shape's cells; there is no `Shape.Comment` property. That a Visio window shows this text on hover was not watched (a hidden instance has no pointer); it rests on Visio's documented use of that cell as the ScreenTip. A Shape Data field is not used. A shape named `DefaultLabel...` also uses the cell as its label (`import.rs`).
- **Editing:** the Shape Fields window has a "Screen tip" field above the rows; leaving it writes the tip (one undo step). An empty field removes the cell. Engine: `Engine::page_op(46, page, 0, "id|tip")` writes, `Engine::shape_tip(page, id)` reads (`layoutcraft_vsdx::screentip`). The tip is read from the file's page, not from the model, so the model and its golden files are unchanged.
- **Showing:** the canvas shows the tip as the pointer's tooltip over the picked shape (not while dragging). The lookup is cached per shape and drawing state, so the page is not parsed on every frame.
- **Connectors (2026-12-20):** the canvas shows a connector's own tip too when the pointer rests on a connector with no shape under it (the same `Comment` cell, read through `Engine::shape_tip` and the cached `hover_tip_of`). Test: `a_screen_tip_on_a_connector_is_shown_when_the_pointer_rests_on_it` in `layoutcraft-app`.
- **Limits:** at most 1,024 characters; the tip of a group's member is not the group's (only the shape's own cells are read); the MCP tool `shape_tip` (2026-12-19) reads or sets a shape's tip (by shape id, including a connector's) and says `{shape, tip}`.
- **Tests:** `layoutcraft-vsdx/src/screentip.rs` (cell placement, group members, a `Comment` cell in a section is no tip), `layoutcraft-engine/tests/shape_tip.rs` (save, reopen, remove, refuse an unknown shape), and the window and the hover lookup in `layoutcraft-app`.

## Pages: move shapes to another page, page size

Todo T2-10, 2026-12-16. What was done and what was not:

| Part | State |
|---|---|
| (a) Move or copy the selected shapes to another page | **Engine, menu and drag.** `Engine::move_shapes_to_page(from, ids, to, keep)`: the shapes keep their place, a connector with both ends on them goes along, the clipboard is left as it was, ONE undo step, a refused request leaves no trace. In the app: right-click a page tab > Move the selection here / Copy the selection here, or drag the selected shapes onto another page's tab (Ctrl held at the drop copies; `page_tab_rects`). Ctrl+drag on a selected shape starts a drag rather than toggling it out at the press; a Ctrl press without movement still toggles it as before. Test: `shapes_dragged_onto_another_page_tab_move_there_and_ctrl_copies_them` (2026-12-19). |
| (b) Resize the page | **Engine and app.** `page_op(6, page, 0, "w,h")` is one undo step. Ctrl+drag the page's right edge, bottom edge or the corner between them resizes the page (a preview outline follows the drag, clamped to 0.5..200 in; release applies ONE undo step). The page origin is its lower left corner, so those two edges are the ones that move with the pointer (`PageResize`, `page_edge_at`). Test: `ctrl_drag_of_a_page_edge_resizes_the_page_in_one_undo_step` (2026-12-19). |
| (c) Page link with a back button | **Built 2026-12-19.** A page link is the Visio-compatible hyperlink with an empty Address and a Sub-address naming another page (other hyperlinks stay; an earlier page link is replaced). Made in the Hyperlinks window (type the page name in Sub-address), or with the shape's right-click menu **Link to page...** picker (`Engine::page_op` 19, one undo step). Followed by **Ctrl+click** on the shape (when it has a page link; otherwise Ctrl+click still toggles the selection) or the right-click menu **Go to the linked page**; an unknown page name says "No page is named X." and stays on the page. The page tab strip shows a **Back** button while there is history; **Alt+Left** does the same. External addresses and bookmarks are not followed; the history is page indexes, cleared when another drawing is opened or made. Test: `a_page_link_jumps_to_its_page_and_back_returns`. |

Tests: `layoutcraft-engine/tests/page_moves.rs` (move, copy, connector carried, undo and redo, refusals, page size and its undo) and `the_selection_can_be_moved_or_copied_to_another_page_in_one_undo_step` in `layoutcraft-app`.

## Comment replies (todo T3-12 step 1)

2026-12-16. A comment can be answered. **Where Visio keeps replies: nowhere we could find.** Visio's `comments.xml` (read from a Visio-made file, `docs/48` and `layoutcraft-vsdx/src/comments.rs`) has no field for a parent. So a reply is a comment of its own, on the same page and shape as the comment it answers, with one extra attribute `ParentCommentID`. **Measured on a hidden Visio instance of our own (2026-12-16):** a file with that attribute on one comment opens in Visio, all five comments are listed with their texts, and Visio drops the attribute when it saves the file. So Visio shows our replies as separate comments, and a drawing saved by Visio keeps the replies but not which comment they answer. Nothing else about the file changes.

- **Engine:** `page_op(47, ...)` with `parent id|author|initials|YYYY-MM-DDTHH:MM:SS|text` (the text may hold `|`); `comments_json` lists `parent` for a reply and nothing for a comment that starts a thread (so existing output is unchanged). Deleting a comment deletes its replies and theirs, in one undo step. Replying to a missing comment, with no text or with a malformed argument is refused and changes nothing.
- **MCP:** `reply_comment` (`id`, `text`, optional `author`, `initials`); 81 tools.
- **Desktop:** the Comments window shows each thread together, replies indented, with a Reply button (an inline field with Send reply and Cancel reply); Delete comment says it removes the replies too.
- **Tests:** `layoutcraft-engine/tests/comment_replies.rs` (same shape, thread of three, reopen, cascade delete and one undo, refusals), the MCP tool test, the app tests (thread order, answering and deleting). The Visio probe was run by hand, not in a test (it needs Visio).
- **Resolved threads and author names (2026-12-21):** a thread can be resolved and reopened (Comment thread resolved / Reopen thread on the comment that starts it; stored as the extra attribute `LayoutCraftResolved='1'` of its comment, which Visio does not know and ignores; like `ParentCommentID`, Visio is expected to drop it when it saves, not separately measured), and a comment's author and initials can be changed (Edit author on any comment, one undo step, the edit date becomes now, a new author is added to the author list). New comments and replies carry the author in the Your name field of the window (default "Me", kept in `comment-author.txt`), with initials from the words' first letters (MCP `edit_comment` takes `author`, `initials` and `resolved`, one undo step; engine `edit_comment`). Tests: `layoutcraft-engine/tests/comments_resolve_author.rs`, the MCP comment test, app `a_comment_thread_can_be_resolved_reopened_and_its_author_changed`.
- **Docked pane (2026-12-21):** the Comments pane is docked at the right side of the window (a resizable right panel 340 px wide with a Close button; Review > Comments opens and closes it; Esc closes it unless a text field has the keyboard), no longer a floating window. The comment tests check that its heading sits on the right side of the window.

## Read-only share file (todo T3-12 step 2)

2026-12-16. File > Export > "Share file" and the MCP tool `export` with `format: "share"` (`layoutcraft-engine/src/sharefile.rs`, `Engine::export_share_file`) write ONE self-contained HTML file for people who have neither LayoutCraft nor Visio. It is a separate export from "Web page" (that one keeps the shapes' hyperlinks and is compared with the web shell's output; it is not changed).

- **In the file:** a tab per page; the drawing as inline SVG; pan (drag), zoom (mouse wheel, + and - buttons, keys `+` `-` `0` and the arrows) and Fit; a click on a shape shows its text and its shape data (rows marked hidden are left out); the comments of the page, with replies indented (T3-12 step 1), and the comments of the clicked shape. The file cannot change the drawing.
- **Reads nothing from anywhere:** no outside script, style, font or picture; a content security policy (`default-src 'none'`) tells the browser to allow no connection; there is no form. Text from the drawing reaches the page only through JSON that cannot end its script and through `textContent`. Tests check the forbidden words, the escaping, and that the script parses (`node --check`, skipped on a machine without node).
- **Privacy:** the file holds the whole drawing's text, shape data and comments, whoever receives it can read them all. Nothing is uploaded by LayoutCraft.
- **Tests:** `layoutcraft-engine/tests/share_file.rs`, unit tests of the escaping in `sharefile.rs`, the MCP export test (below the root), the Export window lists it.
- **Not tried:** **in a browser** (no browser was driven here: the pan, zoom, click and keyboard behaviour is untested beyond the script parsing; please open one file by hand in two browsers and on a phone), shape names (the model has none, so a clicked shape is titled "Shape <id>"), hyperlinks (not kept), very large drawings (the file embeds every page's SVG), a print style, and high-contrast and screen-reader checks (the tabs and buttons have roles and names; the drawing itself is one image with a text alternative).

## Review of a batch of changes (todo T3-09 and T3-12 step 3)

2026-12-16. One review serves a person and an AI assistant (`layoutcraft-engine/src/review.rs`). Start it (the drawing as it is becomes **Before**), make the edits, look at what changed, then **keep** or **reject** the whole batch, or keep only chosen differences (partial keep in the engine, MCP and Review window, 2026-12-21).

- **Differences:** added, removed and changed shapes, connectors and pages since the start, with the same wording as File > Compare (`compare.rs`; one engine function feeds both). The **Before** picture of a page is available (`review_before_svg`, and through the MCP tool with a path).
- **Keep:** everything done since the start becomes ONE undo step (`collapse_history`). **Reject:** the drawing goes back to Before; the batch is merged into one undo step and the return is one more, so a single Undo brings the rejected changes back. Rejecting when nothing changed adds no undo step.
- **One review at a time.** Opening or creating another drawing ends it, and so does undoing past its start (the next call says so). A review is kept in memory only: closing the app ends it, the edits stay.
- **Desktop:** File > "Review changes..." starts a review and opens the Review window (counts, the list of differences up to 200 with a tick box each, Keep the changes, Keep selected differences, Reject the changes). Closing the window only hides it; File > Review changes shows it again. The ticks start all on and reset when the number of differences changes; Keep selected differences is enabled when some but not all are ticked, runs `review_accept_partial` as one undo step, and a refusal from the engine (a page added/removed or a picture) is shown in the window while the review stays open (`review_error`).
- **MCP:** `review_begin`, `review_changes` (the differences; with `page` and `path` the Before picture as SVG below the root), `review_accept` (with optional `keep` positions for a partial keep), `review_reject`: 116 tools. An assistant calls `review_begin` first, edits, and the person looks at the window and decides; the assistant should not accept for the person.
- **Tests:** `layoutcraft-engine/tests/review.rs` (changes by kind, keep as one step, reject and its undo, nothing changed, the Before picture, ending a review), the MCP tool test (below the root, one at a time), the app test (reject, then keep as one undo step).
- **Before and After pictures side by side (2026-12-21):** the Review window shows the Before and After pictures of the shown page next to each other, framed to the whole page (engine `review_before_rgba` and `review_after_rgba`, same size and scale so changes line up), redrawn when the drawing changes (key: page, scale, undo depth, page count). Test: app `the_review_window_shows_before_and_after_pictures_side_by_side`, engine review test.
- **Marked on the drawing (2026-12-21):** while the Review window is open, the shapes and connectors of the shown page that were added or changed since the review began are framed on the canvas and tagged "Added" (green) or "Changed" (amber); the window says so and the marks go when the changes are kept, rejected or the window is closed. Removed shapes are not on the page any more: they stay in the list and the Before picture. Test: app `the_review_window_marks_added_and_changed_shapes_on_the_drawing`.
- **Partial keep (2026-12-21):** `Engine::review_accept_partial(&[usize])` keeps only the differences at those positions in `review_changes`'s
  `differences`: the drawing goes back to Before with those differences applied from the drawing as it is now, and the other
  differences are undone. Like rejecting, the batch is merged into one undo step and the partial keep is one more, so a single Undo
  brings the whole batch back. Keeping none is reject and keeping every difference is accept. A page added, removed or renamed, a
  picture shape (its media is not copied) and a bad position are refused and leave the review going; shapes and connectors on
  existing pages are copied by id from the edited drawing (`layoutcraft_vsdx::merge_review_edits`). MCP `review_accept` takes an
  optional `keep` array; the Review window ticks each difference and has Keep selected differences. Tests: engine review tests `a_partial_keep_applies_only_the_chosen_differences_and_undo_brings_the_batch_back`,
  `a_partial_keep_of_an_added_connector_copies_its_glue_and_all_or_none_match_accept_and_reject`,
  `a_partial_keep_refuses_bad_positions_and_page_changes_leaving_the_review_going`; MCP `review_accept_with_keep_keeps_only_the_chosen_differences`; app `the_review_window_keeps_only_the_ticked_differences`.
- **Not built:** marks for removed shapes on the canvas and a review that starts by itself
  when an assistant connects (the person starts it, or the assistant calls `review_begin`).

**A review survives closing the app (2026-12-24, desktop).** When a review begins on a saved `.vsdx` drawing (or the drawing is
saved as one while it runs) the Before drawing is kept in `reviews/` of the settings folder (`layoutcraft-app/src/reviewstore.rs`)
and taken up again when that path is opened; keeping or rejecting deletes it. A drawing that was never saved, a review an
assistant started over MCP and the browser build keep nothing. The copy is a full copy of the drawing as it was.

## A file changed on disk (todo T3-12 step 5)

2026-12-16. For co-working through a shared folder or a cloud drive (Dropbox, OneDrive, Syncthing) the app now notices that the open file was changed by something else, and never writes over it without asking. Code: `layoutcraft-app/src/filewatch.rs` and `main.rs`. Nothing is merged: LayoutCraft has no way to merge two Visio files, so the person chooses.

- **How it notices:** every 2 seconds the app compares the open file's modification time and size with what it saw when it opened or last saved the file. A change that keeps both the same (the same size and the same clock tick) is not noticed. A file saved under a new name (Save as) is followed under the new name. The app's own saves are not mistaken for a change.
- **What it asks:** a window "The file changed on disk" with **Reload from disk** (when there are unsaved changes the button says **Reload and drop my changes**), **Save mine as a copy...** and **Keep mine (a Save writes over it)**. A file that is gone says so and offers the copy or keeping on working.
- **Save is guarded too:** a Save that finds the file changed since it was opened writes nothing, shows the same window and says so in the status line; after "Keep mine" the next Save writes.
- **Tests:** the stamp comparison (changed, quiet after it was seen, gone, never there) and an app test of the whole round: someone else writes the file, a Save writes nothing, Keep mine and Save writes, the own save is quiet, a second change and Reload opens their version.
- **Not built:** a merge of the two versions, watching without polling (it looks every 2 s, also while the window is in the background), a notice for a changed file that is not the open one (stencils, templates), and a hand test with a real cloud drive (a sync tool that rewrites the file in two steps may ask twice).

Keyboard shortcuts (T3-11, 2026-12-20): the Help > Keyboard shortcuts window has a fixed default height (600 px) and scrolls its list (max height from the screen height) so it fits a 1080p screen, with one aligned table for all groups (tests `the_keyboard_shortcuts_window_scrolls_to_its_last_rows`); the File page draws the own title bar row with the window buttons (`the_file_page_shows_the_own_title_bar_and_its_window_buttons`); and Options has a Keyboard shortcuts editor for the Tools, Arrange, Text and View keys: Change (press the new keys; Ctrl/Alt with a key), Reset, Reset all shortcuts, conflict refusal naming the other command, kept in `shortcuts.txt`. Tests: `shortcuts.rs` unit tests, `options_shortcut_editor_changes_a_binding_refuses_conflicts_and_resets`, `the_keyboard_shortcuts_window_scrolls_to_its_last_rows`, and changed-binding tests in the view/edit key tests. Editing keys handled inline stay fixed.

Ribbon size (T3-11, 2026-12-20): File > Options > Ribbon and toolbar has a Ribbon size choice (Small / Normal / Large), kept in `ribbon-size.txt`; the default Normal is shorter than the old 70 px ribbon (58 px items, 22 px large icons with no gap, tighter small-button borders and group name row, 22 px tabs), Small is 52 px / 18 px / 20 px tabs and Large 68 px / 28 px / 24 px tabs. Tests: `ribbon_sizes_shrink_the_ribbon_height_in_order_and_normal_is_default`, `options_ribbon_size_sets_the_height_of_the_ribbon_and_restores_the_default`.

Export pane (T3-11, 2026-12-20): File > Export... now replaces the File page's New view with the Export pane (format list, Export..., Cancel returning to the New view; cancelling the save dialog stays and says "Export cancelled."); the File page top row is the same shared top row and panel frame as the ribbon (QAT buttons, own title bar icon/name/window buttons), tested by the_file_page_shows_the_own_title_bar_and_its_window_buttons and the_export_pane_opens_on_the_file_page_and_new_or_cancel_returns_to_the_new_view.

Document properties pane (T3-11, 2026-12-20): File > Document Properties now replaces the File page's New view with a Document properties pane (title, subject, creator, keywords, description, category, manager, company; Apply one undo step, "Properties applied."); New returns to the New view, Back/Esc leaves the page. Test: the_document_properties_pane_edits_and_applies and the_file_tab_is_a_page_that_returns_to_the_earlier_tab.

## Key tips (todo T3-06 step 1)

2026-12-17. Tapping Alt on its own shows a letter under each ribbon tab (File F, Home H, Insert N, Draw D, Design G, Data A, Process P, Review R,
View W, Help Y, the letters Visio uses; a tab Visio does not have takes the first free letter of its name; Q stays for the command search). A
letter picks the tab and puts the letters away; Esc or a click puts them away without choosing. An Alt used with another key (Alt+Q, Alt+letter)
is not a tap, and a tap while a text box has the keyboard does nothing. Code: `ribbon::key_tip_letters` and `App::key_tip_input`; tests in `ribbon.rs`
and the app frame test `a_tap_of_alt_shows_the_key_tips_and_a_letter_picks_its_tab`.

- **Second level (2026-12-20):** after a tab is picked by its letter, the letters of its command buttons appear in their top-right corners
  (`ribbon::command_key_tip_letters`: each command takes the first free letter of its name, Q stays for the search, drop-down menu buttons have none) and a letter runs that command; Esc or a click closes both levels, and a collapsed ribbon only picks the tab. Tests: ribbon unit test and app test `a_second_alt_key_tip_letter_runs_a_command_on_the_picked_tab`.
- **Quick access toolbar (2026-12-20):** the same second level letters the toolbar's commands too (`ribbon::qat_key_tip_letters`: a letter avoids the tab's letters and Q, and a command that is also on the tab keeps the tab's letter), and a letter runs the toolbar command. Tests: ribbon unit test and app test `a_second_alt_key_tip_letter_runs_a_quick_access_toolbar_command`.
- **File page (2026-12-20):** on the File page, tapping Alt letters the left-hand command entries and Back (`ribbon::label_key_tip_letters`: first free word initial, then any letter; Q stays for the search), a letter runs an enabled entry or goes Back, and Esc closes the tips without leaving the page. Tests: ribbon unit test `file_page_labels_get_unique_letters_from_their_words` and app test `file_page_key_tips_letter_the_entries_and_a_letter_runs_one`.
- **Screen-reader announcement (2026-12-20):** while key tips are shown the status line (or the File page panel) is a live status region (`Role::Status`, `Live::Polite`) whose accessible name lists each letter with its tab, command or File entry ("Key tips: F File, H Home, ...") and changes when the tips open or move to the second level, so a screen reader announces them. The visible line says "Key tips: press a letter (Esc closes). Tests: the accesskit assertions in `a_tap_of_alt_shows_the_key_tips_and_a_letter_picks_its_tab` and `file_page_key_tips_letter_the_entries_and_a_letter_runs_one`.
- **Not built:** nothing known in key tips; a real screen reader (Narrator/NVDA) has not been tried yet (docs/69).
- **Spell check (F7), 2026-12-20:** the engine (`layoutcraft-engine/src/spellcheck.rs`) carries an English dictionary of its own from the public-domain
  `words_alpha.txt` list of `dwyl/english-words` (Unlicense, gzip in `rust/layoutcraft-engine/assets/english-words.txt.gz`; provenance in
  `PROVENANCE.md`), decompressed on first use, so it works offline in the desktop app and the browser build. `Engine::spellcheck_page_json(page, extra)`
  returns `{owner, word, start, end, suggestions}` for words in the texts of the shown page that are not in the list (or the words added to it), and
  `Engine::spellcheck_document_json(extra)` does the same for every page in order, adding `page` to each issue;
  contractions, all-capitals acronyms, mixed-case words and one-letter words are left alone, simple endings (`-s`, `-ed`, `-ing`, ...) are known, and
  suggestions are one edit away (`Backgroud` -> `Background`) or two when none is. F7 or Review > Proofing > Spelling opens the Spell Check window: each word with a button for each
  suggestion (changes the text as one undo step), `Ignore`, `Ignore all` (for the session), `Add to dictionary` (kept in `dictionary.txt` in the
  settings folder) and `Check again`. Tick `Check every page` in the window to check all pages; each issue then shows its page name, and a suggestion
  changes the text on that page as one undo step without switching the page shown. Tests: `spellcheck.rs` unit tests,
  `layoutcraft-engine/tests/spellcheck.rs` (including the whole-document check), the app tests `f7_finds_misspellings_and_changes_or_ignores_them`,
  `review_ribbon_spelling_button_opens_spell_check` for the Review tab button (its own icon `spelling.svg`, drawn for this project), and
  `spell_check_can_check_every_page_and_fix_a_word_on_another_page`. Live underlines (2026-12-20): the Edit text window underlines misspelled words as you type, using `Engine::spellcheck_ranges_json(text, extra)` (words and byte ranges only, no slow suggestions; words added to the dictionary and ignored words are honoured). Test: `the_text_editor_underlines_misspelled_words_live` in `layoutcraft-app` and `any_text_can_be_checked_for_live_underlines` in `layoutcraft-engine/tests/spellcheck.rs`. Limits: English only (a language's own dictionary is not built yet; multi-language dictionaries wait for the language and native-review decision).
- **Options consolidation (2026-12-19):** done per the maintainer's choices: UI color mode (renamed from Palette), Files and folders (My Shapes folder, template folder, built-in template paper, Clear recent list), Language choice, the remembered SVG choice (with Ask each time to forget it), and a This drawing section with the Snap and Attach glue settings; mirrored controls stay where they were. Still not in Options: view toggles and snap strength, wheel zoom, per-page Ruler & Grid, container settings and page setup.

## Languages: the message table (todo T3-05 step 1)

2026-12-17. The infrastructure for more than one language, with one window moved over as the pilot. Code: `layoutcraft-app/src/i18n.rs`, tables in
`layoutcraft-app/locales/<code>.json` (flat `key: text`, `{name}` for a value the program puts in).

- `i18n::tr(key)` gives the text in the language in use, else in English, else the key itself (a missing translation shows English, a missing key shows
  its name, never a blank or a crash). `trf(key, &[(name, value)])` also puts values in.
- The language comes from `language.txt` in the settings folder (one code, read at start; English when the file or the code is missing). Options > Appearance and language shows the Language choice.
- **German and Spanish (2026-12-23):** `locales/de.json` and `locales/es.json` translate every key (formal "Sie" and "usted"), and
  `engine.de.json`/`engine.es.json` the engine's errors and notes ([78](78-translatable-engine-messages.md)). All were written by an AI
  agent (machine translation) and **no native speaker has read them**. The maintainer decided on 2026-12-23 to offer them in Options
  anyway; their names in the list say they are machine translations. A later native review is still wanted: record the reviewer here.
  A headless check of the ribbon and fifteen windows (2026-12-23, 1400 and 1100 px) found nothing off screen at 1400 px; at 1100 px a few ribbon labels are cut at the right edge, as in English, a little further. Not looked at by eye. The built-in BPMN shapes are translated where the Shapes panel shows them
  (`bpmnshape.*`; search finds either name); files, the engine and the other stencils keep their English names.
- **The check** (a unit test, so `cargo test -p layoutcraft-app` in CI runs it): every language has every key of English and no more, each text keeps
  the same `{placeholders}` (in any order), and every `i18n::tr("key")` or `trf("key", ..)` in any app source file names a key English has; a second test fails when words are written straight into a widget
  or the status line. Names the program also compares (ribbon tabs, groups and commands, shortcuts, help rows, arrowheads, colour modes) are translated where shown
  (`i18n::named`), each group with a test that the table is complete. The checker itself is
  tested with broken tables.
- Pilots: the "The file changed on disk" window (`disk.*` keys), and since 2026-12-21 the New from template window (`template.*` keys: window title,
  Folder and Search labels and hints, Built in, the A4 choice, the empty list message, Choose a template file... and Blank drawing), and the
  Zoom, Ruler and Grid, Background page, Paper colour, Container, Snap and Attach, Link to page, Page Overview, Outline, Hyperlinks,
  Borders & Titles, Shape Formulas, Page setup, Undo history, Recovered drawings, Version history, Diagram from a table, Check Drawing,
  Check Process, Compare Documents, Inventory report, Link data to shapes, Check a file, Open and Repair, Rename page, Lay out the page,
  Insert table, Review changes, About, Welcome, What's New and the colour window (`zoom.*`, `ruler.*`, `background.*`, `paper.*`,
  `container.*`, `snap.*`, `pagelink.*`, `overview.*`, `outline.*`, `hyperlink.*`, `borders.*`, `sheet.*`, `pagesetup.*`, `undo.*`,
  `recover.*`, `version.*`, `table.*`, `checkdraw.*`, `checkprocess.*`, `compare.*`, `report.*`, `link.*`, `checkfile.*`, `repair.*`,
  `rename.*`, `layout.*`, `tablemake.*`, `review.*`, `about.*`, `welcome.*`, `whatsnew.*`, `mcp.*`, `spell.*`, `colour.*` and the shared
  `common.apply` / `common.cancel` / `common.ok`).
- **State, 2026-12-23:** the app's screen text is in the table: the ribbon, the help and shortcut lists, the windows, menus, tooltips, status
  messages and file dialogs.
- **Not done:** messages that come from the engine and its importers and exporters (shown as they are), the MCP descriptions, unit symbols,
  plural forms and number or date formats (`craft-i18n` would bring ICU4X, `docs/51`), right-to-left layout, and any second language. The
  first languages named in the todo are German, French, Spanish, Simplified Chinese and Japanese; each needs a native-speaker review noted
  here before it is offered.

## Built-in templates (todo T3-04 step 1)

2026-12-17. File > New from template has a "Built in" row above the folder list: **Flowchart**, **Org chart**, **Timeline**, **Network**, **Floor plan**,
**Cross-functional flowchart**, **Basic electrical** and **BPMN diagram**, and a check box "A4 paper (otherwise US Letter)". Code: `layoutcraft-engine/src/builtin_templates.rs`
(`BUILTIN_TEMPLATES`, `Engine::new_from_builtin(id, metric)`).

- **Provenance:** every template is built at run time from our own shapes and glued connectors by the drawing functions of the engine (the BPMN
  starter from a hand-written BPMN string of our own, drawn with our own BPMN stencil masters through the same reader as an imported file). There is
  no stored template file, no stencil geometry and no artwork of anyone else, so no provenance entry is needed beyond this one (`AGENTS.md` 16, 21).
- The new drawing has no undo history and belongs to no file, like a drawing from a `.vstx` template.
- Tests: engine `builtin_templates.rs` (shapes, texts, connectors, saved and read again, A4 and Letter, shapes inside the page) and the app frame test
  `a_built_in_template_starts_a_drawing_of_our_own_shapes_on_the_paper_chosen`.
- 2026-12-19: **Network** (Router -> Switch -> Server, Workstation, Printer, with connectors) and **Floor plan** (Office, Meeting room, Storage
  around a Hall with a Table) added to the built-in list; the page-bounds test now covers every template on US Letter and A4.
- 2026-12-20: **Cross-functional flowchart** (Customer, Operations and Delivery lanes, with Request -> Check details -> Approve? -> Record order -> Ship
  connected across them) added; its lane bodies and headers are plain rectangles drawn by the template.
- 2026-12-20: **Basic electrical** (Battery 12 V -> Switch -> Lamp -> Resistor -> Ammeter in one circuit loop) added; the todo's last built-in template.
- 2026-12-21: **BPMN diagram** (one pool with Sales and Warehouse lanes: Order received -> Check order -> Approved? with a conditional yes to Pack
  goods -> Ship goods -> Shipped and a default no to Rejected) added. Its hand-written BPMN model is read by the BPMN reader and drawn with the
  BPMN stencil's masters on the blank page the template made (so US Letter, A4 and metric units are kept, the shapes carry their `BPMN_Id` and
  `BPMN_Type` rows and the drawing passes the process checks and exports as `.bpmn`); test
  `the_bpmn_template_is_a_pool_with_two_lanes_that_exports_as_bpmn`.
- **MCP (2026-12-20):** `new_from_template` starts a drawing from any built-in template id with optional `metric` (A4) paper; test `new_from_template_builds_a_built_in_template_drawing` (tool list 106).
- **Previews (2026-12-21):** each built-in template shows a small picture above its button in the New from template window, drawn by the engine
  and our own renderer (US Letter or A4 as chosen; redrawn when the paper choice changes). Test
  `the_template_window_draws_a_picture_for_every_built_in_template`. Template files in the folder list have a small picture of their first
  page too, drawn one per frame as rows come into view (files over 8 MB or that cannot be drawn are listed without one). **Not built:** new
  stencil sets from the candidate list in docs/62.

## Automatic layout (todo T3-02 step 1: engine and MCP)

2026-12-17. Approved by the maintainer on 2026-12-16 for the desktop app and the MCP server. Code: `layoutcraft-engine/src/layout.rs`
(`Engine::layout_plan`, `Engine::layout_apply`, `SPACING_PRESETS`), MCP tool `layout_page` (tool 92).

- **The method** (layered, deterministic): an arrow that closes a loop is set aside by a depth first walk that starts at the shapes nothing points to
  (else at the shape highest on the page); each shape goes into the layer after its last predecessor; inside a layer the shapes are ordered by the
  average place of their neighbours (two sweeps; ties by present place, then by id); layers follow each other with a gap, each centred on the middle of the
  shapes' old box. The same drawing always gives the same layout.
- **Direction and spacing:** top to bottom or left to right; Tight 0.3 in, Normal 0.5 in or Loose 0.9 in between neighbours (layers one and a half
  times that).
- **Scope:** the whole page, or the shapes named. Locked shapes (position locked), shapes inside a group and connectors are not moved; an arrow to
  such a shape does not count. Connectors follow their shapes (the normal move). A preview returns the moves without changing anything; applying is ONE
  undo step and nothing happens (no undo step) when everything is in its place.
- **Not Visio's Re-layout Page:** it was not compared with Visio yet (the layout of Visio's own command depends on the page's layout settings; a
  measurement through the automation interface is the next step). The rules above are ours.
- **Containers and lists as units (2026-12-21):** a container or list and what it holds move as one unit in both the layered and the
  tree layout: the layout sees one node whose box is the union of the unit, connector edges from or to any member connect the unit,
  and the engine's move of the container/list takes its members/items along; a unit with a locked, grouped or unselected shape is
  left out so no shape is moved alone out of its container or list. Test: engine `a_container_and_a_list_move_as_units_with_their_contents`.
- **Drawn preview (2026-12-21):** while the Lay out the page window is open, ghost outlines (transparent blue rectangles) on the page
  show where the moves would put the shapes; a container or list is shown with its contents (engine `with_contents`), in both the
  layered and the tree layout, and the outlines follow every choice in the window and go when it closes or the layout is applied.
  Test: the layout app tests.
- **Dummy points for long connectors (2026-12-21):** a connector that spans more than one layer gets a zero-size dummy in every
  layer it crosses during the ordering sweeps and the placement, so it takes its place there and keeps a gap for itself in the
  layers it skips; test `a_connector_that_skips_layers_leaves_room_for_itself_in_the_layers_it_crosses`.
- **Aligned on connectors (2026-12-22):** after the layers are spaced, each shape moves as near the middle of the shapes it is
  connected to as the order and gap in its layer allow (down, up, down), so connectors run straight where they can; test
  `a_shape_lines_up_under_the_one_that_points_to_it`.
- **Not built:** radial or compact layouts, a tree layout that keeps several
  parents of one shape (a tree gives each shape one parent; the first connector into it).

### Automatic layout: the desktop command (T3-02 step 2)

2026-12-17. Right-click on the empty page > "Lay out the page..." opens a small window: direction (top to bottom, left to right), spacing (Tight,
Normal, Loose) and a live count of the shapes that would move ("Everything is in its place already" disables the button). With two or more shapes
selected the layout is limited to them. "Lay out" is ONE undo step. The window only calls `layout_plan` and `layout_apply` of the engine (AGENTS.md 8).
Test: `the_page_menu_lays_the_page_out_and_one_undo_puts_it_back`. Since 2026-12-21 the Insert tab's Layout group also has an
**Auto Layout** button (own hand-drawn icon), and Ctrl+Shift+M (Arrange group in Options > Keyboard shortcuts, editable) opens the same
window; test `the_insert_ribbon_layout_button_opens_the_layout_window`.

### Tree (org chart) layout with a root choice (T3-02, 2026-12-21)

`Engine::layout_tree_plan` / `layout_tree_apply` lay `page` out as a tree: each parent above its children (or to their left),
each parent centred over its children, children side by side. A shape has one parent (the first connector into it; a
connector that closes a loop is dropped); locked shapes, shapes in groups, `ids`, `spacing` and the one-undo-step apply
are as for the layered layout. `root` (a shape id) makes that shape the root and turns the tree: the shapes connected to
it are walked from it in both directions, breadth first in present place order, so every connected shape hangs from it;
shapes not connected to the root become other trees. The window of right-click page > "Lay out the page..." has a Layout
choice (Layers along connectors / Tree (org chart)) and, for a tree, a Root choice (Automatic or a shape). MCP `layout_page`
takes `layout: "tree"` and `root` (refused with layers, and for a shape that is not laid out). Tests: engine
`layout` (tree centred, root turns the tree, left-to-right), MCP `layout_page` test, app
`the_layout_window_lays_out_a_tree_from_a_chosen_root`.
- A shape with connectors from several shapes has a **Parent of** choice in the window while the root is automatic (MCP
`parents`, shape id to parent id; since 2026-12-22). Tests: engine `a_shape_with_two_parents_hangs_under_the_one_chosen`, app
`the_layout_window_lets_the_parent_of_a_shared_shape_be_chosen`.
- **Not built (tree):** a drawn preview beyond the ghost outlines, radial or compact trees.

## Outline window (page and diagram navigation, 2026-12-21)

View > Show > Outline (ribbon command `paneOutline`) opens an Outline window: every page as `Page: <name>`, and under each its
shapes in drawing order (group members nested under their group; a group with no shape of its own shows as a group row with
the name from the page's group record, or "Group <id>", selecting its first member) and its connectors (their text, or
"Connector <id>"). Clicking a page goes to it; clicking a shape or connector selects it and goes to its page if needed; the
row of the selected shape is marked. Engine `Engine::outline_json` (`layoutcraft-engine/src/outline.rs`) builds the tree;
tests: engine outline unit test, app `the_outline_window_lists_pages_shapes_and_selects_on_click`. Not built: renaming or
reordering from the outline, expanding/collapsing subtrees.

## Linking data (todo T3-03 step 2, engine and MCP)

2026-12-17. The todo's order starts with reading Visio's own data graphics; that needs Visio-made files (private, AGENTS.md 17) and a measurement
through Visio, so it is NOT started. This step is the second one: link a table to shapes by a key. Code: `layoutcraft-engine/src/data_link.rs`
(`Engine::link_data`), MCP tool `link_data` (tool 93, a table as CSV text or a file below the root).

- The first row of the table names the columns; one column is the key. A shape matches when its text, or its Shape Data field `matchField`, equals
  the key of a row (no case, no surrounding space). Every other column becomes a Shape Data row of that name (the file keeps Visio's Shape Data, so
  Visio shows it in its Shape Data window).
- **Refresh keeps hand-typed values (and recognises its own):** each linked shape records what the table wrote last time in a `User` row
  `LCDataLink` (a JSON object of field name to value; Visio ignores the row and keeps it with the package; it is not in the model JSON).
  Since 2026-12-21 a refresh (or linking again) updates a field that still holds its recorded table value and counts it in `refreshed`
  (also in `written`); a field changed by hand, or with no record, is kept as `keptHandTyped` unless `overwrite` is on, and an overwrite
  records the new table value. The report also lists shapes that found no row and rows no shape asked for.
- ONE undo step; nothing is written (no undo step) when everything is current. Tests: `layoutcraft-engine/tests/data_link.rs`, MCP test.
- **Not built:** live links to a file or workbook, data graphics (text callout, data bar, icon set, colour)
  and a legend, native Visio data graphics.

### Linking data: the desktop window (T3-03 step 2b)

2026-12-17. File > "Link data to shapes..." opens a window like "Diagram from a table": paste CSV or load a file (a CSV/TSV/TXT file or an Excel workbook `.xlsx`/`.xlsm`/`.xltx`/`.xltm`/`.xlsb`, first worksheet, since 2026-12-21), choose the key column, optionally
the Shape Data field that holds the key (empty: the shape's text), and "Overwrite values that differ". It shows the row count and columns, and
"Link the data" runs `Engine::link_data` as ONE undo step; the status line reports linked, written, kept-by-hand and unmatched counts.
Since 2026-12-21 the window stays open after linking and shows the counts and the lists of the shapes with no row and the table rows with no
shape (and says when every shape and row found its partner); Close closes it, and the table can be linked again to refresh. Test:
`the_link_window_puts_table_columns_into_the_shape_data_by_key_in_one_undo_step` (with an unmatched shape and row shown in the window).
Not built: a Shape Data window to look at the result next to it (the existing Shape Data editing shows it), remembered links, data graphics.

## Undo history (todo T4-02)

2026-12-17. File > "Undo history..." opens a window that lists the undo steps, newest first, as "N. name"; picking one undoes it and every step after it.
The names come from the command that made the step (`finish_edit`); drags name their steps through `finish_edit` too ("Moved", "Resized", "Rotated",
"Moved the segment", "Moved the point", "Moved the text block", "Resized the page to ..."), and a step made by another path shows as "Change". The list
lives in the app (the engine keeps only the saved states), so the names are lost when a drawing is opened again, which also empties the steps. Since
2026-12-21 the window lists the undone steps for **Redo** too (next first, as the same "N. name" numbers they get when redone; `redo_labels` follows
the engine's redo stack and per-tab parking): picking one redoes it and the steps before it, and a new edit drops the redo list. Test:
`the_undo_history_names_the_steps_and_undoes_back_through_the_one_picked` (undo to a step, redo two, a new edit clears the redo list).
Since 2026-12-21 the quick access toolbar's Undo and Redo buttons each have a small arrow (**Undo steps** / **Redo steps**) that opens
the same list as a menu: picking a step undoes or redoes through it (status "Undid N step(s)" / "Redid N step(s)"). Test:
`the_quick_access_undo_and_redo_arrows_list_the_steps`.

## Version history (todo T4-05)

2026-12-17. Before a Save writes over a file, the app keeps what the file held (`layoutcraft-app/src/versions.rs`) in the `versions/` folder of the
settings folder, one folder per file (named from a hash of its path), the newest 20 per file, none when the contents equal the newest kept, none for a
file over 64 MB. Nothing is kept beside the drawing and nothing leaves the machine. File > "Version history..." lists them (age and size, newest first);
choosing one opens it as a NEW, unsaved drawing, so a restore writes over nothing: Save as decides where it goes. It refuses while there are unsaved
changes. Since 2026-12-21 each version also has **Compare version N with the drawing**: it opens the Compare Documents window with the differences
between the open drawing and that version (the drawing is not changed; this works with unsaved changes). Tests: `versions.rs` unit tests and the frame
tests `a_save_keeps_the_earlier_file_and_the_version_window_opens_it_as_an_unsaved_drawing` and `a_version_can_be_compared_with_the_open_drawing`.
Not built: pictures of the two versions side by side (the compare is the list), naming or pinning a version, a limit in the settings, versions for Save
a copy and for drawings saved by other programs.

## The colour picker (2026-12-17)

`layoutcraft-app/src/colourpicker.rs`: a ring of hues with a triangle inside it (its corners the pure colour, white and black, turning with the hue, as
in Photoshop's older picker), a before and after swatch, sliders for red, green, blue, hue, saturation and brightness, and a code field (in the
swatch button's pop-up). The window colours (fill, line, text, paper, layer) and every swatch button use it instead of egui's picker; the New style form
has a swatch next to each colour code. Hue, saturation and brightness are kept between frames so a grey keeps its hue and a drag does not jump.
The ring and the triangle are pointer-only; the sliders and the code field are the keyboard and assistive-technology route to the same values (AGENTS.md
13). Tests: the colour maths and the triangle geometry (unit tests) and a frame test that the colour window shows the sliders and named swatches.
Since 2026-12-21 the picker keeps up to 12 recently chosen colours in a **Recent** row of swatches (newest first, once each, named for
assistive technology; a drag records the colour it ends on; kept for the session; the swatch pop-up records the colour it closes with).
Under each of the six sliders a thin strip shows the colours along its travel (a picture only; the slider is the control). The fill, line and text colour windows have **Pick from the page** (2026-12-22): the next click on the page takes the colour drawn
there (over white paper) into the window, without changing the selection; Esc puts the eyedropper down. Test
`the_eyedropper_takes_the_colour_of_the_clicked_spot`. Not built: picking from outside the page, or in the swatch pop-ups of other windows.


## Several documents open (todo T4-06)

2026-12-19. The desktop app keeps several drawings open in tabs: File > New tab (Ctrl+T) and File > Open in new tab... (desktop; the browser build says it is not available there), with a document tab strip above the ribbon while more than one document is open. Each tab keeps its own engine, file path, baseline, dirty state, undo labels, selection, page index and page-link history; switching parks the shown document and restores the other (view reset to fit). A tab with no unsaved changes closes with its × (Ctrl+W is not bound); closing a tab with unsaved changes says so in the status line and keeps it open until it is saved (or its changes are undone). Closing the window with any tab dirty asks the existing quit question, saving or asking for each dirty tab in turn. Tests: `open_tabs_keep_their_own_documents_and_undo_history`, `a_file_opens_in_a_new_tab_and_a_tab_with_changes_is_not_closed`.

Limits: AutoRecover copies only the shown tab (a parked dirty tab has no recovery copy until it is shown again); the file-changed-on-disk check watches the shown tab and checks a tab again after switching to it; there is no tiling/cascading, moving a tab to its own window, or Ctrl+W, and the window title names the shown drawing only. Opening a file with the ordinary Open... still replaces the shown tab (asking first when it has unsaved changes).

## Process simulation: live progress with Stop/cancel (docs/115, SIM-41 second slice, 2026-12-25)

SIM-41 second slice (maintainer-approved smaller slice): sim crate `SimulationProgress` and `Error::Cancelled` with
`simulate_level*_processes_with_control`; engine `simulate_page_with_control`/`simulate_page_scenario_with_control` (cancelled finding);
Process > Simulate **Start live run** worker thread with spinner, progress line and **Stop**, statuses, controls disabled while live,
page change/window close cancel; synchronous Run remains the fast path. Nine new en/de/es keys (2653 each); new engine test and app frame
test; docs 115. No token movement or animation.

- **Built:** control callbacks in `layoutcraft-sim`; engine control API and `SimulationRun::cancelled`; `LiveSimulation` worker in
  `simulation_ui.rs` (browser stub), main field/cancel handling, UI row and statuses, locale keys, tests.
- **Not built:** optional canvas token-movement animation (SIM-41 complete by maintainer decision 2026-12-25; animation not queued), browser live worker,
  MCP progress/Stop.
- **Not tried by hand** (no release build opened; not compared with another simulator).

## Process simulation: BPSim Scenario calendars (docs/114, SIM-42 seventh slice, SIM-42 complete, 2026-12-25)

SIM-42 seventh slice: named calendar definitions export as Scenario Calendar iCalendar elements with `X-LAYOUTCRAFT-AVAILABILITY`; the
parser reads them back into `BpsimCalendar` (reporting calendars without the property); `.bpm` and standalone imports update or create
calendar definitions by id/name, standalone summary adds `calendars`. MCP `import_bpsim` description updated, 144 tools. No app locale
change. One new BPSim test (10 total); docs 114. **SIM-42 complete**; all loopable queue items are done.

- **Built:** `BpsimCalendar`, icalendar writer/unfolder/parser, `apply_bpsim_calendars_to_meta`, export calendars in every Scenario,
  import wiring and summary field; tests; docs.
- **Not built:** iCalendar RRULE/FREQ/BYDAY conversion, default calendar and per-performer calendar links in BPSim, BPSim embedded in a
  BPMN relationship, browser BPSim file chooser; animated live run (remaining SIM-41) waits for design approval.
- **Not tried by hand** (no release build opened; not checked against the XSD validator or Bizagi Modeler).

## Process simulation: BPSim performer resource settings (docs/113, SIM-42 sixth slice, 2026-12-25)

SIM-42 sixth slice: `BpsimResource { count, fixed_cost, hourly_cost }` parsed from resource ElementParameters (Quantity/FixedCost/
UnitCost with no Role); `export_bpsim` writes performers with settings as ElementParameters elementRef = name with Quantity/FixedCost/
UnitCost (kind/description/calendar noted not represented); `.bpm` and standalone imports update a matching performer by id/name or
create a Role performer named after the reference; standalone JSON summary adds `resources`. Tests: 2 new engine tests (round trip with
identical Level 3 results, created performer), `.bpm` test extended; BPSim tests 9; docs 113. No app locale or MCP tool count change
(oracle description updated).

- **Built:** `BpsimResource` parsing/export/apply helper; `.bpm` and standalone import integration; tests; docs 79/81/113.
- **Not built:** BPSim calendars, performer kind/description/calendar representation, UnitCost baseTimeUnit conversion, browser BPSim
  file chooser; animated live run (remaining SIM-41).
- **Not tried by hand** (no release build opened; not checked against the XSD validator or Bizagi Modeler).

## Process simulation: standalone BPSim import in the app and MCP (docs/112, SIM-42 fifth slice, 2026-12-25)

SIM-42 fifth slice: Process > Simulate adds **Import BPSim...** (file dialog `.bpsim`; on Linux/macOS also `.xml`), calling
`SimulationWindow::import_bpsim` / `Engine::import_bpsim_xml`, showing `Imported {version} data: {rows} row(s), {scenarios}
scenario(s) on page {page}.` or the engine error and refreshing; one undo step. MCP adds tool `import_bpsim` (path, page,
expectedRevision) returning the JSON summary; oracle and count test now 144 tools. Five new en/de/es keys (2644 each); new MCP test and
extended simulation frame test; docs 112.

- **Built:** Simulate Import BPSim... button/status and `import_bpsim` method; `file_dialog::open_bpsim` in three hosts; main outcome
  handling; MCP tool/oracle; locale keys; tests; docs 32/79/112.
- **Not built:** BPSim resource definitions/calendars, embedded BPSim, browser file chooser for BPSim; animated live run (remaining
  SIM-41).
- **Not tried by hand** (no release build opened; not checked against the XSD validator or Bizagi Modeler).

## Process simulation: standalone BPSim import (docs/111, SIM-42 fourth slice, 2026-12-25)

SIM-42 fourth slice: engine `Engine::import_bpsim_xml(page, bytes)` applies a standalone BPSim 1.0/2.0 document to an open page's `SIM_*`
Shape Data rows and/or named scenarios in one undo step (with undo/redo tests), returning a JSON summary; unreadable XML is refused
without changes; unique scenario ids/names avoid clashes with existing scenarios. Engine API only; no app/MCP entry or locale change.

- **Built:** `import_bpsim_xml` and helpers in `bpsim.rs`; 2 standalone import tests; docs 111.
- **Not built:** app/MCP import entry, resource definitions/calendars, embedded BPSim; animated live run (remaining SIM-41).
- **Not tried by hand** (no release build opened; not checked against the XSD validator or Bizagi Modeler).

## Process simulation: BPSim export in the app and MCP (docs/110, SIM-42 third slice, 2026-12-25)

SIM-42 third slice: File > Export lists **BPSim 1.0** and **BPSim 2.0** (`bpsim1`/`bpsim2`) saving `.bpsim` with version/notes in the status
line; MCP `export` accepts `bpsim1`/`bpsim2` returning XML or writing below the root; oracle updated; five new en/de/es keys (2639 each);
new app frame test and MCP assertions; docs 110.

- **Built:** app `desktop_export` `bpsim1`/`bpsim2` branch, FORMATS entries, save extension mapping, locale keys; MCP export match arms,
  error message, oracle enum/description; tests.
- **Not built:** BPSim resource definitions and calendars, standalone import into an open drawing, MCP export notes, embedded BPSim;
  animated live run (remaining SIM-41).
- **Not tried by hand** (no release build opened; not checked against the XSD validator or Bizagi Modeler).

## Process simulation: BPSim scenario properties and named scenarios (docs/109, SIM-42 second slice, 2026-12-25)

SIM-42 second slice: `BpsimScenario` carries `seed` and `replications`; `Engine::export_bpsim` writes one Scenario per named
`ScenarioDef` (description, seed, replication and effective rows); `.bpm` import keeps a single BPSim Scenario's properties as a named
scenario `scn_1` (base rows still applied) and maps several BPSim Scenarios to named scenarios `scn_N` with complete overrides and no
base rows, with name/description limits and per-scenario notes. Engine tests in `layoutcraft-engine/tests/bpsim.rs` (5); docs 109. No
app/MCP UI change yet.

- **Built:** `parse_bpsim` seed/replication; `export_bpsim` per-scenario export; `bpsim_parts_import` single and multi-scenario mapping,
  name uniqueness and ScenarioDef validation; new tests; docs 108/109.
- **Not built:** app/MCP BPSim export, standalone import into an open drawing, resource definitions and calendars, scenario Start/Duration/
  author/version, complex requirements; animated live run (remaining SIM-41).
- **Not tried by hand** (no release build opened, not checked against the XSD validator or Bizagi Modeler).

## Process simulation: BPSim 1.0/2.0 XML and .bpm BPSimData import (docs/108, SIM-42 first slice, 2026-12-25)

SIM-42 first slice: engine `bpsim.rs` reads/writes a documented subset of BPSim 1.0/2.0 `BPSimData` (`Engine::export_bpsim`, `parse_bpsim`)
with mapped `SIM_*` rows and notes for unmapped items; `.bpm` import reads non-empty `BPSim*.xml` parts, applies the first Scenario's rows to
Shape Data and reports mapped/unmapped/extra scenarios; empty scaffolds still ignored. Schemas referenced CC BY 3.0 from
BusinessProcessSimulation/BPSim, no schema committed. Engine and bpmn-bizagi tests; docs 108. No app/MCP UI change this slice.

- **Built:** `bpsim.rs` parser/writer and `Engine::export_bpsim`; `bizagi::read_bpm_with_parts`; `.bpm` import BPSim rows/notes;
  `layoutcraft-engine/tests/bpsim.rs` 4 tests; updated `.bpm` read-only note; docs 108.
- **Not built:** app/MCP BPSim export, standalone import into an open drawing, scenario properties/named scenarios, resource definitions and
  calendars, complex `SIM_Resource`, `SIM_LoopCount`/`SIM_StartDate` export, BPSim embedded in BPMN relationships; animated live run
  (remaining SIM-41).
- **Not tried by hand** (no release build opened, not checked against the XSD validator or Bizagi Modeler).

## Process simulation: results Excel export and pre-run check (docs/107, SIM-44, 2026-12-25)

SIM-44: simulation results export to `.xlsx` (engine `SimulationRun::to_xlsx`, one sheet per result table with the CSV columns; CSV moved to
engine `to_csv` unchanged) and the Process > Simulate **Export Excel...** button; before a run Check Process is run and its error findings are
listed under **Pre-run check (Check Process)** and block the simulation until **Run anyway** is ticked. Five new en/de/es keys (2634 each);
engine export test, new pre-run frame test and extended simulation frame test; docs 107. **SIM-44 is complete.**

- **Built:** engine `to_csv`/`to_xlsx`, multi-sheet xlsx writer using the existing helpers; app Export Excel... and pre-run check UI;
  `fixtures/public/bpmn/check-problems.bpmn` frame test `process_simulate_precheck_blocks_invalid_diagram_until_run_anyway`; locales.
- **Not built:** typed numeric cells/formulas or chosen sheet subsets in the workbook; a setting for the pre-run gate; the animated live run
  with Start/Stop (remaining SIM-41); SIM-42 BPSim.
- **Not tried by hand** (no release build opened; the workbook was not opened in Microsoft Excel; not compared with another simulator).

## Process simulation: read-only view and missing-data highlights (docs/106, SIM-41 first slice, 2026-12-25)

SIM-41 first slice: Process > Simulate shows a read-only line and a **Highlight problems on the diagram** checkbox (default on); while the window is
open and the box is checked, shapes and connectors named by error findings are framed in red `SIMULATION_PROBLEM` with a `Problem` tag.
Engine `SimulationRun::error_shapes()` lists those shapes once in order; three new en/de/es keys (2629 each); engine unit/integration and app
frame test extensions; docs 106.

- **Built:** `error_shapes()` with unit test `error_shapes_lists_each_error_shape_once_and_skips_notes_and_global_errors`; overlay drawing in
  `main.rs`; checkbox/read-only line in `simulation_ui.rs`; extended `process_simulate_window_runs_the_page_from_shape_data_and_selects_a_missing_shape`;
  locales.
- **Not built:** animated live run with Start/Stop, live progress and token movement (remaining SIM-41); locked read-only editing mode; SIM-42/44.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: what-if comparison window (docs/105, SIM-40 second slice, 2026-12-25)

SIM-40 second slice: Process > Simulate scenario tabs (Drawing base + named scenarios), New scenario / Duplicate / Delete scenario and a
Shape Data override editor (element, row, value; one undo step per edit); engine `compare_scenarios` returning Summary/Activity/Resource cells
with `changed` flags; the What-If Comparison window (level strip, Left/Right scenario choices or Base drawing, Seed, Compare, sides line,
Changed cells count, red `changed` rows in the Element/Metric/Left/Right/Changed table); 54 new en/de/es keys (2626 each); engine and app
frame test. **SIM-40 is complete.**

- **Built:** engine `ScenarioComparison`/`ComparisonCell`/`ComparisonSide` and comparison test assertions; app scenario tabs/override editor in
  `simulation_ui.rs`; `whatif_ui.rs` window; frame test `process_simulate_scenarios_and_what_if_comparison_mark_changed_cells`; docs 105.
- **Not built:** scenario description/level/seed/replications editing and persisted window/scenario selection; comparing more than two
  sides or individual run distributions; SIM-41/42/44.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: named scenarios, overrides and replications (docs/104, SIM-40 first slice, 2026-12-25)

SIM-40 first slice: model-wide named scenarios with Shape Data overrides, level/seed/replications, duplicate/delete, scenario and replicated
runs with aggregate statistics; engine CRUD and four MCP tools (`get_bpmn_scenarios`, `define_bpmn_scenario`,
`duplicate_bpmn_scenario`, `delete_bpmn_scenario`), tool count 143; `simulate_page` accepts `scenario`/`replications` and returns the
replication envelope. The app scenario tabs and comparison window followed in [105](105-what-if-comparison-window.md).

- **Built:** `bpmn_scenarios` module and `BpmnMeta.scenarios` validation, engine override merge and replication aggregates, CRUD/duplicate/
  delete engine methods, MCP handlers/oracle/count, engine simulation test 18, MCP 53 tests including scenario/replication test, docs 104.
- **Not built:** author/version/unit/duration scenario properties; BPSim scenario storage; app scenario tabs and what-if comparison window
  followed in [105](105-what-if-comparison-window.md); SIM-41/42/44.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: calendar editor window (docs/103, SIM-31 fourth slice, 2026-12-25)

SIM-31 fourth and final slice: Process > **Calendars** window (`bpmnCalendars`, `bpmn_calendars_ui`) with definitions list/form, default
checkbox, delete/new, resource availability matrix and one-step Save assignments; engine `set_bpmn_performer_calendar(s)` batch methods.
En/de/es labels (2572 keys). No new MCP tools (139). **SIM-31 is complete.**

- **Built:** `bpmn_calendars_ui` window, ribbon command in native/web ribbon, engine single/batch performer calendar assignment methods,
  locale keys, app frame test `process_calendars_window_defines_defaults_assigns_and_removes_calendars_in_one_undo_step`, engine test
  `calendar_definitions_and_performer_assignments_are_one_undo_step_each`, full app suite 445 + 1 + 5, docs 103.
- **Not built:** time zones/DST, recurrence end/count and partial holidays; `SIM_StartDate` in the windows; what-if scenarios/replications,
  Excel export, BPSim, animation.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: named calendar definitions and default calendar (docs/102, SIM-31 third slice, 2026-12-25)

SIM-31 third slice: model-wide named calendar definitions (`id`, unique `name`, `description`, `availability`) and a default calendar in
metadata (model JSON/`.vsdx`); performer `calendar` resolves by definition id/name, otherwise inline text, blank uses default, else 24/7.
Engine CRUD and four MCP tools (`get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar`, `set_bpmn_default_calendar`); tool
count 139. No app source, window or locale change (the editor window was added in [103](103-calendar-editor-window.md)).

- **Built:** `bpmn_calendars` module and `BpmnMeta` fields/validation, Level 4 resolution in engine, CRUD engine methods (one undo step,
  rename updates old name references, delete clears default/references), MCP handlers and oracle list/count, engine simulation test 17,
  MCP suite 52 tests including `bpmn_calendars_work_over_mcp`, docs 102.
- **Not built:** time zones/DST, recurrence end/count, partial holidays; scenarios/replications were added in [104](104-simulation-scenarios-replications.md); Excel export, BPSim, animation.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: calendar start date, recurrence and holidays (docs/101, SIM-31 second slice, 2026-12-25)

SIM-31 second slice: `SIM_StartDate` on a top-level start event (default Monday 2024-01-01 00:00), `Daily`/`Monthly`/`Yearly` and
`Holidays`/`Closed` clauses in the performer calendar text, date-anchored weekly/daily rules, date-based schedule arithmetic through
Level 4 and 28-year overlap validation. No new window controls, labels or MCP tools (135).

- **Built:** `SimulationStart` and start-date parsing in engine, extended `Calendar::parse`/date queries, date-based runner helpers, 4
  calendar unit tests and 2 new Level 4 fixtures (89 sim tests total), engine simulation test 16 (plus 2 performer), MCP dated calendar
  assertions, full app suite 444 + 1 + 5, docs 101.
- **Not built:** named calendar definitions/default fallback were added in [102](102-simulation-calendar-definitions.md) and the calendar
  editor window in [103](103-calendar-editor-window.md); time zones/DST, recurrence end/count, partial holidays/open exceptions; what-if
  scenarios/replications, Excel export, BPSim, animation.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: resource calendars (docs/100, SIM-31 first slice, 2026-12-25)

SIM-31 first slice: **Level 4 Calendar analysis** adds per-resource weekly availability calendars (24/7 default). `Calendar::parse` reads
text like `Mo-Fr 08:00-17:00` (clauses `;`, day lists/ranges, `HH:MM-HH:MM`, Monday 00:00 weekly origin); performer definitions gain optional
`calendar` (metadata, Performers window field with localized hint, MCP `define_bpmn_performer`); Level 4 waits for openings, works across
common open periods, keeps activity/timer times wall-clock and counts busy/available time in open minutes; results/JSON/CSV add
`availableTime` and `calendar`; engine/app/MCP level `calendars` (**4 Calendars**). No new MCP tools (135).

- **Built:** calendar parser/arithmetic and unit tests, `simulate_level4` APIs, runner calendar wake/work/busy/available logic, performer
  calendar validation/to_json/from_spec, 5 Level 4 sim tests (86 sim tests total), engine test 15 + performer 2, MCP calendar assertions,
  extended app frame test and full app suite 444 + 1 + 5, docs 100.
- **Not built:** calendar editor window, default calendar fallback/named definitions, time zones/DST, recurrence end/count limits
  (start date, recurrence and holidays were added in [101](101-simulation-calendar-recurrence.md)), BPSim iCalendar;
  what-if scenarios/replications, Excel export, BPSim, animation.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: statistics, total waiting, bottleneck ranking and resource tabs (docs/99, 2026-12-25)

SIM-30 fourth and final slice: population standard deviation in every statistic, run total waiting, bottleneck ranking, served activities
per resource and Level 3 per-resource result tabs. **SIM-30 is complete.** JSON adds `stdDev`, `totalWait`, `bottleneckRank` and
`activities`; the window adds total waiting, `min / mean ± std / max` cells, the bottleneck summary and Summary/resource tabs; CSV adds
std-dev, total-wait, rank and activities columns; new labels in en/de/es. No new MCP tools (135).

- **Built:** `Stats.std_dev`, `Level2Results.total_wait`, `ResourceResult.bottleneck_rank`/`activities`, 10 Level 3 sim tests (78 sim
  tests total), engine/MCP assertions, extended Process > Simulate frame test, docs 99.
- **Not built:** calendars (SIM-31; first weekly slice in [100](100-simulation-calendars.md)), what-if scenarios/replications, parameter
  editor, Excel export, BPSim, animation.
- **Not tried by hand** (no release build opened, not compared with another simulator).

## Process simulation: multiple resource requirements (docs/98, 2026-12-25)

SIM-30 third slice: activities can require several resources with AND/OR groups and quantities. `Parameters::resource_assignments` holds
`Vec<Vec<ResourceNeed>>` groups; the shared Level 3 runner acquires a first-feasible option per group with backtracking, all-or-nothing,
through one strict FIFO queue, and scales busy time/time cost by units. `SIM_Resource` accepts `;` required groups, `|` alternatives and
`Name x2`/`Name x 2`/`Name *2`/`Name*2` quantities. Result JSON, window, CSV, locales and MCP tool list are unchanged. No new MCP tools (135).

- **Built:** `ResourceNeed`/`resource_groups` builders, requirement validation (empty group, undefined resource/alternative, quantity 0,
  quantity above capacity, impossible combination), multi-resource planner and queue release, quantity busy/wait/acquisition accounting,
  engine `SIM_Resource` parser, 9 Level 3 sim tests (77 sim tests total), 14 engine simulation tests, MCP `Doctor | Nurse x2` assertions.
- **Not built:** parameter editor in the window, Levels 4; standard deviation, total waiting, bottleneck ranking and per-resource tabs were added in
  [99](99-simulation-statistics-bottlenecks.md).
- **Not tried by hand** (no release build opened, not compared with another simulator); no app source or locale change this slice.

## Process simulation: resource counts and cost (docs/97, 2026-12-25)

SIM-30 second slice: performer definitions gain optional `resourceCount`/`resourceFixedCost`/`resourceHourlyCost` (metadata, Performers
window fields and MCP `define_bpmn_performer`); `SIM_ActivityCost` sets activity fixed cost; Level 3 results add per-resource fixed/hourly/
unit/total costs and run cost totals, shown in the Process > Simulate cost summary/resource table/CSV. No new MCP tools (135).

- **Built:** `PerformerDef` resource settings with validation and JSON camelCase, engine resource/cost parsing, cost summary and per-resource
  cost rows, Performers window fields and en/de/es labels, simulation UI cost columns/summary and CSV Costs section, 6 Level 3 sim tests,
  engine/MCP cost assertions, full app test suite passed.
- **Not built:** multiple resources per activity, standard deviation, bottleneck ranking and per-resource tabs were added in
  [98](98-simulation-resource-requirements.md) and [99](99-simulation-statistics-bottlenecks.md), completing SIM-30; no currency unit;
  Levels 4.
- **Not tried by hand** (no release build opened, not compared with another simulator); full app test suite passed, no dedicated cost frame test.

## Process simulation: resources and queueing (docs/96, 2026-12-25)

SIM-30 first slice: Level 3 resources come from the Performers definitions (capacity 1), timed activities claim one via `SIM_Resource` or
`BPMN_Performers`, FIFO queueing gives activity wait/service/throughput stats, and results add per-resource busy/idle/utilisation/
acquisitions/wait. The Process > Simulate window has a **3 Resources** choice and a resource table/CSV section; MCP `simulate_page`
accepts `level: "resources"`. No new tools (135).

- **Built:** `Level3Results`/`ResourceResult`, `simulate_level3_processes`, resource validation/refusals, resource release on boundary/event
  sub-process interruptions, engine JSON and level parsing, app UI/CSV and en/de/es labels, `tests/level3.rs` and engine/MCP tests.
- **Not built:** resource cost, configurable capacity, multiple resources, standard deviation, bottleneck ranking and per-resource tabs
  were added in [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md) and
  [99](99-simulation-statistics-bottlenecks.md), completing SIM-30; Levels 4.
- **Not tried by hand** (no release build opened, not compared with another simulator); app compiled via `cargo check`, no Level 3 frame
  test yet.

## Process simulation: message, signal and link matching (docs/95, 2026-12-25)

SIM-24: all page processes (pools) are simulated together with collaboration message flows counted in `flows`; intermediate message
throw/catch events match by message flow or key, signal throws broadcast to currently waiting catches by name, link throws jump to the
same-named link catch, and missing/ambiguous pairs are refused clearly. No new rows or MCP tools; tool count stays 135.

- **Built:** multi-process APIs and engine glue (all processes with content simulated together), message flow counting, message
  throw/catch queues and waits, signal broadcast, link jumps, missing-pair validation, `SIM_Duration` refusal on matching events, 5 new
  `layoutcraft-sim/tests/events.rs` tests and engine two-pool/missing-pair test.
- **Not built:** message start/end events, send/receive tasks, message boundary events, message/signal event sub-process starts; signal
  queueing when no catch waits; link key multiplicity beyond one catch; Levels 3-4.
- **Not tried by hand** (no release build opened, not compared with another simulator); covered by `tests/events.rs`,
  `tests/level1.rs`, `tests/level2.rs` and `layoutcraft-engine/tests/simulation.rs`.

## Process simulation: event sub-process and standard loop (docs/94, 2026-12-25)

SIM-23 third and final slice: `layoutcraft-sim` supports top-level timer event sub-processes at Level 2 (one timer start event with
`SIM_Duration` wait; interrupting cancels other active tokens and records elapsed active activity time, non-interrupting spawns a token,
late timers after main flow do not fire; nested/non-timer/multi-start/flow-touching/Validation refused) and standard loops by required
`SIM_LoopCount` at Levels 1 and 2 (Level 1 counts executions, Level 2 sums independently sampled durations; expanded sub-process loops
refused; multi-instance still refused). Engine glue adds `SIM_LoopCount` to the known rows; tool count stays 135.

- **Built:** graph/node rules, Level 1/2 semantics, deferred timed-activity completion/cancellation bookkeeping, hand-computed tests,
  engine Shape Data tests, updated supported/unsupported table and docs; SIM-23 complete.
- **Not built:** event sub-process non-timer triggers and nested event sub-processes (message/error/signal matching in SIM-24); standard
  loop condition/`loopMaximum` evaluation; Levels 3-4; scenarios/export/BPSim.
- **Not tried by hand** (no release build opened, not compared with another simulator); covered by `tests/level1.rs`, `tests/level2.rs`
  and `layoutcraft-engine/tests/simulation.rs`.

## Process simulation: event-based gateway and timer boundary events (docs/93, 2026-12-25)

SIM-23 second slice: `layoutcraft-sim` supports exclusive event-based gateways (catching-event targets with definitions; Validation
probability/equal route; Time analysis shortest sampled `SIM_Duration` wait, missing 0, ties model order, probabilities refused) and
timer boundary events on timed activities at Level 2 (interrupting cancels host completion and records elapsed host time, non-interrupting
spawns a token, late timers ignored, boundary `SIM_Duration` required). Parallel event-based gateways, non-timer boundary definitions,
boundary on expanded sub-processes and Validation boundary timers are refused. No new rows or tools; tool count stays 135.

- **Built:** graph/node rules, Level 1/2 semantics, hand-computed tests, engine Shape Data tests, updated supported/unsupported table and
  docs.
- **Not built:** event sub-process semantics and a standard-loop evaluation rule (remaining SIM-23 slice); timer boundaries on expanded
  sub-processes; message/error/signal/etc. boundary events (until SIM-24); Levels 3-4.
- **Not tried by hand** (no release build opened, not compared with another simulator); covered by `tests/level1.rs`, `tests/level2.rs`
  and `layoutcraft-engine/tests/simulation.rs`.

## Process simulation: inclusive gateway and event delays (docs/92, 2026-12-25)

SIM-23 first slice: `layoutcraft-sim` supports inclusive gateways (independent activation probabilities and default fallback, activation
groups, inclusive joins waiting for selected branches that can reach them, nested inclusive split refusal) and optional `SIM_Duration`
delays on intermediate catch/throw events at Level 2. Engine glue, the app window and MCP `simulate_page` need no new rows or tools;
tool count stays 135.

- **Built:** inclusive split/join semantics and tests at Levels 1 and 2, intermediate-event delay tests, engine simulation tests for Shape
  Data probabilities and durations, a specific standard-loop refusal, updated supported/unsupported table and docs.
- **Not built:** event-based gateway, boundary events, event sub-process semantics and a standard-loop evaluation rule (remaining SIM-23
  slice); nested inclusive splits; Levels 3-4; message flows between pools.
- **Not tried by hand** (no release build opened, not compared with another simulator); covered by `tests/level1.rs`, `tests/level2.rs` and
  `layoutcraft-engine/tests/simulation.rs`.

## Process simulation (docs/79, 2026-12-24)

Process > Simulate (ribbon command **Simulate**, id `simulateProcess`, Process > Verify) opens the Process Simulation window for the shown
page; the engine call is `Engine::simulate_page` (`layoutcraft-engine/src/simulation.rs`) over the crate `rust/layoutcraft-sim`, and the MCP
server has `simulate_page` (135 tools in all).

- **Built:** Level 1 Validation and Level 2 Time from the `SIM_*` Shape Data rows (`SIM_TriggerCount`, `SIM_Probability`, `SIM_Duration`,
  `SIM_InterArrival`); the level strip, scenario name field, Run, Export CSV..., result tables, and findings with a link that selects the
  shape or connector they are about; the window labels are translated. Results are estimates from one seeded run, not a guarantee; what was
  not simulated or was simplified is under Notes, and unsupported constructs are errors naming the shape.
- **Not built:** Level 4 calendars, resource cost/configurable counts and multiple resources per activity (remaining Level 3), saved scenarios
  and what-if comparison, editing parameters or the seed in the window, canvas animation, BPSim import/export, and translation of the
  engine's simulation messages. Later slices simulate all page processes together and message flows between pools (docs/95).
- **Not tried by hand in the app** (no release build opened) and not compared with another simulator; covered by engine, app frame and MCP
  tests. It is not a BPMN execution engine and claims neither BPMN execution conformance nor BPSim conformance.

## BPMN documentation and extended attributes (docs/80, 2026-12-24)

Process > Documentation (ribbon command **Documentation**, id `bpmnDocs`, Process > Verify) opens a window with two tabs for the shown page.
The engine calls are in `layoutcraft-engine/src/bpmn_docs.rs` (rules) and `bpmn_docs_engine.rs` (glue), the window in
`layoutcraft-app/src/bpmn_docs_ui.rs`; eight MCP tools were added (134 tools in all).

- **Built:** process and element documentation with a rich-text subset (B/I/U, link, bullet/numbered list), a process selector, a
  selected-element editor, Save documentation (all edited documentation in one undo step); attribute definitions list and form (name,
  description, type, options, range, columns, appliesTo groups and concrete types), New/Remove/Move up/Move down, Export/Import XML,
  typed value editors for the selected element (text, rich long text, number, date, choice combo, multiple check boxes, URL/file, table
  rows) and Save values (one undo step). The window labels are translated.
- **Not built:** Image attributes, embedded file bytes, relative-path switch, per-type attribute order, required/default values; no
  drag-and-drop ordering; the rich editor has no keyboard shortcut table and does not paste rich HTML (pasted HTML is text; use the link
  field). Import attributes is desktop only (browser says it is not available yet); attribute export downloads in the browser.
- **Not tried by hand** (no release build opened); covered by the app frame test
  `process_documentation_window_saves_docs_attributes_and_values_in_one_undo_step`, rich editor unit tests, engine and MCP tests. Office
  exports with attribute columns were not opened in Word or Excel; nothing was compared with Bizagi Modeler.

## BPMN properties, transforms and flow markers (docs/82, 2026-12-24)

Process > BPMN Properties (ribbon command **BPMN Properties**, id `bpmnProps`, Process > Verify; also the shape or connection context menu) opens
a window over the selected BPMN element or sequence flow. The engine calls live in `layoutcraft-engine/src/bpmn_props_engine.rs` and the window in
`layoutcraft-app/src/bpmn_props_ui.rs`; three MCP tools were added (134 tools in all).

- **Built:** dedicated form per element kind (task type, sub-process type, call activity reusable target, event position/trigger/interrupting,
  timer kind and value, conditional text, reference picker, gateway type, default flow picker, sequence-flow condition and default checkbox);
  transform buttons (to task, to sub-process, to call activity); Apply saves every changed field and any master transform in one undo step and
  selects the new shape id; Transform buttons apply one transform in one undo step. Labels in English, German and Spanish (machine translations).
  `rust/layoutcraft-vsdx/src/replace.rs` keeps own Shape Data sections that sit after the child shapes of a group shape, so a BPMN master
  replacement no longer loses `BPMN_Id`, documentation or attribute rows.
- **Not built:** editing root definitions (messages, signals, errors, escalations, processes, global tasks) in the window; transforming an
  expanded sub-process to a call activity or task while it holds shapes; a repeat marker on an expanded sub-process (the stencil has none).
- **Not tried by hand** (no release build opened); covered by app frame test `process_bpmn_properties_window_saves_and_transforms_in_one_undo_step`,
  the engine test `tests/bpmn_properties.rs`, notation unit tests and MCP tests; nothing was compared with Bizagi Modeler or Visio.

## BPMN connection rules and message-flow checks (docs/83, 2026-12-24)

While a connector is pulled from a BPMN shape or an end of an existing BPMN connector is moved, the app asks
`Engine::bpmn_connection_guide` (`layoutcraft-engine/src/bpmn_connections_engine.rs`) and outlines legal targets in green, the refused
target in red, with the reason in the status bar; releasing on a refused target draws nothing. The rules live in
`layoutcraft-bpmn/src/connections.rs` and are shared with Check Process (`layoutcraft-bpmn/src/check.rs`).

- **Built:** sequence/message/data-association/association legality with pool membership (smallest containing pool shape); existing
  connector `BPMN_Type` kept while an end moves; Check Process findings `message-flow-endpoint`, `message-flow-same-pool` (pool or
  process), `message-flow-no-pool`, `event-gateway-incoming`, `boundary-event-interrupting`, `boundary-event-cancel-host` and same-scope
  `boundary-event-host`; status wording in English, German and Spanish.
- **Not built:** filtering the quick-connect shape picker; changing export inference for connectors without `BPMN_Type`.
- **Not tried by hand** (no release build opened); covered by app frame test
  `pulling_a_bpmn_connector_guides_to_legal_targets_and_refuses_an_illegal_one`, engine test `tests/bpmn_connections.rs` and bpmn crate tests.

## BPMN performers and resources (docs/84, 2026-12-24)

Process > Performers (ribbon command **Performers**, id `bpmnPerformers`, Process > Verify) opens
a window for Role/Entity definitions, process and activity assignments and the default simulation resources. Engine methods live in
`layoutcraft-engine/src/bpmn_performers.rs` and `bpmn_performers_engine.rs`, the window in `layoutcraft-app/src/bpmn_performers_ui.rs`;
six MCP tools were added (134 tools in all).

- **Built:** definitions list and form (name, kind, description), New/Remove/Move up/Move down, process selector and check boxes,
  activity performer check boxes for the selected activity, Save performer and Save assignments (one undo step for process and
  activity together), default simulation resources line; performers in process documentation and an elements-table column when
  present; `.bpmn` resource roots and performer references; labels in English, German and Spanish.
- **Not built:** `.bpm` performer/resource import; later SIM-31/40/41/42/44 simulation slices (Level 3 resource analysis is built in slices, docs 96-99, SIM-30 complete); performer engine error messages are
  not in the German/Spanish engine tables yet.
- **Not tried by hand** (no release build opened); covered by app frame test
  `process_performers_window_defines_and_assigns_performers_in_one_undo_step`, engine test `tests/bpmn_performers.rs` and MCP tests.

## BPMN multi-page export and data/collaboration drawing (docs/85, 2026-12-24)

Per-page export of a multi-page `.bpmn` now keeps the other pages' elements in the written model (only the exported page's diagram is
written); process and activity data inputs/outputs and event data associations are drawn and kept; the reader's dangling check
counts raw kept element ids. See [85](85-bpmn-multipage.md) and the MIWG table in [77](77-bpmn-miwg.md).

- **Built:** per-page drawn sets in `BpmnSource`; process-scoped hidden-element notes; data input/output indexing and drawing from
  `ioSpecification`; event `dataInputAssociation`/`dataOutputAssociation` links; no duplicate flow items for data inputs/outputs;
  raw id reference checking; MIWG runner no longer counts the multi-page split note as a loss.
- **Not built:** a model-wide multi-diagram `.bpmn` export command; linked import files missing beside the file stay unread.
- **Not tried by hand** (no release build opened); covered by engine tests `tests/bpmn_multipage.rs`, the strict MIWG test when
  `.cache/miwg-bpmn` exists, and existing BPMN/documentation/MCP/app suites.

## On-premise collaboration design (docs/90, 2026-12-25; design only)

BP-83 design note: shared `.lccollab` bundle, per-page lock/lease files, local profile, revision/hash sync and three-way conflict
resolution in phases, with engine pure-logic surface and planned tests. **No collaboration code is built yet**; approval of
[90](90-on-prem-collaboration-design.md) is needed before profile/locks, publish/sync, conflict resolution or real-time comments are
implemented.

## Visio BPMN-stencil mapping (docs/91, 2026-12-25)

BP-61 slice: `Engine::map_visio_bpmn(page)` and `map_visio_bpmn_all()` read measured Visio BPMN-stencil Shape Data and replace page
root shapes with LayoutCraft BPMN stencil masters and `BPMN_*` rows in one undo step, keeping text, geometry and glued connectors;
expanded sub-process group roots map once (decorative children dropped); unknown or invalid combinations stay untouched in
`unmapped`. A `.vsdx` opened or dropped in the app maps automatically and appends the counts to the status line (en/de/es); MCP
`open` does the same; tool count stays 135. BPMN export now writes `isCollection="true"` for data object collections.

- **Built:** measured Shape Data mapping (task/activity/loop/sub-process, events/triggers, artifacts/collection, connectors/default
  and conditional notes), one-undo-step mapping and rollback, unmapped reporting, group-root mapping, app/MCP auto-map, collection
  flag export fix, self-authored public tests and private-corpus fixture test.
- **Not built:** rows not in the measured fixture for gateways/pools/lanes/associations beyond row/master-name rules, conditional
  flow condition text, `BpmnDirection`/`BpmnName`/`BpmnState`/`BpmnText`/`BpmnCategoryRef`/`BpmnEventDetailType`, connectors glued
  to dropped group children, a manual "map page" command/dialog.
- **Not tried by hand** (no release build opened, no Visio/Orbus/Trisotech check); covered by `tests/visio_bpmn.rs`, the app frame
  test and the MCP test.

## XPDL 2.2 export (docs/89, 2026-12-25)

BP-62 writer slice: `layoutcraft_bpmn::xpdl::write_xpdl` and `Engine::export_xpdl(page)` write pools, lanes, workflow processes,
ActivitySets, tasks, events, gateways, transitions with conditions/defaults, message flows, data objects/store references, artifacts,
associations, descriptions, inline extended attributes and graphics; notes list what the mapping cannot carry. App Export pane adds
`XPDL 2.2` and MCP `export` adds format `xpdl`; tool count stays 135.

- **Built:** writer with notes, engine page export (shared page model with `export_bpmn`), round-trip tests in `tests/xpdl.rs` and
  `tests/xpdl_export.rs`, app frame test and MCP test.
- **Not built:** XSD validation, third-party XPDL tool check, activity data I/O/associations, data object references, loop conditions/counts,
  event interrupting flags, BPMN extension elements, multi-diagram `Pages`.
- **Not tried by hand** (no release build opened, not opened in Bizagi/Cameo); covered by engine/BPMN/app/MCP tests.

## Comment categories (docs/88, 2026-12-25)

BP-83 standalone slice: categories stored in `visio/comments.xml` (`LayoutCraftCategories` root JSON array, `LayoutCraftCategory` on a
`CommentEntry`); engine `comment_categories_json`, `add_comment_category`, `rename_comment_category` (retags comments),
`delete_comment_category` (clears tags), `set_comment_category`, `edit_comment_with_category`; Comments pane `Filter by`, `Categories...`
editor (add/rename/delete) and per-comment category choice; MCP `comment_categories` tool (135 tools in all) and `edit_comment`
`category`; `list_comments` shows `category` on tagged comments; labels in en/de/es and engine messages in the de/es tables.

- **Built:** storage with save/reopen and special-character escaping, one undo step per change, refusals write nothing, category names
  trimmed/unique without case/1-64 chars, tag cleared on category delete, tag kept on comment delete, filter showing whole threads, app
  frame test, engine tests and MCP test.
- **Not built:** lock/unlock, sync, conflict resolution, user profiles, per-user categories, cloud, bulk tagging, category on
  `add_comment` in one click.
- **Not tried by hand** (no release build opened, not measured in Visio); covered by `comment_categories.rs`, `comments_resolve_author.rs`,
  the app frame test and MCP tests.

## Plain XPDL 2.2 import, read-only (docs/87, 2026-12-25)

BP-62 slice: `layoutcraft-bpmn/src/xpdl.rs` reads plain `.xpdl` XPDL 2.2 `Package` files into the BPMN model with the shared XPDL
mapping; `Engine::import_xpdl` and `Engine::import_bpmn` (content detection) draw them with the BPMN stencil. Inline extended
attributes become Shape Data, attachment paths become file name only (never stored or shown), unsupported XPDL workflow parts are
reported. App open/drop filters, MCP `import_bpmn` and `--publish-doc` accept `.xpdl`; the result exports as `.bpmn`.

- **Built:** content-based reader and refusals (BPMN 2.0, `.bpm` ZIP, older XPDL namespaces, other XML, DTD/non-XML/truncated),
  inline attributes, attachment privacy, unsupported-part notes, app/MCP/CLI entry points, self-authored public fixture.
- **Not built:** `.xpdl` writer, XPDL 1.0/2.0/2.1, XPDL `Pages` multi-diagram mapping, XSD validation, workflow runtime semantics.
- **Not tried by hand** (no release build opened, no file opened in Bizagi/Cameo); covered by `tests/xpdl.rs`, `tests/xpdl_import.rs`,
  app/MCP/CLI tests and existing `.bpm` tests.

## Model-wide BPMN documentation (docs/86, 2026-12-24)

First to sixth slices of BP-60/BP-80: File > Export offers Model documentation (HTML: process list, search, element anchors, deep
links), Word (a section and picture per page) and PDF (cover, per-page sections, diagram pictures, elements table, glossary and
page numbers), and Model elements CSV/Excel with a Page column; a `Pages and title...` wizard chooses title, `default`/`classic`
style, page order and per-page elements; `layoutcraft-app --publish-doc <file>... --out <folder>` publishes batch documents on the
command line. Engine calls in `layoutcraft-engine/src/bpmn_model_docs.rs` and `bpmn_model_pdf.rs` (including `*_with_style`,
`*_with_options`, `bpmn_model_documentation_elements`, `bpmn_model_documentation_export` and `BpmnModelDocStyle`); MCP `export`
gains `bpmn-model-doc`, `bpmn-model-csv`, `bpmn-model-xlsx`, `bpmn-model-docx` and `bpmn-model-pdf` with optional `pages`, `title`,
`style` (built-in name or style object), `styleFile` and `elements`.

- **Built:** interactive single-file HTML with process list, search, element anchors/deep links, print CSS and the classic CSS
  overrides; Word document with one section, picture and table per selected page and classic heading styles; PDF with cover,
  per-page sections, embedded 2x diagram pictures, table wrapping/pagination with repeated header, glossary, footer page numbers
  and classic Times/deep-blue look; CSV/XLSX Page column; page selection/order, title, style and per-page element selection in
  engine/MCP; refusals for bad selections/styles/element ids and drawings without a BPMN page; app wizard keeping choices out of the
  drawing with per-page element checklists; `--publish-doc` batch CLI (`.bpmn`, `.bpm`, `.vsdx`, `.layoutcraft.json`, five formats,
  `publish.log`, continue on error, exit codes 0/1/2).
- **Built (sixth slice):** user style JSON files (`BpmnModelDocStyle`, `custom_style`) through the wizard `Load style file...` /
  `Use a built-in style`, MCP `style` object / `styleFile` and CLI `--publish-doc --style-file`; HTML CSS, Word heading styles and
  PDF theme follow the custom palette and serif choice; bad files show the reason.
- **Not built:** Word `.dot`/`.docx` template files, logos or watermarks; element selection filters tables only, not the diagram or
  process list; the batch CLI has no saved preferences, per-file options or web site tree; PDF has no bookmarks, links or tagged
  structure and only standard fonts (text outside WinAnsi prints `?`).
- **Not tried by hand** (no release build opened, wizard and HTML not checked by eye, PDF not opened in a viewer, Word not opened);
  covered by engine test `tests/bpmn_model_docs.rs`, PDF unit tests, MCP and app tests.
