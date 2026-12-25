# Known gaps and recommended next steps

This is the working backlog, reviewed on 2026-11-26 against `main` at 0a45c7c; the rows closed by #54 and #56 to #59 were updated afterwards, and stale rows were refreshed on 2026-12-21 against `main` at `518fd28` (v0.3.2: automatic layout, Windows printing, callouts/lists in engine and MCP, data-graphics import, package-check layers, browser host). Prepared for 0.3.5 on 2026-12-25: the BPMN modelling, documentation and process-simulation rows above were updated through the loop; the other rows keep their earlier refresh. The previous version (2026-10-27) was written
for the JavaScript editor, which has since been removed ([42](42-javascript-removal.md)); items that only described that
editor were dropped (they remain in the Git history). Each item says how far it can be trusted:

* **Code**: confirmed on 2026-11-26 by reading or searching the Rust and browser sources. It was not necessarily tried.
* **Measured**: seen by running the program on sample files.
* **Unverified**: carried over from the previous backlog and **not checked** against the current code.

For what works, see [Features](48-features.md).

## 1. Visio repair/compatibility

**Unverified for the current code.** The last recorded acceptance run (2026-10-26, Microsoft Visio LTSC Professional 2021
16.0.14332.20416) opened the test matrix of [Testing](06-testing.md) without a repair, corrupt-file or safe-mode dialog; a
deliberately broken control file did produce one. That run predates the move to Rust.

It found one defect worth remembering: Visio ignored `<Connects>` rows when the connector's end cells held plain values. See
[Save](05-vsdx-save.md#new-connectors).

Differences from a Visio-made blank drawing noted then (none caused a dialog; all **unverified** now):

| Difference | Effect |
| --- | --- |
| A new package has no `docProps/thumbnail.emf` or `custom.xml` | No preview thumbnail or custom properties |
| A new package has a masters part, page relationships and `theme1.xml` that Visio's blank omits | Accepted as extra parts |
| A new blank page is 11 x 8.5 in; Visio on a metric machine defaulted to A4 | Different default size |
| `app.xml` names LayoutCraft as the application | Metadata only |

## 2. Import fidelity

| Gap | Status | Notes |
| --- | --- | --- |
| No formula evaluation during import | Code | `layoutcraft-formula` exists, but no other crate depends on it. Import relies on cached values; `colorexpr.rs` evaluates a subset of colour formulas |
| A master group whose master body holds a picture (`ForeignData`, for example rack units drawn as one EMF each) may come out blank when the drawing has no page shape for the picture | Unverified | `with_master_pictures` in `import.rs` would add a drawing-only child for each such picture, but nothing calls it (unused since the first commit; the compiler warns). A drop in LayoutCraft can write the master's sub-shapes into the page instead (`tests/master_pictures.rs`, which needs the stencils in `examples/`); whether drawings saved by Visio need the function is not measured. Hooking it up changes the import output, so it needs the private corpus and a check against Visio |
| A metafile or TIFF picture that cannot be decoded is not previewed | Code | `media.rs`. EMF and WMF are converted to SVG, TIFF to PNG (the first page of a multi-page TIFF) |
| DXF import draws lines, arcs, circles, ellipses, polylines, splines, solids, text, block references and dimensions; hatches, pictures, viewports, external references, line types and paper space are not imported | Code | `dxf_import.rs`. Curves become short straight segments, text placement is approximate, a drawing longer than 44 in is scaled down to fit; the summary says what was left out. Only drawings made by this repository's tests have been tried, none from a CAD program |
| Embedded OLE objects and ink are not edited | Code | An OLE object is shown as its preview picture. An embedded R13/R14 or R2000 DWG is drawn from its lines, arcs, circles, light polylines, points, solids, 3D faces, ellipses, sampled splines, rays and xlines, 2D/3D polylines, TEXT/MTEXT, solid hatches, block inserts, MINSERT arrays and visible ATTRIB values (with layer colours and, for R2000 and later, line weights) instead; an R2004 DWG is drawn the same way (a gradient hatch as the closest model gradient: linear, cylinder, spherical or hemispherical, with the curved, hemisphere and shift forms approximate and a one-colour tint approximated towards white); an R2007 DWG is drawn the same way, with its UTF-16 string stream; an R2010 DWG is drawn the same way, with its R2010 handle-size object header; an R2013 DWG is drawn the same way, with the R2013 DS binary-data flag; an R2018 DWG is drawn the same way, with its BLL graphic-image size; a pattern hatch is a light fill and block inserts and later DWG versions keep the preview ([64](64-dwg-reader.md)). Ink is not shown. Dimensions, leaders, images, wipeouts, MLINE, text styles, line types and paper space are not drawn. Package parts that are not edited are kept when saving |
| Old binary drawings lose formulas; Visio 4 and older are refused | Code | [47](47-legacy-formats.md). Version 5 is read (pages, shapes, outlines, pictures, formatting, connection points, shape data, text block settings and formulas, custom colour table entries, master instances, hatched fills and text fields); not read there: formula-driven shape data values. 414 of the local samples are version 5 (measured; 412 open, 2026-12-01) |
| Connector glue that a binary drawing only inherits from a master is not restored | Measured | About 0.9 % of the connections in the paired samples ([47](47-legacy-formats.md)) |
| Most zipped stencils cannot be opened as drawings: all 12 `.vssx` and 10 of 12 `.vssm` samples tried | Measured | Stencils are meant to be opened in the Shapes panel |
| Rich text: text-level hyperlink runs, some field formats | Unverified | |
| Non-uniform `SplineStart` knot layouts are approximated; curves are sampled | Unverified | |
| `Rounding` on non-rectangular geometry is approximated by the bounding rectangle | Unverified | |
| Drawing-scale edge cases (rotated, anisotropic, background pages at another scale: scaled to the page, not yet compared with Visio) | Unverified | |
| Data graphics made by Visio are not rebound or regenerated; no recordsets | Code | Import tags native data graphics (text callout, heading, bar, icon) and keeps their geometry (`restore_native_data_graphic` in `layoutcraft-vsdx/src/media.rs`, test `native_data_graphics.rs` on the private corpus); recordsets and data connections are not read (the old binary reader only notes that external data links are not carried over). Creating or editing data graphics and a legend is not built ([52](52-desktop-todo.md)). |
| Rectangular gradients, 3-D lighting and rotation, some shadow defaults are approximate | Unverified | |
| Parts of themes and quick styles (pattern fills, bevel and 3-D effects) are not modelled | Unverified | |

**EMF+ (2026-11-01, unverified since).** Metafiles that carry EMF+ records are played through `emf/plus.rs` when every drawing
record is supported (solid brushes/pens, paths, rectangles, ellipses, polygons, transforms, clips, bitmaps). Gradient/hatch
brushes, dashed or custom-cap pens, strings and curves fall back to the GDI records. Visio's linear gradient angle is
clockwise on screen (0 = left to right, 90 = top to bottom).

## 3. Editing and saving

The engine writes each edit into the opened package and saves that package. Since the previous backlog these exist (**Code**):
deleting, adding, renaming, duplicating and reordering pages; drawing order; replacing a shape with another master; comments;
layers; guides; ungrouping imported groups.

| Gap | Status | Notes |
| --- | --- | --- |
| A glued connector end whose other end is loose did not follow when its shape was moved | Fixed 2026-12-12 | The cause of the earlier report "in some imported drawings a glued end does not follow": the reroute after a move skipped every connector without two glued ends. Measured on local drawings before the fix: 7 of 1440 glued ends tried stayed behind, all on connectors with a loose end; after it, none. Tried: the first 25 connectors of the first 6 pages of each drawing, each glued shape moved once. Test: `a_glued_end_follows_its_shape_when_the_other_end_is_loose` |
| A rotated connector cannot be edited | Code | `groupedit.rs` refuses it |
| Ungrouping is refused for a group that is, or sits inside, an instance of a master | Code | |
| Replacing a shape is refused for connectors and members of groups | Code | `replace.rs` |
| Point editing is refused for some row types (and for a line with several geometry sections) | Code | `groupedit/vertices.rs`. Shapes with several geometry sections (a combined shape, say) have edit points since 2026-12-13: the points of every section in one list, each section one outline |
| Some copy, turn and group operations are refused for connectors in turned or flipped groups | Code | |
| Adding or removing lanes of an imported cross-functional chart | Unverified | |
| `docProps/thumbnail` is not regenerated | Code | Nothing writes it when an opened drawing is edited |
| No full schema or Visio validation of saved files | Code | Check a file (`validate_package`, [53](53-package-check.md)) covers the package (ZIP, content types, relationships, XML well-formed), a drawing-element layer (root elements, required IDs and relationships, missing cell names, connect ends) and a reference layer (duplicate shape IDs, dangling connects, missing masters) as warnings; no XSD validation against [MS-VSDX] (section 7) |

## 4. Building a package from the model

`write_fresh_document` builds a package from the model alone. The engine does not use it to save an opened drawing (**Code**);
it serves the built-in stencil and tests. Its limitations as listed before are all **unverified**: masters are dropped; one
fill and line per shape; rich text, macros, custom properties, comments, native data graphics, layers, backgrounds and page
setup are not carried over; connectors keep only their current route; the theme is generic; page IDs are renumbered.

## 5. Desktop app and AI assistant

| Gap | Status | Notes |
| --- | --- | --- |
| Process simulation covers Levels 1-4, all four Level 3 resource slices (SIM-30 complete), all four Level 4 calendar slices (SIM-31 complete), both SIM-40 scenario/replication/what-if slices (SIM-40 complete), SIM-41 live progress and read-only view (complete), SIM-44 (Excel export and pre-run check) and SIM-42 BPSim (complete) | Partly | Process > Simulate and MCP `simulate_page` run Level 1 validation and Level 2 time analysis from the `SIM_*` Shape Data rows ([79](79-simulation.md)). Inclusive gateways (activation probabilities, activation-group joins, nested split refusal) and optional intermediate-event `SIM_Duration` delays were built on 2026-12-25 ([92](92-simulation-inclusive-gateway.md)); exclusive event-based gateways with catching-event targets and timer boundary events on timed activities at Level 2 were built on 2026-12-25 ([93](93-simulation-event-gateway-boundary.md)); top-level timer event sub-processes and `SIM_LoopCount` standard loops were built on 2026-12-25 ([94](94-simulation-event-subprocess-loop.md)), completing SIM-23; message, signal and link event matching across pools was built on 2026-12-25 ([95](95-simulation-message-signal-link.md)), completing SIM-24; the first Level 3 resource-queueing slice (resources from Performers, one resource per timed activity, FIFO queue, waiting/busy/idle/utilisation) was built on 2026-12-25 ([96](96-simulation-resources.md)), the second slice adds configurable counts, fixed/hourly resource costs, activity fixed cost and run cost totals ([97](97-simulation-resource-costs.md)), the third slice adds multiple resources per activity with `;` AND groups, `|` OR alternatives and `xN` quantities (all-or-nothing shared FIFO queueing; busy time and time cost scale with units) ([98](98-simulation-resource-requirements.md)), and the fourth slice adds population standard deviation in every `Stats` (`stdDev`), run `total_wait` (`totalWait`), `bottleneck_rank` (1-based by utilisation, waiting total, busy time, id; unused unranked), `activities` served per resource and Level 3 per-resource result tabs in the Process > Simulate window ([99](99-simulation-statistics-bottlenecks.md)), **completing SIM-30**; the first SIM-31 Level 4 slice adds weekly availability calendar text on performer definitions (`calendar`, 24/7 default), Level 4 queueing/wake at the next opening, work across common open periods, wall-clock activity/timer times with open-minute busy/available/utilisation, `availableTime`/`calendar` in results and JSON and engine/app/MCP level `calendars` ([100](100-simulation-calendars.md)); the second SIM-31 slice adds `SIM_StartDate` on start events (default Monday 2024-01-01 00:00), `Daily`/`Monthly`/`Yearly` calendar clauses and whole-day `Holidays`/`Closed` dates, anchoring weekly/daily rules to the start date and matching monthly/yearly/holiday rules by local date ([101](101-simulation-calendar-recurrence.md)); the third SIM-31 slice adds model-wide named calendar definitions and a default calendar fallback (performer `calendar` by definition id/name, inline text, or default, else 24/7), four MCP tools (`get_bpmn_calendars`, `define_bpmn_calendar`, `delete_bpmn_calendar`, `set_bpmn_default_calendar`; tool count 139) ([102](102-simulation-calendar-definitions.md)); the fourth SIM-31 slice adds the Process > Calendars window (definitions list/form, default checkbox, delete/new, performer availability matrix and one-step Save assignments) and engine batch assignment methods ([103](103-calendar-editor-window.md)), **completing SIM-31**; the first SIM-40 slice adds named scenarios in metadata with level/seed/replications and per-element Shape Data overrides, duplicate/delete, scenario runs, replicated runs with aggregate statistics and four MCP scenario tools (`get_bpmn_scenarios`, `define_bpmn_scenario`, `duplicate_bpmn_scenario`, `delete_bpmn_scenario`; tool count 143) plus `simulate_page` `scenario`/`replications` ([104](104-simulation-scenarios-replications.md)), and the second SIM-40 slice adds scenario tabs, New/Duplicate/Delete and a Shape Data override editor in Process > Simulate, engine `compare_scenarios` with changed-cell flags and the What-If Comparison window ([105](105-what-if-comparison-window.md)), **completing SIM-40**; the first SIM-41 slice adds `SimulationRun::error_shapes()` and the read-only simulation view (Process > Simulate read-only note, **Highlight problems on the diagram** checkbox, red `SIMULATION_PROBLEM` frames and `Problem` tags on shapes/connectors named by error findings) ([106](106-simulation-read-only-view.md)); SIM-44 adds engine `SimulationRun::to_csv`/`to_xlsx` (one sheet per result table with the CSV columns: Summary, Activities, Resources, Costs, Sequence flows, End events, Unfinished tokens, Notes), the Process > Simulate **Export Excel...** button and a pre-run `Engine::check_bpmn` gate that lists Check Process errors under **Pre-run check (Check Process)** and blocks the run until **Run anyway** is ticked ([107](107-simulation-export-precheck.md)); the first SIM-42 slice adds engine BPSim 1.0/2.0 XML read/write for the supported element parameter subset (`bpsim::parse_bpsim`, `Engine::export_bpsim`, notes for unmapped items) and `.bpm` import of non-empty `BPSim*.xml` parts into `SIM_*` Shape Data with mapped/unmapped reporting ([108](108-simulation-bpsim.md)); the second SIM-42 slice maps Scenario description/seed/replication and named scenarios both ways (export one Scenario per `ScenarioDef` with effective rows; `.bpm` single scenario kept as a named scenario, multiple scenarios mapped to named scenarios with full overrides and no base rows) ([109](109-simulation-bpsim-scenarios.md)); the third SIM-42 slice exposes BPSim export in the app Export pane (BPSim 1.0/2.0 `.bpsim` formats) and MCP `export` (`bpsim1`/`bpsim2`) ([110](110-simulation-bpsim-export-app-mcp.md)); the fourth SIM-42 slice adds `Engine::import_bpsim_xml(page, bytes)` standalone import into an open page and named scenarios in one undo step ([111](111-simulation-bpsim-standalone-import.md)), the fifth exposes it in Process > Simulate (**Import BPSim...**) and MCP `import_bpsim` ([112](112-simulation-bpsim-import-app-mcp.md)), the sixth maps performer resource settings (`resourceCount`/`resourceFixedCost`/`resourceHourlyCost`) to/from BPSim resource ElementParameters (Quantity/FixedCost/UnitCost), creating or updating performers on import ([113](113-simulation-bpsim-resource-settings.md)), the seventh maps named calendar definitions to/from BPSim Scenario Calendar iCalendar elements carrying `X-LAYOUTCRAFT-AVAILABILITY`, updating or creating calendars on import ([114](114-simulation-bpsim-calendars.md)), **completing SIM-42** with documented limits (no BPSim conformance claim, iCalendar recurrence rules not converted, default/performer calendar links not represented); the second SIM-41 slice adds `SimulationProgress`/`Error::Cancelled` control callbacks in `layoutcraft-sim`, engine `simulate_page_with_control`/`simulate_page_scenario_with_control` with a `cancelled` finding, and Process > Simulate **Start live run** (worker thread) with progress line and **Stop** ([115](115-simulation-live-progress.md)), **completing SIM-41** (maintainer decision 2026-12-25: token-movement animation is optional and not built). Remaining refusals: parallel event-based and complex gateways, multi-instance markers, transaction/ad-hoc sub-processes, non-timer boundary events, boundaries on expanded sub-processes, event sub-processes inside embedded sub-processes and non-timer event sub-processes; message start/end events, send/receive tasks, message boundary events and message/signal event sub-process starts are not matched; all loopable items are done; the optional SIM-41 token movement on the canvas (canvas animation) is not built and not queued. Not built: scenario author/version/unit/duration properties, time zones/DST and recurrence end/count, partial holidays/open exceptions, a seed field and `SIM_StartDate` in the windows, canvas token-movement animation during live runs, BPSim iCalendar recurrence conversion, performer kind/description/calendar links in BPSim, BPSim embedded in BPMN relationships, a browser BPSim file chooser, optional canvas token-movement animation, live progress in the browser host and MCP progress/Stop. All page processes are simulated together. Results are estimates from one seeded run, not a guarantee; this is not BPMN execution and claims neither BPMN execution nor BPSim conformance. Covered by engine, app frame and MCP tests; the window was not tried by hand and nothing was compared with another simulator. |
| XPDL 2.2 can be exported, with noted gaps | Partly | Built since 2026-12-25 ([89](89-xpdl-export.md)): `Engine::export_xpdl(page)` and `layoutcraft_bpmn::xpdl::write_xpdl` write one page as an XPDL 2.2 `Package` (pools, lanes, processes, activities, events, gateways, sub-processes, transitions with conditions/defaults, message flows, data objects/stores, artifacts, associations, documentation, extended attributes, graphics); app Export pane and MCP `export` format `xpdl`; round-trip tests. Not written (noted): activity data I/O and data associations, data object references, loop conditions/counts, event cancelActivity/isInterrupting, BPMN extension elements, non-data-store roots, XPDL `Pages` multi-diagram; no XSD validation or third-party tool check. |
| Visio BPMN-stencil mapping is limited to measured Shape Data | Partly | Built since 2026-12-25 ([91](91-visio-bpmn-mapping.md)): `Engine::map_visio_bpmn(page)` and `map_visio_bpmn_all()` map measured Visio BPMN-stencil Shape Data to BPMN stencil masters and `BPMN_*` rows in one undo step, report unmeasured/invalid shapes in `unmapped`, map expanded sub-process group roots once, and run automatically on `.vsdx` open in the app and MCP `open`; BPMN export now writes `isCollection` for data object collections. Not built: gateways/pools/lanes/associations were not in the measured fixture (best-effort row/master-name rules), conditional flow condition text, `BpmnDirection`/`BpmnName`/`BpmnState`/`BpmnText`/`BpmnCategoryRef`/`BpmnEventDetailType`; connectors glued to dropped group children; no manual Visio or Orbus/Trisotech check. |
| Comment categories are a standalone slice; on-premise collaboration is not built | Partly | Built since 2026-12-25 ([88](88-comment-categories.md)): user-defined comment categories stored in `visio/comments.xml` (`LayoutCraftCategories`, `LayoutCraftCategory`), one category per comment, add/rename (retags comments)/delete (clears tags), tagging without changing the edit date, Comments pane filter (a thread with a matching comment stays whole) and inline category editor, MCP `comment_categories` (135 tools) and `edit_comment` `category`. **Design only:** [90](90-on-prem-collaboration-design.md) proposes the shared `.lccollab` bundle, per-page locks/leases, local profiles, revision/hash sync and conflict resolution in phases. Not built: lock/unlock, sync, conflict resolution, user profiles, per-user categories, cloud, bulk tagging; LayoutCraft attributes are expected to be ignored/dropped by Visio (not measured); not checked by eye. |
| XPDL import is read-only and only XPDL 2.2 | Partly | Built since 2026-12-25 ([87](87-xpdl.md)): plain `.xpdl` XPDL 2.2 files are read into the BPMN model and drawn with the BPMN stencil (`layoutcraft-bpmn/src/xpdl.rs`, `Engine::import_xpdl`, `import_bpmn` by content detection, app open, MCP `import_bpmn`, CLI `--publish-doc`); pools, lanes, tasks, events, gateways, sub-processes, data, conditions and graphics use the `.bpm` mapping; inline extended attributes become Shape Data, attachment paths are reduced to file name and reported, XPDL-only workflow parts are reported as not imported. Not built: XPDL 1.0/2.0/2.1; XPDL `Pages` as multiple diagrams; XSD validation; `.bpm` writing; checked only against our own hand-written fixture, not in Bizagi/Cameo or by hand. Visio BPMN-stencil mapping is a separate built slice ([91](91-visio-bpmn-mapping.md)); XPDL 2.2 export is built ([89](89-xpdl-export.md)). |
| BPMN model-wide documentation publishing is in six slices | Partly | Built since 2026-12-24 ([86](86-bpmn-model-docs.md)): model-wide interactive HTML (process list, search, element anchors, deep links), Word with a section and picture per page, CSV/XLSX with a Page column, page selection/order, app Export entries and MCP `export` formats; plus built-in `default`/`classic` styles (`bpmn_model_documentation_with_style`/`_docx_with_style`/`_pdf_with_style`), the File > Export `Pages and title...` wizard (title, style, ordered pages, remove/add), MCP `style`, a model-wide PDF (cover, per-page sections, embedded diagram pictures, paginated elements table with repeated header, glossary, page numbers), per-page element selection (`BpmnModelDocOptions`, `*_with_options`, `bpmn_model_documentation_elements`, wizard element checklists, MCP `elements`), a CLI batch publisher (`layoutcraft-app --publish-doc <file>... --out <folder>`, `publish.log`, continue on error, `BpmnModelDocFormat`/`bpmn_model_documentation_export`), and user style JSON files (`BpmnModelDocStyle`, `custom_style`, wizard `Load style file...`, MCP style object/`styleFile`, CLI `--style-file`). Not built: Word `.dot`/`.docx` templates, logos/watermarks, Wiki/SharePoint/cloud; element selection filters the tables only and keeps table order; PDF has no bookmarks/links/tagged structure and standard fonts only (non-WinAnsi prints `?`); batch CLI has no saved preferences/web tree; not opened in Word, a PDF viewer or checked by eye/against Bizagi/Visio. |
| BPMN multi-page export and data/collaboration drawing are a defined subset | Partly | Built since 2026-12-24 ([85](85-bpmn-multipage.md)): exporting one page of a multi-page file keeps the other pages' elements in the written model with only the exported diagram; hidden-element notes follow the diagram's process; process/activity data inputs/outputs and event data associations are drawn and written back; raw kept ids no longer look dangling; strict MIWG test passes locally (14 pass, 8 partial, 0 lost flow nodes). Not built: a model-wide multi-diagram `.bpmn` export command; linked imports missing beside the file; remaining partial MIWG loss notes; manual checks in the app or against Bizagi/Visio. |
| BPMN performers and resources are a defined subset | Partly | Built since 2026-12-24 ([84](84-bpmn-performers.md)): model-wide Role/Entity definitions, process and activity assignments, Process > Performers window, `.bpmn` `<resource>` roots and performer references (`lcd:kind`, description), Performers column in documentation exports, default simulation resources, six MCP tools. Level 3/4 resource analysis consumes the definitions, their resource settings and optional weekly calendars ([96](96-simulation-resources.md), [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md), [100](100-simulation-calendars.md)). Not built: manual checks in the app or against Bizagi/Visio. |
| BPMN connection rules and drawing advice are a defined subset | Partly | Built since 2026-12-24 ([83](83-bpmn-connections.md)): shared sequence/message/data/association connection rules, message-flow endpoint/pool checks, event-based start gateway incoming, boundary host scope, always-interrupting triggers and cancel host checks, and legal-target outlines/refusal while pulling a connector or moving an end. Not built: filtering the quick-connect shape picker; export inference for connectors without `BPMN_Type` is unchanged; not checked by eye in the app or against Bizagi/Visio. |
| BPMN properties, transforms and markers are a defined subset | Partly | Built since 2026-12-24 ([82](82-bpmn-properties.md)): Process > BPMN Properties with dedicated fields for the `BPMN_*` rows, reference and reusable-target pickers, task/event/sub-process/loop/gateway transforms, default flow clearing, and slash/diamond markers as line ends; three MCP tools. Not built: editing root definitions in the window, transforming an expanded sub-process while it holds shapes, a repeat marker on an expanded sub-process, and manual checks in the app, Bizagi or Visio. |
| BPMN documentation and extended attributes are a defined subset | Partly | Built since 2026-12-24 ([80](80-bpmn-documentation.md)): process and element documentation with a safe rich-text subset (no tables, images or font styling), typed extended attributes (text, longText, number with range, date, choice, multiChoice, url, file, table) shared across element types, Shape Data values, the Process > Documentation window and eight MCP tools. Not built: Image attributes, embedded file bytes, relative-path switch, per-type order, required/default values; Bizagi complex attribute XML (combo/table) is not verified against a real file; `.bpm` stays read-only. Not tried by hand in the app and Office files not opened. |
| A few ribbon commands are not built | Code | The browser is the same egui app as the desktop since 0.3.0 ([71](71-browser-host.md)), so there is one ribbon; `ribbon::is_built` leaves commands the app lacks out of it on both hosts. Rows of [43](43-ui-parity.md) section 3 describe the old JavaScript shell and are history ([42](42-javascript-removal.md)) |
| Automatic layout is layered or tree and not compared with Visio | Partly | Engine (`layout_plan`/`layout_apply`, `layout_tree_plan`/`layout_tree_apply`), right-click page > Lay out the page (2026-12-17), an Insert > Layout > Auto Layout ribbon button (2026-12-21) and MCP `layout_page`: deterministic layers along connectors or a tree (org chart) with a root choice, direction, spacing presets, locked shapes stay, page or selection, one undo; since 2026-12-21 containers and lists move as units, ghost outlines on the page show where the shapes will go, long connectors get dummy points in the layers they cross, an Insert > Layout > Auto Layout button and Ctrl+Shift+M open the window. Not built: more than one parent per shape, aligning layers on connectors; not compared with Visio ([52](52-desktop-todo.md)) |
| ~~No autosave or recovery of unsaved work~~ Built for the desktop app (T2-01, `docs/48`); the browser build has none | Code | |
| Printing is untested on real printers and has thin settings | Code | `layoutcraft-app/src/print.rs`. On Windows File > Print sends each page as a picture (up to 300 dpi) to the chosen printer through the spooler (GDI), with copies and header/footer; on Linux and macOS it hands the PDF to CUPS (`lp`), with a printer and copies. No paper size, orientation or tray choice, no progress or cancel, the job runs on the window thread; never tried on a real printer ([48](48-features.md)); the browser build has no printing yet (`docs/71`) |
| The model's own JSON file could not be opened or saved from the hosts | Fixed 2026-12-13 | The desktop app opens and saves `.layoutcraft.json` (File > Open model JSON / Save model JSON). The file is the model, not the package: picture bytes, master definitions and package-only parts are not in it, and the save says so. The browser host opens it with File > Open model JSON and saves it as a download. |
| Container commands in the desktop app are a menu, not a tab, with one plain container look; callouts and lists in the shape right-click menu and on the Insert tab (Diagram Parts: Table, Callout, List, 2026-12-21); no native table or row/column editing (Insert table... makes a group of rectangles) and no swimlane editing | Code | Insert > Container and the container's right-click menu (select contents, fit to contents, settings, disband, lock membership) exist since 2026-12-12. The callout relationship, its tail, attach and detach (`callout_add`, `add_callout`, `attach_callout`, `detach_callout`, `list_callouts`) and `list_create` exist in the engine and MCP (2026-12-16); since 2026-12-21 the desktop shape right-click menu has Add callout, Detach callout and Make list, not a ribbon command. Tables are an engine/MCP group of rectangles (`table_create`), no desktop command. Swimlanes and CFF lanes import and render only; the built-in Cross-functional template draws plain rectangles. [52](52-desktop-todo.md), [45](45-containers.md) |
| Connector routing: obstacle avoidance off by default (switches in Options > This drawing, Snap and Attach and MCP `set_avoid_shapes`; keeps a bent route clear of third shapes, measured in Visio, default changes only after the conformance gate); walk preference and some route settings are not fully used; route style is right-angle or straight for new connectors (Options > This drawing / Snap and Attach / MCP `set_connector_route_style`, session-only), no curved choice and no per-connector change | Partly | docs/66 |

## 6. Browser/platform gaps

| Gap | Status | Notes |
| --- | --- | --- |
| Browser settings are a few local-storage entries; folder-backed ones remember nothing | Code | The wasm build keeps palette, quick access toolbar/ribbon, Quick Shapes counts, metric/US choice and language in `localStorage` (per browser profile and origin). The recent list, opened stencils, My Shapes and template folders, AutoRecover, version history and the remembered SVG choice go through `settings::file`, which has no folder in the browser; IndexedDB is not used (`docs/71` stage 3) |
| No service worker or offline install | Code | |
| Supported browsers beyond Chrome and Edge | Unverified | |
| ZIP64 and encrypted packages | Unverified | The reader (`craft-zip`) limits a package to 100,000 entries, each part to 256 MiB and all parts to 512 MiB, and refuses two entries with one name (`tests/hostile_zip.rs`); no ZIP64 drawing has been tried |

## 7. Verification and engineering gaps

| Gap | Status | Notes |
| --- | --- | --- |
| No Visio inside CI: public fixtures are compared with a recorded Visio run | Partly | CI has no Visio, so a maintainer records what Visio makes of the public fixtures (`tools/record-visio-roundtrip.ps1` writes `fixtures/public/visio-recorded.json`: Visio opens each file, reports pages, top-level shapes, connectors and texts, and saves a copy) and CI compares our reading with it (`layoutcraft-conformance` test `visio_recorded`). Recorded 2026-12-17 with Visio 16: all 7 fixtures agree. Visio hung when asked to open its own saved copy again under automation, so that step is not recorded. The record must be made again when a fixture is added or changed |
| No XSD validation against [MS-VSDX] | Code | The package, drawing-element and reference layers of [53](53-package-check.md) exist (a wrong root element, a missing ID or relationship, a shape/cell/connect missing a required attribute are warnings); no XSD validation |
| Tests that need the private corpus do not run without it | Code | `cfg(private_fixtures)`, [38](38-private-fixtures.md) |
| Very large documents and memory use | Measured 2026-12-20 (section "Large drawings" at the end, with generated public fixtures): edits and page batches stay fast at 2000 shapes; opening and drawing take under a second, and a one-command-at-a-time build is still quadratic | The browser build and Visio were not measured |
| Accessibility review of the canvas and ribbon | Done by tests and reading on 2026-12-16 ([69](69-accessibility-review.md)); no screen reader tried | Keyboard-only create and connect and shapes for screen readers are built (2026-12-18, #340); reading by a real screen reader is still untested |
| Windows builds are not code-signed | Code | Signing and notarisation scripts exist but have never run (no certificates); `SHA256SUMS.txt` is published. [36](36-packaging.md), [50](50-code-signing-policy.md) |

## Next steps

Suggested order, from the items above:

1. Glued connector ends with a loose other end follow their shape since 2026-12-12 (section 3); check a larger set of drawings, and turned connectors, which are still left alone.
2. Repeat the Visio acceptance run on files written by the Rust writer (section 1) and record it.
3. Check the **unverified** rows, and remove or confirm them.
4. Version 5 binary files are read since 2026-12-01 ([47](47-legacy-formats.md)), shape data, text block settings and formulas, master instances, hatched fills and fields since 2026-12-19; what is left there is formula-driven shape data values.

Out of scope unless explicitly approved: a full Visio formula or automation model, 3-D rendering beyond the current bevel
approximation, and running OLE, ink or VBA. Process simulation ([79](79-simulation.md)) is a what-if estimate for Levels 1 to 4, not BPMN
execution semantics; it claims neither BPMN execution conformance nor BPSim conformance.

## Risk notes for a new developer

Carried over; the reasons still apply, the details are **unverified** for the Rust writer.

- **Do not write `<Connects>` without the formulas.** A connector with glue rows but plain endpoint values opened as a loose
  line in Visio. A whole-shape end needs `_WALKGLUE(...)` on both X and Y and the matching `_XFTRIGGER` trigger cell.
- **Do not apply unit attributes twice.** Cached `V` values are internal units.
- **Do not write `LineColor="none"` or `Color="none"`.** Use a valid colour with `LinePattern` 0.
- **Preserve package entries you do not edit.** Regenerating document, theme or master parts loses fidelity.
- **A LibreOffice success is not a Visio success**, and neither is a successful re-import.

## Master-import checklist (todo T1-06), checked 2026-12-16

Cases that broke other Visio importers, tried against ours with small drawings made here (no Visio comparison was needed where the
file format itself decides the answer).

| # | Case | Result |
|---|---|---|
| 1 | A geometry row marked `Del='1'` stays deleted on the instance | Matches: deleted in the master and deleted in the instance both drop the row (`layoutcraft-vsdx/tests/geometry_row_deleted.rs`) |
| 2 | A stretched master instance does not scale cells that must not scale | Matches: the box follows the instance size, the line weight stays the master's (`master_stretch.rs`); text size not separately checked |
| 3 | `PolylineTo`, even-odd `Ellipse` holes, `Rounding`, one-dimensional fills | Covered by existing tests (`electrical_symbols.rs`, `rounded_lines.rs`, `line_jumps.rs`); one-dimensional fills not separately checked |
| 4 | A fill that comes from the page theme is not white | Covered (`paired_theme_parts.rs`, `whole_theme_part.rs`, `style_variation.rs`) |
| 5 | A theme whose numbers are written with spaces around `=` or double quotes still parses | **Was a bug**: `schemeEnum = "34"` was not read, so the page lost its theme part. Fixed (`styles::scheme_numbers`), test `font_style_text_colour.rs` |
| 6 | Straight connectors with duplicate geometry rows keep their arrowheads | Matches: the arrowhead and the end are the same with a repeated row (`connector_repeated_row.rs`; the stale-path case is `connector_redundant_point.rs`) |
| 7 | A growing text block (`TxtWidth = TEXTWIDTH(TheText)`) does not wrap per character | Covered (`text_fit_label.rs`) |
| 8 | Thin lines stay one pixel when zoomed out | Matches: the floor is one device pixel at every raster scale (`layoutcraft-render/tests/hairline_floor.rs`) |

## Two image and text checks (todo T1-05), 2026-12-16

- **A 32-bit BMP whose alpha byte is ignored draws transparent areas black.** Ours reads the fourth byte of a 40-byte-header 32-bit BMP and
  keeps the transparency (`layoutcraft-vsdx/tests/bmp_alpha.rs`, BMPs built by hand). No difference found; no change.
- **Text with `Font` 0.** Measured in a hidden Visio on a drawing made here (a shape with `Font` V=`0`, one with `Font` V=`Arial`, one with
  the cell left out): `Font` is a number that indexes the application's font list (Arial reads back as 21; the cell left out is the
  theme's, `THEMEVAL()`). A `Font` of `0` written in the file is not the theme's or a default face: Visio adds a font named "0" to the
  document's list (the last entry, 163) and draws with its stand-in for a missing font. We also take the value as a face name, and draw
  with our fallback for an unknown face. So the case is the "missing font" one (see `65-document-parity.md`), not a rule of its own; no
  change.

## Dropping vendor stencil shapes, against Visio (todo T1-10), 2026-12-16

Twenty-one shapes from six vendor stencils (Cisco SAFE icons, CommScope fibre panels, Dell PowerEdge rack servers, HPE Apollo 80, Lenovo
ThinkAgile VX, a Datwyler rack part): the first, last and two shapes between from each stencil, each dropped once on an empty 8 x 6 inch page in
LayoutCraft, saved, opened in a hidden Visio and exported as a picture there. Compared: the shape of the ink box (aspect), the share of
the box that is inked and the mean colour of the ink. Visio's export is cropped to the drawing and small, so this is a coarse check of
what is drawn, not a pixel comparison; look at a pair by eye where it flags one.

| Result | Shapes |
|---|---|
| Same look | 18 of the 21: icons, fibre panels and modules, rack servers front and rear, blade fillers, drive bays, the rack part |
| Found and fixed | The "read-me" / revision-history sheets of three stencils (Dell, HPE, Lenovo). Their title shape has a red or blue `TextBkgnd`; Visio draws that block behind the title, we drew nothing (the rule for a plain shape ignored every block colour). A coloured block of a plain shape is now drawn; a white one still is not (`text_background_in`, unit test `a_plain_shape_shows_a_block_colour_that_is_not_white`). After the fix two of the three (Dell, Lenovo) still flag on mean colour only; by eye they match, the difference is the small export's anti-aliasing |

Not covered: connection points, shape data and text of these shapes; only what is drawn. Each further failure would be its own issue.

## Large drawings (todo T1-11), measured 2026-12-16, edits and building re-measured 2026-12-18

`cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --runs 3 100 500 2000` builds a drawing of N boxes with a label
each and a glued connector from every box to the next (made by the engine's own commands, no third-party file), then times: save, open,
draw the page as SVG and as PNG at half size, move ten shapes, undo. The drawing is built inside one page batch (`begin_batch`/`end_batch`,
one undo step); `--commands` builds it one command at a time instead. Median of three runs; peak memory is the process's peak working set.
Machine: Intel Core i5-8250U (4 cores, 1.6 GHz), 16 GB, Windows 11, release build. The editor (egui window) and the browser build were not
timed: these are engine and renderer steps only. Since 2026-12-21 `--json` prints one JSON document instead of the table: the platform,
the flags, and for each size every run's samples (ms) and their medians, for keeping raw data beside a write-up.

All three rows are the median of three runs measured on 2026-12-18 after #324 (an edit patches and imports only the shapes it changed,
keeps the node cache up to 5000 top-level shapes, indexes glue and hops, reuses converted connectors and writes the page once) and #325
(a page batch writes many new shapes and connectors once, as one undo step).

| Shapes | Build (batch) | Save | Open | SVG | PNG (0.5x) | Move 10 | Undo | Peak memory |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 0.1 s | cached | 29 ms | 3 ms | 19 ms | 12 ms | 7 ms | 36 MB |
| 500 | 0.4 s | cached | 140 ms | 16 ms | 102 ms | 26 ms | 16 ms | 125 MB |
| 2000 | 2.1 s | cached | 541 ms | 64 ms | 370 ms | 81 ms | 55 ms | 478 MB |

What it says:

- **Opening, drawing and saving scale roughly with the size** and stay under a second at 2000 shapes (save returns the bytes kept after the
  last edit, so its time is not a measure).
- **An edit is incremental and stays under about 100 ms up to 2000 shapes**: moving ten shapes takes 12 ms at 100 shapes, 26 ms at 500
  and 81 ms at 2000 (was 70 ms, 345 ms and 1984 ms), and undo of that move 7 ms, 16 ms and 55 ms (was 22 ms, 101 ms and 632 ms). The
  node cache keeps the page's resolved shapes up to `MAX_CACHED_NODES = 5000`, and page XML larger than 64 KB is written with a quick
  deflate level after each edit; pages with more than 5000 top-level shapes fall back to the full import.
- **Building with a page batch is quick**: 0.1 s at 100 shapes, 0.4 s at 500 and 2.1 s at 2000 (one undo step for the whole drawing);
  building the same drawing one command at a time (`--commands`) is still quadratic (26 minutes at 2000 shapes with the node cache).
  MCP has `begin_batch`, `end_batch` and `cancel_batch` for the same session.
- Not measured: a drag with the pointer in the app (the engine is called once per drop, not per mouse move), zoom and pan, the browser
  build, and Visio on the same drawings, so there is no claim against Visio here. Drawings with many pictures and PNG renders at
  0.5x, 1x and 2x are measured below (2026-12-21).
- Filed as issues #324 (edit cost) and #325 (the quadratic cost of building a drawing by commands, MCP and scripted use); both are fixed.

### Generated public fixtures and timings, 2026-12-20

The drawings the table measures can be written out as public `.vsdx` fixtures by our own writer (no third-party file, deterministic):
`tools/bench-large-drawings.sh [fixture-dir]` (or `large_drawing_bench --write DIR 100 500 2000`) writes `large-100.vsdx` (23,196 bytes),
`large-500.vsdx` (86,094 bytes) and `large-2000.vsdx` (317,105 bytes) into `rust/target/large-fixtures` by default, then runs the timing table.
They are build output regenerated from the public generator, not committed binaries. This is measurement only: no test asserts a timing.

Measured 2026-12-20 on the same machine (Intel Core i5-8250U, 16 GB, Windows 11 Pro, release build, median of three runs; engine only, editor and
browser not timed):

| Shapes | Build (batch) | Save | Open | SVG | PNG (0.5x) | Move 10 | Undo | Peak memory |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 0.1 s | cached | 28 ms | 3 ms | 19 ms | 12 ms | 6 ms | 37 MB |
| 500 | 0.4 s | cached | 137 ms | 16 ms | 104 ms | 27 ms | 15 ms | 125 MB |
| 2000 | 2.8 s | cached | 530 ms | 66 ms | 375 ms | 82 ms | 52 ms | 478 MB |

### Picture-heavy drawings and PNG scales, measured 2026-12-21

`large_drawing_bench --pictures [sizes]` builds generated drawings of embedded SVG pictures (each a 64 x 48 px SVG of 60 plain
rectangles, circles and triangles, generated by the example; `place_picture`, one undo step per picture) and times build, save, open,
SVG and PNG at 0.5x, 1x and 2x. The normal bench table now also times PNG at 1x and 2x (`tools/bench-large-drawings.sh` runs both).
Same machine and release build as above (Intel Core i5-8250U, 16 GB, Windows 11 Pro, median of three runs; engine only, editor and
browser not timed):

| Shapes | Build (batch) | Save | Open | SVG | PNG 0.5x | PNG 1x | PNG 2x | Move 10 | Undo | Peak memory |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 0.1 s | cached | 29 ms | 3 ms | 20 ms | 31 ms | 69 ms | 12 ms | 6 ms | 61 MB |
| 500 | 0.4 s | cached | 137 ms | 16 ms | 102 ms | 164 ms | 356 ms | 28 ms | 15 ms | 253 MB |
| 2000 | 2.7 s | cached | 527 ms | 66 ms | 376 ms | 591 ms | 1522 ms | 84 ms | 52 ms | 1013 MB |

| Pictures | Build | Save | Open | SVG | PNG 0.5x | PNG 1x | PNG 2x | Peak memory |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 2.1 s | 0 ms | 21 ms | 7 ms | 68 ms | 96 ms | 211 ms | 73 MB |
| 300 | 12.7 s | 1 ms | 60 ms | 19 ms | 196 ms | 255 ms | 531 ms | 369 MB |

What it says:

- **A full-page raster at 2x is costly**: PNG 2x takes about 4 times PNG 1x (1522 ms at 2000 shapes) and the peak memory of the
  normal runs rises from 478 MB (2026-12-20 table, PNG 0.5x only) to 1013 MB at 2000 shapes because the 2x page here is 60 x 60 in
  (11520 x 11520 px). The editor does not render whole pages at 2x when zoomed: it asks for a bounded detail region
  (`render_region_rgba`, at most 64 million pixels). The PNG 2x column is that full-page export, not an editor frame time.
- **Picture-heavy drawings open and draw quickly**: 300 embedded SVG pictures open in 60 ms, export as SVG in 19 ms and draw as
  PNG at 0.5x in 196 ms (369 MB peak). Building the drawing is the slow part: one `place_picture` per undo step takes 2.1 s for
  100 pictures and 12.7 s for 300 (each call renders the SVG to PNG and rewrites the page; a page batch does not take pictures).
  That cost is for inserting hundreds of pictures one at a time, like building shapes one command at a time; it is not an open,
  draw or edit cost.
- Still not measured: a pointer drag or zoom and pan in the running app, the browser build, a phone, and Visio on these drawings.

## Browser preferences between visits (todo T2-12), refreshed 2026-12-21

Done in the egui-on-wasm host (0.3.0–0.3.2, [71](71-browser-host.md) stage 3): settings kept through `settings::read_text`/`write_text` live in the page's local storage under `layoutcraft:<file name>` — the palette (`appearance.txt`), the quick access toolbar and hidden ribbon commands, Quick Shapes counts, the metric/US choice and the language. Settings that still go through `settings::file` have no folder in the browser and remember nothing there: the recent list, opened stencils, My Shapes folder, template folder, AutoRecover, version history and the SVG import choice. The browser has no AutoRecover or version history. There is no single "clear my settings" button; local storage is per browser profile and origin and can be cleared with the site data.

