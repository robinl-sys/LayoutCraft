# Changelog

What changed for people who use LayoutCraft, newest first. Each line names the pull request it came from. The newest
section is **0.3.2** (20 December 2026, prepared for tagging); anything under "Not released yet" came after it. How a release is
put together: [docs/68-release-checklist.md](docs/68-release-checklist.md).

Entries up to 322 were written from the titles and descriptions of the merged pull requests; the notes of the earlier releases are on
the GitHub releases page.

## Not released yet

- Process simulation SIM-41 second slice (live progress with Stop/cancel, no token movement): Process > Simulate adds a **Start live run** button that runs the shown page or scenario in a worker thread, showing a spinner, a progress line (simulated time, tokens finished/created, events processed) and a **Stop** button; stopping keeps the previous results, and finishing puts the live run's results in the window. The simulation crate and engine gain progress/cancel callbacks and a cancelled-run finding. Nine new interface labels in English, German and Spanish. SIM-41 is complete as built (read-only view, live progress and Stop); token movement on the canvas is optional and not built.
- Process simulation SIM-42 seventh slice (SIM-42 complete): named simulation calendar definitions now export as BPSim Scenario Calendar elements (iCalendar VEVENT carrying the availability text) and importing a BPSim document (`.bpm`, standalone import in the app or MCP) updates a matching calendar definition or creates one; the standalone import summary lists the calendars touched. BPSim parameter, scenario, resource-setting, export and import support is complete with the documented subset limits.
- Process simulation SIM-42 sixth slice (BPSim performer resource settings): performer capacity, fixed cost and hourly cost now export as BPSim resource parameters (Quantity, FixedCost, UnitCost) and importing a BPSim document (`.bpm`, standalone import in the app or MCP) updates a matching performer or creates one; the standalone import summary lists the performers touched.
- Process simulation SIM-42 fifth slice (standalone BPSim import in the app and MCP): Process > Simulate adds an **Import BPSim...** button that reads a `.bpsim` file into the open page's simulation rows and/or named scenarios in one undo step and reports the imported version, row and scenario counts; the MCP server adds an `import_bpsim` tool (path, page) returning the import summary (144 tools in all). Five new interface labels in English, German and Spanish.
- Process simulation SIM-42 fourth slice (standalone BPSim import engine API): `Engine::import_bpsim_xml(page, bytes)` applies a BPSim 1.0/2.0 XML document to an open page's simulation Shape Data and/or named scenarios in one undo step, allocating unique scenario ids and names and returning a JSON summary; bad documents are refused without changes. Engine API only so far; no app or MCP entry yet.
- Process simulation SIM-42 third slice (BPSim export in the app and MCP): File > Export adds BPSim 1.0 and BPSim 2.0 formats that save the current page's simulation parameters as a `.bpsim` XML file (one Scenario per named scenario) and report the version and notes in the status line; the MCP `export` tool accepts `bpsim1` and `bpsim2` to return or write the same XML. Five new interface labels in English, German and Spanish.
- Process simulation SIM-42 second slice (BPSim scenario properties and named scenarios): BPSim scenarios now carry description, seed and replication into and out of LayoutCraft's named scenarios. Exporting writes one BPSim Scenario per named scenario with its effective parameters; importing a Bizagi `.bpm` keeps a single scenario's properties as a named scenario and maps several BPSim scenarios to named scenarios. Engine and `.bpm` import only so far; no app or MCP entry yet.
- Process simulation SIM-42 first slice (BPSim XML and `.bpm` simulation data): the engine reads and writes a documented subset of BPSim 1.0 and 2.0 `BPSimData` (trigger counts, probabilities, inter-trigger timers, processing times with five distribution forms, fixed costs and simple roles) and reports what is not mapped; importing a Bizagi `.bpm` now applies non-empty `BPSimData.xml` parameters to the drawing's Shape Data instead of ignoring them, and notes the mapped and unmapped items. Engine and `.bpm` import only so far; no app or MCP entry yet.
- Process simulation SIM-44 (Excel results export and pre-run check): simulation results export as an `.xlsx` workbook with one sheet per result table (Summary, Activities, Resources, Costs, Sequence flows, End events, Unfinished tokens, Notes) using the same columns as CSV, through the new **Export Excel...** button in Process > Simulate. Before running, Check Process is run for the page and its error findings block the simulation under **Pre-run check (Check Process)** until **Run anyway** is ticked. Five new interface labels in English, German and Spanish.
- Process simulation SIM-41 first slice (read-only view and missing-data highlights): the Process > Simulate window says that its results are read-only and has a **Highlight problems on the diagram** checkbox (on by default when the run has error findings that name a shape). While it is on, shapes and connectors with missing or invalid data are framed in red with a **Problem** tag on the drawing; unchecking it, closing the window or changing page removes the frames. The engine adds `SimulationRun::error_shapes()`. Three new interface labels in English, German and Spanish.
- Typed attribute tables: stored table values use sorted column keys in every build, so the saved JSON text is the same with or without the MCP crate's `serde_json` `preserve_order` feature (fixes the workspace CI test failures).
- Process simulation SIM-40 second slice (SIM-40 complete): Process > Simulate gains a scenario strip (Drawing base plus named scenarios), New scenario / Duplicate / Delete scenario and an override editor (element, row, value; one undo step per edit), and runs the selected scenario. **What-If...** opens a What-If Comparison window that runs two scenarios (or the base drawing) at a chosen level and seed and lists Element, Metric, Left, Right and Changed, marking differing cells in red. The engine adds compare_scenarios over aggregate summary, activity and resource means. 54 new interface labels in English, German and Spanish.
- Process simulation SIM-40 first slice (named scenarios, overrides and replications): named scenarios are stored in the model metadata with an optional preferred level, seed, replication count and per-element `SIM_*` Shape Data overrides; scenario runs apply overrides without changing the drawing, scenarios can be duplicated or deleted, and replicated runs use seeds `seed + i` and return aggregate statistics for makespan, throughput, waiting, cost, activities and resources. MCP adds `get_bpmn_scenarios`, `define_bpmn_scenario`, `duplicate_bpmn_scenario` and `delete_bpmn_scenario` (143 tools in all), and `simulate_page` accepts `scenario` and `replications`; the Process > Simulate scenario tabs and comparison window followed in #389.
- Process simulation SIM-31 fourth slice (SIM-31 complete): the Process tab adds a **Calendars** command opening the BPMN Calendars window with the named calendar definitions list and form, a default-calendar checkbox, New/Delete, and a resource availability matrix that assigns a named calendar (or blank default/24/7) to each performer; saving assignments is one undo step. The engine adds single and batch performer calendar assignment methods. No new MCP tools (139).
- Process simulation SIM-31 third slice (named calendar definitions and default calendar): the model metadata can hold named simulation calendar definitions (id, unique name, optional description and availability text) and a default calendar; a performer's calendar setting may name a definition by id/name, be inline availability text, or be blank to fall back to the default (24/7 when none). MCP adds four tools — `get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar` and `set_bpmn_default_calendar` — bringing the server to 139 tools; edits are one undo step and refused calls change nothing. Existing Process > Simulate **4 Calendars** and MCP `simulate_page` level `calendars` resolve named and default calendars automatically.
- Process simulation SIM-31 second slice (calendar start date, recurrence and holidays): a `SIM_StartDate` Shape Data row on a top-level start event (default Monday 2024-01-01 00:00) anchors the week to a real calendar date and time; calendar text accepts `Daily`, `Monthly` (day numbers or ranges), `Yearly` (month-day dates) and whole-day `Holidays`/`Closed` dates alongside weekly clauses. Level 4 waits, work progress, busy/available time and utilisation follow the dated schedule; invalid/conflicting start dates and calendars that never overlap are refused. Existing Process > Simulate **4 Calendars** and MCP `simulate_page` level `calendars` pick the rules up without new tools.
- Process simulation SIM-31 first slice (Level 4 calendar analysis): performer definitions accept an optional weekly availability `calendar` (text such as `Mo-Fr 08:00-17:00`, repeated from Monday 00:00 in simulated minutes; empty means 24/7), editable in the Performers window and MCP `define_bpmn_performer`. Process > Simulate adds **4 Calendars** and MCP `simulate_page` accepts `level: "calendars"`: queued activities wait for the next opening, work crosses closed nights and weekends, activity/timer times stay wall-clock while resource busy time counts open working minutes and resource rows add `availableTime` and `calendar` (Available and Calendar columns in the window and CSV). Level 3 still assumes 24/7.
- Process simulation SIM-30 fourth slice (SIM-30 complete): every simulation statistic gains a population standard deviation (`stdDev` in JSON, std-dev columns in CSV, `min / mean ± std / max` in the window), time results gain total waiting time (`totalWait`, CSV Total wait, a summary line), resource rows gain a bottleneck rank (`bottleneckRank`, ranked by utilisation, waiting total, busy time and id; unused resources unranked) and the activities that acquired them (`activities`), and the Process > Simulate window adds a **Summary** tab plus one tab per resource showing its rank, metrics, costs, waiting statistics and served activities. Existing Process > Simulate and MCP `simulate_page` level `resources` pick the fields up without new tools.
- Process simulation SIM-30 third slice (multiple resource requirements): timed activities can require several resources with `SIM_Resource` required groups separated by `;`, alternatives separated by `|` and optional quantities `Name x2` (or `Name x 2`, `Name *2`, `Name*2`); a ready activity acquires one option per group all-or-nothing (listed-order first fit with backtracking) through one shared FIFO queue, quantities scale busy time and time cost, and undefined names, zero/above-capacity quantities, empty groups and impossible combinations are refused with plain findings. Result JSON, Process > Simulate window, CSV and MCP `simulate_page` level `resources` pick the rules up without new tools.
- Process simulation SIM-30 second slice (resource counts and cost): performer definitions gain `resourceCount`, `resourceFixedCost` and `resourceHourlyCost` (metadata, Performers window and MCP `define_bpmn_performer`), timed activities accept `SIM_ActivityCost`, and Level 3 results add per-resource fixed/hourly/time/total cost rows plus run cost totals shown in the Process > Simulate summary, resource table and CSV.
- Process simulation SIM-30 first slice (Level 3 resource queueing): Process > Simulate adds **3 Resources** with a resource table and CSV section, and MCP `simulate_page` accepts `level: "resources"`; resources come from Performers definitions (capacity 1 in this slice), timed activities claim one via `SIM_Resource` or `BPMN_Performers`, FIFO queueing adds activity waiting and per-resource busy/idle/utilisation/acquisitions/wait results, and interrupting boundaries/event sub-processes release resources. Cost, configurable counts and multiple resources are the next slice.
- Process simulation SIM-24: all page processes (pools) are simulated together with collaboration message flows counted in results; intermediate message events match by message flow or key (messages are queued when sent before the catch arrives), signal throws broadcast to waiting catches by name, link throws jump to the same-named link catch, and missing/ambiguous pairs are refused with plain findings. Existing Process > Simulate and MCP `simulate_page` pick the rules up without new tools.
- Process simulation SIM-23 third slice (SIM-23 complete): top-level timer event sub-processes at Level 2 (interrupting cancels other active tokens and records elapsed active activity time, non-interrupting spawns a token, late timers after the main flow do not fire) and standard-loop activities driven by the new `SIM_LoopCount` Shape Data row (Level 1 counts executions, Level 2 sums independently sampled durations; expanded sub-process loops and multi-instance markers are refused). Existing Process > Simulate and MCP `simulate_page` pick the rules up without new tools.
- Process simulation SIM-23 second slice: exclusive event-based gateways choose one catching-event route by probability/equal shares at Validation and the catching event with the shortest sampled `SIM_Duration` wait at Time analysis; timer boundary events on timed activities interrupt or run beside their host at Level 2. Parallel event-based gateways, non-timer boundary definitions, boundary events on expanded sub-processes and Validation boundary timers are refused with plain messages. Existing Process > Simulate and MCP `simulate_page` pick the rules up without new rows or tools.
- Process simulation SIM-23 first slice: inclusive gateways split by independent `SIM_Probability` activation probabilities (with default fallback) and join only for the selected branches of an activation group, and intermediate catch/throw events accept an optional `SIM_Duration` delay at Level 2; nested inclusive splits and standard loops are refused with plain messages. Existing Process > Simulate and MCP `simulate_page` pick the rules up without new rows or tools.
- Visio BPMN-stencil mapping: opening a `.vsdx` drawn with the Visio BPMN stencil maps its shapes to LayoutCraft BPMN stencil masters and `BPMN_*` Shape Data rows (`Engine::map_visio_bpmn`, `map_visio_bpmn_all`), automatically in the app and MCP `open`; unknown or invalid combinations are left untouched and reported, and BPMN export now writes `isCollection="true"` for data object collections.
- On-premise collaboration design note (`docs/90-on-prem-collaboration-design.md`): proposed shared folder bundle, per-page lock/lease and local profiles, sync/conflict phases and tests; design only, no collaboration feature yet.
- XPDL 2.2 export: File > Export adds `XPDL 2.2` and MCP `export` adds format `xpdl`; one page is written as an XPDL 2.2 package (pools, lanes, processes, activities, events, gateways, sub-processes, transitions with conditions/defaults, message flows, data, artifacts, documentation, extended attributes, graphics) with notes for what the mapping cannot carry.
- Comment categories: define, rename and delete categories for the drawing's comments, tag a comment with one category, and filter the Comments pane by category (threads with a matching comment stay whole); MCP `comment_categories` and `edit_comment` `category` (135 tools in all).
- Plain XPDL 2.2 import (read-only): open `.xpdl` files in the app, through MCP `import_bpmn` or through `--publish-doc`; XPDL pools, lanes, tasks, events, gateways, sub-processes, data, conditions and graphics are drawn with the BPMN stencil, inline extended attributes become Shape Data, attachment paths become file name only, unsupported XPDL workflow parts are reported, and the drawing exports as `.bpmn`. No `.xpdl` writer.
- User documentation styles: load a JSON style file (name, base default or classic, serif choice and colours paper, body, heading, muted, rule, grid, headFill) in File > Export's `Pages and title...` wizard, by MCP `style` object or `styleFile`, or by `--publish-doc --style-file`; HTML, Word and PDF follow the custom look.
- Batch BPMN documentation publisher: `layoutcraft-app --publish-doc <file>... --out <folder>` publishes `.bpmn`, `.bpm`, `.vsdx` and `.layoutcraft.json` files without a window as HTML, PDF, Word, CSV or Excel (default style or classic, optional title), writes `<folder>/publish.log`, continues past a failing file and exits 0/1/2.
- Model-wide BPMN documentation element selection: choose per page which flow nodes and sequence flows appear in the elements tables of the HTML, Word, PDF, CSV and Excel exports (File > Export wizard's `Elements` checklist; MCP `export` `elements` argument); processes and the diagram stay complete.
- Model-wide BPMN documentation PDF: one PDF with a cover, a section and embedded diagram picture per selected page, its elements table with repeated headers across pages, a glossary and page numbers, in the default or classic look; File > Export adds `Model documentation (PDF...)` and MCP `export` adds `bpmn-model-pdf`.
- Model-wide BPMN documentation wizard and built-in classic style: File > Export's `Pages and title...` window chooses the title, `default` or `classic` look and page order for the model-wide HTML/Word/CSV/Excel exports; MCP `export` accepts optional `style`.
- Model-wide BPMN documentation (first slice): File > Export offers model documentation HTML (process list, search, element anchors and deep links), Word with a section and diagram per page, and model elements CSV/Excel with a Page column; MCP `export` adds `bpmn-model-doc`, `bpmn-model-csv`, `bpmn-model-xlsx` and `bpmn-model-docx` with optional page selection/order and title.
- BPMN multi-page export and data/collaboration drawing: exporting one page of a multi-page file keeps the other pages' elements in the written model; hidden-element notes follow the diagram's process; process/activity data inputs/outputs and event data associations are drawn and kept; raw kept ids no longer look dangling to the reference check.
- BPMN performers and resources: Process > Performers defines Role and Entity performers with a name and description, assigns them to a process (pool) and to activities, shows them in process documentation and the elements table, reads and writes standard `.bpmn` `<resource>` roots and performer references, and exposes the definitions as default simulation resources.
- MCP tools `get_bpmn_performers`, `define_bpmn_performer`, `delete_bpmn_performer`, `move_bpmn_performer`, `set_bpmn_process_performers` and `set_bpmn_element_performers` (134 tools in all).
- BPMN connection rules and drawing advice: while a connector is pulled from a BPMN shape, legal targets are outlined and an illegal one is refused with the reason; Check Process gains message-flow endpoint, same-pool/process and no-pool checks, event-based start gateway incoming checks, always-interrupting boundary triggers and cancel host checks, and same-scope boundary hosts.
- BPMN properties, transforms and flow markers: Process > BPMN Properties (also in the shape and connection context menu) edits the `BPMN_*` details with dedicated fields and pickers for references and reusable targets, transforms tasks, events, sub-processes, call activities, loops and gateways to the matching BPMN shapes, and shows the default-flow slash and conditional-flow diamond as line ends; changing a master keeps Shape Data, documentation, attributes and connectors.
- MCP tools `get_bpmn_properties`, `set_bpmn_properties` and `transform_bpmn_element` (134 tools in all).
- BPMN documentation and extended attributes: Process > Documentation edits process and element documentation (a safe rich-text subset: bold, italic, underline, lists, links) and typed attributes shared across element types (text, long text, number, date, choice, multiple choice, URL, file, table), saved with the drawing and in `.bpmn`, exchanged as attribute XML, and shown as columns in the process documentation exports.
- MCP tools `get_bpmn_docs`, `set_bpmn_documentation`, `define_bpmn_attribute`, `delete_bpmn_attribute`, `move_bpmn_attribute`, `set_bpmn_attribute_value`, `export_bpmn_attributes` and `import_bpmn_attributes` (134 tools in all).
- The Comments pane can be dragged narrower: its action buttons, headings and text boxes wrap instead of snapping the pane back to the width of the longest row.
- A review that is still open when the app is closed is there again when the drawing is opened (desktop, saved drawings).
- Edit text shows characters that are larger or smaller than the rest at a matching size (the font itself is still seen on the page only).
- Export to SVG or PNG can draw the header and footer set in Print (a checkbox in the Export pane, off by default).
- Table import and Link data to shapes read OpenDocument spreadsheets (`.ods`) too, in the app and over MCP.
- A saved drawing's list of page titles (`docProps/app.xml`) follows added, renamed, moved and deleted pages.
- A connector with a loose end is saved with the right-angle line you see, leaves its shape outwards, can have its segments dragged, and gets line jumps where it crosses another.
- The connector under the pointer is marked with a wide soft line and a pointing hand, so you can see what a click selects.
- A connector with a loose end can be clicked along the whole line as drawn, not only near its ends.
- BPMN: compensation activities have their own shapes (tasks, collapsed sub-processes, call activities); they are drawn from a file and written back (#355).
- Browser version: Open in new tab, choosing a template file and making a stencil from an SVG file work (#355).
- German and Spanish can be chosen in Options. Both are machine translations, not yet read by a native speaker, and now include the engine's errors and notes (#355).
- Browser version: Check a file, Open and Repair, Compare File and choosing a table file (CSV or workbook) work (#355).
- Browser version: Insert > Picture works, and picture or SVG files dropped on an open drawing are put on the page (#355).
- BPMN: a message, signal, error or escalation name typed for an event is written as a proper root element and reference, not as a broken reference (#355).
- BPMN data associations of activities are drawn when a file is opened (they were usually left out) and are written back as data input and output associations (#355).
- GraphML import places the nodes by their `x` and `y` values when every node has them (#355).
- DOT import reads HTML-like labels as text (such files were refused) and shows a record label one field per line (#355).
- The Shapes panel shows the BPMN shape names in German and Spanish when that language is chosen; search finds either name (#355).
- German and Spanish texts are built in for review (`de` or `es` in `language.txt`); Options offers them once a native speaker has read them (#354).
- Browser build: the File page has a "File name" box for the name the drawing is downloaded under (#354).
- DOT clusters and GraphML nested graphs are drawn as titled frames when imported, instead of flat (#354).
- BPMN: the process documentation page prints cleanly (the diagram scales to the paper, table headers repeat), so a browser can save it as PDF (#354).
- BPMN: a file without a diagram now draws its black-box pools and the message flows to them (#354).
- BPMN: a sub-process or call activity with a diagram page of its own links to it (Ctrl+click opens it, Back returns) (#354).
- BPMN: a file that imports other BPMN files beside or below it is opened with their content, in the desktop app and MCP `import_bpmn` (#354).
- Export a page with UML classes as a Mermaid class diagram, in File > Export and MCP `export` `mermaid-classes` (#354).
- Export a page with UML lifelines as a Mermaid sequence diagram, in File > Export and MCP `export` `mermaid-sequence` (#354).
- BPMN: process documentation can be exported as a Word document (`.docx`) with the diagram picture and the elements table, in File > Export and MCP `export` `bpmn-docx` (#354).
- BPMN: the process elements table can be exported as an Excel workbook (`.xlsx`), in File > Export and MCP `export` `bpmn-xlsx` (#354).
- Browser build: the File page offers a file chooser in place of the desktop's Path box and Recent list, which did not work there (#354).
- A built-in Callouts stencil with ten shapes; dropping one onto a shape attaches it as that shape's callout (#354).
- Tree layout: a shape with connectors from several shapes can be given the parent it hangs under, in the Lay out window and in MCP `layout_page` `parents` (#354).
- BPMN: the process elements table (name, type, pool/lane, documentation) can be exported as CSV, in File > Export and MCP `export` `bpmn-csv` (#354).
- Browser build: choosing a file while the open drawing has unsaved changes now asks whether to discard them, instead of refusing (#354).
- Opening a `.bpmn` file with absurdly large diagram coordinates no longer asks for a page of that size: such values become 0 and are
  reported (#354).
- A new callout can be a rounded rectangle, a box or an oval: shape menu **Add box callout** / **Add oval callout**, and `shape` on MCP `add_callout` (#354).
- Desktop app: the fill, line and text colour windows have **Pick from the page**, an eyedropper (#354).
- MCP: `new_from_template` now lists the `bpmn` template, which it could already draw (#354).
- A new built-in stencil, **Org chart**: ten boxes of our own for people, teams and departments (#354).
- Desktop app: the Edit text window shows bold, italic, underline, strike-through and colour of the characters (#354).
- Lay out the page (layers) lines shapes up with the shapes they are connected to, so more connectors run straight (#354).
- The colour picker shows, under each slider, the colours that moving it would give (#354).
- Desktop app: New from template shows a small picture beside each template file in your folders (#354).
- Desktop app: with a list and other shapes selected, the right-click menu has **Add to list**; the shapes join the end of the list in
  one undo step (#354).
- `large_drawing_bench --json` prints the raw measurement document instead of the Markdown table: platform, flags, and for each size
  every run's samples (ms) and medians, for keeping raw performance data beside a write-up (#354).
- Languages: the message table (`locales/en.json`) now covers 44 windows besides the file-changed pilot: New from template, Zoom, Ruler The File > Options pane, the Comments panel and the ribbon's text formatting, effect, font and fill controls, and the Export and Document properties views, and the stencil naming and saving dialogs, the status bar and Inspector, the Shapes panel header, the empty-page hint, the zoom menu, the page tabs and the theme and page size menus followed. The ribbon's tab, group, menu and command names are in it too, and the table is now read once instead of on every lookup (#354). The app's remaining screen text (shortcut and help lists, status messages, dialogs, menus, tooltips) followed, and a test fails when new words are written straight into a widget; there is still no second language (#354).
  and Grid, Background page, Paper colour, Container, Snap and Attach, Link to page, Page Overview, Outline, Hyperlinks, Borders & Titles,
  Shape Formulas, Page setup, Undo history, Recovered drawings, Version history, Diagram from a table, Check Drawing, Check Process, Compare
  Documents, Inventory report, Link data to shapes, Check a file, Open and Repair, Rename page, Lay out the page, Insert table, Review
  changes, About, Welcome, What's New, AI assistant (MCP), Spell Check, Find, Edit text, Layers, Shape Fields, Named styles, Print and Print Preview, the frame of Keyboard shortcuts, the unsaved-changes and quit questions, the right-click menus of the page, the page tabs and the stencils, the stencil pane, the File page's commands and New and Open views and the colour window, with shared `common.apply` / `common.cancel` /
  `common.ok`; the key check
  test covers every key (#354).
- File > New from template shows a preview picture of every built-in template above its button, drawn by the engine and our own renderer
  on US Letter or A4 (redrawn when the A4 choice changes); the `.vstx` folder list stays names only (#354).
- BPMN process documentation (engine): `Engine::bpmn_documentation(page)` makes a standalone HTML page from the drawing's BPMN
  export with its processes and pools, the diagram as inline SVG, a table of elements (name, type, pool/lane, documentation), the export's
  notes and a glossary, with all model text escaped; MCP `export` format `bpmn-doc` returns it or writes it below the root, and desktop
  File > Export has Process documentation (HTML) for the current page. No Word/Excel exports yet (#354).
- `cargo xtask bpmn-miwg` draws, renders, checks and writes back every file of the local BPMN MIWG reference set and prints a pass,
  partial and fail table (saved in `docs/77-bpmn-miwg.md`; test ids and counts only, the reference files stay uncommitted) (#354).
- New from template: a built-in **BPMN diagram** starter of our own on US Letter or A4: one pool with Sales and Warehouse lanes, an order
  received, checked, approved or rejected at a gateway, packed and shipped, drawn with the BPMN stencil's own masters so the page passes the
  process checks and exports as `.bpmn` (#354).
- GraphML export writes containers and lists as their node with a nested `<graph>` holding the shapes inside (nested ones
  flattened into the outer graph and noted); the GraphML reader already draws them flat (#354).
- Graphviz DOT export writes containers and lists as `subgraph cluster_...` blocks with their shapes inside (the container or
  list text is the cluster label; nested ones go inside the outer cluster) (#354).
- Quick access toolbar: the Undo and Redo buttons have small arrows (Undo steps / Redo steps) that list the steps; picking one
  undoes or redoes through it (#354).
- Automatic layout gives a connector that spans several layers dummy points in the layers it crosses: it takes its place in the
  ordering and leaves a gap for itself in the layers it skips (#354).
- Colour picker recent colours: up to 12 recently chosen colours appear in a Recent row of swatches; a click picks one, a drag
  records the colour it ends on, and an open swatch pop-up records the colour it closes with (#354).
- Copy Format now copies the shadow's colour, offset, blur, transparency, kind, scale and angle and the bevel's size too
  (when the source has them; a shape without a shadow stays without one) (#354).
- Version history: each kept version has a Compare version with the drawing button that opens Compare Documents against that version
  (the open drawing is not changed) (#354).
- Undo history lists the undone steps for Redo as well: pick one to redo it and the steps before it; the names follow the engine's redo
  stack and per-tab parking, and a new edit drops the redo list (#354).
- Lay out the page from the ribbon: the Insert tab's Layout group has an **Auto Layout** button (with a hand-drawn layout icon) that
  opens the same window as right-clicking the page, with layers or tree layout; Ctrl+Shift+M does the same (editable in Options >
  Keyboard shortcuts) (#354).
- Link data to shapes: after linking, the window stays open and lists the shapes with no row and the table rows with no shape (and
  says when all found their partner), with a Close button; a failed link says why in the window (#354).
- Linking data remembers the values its table wrote (a `User` row `LCDataLink` on the shape): linking the same table again updates an older
  table value (new `refreshed` count in the engine report, MCP `link_data` and the app status) instead of treating it as typed by hand; a
  value changed by hand is still kept unless `overwrite` is on (#354).
- Add an item to an existing list at an index: engine `Engine::list_add_item` and MCP `add_list_item` (index 0 = first, default
  the end) move the items into their places in the list's direction, grow the list and name the new item in it, as one undo step;
  Visio's measured list relationships are updated (craft-vsdx `list_info` / `set_list_items`). The tool list is 116 tools (#354).
- Insert a table from the desktop app: the page right-click menu has **Insert table...** (rows, columns, cell width and height,
  header row), which puts a group of rectangles in the middle of the page as one undo step (engine `table_create`; cells are
  edited as rectangles, there is no native table object yet) (#354). The Insert tab's Diagram Parts group also has **Table**,
  **Callout** and **List** buttons (List is left to right, one undo step; its new table icon is drawn for this project) (#354).
- Accessibility round 2: the control-name test now opens the shape context menu, the Styles and Select ribbon drop-downs and the page
  tab context menu (all named); the text alignment and vertical alignment buttons draw a 2 px focus outline and a 2 px selected border
  (#354).
- Printed header and footer marks now go on pages the PDF carries as pictures too (drawn as text over the picture; `PdfExport::marks_skipped`
  stays empty for callers) and Print Preview draws them over the page picture where the PDF puts them (#354).
- Review partial keep: `Engine::review_accept_partial` keeps only chosen differences of a review batch (the drawing goes back to
  Before with those applied; one undo brings the whole batch back; pages added/removed and pictures are refused and leave the review
  going), `layoutcraft_vsdx::merge_review_edits` merges shape/connector XML and glue rows, and MCP `review_accept` takes an optional
  `keep` list of difference positions (#354). The Review window ticks each difference and has Keep selected differences; a refused
  partial keep says why in the window and leaves the review open.
- MCP revision checks: the new `document_revision` tool returns a token of the drawing's current state (engine `Engine::revision`),
  and every MCP tool accepts an optional `expectedRevision`; a call whose revision is stale is refused before it runs, names both
  revisions and changes nothing. Edits, undo, redo, open and new drawings change the token; undo returns to the earlier one (#354).
- Excel workbooks in tables: File > "Diagram from a table..." and File > "Link data to shapes..." (and the MCP tools `import_table`
  and `link_data`, with an optional `sheet`) now read `.xlsx`, `.xlsm`, `.xltx`, `.xltm` and `.xlsb` workbooks through the vendored
  `craft-xlsx` from craft-libs, besides CSV, TSV and text: the first visible worksheet (or the named one) becomes the table text, with
  200 rows and 64 columns at most and saved values only (#350).
- craft-libs upkeep: `rust/craft-libs.json` records the reviewed craft-libs commit and each vendored crate's source commit;
  `cargo xtask craft-libs` checks that record, `--online` or `--repo <checkout>` lists what changed upstream since the review, and
  a weekly workflow runs the check as a reminder. `docs/51-craft-libs.md` has the 2026-12-21 review of craft-libs (#350).
- Repository practices from ArtCraft: `CLAUDE.md` imports `AGENTS.md`; `AGENTS.md` adds the rules that do not fit this
  repository, what CI runs and does not run, the `unsafe` allow-list and nested `AGENTS.md` rules beside the app, engine, vsdx
  and MCP crates; `ROADMAP.md`, `docs/75-artcraft-practices.md` and `docs/76-regressions.md` (first entry: obstacle avoidance off
  by default); Dependabot pull requests carry `chore(deps)` / `ci(deps)` prefixes; and `cargo xtask artcraft` with the weekly
  `.github/workflows/artcraft.yml` watches the tracked ArtCraft practice files for changes (`rust/artcraft.json`) (#351).

- PNG export options: File > Export > PNG now takes a resolution (48 to 600 dpi; 96 dpi is screen size, 192 the default that
  was the old twice-screen size) and a "Transparent background (no paper colour)" checkbox. The engine
  (`Engine::png_with_options`) and the MCP `export` tool (`dpi` and `transparent` for `png`) do the same, and the
  renderer can leave the paper rectangle out of SVG and PNG rasters (#349).
- Select > By type: pick the pictures (shapes or groups holding a picture), the groups (not containers) or the shapes with
  text on the shown page, with their counts in the menu; engine `shapes_by_type` and `page_shape_types_json` (#349).
- Connection points on hover: resting the pointer on a shape (without dragging or using a connector tool) draws the X
  marks of its connection points, so where a connector will attach is visible before one is started (#349).
- Connector route style: Options > This drawing and Snap and Attach choose what new connectors are drawn as —
  right-angle elbows (the default) or straight lines — as a session setting; straight connectors are written with
  `ShapeRouteStyle` 2 and stay straight when their shapes move. The engine has `ConnectorRouteStyle` with
  `connector_route_style`/`set_connector_route_style`, and the MCP tool `set_connector_route_style` (108 tools) does the
  same for AI assistants (#349).
- Performance benchmark: `large_drawing_bench` now also times PNG renders at 0.5x, 1x and 2x and has a `--pictures` mode for
  generated drawings of embedded SVG pictures; `tools/bench-large-drawings.sh` runs both and the timings are recorded in
  docs/07 (#349). Measurement only, no timing assertions.
- Insert a shape on a connector: right-click a connector > Insert shape on connector (rectangle, rounded rectangle,
  ellipse, diamond, triangle or text box) puts a new shape halfway along its route and splits the connector into two;
  glued ends stay glued, loose ends stay put, and the halves keep the connector's route style and arrowheads, in one undo
  step. Engine `insert_shape_on_connector` and MCP `insert_shape_on_connector` (109 tools) (#349).
- Diagram from a table: a parent cell may list several parent ids separated by `;` or `|` (a connector from each), every
  column other than label and parent becomes a Shape Data row named after the column, and a parent that is not a row can
  name a shape already on the page (by its text or Shape Data `id`), so a second table adds to an existing tree: those
  boxes are placed to the right of the existing drawing and the preview counts their connectors (#349).
- Mermaid export: plain boxes with text drawn behind other shapes (and holding no connector) are written as nested
  `subgraph ... end` frames instead of plain nodes; fills, line colours/widths/dash, text colours and font sizes become
  `style` and `linkStyle` lines; two-way connectors use `<-->` and arrowless ones `---`; what Mermaid cannot hold (bold,
  italic, font family, opacity, gradients, alignment, exotic arrowhead shapes) is named in the notes (#349).
- Graphviz DOT and GraphML export: File > Export (and MCP `export` with `format: "dot"` or `"graphml"`) write the current
  page as a DOT `digraph` (rank direction, node label/shape/fill/line/text look, edges with label, direction, colour, width
  and dash) or as GraphML (node label and shape, directed edges with label); `Engine::export_dot` / `export_graphml`
  return notes for what cannot be written (#349).
- Comments: a thread can be resolved and reopened (Resolve thread / Reopen thread in the Comments window; marked
  Resolved), a comment's author and initials can be changed (Edit author), and new comments and replies carry the name in
  the window's Your name field (default "Me", kept in `comment-author.txt`) instead of always "Me". Engine
  `edit_comment` and MCP `edit_comment` (optional `text`, `author`, `initials`, `resolved`) do the same in one undo step
  (#349).
- Comments pane: the Comments view is now docked at the right side of the window (resizable panel with a Close button;
  Review > Comments opens and closes it; Esc closes it when no field has the keyboard) instead of a floating window (#349).
- Review changes: the Review window now shows the Before and After pictures of the shown page side by side, both framed to the
  whole page at the same scale so changes line up, and redraws them as the drawing changes (engine `review_before_rgba` /
  `review_after_rgba`) (#349).
- Help > Keyboard shortcuts: a search box filters the rows by keys or action (without case); a group's name shows all its rows
  and a search with no match says so (#349).
- Automatic layout as a tree (org chart): the Lay out the page window has a Layout choice (Layers along connectors / Tree
  (org chart)) and a Root choice; each parent is centred above its children and a chosen root turns the tree through its
  connectors. Engine `layout_tree_plan` / `layout_tree_apply`; MCP `layout_page` takes `layout: "tree"` and `root` (#349).
- Automatic layout keeps containers and lists together: a container or list and what it holds are one unit (its box is the union of
  the unit, connectors of its members connect the unit) and move together in the layered and the tree layout; a unit with a locked,
  grouped or unselected shape stays put (#349).
- Lay out the page shows where the shapes will go: while the window is open, ghost outlines on the page mark the new places (a
  container or list with its contents), and they follow the chosen layout, direction, spacing and root (#349).
- Outline window: View > Show > Outline opens a window listing every page and, under each, its shapes (group members nested)
  and connectors; click a page to go to it or a shape/connector to select it (engine `outline_json`) (#349).
- First-run welcome guide: on a new installation a Welcome to LayoutCraft window lists six first steps (draw, connect, style,
  lay out the page, save and export, help) with a Start drawing button that marks the guide as seen (`welcome-seen.txt`);
  Help > First steps opens it again at any time (#349).
- MCP parity tools (114 tools): `fit_curve` fits a smooth curve through an open polyline's points (the desktop's Home >
  Tools > Fit Curve), and `background_pages`, `set_background_page`, `make_background_page` and `make_foreground_page`
  read, assign, clear and change background pages like Design > Background page (#349).
- Review marks on the drawing: while the Review window is open, shapes and connectors added or changed since the review
  began are framed on the page and tagged Added (green) or Changed (amber), also by their wording and not by colour
  alone; the marks go when the changes are kept, rejected or the window is closed (removed shapes stay in the list and
  the Before picture) (#349).
- `page_picture` can draw a selection: give `selection` as a list of shape or connector ids and only their box (with a
  small margin) is rendered, at the same bounded scale as the whole page (engine `picture_region` / `png_region`,
  renderer `render_region_png`); an unknown id or an empty list is refused with the reason (#349).
- File picker for CSV tables: the "Diagram from a table" and "Link data to shapes" windows have a Choose file...
  button that opens a file dialog for `.csv`, `.tsv` and `.txt` and loads the file, beside the typed path and Load
  (the browser says choosing a table file is not available) (#349).
- Presentation (.pptx) export writes the drawing's document properties (title, subject, creator, keywords, description,
  category) into `docProps/core.xml`, with the content type and package relationship; with every property empty the
  package has no core properties part, as before (#349).
- Accessibility: the control-name test for assistive technology now also opens the Welcome guide, the Lay out the page
  window (layers and tree with root), the Outline window, the Background page window and the Review window; every control
  in them has a name (#349).
- Add callout: a shape's right-click menu adds a rounded callout with the text "Callout" up and to the right of the
  shape, attached to it with a tail that follows; one undo step, and the new callout is selected for typing. Engine
  `callout_add` now does the shape, text and attachment as one undo step, and the MCP `add_callout` tool calls it (#349).
- Detach callout and Make list: a callout's right-click menu lets it go from its target (it stays on the page, one undo
  step), and the right-click menu of selected shapes puts them into a new list top to bottom, left to right, bottom to top
  or right to left (the items line up 1.5 mm apart and the new list is selected; one undo step; engine `list_create`)
  (#349).

## 0.3.2 (20 December 2026)

The changes since 0.3.0. This release is mostly about making the desktop app's controls reachable and comfortable on real
screens, with a few new ways to draw, check and export along the way.

### Highlights

- **Everything on the File page is reachable on a real screen.** Options, Print, Document Properties and Export are now
  scrollable panes inside the File page instead of separate windows that overflowed short screens; the left command list
  scrolls to reach Options and the rest; cancelling a file dialog returns to the File page instead of the canvas; the File page
  draws the same themed top bar as the rest of the window (with the window buttons) and document tabs sit below it instead of
  overlapping it (#348).
- **More room for the drawing and easier answers.** The ribbon is shorter by default (tighter button borders and text, smaller
  icons, labels and tabs), with a Ribbon size choice (Small / Normal / Large) and an opt-in Simplified ribbon; the
  Keyboard shortcuts window scrolls and aligns its table, and Options has a shortcut editor for the Tools, Arrange, Text and
  View keys, with conflict checks and Reset (#347, #348).
- **Find and learn features.** Key tips work at the second level over the picked tab's commands and the quick access toolbar,
  on the File page, and are announced to screen readers; command search lists recent commands when opened empty; empty pages
  show a first-step hint and Help > What's New shows this build's notes (#347).
- **More ways to draw and check.** Live spell-check underlines while editing text, screen tips on connectors, the Basic
  electrical template, draw.io annotation stencils and label placement, desktop import of Mermaid, DOT and GraphML files, a
  presentation (`.pptx`) export, and two AI-assistant tools for built-in templates and page breaks (#347).
- **Known limits:** the File page panes and key tips are in the desktop app; the shortcut editor covers the Tools, Arrange,
  Text and View keys (the inline editing keys such as Ctrl+C, Ctrl+V and F2 stay fixed); multi-language spell-check
  dictionaries and localisation of the rest of the app are not in this release; Windows builds are not code-signed yet.

### Also in this release

- Export now opens as a pane of the File page in place of the New view (like Options, Print and Document Properties), with Cancel returning to the New view; the File page top bar is now the same shared top row as the ribbon's (quick access buttons, own title bar icon, name and window buttons).
- Document Properties now opens as a pane of the File page in place of the New view (like Options and Print) instead of a separate window; Apply writes the properties as one undo step and New returns to the New view.
- Ribbon height: the ribbon is shorter by default (items 58 px instead of 70, smaller large buttons and icons, tighter button borders and text spacing, shorter group labels and smaller tabs); File > Options > Ribbon and toolbar has a Ribbon size choice (Small / Normal / Large) kept in `ribbon-size.txt`.
- File page and title bar: the File page's title bar row takes the app theme's panel colour (instead of showing dark behind), and with the app's own title bar the document tabs now sit below the title bar row instead of overlapping it.
- Keyboard shortcuts window: one aligned table for every group, and a 600 px default height with scroll so it fits a 1080p screen.
- File page: with the app's own title bar, the File page now shows it too (app icon, drawing name, minimise, maximise and close buttons), so the window can be moved and closed from there.
- Keyboard shortcuts: the Help > Keyboard shortcuts window scrolls its list to fit a 1080p screen, and File > Options has a Keyboard shortcuts editor where the Tools, Arrange, Text and View shortcuts can be changed (press the new keys), reset one or all, with a conflict refused and named; changes are kept in `shortcuts.txt`.
- Print now shows its settings as a pane of the File page in place of the New view (like Options): New or Cancel returns to the New view, and Back or Esc leaves the page.
- File page: cancelling a file dialog (Open, Open in new tab, Open model JSON, Check a file, Open and Repair, Save, Save as, Save model JSON) returns to the File page's New view instead of the drawing.
- Options now opens as a pane of the File page in place of the New view (scrollable, not a separate window that can overflow short screens); choosing New in the File page's left column brings the New view back.
- File page: the left-hand command list scrolls when it is taller than the window, so Options... and the entries below the fold stay reachable.
- AI assistant (MCP): the new `page_breaks` tool reports where a page is cut into printed sheets (`x`, `y` positions in inches and `sheets` across/down), the same rule the View > Page Breaks switch draws.
- Inspector panel: the right-hand Inspector shows the selected shape's Shape Data fields (visible ones, in their sort order) and a Shape Fields button to edit them, with its size, position, style and text.
- AI assistant (MCP): the new `new_from_template` tool starts a drawing from any built-in template (flowchart, org chart, timeline, network, floor plan, cross-functional flowchart, basic electrical), on Letter or A4 paper.
- Command search (Alt+Q): opening the box empty lists the last five commands you ran; click one to run it, and Esc closes the list.
- Accessibility: while key tips are shown, a screen reader is told every letter with its tab, command or File page entry through a live status announcement, and the status line says how to close them.
- Key tips on the File page: tapping Alt shows letters on the File page's command entries and Back; a letter runs the entry, and Esc closes the letters without leaving the page.
- Key tips: the quick access toolbar commands (Save, Undo, Redo and the rest) get second-level letters too when a ribbon tab is picked with Alt, and a letter runs the command.
- Spell check in the Edit text window underlines misspelled words live as you type, honouring words added to the dictionary and ignored words.
- Performance measurements: `tools/bench-large-drawings.sh` and `large_drawing_bench --write` write the generated 100, 500 and 2000-shape public fixtures and time build, open, render, move and undo; timings re-measured 2026-12-20 in docs/07.
- Screen tips on connectors: resting the pointer on a connector in the desktop canvas shows its screen tip (Visio's Comment cell), as shapes already did.
- Key tips: after tapping Alt and picking a ribbon tab with its letter, the letters of that tab's command buttons appear and a letter runs the command; Esc or a click closes them.
- Options: an opt-in Simplified ribbon keeps about twenty everyday commands (File, Home, Insert, Review and View) and drops the specialist tabs; untick it or Restore the defaults for the full ribbon.
- draw.io import: the flowchart annotation stencils (`mxgraph.flowchart.annotation_1` and `annotation_2`) are drawn as their open bracket lines and leader instead of plain boxes.
- draw.io import: label placement follows the file's style — padding (`spacingLeft` and the other `spacing*` values) moves the label, `verticalAlign` places it, a UML frame's label sits in its tab, and a module's label with `spacingLeft` starts to the right of its tabs; connector labels stay upright on horizontal, vertical and diagonal lines.
- New from template: a built-in Basic electrical template of our own (a battery, a switch, a lamp, a resistor and an ammeter in one circuit loop).
- Export a presentation (`.pptx`) from the desktop app: File > Export offers Presentation..., one slide per page, each a picture of the page (not editable shapes).
- GraphML graphs: MCP `import_graphml` draws a GraphML file on a new page as boxes, connectors and labels, and reports what it did not draw (layout, colours, other data, ports, undirected arrows, nested graph frames, other vocabularies).
- Hover tips for AI assistants: MCP `shape_tip` reads or sets the screen tip of a shape (Visio's Comment cell; an empty text removes it).
- Accessibility test: the control-name test now also opens the File page, Options, Print Preview, Export, Check a file and Open and Repair windows; every control in them has a name for assistive technology.
- New from template: two more built-in templates of our own, Network (router, switch and three devices) and Floor plan (three rooms around a hall with a table).
- Mermaid export: `Engine::export_mermaid`, MCP `export` with `format: "mermaid"` and File > Export > Mermaid flowchart write a page as Mermaid `flowchart` text (boxes, ellipses and diamonds as nodes, glued connectors as links), reporting what is not written in notes.
- Pages: drag selected shapes onto another page's tab to move them there (hold Ctrl when releasing to copy), and Ctrl+drag the right or bottom page edge to resize the page; one undo step each.
- Page links: link a shape to another page (right-click > Link to page..., or the Sub-address field of the Hyperlinks window), follow it with Ctrl+click or the right-click menu, and go back with Back in the page tab strip or Alt+Left.
- Several drawings at once: File > New tab (Ctrl+T) and File > Open in new tab... open more documents in tabs with their own undo histories; switch with Ctrl+Tab / Ctrl+F6 / Ctrl+Shift+Tab or by clicking a tab, and close clean tabs with ×. A tab with unsaved changes stays open until saved; AutoRecover covers the shown tab only.
- Options in one window: File > Options now has sections for Ribbon and toolbar, Appearance and language (the colour mode, renamed "UI color mode"), Files and folders (My Shapes and template folders, built-in template paper, Clear recent list, stencil pairs), SVG files (the remembered choice, with Ask each time to forget it), This drawing (glue settings) and AutoRecover. Existing controls stay and edit the same settings; language choice appears once a second language is built in.
- Docs: the README and overview no longer say Visio 5 files cannot be opened; they have been read since 2026-12-01 (docs/47), with the remaining limits there.
- Visio 5 shape data: the legacy reader now reads shape data rows of version 5 drawings, stencils and templates (row names, values, prompts, labels, formats, types, sort keys and invisible flags), so imported walls, dimensions and page sheets keep their Shape Data; formula-driven values remain empty as with other binary formulas.
- Visio 5 dimension text blocks: the legacy reader now reads the text block background, margins and vertical alignment of version 5 drawings, skips non-zero padding before the text transform, and reads custom entries of the file's colour table (a floor plan's custom-coloured dimension label is no longer black, and its text is placed at its own pin).
- Visio 5 master instances, hatched fills and text fields: version 5 shapes keep their master, style and sub-shape references (a floor plan's room now shows its green hatched fill and its walls are white with a thin outline instead of black), fill records behind padding are read, and text fields show their saved values (with their Field rows, so Visio shows them too); a field placeholder no longer leaves its hidden bytes in the text.
- Visio 5 formula-driven text block sizes: the legacy reader reads the text transform's formula blocks (TEXTWIDTH, TEXTHEIGHT, GUARD, MAX and the usual references and operators), writes them on converted shapes and marks instance cells Inh, so Visio recalculates the dimension labels' block sizes exactly; a stray byte in version 5 paragraph records no longer turns the bullet flag on and widens text.
- Desktop Mermaid, DOT and GraphML import: File > Open (or dropping a file) opens `.mmd`/`.mermaid`, `.dot`/`.gv` and `.graphml` as a new one-page drawing and says what was drawn and left out, as the AI-assistant tools already did.
- draw.io containers: a filled container is drawn behind the shapes it holds even when the file stores the children before the container.
- Obstacle-avoidance switch: "Route connectors around other shapes" in File > Options > This drawing and Snap and Attach, and the MCP tool `set_avoid_shapes`, turn on routing round other shapes for the session (off by default; not saved with the drawing and not an undo step).
- Page Overview: the frame can now be dragged at its border to resize it and zoom around its centre, in addition to click/drag panning, the wheel and the slider.
- Mermaid subgraph frames: `subgraph ... end` in a Mermaid flowchart is drawn as a titled light frame behind its nodes, with nested subgraphs framed inside their parents, instead of being reported as left out.
- Spelling check (F7 and Review > Spelling): the engine carries a public-domain English word list and finds misspelled words in the shown page's texts; the Spell Check window offers suggestions to change them (one undo step), Ignore, Ignore all and Add to dictionary (kept in the settings folder).
- Line jump sizes in Page setup: Line jump width and Line jump height set the page's horizontal and vertical size factors (0.1 to 10), applied at once as one undo step; a drag applies when it is let go.
- Spell check every page: tick Check every page in the Spell Check window (or pass `allPages` to MCP `check_spelling`) to check the whole drawing; each issue shows its page and a suggestion fixes it there as one undo step without switching the page shown.
- Table diagrams choose columns by header name: the Diagram from a table window lists each column as `1: id`, `2: name`, ... (and None for no parent), and MCP `import_table` accepts a header name for `idColumn`, `labelColumn` or `parentColumn`; an unknown or repeated name is refused with the columns listed.
- New from template: a built-in Cross-functional flowchart of our own (Customer, Operations and Delivery lanes with Request, Check details, Approve?, Record order and Ship connected across them).
- Empty pages say what to do first: a short hint over the paper names the Shapes panel and Draw tab, the Connector tool, and saving with Ctrl+S, and disappears when the page has a shape.
- Help > What's New shows the notes of this build from the changelog, with its own sparkle icon.
- MCP `check_spelling`: checks the texts of a page with the same built-in English word list and returns each word not found with its byte range and suggestions; `extraWords` accepts words as correct, and the drawing is not changed.

## 0.3.0 (18 December 2026)

The changes since 0.2.5.

### Highlights

- **BPMN 2.0 process diagrams (based on BPMN 2.0, in progress).** Open and export `.bpmn` files with a BPMN stencil of our own,
  open Bizagi `.bpm` files read-only, and check a process for common mistakes with Process > Check Process in the desktop app or
  `check_bpmn` in an AI assistant (#339, #341).
- **The browser build is now the desktop app itself,** compiled to WebAssembly; it replaces the separate JavaScript page and opens,
  saves and exports drawings in the browser (#306).
- **Large drawings stay fast.** An edit patches and re-imports only what changed: moving ten shapes on a 2000-shape drawing takes
  81 ms instead of 1.98 s. A page batch builds a 2000-shape drawing in about 2 seconds instead of 26 minutes, as one undo step (#342, #343).
- **Easier drawing:** pulling a connector marks the connection point it will land on before release; stacked ribbon buttons share one
  width with centred names; shapes and connectors can be made with the keyboard (#345, #344, #340).
- **For screen readers,** the page, its shapes and connectors are exposed in the accessibility tree with their text, bounds and
  selected state (automated check; reading by a real screen reader is not yet verified) (#340).

### New in the desktop app

- BPMN 2.0 process files: File > Open reads `.bpmn`, File > Export writes the shown page back as `.bpmn`, and the drawing uses our own
  BPMN stencil (139 shapes: events, gateways, tasks, sub-processes, data, pools and lanes) (#339).
- Bizagi Process Modeler files (`.bpm`), read-only: each diagram page becomes a page with pools, lanes, tasks, events, gateways,
  sub-processes, data and associations; descriptions and custom extended attributes become Shape Data, embedded attachments are
  reported by name and size but not imported, and a `.bpm` file is never written back. The drawing saves as `.vsdx` or exports as
  `.bpmn` (#339).
- Process > Check Process runs the BPMN check on the shown page and lists each finding with severity and rule in words, a link that
  selects the shape, a count per severity, Check again and Save list as CSV; a page with no BPMN shapes is explained (#341, #344).
- Pulling a connector with the Connector tool, or dragging a connector end, marks the connection point the connector will land on,
  snaps the preview route to it and names the shape and connection point in the status bar (#345).
- Shapes and connectors can be made with the keyboard only: with a draw tool chosen, Enter places its shape at the centre of the view
  (or beside the selected shape, connected); Ctrl+Shift+Enter connects the selected shape to the next one, or two selected shapes
  (#340, fixes #327).
- Ribbon layout: buttons stacked in one column share a width with centred names; large buttons keep two-line names inside their box;
  on a narrow window the ribbon scrolls sideways as soon as its commands no longer fit and keeps one height (#344, #340, fixes #338).
- For screen readers, the page and its shapes and connectors are exposed in the accessibility tree with their text or alt text,
  bounds and selected state, and Tab selection updates it (#340, issue #328).

### Faster large drawings

- Moving shapes patches and re-imports only the shapes that changed instead of the whole page: moving ten shapes takes about 26 ms on
  a 500-shape drawing and 81 ms on a 2000-shape drawing (was 345 ms and 1.98 s), and undo of that move 16 ms and 55 ms (was 101 ms and
  632 ms) (#342, fixes #324).
- An open page batch collects drawn shapes, their text and connectors and writes the page once as ONE undo step: building a
  2000-shape drawing takes about 2 seconds instead of 26 minutes one command at a time (#343, fixes #325).

### Browser build

- The browser version is now the desktop app itself, compiled to WebAssembly (it replaces the separate JavaScript page, which is
  removed). It opens drawings by the browser's file chooser or by dropping a file, saves and exports as downloads, and keeps its
  settings in the browser. It is early: some commands (printing, checking a file, pictures, SVG files) say they are not available in
  the browser yet. See [docs/71-browser-host.md](docs/71-browser-host.md) (#306, fixes #295).
- The browser build opens a `.layoutcraft.json` model file with File > Open model JSON and saves it as a download (#340, fixes #296).

### MCP server (for AI assistants)

- `import_bpmn` (for `.bpmn` and `.bpm` files), `export_bpmn` and `check_bpmn` cover BPMN drawings and process checks (#339, #341).
- `begin_batch`, `end_batch` and `cancel_batch` collect drawn shapes, text and connectors into one undo step (#343).
- 101 tools in all.

### Known limits

- BPMN support is based on BPMN 2.0 and still in progress: not every file feature is drawn or preserved, `.bpm` files are read-only,
  and the BPMN check does not make a model complete or executable.
- The browser build is early: printing, checking a file, pictures and SVG files are not available there yet, and there is no hosted
  browser version.
- Accessibility: the tree is checked by a test; reading by a real screen reader is not yet verified.
- The Windows builds are not code-signed yet.

## 0.2.5 (17 December 2026)

The changes since 0.2.0.

### Highlights

- **Connectors you can pin.** A connector can keep the route you gave it instead of being rerouted automatically (#322, measured
  against Visio's reroute settings in #321).
- **Open and edit a part of a group** on the desktop, and select, move, align and format shapes with Visio's keys (#268, #266, #265).
- **Visio's drawing windows on the desktop:** Page Overview, Snap and Attach, Ruler and Grid, Text, Styles, Shape Formulas (#275, #274,
  #280, #276, #283, #286).
- **Older and more formats:** a reader for AutoCAD drawings (R13 to R2018, #315), and draw.io and Excalidraw files that say what was
  left out when they are opened (#313, #312).
- **A bigger MCP toolbox for AI assistants:** open, save and compare the model file, containers, comments, guides, quick styles,
  Change Shape, Tidy Spacing, a picture of a page, editable document properties (#314, #288, #287, #289, #322).
- **Built-in stencils in the Shapes panel**, with connection points taken from their SVG sources (#317, #316).
- **One program.** The AI assistant (MCP) server is inside the app (`layoutcraft-app --mcp`); every package holds one program, and on
  Windows the app opens no console window (#332).
- **Safer work:** AutoRecover keeps a copy of unsaved changes, the app asks before closing a drawing with unsaved changes, and
  File > Version history keeps what each Save replaced.
- **Print properly:** headers and footers, and on Windows printing straight to a printer.
- **More ways in:** a diagram from a CSV table, Mermaid flowcharts and Graphviz DOT graphs (MCP), and automatic page layout.
- **A colour picker** with a hue ring and a triangle, in every colour window.

### New in the desktop app

- File > Export offers PNG (#322). Document properties (title, subject, author, keywords, company, description) can be edited (#322).
- Command search finds a command even with a one-letter typo (#322).
- Draw tab with the drawing tools; Pencil, Freeform and Arc tools; Edit Points can add a point on a line and bend a line into an arc;
  Edit Points works on shapes with several geometry sections (#291, #269, #270, #284).
- Connection Point tool places points on turned and flipped shapes (#277). Ctrl+Shift+4 picks the text block tool (#285).
- Layers: Active, Snap and Glue switches, kept in the file (#278). Select menu: by layer and by master (#272).
- Rulers count in the drawing's unit on a scaled page (#279); ruler guides can be added and moved by keyboard (#281).
- Shape Data: number and date fields, rename, move a field up or down (#271). Copy Format also copies gradients, patterns, effects and
  line ends (#273). Copy as Picture copies the selection (#282).
- Callouts: the relationship, the tail, attach and detach (#320).
- Opening draw.io and Excalidraw tells you what was left out (#313).
- My Shapes: a long folder scrolls and can be searched (#304); the menu has a fixed width (#319); one arrow on submenus (#301).
- Stencil equipment labels can be shown, hidden and moved (#302).
- Save writes over the opened drawing (#265).

### Better fidelity with Visio drawings

- Document parity D to H: hidden labels of stencil masters, legacy drawing text and the Segoe stand-in, turned text blocks and
  missing-font stand-ins, theme line styles of the named theme part, text reflections, ports of scaled old stencils (#257, #262, #267,
  #294, #299).
- Containers measured and matched; Visio-measured notes on callouts, lists and reroute settings (#316, #318, #321).
- A glued connector end follows its shape when the other end is loose (#264). Align follows the shape selected first (#266).
- Stencils: connection points from SVG sources and built-in stencils in the panel (#317).

### MCP server (for AI assistants)

- The MCP server is inside the program: `layoutcraft-app --mcp --root <folder>` starts it without a window, and Help > AI assistant writes that configuration. Every package (Windows zip and MSI, Linux, macOS) holds one program; on Windows it opens no console window any more when started from the desktop.
- Tools for containers, comments and ruler guides (#288); quick styles, line ends and reversing a connector (#287); Change Shape, Tidy
  Spacing and moving a text block (#289); open, save and compare the model file (#314).
- `page_picture` returns a bounded PNG of a page; `document_properties` reads and edits the properties (#322).
- Pinned connector routes: `set_connector_route` and `move_connector_segment` (#322).

### Exports

- The document description goes into the exported SVG (a `<desc>`) (#322).

### Fixes and small changes

- Delete of a member picked inside a group leaves no residue (#293). Issue triage fixes (#305, #307).
- README: a search-friendly first screen, alt text and a FAQ (#303, #260).

### Also in this release (pull requests 326, 330, 333, 334)

- The Styles window is named "Named styles" and says what it is for (the drawing's saved styles, against the one-click looks of Shape Styles).
- Closing the window with unsaved changes asks first: Save and quit, Quit without saving, or Cancel.
- The connect arrows of a turned shape turn with it, and a new neighbour is placed out of the side the arrow is on.
- Fix: the plain connector arrowhead ignored the end size (small, large ...); it follows it now, and the medium size is unchanged. A drawing with such arrowheads at another size exports slightly differently, so the recorded DXF, PDF and web page comparisons of four private drawings were re-recorded.
- Fix: Fill, Line and Line ends showed two arrows (a drop-down and a sub-menu arrow) inside a menu.
- Fix: the Edit text window wraps its rows of buttons instead of growing as wide as the longest row.
- Fix: Save style in the Styles window gives a new style to the selected shapes (two undo steps: the style, then its use); saving a style that exists still only changes that style.
- A colour picker with a hue ring and a saturation/brightness triangle, a before and after swatch, sliders for red, green, blue, hue, saturation and brightness, and the code field. It is used in the Fill, Line, Text and Paper colour windows, the layer colour and every colour swatch; the New style form has a swatch next to each colour code.
- Fix: a bump on a line stayed (or did not appear) when the connector it crosses was changed by dragging a segment or an end; the hops of the connectors around it follow now.
- Fix: the shape context menu read "Add to stencil&"; it is "Add to stencil...".
- Fix: dragging a connector segment sideways moved a vertical segment the opposite way (a horizontal drag of a vertical segment went the other direction by the same amount); it now follows the pointer.
- Fix: a selected group (or a part of one) had no blue connect arrows; they now go round the box that holds the group and add a neighbour connected to the whole group.
- MCP tool `set_line_jumps`: read or set which lines hop and the look of the hop.
- Export to a presentation (MCP `export` with format `pptx`): one slide per page, each a picture of the page. Not checked in PowerPoint yet.
- File > Version history...: each Save keeps what the file held (the last 20, in the settings folder); open one as a new unsaved drawing.
- Graphviz DOT graphs can be drawn on a new page (MCP tool `import_dot`): nodes, edges, labels, shapes and direction; what is not drawn is reported.
- Page setup has Line jumps and Line jump style: choose which crossing lines hop and the shape of the hop; the connectors' hops follow, one undo step.
- File > Undo history...: a list of the undo steps with their names; pick one to undo back through it.
- File > Link data to shapes...: put the columns of a CSV table into the Shape Data of the shapes whose text is the key; typed values are kept; one undo step.
- Link a table to shapes by a key (MCP tool `link_data`): the columns become Shape Data, a refresh keeps hand-typed values; one undo step.
- Right-click on the empty page > Lay out the page...: direction and spacing choices, a count of the shapes that would move, one undo step.
- Automatic layout (MCP tool `layout_page`; the engine can do it, the desktop command is next): shapes go into layers along their connectors, top to bottom or left to right, with a preview and one undo step.
- File > New from template has three templates of our own: Flowchart, Org chart and Timeline, on US Letter or A4.
- Groundwork for other languages: texts live in a message table with an English fallback and a test that every language has every text (one window moved over so far; no second language yet).
- Key tips: tap Alt to see a letter under each ribbon tab (the same letters as Visio) and press it to pick the tab.
- Tables: the MCP tool `create_table` draws a table as a group of rectangles with its texts and a header row. Visio has no table object, so it opens there as ordinary shapes.
- Lists: the MCP tool `create_list` puts shapes into a list that lines them up in one direction with Visio's gap (the engine can do it; no desktop menu entry yet).
- MCP: tools to list, add, attach and detach callouts (a shape tied to a target, with a tail that follows it).
- Connector routing: measured in Visio that a connector with a bend keeps clear of the other shapes on the page and a straight one does not. The engine can now do the same (`avoid_shapes`, off by default until the conformance gate has been run).
- When the open file is changed on disk by something else (a cloud drive, a colleague), the app asks: reload it, keep your version, or save yours as a copy. A Save never writes over such a change without asking.
- Review changes: File > Review changes... marks the drawing as Before, lists what was added, removed or changed afterwards, and keeps the whole batch as one undo step or puts the drawing back (one Undo brings the rejected changes back). The MCP tools `review_begin`, `review_changes`, `review_accept` and `review_reject` do the same for an AI assistant.
- File > Export > Share file (and MCP `export` with format `share`): one read-only HTML page with page tabs, pan and zoom, shape data on click and the comments with their replies, for people without LayoutCraft or Visio. It loads nothing from anywhere.
- Comments can be answered: a Reply button in the Comments window (threads are shown together) and the MCP tool `reply_comment`. Visio shows a reply as a comment of its own.
- MCP tool `import_mermaid`: a Mermaid flowchart becomes a new page of shapes and connectors in one undo step, with a report of what was not drawn.
- AutoRecover: unsaved changes are copied to a recovery folder every few minutes (Options: on/off and interval); after a crash the app offers the copies and opens one as an unsaved drawing, never over the original.
- Shapes pane: a Quick Shapes area (the most placed shapes of the open stencils, kept between sessions) and an Options choice of US or metric for stencil pairs.
- Diagram from a table: File > "Diagram from a table..." and the MCP tool `import_table` draw a box per CSV row and a connector from each row's parent (a tree), with a preview and warnings, as one undo step.
- Print on Windows sends the pages to the chosen printer through the print spooler (a picture of each page at up to 300 dpi, with the header and footer as text); "Open as PDF" stays as a second button.
- Print and PDF pages can carry a header and a footer (left, centre, right; `{title}`, `{date}`, `{page}`, `{pages}`), set in the Print dialog.
- Right-click a page tab: Move the selection here / Copy the selection here (one undo step; connectors between the shapes go along).
- Accessibility review: the shape search, layer name and icon-only ribbon buttons now have names for screen readers, a test checks the control names of the main screens, and the findings are in `docs/69`.
- Hover tips on shapes: a "Screen tip" field in the Shape Fields window, stored in the shape's `Comment` cell as Visio does, and shown when the pointer rests on the shape.
- draw.io import: the module, curly bracket and UML frame shapes are drawn as themselves instead of a plain box.
- File > New from template...: a list of `.vstx` templates from a chosen folder and the usual Office template folders, with a search box; the new drawing is unsaved and the template file is not changed.
- The file check also reports, as warnings, a wrong root element, a page or master without an ID, a `Rel` without `r:id` or pointing at an undeclared relationship, and shapes, cells or connections missing a required attribute; none fired on 1,733 Visio-saved files.
- A coloured text background of a plain shape is drawn (the red or blue title bar of the read-me sheet at the start of several vendor stencils was missing); a white one still is not.
- A theme whose scheme numbers are written with spaces around `=` or in double quotes is read (a drawing with such a theme lost its colours).
- An unfilled label on a drawing with several theme parts takes the variation colour darkened by its font style, as Visio draws it
  (the labels of some Azure drawings were pale grey).
- MCP `shape_parts` lists the painted parts of a stencil shape so one part can be recoloured alone with `style_shapes`; the desktop inspector has a Parts list with a colour and an Apply button per part (one undo step each).
- A keyboard shortcuts manual ([docs/67-keyboard-shortcuts.md](docs/67-keyboard-shortcuts.md)), a release checklist and a draft of the next release's notes ([docs/70-release-draft-next.md](docs/70-release-draft-next.md)).

## 0.2.0 and earlier

See the [releases page](https://github.com/taron-sys/LayoutCraft/releases).
